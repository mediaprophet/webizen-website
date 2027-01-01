//! Core data model and schema types for `webizen.world-tile-index/v1`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::vehicle::SurfaceType;
use super::validation::validate_world_tile_index;
use serde::{Deserialize, Serialize};

/// Canonical schema identifier for chunked open-world tile indices.
pub const WORLD_TILE_INDEX_SCHEMA: &str = "webizen.world-tile-index/v1";

/// Maximum per-asset byte cap matching `world-tile-index.schema.json` (24 MiB).
pub const MAX_TILE_ASSET_BYTES: u64 = 25_165_824;

/// Minimum heightfield byte length (`3 * 3 * 4` bytes).
pub const MIN_HEIGHTFIELD_BYTES: u64 = 36;

/// Default streaming load radius in metres.
pub const DEFAULT_LOAD_RADIUS_M: f64 = 1600.0;

/// Default streaming eviction radius in metres.
pub const DEFAULT_EVICT_RADIUS_M: f64 = 2400.0;

/// Default maximum resident tile count.
pub const DEFAULT_MAX_RESIDENT_TILES: usize = 9;

/// Maximum road half-width in metres (used for cross-seam road lookup margin).
pub const MAX_ROAD_HALF_WIDTH_M: f64 = 18.0;

pub(super) const MIN_ELEVATION_M: f64 = -500.0;
pub(super) const MAX_ELEVATION_M: f64 = 9000.0;

fn default_load_radius_m() -> f64 {
    DEFAULT_LOAD_RADIUS_M
}

fn default_evict_radius_m() -> f64 {
    DEFAULT_EVICT_RADIUS_M
}

fn default_max_resident_tiles() -> usize {
    DEFAULT_MAX_RESIDENT_TILES
}

fn default_spawn_mode() -> String {
    "walk".to_string()
}

fn default_true() -> bool {
    true
}

fn default_scenery_tier() -> String {
    "B".to_string()
}

/// WGS84 geodetic anchor for the open-world ENU coordinate frame.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnchorWgs84 {
    pub lat: f64,
    pub lon: f64,
    pub alt_m: f64,
    #[serde(default)]
    pub label: Option<String>,
}

/// Provenance metadata recorded on a `WorldTileIndex`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TileIndexProvenance {
    pub sources: Vec<String>,
    pub licence: String,
    #[serde(default)]
    pub generated_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was_derived_from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_upgrade_sha256: Option<String>,
}

/// Named spawn point within the open-world ENU frame.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TileSpawn {
    pub id: String,
    pub label: String,
    pub position_enu_m: [f64; 2],
    pub heading_enu: [f64; 2],
    #[serde(default = "default_spawn_mode")]
    pub default_mode: String,
    #[serde(default)]
    pub default_rig_id: Option<String>,
    #[serde(default)]
    pub is_camp_bay: bool,
    #[serde(default)]
    pub max_rig_length_m: Option<f64>,
}

/// Surface classification declared per road polyline in `world-tile-index.schema.json`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoadSurfaceKind {
    Bitumen,
    Gravel,
    Grass,
    Silt,
    CreekBank,
}

impl RoadSurfaceKind {
    /// Convert schema road surface kind into the vehicle physics `SurfaceType`.
    pub const fn to_surface_type(self) -> SurfaceType {
        match self {
            RoadSurfaceKind::Bitumen => SurfaceType::BitumenRoad,
            RoadSurfaceKind::Gravel => SurfaceType::GravelTrack,
            RoadSurfaceKind::Grass => SurfaceType::GrassClearing,
            RoadSurfaceKind::Silt => SurfaceType::AlluvialSilt,
            RoadSurfaceKind::CreekBank => SurfaceType::CreekBank,
        }
    }

    /// Surface priority rank for overlapping junctions (higher wins).
    pub(super) const fn junction_rank(self) -> u8 {
        match self {
            RoadSurfaceKind::Bitumen => 5,
            RoadSurfaceKind::Gravel => 4,
            RoadSurfaceKind::Grass => 3,
            RoadSurfaceKind::Silt => 2,
            RoadSurfaceKind::CreekBank => 1,
        }
    }
}

impl From<RoadSurfaceKind> for SurfaceType {
    fn from(kind: RoadSurfaceKind) -> Self {
        kind.to_surface_type()
    }
}

/// Road or track polyline associated with a tile.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TileRoad {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    pub points_enu_m: Vec<[f64; 2]>,
    pub half_width_m: f64,
    pub surface: RoadSurfaceKind,
    #[serde(default)]
    pub speed_limit_kmh: Option<f64>,
    #[serde(default = "default_true")]
    pub caravan_suitable: bool,
}

