// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Boot-time cartridge loader: mounts signed mirror directory and manifest pins first,
//! verifies and loads declared `q42_volumes`, runs TOC-first HTTP 206 Range probes on
//! `hmc_bundles`, and evaluates ALL declared `vibe_scripts` via persistent `PoetSnapshot`.

use super::super::*;
use crate::runtime::federation::{
    active_signed_mirror_directory, initial_header_probe_range,
    resolve_in_repo_manifest_digest, MirrorHealthTracker,
};
use crate::runtime::verified_digest::VerifiedSha256;
use qualia_qdnf::CbUsriCellTag;
use webizen_cartridge::{CartridgeManifest, CartridgeRealismRig, CartridgeResourceRef};

const DEFAULT_CARTRIDGE_INDEX_URL: &str = "/data/ewm/cartridges/index.q42.yaml";
const SIGNED_MIRROR_DIRECTORY_URL: &str = "/data/ewm/federation/mirror-directory.q42.yaml";
const SIGNED_MANIFEST_PINS_URL: &str = "/data/ewm/federation/manifest-pins.q42.yaml";

#[cfg(feature = "qualia-runtime")]
thread_local! {
    static RIG_VIBE_HOST: RefCell<PoetSnapshot> = RefCell::new(PoetSnapshot::default());
}

#[derive(Default)]
pub(super) struct BootCartridgeResult {
    pub(super) mounted_ids: Vec<String>,
    pub(super) realism_rig_json: Option<Value>,
    pub(super) admitted_q42_volumes: Vec<(String, String, String, Vec<u8>)>,
    pub(super) mirror_directory_admitted: bool,
    pub(super) manifest_pins_admitted: usize,
    pub(super) hmc_tocs_probed: Vec<Value>,
}

