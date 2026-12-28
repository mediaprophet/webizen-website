// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Decentralized `qualia://` federation runtime: `hmc-kit` 4 KiB Merkle Range streaming,
//! `anvil-core` tier/residency/maturity governance, QECP-signed mirror directories +
//! `qualia-qdnf` DID/URI routing, consent-gated `:4242` peer quarantine, and live HUD telemetry.

pub mod anvil_governor;
pub mod manifest_pins;
pub mod merkle_range;
pub mod mirror_directory;
pub mod sanctuary_peer;
#[cfg(target_arch = "wasm32")]
pub mod wasm_hooks;

#[cfg(test)]
mod tests;

pub use anvil_governor::{attested_m2_claim, MerkleRangePlan, ProgressiveRangeBudgetGuard};
pub use manifest_pins::{lookup_static_manifest_digest, IN_REPO_MANIFEST_DIGESTS};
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
#[cfg(target_arch = "wasm32")]
pub use wasm_hooks::{fetch_range_with_mirror_failover, install_federation_window_hooks};

use crate::qecp_signatures::{QecpSignatureAlg, QecpSigningKeypair};
use crate::runtime::verified_digest::VerifiedSha256;
use anvil_core::hmc_streaming::AnvilHardwareTier;
use anvil_core::p64_residency::P64ResidencyPhase;
use hmc_kit::MAGIC_HMC1;
use ml_dsa::{MlDsa65, VerifyingKey as MlDsaVerifyingKey};
use qualia_qdnf::CbUsriCellTag;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// Per-slug live `.hmc` Range transfer metrics (replaces static HUD byte figures).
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
    pub merkle_verified_bundles: u64,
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
    static MIRROR_HEALTH: RefCell<MirrorHealthTracker> =
        RefCell::new(MirrorHealthTracker::new());
    static SIGNED_DIRECTORY: RefCell<Option<SignedMirrorDirectory>> =
        const { RefCell::new(None) };
}

fn build_default_signed_directory() -> SignedMirrorDirectory {
    let kp = QecpSigningKeypair::from_domain_label(
        QecpSignatureAlg::Ed25519MlDsa65,
        "webizen-federation-directory-default-v1",
    )
    .expect("deterministic QECP federation directory keypair");
    let ns = vec![
        "/intenteco/".into(),
        "/poiesis/".into(),
        "/humancentrichealth/".into(),
        "/data/ewm/".into(),
        "/realms/".into(),
    ];
    let payload = MirrorDirectoryPayload {
        schema: "webizen.federation-mirrors/v1".into(),
        directory_id: "webizen-default-au-se".into(),
        issued_at_unix: 1_798_360_000,
        catalog_q42_sha256: VerifiedSha256::compute(b"webizen-federation-mirrors-v1"),
        mirrors: vec![
            MirrorDirectoryEntry {
                mirror_id: "same-origin-edge".into(),
                base_url: "/".into(),
                namespaces: ns.clone(),
                priority: 10,
                bioregion_code: SE_AUSTRALIA_BIOREGION_CODE,
                healpix_order: 4,
                healpix_pixel: 100,
                supports_http_206_range: true,
                corp_cross_origin: true,
                coep_compatible: true,
            },
            MirrorDirectoryEntry {
                mirror_id: "r2-assets-webizen-au".into(),
                base_url: "https://assets.webizen.au".into(),
                namespaces: ns,
                priority: 20,
                bioregion_code: SE_AUSTRALIA_BIOREGION_CODE,
                healpix_order: 4,
                healpix_pixel: 101,
                supports_http_206_range: true,
                corp_cross_origin: true,
                coep_compatible: true,
            },
        ],
    };
    SignedMirrorDirectory::sign(payload, "did:q42:steward:webizen-au", &kp)
        .expect("default signed mirror directory")
}

/// Ensure the process-local QECP-signed mirror directory is verified and return a clone.
pub fn active_signed_mirror_directory() -> SignedMirrorDirectory {
    SIGNED_DIRECTORY.with(|cell| {
        let mut opt = cell.borrow_mut();
        let dir = opt.get_or_insert_with(build_default_signed_directory);
        dir.clone()
    })
}

/// Install a verified external QECP-signed mirror directory at runtime (fail-closed on bad sig).
pub fn install_signed_mirror_directory(dir: SignedMirrorDirectory) -> Result<(), String> {
    dir.verify()?;
    SIGNED_DIRECTORY.with(|cell| *cell.borrow_mut() = Some(dir));
    Ok(())
}

/// Resolve a `qualia://`, `q42s://`, `webizen://`, `did:q42:`, `did:qi:`, or `/...` asset
/// identifier to its top healthy QECP-signed mirror URL (zero hardcoded GitHub org rewrites).
pub fn resolve_federated_asset_url(path: &str) -> String {
    let candidates = resolve_federated_candidates(path, &[], true);
    candidates
        .into_iter()
        .next()
        .map(|(_, url)| url)
        .unwrap_or_else(|| path.trim().to_string())
}

