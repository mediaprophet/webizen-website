//! WASM `.10d` / `.hmc` scene mounting and time-sliced GPU texture hydration.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![cfg(target_arch = "wasm32")]

use super::host::DynamicWorldHost;
use super::loader_pack::{
    extract_10d_payload_from_bytes, fetch_dynamic_bytes_with_cdn, js_assets_contains_id,
    next_animation_frame, publish_dynamic_world_receipt,
};
use super::types::{DynamicAssetRecord, DynamicContainerKind, MAGIC_Q42, MAGIC_QBDL_HMC};
use serde_json::Value;
use sha2::{Digest, Sha256};

pub(in super::super) fn mount_10d_into_world(
    owner_id: &str,
    asset: super::super::Asset,
    payload_10d: &[u8],
    state: &super::super::Shared,
) -> Result<bool, wasm_bindgen::JsValue> {
    mount_10d_into_world_batched(owner_id, asset, payload_10d, state, true)
}

pub(in super::super) fn mount_10d_into_world_batched(
    owner_id: &str,
    asset: super::super::Asset,
    payload_10d: &[u8],
    state: &super::super::Shared,
    emit_force_tick: bool,
) -> Result<bool, wasm_bindgen::JsValue> {
    let celestial = owner_id == "space-camp-celestial";
    let base_url = asset.url.split('#').next().unwrap_or(&asset.url);
    let (attested_sha, attested_bytes) =
        super::super::stream::admit_and_cache_hmc_10d(&asset.id, base_url, payload_10d)?;
    super::super::admission::check(&asset.id, &attested_bytes)?;

    let mut scene_asset = asset.clone();
    scene_asset.sha256 = attested_sha;

    let is_ewm_local = !celestial && state.borrow().ewm.is_some();
    if is_ewm_local {
        drop(attested_bytes);
        {
            let mut world = state.borrow_mut();
            if let Some(existing) = world
                .scene
                .assets
                .iter_mut()
                .find(|a| a.id == scene_asset.id)
            {
                existing.url = scene_asset.url.clone();
                existing.sha256 = scene_asset.sha256.clone();
                if owner_id == "community-grounds-zone" {
                    existing.placements = scene_asset.placements;
                } else {
                    for p in &scene_asset.placements {
                        if !existing.placements.iter().any(|ep| ep.id == p.id) {
                            existing.placements.push(p.clone());
                        }
                    }
                }
            } else {
                world.scene.assets.push(scene_asset);
            }
        }
        if emit_force_tick {
            super::super::stream::request_coalesced_force_tick();
        }
        return Ok(true);
    }

    let packed = super::super::boot::scene_asset_object(&scene_asset, &attested_bytes)?;
    drop(attested_bytes);

    let mut uploaded_to_portal = false;
    let mut world = state.borrow_mut();
    let assets = if celestial {
        world
            .celestial_js_assets
            .get_or_insert_with(js_sys::Array::new)
            .clone()
    } else {
        match world.resident_js_assets.clone() {
            Some(assets) => assets,
            None => {
                web_sys::console::warn_1(&super::super::err(format!(
                    "Dynamic asset {} skipped: EWM resident GPU array is empty",
                    asset.id
                )));
                return Ok(false);
            }
        }
    };

    let already_mounted = js_assets_contains_id(&assets, &asset.id);
    if !already_mounted {
        let old_js_len = assets.length();
        let old_len = world.scene.assets.len();
        assets.push(&packed);
        let pushed_scene_asset = !world.scene.assets.iter().any(|a| a.id == scene_asset.id);
        if pushed_scene_asset {
            world.scene.assets.push(scene_asset);
        } else if let Some(existing) = world
            .scene
            .assets
            .iter_mut()
            .find(|a| a.id == scene_asset.id)
        {
            if existing.sha256.is_empty() {
                existing.sha256 = scene_asset.sha256.clone();
            }
            for p in &scene_asset.placements {
                if !existing.placements.iter().any(|ep| ep.id == p.id) {
                    existing.placements.push(p.clone());
                }
            }
        }
        let uploaded = match world.portal.load_scene_assets(&assets) {
            Ok(uploaded) => uploaded,
            Err(error) => {
                assets.set_length(old_js_len);
                if pushed_scene_asset {
                    world.scene.assets.truncate(old_len);
                }
                return Err(error);
            }
        };
        let receipt: Value = serde_json::from_str(
            &js_sys::JSON::stringify(&uploaded)?
                .as_string()
                .ok_or_else(|| super::super::err("Could not read dynamic upload receipt"))?,
        )
        .map_err(super::super::err)?;
        let organs_loaded = receipt["organs_loaded"]
            .as_u64()
            .or_else(|| receipt["organs_loaded"].as_f64().map(|n| n as u64));
        let organs_refused = receipt["organs_refused"]
            .as_u64()
            .or_else(|| receipt["organs_refused"].as_f64().map(|n| n as u64))
            .unwrap_or(0);
        let loaded_ok = organs_loaded == Some(u64::from(assets.length())) && organs_refused == 0;
        if loaded_ok {
            let scene = world.scene.clone();
            match super::super::instances::bind_resident(&mut world.portal, &scene, &receipt, None) {
                Ok(instances) => {
                    if celestial {
                        world.celestial_js_assets = Some(assets);
                    } else {
                        world.resident_js_assets = Some(assets);
                    }
                    world.receipt["instances"] = instances;
                    world.receipt["upload"] = receipt.clone();
                    world.upload = receipt;
                    uploaded_to_portal = true;
                }
                Err(error) => {
                    web_sys::console::warn_1(&error);
                    assets.set_length(old_js_len);
                    if pushed_scene_asset {
                        world.scene.assets.truncate(old_len);
                    }
                    if old_js_len > 0 {
                        if let Ok(restored) = world.portal.load_scene_assets(&assets) {
                            if let Ok(Some(restored_str)) =
                                js_sys::JSON::stringify(&restored).map(|s| s.as_string())
                            {
                                if let Ok(restored_receipt) =
                                    serde_json::from_str::<Value>(&restored_str)
                                {
                                    let restored_scene = world.scene.clone();
                                    if let Ok(instances) = super::super::instances::bind_resident(
                                        &mut world.portal,
                                        &restored_scene,
                                        &restored_receipt,
                                        None,
                                    ) {
                                        world.receipt["instances"] = instances;
                                    }
                                    world.receipt["upload"] = restored_receipt.clone();
                                    world.upload = restored_receipt;
                                }
                            }
                        }
                    }
                }
            }
        } else {
            web_sys::console::warn_1(&super::super::err(format!(
                "Dynamic asset {} GPU admit refused organs_loaded={} organs_refused={} js_len={}",
                asset.id,
                receipt["organs_loaded"],
                receipt["organs_refused"],
                assets.length()
            )));
            assets.set_length(old_js_len);
            if pushed_scene_asset {
                world.scene.assets.truncate(old_len);
            }
            if old_js_len > 0 {
                if let Ok(restored) = world.portal.load_scene_assets(&assets) {
                    if let Ok(Some(restored_str)) =
                        js_sys::JSON::stringify(&restored).map(|s| s.as_string())
                    {
                        if let Ok(restored_receipt) = serde_json::from_str::<Value>(&restored_str) {
                            let restored_scene = world.scene.clone();
                            if let Ok(instances) = super::super::instances::bind_resident(
                                &mut world.portal,
                                &restored_scene,
                                &restored_receipt,
                                None,
                            ) {
                                world.receipt["instances"] = instances;
                            }
                            world.receipt["upload"] = restored_receipt.clone();
                            world.upload = restored_receipt;
                        }
                    }
                }
            }
        }
    } else {
        if !scene_asset.placements.is_empty() {
            let mut placements_updated = false;
            if let Some(existing) = world
                .scene
                .assets
                .iter_mut()
                .find(|a| a.id == scene_asset.id)
            {
                for p in &scene_asset.placements {
                    if !existing.placements.iter().any(|ep| ep.id == p.id) {
                        existing.placements.push(p.clone());
                        placements_updated = true;
                    }
                }
            }
            if placements_updated && !world.upload.is_null() {
                let scene = world.scene.clone();
                let upload_receipt = world.upload.clone();
                if let Ok(instances) = super::super::instances::bind_resident(
                    &mut world.portal,
                    &scene,
                    &upload_receipt,
                    None,
                ) {
                    world.receipt["instances"] = instances;
                }
            }
        }
        uploaded_to_portal = true;
    }

    Ok(uploaded_to_portal)
}

