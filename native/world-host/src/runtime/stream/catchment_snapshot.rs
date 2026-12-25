//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Per-tick world snapshot and base/space-camp exhibit selection.

use super::super::catalog::{CatalogEntry, SpeciesCatalogEntry};
use super::super::instances::Placement;
use super::super::*;
use super::cache::has_staged_or_admitted_10d;
use super::catchment_setup::CatchmentRuntimeState;
use super::hooks::publish_stream_stats;
use super::selection;
use super::species_lod::{
    filter_base_ids_for_catchment, min_distance_to_placements, upload_has_catchment_terrain,
};
use std::collections::{BTreeMap, HashMap};

pub(super) struct StreamAssetMeta {
    pub url: String,
    pub sha256: String,
    pub colour: [f32; 4],
    pub triangles: u64,
}

pub(super) struct TickSnapshot {
    pub cam_target: [f32; 3],
    pub place_id: String,
    pub required_exhibits: Vec<String>,
    pub rhizo_active: bool,
    pub has_catchment: bool,
    pub ring_delta: super::super::gis_join::TileRingDelta,
    pub selection_ids: Vec<String>,
    pub catalog_entries: Vec<CatalogEntry>,
    pub catalog_species: Vec<SpeciesCatalogEntry>,
    pub scene_colours: Vec<(String, [f32; 4])>,
    pub space_camp_enhancements: Vec<Asset>,
}

pub(super) fn is_sha_cached(
    sha: &str,
    receipts: &HashMap<String, selection::AdmittedAssetReceipt>,
) -> bool {
    let norm = sha.trim().to_ascii_lowercase();
    receipts.contains_key(&norm) || has_staged_or_admitted_10d(&norm)
}

pub(super) fn species_in_active_ring_or_range(
    cam_target: [f32; 3],
    placements: &[Placement],
    active_tiles: &[super::super::gis_join::TileCoord],
    max_range_m: f32,
) -> bool {
    if placements.is_empty() {
        return true;
    }
    let max_sq = max_range_m * max_range_m;
    for p in placements {
        let px = p.translation[0] as f32;
        let py = p.translation[1] as f32;
        let pz = p.translation[2] as f32;
        let tile = super::super::gis_join::TileCoord::from_world_xz(px, pz, 0);
        if active_tiles.contains(&tile) {
            return true;
        }
        let dx = px - cam_target[0];
        let dy = py - cam_target[1];
        let dz = pz - cam_target[2];
        if dx * dx + dy * dy + dz * dz <= max_sq {
            return true;
        }
    }
    false
}

pub(super) fn take_tick_snapshot(
    state: &Shared,
    rt: &mut CatchmentRuntimeState,
    force_tick: bool,
    evict_lru_pending: usize,
    phase_changed: bool,
    activity: &super::super::proximity_scheduler::ProximityActivitySnapshot,
) -> Option<TickSnapshot> {
    let Ok(w) = state.try_borrow() else {
        return None;
    };
    let ewm = w.ewm.as_ref()?;
    if ewm.busy.load(std::sync::atomic::Ordering::SeqCst) {
        return None;
    }
    let place_id = if ewm.selection.place_id.is_empty() {
        "field-studio".to_string()
    } else {
        ewm.selection.place_id.clone()
    };
    let rhizo_active = super::super::locomotion::rhizosphere_xray_active();
    let cam_target = w.camera.target;
    let has_catchment = upload_has_catchment_terrain(&w.upload);
    let ring_delta = rt.tile_ring.update_for_position(cam_target[0], cam_target[2], 0);
    let tile_changed_now = !ring_delta.entering.is_empty() || !ring_delta.departing.is_empty();
    let cam_delta = ((cam_target[0] - rt.last_cam[0]).powi(2)
        + (cam_target[1] - rt.last_cam[1]).powi(2)
        + (cam_target[2] - rt.last_cam[2]).powi(2))
    .sqrt();

    rt.stats.active_tile_tx = ring_delta.center.tx;
    rt.stats.active_tile_ty = ring_delta.center.ty;
    rt.stats.active_tile_count = rt.tile_ring.active_tiles().len();
    rt.stats.worker_active = rt.worker_pool.is_active();
    rt.stats.worker_inflight = rt.worker_pool.inflight();
    rt.stats.worker_completed = rt.worker_pool.completed();
    rt.stats.cache_entries = rt.admitted_receipts.len();

    if rt.initial_uploaded
        && has_catchment
        && !force_tick
        && evict_lru_pending == 0
        && !tile_changed_now
        && !phase_changed
        && !rt.deferred_fetch_remaining
        && rhizo_active == rt.last_rhizo
        && place_id == rt.last_place
        && cam_delta < 12.0
    {
        if rt.stream_frame % 4 == 0 {
            publish_stream_stats(&rt.stats);
        }
        return None;
    }
    let hmc_horizon_m =
        super::super::proximity_scheduler::hmc_kit_horizon_m(&activity.policy, activity.phase)
            as f32;
    let required_exhibits = ewm.catalog.live_place_base(&place_id);
    let space_camp_enhancements: Vec<Asset> = w
        .scene
        .assets
        .iter()
        .filter(|a| {
            let is_hmc_zone_kit = (a.id.starts_with("cg-kit-") || a.url.ends_with(".hmc"))
                && !a.placements.is_empty()
                && min_distance_to_placements(cam_target, &a.placements) <= hmc_horizon_m;
            !super::super::celestial_bodies::is_celestial_mesh_id(&a.id)
                && ((a.id == super::super::space_taxi::PLAYABLE_SLUG
                    && super::super::space_taxi::is_boarded())
                    || a.id == "player-explorer-male"
                    || a.id == "player-explorer-female"
                    || a.id.starts_with("catchment-river-")
                    || a.id.starts_with("ambient-")
                    || super::super::celestial_bodies::is_celestial_or_space_enhancement_url(&a.url)
                    || is_hmc_zone_kit)
                && !ewm.selection.ids.iter().any(|id| id == &a.id)
                && !ewm.catalog.species.iter().any(|sp| {
                    sp.slug == a.id
                        || a.id.strip_suffix("#lod2").is_some_and(|base| base == sp.slug)
                        || a.id
                            .strip_suffix("-rhizosphere")
                            .is_some_and(|base| base == sp.slug)
                })
        })
        .cloned()
        .collect();

    Some(TickSnapshot {
        cam_target,
        place_id,
        required_exhibits,
        rhizo_active,
        has_catchment,
        ring_delta,
        selection_ids: ewm.selection.ids.clone(),
        catalog_entries: ewm.catalog.entries.clone(),
        catalog_species: ewm.catalog.species.clone(),
        scene_colours: ewm.colours.clone(),
        space_camp_enhancements,
    })
}

