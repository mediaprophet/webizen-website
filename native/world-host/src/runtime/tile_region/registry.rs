// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! `TileRegionRegistry` multi-tile lookup, surface stitching, C0 seam verification,
//! zero-misrouting global WGS84 `z0..z20` routing, and `HermiteCorridorSegment` evaluation.

use super::super::vehicle::SurfaceType;
use super::super::world_grid::zone_routing::{
    route_plenum_zone_wgs84, GlobalTileTier, ZoneRouteTarget,
};
use super::loaded_tile::LoadedTile;
use super::types::{
    RoadSurfaceKind, TileDescriptor, TileSpawn, WorldTileIndex, MAX_ROAD_HALF_WIDTH_M,
};
use super::validation::validate_world_tile_index;
use qualia_geospatial::corridor::HermiteCorridorSegment;
use std::collections::BTreeMap;

/// Multi-tile spatial registry holding a validated `WorldTileIndex` and resident `LoadedTile`s.
#[derive(Clone, Debug)]
pub struct TileRegionRegistry {
    index: WorldTileIndex,
    loaded: BTreeMap<String, LoadedTile>,
}

impl TileRegionRegistry {
    /// Create a new registry from a `WorldTileIndex` after strict schema validation.
    pub fn from_index(index: WorldTileIndex) -> Result<Self, String> {
        validate_world_tile_index(&index)?;
        Ok(Self {
            index,
            loaded: BTreeMap::new(),
        })
    }

    /// Parse and validate a `WorldTileIndex` from JSON and initialize an empty registry.
    pub fn from_index_json(json_str: &str) -> Result<Self, String> {
        let index = WorldTileIndex::from_json_str(json_str)?;
        Ok(Self {
            index,
            loaded: BTreeMap::new(),
        })
    }

    pub fn index(&self) -> &WorldTileIndex {
        &self.index
    }

    pub fn descriptor(&self, tile_id: &str) -> Option<&TileDescriptor> {
        self.index.descriptor(tile_id)
    }

    /// Insert (or replace) a validated `LoadedTile`. Rejects tiles not declared in the index.
    pub fn insert_tile(&mut self, tile: LoadedTile) -> Result<Option<LoadedTile>, String> {
        let id = tile.tile_id().to_string();
        if self.index.descriptor(&id).is_none() {
            return Err(format!("Tile '{id}' is not declared in world-tile-index"));
        }
        Ok(self.loaded.insert(id, tile))
    }

    /// Evict a resident tile by `tile_id`, returning it if it was loaded.
    pub fn evict_tile(&mut self, tile_id: &str) -> Option<LoadedTile> {
        self.loaded.remove(tile_id)
    }

    pub fn is_loaded(&self, tile_id: &str) -> bool {
        self.loaded.contains_key(tile_id)
    }

    pub fn loaded_tile(&self, tile_id: &str) -> Option<&LoadedTile> {
        self.loaded.get(tile_id)
    }

    pub fn loaded_tile_ids(&self) -> Vec<&str> {
        self.loaded.keys().map(String::as_str).collect()
    }

    pub fn loaded_count(&self) -> usize {
        self.loaded.len()
    }

    /// Sum of byte footprints across all currently resident tiles.
    pub fn resident_bytes(&self) -> u64 {
        self.loaded.values().map(LoadedTile::byte_footprint).sum()
    }

    /// Return the `tile_id` from the index covering `(x, z)` (whether loaded or not).
    pub fn tile_id_at(&self, x: f64, z: f64) -> Option<&str> {
        self.index.tile_id_at(x, z)
    }

    /// Return the `tile_id` of a currently loaded tile covering `(x, z)`.
    pub fn loaded_tile_id_at(&self, x: f64, z: f64) -> Option<&str> {
        if !x.is_finite() || !z.is_finite() {
            return None;
        }
        let mut best_interior: Option<&str> = None;
        let mut best_boundary: Option<&str> = None;
        for (id, tile) in &self.loaded {
            if !tile.contains(x, z) {
                continue;
            }
            let ([min_x, min_z], [max_x, max_z]) = tile.bounds_enu();
            let strictly_inside = x > min_x && x < max_x && z > min_z && z < max_z;
            if strictly_inside {
                if best_interior.is_none() {
                    best_interior = Some(id.as_str());
                }
            } else if best_boundary.is_none() {
                best_boundary = Some(id.as_str());
            }
        }
        best_interior.or(best_boundary)
    }