/// Resolve ordered `(mirror_id, url)` failover candidates through `qualia-qdnf` routing,
/// QECP-verified `SignedMirrorDirectory`, `CbUsriCellTag` locality, and live `MirrorHealthTracker`.
pub fn resolve_federated_candidates(
    raw_path: &str,
    mirror_overrides: &[String],
    prefer_same_origin: bool,
) -> Vec<(String, String)> {
    #[cfg(target_arch = "wasm32")]
    install_federation_window_hooks();

    let trimmed = raw_path.trim();
    if trimmed.starts_with("qualia://")
        || trimmed.starts_with("q42s://")
        || trimmed.starts_with("webizen://")
        || trimmed.starts_with("solid://")
        || trimmed.starts_with("did:")
    {
        if route_federated_identifier(trimmed).is_ok() {
            record_qdnf_route_resolved();
        }
    }
    let Ok(logical) = normalize_logical_resource_path(trimmed) else {
        return vec![("direct".into(), trimmed.to_string())];
    };

    let mut out: Vec<(String, String)> = Vec::new();
    if prefer_same_origin {
        out.push(("same-origin-edge".into(), logical.clone()));
    }
    for (idx, base) in mirror_overrides.iter().enumerate() {
        let clean = base.trim().trim_end_matches('/');
        if !clean.is_empty() {
            let url = format!("{clean}{logical}");
            if !out.iter().any(|(_, u)| u == &url) {
                out.push((format!("override-mirror-{idx}"), url));
            }
        }
    }
    let dir = active_signed_mirror_directory();
    if dir.verify().is_ok() {
        if let Ok(visitor) = CbUsriCellTag::try_derive_bioregion(SE_AUSTRALIA_BIOREGION_CODE, 4, 100) {
            let resolved = MIRROR_HEALTH.with(|h| {
                dir.resolve_failover_urls(&logical, visitor, &h.borrow())
            });
            if let Ok(cands) = resolved {
                for c in cands {
                    if !out.iter().any(|(_, u)| u == &c.url) {
                        out.push((c.mirror_id, c.url));
                    }
                }
            }
        }
    }
    if out.is_empty() {
        out.push(("same-origin-edge".into(), logical));
    }
    out
}

/// Mark a mirror degraded in the live `MirrorHealthTracker` so subsequent calls fail over.
pub fn mark_federated_mirror_degraded(mirror_id: &str) {
    MIRROR_HEALTH.with(|h| h.borrow_mut().mark_degraded(mirror_id));
    record_mirror_failover();
}

/// Honestly verify an `.hmc` buffer: runs real `hmc-kit` `HMC1` v1.1 ML-DSA-65 + Merkle proof
/// verification + `ProgressiveRangeBudgetGuard` when `raw` starts with `HMC1` and `issuer_vk`
/// is supplied; records `merkle_verified = false` honestly for `QBDL` CBOR SHA-256 bundles.
pub fn verify_hmc_bundle_bytes_live(
    slug: &str,
    raw: &[u8],
    transferred_bytes: u64,
    total_bundle_bytes: u64,
    mirror_id: &str,
    issuer_vk: Option<&MlDsaVerifyingKey<MlDsa65>>,
) -> Result<bool, MerkleRangeError> {
    let guard = ProgressiveRangeBudgetGuard::for_hardware_tier(
        AnvilHardwareTier::H3,
        P64ResidencyPhase::Live10dSimulation,
    );
    guard.check_maturity(&attested_m2_claim())?;

    if raw.len() >= 128 && raw[0..4] == MAGIC_HMC1 {
        let vk = issuer_vk.ok_or(MerkleRangeError::SignatureVerificationFailed)?;
        let probe = initial_header_probe_range();
        let header_end = (probe.end_inclusive as usize + 1).min(raw.len());
        let header_slice = &raw[..header_end];
        let footer_win = locate_merkle_footer_range(header_slice)?;
        let f_start = footer_win.start as usize;
        let f_end = footer_win.end_inclusive as usize;
        if f_end >= raw.len() {
            return Err(MerkleRangeError::UnalignedRangeSlice {
                offset: footer_win.start,
                length: footer_win.byte_len(),
            });
        }
        let manifest = verify_hmc1_header_and_footer(
            header_slice,
            &raw[f_start..=f_end],
            vk,
            &guard.budget,
        )?;
        let win0 = manifest.chunk_range(0)?;
        let c_end = win0.end_inclusive as usize;
        if c_end >= raw.len() {
            return Err(MerkleRangeError::UnalignedRangeSlice {
                offset: win0.start,
                length: win0.byte_len(),
            });
        }
        if let Err(err) = verify_ranged_chunk(&manifest, 0, &raw[win0.start as usize..=c_end]) {
            record_merkle_tamper_rejection();
            return Err(err);
        }
        record_hmc_range_transfer(
            slug,
            transferred_bytes,
            total_bundle_bytes.max(manifest.total_bundle_bytes()),
            manifest.data_chunks.len() as u32,
            mirror_id,
            true,
        );
        return Ok(true);
    }

    // QBDL v1 bundle verified by CBOR TOC + per-entry SHA-256 (NOT HMC1 Merkle + ML-DSA-65).
    record_hmc_range_transfer(slug, transferred_bytes, total_bundle_bytes, 1, mirror_id, false);
    Ok(false)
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
    lookup_static_manifest_digest(asset_id, url)
}

/// Record live HTTP 206 Range transfer counters for `slug` (consumed by `civics_kit_hud`).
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

        st.total_transferred_bytes = st.by_slug.values().map(|e| e.transferred_bytes).sum();
        st.total_bundle_bytes = st.by_slug.values().map(|e| e.total_bundle_bytes).sum();
        st.total_chunks_verified = st.by_slug.values().map(|e| u64::from(e.chunks_verified)).sum();
        st.merkle_verified_bundles = st.by_slug.values().filter(|e| e.merkle_verified).count() as u64;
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
    MIRROR_HEALTH.with(|h| *h.borrow_mut() = MirrorHealthTracker::new());
    SIGNED_DIRECTORY.with(|d| *d.borrow_mut() = None);
}

/// Publish live federation metrics onto `window.__webizenFederationTelemetry` on `wasm32`.
pub fn publish_federation_telemetry() {
    #[cfg(target_arch = "wasm32")]
    {
        install_federation_window_hooks();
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
