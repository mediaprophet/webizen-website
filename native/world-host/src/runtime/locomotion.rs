//! Playable locomotion, deterministic 600 m catchment terrain physics,
//! catchment-to-orbit flight, and mobile virtual joystick normalization.
//! Generic player only: no per-scene or per-species hardcoding.

use super::macros::{self, DEFAULT_HITCH_RADIUS_M};
use super::ocs_frames::{select_regime_with_hysteresis, ScaleRegime};
use qualia_core_db::render::camera::{
    orbit_view_projection_hor_plus, CAMERA_TAN_HALF_FOV, DEFAULT_MIN_HORIZ_FOV_RAD,
};
use serde_json::json;
use std::cell::{Cell, RefCell};
use wasm_bindgen::JsValue;

/// Clip fade into SKL1 when the section is present. Missing clips are ignored.
const CLIP_FADE_S: f64 = 0.15;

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
pub const SPRINT_MULT: f64 = WALK_SPRINT_MPS / WALK_BASE_MPS;
pub const FLY_BASE_MPS: f64 = 8.0;
pub const FLY_SPRINT_MULT: f64 = 3.0;
pub const CREEK_WATER_LEVEL_M: f64 = 0.24;
pub const CATCHMENT_WATER_LEVEL_M: f64 = 0.88;
pub const CREEK_WADE_FACTOR: f64 = 0.58;
pub const SLOPE_CLAMP_DEG: f64 = 32.0;
pub const SLOPE_STEEP_DEG: f64 = 58.0;
pub const SLOPE_MIN_FACTOR: f64 = 0.22;
pub const JUMP_IMPULSE_MPS: f64 = 4.8;
pub const GRAVITY_MPS2: f64 = 12.0;
pub const CATCHMENT_HALF_SPAN_M: f64 = 298.0;
pub const OPEN_CORRIDOR_HALF_SPAN_M: f64 = 24_000.0;
pub const JOYSTICK_MAX_RADIUS_PX: f64 = 44.0;
pub const JOYSTICK_DEADZONE: f64 = 0.12;
const PITCH_LIMIT_WALK: f32 = 1.35;
const PITCH_LIMIT_FIRST_PERSON: f32 = 1.48;
const LOOK_SENSITIVITY: f32 = 0.0052;
const KEY_LOOK_RAD_PER_S: f32 = 1.65;
const PORTRAIT_OBSERVE_YAW_OFFSET_RAD: f64 = 0.52;
const PORTRAIT_OBSERVE_TARGET_X_OFFSET_M: f64 = 0.9;

