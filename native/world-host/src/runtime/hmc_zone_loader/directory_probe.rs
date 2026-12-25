//! QBDL header probing, CBOR directory decoding, SHA-256 entry verification, and entry predicates.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{MAX_10D_ENTRY_BYTES, MAX_HMC_INDEX_BYTES};
use qualia_core_db::bundle::stream::index::{ExtentLimit, IndexReadLimits};
use qualia_core_db::bundle::{
    BundleEntry, HmcHeaderProbe, HmcProgressiveRangePlanner, BUNDLE_HEADER_SIZE, BUNDLE_MAGIC,
    BUNDLE_VERSION, SHA256_LEN,
};
use sha2::{Digest, Sha256};

/// Validate the 64-byte `QBDL` front header fetched over HTTP Range `0..=63`.
pub fn parse_hmc_header_bytes(header_bytes: &[u8]) -> Result<HmcHeaderProbe, String> {
    if header_bytes.len() != BUNDLE_HEADER_SIZE {
        return Err(format!(
            "Expected {BUNDLE_HEADER_SIZE}-byte QBDL header, got {} bytes",
            header_bytes.len()
        ));
    }
    if header_bytes[..4] != BUNDLE_MAGIC {
        return Err("Invalid .hmc header magic (expected QBDL)".into());
    }
    let version = u16::from_le_bytes([header_bytes[4], header_bytes[5]]);
    if version != BUNDLE_VERSION {
        return Err(format!(
            "Unsupported .hmc version {version} (expected {BUNDLE_VERSION})"
        ));
    }
    let probe = HmcHeaderProbe::parse_header_range(header_bytes)
        .map_err(|e| format!("Invalid QBDL header: {e}"))?;
    if probe.index_length > MAX_HMC_INDEX_BYTES as u64 {
        return Err(format!(
            "QBDL index length {} exceeds {} byte cap",
            probe.index_length, MAX_HMC_INDEX_BYTES
        ));
    }
    Ok(probe)
}

/// Decode and structurally validate the CBOR index footer using
/// `HmcProgressiveRangePlanner::from_raw_header_and_index_with_limits`.
pub fn decode_hmc_directory(
    header_bytes: &[u8],
    index_bytes: &[u8],
) -> Result<(HmcHeaderProbe, Vec<BundleEntry>), String> {
    let probe = parse_hmc_header_bytes(header_bytes)?;
    if index_bytes.len() > MAX_HMC_INDEX_BYTES {
        return Err(format!(
            "QBDL index bytes {} exceed {} byte cap",
            index_bytes.len(),
            MAX_HMC_INDEX_BYTES
        ));
    }
    if index_bytes.len() as u64 != probe.index_length {
        return Err(format!(
            "QBDL index length mismatch: got {}, header declared {}",
            index_bytes.len(),
            probe.index_length
        ));
    }
    let mut limits = IndexReadLimits::default();
    limits.index_bytes = MAX_HMC_INDEX_BYTES;
    let planner = HmcProgressiveRangePlanner::from_raw_header_and_index_with_limits(
        header_bytes,
        index_bytes,
        probe.total_length,
        ExtentLimit::default(),
        limits,
    )
    .map_err(|e| format!("QBDL directory decode failed: {e}"))?;
    Ok((*planner.header(), planner.entries().to_vec()))
}

/// Verify a full ranged `BundleEntry` payload against its 32-byte SHA-256 digest before admission.
pub fn verify_ranged_entry_sha256(entry: &BundleEntry, payload: &[u8]) -> Result<(), String> {
    if payload.len() as u64 != entry.length {
        return Err(format!(
            "Ranged entry {:?} length mismatch: got {}, expected {}",
            entry.key,
            payload.len(),
            entry.length
        ));
    }
    if entry.sha256.len() != SHA256_LEN {
        return Err(format!(
            "Ranged entry {:?} has invalid SHA-256 digest length {}",
            entry.key,
            entry.sha256.len()
        ));
    }
    let got = Sha256::digest(payload);
    if got.as_slice() != entry.sha256.as_slice() {
        return Err(format!(
            "Ranged entry {:?} SHA-256 verification failed",
            entry.key
        ));
    }
    Ok(())
}

pub fn is_q42_entry(entry: &BundleEntry) -> bool {
    entry.kind.eq_ignore_ascii_case("q42") || entry.key.to_ascii_lowercase().ends_with(".q42")
}

pub fn is_vibe_entry(entry: &BundleEntry) -> bool {
    entry.kind.eq_ignore_ascii_case("vibe") || entry.key.to_ascii_lowercase().ends_with(".vibe")
}

/// Filter out heavy build-time CAD `.vibe` sources (e.g. `source/macropus-giganteus.vibe`)
/// so the visitor runtime only streams lightweight runtime controllers (`actuation.vibe`,
/// `controller.vibe`, `director.vibe`, `zone.vibe`, or root-level `.vibe` policy scripts).
pub fn is_runtime_vibe_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    if lower.starts_with("source/")
        && !lower.ends_with("actuation.vibe")
        && !lower.ends_with("controller.vibe")
        && !lower.ends_with("director.vibe")
    {
        return false;
    }
    true
}

pub fn is_10d_entry(entry: &BundleEntry) -> bool {
    entry.kind.eq_ignore_ascii_case("10d") || entry.key.to_ascii_lowercase().ends_with(".10d")
}

pub fn is_emf_entry(entry: &BundleEntry) -> bool {
    entry.kind.eq_ignore_ascii_case("emf") || entry.key.to_ascii_lowercase().ends_with(".emf")
}

pub(super) fn is_pbr_10d_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    lower.ends_with("-pbr.10d") || lower.ends_with("_pbr.10d") || lower.contains("-pbr.")
}

/// Select the primary `.10d` mesh entry: prefers compact non-`-pbr.10d` entries
/// (prioritizing `outputs/*.10d` over auxiliary LODs) and falls back to `-pbr.10d`
/// only when no non-`-pbr.10d` entry exists.
pub fn select_primary_10d_entry(entries: &[BundleEntry]) -> Option<&BundleEntry> {
    let candidates: Vec<&BundleEntry> = entries
        .iter()
        .filter(|e| is_10d_entry(e) && e.length > 0 && e.length <= MAX_10D_ENTRY_BYTES as u64)
        .collect();
    if candidates.is_empty() {
        return None;
    }
    let compact: Vec<&BundleEntry> = candidates
        .iter()
        .copied()
        .filter(|e| !is_pbr_10d_key(&e.key))
        .collect();
    let pool = if compact.is_empty() {
        candidates
    } else {
        compact
    };
    pool.into_iter().min_by_key(|e| {
        let lower = e.key.to_ascii_lowercase();
        let non_outputs = u8::from(!lower.starts_with("outputs/"));
        let is_aux_lod = u8::from(
            lower.contains("rhizosphere")
                || lower.contains("/lods/")
                || lower.contains("-lod0")
                || lower.contains("-lod1")
                || lower.contains("-lod2"),
        );
        (non_outputs, is_aux_lod, e.length, e.offset)
    })
}
