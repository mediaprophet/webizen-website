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

fn read_cbor_uint(buf: &[u8], pos: &mut usize) -> Option<(u8, u64)> {
    let head = *buf.get(*pos)?;
    *pos = pos.checked_add(1)?;
    let major = head >> 5;
    let info = head & 0x1f;
    let val = match info {
        0..=23 => u64::from(info),
        24 => {
            let b = *buf.get(*pos)?;
            *pos = pos.checked_add(1)?;
            u64::from(b)
        }
        25 => {
            let end = pos.checked_add(2)?;
            let s = buf.get(*pos..end)?;
            *pos = end;
            u64::from(u16::from_be_bytes([s[0], s[1]]))
        }
        26 => {
            let end = pos.checked_add(4)?;
            let s = buf.get(*pos..end)?;
            *pos = end;
            u64::from(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
        }
        27 => {
            let end = pos.checked_add(8)?;
            let s = buf.get(*pos..end)?;
            *pos = end;
            u64::from_be_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]])
        }
        // Rejects indefinite-length items (info == 31) and reserved values (28..=30).
        _ => return None,
    };
    // Reject non-canonical RFC 8949 §3.3 two-byte simple values with val < 32.
    if major == 7 && info == 24 && val < 32 {
        return None;
    }
    Some((major, val))
}

fn skip_cbor_item(buf: &[u8], pos: &mut usize, depth: u8) -> Option<()> {
    if depth > 8 {
        return None;
    }
    let (major, val) = read_cbor_uint(buf, pos)?;
    match major {
        0 | 1 | 7 => Some(()),
        2 | 3 => {
            let len = usize::try_from(val).ok()?;
            *pos = pos.checked_add(len)?;
            (*pos <= buf.len()).then_some(())
        }
        4 => {
            for _ in 0..val {
                skip_cbor_item(buf, pos, depth + 1)?;
            }
            Some(())
        }
        5 => {
            for _ in 0..val {
                skip_cbor_item(buf, pos, depth + 1)?;
                skip_cbor_item(buf, pos, depth + 1)?;
            }
            Some(())
        }
        6 => skip_cbor_item(buf, pos, depth + 1),
        _ => None,
    }
}

fn decode_cbor_ktx2_meta(raw: &[u8]) -> Option<(u32, u32, Vec<u64>)> {
    let mut pos = 0usize;
    let (major, map_len) = read_cbor_uint(raw, &mut pos)?;
    if major != 5 || map_len > 64 {
        return None;
    }
    let mut base_w = 2048u32;
    let mut base_h = 2048u32;
    let mut seen_base_width = false;
    let mut seen_base_height = false;
    let mut seen_mip_prefix_lengths = false;
    let mut prefixes = Vec::new();
    for _ in 0..map_len {
        let (km, klen) = read_cbor_uint(raw, &mut pos)?;
        if km != 3 {
            return None;
        }
        let klen = usize::try_from(klen).ok()?;
        let kend = pos.checked_add(klen)?;
        let key = core::str::from_utf8(raw.get(pos..kend)?).ok()?;
        pos = kend;
        match key {
            "base_width" => {
                if seen_base_width {
                    return None;
                }
                seen_base_width = true;
                let (vm, v) = read_cbor_uint(raw, &mut pos)?;
                if vm != 0 {
                    return None;
                }
                let w = u32::try_from(v).ok()?;
                if w == 0 {
                    return None;
                }
                base_w = w;
            }
            "base_height" => {
                if seen_base_height {
                    return None;
                }
                seen_base_height = true;
                let (vm, v) = read_cbor_uint(raw, &mut pos)?;
                if vm != 0 {
                    return None;
                }
                let h = u32::try_from(v).ok()?;
                if h == 0 {
                    return None;
                }
                base_h = h;
            }
            "mip_prefix_lengths" => {
                if seen_mip_prefix_lengths {
                    return None;
                }
                seen_mip_prefix_lengths = true;
                let (vm, alen) = read_cbor_uint(raw, &mut pos)?;
                if vm != 4 || alen > 32 {
                    return None;
                }
                prefixes.clear();
                for _ in 0..alen {
                    let (em, ev) = read_cbor_uint(raw, &mut pos)?;
                    if em != 0 {
                        return None;
                    }
                    prefixes.push(ev);
                }
            }
            _ => skip_cbor_item(raw, &mut pos, 1)?,
        }
    }
    if pos != raw.len() {
        return None;
    }
    (!prefixes.is_empty()).then_some((base_w, base_h, prefixes))
}

