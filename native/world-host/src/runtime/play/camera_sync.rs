// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Vehicle camera sync (zero-lag chassis-parented Cockpit/Bonnet, Hor+ FOV, real `dt_s`),
//! Dismount Anywhere persistence + `on_vehicle_exit` IK reset hook, and `__webizenSetCameraMode`.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(crate) fn drive_position() -> [f64; 2] {
    PLAY_BRIDGE.with(|bridge| {
        let bridge = bridge.borrow();
        [bridge.vehicle.x, bridge.vehicle.z]
    })
}

pub(super) fn apply_vehicle_camera(w: &mut World, rig: &VehicleRig) {
    let real_dt = super::super::camera_director::last_frame_dt_s();
    apply_vehicle_camera_dt(w, rig, real_dt);
}

pub(super) fn apply_vehicle_camera_dt(w: &mut World, rig: &VehicleRig, dt_s: f64) {
    let eff_dt = if dt_s.is_finite() && dt_s > 0.001 {
        dt_s.clamp(0.001, 0.1)
    } else {
        super::super::camera_director::last_frame_dt_s()
    };
    let obstacles = active_camera_obstacles_3d();
    // Pass `&[]` obstacles to `GtaChaseCamera` so `CameraDirector::resolve_spring_arm_once`
    // is the SINGLE authoritative 5-ray occlusion solver (zero legacy double occlusion!).
    let (frame, orbit_yaw_off, orbit_pitch_off, region_opt) = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        let throttle = combined_vehicle_input(br.vehicle_keys, br.vehicle_pedal).throttle;
        let region_opt = br.drive_region.clone();
        let frame = if let Some(region) = region_opt.clone() {
            br.vehicle_camera.step_for_rig_with_obstacles(
                rig,
                throttle,
                eff_dt,
                &[],
                |x, z| region.height(x, z),
            )
        } else {
            br.vehicle_camera.step_for_rig_with_obstacles(
                rig,
                throttle,
                eff_dt,
                &[],
                |x, z| live_ground_at(x, z, None),
            )
        };
        (
            frame,
            frame.orbit_yaw_offset_rad,
            frame.orbit_pitch_offset_rad,
            region_opt,
        )
    });

    let (vw, vh) = super::super::camera_director::canvas_viewport_dims(&w.canvas);
    let (hor_plus_fov, _) =
        super::super::camera_director::resolve_hor_plus_fov(vw, vh, frame.fov_deg);

    w.camera.yaw = frame.pose.yaw;
    w.camera.pitch = frame.pose.pitch;
    w.camera.zoom = frame.pose.zoom;
    w.camera.target = frame.pose.target;
    w.goal = w.camera.clone();

    let dir_mode = match rig.camera_mode {
        DriveCameraMode::ChaseFollow => super::super::camera_director::CameraMode::VehicleChase,
        DriveCameraMode::WideTowChase => super::super::camera_director::CameraMode::VehicleWideTow,
        DriveCameraMode::BonnetHood => super::super::camera_director::CameraMode::VehicleBonnetHood,
        DriveCameraMode::CockpitDriver => {
            super::super::camera_director::CameraMode::VehicleCockpitDriver
        }
    };

    // Rigid zero-lag chassis-parented 6-DOF pose in CockpitDriver & BonnetHood (`0.0 m` lag @ 100 km/h, `±115°` head-look).
    if matches!(
        rig.camera_mode,
        DriveCameraMode::CockpitDriver | DriveCameraMode::BonnetHood
    ) {
        let mount = if rig.camera_mode == DriveCameraMode::CockpitDriver {
            [0.36_f64, 1.18, -0.22]
        } else {
            [0.0_f64, 1.06, 1.15]
        };
        let (eye, quat, lag_m) =
            super::super::camera_director::evaluate_chassis_parented_vehicle_pose(
                [rig.x, rig.y, rig.z],
                rig.yaw,
                rig.pitch_rad,
                rig.roll_rad,
                mount,
                orbit_yaw_off,
                orbit_pitch_off,
            );
        let _ = super::super::camera_director::commit_frame_pose_global(
            &mut w.portal,
            w.last_frame,
            super::super::camera_director::CameraPoseCommit {
                mode: dir_mode,
                eye,
                quat,
                orbit_target: None,
                force_6dof: true,
                yaw: rig.yaw as f32,
                pitch: rig.pitch_rad as f32,
                zoom: 0.0,
                fov_y_deg: hor_plus_fov,
                viewport_w: vw,
                viewport_h: vh,
                near_m: 0.04,
                far_m: 250_000.0,
                occluded: false,
                hit_rays: 0,
                pitch_whip_rad: 0.0,
                cockpit_lag_m: lag_m,
                eye_pivot_offset_m: 0.0,
            },
            w.reduced,
        );
    } else {
        // Exterior `VehicleChase` / `VehicleWideTow`: single 5-ray `CameraDirector` spring arm!
        let arm = super::super::camera_director::resolve_spring_arm_once(
            w.camera.target,
            w.camera.yaw,
            w.camera.pitch,
            w.camera.zoom,
            0.55,
            w.reduced,
            &obstacles,
            |orig, ray_dir, max_t| {
                super::physics::raycast_world_bvh(orig, ray_dir, max_t).map(|(_, toi, _)| toi)
            },
            |gx, gz| live_ground_at(gx, gz, region_opt.as_deref()),
        );
        w.camera.zoom = arm.distance_m;
        w.goal.zoom = arm.distance_m;
        let (eye, quat) = super::super::camera_director::orbit_camera_to_pose_6dof(
            w.camera.target,
            w.camera.yaw,
            w.camera.pitch,
            arm.distance_m,
        );
        let _ = super::super::camera_director::commit_frame_pose_global(
            &mut w.portal,
            w.last_frame,
            super::super::camera_director::CameraPoseCommit {
                mode: dir_mode,
                eye,
                quat,
                orbit_target: Some(w.camera.target),
                force_6dof: true,
                yaw: w.camera.yaw,
                pitch: w.camera.pitch,
                zoom: arm.distance_m,
                fov_y_deg: hor_plus_fov,
                viewport_w: vw,
                viewport_h: vh,
                near_m: 0.05,
                far_m: 250_000.0,
                occluded: arm.occluded,
                hit_rays: arm.hit_ray_count,
                pitch_whip_rad: arm.pitch_whip_rad,
                cockpit_lag_m: 0.0,
                eye_pivot_offset_m: arm.distance_m,
            },
            w.reduced,
        );
    }
}