#[inline]
fn wrap_yaw_pi(a: f32) -> f32 {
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
    /// Terrain-conforming 1st/3rd-person ground locomotion on the 600 m catchment.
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
fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Deterministic river centreline `x(z)` matching `site/world/living-world.vibe` and `terrain.js`.
pub fn catchment_river_x(z: f64) -> f64 {
    let oz = smoothstep(65.0, 125.0, z.abs());
    (z * 0.044).sin() * 10.0
        + (z * 0.095).sin() * 3.0
        + oz * ((z * 0.0175).sin() * 26.0 + (z * 0.0085 + 0.7).sin() * 14.0)
}

fn core_noise(x: f64, z: f64) -> f64 {
    (x * 0.11 + z * 0.07).sin() * 0.5
        + (x * 0.28 - z * 0.16).sin() * 0.22
        + (z * 0.39 + x * 0.2).cos() * 0.12
        + (x * 0.73 + z * 0.61).sin() * 0.05
}

fn core_height(x: f64, z: f64) -> f64 {
    let d = (x - catchment_river_x(z)).abs();
    let bank = 1.0 - (-(d / 9.0).powi(2)).exp();
    let bank_ch = 1.0 - (-(d / 6.5).powi(2)).exp();
    let valley = 0.35 + bank * (2.4 + (x.abs() - 15.0).max(0.0) * 0.22);
    let mountain = ((-z - 25.0) / 65.0).max(0.0).powf(1.4)
        * (7.0 + 12.0 * (x * 0.055 + 1.2).sin().powi(2));
    let channel_gap = 1.0 - smoothstep(-34.0, -48.0, z) * (1.0 - bank_ch);
    let m_masked = mountain * channel_gap;
    valley + m_masked + core_noise(x, z) * bank * (1.4 + m_masked * 0.17)
        - (-d * d / 16.0).exp() * 1.4
}

fn outer_height(x: f64, z: f64) -> f64 {
    let rx = catchment_river_x(z);
    let dx = x - rx;
    let d = dx.abs();
    let bend = -(z * 0.044).sin() * 0.45 - (z * 0.0175).sin() * 0.55;
    let bend_mag = bend.abs().clamp(0.0, 1.0);
    let w_ch = 4.8 + 2.0 * (z * 0.023 + 0.4).sin().powi(2);
    let cut_side = (dx * (-bend)) / (dx.abs() + 3.0);
    let bank_scale = w_ch + 3.2 - 1.6 * cut_side;
    let channel_t = smoothstep(2.0, bank_scale + 4.8, d);
    let bed_y = -0.50 - 0.95 * bend_mag + 0.12 * (z * 0.19).sin();
    let point_bar =
        (-cut_side).max(0.0) * (-((d - (w_ch + 1.8)) / 3.4).powi(2)).exp() * 0.95;

    let t1 = 1.95 + 0.55 * smoothstep(w_ch + 2.0, w_ch + 9.0, d);
    let t2 = t1 + 2.15 * smoothstep(24.0, 35.0, d);
    let flood_micro = 0.20 * (x * 0.07 + z * 0.05).sin() + 0.10 * (x * 0.15 - z * 0.11).cos();
    let floodplain_y = t2 + flood_micro;

    let slope_d = ((d - 46.0) / 220.0).clamp(0.0, 1.25);
    let woodland_base = 21.0 * slope_d.powf(1.15);
    let woodland_undulation = (2.5 * (x * 0.021 + 0.4).sin() * (z * 0.019 - 0.3).cos()
        + 1.3 * (x * 0.047 - z * 0.039).sin()
        + 0.55 * core_noise(x * 0.55, z * 0.55))
        * smoothstep(32.0, 75.0, d);

    let n_rise = smoothstep(-95.0, -280.0, z);
    let n_ridge_profile = 40.0
        * n_rise.powf(1.22)
        * (0.78 + 0.22 * (x * 0.018 + 1.1).sin() * (x * 0.009).cos());
    let n_terrace = n_ridge_profile
        + 1.9 * (n_ridge_profile * 0.55).sin() * n_rise * smoothstep(45.0, 90.0, d);

    let e_headland_x = smoothstep(115.0, 275.0, x);
    let e_headland_z = smoothstep(-140.0, 40.0, z) * (1.0 - 0.35 * smoothstep(200.0, 300.0, z));
    let e_headland = 30.0 * e_headland_x * e_headland_z * (0.82 + 0.18 * (z * 0.025 - 0.5).cos());
    let e_bench = e_headland + 1.5 * (e_headland * 0.6).sin() * e_headland_x;

    let g_z_line = -55.0 + (x + 75.0) * 0.72;
    let g_dist = (z - g_z_line).abs();
    let g_along = smoothstep(-68.0, -120.0, x) * (1.0 - smoothstep(-245.0, -295.0, x));
    let g_carve = 10.5 * g_along * (-(g_dist / 26.0).powi(2)).exp();
    let g_flank = 5.0 * g_along * (-((g_dist - 42.0) / 18.0).powi(2)).exp();

    let slope_y = woodland_base + woodland_undulation + n_terrace + e_bench - g_carve + g_flank;
    let land_y = floodplain_y + slope_y.max(0.0) * smoothstep(38.0, 72.0, d);
    bed_y + point_bar + (land_y - bed_y - point_bar) * channel_t
}

fn natural_height(x: f64, z: f64) -> f64 {
    let r = (x * x + z * z).sqrt();
    let s_outer = smoothstep(68.0, 112.0, r);
    let c = core_height(x, z);
    if s_outer <= 0.0 {
        return c;
    }
    let o = outer_height(x, z);
    c + (o - c) * s_outer
}

/// Deterministic `600 m x 600 m` catchment heightfield matching `site/world/living-world.vibe`.
pub fn catchment_height_at(x: f64, z: f64) -> f64 {
    let d = ((x + 22.0) * (x + 22.0) + (z - 28.0) * (z - 28.0)).sqrt();
    let level = natural_height(-22.0, 28.0);
    let t = ((d - 8.0) / 5.0).clamp(0.0, 1.0);
    level + (natural_height(x, z) - level) * t * t * (3.0 - 2.0 * t)
}

/// Ground datum under `(x, z)` — live Plenum `.m64` ground when mounted, catchment heightfield inside the valley, outer relief beyond.
pub fn terrain_datum_at(x: f64, z: f64) -> f64 {
    #[cfg(all(target_arch = "wasm32", not(test)))]
    if let Some(sample) = super::plenum_world::sample_live_plenum_ground(x, z) {
        let h = sample.effective_elevation_m;
        if h.is_finite() {
            return h;
        }
    }
    if x.abs() <= 600.0 && z.abs() <= 600.0 {
        catchment_height_at(x, z)
    } else {
        outer_height(x, z)
    }
}

/// Compact zero-sink bilinear upper-envelope (`17 x 21`, millimetres) of the mounted
/// `canberra-reference-terrain` mesh (`reference-terrain-model.10d`, SHA-256 `bb895e81...`),
/// which overlaps the woodland catchment across `x in [-30.68..30.16], z in [-36.91..37.43]`
/// and forms the pale beige clearing surface rising up to `4.53 m` behind the camper (`B4-04`).
const REF_TERRAIN_X0: f64 = -30.675497;
const REF_TERRAIN_X1: f64 = 30.155573;
const REF_TERRAIN_Z0: f64 = -36.914577;
const REF_TERRAIN_Z1: f64 = 37.434505;
const REF_TERRAIN_NX: usize = 17;
const REF_TERRAIN_NZ: usize = 21;
const REF_TERRAIN_MM: [[u16; REF_TERRAIN_NX]; REF_TERRAIN_NZ] = [
    [ 934, 1101, 1167, 1201, 1446, 1757, 2130, 1895, 2242, 2334, 2267, 2267, 2367, 2400, 2334, 2167, 2034],
    [1134, 1167, 1401, 1401, 1464, 1767, 1965, 2403, 2350, 2483, 2639, 2618, 2632, 2702, 2567, 2067, 1934],
    [1367, 1534, 2034, 2151, 1875, 1933, 1883, 2101, 2364, 2600, 2768, 2953, 3010, 2872, 2534, 2034, 1934],
    [1734, 1934, 2300, 2486, 2017, 1972, 1975, 2061, 2287, 2608, 2996, 3125, 3010, 2605, 2300, 1967, 1701],
    [1867, 2501, 2534, 2519, 2151, 2117, 2362, 2403, 2447, 2701, 3122, 2985, 2845, 2300, 2100, 1667, 1401],
    [2034, 2534, 2634, 2478, 2312, 2256, 2429, 2511, 2712, 3118, 3346, 3309, 3042, 2435, 2067, 1634, 1467],
    [2434, 2567, 2801, 2750, 2620, 2545, 2600, 2694, 2860, 2968, 3151, 3481, 3683, 2963, 2434, 2300, 1834],
    [2001, 2467, 2701, 2931, 3067, 2992, 3145, 2898, 2770, 2686, 2624, 3330, 3642, 3517, 2734, 2434, 1967],
    [2334, 2600, 2934, 3142, 3523, 3700, 3495, 3414, 2917, 2185, 2223, 2582, 2791, 2919, 2400, 2100, 1500],
    [2801, 2967, 3213, 3180, 3796, 4202, 3767, 3053, 2551, 2084, 1804, 1934, 2167, 2067, 1901, 1434, 1534],
    [3334, 3334, 3370, 3687, 4023, 4242, 3771, 3071, 2928, 2213, 1774, 1502, 1500, 1401, 1401, 1867, 1600],
    [3200, 3322, 3481, 4115, 4330, 4095, 3545, 2859, 2616, 2293, 1607, 1277, 1267, 1067, 1367, 1534, 1600],
    [3001, 3387, 4037, 4584, 4705, 3776, 3363, 3044, 2386, 1973, 1760, 1439, 1544, 1334, 1401, 1467, 1434],
    [3167, 3516, 4055, 4283, 4286, 3487, 2916, 2911, 2009, 1999, 1685, 2090, 1517,  935,  901,  800,  800],
    [2867, 3411, 4251, 3722, 3296, 2622, 2316, 1777, 1306, 1399, 1666, 1940, 1499,  970,  734,  567,  800],
    [3001, 3181, 3561, 2980, 2367, 1934, 1667, 1267, 1034, 1323, 2010, 1937, 1107,  684,  434,  567,  834],
    [2300, 2400, 2334, 2267, 1967, 1834, 1667, 1300,  934, 1363, 1554, 1769, 1082,  509,  430,  567,  767],
    [1867, 1934, 1800, 1800, 1734, 1534, 1534, 1167,  967, 1479, 1023,  997,  676,  428,  407,  468,  634],
    [1467, 1634, 1667, 1467, 1500, 1367, 1134, 1034, 1034, 1188,  867,  600,  615,  509,  411,  404,  487],
    [1467, 1800, 1434, 1234, 1300,  967,  767,  934,  767,  401,  688,  648,  940,  636,  485,  414,  436],
    [1534, 1767, 1500, 1234, 1101,  867,  934,  601,  500,  291,  588,  719, 1102,  777,  650,  555,  488],
];

/// Sample the bilinear upper-envelope elevation (metres) of `canberra-reference-terrain`
/// (`reference-terrain-model.10d`) when `(x, z)` lies inside its footprint.
pub fn reference_terrain_surface_y(x: f64, z: f64) -> Option<f64> {
    if !(REF_TERRAIN_X0..=REF_TERRAIN_X1).contains(&x)
        || !(REF_TERRAIN_Z0..=REF_TERRAIN_Z1).contains(&z)
    {
        return None;
    }
    let dx = (REF_TERRAIN_X1 - REF_TERRAIN_X0) / ((REF_TERRAIN_NX - 1) as f64);
    let dz = (REF_TERRAIN_Z1 - REF_TERRAIN_Z0) / ((REF_TERRAIN_NZ - 1) as f64);
    let fx = (x - REF_TERRAIN_X0) / dx;
    let fz = (z - REF_TERRAIN_Z0) / dz;
    let ix = (fx.floor() as usize).min(REF_TERRAIN_NX - 2);
    let iz = (fz.floor() as usize).min(REF_TERRAIN_NZ - 2);
    let tx = (fx - ix as f64).clamp(0.0, 1.0);
    let tz = (fz - iz as f64).clamp(0.0, 1.0);
    let h00 = REF_TERRAIN_MM[iz][ix] as f64;
    let h10 = REF_TERRAIN_MM[iz][ix + 1] as f64;
    let h01 = REF_TERRAIN_MM[iz + 1][ix] as f64;
    let h11 = REF_TERRAIN_MM[iz + 1][ix + 1] as f64;
    let y_mm = (h00 * (1.0 - tx) + h10 * tx) * (1.0 - tz)
        + (h01 * (1.0 - tx) + h11 * tx) * tz;
    Some(y_mm * 0.001)
}

/// Safe walkable ground height with dry-ground floor clamps (`P0-05` / `B4-04`):
/// - Inside the camp terrace (`x in [-34.0..-8.0], z in [16.0..40.0]`),
///   clamps the floor to at least the campsite terrace elevation (with a smooth 2.5 m outer
///   feather) so the explorer never sinks below the clearing ground surface.
/// - Across the overlapping pale beige `canberra-reference-terrain` clearing behind the camper
///   (`x in [-30.68..30.16], z in [-36.91..37.43]`, where `reference-terrain-model.10d` rises
///   up to `4.53 m` above `habitat-terrain`'s `2.0..3.1 m` dip), clamps feet to at least
///   `reference_terrain_surface_y(x, z)` when on the woodland catchment (`h < 20.0 m`) and outside
///   the low wading channel (`river_dist > 7.5 || ref_y >= 2.2`).
/// - On dry camp/bank zones outside the active creek channel (`|x - river_x(z)| > 7.5 m`),
///   clamps the floor to at least `CATCHMENT_WATER_LEVEL_M + 0.05` so the explorer only wades
///   when genuinely in the creek channel.
pub fn safe_walk_ground_height(x: f64, z: f64, raw_h: f64) -> f64 {
    let mut h = if raw_h.is_finite() {
        raw_h
    } else {
        catchment_height_at(x, z)
    };
    const FEATHER_M: f64 = 2.5;
    if (-34.0 - FEATHER_M..=-8.0 + FEATHER_M).contains(&x)
        && (16.0 - FEATHER_M..=40.0 + FEATHER_M).contains(&z)
    {
        let dx = if x < -34.0 {
            -34.0 - x
        } else if x > -8.0 {
            x - (-8.0)
        } else {
            0.0
        };
        let dz = if z < 16.0 {
            16.0 - z
        } else if z > 40.0 {
            z - 40.0
        } else {
            0.0
        };
        let outside_dist = dx.hypot(dz);
        let blend = 1.0 - smoothstep(0.0, FEATHER_M, outside_dist);
        let clearing_floor = natural_height(-22.0, 28.0);
        if clearing_floor > h {
            h += (clearing_floor - h) * blend;
        }
    }
    let river_dist = (x - catchment_river_x(z)).abs();
    if h < 20.0 {
        if let Some(ref_y) = reference_terrain_surface_y(x, z) {
            if river_dist > 7.5 || ref_y >= 2.2 {
                h = h.max(ref_y);
            }
        }
    }
    if river_dist > 7.5 {
        h = h.max(CATCHMENT_WATER_LEVEL_M + 0.05);
    }
    h
}

/// Upward unit normal of the catchment soil at `(x, z)` from a 0.45 m finite difference.
pub fn catchment_normal_at(x: f64, z: f64) -> [f32; 3] {
    const EPS: f64 = 0.45;
    let h_l = catchment_height_at(x - EPS, z);
    let h_r = catchment_height_at(x + EPS, z);
    let h_d = catchment_height_at(x, z - EPS);
    let h_u = catchment_height_at(x, z + EPS);
    let nx = -(h_r - h_l) / (2.0 * EPS);
    let nz = -(h_u - h_d) / (2.0 * EPS);
    let ny = 1.0;
    let len = (nx * nx + ny * ny + nz * nz).sqrt();
    if !len.is_finite() || len < 1e-9 {
        return [0.0, 1.0, 0.0];
    }
    [(nx / len) as f32, (ny / len) as f32, (nz / len) as f32]
}

/// Slope angle in radians of the catchment soil at `(x, z)` (`0` = level).
pub fn catchment_slope_rad_at(x: f64, z: f64) -> f32 {
    catchment_normal_at(x, z)[1].clamp(0.0, 1.0).acos()
}

/// Four-wheel contact plane on `height_at`: mean soil Y plus pitch/roll for angulating ground.
pub fn sample_contact_plane(
    cx: f64,
    cz: f64,
    yaw_rad: f64,
    half_wheelbase: f64,
    half_track: f64,
    height_at: impl Fn(f64, f64) -> f64,
) -> (f64, f64, f64) {
    let fx = -yaw_rad.sin();
    let fz = -yaw_rad.cos();
    let lx = -yaw_rad.cos();
    let lz = yaw_rad.sin();
    let h_c = height_at(cx, cz);
    let h_fl = height_at(
        cx + fx * half_wheelbase + lx * half_track,
        cz + fz * half_wheelbase + lz * half_track,
    );
    let h_fr = height_at(
        cx + fx * half_wheelbase - lx * half_track,
        cz + fz * half_wheelbase - lz * half_track,
    );
    let h_rl = height_at(
        cx - fx * half_wheelbase + lx * half_track,
        cz - fz * half_wheelbase + lz * half_track,
    );
    let h_rr = height_at(
        cx - fx * half_wheelbase - lx * half_track,
        cz - fz * half_wheelbase - lz * half_track,
    );
    let h_front = 0.5 * (h_fl + h_fr);
    let h_rear = 0.5 * (h_rl + h_rr);
    let h_left = 0.5 * (h_fl + h_rl);
    let h_right = 0.5 * (h_fr + h_rr);
    let avg_y = 0.25 * (h_fl + h_fr + h_rl + h_rr);
    let pitch = (h_rear - h_front)
        .atan2(2.0 * half_wheelbase.max(0.05))
        .clamp(-0.35, 0.35);
    let roll = (h_left - h_right)
        .atan2(2.0 * half_track.max(0.05))
        .clamp(-0.28, 0.28);
    (avg_y.max(h_c), pitch, roll)
}

/// Directional uphill slope angle in degrees between two planar samples.
pub fn catchment_slope_deg(x0: f64, z0: f64, x1: f64, z1: f64) -> f64 {
    let ds = ((x1 - x0) * (x1 - x0) + (z1 - z0) * (z1 - z0)).sqrt();
    if ds < 1e-6 || !ds.is_finite() {
        return 0.0;
    }
    let dh = (catchment_height_at(x1, z1) - catchment_height_at(x0, z0)).max(0.0);
    (dh / ds).atan().to_degrees()
}

/// Walk speed multiplier for slopes `> 32 deg`, slowing gently without hard-stopping.
pub fn slope_speed_factor(slope_deg: f64) -> f64 {
    if !slope_deg.is_finite() || slope_deg <= SLOPE_CLAMP_DEG {
        return 1.0;
    }
    let t = smoothstep(SLOPE_CLAMP_DEG, SLOPE_STEEP_DEG, slope_deg);
    1.0 - t * (1.0 - SLOPE_MIN_FACTOR)
}

/// Gentle creek-wading resistance when terrain elevation `y <= 0.24 m`.
pub fn creek_wade_factor(ground_y: f64) -> f64 {
    if ground_y.is_finite() && ground_y <= CREEK_WATER_LEVEL_M {
        CREEK_WADE_FACTOR
    } else {
        1.0
    }
}

/// Altitude-scaled flight speed accelerating smoothly with altitude AGL:
/// `8 m/s` near ground, `~60 m/s` at valley altitude (`~85 m`), `~450 m/s` at `500 m`,
/// and smoothly into orbital/heliocentric speeds, with a `3x` Shift boost.
pub fn fly_speed_mps(altitude_m: f64, sprint: bool) -> f64 {
    let alt = if altitude_m.is_finite() {
        altitude_m.max(0.0)
    } else {
        0.0
    };
    let base = FLY_BASE_MPS + 0.50 * alt + 0.35 * alt * (1.0 + alt / 250.0).ln();
    if sprint {
        base * FLY_SPRINT_MULT
    } else {
        base
    }
}

/// Normalize virtual thumbstick offset `(dx, dy)` in CSS pixels into `[strafe_right, forward]`
/// within the unit circle, applying a smooth deadzone so small jitter stays zero.
/// Screen-up (`dy < 0`) maps to positive `forward`.
pub fn normalize_joystick(dx: f64, dy: f64, max_radius: f64, deadzone: f64) -> [f64; 2] {
    if !dx.is_finite()
        || !dy.is_finite()
        || !max_radius.is_finite()
        || max_radius <= 1e-6
        || !deadzone.is_finite()
    {
        return [0.0, 0.0];
    }
    let dz = deadzone.clamp(0.0, 0.95);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-9 {
        return [0.0, 0.0];
    }
    let mag = (len / max_radius).clamp(0.0, 1.0);
    if mag <= dz {
        return [0.0, 0.0];
    }
    let scaled = (mag - dz) / (1.0 - dz);
    let ux = dx / len;
    let uy = -dy / len;
    [ux * scaled, uy * scaled]
}

/// Aspect-ratio-aware initial `ObserveOrbit` framing offset `(yaw_rad, target_x_m)` for
/// portrait viewports (`viewport_width < viewport_height`). Leaves landscape / desktop
/// (`viewport_width >= viewport_height`) framing untouched `(0.0, 0.0)`.
pub fn portrait_observe_framing_offset(viewport_width: f64, viewport_height: f64) -> (f32, f32) {
    if !viewport_width.is_finite()
        || !viewport_height.is_finite()
        || viewport_width <= 0.0
        || viewport_height <= 0.0
        || viewport_width >= viewport_height
    {
        return (0.0, 0.0);
    }
    let aspect = (viewport_width / viewport_height).clamp(0.25, 1.0);
    let t = ((1.0 - aspect) / 0.45).clamp(0.0, 1.0);
    let smooth = t * t * (3.0 - 2.0 * t);
    (
        (PORTRAIT_OBSERVE_YAW_OFFSET_RAD * smooth) as f32,
        (PORTRAIT_OBSERVE_TARGET_X_OFFSET_M * smooth) as f32,
    )
}

/// Apply the portrait observe offset to `(yaw, target)` when `viewport_width < viewport_height`.
pub fn apply_portrait_observe_offset(
    yaw: f32,
    target: [f32; 3],
    viewport_width: f64,
    viewport_height: f64,
) -> (f32, [f32; 3]) {
    let (dyaw, dtx) = portrait_observe_framing_offset(viewport_width, viewport_height);
    (yaw + dyaw, [target[0] + dtx, target[1], target[2]])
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
    pub const fn as_str(self) -> &'static str {
        match self {
            ExplorerPosture::Standing => "standing",
            ExplorerPosture::Crouching => "crouching",
            ExplorerPosture::Sitting => "sitting",
        }
    }
}

/// Pure-Rust kinematic state for WalkExplore and FlyGlide modes.
#[derive(Clone, Debug)]
pub struct LocomotionCore {
    pub mode: MovementMode,
    pub posture: ExplorerPosture,
    pub pos: [f64; 3],
    pub vel_y: f64,
    pub grounded: bool,
    pub eye_y: f64,
    pub yaw: f32,
    pub pitch: f32,
    pub walk_zoom: f32,
    pub fly_zoom: f32,
    pub keys_forward: bool,
    pub keys_back: bool,
    pub keys_left: bool,
    pub keys_right: bool,
    pub keys_up: bool,
    pub keys_down: bool,
    pub keys_sprint: bool,
    pub look_left: bool,
    pub look_right: bool,
    pub look_up: bool,
    pub look_down: bool,
    pub joystick: [f64; 2],
    pub walk_goal: Option<[f64; 2]>,
    pub last_move_dir: [f64; 2],
    pub last_slope_deg: f64,
    pub last_speed_mps: f64,
    pub regime: ScaleRegime,
    pub rhizosphere_xray: bool,
    pub anatomy_xray: bool,
    pub third_person: bool,
    pub observer_saved: Option<[f32; 6]>,
    pub last_camera_target: [f32; 3],
    pub smoothed_cam_target: [f64; 3],
    pub character: super::character::ExplorerCharacter,
    pub portrait_framing_applied: bool,
}

impl Default for LocomotionCore {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_arch = "wasm32")]
fn active_walk_bounds_and_height(x: f64, z: f64) -> (f64, f64, f64, f64, f64) {
    let span = OPEN_CORRIDOR_HALF_SPAN_M;
    if let Some((h, min_x, max_x, min_z, max_z)) = super::play::drive_region_terrain_at(x, z) {
        let ground = if x.abs() <= 305.0 && z.abs() <= 305.0 {
            safe_walk_ground_height(x, z, h)
        } else {
            h
        };
        return (
            ground,
            min_x.min(-span),
            max_x.max(span),
            min_z.min(-span),
            max_z.max(span),
        );
    }
    #[cfg(not(test))]
    if let Some(sample) = super::plenum_world::sample_live_plenum_ground(x, z) {
        let plenum_h = sample.effective_elevation_m;
        if plenum_h.is_finite() {
            let ground = if x.abs() <= 305.0 && z.abs() <= 305.0 {
                safe_walk_ground_height(x, z, plenum_h)
            } else {
                plenum_h
            };
            return (ground, -span, span, -span, span);
        }
    }
    let fallback_raw = catchment_height_at(x, z);
    let ground = if x.abs() <= 305.0 && z.abs() <= 305.0 {
        safe_walk_ground_height(x, z, fallback_raw)
    } else {
        fallback_raw
    };
    (ground, -span, span, -span, span)
}

