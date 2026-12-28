// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Consent-gated local `:4242` `qualia-peer` / `qualia-solid-bridge` controller enforcing
//! default-deny boot (`0` pre-consent calls), Sanctuary Staging Quarantine (`collect != activate`),
//! paraconsistent conflict preservation, and zero-PHI / location-export filtering (`REQ-DECENT-02`, `REQ-DECENT-03`).

#![allow(dead_code)]

use crate::port_4242_bridge::{
    validate_loopback_base_url, BridgeExecutionMode, SanctuaryManifoldState,
    SanctuaryQuarantineLedger, DEFAULT_DAEMON_BASE_URL, SANCTUARY_STAGING_COLLECTION_IRI,
};
use crate::qecp_signatures::{verify_manifest_envelope, QecpManifestEnvelope};
use crate::runtime::verified_digest::VerifiedSha256;
use anvil_core::maturity_gate::{validate_maturity_claim, MaturityGateClaim};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// FIPS 204 domain separation context for peer-contributed federated claims.
pub const QECP_CTX_PEER_CLAIM: &[u8] = b"webizen-qecp-v1:peer-claim";

/// Endpoint paths exposed on the local `:4242` daemon when consented by the natural person.
pub const QUALIA_PEER_SYNC_ENDPOINT: &str = "/qdnf/peer/sync";
pub const QUALIA_SOLID_BRIDGE_ENDPOINT: &str = "/solid/pod/bridge";

/// Peer claim payload submitted via local `qualia-peer` or `qualia-solid-bridge`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FederatedPeerClaim {
    pub claim_id: String,
    pub subject_iri: String,
    pub manifold_iri: String,
    pub q42_url: String,
    pub payload_sha256: VerifiedSha256,
    pub author_did: String,
    pub assertion_summary: String,
    pub created_unix: i64,
    pub ingested_unix: i64,
    pub maturity_tier_tag: String,
    pub attested_solely_by_probabilistic_agent: bool,
    pub uses_legacy_hex_color_fallback: bool,
    pub qecp_signature: QecpManifestEnvelope,
}

impl FederatedPeerClaim {
    pub fn canonical_signing_bytes(&self) -> Vec<u8> {
        format!(
            "{}|{}|{}|{}|{}|{}|{}|{}",
            self.claim_id,
            self.subject_iri,
            self.manifold_iri,
            self.q42_url,
            self.payload_sha256,
            self.author_did,
            self.assertion_summary,
            self.created_unix
        )
        .into_bytes()
    }
}

/// Preserved paraconsistent conflict record (multiple competing claims retained side-by-side;
/// never overwritten by Last-Write-Wins).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParaconsistentSubjectBucket {
    pub subject_iri: String,
    pub active_claim_ids: Vec<String>,
    pub conflict_detected: bool,
}

/// Consent-gated `:4242` peer & Solid bridge federation controller.
#[derive(Clone, Debug)]
pub struct SanctuaryPeerFederation {
    loopback_base_url: String,
    peer_sync_consented: bool,
    solid_bridge_consented: bool,
    quarantine: SanctuaryQuarantineLedger,
    claims: BTreeMap<String, FederatedPeerClaim>,
    activated_by_subject: BTreeMap<String, Vec<String>>,
    rejected_privacy_leaks: u64,
}

impl Default for SanctuaryPeerFederation {
    fn default() -> Self {
        Self::new()
    }
}

impl SanctuaryPeerFederation {
    /// Default-deny constructor: `peer_sync_consented = false`, `solid_bridge_consented = false`.
    pub fn new() -> Self {
        Self {
            loopback_base_url: DEFAULT_DAEMON_BASE_URL.to_string(),
            peer_sync_consented: false,
            solid_bridge_consented: false,
            quarantine: SanctuaryQuarantineLedger::new(),
            claims: BTreeMap::new(),
            activated_by_subject: BTreeMap::new(),
            rejected_privacy_leaks: 0,
        }
    }

    pub fn set_loopback_base_url(&mut self, raw: &str) -> Result<(), String> {
        self.loopback_base_url = validate_loopback_base_url(raw)?;
        Ok(())
    }

    pub fn grant_peer_sync_consent(&mut self) {
        self.peer_sync_consented = true;
    }

    pub fn revoke_peer_sync_consent(&mut self) {
        self.peer_sync_consented = false;
    }

    pub fn grant_solid_bridge_consent(&mut self) {
        self.solid_bridge_consented = true;
    }

    pub fn revoke_solid_bridge_consent(&mut self) {
        self.solid_bridge_consented = false;
    }

    pub fn is_peer_sync_consented(&self) -> bool {
        self.peer_sync_consented
    }

    pub fn is_solid_bridge_consented(&self) -> bool {
        self.solid_bridge_consented
    }

    /// Return the consented `:4242` `qualia-peer` endpoint URL, failing closed before consent.
    pub fn consented_peer_sync_url(&self) -> Result<String, String> {
        if !self.peer_sync_consented {
            return Err("Refused :4242 qualia-peer sync before explicit natural-person consent".into());
        }
        Ok(format!("{}{}", self.loopback_base_url, QUALIA_PEER_SYNC_ENDPOINT))
    }

    /// Return the consented `:4242` `qualia-solid-bridge` endpoint URL, failing closed before consent.
    pub fn consented_solid_bridge_url(&self) -> Result<String, String> {
        if !self.solid_bridge_consented {
            return Err("Refused :4242 qualia-solid-bridge access before explicit natural-person consent".into());
        }
        Ok(format!("{}{}", self.loopback_base_url, QUALIA_SOLID_BRIDGE_ENDPOINT))
    }

