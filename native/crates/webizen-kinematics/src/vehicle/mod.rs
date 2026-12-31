// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//!
//! Drivable Multi-Rig Peaceful Touring & Living Vehicle Physics.
//!
//! Pure-Rust, deterministic, non-violent vehicle & articulated-trailer simulation supporting:
//! - Solo passenger cars (`solo-car`), car + camper-trailer (`car-camper-trailer`),
//!   self-contained campervans (`campervan`), 4WD + heavy caravan (`4wd-caravan`), and
//!   4WD + roof-top tent (`4wd-rooftop-tent`) driven from declarative `VehicleDescriptor` JSON.
//! - 4-wheel independent spring-damper suspension (`FL`, `FR`, `RL`, `RR`) sampling terrain
//!   `height_at(x, z)` independently for realistic heave, pitch (nose dive/squat), and roll.
//! - Slip-angle tyre friction across 5 ecological/road `SurfaceType` grip profiles,
//!   tow-load braking & climb thermal telemetry, Ackermann steering with speed-sensitive damping,
//!   6-speed automatic gearbox (`P / R / N / D1..D6`), steep-slope (`>28°`) traction loss clamp,
//!   and gentle non-violent obstacle deflection (`soft_deflect`) + upright recovery (`R`).
//! - Articulated camper-trailer / caravan ball-hitch coupling with reverse-steering articulation,
//!   jackknife warning (`|angle| > 55°`) & clamp, 2-wheel terrain-conforming pitch/roll,
//!   polite horn (`G`), and parked Camp Deploy / Pack (`K`).

pub mod constants;
pub mod contacts;
pub mod corridor;
pub mod descriptor;
pub mod drivetrain;
pub mod rig_step;
pub mod spawn;
pub mod surface;
pub mod suspension;
pub mod telemetry;
pub mod trailer_hitch;
pub mod verified_digest;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_corridor;
#[cfg(test)]
mod tests_multi_rig;

pub use constants::*;
pub use contacts::{
    sample_eight_point_contacts, sample_road_probe_heights, ContactMotor,
    EightPointContactSample, RigContactGeometry,
};
pub use corridor::{
    corridor_height_at, corridor_river_x, corridor_road_centreline_z, corridor_zone_at,
    default_corridor_obstacles, forward_xz, paddys_river_road_x, right_xz, surface_type_at,
    wrap_angle, CircleObstacle,
};
pub use descriptor::{
    CameraSpec, DeployFeature, Drivetrain, EconomicsAudSpec, LivingFitoutSpec, RigClass,
    ThermalSpec, TowVehicleSpec, TrailerKind, TrailerSpec, VehicleDescriptor,
};
pub use drivetrain::ThermalState;
pub use surface::{CorridorZone, DriveCameraMode, Gear, SurfaceType};
pub use suspension::{ackermann_wheel_angles, SuspensionConfig, WheelState};
pub use trailer_hitch::JaycoTrailer;
pub use verified_digest::{VerifiedAssetRef, VerifiedSha256};

#[derive(Clone, Copy, Debug, Default)]
pub struct VehicleInput {
    /// Accelerator pedal `[0.0, 1.0]`.
    pub throttle: f64,
    /// Brake / reverse pedal `[0.0, 1.0]`.
    pub brake: f64,
    /// Steering input `[-1.0, +1.0]` (`-1.0` = left, `+1.0` = right).
    pub steer: f64,
    /// Parking / handbrake (`Space`).
    pub handbrake: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct DriveCameraPose {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub target: [f32; 3],
}

#[derive(Clone, Debug)]
pub struct VehicleTelemetry {
    pub active: bool,
    pub speed_kmh: f64,
    pub gear: &'static str,
    pub pitch_deg: f64,
    pub roll_deg: f64,
    pub steer_deg: f64,
    pub surface: &'static str,
    pub traction: f64,
    pub hitch_attached: bool,
    pub trailer_yaw_deg: f64,
    pub headlights: bool,
    pub brake_lights: bool,
    pub reverse_lights: bool,
    pub camera_mode: &'static str,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub corridor_zone: &'static str,
}

/// Complete multi-rig touring/living vehicle + optional articulated trailer physics rig.
#[derive(Clone, Debug)]
pub struct VehicleRig {
    pub active: bool,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    pub yaw: f64,
    pub yaw_rate: f64,
    pub pitch_rad: f64,
    pub pitch_rate: f64,
    pub roll_rad: f64,
    pub roll_rate: f64,
    pub steer_rad: f64,
    /// Signed longitudinal velocity along vehicle forward axis (m/s).
    pub speed_mps: f64,
    pub gear: Gear,
    pub surface: SurfaceType,
    /// Current effective tyre traction `[0.0, 1.0]`.
    pub traction: f64,
    /// Uphill terrain pitch angle in degrees (`>0` = climbing uphill).
    pub slope_deg: f64,
    pub suspension: SuspensionConfig,
    pub wheels: WheelState,
    pub trailer: JaycoTrailer,
    pub camera_mode: DriveCameraMode,
    pub headlights_on: bool,
    pub brake_lights_on: bool,
    pub reverse_lights_on: bool,
    pub corridor_zone: CorridorZone,
    pub last_collision: Option<&'static str>,
    /// Active declarative rig specification (`vehicle-descriptor.schema.json`).
    pub descriptor: VehicleDescriptor,
    /// Whether this rig includes a hitchable trailer/caravan.
    pub trailer_present: bool,
    /// Live engine coolant & oil thermal telemetry.
    pub thermal: ThermalState,
    /// Camp deployed state (`K` key — awning, pop-top, stabilisers, portable solar).
    pub camp_deployed: bool,
    /// Friendly non-violent status message when throttle is softly blocked (e.g. camp deployed).
    pub last_drive_block_reason: Option<&'static str>,
    /// Polite horn active state (`G` key).
    pub horn_active: bool,
    /// House / starter battery charge percentage `[0.0, 100.0]`.
    pub battery_pct: f64,
    /// Fresh water tank percentage `[0.0, 100.0]`.
    pub water_pct: f64,
    /// Currently occupied open-world tile ID (for `telemetry_snapshot`).
    pub active_tile_id: Option<String>,
    /// Current ENU floating origin `[east_m, north_m]` (for `telemetry_snapshot`).
    pub floating_origin_enu: [f64; 2],
}