pub(in super::super) async fn hydrate_encoded_textures_time_sliced(
    textures: Vec<([u8; 32], &'static str, u8, f32, Vec<u8>)>,
    state: &super::super::Shared,
) -> usize {
    let mut count = 0usize;
    for (digest, mime, role, cutoff, encoded) in textures {
        if let Ok(mut w) = state.try_borrow_mut() {
            if let Ok(true) =
                w.portal
                    .load_texture_encoded(&digest, mime, role, cutoff, &encoded)
            {
                count += 1;
            }
        }
        drop(encoded);
        next_animation_frame().await;
    }
    count
}

pub(in super::super) async fn fetch_and_mount_dynamic_mesh(
    owner_id: &str,
    asset: super::super::Asset,
    expected_tris: u64,
    state: &super::super::Shared,
    host_slot: &std::rc::Rc<std::cell::RefCell<DynamicWorldHost>>,
) -> Result<DynamicAssetRecord, wasm_bindgen::JsValue> {
    let raw = fetch_dynamic_bytes_with_cdn(&asset.url, 16 * 1024 * 1024).await?;
    let raw_len = raw.len();
    let digest = super::super::hash(&raw);
    if !asset.sha256.is_empty() && digest != asset.sha256 {
        return Err(super::super::err(format!(
            "Dynamic asset SHA-256 mismatch for {}",
            asset.id
        )));
    }
    let kind = if raw.starts_with(MAGIC_QBDL_HMC) {
        DynamicContainerKind::HmcQbdl
    } else {
        DynamicContainerKind::TenD
    };
    let mut embedded_textures: Vec<([u8; 32], &'static str, u8, f32, Vec<u8>)> = Vec::new();
    if kind == DynamicContainerKind::HmcQbdl {
        use qualia_core_db::bundle::BundleReader;
        if let Ok(reader) = BundleReader::parse(&raw) {
            for entry in reader.entries() {
                if let Some(slice) = reader.get(&entry.key) {
                    if slice.len() >= 4 && (&slice[..4] == MAGIC_Q42 || &slice[..4] == b"Q42V") {
                        if let Ok(mut w) = state.try_borrow_mut() {
                            let _ = w.host.admit_q42_slice(slice, owner_id, &entry.key, None, true);
                        }
                    } else if slice.len() >= 12 {
                        let lower = entry.key.to_ascii_lowercase();
                        let mime_opt = if slice.starts_with(b"\x89PNG\r\n\x1a\n") {
                            Some("image/png")
                        } else if slice.starts_with(&[0xff, 0xd8, 0xff]) {
                            Some("image/jpeg")
                        } else if slice.starts_with(b"\xabKTX 20\xbb\r\n\x1a\n") {
                            Some("image/ktx2")
                        } else {
                            None
                        };
                        if let Some(mime) = mime_opt {
                            let role = if lower.contains("normal") {
                                1_u8
                            } else if lower.contains("orm") || lower.contains("rough") {
                                2_u8
                            } else if lower.contains("foliage") || lower.contains("leaf") {
                                3_u8
                            } else {
                                0_u8
                            };
                            let tex_digest: [u8; 32] = Sha256::digest(slice).into();
                            embedded_textures.push((
                                tex_digest,
                                mime,
                                role,
                                0.45,
                                slice.to_vec(),
                            ));
                        }
                    }
                }
            }
        }
    }
    let payload_10d = extract_10d_payload_from_bytes(&raw).map_err(super::super::err)?;
    drop(raw);
    if !embedded_textures.is_empty() {
        let _ = hydrate_encoded_textures_time_sliced(embedded_textures, state).await;
    } else {
        next_animation_frame().await;
    }
    let mut mount_asset = asset.clone();
    if mount_asset.sha256.is_empty() {
        mount_asset.sha256 = digest.clone();
    }
    let uploaded_to_portal = mount_10d_into_world(owner_id, mount_asset, &payload_10d, state)?;
    drop(payload_10d);

    let rec = DynamicAssetRecord {
        id: asset.id,
        owner_id: owner_id.to_string(),
        kind,
        url: asset.url,
        sha256: digest,
        bytes: raw_len,
        triangles: expected_tris,
        uploaded_to_portal,
    };
    let dw_receipt = {
        let mut dw = host_slot.borrow_mut();
        dw.dynamic_assets.insert(rec.id.clone(), rec.clone());
        dw.receipt_json()
    };
    publish_dynamic_world_receipt(&dw_receipt);
    Ok(rec)
}
