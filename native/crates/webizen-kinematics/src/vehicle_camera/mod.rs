//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! GTA-Style Critically-Damped Chase & Touring Rig Camera (`OW-04`).
//!
//! Pure-Rust, deterministic camera controller compatible with `world-host`'s orbit camera
//! convention (`forward_xz(yaw) = [-sin(yaw), -cos(yaw)]`, eye behind target along
//! `[+sin(yaw), +cos(yaw)]`) supporting:
//! - Four modes: `ChaseFollow`, `WideTowChase`, `BonnetHood`, and `CockpitDriver`.
//! - Exact closed-form critically-damped spring tracking (unconditionally stable, zero overshoot).
//! - Speed-reactive vertical FOV (`fov_min_deg..=fov_max_deg`, default `54.0..=68.0` deg).
//! - Smooth turn look-ahead yaw lead proportional to steering angle and longitudinal velocity.
//! - Manual mouse-orbit yaw/pitch look-around with `2.2 s` auto-recenter when accelerating forward.
//! - Terrain height sampling & ground clearance clamping so the camera never clips below ground.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

pub mod chase;
pub mod collision;

#[cfg(test)]
mod tests;

pub use chase::GtaChaseCamera;

use crate::vehicle::{
    forward_xz, right_xz, wrap_angle, DriveCameraMode, DriveCameraPose, VehicleRig,
};

/// Default minimum vertical clearance above terrain at the exterior chase camera eye (metres).
pub const DEFAULT_MIN_GROUND_CLEARANCE_M: f64 = 0.52;
/// Maximum head-look yaw angle inside CockpitDriver / BonnetHood (`±115 deg` in radians).
pub const MAX_COCKPIT_HEAD_YAW_RAD: f64 = 2.007_128_6;
/// Maximum head-look pitch angle inside CockpitDriver / BonnetHood (`±45 deg` in radians).
pub const MAX_COCKPIT_HEAD_PITCH_RAD: f64 = 0.785_398_2;
/// Maximum bounded G-force head compliance inside CockpitDriver (`±3.5 cm`).
pub const MAX_G_FORCE_COMPLIANCE_M: f64 = 0.035;
/// Smooth `camera_director` blend duration on `C`-key drive camera mode cycle (`ms`, `WP-42`).
pub const MODE_CYCLE_TRANSITION_MS: f64 = 320.0;
/// Smooth `camera_director` blend duration on `F`-key vehicle enter/exit (`ms`, `WP-42`).
pub const VEHICLE_ENTER_EXIT_TRANSITION_MS: f64 = 420.0;
/// Maximum turn look-ahead yaw lead (radians, ~16 degrees).
pub const MAX_LOOK_AHEAD_YAW_RAD: f64 = 0.28;
/// Default auto-recenter delay after manual mouse orbit (seconds).
pub const DEFAULT_AUTO_RECENTER_S: f64 = 2.2;

/// Human-readable HUD label for a `DriveCameraMode` (`"Chase"`, `"Wide Tow"`, `"Bonnet"`, `"Cockpit"`).
#[inline]
pub const fn display_label(mode: DriveCameraMode) -> &'static str {
    mode.display_label()
}

/// Exact analytical critically-damped spring step (`zeta = 1.0`, angular frequency `omega > 0`).
/// Unconditionally stable for any `dt > 0`, smooth C1 convergence, zero overshoot from rest.
#[inline]
pub fn spring_critically_damped(
    current: f64,
    velocity: f64,
    target: f64,
    omega: f64,
    dt: f64,
) -> (f64, f64) {
    if !dt.is_finite() || dt <= 0.0 || !omega.is_finite() || omega <= 0.0 {
        return (current, velocity);
    }
    let x0 = current - target;
    let e = (-omega * dt).exp();
    let c2 = velocity + omega * x0;
    let next_pos = target + (x0 + c2 * dt) * e;
    let next_vel = (velocity - omega * c2 * dt) * e;
    (next_pos, next_vel)
}

