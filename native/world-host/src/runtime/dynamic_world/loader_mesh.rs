// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! WASM `.10d` / `.hmc` scene mounting and time-sliced GPU texture hydration.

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
        let placements = world
            .scene
            .assets
            .iter()
            .find(|a| a.id == asset.id)
            .map(|a| a.placements.clone())
            .unwrap_or_default();
        let slot_res = super::super::stream::slot_sync::with_slot_tracker_mut(|tracker| {
            tracker.upsert_slot(
                &mut world.portal,
                &asset.id,
                &attested_bytes,
                &asset.sha256,
                asset.colour,
                0,
                &placements,
            )
        });
        drop(attested_bytes);
        if let Err(reason) = slot_res {
            assets.set_length(old_js_len);
            if pushed_scene_asset {
                world.scene.assets.truncate(old_len);
            }
            return Err(super::super::err(reason));
        }
        let pipe_js = world.portal.shader_pipeline_receipt();
        let material_pipeline = js_sys::JSON::stringify(&pipe_js)
            .ok()
            .and_then(|s| s.as_string())
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .is_some_and(|v| matches!(v["backend"].as_str(), Some("webgpu" | "webgl2")));
        let receipt = super::super::stream::slot_sync::with_slot_tracker_mut(|tracker| {
            tracker.build_receipt_value(&world.portal, 0, material_pipeline)
        });
        let organs_refused = receipt["organs_refused"].as_u64().unwrap_or(0);
        if organs_refused == 0 {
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
                    super::super::stream::slot_sync::with_slot_tracker_mut(|tracker| {
                        tracker.remove_slot(&mut world.portal, &asset.id);
                    });
                    assets.set_length(old_js_len);
                    if pushed_scene_asset {
                        world.scene.assets.truncate(old_len);
                    }
                }
            }
        } else {
            web_sys::console::warn_1(&super::super::err(format!(
                "Dynamic asset {} GPU admit refused organs_refused={}",
                asset.id, organs_refused
            )));
            super::super::stream::slot_sync::with_slot_tracker_mut(|tracker| {
                tracker.remove_slot(&mut world.portal, &asset.id);
            });
            assets.set_length(old_js_len);
            if pushed_scene_asset {
                world.scene.assets.truncate(old_len);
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
                if placements_updated {
                    let next_ps = existing.placements.clone();
                    let _ = super::super::stream::slot_sync::with_slot_tracker_mut(|tracker| {
                        tracker.set_instances(&mut world.portal, &scene_asset.id, &next_ps)
                    });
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
) -> Result<usize, String> {
    let mut count = 0usize;
    for (digest, mime, role, cutoff, encoded) in textures {
        let tex_hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        if let Ok(mut w) = state.try_borrow_mut() {
            let upload_res = w
                .portal
                .load_texture_encoded(&digest, mime, role, cutoff, &encoded)
                .map_err(|e| e.as_string().unwrap_or_else(|| format!("{e:?}")));
            crate::boot_policy::check_fail_closed_texture_admission(&tex_hex, upload_res)?;
            super::super::textures::mark_texture_resident(digest);
            count += 1;
        }
        drop(encoded);
        next_animation_frame().await;
    }
    Ok(count)
}

pub(in super::super) async fn fetch_and_mount_dynamic_mesh(
    owner_id: &str,
    asset: super::super::Asset,
    expected_tris: u64,
    state: &super::super::Shared,
    host_slot: &std::rc::Rc<std::cell::RefCell<DynamicWorldHost>>,
) -> Result<DynamicAssetRecord, wasm_bindgen::JsValue> {
    use crate::runtime::verified_digest::VerifiedSha256;

    let expected_sha = VerifiedSha256::from_hex(&asset.sha256)
        .ok()
        .or_else(|| VerifiedSha256::from_hex(&super::super::cartridge_expected_sha256(&asset.id)).ok())
        .or_else(|| super::super::federation::resolve_in_repo_manifest_digest(&asset.id, &asset.url))
        .ok_or_else(|| {
            super::super::err(format!(
                "ENF-07 fail-closed: refusing dynamic asset {} without pinned VerifiedSha256",
                asset.id
            ))
        })?;
    let raw = fetch_dynamic_bytes_with_cdn(&asset.url, 16 * 1024 * 1024).await?;
    let raw_len = raw.len();
    if !expected_sha.verify_bytes(&raw) {
        return Err(super::super::err(format!(
            "Dynamic asset SHA-256 mismatch for {}",
            asset.id
        )));
    }
    let digest = expected_sha.to_hex();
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
    if kind == DynamicContainerKind::TenD && embedded_textures.is_empty() {
        let mut raw_copy = payload_10d.clone();
        if let Ok(mesh) = qualia_core_db::render::portal::slot_residency::decode_10d_to_slot_mesh(
            &mut raw_copy,
            asset.colour,
            0,
        ) {
            let mut seen = std::collections::BTreeSet::new();
            for mat in &mesh.materials {
                let slots = [
                    (mat.base_color_texture, if mat.opacity_mode == qualia_core_db::container_10d::OpacityMode::Mask { 3_u8 } else { 0_u8 }, mat.alpha_cutoff),
                    (mat.normal_texture, 1_u8, 0.5),
                    (mat.metallic_roughness_texture, 2_u8, 0.5),
                    (mat.occlusion_texture, 2_u8, 0.5),
                ];
                for (dig, role, cutoff) in slots {
                    if dig == [0u8; 32] || super::super::textures::is_texture_resident(&dig) || !seen.insert((dig, role)) {
                        continue;
                    }
                    let cands = crate::cartridge_bridge::cartridge_texture_candidates(&dig);
                    for url in cands {
                        if let Ok(tex_bytes) = fetch_dynamic_bytes_with_cdn(&url, 16 * 1024 * 1024).await {
                            let mime = if tex_bytes.starts_with(b"\xabKTX 20\xbb\r\n\x1a\n") {
                                "image/ktx2"
                            } else if tex_bytes.starts_with(&[0xff, 0xd8, 0xff]) {
                                "image/jpeg"
                            } else {
                                "image/png"
                            };
                            embedded_textures.push((dig, mime, role, cutoff.clamp(0.0, 1.0), tex_bytes));
                            break;
                        }
                    }
                }
            }
        }
    }
    if !embedded_textures.is_empty() {
        hydrate_encoded_textures_time_sliced(embedded_textures, state)
            .await
            .map_err(super::super::err)?;
    } else {
        next_animation_frame().await;
    }
    let mut mount_asset = asset.clone();
    mount_asset.sha256 = digest.clone();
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
