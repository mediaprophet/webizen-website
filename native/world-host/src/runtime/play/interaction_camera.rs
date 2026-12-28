// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Nearest-object interaction, bounding-sphere specimen framing, follow camera, and toolbox refresh.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

/// Frames an inspected specimen's bounding sphere cleanly via `CameraDirector` on portrait & desktop.
pub(crate) fn frame_inspected_specimen(
    w: &mut World,
    center: [f32; 3],
    radius_m: f32,
) -> Result<(), JsValue> {
    let (vw, vh) = super::super::camera_director::canvas_viewport_dims(&w.canvas);
    let (fov_y, _) = super::super::camera_director::resolve_hor_plus_fov(vw, vh, 45.0);
    let aspect = (vw / vh.max(1.0)).max(0.15);
    let framing = super::super::camera_director::frame_bounding_sphere_specimen(
        center,
        radius_m,
        fov_y,
        aspect,
        w.camera.yaw,
        0.22,
        1.25,
    );
    if !w.reduced {
        if let Some((from_eye, from_quat)) =
            super::super::camera_director::capture_portal_pose(&w.portal)
        {
            super::super::camera_director::begin_mode_transition(
                from_eye,
                from_quat,
                fov_y,
                super::super::camera_director::DEFAULT_TRANSITION_DURATION_MS,
            );
        }
    }
    w.camera.target = framing.target;
    w.camera.yaw = framing.yaw;
    w.camera.pitch = framing.pitch;
    w.camera.zoom = framing.distance_m;
    w.goal = w.camera.clone();
    set_camera(w)
}

pub(crate) fn interact_nearest(w: &mut World) -> Result<bool, JsValue> {
    let origin = w.camera.target;
    let uploaded = uploaded_ids(w);
    let mut best_priority: Option<(f32, String, String, [f32; 3])> = None;
    let mut best_any: Option<(f32, String, String, [f32; 3])> = None;

    for asset in &w.scene.assets {
        if asset.id == "gpu-suffix"
            || asset.id == "habitat-terrain"
            || asset.id.starts_with("catchment-600m-")
        {
            continue;
        }
        if let Some(ids) = uploaded.as_ref() {
            if !ids.contains(asset.id.as_str()) {
                continue;
            }
        }
        let has_placement = !asset.placements.is_empty();
        let extra = w
            .macros
            .as_ref()
            .map(|live| live.overlay(&asset.id, has_placement))
            .unwrap_or([0.; 3]);
        let is_priority = w
            .macros
            .as_ref()
            .and_then(|live| live.group_id_for_asset(&asset.id))
            .is_some()
            || species_for_asset(w, &asset.id).is_some();

        let check_pos = |pos: [f32; 3],
                         placement_id: String,
                         best_priority: &mut Option<(f32, String, String, [f32; 3])>,
                         best_any: &mut Option<(f32, String, String, [f32; 3])>| {
            let dx = pos[0] - origin[0];
            let dy = pos[1] - origin[1];
            let dz = pos[2] - origin[2];
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            if dist > 28.0 {
                return;
            }
            let slot = if is_priority { best_priority } else { best_any };
            if slot.as_ref().map(|(d, ..)| dist < *d).unwrap_or(true) {
                *slot = Some((dist, placement_id, asset.id.clone(), pos));
            }
        };

        if has_placement {
            for placement in &asset.placements {
                check_pos(
                    [
                        (placement.translation[0] + extra[0]) as f32,
                        (placement.translation[1] + extra[1]) as f32,
                        (placement.translation[2] + extra[2]) as f32,
                    ],
                    placement.id.clone(),
                    &mut best_priority,
                    &mut best_any,
                );
            }
        } else {
            check_pos(
                [extra[0] as f32, extra[1] as f32, extra[2] as f32],
                asset.id.clone(),
                &mut best_priority,
                &mut best_any,
            );
        }
    }

    if let Some((_, placement_id, asset_id, hit_pos)) = best_priority.or(best_any) {
        if current_mode() == MovementMode::ObserveOrbit && !is_vehicle_active() {
            let _ = frame_inspected_specimen(w, hit_pos, 1.35);
        }
        fill_toolbox(w, &placement_id, &asset_id)?;
        return Ok(true);
    }

    let nearest_catchment = PLAY_BRIDGE.with(|b| {
        let br = b.borrow();
        find_nearest_catchment_placement(origin, &br.placements, 35.0)
            .or_else(|| find_nearest_catchment_placement(origin, &br.placements, 120.0))
            .map(|(dist, idx)| (dist, br.placements[idx].clone()))
    });
    if let Some((_, placement_ref)) = nearest_catchment {
        if current_mode() == MovementMode::ObserveOrbit && !is_vehicle_active() {
            let p = [
                placement_ref.pos[0] as f32,
                placement_ref.pos[1] as f32,
                placement_ref.pos[2] as f32,
            ];
            let _ = frame_inspected_specimen(w, p, 1.5);
        }
        fill_toolbox(w, &placement_ref.id, &placement_ref.slug)?;
        return Ok(true);
    }

    if let Some(places) = w.graph.places.as_array() {
        let mut best_place: Option<(f32, &Value)> = None;
        for p in places {
            let Some(pos) = p.get("position").and_then(Value::as_array) else {
                continue;
            };
            if pos.len() < 3 {
                continue;
            }
            let px = pos[0].as_f64().unwrap_or(0.0) as f32;
            let py = pos[1].as_f64().unwrap_or(0.0) as f32;
            let pz = pos[2].as_f64().unwrap_or(0.0) as f32;
            let dist = ((px - origin[0]).powi(2) + (py - origin[1]).powi(2) + (pz - origin[2]).powi(2)).sqrt();
            if dist <= 40.0 && best_place.as_ref().map(|(d, _)| dist < *d).unwrap_or(true) {
                best_place = Some((dist, p));
            }
        }
        if let Some((_, place_val)) = best_place {
            let id = place_val["id"].as_str().unwrap_or("exhibit");
            let title = place_val["title"].as_str().unwrap_or(id);
            let desc = place_val["description"].as_str().unwrap_or("");
            if let Some(box_el) = doc().get_element_by_id("native-play-toolbox") {
                box_el.remove_attribute("hidden")?;
                text("native-play-toolbox-title", title);
                text("native-play-toolbox-copy", desc);
                text("native-world-status", &format!("Inspecting {title}."));
                if let Some(nav) = doc().get_element_by_id("native-play-toolbox-actions") {
                    nav.set_text_content(None);
                }
            }
            w.receipt["inspected_exhibit"] = json!({"id": id, "title": title});
            return Ok(true);
        }
    }

    text(
        "native-world-status",
        "No species or exhibit within reach. Walk or fly closer, then press E or tap Inspect.",
    );
    Ok(false)
}