/// Critically-damped spring on a wrapped radian angle (`-PI..=PI`).
#[inline]
pub fn spring_critically_damped_angle(
    current: f64,
    velocity: f64,
    target: f64,
    omega: f64,
    dt: f64,
) -> (f64, f64) {
    let diff = wrap_angle(current - target);
    let (next_rel, next_vel) = spring_critically_damped(diff, velocity, 0.0, omega, dt);
    (wrap_angle(target + next_rel), next_vel)
}

/// Vehicle kinematic snapshot consumed by `GtaChaseCamera::step_snapshot`.
#[derive(Clone, Copy, Debug)]
pub struct ChaseTargetSnapshot {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub pitch_rad: f64,
    pub roll_rad: f64,
    pub speed_mps: f64,
    pub top_speed_kmh: f64,
    pub steer_rad: f64,
    pub throttle: f64,
    pub mode: DriveCameraMode,
    pub trailer_attached: bool,
    pub trailer_x: f64,
    pub trailer_z: f64,
}

impl ChaseTargetSnapshot {
    pub fn from_rig(rig: &VehicleRig, throttle: f64) -> Self {
        Self {
            x: rig.x,
            y: rig.y,
            z: rig.z,
            yaw: rig.yaw,
            pitch_rad: rig.pitch_rad,
            roll_rad: rig.roll_rad,
            speed_mps: rig.speed_mps,
            top_speed_kmh: rig.descriptor.tow_vehicle.top_speed_kmh,
            steer_rad: rig.steer_rad,
            throttle,
            mode: rig.camera_mode,
            trailer_attached: rig.trailer_present && rig.trailer.hitch_attached,
            trailer_x: rig.trailer.x,
            trailer_z: rig.trailer.z,
        }
    }
}

/// Transform a chassis-local offset `(local_right, local_up, local_fwd)` into world ENU metres,
/// rotating by instantaneous chassis `yaw`, `pitch_rad` (positive nose-up), and `roll_rad`
/// (positive right-side-down).
#[inline]
pub fn chassis_local_to_world(
    snap: &ChaseTargetSnapshot,
    local_right: f64,
    local_up: f64,
    local_fwd: f64,
) -> [f64; 3] {
    let (fx, fz) = forward_xz(snap.yaw);
    let (rx, rz) = right_xz(snap.yaw);
    let (sr, cr) = snap.roll_rad.sin_cos();
    let (sp, cp) = snap.pitch_rad.sin_cos();
    let x1 = local_right * cr + local_up * sr;
    let y1 = local_up * cr - local_right * sr;
    let fwd2 = local_fwd * cp - y1 * sp;
    let up2 = local_fwd * sp + y1 * cp;
    [
        snap.x + fx * fwd2 + rx * x1,
        snap.y + up2,
        snap.z + fz * fwd2 + rz * x1,
    ]
}

/// Resolved per-frame camera pose, FOV, optional 6-DOF pose, world eye position, and diagnostics.
#[derive(Clone, Copy, Debug)]
pub struct ChaseCameraFrame {
    pub pose: DriveCameraPose,
    pub fov_deg: f32,
    pub pose_6dof: Option<([f32; 3], [f32; 4])>,
    pub eye_position: [f64; 3],
    pub look_ahead_yaw_rad: f64,
    pub orbit_yaw_offset_rad: f64,
    pub orbit_pitch_offset_rad: f64,
    pub ground_clamped: bool,
}

/// World-space eye position matching `world-host/src/policy.rs` (`Camera::place`).
#[inline]
pub fn orbit_eye_position(target: [f64; 3], yaw: f64, pitch: f64, distance: f64) -> [f64; 3] {
    let horiz = distance * pitch.cos();
    [
        target[0] + horiz * yaw.sin(),
        target[1] + distance * pitch.sin(),
        target[2] + horiz * yaw.cos(),
    ]
}
