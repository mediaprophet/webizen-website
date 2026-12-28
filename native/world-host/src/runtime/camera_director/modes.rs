// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unified camera mode solvers: non-ratcheting orbit (`0.25 m .. 400,000 km`),
//! true `0 m` eye-pivot 1st-person (`±88°` pitch), zero-lag chassis-parented Cockpit/Bonnet
//! (`±115°` head-look), and bounding-sphere specimen framing (`REQ-SIM-03`).

use serde::Serialize;
use webizen_kinematics::camera_boundary::pose_6dof_quat_from_yaw_pitch_roll;

use super::se3_slerp::{compute_horizontal_fov_deg, orbit_camera_to_pose_6dof, wrap_angle_pi_f32};

/// Minimum orbit zoom distance (metres, close-up botanical / specimen macro).
pub const ORBIT_ZOOM_MIN_M: f32 = 0.25;
/// Maximum orbit zoom distance (`400,000 km` = past Earth-Moon distance, `REQ-SIM-03`).
pub const ORBIT_ZOOM_MAX_M: f32 = 400_000_000.0;
/// Full `±88°` first-person vertical pitch limit (`1.5358897 rad`).
pub const FIRST_PERSON_MAX_PITCH_RAD: f32 = 1.535_889_7;
/// Maximum cockpit / bonnet head-look yaw (`±115°`).
pub const COCKPIT_HEAD_LOOK_MAX_YAW_RAD: f32 = 2.007_128_6;
/// Maximum cockpit / bonnet head-look pitch (`±45°`).
pub const COCKPIT_HEAD_LOOK_MAX_PITCH_RAD: f32 = 0.785_398_2;
/// Canonical human eye heights above foot elevation (`standing`, `crouching`, `sitting`).
pub const EYE_HEIGHT_STANDING_M: f64 = 1.65;
pub const EYE_HEIGHT_CROUCH_M: f64 = 1.05;
pub const EYE_HEIGHT_SITTING_M: f64 = 0.85;

/// Authoritative single-owner camera mode managed by `CameraDirector`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize)]
pub enum CameraMode {
    #[default]
    ObserveOrbit,
    FirstPersonWalk,
    ThirdPersonShoulder,
    VehicleChase,
    VehicleWideTow,
    VehicleBonnetHood,
    VehicleCockpitDriver,
    SpecimenInspect,
    Flight6Dof,
}

impl CameraMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            CameraMode::ObserveOrbit => "observe-orbit",
            CameraMode::FirstPersonWalk => "first-person-walk",
            CameraMode::ThirdPersonShoulder => "third-person-shoulder",
            CameraMode::VehicleChase => "vehicle-chase",
            CameraMode::VehicleWideTow => "vehicle-wide-tow",
            CameraMode::VehicleBonnetHood => "vehicle-bonnet-hood",
            CameraMode::VehicleCockpitDriver => "vehicle-cockpit-driver",
            CameraMode::SpecimenInspect => "specimen-inspect",
            CameraMode::Flight6Dof => "flight-6dof",
        }
    }

    pub fn parse_lossy(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "observe" | "orbit" | "observe-orbit" => Some(Self::ObserveOrbit),
            "first-person" | "first-person-walk" | "fp" | "1st" => Some(Self::FirstPersonWalk),
            "third-person" | "third-person-shoulder" | "shoulder" | "3rd" => {
                Some(Self::ThirdPersonShoulder)
            }
            "chase" | "vehicle-chase" => Some(Self::VehicleChase),
            "wide" | "wide-tow" | "vehicle-wide-tow" => Some(Self::VehicleWideTow),
            "bonnet" | "hood" | "vehicle-bonnet-hood" => Some(Self::VehicleBonnetHood),
            "cockpit" | "driver" | "vehicle-cockpit-driver" => Some(Self::VehicleCockpitDriver),
            "specimen" | "inspect" | "specimen-inspect" => Some(Self::SpecimenInspect),
            "flight" | "fly" | "flight-6dof" => Some(Self::Flight6Dof),
            _ => None,
        }
    }
}

/// Non-ratcheting yaw-aligned orbit pan (`REQ-SIM-03`): moves `target` strictly along the
/// horizontal camera-right & camera-forward-projected XZ plane with ZERO vertical Y drift.
#[inline]
pub fn compute_yaw_aligned_orbit_pan(
    target: [f32; 3],
    yaw: f32,
    zoom: f32,
    dx_px: f32,
    dy_px: f32,
) -> [f32; 3] {
    if !dx_px.is_finite() || !dy_px.is_finite() {
        return target;
    }
    let y = wrap_angle_pi_f32(yaw);
    let (sin_y, cos_y) = y.sin_cos();
    let d = zoom.clamp(ORBIT_ZOOM_MIN_M, ORBIT_ZOOM_MAX_M);
    let scale = (d * 0.00145).max(0.002);
    // Horizontal camera right = [cos(yaw), 0, -sin(yaw)], camera forward XZ = [-sin(yaw), 0, -cos(yaw)].
    let px = (-dx_px * cos_y - dy_px * sin_y) * scale;
    let pz = (dx_px * sin_y - dy_px * cos_y) * scale;
    [target[0] + px, target[1], target[2] + pz]
}

