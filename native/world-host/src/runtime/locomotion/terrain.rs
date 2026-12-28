// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Real DEM (`.f32` heightfield), `.10d` `TerrainTriMesh`, and `.m64` ground sampler
//! with continuous analytical relief fallback (zero hardcoded camp tables or boxes).

use super::types::{
    smoothstep, CATCHMENT_WATER_LEVEL_M, CREEK_WADE_FACTOR, CREEK_WATER_LEVEL_M,
    OPEN_CORRIDOR_HALF_SPAN_M, SLOPE_CLAMP_DEG, SLOPE_MIN_FACTOR, SLOPE_STEEP_DEG,
};
use std::cell::RefCell;

/// Mounted bilinear `.f32` DEM heightfield grid (e.g. `tile_0_0.f32`, `cotter-height-*.f32`).
#[derive(Clone, Debug)]
pub struct DemHeightfieldGrid {
    min_x: f64,
    max_x: f64,
    min_z: f64,
    max_z: f64,
    nx: usize,
    nz: usize,
    heights: Vec<f32>,
}

impl DemHeightfieldGrid {
    pub fn new(
        min_x: f64,
        max_x: f64,
        min_z: f64,
        max_z: f64,
        nx: usize,
        nz: usize,
        heights: Vec<f32>,
    ) -> Result<Self, &'static str> {
        if nx < 2 || nz < 2 {
            return Err("DEM grid dimensions must be at least 2x2");
        }
        if !min_x.is_finite()
            || !max_x.is_finite()
            || !min_z.is_finite()
            || !max_z.is_finite()
            || max_x <= min_x
            || max_z <= min_z
        {
            return Err("DEM grid bounds must be finite with max > min");
        }
        let expected = nx.checked_mul(nz).ok_or("DEM grid dimensions overflow")?;
        if heights.len() != expected {
            return Err("DEM height buffer length does not match nx * nz");
        }
        if !heights.iter().all(|h| h.is_finite()) {
            return Err("DEM height buffer contains non-finite values");
        }
        Ok(Self {
            min_x,
            max_x,
            min_z,
            max_z,
            nx,
            nz,
            heights,
        })
    }

    pub fn from_f32_le_bytes(
        min_x: f64,
        max_x: f64,
        min_z: f64,
        max_z: f64,
        nx: usize,
        nz: usize,
        raw_le_bytes: &[u8],
    ) -> Result<Self, &'static str> {
        if raw_le_bytes.len() % 4 != 0 {
            return Err("DEM f32 byte buffer length must be a multiple of 4");
        }
        let heights: Vec<f32> = raw_le_bytes
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        Self::new(min_x, max_x, min_z, max_z, nx, nz, heights)
    }

    pub fn sample_bilinear(&self, x: f64, z: f64) -> Option<f64> {
        if !x.is_finite()
            || !z.is_finite()
            || x < self.min_x
            || x > self.max_x
            || z < self.min_z
            || z > self.max_z
        {
            return None;
        }
        let u = ((x - self.min_x) / (self.max_x - self.min_x)) * ((self.nx - 1) as f64);
        let v = ((z - self.min_z) / (self.max_z - self.min_z)) * ((self.nz - 1) as f64);
        let ix = (u.floor() as usize).min(self.nx - 2);
        let iz = (v.floor() as usize).min(self.nz - 2);
        let tx = (u - ix as f64).clamp(0.0, 1.0);
        let tz = (v - iz as f64).clamp(0.0, 1.0);
        let h00 = self.heights[iz * self.nx + ix] as f64;
        let h10 = self.heights[iz * self.nx + ix + 1] as f64;
        let h01 = self.heights[(iz + 1) * self.nx + ix] as f64;
        let h11 = self.heights[(iz + 1) * self.nx + ix + 1] as f64;
        let h0 = h00 + (h10 - h00) * tx;
        let h1 = h01 + (h11 - h01) * tx;
        Some(h0 + (h1 - h0) * tz)
    }

    /// Shift local ENU grid bounds by `(-dx, -dz)` after a floating-origin rebase.
    pub fn shift_origin(&mut self, dx: f64, dz: f64) {
        if !dx.is_finite() || !dz.is_finite() {
            return;
        }
        self.min_x -= dx;
        self.max_x -= dx;
        self.min_z -= dz;
        self.max_z -= dz;
    }
}

