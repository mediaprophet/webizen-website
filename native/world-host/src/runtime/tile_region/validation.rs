//! Schema and URL/hash validation for `WorldTileIndex` and `TileDescriptor`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::types::{
    HeightfieldEncoding, TileDescriptor, WorldTileIndex, MAX_ELEVATION_M, MAX_ROAD_HALF_WIDTH_M,
    MAX_TILE_ASSET_BYTES, MIN_ELEVATION_M, MIN_HEIGHTFIELD_BYTES, WORLD_TILE_INDEX_SCHEMA,
};
use std::collections::BTreeSet;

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
        return Err(format!(
            "Tile '{}' heightfield url '{}' rejected",
            tile.tile_id, hf.url
        ));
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
                return Err(format!(
                    "Tile '{}' {kind} url '{}' rejected",
                    tile.tile_id, mesh.url
                ));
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
        if !road.half_width_m.is_finite()
            || !(1.0..=MAX_ROAD_HALF_WIDTH_M).contains(&road.half_width_m)
        {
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
        return Err(format!(
            "load_radius_m {} out of [250, 10000]",
            index.load_radius_m
        ));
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
            return Err(format!(
                "Spawn '{}' has non-finite position_enu_m",
                spawn.id
            ));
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