#[cfg(not(target_arch = "wasm32"))]
fn active_walk_bounds_and_height(x: f64, z: f64) -> (f64, f64, f64, f64, f64) {
    let span = OPEN_CORRIDOR_HALF_SPAN_M;
    let fallback_raw = catchment_height_at(x, z);
    let ground = if x.abs() <= 305.0 && z.abs() <= 305.0 {
        safe_walk_ground_height(x, z, fallback_raw)
    } else {
        fallback_raw
    };
    (ground, -span, span, -span, span)
}

impl LocomotionCore {
    pub fn new() -> Self {
        let ground = safe_walk_ground_height(-22.0, 28.0, catchment_height_at(-22.0, 28.0));
        let mut character = super::character::ExplorerCharacter::default();
        character.set_perspective(super::character::CameraPerspective::FirstPerson);
        Self {
            mode: MovementMode::ObserveOrbit,
            posture: ExplorerPosture::Standing,
            pos: [-22.0, ground, 28.0],
            vel_y: 0.0,
            grounded: true,
            eye_y: ground + EYE_HEIGHT_M,
            yaw: 0.63275,
            pitch: 0.17555,
            walk_zoom: FIRST_PERSON_WALK_ZOOM,
            fly_zoom: 0.25,
            keys_forward: false,
            keys_back: false,
            keys_left: false,
            keys_right: false,
            keys_up: false,
            keys_down: false,
            keys_sprint: false,
            look_left: false,
            look_right: false,
            look_up: false,
            look_down: false,
            joystick: [0.0, 0.0],
            walk_goal: None,
            last_move_dir: [0.0, 0.0],
            last_slope_deg: 0.0,
            last_speed_mps: 0.0,
            regime: ScaleRegime::LocalEnu,
            rhizosphere_xray: false,
            anatomy_xray: false,
            third_person: false,
            observer_saved: None,
            last_camera_target: [-22.0, (ground + EYE_HEIGHT_M) as f32, 28.0],
            smoothed_cam_target: [-22.0, ground + EYE_HEIGHT_M, 28.0],
            character,
            portrait_framing_applied: false,
        }
    }

    #[inline]
    pub fn pitch_limit(&self) -> f32 {
        if self.mode == MovementMode::WalkExplore && !self.third_person {
            PITCH_LIMIT_FIRST_PERSON
        } else if self.mode == MovementMode::FlyGlide && !self.third_person {
            PITCH_LIMIT_FIRST_PERSON
        } else {
            PITCH_LIMIT_WALK
        }
    }

