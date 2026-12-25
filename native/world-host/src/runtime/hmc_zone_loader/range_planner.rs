//! Selective `.hmc` byte-range fetch planner (LOD, KTX2 mip prefixes, and TOC optical metadata).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::directory_probe::{
    is_10d_entry, is_emf_entry, is_pbr_10d_key, is_q42_entry, is_runtime_vibe_key, is_vibe_entry,
    select_primary_10d_entry,
};
use super::policy::HmcFetchPolicy;
use super::types::{
    HmcInlineOpticalEnvelope, SelectiveFetchItem, SelectiveFetchKind, SelectiveHmcPlan,
};
use super::{
    EMF_HEADER_PREFIX_BYTES, MAX_10D_ENTRY_BYTES, MAX_FULL_EMF_ENTRY_BYTES, MAX_Q42_ENTRY_BYTES,
    MAX_VIBE_ENTRY_BYTES,
};
use crate::runtime::stream::selection::{select_lod_for_distance, LodLevel};
use qualia_core_db::bundle::BundleEntry;
use std::collections::BTreeMap;

/// Decode a named float scalar from JSON or binary CBOR `BundleEntry::meta` without heap panic.
fn extract_meta_scalar_f64(meta: &[u8], key: &str) -> Option<f64> {
    if let Ok(val) = serde_json::from_slice::<serde_json::Value>(meta) {
        if let Some(n) = val
            .get("inline_envelope")
            .and_then(|env| env.get(key))
            .and_then(|v| v.as_f64())
            .or_else(|| val.get(key).and_then(|v| v.as_f64()))
        {
            if n.is_finite() {
                return Some(n);
            }
        }
    }
    let key_bytes = key.as_bytes();
    if key_bytes.is_empty() || key_bytes.len() > 255 || meta.len() <= key_bytes.len() + 1 {
        return None;
    }
    for pos in 0..meta.len().saturating_sub(key_bytes.len()) {
        if &meta[pos..pos + key_bytes.len()] != key_bytes {
            continue;
        }
        let header_ok = if key_bytes.len() < 24 {
            pos >= 1 && meta[pos - 1] == (0x60 | (key_bytes.len() as u8))
        } else {
            pos >= 2 && meta[pos - 2] == 0x78 && usize::from(meta[pos - 1]) == key_bytes.len()
        };
        if !header_ok {
            continue;
        }
        let val_pos = pos + key_bytes.len();
        if val_pos >= meta.len() {
            continue;
        }
        let tag = meta[val_pos];
        let parsed = match tag {
            0xfb if val_pos + 9 <= meta.len() => {
                let mut arr = [0u8; 8];
                arr.copy_from_slice(&meta[val_pos + 1..val_pos + 9]);
                Some(f64::from_be_bytes(arr))
            }
            0xfa if val_pos + 5 <= meta.len() => {
                let mut arr = [0u8; 4];
                arr.copy_from_slice(&meta[val_pos + 1..val_pos + 5]);
                Some(f32::from_be_bytes(arr) as f64)
            }
            0x00..=0x17 => Some(f64::from(tag)),
            0x18 if val_pos + 2 <= meta.len() => Some(f64::from(meta[val_pos + 1])),
            0x19 if val_pos + 3 <= meta.len() => {
                Some(f64::from(u16::from_be_bytes([meta[val_pos + 1], meta[val_pos + 2]])))
            }
            _ => None,
        };
        if let Some(v) = parsed.filter(|n| n.is_finite()) {
            return Some(v);
        }
    }
    None
}

/// Extract inline medium/water optical scalars (`epsilon_relative`, `conductivity_s_per_m`)
/// from `.hmc` TOC `BundleEntry::meta` (defaulting to `78.4` and `0.012`, `RIV-07`).
pub fn extract_inline_optical_envelope(entries: &[BundleEntry]) -> HmcInlineOpticalEnvelope {
    let mut env = HmcInlineOpticalEnvelope::default();
    for entry in entries {
        let Some(ref meta) = entry.meta else {
            continue;
        };
        if let Some(eps) = extract_meta_scalar_f64(meta, "epsilon_relative") {
            env.epsilon_relative = eps;
            env.from_toc_meta = true;
        }
        if let Some(cond) = extract_meta_scalar_f64(meta, "conductivity_s_per_m") {
            env.conductivity_s_per_m = cond;
            env.from_toc_meta = true;
        }
    }
    env
}

