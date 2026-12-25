//! Adaptive `.hmc` fetch policy, bounded LRU package cache, and HTTP 200 fallback guard.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::types::LoadedHmcPackage;
use super::MAX_UNRANGED_HTTP200_FALLBACK_BYTES;
use crate::runtime::stream::selection::{AdmittedAssetReceipt, LodLevel};
use std::cell::RefCell;
use std::collections::BTreeMap;

const MAX_CACHED_HMC_PACKAGES: usize = 64;

/// Adaptive view- and device-aware policy governing selective `.hmc` (`QBDL`) range planning (`WP-04`, `WP-06`).
#[derive(Clone, Debug, PartialEq)]
pub struct HmcFetchPolicy {
    pub tier_id: String,
    pub distance_m: f32,
    pub current_lod: Option<LodLevel>,
    pub max_texture_dim: u32,
    pub prefer_mobile_ktx2: bool,
    pub include_emf: bool,
    pub include_m64: bool,
    pub include_qac: bool,
    pub include_p64: bool,
}

impl Default for HmcFetchPolicy {
    fn default() -> Self {
        Self {
            tier_id: "tier-a".into(),
            distance_m: 15.0,
            current_lod: None,
            max_texture_dim: 2048,
            prefer_mobile_ktx2: false,
            include_emf: false,
            include_m64: false,
            include_qac: false,
            include_p64: false,
        }
    }
}

impl HmcFetchPolicy {
    pub fn for_runtime_view(
        tier_id: &str,
        distance_m: f32,
        current_lod: Option<LodLevel>,
    ) -> Self {
        let norm = tier_id.trim().to_ascii_lowercase();
        let (max_texture_dim, prefer_mobile_ktx2) = match norm.as_str() {
            "tier-0" | "tier0" | "tier_0" | "0" | "native" => (4096, false),
            "tier-a" | "tiera" | "tier_a" | "a" => (2048, false),
            "tier-b" | "tierb" | "tier_b" | "b" => (1024, false),
            _ => (512, true),
        };
        Self {
            tier_id: tier_id.to_string(),
            distance_m,
            current_lod,
            max_texture_dim,
            prefer_mobile_ktx2,
            include_emf: false,
            include_m64: false,
            include_qac: false,
            include_p64: false,
        }
    }
}

thread_local! {
    static HMC_PACKAGE_CACHE: RefCell<BTreeMap<String, LoadedHmcPackage>> =
        const { RefCell::new(BTreeMap::new()) };
    static HMC_CACHE_ORDER: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

pub fn cached_hmc_package(url: &str) -> Option<LoadedHmcPackage> {
    HMC_PACKAGE_CACHE.with(|cache| cache.borrow().get(url).cloned())
}

pub fn cache_hmc_package(pkg: LoadedHmcPackage) {
    let key = pkg.url.clone();
    HMC_PACKAGE_CACHE.with(|cache| {
        let mut map = cache.borrow_mut();
        HMC_CACHE_ORDER.with(|order| {
            let mut lru = order.borrow_mut();
            lru.retain(|existing| existing != &key);
            if !map.contains_key(&key) && map.len() >= MAX_CACHED_HMC_PACKAGES {
                if let Some(evict_key) = lru.first().cloned() {
                    lru.remove(0);
                    map.remove(&evict_key);
                }
            }
            lru.push(key.clone());
        });
        map.insert(key, pkg);
    });
}

pub fn clear_hmc_package_cache() {
    HMC_PACKAGE_CACHE.with(|cache| cache.borrow_mut().clear());
    HMC_CACHE_ORDER.with(|order| order.borrow_mut().clear());
}

/// Drop multi-megabyte raw `.10d` / `.q42` / `.ktx2` / `.emf` `Vec<u8>` buffers from
/// `HMC_PACKAGE_CACHE` once GPU admission succeeds, retaining only a lightweight
/// [`AdmittedAssetReceipt`] (`WP-09`).
pub fn release_hmc_package_raw_buffers(
    url: &str,
    admitted_entry_key: Option<String>,
    receipt: AdmittedAssetReceipt,
) {
    HMC_PACKAGE_CACHE.with(|cache| {
        if let Some(pkg) = cache.borrow_mut().get_mut(url) {
            pkg.q42_volumes.clear();
            pkg.vbc1_controllers.clear();
            pkg.primary_10d = None;
            pkg.lod_10d.clear();
            pkg.holo_10d = None;
            pkg.impostor_entries.clear();
            pkg.texture_ktx2_prefixes.clear();
            pkg.qac_entries.clear();
            pkg.m64_entries.clear();
            pkg.p64_entries.clear();
            pkg.emf_headers_or_fields.clear();
            pkg.admitted_entry_key = admitted_entry_key;
            pkg.admitted_receipt = Some(receipt);
        }
    });
}

/// Return `true` when an unranged `HTTP 200` fallback response must be aborted before reading
/// its body into WASM RAM (`Content-Length > 2 * expected_slice_len` and `> 2 MiB`, `WP-04`).
pub fn should_abort_oversized_http200_fallback(
    status: u16,
    content_length: Option<u64>,
    expected_slice_len: u64,
) -> bool {
    if status != 200 {
        return false;
    }
    let Some(cl) = content_length else {
        return false;
    };
    cl > MAX_UNRANGED_HTTP200_FALLBACK_BYTES && cl > expected_slice_len.saturating_mul(2)
}
