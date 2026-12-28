// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Decentralized `qualia://` federation runtime: `hmc-kit` 4 KiB Merkle Range streaming,
//! `anvil-core` tier/residency/maturity governance, QECP-signed mirror directories +
//! `qualia-qdnf` DID/URI routing, consent-gated `:4242` peer quarantine, and live HUD telemetry.

#![allow(dead_code)]

pub mod anvil_governor;
pub mod merkle_range;
pub mod mirror_directory;
pub mod sanctuary_peer;

#[cfg(test)]
mod tests;

pub use anvil_governor::{attested_m2_claim, MerkleRangePlan, ProgressiveRangeBudgetGuard};
pub use merkle_range::{
    initial_header_probe_range, locate_merkle_footer_range, verify_hmc1_header_and_footer,
    verify_ranged_chunk, ByteRangeWindow, MerkleRangeError, VerifiedChunkReceipt,
    VerifiedHmcManifest, MAX_INITIAL_PULL_RATIO,
};
pub use mirror_directory::{
    normalize_logical_resource_path, route_federated_identifier, MirrorDirectoryEntry,
    MirrorDirectoryPayload, MirrorHealthTracker, QdnfRouteDecision, ResolvedMirrorCandidate,
    SignedMirrorDirectory, QECP_CTX_MIRROR_DIRECTORY, SE_AUSTRALIA_BIOREGION_CODE,
};
pub use sanctuary_peer::{
    FederatedPeerClaim, ParaconsistentSubjectBucket, SanctuaryPeerFederation, QECP_CTX_PEER_CLAIM,
    QUALIA_PEER_SYNC_ENDPOINT, QUALIA_SOLID_BRIDGE_ENDPOINT,
};

use crate::runtime::verified_digest::VerifiedSha256;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// Static in-repo manifest digest table sourced exclusively from sealed in-repo manifests
/// (`data/ewm/gis/cotter-scene.json`, `data/ewm/catalog.ttl`, `data/ewm/world-tiles.q42.yaml`,
/// `data/ewm/plenum/era-fleet-descriptors.json`, `data/ewm/space-camp/taxi-park.n3`,
/// `site/world/ambient-encounters.vibe`). External assets absent from manifests fail closed.
const IN_REPO_MANIFEST_DIGESTS: &[(&str, &str, &str)] = &[
    (
        "catchment-river-granite-boulder",
        "/intenteco/cotter-river-riparian-substrate/dist/variants/cotter-dark-granite-boulder-84e4eaca87ae.10d",
        "b63035922ac4170619ebecf0331123a380eae426f9c410d9d5f4860e533651e6",
    ),
    (
        "catchment-river-cobble-bar",
        "/intenteco/cotter-river-riparian-substrate/dist/variants/cotter-dark-river-cobbles-55f04457b8bc.10d",
        "040376c3186d2c56e6565c3048fb918e4b936497a1336fbf5b3504693a54a0a7",
    ),
    (
        "catchment-river-riffle-rocks",
        "/intenteco/cotter-river-riparian-substrate/dist/variants/cotter-dark-ironstone-rock-da6b489d4315.10d",
        "5420f55409047c7b643ab88471efd14ef7cc6e2cbbedd160d4b21560a2637391",
    ),
    (
        "jayco-1980s-vintage-camper",
        "/poiesis/jayco-vintage-windup-camper/dist/variants/jayco-1980s-vintage-camper-36903009079c.10d",
        "b3a25743e02ad45e74184fee07f19ded8cb3cf992bb6648da30079921f5703df",
    ),
    (
        "player-explorer-male",
        "/poiesis/field-studio-explorer-kit/dist/variants/explorer-male-v3-skl1-8645eee1a005.10d",
        "fd4e77803f691faa2e02b0fec216c46d09ecd28ec2b21d8a23c0ce4f817cd7f6",
    ),
    (
        "player-explorer-female",
        "/poiesis/field-studio-explorer-kit/dist/variants/explorer-female-v3-skl1-dcdeb30eca08.10d",
        "a887da19fe5144d149f11c1311f9a4a1739ed76d1560424c7828c83311f14185",
    ),
    (
        "ocs-star-taxi",
        "/poiesis/ocs-star-taxi/dist/ocs-star-taxi.10d",
        "4a0643b789f4a8faa25dd59f95a09affc92051e2a76360ad620bd0f36275ac0c",
    ),
    (
        "era-vehicle-peugeot-306-cabriolet-red",
        "/poiesis/peugeot-306-cabriolet-red/dist/peugeot-306-cabriolet-red-pbr.10d",
        "0a1faa70e5ecf9c4656de1980d7f2e2fbcf712a01c9980d60252871d7bbc6d44",
    ),
    (
        "era-vehicle-subaru-liberty-wagon-1996-white",
        "/poiesis/subaru-liberty-wagon-1996-white/dist/subaru-liberty-wagon-1996-white-pbr.10d",
        "223c64939de85f41b2d6e24bb36a208e1e2b5d15f58026517c618d2eb9737a53",
    ),
    (
        "era-vehicle-volvo-xc70-2006-grey",
        "/poiesis/volvo-xc70-2006-grey/dist/volvo-xc70-2006-grey-pbr.10d",
        "fdd3eee3e546d9e1f23fcb7d5068dfbf05dd33bc73daf7d816bb0c424e343325",
    ),
    (
        "era-vehicle-audi-a4-avant-2009-silver",
        "/poiesis/audi-a4-avant-2009-silver/dist/audi-a4-avant-2009-silver-pbr.10d",
        "3ed37d70fd43b3c8ab0e02e0e36f38c701ecc512bf8290d05d29a3af95644ee5",
    ),
    (
        "era-vehicle-vw-transporter-van",
        "/poiesis/touring-campervan/dist/touring-campervan-pbr.10d",
        "98515d8d2abec8702e1dc119b3a694e89b640a8f7871ef36ba0a73cb60a47734",
    ),
    (
        "ambient-gymnorhina-family",
        "/intenteco/gymnorhina-tibicen/dist/gymnorhina-tibicen-pbr.10d",
        "77488c92f0f29a59f13e5cf0e023838af60dc6b39200f1e7a579157dde546906",
    ),
    (
        "ambient-macropus-graze",
        "/intenteco/macropus-giganteus/dist/macropus-giganteus-pbr.10d",
        "52c289fa3a3e51e155c603f30116586324f883c07d28bc9cc7813f6e4737e9dc",
    ),
    (
        "ambient-macropus-play",
        "/intenteco/macropus-giganteus/dist/macropus-giganteus-pbr.10d",
        "52c289fa3a3e51e155c603f30116586324f883c07d28bc9cc7813f6e4737e9dc",
    ),
];

