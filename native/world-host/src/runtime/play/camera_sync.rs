//! Vehicle camera sync, CustomEvent detail helpers, vehicle activation, pedal flags, and pointer lock.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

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
    apply_vehicle_camera_dt(w, rig, 1.0 / 60.0);
}

pub(super) fn apply_vehicle_camera_dt(w: &mut World, rig: &VehicleRig, dt_s: f64) {
    let obstacles = active_camera_obstacles_3d();
    let frame = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        let throttle = combined_vehicle_input(br.vehicle_keys, br.vehicle_pedal).throttle;
        if let Some(region) = br.drive_region.clone() {
            br.vehicle_camera.step_for_rig_with_obstacles(
                rig,
                throttle,
                dt_s,
                &obstacles,
                |x, z| region.height(x, z),
            )
        } else {
            br.vehicle_camera.step_for_rig_with_obstacles(
                rig,
                throttle,
                dt_s,
                &obstacles,
                |x, z| live_ground_at(x, z, None),
            )
        }
    });
    w.camera.yaw = frame.pose.yaw;
    w.camera.pitch = frame.pose.pitch;
    w.camera.zoom = frame.pose.zoom;
    w.camera.target = frame.pose.target;
    w.goal = w.camera.clone();
    // Wire live speed-reactive Hor+ FOV (`54..68 deg`, `WP-30`), 6-DOF rigid cockpit/bonnet pose
    // (`CAM-08`), and smooth `SE(3)` `CameraDirector` SLERP transitions (`WP-42`)!
    w.portal.set_camera_fov(frame.fov_deg);
    if let Some((eye, quat)) = frame.pose_6dof {
        super::super::camera_director::apply_pose_with_transition(
            &mut w.portal,
            w.last_frame,
            eye,
            quat,
            frame.fov_deg,
            0.04,
            w.reduced,
        );
    } else {
        let _ = set_camera(w);
        if super::super::camera_director::is_transition_active() {
            let (eye, quat) = super::super::camera_director::orbit_camera_to_pose_6dof(
                w.camera.target,
                w.camera.yaw,
                w.camera.pitch,
                w.camera.zoom,
            );
            super::super::camera_director::apply_pose_with_transition(
                &mut w.portal,
                w.last_frame,
                eye,
                quat,
                frame.fov_deg,
                0.04,
                w.reduced,
            );
        }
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
    let (now_active, rig_snapshot) = PLAY_BRIDGE.with(|b| {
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
        let rig_snap = br.vehicle.clone();
        if active_now {
            br.vehicle_camera.snap_to_rig(&rig_snap);
        }
        (active_now, rig_snap)
    });

    if let Ok(mut w) = state.try_borrow_mut() {
        if !w.reduced {
            if let Some((from_eye, from_quat)) =
                super::super::camera_director::capture_portal_pose(&w.portal)
            {
                super::super::camera_director::begin_mode_transition(
                    from_eye,
                    from_quat,
                    45.0,
                    crate::runtime::vehicle_camera::VEHICLE_ENTER_EXIT_TRANSITION_MS as f32,
                );
            }
        }
        if now_active {
            if super::super::locomotion::current_mode() != MovementMode::ObserveOrbit {
                let _ = super::super::locomotion::set_mode(&mut w, MovementMode::ObserveOrbit);
            }
            apply_vehicle_camera(&mut w, &rig_snapshot);
            let anim_s = PLAY_BRIDGE.with(|b| b.borrow().wildlife_clock_s);
            if apply_player_explorer_placement(&mut w, &rig_snapshot, anim_s) {
                flush_resident_instances(&mut w);
            }
            text(
                "native-world-status",
                "Driving VW Passat B7. WASD/Arrows drive, Space handbrake, H hitch camper, K deploy camp, C camera, F step out.",
            );
        } else {
            // Step out right beside the driver-side door into 3rd-person walk mode!
            let right_x = rig_snapshot.yaw.cos();
            let right_z = -rig_snapshot.yaw.sin();
            let exit_x = rig_snapshot.x + right_x * 1.95;
            let exit_z = rig_snapshot.z + right_z * 1.95;
            let exit_y = drive_region_terrain_at(exit_x, exit_z)
                .map(|(h, ..)| h)
                .unwrap_or_else(|| live_ground_at(exit_x, exit_z, None));
            super::super::locomotion::place_walker_at(
                &mut w,
                exit_x,
                exit_y,
                exit_z,
                rig_snapshot.yaw as f32,
                true,
            );
            let anim_s = PLAY_BRIDGE.with(|b| b.borrow().wildlife_clock_s);
            if apply_player_explorer_placement(&mut w, &rig_snapshot, anim_s) {
                flush_resident_instances(&mut w);
            }
            text(
                "native-world-status",
                "Stepped out on foot. WASD walk, Shift run, E interact/inspect, Q wave, V 1st/3rd person, F re-enter car.",
            );
        }
        publish_vehicle_state(&rig_snapshot);
        publish_ewm_state(&mut w);
    } else {
        publish_vehicle_state(&rig_snapshot);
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


