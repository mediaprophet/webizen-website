// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Real DEM (`.f32` heightfield), `.10d` `TerrainTriMesh`, and `.m64` ground sampler
//! with neutral flat `0.0 m` fallback when unloaded (zero hardcoded analytical river or valley curves).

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

/// Neutral river centreline offset when no DEM hydrology grid is mounted.
/// Real water routing comes from mounted `.emf` / DEM hydrology grids in `hmc_physics::water_field`.
pub fn catchment_river_x(_z: f64) -> f64 {
    0.0
}

pub(super) fn natural_height(_x: f64, _z: f64) -> f64 {
    0.0
}

/// Neutral fallback height when no terrain mesh or DEM grid is mounted.
pub fn cotter_natural_height(x: f64, z: f64) -> f64 {
    natural_height(x, z)
}

/// Depress the outer regional DEM cleanly below the co-mounted `600 m x 600 m` inner `.10d`
/// catchment terrain square (`[-300, +300]^2`) when inner terrain is resident at `(x, z)` so
/// coarse outer triangle chords never poke through concave valleys, with zero hole if absent.
pub fn cotter_blended_dem_height(
    x: f64,
    z: f64,
    shifted_dem_y: f32,
    outer_mesh_underbias: bool,
) -> f32 {
    let Some(inner_h) = crate::runtime::sample_active_terrain_height(x, z).filter(|h| h.is_finite())
    else {
        return shifted_dem_y;
    };
    if outer_mesh_underbias {
        let d_box = x.abs().max(z.abs());
        if d_box <= 300.0 {
            let t = ((d_box - 275.0) / 25.0).clamp(0.0, 1.0) as f32;
            return (inner_h as f32) - (1.0 - t) * 3.8;
        }
    }
    inner_h as f32
}

/// Active DEM/heightfield terrain elevation sampler at `(x, z)` in metres:
/// prefers mounted `.10d` `TerrainTriMesh` -> mounted `.f32` DEM grid -> live Plenum ground
/// -> neutral `0.0 m` datum when unloaded (zero hardcoded analytical river or terrain curves).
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
    0.0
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
