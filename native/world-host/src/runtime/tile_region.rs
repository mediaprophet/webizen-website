//! Multi-tile open-world spatial registry (`webizen.world-tile-index/v1`).
//!
//! Generalizes the single-grid `drive_region.rs` heightfield into a deterministic,
//! chunked multi-tile terrain, road-surface, and scenery registry with SHA-256
//! integrity verification and exact C0 seam continuity across adjacent tiles.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(dead_code)]

pub use super::plenum_world::{
    decode_m64_height_and_hydrology, decode_m64_height_and_hydrology_with_dims,
    DecodedM64StrataGrid, M64CellHydrology, DEFAULT_NATURAL_REGOLITH_SHEAR_KPA,
};
use super::vehicle::SurfaceType;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsValue;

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

const MIN_ELEVATION_M: f64 = -500.0;
const MAX_ELEVATION_M: f64 = 9000.0;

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
    const fn junction_rank(self) -> u8 {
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
}

impl WorldTileIndex {
    /// Parse and validate a `WorldTileIndex` from JSON text.
    pub fn from_json_str(json_str: &str) -> Result<Self, String> {
        let index: Self =
            serde_json::from_str(json_str).map_err(|e| format!("Invalid world-tile-index JSON: {e}"))?;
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

/// Validate a same-origin safe artifact URL matching `^/(?:data|intenteco|poiesis|packages|manifolds|realms)/[a-zA-Z0-9._/-]+$`.
pub fn is_safe_tile_url(url: &str) -> bool {
    if url.contains("..") || url.contains("//") || url.contains('\\') {
        return false;
    }
    let rest = if let Some(r) = url.strip_prefix("/data/") {
        r
    } else if let Some(r) = url.strip_prefix("/intenteco/") {
        r
    } else if let Some(r) = url.strip_prefix("/poiesis/") {
        r
    } else if let Some(r) = url.strip_prefix("/packages/") {
        r
    } else if let Some(r) = url.strip_prefix("/manifolds/") {
        r
    } else if let Some(r) = url.strip_prefix("/realms/") {
        r
    } else {
        return false;
    };
    if rest.is_empty() {
        return false;
    }
    rest.bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'/' | b'-'))
}

