//! Dynamic Open-World Runtime: Runtime `.hmc` (QBDL) & `.10d` Asset Admission,
//! Native `.q42` RDF/Logic Decoding, `.vibe` VibeScript (`PoetSnapshot`) Pack Execution,
//! and Consented Social-Graph Multi-World Contributions (`OW-15`–`OW-18`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Zero hardcoded stories, vehicles, or missions live in this module. All narratives,
//! jobs, missions, tasks, budgets, and multi-participant world contributions are loaded
//! dynamically from `.q42`, `.vibe`, `.10d`, and `.hmc` containers with cryptographic
//! SHA-256 verification, per-contributor resource caps, and paraconsistent proposal retention.

#![allow(dead_code)]

use crate::qecp_signatures::{
    canonical_json_bytes, verify_qecp_detached_hex, QecpSignatureAlg, QecpSigningKeypair,
    QECP_CTX_WORLD_CONTRIBUTION,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

use super::activity::{WorldPack, WorldPackRegistry};
use super::civics_sim::{evaluate_decision, DecisionReceipt, LifeChapterRoleState};
use super::journal::LocalFieldJournal;

pub const DYNAMIC_WORLD_RECEIPT_SCHEMA: &str = "webizen.dynamic-world-runtime/v1";
pub const WORLD_CONTRIBUTION_SCHEMA: &str = "webizen.world-contribution/v1";

/// Post-quantum selective-disclosure and SHACL credential gate mechanisms supported by the
/// Spatial Graph (`M3` social/credential-gated manifolds & paraconsistent overlays).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ManifoldCredentialProofKind {
    ShaclCredentialGate,
    SdCborLdMerklePq,
    SdNQuin48Pq,
    QecpHybridEd25519MlDsa87,
}

/// Paraconsistent multi-steward overlay filter preserving immutable `Empirical` reality while
/// allowing natural persons, civic bodies, and people-led civics groups to compare co-located
/// `Hypothesis` and `Counterfactual` proposals through explicit relational trust lenses.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParaconsistentStewardLens {
    pub trusted_steward_dids: BTreeSet<String>,
    pub include_civic_proposals: bool,
    pub include_people_led_civics: bool,
    pub retain_competing_branches: bool,
}

impl ParaconsistentStewardLens {
    pub fn public_default() -> Self {
        Self {
            trusted_steward_dids: BTreeSet::new(),
            include_civic_proposals: true,
            include_people_led_civics: true,
            retain_competing_branches: true,
        }
    }

    pub fn admits_overlay(
        &self,
        steward_did: &str,
        stewardship_kind: &str,
        is_empirical_base: bool,
    ) -> bool {
        if is_empirical_base {
            return true;
        }
        if !self.trusted_steward_dids.is_empty() && self.trusted_steward_dids.contains(steward_did) {
            return true;
        }
        match stewardship_kind {
            "civic-authority" | "civic" => self.include_civic_proposals,
            "people-led-civics" | "civics" | "community-steward" => self.include_people_led_civics,
            _ => !self.trusted_steward_dids.is_empty() && self.trusted_steward_dids.contains(steward_did),
        }
    }
}

/// Usage context distinguishing no-charge human-rights, personal sanctuary, and people-led civics
/// uses from qualifying commercial uses that compensate bounded Permissive Commons obligation pools
/// (`REQ-CIVICS-001`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CommonsUsageContext {
    HumanRightsNoCharge,
    PersonalSanctuaryNoCharge,
    PeopleLedCivicsNoCharge,
    QualifyingCommercialObligationPaydown,
}

/// Permissive Commons & Moral-Rights Provenance Descriptor surfaced by the spatial field runtime
/// and HUD (`UDHR Article 27(2)` / `ICESCR Article 15(1)(c)`, `REQ-CIVICS-001`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissiveCommonsContractSummary {
    pub requirement_id: String,
    pub source_license: String,
    pub commons_regime: String,
    pub moral_rights_basis: String,
    pub usage_context: CommonsUsageContext,
    pub draws_down_commercial_obligation_pool: bool,
    pub no_charge_is_payment_or_discharge: bool,
}

impl PermissiveCommonsContractSummary {
    pub fn for_context(usage_context: CommonsUsageContext) -> Self {
        let draws_down = matches!(
            usage_context,
            CommonsUsageContext::QualifyingCommercialObligationPaydown
        );
        Self {
            requirement_id: "REQ-CIVICS-001".into(),
            source_license: "CC-BY-NC-ND-4.0".into(),
            commons_regime: "PermissiveCommonsPaydown".into(),
            moral_rights_basis: "UDHR Article 27(2) / ICESCR Article 15(1)(c)".into(),
            usage_context,
            draws_down_commercial_obligation_pool: draws_down,
            // Invariant: a no-charge human-rights/personal/civics use is NEVER a payment,
            // contribution waiver, or discharge of the bounded commercial obligation pool.
            no_charge_is_payment_or_discharge: false,
        }
    }
}

/// Strict per-contributor and aggregate viewport caps preventing griefing or GPU exhaustion.
pub const MAX_CONTRIBUTION_TRIS: u64 = 50_000;
pub const MAX_CONTRIBUTION_BYTES: u64 = 8 * 1024 * 1024;
pub const MAX_TOTAL_SOCIAL_TRIS: u64 = 150_000;
pub const MAX_TOTAL_SOCIAL_BYTES: u64 = 24 * 1024 * 1024;

pub const MAGIC_10D: &[u8; 4] = b"10d\0";
pub const MAGIC_QBDL_HMC: &[u8; 4] = b"QBDL";
pub const MAGIC_Q42: &[u8; 4] = b"Q42\0";

/// Container kind verified at runtime before mounting into `QualiaPortal` or `PoetSnapshot`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DynamicContainerKind {
    TenD,
    HmcQbdl,
    Q42Volume,
    VibeScript,
}

impl DynamicContainerKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::TenD => "10d",
            Self::HmcQbdl => "hmc-qbdl",
            Self::Q42Volume => "q42",
            Self::VibeScript => "vibe",
        }
    }
}

/// Receipt recorded when a `.q42` volume is verified & decoded natively inside WASM.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LoadedQ42Receipt {
    pub owner_id: String,
    pub url: String,
    pub sha256: String,
    pub bytes: usize,
    pub quins: usize,
    pub admitted_to_host: bool,
}

/// Receipt recorded when a `.vibe` module is verified & loaded for `PoetSnapshot::eval_fn`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LoadedVibeReceipt {
    pub owner_id: String,
    pub url: String,
    pub sha256: String,
    pub bytes: usize,
    pub probe_fn: Option<String>,
    pub probe_ok: bool,
    pub probe_result: Option<Value>,
}

/// Receipt for a dynamically admitted `.10d` or `.hmc` container.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DynamicAssetRecord {
    pub id: String,
    pub owner_id: String,
    pub kind: DynamicContainerKind,
    pub url: String,
    pub sha256: String,
    pub bytes: usize,
    pub triangles: u64,
    pub uploaded_to_portal: bool,
}

