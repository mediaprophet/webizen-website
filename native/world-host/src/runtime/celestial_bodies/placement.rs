//! Frustum near/far envelope, analytical cold-boot globe mesh, and portal GPU placements.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::catalog::{
    ATMOSPHERE_AUTHORED_RADIUS, MESH_EARTH, MESH_EARTH_ATMOSPHERE, MESH_JUPITER, MESH_MARS,
    MESH_MOON, MESH_SATURN, MESH_STARMAN, MESH_SUN, MESH_VENUS,
};
use super::instancing::CelestialInstance;
use crate::runtime::instances::Placement;
use crate::runtime::ocs_frames::ScaleRegime;

/// Target `QualiaPortal::set_camera_far_plane` distance (`250 km`) for stratosphere & orbital regimes (`WP-21`).
pub const CELESTIAL_CAMERA_FAR_PLANE_M: f32 = 250_000.0;
/// Baseline `LocalEnu` camera far-plane distance (`45 km`) at ground elevation before stratosphere ascent.
pub const LOCAL_ENU_CAMERA_FAR_PLANE_M: f32 = 45_000.0;
/// Smooth stratosphere transition band (`7.5 km .. 16.0 km`) straddling the `10 km` `PlanetaryWgs84` boundary.
pub const ORBIT_TRANSITION_START_ALT_M: f64 = 7_500.0;
pub const ORBIT_TRANSITION_MID_ALT_M: f64 = 10_000.0;
pub const ORBIT_TRANSITION_FULL_ALT_M: f64 = 16_000.0;
/// Angular-horizon projection shell bounds (`[24 km, 175 km]`) fitting comfortably inside `CELESTIAL_CAMERA_FAR_PLANE_M` (`250 km`).
pub const HORIZON_SHELL_MIN_M: f64 = 24_000.0;
pub const HORIZON_SHELL_MAX_M: f64 = 175_000.0;
/// Visual orbital zoom reference calibrated for the `250_000.0 m` camera far plane; HUD retains true WGS84/ICRF metres and USRI.
pub const VISUAL_ORBIT_ZOOM: f32 = 54_000.0;

/// `earth-solar-orbit` tour stop camera altitude. Option B (420 m) is rejected.
pub const EARTH_SOLAR_ORBIT_ALTITUDE_M: f64 = 12_500_000.0;
pub const OPTION_B_TELEPORT_ALTITUDE_M: f64 = 420.0;

/// Recommended `QualiaPortal::set_camera_far_plane` value (`m`) as a smooth C1 function of altitude.
/// Reaches the full `250_000.0 m` frustum by `9_500.0 m` (prior to the `10_000.0 m` `PlanetaryWgs84`
/// regime boundary) so ascending through `10 km` never triggers abrupt far-plane clipping.
pub fn recommended_camera_far_plane_m(altitude_m: f64) -> f32 {
    if !altitude_m.is_finite() || altitude_m <= 4_500.0 {
        return LOCAL_ENU_CAMERA_FAR_PLANE_M;
    }
    if altitude_m >= 9_500.0 {
        return CELESTIAL_CAMERA_FAR_PLANE_M;
    }
    let u = ((altitude_m - 4_500.0) / (9_500.0 - 4_500.0)).clamp(0.0, 1.0) as f32;
    let smooth = u * u * (3.0 - 2.0 * u);
    LOCAL_ENU_CAMERA_FAR_PLANE_M
        + smooth * (CELESTIAL_CAMERA_FAR_PLANE_M - LOCAL_ENU_CAMERA_FAR_PLANE_M)
}

#[inline]
fn log_hermite_lerp(a: f64, b: f64, u: f64) -> f32 {
    let t = u.clamp(0.0, 1.0);
    let s = t * t * (3.0 - 2.0 * t);
    (a.ln() * (1.0 - s) + b.ln() * s).exp() as f32
}