fn extract_ktx2_mip_prefix_spec(
    meta: Option<&[u8]>,
    max_texture_dim: u32,
    distance_m: f32,
) -> Option<(u8, u64)> {
    let raw = meta?;
    let val: serde_json::Value = serde_json::from_slice(raw).ok()?;
    let base_w = val.get("base_width").and_then(|v| v.as_u64()).unwrap_or(2048) as u32;
    let base_h = val.get("base_height").and_then(|v| v.as_u64()).unwrap_or(2048) as u32;
    let base_dim = base_w.max(base_h).max(1);
    let prefixes = val.get("mip_prefix_lengths").and_then(|v| v.as_array())?;
    if prefixes.is_empty() {
        return None;
    }
    let mut mip_floor = 0usize;
    let mut dim = base_dim;
    let cap = max_texture_dim.max(64);
    while dim > cap && mip_floor + 1 < prefixes.len() {
        dim /= 2;
        mip_floor += 1;
    }
    let dist_mip = if !distance_m.is_finite() || distance_m >= 180.0 {
        4usize
    } else if distance_m >= 110.0 {
        3usize
    } else if distance_m >= 50.0 {
        2usize
    } else if distance_m >= 20.0 {
        1usize
    } else {
        0usize
    };
    let chosen_mip = mip_floor.max(dist_mip).min(prefixes.len() - 1);
    let prefix_len = prefixes[chosen_mip].as_u64()?;
    if prefix_len == 0 {
        return None;
    }
    Some((chosen_mip as u8, prefix_len))
}

fn select_single_10d_for_lod<'a>(
    entries: &'a [BundleEntry],
    target_lod: LodLevel,
) -> Option<(&'a BundleEntry, SelectiveFetchKind)> {
    let valid_10d: Vec<&BundleEntry> = entries
        .iter()
        .filter(|e| {
            is_10d_entry(e)
                && e.length > 0
                && e.length <= MAX_10D_ENTRY_BYTES as u64
                && !e.key.to_ascii_lowercase().contains("rhizosphere")
        })
        .collect();
    if valid_10d.is_empty() {
        return None;
    }

    let primary = select_primary_10d_entry(entries).map(|e| (e, SelectiveFetchKind::Primary10d));
    let lod0 = valid_10d
        .iter()
        .copied()
        .filter(|e| e.key.to_ascii_lowercase().contains("lod0"))
        .min_by_key(|e| (is_pbr_10d_key(&e.key) as u8, e.length, e.offset))
        .map(|e| (e, SelectiveFetchKind::Lod10d(0)));
    let lod1 = valid_10d
        .iter()
        .copied()
        .filter(|e| e.key.to_ascii_lowercase().contains("lod1"))
        .min_by_key(|e| {
            let lower = e.key.to_ascii_lowercase();
            let not_aboveground = u8::from(!lower.contains("aboveground"));
            (not_aboveground, is_pbr_10d_key(&e.key) as u8, e.length, e.offset)
        })
        .map(|e| (e, SelectiveFetchKind::Lod10d(1)));
    let lod2 = valid_10d
        .iter()
        .copied()
        .filter(|e| e.key.to_ascii_lowercase().contains("lod2"))
        .min_by_key(|e| (is_pbr_10d_key(&e.key) as u8, e.length, e.offset))
        .map(|e| (e, SelectiveFetchKind::Lod10d(2)));
    let holo = valid_10d
        .iter()
        .copied()
        .filter(|e| e.key.to_ascii_lowercase().contains("holo"))
        .min_by_key(|e| (e.length, e.offset))
        .map(|e| (e, SelectiveFetchKind::Holo10d));

    let ordered = match target_lod {
        LodLevel::Lod0 => [primary, lod0, lod1, lod2, holo],
        LodLevel::Lod1 => [lod1, primary, lod0, lod2, holo],
        LodLevel::Lod2 => [lod2, lod1, primary, lod0, holo],
    };
    ordered.into_iter().flatten().next()
}

/// Build a deterministic selective byte-range fetch plan for an entity or zone `.hmc`
/// using the default web/runtime policy (`single-LOD .10d`, skipping unused `.emf`/`.m64`/`.qac`
/// slices while extracting `inline_optical_envelope` from TOC metadata, `WP-04`, `RIV-07`).
pub fn plan_selective_hmc_fetches(entries: &[BundleEntry]) -> SelectiveHmcPlan {
    plan_selective_hmc_fetches_with_policy(entries, &HmcFetchPolicy::default())
}

