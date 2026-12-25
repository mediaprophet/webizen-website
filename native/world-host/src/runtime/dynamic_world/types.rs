//! Schema constants, container magic bytes, credential/commons summaries, and asset receipts.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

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