/// Adaptive `(near_m, far_m)` frustum envelope maintaining `far / near <= 2.5e6` (zero `f32`
/// depth-buffer Z-fighting on WebGPU/WebGL2) while expanding `far_m` to `500,000 km`
/// (`500_000_000.0 m`) to cover true metric `6,371 km` Earth + `384,400 km` Moon orbit (`WP-48`):
/// - `altitude_m <= 1_500.0`: `(0.05, 35_000.0)`
/// - `1_500.0 .. 10_000.0`: smooth C1 log-Hermite ramp to `(2.0, 250_000.0)`
/// - `10_000.0 .. 250_000.0`: smooth C1 log-Hermite ramp to `(120.0, 250_000_000.0)`
/// - `> 250_000.0`: `(250.0, 500_000_000.0)`
pub fn recommended_camera_near_far_m(altitude_m: f64) -> (f32, f32) {
    if !altitude_m.is_finite() || altitude_m <= 1_500.0 {
        return (0.05, 35_000.0);
    }
    if altitude_m < 10_000.0 {
        let u = (altitude_m - 1_500.0) / (10_000.0 - 1_500.0);
        return (
            log_hermite_lerp(0.05, 2.0, u),
            log_hermite_lerp(35_000.0, 250_000.0, u),
        );
    }
    if (altitude_m - 10_000.0).abs() <= 1.0e-6 {
        return (2.0, 250_000.0);
    }
    if altitude_m < 250_000.0 {
        let u = (altitude_m.ln() - 10_000.0_f64.ln()) / (250_000.0_f64.ln() - 10_000.0_f64.ln());
        return (
            log_hermite_lerp(2.0, 120.0, u),
            log_hermite_lerp(250_000.0, 250_000_000.0, u),
        );
    }
    if (altitude_m - 250_000.0).abs() <= 1.0e-6 {
        return (120.0, 250_000_000.0);
    }
    (250.0, 500_000_000.0)
}