pub(super) fn is_editable_target(target: Option<web_sys::EventTarget>) -> bool {
    let Some(el) = target.and_then(|t| t.dyn_into::<Element>().ok()) else {
        return false;
    };
    let tag = el.tag_name();
    tag.eq_ignore_ascii_case("INPUT")
        || tag.eq_ignore_ascii_case("SELECT")
        || tag.eq_ignore_ascii_case("TEXTAREA")
        || el.has_attribute("contenteditable")
}

pub(super) fn event_detail(e: &Event) -> Option<JsValue> {
    let val = js_sys::Reflect::get(e.as_ref(), &"detail".into()).ok()?;
    if val.is_undefined() || val.is_null() {
        None
    } else {
        Some(val)
    }
}

pub(super) fn detail_bool(detail: &JsValue, key: &str) -> Option<bool> {
    if let Some(b) = detail.as_bool() {
        return Some(b);
    }
    js_sys::Reflect::get(detail, &key.into())
        .ok()
        .and_then(|v| v.as_bool())
}

pub(super) fn detail_f64(detail: &JsValue, key: &str) -> Option<f64> {
    js_sys::Reflect::get(detail, &key.into())
        .ok()
        .and_then(|v| v.as_f64())
        .filter(|v| v.is_finite())
}

pub(super) fn detail_str(detail: &JsValue, key: &str) -> Option<String> {
    if let Some(s) = detail.as_string() {
        return Some(s);
    }
    js_sys::Reflect::get(detail, &key.into())
        .ok()
        .and_then(|v| v.as_string())
}

