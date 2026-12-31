// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Bounded parallel loader for non-streaming static scenes (`data-ewm-streaming="0"`,
//! e.g. `/history-beyond-the-limits`), avoiding serial HTTPS waterfalls and long main-thread stalls.

use super::super::*;
use super::vibe_resolve::scene_asset_object;

const STATIC_FETCH_BATCH_SIZE: usize = 8;

pub(super) struct StaticSceneLoadResult {
    pub(super) uploaded: JsValue,
    pub(super) upload_receipt: Value,
    pub(super) asset_receipts: Vec<Value>,
    pub(super) texture_bindings: usize,
    pub(super) total_bytes: usize,
    pub(super) regional_assets: js_sys::Array,
}

async fn fetch_asset_batch(
    batch: &[(String, String, String)],
) -> Vec<Result<Vec<u8>, JsValue>> {
    let promises = js_sys::Array::new();
    let slots: Vec<Rc<RefCell<Option<Result<Vec<u8>, JsValue>>>>> = batch
        .iter()
        .map(|(_, url, _)| {
            let slot = Rc::new(RefCell::new(None));
            let slot_clone = slot.clone();
            let fetch_url = url.clone();
            let p = wasm_bindgen_futures::future_to_promise(async move {
                let res = bytes(&fetch_url, 64 * 1024 * 1024).await;
                *slot_clone.borrow_mut() = Some(res);
                Ok(JsValue::UNDEFINED)
            });
            promises.push(&p);
            slot
        })
        .collect();
    let _ = JsFuture::from(js_sys::Promise::all(&promises)).await;
    slots
        .into_iter()
        .map(|slot| {
            slot.borrow_mut()
                .take()
                .unwrap_or_else(|| Err(err("Static asset fetch batch dropped result")))
        })
        .collect()
}

pub(super) async fn load_static_scene_assets(
    portal: &mut QualiaPortal,
    scene: &Scene,
) -> Result<StaticSceneLoadResult, JsValue> {
    let assets = js_sys::Array::new();
    let mut texture_bindings = 0usize;
    let mut material_registry = Vec::new();
    let mut asset_receipts = Vec::new();
    let mut total_bytes = 0usize;
    let mut refused_count = 0u64;
    let total_count = scene.assets.len();

    for (chunk_idx, chunk) in scene.assets.chunks(STATIC_FETCH_BATCH_SIZE).enumerate() {
        let base_idx = chunk_idx * STATIC_FETCH_BATCH_SIZE;
        let end_idx = (base_idx + chunk.len()).min(total_count);
        text(
            "native-world-status",
            &format!("Opening the landscape — {end_idx} of {total_count}"),
        );
        let specs: Vec<(String, String, String)> = chunk
            .iter()
            .map(|a| (a.id.clone(), a.url.clone(), a.sha256.clone()))
            .collect();
        let results = fetch_asset_batch(&specs).await;
        for (a, fetch_res) in chunk.iter().zip(results.into_iter()) {
            let raw = match fetch_res {
                Ok(raw) => raw,
                Err(_) if super::super::celestial_bodies::is_celestial_mesh_id(&a.id) => continue,
                Err(e) => return Err(e),
            };
            total_bytes += raw.len();
            if total_bytes > 256 * 1024 * 1024 {
                return Err(err("Native world exceeds its asset byte budget"));
            }
            if hash(&raw) != a.sha256 {
                if super::super::celestial_bodies::is_celestial_mesh_id(&a.id) {
                    continue;
                }
                return Err(err(format!("Asset digest mismatch: {}", a.id)));
            }
            super::super::admission::check(&a.id, &raw)?;
            if a.id.contains("terrain") {
                super::super::register_terrain_height_grid_from_10d(&raw);
                super::super::terrain_grid::sync_portal_biome_grass_from_active_terrain(
                    portal,
                    [0.0, 0.0],
                    0.94,
                );
            }
            texture_bindings += super::super::textures::verify_asset(
                &a.id,
                &raw,
                &scene.textures,
                &mut material_registry,
            )?;
            let upsert_res = super::super::stream::slot_sync::with_slot_tracker_mut(|tracker| {
                tracker.upsert_slot(
                    portal,
                    &a.id,
                    &raw,
                    &a.sha256,
                    a.colour,
                    0,
                    &a.placements,
                )
            });
            if let Err(reason) = upsert_res {
                refused_count = refused_count.saturating_add(1);
                web_sys::console::warn_1(
                    &format!("[webizen::static] slot upload refused for {}: {reason}", a.id).into(),
                );
            }
            assets.push(&scene_asset_object(a, &raw)?);
            asset_receipts.push(json!({"id": a.id, "sha256": a.sha256}));
            super::super::stream::sleep_ms(2).await;
        }
    }

    let pipe_js = portal.shader_pipeline_receipt();
    let material_pipeline = js_sys::JSON::stringify(&pipe_js)
        .ok()
        .and_then(|s| s.as_string())
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .map(|v| v["backend"].as_str() == Some("webgpu") || refused_count == 0)
        .unwrap_or(refused_count == 0);
    let upload_receipt = super::super::stream::slot_sync::with_slot_tracker_mut(|tracker| {
        tracker.build_receipt_value(portal, refused_count, material_pipeline)
    });
    let uploaded = js_sys::JSON::parse(&upload_receipt.to_string())?;

    Ok(StaticSceneLoadResult {
        uploaded,
        upload_receipt,
        asset_receipts,
        texture_bindings,
        total_bytes,
        regional_assets: assets,
    })
}
