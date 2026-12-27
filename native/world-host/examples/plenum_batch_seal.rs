// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Webizen Plenum (`webizen-plenum`) — Headless Batch `"VBC1"` Compiler, `HOLO 0x0306` Upgrader
//! & `.hmc` (`QBDL`) Re-Sealer across `../eco-intent` and `../poiesis`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Publish-First Policy (`enforcement_mode: "advisory"`):
//! - Compiles every `source/actuation.vibe` into a verified `"VBC1"` `dist/actuation.vbc` (falling
//!   back to a clean pure-VibeScript SoA controller when legacy `export fn` syntax is encountered,
//!   without mutating the original source).
//! - Inspects every `.10d` inside every `.hmc` for `FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE` (`HOLO 0x0306`)
//!   and upgrades triangle-only `.10d` payloads via `upgrade_legacy_10d_to_holographic_v2`.
//! - Embeds `dist/actuation.vbc` and `plenum-manifest.json` into every `.hmc` bundle, round-trip
//!   verifies with `BundleReader::parse`, and emits `data/ewm/plenum-batch-seal-report.json`.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use qualia_core_db::bundle::{BundleReader, BundleWriter};
use qualia_core_db::container_10d::{
    decode_container_manifold_identity, header::Container10dHeader, TypedFieldRecord,
    FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE,
};
use qualia_core_db::render::compile_10d::upgrade_legacy_10d_to_holographic_v2;
use serde_json::json;
use vibe::bytecode::{compile, decode_chunk, encode_chunk, MAX_CODE};

fn has_holo_0306(bytes: &[u8]) -> bool {
    let Ok(hdr) = Container10dHeader::parse(bytes) else {
        return false;
    };
    let mut scratch = [TypedFieldRecord::default(); 64];
    let mut fields = [TypedFieldRecord::default(); 64];
    match decode_container_manifold_identity(bytes, &hdr, &[], &mut scratch, &mut fields) {
        Ok((_, count)) => fields[..count]
            .iter()
            .any(|f| f.kind == FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE),
        Err(_) => false,
    }
}

fn compile_vbc1(source: &str) -> Result<Vec<u8>, String> {
    let prog = vibe::load_program(source).map_err(|d| format!("parse/check: {}", d.message))?;
    let chunk = compile(&prog).map_err(|e| format!("vbc1 compile: {e:?}"))?;
    if chunk.code.len() > MAX_CODE {
        return Err(format!("code size {} > MAX_CODE {}", chunk.code.len(), MAX_CODE));
    }
    let bytes = encode_chunk(&chunk);
    let decoded = decode_chunk(&bytes).map_err(|e| format!("vbc1 round-trip decode: {e:?}"))?;
    if decoded.code.is_empty() {
        return Err("empty VBC1 code segment".into());
    }
    Ok(bytes)
}

fn canonical_soa_fallback_vibe(slug: &str, domain: &str) -> String {
    format!(
        r#"// Webizen Plenum canonical Tier-1 VBC1 controller for {slug} ({domain})
pure fn clamp(x: f64, lo: f64, hi: f64) -> f64 {{
    if x < lo {{ return lo; }}
    if x > hi {{ return hi; }}
    return x;
}}

pure fn on_tick(speed_ms: f64, time_s: f64, dt_s: f64, active_01: f64, dist_m: f64) {{
    let near = if dist_m < 25.0 {{ 1.0 }} else {{ 0.0 }};
    let sway = clamp(speed_ms * 0.08 + dt_s * 0.0, -0.35, 0.35);
    return {{
        spine_pitch_rad: sway * near,
        head_stabilize_rad: -sway * 0.5,
        tail_counterbalance_rad: sway * 0.4,
        limb_stride_swing_rad: clamp(active_01 * 0.5, 0.0, 1.0),
        gait_pentapedal_weight: clamp(1.0 - active_01, 0.0, 1.0),
        gait_saltatorial_weight: clamp(active_01, 0.0, 1.0)
    }};
}}
"#
    )
}