fn parse_ktx2_meta_fields(raw: &[u8]) -> Option<(u32, u32, Vec<u64>)> {
    if let Some(parsed) = decode_cbor_ktx2_meta(raw) {
        return Some(parsed);
    }
    let val: serde_json::Value = serde_json::from_slice(raw).ok()?;
    let base_w = match val.get("base_width") {
        Some(v) => {
            let n = u32::try_from(v.as_u64()?).ok()?;
            if n == 0 { return None; }
            n
        }
        None => 2048,
    };
    let base_h = match val.get("base_height") {
        Some(v) => {
            let n = u32::try_from(v.as_u64()?).ok()?;
            if n == 0 { return None; }
            n
        }
        None => 2048,
    };
    let arr = val.get("mip_prefix_lengths")?.as_array()?;
    let mut prefixes = Vec::with_capacity(arr.len());
    for elem in arr {
        prefixes.push(elem.as_u64()?);
    }
    (!prefixes.is_empty()).then_some((base_w, base_h, prefixes))
}

/// Extract the logical 32-byte SHA-256 digest embedded in a `textures/ktx2/<hex>/...`
/// or `textures/svt/<hex>.ktx2` bundle key so mip-prefixed/cooked KTX2s match `MAT1`.
#[allow(dead_code)]
pub(super) fn extract_logical_texture_digest_from_key(key: &str) -> Option<[u8; 32]> {
    let parse_hex32 = |s: &str| -> Option<[u8; 32]> {
        if s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let mut out = [0u8; 32];
        for i in 0..32 {
            out[i] = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
        }
        Some(out)
    };
    let lower = key.to_ascii_lowercase();
    if let Some(rest) = lower.split("textures/ktx2/").nth(1) {
        let seg = rest.split('/').next()?;
        return parse_hex32(seg);
    }
    if let Some(rest) = lower.split("textures/svt/").nth(1) {
        let file = rest.split('/').next()?;
        let stem = file.strip_suffix(".ktx2").unwrap_or(file);
        return parse_hex32(stem);
    }
    None
}