    /// Sample terrain elevation at `(x, z)` from whichever resident tile contains `(x, z)`.
    /// Returns `None` if no resident tile covers `(x, z)`.
    pub fn height_at(&self, x: f64, z: f64) -> Option<f64> {
        let id = self.loaded_tile_id_at(x, z)?;
        self.loaded.get(id).map(|tile| tile.height(x, z))
    }

    /// Sample `(elevation_m, fluid_depth_m, flow_xy_mps, shear_kpa)` at `(x, z)` from whichever
    /// resident tile covers `(x, z)`.
    pub fn sample_ground_and_water(&self, x: f64, z: f64) -> Option<(f64, f64, [f32; 2], f32)> {
        let id = self.loaded_tile_id_at(x, z)?;
        self.loaded
            .get(id)
            .map(|tile| tile.sample_ground_and_water(x, z))
    }

    /// Classify driving surface at `(x, z)` across resident tiles.
    /// Evaluates containing tiles first and checks adjacent loaded tiles within
    /// `MAX_ROAD_HALF_WIDTH_M` so road verges remain continuous across tile seams.
    pub fn surface_at(&self, x: f64, z: f64) -> SurfaceType {
        if !x.is_finite() || !z.is_finite() {
            return SurfaceType::GrassClearing;
        }
        let mut best: Option<RoadSurfaceKind> = None;
        for tile in self.loaded.values() {
            if !tile
                .descriptor()
                .contains_point_with_margin(x, z, MAX_ROAD_HALF_WIDTH_M)
            {
                continue;
            }
            if let Some(kind) = tile.road_surface_kind_at(x, z) {
                if best.map_or(true, |cur| kind.junction_rank() > cur.junction_rank()) {
                    best = Some(kind);
                }
            }
        }
        if let Some(kind) = best {
            return kind.to_surface_type();
        }
        if let Some(id) = self.loaded_tile_id_at(x, z) {
            if let Some(tile) = self.loaded.get(id) {
                return tile.surface(x, z);
            }
        }
        SurfaceType::GrassClearing
    }

    /// Look up a named spawn point by `id`.
    pub fn spawn_by_id(&self, id: &str) -> Option<&TileSpawn> {
        self.index.spawn_by_id(id)
    }

    /// Return the index's declared `default_spawn`.
    pub fn default_spawn(&self) -> Option<&TileSpawn> {
        self.index.default_spawn_entry()
    }

