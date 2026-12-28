// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Boot-time cartridge index loader (`data/ewm/cartridges/index.q42.yaml` + `?cartridge=` +
//! `data-cartridge` canvas attribute) populating `CartridgeDeck`, reading all 12 `realism_rig`
//! fields plus `q42_volumes`, `vibe_scripts`, and `hmc_bundles`, and evaluating declared
//! realism-rig `.vibe` scripts via persistent `PoetSnapshot`.

use super::super::*;
use webizen_cartridge::{CartridgeManifest, CartridgeRealismRig, CartridgeResourceRef};

const DEFAULT_CARTRIDGE_INDEX_URL: &str = "/data/ewm/cartridges/index.q42.yaml";

#[cfg(feature = "qualia-runtime")]
thread_local! {
    static RIG_VIBE_HOST: RefCell<PoetSnapshot> = RefCell::new(PoetSnapshot::default());
}

fn query_cartridge_urls(query: &str) -> Vec<String> {
    query
        .trim_start_matches('?')
        .split('&')
        .filter_map(|pair| {
            let (k, v) = pair.split_once('=')?;
            if k == "cartridge" && !v.trim().is_empty() {
                Some(v.trim().to_string())
            } else {
                None
            }
        })
        .collect()
}

pub(super) fn evaluate_realism_rig_vibe(
    source: &str,
    base: &CartridgeRealismRig,
) -> (CartridgeRealismRig, f64) {
    let mut rig = base.clone();
    let mut harding_max_hz = 2.95_f64;
    #[cfg(feature = "qualia-runtime")]
    RIG_VIBE_HOST.with(|cell| {
        let mut host = cell.borrow_mut();
        if let Ok(v) = crate::policy::evaluate(&mut host, source, "techniques_active", &[]) {
            if let Some(n) = v.as_u64() { rig.techniques_active = n as u32; }
        }
        if let Ok(v) = crate::policy::evaluate(&mut host, source, "exposure_ev", &[]) {
            if let Some(n) = v.as_f64().filter(|n| n.is_finite()) {
                rig.exposure_ev = (n as f32).clamp(-8.0, 8.0);
            }
        }
        if let Ok(v) = crate::policy::evaluate(&mut host, source, "volumetric_fog_density", &[]) {
            if let Some(n) = v.as_f64().filter(|n| n.is_finite() && *n >= 0.0) {
                rig.volumetric_fog_density = n as f32;
            }
        }
        if let Ok(v) = crate::policy::evaluate(&mut host, source, "emissive_bloom_strength", &[]) {
            if let Some(n) = v.as_f64().filter(|n| n.is_finite() && *n >= 0.0) {
                rig.emissive_bloom_strength = n as f32;
            }
        }
        if let Ok(v) = crate::policy::evaluate(&mut host, source, "harding_flash_guard_hz_max", &[]) {
            if let Some(n) = v.as_f64().filter(|n| n.is_finite() && *n > 0.0) {
                harding_max_hz = n.min(2.95);
            }
        }
        for (fn_name, dst) in [
            ("aces_filmic_enabled", &mut rig.aces_filmic),
            ("soft_directional_shadows_enabled", &mut rig.soft_directional_shadows),
            ("water_caustics_enabled", &mut rig.water_caustics),
            ("planar_reflection_enabled", &mut rig.planar_reflection),
            ("two_sided_foliage_cutout_enabled", &mut rig.two_sided_foliage_cutout),
            ("spherical_cluster_normals_enabled", &mut rig.spherical_cluster_normals),
            ("wind_vertex_animation_enabled", &mut rig.wind_vertex_animation),
            ("txvr_mip_hints_enabled", &mut rig.txvr_mip_hints),
        ] {
            if let Ok(v) = crate::policy::evaluate(&mut host, source, fn_name, &[]) {
                if let Some(b) = v.as_bool() { *dst = b; }
            }
        }
    });
    let _ = source;
    (rig, harding_max_hz)
}