pub(super) fn set_vehicle_active(state: &Shared, desired: Option<bool>) {
    let (now_active, rig_snapshot, region_opt) = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        match desired {
            Some(true) => br.vehicle.enter(),
            Some(false) => {
                br.vehicle.exit();
                br.vehicle.speed_mps = 0.0;
                br.vehicle.vx = 0.0;
                br.vehicle.vz = 0.0;
                br.vehicle.trailer.speed_mps = 0.0;
                br.vehicle.gear = Gear::Park;
                br.vehicle_keys = VehicleKeyState::default();
                br.vehicle_pedal = VehicleInput::default();
            }
            None => {
                let active = br.vehicle.toggle_active();
                if !active {
                    br.vehicle.speed_mps = 0.0;
                    br.vehicle.vx = 0.0;
                    br.vehicle.vz = 0.0;
                    br.vehicle.trailer.speed_mps = 0.0;
                    br.vehicle.gear = Gear::Park;
                    br.vehicle_keys = VehicleKeyState::default();
                    br.vehicle_pedal = VehicleInput::default();
                }
            }
        }
        let active_now = br.vehicle.active;
        if active_now
            && super::super::locomotion::current_regime() == ScaleRegime::LocalEnu
        {
            let gy = live_ground_at(br.vehicle.x, br.vehicle.z, br.drive_region.as_deref());
            let target_y = gy + br.vehicle.suspension.rest_length * 0.72;
            if (br.vehicle.y - target_y).abs() > 0.8 || br.vehicle.y < gy {
                br.vehicle.y = target_y;
            }
            if br.vehicle.wheels.contact_y.iter().all(|&cy| cy.abs() < 0.05) {
                br.vehicle.wheels.contact_y = [gy; 4];
            }
        }
        let rig_snap = br.vehicle.clone();
        if active_now {
            br.vehicle_camera.snap_to_rig(&rig_snap);
        }
        (active_now, rig_snap, br.drive_region.clone())
    });

    super::vehicles::sync_controller_from_rig(&rig_snapshot);

    if let Ok(mut w) = state.try_borrow_mut() {
        let (vw, vh) = super::super::camera_director::canvas_viewport_dims(&w.canvas);
        let (fov_y, _) = super::super::camera_director::resolve_hor_plus_fov(vw, vh, 45.0);
        if !w.reduced {
            if let Some((from_eye, from_quat)) =
                super::super::camera_director::capture_portal_pose(&w.portal)
            {
                super::super::camera_director::begin_mode_transition(
                    from_eye,
                    from_quat,
                    fov_y,
                    crate::runtime::vehicle_camera::VEHICLE_ENTER_EXIT_TRANSITION_MS as f32,
                );
            }
        }
        if now_active {
            if super::super::locomotion::current_mode() != MovementMode::ObserveOrbit {
                let _ = super::super::locomotion::set_mode(&mut w, MovementMode::ObserveOrbit);
            }
            w.receipt["movement_mode"] = json!("drive");
            if let Some(loc) = w.receipt.get_mut("locomotion").and_then(Value::as_object_mut) {
                loc.insert("mode".to_string(), json!("drive"));
            } else {
                w.receipt["locomotion"] = json!({ "mode": "drive" });
            }
            apply_vehicle_camera(&mut w, &rig_snapshot);
            let _ = apply_vehicle_scene_placements(&mut w, &rig_snapshot);
            let anim_s = PLAY_BRIDGE.with(|b| b.borrow().wildlife_clock_s);
            let _ = apply_player_explorer_placement(&mut w, &rig_snapshot, anim_s);
            flush_resident_instances(&mut w);
            text(
                "native-world-status",
                "Driving vehicle. WASD/Arrows drive, Space handbrake, H hitch trailer, K deploy camp, C camera, E/F step out anywhere.",
            );
        } else {
            // Dismount Anywhere (`REQ-SIM-02`): persist exact 3D parked pose & emit `on_vehicle_exit` IK reset hook!
            let min_dry = super::super::vehicle::CATCHMENT_WATER_LEVEL_M + 0.15;
            let exit_ev = super::vehicles::with_vehicle_ctrl_mut(|ctrl| {
                ctrl.dismount_anywhere(min_dry, |px, pz| {
                    drive_region_terrain_at(px, pz)
                        .map(|(h, ..)| h)
                        .unwrap_or_else(|| live_ground_at(px, pz, region_opt.as_deref()))
                })
            });
            super::super::locomotion::place_walker_at(
                &mut w,
                exit_ev.walker_exit_pos[0],
                exit_ev.walker_exit_pos[1],
                exit_ev.walker_exit_pos[2],
                exit_ev.walker_exit_yaw,
                true,
            );
            let anim_s = PLAY_BRIDGE.with(|b| b.borrow().wildlife_clock_s);
            if apply_player_explorer_placement(&mut w, &rig_snapshot, anim_s) {
                flush_resident_instances(&mut w);
            }
            text(
                "native-world-status",
                "Parked & stepped out on foot. Vehicle remains parked here; press F near vehicle to re-enter.",
            );
        }
        publish_vehicle_state(&rig_snapshot);
        super::vehicles::publish_vehicle_physics_telemetry();
        publish_ewm_state(&mut w);
    } else {
        publish_vehicle_state(&rig_snapshot);
        super::vehicles::publish_vehicle_physics_telemetry();
    }
    #[cfg(target_arch = "wasm32")]
    super::super::explorer_ui::sync_focus_state(now_active);
}