pub(super) fn schedule_base_and_space_camp(
    rt: &mut CatchmentRuntimeState,
    snap: &TickSnapshot,
    desired: &mut Vec<selection::DesiredAsset>,
    meta_map: &mut BTreeMap<String, StreamAssetMeta>,
) -> Vec<selection::DesiredAsset> {
    let stage_terrain_or_first_woodland = !snap.has_catchment || !rt.has_any_species_mounted;
    let mut optional_exhibits = Vec::new();
    let mut all_base_candidates = snap.selection_ids.clone();
    for entry in &snap.catalog_entries {
        if stage_terrain_or_first_woodland && !is_sha_cached(&entry.sha256, &rt.admitted_receipts)
        {
            rt.deferred_fetch_remaining = true;
            continue;
        }
        if !all_base_candidates
            .iter()
            .any(|existing| existing == &entry.scene_id)
        {
            all_base_candidates.push(entry.scene_id.clone());
        }
    }
    let filtered_base = filter_base_ids_for_catchment(&all_base_candidates);
    for id in &filtered_base {
        if let Some(entry) = snap.catalog_entries.iter().find(|e| e.scene_id == *id) {
            if stage_terrain_or_first_woodland
                && !is_sha_cached(&entry.sha256, &rt.admitted_receipts)
            {
                rt.deferred_fetch_remaining = true;
                continue;
            }
            let colour = snap
                .scene_colours
                .iter()
                .find(|(k, _)| k == id)
                .map(|(_, c)| *c)
                .unwrap_or([0.55, 0.6, 0.45, 1.0]);
            let always_pin_camp_or_vehicle = id.starts_with("car-passat-b7--")
                || id.starts_with("jayco-")
                || id.starts_with("camper-jayco--")
                || id.starts_with("solar-array-")
                || id.starts_with("starlink-mini--")
                || id.starts_with("field-studio-operator-")
                || id == "cotter-dome-tent"
                || id == "cotter-bbq-shelter";
            let exhibit = selection::DesiredAsset {
                id: id.clone(),
                lod_level: selection::LodLevel::Lod0,
                bytes: entry.bytes,
                triangles: entry.triangles,
                pinned: snap.required_exhibits.contains(id) || always_pin_camp_or_vehicle,
            };
            if exhibit.pinned {
                desired.push(exhibit);
            } else {
                optional_exhibits.push(exhibit);
            }
            meta_map.insert(
                id.clone(),
                StreamAssetMeta {
                    url: entry.url.clone(),
                    sha256: entry.sha256.clone(),
                    colour,
                    triangles: entry.triangles,
                },
            );
        }
    }

    if super::super::locomotion::current_regime() == super::super::ocs_frames::ScaleRegime::LocalEnu
    {
        for asset in &snap.space_camp_enhancements {
            if meta_map.contains_key(&asset.id)
                || filtered_base.iter().any(|id| id == &asset.id)
                || snap.catalog_species.iter().any(|sp| sp.slug == asset.id)
            {
                continue;
            }
            if stage_terrain_or_first_woodland
                && !is_sha_cached(&asset.sha256, &rt.admitted_receipts)
            {
                rt.deferred_fetch_remaining = true;
                continue;
            }
            let (bytes_est, tris_est) =
                if asset.id == "player-explorer-male" || asset.id == "player-explorer-female" {
                    (520_000, 16_100)
                } else if asset.id.starts_with("catchment-river-") {
                    (65_000, 1_200)
                } else if asset.id == "ambient-gymnorhina-family" {
                    (66_000, 1_800)
                } else if asset.id.starts_with("ambient-") {
                    (253_000, 5_400)
                } else {
                    snap.catalog_entries
                        .iter()
                        .find(|e| e.scene_id == asset.id && e.bytes > 0 && e.triangles > 0)
                        .map(|e| (e.bytes, e.triangles))
                        .unwrap_or((1_300_000, 16_000))
                };
            desired.push(selection::DesiredAsset {
                id: asset.id.clone(),
                lod_level: selection::LodLevel::Lod0,
                bytes: bytes_est,
                triangles: tris_est,
                pinned: !asset.id.starts_with("cg-kit-"),
            });
            meta_map.insert(
                asset.id.clone(),
                StreamAssetMeta {
                    url: asset.url.clone(),
                    sha256: asset.sha256.clone(),
                    colour: asset.colour,
                    triangles: tris_est,
                },
            );
        }
    }

    optional_exhibits
}
