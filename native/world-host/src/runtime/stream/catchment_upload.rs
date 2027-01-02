// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Portal scene upload, instanced binding, far-ring texture eviction,
//! and telemetry publication.

use super::super::play::EwmStreamTelemetry;
use super::super::*;
use super::cache::{record_admitted_asset_receipt, remove_admitted_receipt};
use super::catchment_fetch::PreparedCatchmentBatch;
use super::catchment_plan::PlannedTick;
use super::catchment_setup::CatchmentRuntimeState;
use super::catchment_snapshot::TickSnapshot;
use super::hooks::publish_stream_stats;
use super::species_lod::{is_legacy_replaced_by_catchment, upload_has_catchment_terrain};
use super::{selection, sleep_ms};
use std::collections::BTreeSet;

pub(super) async fn upload_catchment_batch(
    state: &Shared,
    rt: &mut CatchmentRuntimeState,
    snap: &TickSnapshot,
    plan: PlannedTick,
    batch: PreparedCatchmentBatch,
) {
    let mut plan = plan;
    let mut slot_payloads = batch.slot_payloads;
    let batch_tris = batch.actual_triangles;
    let batch_bytes = batch.actual_bytes;
    let batch_species = batch.uploaded_species_slugs;
    let batch_rhizo = batch.rhizo_mounted;
    let batch_tex = batch.tick_asset_textures;
    let batch_lens = batch.tick_admitted_lens;
    let terrain_reg = batch.terrain_registered_this_tick;
    rt.stats.streaming_phase = "uploading".into();
    rt.stats.last_stream_note = format!("uploading:{}:species={}", slot_payloads.len(), batch_species.len());
    publish_stream_stats(&rt.stats);
    sleep_ms(4).await;

    let species_slug_set: BTreeSet<&str> =
        snap.catalog_species.iter().map(|s| s.slug.as_str()).collect();

    for _ in 0..16 {
        if let Ok(mut w) = state.try_borrow_mut() {
            if super::super::locomotion::current_regime()
                != super::super::ocs_frames::ScaleRegime::LocalEnu
                || w.celestial_js_assets.is_some()
            {
                rt.paused_for_space = true;
                rt.stats.last_stream_note = "catchment-paused-space-upload".into();
                publish_stream_stats(&rt.stats);
                break;
            }
            if let Some(ewm) = w.ewm.as_ref() {
                if ewm.busy.load(std::sync::atomic::Ordering::SeqCst) {
                    break;
                }
            }
            if (terrain_reg || !rt.initial_uploaded) && super::super::world_grid::is_cotter_region_active() {
                super::super::world_grid::regional_render::reground_cotter_world_and_caches(
                    &mut w,
                    Some(&mut rt.species_placements),
                    Some(&mut plan.tick_ring_partitions),
                );
                super::super::world_grid::regional_render::remount_cotter_outer_splatted_on_world(&mut w);
            }
            let mut evicted_for_sync = plan.evicted_ids.clone();
            if terrain_reg
                || snap.has_catchment
                || slot_payloads.iter().any(|i| {
                    i.id == super::CATCHMENT_TERRAIN_LOD0_ID
                        || i.id == super::CATCHMENT_TERRAIN_LOD1_ID
                })
            {
                super::hmc_chunk_streamer::append_legacy_tracked_evictions(&mut evicted_for_sync);
            }
            slot_payloads.retain(|item| {
                if !super::super::water_apply::is_catchment_water_slot_id(&item.id) {
                    return true;
                }
                match super::super::water_apply::route_catchment_water_10d(
                    &mut w, &item.bytes, &item.sha256, item.colour, item.lod_level,
                ) {
                    Ok(true) => {
                        if !evicted_for_sync.iter().any(|id| id == &item.id) {
                            evicted_for_sync.push(item.id.clone());
                        }
                        false
                    }
                    Ok(false) => true,
                    Err(e) => { web_sys::console::warn_1(&e); true }
                }
            });
            for item in &slot_payloads {
                if super::super::world_grid::gpu_types::arm_plenum_holo_from_10d_if_present(
                    &mut w.portal, &item.bytes,
                ) {
                    break;
                }
            }
            let slot_upload_result = {
                let w_ref = &mut *w;
                super::slot_sync::sync_batch_slots(
                    &mut w_ref.portal, &w_ref.scene.assets, &evicted_for_sync, &slot_payloads, rt.ledger.budget.max_bytes,
                )
            }
            .map_err(err);
            match slot_upload_result {
                Ok(upload_receipt) => {
                    w.upload = upload_receipt.clone();
                            w.receipt["upload"] = upload_receipt.clone();
                            let mounted_part_ids: BTreeSet<String> = upload_receipt
                                .get("parts")
                                .and_then(Value::as_array)
                                .map(|parts| {
                                    parts
                                        .iter()
                                        .filter_map(|p| {
                                            p.get("id")
                                                .and_then(Value::as_str)
                                                .map(ToString::to_string)
                                        })
                                        .collect()
                                })
                                .unwrap_or_default();

                            for id in &plan.ordered_ids {
                                if let Some(meta) = plan.meta_map.get(id) {
                                    if let Some(existing) =
                                        w.scene.assets.iter_mut().find(|a| &a.id == id)
                                    {
                                        existing.url = meta.url.clone();
                                        existing.sha256 = meta.sha256.clone();
                                        existing.colour = meta.colour;
                                    } else if id.ends_with("#lod2") {
                                        w.scene.assets.push(Asset {
                                            id: id.clone(),
                                            url: meta.url.clone(),
                                            colour: meta.colour,
                                            sha256: meta.sha256.clone(),
                                            placements: Vec::new(),
                                        });
                                    }
                                }
                            }

                            for sp in &snap.catalog_species {
                                if !sp.kingdom.eq_ignore_ascii_case("flora") {
                                    continue;
                                }
                                let Some(all_ps) = rt.species_placements.get(&sp.slug) else {
                                    continue;
                                };
                                let far_id = format!("{}#lod2", sp.slug);
                                let both_mounted = mounted_part_ids.contains(&sp.slug)
                                    && mounted_part_ids.contains(&far_id);
                                if let (true, Some((near_ps, far_ps))) = (
                                    both_mounted,
                                    plan.tick_ring_partitions.get(&sp.slug),
                                ) {
                                    if let Some(near_a) = w.scene.assets.iter_mut().find(|a| a.id == sp.slug) {
                                        near_a.placements = near_ps.clone();
                                    }
                                    if let Some(far_a) = w.scene.assets.iter_mut().find(|a| a.id == far_id) {
                                        far_a.placements = far_ps.clone();
                                    }
                                    let _ = super::slot_sync::with_slot_tracker_mut(|tracker| {
                                        let _ = tracker.set_instances(&mut w.portal, &sp.slug, near_ps);
                                        tracker.set_instances(&mut w.portal, &far_id, far_ps)
                                    });
                                } else {
                                    let mut near_changed = false;
                                    if let Some(near_a) = w.scene.assets.iter_mut().find(|a| a.id == sp.slug) {
                                        if near_a.placements != *all_ps { near_a.placements = all_ps.clone(); near_changed = true; }
                                    }
                                    if near_changed {
                                        let _ = super::slot_sync::with_slot_tracker_mut(|tracker| tracker.set_instances(&mut w.portal, &sp.slug, all_ps));
                                    }
                                    let mut removed_far = false;
                                    if let Some(far_a) = w.scene.assets.iter_mut().find(|a| a.id == far_id) {
                                        if !far_a.placements.is_empty() { far_a.placements.clear(); removed_far = true; }
                                    }
                                    if removed_far || mounted_part_ids.contains(&far_id) {
                                        let _ = super::slot_sync::with_slot_tracker_mut(|tracker| tracker.remove_slot(&mut w.portal, &far_id));
                                    }
                                }
                            }
                            if super::super::world_grid::is_cotter_region_active() && (terrain_reg || !rt.initial_uploaded || !slot_payloads.is_empty()) {
                                super::super::world_grid::regional_render::reground_cotter_world_and_caches(
                                    &mut w, Some(&mut rt.species_placements), Some(&mut plan.tick_ring_partitions),
                                );
                            }

                            let scene = w.scene.clone();
                            let overlay = w.macros.clone();
                            match super::super::instances::bind_budgeted_resident(
                                &mut w.portal,
                                &scene,
                                &upload_receipt,
                                overlay.as_ref(),
                                snap.cam_target,
                                rt.instanced_draw_budget,
                            ) {
                                Ok(inst_receipt) => {
                                    let placed_now =
                                        inst_receipt["ecology_placements"].as_u64().unwrap_or(0);
                                    w.receipt["instances"] = inst_receipt;
                                    let gpu_tris = upload_receipt["total_triangles"].as_u64().unwrap_or(batch_tris);
                                    let terrain_mounted = upload_has_catchment_terrain(&upload_receipt);
                                    let confirmed_species: Vec<String> = batch_species
                                        .iter()
                                        .filter(|slug| {
                                            mounted_part_ids.contains(slug.as_str())
                                                || mounted_part_ids.contains(&format!("{slug}#lod2"))
                                        })
                                        .cloned()
                                        .collect();
                                    let now_ms = super::super::now();
                                    super::super::rdf_diagnostics::with_timeline_mut(|tl| {
                                        let prev_ids: Vec<String> =
                                            tl.assets.keys().cloned().collect();
                                        for old_id in prev_ids {
                                            if !mounted_part_ids.contains(&old_id) {
                                                let reason =
                                                    if is_legacy_replaced_by_catchment(&old_id) {
                                                        "is_legacy_replaced_by_catchment"
                                                    } else {
                                                        "evicted_by_catchment_stream"
                                                    };
                                                tl.record_evicted(
                                                    now_ms,
                                                    "catchment-swap",
                                                    &old_id,
                                                    reason,
                                                );
                                            }
                                        }
                                        for id in &mounted_part_ids {
                                            if let Some(meta) = plan.meta_map.get(id) {
                                                let inst_n = w
                                                    .scene
                                                    .assets
                                                    .iter()
                                                    .find(|a| a.id == *id)
                                                    .map(|a| a.placements.len().max(1))
                                                    .unwrap_or(1);
                                                let is_webgl2 = w.receipt["graphics_backend"]
                                                    .as_str()
                                                    .is_some_and(|b| b.eq_ignore_ascii_case("webgl2"));
                                                let is_flora = species_slug_set
                                                    .contains(id.as_str())
                                                    || super::super::rdf_diagnostics::is_flora_asset_id(
                                                        id, &meta.url,
                                                    );
                                                let shader_label = match (is_webgl2, is_flora) {
                                                    (true, true) => "glsl_es300_pbr_instanced+prospect_d",
                                                    (true, false) => "glsl_es300_pbr_instanced",
                                                    (false, true) => "mesh.wgsl+prospect_d_emf_sggx",
                                                    (false, false) => "mesh.wgsl+emf_4lane",
                                                };
                                                tl.record_admitted(
                                                    now_ms,
                                                    "catchment-swap",
                                                    id,
                                                    &meta.url,
                                                    shader_label,
                                                    inst_n,
                                                    None,
                                                    None,
                                                );
                                            }
                                        }
                                    });
                                    super::super::rdf_diagnostics::publish_dom_n3(now_ms);
                                    if terrain_mounted || terrain_reg {
                                        if let Some(ewm) = w.ewm.as_mut() { ewm.enhancement_pending = false; }
                                        let center_xz = [w.camera.target[0] as f32, w.camera.target[2] as f32];
                                        let water_y = w.scene.water.as_ref().and_then(|wt| wt.positions.get(1).copied()).unwrap_or(0.94);
                                        super::super::terrain_grid::sync_portal_biome_grass_from_active_terrain(
                                            &mut w.portal, center_xz, water_y,
                                        );
                                    }

                                    rt.ledger = plan.next_ledger;
                                    let prev_tex_set: BTreeSet<String> = rt
                                        .asset_texture_shas
                                        .values()
                                        .flat_map(|v| v.iter().cloned())
                                        .collect();
                                    let mut evicted_tex_shas =
                                        selection::evict_far_ring_asset_textures(
                                            &mut w.portal,
                                            &plan.evicted_ids,
                                            &plan.admitted_ids,
                                            &mut rt.asset_texture_shas,
                                        );
                                    for (asset_id, tex_hexes) in batch_tex {
                                        rt.asset_texture_shas.insert(asset_id, tex_hexes);
                                    }
                                    let next_tex_set: BTreeSet<String> = rt
                                        .asset_texture_shas
                                        .values()
                                        .flat_map(|v| v.iter().cloned())
                                        .collect();
                                    let downgraded_tex_shas: Vec<String> = prev_tex_set
                                        .into_iter()
                                        .filter(|sha| {
                                            !next_tex_set.contains(sha)
                                                && !evicted_tex_shas.contains(sha)
                                        })
                                        .collect();
                                    if !downgraded_tex_shas.is_empty() {
                                        selection::evict_unloaded_textures(
                                            &mut w.portal,
                                            &downgraded_tex_shas,
                                        );
                                        evicted_tex_shas.extend(downgraded_tex_shas);
                                    }
                                    for ev_hex in &evicted_tex_shas {
                                        if ev_hex.len() == 64 {
                                            let mut raw_digest = [0u8; 32];
                                            let mut ok = true;
                                            for i in 0..32 {
                                                if let Ok(b) =
                                                    u8::from_str_radix(&ev_hex[i * 2..i * 2 + 2], 16)
                                                {
                                                    raw_digest[i] = b;
                                                } else {
                                                    ok = false;
                                                    break;
                                                }
                                            }
                                            if ok {
                                                crate::runtime::textures::unmark_texture_resident(
                                                    &raw_digest,
                                                );
                                                rt.hydrated_textures
                                                    .retain(|(d, _)| d != &raw_digest);
                                            }
                                        }
                                    }

                                    for (sha_norm, byte_len) in batch_lens {
                                        let receipt = selection::AdmittedAssetReceipt::uploaded(sha_norm.clone(), byte_len);
                                        rt.admitted_receipts.insert(sha_norm.clone(), receipt);
                                        record_admitted_asset_receipt(&sha_norm, byte_len, true);
                                    }
                                    let active_shas: BTreeSet<String> = plan
                                        .ordered_ids
                                        .iter()
                                        .filter_map(|id| {
                                            plan.meta_map
                                                .get(id)
                                                .map(|m| m.sha256.trim().to_ascii_lowercase())
                                        })
                                        .collect();
                                    for id in &plan.ordered_ids {
                                        if let Some(meta) = plan.meta_map.get(id) {
                                            rt.asset_sha_by_id.insert(
                                                id.clone(),
                                                meta.sha256.trim().to_ascii_lowercase(),
                                            );
                                        }
                                    }
                                    for ev_id in &plan.evicted_ids {
                                        if let Some(old_sha) = rt.asset_sha_by_id.remove(ev_id) {
                                            if !active_shas.contains(&old_sha) {
                                                rt.admitted_receipts.remove(&old_sha);
                                                remove_admitted_receipt(&old_sha);
                                            }
                                        }
                                    }

                                    rt.initial_uploaded = true;
                                    rt.last_cam = snap.cam_target;
                                    rt.last_rhizo = snap.rhizo_active;
                                    rt.last_place = snap.place_id.clone();

                                    let total_placements: usize =
                                        rt.species_placements.values().map(Vec::len).sum();
                                    let phase_str = if terrain_mounted
                                        && !confirmed_species.is_empty()
                                    {
                                        "active"
                                    } else if terrain_mounted {
                                        "terrain-ready"
                                    } else {
                                        "first-paint"
                                    };
                                    let telemetry = EwmStreamTelemetry {
                                        active_tier: rt.tier_id.clone(),
                                        active_place: snap.place_id.clone(),
                                        streamed_species_count: confirmed_species.len(),
                                        streamed_species_slugs: confirmed_species.clone(),
                                        catchment_placements: total_placements,
                                        catchment_terrain_active: terrain_mounted,
                                        catchment_terrain_lod: if terrain_mounted {
                                            plan.terrain_lod_label.to_string()
                                        } else {
                                            "legacy".into()
                                        },
                                        resident_triangles: gpu_tris,
                                        resident_bytes: batch_bytes,
                                        budget_max_triangles: rt.ledger.budget.max_triangles,
                                        budget_max_bytes: rt.ledger.budget.max_bytes,
                                        rhizosphere_layers_mounted: batch_rhizo,
                                        streaming_phase: phase_str.into(),
                                    };
                                    let phase_note = format!(
                                        "active:species={}:terrain={terrain_mounted}:tris={gpu_tris}",
                                        confirmed_species.len()
                                    );

                                    rt.stats.total_streamed_in = rt
                                        .stats
                                        .total_streamed_in
                                        .saturating_add(plan.added_count as u64);
                                    rt.stats.total_evicted_out = rt
                                        .stats
                                        .total_evicted_out
                                        .saturating_add(plan.evicted_ids.len() as u64);
                                    rt.stats.resident_assets = rt.ledger.len();
                                    rt.stats.resident_bytes = batch_bytes;
                                    rt.stats.resident_triangles = gpu_tris;
                                    rt.stats.budget_max_bytes = rt.ledger.budget.max_bytes;
                                    rt.stats.budget_max_triangles = rt.ledger.budget.max_triangles;
                                    rt.stats.worker_active = rt.worker_pool.is_active();
                                    rt.stats.worker_scope = rt.worker_pool.scope_label();
                                    rt.stats.worker_status = rt.worker_pool.status_label().into();
                                    rt.stats.worker_transport = rt.worker_pool.transport_label();
                                    rt.stats.worker_inflight = rt.worker_pool.inflight();
                                    rt.stats.worker_completed = rt.worker_pool.completed();
                                    rt.stats.sab_transfers = rt.worker_pool.sab_transfers();
                                    rt.stats.worker_ranged_wasm_inspections = rt.worker_pool.ranged_wasm_inspections();
                                    let hmc_tel = super::hmc_chunk_streamer::with_hmc_streamer(|s| s.telemetry());
                                    rt.stats.cooked_10d_meshes = hmc_tel.cooked_10d_meshes;
                                    rt.stats.m64_cells = hmc_tel.m64_cells;
                                    rt.stats.hmc_packages_mounted = hmc_tel.hmc_packages_mounted;
                                    rt.stats.skl1_morph_slots_preserved = hmc_tel.skl1_morph_slots_preserved;
                                    rt.stats.cache_entries = rt.admitted_receipts.len();
                                    rt.stats.streaming_phase = phase_str.into();
                                    rt.stats.last_stream_note = phase_note.clone();
                                    if !plan.eviction_reason.is_empty() {
                                        rt.stats.last_eviction_reason = plan.eviction_reason.clone();
                                    }
                                    rt.stats.last_error = None;
                                    publish_stream_stats(&rt.stats);
                                    w.receipt["cooked_10d_meshes"] = json!(hmc_tel.cooked_10d_meshes);
                                    w.receipt["m64_cells"] = json!(hmc_tel.m64_cells);

                                    if !confirmed_species.is_empty() {
                                        rt.has_any_species_mounted = true;
                                    }
                                    let _ = w.canvas.set_attribute("data-streamed-species", &confirmed_species.len().to_string());
                                    let _ = w.canvas.set_attribute("data-stream-phase", phase_str);
                                    let _ = w.canvas.set_attribute("data-resident-triangles", &gpu_tris.to_string());
                                    w.receipt["catchment_stream_note"] = json!(phase_note);
                                    if super::super::world_grid::is_cotter_region_active() {
                                        super::super::world_grid::regional_render::refresh_cotter_ground_gap(&mut w);
                                    }
                                    super::super::play::update_ewm_stream_telemetry(&mut w, telemetry);
                                    let species_summary = if confirmed_species.is_empty() {
                                        format!("Loading flora · {placed_now} placements")
                                    } else {
                                        format!("{} species loaded · {placed_now} placements submitted", confirmed_species.len())
                                    };
                                    text(
                                        "native-world-status",
                                        &format!("600 m catchment · {species_summary}. Press 2 Walk, 3 Fly, R Rhizosphere X-Ray, E Inspect."),
                                    );
                                }
                                Err(e) => {
                                    let err_msg = format!("bind-err:{}", e.as_string().unwrap_or_else(|| "unknown".into()));
                                    rt.stats.last_stream_note = err_msg.clone();
                                    rt.stats.last_error = Some(err_msg);
                                    publish_stream_stats(&rt.stats);
                                    web_sys::console::warn_1(&e);
                                }
                            }
                    break;
                }
                Err(e) => {
                    let err_msg = format!("upload-err:{}", e.as_string().unwrap_or_else(|| "unknown".into()));
                    rt.stats.last_stream_note = err_msg.clone();
                    rt.stats.last_error = Some(err_msg);
                    publish_stream_stats(&rt.stats);
                    web_sys::console::warn_1(&e);
                }
            }
            break;
        }
        sleep_ms(16).await;
    }
}
