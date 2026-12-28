// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

use qualia_core_db::render::camera::{
    orbit_view_projection_hor_plus, CAMERA_TAN_HALF_FOV, DEFAULT_MIN_HORIZ_FOV_RAD,
};
use wasm_bindgen::JsValue;

use super::math::{invert_mat4, normalize_joystick, unproject};
use super::state::{current_mode, toggle_perspective, ENGINE};
use super::terrain::active_walk_bounds_and_height;
use super::types::{MovementMode, JOYSTICK_DEADZONE};

pub fn set_joystick_input(dx: f64, dy: f64, max_radius: f64) {
    let norm = normalize_joystick(dx, dy, max_radius, JOYSTICK_DEADZONE);
    ENGINE.with(|e| {
        e.borrow_mut().joystick = norm;
    });
}

pub fn clear_joystick_input() {
    ENGINE.with(|e| {
        e.borrow_mut().joystick = [0.0, 0.0];
    });
}

pub fn clear_all_inputs() {
    ENGINE.with(|e| {
        e.borrow_mut().clear_inputs();
    });
}

pub fn set_vertical_input(up: Option<bool>, down: Option<bool>) {
    ENGINE.with(|e| {
        let mut core = e.borrow_mut();
        if let Some(v) = up {
            core.keys_up = v;
        }
        if let Some(v) = down {
            core.keys_down = v;
        }
    });
}

pub fn apply_look_input(w: &mut super::super::World, dx: f32, dy: f32) -> Result<bool, JsValue> {
    let mode = current_mode();
    if matches!(mode, MovementMode::ObserveOrbit | MovementMode::DriveVehicle) {
        return Ok(false);
    }
    ENGINE.with(|e| {
        let mut core = e.borrow_mut();
        core.apply_look_delta(dx, dy);
        w.camera.yaw = core.yaw;
        w.camera.pitch = core.pitch;
        w.goal.yaw = core.yaw;
        w.goal.pitch = core.pitch;
    });
    super::super::set_camera(w)?;
    Ok(true)
}

pub fn apply_zoom_input(w: &mut super::super::World, dy: f32) -> Result<bool, JsValue> {
    let mode = current_mode();
    if matches!(mode, MovementMode::ObserveOrbit | MovementMode::DriveVehicle) {
        return Ok(false);
    }
    ENGINE.with(|e| {
        let mut core = e.borrow_mut();
        core.apply_zoom_delta(dy);
        let z = core.active_zoom();
        w.camera.zoom = z;
        w.goal.zoom = z;
    });
    super::super::set_camera(w)?;
    Ok(true)
}

/// Set a tap-to-walk target `(x, z)` clamped to the active catchment or GIS `DriveRegion` bounds,
/// and plan a 3D funnel-pulled route through `WORLD_PHYSICS.navmesh`.
pub fn set_walk_goal_world(x: f64, z: f64) {
    if !x.is_finite() || !z.is_finite() {
        return;
    }
    let (gy, min_x, max_x, min_z, max_z) = active_walk_bounds_and_height(x, z);
    let gx = x.clamp(min_x, max_x);
    let gz = z.clamp(min_z, max_z);
    let start_pos = ENGINE.with(|e| {
        let mut core = e.borrow_mut();
        core.walk_goal = Some([gx, gz]);
        [core.pos[0] as f32, core.pos[1] as f32, core.pos[2] as f32]
    });
    super::super::play::physics::plan_walk_goal_funnel(start_pos, [gx as f32, gy as f32, gz as f32]);
}

