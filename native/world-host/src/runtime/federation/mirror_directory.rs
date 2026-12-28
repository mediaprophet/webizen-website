// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Signed `.q42` mirror directory verification (QECP `Ed25519 + ML-DSA-65/87`), `qualia-qdnf`
//! DID/URI routing + `CbUsriCellTag` locality ordering, and automatic multi-mirror failover
//! under `COEP: require-corp` (`REQ-CORE-06`, `REQ-DECENT-01`, `SOTA-14A`).

#![allow(dead_code)]

use crate::qecp_signatures::{
    canonical_json_bytes, verify_manifest_envelope, QecpManifestEnvelope, QecpSignatureAlg,
    QecpSigningKeypair,
};
use crate::runtime::verified_digest::VerifiedSha256;
use qualia_qdnf::{
    resolve_qdnf_did, route_qdnf_uri, CbUsriCellTag, QdnfDidMethod, QdnfError, QdnfRealm,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// FIPS 204 domain separation context for signed mirror directories.
pub const QECP_CTX_MIRROR_DIRECTORY: &[u8] = b"webizen-qecp-v1:mirror-directory";

/// Canonical bioregion code for South-Eastern Australia / Cotter Catchment (`SE-AU`).
pub const SE_AUSTRALIA_BIOREGION_CODE: u32 = 0x0E01;

/// Single mirror entry inside a signed `.q42` / `yaml-ld-q42` federation mirror directory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MirrorDirectoryEntry {
    pub mirror_id: String,
    pub base_url: String,
    pub namespaces: Vec<String>,
    pub priority: u16,
    pub bioregion_code: u32,
    pub healpix_order: u8,
    pub healpix_pixel: u64,
    pub supports_http_206_range: bool,
    pub corp_cross_origin: bool,
    pub coep_compatible: bool,
}

impl MirrorDirectoryEntry {
    pub fn cell_tag(&self) -> Result<CbUsriCellTag, QdnfError> {
        CbUsriCellTag::try_derive_bioregion(
            self.bioregion_code,
            self.healpix_order,
            self.healpix_pixel,
        )
    }

    pub fn covers_logical_path(&self, logical_path: &str) -> bool {
        self.namespaces
            .iter()
            .any(|prefix| logical_path.starts_with(prefix.as_str()))
    }

    pub fn is_safe_base_url(&self) -> bool {
        let b = self.base_url.trim();
        if b.is_empty()
            || b.bytes().any(|c| c.is_ascii_control() || c.is_ascii_whitespace())
            || b.contains("..")
            || b.contains('\\')
            || b.contains('@')
        {
            return false;
        }
        if b == "/" || (b.starts_with('/') && !b.starts_with("//")) {
            return true;
        }
        b.starts_with("https://")
            || b.starts_with("http://127.0.0.1:")
            || b.starts_with("http://localhost:")
    }

    pub fn materialize_url(&self, logical_path: &str) -> String {
        let base = self.base_url.trim().trim_end_matches('/');
        if base.is_empty() || base == "/" {
            logical_path.to_string()
        } else {
            format!("{base}{logical_path}")
        }
    }
}

/// Unsigned payload body of a federation mirror directory (signed canonically via QECP).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MirrorDirectoryPayload {
    pub schema: String,
    pub directory_id: String,
    pub issued_at_unix: i64,
    pub catalog_q42_sha256: VerifiedSha256,
    pub mirrors: Vec<MirrorDirectoryEntry>,
}

/// QECP-signed mirror directory (`Ed25519 + ML-DSA-65/87`). Rejects unsigned or tampered entries.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedMirrorDirectory {
    pub payload: MirrorDirectoryPayload,
    pub qecp_signature: QecpManifestEnvelope,
}

impl SignedMirrorDirectory {
    pub fn sign(
        payload: MirrorDirectoryPayload,
        signer_did: &str,
        keypair: &QecpSigningKeypair,
    ) -> Result<Self, String> {
        validate_payload_invariants(&payload)?;
        let canonical = canonical_payload_bytes(&payload)?;
        let qecp_signature =
            keypair.sign_manifest_envelope(signer_did, QECP_CTX_MIRROR_DIRECTORY, &canonical)?;
        Ok(Self {
            payload,
            qecp_signature,
        })
    }