/// Distance-gated scenery `.10d` asset reference belonging to a tile.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TileSceneryRef {
    pub id: String,
    pub url: String,
    pub sha256: String,
    pub bytes: u64,
    pub centre_enu_m: [f64; 2],
    pub radius_m: f64,
    #[serde(default = "default_scenery_tier")]
    pub tier: String,
}

/// Binary encoding declared for a tile heightfield payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HeightfieldEncoding {
    #[serde(rename = "f32le")]
    F32le,
    #[serde(rename = "m64")]
    M64,
}

impl HeightfieldEncoding {
    pub const fn as_str(self) -> &'static str {
        match self {
            HeightfieldEncoding::F32le => "f32le",
            HeightfieldEncoding::M64 => "m64",
        }
    }
}

/// Heightfield payload reference on a tile descriptor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TileHeightfield {
    pub url: String,
    pub sha256: String,
    pub bytes: u64,
    pub encoding: HeightfieldEncoding,
    #[serde(default)]
    pub min_elev_m: Option<f64>,
    #[serde(default)]
    pub max_elev_m: Option<f64>,
}

/// Optional `.10d` mesh reference for a tile's terrain or road geometry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TileMeshRef {
    pub url: String,
    pub sha256: String,
    pub bytes: u64,
}

/// Cardinal neighbor links declared on a tile descriptor.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TileNeighbors {
    #[serde(default)]
    pub n: Option<String>,
    #[serde(default)]
    pub s: Option<String>,
    #[serde(default)]
    pub e: Option<String>,
    #[serde(default)]
    pub w: Option<String>,
}

/// Descriptor for a single spatial terrain/road/scenery chunk in a `WorldTileIndex`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TileDescriptor {
    pub tile_id: String,
    pub grid: [i32; 2],
    #[serde(default)]
    pub label: Option<String>,
    pub origin_enu_m: [f64; 2],
    pub spacing_m: f64,
    pub grid_size: [usize; 2],
    #[serde(default)]
    pub bounds_wgs84: Option<[f64; 4]>,
    pub heightfield: TileHeightfield,
    #[serde(default)]
    pub terrain_mesh_10d: Option<TileMeshRef>,
    #[serde(default)]
    pub road_mesh_10d: Option<TileMeshRef>,
    pub roads: Vec<TileRoad>,
    #[serde(default)]
    pub scenery: Vec<TileSceneryRef>,
    #[serde(default)]
    pub neighbors: Option<TileNeighbors>,
}

impl TileDescriptor {
    /// Horizontal `[width_x_m, depth_z_m]` covered by the heightfield grid.
    pub fn extent_m(&self) -> [f64; 2] {
        [
            self.grid_size[0].saturating_sub(1) as f64 * self.spacing_m,
            self.grid_size[1].saturating_sub(1) as f64 * self.spacing_m,
        ]
    }

    /// Maximum `[max_x, max_z]` ENU coordinates of this tile.
    pub fn max_enu_m(&self) -> [f64; 2] {
        let [w, d] = self.extent_m();
        [self.origin_enu_m[0] + w, self.origin_enu_m[1] + d]
    }

    /// Geometric centre `[cx, cz]` of this tile in ENU metres.
    pub fn centre_enu_m(&self) -> [f64; 2] {
        let [w, d] = self.extent_m();
        [self.origin_enu_m[0] + w * 0.5, self.origin_enu_m[1] + d * 0.5]
    }

    /// Closed-bounds containment test (`min <= p <= max`) so adjacent tiles meet seamlessly.
    pub fn contains_point(&self, x: f64, z: f64) -> bool {
        if !x.is_finite() || !z.is_finite() {
            return false;
        }
        let [min_x, min_z] = self.origin_enu_m;
        let [max_x, max_z] = self.max_enu_m();
        x >= min_x && x <= max_x && z >= min_z && z <= max_z
    }

    /// Expanded-bounds containment test with `margin_m` padding (used for near-seam road lookups).
    pub fn contains_point_with_margin(&self, x: f64, z: f64, margin_m: f64) -> bool {
        if !x.is_finite() || !z.is_finite() || !margin_m.is_finite() {
            return false;
        }
        let [min_x, min_z] = self.origin_enu_m;
        let [max_x, max_z] = self.max_enu_m();
        x >= min_x - margin_m
            && x <= max_x + margin_m
            && z >= min_z - margin_m
            && z <= max_z + margin_m
    }

    /// Euclidean distance in metres from `(x, z)` to this tile's centre.
    pub fn centre_distance_to_point_m(&self, x: f64, z: f64) -> f64 {
        let [cx, cz] = self.centre_enu_m();
        (x - cx).hypot(z - cz)
    }