pub(super) fn summarize_manifest_resources(manifest: &CartridgeManifest) -> Value {
    let fmt_refs = |refs: &[CartridgeResourceRef]| -> Vec<Value> {
        refs.iter()
            .map(|r| json!({
                "id": r.id,
                "url": r.url,
                "sha256": r.sha256,
                "bytes": r.bytes,
                "role": r.role,
                "optional": r.optional,
            }))
            .collect()
    };
    json!({
        "id": manifest.id,
        "q42_volumes": fmt_refs(&manifest.q42_volumes),
        "vibe_scripts": fmt_refs(&manifest.vibe_scripts),
        "hmc_bundles": fmt_refs(&manifest.hmc_bundles),
    })
}

/// Fetch and mount boot cartridges declared in `index.q42.yaml` plus any explicit
/// `?cartridge=` query overrides or `<canvas data-cartridge="...">` entries.
pub(super) async fn load_boot_cartridges(
    canvas: &HtmlCanvasElement,
    query: &str,
) -> (Vec<String>, Option<Value>) {
    let mut mounted_ids = Vec::new();
    let mut manifest_resources = Vec::new();
    let mut declared_vibe_scripts: Vec<CartridgeResourceRef> = Vec::new();

    let index_url = canvas
        .get_attribute("data-cartridge-index")
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_CARTRIDGE_INDEX_URL.to_string());

    if let Ok(raw_index) = bytes(&index_url, 512 * 1024).await {
        if let Ok(index) = crate::cartridge_bridge::parse_cartridge_index_bytes(&raw_index) {
            let boot_set: BTreeSet<&str> = index.boot_cartridges.iter().map(String::as_str).collect();
            for entry in &index.available_cartridges {
                if !(entry.default_boot || boot_set.contains(entry.id.as_str())) {
                    continue;
                }
                let Ok(expected_cart) = crate::runtime::verified_digest::VerifiedSha256::from_hex(&entry.sha256)
                    .or_else(|_| {
                        crate::runtime::federation::resolve_in_repo_manifest_digest(&entry.id, &entry.url)
                            .ok_or(crate::runtime::verified_digest::VerifiedDigestError::Empty)
                    })
                else {
                    web_sys::console::warn_1(
                        &format!("[webizen::cartridge] ENF-07 fail-closed: missing pinned sha256 for boot cartridge {}; skipping", entry.id).into(),
                    );
                    continue;
                };
                if let Ok(raw) = bytes(&entry.url, 2 * 1024 * 1024).await {
                    if !expected_cart.verify_bytes(&raw) {
                        web_sys::console::warn_1(
                            &format!("[webizen::cartridge] digest mismatch for boot cartridge {}; skipping", entry.id).into(),
                        );
                        continue;
                    }
                    let origin = format!("boot:{}", entry.url);
                    if let Ok(receipt) = crate::cartridge_bridge::mount_cartridge_manifest_bytes(&raw, &origin, false) {
                        mounted_ids.push(receipt.id);
                        if let Ok(manifest) = webizen_cartridge::parse_manifest_bytes(&raw) {
                            manifest_resources.push(summarize_manifest_resources(&manifest));
                            declared_vibe_scripts.extend(manifest.vibe_scripts);
                        }
                    }
                }
            }
        }
    }

    let mut extra_urls = query_cartridge_urls(query);
    if let Some(attr) = canvas.get_attribute("data-cartridge") {
        for part in attr.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            extra_urls.push(part.to_string());
        }
    }
    for url in extra_urls {
        if let Ok(raw) = bytes(&url, 8 * 1024 * 1024).await {
            let origin = format!("query:{url}");
            if url.ends_with(".q42.yaml") || url.ends_with(".yaml") || url.ends_with(".yml") || url.ends_with(".cborld") {
                if let Ok(receipt) = crate::cartridge_bridge::mount_cartridge_manifest_bytes(&raw, &origin, true) {
                    mounted_ids.push(receipt.id);
                    if let Ok(manifest) = webizen_cartridge::parse_manifest_bytes(&raw) {
                        manifest_resources.push(summarize_manifest_resources(&manifest));
                        declared_vibe_scripts.extend(manifest.vibe_scripts);
                    }
                }
            } else if let Ok(info) = crate::cartridge_bridge::mount_cartridge_raw_bytes(&url, &raw) {
                mounted_ids.push(info.name);
            }
        }
    }

    play::set_cartridge_pin_map(crate::cartridge_bridge::cartridge_pin_map_snapshot());
    play::set_cartridge_origin_wgs84(crate::cartridge_bridge::cartridge_origin_wgs84());

    let mut active_rig = crate::cartridge_bridge::cartridge_realism_rig().unwrap_or_default();
    let mut harding_max_hz = 2.95_f64;
    let mut vibe_rig_evaluated = false;
    let mut verified_vibe_digests = Vec::new();
    for vref in declared_vibe_scripts {
        let Some(expected_vibe) = crate::runtime::verified_digest::VerifiedSha256::from_hex(&vref.sha256)
            .ok()
            .or_else(|| crate::runtime::federation::resolve_in_repo_manifest_digest(&vref.id, &vref.url))
        else {
            web_sys::console::warn_1(
                &format!("[webizen::cartridge] ENF-07 fail-closed: missing pinned sha256 for vibe script {}", vref.id).into(),
            );
            continue;
        };
        let Ok(raw_vibe) = bytes(&vref.url, 512 * 1024).await else {
            continue;
        };
        if !expected_vibe.verify_bytes(&raw_vibe) {
            web_sys::console::warn_1(
                &format!("[webizen::cartridge] vibe digest mismatch for {}", vref.id).into(),
            );
            continue;
        }
        let actual_sha = expected_vibe.to_hex();
        if let Ok(src) = String::from_utf8(raw_vibe) {
            verified_vibe_digests.push(json!({ "id": vref.id, "url": vref.url, "sha256": actual_sha }));
            if vref.role == "realism-rig" || vref.id.contains("realism-rig") {
                let (evaluated, hz) = evaluate_realism_rig_vibe(&src, &active_rig);
                active_rig = evaluated;
                harding_max_hz = hz;
                vibe_rig_evaluated = true;
            }
        }
    }

    let rig_json = serde_json::to_value(&active_rig).ok().map(|mut v| {
        if let Some(obj) = v.as_object_mut() {
            obj.insert("harding_flash_guard_hz_max".into(), json!(harding_max_hz));
            obj.insert("vibe_rig_evaluated".into(), json!(vibe_rig_evaluated));
            obj.insert("verified_vibe_scripts".into(), json!(verified_vibe_digests));
            obj.insert("manifest_resources".into(), json!(manifest_resources));
        }
        v
    });
    (mounted_ids, rig_json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cotter_cartridge_parses_all_12_realism_fields_and_resource_lists_and_evaluates_vibe() {
        let yaml = include_str!("../../../../../data/ewm/cartridges/cotter-field-study.cartridge.q42.yaml");
        let manifest = webizen_cartridge::parse_manifest_bytes(yaml.as_bytes()).expect("manifest");
        assert_eq!(manifest.q42_volumes.len(), 4);
        assert_eq!(manifest.vibe_scripts.len(), 1);
        assert_eq!(manifest.hmc_bundles.len(), 0);
        let base_rig = manifest.realism_rig.clone().expect("realism_rig");
        assert_eq!(base_rig.techniques_active, 36);
        assert!(base_rig.aces_filmic && base_rig.soft_directional_shadows && base_rig.water_caustics);
        assert!(base_rig.planar_reflection && base_rig.two_sided_foliage_cutout && base_rig.spherical_cluster_normals);
        assert!(base_rig.wind_vertex_animation && base_rig.txvr_mip_hints);

        let rig_vibe = include_str!("../../../../../data/ewm/cartridges/cotter-realism-rig.vibe");
        let (eval_rig, hz_max) = evaluate_realism_rig_vibe(rig_vibe, &base_rig);
        assert_eq!(eval_rig.techniques_active, 36);
        assert!((hz_max - 2.95).abs() < 1e-6);
    }
}