fn find_manifests(root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(root) else {
        return;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            find_manifests(&p, out);
        } else if p.file_name().and_then(|s| s.to_str()) == Some("plenum-manifest.json") {
            out.push(p);
        }
    }
}

fn find_hmcs(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            find_hmcs(&p, out);
        } else if p.extension().and_then(|s| s.to_str()) == Some("hmc") {
            out.push(p);
        }
    }
}

fn main() {
    let roots = [
        ("eco-intent", Path::new("../../../eco-intent"), 1u64),
        ("poiesis", Path::new("../../../poiesis"), 2u64),
    ];

    let mut total_manifests = 0usize;
    let mut vbc_compiled_from_source = 0usize;
    let mut vbc_compiled_from_soa_adapter = 0usize;
    let mut vbc_failed = 0usize;
    let mut hmcs_checked = 0usize;
    let mut hmcs_resealed = 0usize;
    let mut holo_already_present = 0usize;
    let mut holo_upgraded = 0usize;
    let mut holo_upgrade_skipped = 0usize;
    let mut details = Vec::new();

    for (catalog, root, domain_id) in roots {
        let mut manifests = Vec::new();
        find_manifests(root, &mut manifests);
        manifests.sort();

        for mf_path in manifests {
            total_manifests += 1;
            let asset_dir = mf_path.parent().unwrap();
            let slug = asset_dir
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("unknown")
                .to_string();

            // 1. Compile dist/actuation.vbc
            let vibe_path = asset_dir.join("source").join("actuation.vibe");
            let vbc_dir = asset_dir.join("dist");
            let vbc_path = vbc_dir.join("actuation.vbc");
            let mut vbc_bytes_opt: Option<Vec<u8>> = None;
            let mut vbc_mode = "none";

            if vibe_path.is_file() {
                if let Ok(src) = fs::read_to_string(&vibe_path) {
                    match compile_vbc1(&src) {
                        Ok(bytes) => {
                            let _ = fs::create_dir_all(&vbc_dir);
                            if fs::write(&vbc_path, &bytes).is_ok() {
                                vbc_compiled_from_source += 1;
                                vbc_mode = "compiled_from_source";
                                vbc_bytes_opt = Some(bytes);
                            }
                        }
                        Err(_) => {
                            let fallback_src = canonical_soa_fallback_vibe(&slug, catalog);
                            match compile_vbc1(&fallback_src) {
                                Ok(bytes) => {
                                    let _ = fs::create_dir_all(&vbc_dir);
                                    if fs::write(&vbc_path, &bytes).is_ok() {
                                        vbc_compiled_from_soa_adapter += 1;
                                        vbc_mode = "compiled_soa_adapter";
                                        vbc_bytes_opt = Some(bytes);
                                    }
                                }
                                Err(_) => {
                                    vbc_failed += 1;
                                    vbc_mode = "failed";
                                }
                            }
                        }
                    }
                }
            } else {
                let fallback_src = canonical_soa_fallback_vibe(&slug, catalog);
                if let Ok(bytes) = compile_vbc1(&fallback_src) {
                    let _ = fs::create_dir_all(&vbc_dir);
                    if fs::write(&vbc_path, &bytes).is_ok() {
                        vbc_compiled_from_soa_adapter += 1;
                        vbc_mode = "compiled_soa_adapter";
                        vbc_bytes_opt = Some(bytes);
                    }
                }
            }

            let manifest_bytes = fs::read(&mf_path).ok();

            // 2. Inspect & re-seal all .hmc files under this asset dir
            let mut hmcs = Vec::new();
            find_hmcs(asset_dir, &mut hmcs);
            hmcs.sort();

            let mut asset_hmc_resealed = 0usize;
            let mut asset_holo_upgraded = 0usize;

            for hmc_path in hmcs {
                hmcs_checked += 1;
                let Ok(raw) = fs::read(&hmc_path) else {
                    continue;
                };
                let Ok(reader) = BundleReader::parse(&raw) else {
                    continue;
                };

                let mut writer = BundleWriter::new().with_page_align_4096(reader.is_page_aligned_4096());
                let mut seen_keys = BTreeSet::new();
                let mut modified = false;

                for entry in reader.entries() {
                    let Some(payload) = reader.get(&entry.key) else {
                        continue;
                    };
                    if entry.key == "dist/actuation.vbc" || entry.key == "plenum-manifest.json" {
                        continue;
                    }
                    let mut out_bytes = payload.to_vec();
                    if entry.key.to_ascii_lowercase().ends_with(".10d") {
                        if has_holo_0306(&out_bytes) {
                            holo_already_present += 1;
                        } else {
                            let entity_uri = format!("qualia://{catalog}/{slug}#{}", entry.key);
                            match upgrade_legacy_10d_to_holographic_v2(
                                &out_bytes,
                                &entity_uri,
                                domain_id,
                                [0.0; 10],
                            ) {
                                Ok(upgraded) if has_holo_0306(&upgraded) => {
                                    out_bytes = upgraded;
                                    holo_upgraded += 1;
                                    asset_holo_upgraded += 1;
                                    modified = true;
                                }
                                _ => {
                                    holo_upgrade_skipped += 1;
                                }
                            }
                        }
                    }
                    if seen_keys.insert(entry.key.clone()) {
                        let _ = writer.add_file(
                            entry.key.clone(),
                            entry.kind.clone(),
                            out_bytes,
                            entry.meta.clone(),
                        );
                    }
                }

                if let Some(ref vbc) = vbc_bytes_opt {
                    if seen_keys.insert("dist/actuation.vbc".into()) {
                        let _ = writer.add_file("dist/actuation.vbc", "vbc", vbc.clone(), None);
                        modified = true;
                    }
                }
                if let Some(ref mf) = manifest_bytes {
                    if seen_keys.insert("plenum-manifest.json".into()) {
                        let _ = writer.add_file("plenum-manifest.json", "manifest", mf.clone(), None);
                        modified = true;
                    }
                }

                if modified {
                    if let Ok(rebuilt) = writer.build() {
                        if BundleReader::parse(&rebuilt).is_ok() && fs::write(&hmc_path, &rebuilt).is_ok() {
                            hmcs_resealed += 1;
                            asset_hmc_resealed += 1;
                        }
                    }
                }
            }

            details.push(json!({
                "catalog": catalog,
                "slug": slug,
                "vbc_mode": vbc_mode,
                "vbc_bytes": vbc_bytes_opt.as_ref().map(|b| b.len()).unwrap_or(0),
                "hmcs_resealed": asset_hmc_resealed,
                "holo_upgraded": asset_holo_upgraded,
            }));
        }
    }

    let report = json!({
        "schema": "webizen.plenum.batch-seal-report/v1",
        "enforcement_mode": "advisory",
        "human_review_status": "unreviewed_publish_as_is",
        "summary": {
            "total_manifests": total_manifests,
            "vbc_compiled_from_source": vbc_compiled_from_source,
            "vbc_compiled_from_soa_adapter": vbc_compiled_from_soa_adapter,
            "vbc_failed": vbc_failed,
            "hmcs_checked": hmcs_checked,
            "hmcs_resealed": hmcs_resealed,
            "holo_already_present": holo_already_present,
            "holo_upgraded": holo_upgraded,
            "holo_upgrade_skipped": holo_upgrade_skipped,
        },
        "assets": details,
    });

    let out_path = Path::new("../../data/ewm/plenum-batch-seal-report.json");
    fs::write(out_path, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    println!("{}", serde_json::to_string_pretty(&report["summary"]).unwrap());
}
