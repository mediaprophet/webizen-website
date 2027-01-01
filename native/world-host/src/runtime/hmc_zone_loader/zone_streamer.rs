// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Progressive `.hmc` zone streamer task driven by manifest / DOM zone metadata.

use super::entity_mount::{
    fetch_and_mount_hmc_entity_batched, fetch_and_mount_hmc_zone,
};
use super::policy::{cached_hmc_package, HmcFetchPolicy};
use super::types::{placement_from_zone_record, ZoneManifest, ZonePlacementRecord};
use crate::runtime::dynamic_world::DynamicWorldHost;
use crate::runtime::instances::Placement;
use crate::runtime::instruments::civics_kit_hud::{current_epoch, EVENT_EPOCH_SELECT};
use crate::runtime::locomotion::{current_regime, terrain_height_at};
use crate::runtime::ocs_frames::ScaleRegime;
use crate::runtime::proximity_scheduler::{
    current_activity_snapshot, hmc_kit_horizon_m, ActivityPhase,
};
use crate::runtime::stream::selection::{select_lod_for_distance, LodLevel};
use crate::runtime::stream::{request_coalesced_force_tick, upload_has_catchment_terrain};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

const CG_TERRACE_ANCHOR_X: f64 = 52.0;
const CG_TERRACE_ANCHOR_Z: f64 = 148.0;

/// Place a [`ZonePlacementRecord`] directly in canonical world-frame ENU coordinates,
/// projecting WGS84 coordinates relative to the active region datum when present,
/// and sample ground elevation via [`terrain_height_at`].
fn place_zone_record_on_ground(rec: &ZonePlacementRecord) -> Placement {
    let (px, pz, elev_offset) = if let Some([lat, lon, elev]) = rec.wgs84 {
        let (anchor_lat, anchor_lon) = crate::runtime::world_grid::active_region_lat_lon();
        if let Some(proj) = crate::runtime::epistemic_grid::resolve_wgs84_to_local_enu(
            lat,
            lon,
            elev,
            anchor_lat,
            anchor_lon,
            crate::runtime::ocs_frames::COTTER_DATUM_ELEV_AHD_M,
        ) {
            (proj[0] + rec.position[0], proj[2] + rec.position[2], rec.position[1])
        } else {
            (rec.position[0], rec.position[2], rec.position[1])
        }
    } else {
        (rec.position[0], rec.position[2], rec.position[1])
    };
    let ground = terrain_height_at(px, pz);
    let mut mapped = rec.clone();
    mapped.position = [px, ground + elev_offset, pz];
    placement_from_zone_record(&mapped)
}

