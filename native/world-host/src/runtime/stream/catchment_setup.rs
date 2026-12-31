//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Stage-0 catchment prefetch, `se-australia-catchment.q42` admission,
//! and initial residency budget setup.

use super::super::catalog::SpeciesCatalogEntry;
use super::super::instances::Placement;
use super::super::knowledge::QuinIndex;
use super::super::*;
use super::cache::{
    admit_and_cache_hmc_10d, admitted_receipts_snapshot, cache_get_verified,
    canonicalize_catalog_asset_path, has_staged_or_admitted_10d, sha_cache_key,
    stage_single_copy_10d,
};
use super::catchment_catalog::{
    build_instrument_entries, extract_catchment_placements, populate_scene_assets,
};
use super::hooks::{publish_stream_note, publish_stream_stats, StreamStatsSnapshot};
use super::worker_bridge::WorkerAssetBridge;
use super::rdf::{parse_catchment_terrain_spec, parse_species_catalog_from_index};
use super::species_lod::CatchmentTerrainSpec;
use super::{
    instanced_draw_budget_for_tier, selection, sleep_ms, CATCHMENT_PLACE_Q42,
    CATCHMENT_TERRAIN_LOD0_ID, CATCHMENT_TERRAIN_LOD1_ID,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub(super) struct CatchmentRuntimeState {
    pub worker_pool: Rc<WorkerAssetBridge>,
    pub tile_ring: super::super::gis_join::ActiveTileRing,
    pub stats: StreamStatsSnapshot,
    pub terrain_spec: CatchmentTerrainSpec,
    pub species_placements: BTreeMap<String, Vec<Placement>>,
    pub ledger: selection::GpuResidencyLedger,
    pub instanced_draw_budget: u64,
    pub allowlist: Vec<String>,
    pub admitted_receipts: HashMap<String, selection::AdmittedAssetReceipt>,
    pub asset_sha_by_id: HashMap<String, String>,
    pub asset_texture_shas: BTreeMap<String, Vec<String>>,
    pub failed_lod_shas: BTreeSet<String>,
    pub discovered_rhizo_lods: HashMap<String, super::super::catalog::SpeciesLodAsset>,
    pub probed_missing_rhizo_slugs: BTreeSet<String>,
    pub hydrated_textures: BTreeSet<([u8; 32], u8)>,
    pub initial_uploaded: bool,
    pub has_any_species_mounted: bool,
    pub last_cam: [f32; 3],
    pub last_rhizo: bool,
    pub last_place: String,
    pub last_activity_phase: Option<super::super::proximity_scheduler::ActivityPhase>,
    pub deferred_fetch_remaining: bool,
    pub stream_frame: u64,
    pub paused_for_space: bool,
    pub is_software_fallback: bool,
    pub is_webgl2_or_mobile: bool,
    pub tier_id: String,
}

pub(super) fn prefetch_stage0_terrain(worker_pool: &Rc<WorkerAssetBridge>, tier_id: &str) {
    let default_spec = CatchmentTerrainSpec::default();
    let (pre_id, pre_url, pre_sha) = if tier_id.eq_ignore_ascii_case("tier-a") {
        (
            CATCHMENT_TERRAIN_LOD0_ID,
            default_spec.lod0_url,
            default_spec.lod0_sha256,
        )
    } else {
        (
            CATCHMENT_TERRAIN_LOD1_ID,
            default_spec.lod1_url,
            default_spec.lod1_sha256,
        )
    };
    if !pre_sha.is_empty() && !has_staged_or_admitted_10d(&pre_sha) {
        let pool_pre = worker_pool.clone();
        let allow_pre = super::super::admission::default_allowlist();
        wasm_bindgen_futures::spawn_local(async move {
            if let Some(cached) = cache_get_verified(&sha_cache_key(&pre_sha), &pre_sha)
                .await
                .or(cache_get_verified(&pre_url, &pre_sha).await)
            {
                stage_single_copy_10d(&pre_sha, cached);
                return;
            }
            if let Ok((bytes, _src, _used_worker)) = pool_pre
                .fetch_verified(pre_id, &pre_url, &pre_sha, &allow_pre, 16 * 1024 * 1024)
                .await
            {
                let _ = admit_and_cache_hmc_10d(pre_id, &pre_url, &bytes);
            }
        });
    }
}

pub(super) async fn wait_for_first_paint_ready(state: &Shared) {
    for _ in 0..1200 {
        let ready = if let Ok(w) = state.try_borrow() {
            let uploaded = w.upload["uploaded"].as_bool() == Some(true)
                || w.upload["assets_loaded"].as_u64().unwrap_or(0) > 0;
            let busy = w
                .ewm
                .as_ref()
                .map(|e| e.busy.load(std::sync::atomic::Ordering::SeqCst))
                .unwrap_or(false);
            uploaded && !busy
        } else {
            false
        };
        if ready {
            break;
        }
        sleep_ms(25).await;
    }
}

pub(super) async fn initialize_catchment_state(
    state: &Shared,
    tier_id: String,
    tier_budget: super::super::graphics::TierBudget,
    worker_pool: Rc<WorkerAssetBridge>,
    tile_ring: super::super::gis_join::ActiveTileRing,
    mut stats: StreamStatsSnapshot,
) -> Option<CatchmentRuntimeState> {
    stats.streaming_phase = "fetching-catchment-q42".into();
    stats.last_stream_note = "fetching-catchment-q42".into();
    publish_stream_stats(&stats);

    let catchment_raw = match bytes(CATCHMENT_PLACE_Q42, 4 * 1024 * 1024).await {
        Ok(raw) => Some(raw),
        Err(e) => {
            stats.last_stream_note = "catchment-q42-fetch-failed-falling-back".into();
            stats.last_error =
                Some(e.as_string().unwrap_or_else(|| "catchment-q42-fetch-failed".into()));
            publish_stream_stats(&stats);
            web_sys::console::warn_1(&e);
            None
        }
    };

    let (terrain_spec, species_placements) = {
        let mut acquired = None;
        for _ in 0..30 {
            if let Ok(mut w) = state.try_borrow_mut() {
                if let Some(ref raw) = catchment_raw {
                    if let Err(e) = super::super::knowledge::admit(
                        &mut w.host,
                        raw,
                        "catchment",
                        "se-australia-catchment.q42",
                    ) {
                        publish_stream_note(&format!("catchment-admit-err:{e}"));
                        web_sys::console::warn_1(&err(e));
                    }
                }
                let index = match QuinIndex::from_host(&w.host) {
                    Ok(idx) => idx,
                    Err(e) => {
                        publish_stream_note(&format!("quin-index-err:{e}"));
                        web_sys::console::warn_1(&err(e));
                        return None;
                    }
                };
                let terrain_spec = parse_catchment_terrain_spec(&index);
                let mut catalog_species: Vec<SpeciesCatalogEntry> = w
                    .ewm
                    .as_ref()
                    .map(|e| e.catalog.species.clone())
                    .unwrap_or_default();
                for sp in parse_species_catalog_from_index(&index) {
                    if !catalog_species.iter().any(|existing| existing.slug == sp.slug) {
                        catalog_species.push(sp);
                    }
                }
                for sp in &mut catalog_species {
                    sp.url = canonicalize_catalog_asset_path(&sp.url);
                    for lod_opt in [
                        &mut sp.lod0,
                        &mut sp.lod1,
                        &mut sp.lod2,
                        &mut sp.aboveground_lod1,
                        &mut sp.rhizosphere,
                    ] {
                        if let Some(lod) = lod_opt.as_mut() {
                            lod.url = canonicalize_catalog_asset_path(&lod.url);
                        }
                    }
                }
                if !catalog_species.is_empty() {
                    if let Some(ewm) = w.ewm.as_mut() {
                        ewm.catalog.species = catalog_species.clone();
                    }
                }

                let place_iri = "https://webizen.au/catalog/place/se-australia-catchment";
                let instrument_entries = build_instrument_entries(&index, &catalog_species);
                let (placements_by_slug, placement_refs) =
                    extract_catchment_placements(&index, place_iri);

                let placement_total: usize = placements_by_slug.values().map(Vec::len).sum();
                let fg_placements: Vec<(String, String, super::super::instances::InstanceState64, [f32; 3])> =
                    placement_refs
                        .iter()
                        .map(|r| (r.slug.clone(), r.id.clone(), r.state64, r.pos))
                        .collect();
                super::super::instruments::species::hydrate_entries_with_placements(
                    instrument_entries.clone(),
                    fg_placements,
                );
                super::super::play::register_catchment_biosphere(
                    instrument_entries,
                    placement_refs,
                );

                populate_scene_assets(
                    &mut w.scene.assets,
                    &terrain_spec,
                    &catalog_species,
                    &placements_by_slug,
                );

                let note = format!(
                    "admitted:species={}:placements={}",
                    catalog_species.len(),
                    placement_total
                );
                publish_stream_note(&note);
                w.receipt["catchment_600m_admitted"] = json!(true);
                w.receipt["catchment_species_catalog_count"] = json!(catalog_species.len());
                w.receipt["catchment_placement_count"] = json!(placement_total);
                w.receipt["catchment_stream_note"] = json!(note);

                acquired = Some((terrain_spec, placements_by_slug));
                break;
            }
            sleep_ms(30).await;
        }
        match acquired {
            Some(pair) => pair,
            None => {
                publish_stream_note("state-borrow-timeout");
                return None;
            }
        }
    };

    let mut ledger_budget = selection::TierBudget::from(&tier_budget);
    let tier_norm = tier_id.trim().to_ascii_lowercase();
    let is_software_fallback = tier_budget.max_render_dim <= 512;
    let is_webgl2_or_mobile = !is_software_fallback && tier_budget.water_quality == 0;
    let instanced_draw_budget = if is_software_fallback {
        385_000_u64
    } else if is_webgl2_or_mobile {
        560_000_u64
    } else if matches!(tier_norm.as_str(), "tier-a" | "tiera" | "tier_a" | "a") {
        instanced_draw_budget_for_tier(&tier_norm)
    } else {
        920_000_u64
    };
    super::super::instances::set_active_instanced_draw_budget(instanced_draw_budget);
    if is_software_fallback {
        ledger_budget.max_triangles = 440_000;
        ledger_budget.max_bytes = 128 * 1024 * 1024;
    } else if is_webgl2_or_mobile {
        ledger_budget.max_triangles = ledger_budget.max_triangles.max(560_000);
        ledger_budget.max_bytes = ledger_budget.max_bytes.max(160 * 1024 * 1024);
    } else {
        let (min_proto_tris, min_proto_bytes) = match tier_norm.as_str() {
            "tier-a" | "tiera" | "tier_a" | "a" => (1_200_000_u64, 384 * 1024 * 1024_u64),
            "tier-b" | "tierb" | "tier_b" | "b" => (750_000_u64, 224 * 1024 * 1024_u64),
            _ => (520_000_u64, 160 * 1024 * 1024_u64),
        };
        ledger_budget.max_triangles = ledger_budget.max_triangles.max(min_proto_tris);
        ledger_budget.max_bytes = ledger_budget.max_bytes.max(min_proto_bytes);
    }

    Some(CatchmentRuntimeState {
        worker_pool,
        tile_ring,
        stats,
        terrain_spec,
        species_placements,
        ledger: selection::GpuResidencyLedger::new(ledger_budget),
        instanced_draw_budget,
        allowlist: super::super::admission::default_allowlist(),
        admitted_receipts: admitted_receipts_snapshot(),
        asset_sha_by_id: HashMap::new(),
        asset_texture_shas: BTreeMap::new(),
        failed_lod_shas: BTreeSet::new(),
        discovered_rhizo_lods: HashMap::new(),
        probed_missing_rhizo_slugs: BTreeSet::new(),
        hydrated_textures: BTreeSet::new(),
        initial_uploaded: false,
        has_any_species_mounted: false,
        last_cam: [f32::MAX; 3],
        last_rhizo: false,
        last_place: String::new(),
        last_activity_phase: None,
        deferred_fetch_remaining: false,
        stream_frame: 1,
        paused_for_space: false,
        is_software_fallback,
        is_webgl2_or_mobile,
        tier_id,
    })
}
