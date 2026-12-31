// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Single-copy WASM `.10d` staging, parallel asset fetching, JS payload assembly,
//! and time-sliced multi-kingdom PBR texture upload (`WP-09`).

use super::super::*;
use super::admit_fetch::ensure_catalog_attested_10d;
use super::cache::{cache_get_verified, clear_staged_10d, sha_cache_key, take_staged_10d};
use super::catchment_plan::PlannedTick;
use super::catchment_setup::CatchmentRuntimeState;
use super::catchment_snapshot::TickSnapshot;
use super::hooks::publish_stream_stats;
use super::{sleep_ms, CATCHMENT_TERRAIN_LOD0_ID, CATCHMENT_TERRAIN_LOD1_ID};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub(super) struct SlotBatchItem {
    pub id: String,
    pub sha256: String,
    pub bytes: Vec<u8>,
    pub colour: [f32; 4],
    pub lod_level: u8,
    pub is_flora: bool,
}

pub(super) struct PreparedCatchmentBatch {
    pub assets_js: js_sys::Array,
    pub slot_payloads: Vec<SlotBatchItem>,
    pub uploaded_species_slugs: Vec<String>,
    pub rhizo_mounted: usize,
    pub actual_bytes: u64,
    pub actual_triangles: u64,
    pub tick_asset_textures: BTreeMap<String, Vec<String>>,
    pub tick_admitted_lens: Vec<(String, usize)>,
    pub terrain_registered_this_tick: bool,
}