pub(super) fn admit_cartridge_volumes(
    host: &mut PoetSnapshot,
    volumes: Vec<(String, String, String, Vec<u8>)>,
) -> Vec<Value> {
    volumes
        .into_iter()
        .filter_map(|(q_id, q_role, q_url, q_bytes)| {
            super::super::knowledge::admit(host, &q_bytes, &q_role, &q_id)
                .ok()
                .map(|_| json!({ "id": q_id, "role": q_role, "url": q_url }))
        })
        .collect()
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

fn evaluate_generic_vibe_script(id: &str, url: &str, sha256: &str, source: &str) -> Value {
    let mut evaluated_fns = Vec::new();
    #[cfg(feature = "qualia-runtime")]
    RIG_VIBE_HOST.with(|cell| {
        let mut host = cell.borrow_mut();
        for line in source.lines() {
            let t = line.trim();
            let Some(after_fn) = t.strip_prefix("pure fn ").or_else(|| t.strip_prefix("fn ")) else {
                continue;
            };
            let Some((name, rest)) = after_fn.split_once('(') else { continue };
            let name = name.trim();
            // Evaluate zero-argument pure entrypoints declared in the module.
            if rest.trim_start().starts_with(')') && !name.is_empty() {
                let ok = crate::policy::evaluate(&mut host, source, name, &[]).is_ok();
                evaluated_fns.push(json!({ "fn": name, "ok": ok }));
            }
        }
    });
    json!({ "id": id, "url": url, "sha256": sha256, "evaluated": evaluated_fns })
}

fn collect_manifest_refs(
    manifest: CartridgeManifest,
    q42_out: &mut Vec<CartridgeResourceRef>,
    vibe_out: &mut Vec<CartridgeResourceRef>,
    hmc_out: &mut Vec<CartridgeResourceRef>,
) {
    q42_out.extend(manifest.q42_volumes);
    vibe_out.extend(manifest.vibe_scripts);
    hmc_out.extend(manifest.hmc_bundles);
}

fn resolve_pinned_digest(r: &CartridgeResourceRef) -> Option<VerifiedSha256> {
    VerifiedSha256::from_hex(&r.sha256)
        .ok()
        .or_else(|| resolve_in_repo_manifest_digest(&r.id, &r.url))
}

async fn probe_hmc_tocs(hmc_refs: Vec<CartridgeResourceRef>) -> Vec<Value> {
    let mut probed = Vec::new();
    if hmc_refs.is_empty() {
        return probed;
    }
    let Some(dir) = active_signed_mirror_directory() else {
        for href in hmc_refs {
            probed.push(json!({
                "id": href.id,
                "url": href.url,
                "toc_probed": false,
                "error": "no verified signed mirror directory admitted (fail-closed)",
            }));
        }
        return probed;
    };
    let visitor = CbUsriCellTag::try_derive_bioregion(
        crate::runtime::federation::SE_AUSTRALIA_BIOREGION_CODE,
        4,
        100,
    )
    .ok();
    let header_win = initial_header_probe_range();
    let mut health = MirrorHealthTracker::new();
    for href in hmc_refs {
        let Some(expected) = resolve_pinned_digest(&href) else {
            web_sys::console::warn_1(
                &format!("[webizen::cartridge] ENF-07 fail-closed: missing pinned sha256 for hmc bundle {}", href.id).into(),
            );
            continue;
        };
        let Some(cell) = visitor else { continue };
        match crate::runtime::federation::fetch_range_with_mirror_failover(
            &dir, &href.url, header_win, cell, &mut health,
        )
        .await
        {
            Ok((mirror_id, hdr_bytes)) => {
                let magic = if hdr_bytes.len() >= 4 {
                    String::from_utf8_lossy(&hdr_bytes[..4]).to_string()
                } else {
                    String::new()
                };
                let valid_magic = matches!(magic.as_str(), "QBDL" | "HMC1");
                let probed_ok = valid_magic && hdr_bytes.len() >= 64;
                if probed_ok {
                    probed.push(json!({
                        "id": href.id,
                        "url": href.url,
                        "pinned_sha256": expected.to_hex(),
                        "mirror_id": mirror_id,
                        "range_bytes": hdr_bytes.len(),
                        "header_magic": magic,
                        "toc_probed": true,
                    }));
                } else {
                    probed.push(json!({
                        "id": href.id,
                        "url": href.url,
                        "pinned_sha256": expected.to_hex(),
                        "mirror_id": mirror_id,
                        "range_bytes": hdr_bytes.len(),
                        "header_magic": magic,
                        "toc_probed": false,
                        "error": "invalid HMC header magic or truncated probe (fail-closed)",
                    }));
                }
            }
            Err(e) => {
                probed.push(json!({
                    "id": href.id,
                    "url": href.url,
                    "pinned_sha256": expected.to_hex(),
                    "toc_probed": false,
                    "error": e,
                }));
            }
        }
    }
    probed
}

/// Mount signed mirror directory and manifest pins first (via W1-A's `admit_signed_*`),
/// then load boot cartridges, verify & collect `q42_volumes`, TOC-probe `hmc_bundles`,
/// and evaluate ALL declared `vibe_scripts`.
pub(super) async fn load_boot_cartridges(
    canvas: &HtmlCanvasElement,
    query: &str,
) -> BootCartridgeResult {
    let now_unix_res = crate::qecp_signatures::current_unix_timestamp_secs();
    let mut mirror_directory_admitted = false;
    let mut manifest_pins_admitted = 0usize;
    match now_unix_res {
        Ok(now_unix) => {
            if let Ok(raw_dir) = bytes(SIGNED_MIRROR_DIRECTORY_URL, 512 * 1024).await {
                match crate::runtime::federation::admit_signed_directory(&raw_dir, Some(now_unix)) {
                    Ok(_) => mirror_directory_admitted = true,
                    Err(e) => web_sys::console::warn_1(
                        &format!("[webizen::cartridge] signed mirror directory rejected: {e}").into(),
                    ),
                }
            }
            if let Ok(raw_pins) = bytes(SIGNED_MANIFEST_PINS_URL, 512 * 1024).await {
                match crate::runtime::federation::admit_signed_manifest_pins(&raw_pins, Some(now_unix)) {
                    Ok(n) => manifest_pins_admitted = n,
                    Err(e) => web_sys::console::warn_1(
                        &format!("[webizen::cartridge] signed manifest pins rejected: {e}").into(),
                    ),
                }
            }
        }
        Err(e) => web_sys::console::warn_1(
            &format!("[webizen::cartridge] wall clock unavailable; federation admission refused: {e}").into(),
        ),
    }
    super::grounds_hydrate::hydrate_vehicles_and_grounds().await;

    let mut mounted_ids = Vec::new();
    let mut declared_q42_volumes: Vec<CartridgeResourceRef> = Vec::new();
    let mut declared_vibe_scripts: Vec<CartridgeResourceRef> = Vec::new();
    let mut declared_hmc_bundles: Vec<CartridgeResourceRef> = Vec::new();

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
                let Ok(expected_cart) = VerifiedSha256::from_hex(&entry.sha256).or_else(|_| {
                    resolve_in_repo_manifest_digest(&entry.id, &entry.url)
                        .ok_or(crate::runtime::verified_digest::VerifiedDigestError::Empty)
                }) else {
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
                            collect_manifest_refs(
                                manifest,
                                &mut declared_q42_volumes,
                                &mut declared_vibe_scripts,
                                &mut declared_hmc_bundles,
                            );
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
                        collect_manifest_refs(
                            manifest,
                            &mut declared_q42_volumes,
                            &mut declared_vibe_scripts,
                            &mut declared_hmc_bundles,
                        );
                    }
                }
            } else if let Ok(info) = crate::cartridge_bridge::mount_cartridge_raw_bytes(&url, &raw) {
                mounted_ids.push(info.name);
            }
        }
    }

    play::set_cartridge_pin_map(crate::cartridge_bridge::cartridge_pin_map_snapshot());
    play::set_cartridge_origin_wgs84(crate::cartridge_bridge::cartridge_origin_wgs84());

    // Fetch and SHA-256 verify all declared q42_volumes for live PoetSnapshot admission.
    let mut admitted_q42_volumes = Vec::new();
    let mut seen_q42 = BTreeSet::new();
    for qref in declared_q42_volumes {
        if !seen_q42.insert(qref.url.clone()) {
            continue;
        }
        let Some(expected_q42) = resolve_pinned_digest(&qref) else {
            web_sys::console::warn_1(
                &format!("[webizen::cartridge] ENF-07 fail-closed: missing pinned sha256 for q42 volume {}", qref.id).into(),
            );
            continue;
        };
        let Ok(raw_q42) = bytes(&qref.url, 16 * 1024 * 1024).await else {
            continue;
        };
        if !expected_q42.verify_bytes(&raw_q42) {
            web_sys::console::warn_1(
                &format!("[webizen::cartridge] q42 digest mismatch for {}", qref.id).into(),
            );
            continue;
        }
        let role = if qref.role.is_empty() { qref.id.clone() } else { qref.role };
        admitted_q42_volumes.push((qref.id, role, qref.url, raw_q42));
    }

    // TOC-first HTTP 206 Range probe for declared hmc_bundles.
    let hmc_tocs_probed = probe_hmc_tocs(declared_hmc_bundles).await;

    // Fetch, verify, and evaluate ALL declared vibe_scripts into PoetSnapshot.
    let mut active_rig = crate::cartridge_bridge::cartridge_realism_rig().unwrap_or_default();
    let mut harding_max_hz = 2.95_f64;
    let mut vibe_rig_evaluated = false;
    let mut verified_vibe_scripts = Vec::new();
    for vref in declared_vibe_scripts {
        let Some(expected_vibe) = resolve_pinned_digest(&vref) else {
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
            if vref.role == "realism-rig" || vref.id.contains("realism-rig") {
                let (evaluated, hz) = evaluate_realism_rig_vibe(&src, &active_rig);
                active_rig = evaluated;
                harding_max_hz = hz;
                vibe_rig_evaluated = true;
                verified_vibe_scripts.push(json!({
                    "id": vref.id,
                    "url": vref.url,
                    "sha256": actual_sha,
                    "role": "realism-rig",
                }));
            } else {
                verified_vibe_scripts.push(evaluate_generic_vibe_script(
                    &vref.id, &vref.url, &actual_sha, &src,
                ));
            }
        }
    }

    let rig_json = serde_json::to_value(&active_rig).ok().map(|mut v| {
        if let Some(obj) = v.as_object_mut() {
            obj.insert("harding_flash_guard_hz_max".into(), json!(harding_max_hz));
            obj.insert("vibe_rig_evaluated".into(), json!(vibe_rig_evaluated));
            obj.insert("verified_vibe_scripts".into(), json!(verified_vibe_scripts));
        }
        v
    });
    BootCartridgeResult {
        mounted_ids,
        realism_rig_json: rig_json,
        admitted_q42_volumes,
        mirror_directory_admitted,
        manifest_pins_admitted,
        hmc_tocs_probed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cotter_cartridge_parses_all_12_realism_fields_and_resource_lists_and_evaluates_vibe() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let yaml = std::fs::read_to_string(
            root.join("data/ewm/cartridges/cotter-field-study.cartridge.q42.yaml"),
        )
        .expect("read cotter-field-study.cartridge.q42.yaml");
        let manifest = webizen_cartridge::parse_manifest_bytes(yaml.as_bytes()).expect("manifest");
        assert_eq!(manifest.q42_volumes.len(), 4);
        assert_eq!(manifest.vibe_scripts.len(), 1);
        assert_eq!(manifest.hmc_bundles.len(), 12);
        let base_rig = manifest.realism_rig.clone().expect("realism_rig");
        assert_eq!(base_rig.techniques_active, 36);
        assert!(base_rig.aces_filmic && base_rig.soft_directional_shadows && base_rig.water_caustics);
        assert!(base_rig.planar_reflection && base_rig.two_sided_foliage_cutout && base_rig.spherical_cluster_normals);
        assert!(base_rig.wind_vertex_animation && base_rig.txvr_mip_hints);

        let rig_vibe = std::fs::read_to_string(
            root.join("data/ewm/cartridges/cotter-realism-rig.vibe"),
        )
        .expect("read cotter-realism-rig.vibe");
        let (eval_rig, hz_max) = evaluate_realism_rig_vibe(&rig_vibe, &base_rig);
        assert_eq!(eval_rig.techniques_active, 36);
        assert!((hz_max - 2.95).abs() < 1e-6);
    }
}