    /// Strictly verify QECP dual signature + payload invariants fail-closed.
    pub fn verify(&self) -> Result<QecpSignatureAlg, String> {
        validate_payload_invariants(&self.payload)?;
        let canonical = canonical_payload_bytes(&self.payload)?;
        verify_manifest_envelope(&self.qecp_signature, QECP_CTX_MIRROR_DIRECTORY, &canonical)
    }

    /// Resolve a `qualia://`, `q42s://`, `webizen://`, `solid://`, or `/...` logical path
    /// into an ordered list of verified mirror candidate URLs ranked by `CbUsriCellTag` locality,
    /// health state, and priority — with zero hardcoded GitHub org rewrites.
    pub fn resolve_failover_urls(
        &self,
        logical_uri_or_path: &str,
        visitor_cell: CbUsriCellTag,
        health: &MirrorHealthTracker,
    ) -> Result<Vec<ResolvedMirrorCandidate>, String> {
        let normalized_path = normalize_logical_resource_path(logical_uri_or_path)?;
        let mut scored: Vec<(bool, u8, u16, ResolvedMirrorCandidate)> = Vec::new();
        for m in &self.payload.mirrors {
            if !m.supports_http_206_range || !m.coep_compatible || !m.corp_cross_origin {
                continue;
            }
            if !m.covers_logical_path(&normalized_path) {
                continue;
            }
            let cell = m
                .cell_tag()
                .map_err(|e| format!("Invalid mirror CB-USRI tag for {}: {e:?}", m.mirror_id))?;
            let locality = visitor_cell.locality_bucket(&cell);
            let degraded = health.is_degraded(&m.mirror_id);
            scored.push((
                degraded,
                locality,
                m.priority,
                ResolvedMirrorCandidate {
                    mirror_id: m.mirror_id.clone(),
                    url: m.materialize_url(&normalized_path),
                    locality_bucket: locality,
                    priority: m.priority,
                    degraded,
                },
            ));
        }
        scored.sort_by(|a, b| (a.0, a.1, a.2).cmp(&(b.0, b.1, b.2)));
        let out: Vec<ResolvedMirrorCandidate> = scored.into_iter().map(|(_, _, _, c)| c).collect();
        if out.is_empty() {
            return Err(format!(
                "No COEP/Range-compatible signed mirror covers {normalized_path}"
            ));
        }
        Ok(out)
    }
}

/// Concrete mirror candidate URL produced by [`SignedMirrorDirectory::resolve_failover_urls`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedMirrorCandidate {
    pub mirror_id: String,
    pub url: String,
    pub locality_bucket: u8,
    pub priority: u16,
    pub degraded: bool,
}

/// Tracks failed or tamper-caught mirrors so subsequent Range fetches automatically fail over
/// to healthy secondary mirrors.
#[derive(Clone, Debug, Default)]
pub struct MirrorHealthTracker {
    degraded_ids: BTreeSet<String>,
    failover_count: u64,
}

impl MirrorHealthTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mark_degraded(&mut self, mirror_id: &str) {
        if self.degraded_ids.insert(mirror_id.to_string()) {
            self.failover_count = self.failover_count.saturating_add(1);
        }
    }

    pub fn clear_degraded(&mut self, mirror_id: &str) {
        self.degraded_ids.remove(mirror_id);
    }

    pub fn is_degraded(&self, mirror_id: &str) -> bool {
        self.degraded_ids.contains(mirror_id)
    }

    pub fn failover_count(&self) -> u64 {
        self.failover_count
    }
}

/// Resolved QDNF route binding a URI or DID to its normative realm, PQC requirement, and
/// Chora outbound-worker isolation flag (`REQ-CORE-06`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QdnfRouteDecision {
    pub original: String,
    pub canonical_qdnf_uri: String,
    pub realm: String,
    pub requires_pqc_session: bool,
    pub isolated_outbound_worker: bool,
    pub route_qhash: u64,
    pub did_method: Option<String>,
}

