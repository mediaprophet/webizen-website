//! Resident `LoadedTile` terrain heightfield, `.m64` hydrology/shear, and road surface lookups.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::plenum_world::{
    decode_m64_height_and_hydrology_with_dims, DecodedM64StrataGrid,
    DEFAULT_NATURAL_REGOLITH_SHEAR_KPA,
};
use super::super::vehicle::SurfaceType;
use super::types::{RoadSurfaceKind, TileDescriptor, MAX_ELEVATION_M, MIN_ELEVATION_M};
use super::validation::validate_tile_descriptor;

/// A resident terrain tile with decoded heightfield samples, optional `.m64` hydrology/soil
/// strata columns, and road surface polylines.
#[derive(Clone, Debug)]
pub struct LoadedTile {
    pub(super) descriptor: TileDescriptor,
    heights: Vec<f32>,
    m64_grid: Option<DecodedM64StrataGrid>,
    byte_footprint: u64,
}

impl LoadedTile {
    /// Construct a `LoadedTile` from validated raw little-endian `f32` elevation bytes.
    pub fn from_f32le(descriptor: TileDescriptor, raw: &[u8]) -> Result<Self, String> {
        validate_tile_descriptor(&descriptor)?;
        let count = descriptor.grid_size[0]
            .checked_mul(descriptor.grid_size[1])
            .ok_or_else(|| "Heightfield grid dimensions overflow".to_string())?;
        let expected_len = count
            .checked_mul(4)
            .ok_or_else(|| "Heightfield byte length overflow".to_string())?;
        if raw.len() != expected_len {
            return Err(format!(
                "Tile '{}' heightfield byte length {} != expected {}",
                descriptor.tile_id,
                raw.len(),
                expected_len
            ));
        }
        let heights: Vec<f32> = raw
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect();
        Self::from_heights(descriptor, heights)
    }

    /// Construct a `LoadedTile` directly from a validated `m64\0` (`v1`/`v2`/`v3`) binary container
    /// carrying `Mode 0x02` (`M64StrataColumnRecord`) elevation, hydrology, and soil-shear columns.
    pub fn from_m64(descriptor: TileDescriptor, raw: &[u8]) -> Result<Self, String> {
        validate_tile_descriptor(&descriptor)?;
        let decoded = decode_m64_height_and_hydrology_with_dims(raw, Some(descriptor.grid_size))?;
        let heights = decoded.heights_m.clone();
        let mut tile = Self::from_heights(descriptor, heights)?;
        tile.byte_footprint = tile.byte_footprint.max(raw.len() as u64);
        tile.m64_grid = Some(decoded);
        Ok(tile)
    }

    /// Construct a `LoadedTile` from decoded `f32` height samples (row-major `iz * nx + ix`).
    pub fn from_heights(descriptor: TileDescriptor, heights: Vec<f32>) -> Result<Self, String> {
        validate_tile_descriptor(&descriptor)?;
        let count = descriptor.grid_size[0]
            .checked_mul(descriptor.grid_size[1])
            .ok_or_else(|| "Heightfield grid dimensions overflow".to_string())?;
        if heights.len() != count {
            return Err(format!(
                "Tile '{}' sample count {} != expected {}",
                descriptor.tile_id,
                heights.len(),
                count
            ));
        }
        if heights.iter().any(|y| {
            !y.is_finite() || (*y as f64) < MIN_ELEVATION_M || (*y as f64) > MAX_ELEVATION_M
        }) {
            return Err(format!(
                "Tile '{}' heightfield contains invalid or out-of-range elevations",
                descriptor.tile_id
            ));
        }
        let sample_bytes = (heights.len() as u64).saturating_mul(4);
        let byte_footprint = descriptor.estimated_bytes().max(sample_bytes);
        Ok(Self {
            descriptor,
            heights,
            m64_grid: None,
            byte_footprint,
        })
    }

    pub fn tile_id(&self) -> &str {
        &self.descriptor.tile_id
    }

    pub fn descriptor(&self) -> &TileDescriptor {
        &self.descriptor
    }

    pub fn heights(&self) -> &[f32] {
        &self.heights
    }

    /// Total byte footprint of this resident tile (heightfield + declared meshes/scenery).
    pub fn byte_footprint(&self) -> u64 {
        self.byte_footprint
    }

    /// Closed horizontal bounds `([min_x, min_z], [max_x, max_z])` in ENU metres.
    pub fn bounds_enu(&self) -> ([f64; 2], [f64; 2]) {
        (self.descriptor.origin_enu_m, self.descriptor.max_enu_m())
    }

    /// Returns `true` if `(x, z)` lies within the closed ENU bounds of this tile.
    pub fn contains(&self, x: f64, z: f64) -> bool {
        self.descriptor.contains_point(x, z)
    }

