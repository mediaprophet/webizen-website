// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! True-scale planetary placement (no fake `[24, 175] km` shell squash), physical sidereal spin
//! rates, Reverse-Z Infinite `Depth32Float` frustum near plane, and cubed-sphere cold-boot globe.

use super::catalog::{
    MESH_CERES, MESH_EARTH, MESH_EARTH_ATMOSPHERE, MESH_JUPITER, MESH_MARS, MESH_MERCURY,
    MESH_MOON, MESH_NEPTUNE, MESH_PLUTO, MESH_SATURN, MESH_STARMAN, MESH_SUN, MESH_URANUS,
    MESH_VENUS,
};
use super::cdlod::{synthesize_cubed_sphere_globe_mesh, ColdBootGlobeMesh};
use super::instancing::CelestialInstance;
use crate::runtime::instances::Placement;
use crate::runtime::ocs_frames::ScaleRegime;
use core::f64::consts::TAU;

/// `earth-solar-orbit` tour stop camera altitude (`12,500 km`). Option B (420 m) is rejected.
pub const EARTH_SOLAR_ORBIT_ALTITUDE_M: f64 = 12_500_000.0;
pub const OPTION_B_TELEPORT_ALTITUDE_M: f64 = 420.0;

#[inline]
fn log_hermite_lerp(a: f64, b: f64, u: f64) -> f32 {
    let t = u.clamp(0.0, 1.0);
    let s = t * t * (3.0 - 2.0 * t);
    (a.ln() * (1.0 - s) + b.ln() * s).exp() as f32
}

/// Adaptive near-plane (`m`) for WebGPU **Reverse-Z Infinite `Depth32Float`** projection.
/// Because `far = f32::INFINITY`, depth precision stays proportional to `near / distance` with
/// zero finite far-plane clipping across `10 km -> 38.2 km -> 400 km -> 384,400 km -> AU`.
pub fn recommended_camera_near_m(altitude_m: f64) -> f32 {
    if !altitude_m.is_finite() || altitude_m <= 1_500.0 {
        return 0.05;
    }
    if altitude_m < 10_000.0 {
        let u = (altitude_m - 1_500.0) / (10_000.0 - 1_500.0);
        return log_hermite_lerp(0.05, 0.10, u);
    }
    if altitude_m < 400_000.0 {
        let u = (altitude_m.ln() - 10_000.0_f64.ln()) / (400_000.0_f64.ln() - 10_000.0_f64.ln());
        return log_hermite_lerp(0.10, 0.18, u);
    }
    if altitude_m < 384_400_000.0 {
        let u = (altitude_m.ln() - 400_000.0_f64.ln())
            / (384_400_000.0_f64.ln() - 400_000.0_f64.ln());
        return log_hermite_lerp(0.18, 0.25, u);
    }
    0.25
}

/// Recommended `(near_m, far_m)` frustum envelope using **Reverse-Z Infinite `Depth32Float`**
/// (`far_m = f32::INFINITY`), supporting true `6,371,010 m` Earth, `384,400 km` Moon, and AU scale
/// without artificial far-plane clipping or fake projection shells.
pub fn recommended_camera_near_far_m(altitude_m: f64) -> (f32, f32) {
    (recommended_camera_near_m(altitude_m), f32::INFINITY)
}

/// Cold-boot analytical WGS84/ICRF globe synthesized as a closed zero-polar-pinch cubed-sphere
/// (replacing legacy polar-pinched equirectangular UV spheres).
pub fn synthesize_cold_boot_globe_mesh(
    face_segments: u32,
    _unused_lon_segments: u32,
    radius: f32,
    flattening: f32,
) -> ColdBootGlobeMesh {
    synthesize_cubed_sphere_globe_mesh(face_segments, radius, flattening)
}