// ---------------------------------------------------------------------------
// Social-Graph World Contribution Types (`world-contribution.schema.json`)
// ---------------------------------------------------------------------------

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

        let alg_str = self
            .contributor
            .signature_alg
            .as_deref()
            .ok_or_else(|| {
                format!(
                    "Refused contribution '{}': missing QECP signature_alg ('ed25519+ml-dsa-87' or 'ed25519+ml-dsa-65')",
                    self.id
                )
            })?;
        let pk_hex = self
            .contributor
            .public_key_hex
            .as_deref()
            .ok_or_else(|| {
                format!(
                    "Refused contribution '{}': missing contributor.public_key_hex for QECP verification",
                    self.id
                )
            })?;
        let sig_hex = self
            .contributor
            .signature_hex
            .as_deref()
            .ok_or_else(|| {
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
    let digest = sha256_hex(bytes);
    if !expected_sha256.is_empty() && digest != expected_sha256.to_ascii_lowercase() {
        return Err(format!(
            "SHA-256 mismatch for {} payload: got {}, expected {}",
            kind.as_str(),
            digest,
            expected_sha256
        ));
    }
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

/// Consented, budget-enforced multi-participant world contribution registry with paraconsistent proposal retention.
#[derive(Clone, Debug, Default)]
pub struct SocialContributionRegistry {
    consented_identifiers: BTreeSet<String>,
    pinned_public_keys: BTreeMap<String, String>,
    contributions: BTreeMap<String, WorldContribution>,
    visible: BTreeMap<String, bool>,
    paraconsistent_pairs: BTreeSet<(String, String)>,
}

impl SocialContributionRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn grant_consent(&mut self, contributor_id: &str) {
        if !contributor_id.trim().is_empty() {
            self.consented_identifiers.insert(contributor_id.trim().to_string());
        }
    }

    pub fn grant_consent_with_public_key(&mut self, contributor_id: &str, public_key_hex: &str) {
        let cid = contributor_id.trim();
        let pk = public_key_hex.trim().to_ascii_lowercase();
        if !cid.is_empty() && !pk.is_empty() {
            self.consented_identifiers.insert(cid.to_string());
            self.pinned_public_keys.insert(cid.to_string(), pk);
        }
    }

    pub fn revoke_consent(&mut self, contributor_id: &str) -> Vec<String> {
        self.consented_identifiers.remove(contributor_id.trim());
        self.pinned_public_keys.remove(contributor_id.trim());
        let to_remove: Vec<String> = self
            .contributions
            .iter()
            .filter(|(_, c)| c.contributor.identifier == contributor_id.trim())
            .map(|(id, _)| id.clone())
            .collect();
        for id in &to_remove {
            self.unmount(id);
        }
        to_remove
    }

    pub fn total_triangles(&self) -> u64 {
        self.contributions
            .values()
            .map(|c| c.budget_claim.total_triangles)
            .sum()
    }

    pub fn total_bytes(&self) -> u64 {
        self.contributions
            .values()
            .map(|c| c.budget_claim.total_bytes)
            .sum()
    }

    /// Mount a validated `world-contribution/v1` fragment.
    /// External/peer scopes require prior explicit contributor consent; competing proposals are
    /// preserved side-by-side in `paraconsistent_pairs` rather than overwriting each other.
    pub fn mount(&mut self, contribution: WorldContribution) -> Result<Value, String> {
        contribution.validate()?;
        let requires_consent = contribution.scope != "local-private";
        if requires_consent
            && !self
                .consented_identifiers
                .contains(contribution.contributor.identifier.as_str())
        {
            return Err(format!(
                "Consent gate refused '{}': contributor '{}' has not been explicitly subscribed",
                contribution.id, contribution.contributor.identifier
            ));
        }
        if let Some(pk_hex) = contribution.contributor.public_key_hex.as_deref() {
            let normalized_pk = pk_hex.trim().to_ascii_lowercase();
            if let Some(pinned) = self
                .pinned_public_keys
                .get(contribution.contributor.identifier.as_str())
            {
                if pinned != &normalized_pk {
                    return Err(format!(
                        "QECP key-pinning gate refused '{}': public key mismatch for contributor '{}'",
                        contribution.id, contribution.contributor.identifier
                    ));
                }
            } else {
                self.pinned_public_keys
                    .insert(contribution.contributor.identifier.clone(), normalized_pk);
            }
        }

        let existing_tris = self
            .contributions
            .get(&contribution.id)
            .map(|c| c.budget_claim.total_triangles)
            .unwrap_or(0);
        let existing_bytes = self
            .contributions
            .get(&contribution.id)
            .map(|c| c.budget_claim.total_bytes)
            .unwrap_or(0);

        let next_tris = self.total_triangles() - existing_tris + contribution.budget_claim.total_triangles;
        let next_bytes = self.total_bytes() - existing_bytes + contribution.budget_claim.total_bytes;
        if next_tris > MAX_TOTAL_SOCIAL_TRIS {
            return Err(format!(
                "Aggregate social triangle budget exceeded ({} > {})",
                next_tris, MAX_TOTAL_SOCIAL_TRIS
            ));
        }
        if next_bytes > MAX_TOTAL_SOCIAL_BYTES {
            return Err(format!(
                "Aggregate social byte budget exceeded ({} > {})",
                next_bytes, MAX_TOTAL_SOCIAL_BYTES
            ));
        }

        // Paraconsistent preservation: record any declared competing proposals without overwriting either.
        for peer_id in &contribution.stewardship.competes_with_ids {
            let pair = if contribution.id <= *peer_id {
                (contribution.id.clone(), peer_id.clone())
            } else {
                (peer_id.clone(), contribution.id.clone())
            };
            self.paraconsistent_pairs.insert(pair);
        }

        let id = contribution.id.clone();
        let receipt = json!({
            "id": id,
            "title": contribution.title,
            "contributor": contribution.contributor.display_name,
            "identifier": contribution.contributor.identifier,
            "scope": contribution.scope,
            "proposal_status": contribution.stewardship.proposal_status,
            "licence": contribution.provenance.licence,
            "triangles": contribution.budget_claim.total_triangles,
            "bytes": contribution.budget_claim.total_bytes,
            "paraconsistent_competitors": contribution.stewardship.competes_with_ids,
        });
        self.visible.insert(id.clone(), true);
        self.contributions.insert(id, contribution);
        Ok(receipt)
    }

    pub fn unmount(&mut self, contribution_id: &str) -> bool {
        self.visible.remove(contribution_id);
        self.paraconsistent_pairs
            .retain(|(a, b)| a != contribution_id && b != contribution_id);
        self.contributions.remove(contribution_id).is_some()
    }

    pub fn set_visible(&mut self, contribution_id: &str, visible: bool) -> bool {
        if self.contributions.contains_key(contribution_id) {
            self.visible.insert(contribution_id.to_string(), visible);
            true
        } else {
            false
        }
    }

    pub fn list_summary(&self) -> Vec<Value> {
        self.contributions
            .values()
            .map(|c| {
                json!({
                    "id": c.id,
                    "title": c.title,
                    "contributor": c.contributor.display_name,
                    "identifier": c.contributor.identifier,
                    "scope": c.scope,
                    "proposal_status": c.stewardship.proposal_status,
                    "visible": self.visible.get(&c.id).copied().unwrap_or(true),
                    "triangles": c.budget_claim.total_triangles,
                    "bytes": c.budget_claim.total_bytes,
                    "licence": c.provenance.licence,
                })
            })
            .collect()
    }

    pub fn paraconsistent_pairs(&self) -> Vec<[String; 2]> {
        self.paraconsistent_pairs
            .iter()
            .map(|(a, b)| [a.clone(), b.clone()])
            .collect()
    }
}

/// Unified WASM-authoritative dynamic world host holding live World Packs, `.q42` volumes,
/// `.vibe` VibeScript sources, active `LifeChapterRoleState`, OPFS `LocalFieldJournal`,
/// dynamic `.hmc`/`.10d` asset receipts, and consented social-graph contributions.
#[derive(Clone, Debug, Default)]
pub struct DynamicWorldHost {
    pub packs: WorldPackRegistry,
    pub journal: LocalFieldJournal,
    pub social: SocialContributionRegistry,
    pub q42_volumes: BTreeMap<String, LoadedQ42Receipt>,
    pub vibe_sources: BTreeMap<String, String>,
    pub vibe_receipts: BTreeMap<String, LoadedVibeReceipt>,
    pub dynamic_assets: BTreeMap<String, DynamicAssetRecord>,
    pub active_role_id: Option<String>,
    pub last_receipt: Option<DecisionReceipt>,
}

impl DynamicWorldHost {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a verified World Pack with its decoded `.q42` receipt and `.vibe` module text.
    pub fn register_loaded_pack(
        &mut self,
        pack: WorldPack,
        q42_receipt: Option<LoadedQ42Receipt>,
        vibe_source: Option<(String, LoadedVibeReceipt)>,
    ) -> Result<String, String> {
        let pack_id = pack.id.clone();
        self.packs.register_pack(pack)?;
        if let Some(q) = q42_receipt {
            self.q42_volumes.insert(pack_id.clone(), q);
        }
        if let Some((src, vr)) = vibe_source {
            self.vibe_sources.insert(pack_id.clone(), src);
            self.vibe_receipts.insert(pack_id.clone(), vr);
        }
        if self.packs.active_pack_id().is_none() {
            let _ = self.packs.select_pack(&pack_id);
        }
        Ok(pack_id)
    }

    /// Select an active role for the active (or specified) pack and ensure its private-local
    /// `LifeChapterRoleState` exists in `LocalFieldJournal`.
    pub fn select_role(
        &mut self,
        pack_id: &str,
        role_id: &str,
        created_at: &str,
    ) -> Result<LifeChapterRoleState, String> {
        let pack = self
            .packs
            .pack(pack_id)
            .ok_or_else(|| format!("Pack '{pack_id}' is not loaded in DynamicWorldHost"))?;
        let role = pack
            .roles
            .iter()
            .find(|r| r.id == role_id)
            .ok_or_else(|| format!("Role '{role_id}' not found in pack '{pack_id}'"))?
            .clone();
        let _ = self.packs.select_pack(pack_id);
        self.packs.set_active_role(Some(role_id.to_string()));
        self.active_role_id = Some(role_id.to_string());

        let profile_id = format!("{pack_id}-{role_id}");
        if let Some(existing) = self.journal.role_state(&profile_id) {
            return Ok(existing.clone());
        }
        let state = LifeChapterRoleState::from_pack_role(&profile_id, &role, created_at);
        self.journal.upsert_role_state(&profile_id, state.clone())?;
        Ok(state)
    }

    /// Authoritatively evaluate a player decision inside WASM (`SHACL`, `Deontic`, `Linear-Budget`, `N3`),
    /// update the local OPFS `LocalFieldJournal`, and return the structured `DecisionReceipt`.
    pub fn propose_decision(
        &mut self,
        pack_id: &str,
        scenario_id: &str,
        node_id: &str,
        choice_id: &str,
        timestamp_iso: &str,
    ) -> Result<DecisionReceipt, String> {
        let pack = self
            .packs
            .pack(pack_id)
            .ok_or_else(|| format!("Pack '{pack_id}' is not loaded"))?
            .clone();

        let role_id = self
            .active_role_id
            .clone()
            .or_else(|| pack.roles.first().map(|r| r.id.clone()))
            .unwrap_or_else(|| "visitor".to_string());

        let profile_id = format!("{pack_id}-{role_id}");
        if self.journal.role_state(&profile_id).is_none() {
            if let Some(role_ref) = pack.roles.iter().find(|r| r.id == role_id) {
                let fresh = LifeChapterRoleState::from_pack_role(&profile_id, role_ref, timestamp_iso);
                self.journal.upsert_role_state(&profile_id, fresh)?;
            } else {
                return Err(format!("No role state available for '{profile_id}'"));
            }
        }

        let state = self
            .journal
            .role_state_mut(&profile_id)
            .ok_or_else(|| format!("Missing mutable role state '{profile_id}'"))?;
        let receipt = evaluate_decision(state, &pack, scenario_id, node_id, choice_id, timestamp_iso);
        self.last_receipt = Some(receipt.clone());
        Ok(receipt)
    }

    /// Record a dynamically admitted `.10d` or `.hmc` asset.
    pub fn record_dynamic_asset(&mut self, record: DynamicAssetRecord) {
        self.dynamic_assets.insert(record.id.clone(), record);
    }

    /// Build the `window.__webizenDynamicWorld` diagnostic JSON receipt.
    pub fn receipt_json(&self) -> Value {
        json!({
            "schema": DYNAMIC_WORLD_RECEIPT_SCHEMA,
            "active_pack_id": self.packs.active_pack_id(),
            "active_role_id": self.active_role_id,
            "loaded_packs": self.packs.pack_ids(),
            "q42_volumes": self.q42_volumes.values().collect::<Vec<_>>(),
            "vibe_modules": self.vibe_receipts.values().collect::<Vec<_>>(),
            "dynamic_assets": self.dynamic_assets.values().collect::<Vec<_>>(),
            "mounted_contributions": self.social.list_summary(),
            "paraconsistent_pairs": self.social.paraconsistent_pairs(),
            "total_social_triangles": self.social.total_triangles(),
            "total_social_bytes": self.social.total_bytes(),
            "journal_summary": self.journal.export_summary_event_json(),
            "last_decision_receipt": self.last_receipt.as_ref().map(|r| r.to_event_json()),
        })
    }
}

/// Normalize an optional `<canvas data-asset-cdn="https://assets.webizen.au">` origin override (`WP-10`).
pub fn normalize_dynamic_cdn_origin(raw_attr: Option<&str>) -> Option<String> {
    let trimmed = raw_attr?.trim().trim_end_matches('/');
    if trimmed.is_empty()
        || !trimmed.starts_with("https://")
        || trimmed.contains("..")
        || trimmed.contains('\\')
        || trimmed.contains('@')
        || trimmed.bytes().any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
    {
        return None;
    }
    let after_scheme = trimmed.strip_prefix("https://")?;
    if after_scheme.is_empty() || after_scheme.contains("//") {
        return None;
    }
    let host = after_scheme.split('/').next().unwrap_or("");
    if host.is_empty() {
        return None;
    }
    Some(trimmed.to_string())
}

/// Resolve ordered candidate fetch URLs for `/intenteco/`, `/poiesis/`, `/humancentrichealth/`,
/// and same-origin paths. When `asset_cdn_override` (`<canvas data-asset-cdn="https://assets.webizen.au">`)
/// is configured, R2 HTTP/3 is tried first (`priority 0`) with automatic fallback to
/// `raw.githubusercontent.com` (`priority 1`) and same-origin (`WP-10`).
pub fn expand_dynamic_asset_candidates(
    logical_url: &str,
    asset_cdn_override: Option<&str>,
    is_local_dev: bool,
) -> Vec<String> {
    let mut norm = super::admission::normalize_qualia_or_http_logical_url(logical_url);
    if let Some(rest) = norm.strip_prefix("https://raw.githubusercontent.com/intenteco/") {
        let mut parts = rest.splitn(3, '/');
        let slug = parts.next().unwrap_or("");
        let _branch = parts.next().unwrap_or("");
        let sub = parts.next().unwrap_or("");
        if !slug.is_empty() && !sub.is_empty() {
            norm = format!("/intenteco/{slug}/{sub}");
        }
    } else if let Some(rest) =
        norm.strip_prefix("https://raw.githubusercontent.com/qualia-poiesis/")
    {
        let mut parts = rest.splitn(3, '/');
        let slug = parts.next().unwrap_or("");
        let _branch = parts.next().unwrap_or("");
        let sub = parts.next().unwrap_or("");
        if !slug.is_empty() && !sub.is_empty() {
            norm = format!("/poiesis/{slug}/{sub}");
        }
    } else if let Some(rest) =
        norm.strip_prefix("https://raw.githubusercontent.com/humancentrichealth/")
    {
        let mut parts = rest.splitn(3, '/');
        let slug = parts.next().unwrap_or("");
        let _branch = parts.next().unwrap_or("");
        let sub = parts.next().unwrap_or("");
        if !slug.is_empty() && !sub.is_empty() {
            norm = format!("/humancentrichealth/{slug}/{sub}");
        }
    }
    let logical_url = norm.as_str();
    if !logical_url.starts_with('/') || logical_url.starts_with("//") {
        return vec![logical_url.to_string()];
    }
    let mut urls = Vec::new();
    let cdn = normalize_dynamic_cdn_origin(asset_cdn_override);
    if let Some(ref cdn_base) = cdn {
        urls.push(format!("{cdn_base}{logical_url}"));
    }
    if is_local_dev {
        urls.push(logical_url.to_string());
    }
    if let Some(rest) = logical_url.strip_prefix("/intenteco/") {
        if let Some((slug, sub)) = rest.split_once('/') {
            if !slug.is_empty() && !sub.is_empty() {
                urls.push(format!(
                    "https://raw.githubusercontent.com/intenteco/{slug}/main/{sub}"
                ));
            }
        }
    } else if let Some(rest) = logical_url.strip_prefix("/poiesis/") {
        if let Some((slug, sub)) = rest.split_once('/') {
            if !slug.is_empty() && !sub.is_empty() {
                urls.push(format!(
                    "https://raw.githubusercontent.com/qualia-poiesis/{slug}/main/{sub}"
                ));
            }
        }
    } else if let Some(rest) = logical_url.strip_prefix("/humancentrichealth/") {
        if let Some((slug, sub)) = rest.split_once('/') {
            if !slug.is_empty() && !sub.is_empty() {
                urls.push(format!(
                    "https://raw.githubusercontent.com/humancentrichealth/{slug}/main/{sub}"
                ));
            }
        }
    } else if let Some(sub) = logical_url.strip_prefix("/data/ewm/history-exhibit-01/assets/") {
        if !sub.is_empty() {
            urls.push(format!(
                "https://raw.githubusercontent.com/WebCivics/australian-history/main/exhibits/beyond_the_limits_lhotsky_mcfarlane/assets/{sub}"
            ));
        }
    }
    if !is_local_dev && !urls.iter().any(|u| u == logical_url) {
        urls.push(logical_url.to_string());
    }
    urls
}

// ---------------------------------------------------------------------------
// WASM Async Loaders (`PoetSnapshot` VibeScript + `WasmSliceQ42Reader` + `.10d`/`.hmc`)
// ---------------------------------------------------------------------------

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub(super) async fn next_animation_frame() {
    super::stream::sleep_ms(2).await;
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
async fn fetch_dynamic_bytes_with_cdn(
    path_or_url: &str,
    limit: usize,
) -> Result<Vec<u8>, wasm_bindgen::JsValue> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;

    let normalized = super::admission::normalize_qualia_or_http_logical_url(path_or_url);
    let path_or_url = normalized.as_str();
    if path_or_url.starts_with('/') {
        super::same_origin(path_or_url)?;
    } else if !super::admission::is_allowed_asset_url(
        path_or_url,
        &super::admission::default_allowlist(),
    ) {
        return Err(super::err(format!(
            "Refused dynamic asset URL outside allowlist: {path_or_url}"
        )));
    }
    let cdn_override = super::stream::configured_asset_cdn_origin();
    let candidates = expand_dynamic_asset_candidates(
        path_or_url,
        cdn_override.as_deref(),
        super::is_local_dev_host(),
    );
    let win = web_sys::window().ok_or_else(|| super::err("No browser window"))?;
    let mut last_status: u16 = 0;
    for candidate in &candidates {
        let fetch_url = if candidate.starts_with('/') {
            super::resolve_fetch_url(candidate)
        } else {
            candidate.clone()
        };
        let opts = web_sys::RequestInit::new();
        opts.set_method("GET");
        if fetch_url.starts_with("https://") {
            opts.set_mode(web_sys::RequestMode::Cors);
        } else {
            opts.set_mode(web_sys::RequestMode::SameOrigin);
        }
        let Ok(req) = web_sys::Request::new_with_str_and_init(&fetch_url, &opts) else {
            continue;
        };
        let Ok(resp_val) = JsFuture::from(win.fetch_with_request(&req)).await else {
            continue;
        };
        let Ok(response) = resp_val.dyn_into::<web_sys::Response>() else {
            continue;
        };
        if !response.ok() {
            last_status = response.status();
            continue;
        }
        let ab = JsFuture::from(response.array_buffer()?).await?;
        let raw = js_sys::Uint8Array::new(&ab);
        if raw.length() as usize > limit {
            return Err(super::err("Artifact exceeds native host load budget"));
        }
        return Ok(raw.to_vec());
    }
    Err(super::err(format!(
        "Could not load {path_or_url}: {last_status}"
    )))
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub(super) async fn fetch_and_mount_pack(
    pack_url: &str,
    state: &super::Shared,
    host_slot: &std::rc::Rc<std::cell::RefCell<DynamicWorldHost>>,
) -> Result<Value, wasm_bindgen::JsValue> {
    use qualia_core_db::q42::q42_volume::WasmSliceQ42Reader;

    let raw_pack_val = super::json_file(pack_url, 512 * 1024).await?;
    let pack = WorldPack::from_json(&raw_pack_val.to_string()).map_err(super::err)?;

    // 1. Fetch, SHA-256 verify, decode (.q42), and admit RDF/logic volume into PoetSnapshot.
    let q42_ref = &pack.artifacts.ontology_q42;
    let q42_bytes = fetch_dynamic_bytes_with_cdn(&q42_ref.url, 8 * 1024 * 1024).await?;
    let q42_digest = verify_container_bytes(
        DynamicContainerKind::Q42Volume,
        &q42_bytes,
        &q42_ref.sha256,
        8 * 1024 * 1024,
    )
    .map_err(super::err)?;
    let reader = WasmSliceQ42Reader::open(&q42_bytes).map_err(|e| super::err(e.to_string()))?;
    let quins = reader
        .collect_all_quins()
        .map_err(|e| super::err(e.to_string()))?
        .len();
    let q42_len = q42_bytes.len();
    let admitted_to_host = if let Ok(mut w) = state.try_borrow_mut() {
        w.host
            .admit_q42_slice(&q42_bytes, &pack.id, &q42_ref.url, None, true)
            .is_ok()
    } else {
        false
    };
    drop(q42_bytes);
    next_animation_frame().await;
    let q42_receipt = LoadedQ42Receipt {
        owner_id: pack.id.clone(),
        url: q42_ref.url.clone(),
        sha256: q42_digest,
        bytes: q42_len,
        quins,
        admitted_to_host,
    };

    // 2. Fetch, SHA-256 verify, and probe-evaluate pack `.vibe` module via PoetSnapshot::eval_fn.
    let vibe_loaded = if let Some(vibe_ref) = &pack.artifacts.logic_vibe {
        let vibe_bytes = fetch_dynamic_bytes_with_cdn(&vibe_ref.url, 256 * 1024).await?;
        let vibe_digest = verify_container_bytes(
            DynamicContainerKind::VibeScript,
            &vibe_bytes,
            &vibe_ref.sha256,
            256 * 1024,
        )
        .map_err(super::err)?;
        let vibe_src = String::from_utf8(vibe_bytes).map_err(super::err)?;

        // Probe-evaluate a pure function from the loaded VibeScript module inside PoetSnapshot!
        let (probe_fn, probe_ok, probe_result) = if let Ok(mut w) = state.try_borrow_mut() {
            if vibe_src.contains("fn rig_spec(") {
                match crate::policy::evaluate(
                    &mut w.host,
                    &vibe_src,
                    "rig_spec",
                    &[json!("passat-b7-jayco")],
                ) {
                    Ok(val) => (Some("rig_spec".into()), true, Some(val)),
                    Err(e) => (Some("rig_spec".into()), false, Some(json!({ "error": e }))),
                }
            } else {
                (None, true, None)
            }
        } else {
            (None, false, None)
        };

        let receipt = LoadedVibeReceipt {
            owner_id: pack.id.clone(),
            url: vibe_ref.url.clone(),
            sha256: vibe_digest,
            bytes: vibe_src.len(),
            probe_fn,
            probe_ok,
            probe_result,
        };
        Some((vibe_src, receipt))
    } else {
        None
    };

    let mut dw = host_slot.borrow_mut();
    let pack_id = dw
        .register_loaded_pack(pack, Some(q42_receipt), vibe_loaded)
        .map_err(super::err)?;
    let _ = dw.packs.select_pack(&pack_id);
    Ok(dw.receipt_json())
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub(super) fn extract_10d_payload_from_bytes(raw: &[u8]) -> Result<Vec<u8>, String> {
    if raw.len() < 4 {
        return Err("dynamic container is too short".into());
    }
    if &raw[..4] == MAGIC_10D {
        return Ok(raw.to_vec());
    }
    if &raw[..4] == MAGIC_QBDL_HMC {
        use qualia_core_db::bundle::BundleReader;
        let reader = BundleReader::parse(raw)
            .map_err(|e| format!("invalid .hmc (QBDL) bundle: {e:?}"))?;
        for entry in reader.entries() {
            if let Some(slice) = reader.get(&entry.key) {
                if slice.len() >= 4 && &slice[..4] == MAGIC_10D {
                    return Ok(slice.to_vec());
                }
            }
        }
        return Err(".hmc (QBDL) bundle does not contain an embedded .10d geometry entry".into());
    }
    Err("expected .10d or .hmc (QBDL) container bytes".into())
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub(super) fn js_assets_contains_id(assets: &js_sys::Array, id: &str) -> bool {
    for idx in 0..assets.length() {
        let item = assets.get(idx);
        if let Ok(val) = js_sys::Reflect::get(&item, &wasm_bindgen::JsValue::from_str("id")) {
            if val.as_string().as_deref() == Some(id) {
                return true;
            }
        }
    }
    false
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub(super) fn resident_has_id(w: &super::World, id: &str) -> bool {
    w.resident_js_assets
        .as_ref()
        .is_some_and(|arr| js_assets_contains_id(arr, id))
}

#[cfg(all(not(target_arch = "wasm32"), feature = "qualia-runtime", not(test)))]
pub(super) fn resident_has_id(_w: &super::World, _id: &str) -> bool {
    false
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub(super) fn mount_10d_into_world(
    owner_id: &str,
    asset: super::Asset,
    payload_10d: &[u8],
    state: &super::Shared,
) -> Result<bool, wasm_bindgen::JsValue> {
    mount_10d_into_world_batched(owner_id, asset, payload_10d, state, true)
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub(super) fn mount_10d_into_world_batched(
    owner_id: &str,
    asset: super::Asset,
    payload_10d: &[u8],
    state: &super::Shared,
    emit_force_tick: bool,
) -> Result<bool, wasm_bindgen::JsValue> {
    let celestial = owner_id == "space-camp-celestial";
    let base_url = asset.url.split('#').next().unwrap_or(&asset.url);
    let (attested_sha, attested_bytes) =
        super::stream::admit_and_cache_hmc_10d(&asset.id, base_url, payload_10d)?;
    super::admission::check(&asset.id, &attested_bytes)?;

    let mut scene_asset = asset.clone();
    scene_asset.sha256 = attested_sha;

    // In EWM streaming mode (non-celestial), register in `scene.assets` + single-copy staging
    // queue and coalesce GPU upload into EWM's debounced `>= 450 ms` wave tick (`WP-02`, `WP-09`)!
    let is_ewm_local = !celestial && state.borrow().ewm.is_some();
    if is_ewm_local {
        drop(attested_bytes);
        {
            let mut world = state.borrow_mut();
            if let Some(existing) = world
                .scene
                .assets
                .iter_mut()
                .find(|a| a.id == scene_asset.id)
            {
                existing.url = scene_asset.url.clone();
                existing.sha256 = scene_asset.sha256.clone();
                if owner_id == "community-grounds-zone" {
                    existing.placements = scene_asset.placements;
                } else {
                    for p in &scene_asset.placements {
                        if !existing.placements.iter().any(|ep| ep.id == p.id) {
                            existing.placements.push(p.clone());
                        }
                    }
                }
            } else {
                world.scene.assets.push(scene_asset);
            }
        }
        if emit_force_tick {
            super::stream::request_coalesced_force_tick();
        }
        return Ok(true);
    }

    let packed = super::boot::scene_asset_object(&scene_asset, &attested_bytes)?;
    drop(attested_bytes);

    let mut uploaded_to_portal = false;
    let mut world = state.borrow_mut();
    let assets = if celestial {
        world
            .celestial_js_assets
            .get_or_insert_with(js_sys::Array::new)
            .clone()
    } else {
        match world.resident_js_assets.clone() {
            Some(assets) => assets,
            None => {
                web_sys::console::warn_1(&super::err(format!(
                    "Dynamic asset {} skipped: EWM resident GPU array is empty",
                    asset.id
                )));
                return Ok(false);
            }
        }
    };

    let already_mounted = js_assets_contains_id(&assets, &asset.id);
    if !already_mounted {
        let old_js_len = assets.length();
        let old_len = world.scene.assets.len();
        assets.push(&packed);
        let pushed_scene_asset = !world.scene.assets.iter().any(|a| a.id == scene_asset.id);
        if pushed_scene_asset {
            world.scene.assets.push(scene_asset);
        } else if let Some(existing) = world
            .scene
            .assets
            .iter_mut()
            .find(|a| a.id == scene_asset.id)
        {
            if existing.sha256.is_empty() {
                existing.sha256 = scene_asset.sha256.clone();
            }
            for p in &scene_asset.placements {
                if !existing.placements.iter().any(|ep| ep.id == p.id) {
                    existing.placements.push(p.clone());
                }
            }
        }
        let uploaded = match world.portal.load_scene_assets(&assets) {
            Ok(uploaded) => uploaded,
            Err(error) => {
                assets.set_length(old_js_len);
                if pushed_scene_asset {
                    world.scene.assets.truncate(old_len);
                }
                return Err(error);
            }
        };
        let receipt: Value = serde_json::from_str(
            &js_sys::JSON::stringify(&uploaded)?
                .as_string()
                .ok_or_else(|| super::err("Could not read dynamic upload receipt"))?,
        )
        .map_err(super::err)?;
        let organs_loaded = receipt["organs_loaded"]
            .as_u64()
            .or_else(|| receipt["organs_loaded"].as_f64().map(|n| n as u64));
        let organs_refused = receipt["organs_refused"]
            .as_u64()
            .or_else(|| receipt["organs_refused"].as_f64().map(|n| n as u64))
            .unwrap_or(0);
        let loaded_ok = organs_loaded == Some(u64::from(assets.length())) && organs_refused == 0;
        if loaded_ok {
            let scene = world.scene.clone();
            match super::instances::bind_resident(&mut world.portal, &scene, &receipt, None) {
                Ok(instances) => {
                    if celestial {
                        world.celestial_js_assets = Some(assets);
                    } else {
                        world.resident_js_assets = Some(assets);
                    }
                    world.receipt["instances"] = instances;
                    world.receipt["upload"] = receipt.clone();
                    world.upload = receipt;
                    uploaded_to_portal = true;
                }
                Err(error) => {
                    web_sys::console::warn_1(&error);
                    assets.set_length(old_js_len);
                    if pushed_scene_asset {
                        world.scene.assets.truncate(old_len);
                    }
                    if old_js_len > 0 {
                        if let Ok(restored) = world.portal.load_scene_assets(&assets) {
                            if let Ok(Some(restored_str)) =
                                js_sys::JSON::stringify(&restored).map(|s| s.as_string())
                            {
                                if let Ok(restored_receipt) =
                                    serde_json::from_str::<Value>(&restored_str)
                                {
                                    let restored_scene = world.scene.clone();
                                    if let Ok(instances) = super::instances::bind_resident(
                                        &mut world.portal,
                                        &restored_scene,
                                        &restored_receipt,
                                        None,
                                    ) {
                                        world.receipt["instances"] = instances;
                                    }
                                    world.receipt["upload"] = restored_receipt.clone();
                                    world.upload = restored_receipt;
                                }
                            }
                        }
                    }
                }
            }
        } else {
            web_sys::console::warn_1(&super::err(format!(
                "Dynamic asset {} GPU admit refused organs_loaded={} organs_refused={} js_len={}",
                asset.id,
                receipt["organs_loaded"],
                receipt["organs_refused"],
                assets.length()
            )));
            assets.set_length(old_js_len);
            if pushed_scene_asset {
                world.scene.assets.truncate(old_len);
            }
            if old_js_len > 0 {
                if let Ok(restored) = world.portal.load_scene_assets(&assets) {
                    if let Ok(Some(restored_str)) =
                        js_sys::JSON::stringify(&restored).map(|s| s.as_string())
                    {
                        if let Ok(restored_receipt) = serde_json::from_str::<Value>(&restored_str) {
                            let restored_scene = world.scene.clone();
                            if let Ok(instances) = super::instances::bind_resident(
                                &mut world.portal,
                                &restored_scene,
                                &restored_receipt,
                                None,
                            ) {
                                world.receipt["instances"] = instances;
                            }
                            world.receipt["upload"] = restored_receipt.clone();
                            world.upload = restored_receipt;
                        }
                    }
                }
            }
        }
    } else {
        if !scene_asset.placements.is_empty() {
            let mut placements_updated = false;
            if let Some(existing) = world
                .scene
                .assets
                .iter_mut()
                .find(|a| a.id == scene_asset.id)
            {
                for p in &scene_asset.placements {
                    if !existing.placements.iter().any(|ep| ep.id == p.id) {
                        existing.placements.push(p.clone());
                        placements_updated = true;
                    }
                }
            }
            if placements_updated && !world.upload.is_null() {
                let scene = world.scene.clone();
                let upload_receipt = world.upload.clone();
                if let Ok(instances) = super::instances::bind_resident(
                    &mut world.portal,
                    &scene,
                    &upload_receipt,
                    None,
                ) {
                    world.receipt["instances"] = instances;
                }
            }
        }
        uploaded_to_portal = true;
    }

    Ok(uploaded_to_portal)
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub(super) async fn hydrate_encoded_textures_time_sliced(
    textures: Vec<([u8; 32], &'static str, u8, f32, Vec<u8>)>,
    state: &super::Shared,
) -> usize {
    let mut count = 0usize;
    for (digest, mime, role, cutoff, encoded) in textures {
        if let Ok(mut w) = state.try_borrow_mut() {
            if let Ok(true) =
                w.portal
                    .load_texture_encoded(&digest, mime, role, cutoff, &encoded)
            {
                count += 1;
            }
        }
        drop(encoded);
        next_animation_frame().await;
    }
    count
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub(super) async fn fetch_and_mount_dynamic_mesh(
    owner_id: &str,
    asset: super::Asset,
    expected_tris: u64,
    state: &super::Shared,
    host_slot: &std::rc::Rc<std::cell::RefCell<DynamicWorldHost>>,
) -> Result<DynamicAssetRecord, wasm_bindgen::JsValue> {
    let raw = fetch_dynamic_bytes_with_cdn(&asset.url, 16 * 1024 * 1024).await?;
    let raw_len = raw.len();
    let digest = super::hash(&raw);
    if !asset.sha256.is_empty() && digest != asset.sha256 {
        return Err(super::err(format!(
            "Dynamic asset SHA-256 mismatch for {}",
            asset.id
        )));
    }
    let kind = if raw.starts_with(MAGIC_QBDL_HMC) {
        DynamicContainerKind::HmcQbdl
    } else {
        DynamicContainerKind::TenD
    };
    let mut embedded_textures: Vec<([u8; 32], &'static str, u8, f32, Vec<u8>)> = Vec::new();
    // If this is a full `.hmc` bundle, admit embedded `.q42` volumes into `PoetSnapshot`
    // and collect any embedded PNG/JPEG/KTX2 textures for time-sliced per-RAF GPU upload (`WP-02`).
    if kind == DynamicContainerKind::HmcQbdl {
        use qualia_core_db::bundle::BundleReader;
        if let Ok(reader) = BundleReader::parse(&raw) {
            for entry in reader.entries() {
                if let Some(slice) = reader.get(&entry.key) {
                    if slice.len() >= 4 && (&slice[..4] == MAGIC_Q42 || &slice[..4] == b"Q42V") {
                        if let Ok(mut w) = state.try_borrow_mut() {
                            let _ = w.host.admit_q42_slice(slice, owner_id, &entry.key, None, true);
                        }
                    } else if slice.len() >= 12 {
                        let lower = entry.key.to_ascii_lowercase();
                        let mime_opt = if slice.starts_with(b"\x89PNG\r\n\x1a\n") {
                            Some("image/png")
                        } else if slice.starts_with(&[0xff, 0xd8, 0xff]) {
                            Some("image/jpeg")
                        } else if slice.starts_with(b"\xabKTX 20\xbb\r\n\x1a\n") {
                            Some("image/ktx2")
                        } else {
                            None
                        };
                        if let Some(mime) = mime_opt {
                            let role = if lower.contains("normal") {
                                1_u8
                            } else if lower.contains("orm") || lower.contains("rough") {
                                2_u8
                            } else if lower.contains("foliage") || lower.contains("leaf") {
                                3_u8
                            } else {
                                0_u8
                            };
                            let tex_digest: [u8; 32] = Sha256::digest(slice).into();
                            embedded_textures.push((
                                tex_digest,
                                mime,
                                role,
                                0.45,
                                slice.to_vec(),
                            ));
                        }
                    }
                }
            }
        }
    }
    let payload_10d = extract_10d_payload_from_bytes(&raw).map_err(super::err)?;
    drop(raw);
    if !embedded_textures.is_empty() {
        let _ = hydrate_encoded_textures_time_sliced(embedded_textures, state).await;
    } else {
        next_animation_frame().await;
    }
    let mut mount_asset = asset.clone();
    if mount_asset.sha256.is_empty() {
        mount_asset.sha256 = digest.clone();
    }
    let uploaded_to_portal = mount_10d_into_world(owner_id, mount_asset, &payload_10d, state)?;
    drop(payload_10d);

    let rec = DynamicAssetRecord {
        id: asset.id,
        owner_id: owner_id.to_string(),
        kind,
        url: asset.url,
        sha256: digest,
        bytes: raw_len,
        triangles: expected_tris,
        uploaded_to_portal,
    };
    let dw_receipt = {
        let mut dw = host_slot.borrow_mut();
        dw.dynamic_assets.insert(rec.id.clone(), rec.clone());
        dw.receipt_json()
    };
    publish_dynamic_world_receipt(&dw_receipt);
    Ok(rec)
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub(super) fn publish_dynamic_world_receipt(receipt: &Value) {
    if let Some(win) = web_sys::window() {
        if let Ok(parsed) = js_sys::JSON::parse(&receipt.to_string()) {
            let _ = js_sys::Reflect::set(&win, &"__webizenDynamicWorld".into(), &parsed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contributor_keypair(contributor: &str, alg: QecpSignatureAlg) -> QecpSigningKeypair {
        QecpSigningKeypair::from_domain_label(alg, contributor)
            .expect("deterministic QECP keygen must succeed")
    }

    fn sample_contribution(
        id: &str,
        contributor: &str,
        scope: &str,
        tris: u64,
        competes: Vec<&str>,
    ) -> WorldContribution {
        sample_contribution_with_alg(
            id,
            contributor,
            scope,
            tris,
            competes,
            QecpSignatureAlg::Ed25519MlDsa87,
        )
    }

    fn sample_contribution_with_alg(
        id: &str,
        contributor: &str,
        scope: &str,
        tris: u64,
        competes: Vec<&str>,
        alg: QecpSignatureAlg,
    ) -> WorldContribution {
        let mut c = WorldContribution {
            schema: WORLD_CONTRIBUTION_SCHEMA.into(),
            id: id.into(),
            version: "1.0.0".into(),
            title: format!("Contribution {id}"),
            summary: Some("Community-authored solar bench".into()),
            non_violent: true,
            contributor: ContributorIdentity {
                identifier: contributor.into(),
                display_name: "Ada".into(),
                role: "participant".into(),
                pod_uri: None,
                public_key_hex: None,
                signature_alg: None,
                signature_hex: None,
            },
            scope: scope.into(),
            stewardship: StewardshipMeta {
                kind: "shared-ground-proposal".into(),
                proposal_status: "proposed".into(),
                host_agreement_iri: None,
                supersedes_id: None,
                competes_with_ids: competes.into_iter().map(String::from).collect(),
            },
            anchor_enu_m: vec![330.0, 55.1],
            anchor_wgs84: None,
            yaw_rad: 0.0,
            footprint_radius_m: 8.0,
            budget_claim: ContributionBudgetClaim {
                total_triangles: tris,
                total_bytes: 512_000,
            },
            artifacts: ContributionArtifacts {
                graph_n3: None,
                graph_q42: ContributionArtifactRef {
                    url: "/data/ewm/contributions/sample.q42".into(),
                    sha256: "a".repeat(64),
                    bytes: 4096,
                },
                logic_vibe: None,
                bundle_hmc: None,
                meshes_10d: vec![],
            },
            provenance: ContributionProvenance {
                licence: "CC BY-NC-ND 4.0".into(),
                created_at: "2026-12-02T00:00:00Z".into(),
                attribution: Some("Ada".into()),
                sources: vec!["local-opfs".into()],
            },
        };
        let kp = contributor_keypair(contributor, alg);
        c.sign_qecp(&kp)
            .expect("QECP dual signing of WorldContribution must succeed");
        c
    }

    #[test]
    fn verify_container_magic_and_sha256_gates() {
        let mut ten_d = b"10d\0payload".to_vec();
        let sha = sha256_hex(&ten_d);
        assert!(verify_container_bytes(DynamicContainerKind::TenD, &ten_d, &sha, 1024).is_ok());
        assert!(verify_container_bytes(DynamicContainerKind::HmcQbdl, &ten_d, &sha, 1024).is_err());

        let hmc = b"QBDL\x01\x00\x00\x00".to_vec();
        assert!(verify_container_bytes(DynamicContainerKind::HmcQbdl, &hmc, &sha256_hex(&hmc), 1024).is_ok());

        let q42 = b"Q42V\x04\x00\x00\x00".to_vec();
        assert!(verify_container_bytes(DynamicContainerKind::Q42Volume, &q42, &sha256_hex(&q42), 1024).is_ok());

        let vibe = b"module demo; pure fn hello() -> i64 { return 42; }";
        assert!(verify_container_bytes(DynamicContainerKind::VibeScript, vibe, &sha256_hex(vibe), 1024).is_ok());

        // Corrupted digest refused
        ten_d[4] ^= 0xff;
        assert!(verify_container_bytes(DynamicContainerKind::TenD, &ten_d, &sha, 1024).is_err());
    }

    #[test]
    fn social_registry_enforces_default_deny_quotas_and_paraconsistent_proposals() {
        let mut reg = SocialContributionRegistry::new();

        // Default-deny: peer-shared refused without explicit consent
        let peer_a = sample_contribution("contrib-bench-a", "did:webizen:ada", "peer-shared", 12_000, vec![]);
        assert!(reg.mount(peer_a.clone()).is_err());

        // Grant consent -> mounts cleanly
        reg.grant_consent("did:webizen:ada");
        assert!(reg.mount(peer_a).is_ok());
        assert_eq!(reg.total_triangles(), 12_000);

        // Competing proposal from second peer is preserved side-by-side (paraconsistent, no LWW overwrite)
        reg.grant_consent("did:webizen:mira");
        let peer_b = sample_contribution(
            "contrib-bench-b",
            "did:webizen:mira",
            "community-ground",
            18_000,
            vec!["contrib-bench-a"],
        );
        assert!(reg.mount(peer_b).is_ok());
        assert_eq!(reg.total_triangles(), 30_000);
        assert_eq!(
            reg.paraconsistent_pairs(),
            vec![["contrib-bench-a".to_string(), "contrib-bench-b".to_string()]]
        );

        // Over-quota contributor refused
        let huge = sample_contribution("contrib-huge", "did:webizen:mira", "peer-shared", 60_000, vec![]);
        assert!(reg.mount(huge).is_err());

        // Revoke consent unmounts that contributor's fragments cleanly
        let removed = reg.revoke_consent("did:webizen:ada");
        assert_eq!(removed, vec!["contrib-bench-a".to_string()]);
        assert_eq!(reg.total_triangles(), 18_000);
        assert!(reg.paraconsistent_pairs().is_empty());
    }

    #[test]
    fn host_agreed_installation_requires_deontic_agreement_iri() {
        let kp = contributor_keypair("did:webizen:steward", QecpSignatureAlg::Ed25519MlDsa87);
        let mut c =
            sample_contribution("contrib-bay-7", "did:webizen:steward", "community-ground", 5_000, vec![]);
        c.stewardship.kind = "host-agreed-installation".into();
        c.stewardship.host_agreement_iri = None;
        c.sign_qecp(&kp).unwrap();
        assert!(c.validate().is_err());

        c.stewardship.host_agreement_iri = Some("https://civics.au/agreements/cotter-bay-7".into());
        // Without re-signing after mutating stewardship, QECP verification MUST reject tampering!
        assert!(c.validate().is_err());

        c.sign_qecp(&kp).unwrap();
        assert!(c.validate().is_ok());
    }

    #[test]
    fn qecp_hybrid_world_contribution_verifies_mldsa87_and_mldsa65_and_rejects_ed25519_only() {
        let mut reg = SocialContributionRegistry::new();
        reg.grant_consent("did:webizen:ada87");
        reg.grant_consent("did:webizen:mira65");

        let c87 = sample_contribution_with_alg(
            "contrib-qecp-87",
            "did:webizen:ada87",
            "peer-shared",
            4_000,
            vec![],
            QecpSignatureAlg::Ed25519MlDsa87,
        );
        assert_eq!(
            c87.contributor.signature_alg.as_deref(),
            Some("ed25519+ml-dsa-87")
        );
        let json87 = serde_json::to_string(&c87).unwrap();
        let parsed87 = WorldContribution::from_json(&json87).unwrap();
        assert!(reg.mount(parsed87).is_ok());

        let c65 = sample_contribution_with_alg(
            "contrib-qecp-65",
            "did:webizen:mira65",
            "community-ground",
            6_000,
            vec![],
            QecpSignatureAlg::Ed25519MlDsa65,
        );
        assert_eq!(
            c65.contributor.signature_alg.as_deref(),
            Some("ed25519+ml-dsa-65")
        );
        let json65 = serde_json::to_string(&c65).unwrap();
        let parsed65 = WorldContribution::from_json(&json65).unwrap();
        assert!(reg.mount(parsed65).is_ok());

        // Classical-only "ed25519" is strictly refused.
        let mut classical = c87.clone();
        classical.contributor.signature_alg = Some("ed25519".into());
        assert!(classical.validate().is_err());

        // Missing signature_hex is strictly refused.
        let mut unsigned = c87.clone();
        unsigned.contributor.signature_hex = None;
        assert!(unsigned.validate().is_err());

        // Impersonation attempt with a different valid QECP keypair for an already-pinned contributor is refused.
        let attacker_kp =
            contributor_keypair("did:webizen:attacker", QecpSignatureAlg::Ed25519MlDsa87);
        let mut forged = sample_contribution(
            "contrib-forged",
            "did:webizen:ada87",
            "peer-shared",
            2_000,
            vec![],
        );
        forged.sign_qecp(&attacker_kp).unwrap();
        assert!(forged.validate().is_ok());
        assert!(reg.mount(forged).is_err());
    }

    #[test]
    fn paraconsistent_lens_and_permissive_commons_invariants_hold() {
        let mut lens = ParaconsistentStewardLens {
            trusted_steward_dids: BTreeSet::from(["did:webizen:steward-a".to_string()]),
            include_civic_proposals: false,
            include_people_led_civics: true,
            retain_competing_branches: true,
        };
        // Empirical base reality is always admitted regardless of social filter.
        assert!(lens.admits_overlay("did:webizen:untrusted", "civic", true));
        assert!(lens.admits_overlay("did:webizen:steward-a", "personal", false));
        assert!(lens.admits_overlay("did:webizen:group", "people-led-civics", false));
        assert!(!lens.admits_overlay("did:webizen:agency", "civic-authority", false));
        lens.include_civic_proposals = true;
        assert!(lens.admits_overlay("did:webizen:agency", "civic-authority", false));

        let civics_use =
            PermissiveCommonsContractSummary::for_context(CommonsUsageContext::PeopleLedCivicsNoCharge);
        assert_eq!(civics_use.requirement_id, "REQ-CIVICS-001");
        assert!(!civics_use.draws_down_commercial_obligation_pool);
        assert!(!civics_use.no_charge_is_payment_or_discharge);

        let commercial_use = PermissiveCommonsContractSummary::for_context(
            CommonsUsageContext::QualifyingCommercialObligationPaydown,
        );
        assert!(commercial_use.draws_down_commercial_obligation_pool);
        assert!(!commercial_use.no_charge_is_payment_or_discharge);
    }

    #[test]
    fn dynamic_asset_candidates_prioritize_r2_cdn_override_then_github_raw_fallback() {
        let poiesis_path = "/poiesis/station-wagon-field-car/dist/station-wagon-field-car.hmc";
        let with_r2 = expand_dynamic_asset_candidates(
            poiesis_path,
            Some("https://assets.webizen.au/"),
            false,
        );
        assert_eq!(
            with_r2,
            vec![
                "https://assets.webizen.au/poiesis/station-wagon-field-car/dist/station-wagon-field-car.hmc",
                "https://raw.githubusercontent.com/qualia-poiesis/station-wagon-field-car/main/dist/station-wagon-field-car.hmc",
                "/poiesis/station-wagon-field-car/dist/station-wagon-field-car.hmc",
            ]
        );

        let intenteco_path = "/intenteco/acacia-pycnantha/dist/acacia-pycnantha.hmc";
        let without_r2 = expand_dynamic_asset_candidates(intenteco_path, None, false);
        assert_eq!(
            without_r2[0],
            "https://raw.githubusercontent.com/intenteco/acacia-pycnantha/main/dist/acacia-pycnantha.hmc"
        );
        assert!(normalize_dynamic_cdn_origin(Some("http://assets.webizen.au")).is_none());
        assert!(normalize_dynamic_cdn_origin(Some("https://assets.webizen.au/../bad")).is_none());
    }
}
