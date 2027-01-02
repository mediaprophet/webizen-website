// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! WASM leaf `.hmc` entity & zone mounting into `QualiaPortal`, `DynamicWorldHost`, and `hmc_physics`.

use super::http_streamer::{fetch_hmc_package_selective, fetch_hmc_package_selective_with_policy};
use super::policy::{release_hmc_package_raw_buffers, HmcFetchPolicy};
use super::types::{LoadedHmcPackage, ZoneManifest};
use super::zone_q42::{default_zone_epochs, parse_zone_placements_from_quin_index};
use crate::runtime::dynamic_world::{
    hydrate_encoded_textures_time_sliced, mount_10d_into_world_batched,
    publish_dynamic_world_receipt, DynamicAssetRecord, DynamicContainerKind, DynamicWorldHost,
};
use crate::runtime::federation::verify_hmc_bundle_bytes_live;
use crate::runtime::hmc_physics::{
    extract_all_artefact_specs, register_live_hmc_collider, ArtefactPhysicsSpec,
    CollisionResponse, MountKind, SubstrateKind, WaterRelation,
};
use crate::runtime::instances::Placement;
use crate::runtime::instruments::civics_kit_hud::CivicsArtefactCard;
use crate::runtime::knowledge::{admit, QuinIndex};
use crate::runtime::stream::selection::AdmittedAssetReceipt;
use crate::runtime::verified_digest::VerifiedSha256;
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

thread_local! {
    static HMC_KIT_PHYSICS_SPECS: RefCell<BTreeMap<String, ArtefactPhysicsSpec>> =
        const { RefCell::new(BTreeMap::new()) };
}

/// Selectively fetch and mount a leaf `.hmc` entity into `w.host` (`PoetSnapshot`),
/// `DynamicWorldHost`, and `QualiaPortal` (supporting multi-instance `placements`).
pub(in crate::runtime) async fn fetch_and_mount_hmc_entity(
    owner_id: &str,
    id: &str,
    url: &str,
    placements: Vec<Placement>,
    colour: [f32; 4],
    state: &crate::runtime::Shared,
    host_slot: &Rc<RefCell<DynamicWorldHost>>,
) -> Result<LoadedHmcPackage, wasm_bindgen::JsValue> {
    let (pkg, _changed) = fetch_and_mount_hmc_entity_batched(
        owner_id,
        id,
        url,
        placements,
        colour,
        &HmcFetchPolicy::default(),
        true,
        state,
        host_slot,
    )
    .await?;
    Ok(pkg)
}