/// Validate a lowercase 64-character SHA-256 hex digest (`^[a-f0-9]{64}$`).
pub fn is_valid_sha256_lower(hex: &str) -> bool {
    hex.len() == 64
        && hex
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Validate a tile identifier matching `^tile_[a-z0-9_-]{2,48}$`.
pub fn is_valid_tile_id(id: &str) -> bool {
    let Some(suffix) = id.strip_prefix("tile_") else {
        return false;
    };
    (2..=48).contains(&suffix.len())
        && suffix
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// Validate a spawn identifier matching `^[a-z0-9][a-z0-9-]{1,63}$`.
pub fn is_valid_spawn_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    if !(2..=64).contains(&bytes.len()) {
        return false;
    }
    if !(bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit()) {
        return false;
    }
    bytes[1..]
        .iter()
        .all(|&b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn vec2_finite(v: &[f64; 2]) -> bool {
    v[0].is_finite() && v[1].is_finite()
}

/// Validate a single `TileDescriptor` against `world-tile-index.schema.json` invariants.
pub fn validate_tile_descriptor(tile: &TileDescriptor) -> Result<(), String> {
    if !is_valid_tile_id(&tile.tile_id) {
        return Err(format!("Invalid tile_id '{}'", tile.tile_id));
    }
    if !vec2_finite(&tile.origin_enu_m) {
        return Err(format!("Tile '{}' has non-finite origin_enu_m", tile.tile_id));
    }
    if !tile.spacing_m.is_finite() || !(1.0..=100.0).contains(&tile.spacing_m) {
        return Err(format!(
            "Tile '{}' spacing_m {} out of range [1, 100]",
            tile.tile_id, tile.spacing_m
        ));
    }
    if tile.grid_size.iter().any(|n| !(3..=513).contains(n)) {
        return Err(format!(
            "Tile '{}' grid_size {:?} out of per-tile range [3, 513]",
            tile.tile_id, tile.grid_size
        ));
    }
    if let Some(bounds) = &tile.bounds_wgs84 {
        if !bounds.iter().all(|v| v.is_finite()) {
            return Err(format!("Tile '{}' has non-finite bounds_wgs84", tile.tile_id));
        }
    }

    let hf = &tile.heightfield;
    if !is_safe_tile_url(&hf.url) {
        return Err(format!("Tile '{}' heightfield url '{}' rejected", tile.tile_id, hf.url));
    }
    if !is_valid_sha256_lower(&hf.sha256) {
        return Err(format!("Tile '{}' heightfield sha256 invalid", tile.tile_id));
    }
    if !(MIN_HEIGHTFIELD_BYTES..=MAX_TILE_ASSET_BYTES).contains(&hf.bytes) {
        return Err(format!(
            "Tile '{}' heightfield bytes {} exceeds [36, 24 MiB]",
            tile.tile_id, hf.bytes
        ));
    }
    if hf.encoding == HeightfieldEncoding::F32le {
        let expected_bytes = (tile.grid_size[0] as u64)
            .saturating_mul(tile.grid_size[1] as u64)
            .saturating_mul(4);
        if hf.bytes != expected_bytes {
            return Err(format!(
                "Tile '{}' f32le heightfield bytes {} != expected {}",
                tile.tile_id, hf.bytes, expected_bytes
            ));
        }
    }
    if let Some(min_e) = hf.min_elev_m {
        if !min_e.is_finite() {
            return Err(format!("Tile '{}' non-finite min_elev_m", tile.tile_id));
        }
    }
    if let Some(max_e) = hf.max_elev_m {
        if !max_e.is_finite() {
            return Err(format!("Tile '{}' non-finite max_elev_m", tile.tile_id));
        }
    }
    if let (Some(min_e), Some(max_e)) = (hf.min_elev_m, hf.max_elev_m) {
        if min_e > max_e {
            return Err(format!(
                "Tile '{}' min_elev_m ({min_e}) > max_elev_m ({max_e})",
                tile.tile_id
            ));
        }
    }

    for (kind, mesh_opt) in [
        ("terrain_mesh_10d", &tile.terrain_mesh_10d),
        ("road_mesh_10d", &tile.road_mesh_10d),
    ] {
        if let Some(mesh) = mesh_opt {
            if !is_safe_tile_url(&mesh.url) {
                return Err(format!("Tile '{}' {kind} url '{}' rejected", tile.tile_id, mesh.url));
            }
            if !is_valid_sha256_lower(&mesh.sha256) {
                return Err(format!("Tile '{}' {kind} sha256 invalid", tile.tile_id));
            }
            if !(1..=MAX_TILE_ASSET_BYTES).contains(&mesh.bytes) {
                return Err(format!(
                    "Tile '{}' {kind} bytes {} exceeds 24 MiB cap",
                    tile.tile_id, mesh.bytes
                ));
            }
        }
    }

    // No legacy 24-road cap: every tile may carry arbitrary road polylines.
    for road in &tile.roads {
        if road.id.trim().is_empty() {
            return Err(format!("Tile '{}' has road with empty id", tile.tile_id));
        }
        if !(2..=4096).contains(&road.points_enu_m.len()) {
            return Err(format!(
                "Tile '{}' road '{}' point count {} out of [2, 4096]",
                tile.tile_id,
                road.id,
                road.points_enu_m.len()
            ));
        }
        if !road.points_enu_m.iter().all(vec2_finite) {
            return Err(format!(
                "Tile '{}' road '{}' contains non-finite coordinates",
                tile.tile_id, road.id
            ));
        }
        if !road.half_width_m.is_finite() || !(1.0..=MAX_ROAD_HALF_WIDTH_M).contains(&road.half_width_m) {
            return Err(format!(
                "Tile '{}' road '{}' half_width_m {} out of [1, 18]",
                tile.tile_id, road.id, road.half_width_m
            ));
        }
        if let Some(limit) = road.speed_limit_kmh {
            if !limit.is_finite() || !(5.0..=110.0).contains(&limit) {
                return Err(format!(
                    "Tile '{}' road '{}' speed_limit_kmh {} out of [5, 110]",
                    tile.tile_id, road.id, limit
                ));
            }
        }
    }

    for scenery in &tile.scenery {
        if scenery.id.trim().is_empty() {
            return Err(format!("Tile '{}' has scenery with empty id", tile.tile_id));
        }
        if !is_safe_tile_url(&scenery.url) {
            return Err(format!(
                "Tile '{}' scenery '{}' url '{}' rejected",
                tile.tile_id, scenery.id, scenery.url
            ));
        }
        if !is_valid_sha256_lower(&scenery.sha256) {
            return Err(format!(
                "Tile '{}' scenery '{}' sha256 invalid",
                tile.tile_id, scenery.id
            ));
        }
        if !(1..=MAX_TILE_ASSET_BYTES).contains(&scenery.bytes) {
            return Err(format!(
                "Tile '{}' scenery '{}' bytes {} exceeds 24 MiB cap",
                tile.tile_id, scenery.id, scenery.bytes
            ));
        }
        if !vec2_finite(&scenery.centre_enu_m) {
            return Err(format!(
                "Tile '{}' scenery '{}' has non-finite centre_enu_m",
                tile.tile_id, scenery.id
            ));
        }
        if !scenery.radius_m.is_finite() || !(10.0..=3000.0).contains(&scenery.radius_m) {
            return Err(format!(
                "Tile '{}' scenery '{}' radius_m {} out of [10, 3000]",
                tile.tile_id, scenery.id, scenery.radius_m
            ));
        }
        if !matches!(scenery.tier.as_str(), "A" | "B" | "C") {
            return Err(format!(
                "Tile '{}' scenery '{}' invalid tier '{}'",
                tile.tile_id, scenery.id, scenery.tier
            ));
        }
    }

    if let Some(neighbors) = &tile.neighbors {
        for nid in [&neighbors.n, &neighbors.s, &neighbors.e, &neighbors.w]
            .into_iter()
            .flatten()
        {
            if !is_valid_tile_id(nid) {
                return Err(format!(
                    "Tile '{}' declares invalid neighbor tile_id '{nid}'",
                    tile.tile_id
                ));
            }
        }
    }

    Ok(())
}

/// Strictly validate a `WorldTileIndex` against `world-tile-index.schema.json`.
pub fn validate_world_tile_index(index: &WorldTileIndex) -> Result<(), String> {
    if index.schema != WORLD_TILE_INDEX_SCHEMA {
        return Err(format!(
            "Unsupported world-tile-index schema '{}' (expected '{}')",
            index.schema, WORLD_TILE_INDEX_SCHEMA
        ));
    }
    if index.version.trim().is_empty() {
        return Err("world-tile-index version must be non-empty".into());
    }
    if let Some(title) = &index.title {
        if title.trim().is_empty() {
            return Err("world-tile-index title must be non-empty when present".into());
        }
    }

    let a = &index.anchor_wgs84;
    if !a.lat.is_finite() || !(-90.0..=90.0).contains(&a.lat) {
        return Err(format!("anchor_wgs84.lat {} out of [-90, 90]", a.lat));
    }
    if !a.lon.is_finite() || !(-180.0..=180.0).contains(&a.lon) {
        return Err(format!("anchor_wgs84.lon {} out of [-180, 180]", a.lon));
    }
    if !a.alt_m.is_finite() || !(MIN_ELEVATION_M..=MAX_ELEVATION_M).contains(&a.alt_m) {
        return Err(format!("anchor_wgs84.alt_m {} out of [-500, 9000]", a.alt_m));
    }

    if !index.tile_size_m.is_finite() || !(100.0..=4000.0).contains(&index.tile_size_m) {
        return Err(format!("tile_size_m {} out of [100, 4000]", index.tile_size_m));
    }
    if !index.load_radius_m.is_finite() || !(250.0..=10_000.0).contains(&index.load_radius_m) {
        return Err(format!("load_radius_m {} out of [250, 10000]", index.load_radius_m));
    }
    if !index.evict_radius_m.is_finite() || !(500.0..=15_000.0).contains(&index.evict_radius_m) {
        return Err(format!(
            "evict_radius_m {} out of [500, 15000]",
            index.evict_radius_m
        ));
    }
    if index.evict_radius_m <= index.load_radius_m {
        return Err(format!(
            "evict_radius_m ({}) must be strictly greater than load_radius_m ({})",
            index.evict_radius_m, index.load_radius_m
        ));
    }
    if !(1..=64).contains(&index.max_resident_tiles) {
        return Err(format!(
            "max_resident_tiles {} out of [1, 64]",
            index.max_resident_tiles
        ));
    }
    if index.default_spawn.trim().is_empty() {
        return Err("default_spawn must be non-empty".into());
    }
    if index.spawns.is_empty() {
        return Err("world-tile-index must declare at least one spawn".into());
    }

    let mut spawn_ids = BTreeSet::new();
    for spawn in &index.spawns {
        if !is_valid_spawn_id(&spawn.id) {
            return Err(format!("Invalid spawn id '{}'", spawn.id));
        }
        if !spawn_ids.insert(spawn.id.as_str()) {
            return Err(format!("Duplicate spawn id '{}'", spawn.id));
        }
        if spawn.label.trim().is_empty() {
            return Err(format!("Spawn '{}' label must be non-empty", spawn.id));
        }
        if !vec2_finite(&spawn.position_enu_m) {
            return Err(format!("Spawn '{}' has non-finite position_enu_m", spawn.id));
        }
        if !vec2_finite(&spawn.heading_enu)
            || spawn.heading_enu[0].hypot(spawn.heading_enu[1]) < 0.01
        {
            return Err(format!("Spawn '{}' has invalid heading_enu", spawn.id));
        }
        if !matches!(spawn.default_mode.as_str(), "walk" | "drive") {
            return Err(format!(
                "Spawn '{}' invalid default_mode '{}'",
                spawn.id, spawn.default_mode
            ));
        }
        if let Some(len) = spawn.max_rig_length_m {
            if !len.is_finite() || !(3.0..=25.0).contains(&len) {
                return Err(format!(
                    "Spawn '{}' max_rig_length_m {} out of [3, 25]",
                    spawn.id, len
                ));
            }
        }
    }
    if !spawn_ids.contains(index.default_spawn.as_str()) {
        return Err(format!(
            "default_spawn '{}' not found in spawns list",
            index.default_spawn
        ));
    }

    if index.tiles.is_empty() {
        return Err("world-tile-index must declare at least one tile".into());
    }
    let mut tile_ids = BTreeSet::new();
    let mut grid_coords = BTreeSet::new();
    for tile in &index.tiles {
        validate_tile_descriptor(tile)?;
        if !tile_ids.insert(tile.tile_id.as_str()) {
            return Err(format!("Duplicate tile_id '{}'", tile.tile_id));
        }
        if !grid_coords.insert(tile.grid) {
            return Err(format!("Duplicate tile grid coordinate {:?}", tile.grid));
        }
    }

    if let Some(prov) = &index.provenance {
        if prov.sources.is_empty() || prov.sources.iter().any(|s| s.trim().is_empty()) {
            return Err("provenance.sources must contain at least one non-empty source".into());
        }
        if prov.licence.trim().is_empty() {
            return Err("provenance.licence must be non-empty".into());
        }
    }

    Ok(())
}

/// A resident terrain tile with decoded heightfield samples, optional `.m64` hydrology/soil
/// strata columns, and road surface polylines.
#[derive(Clone, Debug)]
pub struct LoadedTile {
    descriptor: TileDescriptor,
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
        if heights
            .iter()
            .any(|y| !y.is_finite() || (*y as f64) < MIN_ELEVATION_M || (*y as f64) > MAX_ELEVATION_M)
        {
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
        // The diagonal matches drive_region.rs and the producer's visible triangle grid.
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
    ///
    /// Samples at every grid vertex of both tiles along the overlap interval plus
    /// midpoints between consecutive grid rows/columns to catch diagonal interpolation steps.
    /// Returns `None` if either tile is not loaded, if `tile_a == tile_b`, or if the two
    /// tiles do not share a collinear edge.
    pub fn seam_delta_m(&self, tile_a: &str, tile_b: &str) -> Option<f64> {
        if tile_a == tile_b {
            return None;
        }
        let a = self.loaded.get(tile_a)?;
        let b = self.loaded.get(tile_b)?;
        let ([ax0, az0], [ax1, az1]) = a.bounds_enu();
        let ([bx0, bz0], [bx1, bz1]) = b.bounds_enu();
        let eps = 1e-6;

        // Vertical shared edge (east-west adjacency): constant X, overlapping Z range.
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

        // Horizontal shared edge (north-south adjacency): constant Z, overlapping X range.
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

// ---------------------------------------------------------------------------
// WASM Async Fetch / Hash / Admission Helpers (matching drive_region.rs)
// ---------------------------------------------------------------------------

/// Fetch and validate a `WorldTileIndex` JSON manifest from a same-origin URL.
#[cfg(target_arch = "wasm32")]
pub async fn load_world_tile_index(url: &str) -> Result<WorldTileIndex, JsValue> {
    let val = super::json_file(url, 2 * 1024 * 1024).await?;
    let index: WorldTileIndex = serde_json::from_value(val).map_err(super::err)?;
    validate_world_tile_index(&index).map_err(super::err)?;
    Ok(index)
}

/// Fetch, SHA-256 verify, and decode a single tile heightfield (`f32le` or `m64`) into a `LoadedTile`.
#[cfg(target_arch = "wasm32")]
pub async fn fetch_and_load_tile(desc: &TileDescriptor) -> Result<LoadedTile, JsValue> {
    validate_tile_descriptor(desc).map_err(super::err)?;
    let hf = &desc.heightfield;
    let limit = usize::try_from(hf.bytes).map_err(super::err)?;
    let raw = super::bytes(&hf.url, limit).await?;
    if raw.len() as u64 != hf.bytes {
        return Err(super::err(format!(
            "Tile '{}' heightfield length mismatch ({} != {})",
            desc.tile_id,
            raw.len(),
            hf.bytes
        )));
    }
    let actual_sha = super::hash(&raw);
    if !actual_sha.eq_ignore_ascii_case(&hf.sha256) {
        return Err(super::err(format!(
            "Tile '{}' heightfield SHA-256 digest mismatch",
            desc.tile_id
        )));
    }
    match hf.encoding {
        HeightfieldEncoding::F32le => LoadedTile::from_f32le(desc.clone(), &raw).map_err(super::err),
        HeightfieldEncoding::M64 => LoadedTile::from_m64(desc.clone(), &raw).map_err(super::err),
    }
}

/// Fetch a declared tile by `tile_id`, verify SHA-256, and insert it into `registry`.
#[cfg(target_arch = "wasm32")]
pub async fn load_tile_into_registry(
    registry: &mut TileRegionRegistry,
    tile_id: &str,
) -> Result<(), JsValue> {
    let desc = registry
        .descriptor(tile_id)
        .cloned()
        .ok_or_else(|| super::err(format!("Unknown tile_id '{tile_id}'")))?;
    let loaded = fetch_and_load_tile(&desc).await?;
    registry.insert_tile(loaded).map_err(super::err)?;
    Ok(())
}

/// Fetch and verify a tile's optional `.10d` mesh or scenery asset via SHA-256 + admission check.
#[cfg(target_arch = "wasm32")]
pub async fn fetch_verified_tile_10d(
    asset_id: &str,
    url: &str,
    expected_sha256: &str,
    declared_bytes: u64,
) -> Result<Vec<u8>, JsValue> {
    if !is_safe_tile_url(url) {
        return Err(super::err(format!("Tile asset '{asset_id}' url '{url}' rejected")));
    }
    if !is_valid_sha256_lower(expected_sha256) {
        return Err(super::err(format!("Tile asset '{asset_id}' invalid sha256")));
    }
    if !(1..=MAX_TILE_ASSET_BYTES).contains(&declared_bytes) {
        return Err(super::err(format!(
            "Tile asset '{asset_id}' bytes {declared_bytes} exceeds 24 MiB cap"
        )));
    }
    let limit = usize::try_from(declared_bytes).map_err(super::err)?;
    let raw = super::bytes(url, limit).await?;
    if raw.len() as u64 != declared_bytes {
        return Err(super::err(format!(
            "Tile asset '{asset_id}' length mismatch ({} != {declared_bytes})",
            raw.len()
        )));
    }
    if !super::hash(&raw).eq_ignore_ascii_case(expected_sha256) {
        return Err(super::err(format!(
            "Tile asset '{asset_id}' SHA-256 digest mismatch"
        )));
    }
    super::admission::check(asset_id, &raw)?;
    Ok(raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_SHA: &str =
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn sample_tile_desc(
        tile_id: &str,
        grid: [i32; 2],
        origin_enu_m: [f64; 2],
        spacing_m: f64,
        grid_size: [usize; 2],
        roads: Vec<TileRoad>,
    ) -> TileDescriptor {
        let bytes = (grid_size[0] * grid_size[1] * 4) as u64;
        TileDescriptor {
            tile_id: tile_id.to_string(),
            grid,
            label: Some(format!("Tile {tile_id}")),
            origin_enu_m,
            spacing_m,
            grid_size,
            bounds_wgs84: None,
            heightfield: TileHeightfield {
                url: format!("/data/open-world/{tile_id}.f32"),
                sha256: SAMPLE_SHA.to_string(),
                bytes,
                encoding: HeightfieldEncoding::F32le,
                min_elev_m: Some(500.0),
                max_elev_m: Some(700.0),
            },
            terrain_mesh_10d: None,
            road_mesh_10d: None,
            roads,
            scenery: Vec::new(),
            neighbors: None,
        }
    }

    fn sample_index(tiles: Vec<TileDescriptor>) -> WorldTileIndex {
        WorldTileIndex {
            schema: WORLD_TILE_INDEX_SCHEMA.to_string(),
            version: "1.0.0".to_string(),
            title: Some("Canberra Open World Test".to_string()),
            anchor_wgs84: AnchorWgs84 {
                lat: -35.29,
                lon: 149.07,
                alt_m: 541.0,
                label: Some("Canberra".to_string()),
            },
            tile_size_m: 1000.0,
            load_radius_m: 1600.0,
            evict_radius_m: 2400.0,
            max_resident_tiles: 9,
            default_spawn: "camp-clearing".to_string(),
            spawns: vec![
                TileSpawn {
                    id: "camp-clearing".to_string(),
                    label: "Campsite Clearing".to_string(),
                    position_enu_m: [250.0, 250.0],
                    heading_enu: [1.0, 0.0],
                    default_mode: "drive".to_string(),
                    default_rig_id: Some("passat-jayco".to_string()),
                    is_camp_bay: true,
                    max_rig_length_m: Some(12.5),
                },
                TileSpawn {
                    id: "lookout-ridge".to_string(),
                    label: "Ridge Lookout".to_string(),
                    position_enu_m: [1500.0, 1500.0],
                    heading_enu: [0.0, 1.0],
                    default_mode: "walk".to_string(),
                    default_rig_id: None,
                    is_camp_bay: false,
                    max_rig_length_m: None,
                },
            ],
            tiles,
            provenance: Some(TileIndexProvenance {
                sources: vec!["ELVIS 1m DEM".to_string(), "OSM Road Network".to_string()],
                licence: "CC BY 4.0".to_string(),
                generated_at: Some("2026-12-01T00:00:00Z".to_string()),
            }),
        }
    }

    fn analytic_height(x: f64, z: f64) -> f32 {
        (560.0 + 18.0 * (x * 0.004).sin() + 12.0 * (z * 0.003).cos() + 0.015 * x - 0.01 * z) as f32
    }

    fn build_analytic_tile(desc: TileDescriptor) -> LoadedTile {
        let [nx, nz] = desc.grid_size;
        let [ox, oz] = desc.origin_enu_m;
        let sp = desc.spacing_m;
        let mut heights = Vec::with_capacity(nx * nz);
        for iz in 0..nz {
            for ix in 0..nx {
                let x = ox + ix as f64 * sp;
                let z = oz + iz as f64 * sp;
                heights.push(analytic_height(x, z));
            }
        }
        LoadedTile::from_heights(desc, heights).expect("valid analytic tile")
    }

    #[test]
    fn validates_valid_multi_tile_index_and_json_roundtrip() {
        let mut roads = Vec::new();
        // Verify > 24 roads across a tile is explicitly accepted (no legacy 24-road ceiling).
        for i in 0..32 {
            roads.push(TileRoad {
                id: format!("road-{i}"),
                name: Some(format!("Track {i}")),
                points_enu_m: vec![[i as f64 * 20.0, 10.0], [i as f64 * 20.0, 990.0]],
                half_width_m: 3.5,
                surface: RoadSurfaceKind::Gravel,
                speed_limit_kmh: Some(60.0),
                caravan_suitable: true,
            });
        }
        let tiles = vec![
            sample_tile_desc("tile_0_0", [0, 0], [0.0, 0.0], 4.0, [251, 251], roads),
            sample_tile_desc("tile_1_0", [1, 0], [1000.0, 0.0], 2.0, [501, 501], vec![]),
            sample_tile_desc("tile_0_1", [0, 1], [0.0, 1000.0], 4.0, [251, 251], vec![]),
        ];
        let index = sample_index(tiles);
        let serialized = serde_json::to_string(&index).expect("serialize");
        let reg = TileRegionRegistry::from_index_json(&serialized).expect("parse & validate");
        assert_eq!(reg.index().tiles.len(), 3);
        assert_eq!(reg.index().tiles[0].roads.len(), 32);
        // Aggregate grid sample count across tiles easily exceeds legacy 512x512 single-grid cap.
        let total_samples: usize = reg
            .index()
            .tiles
            .iter()
            .map(|t| t.grid_size[0] * t.grid_size[1])
            .sum();
        assert!(total_samples > 512 * 512);
    }

    #[test]
    fn rejects_invalid_schema_spacing_coords_and_byte_caps() {
        let base_tile = sample_tile_desc("tile_0_0", [0, 0], [0.0, 0.0], 10.0, [101, 101], vec![]);

        // Wrong schema string
        let mut bad_schema = sample_index(vec![base_tile.clone()]);
        bad_schema.schema = "webizen.drive-region/v1".into();
        assert!(TileRegionRegistry::from_index(bad_schema).is_err());

        // Non-finite origin
        let mut bad_coord = sample_index(vec![base_tile.clone()]);
        bad_coord.tiles[0].origin_enu_m = [f64::NAN, 0.0];
        assert!(TileRegionRegistry::from_index(bad_coord).is_err());

        // Spacing out of [1, 100]
        let mut bad_spacing = sample_index(vec![base_tile.clone()]);
        bad_spacing.tiles[0].spacing_m = 0.5;
        assert!(TileRegionRegistry::from_index(bad_spacing).is_err());
        let mut bad_spacing_hi = sample_index(vec![base_tile.clone()]);
        bad_spacing_hi.tiles[0].spacing_m = 101.0;
        assert!(TileRegionRegistry::from_index(bad_spacing_hi).is_err());

        // Exceeds 24 MiB tile asset byte cap
        let mut bad_bytes = sample_index(vec![base_tile.clone()]);
        bad_bytes.tiles[0].terrain_mesh_10d = Some(TileMeshRef {
            url: "/intenteco/cotter-bend-terrain/dist/world-tiles/tile_0_0.10d".into(),
            sha256: SAMPLE_SHA.into(),
            bytes: MAX_TILE_ASSET_BYTES + 1,
        });
        assert!(TileRegionRegistry::from_index(bad_bytes).is_err());

        // evict_radius_m <= load_radius_m rejected
        let mut bad_hyst = sample_index(vec![base_tile.clone()]);
        bad_hyst.load_radius_m = 2000.0;
        bad_hyst.evict_radius_m = 2000.0;
        assert!(TileRegionRegistry::from_index(bad_hyst).is_err());

        // Missing default_spawn rejected
        let mut bad_spawn = sample_index(vec![base_tile.clone()]);
        bad_spawn.default_spawn = "nonexistent-spawn".into();
        assert!(TileRegionRegistry::from_index(bad_spawn).is_err());

        // Unsafe traversal URL rejected
        let mut bad_url = sample_index(vec![base_tile]);
        bad_url.tiles[0].heightfield.url = "/data/../secret.f32".into();
        assert!(TileRegionRegistry::from_index(bad_url).is_err());
    }

    #[test]
    fn diagonal_triangle_interpolation_matches_drive_region_rule() {
        // 3x3 grid at 10 m spacing, origin (0, 0).
        // Cell (0,0): a=0, b=10, c=20, d=40.
        // For u >= v: a + (b - a)*u + (d - b)*v = 10u + 30v.
        // For u < v:  a + (d - c)*u + (c - a)*v = 20u + 20v.
        let desc = sample_tile_desc("tile_diag", [0, 0], [0.0, 0.0], 10.0, [3, 3], vec![]);
        let heights = vec![
            0.0, 10.0, 20.0, // iz = 0
            20.0, 40.0, 50.0, // iz = 1
            30.0, 60.0, 80.0, // iz = 2
        ];
        let tile = LoadedTile::from_heights(desc, heights).expect("tile");

        // Lower-right triangle (u = 0.75, v = 0.25 -> u >= v): 10*0.75 + 30*0.25 = 15.0
        assert!((tile.height(7.5, 2.5) - 15.0).abs() < 1e-9);
        // Upper-left triangle (u = 0.25, v = 0.75 -> u < v): 20*0.25 + 20*0.75 = 20.0
        assert!((tile.height(2.5, 7.5) - 20.0).abs() < 1e-9);
        // Along the diagonal (u = v = 0.5): both triangles agree at 20.0
        assert!((tile.height(5.0, 5.0) - 20.0).abs() < 1e-9);
    }

    #[test]
    fn multi_tile_2x2_height_interpolation_and_tile_id_lookup() {
        let t00 = sample_tile_desc("tile_0_0", [0, 0], [0.0, 0.0], 4.0, [251, 251], vec![]);
        let t10 = sample_tile_desc("tile_1_0", [1, 0], [1000.0, 0.0], 4.0, [251, 251], vec![]);
        let t01 = sample_tile_desc("tile_0_1", [0, 1], [0.0, 1000.0], 4.0, [251, 251], vec![]);
        let t11 = sample_tile_desc("tile_1_1", [1, 1], [1000.0, 1000.0], 4.0, [251, 251], vec![]);

        let index = sample_index(vec![t00.clone(), t10.clone(), t01.clone(), t11.clone()]);
        let mut reg = TileRegionRegistry::from_index(index).expect("registry");
        for desc in [t00, t10, t01, t11] {
            reg.insert_tile(build_analytic_tile(desc)).expect("insert");
        }

        assert_eq!(reg.tile_id_at(320.0, 410.0), Some("tile_0_0"));
        assert_eq!(reg.tile_id_at(1420.0, 210.0), Some("tile_1_0"));
        assert_eq!(reg.tile_id_at(110.0, 1780.0), Some("tile_0_1"));
        assert_eq!(reg.tile_id_at(1890.0, 1920.0), Some("tile_1_1"));
        assert_eq!(reg.tile_id_at(2500.0, 500.0), None);

        // Exact grid nodes match analytic elevation across all four 1 km tiles.
        for (x, z) in [(200.0, 400.0), (1400.0, 600.0), (600.0, 1200.0), (1800.0, 1800.0)] {
            let h = reg.height_at(x, z).expect("resident height");
            assert!((h - analytic_height(x, z) as f64).abs() < 1e-5);
        }
        assert!(reg.height_at(2500.0, 500.0).is_none());
    }

    #[test]
    fn exact_zero_seam_delta_across_adjacent_1km_tiles_east_west_and_north_south() {
        let t00 = sample_tile_desc("tile_0_0", [0, 0], [0.0, 0.0], 4.0, [251, 251], vec![]);
        let t10 = sample_tile_desc("tile_1_0", [1, 0], [1000.0, 0.0], 4.0, [251, 251], vec![]);
        let t01 = sample_tile_desc("tile_0_1", [0, 1], [0.0, 1000.0], 4.0, [251, 251], vec![]);
        let t11 = sample_tile_desc("tile_1_1", [1, 1], [1000.0, 1000.0], 4.0, [251, 251], vec![]);

        let index = sample_index(vec![t00.clone(), t10.clone(), t01.clone(), t11.clone()]);
        let mut reg = TileRegionRegistry::from_index(index).expect("registry");
        for desc in [t00, t10, t01, t11] {
            reg.insert_tile(build_analytic_tile(desc)).expect("insert");
        }

        // East-West seams (both top and bottom rows)
        assert_eq!(reg.seam_delta_m("tile_0_0", "tile_1_0"), Some(0.0));
        assert_eq!(reg.seam_delta_m("tile_1_0", "tile_0_0"), Some(0.0));
        assert_eq!(reg.seam_delta_m("tile_0_1", "tile_1_1"), Some(0.0));
        // North-South seams (both left and right columns)
        assert_eq!(reg.seam_delta_m("tile_0_0", "tile_0_1"), Some(0.0));
        assert_eq!(reg.seam_delta_m("tile_1_0", "tile_1_1"), Some(0.0));
        // Diagonal tiles do not share an edge
        assert_eq!(reg.seam_delta_m("tile_0_0", "tile_1_1"), None);
        assert_eq!(reg.seam_delta_m("tile_0_0", "tile_0_0"), None);

        // Verify direct height queries on sub-grid points right on the seam x = 1000.0.
        let a = reg.loaded_tile("tile_0_0").unwrap();
        let b = reg.loaded_tile("tile_1_0").unwrap();
        for step in 0..=200 {
            let z = step as f64 * 4.97;
            if z <= 1000.0 {
                assert!((a.height(1000.0, z) - b.height(1000.0, z)).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn seam_delta_detects_elevation_mismatch_on_shared_edge() {
        let t00 = sample_tile_desc("tile_0_0", [0, 0], [0.0, 0.0], 100.0, [11, 11], vec![]);
        let t10 = sample_tile_desc("tile_1_0", [1, 0], [1000.0, 0.0], 100.0, [11, 11], vec![]);
        let index = sample_index(vec![t00.clone(), t10.clone()]);
        let mut reg = TileRegionRegistry::from_index(index).expect("registry");

        let a = LoadedTile::from_heights(t00, vec![550.0_f32; 121]).expect("a");
        let mut heights_b = vec![550.0_f32; 121];
        // Introduce a 0.35 m step at one shared edge node (iz = 5, ix = 0).
        heights_b[5 * 11] = 550.35;
        let b = LoadedTile::from_heights(t10, heights_b).expect("b");

        reg.insert_tile(a).unwrap();
        reg.insert_tile(b).unwrap();

        let delta = reg.seam_delta_m("tile_0_0", "tile_1_0").expect("seam");
        assert!((delta - 0.35).abs() < 1e-4, "expected 0.35 m step, got {delta}");
    }

    #[test]
    fn road_surface_classification_covers_bitumen_gravel_grass_silt_and_creek_bank() {
        let roads = vec![
            TileRoad {
                id: "highway-bitumen".into(),
                name: Some("Cotter Road".into()),
                points_enu_m: vec![[0.0, 100.0], [1000.0, 100.0]],
                half_width_m: 6.0,
                surface: RoadSurfaceKind::Bitumen,
                speed_limit_kmh: Some(80.0),
                caravan_suitable: true,
            },
            TileRoad {
                id: "fire-trail-gravel".into(),
                name: Some("Pine Trail".into()),
                points_enu_m: vec![[0.0, 300.0], [1000.0, 300.0]],
                half_width_m: 4.0,
                surface: RoadSurfaceKind::Gravel,
                speed_limit_kmh: Some(40.0),
                caravan_suitable: true,
            },
            TileRoad {
                id: "floodplain-silt".into(),
                name: None,
                points_enu_m: vec![[0.0, 500.0], [1000.0, 500.0]],
                half_width_m: 5.0,
                surface: RoadSurfaceKind::Silt,
                speed_limit_kmh: None,
                caravan_suitable: false,
            },
            TileRoad {
                id: "creek-crossing".into(),
                name: None,
                points_enu_m: vec![[0.0, 700.0], [1000.0, 700.0]],
                half_width_m: 3.0,
                surface: RoadSurfaceKind::CreekBank,
                speed_limit_kmh: None,
                caravan_suitable: false,
            },
        ];
        let desc = sample_tile_desc("tile_0_0", [0, 0], [0.0, 0.0], 100.0, [11, 11], roads);
        let index = sample_index(vec![desc.clone()]);
        let mut reg = TileRegionRegistry::from_index(index).expect("registry");
        reg.insert_tile(LoadedTile::from_heights(desc, vec![550.0; 121]).unwrap())
            .unwrap();

        assert_eq!(reg.surface_at(500.0, 103.0), SurfaceType::BitumenRoad);
        assert_eq!(reg.surface_at(500.0, 107.0), SurfaceType::GrassClearing);
        assert_eq!(reg.surface_at(500.0, 302.5), SurfaceType::GravelTrack);
        assert_eq!(reg.surface_at(500.0, 504.0), SurfaceType::AlluvialSilt);
        assert_eq!(reg.surface_at(500.0, 702.0), SurfaceType::CreekBank);
        assert_eq!(reg.surface_at(500.0, 900.0), SurfaceType::GrassClearing);
    }

    #[test]
    fn road_junction_prefers_bitumen_over_gravel_regardless_of_order() {
        let roads = vec![
            TileRoad {
                id: "gravel-cross".into(),
                name: None,
                points_enu_m: vec![[500.0, 0.0], [500.0, 1000.0]],
                half_width_m: 5.0,
                surface: RoadSurfaceKind::Gravel,
                speed_limit_kmh: None,
                caravan_suitable: true,
            },
            TileRoad {
                id: "bitumen-main".into(),
                name: None,
                points_enu_m: vec![[0.0, 500.0], [1000.0, 500.0]],
                half_width_m: 6.0,
                surface: RoadSurfaceKind::Bitumen,
                speed_limit_kmh: Some(80.0),
                caravan_suitable: true,
            },
        ];
        let desc = sample_tile_desc("tile_0_0", [0, 0], [0.0, 0.0], 100.0, [11, 11], roads);
        let index = sample_index(vec![desc.clone()]);
        let mut reg = TileRegionRegistry::from_index(index).expect("registry");
        reg.insert_tile(LoadedTile::from_heights(desc, vec![550.0; 121]).unwrap())
            .unwrap();

        // At intersection (500, 500), Bitumen takes precedence over Gravel.
        assert_eq!(reg.surface_at(500.0, 500.0), SurfaceType::BitumenRoad);
        // Away from intersection on the north-south track: Gravel.
        assert_eq!(reg.surface_at(500.0, 200.0), SurfaceType::GravelTrack);
    }

    #[test]
    fn spawn_lookup_and_default_spawn() {
        let desc = sample_tile_desc("tile_0_0", [0, 0], [0.0, 0.0], 100.0, [11, 11], vec![]);
        let reg = TileRegionRegistry::from_index(sample_index(vec![desc])).expect("registry");

        let def = reg.default_spawn().expect("default spawn");
        assert_eq!(def.id, "camp-clearing");
        assert!(def.is_camp_bay);
        assert_eq!(def.default_mode, "drive");

        let ridge = reg.spawn_by_id("lookout-ridge").expect("ridge spawn");
        assert_eq!(ridge.position_enu_m, [1500.0, 1500.0]);
        assert!(!ridge.is_camp_bay);

        assert!(reg.spawn_by_id("does-not-exist").is_none());
    }

    #[test]
    fn tile_eviction_clears_height_surface_and_reclaims_bytes() {
        let road = TileRoad {
            id: "r1".into(),
            name: None,
            points_enu_m: vec![[100.0, 100.0], [900.0, 100.0]],
            half_width_m: 5.0,
            surface: RoadSurfaceKind::Bitumen,
            speed_limit_kmh: Some(60.0),
            caravan_suitable: true,
        };
        let t00 = sample_tile_desc("tile_0_0", [0, 0], [0.0, 0.0], 100.0, [11, 11], vec![road]);
        let t10 = sample_tile_desc("tile_1_0", [1, 0], [1000.0, 0.0], 100.0, [11, 11], vec![]);
        let index = sample_index(vec![t00.clone(), t10.clone()]);
        let mut reg = TileRegionRegistry::from_index(index).expect("registry");

        let tile0 = LoadedTile::from_heights(t00, vec![550.0; 121]).unwrap();
        let tile1 = LoadedTile::from_heights(t10, vec![560.0; 121]).unwrap();
        let expected_each = tile0.byte_footprint();
        assert_eq!(expected_each, 121 * 4);

        reg.insert_tile(tile0).unwrap();
        reg.insert_tile(tile1).unwrap();
        assert_eq!(reg.loaded_count(), 2);
        assert_eq!(reg.resident_bytes(), expected_each * 2);
        assert_eq!(reg.height_at(500.0, 100.0), Some(550.0));
        assert_eq!(reg.surface_at(500.0, 100.0), SurfaceType::BitumenRoad);

        // Evict tile_0_0; tile_1_0 remains intact.
        let evicted = reg.evict_tile("tile_0_0");
        assert!(evicted.is_some());
        assert_eq!(reg.loaded_count(), 1);
        assert_eq!(reg.resident_bytes(), expected_each);
        assert!(reg.height_at(500.0, 100.0).is_none());
        assert_eq!(reg.surface_at(500.0, 100.0), SurfaceType::GrassClearing);
        assert_eq!(reg.loaded_tile_id_at(500.0, 100.0), None);
        // Index still knows the coordinate belongs to tile_0_0 even while unloaded.
        assert_eq!(reg.tile_id_at(500.0, 100.0), Some("tile_0_0"));
        assert_eq!(reg.height_at(1500.0, 500.0), Some(560.0));
        assert!(reg.seam_delta_m("tile_0_0", "tile_1_0").is_none());
    }

    #[test]
    fn from_f32le_decodes_payload_and_rejects_corrupt_data() {
        let desc = sample_tile_desc("tile_raw", [0, 0], [0.0, 0.0], 50.0, [3, 3], vec![]);
        let samples = [540.0_f32, 541.5, 543.0, 542.0, 544.25, 546.0, 545.0, 547.5, 550.0];
        let mut raw = Vec::with_capacity(samples.len() * 4);
        for s in samples {
            raw.extend_from_slice(&s.to_le_bytes());
        }
        let tile = LoadedTile::from_f32le(desc.clone(), &raw).expect("decode f32le");
        assert!((tile.height(50.0, 50.0) - 544.25).abs() < 1e-6);

        // Truncated bytes rejected
        assert!(LoadedTile::from_f32le(desc.clone(), &raw[..raw.len() - 4]).is_err());

        // Non-finite elevation rejected
        let mut bad_nan = raw.clone();
        bad_nan[0..4].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(LoadedTile::from_f32le(desc.clone(), &bad_nan).is_err());

        // Undeclared tile insertion rejected
        let other = sample_tile_desc("tile_other", [9, 9], [9000.0, 9000.0], 50.0, [3, 3], vec![]);
        let mut reg = TileRegionRegistry::from_index(sample_index(vec![desc])).unwrap();
        let rogue = LoadedTile::from_heights(other, vec![550.0; 9]).unwrap();
        assert!(reg.insert_tile(rogue).is_err());
    }

    #[test]
    fn from_m64_decodes_height_hydrology_soil_shear_and_normalizes_subterranean_datum() {
        use super::super::plenum_world::{m64_crc32c, M64_CONTAINER_MAGIC, M64_MODE_STRATA_COLUMN};

        let nx = 8usize;
        let nz = 8usize;
        let rec_count = nx * nz;
        let total_bytes = 64 + 64 + rec_count * 64;
        let mut raw = vec![0u8; total_bytes];
        raw[0..4].copy_from_slice(&M64_CONTAINER_MAGIC);
        raw[4..8].copy_from_slice(&2u32.to_le_bytes());
        raw[8..16].copy_from_slice(&64u64.to_le_bytes());
        raw[16..24].copy_from_slice(&(total_bytes as u64).to_le_bytes());
        raw[24..28].copy_from_slice(&(-35.3240_f32).to_le_bytes());
        raw[28..32].copy_from_slice(&148.9480_f32.to_le_bytes());
        raw[32..36].copy_from_slice(&(-300.0_f32).to_le_bytes()); // legacy subterranean -300 m datum
        raw[36..40].copy_from_slice(&1.0_f32.to_le_bytes());
        raw[40..48].copy_from_slice(&64u64.to_le_bytes());
        raw[48..56].copy_from_slice(&1u64.to_le_bytes());
        let mut hdr_crc_in = Vec::with_capacity(60);
        hdr_crc_in.extend_from_slice(&raw[0..56]);
        hdr_crc_in.extend_from_slice(&raw[60..64]);
        let h_crc = m64_crc32c(&hdr_crc_in);
        raw[56..60].copy_from_slice(&h_crc.to_le_bytes());

        {
            let row = &mut raw[64..128];
            row[24..32].copy_from_slice(&128u64.to_le_bytes());
            row[32..36].copy_from_slice(&((rec_count * 64) as u32).to_le_bytes());
            row[36..40].copy_from_slice(&(rec_count as u32).to_le_bytes());
            row[40..44].copy_from_slice(&7844u32.to_le_bytes());
            row[46] = M64_MODE_STRATA_COLUMN;
            row[47] = 0;
            let r_crc = m64_crc32c(&row[..60]);
            row[60..64].copy_from_slice(&r_crc.to_le_bytes());
        }

        for iz in 0..nz {
            for ix in 0..nx {
                let idx = iz * nx + ix;
                let rec = &mut raw[128 + idx * 64..128 + (idx + 1) * 64];
                // Corrupt subterranean elevation (-301.5 m .. -294.5 m) -> rebased to (-1.5 m .. +5.5 m)
                let elev_mm = -301_500 + ((ix + iz) as i32) * 500;
                let depth_mm: u16 = if ix == 3 { 720 } else { 0 };
                let shear_kpa: u16 = if ix == 6 { 950 } else { 65 };
                rec[0..4].copy_from_slice(&elev_mm.to_le_bytes());
                rec[6..8].copy_from_slice(&depth_mm.to_le_bytes());
                rec[8..10].copy_from_slice(&0i16.to_le_bytes());
                rec[10..12].copy_from_slice(&480i16.to_le_bytes());
                rec[52..54].copy_from_slice(&shear_kpa.to_le_bytes());
                let c_crc = m64_crc32c(&rec[..60]);
                rec[60..64].copy_from_slice(&c_crc.to_le_bytes());
            }
        }

        let mut desc = sample_tile_desc("tile_m64", [0, 0], [0.0, 0.0], 10.0, [nx, nz], vec![]);
        desc.heightfield.encoding = HeightfieldEncoding::M64;
        desc.heightfield.bytes = total_bytes as u64;
        desc.heightfield.min_elev_m = Some(-5.0);
        desc.heightfield.max_elev_m = Some(25.0);

        let tile = LoadedTile::from_m64(desc.clone(), &raw).expect("decode m64 tile");
        assert!(tile.m64_grid().unwrap().legacy_subterranean_datum_rebased);
        assert!((tile.height(0.0, 0.0) - (-1.5)).abs() < 1e-4);
        assert_eq!(tile.surface(30.0, 20.0), SurfaceType::CreekBank);
        assert_eq!(tile.surface(60.0, 20.0), SurfaceType::BitumenRoad);
        let (depth, flow) = tile.water_surface_and_flow(30.0, 20.0);
        assert!((depth - 0.72).abs() < 1e-4);
        assert!((flow[1] - 0.48).abs() < 1e-4);

        let mut reg = TileRegionRegistry::from_index(sample_index(vec![desc])).unwrap();
        reg.insert_tile(tile).unwrap();
        assert!(reg.sample_ground_and_water(30.0, 20.0).is_some());
    }
}
