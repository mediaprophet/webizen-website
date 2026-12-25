//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Physical, tow-rig, campsite, and environment constants for multi-rig vehicle kinematics.

use std::f64::consts::FRAC_PI_2;

// ---------------------------------------------------------------------------
// Multi-Rig & Open-World Contract Constants
// ---------------------------------------------------------------------------
pub const VEHICLE_DESCRIPTOR_SCHEMA: &str = "webizen.vehicle-descriptor/v1";
pub const JACKKNIFE_WARNING_DEG: f64 = 55.0;
pub const CAMP_DEPLOY_MAX_SPEED_KMH: f64 = 1.0;
pub const CAMP_DEPLOY_DRIVE_BLOCK_MSG: &str = "Pack up camp (K) before driving";

// ---------------------------------------------------------------------------
// VW Passat B7 Wagon Physical Constants
// ---------------------------------------------------------------------------
pub const PASSAT_WHEELBASE_M: f64 = 2.712;
pub const PASSAT_TRACK_WIDTH_M: f64 = 1.552;
pub const PASSAT_KERB_MASS_KG: f64 = 1_560.0;
pub const PASSAT_WHEEL_RADIUS_M: f64 = 0.318;
pub const PASSAT_MAX_STEER_RAD: f64 = 0.56;
pub const PASSAT_HITCH_OFFSET_Z_M: f64 = -2.35;
pub const PASSAT_COLLISION_RADIUS_M: f64 = 1.15;
pub const PASSAT_CG_HEIGHT_M: f64 = 0.54;
pub const PASSAT_AERO_CDA: f64 = 0.694; // Cd 0.31 * frontal area 2.24 m^2

// 4-Wheel Spring-Damper Suspension Defaults
pub const SUSPENSION_K_SPRING_NPM: f64 = 24_000.0;
pub const SUSPENSION_C_DAMPER_NSPM: f64 = 3_400.0;
pub const SUSPENSION_REST_LENGTH_M: f64 = 0.42;
pub const SUSPENSION_MAX_TRAVEL_M: f64 = 0.28;

// ---------------------------------------------------------------------------
// 1980s Jayco Wind-Up Camper Trailer Physical Constants
// ---------------------------------------------------------------------------
pub const JAYCO_DRAWBAR_LEN_M: f64 = 2.95;
pub const JAYCO_TRACK_WIDTH_M: f64 = 1.85;
pub const JAYCO_MASS_KG: f64 = 980.0;
pub const JAYCO_WHEEL_RADIUS_M: f64 = 0.295;
pub const JAYCO_MAX_JACKKNIFE_DEG: f64 = 72.0;
pub const JAYCO_HITCH_PROXIMITY_M: f64 = 8.0;

// Environment & Slope Constants
pub const GRAVITY_MPS2: f64 = 9.81;
pub const STEEP_SLOPE_CLAMP_DEG: f64 = 28.0;
pub const CATCHMENT_WATER_LEVEL_M: f64 = 0.88;

// Campsite Spawn (Gold VW Passat B7 facing east toward Road Corridor & Community Grounds)
pub const CAMPSITE_SPAWN_X: f64 = -22.0;
pub const CAMPSITE_SPAWN_Z: f64 = 28.0;
pub const CAMPSITE_SPAWN_YAW_RAD: f64 = -FRAC_PI_2; // forward_xz = [+1, 0] (+X east)

/// Canonical Community Grounds terrace & gravel oval anchor matching `plenum_world.rs` (`WP-41`).
pub const CG_TERRACE_ANCHOR_XZ: [f64; 2] = [52.0, 148.0];