/// Route a QDNF URI (`q42://`, `q42s://`, `webizen://`, `solid://`, `https://`), `qualia://`
/// logical URI, or `did:q42:` / `did:qi:` identifier via `qualia-qdnf`.
pub fn route_federated_identifier(input: &str) -> Result<QdnfRouteDecision, String> {
    let trimmed = input.trim();
    if trimmed.starts_with("did:") {
        let resolved = resolve_qdnf_did(trimmed)
            .map_err(|e| format!("QDNF DID resolution failed for '{trimmed}': {e:?}"))?;
        let (canonical_qdnf_uri, realm, did_method) = match resolved.method {
            QdnfDidMethod::Q42 => (
                format!("q42s://{}/", resolved.method_specific_id),
                "q42",
                "did:q42",
            ),
            QdnfDidMethod::Qi => (
                format!("webizen://{}/", resolved.method_specific_id),
                "webizen",
                "did:qi",
            ),
        };
        return Ok(QdnfRouteDecision {
            original: trimmed.to_string(),
            canonical_qdnf_uri,
            realm: realm.to_string(),
            requires_pqc_session: true,
            isolated_outbound_worker: false,
            route_qhash: resolved.identifier_qhash,
            did_method: Some(did_method.to_string()),
        });
    }

    let bridged = if let Some(rest) = trimmed.strip_prefix("qualia://") {
        format!("webizen://{rest}")
    } else {
        trimmed.to_string()
    };
    let (realm, requires_pqc_session, isolated_outbound_worker, route_qhash) = {
        let parsed = route_qdnf_uri(&bridged)
            .map_err(|e| format!("QDNF URI routing failed for '{trimmed}': {e:?}"))?;
        let realm = match parsed.realm {
            QdnfRealm::Q42 => "q42",
            QdnfRealm::Webizen => "webizen",
            QdnfRealm::Solid => "solid",
            QdnfRealm::HttpsOutbound => "https-outbound",
        };
        (
            realm,
            parsed.requires_pqc_session,
            parsed.isolated_outbound_worker,
            parsed.route_qhash,
        )
    };
    Ok(QdnfRouteDecision {
        original: trimmed.to_string(),
        canonical_qdnf_uri: bridged,
        realm: realm.to_string(),
        requires_pqc_session,
        isolated_outbound_worker,
        route_qhash,
        did_method: None,
    })
}

/// Normalize a `qualia://` logical URI or leading-slash resource path cleanly without
/// hardcoded third-party host rewrites.
pub fn normalize_logical_resource_path(raw: &str) -> Result<String, String> {
    let s = raw.trim();
    if s.is_empty()
        || s.bytes().any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
        || s.contains("..")
        || s.contains('\\')
    {
        return Err(format!("Refused unsafe resource path: {raw}"));
    }
    let path = if let Some(rest) = s.strip_prefix("qualia://") {
        format!("/{rest}")
    } else if s.starts_with('/') && !s.starts_with("//") {
        s.to_string()
    } else {
        return Err(format!(
            "Logical mirror path must start with '/' or 'qualia://', got: {raw}"
        ));
    };
    if path.contains("//") {
        return Err(format!("Refused double-slash path: {raw}"));
    }
    Ok(path)
}

fn validate_payload_invariants(payload: &MirrorDirectoryPayload) -> Result<(), String> {
    if payload.schema != "webizen.federation-mirrors/v1" {
        return Err(format!("Unexpected mirror directory schema: {}", payload.schema));
    }
    if payload.directory_id.trim().is_empty() || payload.mirrors.is_empty() {
        return Err("Mirror directory must declare non-empty directory_id and mirrors".into());
    }
    let mut seen_ids = BTreeSet::new();
    for m in &payload.mirrors {
        if m.mirror_id.trim().is_empty() || !seen_ids.insert(m.mirror_id.as_str()) {
            return Err(format!("Invalid or duplicate mirror_id '{}'", m.mirror_id));
        }
        if !m.is_safe_base_url() {
            return Err(format!("Unsafe mirror base_url '{}'", m.base_url));
        }
        if m.namespaces.is_empty() {
            return Err(format!("Mirror '{}' has empty namespaces", m.mirror_id));
        }
        m.cell_tag()
            .map_err(|e| format!("Invalid CB-USRI cell on '{}': {e:?}", m.mirror_id))?;
    }
    Ok(())
}

fn canonical_payload_bytes(payload: &MirrorDirectoryPayload) -> Result<Vec<u8>, String> {
    let val = serde_json::to_value(payload)
        .map_err(|e| format!("Failed serializing mirror directory payload: {e}"))?;
    canonical_json_bytes(&val)
}