pub(super) fn resolve_or_extract_hmc_physics_spec(
    id: &str,
    url: &str,
    q42_volumes: &[(String, Vec<u8>)],
) -> ArtefactPhysicsSpec {
    if let Some(cached) = HMC_KIT_PHYSICS_SPECS.with(|c| c.borrow().get(url).cloned()) {
        return cached;
    }
    if !q42_volumes.is_empty() {
        let mut scratch_host = qualia_poet_host::PoetSnapshot::default();
        for (key, q42_bytes) in q42_volumes {
            if let Err(e) = admit(&mut scratch_host, q42_bytes, id, key) {
                web_sys::console::warn_1(&super::super::err(format!(
                    "physics spec q42 admission warning for {id}::{key}: {e}"
                )));
            }
        }
        if let Ok(idx) = QuinIndex::from_host(&scratch_host) {
            let mut extracted = extract_all_artefact_specs(&idx);
            if !extracted.is_empty() {
                let spec = extracted.remove(0);
                HMC_KIT_PHYSICS_SPECS.with(|c| {
                    c.borrow_mut().insert(url.to_string(), spec.clone());
                });
                return spec;
            }
        }
    }

    let raw_slug = id.strip_prefix("cg-kit-").unwrap_or(id);
    let mut spec = ArtefactPhysicsSpec {
        subject: format!("did:q42:design:{raw_slug}"),
        slug: raw_slug.to_string(),
        label: raw_slug.replace('-', " "),
        is_darwinian_taxon: url.starts_with("/intenteco/"),
        ..Default::default()
    };
    if let Some(preset) = CivicsArtefactCard::preset(raw_slug) {
        spec.subject = preset.did;
        spec.label = preset.title;
        spec.length_m = Some(preset.dimensions_m[0]);
        spec.width_m = Some(preset.dimensions_m[1]);
        spec.height_m = Some(preset.dimensions_m[2]);
        spec.curb_mass_kg = Some(preset.curb_mass_kg);
        spec.substrate = SubstrateKind::parse(&preset.substrate);
        spec.water_relation = WaterRelation::parse(&preset.water_relation);
        spec.collision_response = CollisionResponse::parse(&preset.collision_response);
        spec.mount = MountKind::parse(&preset.mount);
    } else if spec.is_darwinian_taxon {
        spec.length_m = Some(1.6);
        spec.width_m = Some(1.6);
        spec.height_m = Some(4.5);
        spec.substrate = Some(SubstrateKind::SoilRooted);
        spec.water_relation = Some(WaterRelation::AboveGrade);
        spec.collision_response = Some(CollisionResponse::RootedSway);
    } else {
        spec.length_m = Some(2.6);
        spec.width_m = Some(2.4);
        spec.height_m = Some(2.4);
        spec.curb_mass_kg = Some(1_200.0);
        spec.substrate = Some(SubstrateKind::EngineeredPad);
        spec.water_relation = Some(WaterRelation::AboveGrade);
        spec.collision_response = Some(CollisionResponse::StaticStop);
        spec.mount = Some(MountKind::Fixed);
    }
    HMC_KIT_PHYSICS_SPECS.with(|c| {
        c.borrow_mut().insert(url.to_string(), spec.clone());
    });
    spec
}

fn register_placements_in_live_physics(
    asset_id: &str,
    spec: &ArtefactPhysicsSpec,
    placements: &[Placement],
) {
    for p in placements {
        let [qx, qy, qz, qw] = p.rotation;
        let siny_cosp = 2.0 * (qw * qy + qx * qz);
        let cosy_cosp = 1.0 - 2.0 * (qy * qy + qz * qz);
        let yaw_rad = siny_cosp.atan2(cosy_cosp);
        let _ = register_live_hmc_collider(
            p.id.clone(),
            asset_id.to_string(),
            spec.clone(),
            p.translation,
            yaw_rad,
            p.scale,
        );
    }
}