thread_local! {
    static ACTIVE_DEM_GRID: RefCell<Option<DemHeightfieldGrid>> = const { RefCell::new(None) };
}

/// Register an active `.f32` DEM heightfield grid for bilinear sampling across native and WASM.
pub fn register_dem_heightfield_f32(
    min_x: f64,
    max_x: f64,
    min_z: f64,
    max_z: f64,
    nx: usize,
    nz: usize,
    heights: Vec<f32>,
) -> Result<(), &'static str> {
    let grid = DemHeightfieldGrid::new(min_x, max_x, min_z, max_z, nx, nz, heights)?;
    ACTIVE_DEM_GRID.with(|slot| {
        *slot.borrow_mut() = Some(grid);
    });
    Ok(())
}

/// Register an active `.f32` little-endian byte buffer DEM heightfield grid (fail-closed validation).
pub fn register_dem_heightfield_from_f32_bytes(
    min_x: f64,
    max_x: f64,
    min_z: f64,
    max_z: f64,
    nx: usize,
    nz: usize,
    raw_le_bytes: &[u8],
) -> Result<(), &'static str> {
    let grid = DemHeightfieldGrid::from_f32_le_bytes(min_x, max_x, min_z, max_z, nx, nz, raw_le_bytes)?;
    ACTIVE_DEM_GRID.with(|slot| {
        *slot.borrow_mut() = Some(grid);
    });
    Ok(())
}

/// Clear the currently mounted `.f32` DEM heightfield grid.
pub fn clear_dem_heightfield() {
    ACTIVE_DEM_GRID.with(|slot| {
        *slot.borrow_mut() = None;
    });
}

/// Shift the active mounted `.f32` DEM heightfield bounds by `(-dx, -dz)` to stay synchronized
/// with the rebased local ENU floating-origin frame.
pub fn shift_active_dem_origin(dx: f64, dz: f64) {
    if !dx.is_finite() || !dz.is_finite() {
        return;
    }
    ACTIVE_DEM_GRID.with(|slot| {
        if let Some(grid) = slot.borrow_mut().as_mut() {
            grid.shift_origin(dx, dz);
        }
    });
}

/// Sample the active mounted `.f32` DEM heightfield at `(x, z)` when resident and in bounds.
pub fn sample_active_dem_height(x: f64, z: f64) -> Option<f64> {
    ACTIVE_DEM_GRID.with(|slot| slot.borrow().as_ref()?.sample_bilinear(x, z))
}

/// Deterministic river centreline `x(z)` matching `site/realms/*.vibe` hydrology curve.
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

/// Public alias for the inner Cotter catchment relief (`[-295..+295]`).
pub fn cotter_natural_height(x: f64, z: f64) -> f64 {
    natural_height(x, z)
}

/// Blend an outer Cotter `.f32` DEM elevation seamlessly into the inner catchment surface
/// so `ACTIVE_DEM_GRID` and the outer splatted mesh agree everywhere without a `-1.25 m` pit
/// or floating vegetation in `80..300 m`.
pub fn cotter_blended_dem_height(
    x: f64,
    z: f64,
    shifted_dem_y: f32,
    outer_mesh_underbias: bool,
) -> f32 {
    let d_edge = x.abs().max(z.abs());
    let inner_y = crate::runtime::sample_active_terrain_height(x, z)
        .unwrap_or_else(|| natural_height(x, z)) as f32;
    if d_edge <= 295.0 {
        if outer_mesh_underbias {
            return inner_y - 4.5 * (1.0 - smoothstep(250.0, 295.0, d_edge) as f32);
        }
        return inner_y;
    }
    if d_edge < 460.0 {
        let s = smoothstep(295.0, 460.0, d_edge) as f32;
        return inner_y * (1.0 - s) + shifted_dem_y * s;
    }
    shifted_dem_y
}