/// Per-slug live `.hmc` Merkle Range transfer metrics (replaces static HUD byte figures).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HmcStreamMetrics {
    pub slug: String,
    pub transferred_bytes: u64,
    pub total_bundle_bytes: u64,
    pub chunks_verified: u32,
    pub http_206_requests: u32,
    pub mirror_id: String,
    pub merkle_verified: bool,
}

/// Process-local live federation telemetry snapshot published to HUDs and diagnostics.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FederationTelemetrySnapshot {
    pub by_slug: BTreeMap<String, HmcStreamMetrics>,
    pub total_transferred_bytes: u64,
    pub total_bundle_bytes: u64,
    pub total_chunks_verified: u64,
    pub tamper_rejections: u64,
    pub mirror_failovers: u64,
    pub qdnf_routes_resolved: u64,
    pub peer_sync_consented: bool,
    pub solid_bridge_consented: bool,
    pub paraconsistent_conflicts: usize,
}

thread_local! {
    static FEDERATION_TELEMETRY: RefCell<FederationTelemetrySnapshot> =
        RefCell::new(FederationTelemetrySnapshot::default());
    static RUNTIME_MANIFEST_PINS: RefCell<BTreeMap<String, VerifiedSha256>> =
        const { RefCell::new(BTreeMap::new()) };
    static PEER_FEDERATION: RefCell<SanctuaryPeerFederation> =
        RefCell::new(SanctuaryPeerFederation::new());
}

/// Register a verified digest pin loaded from a mounted `.q42` catalog or cartridge at runtime.
pub fn register_runtime_manifest_digest(key: &str, digest: VerifiedSha256) {
    let clean = key.trim();
    if !clean.is_empty() {
        RUNTIME_MANIFEST_PINS.with(|m| {
            m.borrow_mut().insert(clean.to_string(), digest);
        });
    }
}