pub fn tap_terrain_at(
    w: &mut super::super::World,
    x: f32,
    y: f32,
    width: u32,
    height: u32,
) -> bool {
    if !matches!(
        current_mode(),
        MovementMode::WalkExplore | MovementMode::ObserveOrbit
    ) || width == 0
        || height == 0
    {
        return false;
    }
    // Primary ray from QualiaPortal's exact active Hor+ / 6-DOF view-projection matrix (`CAM-13`),
    // with fallback to orbit_view_projection_with_near.
    let portal_ray = w.portal.screen_ray(x, y, width, height);
    let ray_opt: Option<([f64; 3], [f64; 3])> = if portal_ray.len() == 6
        && portal_ray.iter().all(|v| v.is_finite())
    {
        let dx = portal_ray[3] as f64;
        let dy = portal_ray[4] as f64;
        let dz = portal_ray[5] as f64;
        let len = (dx * dx + dy * dy + dz * dz).sqrt();
        if len > 1e-6 && len.is_finite() {
            Some((
                [
                    portal_ray[0] as f64,
                    portal_ray[1] as f64,
                    portal_ray[2] as f64,
                ],
                [dx / len, dy / len, dz / len],
            ))
        } else {
            None
        }
    } else {
        None
    };

    let (p0, dir) = match ray_opt {
        Some(pair) => pair,
        None => {
            let aspect = width as f32 / height as f32;
            let vp = orbit_view_projection_hor_plus(
                w.camera.yaw,
                w.camera.pitch,
                w.camera.zoom,
                w.camera.target,
                aspect,
                0.05,
                25_000.0,
                CAMERA_TAN_HALF_FOV,
                DEFAULT_MIN_HORIZ_FOV_RAD,
            );
            let Some(inv) = invert_mat4(vp) else {
                return false;
            };
            let ndc_x = (x / width as f32) * 2.0 - 1.0;
            let ndc_y = 1.0 - (y / height as f32) * 2.0;
            let (Some(p_near), Some(p_far)) =
                (unproject(&inv, ndc_x, ndc_y, 0.0), unproject(&inv, ndc_x, ndc_y, 1.0))
            else {
                return false;
            };
            let d = [
                p_far[0] - p_near[0],
                p_far[1] - p_near[1],
                p_far[2] - p_near[2],
            ];
            let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if len < 1e-6 || !len.is_finite() {
                return false;
            }
            (p_near, [d[0] / len, d[1] / len, d[2] / len])
        }
    };

    // Ray-march out to 450.0 m in 0.75 m increments with 6-step binary bisection refinement
    // across both Cotter catchment and GIS `DriveRegion` heightfields (`B-09`, `CAM-13`).
    let mut prev_t = 0.5_f64;
    let (h0, ..) = active_walk_bounds_and_height(p0[0] + dir[0] * prev_t, p0[2] + dir[2] * prev_t);
    let mut prev_diff = (p0[1] + dir[1] * prev_t) - h0;
    for step in 1..=600 {
        let t = 0.5 + (step as f64) * 0.75;
        let wx = p0[0] + dir[0] * t;
        let wy = p0[1] + dir[1] * t;
        let wz = p0[2] + dir[2] * t;
        let (h, min_x, max_x, min_z, max_z) = active_walk_bounds_and_height(wx, wz);
        if wx < min_x || wx > max_x || wz < min_z || wz > max_z {
            if t > 8.0 {
                break;
            }
            continue;
        }
        let diff = wy - h;
        if diff <= 0.0 && prev_diff > 0.0 {
            let mut lo = prev_t;
            let mut hi = t;
            for _ in 0..6 {
                let mid = 0.5 * (lo + hi);
                let mx = p0[0] + dir[0] * mid;
                let my = p0[1] + dir[1] * mid;
                let mz = p0[2] + dir[2] * mid;
                let (mh, ..) = active_walk_bounds_and_height(mx, mz);
                if my - mh > 0.0 {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let ht = 0.5 * (lo + hi);
            let gx = (p0[0] + dir[0] * ht).clamp(min_x, max_x);
            let gz = (p0[2] + dir[2] * ht).clamp(min_z, max_z);
            set_walk_goal_world(gx, gz);
            return true;
        }
        prev_t = t;
        prev_diff = diff;
    }
    false
}

/// Integrator/ui: consume movement keys when in Walk/Fly or unhitched/play-mode Observe steer.
#[allow(dead_code)]
pub fn keydown(w: &mut super::super::World, key: &str) -> bool {
    keydown_mods(w, key, false, false)
}

pub fn keydown_mods(w: &mut super::super::World, key: &str, shift: bool, ctrl: bool) -> bool {
    if matches!(key, "v" | "V") && current_mode() != MovementMode::ObserveOrbit {
        toggle_perspective(w);
        return true;
    }
    if ENGINE.with(|e| e.borrow_mut().keydown(key, shift, ctrl)) {
        return true;
    }
    let play = w.play_mode;
    w.macros
        .as_mut()
        .map(|live| live.steer_keydown_mode(key, play))
        .unwrap_or(false)
}

pub fn keyup(w: &mut super::super::World, key: &str) -> bool {
    let consumed_core = ENGINE.with(|e| e.borrow_mut().keyup(key));
    let play = w.play_mode;
    let consumed_macros = w
        .macros
        .as_mut()
        .map(|live| live.steer_keyup_mode(key, play))
        .unwrap_or(false);
    consumed_core || consumed_macros
}
