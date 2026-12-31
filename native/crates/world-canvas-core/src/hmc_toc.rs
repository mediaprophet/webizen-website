// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Platform-free TOC-ranged `.hmc` (`QBDL`) probing and entry digest verification.

use crate::error::CoreError;
use qualia_core_db::bundle::stream::index::{ExtentLimit, IndexReadLimits};
use qualia_core_db::bundle::{
    BundleEntry, HmcHeaderProbe, HmcProgressiveRangePlanner, BUNDLE_HEADER_SIZE, BUNDLE_MAGIC,
    BUNDLE_VERSION, SHA256_LEN,
};
use sha2::{Digest, Sha256};

/// Maximum accepted `.hmc` CBOR TOC footer size (512 KiB).
pub const MAX_HMC_TOC_BYTES: usize = 512 * 1024;
/// Default ceiling for a single ranged `.10d` / `.q42` / `.vibe` payload (24 MiB).
pub const MAX_RANGED_ENTRY_BYTES: usize = 24 * 1024 * 1024;

/// A planned byte range (`[start, end_inclusive]`) inside a mounted `.hmc` container.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HmcByteRangeRequest {
    pub entry_key: String,
    pub start: u64,
    pub end_inclusive: u64,
    pub expected_len: u64,
    pub expected_sha256: [u8; SHA256_LEN],
}

/// Validated `QBDL` header and decoded CBOR Table of Contents for a `.hmc` container.
#[derive(Clone, Debug, PartialEq)]
pub struct HmcTocHandle {
    pub hmc_id: String,
    pub probe: HmcHeaderProbe,
    pub entries: Vec<BundleEntry>,
}

/// Validate the 64-byte `QBDL` front header fetched over range `0..=63`.
pub fn probe_hmc_header(header_bytes: &[u8]) -> Result<HmcHeaderProbe, CoreError> {
    if header_bytes.len() != BUNDLE_HEADER_SIZE {
        return Err(CoreError::HmcHeaderInvalid(format!(
            "expected {BUNDLE_HEADER_SIZE}-byte QBDL header, got {}",
            header_bytes.len()
        )));
    }
    if header_bytes[..4] != BUNDLE_MAGIC {
        return Err(CoreError::HmcHeaderInvalid("bad magic (expected QBDL)".into()));
    }
    let version = u16::from_le_bytes([header_bytes[4], header_bytes[5]]);
    if version != BUNDLE_VERSION {
        return Err(CoreError::HmcHeaderInvalid(format!(
            "unsupported QBDL version {version} (expected {BUNDLE_VERSION})"
        )));
    }
    let probe = HmcHeaderProbe::parse_header_range(header_bytes)
        .map_err(|e| CoreError::HmcHeaderInvalid(e.to_string()))?;
    if probe.index_length > MAX_HMC_TOC_BYTES as u64 {
        return Err(CoreError::HmcHeaderInvalid(format!(
            "TOC length {} exceeds cap {MAX_HMC_TOC_BYTES}",
            probe.index_length
        )));
    }
    Ok(probe)
}

/// Decode and structurally validate a `.hmc` (`QBDL`) CBOR TOC footer.
pub fn decode_hmc_toc(
    hmc_id: impl Into<String>,
    header_bytes: &[u8],
    index_bytes: &[u8],
) -> Result<HmcTocHandle, CoreError> {
    let probe = probe_hmc_header(header_bytes)?;
    if index_bytes.len() > MAX_HMC_TOC_BYTES {
        return Err(CoreError::HmcTocInvalid(format!(
            "TOC bytes {} exceed cap {MAX_HMC_TOC_BYTES}",
            index_bytes.len()
        )));
    }
    if index_bytes.len() as u64 != probe.index_length {
        return Err(CoreError::HmcTocInvalid(format!(
            "TOC length mismatch: got {}, header declared {}",
            index_bytes.len(),
            probe.index_length
        )));
    }
    let mut limits = IndexReadLimits::default();
    limits.index_bytes = MAX_HMC_TOC_BYTES;
    let planner = HmcProgressiveRangePlanner::from_raw_header_and_index_with_limits(
        header_bytes,
        index_bytes,
        probe.total_length,
        ExtentLimit::default(),
        limits,
    )
    .map_err(|e| CoreError::HmcTocInvalid(e.to_string()))?;

    Ok(HmcTocHandle {
        hmc_id: hmc_id.into(),
        probe: *planner.header(),
        entries: planner.entries().to_vec(),
    })
}

impl HmcTocHandle {
    /// Return a ranged fetch plan for every entry matching a predicate (e.g. `.q42`, `.10d`, `.vibe`).
    pub fn plan_ranges<F>(&self, mut predicate: F) -> Vec<HmcByteRangeRequest>
    where
        F: FnMut(&BundleEntry) -> bool,
    {
        self.entries
            .iter()
            .filter_map(|e| {
                if e.length == 0 || !predicate(e) {
                    return None;
                }
                let expected_sha256: [u8; SHA256_LEN] = e.sha256.as_slice().try_into().ok()?;
                Some(HmcByteRangeRequest {
                    entry_key: e.key.clone(),
                    start: e.offset,
                    end_inclusive: e.offset + e.length - 1,
                    expected_len: e.length,
                    expected_sha256,
                })
            })
            .collect()
    }

    /// Look up a single TOC entry by key.
    pub fn find_entry(&self, entry_key: &str) -> Option<&BundleEntry> {
        self.entries.iter().find(|e| e.key == entry_key)
    }

    /// Verify a ranged entry payload against the TOC entry length, budget, and SHA-256 digest.
    pub fn verify_entry_payload(
        &self,
        entry_key: &str,
        payload: &[u8],
        max_bytes: usize,
    ) -> Result<&BundleEntry, CoreError> {
        let entry = self.find_entry(entry_key).ok_or_else(|| CoreError::HmcEntryMissing {
            hmc_id: self.hmc_id.clone(),
            entry_key: entry_key.to_string(),
        })?;
        if payload.len() > max_bytes {
            return Err(CoreError::HmcBudgetExceeded {
                hmc_id: self.hmc_id.clone(),
                actual: payload.len(),
                max: max_bytes,
            });
        }
        if payload.len() as u64 != entry.length {
            return Err(CoreError::HmcEntryDigestMismatch {
                hmc_id: self.hmc_id.clone(),
                entry_key: entry_key.to_string(),
            });
        }
        let actual: [u8; 32] = Sha256::digest(payload).into();
        if entry.sha256.as_slice() != actual.as_slice() {
            return Err(CoreError::HmcEntryDigestMismatch {
                hmc_id: self.hmc_id.clone(),
                entry_key: entry_key.to_string(),
            });
        }
        Ok(entry)
    }
}