/// Clamps orbit zoom smoothly across `[0.25 m, 400,000 km]`.
#[inline]
pub fn apply_orbit_zoom(current_zoom: f32, dy_wheel: f32) -> f32 {
    if !dy_wheel.is_finite() {
        return current_zoom.clamp(ORBIT_ZOOM_MIN_M, ORBIT_ZOOM_MAX_M);
    }
    let factor = (dy_wheel * 0.0012).exp();
    (current_zoom * factor).clamp(ORBIT_ZOOM_MIN_M, ORBIT_ZOOM_MAX_M)
}

/// Computes an exact `0.0 m` eye-pivot 1st-person 6-DOF pose (`eye_xyz`, `quat_xyzw`) with full `±88°` pitch.
#[inline]
pub fn evaluate_first_person_pose(
    foot_pos: [f64; 3],
    eye_height_m: f64,
    yaw: f32,
    pitch: f32,
) -> ([f32; 3], [f32; 4], f32) {
    let clamped_yaw = wrap_angle_pi_f32(yaw);
    let clamped_pitch = pitch.clamp(-FIRST_PERSON_MAX_PITCH_RAD, FIRST_PERSON_MAX_PITCH_RAD);
    let eye = [
        foot_pos[0] as f32,
        (foot_pos[1] + eye_height_m) as f32,
        foot_pos[2] as f32,
    ];
    let quat = pose_6dof_quat_from_yaw_pitch_roll(clamped_yaw, clamped_pitch, 0.0);
    // Zero eye-pivot offset (`0.0 m`).
    (eye, quat, 0.0)
}

/// Computes a zero-lag chassis-parented 6-DOF vehicle Cockpit/Bonnet camera pose (`0.0 m` lag
/// even at `100 km/h`) with clamped `±115°` head-look yaw and `±45°` head-look pitch (`REQ-SIM-03`).
#[allow(clippy::too_many_arguments)]
pub fn evaluate_chassis_parented_vehicle_pose(
    chassis_pos: [f64; 3],
    chassis_yaw: f64,
    chassis_pitch: f64,
    chassis_roll: f64,
    local_mount_right_up_fwd: [f64; 3],
    head_look_yaw_rad: f64,
    head_look_pitch_rad: f64,
) -> ([f32; 3], [f32; 4], f32) {
    let (fx, fz) = (-chassis_yaw.sin(), -chassis_yaw.cos());
    let (rx, rz) = (chassis_yaw.cos(), -chassis_yaw.sin());
    let (sr, cr) = chassis_roll.sin_cos();
    let (sp, cp) = chassis_pitch.sin_cos();
    let [lr, lu, lf] = local_mount_right_up_fwd;
    let x1 = lr * cr + lu * sr;
    let y1 = lu * cr - lr * sr;
    let fwd2 = lf * cp - y1 * sp;
    let up2 = lf * sp + y1 * cp;
    let eye = [
        (chassis_pos[0] + fx * fwd2 + rx * x1) as f32,
        (chassis_pos[1] + up2) as f32,
        (chassis_pos[2] + fz * fwd2 + rz * x1) as f32,
    ];
    let clamped_head_yaw = head_look_yaw_rad
        .clamp(-(COCKPIT_HEAD_LOOK_MAX_YAW_RAD as f64), COCKPIT_HEAD_LOOK_MAX_YAW_RAD as f64);
    let clamped_head_pitch = head_look_pitch_rad.clamp(
        -(COCKPIT_HEAD_LOOK_MAX_PITCH_RAD as f64),
        COCKPIT_HEAD_LOOK_MAX_PITCH_RAD as f64,
    );
    let total_yaw = wrap_angle_pi_f32((chassis_yaw + clamped_head_yaw) as f32);
    let total_pitch = (clamped_head_pitch - chassis_pitch).clamp(-1.35, 1.35) as f32;
    let roll_f = chassis_roll as f32;
    let quat = pose_6dof_quat_from_yaw_pitch_roll(total_yaw, total_pitch, roll_f);
    // Rigidly parented to instantaneous chassis transform -> 0.0 m lag!
    (eye, quat, 0.0)
}

/// Framed bounding-sphere specimen inspection camera parameters (`REQ-SIM-03`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpecimenFraming {
    pub target: [f32; 3],
    pub distance_m: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub eye: [f32; 3],
    pub quat: [f32; 4],
}

/// Computes exact bounding-sphere specimen inspection framing fitting the entire sphere inside
/// both vertical and horizontal frustum planes on desktop and portrait viewports.
pub fn frame_bounding_sphere_specimen(
    center: [f32; 3],
    radius_m: f32,
    fov_y_deg: f32,
    aspect: f32,
    yaw: f32,
    pitch: f32,
    margin_scale: f32,
) -> SpecimenFraming {
    let r = radius_m.max(0.05);
    let fov_x_deg = compute_horizontal_fov_deg(fov_y_deg, aspect);
    let limiting_half_rad = 0.5 * fov_y_deg.min(fov_x_deg).clamp(15.0, 115.0).to_radians();
    let dist = ((r / limiting_half_rad.sin().max(0.1)) * margin_scale.clamp(1.05, 1.8))
        .clamp(ORBIT_ZOOM_MIN_M, ORBIT_ZOOM_MAX_M);
    let safe_yaw = wrap_angle_pi_f32(yaw);
    let safe_pitch = pitch.clamp(-1.2, 1.2);
    let (eye, quat) = orbit_camera_to_pose_6dof(center, safe_yaw, safe_pitch, dist);
    SpecimenFraming {
        target: center,
        distance_m: dist,
        yaw: safe_yaw,
        pitch: safe_pitch,
        eye,
        quat,
    }
}