    /// Shortest Euclidean distance in metres from `(x, z)` to this tile's AABB (`0.0` if inside).
    pub fn aabb_distance_to_point_m(&self, x: f64, z: f64) -> f64 {
        let [min_x, min_z] = self.origin_enu_m;
        let [max_x, max_z] = self.max_enu_m();
        let dx = if x < min_x {
            min_x - x
        } else if x > max_x {
            x - max_x
        } else {
            0.0
        };
        let dz = if z < min_z {
            min_z - z
        } else if z > max_z {
            z - max_z
        } else {
            0.0
        };
        dx.hypot(dz)
    }

    /// Total declared byte footprint across heightfield, optional meshes, and scenery refs.
    pub fn estimated_bytes(&self) -> u64 {
        let mut total = self.heightfield.bytes;
        if let Some(m) = &self.terrain_mesh_10d {
            total = total.saturating_add(m.bytes);
        }
        if let Some(m) = &self.road_mesh_10d {
            total = total.saturating_add(m.bytes);
        }
        for s in &self.scenery {
            total = total.saturating_add(s.bytes);
        }
        total
    }
}

/// Top-level chunked open-world tile index conforming to `world-tile-index.schema.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldTileIndex {
    #[serde(rename = "@context", default, skip_serializing_if = "Option::is_none")]
    pub context: Option<serde_json::Value>,
    #[serde(rename = "@id", default, skip_serializing_if = "Option::is_none")]
    pub iri: Option<String>,
    #[serde(rename = "@type", default, skip_serializing_if = "Option::is_none")]
    pub rdf_type: Option<serde_json::Value>,
    pub schema: String,
    pub version: String,
    #[serde(default)]
    pub title: Option<String>,
    pub anchor_wgs84: AnchorWgs84,
    pub tile_size_m: f64,
    #[serde(default = "default_load_radius_m")]
    pub load_radius_m: f64,
    #[serde(default = "default_evict_radius_m")]
    pub evict_radius_m: f64,
    #[serde(default = "default_max_resident_tiles")]
    pub max_resident_tiles: usize,
    pub default_spawn: String,
    pub spawns: Vec<TileSpawn>,
    pub tiles: Vec<TileDescriptor>,
    #[serde(default)]
    pub provenance: Option<TileIndexProvenance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub odrl_policy: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maturity_tier: Option<String>,
}

impl WorldTileIndex {
    /// Parse and validate a `WorldTileIndex` from JSON text.
    pub fn from_json_str(json_str: &str) -> Result<Self, String> {
        let index: Self = serde_json::from_str(json_str)
            .map_err(|e| format!("Invalid world-tile-index JSON: {e}"))?;
        validate_world_tile_index(&index)?;
        Ok(index)
    }

    /// Look up a tile descriptor by `tile_id`.
    pub fn descriptor(&self, tile_id: &str) -> Option<&TileDescriptor> {
        self.tiles.iter().find(|t| t.tile_id == tile_id)
    }

    /// Look up a spawn descriptor by `id`.
    pub fn spawn_by_id(&self, id: &str) -> Option<&TileSpawn> {
        self.spawns.iter().find(|s| s.id == id)
    }

    /// Look up the declared `default_spawn`.
    pub fn default_spawn_entry(&self) -> Option<&TileSpawn> {
        self.spawn_by_id(&self.default_spawn)
    }

    /// Find the deterministic `tile_id` covering `(x, z)` in this index.
    /// Prefers tiles where `(x, z)` lies strictly in the interior before falling back
    /// to closed-boundary matches sorted by `tile_id`.
    pub fn tile_id_at(&self, x: f64, z: f64) -> Option<&str> {
        if !x.is_finite() || !z.is_finite() {
            return None;
        }
        let mut best_interior: Option<&str> = None;
        let mut best_boundary: Option<&str> = None;
        for tile in &self.tiles {
            if !tile.contains_point(x, z) {
                continue;
            }
            let [min_x, min_z] = tile.origin_enu_m;
            let [max_x, max_z] = tile.max_enu_m();
            let strictly_inside = x > min_x && x < max_x && z > min_z && z < max_z;
            if strictly_inside {
                if best_interior.map_or(true, |cur| tile.tile_id.as_str() < cur) {
                    best_interior = Some(tile.tile_id.as_str());
                }
            } else if best_boundary.map_or(true, |cur| tile.tile_id.as_str() < cur) {
                best_boundary = Some(tile.tile_id.as_str());
            }
        }
        best_interior.or(best_boundary)
    }
}
