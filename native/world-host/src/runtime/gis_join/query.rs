//! Scale-regime tile sizes, camera pose helpers, and catalog AABB overlap queries.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#[cfg(target_arch = "wasm32")]
use super::super::catalog::{Catalog, CatalogEntry, Place};
#[cfg(target_arch = "wasm32")]
use super::super::ocs_frames::ScaleRegime;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsValue;

pub const DEFAULT_RADIUS_M: f32 = 80.0;
pub const TILE_METRES: f32 = 100.0;
pub const MAX_WINDOW: usize = 64;

/// Scale-aware tile edge length in metres for each OCS `ScaleRegime`.
#[cfg(target_arch = "wasm32")]
pub fn tile_size_for_regime(regime: ScaleRegime) -> f64 {
    match regime {
        ScaleRegime::LocalEnu => TILE_METRES as f64,
        ScaleRegime::PlanetaryWgs84 => 100_000.0,
        ScaleRegime::HeliocentricIcrf => 1.0e9,
        ScaleRegime::GalacticCosmos => 1.0e14,
    }
}

/// Scale-aware streaming/query radius in metres for each OCS `ScaleRegime`.
#[cfg(target_arch = "wasm32")]
pub fn radius_for_regime(regime: ScaleRegime) -> f64 {
    match regime {
        ScaleRegime::LocalEnu => DEFAULT_RADIUS_M as f64,
        ScaleRegime::PlanetaryWgs84 => 250_000.0,
        ScaleRegime::HeliocentricIcrf => 5.0e10,
        ScaleRegime::GalacticCosmos => 1.0e16,
    }
}

/// 64-bit floor-division tile index `(ix, iz)` for any OCS `ScaleRegime`.
#[cfg(target_arch = "wasm32")]
pub fn tile_xz_for_regime(x_m: f64, z_m: f64, regime: ScaleRegime) -> (i64, i64) {
    let tile = tile_size_for_regime(regime);
    ((x_m / tile).floor() as i64, (z_m / tile).floor() as i64)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraPose {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub pitch: f32,
}

pub fn camera_pose(target: [f32; 3], yaw: f32, pitch: f32) -> CameraPose {
    CameraPose {
        x: target[0],
        y: target[1],
        z: target[2],
        yaw,
        pitch,
    }
}

pub fn tile_xz(x: f32, z: f32) -> (i32, i32) {
    ((x / TILE_METRES).floor() as i32, (z / TILE_METRES).floor() as i32)
}

#[cfg(target_arch = "wasm32")]
pub fn place_from_catalog(catalog: &Catalog) -> Result<&Place, JsValue> {
    catalog.place()
}

#[cfg(target_arch = "wasm32")]
pub fn bbox_wsen(place: &Place) -> [f64; 4] {
    place.bbox_wsen
}

/// Circle in the Y-up x/z plane versus an AABB, expanded by `radius` metres.
pub fn aabb_overlaps(min: [f32; 3], max: [f32; 3], pose: &CameraPose, radius: f32) -> bool {
    let nx = pose.x.clamp(min[0], max[0]);
    let nz = pose.z.clamp(min[2], max[2]);
    let dx = pose.x - nx;
    let dz = pose.z - nz;
    dx * dx + dz * dz <= radius * radius
}

#[cfg(target_arch = "wasm32")]
pub fn tile_membership(entry: &CatalogEntry, pose: &CameraPose) -> bool {
    let (ix, iy) = tile_xz(pose.x, pose.z);
    entry.tiles.iter().any(|t| *t == (ix, iy))
}

/// Circle-vs-AABB (plus radius) or catalog tile membership of the camera target.
#[cfg(target_arch = "wasm32")]
pub fn entry_overlaps(entry: &CatalogEntry, pose: &CameraPose, radius: f32) -> bool {
    entry
        .aabb
        .as_ref()
        .map(|aabb| aabb_overlaps(aabb.min, aabb.max, pose, radius))
        .unwrap_or(false)
        || tile_membership(entry, pose)
}

/// Entries whose AABB (plus radius) or tile contains the camera target. Windowed to 64.
#[cfg(target_arch = "wasm32")]
pub fn overlapping_entries<'a>(
    entries: &'a [CatalogEntry],
    pose: &CameraPose,
    radius: f32,
) -> Vec<&'a CatalogEntry> {
    let mut out = Vec::new();
    for entry in entries {
        if entry_overlaps(entry, pose, radius) {
            out.push(entry);
            if out.len() >= MAX_WINDOW {
                break;
            }
        }
    }
    out
}