async fn sleep_zone_ms(ms: i32) {
    let p = js_sys::Promise::new(&mut |resolve, _reject| {
        if let Some(win) = web_sys::window() {
            let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
        } else {
            let _ = resolve.call0(&wasm_bindgen::JsValue::NULL);
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(p).await;
}

/// Progressively byte-range `/poiesis/community-grounds-kit/dist/zones/community-grounds.hmc`
/// and active-epoch `/poiesis/<slug>/dist/<slug>.hmc` / `/intenteco/<slug>/dist/<slug>.hmc`
/// leaf bundles onto the downstream Cotter River terrace inside the unified 600 m world.
pub(in crate::runtime) fn spawn_community_grounds_hmc_streamer(state: crate::runtime::Shared) {
    use wasm_bindgen::JsCast;

    let host_slot = Rc::new(RefCell::new(DynamicWorldHost::new()));
    let epoch_dirty = Rc::new(RefCell::new(true));

    if let Some(win) = web_sys::window() {
        let dirty_flag = epoch_dirty.clone();
        let _ = crate::runtime::event(win.unchecked_ref(), EVENT_EPOCH_SELECT, move |_| {
            *dirty_flag.borrow_mut() = true;
        });
    }

    wasm_bindgen_futures::spawn_local(async move {
        let zone_url = crate::runtime::doc()
            .get_element_by_id("native-world")
            .and_then(|el| el.get_attribute("data-hmc-zone"))
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                "/poiesis/community-grounds-kit/dist/zones/community-grounds.hmc".to_string()
            });

        let mut loaded_manifest: Option<ZoneManifest> = None;
        let mut mounted_slugs: Vec<String> = Vec::new();
        let mut kit_lods: BTreeMap<String, LodLevel> = BTreeMap::new();
        let mut last_applied_epoch = String::new();
        let mut last_hmc_phase: Option<ActivityPhase> = None;
        let mut last_cam_anchor = [f64::MAX; 2];
        let mut last_wave_tick_ms: f64 = 0.0;
        let mut terrain_wait_ticks: u32 = 0;

        loop {
            if current_regime() != ScaleRegime::LocalEnu {
                sleep_zone_ms(500).await;
                continue;
            }
            let (
                first_paint_ready,
                has_catchment_terrain,
                has_streamed_species,
                cam_near,
                cam_xz,
                active_tier,
                budget_max_tex,
                budget_max_render,
            ) = state
                .try_borrow()
                .ok()
                .map(|w| {
                    let uploaded = w.upload["uploaded"].as_bool() == Some(true)
                        || w.upload["assets_loaded"].as_u64().unwrap_or(0) > 0;
                    let busy = w
                        .ewm
                        .as_ref()
                        .map(|e| e.busy.load(std::sync::atomic::Ordering::SeqCst))
                        .unwrap_or(false);
                    let has_terrain = upload_has_catchment_terrain(&w.upload);
                    let sp_loaded = w.receipt["ewm_stream"]["streamed_species_count"]
                        .as_u64()
                        .unwrap_or(0)
                        > 0;
                    let cx = w.camera.target[0] as f64;
                    let cz = w.camera.target[2] as f64;
                    let dx = cx - CG_TERRACE_ANCHOR_X;
                    let dz = cz - CG_TERRACE_ANCHOR_Z;
                    let tier = w.receipt["graphics"]["device_tier"]
                        .as_str()
                        .or_else(|| w.receipt["device_tier"].as_str())
                        .unwrap_or("tier-a")
                        .to_string();
                    let max_tex = w.receipt["tier_budget"]["max_texture_dim"]
                        .as_u64()
                        .unwrap_or(1024) as u32;
                    let max_ren = w.receipt["tier_budget"]["max_render_dim"]
                        .as_u64()
                        .unwrap_or(1600) as u32;
                    (
                        uploaded && !busy,
                        has_terrain,
                        sp_loaded,
                        (dx * dx + dz * dz).sqrt() <= 245.0,
                        [cx, cz],
                        tier,
                        max_tex,
                        max_ren,
                    )
                })
                .unwrap_or((
                    false,
                    false,
                    false,
                    false,
                    [0.0, 0.0],
                    "tier-b".to_string(),
                    1024,
                    1600,
                ));

            if super::super::world_grid::active_region_id().is_empty() {
                sleep_zone_ms(480).await;
                continue;
            }
            if !first_paint_ready {
                sleep_zone_ms(180).await;
                continue;
            }
            if loaded_manifest.is_none()
                && (!has_catchment_terrain || !has_streamed_species)
                && terrain_wait_ticks < 24
            {
                terrain_wait_ticks += 1;
                sleep_zone_ms(180).await;
                continue;
            }
            if !cam_near && loaded_manifest.is_none() {
                sleep_zone_ms(500).await;
                continue;
            }

            if loaded_manifest.is_none() {
                match fetch_and_mount_hmc_zone(
                    "community-grounds-zone",
                    "community-grounds",
                    &zone_url,
                    &state,
                    &host_slot,
                )
                .await
                {
                    Ok((_pkg, manifest)) => {
                        for rec in &manifest.placements {
                            if let (Some(fy), Some(ty)) = (rec.valid_from_year, rec.valid_to_year) {
                                crate::runtime::instances::register_placement_epoch(&rec.id, fy, ty);
                            }
                            let mapped_ex = place_zone_record_on_ground(rec);
                            let derived_wgs84 = rec.wgs84.or_else(|| {
                                let (anchor_lat, anchor_lon) =
                                    crate::runtime::world_grid::active_region_lat_lon();
                                let anchor = crate::runtime::epistemic_grid::OcsGridAnchor::new(
                                    anchor_lat,
                                    anchor_lon,
                                    crate::runtime::ocs_frames::COTTER_DATUM_ELEV_AHD_M,
                                    18,
                                );
                                let (lat, lon) = anchor.local_xz_to_wgs84(
                                    mapped_ex.translation[0],
                                    mapped_ex.translation[2],
                                );
                                Some([
                                    lat,
                                    lon,
                                    crate::runtime::ocs_frames::COTTER_DATUM_ELEV_AHD_M
                                        + mapped_ex.translation[1],
                                ])
                            });
                            crate::runtime::epistemic_grid::register_placement_semantics(
                                crate::runtime::epistemic_grid::PlacementSemanticRecord {
                                    placement_id: rec.id.clone(),
                                    epistemic_class: rec.epistemic_class,
                                    scenario_branch: rec.scenario_branch,
                                    valid_from_year: rec.valid_from_year,
                                    valid_to_year: rec.valid_to_year,
                                    wgs84: derived_wgs84,
                                    ocs_frame_id: rec.ocs_frame_id.clone(),
                                    parent_socket: None,
                                },
                            );
                            if rec.hmc_url.starts_with("/poiesis/") {
                                let radius_m = (rec.scale * 2.0).clamp(1.2, 12.0);
                                crate::runtime::epistemic_grid::register_exclusion_zone(
                                    crate::runtime::epistemic_grid::ExclusionZone::Circle {
                                        cx: mapped_ex.translation[0],
                                        cz: mapped_ex.translation[2],
                                        radius_m,
                                        label: rec.id.clone(),
                                    },
                                );
                            }
                        }
                        if let Ok(mut w) = state.try_borrow_mut() {
                            for rec in &manifest.placements {
                                if !rec.hmc_url.starts_with("/intenteco/")
                                    || rec.epoch_viewport != "all"
                                {
                                    continue;
                                }
                                let mapped = place_zone_record_on_ground(rec);
                                if let Some(sp_asset) =
                                    w.scene.assets.iter_mut().find(|a| a.id == rec.slug)
                                {
                                    if !sp_asset.placements.iter().any(|p| p.id == mapped.id) {
                                        sp_asset.placements.push(mapped);
                                    }
                                }
                            }
                            w.receipt["hmc_zone_streamed"] = serde_json::json!({
                                "id": manifest.id,
                                "url": zone_url,
                                "placements": manifest.placements.len(),
                                "epochs": manifest.epochs,
                            });
                        }
                        loaded_manifest = Some(manifest);
                        crate::runtime::stream::with_hmc_streamer_mut(|s| {
                            s.record_hmc_package_mounted();
                        });
                        *epoch_dirty.borrow_mut() = true;
                    }
                    Err(_) => {
                        sleep_zone_ms(2000).await;
                        continue;
                    }
                }
            }

            let cur_epoch = current_epoch().as_slug().to_string();
            let dirty = {
                let mut d = epoch_dirty.borrow_mut();
                let v = *d;
                *d = false;
                v
            };

            let act = current_activity_snapshot();
            let tier_hmc_cap_m = if budget_max_render <= 512 {
                48.0
            } else if budget_max_tex <= 512 {
                75.0
            } else if !active_tier.eq_ignore_ascii_case("tier-a") {
                115.0
            } else {
                245.0
            };
            let hmc_horizon_m = hmc_kit_horizon_m(&act.policy, act.phase).min(tier_hmc_cap_m);
            let moved_18m =
                (cam_xz[0] - last_cam_anchor[0]).hypot(cam_xz[1] - last_cam_anchor[1]) >= 18.0;
            let phase_woke = last_hmc_phase != Some(act.phase);

            if (dirty || cur_epoch != last_applied_epoch || phase_woke || moved_18m) && cam_near {
                if let Some(ref manifest) = loaded_manifest {
                    let (live_year, live_branch) = crate::runtime::plenum_world::with_live_plenum_world(|p| {
                        (p.clock.valid_year, p.clock.scenario_branch)
                    });
                    let active_recs = manifest.placements_for_epoch(&cur_epoch);
                    let mut by_slug: BTreeMap<String, (String, Vec<Placement>)> = BTreeMap::new();
                    for rec in active_recs {
                        if !crate::runtime::epistemic_grid::is_placement_epistemically_visible(
                            &rec.id,
                            Some(live_year),
                            live_branch,
                        ) {
                            continue;
                        }
                        let is_merged_riparian = rec.hmc_url.starts_with("/intenteco/")
                            && rec.epoch_viewport == "all"
                            && state
                                .try_borrow()
                                .ok()
                                .is_some_and(|w| w.scene.assets.iter().any(|a| a.id == rec.slug));
                        if is_merged_riparian
                            || (!rec.hmc_url.starts_with("/poiesis/")
                                && !rec.hmc_url.starts_with("/intenteco/"))
                        {
                            continue;
                        }
                        let mapped = place_zone_record_on_ground(rec);
                        let d = (mapped.translation[0] - cam_xz[0])
                            .hypot(mapped.translation[2] - cam_xz[1]);
                        let already_mounted = mounted_slugs.iter().any(|s| s == &rec.slug);
                        if d <= hmc_horizon_m || (already_mounted && d <= 245.0) {
                            let entry = by_slug
                                .entry(rec.slug.clone())
                                .or_insert_with(|| (rec.hmc_url.clone(), Vec::new()));
                            entry.1.push(mapped);
                        }
                    }

                    let mut wave_mutated = false;

                    if let Ok(mut w) = state.try_borrow_mut() {
                        for old_slug in &mounted_slugs {
                            if !by_slug.contains_key(old_slug) {
                                let asset_id = format!("cg-kit-{old_slug}");
                                if let Some(a) = w.scene.assets.iter_mut().find(|a| a.id == asset_id)
                                {
                                    if !a.placements.is_empty() {
                                        let prev_ids: Vec<String> =
                                            a.placements.iter().map(|p| p.id.clone()).collect();
                                        for pid in prev_ids {
                                            let _ = crate::runtime::hmc_physics::remove_live_hmc_collider(&pid);
                                        }
                                        a.placements.clear();
                                        wave_mutated = true;
                                    }
                                }
                            }
                        }
                    }

                    let mut ordered_kits: Vec<(f64, String, String, Vec<Placement>)> = by_slug
                        .into_iter()
                        .map(|(slug, (hmc_url, placements))| {
                            let min_d = placements
                                .iter()
                                .map(|p| {
                                    (p.translation[0] - cam_xz[0])
                                        .hypot(p.translation[2] - cam_xz[1])
                                })
                                .fold(f64::INFINITY, f64::min);
                            (min_d, slug, hmc_url, placements)
                        })
                        .collect();
                    ordered_kits.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

                    for (dist_m, slug, hmc_url, placements) in ordered_kits {
                        let asset_id = format!("cg-kit-{slug}");
                        let prev_lod = kit_lods.get(&slug).copied();
                        let mut policy =
                            HmcFetchPolicy::for_runtime_view(&active_tier, dist_m as f32, prev_lod);
                        policy.max_texture_dim = policy.max_texture_dim.min(budget_max_tex);
                        let was_admitted = cached_hmc_package(&hmc_url).is_some_and(|c| {
                            c.admitted_receipt.is_some()
                                && (c.selected_lod.is_none()
                                    || c.selected_lod
                                        == Some(select_lod_for_distance(
                                            dist_m as f32,
                                            prev_lod,
                                            &active_tier,
                                            false,
                                        )))
                        });
                        if !mounted_slugs.iter().any(|s| s == &slug) {
                            mounted_slugs.push(slug.clone());
                        }
                        if let Ok((pkg, changed)) = fetch_and_mount_hmc_entity_batched(
                            "community-grounds-zone",
                            &asset_id,
                            &hmc_url,
                            placements,
                            [0.76, 0.72, 0.62, 1.0],
                            &policy,
                            false,
                            &state,
                            &host_slot,
                        )
                        .await
                        {
                            if let Some(sel_lod) = pkg.selected_lod {
                                kit_lods.insert(slug.clone(), sel_lod);
                            }
                            if pkg.transferred_bytes > 0 {
                                crate::runtime::stream::with_hmc_streamer_mut(|s| {
                                    s.record_hmc_package_mounted();
                                });
                                if let Ok(mut w) = state.try_borrow_mut() {
                                    w.receipt["hmc_zone_loader"]["packages"][&slug] =
                                        serde_json::json!({
                                            "transferred_bytes": pkg.transferred_bytes,
                                            "total_bundle_bytes": pkg.total_bundle_bytes,
                                        });
                                }
                            }
                            if changed {
                                wave_mutated = true;
                            }
                        }
                        if !was_admitted {
                            sleep_zone_ms(8).await;
                        }
                    }

                    if wave_mutated {
                        let now_ms = crate::runtime::now();
                        let elapsed = now_ms - last_wave_tick_ms;
                        if last_wave_tick_ms > 0.0 && elapsed < 450.0 {
                            sleep_zone_ms((450.0 - elapsed).ceil() as i32).await;
                        }
                        last_wave_tick_ms = crate::runtime::now();
                        request_coalesced_force_tick();
                    }

                    last_applied_epoch = cur_epoch.clone();
                    last_hmc_phase = Some(act.phase);
                    last_cam_anchor = cam_xz;
                    if let Some(win) = web_sys::window() {
                        let status_json = serde_json::json!({
                            "active": true,
                            "zone_url": zone_url,
                            "epoch": cur_epoch,
                            "mounted_count": mounted_slugs.len(),
                        })
                        .to_string();
                        if let Ok(js_val) = js_sys::JSON::parse(&status_json) {
                            let _ = js_sys::Reflect::set(
                                &win,
                                &wasm_bindgen::JsValue::from_str("__webizenHmcZoneState"),
                                &js_val,
                            );
                        }
                    }
                }
            }

            sleep_zone_ms(480).await;
        }
    });
}