/// Batched wave variant of [`fetch_and_mount_hmc_entity`] (`WP-02`, `WP-04`, `WP-09`, `WP-38`).
#[allow(clippy::too_many_arguments)]
pub(in crate::runtime) async fn fetch_and_mount_hmc_entity_batched(
    owner_id: &str,
    id: &str,
    url: &str,
    placements: Vec<Placement>,
    colour: [f32; 4],
    policy: &HmcFetchPolicy,
    emit_force_tick: bool,
    state: &crate::runtime::Shared,
    host_slot: &Rc<RefCell<DynamicWorldHost>>,
) -> Result<(LoadedHmcPackage, bool), wasm_bindgen::JsValue> {
    let mut pkg = fetch_hmc_package_selective_with_policy(id, url, policy).await?;
    let physics_spec = resolve_or_extract_hmc_physics_spec(id, url, &pkg.q42_volumes);

    if pkg.primary_10d.is_none() {
        if let Some(ref receipt) = pkg.admitted_receipt {
            let entry_key = pkg
                .admitted_entry_key
                .clone()
                .unwrap_or_else(|| "primary.10d".into());
            let mut mutated = false;
            if let Ok(mut world) = state.try_borrow_mut() {
                if let Some(existing) = world.scene.assets.iter_mut().find(|a| a.id == id) {
                    if existing.placements != placements || existing.sha256 != receipt.sha256 {
                        existing.url = format!("{url}#{entry_key}");
                        existing.sha256 = receipt.sha256.clone();
                        existing.placements = placements.clone();
                        mutated = true;
                    }
                } else {
                    world.scene.assets.push(crate::runtime::Asset {
                        id: id.to_string(),
                        url: format!("{url}#{entry_key}"),
                        colour,
                        sha256: receipt.sha256.clone(),
                        placements: placements.clone(),
                    });
                    mutated = true;
                }
            }
            if mutated {
                register_placements_in_live_physics(id, &physics_spec, &placements);
                if emit_force_tick {
                    crate::runtime::stream::request_coalesced_force_tick();
                }
            }
            return Ok((pkg, mutated));
        }
    }

    if !pkg.q42_volumes.is_empty() {
        if let Ok(mut w) = state.try_borrow_mut() {
            for (key, q42_bytes) in &pkg.q42_volumes {
                w.host
                    .admit_q42_slice(q42_bytes, owner_id, key, None, true)
                    .map_err(|e| {
                        super::super::err(format!("q42 admission failed for {id}::{key}: {e}"))
                    })?;
            }
        }
        pkg.q42_volumes.clear();
    }

    if !pkg.vbc1_controllers.is_empty() || !pkg.vibe_scripts.is_empty() {
        let mut dw = host_slot.borrow_mut();
        for (key, src) in &pkg.vibe_scripts {
            dw.vibe_sources.insert(format!("{id}::{key}"), src.clone());
        }
        let vbc1 = pkg.vbc1_controllers.first().map(|(_, b)| b.as_slice());
        let vibe_src = pkg.vibe_scripts.first().map(|(_, s)| s.as_str());
        crate::runtime::play::register_plenum_hmc_actor(id, vbc1, vibe_src, None);
        pkg.vbc1_controllers.clear();
    }

    let primary_tex_refs = pkg
        .primary_10d
        .as_ref()
        .map(|(_, bytes)| crate::runtime::textures::collect_material_texture_refs(bytes))
        .unwrap_or_default();

    if !pkg.texture_ktx2_prefixes.is_empty() {
        let ktx_batch: Vec<([u8; 32], &'static str, u8, f32, Vec<u8>)> = pkg
            .texture_ktx2_prefixes
            .drain(..)
            .filter_map(|(key, _mip, bytes)| {
                let digest: [u8; 32] = super::range_planner::extract_logical_texture_digest_from_key(&key)
                    .unwrap_or_else(|| Sha256::digest(&bytes).into());
                if crate::runtime::textures::is_texture_resident(&digest) {
                    return None;
                }
                let mat_ref = primary_tex_refs.iter().find(|(d, _, _)| *d == digest)?;
                Some((digest, "image/ktx2", mat_ref.1, mat_ref.2.clamp(0.0, 1.0), bytes))
            })
            .collect();
        if !ktx_batch.is_empty() {
            if let Err(reason) = hydrate_encoded_textures_time_sliced(ktx_batch, state).await {
                web_sys::console::warn_1(&super::super::err(format!(
                    "optional KTX2 texture batch skipped for {id}: {reason}"
                )));
                if let Ok(mut w) = state.try_borrow_mut() {
                    w.receipt["texture_admission_warning"] = serde_json::json!(reason);
                }
            }
        }
    }

    let mut did_mount = false;
    if let Some((entry_key, payload_10d)) = pkg.primary_10d.take() {
        let mut mat_batch = Vec::new();
        for (dig, role, cutoff) in primary_tex_refs {
            if dig == [0u8; 32] || crate::runtime::textures::is_texture_resident(&dig) { continue; }
            for tex_url in crate::cartridge_bridge::cartridge_texture_candidates(&dig) {
                if let Ok(tex_bytes) = super::super::bytes(&tex_url, 16 * 1024 * 1024).await {
                    if Sha256::digest(&tex_bytes).as_slice() == dig.as_slice() {
                        let safe_cut = cutoff.clamp(0.0, 1.0);
                        if tex_bytes.starts_with(crate::runtime::textures::EMF_MAGIC) {
                            if let Ok(conv) = crate::runtime::textures::decode_emf_to_rgba(&tex_bytes, role) {
                                mat_batch.push((dig, "image/png", role, safe_cut, conv.encoded_png));
                                crate::runtime::textures::mark_texture_resident(dig);
                            }
                        } else {
                            let mime = if tex_bytes.starts_with(b"\xabKTX 20\xbb\r\n\x1a\n") { "image/ktx2" }
                                else if tex_bytes.starts_with(&[0xff, 0xd8, 0xff]) { "image/jpeg" }
                                else { "image/png" };
                            mat_batch.push((dig, mime, role, safe_cut, tex_bytes));
                        }
                        break;
                    }
                }
            }
        }
        if !mat_batch.is_empty() {
            if let Err(reason) = hydrate_encoded_textures_time_sliced(mat_batch, state).await {
                web_sys::console::warn_1(&super::super::err(format!("material texture hydration skipped for {id}: {reason}")));
            }
        }
        let payload_len = payload_10d.len();
        let payload_digest = VerifiedSha256::compute(&payload_10d);
        register_placements_in_live_physics(id, &physics_spec, &placements);
        let asset = crate::runtime::Asset {
            id: id.to_string(),
            url: format!("{url}#{entry_key}"),
            colour,
            sha256: payload_digest.to_hex(),
            placements,
        };
        let uploaded_to_portal = mount_10d_into_world_batched(
            owner_id,
            asset,
            &payload_10d,
            state,
            emit_force_tick,
        )?;
        let attested_sha = state
            .try_borrow()
            .ok()
            .and_then(|w| {
                w.scene
                    .assets
                    .iter()
                    .find(|a| a.id == id)
                    .and_then(|a| VerifiedSha256::from_hex(&a.sha256).ok())
            })
            .unwrap_or(payload_digest)
            .to_hex();
        drop(payload_10d);

        let admitted_receipt = AdmittedAssetReceipt::uploaded(attested_sha.clone(), payload_len);
        release_hmc_package_raw_buffers(url, Some(entry_key.clone()), admitted_receipt.clone());
        pkg.admitted_entry_key = Some(entry_key.clone());
        pkg.admitted_receipt = Some(admitted_receipt);

        let raw_slug = id.strip_prefix("cg-kit-").unwrap_or(id);
        match verify_hmc_bundle_bytes_live(
            raw_slug,
            &pkg.header_bytes,
            pkg.transferred_bytes as u64,
            pkg.total_bundle_bytes,
            "same-origin",
            None,
        ) {
            Ok(_) => {}
            Err(crate::runtime::federation::MerkleRangeError::SignatureVerificationFailed) => {
                web_sys::console::warn_1(&super::super::err(format!(
                    "hmc local preview unsigned for {raw_slug} (no issuer verifying key)"
                )));
            }
            Err(e) => {
                return Err(super::super::err(format!(
                    "hmc verification failed for {raw_slug}: {e}"
                )));
            }
        }

        crate::runtime::play::record_plenum_slab_mount(
            &format!("{id}::{entry_key}"),
            payload_len as u64,
            false,
        );
        let rec = DynamicAssetRecord {
            id: id.to_string(),
            owner_id: owner_id.to_string(),
            kind: DynamicContainerKind::HmcQbdl,
            url: url.to_string(),
            sha256: attested_sha,
            bytes: pkg.transferred_bytes,
            triangles: 0,
            uploaded_to_portal,
        };
        let receipt_json = {
            let mut dw = host_slot.borrow_mut();
            dw.record_dynamic_asset(rec);
            dw.receipt_json()
        };
        publish_dynamic_world_receipt(&receipt_json);
        did_mount = true;
    }

    Ok((pkg, did_mount))
}

/// Selectively fetch and mount a zone `.hmc` (`place.q42`, kit `.q42`, `zone.vibe`),
/// admitting all `.q42` graphs into `w.host`, decoding its [`ZoneManifest`], and releasing
/// temporary `.q42` `Vec<u8>` buffers from `HMC_PACKAGE_CACHE` (`WP-04`, `WP-09`).
pub(in crate::runtime) async fn fetch_and_mount_hmc_zone(
    owner_id: &str,
    zone_id: &str,
    url: &str,
    state: &crate::runtime::Shared,
    host_slot: &Rc<RefCell<DynamicWorldHost>>,
) -> Result<(LoadedHmcPackage, ZoneManifest), wasm_bindgen::JsValue> {
    let mut pkg = fetch_hmc_package_selective(zone_id, url).await?;
    let mut temp_host = qualia_poet_host::PoetSnapshot::default();
    let has_place_vol = pkg
        .q42_volumes
        .iter()
        .any(|(k, _)| k.to_ascii_lowercase().contains("place"));
    let mut total_q42_bytes = 0usize;
    let mut q42_digest_input = Vec::new();
    for (key, q42_bytes) in &pkg.q42_volumes {
        total_q42_bytes = total_q42_bytes.saturating_add(q42_bytes.len());
        q42_digest_input.extend_from_slice(VerifiedSha256::compute(q42_bytes).as_bytes());
        if !has_place_vol || key.to_ascii_lowercase().contains("place") {
            admit(&mut temp_host, q42_bytes, owner_id, key).map_err(|e| {
                super::super::err(format!("zone q42 admission failed for {zone_id}::{key}: {e}"))
            })?;
        }
        if let Ok(mut w) = state.try_borrow_mut() {
            w.host
                .admit_q42_slice(q42_bytes, owner_id, key, None, true)
                .map_err(|e| {
                    super::super::err(format!(
                        "zone host q42 admission failed for {zone_id}::{key}: {e}"
                    ))
                })?;
        }
    }
    let zone_digest = if q42_digest_input.is_empty() {
        VerifiedSha256::compute(url.as_bytes())
    } else {
        VerifiedSha256::compute(&q42_digest_input)
    };
    pkg.q42_volumes.clear();
    release_hmc_package_raw_buffers(
        url,
        None,
        AdmittedAssetReceipt::uploaded(zone_digest.to_hex(), total_q42_bytes),
    );
    match verify_hmc_bundle_bytes_live(
        zone_id,
        &pkg.header_bytes,
        pkg.transferred_bytes as u64,
        pkg.total_bundle_bytes,
        "same-origin",
        None,
    ) {
        Ok(_) => {}
        Err(crate::runtime::federation::MerkleRangeError::SignatureVerificationFailed) => {
            web_sys::console::warn_1(&super::super::err(format!(
                "zone hmc local preview unsigned for {zone_id} (no issuer verifying key)"
            )));
        }
        Err(e) => {
            return Err(super::super::err(format!(
                "zone hmc verification failed for {zone_id}: {e}"
            )));
        }
    }
    if !pkg.vibe_scripts.is_empty() {
        let mut dw = host_slot.borrow_mut();
        for (key, src) in &pkg.vibe_scripts {
            dw.vibe_sources
                .insert(format!("{zone_id}::{key}"), src.clone());
        }
    }
    let manifest = if let Ok(idx) = QuinIndex::from_host(&temp_host) {
        parse_zone_placements_from_quin_index(&idx)
    } else {
        ZoneManifest {
            zone_uri: String::new(),
            id: zone_id.to_string(),
            title: zone_id.to_string(),
            epochs: default_zone_epochs(),
            placements: Vec::new(),
        }
    };
    Ok((pkg, manifest))
}