pub(crate) fn follow_camera(w: &mut World) -> Result<(), JsValue> {
    if is_vehicle_active()
        || !w.play_mode
        || w.drag.is_some()
        || super::super::locomotion::current_mode()
            != super::super::locomotion::MovementMode::ObserveOrbit
        || super::super::locomotion::current_regime() != ScaleRegime::LocalEnu
    {
        return Ok(());
    }
    let Some(live) = w.macros.as_ref() else {
        return Ok(());
    };
    let target = live.focus_world();
    if !target.iter().all(|v| v.is_finite()) {
        return Ok(());
    }
    let should_follow = PLAY_BRIDGE.with(|b| {
        let Ok(mut br) = b.try_borrow_mut() else {
            return false;
        };
        let focus_moved = match br.last_macro_focus {
            Some(prev) => {
                (prev[0] - target[0]).abs()
                    + (prev[1] - target[1]).abs()
                    + (prev[2] - target[2]).abs()
                    > 1.0e-3
            }
            None => false,
        };
        br.last_macro_focus = Some(target);
        if focus_moved {
            br.manual_pan_active = false;
            true
        } else {
            !br.manual_pan_active
        }
    });
    if !should_follow {
        return Ok(());
    }
    if w.camera.target == target && w.goal.target == target {
        return Ok(());
    }
    w.camera.target = target;
    w.goal.target = target;
    set_camera(w)
}

