//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! First-paint EWM landscape boot loader (`load_first_paint`).

use super::super::catalog::{Catalog, CatalogEntry};
use super::super::*;
use super::cache::{
    cache_get_verified, cache_put, canonicalize_catalog_asset_path, configured_asset_cdn_origin,
    fetch_candidate_bytes, prioritize_asset_candidates, record_admitted_asset_receipt,
    sha_cache_key, stage_single_copy_10d,
};
use super::first_paint_extras::{compile_first_paint_schedule, hydrate_camp_vehicle_extras};
use super::species_lod::is_legacy_replaced_by_catchment;
use super::{family_from_magic, parse_hex48, selection};
use qualia_core_db::bundle::stream::descriptor::CandidateIdentity;
use qualia_core_db::bundle::stream::http::FallbackPolicy;
use qualia_core_db::bundle::stream::plan::EntryFamily;
use qualia_core_db::net::disclosure::NetworkDisclosureRegistry;
use qualia_core_db::net::fetch_range_wasm::FetchRangeService;

pub struct FirstPaint {
    pub uploaded: JsValue,
    pub upload_receipt: Value,
    pub asset_receipts: Vec<Value>,
    pub texture_bindings: usize,
    pub total_bytes: usize,
    pub pointer_sha256: String,
    pub overlapping: Vec<String>,
    pub infosphere: bool,
    pub catalog: Catalog,
    pub colours: Vec<(String, [f32; 4])>,
    pub selection: selection::LiveSelection,
}