/// Resolve a non-zero [`VerifiedSha256`] for `(asset_id, url)` from runtime-mounted manifests
/// or sealed in-repo manifest digests. Returns `None` fail-closed when no digest is sealed.
pub fn resolve_in_repo_manifest_digest(asset_id: &str, url: &str) -> Option<VerifiedSha256> {
    let runtime_hit = RUNTIME_MANIFEST_PINS.with(|m| {
        let guard = m.borrow();
        guard.get(asset_id).or_else(|| guard.get(url)).copied()
    });
    if runtime_hit.is_some() {
        return runtime_hit;
    }
    for &(id, manifest_url, hex) in IN_REPO_MANIFEST_DIGESTS {
        if id == asset_id || manifest_url == url {
            return VerifiedSha256::from_hex(hex).ok();
        }
    }
    None
}

/// Record live HTTP 206 Merkle Range transfer counters for `slug` (consumed by `civics_kit_hud`).
pub fn record_hmc_range_transfer(
    slug: &str,
    transferred_bytes: u64,
    total_bundle_bytes: u64,
    chunks_verified: u32,
    mirror_id: &str,
    merkle_verified: bool,
) {
    FEDERATION_TELEMETRY.with(|t| {
        let mut st = t.borrow_mut();
        let entry = st
            .by_slug
            .entry(slug.to_string())
            .or_insert_with(|| HmcStreamMetrics {
                slug: slug.to_string(),
                ..Default::default()
            });
        entry.transferred_bytes = entry.transferred_bytes.saturating_add(transferred_bytes);
        if total_bundle_bytes > 0 {
            entry.total_bundle_bytes = total_bundle_bytes;
        }
        entry.chunks_verified = entry.chunks_verified.saturating_add(chunks_verified);
        entry.http_206_requests = entry.http_206_requests.saturating_add(1);
        if !mirror_id.is_empty() {
            entry.mirror_id = mirror_id.to_string();
        }
        entry.merkle_verified = entry.merkle_verified || merkle_verified;

        st.total_transferred_bytes = st
            .by_slug
            .values()
            .map(|e| e.transferred_bytes)
            .sum();
        st.total_bundle_bytes = st
            .by_slug
            .values()
            .map(|e| e.total_bundle_bytes)
            .sum();
        st.total_chunks_verified = st
            .by_slug
            .values()
            .map(|e| u64::from(e.chunks_verified))
            .sum();
    });
    publish_federation_telemetry();
}

pub fn record_merkle_tamper_rejection() {
    FEDERATION_TELEMETRY.with(|t| {
        let mut st = t.borrow_mut();
        st.tamper_rejections = st.tamper_rejections.saturating_add(1);
    });
    publish_federation_telemetry();
}

pub fn record_mirror_failover() {
    FEDERATION_TELEMETRY.with(|t| {
        let mut st = t.borrow_mut();
        st.mirror_failovers = st.mirror_failovers.saturating_add(1);
    });
    publish_federation_telemetry();
}

pub fn record_qdnf_route_resolved() {
    FEDERATION_TELEMETRY.with(|t| {
        let mut st = t.borrow_mut();
        st.qdnf_routes_resolved = st.qdnf_routes_resolved.saturating_add(1);
    });
    publish_federation_telemetry();
}

/// Read live `(transferred_bytes, total_bundle_bytes)` for `slug` (or aggregate if slug has 0).
pub fn live_hmc_counters_for_slug(slug: &str) -> Option<(u64, u64)> {
    FEDERATION_TELEMETRY.with(|t| {
        let st = t.borrow();
        if let Some(m) = st.by_slug.get(slug) {
            if m.transferred_bytes > 0 {
                return Some((m.transferred_bytes, m.total_bundle_bytes));
            }
        }
        if st.total_transferred_bytes > 0 {
            return Some((st.total_transferred_bytes, st.total_bundle_bytes));
        }
        None
    })
}

pub fn federation_telemetry_snapshot() -> FederationTelemetrySnapshot {
    let (peer_ok, solid_ok, conflicts) = PEER_FEDERATION.with(|p| {
        let pf = p.borrow();
        (
            pf.is_peer_sync_consented(),
            pf.is_solid_bridge_consented(),
            pf.paraconsistent_conflict_count(),
        )
    });
    FEDERATION_TELEMETRY.with(|t| {
        let mut snap = t.borrow().clone();
        snap.peer_sync_consented = peer_ok;
        snap.solid_bridge_consented = solid_ok;
        snap.paraconsistent_conflicts = conflicts;
        snap
    })
}

