//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::types::{
    smoothstep, CATCHMENT_WATER_LEVEL_M, CREEK_WADE_FACTOR, CREEK_WATER_LEVEL_M,
    OPEN_CORRIDOR_HALF_SPAN_M, SLOPE_CLAMP_DEG, SLOPE_MIN_FACTOR, SLOPE_STEEP_DEG,
};

/// Deterministic river centreline `x(z)` matching `site/world/field-study.vibe` and `terrain.js`.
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

pub(super) fn natural_height(x: f64, z: f64) -> f64 {
    let r = (x * x + z * z).sqrt();
    let s_outer = smoothstep(68.0, 112.0, r);
    let c = core_height(x, z);
    if s_outer <= 0.0 {
        return c;
    }
    let o = outer_height(x, z);
    c + (o - c) * s_outer
}

/// Deterministic `600 m x 600 m` catchment heightfield matching `site/world/field-study.vibe`.
pub fn catchment_height_at(x: f64, z: f64) -> f64 {
    let d = ((x + 22.0) * (x + 22.0) + (z - 28.0) * (z - 28.0)).sqrt();
    let level = natural_height(-22.0, 28.0);
    let t = ((d - 8.0) / 5.0).clamp(0.0, 1.0);
    level + (natural_height(x, z) - level) * t * t * (3.0 - 2.0 * t)
}

/// Ground datum under `(x, z)` — live Plenum `.m64` ground when mounted, catchment heightfield inside the valley, outer relief beyond.
pub fn terrain_datum_at(x: f64, z: f64) -> f64 {
    if let Some(h) = crate::runtime::sample_active_terrain_height(x, z) {
        if h.is_finite() {
            return h;
        }
    }
    #[cfg(all(target_arch = "wasm32", not(test)))]
    if let Some(sample) = super::super::plenum_world::sample_live_plenum_ground(x, z) {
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
    if let Some(n) = crate::runtime::live_terrain_normal_at(x, z) {
        return n;
    }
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

#[cfg(target_arch = "wasm32")]
pub(super) fn active_walk_bounds_and_height(x: f64, z: f64) -> (f64, f64, f64, f64, f64) {
    let span = OPEN_CORRIDOR_HALF_SPAN_M;
    if let Some(live_h) = crate::runtime::sample_active_terrain_height(x, z) {
        if live_h.is_finite() {
            return (live_h, -span, span, -span, span);
        }
    }
    if let Some((h, min_x, max_x, min_z, max_z)) =
        super::super::play::drive_region_terrain_at(x, z)
    {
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
    if let Some(sample) = super::super::plenum_world::sample_live_plenum_ground(x, z) {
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
pub(super) fn active_walk_bounds_and_height(x: f64, z: f64) -> (f64, f64, f64, f64, f64) {
    let span = OPEN_CORRIDOR_HALF_SPAN_M;
    if let Some(live_h) = crate::runtime::sample_active_terrain_height(x, z) {
        if live_h.is_finite() {
            return (live_h, -span, span, -span, span);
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