    /// Current camera perspective tag (`"first-person"` or `"third-person-chase"`).
    pub const fn perspective_str(&self) -> &'static str {
        if self.third_person {
            "third-person-chase"
        } else {
            "first-person"
        }
    }

    /// Toggle `FirstPerson` <-> `ThirdPersonChase` perspective, updating walk chase zoom.
    pub fn toggle_perspective(&mut self) -> bool {
        self.set_third_person(!self.third_person)
    }

    /// Explicitly set `ThirdPersonChase` (`true`) or `FirstPerson` (`false`).
    pub fn set_third_person(&mut self, third_person: bool) -> bool {
        self.third_person = third_person;
        self.walk_zoom = if third_person {
            THIRD_PERSON_WALK_ZOOM
        } else {
            FIRST_PERSON_WALK_ZOOM
        };
        self.character.set_perspective(
            super::character::CameraPerspective::from_third_person_flag(third_person),
        );
        self.smoothed_cam_target = self.desired_walk_target_f64();
        let lim = self.pitch_limit();
        self.pitch = self.pitch.clamp(-lim, lim);
        self.third_person
    }

    /// Toggle human anatomy X-Ray layer (`Integument` <-> `AnatomyXRay`).
    pub fn toggle_anatomy_xray(&mut self) -> bool {
        self.anatomy_xray = !self.anatomy_xray;
        self.character
            .set_anatomy_xray(super::character::AnatomyXRayMode::from_bool(self.anatomy_xray));
        self.anatomy_xray
    }

    /// Explicitly set human anatomy X-Ray active state.
    pub fn set_anatomy_xray(&mut self, active: bool) -> bool {
        self.anatomy_xray = active;
        self.character
            .set_anatomy_xray(super::character::AnatomyXRayMode::from_bool(active));
        self.anatomy_xray
    }

    pub fn clear_inputs(&mut self) {
        self.keys_forward = false;
        self.keys_back = false;
        self.keys_left = false;
        self.keys_right = false;
        self.keys_up = false;
        self.keys_down = false;
        self.keys_sprint = false;
        self.look_left = false;
        self.look_right = false;
        self.look_up = false;
        self.look_down = false;
        self.joystick = [0.0, 0.0];
        self.walk_goal = None;
    }

    pub fn set_mode(
        &mut self,
        next: MovementMode,
        cam_yaw: f32,
        cam_pitch: f32,
        cam_zoom: f32,
        cam_target: [f32; 3],
    ) -> bool {
        if self.mode == next {
            return false;
        }
        let prev = self.mode;
        if prev == MovementMode::ObserveOrbit {
            self.observer_saved = Some([
                cam_yaw,
                cam_pitch,
                cam_zoom,
                cam_target[0],
                cam_target[1],
                cam_target[2],
            ]);
            self.yaw = wrap_yaw_pi(cam_yaw);
            let lim = self.pitch_limit();
            self.pitch = cam_pitch.clamp(-lim, lim);
            let (_, min_x, max_x, min_z, max_z) =
                active_walk_bounds_and_height(cam_target[0] as f64, cam_target[2] as f64);
            let mut x = (cam_target[0] as f64).clamp(min_x, max_x);
            let mut z = (cam_target[2] as f64).clamp(min_z, max_z);
            if next == MovementMode::WalkExplore
                && (x - (-22.0)).hypot(z - 28.0) < 3.8
            {
                // Step clear of the Jayco camper footprint into the open clearing beside the Passat
                x = -25.6;
                z = 31.4;
            }
            let (ground, _, _, _, _) = active_walk_bounds_and_height(x, z);
            if next == MovementMode::FlyGlide {
                let start_y = (cam_target[1] as f64).max(ground + 4.0);
                self.pos = [x, start_y, z];
                self.eye_y = start_y;
            } else {
                self.pos = [x, ground, z];
                self.eye_y = ground + EYE_HEIGHT_M;
            }
        } else if next == MovementMode::WalkExplore {
            let (_, min_x, max_x, min_z, max_z) =
                active_walk_bounds_and_height(self.pos[0], self.pos[2]);
            let x = self.pos[0].clamp(min_x, max_x);
            let z = self.pos[2].clamp(min_z, max_z);
            let (ground, _, _, _, _) = active_walk_bounds_and_height(x, z);
            self.pos = [x, ground, z];
            self.eye_y = ground + EYE_HEIGHT_M;
        } else if next == MovementMode::FlyGlide {
            let (ground, _, _, _, _) = active_walk_bounds_and_height(self.pos[0], self.pos[2]);
            self.pos[1] = self.eye_y.max(ground + EYE_HEIGHT_M);
            self.eye_y = self.pos[1];
        }
        self.vel_y = 0.0;
        self.grounded = true;
        self.clear_inputs();
        self.mode = next;
        let lim = self.pitch_limit();
        self.pitch = self.pitch.clamp(-lim, lim);
        self.smoothed_cam_target = self.desired_walk_target_f64();
        self.regime = select_regime_with_hysteresis(self.regime, self.altitude_m());
        true
    }

    /// Resolve restored `ObserveOrbit` camera `(yaw, pitch, zoom, target)` centered smoothly
    /// above the explorer's current `(pos[0], ground + 1.5, pos[2])` with `zoom >= 12.0 m`
    /// and `pitch >= 0.24 rad` (`CAM-09`).
    pub fn take_restored_observer_camera(&mut self) -> (f32, f32, f32, [f32; 3]) {
        let (ground, _, _, _, _) = active_walk_bounds_and_height(self.pos[0], self.pos[2]);
        let target = [
            self.pos[0] as f32,
            (ground + 1.5) as f32,
            self.pos[2] as f32,
        ];
        if let Some([saved_yaw, saved_pitch, saved_zoom, ..]) = self.observer_saved.take() {
            (
                wrap_yaw_pi(saved_yaw),
                saved_pitch.clamp(0.24, 1.40),
                saved_zoom.max(12.0),
                target,
            )
        } else {
            (
                wrap_yaw_pi(self.yaw),
                self.pitch.max(0.28).min(1.35),
                16.0,
                target,
            )
        }
    }

    pub fn trigger_hop(&mut self) {
        if self.mode == MovementMode::WalkExplore && self.grounded {
            self.posture = ExplorerPosture::Standing;
            self.vel_y = JUMP_IMPULSE_MPS;
            self.grounded = false;
        }
    }

    pub fn set_posture(&mut self, posture: ExplorerPosture) {
        self.posture = posture;
        if posture == ExplorerPosture::Sitting {
            self.walk_goal = None;
            self.keys_sprint = false;
        }
    }

    pub fn toggle_crouch(&mut self) -> ExplorerPosture {
        self.posture = if self.posture == ExplorerPosture::Crouching {
            ExplorerPosture::Standing
        } else {
            self.keys_sprint = false;
            ExplorerPosture::Crouching
        };
        self.posture
    }

    pub fn toggle_sit(&mut self) -> ExplorerPosture {
        self.posture = if self.posture == ExplorerPosture::Sitting {
            ExplorerPosture::Standing
        } else {
            self.walk_goal = None;
            self.keys_sprint = false;
            ExplorerPosture::Sitting
        };
        self.posture
    }

    pub fn apply_look_delta(&mut self, dx: f32, dy: f32) {
        if !dx.is_finite() || !dy.is_finite() {
            return;
        }
        let lim = self.pitch_limit();
        self.yaw = wrap_yaw_pi(self.yaw - dx * LOOK_SENSITIVITY);
        self.pitch = (self.pitch + dy * LOOK_SENSITIVITY).clamp(-lim, lim);
    }

    pub fn apply_zoom_delta(&mut self, dy: f32) {
        if !dy.is_finite() {
            return;
        }
        let scale = (dy * 0.001).exp();
        match self.mode {
            MovementMode::WalkExplore => {
                self.walk_zoom = (self.walk_zoom * scale).clamp(FIRST_PERSON_WALK_ZOOM, 14.0);
                let now_third = self.walk_zoom >= 0.45;
                if now_third != self.third_person {
                    self.third_person = now_third;
                    self.character.set_perspective(
                        super::character::CameraPerspective::from_third_person_flag(now_third),
                    );
                }
            }
            MovementMode::FlyGlide => {
                self.fly_zoom = (self.fly_zoom * scale).clamp(0.15, 24.0);
            }
            MovementMode::ObserveOrbit | MovementMode::DriveVehicle => {}
        }
    }

    pub fn active_zoom(&self) -> f32 {
        match self.mode {
            MovementMode::WalkExplore => self.walk_zoom,
            MovementMode::FlyGlide => self.fly_zoom,
            MovementMode::ObserveOrbit => 16.0,
            MovementMode::DriveVehicle => 6.5,
        }
    }

    /// Desired walk camera target in world `f64` ENU:
    /// - 3rd-person (`third_person == true`): `+0.36 m` right-shoulder lateral offset & `-0.10 m`
    ///   vertical framing drop so the avatar stands in the left-center third of the viewport.
    /// - 1st-person (`third_person == false`): exact anatomical mid-eye `[pos.x, eye_y, pos.z]`.
    pub fn desired_walk_target_f64(&self) -> [f64; 3] {
        if self.mode == MovementMode::WalkExplore && self.third_person {
            let right_x = (self.yaw as f64).cos();
            let right_z = -(self.yaw as f64).sin();
            [
                self.pos[0] + right_x * SHOULDER_LATERAL_OFFSET_M,
                self.eye_y - SHOULDER_VERTICAL_DROP_M,
                self.pos[2] + right_z * SHOULDER_LATERAL_OFFSET_M,
            ]
        } else {
            [self.pos[0], self.eye_y, self.pos[2]]
        }
    }

    pub fn eye_target(&self) -> [f32; 3] {
        let t = self.desired_walk_target_f64();
        [t[0] as f32, t[1] as f32, t[2] as f32]
    }

    pub fn ground_y(&self) -> f64 {
        active_walk_bounds_and_height(self.pos[0], self.pos[2]).0
    }

    pub fn altitude_m(&self) -> f64 {
        (self.eye_y - self.ground_y()).max(0.0)
    }

    pub fn is_wading(&self) -> bool {
        self.mode == MovementMode::WalkExplore && self.pos[1] <= CREEK_WATER_LEVEL_M
    }

    pub fn keydown(&mut self, key: &str, shift: bool, ctrl: bool) -> bool {
        if shift {
            self.keys_sprint = true;
            if self.posture != ExplorerPosture::Standing {
                self.posture = ExplorerPosture::Standing;
            }
        }
        if ctrl && self.mode == MovementMode::FlyGlide {
            self.keys_down = true;
        }
        if matches!(key, "v" | "V" | "KeyV") && self.mode != MovementMode::ObserveOrbit {
            self.toggle_perspective();
            return true;
        }
        if matches!(self.mode, MovementMode::ObserveOrbit | MovementMode::DriveVehicle) {
            return false;
        }
        match key {
            "w" | "W" | "KeyW" => {
                self.keys_forward = true;
                self.walk_goal = None;
                if self.posture == ExplorerPosture::Sitting {
                    self.posture = ExplorerPosture::Standing;
                }
                true
            }
            "s" | "S" | "KeyS" => {
                self.keys_back = true;
                self.walk_goal = None;
                if self.posture == ExplorerPosture::Sitting {
                    self.posture = ExplorerPosture::Standing;
                }
                true
            }
            "a" | "A" | "KeyA" => {
                self.keys_left = true;
                self.walk_goal = None;
                if self.posture == ExplorerPosture::Sitting {
                    self.posture = ExplorerPosture::Standing;
                }
                true
            }
            "d" | "D" | "KeyD" => {
                self.keys_right = true;
                self.walk_goal = None;
                if self.posture == ExplorerPosture::Sitting {
                    self.posture = ExplorerPosture::Standing;
                }
                true
            }
            " " | "Space" | "Spacebar" => {
                self.keys_up = true;
                if self.mode == MovementMode::WalkExplore {
                    self.trigger_hop();
                }
                true
            }
            "q" | "Q" | "KeyQ" => {
                if self.mode == MovementMode::FlyGlide {
                    self.keys_down = true;
                    true
                } else {
                    false
                }
            }
            "c" | "C" | "KeyC" => {
                if self.mode == MovementMode::FlyGlide {
                    self.keys_down = true;
                    true
                } else if self.mode == MovementMode::WalkExplore {
                    self.toggle_crouch();
                    true
                } else {
                    false
                }
            }
            "Control" | "ControlLeft" | "ControlRight" => {
                if self.mode == MovementMode::FlyGlide {
                    self.keys_down = true;
                    true
                } else if self.mode == MovementMode::WalkExplore {
                    self.toggle_crouch();
                    true
                } else {
                    false
                }
            }
            "x" | "X" | "KeyX" => {
                if self.mode == MovementMode::WalkExplore {
                    self.toggle_sit();
                    true
                } else {
                    false
                }
            }
            "Shift" | "ShiftLeft" | "ShiftRight" => {
                self.keys_sprint = true;
                if self.posture != ExplorerPosture::Standing {
                    self.posture = ExplorerPosture::Standing;
                }
                true
            }
            "j" | "J" | "KeyJ" | "ArrowLeft" => {
                self.look_left = true;
                true
            }
            "l" | "L" | "KeyL" | "ArrowRight" => {
                self.look_right = true;
                true
            }
            "i" | "I" | "KeyI" | "ArrowUp" => {
                self.look_up = true;
                true
            }
            "k" | "K" | "KeyK" | "ArrowDown" => {
                self.look_down = true;
                true
            }
            _ => false,
        }
    }

    pub fn keyup(&mut self, key: &str) -> bool {
        let mut used = false;
        match key {
            "w" | "W" | "KeyW" => {
                self.keys_forward = false;
                used = true;
            }
            "s" | "S" | "KeyS" => {
                self.keys_back = false;
                used = true;
            }
            "a" | "A" | "KeyA" => {
                self.keys_left = false;
                used = true;
            }
            "d" | "D" | "KeyD" => {
                self.keys_right = false;
                used = true;
            }
            " " | "Space" | "Spacebar" => {
                self.keys_up = false;
                used = true;
            }
            "q" | "Q" | "KeyQ" => {
                self.keys_down = false;
                used = self.mode == MovementMode::FlyGlide;
            }
            "c" | "C" | "KeyC" | "Control" | "ControlLeft" | "ControlRight" => {
                self.keys_down = false;
                used = matches!(self.mode, MovementMode::FlyGlide | MovementMode::WalkExplore);
            }
            "Shift" | "ShiftLeft" | "ShiftRight" => {
                self.keys_sprint = false;
                used = true;
            }
            "j" | "J" | "KeyJ" | "ArrowLeft" => {
                self.look_left = false;
                used = true;
            }
            "l" | "L" | "KeyL" | "ArrowRight" => {
                self.look_right = false;
                used = true;
            }
            "i" | "I" | "KeyI" | "ArrowUp" => {
                self.look_up = false;
                used = true;
            }
            "k" | "K" | "KeyK" | "ArrowDown" => {
                self.look_down = false;
                used = true;
            }
            _ => {}
        }
        used && !matches!(self.mode, MovementMode::ObserveOrbit | MovementMode::DriveVehicle)
    }

    pub fn step(&mut self, dt_s: f64, reduced: bool) {
        let dt = if dt_s.is_finite() {
            dt_s.clamp(0.0, 0.05)
        } else {
            return;
        };
        if dt <= 0.0
            || matches!(self.mode, MovementMode::ObserveOrbit | MovementMode::DriveVehicle)
        {
            return;
        }
        let yaw_dt = if self.look_right { 1.0 } else { 0.0 } - if self.look_left { 1.0 } else { 0.0 };
        let pitch_dt = if self.look_down { 1.0 } else { 0.0 } - if self.look_up { 1.0 } else { 0.0 };
        if yaw_dt != 0.0 || pitch_dt != 0.0 {
            let lim = self.pitch_limit();
            self.yaw = wrap_yaw_pi(self.yaw - (yaw_dt as f32) * KEY_LOOK_RAD_PER_S * (dt as f32));
            self.pitch = (self.pitch + (pitch_dt as f32) * KEY_LOOK_RAD_PER_S * (dt as f32))
                .clamp(-lim, lim);
        }

        match self.mode {
            MovementMode::WalkExplore => self.step_walk(dt, reduced),
            MovementMode::FlyGlide => self.step_fly(dt),
            MovementMode::ObserveOrbit | MovementMode::DriveVehicle => {}
        }
        self.regime = select_regime_with_hysteresis(self.regime, self.altitude_m());
    }

    fn planar_input(&mut self) -> (f64, f64) {
        let key_fwd =
            if self.keys_forward { 1.0 } else { 0.0 } - if self.keys_back { 1.0 } else { 0.0 };
        let key_strafe =
            if self.keys_right { 1.0 } else { 0.0 } - if self.keys_left { 1.0 } else { 0.0 };
        let mut strafe = key_strafe + self.joystick[0];
        let mut fwd = key_fwd + self.joystick[1];
        let manual = strafe.abs() > 1e-4 || fwd.abs() > 1e-4;
        if manual {
            self.walk_goal = None;
        }
        let mag = (strafe * strafe + fwd * fwd).sqrt();
        if mag > 1.0 {
            strafe /= mag;
            fwd /= mag;
        }
        (strafe, fwd)
    }

    fn step_walk(&mut self, dt: f64, reduced: bool) {
        let (strafe, fwd) = self.planar_input();
        let (dir_x, dir_z) = if strafe.abs() > 1e-4 || fwd.abs() > 1e-4 {
            let sin_y = (self.yaw as f64).sin();
            let cos_y = (self.yaw as f64).cos();
            // Camera forward XZ = [-sin(yaw), -cos(yaw)], right XZ = [cos(yaw), -sin(yaw)].
            let dx = cos_y * strafe - sin_y * fwd;
            let dz = -sin_y * strafe - cos_y * fwd;
            (dx, dz)
        } else if let Some([gx, gz]) = self.walk_goal {
            let rx = gx - self.pos[0];
            let rz = gz - self.pos[2];
            let dist = (rx * rx + rz * rz).sqrt();
            if dist <= 0.65 {
                self.walk_goal = None;
                (0.0, 0.0)
            } else {
                self.yaw = (-rx).atan2(-rz) as f32;
                (rx / dist, rz / dist)
            }
        } else {
            (0.0, 0.0)
        };

        let (dir_x, dir_z) = if self.posture == ExplorerPosture::Sitting {
            (0.0, 0.0)
        } else {
            (dir_x, dir_z)
        };
        if dir_x * dir_x + dir_z * dir_z > 1e-4 {
            self.last_move_dir = [dir_x, dir_z];
        }

        let speed = match self.posture {
            ExplorerPosture::Sitting => 0.0,
            ExplorerPosture::Crouching => WALK_BASE_MPS * CROUCH_SPEED_MULT,
            ExplorerPosture::Standing => {
                if self.keys_sprint {
                    WALK_SPRINT_MPS
                } else {
                    WALK_BASE_MPS
                }
            }
        };
        let (h0, min_x, max_x, min_z, max_z) = active_walk_bounds_and_height(self.pos[0], self.pos[2]);
        let probe_x = (self.pos[0] + dir_x * speed * dt).clamp(min_x, max_x);
        let probe_z = (self.pos[2] + dir_z * speed * dt).clamp(min_z, max_z);
        let (h1, _, _, _, _) = active_walk_bounds_and_height(probe_x, probe_z);
        let horiz = (probe_x - self.pos[0]).hypot(probe_z - self.pos[2]);
        let slope_deg = if horiz > 1e-4 {
            ((h1 - h0).abs() / horiz).atan().to_degrees()
        } else {
            0.0
        };
        self.last_slope_deg = slope_deg;
        // Apply creek wade slowdown only on the low woodland catchment (y < 4 m), not on GIS tablelands (y > 20 m)
        let wade = if h0 < 4.0 { creek_wade_factor(h0) } else { 1.0 };
        let factor = slope_speed_factor(slope_deg) * wade;

        let prev_x = self.pos[0];
        let prev_z = self.pos[2];
        let cand_x = (self.pos[0] + dir_x * speed * factor * dt).clamp(min_x, max_x);
        let cand_z = (self.pos[2] + dir_z * speed * factor * dt).clamp(min_z, max_z);
        #[cfg(not(test))]
        let ([next_x, next_z], supported_deck_y) = if self.regime == ScaleRegime::LocalEnu {
            super::hmc_physics::resolve_walker_obb_and_deck([cand_x, cand_z], 0.35, h0)
        } else {
            ([cand_x, cand_z], None)
        };
        #[cfg(test)]
        let ([next_x, next_z], supported_deck_y): ([f64; 2], Option<f64>) = ([cand_x, cand_z], None);
        self.pos[0] = next_x.clamp(min_x, max_x);
        self.pos[2] = next_z.clamp(min_z, max_z);
        self.last_speed_mps = if dt > 1e-5 {
            (self.pos[0] - prev_x).hypot(self.pos[2] - prev_z) / dt
        } else {
            0.0
        };

        let (raw_ground_y, _, _, _, _) = active_walk_bounds_and_height(self.pos[0], self.pos[2]);
        let ground_y = if let Some(deck_y) = supported_deck_y {
            raw_ground_y.max(deck_y)
        } else {
            raw_ground_y
        };
        if !self.grounded {
            self.vel_y -= GRAVITY_MPS2 * dt;
            self.pos[1] += self.vel_y * dt;
            if self.pos[1] <= ground_y {
                self.pos[1] = ground_y;
                self.vel_y = 0.0;
                self.grounded = true;
            }
        } else {
            self.pos[1] = ground_y;
        }

        let eye_offset = match self.posture {
            ExplorerPosture::Standing => EYE_HEIGHT_M,
            ExplorerPosture::Crouching => CROUCH_EYE_HEIGHT_M,
            ExplorerPosture::Sitting => SIT_EYE_HEIGHT_M,
        };
        let target_eye = self.pos[1] + eye_offset;
        if reduced || (target_eye - self.eye_y).abs() > 25.0 {
            self.eye_y = target_eye;
        } else {
            let damp = 1.0 - (-dt * 14.0).exp();
            self.eye_y += (target_eye - self.eye_y) * damp;
        }

        // Evaluate deterministic 28-joint `SKL2` pose & 2-bone terrain foot IK (`character.rs`).
        let right_x = (self.yaw as f64).cos();
        let right_z = -(self.yaw as f64).sin();
        let (mut gl, ..) = active_walk_bounds_and_height(
            self.pos[0] - right_x * 0.10,
            self.pos[2] - right_z * 0.10,
        );
        let (mut gr, ..) = active_walk_bounds_and_height(
            self.pos[0] + right_x * 0.10,
            self.pos[2] + right_z * 0.10,
        );
        if let Some(deck_y) = supported_deck_y {
            gl = gl.max(deck_y);
            gr = gr.max(deck_y);
        }
        let pose_state = super::character::CharacterPoseState::classify_with_posture(
            self.last_speed_mps as f32,
            self.grounded,
            false,
            false,
            self.posture == ExplorerPosture::Crouching,
            self.posture == ExplorerPosture::Sitting,
        );
        self.character.pos = [
            self.pos[0] as f32,
            self.pos[1] as f32,
            self.pos[2] as f32,
        ];
        self.character.yaw = self.yaw;
        self.character.pitch = self.pitch;
        self.character.speed_mps = self.last_speed_mps as f32;
        self.character.grounded = self.grounded;
        self.character.chase_distance_m = self.walk_zoom;
        let _ = self.character.update_pose(
            pose_state,
            gl as f32,
            gr as f32,
            (self.last_slope_deg as f32).to_radians(),
            0.0,
            dt as f32,
            reduced,
        );
    }

    fn step_fly(&mut self, dt: f64) {
        let (strafe, fwd) = self.planar_input();
        let sin_y = (self.yaw as f64).sin();
        let cos_y = (self.yaw as f64).cos();
        let dir_x = cos_y * strafe - sin_y * fwd;
        let dir_z = -sin_y * strafe - cos_y * fwd;
        let key_vert =
            if self.keys_up { 1.0 } else { 0.0 } - if self.keys_down { 1.0 } else { 0.0 };
        let pitch_glide = -(self.pitch as f64).sin() * fwd * 0.65;
        let mut dir_y = key_vert + pitch_glide;

        let len3 = (dir_x * dir_x + dir_y * dir_y + dir_z * dir_z).sqrt();
        let (vx, vy, vz) = if len3 > 1.0 {
            (dir_x / len3, dir_y / len3, dir_z / len3)
        } else {
            (dir_x, dir_y, dir_z)
        };
        let _ = &mut dir_y;

        let ground = self.ground_y();
        let alt = (self.pos[1] - ground).max(0.0);
        let speed = fly_speed_mps(alt, self.keys_sprint);

        self.pos[0] += vx * speed * dt;
        self.pos[1] += vy * speed * dt;
        self.pos[2] += vz * speed * dt;

        let next_ground = self.ground_y();
        if self.pos[1] < next_ground + EYE_HEIGHT_M {
            self.pos[1] = next_ground + EYE_HEIGHT_M;
        }
        self.eye_y = self.pos[1];
        self.last_speed_mps = (vx * vx + vy * vy + vz * vz).sqrt() * speed;
        self.last_slope_deg = 0.0;
    }
}

