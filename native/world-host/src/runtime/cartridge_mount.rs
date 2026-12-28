// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Runtime cartridge hot-mount adapter wiring `CartridgeDeck` into live `World` state
//! (`.q42.yaml`, `.cborld`, `.q42`, `.vibe`, `.n3`, `.10d`, `.hmc`, `.emf`, `.m64`, `.qac`
//! with non-destructive slot appending and fail-closed validation).

use super::*;
use qualia_core_db::modalities::logic::v19_n3_runtime::parse_n3_facts;
use qualia_core_db::q42::emf_container::EmfContainerReader;
use qualia_core_db::q42::m64_matter::{M64PayloadInterval, M64ReadLimits, M64Reader};
use webizen_cartridge::ContainerKind;

const MAX_CARTRIDGE_FILE_BYTES: usize = 64 * 1024 * 1024;
const MAX_CARTRIDGE_CHUNKS: usize = 16_384;
const MAX_CARTRIDGE_RECORDS: u64 = 4_000_000;

/// Parsed summary returned by [`parse_n3_cartridge`], [`parse_emf_cartridge`],
/// [`parse_m64_cartridge`], and [`parse_qac_header`].
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ParsedDropSummary {
    pub(crate) kind: &'static str,
    pub(crate) receipt: Value,
    pub(crate) message: String,
}

pub(crate) fn parse_n3_cartridge(name: &str, bytes: &[u8]) -> Result<ParsedDropSummary, String> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| format!("N3 cartridge '{name}' is not valid UTF-8"))?;
    if text.trim().is_empty() {
        return Err(format!("N3 cartridge '{name}' is empty"));
    }
    let facts = parse_n3_facts(text)
        .map_err(|e| format!("Malformed N3 cartridge '{name}': {e}"))?;
    if facts.is_empty() {
        return Err(format!(
            "N3 cartridge '{name}' contained zero valid ground triples"
        ));
    }
    let sample: Vec<Value> = facts
        .iter()
        .take(16)
        .map(|f| json!({ "s": f.subject, "p": f.predicate, "o": f.object, "literal": f.object_is_literal }))
        .collect();
    Ok(ParsedDropSummary {
        kind: "n3",
        receipt: json!({
            "name": name,
            "bytes": bytes.len(),
            "triple_count": facts.len(),
            "sample": sample,
        }),
        message: format!(
            "Mounted N3Logic cartridge '{name}' ({} verified triples, {} bytes).",
            facts.len(),
            bytes.len()
        ),
    })
}

pub(crate) fn parse_emf_cartridge(name: &str, bytes: &[u8]) -> Result<ParsedDropSummary, String> {
    let reader = EmfContainerReader::parse(bytes)
        .map_err(|e| format!("Malformed EMF64 cartridge '{name}': {e:?}"))?;
    let h = reader.header();
    Ok(ParsedDropSummary {
        kind: "emf64",
        receipt: json!({
            "name": name,
            "bytes": bytes.len(),
            "version": h.version,
            "flags": h.flags,
            "chunk_count": reader.chunk_count(),
            "grid_dims_bricks": h.grid_dims_bricks,
            "voxel_size_meters": h.voxel_size_meters,
            "origin_meters": h.origin_meters,
        }),
        message: format!(
            "Mounted EMF64 field cartridge '{name}' (v{}, {} chunks, voxel {} m).",
            h.version,
            reader.chunk_count(),
            h.voxel_size_meters
        ),
    })
}

