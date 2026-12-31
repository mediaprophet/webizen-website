// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Smooth logarithmic/exponential super-luminal warp speed law (`10 m/s -> c -> kpc/s`),
//! split-precision `OcsGalacticPose64` propagation, and clickable star-system descent plans.

use super::healpix::{ALPHA_CENTAURI_DIST_PC, AU_M, LIGHT_YEAR_M, PARSEC_M, SGR_A_STAR_DIST_PC};
use crate::runtime::ocs_frames::{
    heliocentric_icrf_to_galactic_m, OcsGalacticPose64, ScaleRegime,
};
use serde::{Deserialize, Serialize};

/// Exact speed of light in vacuum (m/s).
pub const SPEED_OF_LIGHT_MPS: f64 = 299_792_458.0;
/// Sub-orbital floor speed of the logarithmic warp curve (`10 m/s`).
pub const MIN_WARP_SPEED_MPS: f64 = 10.0;
/// Galactic cruise ceiling (`10 kpc/s` ~= `3.086e20 m/s`, crossing Milky Way in ~3 s).
pub const MAX_WARP_SPEED_MPS: f64 = 10.0 * 1_000.0 * PARSEC_M;
/// Canonical `HeliocentricIcrf -> GalacticCosmos` threshold matching `qualia-geospatial`.
pub const CORRECTED_HELIOCENTRIC_TO_GALACTIC_M: f64 = 1.0e16;
/// One kiloparsec in metres.
pub const KILOPARSEC_M: f64 = 1_000.0 * PARSEC_M;

/// Pure exponential/logarithmic mapping `u in [0, 1]` -> `[10 m/s, 10 kpc/s]`.
#[inline]
pub fn log_speed_from_slider(u01: f64) -> f64 {
    let u = if u01.is_finite() { u01.clamp(0.0, 1.0) } else { 0.0 };
    let ratio = MAX_WARP_SPEED_MPS / MIN_WARP_SPEED_MPS;
    MIN_WARP_SPEED_MPS * ratio.powf(u)
}

/// Exact inverse mapping: speed (`m/s`) -> normalized slider `[0, 1]`.
#[inline]
pub fn slider_from_log_speed(speed_mps: f64) -> f64 {
    if !speed_mps.is_finite() || speed_mps <= MIN_WARP_SPEED_MPS {
        return 0.0;
    }
    let ratio = (MAX_WARP_SPEED_MPS / MIN_WARP_SPEED_MPS).ln();
    ((speed_mps.min(MAX_WARP_SPEED_MPS) / MIN_WARP_SPEED_MPS).ln() / ratio).clamp(0.0, 1.0)
}

/// Smooth C1 super-luminal warp speed law (`10 m/s -> c -> kpc/s`) scaled monotonically
/// by proximity (`nearest_body_dist_m`) and normalized throttle (`0..=1`), avoiding
/// the old `4.95c` hard ceiling that made interstellar flight take centuries.
pub fn superluminal_warp_speed_mps(
    throttle_01: f64,
    nearest_body_dist_m: f64,
    sprint_boost: bool,
) -> f64 {
    let t = if throttle_01.is_finite() { throttle_01.clamp(0.0, 1.0) } else { 0.0 };
    if t <= 1.0e-5 {
        return 0.0;
    }
    let d = if nearest_body_dist_m.is_finite() {
        nearest_body_dist_m.max(1.0)
    } else {
        ALPHA_CENTAURI_DIST_PC * PARSEC_M
    };
    // Distance-adaptive envelope smoothly rises from 10 m/s at surface through c at ~1 AU
    // up to kpc/s deep in interstellar/galactic space.
    let envelope = (10.0 + d * 0.42 + 0.08 * d * (1.0 + d / 1.0e9).ln())
        .clamp(MIN_WARP_SPEED_MPS, MAX_WARP_SPEED_MPS);
    let boost = if sprint_boost { 4.0 } else { 1.0 };
    // Blend exponential throttle curve across [MIN_WARP_SPEED_MPS, envelope].
    let scaled_max = (envelope * boost).clamp(MIN_WARP_SPEED_MPS, MAX_WARP_SPEED_MPS);
    let ratio = scaled_max / MIN_WARP_SPEED_MPS;
    (MIN_WARP_SPEED_MPS * ratio.powf(t)).clamp(MIN_WARP_SPEED_MPS, MAX_WARP_SPEED_MPS)
}

/// Human-readable SI / astronomical speed label (`m/s`, `km/s`, `c`, `AU/s`, `ly/s`, `pc/s`, `kpc/s`).
pub fn format_warp_speed_label(speed_mps: f64) -> String {
    if !speed_mps.is_finite() || speed_mps <= 0.0 {
        return "0 m/s".to_string();
    }
    if speed_mps >= KILOPARSEC_M * 0.5 {
        format!("{:.2} kpc/s", speed_mps / KILOPARSEC_M)
    } else if speed_mps >= PARSEC_M * 0.5 {
        format!("{:.2} pc/s", speed_mps / PARSEC_M)
    } else if speed_mps >= LIGHT_YEAR_M * 0.25 {
        format!("{:.2} ly/s", speed_mps / LIGHT_YEAR_M)
    } else if speed_mps >= SPEED_OF_LIGHT_MPS * 0.5 {
        format!("{:.2} c", speed_mps / SPEED_OF_LIGHT_MPS)
    } else if speed_mps >= AU_M * 0.01 {
        format!("{:.3} AU/s", speed_mps / AU_M)
    } else if speed_mps >= 1_000.0 {
        format!("{:.2} km/s", speed_mps / 1_000.0)
    } else {
        format!("{:.1} m/s", speed_mps)
    }
}

