// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Social-graph WorldContribution schema, QECP hybrid signatures, and container verification.

use super::types::{
    DynamicContainerKind, MAGIC_10D, MAGIC_Q42, MAGIC_QBDL_HMC, MAX_CONTRIBUTION_BYTES,
    MAX_CONTRIBUTION_TRIS, WORLD_CONTRIBUTION_SCHEMA,
};
use crate::qecp_signatures::{
    canonical_json_bytes, verify_qecp_detached_hex, QecpSignatureAlg, QecpSigningKeypair,
    QECP_CTX_WORLD_CONTRIBUTION,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ContributorIdentity {
    pub identifier: String,
    pub display_name: String,
    pub role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pod_uri: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_key_hex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature_alg: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature_hex: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StewardshipMeta {
    pub kind: String,
    pub proposal_status: String,
    #[serde(default)]
    pub host_agreement_iri: Option<String>,
    #[serde(default)]
    pub supersedes_id: Option<String>,
    #[serde(default)]
    pub competes_with_ids: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ContributionBudgetClaim {
    pub total_triangles: u64,
    pub total_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ContributionArtifactRef {
    pub url: String,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ContributionMeshPlacement {
    pub id: String,
    pub url: String,
    pub sha256: String,
    pub bytes: u64,
    pub triangles: u64,
    #[serde(default)]
    pub offset_enu_m: Option<[f64; 3]>,
    #[serde(default)]
    pub yaw_rad: f64,
    #[serde(default = "default_scale")]
    pub scale: f64,
}

fn default_scale() -> f64 {
    1.0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ContributionArtifacts {
    #[serde(default)]
    pub graph_n3: Option<ContributionArtifactRef>,
    pub graph_q42: ContributionArtifactRef,
    #[serde(default)]
    pub logic_vibe: Option<ContributionArtifactRef>,
    #[serde(default)]
    pub bundle_hmc: Option<ContributionArtifactRef>,
    #[serde(default)]
    pub meshes_10d: Vec<ContributionMeshPlacement>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ContributionProvenance {
    pub licence: String,
    pub created_at: String,
    #[serde(default)]
    pub attribution: Option<String>,
    #[serde(default)]
    pub sources: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorldContribution {
    #[serde(rename = "@context", default, skip_serializing_if = "Option::is_none")]
    pub context: Option<serde_json::Value>,
    #[serde(rename = "@id", default, skip_serializing_if = "Option::is_none")]
    pub iri: Option<String>,
    #[serde(rename = "@type", default, skip_serializing_if = "Option::is_none")]
    pub rdf_type: Option<serde_json::Value>,
    pub schema: String,
    pub id: String,
    pub version: String,
    pub title: String,
    #[serde(default)]
    pub summary: Option<String>,
    pub non_violent: bool,
    pub contributor: ContributorIdentity,
    pub scope: String,
    pub stewardship: StewardshipMeta,
    pub anchor_enu_m: Vec<f64>,
    #[serde(default)]
    pub anchor_wgs84: Option<Vec<f64>>,
    #[serde(default)]
    pub yaw_rad: f64,
    #[serde(default = "default_footprint_radius")]
    pub footprint_radius_m: f64,
    pub budget_claim: ContributionBudgetClaim,
    pub artifacts: ContributionArtifacts,
    pub provenance: ContributionProvenance,
}

fn default_footprint_radius() -> f64 {
    12.0
}

impl WorldContribution {
    pub fn from_yaml_ld(raw: &str) -> Result<Self, String> {
        let env: serde_json::Value = webizen_cartridge::parse_yaml_value(raw.as_bytes())
            .map_err(|e| format!("Invalid world-contribution yaml-ld-q42: {e}"))?;
        webizen_cartridge::validate_yaml_ld_q42_envelope(&env)?;
        let parsed: Self = serde_json::from_value(env)
            .map_err(|e| format!("Invalid world-contribution yaml-ld-q42 schema: {e}"))?;
        parsed.validate()?;
        Ok(parsed)
    }

    pub fn from_json(raw: &str) -> Result<Self, String> {
        let parsed: Self = serde_json::from_str(raw)
            .map_err(|e| format!("Invalid world-contribution JSON: {e}"))?;
        parsed.validate()?;
        Ok(parsed)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema != WORLD_CONTRIBUTION_SCHEMA {
            return Err(format!(
                "Unsupported world-contribution schema {:?}; expected {:?}",
                self.schema, WORLD_CONTRIBUTION_SCHEMA
            ));
        }
        if !self.non_violent {
            return Err("Refused contribution: non_violent must be true".into());
        }
        if self.id.trim().len() < 3 || self.contributor.identifier.trim().len() < 4 {
            return Err("Refused contribution: missing id or contributor.identifier".into());
        }
        if self.anchor_enu_m.len() < 2 || !self.anchor_enu_m.iter().all(|v| v.is_finite()) {
            return Err("Refused contribution: anchor_enu_m must have finite [x, z]".into());
        }
        if self.budget_claim.total_triangles > MAX_CONTRIBUTION_TRIS {
            return Err(format!(
                "Refused contribution '{}': {} triangles exceeds per-contributor cap {}",
                self.id, self.budget_claim.total_triangles, MAX_CONTRIBUTION_TRIS
            ));
        }
        if self.budget_claim.total_bytes == 0 || self.budget_claim.total_bytes > MAX_CONTRIBUTION_BYTES
        {
            return Err(format!(
                "Refused contribution '{}': {} bytes outside per-contributor cap {}",
                self.id, self.budget_claim.total_bytes, MAX_CONTRIBUTION_BYTES
            ));
        }
        if self.stewardship.kind == "host-agreed-installation"
            && self
                .stewardship
                .host_agreement_iri
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .is_empty()
        {
            return Err(format!(
                "Deontic stewardship gate refused '{}': host-agreed-installation requires host_agreement_iri",
                self.id
            ));
        }
        if !is_valid_sha256_hex(&self.artifacts.graph_q42.sha256) {
            return Err("Refused contribution: invalid graph_q42 sha256".into());
        }
        self.verify_qecp_signature()?;
        Ok(())
    }

    /// Canonical UTF-8 JSON preimage for QECP hybrid signing (`contributor.signature_hex` stripped,
    /// while binding `contributor.identifier`, `contributor.signature_alg`, `contributor.public_key_hex`,
    /// `stewardship`, `budget_claim`, `artifacts`, and `provenance`).
    pub fn canonical_signing_bytes(&self) -> Result<Vec<u8>, String> {
        let mut unsigned = self.clone();
        unsigned.context = None;
        unsigned.iri = None;
        unsigned.rdf_type = None;
        unsigned.contributor.signature_hex = None;
        let val = serde_json::to_value(&unsigned)
            .map_err(|e| format!("Failed serializing WorldContribution for QECP signing: {e}"))?;
        canonical_json_bytes(&val)
    }

    /// Dual-sign this `WorldContribution` with a real QECP hybrid (`ed25519+ml-dsa-87` or `ed25519+ml-dsa-65`) keypair.
    pub fn sign_qecp(&mut self, keypair: &QecpSigningKeypair) -> Result<(), String> {
        self.contributor.signature_alg = Some(keypair.alg().as_str().to_string());
        self.contributor.public_key_hex = Some(keypair.public_key_hex());
        self.contributor.signature_hex = None;
        let payload = self.canonical_signing_bytes()?;
        let sig_hex = keypair.sign_detached_hex(QECP_CTX_WORLD_CONTRIBUTION, &payload)?;
        self.contributor.signature_hex = Some(sig_hex);
        Ok(())
    }

    /// Strictly verify the QECP hybrid (`ed25519+ml-dsa-87` or `ed25519+ml-dsa-65`) dual signature.
    /// Classical-only `"ed25519"` is unconditionally rejected; `"unsigned-local-draft"` is permitted
    /// exclusively for `scope == "local-private"` + `proposal_status == "draft"` with no `signature_hex`.
    pub fn verify_qecp_signature(&self) -> Result<Option<QecpSignatureAlg>, String> {
        if self.contributor.signature_alg.as_deref() == Some("unsigned-local-draft") {
            if self.scope != "local-private" || self.stewardship.proposal_status != "draft" {
                return Err(format!(
                    "Refused contribution '{}': 'unsigned-local-draft' is only permitted for local-private draft fragments",
                    self.id
                ));
            }
            if self.contributor.signature_hex.is_some() {
                return Err(format!(
                    "Refused contribution '{}': 'unsigned-local-draft' must not carry signature_hex",
                    self.id
                ));
            }
            return Ok(None);
        }

        let alg_str = self.contributor.signature_alg.as_deref().ok_or_else(|| {
            format!(
                "Refused contribution '{}': missing QECP signature_alg ('ed25519+ml-dsa-87' or 'ed25519+ml-dsa-65')",
                self.id
            )
        })?;
        let pk_hex = self.contributor.public_key_hex.as_deref().ok_or_else(|| {
            format!(
                "Refused contribution '{}': missing contributor.public_key_hex for QECP verification",
                self.id
            )
        })?;
        let sig_hex = self.contributor.signature_hex.as_deref().ok_or_else(|| {
            format!(
                "Refused contribution '{}': missing contributor.signature_hex for QECP verification",
                self.id
            )
        })?;

        let payload = self.canonical_signing_bytes()?;
        let alg = verify_qecp_detached_hex(
            alg_str,
            QECP_CTX_WORLD_CONTRIBUTION,
            &payload,
            pk_hex,
            sig_hex,
        )
        .map_err(|e| format!("Refused contribution '{}': {e}", self.id))?;
        Ok(Some(alg))
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

pub fn is_valid_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Cryptographic + magic-header gate for dynamically streamed `.10d`, `.hmc` (`QBDL`), `.q42`, and `.vibe` bytes.
pub fn verify_container_bytes(
    kind: DynamicContainerKind,
    bytes: &[u8],
    expected_sha256: &str,
    max_bytes: usize,
) -> Result<String, String> {
    if bytes.is_empty() {
        return Err("Refused empty container payload".into());
    }
    if bytes.len() > max_bytes {
        return Err(format!(
            "Refused {} payload: {} bytes exceeds cap {}",
            kind.as_str(),
            bytes.len(),
            max_bytes
        ));
    }
    let expected = crate::runtime::verified_digest::VerifiedSha256::from_hex(expected_sha256)
        .map_err(|e| {
            format!(
                "ENF-07 fail-closed: {} payload requires valid pinned SHA-256 ({e})",
                kind.as_str()
            )
        })?;
    if !expected.verify_bytes(bytes) {
        return Err(format!(
            "SHA-256 mismatch for {} payload",
            kind.as_str()
        ));
    }
    let digest = expected.to_hex();
    match kind {
        DynamicContainerKind::TenD => {
            if bytes.len() < 4 || &bytes[..4] != MAGIC_10D {
                return Err("Invalid .10d container magic (expected 10d\\0)".into());
            }
        }
        DynamicContainerKind::HmcQbdl => {
            if bytes.len() < 4 || &bytes[..4] != MAGIC_QBDL_HMC {
                return Err("Invalid .hmc container magic (expected QBDL)".into());
            }
        }
        DynamicContainerKind::Q42Volume => {
            if bytes.len() < 4 || (&bytes[..4] != MAGIC_Q42 && &bytes[..4] != b"Q42V") {
                return Err("Invalid .q42 volume magic (expected Q42\\0 or Q42V)".into());
            }
        }
        DynamicContainerKind::VibeScript => {
            let text = std::str::from_utf8(bytes)
                .map_err(|_| "Invalid .vibe module: must be valid UTF-8".to_string())?;
            if text.contains('\u{FFFD}') {
                return Err("Invalid .vibe module: contains UTF-8 replacement character".into());
            }
        }
    }
    Ok(digest)
}