pub(super) fn match_drive_pedal_key(code: &str, key: &str) -> Option<&'static str> {
    match code {
        "KeyW" | "ArrowUp" => return Some("throttle"),
        "KeyS" | "ArrowDown" => return Some("brake"),
        "KeyA" | "ArrowLeft" => return Some("left"),
        "KeyD" | "ArrowRight" => return Some("right"),
        "Space" => return Some("handbrake"),
        _ => {}
    }
    match key {
        "w" | "W" | "ArrowUp" => Some("throttle"),
        "s" | "S" | "ArrowDown" => Some("brake"),
        "a" | "A" | "ArrowLeft" => Some("left"),
        "d" | "D" | "ArrowRight" => Some("right"),
        " " => Some("handbrake"),
        _ => None,
    }
}

pub(super) fn set_drive_pedal_flag(action: &str, pressed: bool) {
    PLAY_BRIDGE.with(|b| {
        let keys = &mut b.borrow_mut().vehicle_keys;
        match action {
            "throttle" => keys.throttle = pressed,
            "brake" => keys.brake = pressed,
            "left" => keys.left = pressed,
            "right" => keys.right = pressed,
            "handbrake" => keys.handbrake = pressed,
            _ => {}
        }
    });
}

pub(super) fn safe_toggle_pointer_lock(canvas: &Element) {
    let d = doc();
    if d.pointer_lock_element().is_some() {
        d.exit_pointer_lock();
        text("native-world-status", "Mouse cursor released.");
        return;
    }
    let connected = js_sys::Reflect::get(canvas, &"isConnected".into())
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let has_focus = js_sys::Reflect::get(&d, &"hasFocus".into())
        .ok()
        .and_then(|v| v.dyn_into::<js_sys::Function>().ok())
        .and_then(|f| f.call0(&d).ok())
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    if !connected || !has_focus {
        text(
            "native-world-status",
            "Click the 3D viewport first to enable Mouse Free-Look.",
        );
        return;
    }
    let req_fn = js_sys::Reflect::get(canvas, &"requestPointerLock".into())
        .ok()
        .and_then(|v| v.dyn_into::<js_sys::Function>().ok());
    let Some(req_fn) = req_fn else {
        text(
            "native-world-status",
            "Mouse Free-Look unavailable — drag on the viewport to look around.",
        );
        return;
    };
    match req_fn.call0(canvas) {
        Ok(ret) => {
            if let Ok(promise) = ret.dyn_into::<js_sys::Promise>() {
                wasm_bindgen_futures::spawn_local(async move {
                    let res = wasm_bindgen_futures::JsFuture::from(promise).await;
                    if res.is_ok() && doc().pointer_lock_element().is_some() {
                        text(
                            "native-world-status",
                            "Mouse Free-Look locked — move mouse to look smoothly; press M or Esc to release cursor.",
                        );
                    } else {
                        text(
                            "native-world-status",
                            "Mouse Free-Look unavailable — drag on the viewport to look around.",
                        );
                    }
                });
            } else if doc().pointer_lock_element().is_some() {
                text(
                    "native-world-status",
                    "Mouse Free-Look locked — move mouse to look smoothly; press M or Esc to release cursor.",
                );
            } else {
                text(
                    "native-world-status",
                    "Mouse Free-Look unavailable — drag on the viewport to look around.",
                );
            }
        }
        Err(_) => {
            text(
                "native-world-status",
                "Mouse Free-Look unavailable — drag on the viewport to look around.",
            );
        }
    }
}