pub(super) async fn fetch_and_prepare_batch(
    state: &Shared,
    rt: &mut CatchmentRuntimeState,
    snap: &TickSnapshot,
    plan: &PlannedTick,
) -> Option<PreparedCatchmentBatch> {
    let mut tick_staging: HashMap<String, Vec<u8>> = HashMap::new();
    let mut missing: Vec<(String, String, String)> = Vec::new();
    let mut seen_shas: BTreeSet<String> = BTreeSet::new();

    let unchanged_slots: HashMap<String, u64> =
        super::slot_sync::with_slot_tracker_mut(|tracker| {
            let mut m = HashMap::new();
            for id in &plan.ordered_ids {
                if let Some(meta) = plan.meta_map.get(id) {
                    let sha_norm = meta.sha256.trim().to_ascii_lowercase();
                    let lod_u8 = match plan.next_ledger.get(id).map(|e| e.lod_level) {
                        Some(super::selection::LodLevel::Lod0) => 0u8,
                        Some(super::selection::LodLevel::Lod1) => 1u8,
                        Some(super::selection::LodLevel::Lod2) => 2u8,
                        None if id.ends_with("#lod2") => 2u8,
                        None => 0u8,
                    };
                    if let Some(res_bytes) = tracker.unchanged_resident_bytes(id, &sha_norm, lod_u8)
                    {
                        m.insert(id.clone(), res_bytes);
                    }
                }
            }
            m
        });

    for id in &plan.ordered_ids {
        if unchanged_slots.contains_key(id) {
            continue;
        }
        if let Some(meta) = plan.meta_map.get(id) {
            let sha_norm = meta.sha256.trim().to_ascii_lowercase();
            if !tick_staging.contains_key(&sha_norm) {
                if let Some(staged) = take_staged_10d(&sha_norm) {
                    tick_staging.insert(sha_norm.clone(), staged);
                } else if let Some(cached) =
                    cache_get_verified(&sha_cache_key(&sha_norm), &sha_norm)
                        .await
                        .or(cache_get_verified(&meta.url, &sha_norm).await)
                {
                    tick_staging.insert(sha_norm.clone(), cached);
                }
            }
            if !tick_staging.contains_key(&sha_norm) && seen_shas.insert(sha_norm.clone()) {
                missing.push((id.clone(), meta.url.clone(), sha_norm));
            }
        }
    }

    if !missing.is_empty() {
        rt.stats.streaming_phase = "fetching".into();
        rt.stats.last_stream_note = format!("fetching:{}", missing.len());
        rt.stats.worker_active = rt.worker_pool.is_active();
        rt.stats.worker_inflight = missing.len() as u64;
        publish_stream_stats(&rt.stats);

        let fetched_map: Rc<RefCell<HashMap<String, Vec<u8>>>> =
            Rc::new(RefCell::new(HashMap::new()));
        let failed_shas_sink: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
        let fetch_errors: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
        let promises = js_sys::Array::new();
        let species_slug_lookup: BTreeSet<String> =
            snap.catalog_species.iter().map(|s| s.slug.clone()).collect();
        for (req_id, req_url, req_sha) in missing {
            let allow = rt.allowlist.clone();
            let sink = fetched_map.clone();
            let failed_sink = failed_shas_sink.clone();
            let errs = fetch_errors.clone();
            let pool = rt.worker_pool.clone();
            let base_slug = req_id.strip_suffix("#lod2").unwrap_or(&req_id);
            let is_species = species_slug_lookup.contains(base_slug);
            let p = wasm_bindgen_futures::future_to_promise(async move {
                let outcome = if let Some((hmc_url, entry_key)) = req_url.split_once('#') {
                    super::super::hmc_zone_loader::fetch_hmc_single_entry_10d(
                        &req_id,
                        hmc_url,
                        entry_key,
                    )
                    .await
                    .and_then(|raw| {
                        ensure_catalog_attested_10d(&req_id, hmc_url, &raw, &hash(&raw))
                    })
                    .map(|bytes| (bytes, hmc_url.to_string(), false))
                } else {
                    pool.fetch_verified(&req_id, &req_url, &req_sha, &allow, 64 * 1024 * 1024)
                        .await
                };
                match outcome {
                    Ok((bytes, _source, _used_worker)) => {
                        sink.borrow_mut().insert(req_sha, bytes);
                    }
                    Err(e) => {
                        if is_species {
                            failed_sink.borrow_mut().push(req_sha);
                        }
                        let msg = e.as_string().unwrap_or_else(|| format!("fetch-err:{req_id}"));
                        errs.borrow_mut().push(msg);
                        web_sys::console::warn_1(&e);
                    }
                }
                Ok(JsValue::UNDEFINED)
            });
            promises.push(&p);
        }
        let _ = JsFuture::from(js_sys::Promise::all(&promises)).await;
        for (sha, bytes) in fetched_map.borrow_mut().drain() {
            tick_staging.insert(sha, bytes);
        }
        for bad_sha in failed_shas_sink.borrow_mut().drain(..) {
            rt.failed_lod_shas.insert(bad_sha);
            rt.deferred_fetch_remaining = true;
        }
        if let Some(first_err) = fetch_errors.borrow().first() {
            rt.stats.last_error = Some(first_err.clone());
        }
        rt.stats.worker_active = rt.worker_pool.is_active();
        rt.stats.worker_scope = rt.worker_pool.scope_label();
        rt.stats.worker_status = rt.worker_pool.status_label().into();
        rt.stats.worker_transport = rt.worker_pool.transport_label();
        rt.stats.worker_inflight = rt.worker_pool.inflight();
        rt.stats.worker_completed = rt.worker_pool.completed();
        rt.stats.sab_transfers = rt.worker_pool.sab_transfers();
        rt.stats.worker_ranged_wasm_inspections = rt.worker_pool.ranged_wasm_inspections();
        rt.stats.cache_entries = rt.admitted_receipts.len();
        publish_stream_stats(&rt.stats);
        sleep_ms(4).await;
    }

    let assets_js = js_sys::Array::new();
    let mut slot_payloads: Vec<SlotBatchItem> = Vec::with_capacity(plan.ordered_ids.len());
    let mut uploaded_species_slugs: Vec<String> = Vec::new();
    let mut rhizo_mounted: usize = 0;
    let mut actual_bytes: u64 = 0;
    let mut actual_triangles: u64 = 0;
    let mut tick_has_terrain = snap.has_catchment;
    let mut terrain_registered_this_tick = false;
    let species_slug_set: BTreeSet<&str> =
        snap.catalog_species.iter().map(|s| s.slug.as_str()).collect();
    let species_kingdoms: BTreeMap<String, String> = snap
        .catalog_species
        .iter()
        .map(|s| (s.slug.to_ascii_lowercase(), s.kingdom.clone()))
        .collect();

    let mut pending_tex_refs: Vec<(Option<String>, [u8; 32], u8, f32)> = Vec::new();
    let mut tick_asset_textures: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut tick_admitted_lens: Vec<(String, usize)> = Vec::new();
    let mut last_yield_ms = super::super::now();

    for id in &plan.ordered_ids {
        let Some(meta) = plan.meta_map.get(id) else {
            continue;
        };
        let base_id = id.strip_suffix("#lod2").unwrap_or(id.as_str());
        if let Some(&res_bytes) = unchanged_slots.get(id) {
            if id == CATCHMENT_TERRAIN_LOD0_ID || id == CATCHMENT_TERRAIN_LOD1_ID {
                tick_has_terrain = true;
            }
            if let Some(prev_tex) = rt.asset_texture_shas.get(id) {
                tick_asset_textures.insert(id.clone(), prev_tex.clone());
            }
            actual_bytes += res_bytes;
            actual_triangles += meta.triangles;
            if species_slug_set.contains(base_id)
                && !uploaded_species_slugs.iter().any(|s| s == base_id)
            {
                uploaded_species_slugs.push(base_id.to_string());
            } else if id.ends_with("-rhizosphere") {
                rhizo_mounted += 1;
            }
            continue;
        }
        let sha_norm = meta.sha256.trim().to_ascii_lowercase();
        let normalized = match tick_staging.get(&sha_norm) {
            Some(raw) => ensure_catalog_attested_10d(id, &meta.url, raw, &sha_norm)
                .unwrap_or_else(|_| raw.clone()),
            None => continue,
        };
        let normalized_len = normalized.len();
        let mut asset_tex_hexes = Vec::new();

        if id == CATCHMENT_TERRAIN_LOD0_ID || id == CATCHMENT_TERRAIN_LOD1_ID {
            super::super::register_terrain_height_grid_from_10d(&normalized);
            tick_has_terrain = true;
            terrain_registered_this_tick = true;
        }
        {
            let hint_url = meta.url.split('#').next().unwrap_or(&meta.url).to_string();
            for (digest, role, cutoff) in
                super::super::textures::collect_material_texture_refs(&normalized)
            {
                let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
                if !asset_tex_hexes.iter().any(|h| h == &hex) {
                    asset_tex_hexes.push(hex);
                }
                pending_tex_refs.push((Some(hint_url.clone()), digest, role, cutoff));
            }
        }
        tick_asset_textures.insert(id.clone(), asset_tex_hexes);

        let obj = js_sys::Object::new();
        if js_sys::Reflect::set(
            &obj,
            &"bytes".into(),
            &js_sys::Uint8Array::from(normalized.as_slice()),
        )
        .is_err()
        {
            continue;
        }
        let lod_level = match plan.next_ledger.get(id).map(|e| e.lod_level) {
            Some(super::selection::LodLevel::Lod0) => 0u8,
            Some(super::selection::LodLevel::Lod1) => 1u8,
            Some(super::selection::LodLevel::Lod2) => 2u8,
            None if id.ends_with("#lod2") => 2u8,
            None => 0u8,
        };
        let is_flora = !id.ends_with("-rhizosphere")
            && species_kingdoms
                .get(&base_id.to_ascii_lowercase())
                .is_some_and(|k| k.eq_ignore_ascii_case("flora"));
        super::super::rigging::cache_resident_crowd_10d_bytes(id, &normalized);
        slot_payloads.push(SlotBatchItem {
            id: id.clone(),
            sha256: sha_norm.clone(),
            bytes: normalized,
            colour: meta.colour,
            lod_level,
            is_flora,
        });
        let _ = js_sys::Reflect::set(&obj, &"id".into(), &id.clone().into());
        for (name, value) in ["r", "g", "b", "a"].iter().zip(meta.colour) {
            let _ = js_sys::Reflect::set(&obj, &(*name).into(), &JsValue::from_f64(value as f64));
        }
        assets_js.push(&obj);
        tick_admitted_lens.push((sha_norm, normalized_len));
        actual_bytes += normalized_len as u64;
        actual_triangles += meta.triangles;
        if species_slug_set.contains(base_id)
            && !uploaded_species_slugs.iter().any(|s| s == base_id)
        {
            uploaded_species_slugs.push(base_id.to_string());
        } else if id.ends_with("-rhizosphere") {
            rhizo_mounted += 1;
        }
        let now_ms = super::super::now();
        if now_ms - last_yield_ms >= 6.0 {
            sleep_ms(4).await;
            last_yield_ms = super::super::now();
        }
    }

    drop(tick_staging);
    clear_staged_10d();

    if slot_payloads.is_empty() && plan.evicted_ids.is_empty() {
        rt.stats.last_stream_note = "upload-skipped:zero-assets".into();
        publish_stream_stats(&rt.stats);
        return None;
    }
    if !tick_has_terrain {
        rt.deferred_fetch_remaining = false;
        rt.stats.last_stream_note = "upload-deferred:awaiting-catchment-terrain".into();
        publish_stream_stats(&rt.stats);
        return None;
    }

    let fetched_textures = if !pending_tex_refs.is_empty() {
        super::super::textures::fetch_catchment_textures_with_kingdoms(
            &pending_tex_refs,
            &rt.hydrated_textures,
            &species_kingdoms,
        )
        .await
    } else {
        Vec::new()
    };

    let mut aborted_for_space = false;
    let mut tex_admission_error: Option<String> = None;
    last_yield_ms = super::super::now();
    for (digest, mime, role, cutoff, encoded) in fetched_textures {
        let mut uploaded_tex = false;
        let tex_hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        for _ in 0..8 {
            if let Ok(mut w) = state.try_borrow_mut() {
                if super::super::locomotion::current_regime()
                    != super::super::ocs_frames::ScaleRegime::LocalEnu
                    || w.celestial_js_assets.is_some()
                {
                    aborted_for_space = true;
                    break;
                }
                let upload_res = w
                    .portal
                    .load_texture_encoded(&digest, mime, role, cutoff, &encoded)
                    .map_err(|e| e.as_string().unwrap_or_else(|| format!("{e:?}")));
                if let Err(reason) = crate::boot_policy::check_fail_closed_texture_admission(
                    &tex_hex,
                    upload_res,
                ) {
                    web_sys::console::error_1(&err(&reason));
                    tex_admission_error = Some(reason);
                    break;
                }
                super::super::textures::mark_texture_resident(digest);
                rt.hydrated_textures.insert((digest, role));
                uploaded_tex = true;
                break;
            }
            sleep_ms(8).await;
        }
        drop(encoded);
        if aborted_for_space || tex_admission_error.is_some() {
            break;
        }
        if uploaded_tex && super::super::now() - last_yield_ms >= 6.0 {
            sleep_ms(4).await;
            last_yield_ms = super::super::now();
        }
    }
    if let Some(reason) = tex_admission_error {
        rt.stats.last_error = Some(reason.clone());
        rt.stats.last_stream_note = format!("texture-admission-failed:{reason}");
        publish_stream_stats(&rt.stats);
        return None;
    }
    if aborted_for_space {
        rt.paused_for_space = true;
        rt.stats.last_stream_note = "catchment-paused-space-texture-upload".into();
        publish_stream_stats(&rt.stats);
        return None;
    }

    Some(PreparedCatchmentBatch {
        assets_js,
        slot_payloads,
        uploaded_species_slugs,
        rhizo_mounted,
        actual_bytes,
        actual_triangles,
        tick_asset_textures,
        tick_admitted_lens,
        terrain_registered_this_tick,
    })
}