/// Active DEM/heightfield terrain elevation sampler at `(x, z)` in metres:
/// prefers mounted `.f32` DEM grid -> mounted `.10d` `TerrainTriMesh` -> mounted `.m64` strata grid
/// -> continuous analytical relief fallback (zero hardcoded camp tables or bounding-box clamps).
pub fn terrain_height_at(x: f64, z: f64) -> f64 {
    if let Some(h) = crate::runtime::sample_active_terrain_height(x, z) {
        if h.is_finite() {
            return h;
        }
    }
    if let Some(h) = sample_active_dem_height(x, z) {
        return h;
    }
    #[cfg(all(target_arch = "wasm32", not(test)))]
    if let Some(sample) = super::super::plenum_world::sample_live_plenum_ground(x, z) {
        let h = sample.effective_elevation_m;
        if h.is_finite() {
            return h;
        }
    }
    if x.abs() <= 600.0 && z.abs() <= 600.0 {
        natural_height(x, z)
    } else {
        outer_height(x, z)
    }
}

/// Ground datum under `(x, z)` — delegates directly to [`terrain_height_at`].
pub fn terrain_datum_at(x: f64, z: f64) -> f64 {
    terrain_height_at(x, z)
}

/// Generic walkable ground height guard without hardcoded camp rectangles or baked tables:
/// keeps non-finite inputs grounded via [`terrain_height_at`] and keeps dry low-elevation
/// banks above `CATCHMENT_WATER_LEVEL_M + 0.05` while leaving real GIS DEM elevations untouched.
pub fn safe_walk_ground_height(x: f64, z: f64, raw_h: f64) -> f64 {
    let mut h = if raw_h.is_finite() {
        raw_h
    } else {
        terrain_height_at(x, z)
    };
    let river_dist = (x - catchment_river_x(z)).abs();
    if h < 20.0 && river_dist > 7.5 {
        h = h.max(CATCHMENT_WATER_LEVEL_M + 0.05);
    }
    h
}

/// Upward unit normal of the active terrain surface at `(x, z)` from a 0.45 m finite difference.
pub fn catchment_normal_at(x: f64, z: f64) -> [f32; 3] {
    if let Some(n) = crate::runtime::live_terrain_normal_at(x, z) {
        return n;
    }
    const EPS: f64 = 0.45;
    let h_l = terrain_height_at(x - EPS, z);
    let h_r = terrain_height_at(x + EPS, z);
    let h_d = terrain_height_at(x, z - EPS);
    let h_u = terrain_height_at(x, z + EPS);
    let nx = -(h_r - h_l) / (2.0 * EPS);
    let nz = -(h_u - h_d) / (2.0 * EPS);
    let ny = 1.0;
    let len = (nx * nx + ny * ny + nz * nz).sqrt();
    if !len.is_finite() || len < 1e-9 {
        return [0.0, 1.0, 0.0];
    }
    [(nx / len) as f32, (ny / len) as f32, (nz / len) as f32]
}

/// Slope angle in radians of the active terrain surface at `(x, z)` (`0` = level).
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
    if let Some(dem_h) = sample_active_dem_height(x, z) {
        return (dem_h, -span, span, -span, span);
    }
    if let Some(live_h) = crate::runtime::sample_active_terrain_height(x, z) {
        if live_h.is_finite() {
            return (live_h, -span, span, -span, span);
        }
    }
    if let Some((h, min_x, max_x, min_z, max_z)) =
        super::super::play::drive_region_terrain_at(x, z)
    {
        let ground = safe_walk_ground_height(x, z, h);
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
            return (safe_walk_ground_height(x, z, plenum_h), -span, span, -span, span);
        }
    }
    let ground = safe_walk_ground_height(x, z, terrain_height_at(x, z));
    (ground, -span, span, -span, span)
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn active_walk_bounds_and_height(x: f64, z: f64) -> (f64, f64, f64, f64, f64) {
    let span = OPEN_CORRIDOR_HALF_SPAN_M;
    if let Some(dem_h) = sample_active_dem_height(x, z) {
        return (dem_h, -span, span, -span, span);
    }
    if let Some(live_h) = crate::runtime::sample_active_terrain_height(x, z) {
        if live_h.is_finite() {
            return (live_h, -span, span, -span, span);
        }
    }
    let ground = safe_walk_ground_height(x, z, terrain_height_at(x, z));
    (ground, -span, span, -span, span)
}