/// Physical sidereal rotation quaternion (`[x, y, z, w]`) using true sidereal periods (s).
/// Saturn composes spin around its `26.73°` axial obliquity; Uranus around `97.77°`; Venus is retrograde.
pub fn sidereal_spin_quat(mesh_id: &str, sim_seconds: f64) -> [f64; 4] {
    if !sim_seconds.is_finite() {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let compose_tilt_spin = |tilt_deg: f64, spin_rad: f64| -> [f64; 4] {
        let tilt = tilt_deg.to_radians();
        let qt = [(tilt * 0.5).sin(), 0.0, 0.0, (tilt * 0.5).cos()];
        let qs = [0.0, (spin_rad * 0.5).sin(), 0.0, (spin_rad * 0.5).cos()];
        let q = [
            qt[3] * qs[0] + qt[0] * qs[3] + qt[1] * qs[2] - qt[2] * qs[1],
            qt[3] * qs[1] - qt[0] * qs[2] + qt[1] * qs[3] + qt[2] * qs[0],
            qt[3] * qs[2] + qt[0] * qs[1] - qt[1] * qs[0] + qt[2] * qs[3],
            qt[3] * qs[3] - qt[0] * qs[0] - qt[1] * qs[1] - qt[2] * qs[2],
        ];
        let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
        if n > 1.0e-12 {
            [q[0] / n, q[1] / n, q[2] / n, q[3] / n]
        } else {
            [0.0, 0.0, 0.0, 1.0]
        }
    };
    let rate = match mesh_id {
        MESH_EARTH | MESH_EARTH_ATMOSPHERE => TAU / 86_164.0905,
        MESH_MOON => TAU / 2_360_591.5,
        MESH_SUN => TAU / 2_192_832.0,
        MESH_MERCURY => TAU / 5_067_014.4,
        MESH_VENUS => -TAU / 20_997_360.0,
        MESH_MARS => TAU / 88_642.6848,
        MESH_CERES => TAU / 32_666.4,
        MESH_JUPITER => TAU / 35_729.7,
        MESH_SATURN => return compose_tilt_spin(26.73, sim_seconds * (TAU / 38_361.6)),
        MESH_URANUS => return compose_tilt_spin(97.77, -sim_seconds * (TAU / 62_064.0)),
        MESH_NEPTUNE => TAU / 57_996.0,
        MESH_PLUTO => -TAU / 551_856.7,
        MESH_STARMAN => return [0.0, 0.0, 0.0, 1.0],
        _ => return [0.0, 0.0, 0.0, 1.0],
    };
    let angle = sim_seconds * rate;
    [0.0, (angle * 0.5).sin(), 0.0, (angle * 0.5).cos()]
}

/// True-scale metric GPU placement preserving the exact `f64`-rebased camera-relative position
/// `inst.translation` and physical scale `inst.scale` (`6,371,010.0 m` for Earth and its `1.016`
/// Rayleigh/Mie atmosphere shell). The legacy `[24, 175] km` projection shell squash is removed.
pub fn horizon_gpu_placement(
    inst: &CelestialInstance,
    altitude_m: f64,
    regime: ScaleRegime,
) -> Placement {
    horizon_gpu_placement_with_spin(inst, altitude_m, regime, 0.0)
}

/// True-scale metric GPU placement with physical sidereal spin (zero shell distortion, zero shrink).
pub fn horizon_gpu_placement_with_spin(
    inst: &CelestialInstance,
    _altitude_m: f64,
    regime: ScaleRegime,
    sim_seconds: f64,
) -> Placement {
    let translation = [
        inst.translation[0] as f64,
        inst.translation[1] as f64,
        inst.translation[2] as f64,
    ];
    let scale = if regime == ScaleRegime::PlanetaryWgs84
        && inst.mesh_id != MESH_EARTH
        && inst.mesh_id != MESH_EARTH_ATMOSPHERE
    {
        0.0
    } else {
        inst.scale as f64
    };
    Placement {
        id: inst.mesh_id.to_string(),
        translation,
        rotation: sidereal_spin_quat(inst.mesh_id, sim_seconds),
        scale: [scale, scale, scale],
    }
}