fn extract_ktx2_mip_prefix_spec(
    meta: Option<&[u8]>,
    max_texture_dim: u32,
    distance_m: f32,
) -> Option<(u8, u64)> {
    let raw = meta?;
    let (base_w, base_h, prefixes) = parse_ktx2_meta_fields(raw)?;
    let base_dim = base_w.max(base_h).max(1);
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
    let prefix_len = prefixes[chosen_mip];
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

    // Select active KTX2 mip-pyramid prefix per logical texture matching `max_texture_dim`.
    // SVT bundles store multiple distinct channels directly under `textures/svt/<hex>.ktx2`,
    // so key those by full lowercased entry key instead of collapsing on the shared directory.
    if !ktx2_candidates.is_empty() {
        let mut by_slot: BTreeMap<String, Vec<&BundleEntry>> = BTreeMap::new();
        for ktx in ktx2_candidates {
            let lower_key = ktx.key.to_ascii_lowercase();
            let group_key = if lower_key.starts_with("textures/svt/")
                || lower_key.contains("/textures/svt/")
            {
                lower_key
            } else {
                lower_key
                    .rsplit_once('/')
                    .map(|(dir, _)| dir.to_string())
                    .unwrap_or(lower_key)
            };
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

#[cfg(test)]
mod tests {
    use super::*;

    fn cbor_text(out: &mut Vec<u8>, s: &str) {
        let b = s.as_bytes();
        if b.len() < 24 {
            out.push(0x60 | b.len() as u8);
        } else {
            out.push(0x78);
            out.push(b.len() as u8);
        }
        out.extend_from_slice(b);
    }

    fn cbor_uint(out: &mut Vec<u8>, v: u64) {
        if v < 24 {
            out.push(v as u8);
        } else if v <= u8::MAX as u64 {
            out.push(0x18);
            out.push(v as u8);
        } else if v <= u16::MAX as u64 {
            out.push(0x19);
            out.extend_from_slice(&(v as u16).to_be_bytes());
        } else {
            out.push(0x1a);
            out.extend_from_slice(&(v as u32).to_be_bytes());
        }
    }

    #[test]
    fn parses_cbor_and_json_ktx2_meta_and_preserves_svt_channels() {
        let mut cbor = vec![0xa3]; // map(3)
        cbor_text(&mut cbor, "base_width");
        cbor_uint(&mut cbor, 2048);
        cbor_text(&mut cbor, "base_height");
        cbor_uint(&mut cbor, 2048);
        cbor_text(&mut cbor, "mip_prefix_lengths");
        cbor.push(0x84); // array(4)
        for n in [4096u64, 1024, 256, 64] {
            cbor_uint(&mut cbor, n);
        }
        assert_eq!(extract_ktx2_mip_prefix_spec(Some(&cbor), 2048, 55.0), Some((2, 256)));
        assert_eq!(
            extract_ktx2_mip_prefix_spec(
                Some(br#"{"base_width":2048,"base_height":2048,"mip_prefix_lengths":[4096,1024,256,64]}"#),
                2048,
                55.0
            ),
            Some((2, 256))
        );

        let hex_a = "11".repeat(32);
        let hex_b = "22".repeat(32);
        let entries = vec![
            BundleEntry {
                key: format!("textures/svt/{hex_a}.ktx2"),
                kind: "ktx2".into(),
                offset: 64,
                length: 4096,
                sha256: [0x11; 32].to_vec(),
                meta: Some(cbor.clone()),
            },
            BundleEntry {
                key: format!("textures/svt/{hex_b}.ktx2"),
                kind: "ktx2".into(),
                offset: 4160,
                length: 4096,
                sha256: [0x22; 32].to_vec(),
                meta: Some(cbor),
            },
        ];
        let plan = plan_selective_hmc_fetches_with_policy(&entries, &HmcFetchPolicy::for_runtime_view("tier-b", 55.0, None));
        let ktx_keys: Vec<&str> = plan
            .items
            .iter()
            .filter(|i| matches!(i.fetch_kind, SelectiveFetchKind::TextureKtx2Prefix { .. }))
            .map(|i| i.entry.key.as_str())
            .collect();
        assert_eq!(ktx_keys.len(), 2, "must not collapse distinct textures/svt/<hex>.ktx2 entries");
        assert_eq!(extract_logical_texture_digest_from_key(&format!("textures/svt/{hex_a}.ktx2")), Some([0x11; 32]));
        assert_eq!(extract_logical_texture_digest_from_key(&format!("textures/ktx2/{hex_b}/desktop.ktx2")), Some([0x22; 32]));
        assert_eq!(extract_logical_texture_digest_from_key("textures/ktx2/foliage/bc.ktx2"), None);
    }

    fn valid_cbor_ktx2_meta(width: u64, height: u64, prefixes: &[u64]) -> Vec<u8> {
        let mut cbor = vec![0xa3]; // map(3)
        cbor_text(&mut cbor, "base_width");
        cbor_uint(&mut cbor, width);
        cbor_text(&mut cbor, "base_height");
        cbor_uint(&mut cbor, height);
        cbor_text(&mut cbor, "mip_prefix_lengths");
        cbor.push(0x80 | prefixes.len() as u8);
        for &n in prefixes {
            cbor_uint(&mut cbor, n);
        }
        cbor
    }

    fn cbor_uint_full(out: &mut Vec<u8>, v: u64) {
        if v <= u32::MAX as u64 {
            cbor_uint(out, v);
        } else {
            out.push(0x1b);
            out.extend_from_slice(&v.to_be_bytes());
        }
    }

    #[test]
    fn decode_cbor_ktx2_meta_rejects_truncated_buffers() {
        let valid = valid_cbor_ktx2_meta(2048, 2048, &[4096, 1024]);
        for len in 0..valid.len() {
            assert_eq!(
                decode_cbor_ktx2_meta(&valid[..len]),
                None,
                "truncated buffer of len {len} must fail closed"
            );
        }
        // Explicitly cover truncated 1-byte, 2-byte, 4-byte, and 8-byte uints.
        let mut p = 0;
        assert_eq!(read_cbor_uint(&[0x18], &mut p), None);
        p = 0;
        assert_eq!(read_cbor_uint(&[0x19, 0x01], &mut p), None);
        p = 0;
        assert_eq!(read_cbor_uint(&[0x1a, 0x01, 0x02, 0x03], &mut p), None);
        p = 0;
        assert_eq!(read_cbor_uint(&[0x1b, 0x01, 0x02, 0x03, 0x04], &mut p), None);
    }

    #[test]
    fn decode_cbor_ktx2_meta_rejects_trailing_garbage_bytes() {
        let mut cbor = valid_cbor_ktx2_meta(1024, 1024, &[2048, 512]);
        assert_eq!(decode_cbor_ktx2_meta(&cbor), Some((1024, 1024, vec![2048, 512])));
        cbor.push(0x00);
        assert_eq!(decode_cbor_ktx2_meta(&cbor), None);
        cbor.extend_from_slice(b"junk");
        assert_eq!(decode_cbor_ktx2_meta(&cbor), None);
    }

    #[test]
    fn decode_cbor_ktx2_meta_rejects_zero_and_u32_overflow_dimensions() {
        // base_width == 0 and base_height == 0
        assert_eq!(decode_cbor_ktx2_meta(&valid_cbor_ktx2_meta(0, 1024, &[512])), None);
        assert_eq!(decode_cbor_ktx2_meta(&valid_cbor_ktx2_meta(1024, 0, &[512])), None);

        // base_width > u32::MAX
        let mut over_w = vec![0xa3];
        cbor_text(&mut over_w, "base_width");
        cbor_uint_full(&mut over_w, u32::MAX as u64 + 1);
        cbor_text(&mut over_w, "base_height");
        cbor_uint(&mut over_w, 1024);
        cbor_text(&mut over_w, "mip_prefix_lengths");
        over_w.push(0x81);
        cbor_uint(&mut over_w, 512);
        assert_eq!(decode_cbor_ktx2_meta(&over_w), None);

        // base_height > u32::MAX
        let mut over_h = vec![0xa3];
        cbor_text(&mut over_h, "base_width");
        cbor_uint(&mut over_h, 1024);
        cbor_text(&mut over_h, "base_height");
        cbor_uint_full(&mut over_h, u64::MAX);
        cbor_text(&mut over_h, "mip_prefix_lengths");
        over_h.push(0x81);
        cbor_uint(&mut over_h, 512);
        assert_eq!(decode_cbor_ktx2_meta(&over_h), None);
    }

    #[test]
    fn decode_cbor_ktx2_meta_rejects_non_canonical_simple_values() {
        for bad_val in [0u8, 20, 24, 31] {
            let mut cbor = vec![0xa2]; // map(2)
            cbor_text(&mut cbor, "mip_prefix_lengths");
            cbor.push(0x81);
            cbor_uint(&mut cbor, 512);
            cbor_text(&mut cbor, "extra");
            cbor.push(0xf8); // major 7, additional info 24
            cbor.push(bad_val);
            assert_eq!(
                decode_cbor_ktx2_meta(&cbor),
                None,
                "non-canonical simple value {bad_val} (major=7 info=24 val<32) must be rejected"
            );
        }
        // Canonical simple value val == 32 is permitted.
        let mut ok_cbor = vec![0xa2];
        cbor_text(&mut ok_cbor, "mip_prefix_lengths");
        ok_cbor.push(0x81);
        cbor_uint(&mut ok_cbor, 512);
        cbor_text(&mut ok_cbor, "extra");
        ok_cbor.push(0xf8);
        ok_cbor.push(32);
        assert_eq!(decode_cbor_ktx2_meta(&ok_cbor), Some((2048, 2048, vec![512])));
    }

    #[test]
    fn decode_cbor_ktx2_meta_rejects_excessive_nesting_depth() {
        let build_nested = |levels: usize| {
            let mut cbor = vec![0xa2]; // map(2)
            cbor_text(&mut cbor, "mip_prefix_lengths");
            cbor.push(0x81);
            cbor_uint(&mut cbor, 512);
            cbor_text(&mut cbor, "nest");
            for _ in 0..levels {
                cbor.push(0x81); // array(1)
            }
            cbor.push(0x01); // int 1 at leaf
            cbor
        };
        // depth starts at 1 for unknown value; 8 total levels (depth=8 at leaf) allowed, 9 rejected.
        assert_eq!(decode_cbor_ktx2_meta(&build_nested(7)), Some((2048, 2048, vec![512])));
        assert_eq!(decode_cbor_ktx2_meta(&build_nested(8)), None);
        assert_eq!(decode_cbor_ktx2_meta(&build_nested(12)), None);
    }

    #[test]
    fn decode_cbor_ktx2_meta_rejects_duplicate_keys() {
        // Duplicate base_width
        let mut dup_w = vec![0xa3];
        cbor_text(&mut dup_w, "base_width");
        cbor_uint(&mut dup_w, 512);
        cbor_text(&mut dup_w, "base_width");
        cbor_uint(&mut dup_w, 1024);
        cbor_text(&mut dup_w, "mip_prefix_lengths");
        dup_w.push(0x81);
        cbor_uint(&mut dup_w, 256);
        assert_eq!(decode_cbor_ktx2_meta(&dup_w), None);

        // Duplicate base_height
        let mut dup_h = vec![0xa3];
        cbor_text(&mut dup_h, "base_height");
        cbor_uint(&mut dup_h, 512);
        cbor_text(&mut dup_h, "base_height");
        cbor_uint(&mut dup_h, 1024);
        cbor_text(&mut dup_h, "mip_prefix_lengths");
        dup_h.push(0x81);
        cbor_uint(&mut dup_h, 256);
        assert_eq!(decode_cbor_ktx2_meta(&dup_h), None);

        // Duplicate mip_prefix_lengths
        let mut dup_p = vec![0xa2];
        cbor_text(&mut dup_p, "mip_prefix_lengths");
        dup_p.push(0x81);
        cbor_uint(&mut dup_p, 256);
        cbor_text(&mut dup_p, "mip_prefix_lengths");
        dup_p.push(0x81);
        cbor_uint(&mut dup_p, 512);
        assert_eq!(decode_cbor_ktx2_meta(&dup_p), None);
    }

    #[test]
    fn decode_cbor_ktx2_meta_rejects_indefinite_length_items() {
        // Indefinite-length root map (0xbf ... 0xff)
        let mut indef_map = vec![0xbf];
        cbor_text(&mut indef_map, "mip_prefix_lengths");
        indef_map.push(0x81);
        cbor_uint(&mut indef_map, 256);
        indef_map.push(0xff);
        assert_eq!(decode_cbor_ktx2_meta(&indef_map), None);

        // Indefinite-length mip_prefix_lengths array (0x9f ... 0xff)
        let mut indef_arr = vec![0xa1];
        cbor_text(&mut indef_arr, "mip_prefix_lengths");
        indef_arr.push(0x9f);
        cbor_uint(&mut indef_arr, 256);
        indef_arr.push(0xff);
        assert_eq!(decode_cbor_ktx2_meta(&indef_arr), None);

        // Indefinite-length key text string (0x7f ... 0xff)
        let mut indef_key = vec![0xa1, 0x7f];
        cbor_text(&mut indef_key, "mip_prefix_lengths");
        indef_key.push(0xff);
        indef_key.push(0x81);
        cbor_uint(&mut indef_key, 256);
        assert_eq!(decode_cbor_ktx2_meta(&indef_key), None);

        // Indefinite-length byte string in skipped value (0x5f ... 0xff)
        let mut indef_val = vec![0xa2];
        cbor_text(&mut indef_val, "mip_prefix_lengths");
        indef_val.push(0x81);
        cbor_uint(&mut indef_val, 256);
        cbor_text(&mut indef_val, "extra");
        indef_val.extend_from_slice(&[0x5f, 0x41, 0xaa, 0xff]);
        assert_eq!(decode_cbor_ktx2_meta(&indef_val), None);
    }
}