pub(crate) fn parse_m64_cartridge(name: &str, bytes: &[u8]) -> Result<ParsedDropSummary, String> {
    if bytes.len() < 64 {
        return Err(format!(
            "Malformed M64 cartridge '{name}': truncated header ({} bytes < 64)",
            bytes.len()
        ));
    }
    let chunk_hint = u64::from_le_bytes([
        bytes[48], bytes[49], bytes[50], bytes[51], bytes[52], bytes[53], bytes[54], bytes[55],
    ]) as usize;
    let scratch_len = chunk_hint.max(1).min(MAX_CARTRIDGE_CHUNKS);
    let mut scratch = vec![M64PayloadInterval::default(); scratch_len];
    let limits = M64ReadLimits {
        max_file_bytes: MAX_CARTRIDGE_FILE_BYTES,
        max_chunks: MAX_CARTRIDGE_CHUNKS,
        max_records: MAX_CARTRIDGE_RECORDS,
    };
    let reader = M64Reader::parse(bytes, limits, &mut scratch)
        .map_err(|e| format!("Malformed M64 cartridge '{name}': {e:?}"))?;
    let h = reader.header();
    let ver = reader.verification();
    Ok(ParsedDropSummary {
        kind: "m64",
        receipt: json!({
            "name": name,
            "bytes": bytes.len(),
            "version": h.version,
            "chunk_count": h.chunk_count,
            "total_records": ver.total_records,
            "spatial_origin": h.spatial_origin,
            "elevation_datum": h.elevation_datum,
            "container_flags": h.container_flags,
        }),
        message: format!(
            "Mounted M64 matter cartridge '{name}' (v{}, {} chunks, {} records).",
            h.version, h.chunk_count, ver.total_records
        ),
    })
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn validate_qac_magic_and_size(name: &str, bytes: &[u8]) -> Result<ParsedDropSummary, String> {
    if bytes.len() < 16 || &bytes[0..8] != b"qac\0\0\0\0\0" {
        return Err(format!("Malformed QAC cartridge '{name}': invalid magic or truncated header"));
    }
    let sample_rate_hz = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    Ok(ParsedDropSummary {
        kind: "qac",
        receipt: json!({
            "name": name,
            "bytes": bytes.len(),
            "sample_rate_hz": sample_rate_hz,
        }),
        message: format!("Validated QAC cartridge '{name}' ({} bytes).", bytes.len()),
    })
}

fn append_receipt_entry(receipt: &mut Value, bucket: &str, mut entry: Value, sha256: &str) {
    if let Some(obj) = entry.as_object_mut() {
        obj.insert("sha256".into(), json!(sha256));
    }
    if !receipt["mounted_drop_cartridges"].is_object() {
        receipt["mounted_drop_cartridges"] = json!({});
    }
    if !receipt["mounted_drop_cartridges"][bucket].is_array() {
        receipt["mounted_drop_cartridges"][bucket] = json!([]);
    }
    if let Some(arr) = receipt["mounted_drop_cartridges"][bucket].as_array_mut() {
        arr.push(entry);
    }
}

pub(crate) fn mount_cartridge_bytes_into_world(
    state: &Shared,
    name: &str,
    bytes: &[u8],
) -> Result<String, JsValue> {
    let info = crate::cartridge_bridge::mount_cartridge_raw_bytes(name, bytes).map_err(err)?;
    let mut w = state
        .try_borrow_mut()
        .map_err(|_| err("World state busy; retry cartridge insert"))?;
    match info.kind.as_str() {
        k if k == ContainerKind::YamlLdQ42.as_str()
            || k == ContainerKind::CborLd.as_str()
            || k == ContainerKind::CartridgeManifestJson.as_str() =>
        {
            let receipt = crate::cartridge_bridge::mount_cartridge_manifest_bytes(
                bytes,
                &format!("drop:{name}"),
                true,
            )
            .map_err(err)?;
            play::set_cartridge_pin_map(crate::cartridge_bridge::cartridge_pin_map_snapshot());
            play::set_cartridge_origin_wgs84(crate::cartridge_bridge::cartridge_origin_wgs84());
            if let Some(rig) = crate::cartridge_bridge::cartridge_realism_rig() {
                w.portal.set_exposure_compensation(rig.exposure_ev.clamp(-8.0, 8.0));
                if let Ok(val) = serde_json::to_value(&rig) {
                    w.receipt["spatial_runtime"]["realism_rig"] = val;
                }
            }
            Ok(format!(
                "Mounted cartridge '{}' ({} assets, {} species).",
                receipt.title, receipt.asset_count, receipt.species_count
            ))
        }
        k if k == ContainerKind::Q42.as_str() => {
            let tag = name.trim_end_matches(".q42");
            knowledge::admit(&mut w.host, bytes, tag, name).map_err(err)?;
            Ok(format!("Admitted Q42 volume '{name}' ({} bytes).", bytes.len()))
        }
        k if k == ContainerKind::N3Logic.as_str() => {
            let parsed = parse_n3_cartridge(name, bytes).map_err(err)?;
            append_receipt_entry(&mut w.receipt, parsed.kind, parsed.receipt, &info.sha256);
            Ok(parsed.message)
        }
        k if k == ContainerKind::Emf64.as_str() => {
            let parsed = parse_emf_cartridge(name, bytes).map_err(err)?;
            append_receipt_entry(&mut w.receipt, parsed.kind, parsed.receipt, &info.sha256);
            Ok(parsed.message)
        }
        k if k == ContainerKind::M64.as_str() => {
            let parsed = parse_m64_cartridge(name, bytes).map_err(err)?;
            append_receipt_entry(&mut w.receipt, parsed.kind, parsed.receipt, &info.sha256);
            Ok(parsed.message)
        }
        k if k == ContainerKind::Qac.as_str() => {
            let mut reader = qualia_core_db::QualiaPortal::new_qac_reader();
            let meta_js = reader
                .load_qac(bytes, 0)
                .map_err(|e| err(format!("Malformed QAC cartridge '{name}': {e:?}")))?;
            let sr_hz = reader.qac_sample_rate_hz();
            if sr_hz == 0 {
                return Err(err(format!("Malformed QAC cartridge '{name}': zero sample rate")));
            }
            let record_count = js_sys::Reflect::get(&meta_js, &"record_count".into())
                .ok()
                .and_then(|v| v.as_f64().map(|n| n as u64))
                .unwrap_or(0);
            let entry = json!({
                "name": name,
                "bytes": bytes.len(),
                "sample_rate_hz": sr_hz,
                "record_count": record_count,
            });
            append_receipt_entry(&mut w.receipt, "qac", entry, &info.sha256);
            Ok(format!(
                "Mounted QAC audio cartridge '{name}' ({sr_hz} Hz, {record_count} records)."
            ))
        }
        k if k == ContainerKind::VibeScript.as_str() => {
            let src = String::from_utf8(bytes.to_vec()).map_err(err)?;
            let w_ref = &mut *w;
            let _ = policy::evaluate(&mut w_ref.host, &src, "world_settings", &[]);
            vibe_theme::evaluate_and_apply_vibe_theme(&mut w_ref.host, &src, &w_ref.canvas);
            w_ref.source = src;
            Ok(format!("Loaded VibeScript cartridge '{name}' ({} bytes).", bytes.len()))
        }
        k if k == ContainerKind::TenD.as_str() || k == ContainerKind::Hmc.as_str() => {
            let base_id = name
                .trim_end_matches(".10d")
                .trim_end_matches(".hmc")
                .to_string();
            let slot_id = if w.scene.assets.iter().any(|a| a.id == base_id) {
                format!("{base_id}-{}", &info.sha256[..8.min(info.sha256.len())])
            } else {
                base_id
            };
            let asset = Asset {
                id: slot_id.clone(),
                url: format!("/drop/{name}"),
                colour: [1.0, 1.0, 1.0, 1.0],
                sha256: info.sha256.clone(),
                placements: Vec::new(),
            };
            let handle = stream::slot_sync::with_slot_tracker_mut(|tracker| {
                tracker.upsert_slot(
                    &mut w.portal,
                    &slot_id,
                    bytes,
                    &info.sha256,
                    asset.colour,
                    0,
                    &[],
                )
            })
            .map_err(err)?;
            w.scene.assets.push(asset);
            append_receipt_entry(
                &mut w.receipt,
                if info.kind == ContainerKind::Hmc.as_str() { "hmc" } else { "10d" },
                json!({
                    "id": slot_id,
                    "name": name,
                    "bytes": bytes.len(),
                    "generation": handle.1.generation,
                }),
                &info.sha256,
            );
            Ok(format!(
                "Appended {} slot '{slot_id}' ({} bytes, non-destructive).",
                if info.kind == ContainerKind::Hmc.as_str() { "HMC" } else { "10D" },
                bytes.len()
            ))
        }
        other => Err(err(format!(
            "Unsupported cartridge container kind '{other}' for '{name}'"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn n3_emf_m64_and_qac_drops_fail_closed_on_malformed_bytes() {
        assert!(parse_n3_cartridge("empty.n3", b"   ").is_err());
        assert!(parse_n3_cartridge("bad_utf8.n3", &[0xFF, 0xFE]).is_err());
        assert!(parse_n3_cartridge("no_triples.n3", b"@prefix ex: <https://example.org/> .").is_err());
        let ok_n3 = parse_n3_cartridge(
            "valid.n3",
            b"<https://webizen.au/a> <https://webizen.au/p> <https://webizen.au/b> .",
        )
        .expect("valid N3 triple");
        assert_eq!(ok_n3.receipt["triple_count"], 1);

        assert!(parse_emf_cartridge("bad.emf", b"Q42EMF64short").is_err());
        assert!(parse_m64_cartridge("bad.m64", b"m64\0short").is_err());
        assert!(validate_qac_magic_and_size("bad.qac", b"not-qac").is_err());

        let mut receipt = json!({});
        append_receipt_entry(&mut receipt, "n3", json!({"name": "a.n3"}), "aa");
        append_receipt_entry(&mut receipt, "n3", json!({"name": "b.n3"}), "bb");
        assert_eq!(receipt["mounted_drop_cartridges"]["n3"].as_array().unwrap().len(), 2);
    }
}