pub(crate) fn refresh_toolbox(w: &mut World) -> Result<(), JsValue> {
    let Some(group_id) = w.play_focus_group.clone() else {
        return Ok(());
    };
    let asset = w
        .receipt
        .get("play_toolbox")
        .and_then(|v| v.get("asset"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let placement = w
        .receipt
        .get("play_toolbox")
        .and_then(|v| v.get("placement"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if asset.is_empty() {
        render_toolbox(
            &group_id,
            w.macros
                .as_ref()
                .and_then(|l| l.group_label_for(&group_id))
                .unwrap_or(group_id.as_str()),
            &[],
            0,
        )?;
        return Ok(());
    }
    fill_toolbox(w, &placement, &asset)
}

/// Installs deterministic live browser test hooks (`__webizenDriveInput`,
/// `__webizenDismountVehicle`, `__webizenSetCameraMode`) feeding real physics & `CameraDirector`.
pub(super) fn install_window_vehicle_test_hooks(state: &Shared, win: &web_sys::Window) {
    let s_drive = state.clone();
    let drive_fn = Closure::<dyn FnMut(JsValue)>::new(move |opts: JsValue| {
        if opts.is_null() || opts.is_undefined() {
            return;
        }
        if let Some(active) = detail_bool(&opts, "active") {
            set_vehicle_active(&s_drive, Some(active));
        }
        if let Some(camp) = detail_bool(&opts, "camp_deployed") {
            let rig = PLAY_BRIDGE.with(|b| {
                let mut br = b.borrow_mut();
                let _ = br.vehicle.set_camp_deployed(camp);
                br.vehicle.clone()
            });
            super::vehicles::sync_controller_from_rig(&rig);
        }
        if let Some(hitched) = detail_bool(&opts, "hitched") {
            let rig = PLAY_BRIDGE.with(|b| {
                let mut br = b.borrow_mut();
                let _ = br.vehicle.set_hitch_attached(hitched);
                br.vehicle.clone()
            });
            super::vehicles::sync_controller_from_rig(&rig);
        }
        PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            if let Some(t) = detail_f64(&opts, "throttle") {
                br.vehicle_pedal.throttle = t.clamp(0.0, 1.0);
            }
            if let Some(bk) = detail_f64(&opts, "brake") {
                br.vehicle_pedal.brake = bk.clamp(0.0, 1.0);
            }
            if let Some(st) = detail_f64(&opts, "steer") {
                br.vehicle_pedal.steer = st.clamp(-1.0, 1.0);
            }
            if let Some(hb) = detail_bool(&opts, "handbrake") {
                br.vehicle_pedal.handbrake = hb;
            }
        });
    });
    let _ = js_sys::Reflect::set(win, &"__webizenDriveInput".into(), drive_fn.as_ref());
    drive_fn.forget();

    let s_dismount = state.clone();
    let dismount_fn = Closure::<dyn FnMut()>::new(move || {
        set_vehicle_active(&s_dismount, Some(false));
    });
    let _ = js_sys::Reflect::set(win, &"__webizenDismountVehicle".into(), dismount_fn.as_ref());
    dismount_fn.forget();

    let s_cam = state.clone();
    let cam_fn = Closure::<dyn FnMut(JsValue)>::new(move |mode_val: JsValue| {
        let raw = mode_val
            .as_string()
            .or_else(|| detail_str(&mode_val, "mode"))
            .unwrap_or_default();
        let Some(cam_mode) = super::super::camera_director::CameraMode::parse_lossy(&raw) else {
            return;
        };
        use super::super::camera_director::CameraMode;
        match cam_mode {
            CameraMode::ObserveOrbit => {
                set_vehicle_active(&s_cam, Some(false));
                if let Ok(mut w) = s_cam.try_borrow_mut() {
                    let _ = super::super::locomotion::set_mode(&mut w, MovementMode::ObserveOrbit);
                }
            }
            CameraMode::FirstPersonWalk | CameraMode::ThirdPersonShoulder => {
                set_vehicle_active(&s_cam, Some(false));
                if let Ok(mut w) = s_cam.try_borrow_mut() {
                    let _ = super::super::locomotion::set_mode(&mut w, MovementMode::WalkExplore);
                    super::super::locomotion::set_perspective(
                        &mut w,
                        cam_mode == CameraMode::ThirdPersonShoulder,
                    );
                }
            }
            CameraMode::VehicleChase
            | CameraMode::VehicleWideTow
            | CameraMode::VehicleBonnetHood
            | CameraMode::VehicleCockpitDriver => {
                let target_drive_cam = match cam_mode {
                    CameraMode::VehicleWideTow => DriveCameraMode::WideTowChase,
                    CameraMode::VehicleBonnetHood => DriveCameraMode::BonnetHood,
                    CameraMode::VehicleCockpitDriver => DriveCameraMode::CockpitDriver,
                    _ => DriveCameraMode::ChaseFollow,
                };
                set_vehicle_active(&s_cam, Some(true));
                let rig = PLAY_BRIDGE.with(|b| {
                    let mut br = b.borrow_mut();
                    br.vehicle.camera_mode = target_drive_cam;
                    let r = br.vehicle.clone();
                    br.vehicle_camera.prepare_mode_cycle(&r);
                    r
                });
                if let Ok(mut w) = s_cam.try_borrow_mut() {
                    sync_vehicle_scene_placements(&mut w, &rig);
                    apply_vehicle_camera(&mut w, &rig);
                }
            }
            CameraMode::Flight6Dof => {
                if let Ok(mut w) = s_cam.try_borrow_mut() {
                    let _ = super::super::locomotion::set_mode(&mut w, MovementMode::FlyGlide);
                }
            }
            CameraMode::SpecimenInspect => {
                if let Ok(mut w) = s_cam.try_borrow_mut() {
                    let tgt = w.camera.target;
                    let _ = frame_inspected_specimen(&mut w, tgt, 1.4);
                }
            }
        }
        super::super::camera_director::publish_camera_telemetry();
    });
    let _ = js_sys::Reflect::set(win, &"__webizenSetCameraMode".into(), cam_fn.as_ref());
    cam_fn.forget();
}