thread_local! {
    static ENGINE: RefCell<LocomotionCore> = RefCell::new(LocomotionCore::new());
}

pub fn current_mode() -> MovementMode {
    ENGINE.with(|e| e.borrow().mode)
}

pub fn rhizosphere_xray_active() -> bool {
    ENGINE.with(|e| e.borrow().rhizosphere_xray)
}

pub fn anatomy_xray_active() -> bool {
    ENGINE.with(|e| e.borrow().anatomy_xray)
}

pub fn third_person_active() -> bool {
    ENGINE.with(|e| e.borrow().third_person)
}

pub fn active_walk_zoom() -> f32 {
    ENGINE.with(|e| e.borrow().walk_zoom)
}

pub fn current_character_pose() -> super::character::CharacterPose {
    ENGINE.with(|e| e.borrow().character.last_pose.clone())
}

pub fn perspective_str() -> &'static str {
    ENGINE.with(|e| e.borrow().perspective_str())
}

/// Place the on-foot explorer at an exact world coordinate (e.g. beside the car door on exit).
pub fn place_walker_at(w: &mut super::World, x: f64, y: f64, z: f64, yaw: f32, third_person: bool) {
    let safe_y = safe_walk_ground_height(x, z, y);
    ENGINE.with(|e| {
        let mut core = e.borrow_mut();
        core.pos = [x, safe_y, z];
        core.eye_y = safe_y + EYE_HEIGHT_M;
        core.vel_y = 0.0;
        core.grounded = true;
        core.yaw = wrap_yaw_pi(yaw);
        core.pitch = 0.16;
        core.last_speed_mps = 0.0;
        core.walk_goal = None;
        core.clear_inputs();
        core.set_third_person(third_person);
        core.mode = MovementMode::WalkExplore;
        core.smoothed_cam_target = core.desired_walk_target_f64();
        w.camera.yaw = core.yaw;
        w.camera.pitch = core.pitch;
        w.camera.zoom = core.active_zoom();
        w.camera.target = core.eye_target();
        w.goal = w.camera.clone();
        core.last_camera_target = w.camera.target;
    });
    w.portal.set_camera_fov(45.0);
    let _ = super::set_camera(w);
    sync_locomotion_receipt(w);
    super::ui::sync_mode_ui(MovementMode::WalkExplore, rhizosphere_xray_active());
}

/// Snapshot current walker position `[x, y, z]`, camera yaw, horizontal speed (m/s), and sprinting flag.
pub fn walker_pose() -> ([f64; 3], f32, f64, bool) {
    ENGINE.with(|e| {
        let core = e.borrow();
        (core.pos, core.yaw, core.last_speed_mps, core.keys_sprint)
    })
}

/// Full on-foot explorer kinematic snapshot: `(pos, camera_yaw, speed_mps, sprinting, grounded, posture, last_move_dir)`.
pub fn walker_full_state() -> ([f64; 3], f32, f64, bool, bool, ExplorerPosture, [f64; 2]) {
    ENGINE.with(|e| {
        let core = e.borrow();
        (
            core.pos,
            core.yaw,
            core.last_speed_mps,
            core.keys_sprint,
            core.grounded,
            core.posture,
            core.last_move_dir,
        )
    })
}

pub fn current_regime() -> ScaleRegime {
    ENGINE.with(|e| e.borrow().regime)
}

pub fn with_core_mut<R>(f: impl FnOnce(&mut LocomotionCore) -> R) -> R {
    ENGINE.with(|e| f(&mut e.borrow_mut()))
}

pub fn set_posture(posture: ExplorerPosture) {
    ENGINE.with(|e| e.borrow_mut().set_posture(posture));
}

pub fn toggle_crouch() -> ExplorerPosture {
    ENGINE.with(|e| e.borrow_mut().toggle_crouch())
}

pub fn toggle_sit() -> ExplorerPosture {
    ENGINE.with(|e| e.borrow_mut().toggle_sit())
}

pub fn trigger_jump() {
    ENGINE.with(|e| e.borrow_mut().trigger_hop());
}

pub fn ensure_walk_mode(w: &mut super::World) {
    if current_mode() != MovementMode::WalkExplore {
        let _ = set_mode(w, MovementMode::WalkExplore);
    }
}

pub fn set_mode(w: &mut super::World, next: MovementMode) -> Result<bool, JsValue> {
    let prior_pose = if !w.reduced && current_mode() != next {
        super::camera_director::capture_portal_pose(&w.portal)
    } else {
        None
    };
    let changed = ENGINE.with(|e| {
        let mut core = e.borrow_mut();
        let changed = core.set_mode(
            next,
            w.camera.yaw,
            w.camera.pitch,
            w.camera.zoom,
            w.camera.target,
        );
        if changed {
            if next == MovementMode::ObserveOrbit {
                let (yaw, pitch, zoom, target) = core.take_restored_observer_camera();
                w.goal.yaw = yaw;
                w.goal.pitch = pitch;
                w.goal.zoom = zoom;
                w.goal.target = target;
                // Snap logical orbit goal directly while CameraDirector SLERPs the rendered 6-DOF pose (`WP-42`).
                w.camera = w.goal.clone();
                core.last_camera_target = w.goal.target;
            } else if next != MovementMode::DriveVehicle {
                w.camera.yaw = core.yaw;
                w.camera.pitch = core.pitch;
                w.camera.zoom = core.active_zoom();
                w.camera.target = core.eye_target();
                w.goal = w.camera.clone();
                core.last_camera_target = w.camera.target;
            }
        }
        changed
    });
    if changed {
        if let Some((from_eye, from_quat)) = prior_pose {
            super::camera_director::begin_mode_transition(
                from_eye,
                from_quat,
                45.0,
                super::camera_director::DEFAULT_TRANSITION_DURATION_MS,
            );
        }
        if next != MovementMode::DriveVehicle {
            w.portal.set_camera_fov(45.0);
        }
        if matches!(
            next,
            MovementMode::WalkExplore | MovementMode::FlyGlide | MovementMode::ObserveOrbit
        ) {
            super::set_camera(w)?;
        }
        sync_locomotion_receipt(w);
        super::ui::sync_mode_ui(next, rhizosphere_xray_active());
    }
    Ok(changed)
}

pub fn toggle_perspective(w: &mut super::World) -> bool {
    let third = !third_person_active();
    set_perspective(w, third)
}

pub fn set_perspective(w: &mut super::World, third_person: bool) -> bool {
    let was_third = third_person_active();
    let prior_pose = if !w.reduced && was_third != third_person {
        super::camera_director::capture_portal_pose(&w.portal)
    } else {
        None
    };
    let (active, zoom, target, mode) = ENGINE.with(|e| {
        let mut core = e.borrow_mut();
        let active = core.set_third_person(third_person);
        let t = core.eye_target();
        if matches!(core.mode, MovementMode::WalkExplore | MovementMode::FlyGlide) {
            core.last_camera_target = t;
        }
        (active, core.active_zoom(), t, core.mode)
    });
    if let Some((from_eye, from_quat)) = prior_pose {
        super::camera_director::begin_mode_transition(
            from_eye,
            from_quat,
            45.0,
            super::camera_director::DEFAULT_TRANSITION_DURATION_MS,
        );
    }
    if matches!(mode, MovementMode::WalkExplore | MovementMode::FlyGlide) {
        w.camera.zoom = zoom;
        w.camera.target = target;
        w.goal.zoom = zoom;
        w.goal.target = target;
        w.portal.set_camera_fov(45.0);
        let _ = super::set_camera(w);
    }
    sync_locomotion_receipt(w);
    let msg = if active {
        "Camera perspective: 3rd-person over-shoulder view."
    } else {
        "Camera perspective: 1st-person explorer view."
    };
    super::text("native-world-status", msg);
    active
}

pub fn toggle_anatomy_xray(w: &mut super::World) -> bool {
    let active = !anatomy_xray_active();
    set_anatomy_xray(w, active)
}

pub fn set_anatomy_xray(w: &mut super::World, active: bool) -> bool {
    ENGINE.with(|e| {
        e.borrow_mut().set_anatomy_xray(active);
    });
    sync_locomotion_receipt(w);
    let msg = if active {
        "Human Anatomy X-Ray active: osteology, myology, cardiac & pulmonary layers revealed."
    } else {
        "Human Anatomy X-Ray off: explorer integument restored."
    };
    super::text("native-world-status", msg);
    active
}

pub fn toggle_rhizosphere_xray(w: &mut super::World) -> bool {
    let active = !rhizosphere_xray_active();
    set_rhizosphere_xray(w, active)
}

pub fn set_rhizosphere_xray(w: &mut super::World, active: bool) -> bool {
    ENGINE.with(|e| {
        e.borrow_mut().rhizosphere_xray = active;
    });
    let _ = w
        .portal
        .set_ground_cutaway_opacity(if active { 0.34 } else { 1.0 });
    sync_locomotion_receipt(w);
    super::ui::sync_mode_ui(current_mode(), active);
    let msg = if active {
        "Rhizosphere X-Ray Lens active: subterranean root systems & bio-electric fields revealed."
    } else {
        "Rhizosphere X-Ray Lens off: surface landscape view restored."
    };
    super::text("native-world-status", msg);
    active
}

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

pub fn apply_look_input(w: &mut super::World, dx: f32, dy: f32) -> Result<bool, JsValue> {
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
    super::set_camera(w)?;
    Ok(true)
}

pub fn apply_zoom_input(w: &mut super::World, dy: f32) -> Result<bool, JsValue> {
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
    super::set_camera(w)?;
    Ok(true)
}

/// Set a tap-to-walk target `(x, z)` clamped to the active catchment or GIS `DriveRegion` bounds.
pub fn set_walk_goal_world(x: f64, z: f64) {
    if !x.is_finite() || !z.is_finite() {
        return;
    }
    let (_, min_x, max_x, min_z, max_z) = active_walk_bounds_and_height(x, z);
    ENGINE.with(|e| {
        let mut core = e.borrow_mut();
        core.walk_goal = Some([x.clamp(min_x, max_x), z.clamp(min_z, max_z)]);
    });
}

pub fn tap_terrain_at(
    w: &mut super::World,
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
            ENGINE.with(|e| {
                e.borrow_mut().walk_goal = Some([gx, gz]);
            });
            return true;
        }
        prev_t = t;
        prev_diff = diff;
    }
    false
}

fn unproject(inv: &[[f64; 4]; 4], ndc_x: f32, ndc_y: f32, ndc_z: f32) -> Option<[f64; 3]> {
    let x = ndc_x as f64;
    let y = ndc_y as f64;
    let z = ndc_z as f64;
    let cx = inv[0][0] * x + inv[1][0] * y + inv[2][0] * z + inv[3][0];
    let cy = inv[0][1] * x + inv[1][1] * y + inv[2][1] * z + inv[3][1];
    let cz = inv[0][2] * x + inv[1][2] * y + inv[2][2] * z + inv[3][2];
    let cw = inv[0][3] * x + inv[1][3] * y + inv[2][3] * z + inv[3][3];
    if cw.abs() < 1e-9 || !cw.is_finite() {
        return None;
    }
    Some([cx / cw, cy / cw, cz / cw])
}

fn invert_mat4(m: [[f32; 4]; 4]) -> Option<[[f64; 4]; 4]> {
    let mut a = [[0.0_f64; 8]; 4];
    for r in 0..4 {
        for c in 0..4 {
            a[r][c] = m[c][r] as f64;
        }
        a[r][r + 4] = 1.0;
    }
    for i in 0..4 {
        let mut pivot = i;
        let mut best = a[i][i].abs();
        for r in (i + 1)..4 {
            if a[r][i].abs() > best {
                best = a[r][i].abs();
                pivot = r;
            }
        }
        if best < 1e-12 {
            return None;
        }
        a.swap(i, pivot);
        let div = a[i][i];
        for c in 0..8 {
            a[i][c] /= div;
        }
        for r in 0..4 {
            if r == i {
                continue;
            }
            let factor = a[r][i];
            for c in 0..8 {
                a[r][c] -= factor * a[i][c];
            }
        }
    }
    let mut out = [[0.0_f64; 4]; 4];
    for r in 0..4 {
        for c in 0..4 {
            out[c][r] = a[r][c + 4];
        }
    }
    Some(out)
}

/// Integrator/ui: consume movement keys when in Walk/Fly or unhitched/play-mode Observe steer.
#[allow(dead_code)]
pub fn keydown(w: &mut super::World, key: &str) -> bool {
    keydown_mods(w, key, false, false)
}