/// Smooth C1 Hermite transition factor in `[0.0, 1.0]` across `[7_500 m, 16_000 m]` straddling `10 km`.
pub fn celestial_transition_alpha(altitude_m: f64) -> f64 {
    if !altitude_m.is_finite() || altitude_m <= ORBIT_TRANSITION_START_ALT_M {
        return 0.0;
    }
    if altitude_m >= ORBIT_TRANSITION_FULL_ALT_M {
        return 1.0;
    }
    let u = ((altitude_m - ORBIT_TRANSITION_START_ALT_M)
        / (ORBIT_TRANSITION_FULL_ALT_M - ORBIT_TRANSITION_START_ALT_M))
        .clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// Analytical cold-boot WGS84/ICRF ellipsoid/sphere mesh synthesized mathematically
/// before `.10d` Byte-Range streams complete (zero embedded asset bytes in WASM).
#[derive(Clone, Debug, PartialEq)]
pub struct ColdBootGlobeMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

/// Synthesize a closed analytical WGS84/ICRF ellipsoid/sphere mesh at `radius` with polar
/// flattening `flattening` (`1.0 / 298.257_223_563` for WGS84 Earth, `0.0` for spherical ICRF bodies).
pub fn synthesize_cold_boot_globe_mesh(
    lat_rings: u32,
    lon_segments: u32,
    radius: f32,
    flattening: f32,
) -> ColdBootGlobeMesh {
    let rings = lat_rings.clamp(4, 128);
    let segs = lon_segments.clamp(8, 256);
    let r_eq = radius.max(1.0e-4);
    let f = flattening.clamp(0.0, 0.5);
    let r_pol = r_eq * (1.0 - f);

    let v_count = ((rings + 1) * (segs + 1)) as usize;
    let mut positions = Vec::with_capacity(v_count);
    let mut normals = Vec::with_capacity(v_count);
    let mut uvs = Vec::with_capacity(v_count);

    for r in 0..=rings {
        let v = r as f32 / rings as f32;
        let theta = v * core::f32::consts::PI;
        let (sin_t, cos_t) = theta.sin_cos();
        for s in 0..=segs {
            let u = s as f32 / segs as f32;
            let phi = u * core::f32::consts::TAU;
            let (sin_p, cos_p) = phi.sin_cos();

            let px = r_eq * sin_t * cos_p;
            let py = r_pol * cos_t;
            let pz = r_eq * sin_t * sin_p;

            let nx_raw = (sin_t * cos_p) / r_eq;
            let ny_raw = cos_t / r_pol.max(1.0e-4);
            let nz_raw = (sin_t * sin_p) / r_eq;
            let n_len = (nx_raw * nx_raw + ny_raw * ny_raw + nz_raw * nz_raw)
                .sqrt()
                .max(1.0e-9);

            positions.push([px, py, pz]);
            normals.push([nx_raw / n_len, ny_raw / n_len, nz_raw / n_len]);
            uvs.push([u, v]);
        }
    }

    let stride = segs + 1;
    let mut indices = Vec::with_capacity((rings * segs * 6) as usize);
    for r in 0..rings {
        for s in 0..segs {
            let i0 = r * stride + s;
            let i1 = i0 + 1;
            let i2 = i0 + stride;
            let i3 = i2 + 1;
            indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
        }
    }

    ColdBootGlobeMesh {
        positions,
        normals,
        uvs,
        indices,
    }
}

/// Visual GPU scale so a unit globe fills the `250 km` portal far plane without clipping. True radius stays on HUD.
pub fn visual_earth_radius_m(altitude_m: f64) -> f32 {
    let alt = if altitude_m.is_finite() {
        altitude_m.max(0.0)
    } else {
        ORBIT_TRANSITION_MID_ALT_M
    };
    let t = ((alt - ORBIT_TRANSITION_MID_ALT_M) / 12_490_000.0).clamp(0.0, 1.0) as f32;
    let ratio = 0.30 * (1.0 - t) + 0.16 * t;
    let entry_ramp = (0.58 + 0.42 * celestial_transition_alpha(alt)) as f32;
    VISUAL_ORBIT_ZOOM * ratio * entry_ramp
}

/// Portal placement for a celestial mesh inside the `250_000.0 m` far plane.
pub fn visual_gpu_placement(mesh_id: &str, altitude_m: f64, regime: ScaleRegime) -> Placement {
    let earth_r = visual_earth_radius_m(altitude_m) as f64;
    let (translation, scale) = match mesh_id {
        MESH_EARTH | MESH_EARTH_ATMOSPHERE => ([0.0, 0.0, 0.0], earth_r),
        MESH_MOON => ([earth_r * 3.1, earth_r * 0.15, 0.0], earth_r * 0.27),
        MESH_SUN => ([-earth_r * 4.6, earth_r * 1.1, -earth_r * 1.8], earth_r * 1.6),
        MESH_STARMAN => ([earth_r * 1.35, earth_r * 0.12, earth_r * 0.55], 45.0),
        _ => ([0.0, 0.0, 0.0], earth_r),
    };
    let scale = if regime == ScaleRegime::PlanetaryWgs84 && mesh_id != MESH_EARTH {
        0.01
    } else {
        scale.max(0.5)
    };
    Placement {
        id: mesh_id.to_string(),
        translation,
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [scale, scale, scale],
    }
}

/// Sidereal spin quaternion (`[x, y, z, w]`) for celestial globes.
/// Saturn composes its polar spin around its `26.73°` axial obliquity tilt.
pub fn sidereal_spin_quat(mesh_id: &str, sim_seconds: f64) -> [f64; 4] {
    if !sim_seconds.is_finite() {
        return [0.0, 0.0, 0.0, 1.0];
    }
    if mesh_id == MESH_SATURN {
        let tilt = 26.73_f64.to_radians();
        let spin = sim_seconds * 0.050;
        let qt = [(tilt * 0.5).sin(), 0.0, 0.0, (tilt * 0.5).cos()];
        let qs = [0.0, (spin * 0.5).sin(), 0.0, (spin * 0.5).cos()];
        let q = [
            qt[3] * qs[0] + qt[0] * qs[3] + qt[1] * qs[2] - qt[2] * qs[1],
            qt[3] * qs[1] - qt[0] * qs[2] + qt[1] * qs[3] + qt[2] * qs[0],
            qt[3] * qs[2] + qt[0] * qs[1] - qt[1] * qs[0] + qt[2] * qs[3],
            qt[3] * qs[3] - qt[0] * qs[0] - qt[1] * qs[1] - qt[2] * qs[2],
        ];
        let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
        return if n > 1e-12 {
            [q[0] / n, q[1] / n, q[2] / n, q[3] / n]
        } else {
            [0.0, 0.0, 0.0, 1.0]
        };
    }
    let rate = match mesh_id {
        MESH_EARTH | MESH_EARTH_ATMOSPHERE => 0.025,
        MESH_MARS => 0.024,
        MESH_JUPITER => 0.055,
        MESH_VENUS => -0.006,
        MESH_SUN => 0.008,
        MESH_MOON => 0.004,
        MESH_STARMAN => return [0.0, 0.0, 0.0, 1.0],
        _ => return [0.0, 0.0, 0.0, 1.0],
    };
    let angle = sim_seconds * rate;
    [0.0, (angle * 0.5).sin(), 0.0, (angle * 0.5).cos()]
}

fn planet_horizon_scale(far_scale: f64, radius_m: f64, dist_m: f64) -> f64 {
    const CLOSE_APPROACH_MAX_SCALE_M: f64 = 9_300.0;
    let r = radius_m.max(1.0);
    let ratio = dist_m / r;
    if ratio >= 15.0 || !ratio.is_finite() {
        return far_scale;
    }
    let close_t = ((15.0 - ratio) / 13.0).clamp(0.0, 1.0);
    let smooth = close_t * close_t * (3.0 - 2.0 * close_t);
    far_scale + smooth * (CLOSE_APPROACH_MAX_SCALE_M - far_scale)
}

/// Angular-horizon portal placement using the true `f64` rebased direction vector
/// `inst.translation` from [`super::instancing::instance_celestial_bodies`], projecting each body onto a
/// safe shell `[24_000.0, 175_000.0] m` inside the `250_000.0 m` frustum with smooth `10 km` entry.
pub fn horizon_gpu_placement(
    inst: &CelestialInstance,
    altitude_m: f64,
    regime: ScaleRegime,
) -> Placement {
    horizon_gpu_placement_with_spin(inst, altitude_m, regime, 0.0)
}

/// Angular-horizon portal placement with distance-aware planetary scaling, smooth `10 km`
/// transition ramp, and sidereal spin inside the `250_000.0 m` camera far plane.
pub fn horizon_gpu_placement_with_spin(
    inst: &CelestialInstance,
    altitude_m: f64,
    regime: ScaleRegime,
    sim_seconds: f64,
) -> Placement {
    let tx = inst.translation[0] as f64;
    let ty = inst.translation[1] as f64;
    let tz = inst.translation[2] as f64;
    let dist_m = (tx * tx + ty * ty + tz * tz).sqrt();
    let dir = if dist_m.is_finite() && dist_m > 1e-6 {
        [tx / dist_m, ty / dist_m, tz / dist_m]
    } else {
        [0.0, -1.0, 0.0]
    };

    let log_d = dist_m.max(ORBIT_TRANSITION_MID_ALT_M).log10();
    let t = ((log_d - 4.0) / (12.0 - 4.0)).clamp(0.0, 1.0);
    // Smooth entry shell expansion across 7.5 km .. 16 km so Earth never pops abruptly at 10 km.
    let transition = celestial_transition_alpha(altitude_m);
    let min_shell = HORIZON_SHELL_MIN_M * (0.82 + 0.18 * transition);
    let shell_dist = min_shell + t * (HORIZON_SHELL_MAX_M - min_shell);
    let translation = [
        dir[0] * shell_dist,
        dir[1] * shell_dist,
        dir[2] * shell_dist,
    ];

    let earth_r = (visual_earth_radius_m(altitude_m) as f64).clamp(7_800.0, 16_400.0);
    let raw_scale = match inst.mesh_id {
        MESH_EARTH | MESH_EARTH_ATMOSPHERE => {
            if dist_m <= inst.radius_m * 4.0 {
                earth_r
            } else {
                let far = planet_horizon_scale(975.0, inst.radius_m, dist_m);
                let u = ((dist_m / inst.radius_m.max(1.0) - 4.0) / 11.0).clamp(0.0, 1.0);
                earth_r + u * (far - earth_r)
            }
        }
        MESH_MOON => planet_horizon_scale(3_600.0, inst.radius_m, dist_m),
        MESH_VENUS => planet_horizon_scale(825.0, inst.radius_m, dist_m),
        MESH_MARS => planet_horizon_scale(975.0, inst.radius_m, dist_m),
        MESH_JUPITER => planet_horizon_scale(2_325.0, inst.radius_m, dist_m),
        MESH_SATURN => planet_horizon_scale(2_025.0, inst.radius_m, dist_m),
        MESH_SUN => planet_horizon_scale(10_200.0, inst.radius_m, dist_m).max(6_300.0),
        MESH_STARMAN => planet_horizon_scale(120.0, 2_500.0, dist_m).min(420.0),
        _ => {
            let ang = (inst.radius_m / dist_m.max(inst.radius_m * 1.25)).clamp(0.02, 0.35);
            (shell_dist * ang).clamp(180.0, earth_r)
        }
    };
    let scale = if regime == ScaleRegime::PlanetaryWgs84
        && inst.mesh_id != MESH_EARTH
        && inst.mesh_id != MESH_EARTH_ATMOSPHERE
    {
        0.01
    } else {
        // Guarantee outer limb (shell_dist + scale * 1.016) always stays strictly inside 250 km far plane.
        let max_unclipped_scale =
            ((CELESTIAL_CAMERA_FAR_PLANE_M as f64 - 8_000.0 - shell_dist) / ATMOSPHERE_AUTHORED_RADIUS)
                .max(1.0);
        raw_scale.min(max_unclipped_scale).max(0.5)
    };
    Placement {
        id: inst.mesh_id.to_string(),
        translation,
        rotation: sidereal_spin_quat(inst.mesh_id, sim_seconds),
        scale: [scale, scale, scale],
    }
}