    /// Stage an incoming federated claim strictly into Sanctuary Quarantine (`collect != activate`).
    /// Rejects personal location-export tokens (`REQ-DECENT-03`) immediately fail-closed.
    pub fn collect_peer_claim(&mut self, claim: FederatedPeerClaim) -> Result<SanctuaryManifoldState, String> {
        if contains_forbidden_privacy_token(&claim) {
            self.rejected_privacy_leaks = self.rejected_privacy_leaks.saturating_add(1);
            return Err("REQ-DECENT-03: refused peer claim containing private location-export or host-path token".into());
        }
        if claim.claim_id.trim().is_empty()
            || claim.subject_iri.trim().is_empty()
            || claim.manifold_iri.trim().is_empty()
        {
            return Err("Peer claim requires non-empty claim_id, subject_iri, and manifold_iri".into());
        }
        let staged = self.quarantine.collect_into_quarantine(
            claim.manifold_iri.clone(),
            claim.q42_url.clone(),
            claim.payload_sha256.to_hex(),
            claim.created_unix,
            claim.ingested_unix,
        );
        let state = staged.state;
        self.claims.insert(claim.manifold_iri.clone(), claim);
        Ok(state)
    }

    /// Verify QECP dual signature (`Ed25519 + ML-DSA-65/87`) and `anvil-core::maturity_gate`
    /// over a quarantined peer claim, advancing it to `PolicyVerified` (still NOT activated).
    pub fn verify_quarantined_claim(&mut self, manifold_iri: &str) -> Result<(), String> {
        let claim = self
            .claims
            .get(manifold_iri)
            .ok_or_else(|| format!("Unknown quarantined peer manifold: {manifold_iri}"))?;
        let tier = anvil_core::maturity_gate::CommonsMaturityTier::from_canonical_tag(
            &claim.maturity_tier_tag,
        )
        .ok_or_else(|| format!("Unknown maturity_tier '{}'", claim.maturity_tier_tag))?;
        let gate_claim = MaturityGateClaim {
            tier,
            attested_solely_by_probabilistic_agent: claim.attested_solely_by_probabilistic_agent,
            uses_legacy_hex_color_fallback: claim.uses_legacy_hex_color_fallback,
        };
        validate_maturity_claim(&gate_claim)
            .map_err(|e| format!("Anvil maturity gate rejected peer claim: {e:?}"))?;
        verify_manifest_envelope(
            &claim.qecp_signature,
            QECP_CTX_PEER_CLAIM,
            &claim.canonical_signing_bytes(),
        )?;
        self.quarantine.record_policy_verification(manifold_iri, true)
    }

    /// Activate a policy-verified quarantined claim strictly after explicit natural-person consent.
    /// Competing claims targeting the same `subject_iri` are preserved side-by-side paraconsistently.
    pub fn activate_consented_claim(
        &mut self,
        manifold_iri: &str,
    ) -> Result<ParaconsistentSubjectBucket, String> {
        self.quarantine.activate_with_user_consent(manifold_iri)?;
        let claim = self
            .claims
            .get(manifold_iri)
            .ok_or_else(|| format!("Missing claim metadata for {manifold_iri}"))?;
        let bucket = self
            .activated_by_subject
            .entry(claim.subject_iri.clone())
            .or_default();
        if !bucket.iter().any(|id| id == &claim.claim_id) {
            bucket.push(claim.claim_id.clone());
        }
        Ok(ParaconsistentSubjectBucket {
            subject_iri: claim.subject_iri.clone(),
            active_claim_ids: bucket.clone(),
            conflict_detected: bucket.len() > 1,
        })
    }

    pub fn is_claim_activated(&self, manifold_iri: &str) -> bool {
        self.quarantine.is_activated(manifold_iri)
    }

    pub fn active_claims_for_subject(&self, subject_iri: &str) -> Vec<&FederatedPeerClaim> {
        let Some(ids) = self.activated_by_subject.get(subject_iri) else {
            return Vec::new();
        };
        ids.iter()
            .filter_map(|cid| self.claims.values().find(|c| &c.claim_id == cid))
            .collect()
    }

    pub fn paraconsistent_conflict_count(&self) -> usize {
        self.activated_by_subject
            .values()
            .filter(|ids| ids.len() > 1)
            .count()
    }

    pub fn status_json(&self, mode: BridgeExecutionMode) -> Value {
        let mut base = self.quarantine.public_status_json(mode);
        if let Some(obj) = base.as_object_mut() {
            obj.insert("peer_sync_consented".into(), json!(self.peer_sync_consented));
            obj.insert("solid_bridge_consented".into(), json!(self.solid_bridge_consented));
            obj.insert("staging_iri".into(), json!(SANCTUARY_STAGING_COLLECTION_IRI));
            obj.insert(
                "paraconsistent_conflicts".into(),
                json!(self.paraconsistent_conflict_count()),
            );
            obj.insert(
                "rejected_privacy_leaks".into(),
                json!(self.rejected_privacy_leaks),
            );
        }
        base
    }
}

fn contains_forbidden_privacy_token(claim: &FederatedPeerClaim) -> bool {
    let forbidden = [
        concat!("time", "line.json"),
        concat!("inferred_", "work"),
        concat!("c:", "\\", "users", "\\"),
        concat!("c:", "/", "users", "/"),
        concat!("c:", "\\", "github", "\\"),
        concat!("c:", "/", "github", "/"),
    ];
    for field in [
        claim.claim_id.as_str(),
        claim.subject_iri.as_str(),
        claim.manifold_iri.as_str(),
        claim.q42_url.as_str(),
        claim.author_did.as_str(),
        claim.assertion_summary.as_str(),
    ] {
        let low = field.to_ascii_lowercase();
        if forbidden.iter().any(|tok| low.contains(tok)) {
            return true;
        }
    }
    false
}
