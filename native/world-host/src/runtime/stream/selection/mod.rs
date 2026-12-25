//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Camera-move SelectionIntent recompile (after PR6a) plus per-place windows.
//!
//! Debounce on TILE change (`floor(x/100)`, `floor(z/100)`), not every frame
//! blend. Zoom is unused. Window <=64: live place Base, then overlapping
//! Enhancement for that place. Field-studio Base is the woodland first-paint 24.
//! A selected live place does not keep global first-paint as an immortal
//! invariant. Does not scrape live GIS. Does not enable `streaming.default`.
//! Woodland scene graph is Q42. Flag off fails closed; it does not load scene.json.
//!
//! Integrator stores [`LiveSelection`] on `World` and calls [`fetch_window`]
//! from the frame loop when [`tile_changed`]. `select_place` aborts the prior
//! Range controller, [`compose_window`] for the live place, then
//! [`prepare_window`] / [`admit_prepared`] so `load_scene_assets` rebuilds.
//! Caller owns the AbortController. Do not hold a `World` borrow across the await.

#![allow(dead_code)]

pub use super::unload;
#[cfg(target_arch = "wasm32")]
#[allow(unused_imports)]
pub use unload::{
    abort_in_flight, evict_far_ring_asset_textures, evict_unloaded_textures, plan_place_change,
    PlaceChange,
};
#[allow(unused_imports)]
pub use unload::{
    compute_incremental_delta, missing_ids, omitted_ids, static_member_url,
    unreferenced_evicted_textures, AdmittedAssetReceipt, DesiredAsset, GpuResidencyLedger,
    LodLevel, LodTransition, ResidencyDelta, ResidencyStats, TierBudget, V1_UNLOAD,
};

mod planner;
#[cfg(test)]
mod tests;
mod window;

pub use planner::{
    device_lod_floor_for_tier, select_lod_for_distance, select_lod_with_device_floor,
    tile_changed,
};
#[cfg(target_arch = "wasm32")]
pub use window::{admit_prepared, prepare_window};

#[cfg(target_arch = "wasm32")]
use super::super::catalog::{Catalog, CatalogEntry};
#[cfg(target_arch = "wasm32")]
use super::super::gis_join::{
    camera_pose, entry_overlaps, overlapping_entries, tile_xz, DEFAULT_RADIUS_M, MAX_WINDOW,
};
#[cfg(target_arch = "wasm32")]
use std::collections::BTreeSet;

const FIELD_STUDIO_PLACE: &str = "field-studio";

/// Live camera-tile window. `ids` are catalog `scene_id` strings, <=64.
#[derive(Clone, Debug, Default)]
pub struct LiveSelection {
    pub tile: (i32, i32),
    pub ids: Vec<String>,
    pub place_id: String,
}

#[cfg(target_arch = "wasm32")]
impl LiveSelection {
    /// Boot fallback only: empty overlap may use the catalog first-paint list
    /// (still <=64). Do not apply after a live place Base is selected.
    pub fn or_first_paint(mut self, first_paint: &[String]) -> Self {
        if self.ids.is_empty() {
            self.ids = first_paint.iter().take(MAX_WINDOW).cloned().collect();
            if self.place_id.is_empty() {
                self.place_id = FIELD_STUDIO_PLACE.into();
            }
        }
        self
    }
}

/// Overlapping catalog entries for the camera target, windowed to <=64.
/// Prefers `scene_id` strings. Empty overlap stays empty; use
/// [`LiveSelection::or_first_paint`] or [`live_selection_from_catalog`] when
/// the catalog first-paint list is provided.
#[cfg(target_arch = "wasm32")]
pub fn live_selection(
    entries: &[CatalogEntry],
    target: [f32; 3],
    yaw: f32,
    pitch: f32,
) -> LiveSelection {
    let pose = camera_pose(target, yaw, pitch);
    let tile = tile_xz(pose.x, pose.z);
    let ids: Vec<String> = overlapping_entries(entries, &pose, DEFAULT_RADIUS_M)
        .into_iter()
        .map(|e| e.scene_id.clone())
        .take(MAX_WINDOW)
        .collect();
    LiveSelection {
        tile,
        ids,
        place_id: String::new(),
    }
}

/// Compose the live window for a PublicPlace: that place's Base, then
/// overlapping Enhancement for that place, cap 64.
///
/// Once a live place is selected, the window is that place's Base — not an
/// immortal global first-paint. Field-studio Base is the woodland first-paint
/// 24, so boot and field-studio travel keep today's four-tuple. Travelling to
/// river drops camper organs unless river Base names them.
#[cfg(target_arch = "wasm32")]
pub fn compose_window(
    catalog: &Catalog,
    place_id: &str,
    target: [f32; 3],
    yaw: f32,
    pitch: f32,
) -> LiveSelection {
    let pose = camera_pose(target, yaw, pitch);
    let tile = tile_xz(pose.x, pose.z);
    let live_id = if place_id.is_empty() {
        FIELD_STUDIO_PLACE
    } else {
        place_id
    };
    let base = catalog.live_place_base(live_id);
    let woodland_base = base_is_woodland_first_paint(catalog, &base);
    let mut ids = Vec::new();
    let mut seen = BTreeSet::new();
    for id in &base {
        if ids.len() >= MAX_WINDOW {
            break;
        }
        if seen.insert(id.clone()) {
            ids.push(id.clone());
        }
    }
    for entry in &catalog.entries {
        if ids.len() >= MAX_WINDOW {
            break;
        }
        if entry.role != "Enhancement" {
            continue;
        }
        if seen.contains(&entry.scene_id) {
            continue;
        }
        if !entry_overlaps(entry, &pose, DEFAULT_RADIUS_M) {
            continue;
        }
        if !woodland_base && !enhancement_belongs_to_place(catalog, live_id, entry) {
            continue;
        }
        seen.insert(entry.scene_id.clone());
        ids.push(entry.scene_id.clone());
    }
    LiveSelection {
        tile,
        ids,
        place_id: live_id.to_string(),
    }
}

/// Field-studio / boot window. Camera-move keeps this signature until the
/// integrator passes the live place into [`compose_window`].
#[cfg(target_arch = "wasm32")]
pub fn live_selection_from_catalog(
    catalog: &Catalog,
    target: [f32; 3],
    yaw: f32,
    pitch: f32,
) -> LiveSelection {
    compose_window(catalog, FIELD_STUDIO_PLACE, target, yaw, pitch)
}

#[cfg(target_arch = "wasm32")]
fn base_is_woodland_first_paint(catalog: &Catalog, base: &[String]) -> bool {
    let paint: BTreeSet<&str> = catalog.first_paint.iter().map(String::as_str).collect();
    let live: BTreeSet<&str> = base.iter().map(String::as_str).collect();
    live == paint
}

#[cfg(target_arch = "wasm32")]
fn enhancement_belongs_to_place(catalog: &Catalog, place_id: &str, entry: &CatalogEntry) -> bool {
    if entry.place_id == place_id {
        return true;
    }
    catalog
        .place_named(place_id)
        .map(|place| place.enhancement.iter().any(|id| id == &entry.scene_id))
        .unwrap_or(false)
}