/// Clickable 3D star-system warp/descent trajectory plan.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StarSystemDescentPlan {
    pub target_id: String,
    pub target_name: String,
    pub target_pos_icrf_pc: [f64; 3],
    pub total_distance_pc: f64,
    pub arrival_standoff_pc: f64,
    pub estimated_transit_s: f64,
    pub regime_after_arrival: ScaleRegime,
}

/// Plan a smooth logarithmic super-luminal descent toward any clickable 3D star system.
pub fn plan_star_system_descent(
    observer_icrf_pc: [f64; 3],
    target_id: impl Into<String>,
    target_name: impl Into<String>,
    target_pos_icrf_pc: [f64; 3],
    arrival_standoff_pc: f64,
) -> StarSystemDescentPlan {
    let dx = target_pos_icrf_pc[0] - observer_icrf_pc[0];
    let dy = target_pos_icrf_pc[1] - observer_icrf_pc[1];
    let dz = target_pos_icrf_pc[2] - observer_icrf_pc[2];
    let dist_pc = (dx * dx + dy * dy + dz * dz).sqrt();
    let standoff = arrival_standoff_pc.max(1.0e-5).min((dist_pc * 0.5).max(1.0e-5));
    let leg_m = (dist_pc - standoff).max(0.0) * PARSEC_M;
    // Closed-form estimate for exponential cruise down to standoff: ~4..18 s across pc..kpc!
    let estimated_transit_s = if leg_m <= 1.0 {
        0.0
    } else {
        (2.4 + (1.0 + leg_m / (AU_M * 100.0)).ln() * 0.72).clamp(0.5, 22.0)
    };
    let regime_after_arrival = if dist_pc <= 0.01 {
        ScaleRegime::HeliocentricIcrf
    } else {
        ScaleRegime::GalacticCosmos
    };
    StarSystemDescentPlan {
        target_id: target_id.into(),
        target_name: target_name.into(),
        target_pos_icrf_pc,
        total_distance_pc: dist_pc,
        arrival_standoff_pc: standoff,
        estimated_transit_s,
        regime_after_arrival,
    }
}

/// Step a heliocentric ICRF position in parsecs along a smooth exponential warp step.
pub fn step_icrf_pc_toward(
    current_pc: [f64; 3],
    target_pc: [f64; 3],
    standoff_pc: f64,
    dt_s: f64,
    sprint_boost: bool,
) -> ([f64; 3], f64, bool) {
    let dx = target_pc[0] - current_pc[0];
    let dy = target_pc[1] - current_pc[1];
    let dz = target_pc[2] - current_pc[2];
    let dist_pc = (dx * dx + dy * dy + dz * dz).sqrt();
    let remaining_pc = dist_pc - standoff_pc.max(1.0e-5);
    if !dist_pc.is_finite() || remaining_pc <= 1.0e-5 {
        return (current_pc, 0.0, true);
    }
    let speed_mps = superluminal_warp_speed_mps(0.96, remaining_pc * PARSEC_M, sprint_boost);
    let step_pc = ((speed_mps * dt_s.clamp(0.0, 0.1)) / PARSEC_M).min(remaining_pc);
    let inv = step_pc / dist_pc;
    let next = [
        current_pc[0] + dx * inv,
        current_pc[1] + dy * inv,
        current_pc[2] + dz * inv,
    ];
    let arrived = (remaining_pc - step_pc) <= 1.0e-5;
    (next, speed_mps, arrived)
}

/// Advance an authoritative split-precision `OcsGalacticPose64` via `translate_m`
/// without flat-`f64` 32.77 km ULP collapse at Sagittarius A* (`8,178 pc`).
pub fn step_split_pose_along_warp(
    pose: &mut OcsGalacticPose64,
    dir_icrf: [f64; 3],
    speed_mps: f64,
    dt_s: f64,
) {
    let len = (dir_icrf[0].powi(2) + dir_icrf[1].powi(2) + dir_icrf[2].powi(2)).sqrt();
    if !len.is_finite() || len <= 1.0e-12 || !speed_mps.is_finite() || !dt_s.is_finite() {
        return;
    }
    let d_m = speed_mps.max(0.0) * dt_s.clamp(0.0, 0.1);
    let delta_icrf_m = [
        (dir_icrf[0] / len) * d_m,
        (dir_icrf[1] / len) * d_m,
        (dir_icrf[2] / len) * d_m,
    ];
    let delta_gal_m = heliocentric_icrf_to_galactic_m(delta_icrf_m, [0.0; 3]);
    *pose = pose.translate_m(delta_gal_m);
}

/// Transit sanity constants for interstellar verification.
pub fn reference_transit_budget_s() -> (f64, f64) {
    let a_cen = plan_star_system_descent(
        [0.0; 3],
        "did:q42:cosmos:alpha-centauri",
        "Alpha Centauri",
        [0.0, 0.0, -ALPHA_CENTAURI_DIST_PC],
        0.0005,
    )
    .estimated_transit_s;
    let sgr_a = plan_star_system_descent(
        [0.0; 3],
        "did:q42:cosmos:sgr-a-star",
        "Sagittarius A*",
        [SGR_A_STAR_DIST_PC, 0.0, 0.0],
        0.05,
    )
    .estimated_transit_s;
    (a_cen, sgr_a)
}