    /// Compute the maximum absolute elevation discrepancy (`max |h_a - h_b|` in metres)
    /// along the shared boundary edge of two resident adjacent tiles.
    pub fn seam_delta_m(&self, tile_a: &str, tile_b: &str) -> Option<f64> {
        if tile_a == tile_b {
            return None;
        }
        let a = self.loaded.get(tile_a)?;
        let b = self.loaded.get(tile_b)?;
        let ([ax0, az0], [ax1, az1]) = a.bounds_enu();
        let ([bx0, bz0], [bx1, bz1]) = b.bounds_enu();
        let eps = 1e-6;

        let shared_x = if (ax1 - bx0).abs() <= eps {
            Some(ax1)
        } else if (bx1 - ax0).abs() <= eps {
            Some(ax0)
        } else {
            None
        };
        if let Some(sx) = shared_x {
            let z_lo = az0.max(bz0);
            let z_hi = az1.min(bz1);
            if z_hi > z_lo + eps {
                let samples = collect_edge_samples(
                    z_lo,
                    z_hi,
                    az0,
                    a.descriptor.spacing_m,
                    a.descriptor.grid_size[1],
                    bz0,
                    b.descriptor.spacing_m,
                    b.descriptor.grid_size[1],
                );
                let mut max_delta = 0.0_f64;
                for z in samples {
                    let delta = (a.height(sx, z) - b.height(sx, z)).abs();
                    if delta > max_delta {
                        max_delta = delta;
                    }
                }
                return Some(max_delta);
            }
        }

        let shared_z = if (az1 - bz0).abs() <= eps {
            Some(az1)
        } else if (bz1 - az0).abs() <= eps {
            Some(az0)
        } else {
            None
        };
        if let Some(sz) = shared_z {
            let x_lo = ax0.max(bx0);
            let x_hi = ax1.min(bx1);
            if x_hi > x_lo + eps {
                let samples = collect_edge_samples(
                    x_lo,
                    x_hi,
                    ax0,
                    a.descriptor.spacing_m,
                    a.descriptor.grid_size[0],
                    bx0,
                    b.descriptor.spacing_m,
                    b.descriptor.grid_size[0],
                );
                let mut max_delta = 0.0_f64;
                for x in samples {
                    let delta = (a.height(x, sz) - b.height(x, sz)).abs();
                    if delta > max_delta {
                        max_delta = delta;
                    }
                }
                return Some(max_delta);
            }
        }

        None
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_edge_samples(
    lo: f64,
    hi: f64,
    origin_a: f64,
    spacing_a: f64,
    count_a: usize,
    origin_b: f64,
    spacing_b: f64,
    count_b: usize,
) -> Vec<f64> {
    let eps = 1e-6;
    let mut coords = Vec::with_capacity((count_a + count_b) * 2);
    coords.push(lo);
    coords.push(hi);
    for (origin, spacing, count) in [
        (origin_a, spacing_a, count_a),
        (origin_b, spacing_b, count_b),
    ] {
        for i in 0..count {
            let p = origin + i as f64 * spacing;
            if p >= lo - eps && p <= hi + eps {
                coords.push(p.clamp(lo, hi));
            }
            if i + 1 < count {
                let mid = origin + (i as f64 + 0.5) * spacing;
                if mid >= lo - eps && mid <= hi + eps {
                    coords.push(mid.clamp(lo, hi));
                }
            }
        }
    }
    coords.sort_by(|x, y| x.total_cmp(y));
    coords.dedup_by(|a, b| (*a - *b).abs() <= 1e-9);
    coords
}

/// Route any global `(lat_deg, lon_deg)` or named zone to its real WGS84 `z0..z20` tile target
/// without silently misrouting distant coordinates to Cotter.
pub fn route_global_wgs84(
    zone_id: &str,
    label: &str,
    lat_deg: f64,
    lon_deg: f64,
    alt_m: f64,
) -> ZoneRouteTarget {
    route_plenum_zone_wgs84(zone_id, label, lat_deg, lon_deg, alt_m)
}

/// Classify a slippy zoom level into its `z0..z8` / `z9..z14` / `z15..z20` streaming tier.
pub const fn resolve_global_tile_tier(zoom: u8) -> GlobalTileTier {
    GlobalTileTier::for_zoom(zoom)
}

/// Evaluate a `qualia_geospatial::corridor::HermiteCorridorSegment` at `(x_m, z_m)` metres,
/// returning `(elev_m, modified)` against `base_elev_m`.
pub fn evaluate_hermite_corridor_sample(
    seg: &HermiteCorridorSegment,
    x_m: f64,
    z_m: f64,
    base_elev_m: f64,
) -> (f64, bool) {
    let mut rec = qualia_core_db::q42::m64_matter::M64StrataColumnRecord::default();
    rec.surface_elevation_mm = (base_elev_m * 1000.0).round() as i32;
    let modified = seg.conform_strata_column(x_m * 1000.0, z_m * 1000.0, &mut rec);
    (f64::from(rec.surface_elevation_mm) * 0.001, modified)
}

#[cfg(test)]
mod global_routing_tests {
    use super::*;
    use crate::runtime::world_grid::zone_routing::{
        build_local_enu_hermite_corridor, resolve_named_place_wgs84,
    };

    #[test]
    fn tile_region_global_route_never_misroutes_world_cities_to_cotter() {
        for city in ["Perth", "Daintree", "Canberra", "Melbourne", "London", "Tokyo"] {
            let (slug, lat, lon, alt) = resolve_named_place_wgs84(city).expect("city anchor");
            let r = route_global_wgs84(slug, city, lat, lon, alt);
            assert!(!r.uses_cotter_local_mosaic);
            assert!((r.target_wgs84[0] - lat).abs() < 1e-6);
            assert!((r.target_wgs84[1] - lon).abs() < 1e-6);
        }
        assert_eq!(resolve_global_tile_tier(4), GlobalTileTier::GlobalOrbitalZ0Z8);
        assert_eq!(resolve_global_tile_tier(14), GlobalTileTier::RegionalDemOsmZ9Z14);
        assert_eq!(resolve_global_tile_tier(18), GlobalTileTier::LocalEnuCorridorZ15Z20);
        let seg = build_local_enu_hermite_corridor(40.0, 500.0, 504.0, 8.0, 0.25);
        let (elev_on, hit_on) = evaluate_hermite_corridor_sample(&seg, 20.0, 0.0, 495.0);
        assert!(hit_on && (elev_on - 502.25).abs() < 0.05);
        let (elev_off, hit_off) = evaluate_hermite_corridor_sample(&seg, 20.0, 25.0, 495.0);
        assert!(!hit_off && (elev_off - 495.0).abs() < 1e-3);
    }
}