/// Build a view- and device-aware selective `.hmc` byte-range plan (`WP-04`, `WP-06`, `WP-07`, `RIV-07`).
/// - Selects **ONLY ONE** geometry entry (`Impostor` at `> 170 m` when present, or the single `.10d`
///   matching `min(device_ceiling, distance_demand)`).
/// - Skips `.emf`, `.m64`, `.qac`, and `.p64` payloads on initial zone mount unless explicitly
///   requested via `policy.include_*`.
/// - Selects matching KTX2 texture mip-pyramid prefixes bounded by `policy.max_texture_dim`.
pub fn plan_selective_hmc_fetches_with_policy(
    entries: &[BundleEntry],
    policy: &HmcFetchPolicy,
) -> SelectiveHmcPlan {
    let mut items = Vec::new();
    let inline_optical_envelope = extract_inline_optical_envelope(entries);
    let target_lod = select_lod_for_distance(
        policy.distance_m,
        policy.current_lod,
        &policy.tier_id,
        false,
    );

    let mut impostor_candidates: Vec<&BundleEntry> = Vec::new();
    let mut ktx2_candidates: Vec<&BundleEntry> = Vec::new();

    for entry in entries {
        if entry.length == 0 {
            continue;
        }
        let lower = entry.key.to_ascii_lowercase();
        if is_q42_entry(entry) && entry.length <= MAX_Q42_ENTRY_BYTES as u64 {
            if let Some(end) = entry.offset.checked_add(entry.length - 1) {
                items.push(SelectiveFetchItem {
                    entry: entry.clone(),
                    fetch_kind: SelectiveFetchKind::Q42,
                    start: entry.offset,
                    end_inclusive: end,
                    verify_full_sha256: true,
                });
            }
        } else if lower.ends_with(".vbc") && entry.length <= vibe::bytecode::MAX_CODE as u64 {
            if let Some(end) = entry.offset.checked_add(entry.length - 1) {
                items.push(SelectiveFetchItem {
                    entry: entry.clone(),
                    fetch_kind: SelectiveFetchKind::Vbc1,
                    start: entry.offset,
                    end_inclusive: end,
                    verify_full_sha256: true,
                });
            }
        } else if is_vibe_entry(entry)
            && entry.length <= MAX_VIBE_ENTRY_BYTES as u64
            && is_runtime_vibe_key(&entry.key)
        {
            if let Some(end) = entry.offset.checked_add(entry.length - 1) {
                items.push(SelectiveFetchItem {
                    entry: entry.clone(),
                    fetch_kind: SelectiveFetchKind::Vibe,
                    start: entry.offset,
                    end_inclusive: end,
                    verify_full_sha256: true,
                });
            }
        } else if is_emf_entry(entry) {
            if policy.include_emf {
                if entry.length <= MAX_FULL_EMF_ENTRY_BYTES as u64 {
                    if let Some(end) = entry.offset.checked_add(entry.length - 1) {
                        items.push(SelectiveFetchItem {
                            entry: entry.clone(),
                            fetch_kind: SelectiveFetchKind::EmfFull,
                            start: entry.offset,
                            end_inclusive: end,
                            verify_full_sha256: true,
                        });
                    }
                } else {
                    let prefix_len = entry.length.min(EMF_HEADER_PREFIX_BYTES);
                    if let Some(end) = entry.offset.checked_add(prefix_len - 1) {
                        items.push(SelectiveFetchItem {
                            entry: entry.clone(),
                            fetch_kind: SelectiveFetchKind::EmfHeaderPrefix,
                            start: entry.offset,
                            end_inclusive: end,
                            verify_full_sha256: false,
                        });
                    }
                }
            }
        } else if lower.ends_with(".ktx2") || entry.kind.eq_ignore_ascii_case("ktx2") {
            ktx2_candidates.push(entry);
        } else if lower.ends_with(".impo") || lower.contains("impostor") {
            impostor_candidates.push(entry);
        } else if lower.ends_with(".qac") && policy.include_qac {
            push_simple_item(&mut items, entry, SelectiveFetchKind::Qac);
        } else if lower.ends_with(".m64") && policy.include_m64 {
            push_simple_item(&mut items, entry, SelectiveFetchKind::M64);
        } else if lower.ends_with(".p64") && policy.include_p64 {
            push_simple_item(&mut items, entry, SelectiveFetchKind::P64);
        }
    }

    // Select AT MOST ONE geometry entry (`Impostor` beyond 170 m if present, else single `.10d` LOD).
    let mut selected_lod = None;
    if policy.distance_m > 170.0 && !impostor_candidates.is_empty() {
        if let Some(impo) = impostor_candidates
            .into_iter()
            .filter(|e| e.length <= MAX_10D_ENTRY_BYTES as u64)
            .min_by_key(|e| (e.length, e.offset))
        {
            if let Some(end) = impo.offset.checked_add(impo.length - 1) {
                items.push(SelectiveFetchItem {
                    entry: impo.clone(),
                    fetch_kind: SelectiveFetchKind::Impostor,
                    start: impo.offset,
                    end_inclusive: end,
                    verify_full_sha256: true,
                });
                selected_lod = Some(LodLevel::Lod2);
            }
        }
    } else if let Some((chosen_10d, kind)) = select_single_10d_for_lod(entries, target_lod) {
        if let Some(end) = chosen_10d.offset.checked_add(chosen_10d.length - 1) {
            items.push(SelectiveFetchItem {
                entry: chosen_10d.clone(),
                fetch_kind: kind,
                start: chosen_10d.offset,
                end_inclusive: end,
                verify_full_sha256: true,
            });
            selected_lod = Some(target_lod);
        }
    }

    // Select active KTX2 mip-pyramid prefix per logical texture directory matching `max_texture_dim`.
    if !ktx2_candidates.is_empty() {
        let mut by_slot: BTreeMap<String, Vec<&BundleEntry>> = BTreeMap::new();
        for ktx in ktx2_candidates {
            let group_key = ktx
                .key
                .rsplit_once('/')
                .map(|(dir, _)| dir.to_ascii_lowercase())
                .unwrap_or_else(|| ktx.key.to_ascii_lowercase());
            by_slot.entry(group_key).or_default().push(ktx);
        }
        for (_slot, group) in by_slot {
            let chosen_ktx = group.into_iter().min_by_key(|e| {
                let lower = e.key.to_ascii_lowercase();
                let is_mobile_tex =
                    lower.contains("mobile") || lower.contains("etc2") || lower.contains("astc");
                let codec_mismatch = u8::from(is_mobile_tex != policy.prefer_mobile_ktx2);
                (codec_mismatch, e.length, e.offset)
            });
            if let Some(ktx) = chosen_ktx {
                let planned_prefix = match extract_ktx2_mip_prefix_spec(
                    ktx.meta.as_deref(),
                    policy.max_texture_dim,
                    policy.distance_m,
                ) {
                    Some((m, len)) => Some((m, len.min(ktx.length))),
                    None if ktx.length <= 256 * 1024
                        || (policy.max_texture_dim >= 2048 && policy.distance_m <= 45.0) =>
                    {
                        Some((0, ktx.length))
                    }
                    None => None,
                };
                if let Some((first_mip, prefix_len)) = planned_prefix {
                    if prefix_len > 0 && prefix_len <= MAX_10D_ENTRY_BYTES as u64 {
                        if let Some(end) = ktx.offset.checked_add(prefix_len - 1) {
                            items.push(SelectiveFetchItem {
                                entry: ktx.clone(),
                                fetch_kind: SelectiveFetchKind::TextureKtx2Prefix {
                                    first_resident_mip: first_mip,
                                },
                                start: ktx.offset,
                                end_inclusive: end,
                                verify_full_sha256: prefix_len == ktx.length,
                            });
                        }
                    }
                }
            }
        }
    }

    SelectiveHmcPlan {
        items,
        selected_lod,
        inline_optical_envelope,
    }
}

fn push_simple_item(
    items: &mut Vec<SelectiveFetchItem>,
    entry: &BundleEntry,
    fetch_kind: SelectiveFetchKind,
) {
    if let Some(end) = entry.offset.checked_add(entry.length - 1) {
        items.push(SelectiveFetchItem {
            entry: entry.clone(),
            fetch_kind,
            start: entry.offset,
            end_inclusive: end,
            verify_full_sha256: true,
        });
    }
}
