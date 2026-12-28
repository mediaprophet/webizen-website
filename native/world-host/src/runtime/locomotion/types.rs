// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

use super::super::macros;

/// Clip fade into SKL1 when the section is present. Missing clips are ignored.
pub(super) const CLIP_FADE_S: f64 = 0.15;

pub const EYE_HEIGHT_M: f64 = 1.65;
pub const CROUCH_EYE_HEIGHT_M: f64 = 1.05;
pub const SIT_EYE_HEIGHT_M: f64 = 0.85;
pub const FIRST_PERSON_WALK_ZOOM: f32 = 0.05;
pub const THIRD_PERSON_WALK_ZOOM: f32 = 3.4;
pub const SHOULDER_LATERAL_OFFSET_M: f64 = 0.36;
pub const SHOULDER_VERTICAL_DROP_M: f64 = 0.10;
pub const SHOULDER_FOLLOW_TAU_S: f64 = 0.055;
pub const WALK_BASE_MPS: f64 = 1.8;
pub const WALK_SPRINT_MPS: f64 = 4.4;
pub const CROUCH_SPEED_MULT: f64 = 0.48;
#[cfg(test)]
pub const SPRINT_MULT: f64 = WALK_SPRINT_MPS / WALK_BASE_MPS;
pub const FLY_BASE_MPS: f64 = 8.0;
pub const FLY_SPRINT_MULT: f64 = 3.0;
pub const CREEK_WATER_LEVEL_M: f64 = 0.24;
pub const CATCHMENT_WATER_LEVEL_M: f64 = 0.88;
pub const CREEK_WADE_FACTOR: f64 = 0.58;
pub const SLOPE_CLAMP_DEG: f64 = 32.0;
pub const SLOPE_STEEP_DEG: f64 = 58.0;
/// Hard walkable slope cutoff (`> 42°` uphill cliffs blocked per `REQ-SIM-01`).
pub const WALKABLE_CLIFF_BLOCK_DEG: f64 = 42.0;
pub const SLOPE_MIN_FACTOR: f64 = 0.22;
pub const JUMP_IMPULSE_MPS: f64 = 4.8;
pub const GRAVITY_MPS2: f64 = 12.0;
pub const OPEN_CORRIDOR_HALF_SPAN_M: f64 = 24_000.0;
pub const JOYSTICK_MAX_RADIUS_PX: f64 = 44.0;
pub const JOYSTICK_DEADZONE: f64 = 0.12;
pub(super) const PITCH_LIMIT_WALK: f32 = 1.35;
/// Full `±88°` first-person vertical pitch limit (`1.5358897 rad`, `REQ-SIM-03`).
pub(super) const PITCH_LIMIT_FIRST_PERSON: f32 = 1.535_889_7;
pub(super) const LOOK_SENSITIVITY: f32 = 0.0052;
pub(super) const KEY_LOOK_RAD_PER_S: f32 = 1.65;
pub(super) const PORTRAIT_OBSERVE_YAW_OFFSET_RAD: f64 = 0.52;
pub(super) const PORTRAIT_OBSERVE_TARGET_X_OFFSET_M: f64 = 0.9;
/// Fixed 64 Hz physics substep interval (`0.015625 s`, `REQ-SIM-01`).
pub(super) const LOCOMOTION_FIXED_DT_S: f64 = etalon_sim::FIXED_DELTA_SECONDS;
/// Hard substep ceiling per frame (`<= 4` substeps preventing tab-switch stalls).
pub(super) const LOCOMOTION_MAX_SUBSTEPS: usize = 4;

#[inline]
pub(super) fn wrap_yaw_pi(a: f32) -> f32 {
    if !a.is_finite() {
        return 0.0;
    }
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

#[allow(unused_imports)]
pub use macros::DEFAULT_HITCH_RADIUS_M as HITCH_RADIUS_M;
#[allow(unused_imports)]
pub use macros::DEFAULT_STEER_MPS as STEER_MPS;

/// Seamless exploration stances (including vehicle camera handoff).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MovementMode {
    /// Guided chapters, accessible waypoints, orbit/pan/zoom (calm default on boot).
    #[default]
    ObserveOrbit,
    /// Terrain-conforming 1st/3rd-person ground locomotion on the catchment & regional packs.
    WalkExplore,
    /// Continuous catchment-to-orbit flight across OCS LocalEnu / Planetary / Heliocentric regimes.
    FlyGlide,
    /// Seated vehicle driving; locomotion hands off camera and movement input to the vehicle controller.
    DriveVehicle,
}

impl MovementMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            MovementMode::ObserveOrbit => "observe",
            MovementMode::WalkExplore => "walk",
            MovementMode::FlyGlide => "fly",
            MovementMode::DriveVehicle => "drive",
        }
    }

    #[allow(dead_code)]
    pub const fn label(self) -> &'static str {
        match self {
            MovementMode::ObserveOrbit => "Observe",
            MovementMode::WalkExplore => "Walk",
            MovementMode::FlyGlide => "Fly",
            MovementMode::DriveVehicle => "Drive",
        }
    }

    #[allow(dead_code)]
    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "1" | "observe" | "observe-orbit" | "observeorbit" => Some(MovementMode::ObserveOrbit),
            "2" | "walk" | "walk-explore" | "walkexplore" => Some(MovementMode::WalkExplore),
            "3" | "fly" | "fly-glide" | "flyglide" => Some(MovementMode::FlyGlide),
            "4" | "drive" | "drive-vehicle" | "drivevehicle" => Some(MovementMode::DriveVehicle),
            _ => None,
        }
    }

    #[allow(dead_code)]
    pub const fn next(self) -> Self {
        match self {
            MovementMode::ObserveOrbit => MovementMode::WalkExplore,
            MovementMode::WalkExplore => MovementMode::FlyGlide,
            MovementMode::FlyGlide => MovementMode::ObserveOrbit,
            MovementMode::DriveVehicle => MovementMode::WalkExplore,
        }
    }
}

#[inline]
pub(super) fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// On-foot explorer posture (standing, crouching, or sitting).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ExplorerPosture {
    #[default]
    Standing,
    Crouching,
    Sitting,
}

impl ExplorerPosture {
    #[cfg(test)]
    pub const fn as_str(self) -> &'static str {
        match self {
            ExplorerPosture::Standing => "standing",
            ExplorerPosture::Crouching => "crouching",
            ExplorerPosture::Sitting => "sitting",
        }
    }
}