pub async fn load_first_paint(
    portal: &mut QualiaPortal,
    scene: &Scene,
    camera: &crate::policy::Camera,
    catalog: Catalog,
) -> Result<FirstPaint, JsValue> {
    text("native-world-status", "Opening the streamed landscape…");
    if catalog.schema != "webizen.ewm-catalog/v1" {
        return Err(err("Unsupported EWM catalog"));
    }
    if catalog.streaming_default {
        return Err(err("EWM catalog must keep streaming.default false"));
    }
    let place = catalog.place()?;
    let _stack = super::super::ocs_frames::colocated_stack(place)?;
    let infosphere = super::super::ocs_frames::infosphere_layer(place).is_some();
    let identity = CandidateIdentity::from_parts(
        parse_hex48(&catalog.candidate.descriptor_sha384)?,
        parse_hex48(&catalog.candidate.context_sha384)?,
        catalog.candidate.generation,
        catalog.candidate.entries,
    )
    .map_err(err)?;

    let ids = catalog.first_paint.clone();
    let declared_bytes = catalog.declared_bytes;
    if declared_bytes == 0 || declared_bytes > 17 * 1024 * 1024 {
        return Err(err("EWM first-paint byte budget refused"));
    }

    let pose = super::super::gis_join::camera_pose(camera.target, camera.yaw, camera.pitch);
    let overlapping: Vec<String> = super::super::gis_join::overlapping_entries(
        &catalog.entries,
        &pose,
        super::super::gis_join::DEFAULT_RADIUS_M,
    )
    .into_iter()
    .map(|e| e.scene_id.clone())
    .collect();
    let mut selection = selection::live_selection_from_catalog(
        &catalog,
        camera.target,
        camera.yaw,
        camera.pitch,
    );
    let colours: Vec<(String, [f32; 4])> = scene
        .assets
        .iter()
        .map(|a| (a.id.clone(), a.colour))
        .collect();
    let pointer_sha256 = catalog.join.engine.clone();

    let allowlist = super::super::admission::default_allowlist();
    let mut selected: Vec<CatalogEntry> = Vec::new();
    for id in &ids {
        // Never flash legacy cauliflower-blob trees on first paint; real intenteco species stream immediately.
        if is_legacy_replaced_by_catchment(id.as_str()) && id != "habitat-terrain" {
            continue;
        }
        let row = catalog
            .entry(id)
            .cloned()
            .ok_or_else(|| err(format!("First-paint id missing from catalog: {id}")))?;
        let url = row.url.as_str();
        if !super::super::admission::is_allowed_asset_url(url, &allowlist) {
            return Err(err(format!("First-paint url rejected by origins allowlist: {url}")));
        }
        selected.push(row);
    }
    let declared_tri: u64 = selected.iter().map(|r| r.triangles).sum();
    let declared_vtx: u64 = selected.iter().map(|r| r.vertices).sum();
    compile_first_paint_schedule(identity, &selected, &catalog)?;

    let controller = web_sys::AbortController::new()?;
    let assets = js_sys::Array::new();
    let mut fp_slots: Vec<(String, String, Vec<u8>, [f32; 4])> = Vec::with_capacity(selected.len());
    let mut total_bytes = 0usize;
    let mut texture_bindings = 0usize;
    let mut material_registry = Vec::new();
    let mut asset_receipts = Vec::new();
    super::super::rdf_diagnostics::install_download_indicator_hud();
    super::super::rdf_diagnostics::with_timeline_mut(|tl| {
        tl.set_expected_total(selected.len());
    });
    const FIRST_PAINT_BATCH_SIZE: usize = 8;
    let mut processed = 0usize;
    for chunk in selected.chunks(FIRST_PAINT_BATCH_SIZE) {
        let promises = js_sys::Array::new();
        let slots: Vec<Rc<RefCell<Option<Result<(Vec<u8>, bool), JsValue>>>>> = chunk
            .iter()
            .map(|row| {
                super::super::rdf_diagnostics::with_timeline_mut(|tl| {
                    tl.record_transfer_downloading(&row.scene_id, &row.url);
                });
                let slot = Rc::new(RefCell::new(None));
                let slot_clone = slot.clone();
                let canonical_url = canonicalize_catalog_asset_path(row.url.as_str());
                let want = row.sha256.clone();
                let row_id = row.scene_id.clone();
                let row_bytes = row.bytes;
                let allow = allowlist.clone();
                let sig = controller.signal();
                let p = wasm_bindgen_futures::future_to_promise(async move {
                    let url = canonical_url.as_str();
                    let limit = 64 * 1024 * 1024;
                    let res = if let Some(cached) = cache_get_verified(url, &want).await {
                        Ok((cached, true))
                    } else if url.starts_with('/') && super::super::is_local_dev_host() {
                        let lf = FetchRangeService::new(NetworkDisclosureRegistry::new());
                        let local_attempt = match lf.authorize(url).map_err(err) {
                            Ok(()) => {
                                if row_bytes > 0 {
                                    match lf
                                        .get_range(
                                            url,
                                            0,
                                            row_bytes - 1,
                                            FallbackPolicy::FORBIDDEN,
                                            None,
                                            limit,
                                            Some(&sig),
                                        )
                                        .await
                                    {
                                        Ok(body) => Ok(body),
                                        Err(_) => lf
                                            .get_whole_entry(url, limit, None, Some(&sig))
                                            .await
                                            .map_err(err),
                                    }
                                } else {
                                    lf.get_whole_entry(url, limit, None, Some(&sig))
                                        .await
                                        .map_err(err)
                                }
                            }
                            Err(e) => Err(e),
                        };
                        match local_attempt {
                            Ok(body) => Ok((body, false)),
                            Err(local_err) => {
                                let cands =
                                    super::super::admission::resolve_asset_candidates(url, &want, &allow)
                                        .unwrap_or_default();
                                let mut fetched_body = None;
                                let mut last_err = local_err;
                                for cand in cands {
                                    if cand == url {
                                        continue;
                                    }
                                    match fetch_candidate_bytes(&cand, limit, Some(&sig)).await {
                                        Ok(body) => {
                                            fetched_body = Some(body);
                                            break;
                                        }
                                        Err(e) => last_err = e,
                                    }
                                }
                                fetched_body.map(|b| (b, false)).ok_or(last_err)
                            }
                        }
                    } else if url.starts_with('/') {
                        let raw_cands =
                            super::super::admission::resolve_asset_candidates(url, &want, &allow)
                                .unwrap_or_else(|_| vec![url.to_string()]);
                        let cdn_override = configured_asset_cdn_origin();
                        let cands = prioritize_asset_candidates(
                            url,
                            raw_cands,
                            cdn_override.as_deref(),
                            false,
                        );
                        let mut fetched_body = None;
                        let mut last_err = err(format!("Could not stream first-paint asset {row_id}"));
                        for cand in cands {
                            match fetch_candidate_bytes(&cand, limit, Some(&sig)).await {
                                Ok(body) => {
                                    fetched_body = Some(body);
                                    break;
                                }
                                Err(e) => last_err = e,
                            }
                        }
                        fetched_body.map(|b| (b, false)).ok_or(last_err)
                    } else {
                        fetch_candidate_bytes(url, limit, Some(&sig))
                            .await
                            .map(|b| (b, false))
                    };
                    *slot_clone.borrow_mut() = Some(res);
                    Ok(JsValue::UNDEFINED)
                });
                promises.push(&p);
                slot
            })
            .collect();
        super::super::rdf_diagnostics::update_download_indicator_dom();
        let _ = JsFuture::from(js_sys::Promise::all(&promises)).await;
        for (row, slot) in chunk.iter().zip(slots.into_iter()) {
            processed += 1;
            text(
                "native-world-status",
                &format!(
                    "Opening the streamed landscape — {} of {}",
                    processed,
                    selected.len()
                ),
            );
            let canonical_url = canonicalize_catalog_asset_path(row.url.as_str());
            let url = canonical_url.as_str();
            let want = row.sha256.as_str();
            let (raw, from_cache) = match slot
                .borrow_mut()
                .take()
                .unwrap_or_else(|| Err(err("First-paint fetch batch dropped result")))
            {
                Ok(v) => v,
                Err(e) => {
                    controller.abort();
                    return Err(e);
                }
            };
        total_bytes += raw.len();
        if total_bytes as u64 > declared_bytes + 64 * 1024 {
            controller.abort();
            return Err(err("Streamed first-paint exceeds declared subset"));
        }
        if hash(&raw) != want {
            controller.abort();
            return Err(err(format!("Asset digest mismatch: {}", row.scene_id)));
        }
        let family = family_from_magic(&raw)?;
        if family != EntryFamily::TenD {
            controller.abort();
            return Err(err("Family mismatch on admit"));
        }
        let id = row.scene_id.as_str();
        super::super::admission::check(id, &raw)?;
        super::super::rdf_diagnostics::with_timeline_mut(|tl| {
            let src = if from_cache {
                "cache"
            } else if super::super::is_local_dev_host() {
                "local"
            } else if configured_asset_cdn_origin().is_some() {
                "r2-cdn"
            } else {
                "github-raw"
            };
            tl.record_transfer_verified(id, url, src, raw.len());
        });
        super::super::rdf_diagnostics::update_download_indicator_dom();
        let sha_key_url = sha_cache_key(want);
        record_admitted_asset_receipt(want, raw.len(), true);
        if !is_legacy_replaced_by_catchment(id) {
            stage_single_copy_10d(want, raw.clone());
        }
        if !from_cache {
            let cache_url = url.to_string();
            let cache_bytes = raw.clone();
            wasm_bindgen_futures::spawn_local(async move {
                cache_put(&cache_url, &cache_bytes).await;
                cache_put(&sha_key_url, &cache_bytes).await;
            });
        }
        texture_bindings +=
            super::super::textures::verify_asset(id, &raw, &scene.textures, &mut material_registry)?;
        let colour = scene
            .assets
            .iter()
            .find(|a| a.id == id)
            .map(|a| a.colour)
            .unwrap_or([0.55, 0.6, 0.45, 1.0]);
        let obj = js_sys::Object::new();
        js_sys::Reflect::set(
            &obj,
            &"bytes".into(),
            &js_sys::Uint8Array::from(raw.as_slice()),
        )?;
        js_sys::Reflect::set(&obj, &"id".into(), &id.into())?;
        for (name, value) in ["r", "g", "b", "a"].iter().zip(colour) {
            js_sys::Reflect::set(&obj, &(*name).into(), &JsValue::from_f64(value as f64))?;
        }
            fp_slots.push((id.to_string(), want.to_string(), raw, colour));
            assets.push(&obj);
            asset_receipts.push(json!({"id":id,"sha256":want,"streamed":true}));
            super::sleep_ms(2).await;
        }
    }
    let mut refused_count = 0u64;
    let mut fp_terrain_registered = false;
    super::slot_sync::with_slot_tracker_mut(|tracker| {
        for (id, sha, raw, colour) in &fp_slots {
            if id.contains("terrain") {
                super::super::register_terrain_height_grid_from_10d(raw);
                fp_terrain_registered = true;
            }
            let placements = scene
                .assets
                .iter()
                .find(|a| a.id == *id)
                .map(|a| a.placements.as_slice())
                .unwrap_or(&[]);
            if let Err(reason) = tracker.upsert_slot(portal, id, raw, sha, *colour, 0, placements) {
                refused_count = refused_count.saturating_add(1);
                web_sys::console::warn_1(
                    &format!("[webizen::first-paint] slot upload refused for {id}: {reason}").into(),
                );
            }
        }
    });
    if fp_terrain_registered {
        super::super::terrain_grid::sync_portal_biome_grass_from_active_terrain(
            portal,
            [0.0, 0.0],
            0.94,
        );
    }
    let pipe_js = portal.shader_pipeline_receipt();
    let material_pipeline = js_sys::JSON::stringify(&pipe_js)
        .ok()
        .and_then(|s| s.as_string())
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .map(|v| v["backend"].as_str() == Some("webgpu") || refused_count == 0)
        .unwrap_or(refused_count == 0);
    let mut upload_receipt = super::slot_sync::with_slot_tracker_mut(|tracker| {
        tracker.build_receipt_value(portal, refused_count, material_pipeline)
    });
    let mut uploaded = js_sys::JSON::parse(&upload_receipt.to_string())?;
    let authored_triangles = upload_receipt["total_triangles"].as_u64().unwrap_or(0);
    let organs_loaded = upload_receipt["organs_loaded"].as_u64().unwrap_or(0);
    let organs_refused = upload_receipt["organs_refused"].as_u64().unwrap_or(0);
    if authored_triangles != declared_tri {
        return Err(err(format!(
            "Native GPU subset triangle total differs from declared first-paint ({authored_triangles} vs {declared_tri}; organs_loaded={organs_loaded} organs_refused={organs_refused})"
        )));
    }
    let got_vtx = upload_receipt["total_vertices"].as_u64().unwrap_or(0);
    if got_vtx != 0 && declared_vtx != 0 && got_vtx != declared_vtx {
        return Err(err(format!(
            "Native GPU subset vertex total differs from declared first-paint ({got_vtx} vs {declared_vtx})"
        )));
    }

    hydrate_camp_vehicle_extras(
        portal,
        scene,
        &catalog,
        &allowlist,
        &assets,
        &mut material_registry,
        &mut total_bytes,
        &mut asset_receipts,
        &mut selection,
        &mut uploaded,
        &mut upload_receipt,
    )
    .await;

    Ok(FirstPaint {
        uploaded,
        upload_receipt,
        asset_receipts,
        texture_bindings,
        total_bytes,
        pointer_sha256,
        overlapping,
        infosphere,
        catalog,
        colours,
        selection,
    })
}