#[cfg(test)]
pub fn reset_federation_telemetry_for_test() {
    FEDERATION_TELEMETRY.with(|t| *t.borrow_mut() = FederationTelemetrySnapshot::default());
    RUNTIME_MANIFEST_PINS.with(|m| m.borrow_mut().clear());
    PEER_FEDERATION.with(|p| *p.borrow_mut() = SanctuaryPeerFederation::new());
}

/// Publish live federation metrics onto `window.__webizenFederationTelemetry` on `wasm32`.
pub fn publish_federation_telemetry() {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(win) = web_sys::window() {
            let snap = federation_telemetry_snapshot();
            if let Ok(raw) = serde_json::to_string(&snap) {
                if let Ok(js_obj) = js_sys::JSON::parse(&raw) {
                    let _ = js_sys::Reflect::set(
                        &win,
                        &wasm_bindgen::JsValue::from_str("__webizenFederationTelemetry"),
                        &js_obj,
                    );
                }
            }
        }
    }
}

/// WASM HTTP 206 byte-range fetch with automatic signed-mirror failover under `COEP: require-corp`.
#[cfg(target_arch = "wasm32")]
pub async fn fetch_range_with_mirror_failover(
    directory: &SignedMirrorDirectory,
    logical_path: &str,
    window_range: ByteRangeWindow,
    visitor_cell: qualia_qdnf::CbUsriCellTag,
    health: &mut MirrorHealthTracker,
) -> Result<(String, Vec<u8>), String> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;

    directory.verify()?;
    let candidates = directory.resolve_failover_urls(logical_path, visitor_cell, health)?;
    let win = web_sys::window().ok_or_else(|| "No browser window".to_string())?;
    let expected_len = usize::try_from(window_range.byte_len())
        .map_err(|_| "Range window overflows usize".to_string())?;
    let mut last_err = String::from("No healthy mirrors");

    for cand in candidates {
        let headers = web_sys::Headers::new().map_err(|_| "Headers alloc failed".to_string())?;
        let _ = headers.set("Range", &window_range.http_range_header());
        let opts = web_sys::RequestInit::new();
        opts.set_method("GET");
        opts.set_headers(headers.unchecked_ref());
        if cand.url.starts_with("http://") || cand.url.starts_with("https://") {
            opts.set_mode(web_sys::RequestMode::Cors);
        } else {
            opts.set_mode(web_sys::RequestMode::SameOrigin);
        }
        let Ok(req) = web_sys::Request::new_with_str_and_init(&cand.url, &opts) else {
            health.mark_degraded(&cand.mirror_id);
            record_mirror_failover();
            continue;
        };
        let Ok(resp_val) = JsFuture::from(win.fetch_with_request(&req)).await else {
            health.mark_degraded(&cand.mirror_id);
            record_mirror_failover();
            last_err = format!("Network error on mirror {}", cand.mirror_id);
            continue;
        };
        let Ok(resp) = resp_val.dyn_into::<web_sys::Response>() else {
            health.mark_degraded(&cand.mirror_id);
            record_mirror_failover();
            continue;
        };
        if resp.status() != 206 {
            health.mark_degraded(&cand.mirror_id);
            record_mirror_failover();
            last_err = format!("Mirror {} returned HTTP {}", cand.mirror_id, resp.status());
            continue;
        }
        let Ok(ab_prom) = resp.array_buffer() else {
            health.mark_degraded(&cand.mirror_id);
            record_mirror_failover();
            continue;
        };
        let Ok(ab) = JsFuture::from(ab_prom).await else {
            health.mark_degraded(&cand.mirror_id);
            record_mirror_failover();
            continue;
        };
        let bytes = js_sys::Uint8Array::new(&ab).to_vec();
        if bytes.len() != expected_len {
            health.mark_degraded(&cand.mirror_id);
            record_mirror_failover();
            last_err = format!(
                "Mirror {} range length mismatch: got {}, expected {}",
                cand.mirror_id,
                bytes.len(),
                expected_len
            );
            continue;
        }
        return Ok((cand.mirror_id, bytes));
    }
    Err(last_err)
}