pub fn keydown_mods(w: &mut super::World, key: &str, shift: bool, ctrl: bool) -> bool {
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

pub fn keyup(w: &mut super::World, key: &str) -> bool {
    let consumed_core = ENGINE.with(|e| e.borrow_mut().keyup(key));
    let play = w.play_mode;
    let consumed_macros = w
        .macros
        .as_mut()
        .map(|live| live.steer_keyup_mode(key, play))
        .unwrap_or(false);
    consumed_core || consumed_macros
}

/// Apply held locomotion (Observe steer or WalkExplore / FlyGlide kinematics) and clip forwarding.
pub fn tick(w: &mut super::World, dt_ms: f32) -> Result<(), JsValue> {
    let reduced = w.reduced;
    let mode = current_mode();
    let needs_portrait_check = ENGINE.with(|e| {
        let mut core = e.borrow_mut();
        if core.portrait_framing_applied {
            false
        } else {
            core.portrait_framing_applied = true;
            true
        }
    });
    if needs_portrait_check && mode == MovementMode::ObserveOrbit && !w.play_mode && w.last_input == 0.0 {
        let rect = w.canvas.get_bounding_client_rect();
        let vw = if rect.width() > 0.0 {
            rect.width()
        } else {
            w.canvas.width() as f64
        };
        let vh = if rect.height() > 0.0 {
            rect.height()
        } else {
            w.canvas.height() as f64
        };
        let (new_yaw, new_target) =
            apply_portrait_observe_offset(w.goal.yaw, w.goal.target, vw, vh);
        if new_yaw != w.goal.yaw || new_target != w.goal.target {
            w.goal.yaw = new_yaw;
            w.goal.target = new_target;
            w.camera.yaw = w.goal.yaw;
            w.camera.target = w.goal.target;
            super::set_camera(w)?;
        }
    }
    if matches!(mode, MovementMode::WalkExplore | MovementMode::FlyGlide) {
        let dt_s = (dt_ms as f64 / 1000.0).clamp(0.0, 0.05);
        let obstacles_3d = super::play::active_camera_obstacles_3d();
        let mut pose_6dof_override: Option<([f32; 3], [f32; 4])> = None;
        let mut ik_pose_snapshot: Option<(super::character::CharacterPose, f64)> = None;
        ENGINE.with(|e| {
            let mut core = e.borrow_mut();
            // If an external place selection moved w.goal.target, adopt it cleanly.
            if (w.goal.target[0] - core.last_camera_target[0]).abs()
                + (w.goal.target[1] - core.last_camera_target[1]).abs()
                + (w.goal.target[2] - core.last_camera_target[2]).abs()
                > 0.35
            {
                let (_, min_x, max_x, min_z, max_z) =
                    active_walk_bounds_and_height(w.goal.target[0] as f64, w.goal.target[2] as f64);
                let x = (w.goal.target[0] as f64).clamp(min_x, max_x);
                let z = (w.goal.target[2] as f64).clamp(min_z, max_z);
                let (ground, _, _, _, _) = active_walk_bounds_and_height(x, z);
                core.pos[0] = x;
                core.pos[2] = z;
                core.pos[1] = if core.mode == MovementMode::FlyGlide {
                    (w.goal.target[1] as f64).max(ground + 4.0)
                } else {
                    ground
                };
                let eye_offset = match core.posture {
                    ExplorerPosture::Standing => EYE_HEIGHT_M,
                    ExplorerPosture::Crouching => CROUCH_EYE_HEIGHT_M,
                    ExplorerPosture::Sitting => SIT_EYE_HEIGHT_M,
                };
                core.eye_y = if core.mode == MovementMode::FlyGlide {
                    core.pos[1]
                } else {
                    ground + eye_offset
                };
                core.yaw = wrap_yaw_pi(w.goal.yaw);
                let lim = core.pitch_limit();
                core.pitch = w.goal.pitch.clamp(-lim, lim);
                core.walk_goal = None;
                core.smoothed_cam_target = core.desired_walk_target_f64();
            }
            core.step(dt_s, reduced);
            if core.mode == MovementMode::WalkExplore {
                ik_pose_snapshot = Some((core.character.last_pose.clone(), core.last_slope_deg));
            }

            if core.mode == MovementMode::WalkExplore && !core.third_person {
                // 1st-Person Head Rig (`CAM-01`, `CAM-02`, `CAM-07`):
                // True zero-offset eye pivot at `[pos.x, eye_y, pos.z]` (`1.65 m` standing,
                // `1.05 m` crouching, `0.85 m` sitting) with full `+-1.48 rad` pitch and only
                // a `0.12 m` safety floor (never forced to `2.0 m`!).
                let bob_y = if reduced {
                    0.0
                } else {
                    (core.character.last_pose.chest_expansion_m * 0.45) as f64
                };
                let mut eye_y = core.eye_y + bob_y;
                if core.regime == ScaleRegime::LocalEnu && !core.rhizosphere_xray {
                    let g = active_walk_bounds_and_height(core.pos[0], core.pos[2]).0;
                    let floor_y = g + crate::camera_boundary::FIRST_PERSON_SAFETY_CLEARANCE_M;
                    if eye_y < floor_y {
                        eye_y = floor_y;
                    }
                }
                let eye = [core.pos[0] as f32, eye_y as f32, core.pos[2] as f32];
                let quat = crate::camera_boundary::pose_6dof_quat_from_yaw_pitch_roll(
                    core.yaw, core.pitch, 0.0,
                );
                pose_6dof_override = Some((eye, quat));

                let micro = FIRST_PERSON_WALK_ZOOM as f64;
                let horiz = micro * (core.pitch as f64).cos();
                let fwd_target = [
                    (core.pos[0] - horiz * (core.yaw as f64).sin()) as f32,
                    (eye_y - micro * (core.pitch as f64).sin()) as f32,
                    (core.pos[2] - horiz * (core.yaw as f64).cos()) as f32,
                ];
                core.smoothed_cam_target = [core.pos[0], eye_y, core.pos[2]];
                w.camera.yaw = core.yaw;
                w.camera.pitch = core.pitch;
                w.camera.zoom = FIRST_PERSON_WALK_ZOOM;
                w.camera.target = fwd_target;
                w.goal = w.camera.clone();
                core.last_camera_target = w.camera.target;
            } else {
                // 3rd-Person Over-Shoulder Walk (`+0.36 m` right, `-0.10 m` vertical, `tau = 55 ms`)
                // or `FlyGlide` camera with 3D spring-arm distance pull-in (`CAM-06`, `CAM-07`).
                let desired_t = core.desired_walk_target_f64();
                let jump_sq = (desired_t[0] - core.smoothed_cam_target[0]).powi(2)
                    + (desired_t[1] - core.smoothed_cam_target[1]).powi(2)
                    + (desired_t[2] - core.smoothed_cam_target[2]).powi(2);
                if reduced || dt_s <= 0.0 || jump_sq > 64.0 || core.mode == MovementMode::FlyGlide {
                    core.smoothed_cam_target = desired_t;
                } else {
                    let alpha = 1.0 - (-dt_s / SHOULDER_FOLLOW_TAU_S).exp();
                    for i in 0..3 {
                        core.smoothed_cam_target[i] +=
                            (desired_t[i] - core.smoothed_cam_target[i]) * alpha;
                    }
                }
                let mut cam_yaw = core.yaw;
                let mut cam_pitch = core.pitch;
                let mut cam_zoom = core.active_zoom();
                let mut cam_target = [
                    core.smoothed_cam_target[0] as f32,
                    core.smoothed_cam_target[1] as f32,
                    core.smoothed_cam_target[2] as f32,
                ];
                if core.regime == ScaleRegime::LocalEnu && !core.rhizosphere_xray {
                    let clearance = if cam_zoom <= 0.35 {
                        crate::camera_boundary::FIRST_PERSON_SAFETY_CLEARANCE_M
                    } else {
                        crate::camera_boundary::DEFAULT_CAMERA_GROUND_CLEARANCE_M
                    };
                    let clamped = crate::camera_boundary::resolve_spring_arm_occlusion(
                        core.smoothed_cam_target,
                        cam_yaw as f64,
                        cam_pitch as f64,
                        cam_zoom as f64,
                        clearance,
                        &obstacles_3d,
                        |gx, gz| active_walk_bounds_and_height(gx, gz).0,
                    );
                    if clamped.clamped {
                        cam_pitch = clamped.pitch as f32;
                        cam_zoom = clamped.distance as f32;
                        cam_target = [
                            clamped.target[0] as f32,
                            clamped.target[1] as f32,
                            clamped.target[2] as f32,
                        ];
                    }
                    if cam_zoom > 0.45 {
                        let t64 = [
                            cam_target[0] as f64,
                            cam_target[1] as f64,
                            cam_target[2] as f64,
                        ];
                        let eye64 = crate::camera_boundary::orbit_eye_xyz(
                            t64,
                            cam_yaw as f64,
                            cam_pitch as f64,
                            cam_zoom as f64,
                        );
                        let dx = eye64[0] - t64[0];
                        let dy = eye64[1] - t64[1];
                        let dz = eye64[2] - t64[2];
                        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                        if dist > 1e-4 {
                            let boom_dir = [dx / dist, dy / dist, dz / dist];
                            if let Some(hit_d) =
                                super::hmc_physics::raycast_camera_obb_distance(t64, boom_dir, dist)
                            {
                                cam_zoom = cam_zoom.min((hit_d - 0.18).max(0.45) as f32);
                            }
                        }
                    }
                    let _ = &mut cam_yaw;
                }
                w.camera.yaw = cam_yaw;
                w.camera.pitch = cam_pitch;
                w.camera.zoom = cam_zoom;
                w.camera.target = cam_target;
                w.goal = w.camera.clone();
                core.last_camera_target = w.camera.target;
            }
        });
        if let Some((ref ik_pose, slope_deg)) = ik_pose_snapshot {
            apply_explorer_ik_joint_deltas(&mut w.portal, ik_pose, slope_deg);
        }
        w.portal.set_camera_fov(45.0);
        let stamp_ms = w.last_frame.max(super::now());
        if let Some((eye, quat)) = pose_6dof_override {
            if super::camera_director::is_transition_active() {
                super::camera_director::apply_pose_with_transition(
                    &mut w.portal,
                    stamp_ms,
                    eye,
                    quat,
                    45.0,
                    0.04,
                    reduced,
                );
            } else {
                w.portal.set_camera_pose_6dof(
                    eye[0], eye[1], eye[2], quat[0], quat[1], quat[2], quat[3], 45.0, 0.04,
                );
            }
        } else if super::camera_director::is_transition_active() {
            super::clamp_camera_to_ground_in_local_enu(&mut w.camera);
            let c = &w.camera;
            let (target_eye, target_quat) =
                super::camera_director::orbit_camera_to_pose_6dof(c.target, c.yaw, c.pitch, c.zoom);
            let near_m = if c.zoom <= 0.35 { 0.04 } else { 0.05 };
            super::camera_director::apply_pose_with_transition(
                &mut w.portal,
                stamp_ms,
                target_eye,
                target_quat,
                45.0,
                near_m,
                reduced,
            );
            if !super::camera_director::is_transition_active() {
                super::set_camera(w)?;
            }
        } else {
            super::set_camera(w)?;
        }
        sync_locomotion_receipt(w);
    }

    let mut clips = [(0u64, 0u64); 8];
    let play = w.play_mode;
    let n = match w.macros.as_mut() {
        Some(live) => {
            if mode == MovementMode::ObserveOrbit {
                let _ = live.tick_steer_mode(dt_ms, reduced, play);
            }
            live.take_pending_clips(&mut clips)
        }
        None => 0,
    };
    if reduced {
        return Ok(());
    }
    for &(joint, clip) in clips[..n].iter() {
        if clip == 0 {
            continue;
        }
        let _ = w.portal.select_scene_animation_clip(joint, clip, CLIP_FADE_S);
    }
    update_riparian_water_wakes(w)?;
    Ok(())
}

thread_local! {
    static EXPLORER_IK_WAS_ACTIVE: Cell<bool> = const { Cell::new(false) };
}

#[inline]
fn euler_pitch_yaw_roll_to_motor(rot_rad: [f32; 3], trans_m: [f64; 3]) -> qualia_core_db::render::skeletal::Motor {
    let hp = 0.5 * (rot_rad[0] as f64);
    let hy = 0.5 * (rot_rad[1] as f64);
    let hr = 0.5 * (rot_rad[2] as f64);
    let (sp, cp) = hp.sin_cos();
    let (sy, cy) = hy.sin_cos();
    let (sr, cr) = hr.sin_cos();
    let rw = cy * cp * cr + sy * sp * sr;
    let rx = cy * sp * cr + sy * cp * sr;
    let ry = sy * cp * cr - cy * sp * sr;
    let rz = cy * cp * sr - sy * sp * cr;
    qualia_core_db::render::skeletal::Motor::from_rotation_translation([rw, rx, ry, rz], trans_m)
}

/// Applies non-trivial 28-joint `ExplorerCharacter` pelvis, spine, and two-bone lower-limb foot IK
/// deltas directly into `QualiaPortal::set_scene_joint_delta` (`WP-43`).
fn apply_explorer_ik_joint_deltas(
    portal: &mut qualia_core_db::QualiaPortal,
    pose: &super::character::CharacterPose,
    slope_deg: f64,
) {
    use super::character::{joint, CharacterPoseState, SKL2_REST_JOINTS, STANDING_HIP_HEIGHT_M};

    let foot_step_diff = (pose.left_foot_world_y_m - pose.right_foot_world_y_m).abs();
    let active_ik = pose.state != CharacterPoseState::IdleBreathing
        || slope_deg.abs() > 0.45
        || foot_step_diff > 0.015;
    let was_active = EXPLORER_IK_WAS_ACTIVE.with(|c| {
        let prev = c.get();
        c.set(active_ik);
        prev
    });
    if !active_ik && !was_active {
        return;
    }

    const IK_JOINTS: &[usize] = &[
        joint::PELVIS_ROOT,
        joint::SPINE_LUMBAR,
        joint::SPINE_THORACIC,
        joint::RIBCAGE_STERNUM,
        joint::HEAD,
        joint::HIP_L,
        joint::KNEE_L,
        joint::ANKLE_L,
        joint::TOE_L,
        joint::HIP_R,
        joint::KNEE_R,
        joint::ANKLE_R,
        joint::TOE_R,
    ];
    let candidate_groups = [
        qualia_core_db::q_hash("explorer-character"),
        qualia_core_db::q_hash("tim-homo-sapiens"),
        qualia_core_db::q_hash("homo-sapiens"),
        qualia_core_db::q_hash("homo-sapiens-male"),
        qualia_core_db::q_hash("field-studio-operator-opt"),
        qualia_core_db::q_hash("pelvis_root"),
    ];

    for group_hash in candidate_groups {
        let mut matched_any = false;
        for &j_idx in IK_JOINTS {
            let joint_hash = qualia_core_db::q_hash(SKL2_REST_JOINTS[j_idx].name);
            let delta = if active_ik {
                let trans = if j_idx == joint::PELVIS_ROOT {
                    [
                        pose.pelvis_offset_m[0] as f64,
                        (pose.pelvis_offset_m[1] - STANDING_HIP_HEIGHT_M) as f64,
                        pose.pelvis_offset_m[2] as f64,
                    ]
                } else {
                    [0.0, 0.0, 0.0]
                };
                euler_pitch_yaw_roll_to_motor(pose.joints[j_idx].rotation_rad, trans)
            } else {
                qualia_core_db::render::skeletal::Motor::identity()
            };
            if let Ok(applied) = portal.set_scene_joint_delta(group_hash, joint_hash, delta) {
                if applied > 0 {
                    matched_any = true;
                }
            }
        }
        if matched_any {
            break;
        }
    }
}

fn update_riparian_water_wakes(w: &mut super::World) -> Result<(), JsValue> {
    if w.water_hidden_for_space || w.reduced || w.scene.water.is_none() {
        return Ok(());
    }
    let t_s = (w.last_frame * 0.001) as f64;
    let mut wakes = Vec::with_capacity(6 * 8);

    // 1. Live swimming aquatic fauna (platypus, Pacific black duck, Murray cod) & fording vehicles (`WP-28`)
    let live_aquatic_count = super::play::append_live_water_wakes(t_s, &mut wakes);
    if live_aquatic_count == 0 {
        // Fallback gentle ambient riffle wakes inside the river channel before fauna packs stream in
        let duck_phase = t_s * 0.14;
        let duck_z = 16.5 + 7.5 * duck_phase.sin();
        let duck_vz = 7.5 * 0.14 * duck_phase.cos();
        let duck_x = catchment_river_x(duck_z) + 2.2 * (duck_phase * 1.7).cos();
        let duck_vx = (catchment_river_x(duck_z + 0.5) - catchment_river_x(duck_z - 0.5)) * duck_vz
            - 2.2 * 1.7 * 0.14 * (duck_phase * 1.7).sin();
        wakes.extend_from_slice(&[
            duck_x as f32,
            duck_z as f32,
            t_s as f32,
            0.38_f32,
            duck_vx as f32,
            duck_vz as f32,
            0.022_f32,
            1.0_f32,
        ]);

        let plat_phase = t_s * 0.19 + 1.4;
        let plat_z = -7.0 + 5.8 * plat_phase.cos();
        let plat_vz = -5.8 * 0.19 * plat_phase.sin();
        let plat_x = catchment_river_x(plat_z) - 1.6 * (plat_phase * 1.3).sin();
        let plat_vx = (catchment_river_x(plat_z + 0.5) - catchment_river_x(plat_z - 0.5)) * plat_vz
            - 1.6 * 1.3 * 0.19 * (plat_phase * 1.3).cos();
        wakes.extend_from_slice(&[
            plat_x as f32,
            plat_z as f32,
            t_s as f32,
            0.32_f32,
            plat_vx as f32,
            plat_vz as f32,
            0.018_f32,
            1.0_f32,
        ]);
    }

    // 2. Live explorer wading wake inside the active Cotter River channel
    ENGINE.with(|e| {
        let core = e.borrow();
        if core.regime == ScaleRegime::LocalEnu {
            let (px, pz) = (core.pos[0], core.pos[2]);
            let river_dist = (px - catchment_river_x(pz)).abs();
            let ground_y = core.ground_y();
            if river_dist < 8.2 && ground_y <= CATCHMENT_WATER_LEVEL_M + 0.12 {
                let speed = core.last_speed_mps;
                if speed > 0.08 {
                    let vx = core.last_move_dir[0] * speed;
                    let vz = core.last_move_dir[1] * speed;
                    let hull_r = if core.mode == MovementMode::DriveVehicle {
                        1.35_f32
                    } else {
                        0.46_f32
                    };
                    let amp = ((speed * 0.016).clamp(0.018, 0.075)) as f32;
                    wakes.extend_from_slice(&[
                        px as f32,
                        pz as f32,
                        t_s as f32,
                        hull_r,
                        vx as f32,
                        vz as f32,
                        amp,
                        1.0_f32,
                    ]);
                }
            }
        }
    });

    w.portal.set_water_wakes_packed(&wakes)?;
    Ok(())
}

fn sync_locomotion_receipt(w: &mut super::World) {
    ENGINE.with(|e| {
        let core = e.borrow();
        let ground = core.ground_y();
        let alt = core.altitude_m();
        w.receipt["movement_mode"] = json!(core.mode.as_str());
        w.receipt["rhizosphere_xray"] = json!(core.rhizosphere_xray);
        w.receipt["anatomy_xray"] = json!(core.anatomy_xray);
        w.receipt["camera_perspective"] = json!(core.perspective_str());
        w.receipt["ocs_regime"] = json!(core.regime.as_str());
        w.receipt["locomotion"] = json!({
            "mode": core.mode.as_str(),
            "altitude_m": alt,
            "ground_y_m": ground,
            "wading": core.is_wading(),
            "slope_deg": core.last_slope_deg,
            "ocs_regime": core.regime.as_str(),
            "pos": [core.pos[0], core.eye_y, core.pos[2]],
            "rhizosphere_xray": core.rhizosphere_xray,
            "anatomy_xray": core.anatomy_xray,
            "camera_perspective": core.perspective_str()
        });
    });
}

#[allow(dead_code)]
pub fn hitch_radius_m(w: &super::World) -> f32 {
    w.macros
        .as_ref()
        .map(macros::Live::hitch_radius_m)
        .unwrap_or(DEFAULT_HITCH_RADIUS_M)
}

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_core_db::q_hash;

    #[test]
    fn hitch_radius_api_defaults_to_four_metres() {
        assert!((HITCH_RADIUS_M - 4.0).abs() < f32::EPSILON);
        assert!((STEER_MPS - 8.0).abs() < f32::EPSILON);
        assert!((DEFAULT_HITCH_RADIUS_M - 4.0).abs() < f32::EPSILON);
    }

    #[test]
    fn clip_id_hashes_are_stable_q_hash_names() {
        assert_eq!(q_hash("walk_to_panels"), q_hash("walk_to_panels"));
        assert_ne!(q_hash("walk_to_panels"), q_hash("walk_to_hitch"));
        assert_ne!(q_hash("walk_to_panels"), 0);
    }

    #[test]
    fn module_is_generic_player_only() {
        let src = include_str!("locomotion.rs");
        let car = format!("if id == \"{}\"", "car");
        let camp = format!("{} camp", "mod");
        assert!(!src.contains(&car));
        assert!(!src.contains(&camp));
    }

    #[test]
    fn movement_mode_transitions_and_parsing() {
        let mut core = LocomotionCore::new();
        assert_eq!(core.mode, MovementMode::ObserveOrbit);
        assert_eq!(MovementMode::from_str("2"), Some(MovementMode::WalkExplore));
        assert_eq!(MovementMode::from_str("fly"), Some(MovementMode::FlyGlide));
        assert_eq!(MovementMode::from_str("observe"), Some(MovementMode::ObserveOrbit));

        assert!(core.set_mode(MovementMode::WalkExplore, 0.5, 0.2, 18.0, [-22.0, 5.49, 28.0]));
        assert_eq!(core.mode, MovementMode::WalkExplore);
        // Re-setting same mode is a no-op
        assert!(!core.set_mode(MovementMode::WalkExplore, 0.5, 0.2, 18.0, [-22.0, 5.49, 28.0]));

        assert!(core.set_mode(MovementMode::FlyGlide, 0.5, 0.2, 0.15, [-22.0, 6.14, 28.0]));
        assert_eq!(core.mode, MovementMode::FlyGlide);

        assert!(core.set_mode(MovementMode::ObserveOrbit, 0.5, 0.2, 0.25, [-22.0, 20.0, 28.0]));
        assert_eq!(core.mode, MovementMode::ObserveOrbit);
        assert_eq!(MovementMode::ObserveOrbit.next(), MovementMode::WalkExplore);
        assert_eq!(MovementMode::WalkExplore.next(), MovementMode::FlyGlide);
        assert_eq!(MovementMode::FlyGlide.next(), MovementMode::ObserveOrbit);
    }

    #[test]
    fn catchment_height_parity_at_campsite_and_creek_bed() {
        // Matches site/world/living-world.vibe camp_rig origin Y = 4.4909216892549235
        let camp_y = catchment_height_at(-22.0, 28.0);
        assert!(
            (camp_y - 4.4909216892549235).abs() < 1e-6,
            "campsite (-22, 28) expected ~4.4909 m, got {camp_y}"
        );
        // Flat campsite clearing within 8 m radius
        assert!((catchment_height_at(-20.0, 28.0) - camp_y).abs() < 1e-9);

        // Creek bed centreline at z = 0 and z = 16 lies submerged below 0.24 m water surface
        let rx0 = catchment_river_x(0.0);
        assert!(rx0.abs() < 1e-9);
        let bed0 = catchment_height_at(rx0, 0.0);
        assert!(bed0 < CREEK_WATER_LEVEL_M, "creek bed at z=0 expected < 0.24 m, got {bed0}");

        let rx16 = catchment_river_x(16.0);
        let bed16 = catchment_height_at(rx16, 16.0);
        assert!(bed16 < CREEK_WATER_LEVEL_M, "creek bed at z=16 expected < 0.24 m, got {bed16}");
        assert!(creek_wade_factor(bed16) < 1.0);
        assert!((creek_wade_factor(camp_y) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn campsite_soil_is_level_and_hillside_normal_tilts() {
        let n_camp = catchment_normal_at(-22.0, 28.0);
        assert!(
            (n_camp[1] - 1.0).abs() < 0.02,
            "camp clearing must be nearly level, ny={}",
            n_camp[1]
        );
        assert!(catchment_slope_rad_at(-22.0, 28.0) < 0.05);

        // North woodland rise: finite-difference normal leans off +Y.
        let n_hill = catchment_normal_at(-40.0, -120.0);
        assert!(
            n_hill[1] < 0.995,
            "hillside normal should tilt, ny={}",
            n_hill[1]
        );
        let (y, pitch, roll) = sample_contact_plane(
            -40.0,
            -120.0,
            0.0,
            1.36,
            0.78,
            catchment_height_at,
        );
        assert!(y.is_finite());
        assert!(pitch.abs() > 0.0 || roll.abs() > 0.0 || n_hill[1] < 1.0);
    }

    #[test]
    fn slope_clamping_slows_steep_climbs_above_32_degrees() {
        assert!((slope_speed_factor(0.0) - 1.0).abs() < 1e-9);
        assert!((slope_speed_factor(32.0) - 1.0).abs() < 1e-9);
        let mid = slope_speed_factor(45.0);
        assert!(mid < 1.0 && mid > SLOPE_MIN_FACTOR, "mid slope factor={mid}");
        let steep = slope_speed_factor(60.0);
        assert!((steep - SLOPE_MIN_FACTOR).abs() < 1e-9, "steep slope factor={steep}");
        assert!(slope_speed_factor(f64::NAN) == 1.0);
    }

    #[test]
    fn fly_speed_scales_smoothly_from_catchment_to_orbit() {
        let s_ground = fly_speed_mps(0.0, false);
        let s_valley = fly_speed_mps(85.0, false);
        let s_500 = fly_speed_mps(500.0, false);
        let s_10k = fly_speed_mps(10_000.0, false);
        let s_10m = fly_speed_mps(10_000_000.0, false);
        assert!((s_ground - FLY_BASE_MPS).abs() < 1e-9);
        assert!(s_valley >= 55.0 && s_valley <= 70.0, "valley speed={s_valley}");
        assert!(s_500 >= 445.0, "500 m speed={s_500}");
        assert!(s_10k > s_500);
        assert!(s_10m > s_10k);
        assert!(
            (fly_speed_mps(100.0, true) - fly_speed_mps(100.0, false) * FLY_SPRINT_MULT).abs()
                < 1e-9
        );

        // Verify WalkExplore -> FlyGlide climb crosses into PlanetaryWgs84 (10 km+) then HeliocentricIcrf (10,000 km+)
        let mut core = LocomotionCore::new();
        core.set_mode(MovementMode::FlyGlide, 0.0, 0.0, 0.25, [-22.0, 10.0, 28.0]);
        core.keys_up = true;
        let mut saw_planetary = false;
        let mut saw_heliocentric = false;
        for _ in 0..500 {
            core.step(0.05, false);
            if core.regime == ScaleRegime::PlanetaryWgs84 {
                saw_planetary = true;
            }
            if core.regime == ScaleRegime::HeliocentricIcrf {
                saw_heliocentric = true;
                break;
            }
        }
        assert!(saw_planetary, "expected climb through PlanetaryWgs84 regime");
        assert!(saw_heliocentric, "expected climb into HeliocentricIcrf regime");
    }

    #[test]
    fn fly_descend_keys_and_arrow_camera_look_work_reliably() {
        let mut core = LocomotionCore::new();
        core.set_mode(MovementMode::FlyGlide, 0.0, 0.0, 0.25, [-22.0, 120.0, 28.0]);
        core.pos[1] = 120.0;
        core.eye_y = 120.0;

        for key in ["KeyQ", "ControlLeft", "ControlRight", "KeyC"] {
            let y_before = core.pos[1];
            assert!(core.keydown(key, false, false), "{key} should engage Fly descend");
            core.step(0.05, false);
            assert!(core.pos[1] < y_before, "{key} should descend in FlyGlide");
            assert!(core.keyup(key), "{key} keyup should release Fly descend");
            assert!(!core.keys_down);
        }

        // Arrow keys rotate camera yaw & pitch in both FlyGlide and WalkExplore
        for mode in [MovementMode::FlyGlide, MovementMode::WalkExplore] {
            let mut cam = LocomotionCore::new();
            cam.set_mode(mode, 0.0, 0.0, 0.25, [-22.0, 20.0, 28.0]);
            let yaw0 = cam.yaw;
            assert!(cam.keydown("ArrowRight", false, false));
            cam.step(0.05, false);
            assert!(cam.yaw > yaw0);
            cam.keyup("ArrowRight");

            let yaw1 = cam.yaw;
            assert!(cam.keydown("ArrowLeft", false, false));
            cam.step(0.05, false);
            assert!(cam.yaw < yaw1);
            cam.keyup("ArrowLeft");

            let pitch0 = cam.pitch;
            assert!(cam.keydown("ArrowUp", false, false));
            cam.step(0.05, false);
            assert!(cam.pitch < pitch0);
            cam.keyup("ArrowUp");

            let pitch1 = cam.pitch;
            assert!(cam.keydown("ArrowDown", false, false));
            cam.step(0.05, false);
            assert!(cam.pitch > pitch1);
            cam.keyup("ArrowDown");
        }
    }

    #[test]
    fn creek_wading_and_sprint_scale_walk_velocity() {
        let mut dry = LocomotionCore::new();
        dry.set_mode(MovementMode::WalkExplore, 0.0, 0.0, 0.15, [-22.0, 5.49, 28.0]);
        dry.keys_forward = true;
        let start_z = dry.pos[2];
        dry.step(0.05, false);
        let walk_dz = (start_z - dry.pos[2]).abs();

        let mut sprint = LocomotionCore::new();
        sprint.set_mode(MovementMode::WalkExplore, 0.0, 0.0, 0.15, [-22.0, 5.49, 28.0]);
        sprint.keys_forward = true;
        sprint.keys_sprint = true;
        sprint.step(0.05, false);
        let sprint_dz = (start_z - sprint.pos[2]).abs();
        assert!((sprint_dz / walk_dz - SPRINT_MULT).abs() < 1e-3);

        // Inside the creek channel (z = 16, x = river_x(16)), ground <= 0.24 m applies wading resistance
        let rx = catchment_river_x(16.0);
        let mut wade = LocomotionCore::new();
        wade.set_mode(MovementMode::WalkExplore, 0.0, 0.0, 0.15, [rx as f32, 0.0, 16.0]);
        wade.keys_forward = true;
        assert!(wade.is_wading());
        let wade_start_z = wade.pos[2];
        wade.step(0.05, false);
        let wade_dz = (wade_start_z - wade.pos[2]).abs();
        assert!(wade_dz < walk_dz * 0.75, "creek wading should slow walk ({wade_dz} vs {walk_dz})");
    }

    #[test]
    fn virtual_joystick_normalizes_deadzone_and_unit_circle() {
        assert_eq!(normalize_joystick(0.0, 0.0, 44.0, 0.12), [0.0, 0.0]);
        assert_eq!(normalize_joystick(2.0, -2.0, 44.0, 0.12), [0.0, 0.0]);
        assert_eq!(normalize_joystick(f64::NAN, 10.0, 44.0, 0.12), [0.0, 0.0]);

        // Full up push (dy = -100, beyond max_radius 44) clamps to [0.0, 1.0] forward
        let up = normalize_joystick(0.0, -100.0, 44.0, 0.12);
        assert!(up[0].abs() < 1e-9);
        assert!((up[1] - 1.0).abs() < 1e-9);

        // Diagonal overflow stays inside unit circle
        let diag = normalize_joystick(80.0, -80.0, 44.0, 0.12);
        let mag = (diag[0] * diag[0] + diag[1] * diag[1]).sqrt();
        assert!((mag - 1.0).abs() < 1e-9);
        assert!(diag[0] > 0.0 && diag[1] > 0.0);
    }

    #[test]
    fn walk_explore_conforms_to_terrain_and_supports_hop() {
        let mut core = LocomotionCore::new();
        core.set_mode(MovementMode::WalkExplore, 0.0, 0.0, 0.15, [-22.0, 5.49, 28.0]);
        let start_eye = core.eye_y;
        assert!((start_eye - (4.4909216892549235 + EYE_HEIGHT_M)).abs() < 1e-5);
        core.trigger_hop();
        assert!(!core.grounded);
        core.step(0.05, false);
        assert!(core.pos[1] > 4.4909, "hop should lift feet off ground");
        for _ in 0..40 {
            core.step(0.05, false);
        }
        assert!(core.grounded, "player should land back on catchment");
    }

    #[test]
    fn portrait_framing_leaves_desktop_landscape_untouched() {
        assert_eq!(portrait_observe_framing_offset(1280.0, 720.0), (0.0, 0.0));
        assert_eq!(portrait_observe_framing_offset(600.0, 600.0), (0.0, 0.0));
        assert_eq!(portrait_observe_framing_offset(0.0, 844.0), (0.0, 0.0));
        let (yaw, target) = apply_portrait_observe_offset(-0.5586, [-22.0, 5.49, 28.0], 1280.0, 720.0);
        assert_eq!(yaw, -0.5586);
        assert_eq!(target, [-22.0, 5.49, 28.0]);
    }

    #[test]
    fn portrait_framing_offsets_narrow_mobile_viewport() {
        let (dyaw, dtx) = portrait_observe_framing_offset(390.0, 844.0);
        assert!((dyaw - 0.52).abs() < 1e-4, "expected ~0.52 rad portrait yaw offset, got {dyaw}");
        assert!((dtx - 0.9).abs() < 1e-4, "expected ~0.9 m portrait lateral offset, got {dtx}");
        let (yaw, target) = apply_portrait_observe_offset(-0.5586, [-22.0, 5.49, 28.0], 390.0, 844.0);
        assert!((yaw - (-0.0386)).abs() < 1e-4);
        assert!((target[0] - (-21.1)).abs() < 1e-4);
        assert_eq!(target[1], 5.49);
        assert_eq!(target[2], 28.0);
    }

    #[test]
    fn drive_vehicle_mode_hands_off_camera_and_inputs() {
        assert_eq!(MovementMode::from_str("4"), Some(MovementMode::DriveVehicle));
        assert_eq!(MovementMode::from_str("drive"), Some(MovementMode::DriveVehicle));
        assert_eq!(MovementMode::DriveVehicle.as_str(), "drive");
        assert_eq!(MovementMode::DriveVehicle.label(), "Drive");
        assert_eq!(MovementMode::DriveVehicle.next(), MovementMode::WalkExplore);

        let mut core = LocomotionCore::new();
        assert!(core.set_mode(MovementMode::DriveVehicle, 0.5, 0.2, 18.0, [-22.0, 5.49, 28.0]));
        assert_eq!(core.mode, MovementMode::DriveVehicle);
        // Movement keys must NOT be consumed in DriveVehicle so the vehicle controller owns them.
        assert!(!core.keydown("w", false, false));
        assert!(!core.keydown("a", false, false));
        assert!(!core.keyup("w"));
        // Step is a no-op while driving so locomotion does not overwrite vehicle position.
        let pos_before = core.pos;
        core.keys_forward = true;
        core.step(0.05, false);
        assert_eq!(core.pos, pos_before);
        // Exiting DriveVehicle back to WalkExplore snaps cleanly to terrain.
        assert!(core.set_mode(MovementMode::WalkExplore, 0.5, 0.2, 6.5, [-22.0, 5.49, 28.0]));
        assert_eq!(core.mode, MovementMode::WalkExplore);
    }

    #[test]
    fn perspective_toggle_v_key_and_anatomy_xray_state() {
        let mut core = LocomotionCore::new();
        assert!(!core.third_person);
        assert_eq!(core.perspective_str(), "first-person");
        assert!(!core.anatomy_xray);

        core.set_mode(MovementMode::WalkExplore, 0.0, 0.0, 0.15, [-22.0, 5.49, 28.0]);
        assert!(core.keydown("v", false, false));
        assert!(core.third_person);
        assert_eq!(core.perspective_str(), "third-person-chase");
        assert!((core.walk_zoom - 3.4).abs() < 1e-4);

        assert!(core.keydown("V", false, false));
        assert!(!core.third_person);
        assert_eq!(core.perspective_str(), "first-person");
        assert!((core.walk_zoom - FIRST_PERSON_WALK_ZOOM).abs() < 1e-4);

        // V key also toggles perspective while in DriveVehicle mode.
        core.set_mode(MovementMode::DriveVehicle, 0.0, 0.0, 6.5, [-22.0, 5.49, 28.0]);
        assert!(core.keydown("v", false, false));
        assert!(core.third_person);

        assert!(core.toggle_anatomy_xray());
        assert!(core.anatomy_xray);
        assert!(!core.toggle_anatomy_xray());
        assert!(!core.anatomy_xray);
    }

    #[test]
    fn observer_saved_restores_overview_zoom_and_pitch_above_current_walker_position() {
        let mut core = LocomotionCore::new();
        core.set_mode(MovementMode::WalkExplore, 0.42, 0.08, 4.5, [-22.0, 5.49, 28.0]);
        core.pos[0] = -14.0;
        core.pos[2] = 18.0;
        // Switching through FlyGlide must preserve original observer_saved
        core.set_mode(MovementMode::FlyGlide, 0.42, 0.1, 0.05, [-14.0, 6.0, 18.0]);
        core.set_mode(MovementMode::ObserveOrbit, 0.42, 0.1, 0.05, [-14.0, 6.0, 18.0]);
        let (yaw, pitch, zoom, target) = core.take_restored_observer_camera();
        assert!((yaw - 0.42).abs() < 1e-4);
        assert!(pitch >= 0.24, "restored pitch ({pitch}) must be >= 0.24 rad");
        assert!(zoom >= 12.0, "restored zoom ({zoom}) must be >= 12.0 m");
        assert!((target[0] - (-14.0)).abs() < 1e-4);
        assert!((target[2] - 18.0).abs() < 1e-4);
    }

    #[test]
    fn crouch_and_sit_lower_eye_height_with_full_first_person_vertical_pitch() {
        let mut core = LocomotionCore::new();
        core.set_mode(MovementMode::WalkExplore, 0.0, 0.0, 18.0, [-25.6, 5.49, 31.4]);
        let ground = core.pos[1];
        core.toggle_crouch();
        core.step(0.05, true);
        assert!((core.eye_y - (ground + CROUCH_EYE_HEIGHT_M)).abs() < 1e-5);
        core.toggle_sit();
        core.step(0.05, true);
        assert!((core.eye_y - (ground + SIT_EYE_HEIGHT_M)).abs() < 1e-5);
        // 1st-person permits full +-1.48 rad vertical pitch
        core.apply_look_delta(0.0, -500.0);
        assert!((core.pitch - (-PITCH_LIMIT_FIRST_PERSON)).abs() < 1e-4);
    }

    #[test]
    fn walk_mode_pale_clearing_and_dry_bank_never_sink() {
        let camp_y = catchment_height_at(-22.0, 28.0);
        // Everywhere in the pale clearing behind the camper, feet stay >= clearing terrace.
        for &(x, z) in &[(-34.0, 16.0), (-25.6, 31.4), (-10.0, 20.0), (-8.0, 40.0)] {
            let safe = safe_walk_ground_height(x, z, 0.2);
            assert!(
                safe >= camp_y - 1e-6,
                "clearing ({x}, {z}) must stay >= {camp_y}, got {safe}"
            );
        }
        // Dry bank outside the creek channel never dips below CATCHMENT_WATER_LEVEL_M + 0.05.
        let dry_bank = safe_walk_ground_height(-40.0, 0.0, 0.1);
        assert!(dry_bank >= CATCHMENT_WATER_LEVEL_M + 0.05 - 1e-6);

        // Genuine creek channel still permits wading below CREEK_WATER_LEVEL_M.
        let rx16 = catchment_river_x(16.0);
        let bed16 = catchment_height_at(rx16, 16.0);
        assert!(safe_walk_ground_height(rx16, 16.0, bed16) < CREEK_WATER_LEVEL_M);
    }

    #[test]
    fn pale_beige_clearing_behind_camper_matches_rendered_reference_terrain() {
        // B4-04: Behind the camper (z < 16), canberra-reference-terrain (reference-terrain-model.10d)
        // pokes up to 4.53 m above habitat-terrain's 2.0..3.1 m dip. Feet must stand on top of the
        // rendered pale beige surface with zero waist/chest sink.
        let clearing_samples: &[(f64, f64, f64)] = &[
            (-22.0, 16.0, 3.85),
            (-18.0, 12.0, 4.10),
            (-18.0, 8.0, 4.53),
            (-14.0, 12.0, 3.80),
            (-14.0, 4.0, 4.20),
            (-10.0, 12.0, 3.05),
            (-6.0, 8.0, 3.10),
            (-18.0, 0.0, 3.70),
        ];
        for &(x, z, rendered_min_y) in clearing_samples {
            let raw = catchment_height_at(x, z);
            let safe = safe_walk_ground_height(x, z, raw);
            assert!(
                safe >= rendered_min_y,
                "pale beige clearing ({x}, {z}): safe_walk_ground_height={safe:.3} < rendered {rendered_min_y:.3} (raw habitat-terrain={raw:.3})"
            );
        }
        // High-elevation GIS DriveRegion tablelands (y >= 20 m) are never altered by the woodland envelope.
        assert!((safe_walk_ground_height(-18.0, 8.0, 540.0) - 540.0).abs() < 1e-9);
    }
}