    /// Interpolate terrain elevation at `(x, z)` using the exact diagonal triangle split
    /// used by `drive_region.rs` and the terrain producer's visible triangle grid.
    pub fn height(&self, x: f64, z: f64) -> f64 {
        let [left, top] = self.descriptor.origin_enu_m;
        let spacing = self.descriptor.spacing_m;
        let [nx, nz] = self.descriptor.grid_size;
        let u = ((x - left) / spacing).clamp(0.0, (nx - 1) as f64);
        let v = ((z - top) / spacing).clamp(0.0, (nz - 1) as f64);
        let ix = (u as usize).min(nx - 2);
        let iz = (v as usize).min(nz - 2);
        let (u, v) = (u - ix as f64, v - iz as f64);
        let row = iz * nx + ix;
        let a = self.heights[row] as f64;
        let b = self.heights[row + 1] as f64;
        let c = self.heights[row + nx] as f64;
        let d = self.heights[row + nx + 1] as f64;
        if u >= v {
            a + (b - a) * u + (d - b) * v
        } else {
            a + (d - c) * u + (c - a) * v
        }
    }

    /// Classify road/track surface at `(x, z)` against this tile's polylines.
    /// Returns `None` if `(x, z)` is off-road within this tile.
    pub fn road_surface_kind_at(&self, x: f64, z: f64) -> Option<RoadSurfaceKind> {
        if !x.is_finite() || !z.is_finite() {
            return None;
        }
        let mut best: Option<RoadSurfaceKind> = None;
        for road in &self.descriptor.roads {
            let limit = road.half_width_m * road.half_width_m;
            for p in road.points_enu_m.windows(2) {
                let ([ax, az], [bx, bz]) = (p[0], p[1]);
                let (dx, dz) = (bx - ax, bz - az);
                let denom = (dx * dx + dz * dz).max(1e-8);
                let t = (((x - ax) * dx + (z - az) * dz) / denom).clamp(0.0, 1.0);
                let dist_sq = (x - (ax + dx * t)).powi(2) + (z - (az + dz * t)).powi(2);
                if dist_sq <= limit {
                    if best.map_or(true, |cur| road.surface.junction_rank() > cur.junction_rank()) {
                        best = Some(road.surface);
                    }
                    break;
                }
            }
        }
        best
    }

    /// Access the decoded `Mode 0x02` `.m64` hydrology & soil-shear grid if this tile was loaded from `.m64`.
    pub fn m64_grid(&self) -> Option<&DecodedM64StrataGrid> {
        self.m64_grid.as_ref()
    }

    /// Sample `(elevation_m, fluid_depth_m, flow_xy_mps, shear_kpa)` at `(x, z)`.
    /// Uses diagonal-triangle C0 height interpolation coupled with bilinear `.m64` hydrology/shear.
    pub fn sample_ground_and_water(&self, x: f64, z: f64) -> (f64, f64, [f32; 2], f32) {
        let h = self.height(x, z);
        if let Some(grid) = &self.m64_grid {
            let (min_xz, max_xz) = self.bounds_enu();
            let (_, fluid_depth_m, flow_xy_mps, shear_kpa) =
                grid.sample_bilinear_xz(min_xz, max_xz, x, z);
            (h, fluid_depth_m, flow_xy_mps, shear_kpa)
        } else {
            (h, 0.0, [0.0, 0.0], DEFAULT_NATURAL_REGOLITH_SHEAR_KPA)
        }
    }

    /// Bilinearly sample `(fluid_depth_m, flow_xy_mps)` at `(x, z)`.
    pub fn water_surface_and_flow(&self, x: f64, z: f64) -> (f64, [f32; 2]) {
        let (_, depth, flow, _) = self.sample_ground_and_water(x, z);
        (depth, flow)
    }

    /// Bilinearly sample Mohr-Coulomb bulk soil shear strength (`kPa`) at `(x, z)`.
    pub fn soil_shear_kpa(&self, x: f64, z: f64) -> f32 {
        self.sample_ground_and_water(x, z).3
    }

    /// Classify driving surface at `(x, z)` within this tile, preferring road polylines and
    /// falling back to `.m64` `Mode 0x02` soil-shear & hydrology mechanics before `GrassClearing`.
    pub fn surface(&self, x: f64, z: f64) -> SurfaceType {
        if let Some(kind) = self.road_surface_kind_at(x, z) {
            return kind.to_surface_type();
        }
        if self.m64_grid.is_some() {
            let (_, fluid_depth_m, _, shear_kpa) = self.sample_ground_and_water(x, z);
            if fluid_depth_m > 0.04 {
                return SurfaceType::CreekBank;
            }
            if shear_kpa >= 600.0 {
                return SurfaceType::BitumenRoad;
            }
            if shear_kpa >= 180.0 {
                return SurfaceType::GravelTrack;
            }
            if shear_kpa <= 26.0 {
                return SurfaceType::AlluvialSilt;
            }
        }
        SurfaceType::GrassClearing
    }
}
