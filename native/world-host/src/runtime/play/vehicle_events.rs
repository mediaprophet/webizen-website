// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! CustomEvent listeners for vehicle drive, craft conversion, warp, hitch, lights, camera, tour,
//! pedals, camp, rig select, and deterministic live vehicle test hooks (`REQ-SIM-02`).

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(super) fn install_vehicle_event_listeners(state: &Shared, win: &web_sys::Window) -> Result<(), JsValue> {
    super::vehicles::thermal_vibe::spawn_drive_simulation_vibe_loader();
    super::vehicles::workshop_vibe::spawn_rig_workshop_vibe_loader();
    super::interaction_camera::install_window_vehicle_test_hooks(state, win);

    // CustomEvent: webizen:drive-toggle
    let s = state.clone();
    event(win.unchecked_ref(), "webizen:drive-toggle", move |e| {
        let desired = event_detail(&e).and_then(|d| detail_bool(&d, "active"));
        if desired == Some(false) && is_convertible_craft_flying() {
            if super::super::locomotion::current_regime() == ScaleRegime::LocalEnu {
                toggle_convertible_craft_flight(&s, Some(false));
                set_vehicle_active(&s, Some(false));
            }
            return;
        }
        set_vehicle_active(&s, desired);
    })?;

    // CustomEvent: webizen:craft-convert-toggle (+ legacy alias webizen:passat-convert-toggle)
    for ev_name in ["webizen:craft-convert-toggle", "webizen:passat-convert-toggle"] {
        let s = state.clone();
        event(win.unchecked_ref(), ev_name, move |e| {
            let desired = event_detail(&e).and_then(|d| detail_bool(&d, "enabled"));
            toggle_convertible_craft_flight(&s, desired);
        })?;
    }

    // CustomEvent: webizen:warp-toggle
    event(win.unchecked_ref(), "webizen:warp-toggle", move |e| {
        let desired = event_detail(&e).and_then(|d| detail_bool(&d, "engaged"));
        toggle_warp_drive(desired);
    })?;

    // CustomEvent: webizen:hitch-toggle
    let s_hitch = state.clone();
    event(win.unchecked_ref(), "webizen:hitch-toggle", move |e| {
        let desired = event_detail(&e).and_then(|d| detail_bool(&d, "attached"));
        let (was_hitched, too_far, attached, rig) = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let was_hitched = br.vehicle.trailer.hitch_attached;
            let wants_attach = desired.unwrap_or(!was_hitched);
            let dist_to_trailer = if !br.vehicle.trailer_present {
                f64::INFINITY
            } else if br.vehicle.active {
                br.vehicle.hitch_distance_m()
            } else {
                let car_d = br.vehicle.hitch_distance_m();
                if current_mode() == MovementMode::WalkExplore {
                    let (pos, _, _, _) = super::super::locomotion::walker_pose();
                    let walk_d =
                        (pos[0] - br.vehicle.trailer.x).hypot(pos[2] - br.vehicle.trailer.z);
                    car_d.max(walk_d)
                } else {
                    car_d
                }
            };
            if !was_hitched && wants_attach && dist_to_trailer > super::vehicles::HITCH_PROXIMITY_MAX_M {
                return (false, true, false, br.vehicle.clone());
            }
            let attached = match desired {
                Some(v) => br.vehicle.set_hitch_attached(v),
                None => br.vehicle.toggle_hitch(),
            };
            if attached && br.vehicle.camp_deployed {
                br.vehicle.camp_deployed = false;
            }
            (was_hitched, false, attached, br.vehicle.clone())
        });
        super::vehicles::sync_controller_from_rig(&rig);
        if let Ok(mut w) = s_hitch.try_borrow_mut() {
            sync_vehicle_scene_placements(&mut w, &rig);
        }
        text(
            "native-world-status",
            if too_far || (!was_hitched && !attached) {
                "Move closer to camper hitch."
            } else if attached {
                "Camper trailer hitched — stabilizer jacks retracted (+4 cm clearance)."
            } else {
                "Camper trailer unhitched — stabilizer jacks lowered."
            },
        );
        publish_vehicle_state(&rig);
        super::vehicles::publish_vehicle_physics_telemetry();
    })?;

    // CustomEvent: webizen:headlights-toggle
    let s_lights = state.clone();
    event(win.unchecked_ref(), "webizen:headlights-toggle", move |e| {
        let desired = event_detail(&e)
            .and_then(|d| detail_bool(&d, "on").or_else(|| detail_bool(&d, "active")));
        let (on, rig) = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let on = match desired {
                Some(v) => {
                    br.vehicle.headlights_on = v;
                    v
                }
                None => br.vehicle.toggle_headlights(),
            };
            (on, br.vehicle.clone())
        });
        if let Ok(mut w) = s_lights.try_borrow_mut() {
            w.receipt["vehicle_headlights"] = json!({
                "on": on,
                "vehicle_id": rig.descriptor.id,
            });
        }
        text(
            "native-world-status",
            if on { "Headlights ON" } else { "Headlights OFF" },
        );
        publish_vehicle_state(&rig);
    })?;

    // CustomEvent: webizen:drive-camera-toggle
    let s = state.clone();
    event(win.unchecked_ref(), "webizen:drive-camera-toggle", move |e| {
        let explicit = event_detail(&e)
            .and_then(|d| detail_str(&d, "mode"))
            .and_then(|m| DriveCameraMode::parse_lossy(&m));
        let prev_pose = s
            .try_borrow()
            .ok()
            .filter(|w| !w.reduced)
            .and_then(|w| super::super::camera_director::capture_portal_pose(&w.portal));
        let (mode, rig) = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let _ = match explicit {
                Some(m) => {
                    br.vehicle.camera_mode = m;
                    m
                }
                None => br.vehicle.cycle_camera_mode(),
            };
            let rig = br.vehicle.clone();
            let mode = br.vehicle_camera.prepare_mode_cycle(&rig);
            (mode, rig)
        });
        text("native-world-status", &format!("Drive camera: {}.", mode.as_str()));
        if let Ok(mut w) = s.try_borrow_mut() {
            if let Some((from_eye, from_quat)) = prev_pose {
                super::super::camera_director::begin_mode_transition(
                    from_eye,
                    from_quat,
                    54.0,
                    crate::runtime::vehicle_camera::MODE_CYCLE_TRANSITION_MS as f32,
                );
            }
            sync_vehicle_scene_placements(&mut w, &rig);
            apply_vehicle_camera(&mut w, &rig);
        }
        publish_vehicle_state(&rig);
    })?;

    // CustomEvent: webizen:tour-stop
    let s = state.clone();
    event(win.unchecked_ref(), "webizen:tour-stop", move |e| {
        let Some(detail) = event_detail(&e) else {
            return;
        };
        if let (Some(x), Some(z)) = (detail_f64(&detail, "x"), detail_f64(&detail, "z")) {
            let custom_lbl = detail_str(&detail, "label").unwrap_or_else(|| "Selected station".into());
            let (from_x, from_z) = if current_mode() == MovementMode::WalkExplore {
                let (pos, _, _, _) = super::super::locomotion::walker_pose();
                (pos[0], pos[2])
            } else {
                s.try_borrow()
                    .map(|w| (w.camera.target[0] as f64, w.camera.target[2] as f64))
                    .unwrap_or((CAMPSITE_SPAWN_X, CAMPSITE_SPAWN_Z))
            };
            let region = PLAY_BRIDGE.with(|b| b.borrow().drive_region.clone());
            let (land_x, land_y, land_z, facing_yaw) = compute_safe_visit_landing(
                x,
                z,
                from_x,
                from_z,
                |px, pz| live_ground_at(px, pz, region.as_deref()),
                |px, pz, r| clamp_outside_camp_obstacles(px, pz, r),
            );
            let rig = PLAY_BRIDGE.with(|b| {
                let mut br = b.borrow_mut();
                if br.vehicle.active {
                    br.vehicle.teleport_to(land_x, land_z, facing_yaw, |px, pz| {
                        live_ground_at(px, pz, region.as_deref())
                    });
                    let rig = br.vehicle.clone();
                    br.vehicle_camera.snap_to_rig(&rig);
                    rig
                } else {
                    br.vehicle.clone()
                }
            });
            super::vehicles::sync_controller_from_rig(&rig);
            if let Ok(mut w) = s.try_borrow_mut() {
                if rig.active {
                    apply_vehicle_scene_placements(&mut w, &rig);
                    apply_vehicle_camera(&mut w, &rig);
                } else if current_mode() == MovementMode::WalkExplore {
                    super::super::locomotion::place_walker_at(
                        &mut w,
                        land_x,
                        land_y,
                        land_z,
                        facing_yaw as f32,
                        true,
                    );
                } else {
                    w.camera.target = [land_x as f32, (land_y + 1.5) as f32, land_z as f32];
                    w.goal.target = w.camera.target;
                    let _ = set_camera(&mut w);
                }
                let anim_s = PLAY_BRIDGE.with(|b| b.borrow().wildlife_clock_s);
                let _ = apply_player_explorer_placement(&mut w, &rig, anim_s);
                flush_resident_instances(&mut w);
                publish_ewm_state(&mut w);
            }
            publish_vehicle_state(&rig);
            text("native-world-status", &format!("Arrived at {custom_lbl}."));
            return;
        }
        let key = detail_str(&detail, "stop")
            .or_else(|| detail_str(&detail, "id"))
            .or_else(|| detail_str(&detail, "zone"))
            .unwrap_or_default();
        if let Some((x, z, yaw, label)) = resolve_place_coords(&key) {
            let slug = key.trim().trim_start_matches('#').to_ascii_lowercase();
            relocate_to_place(&s, x, z, yaw, label, Some(&slug), true);
        }
    })?;

    // CustomEvent: webizen:pedal-input
    event(win.unchecked_ref(), "webizen:pedal-input", move |e| {
        let Some(detail) = event_detail(&e) else {
            return;
        };
        PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            if let Some(t) = detail_f64(&detail, "throttle") {
                br.vehicle_pedal.throttle = t.clamp(0.0, 1.0);
            }
            if let Some(bk) = detail_f64(&detail, "brake") {
                br.vehicle_pedal.brake = bk.clamp(0.0, 1.0);
            }
            if let Some(st) = detail_f64(&detail, "steer") {
                br.vehicle_pedal.steer = st.clamp(-1.0, 1.0);
            }
            if let Some(hb) = detail_bool(&detail, "handbrake") {
                br.vehicle_pedal.handbrake = hb;
            }
        });
    })?;

    // CustomEvent: webizen:camp-deploy-toggle
    let s_camp = state.clone();
    event(win.unchecked_ref(), "webizen:camp-deploy-toggle", move |e| {
        let desired = event_detail(&e).and_then(|d| detail_bool(&d, "deployed"));
        let blocked_already = event_detail(&e)
            .and_then(|d| detail_str(&d, "blocked_reason"))
            .is_some();
        if blocked_already {
            return;
        }
        let (res, rig) = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let res = match desired {
                Some(v) => br.vehicle.set_camp_deployed(v),
                None => br.vehicle.toggle_camp_deploy(),
            };
            (res, br.vehicle.clone())
        });
        super::vehicles::sync_controller_from_rig(&rig);
        if let Ok(mut w) = s_camp.try_borrow_mut() {
            sync_vehicle_scene_placements(&mut w, &rig);
        }
        match res {
            Ok(deployed) => text(
                "native-world-status",
                if deployed {
                    "Camp deployed — Jayco beds extended & Starlink online"
                } else {
                    "Camp packed for travel — Jayco wound down & Starlink stowed"
                },
            ),
            Err(reason) => text("native-world-status", reason),
        }
        publish_vehicle_state(&rig);
        super::vehicles::publish_vehicle_physics_telemetry();
    })?;

    // CustomEvent: webizen:vehicle-recover
    event(win.unchecked_ref(), "webizen:vehicle-recover", move |_| {
        let rig = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let ground_y = live_ground_at(br.vehicle.x, br.vehicle.z, br.drive_region.as_deref());
            br.vehicle.recover_upright(ground_y);
            let rig = br.vehicle.clone();
            br.vehicle_camera.snap_to_rig(&rig);
            rig
        });
        super::vehicles::sync_controller_from_rig(&rig);
        publish_vehicle_state(&rig);
        super::vehicles::publish_vehicle_physics_telemetry();
    })?;

    // CustomEvent: webizen:rig-select (supports all 5 canonical vehicle-descriptor/v1 rigs)
    event(win.unchecked_ref(), "webizen:rig-select", move |e| {
        let Some(rig_id) = event_detail(&e).and_then(|d| detail_str(&d, "rig_id")) else {
            return;
        };
        let safe_id: String = rig_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        if safe_id.is_empty() {
            return;
        }
        spawn_local(async move {
            let url = format!("/data/ewm/vehicles/{safe_id}.q42.yaml");
            if let Ok(raw_val) = yaml_ld_file(&url, 128 * 1024).await {
                if let Ok(desc) = VehicleDescriptor::from_semantic_value(raw_val) {
                    let rig = PLAY_BRIDGE.with(|b| {
                        let mut br = b.borrow_mut();
                        br.vehicle.apply_descriptor(&desc);
                        let rig = br.vehicle.clone();
                        br.vehicle_camera = GtaChaseCamera::from_camera_spec(desc.camera.clone());
                        br.vehicle_camera.snap_to_rig(&rig);
                        rig
                    });
                    super::vehicles::sync_controller_from_rig(&rig);
                    text("native-world-status", &format!("Selected rig: {}.", desc.title));
                    publish_vehicle_state(&rig);
                    super::vehicles::publish_vehicle_physics_telemetry();
                }
            }
        });
    })?;
    Ok(())
}
