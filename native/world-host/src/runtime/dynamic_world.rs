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

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

use super::activity::{WorldPack, WorldPackRegistry};
use super::civics_sim::{evaluate_decision, DecisionReceipt, LifeChapterRoleState};
use super::journal::LocalFieldJournal;

pub const DYNAMIC_WORLD_RECEIPT_SCHEMA: &str = "webizen.dynamic-world-runtime/v1";
pub const WORLD_CONTRIBUTION_SCHEMA: &str = "webizen.world-contribution/v1";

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
    #[serde(default)]
    pub pod_uri: Option<String>,
    #[serde(default)]
    pub signature_alg: Option<String>,
    #[serde(default)]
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
        Ok(())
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

    pub fn revoke_consent(&mut self, contributor_id: &str) -> Vec<String> {
        self.consented_identifiers.remove(contributor_id.trim());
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

// ---------------------------------------------------------------------------
// WASM Async Loaders (`PoetSnapshot` VibeScript + `WasmSliceQ42Reader` + `.10d`/`.hmc`)
// ---------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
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
    let q42_bytes = super::bytes(&q42_ref.url, 8 * 1024 * 1024).await?;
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
    let admitted_to_host = if let Ok(mut w) = state.try_borrow_mut() {
        w.host
            .admit_q42_slice(&q42_bytes, &pack.id, &q42_ref.url, None, true)
            .is_ok()
    } else {
        false
    };
    let q42_receipt = LoadedQ42Receipt {
        owner_id: pack.id.clone(),
        url: q42_ref.url.clone(),
        sha256: q42_digest,
        bytes: q42_bytes.len(),
        quins,
        admitted_to_host,
    };

    // 2. Fetch, SHA-256 verify, and probe-evaluate pack `.vibe` module via PoetSnapshot::eval_fn.
    let vibe_loaded = if let Some(vibe_ref) = &pack.artifacts.logic_vibe {
        let vibe_bytes = super::bytes(&vibe_ref.url, 256 * 1024).await?;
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

#[cfg(target_arch = "wasm32")]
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

#[cfg(target_arch = "wasm32")]
pub(super) async fn fetch_and_mount_dynamic_mesh(
    owner_id: &str,
    asset: super::Asset,
    expected_tris: u64,
    state: &super::Shared,
    host_slot: &std::rc::Rc<std::cell::RefCell<DynamicWorldHost>>,
) -> Result<DynamicAssetRecord, wasm_bindgen::JsValue> {
    let raw = super::bytes(&asset.url, 16 * 1024 * 1024).await?;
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
    // If this is a full `.hmc` bundle, also admit any embedded `.q42` volume into `PoetSnapshot`!
    if kind == DynamicContainerKind::HmcQbdl {
        use qualia_core_db::bundle::BundleReader;
        if let Ok(reader) = BundleReader::parse(&raw) {
            for entry in reader.entries() {
                if let Some(slice) = reader.get(&entry.key) {
                    if slice.len() >= 4 && (&slice[..4] == MAGIC_Q42 || &slice[..4] == b"Q42V") {
                        if let Ok(mut w) = state.try_borrow_mut() {
                            let _ = w.host.admit_q42_slice(slice, owner_id, &entry.key, None, true);
                        }
                    }
                }
            }
        }
    }
    let payload_10d = extract_10d_payload_from_bytes(&raw).map_err(super::err)?;
    super::admission::check(&asset.id, &payload_10d)?;
    let packed = super::boot::scene_asset_object(&asset, &payload_10d)?;

    let mut uploaded_to_portal = false;
    {
        let mut world = state.borrow_mut();
        if let Some(assets) = world.resident_js_assets.clone() {
            if !world.scene.assets.iter().any(|a| a.id == asset.id) {
                let old_js_len = assets.length();
                let old_len = world.scene.assets.len();
                assets.push(&packed);
                world.scene.assets.push(asset.clone());
                let uploaded = world.portal.load_scene_assets(&assets)?;
                let receipt: Value = serde_json::from_str(
                    &js_sys::JSON::stringify(&uploaded)?
                        .as_string()
                        .ok_or_else(|| super::err("Could not read dynamic upload receipt"))?,
                )
                .map_err(super::err)?;
                if receipt["organs_loaded"].as_u64() == Some(u64::from(assets.length()))
                    && receipt["organs_refused"].as_u64().unwrap_or(0) == 0
                {
                    let scene = world.scene.clone();
                    if let Ok(instances) =
                        super::instances::bind_resident(&mut world.portal, &scene, &receipt, None)
                    {
                        world.resident_js_assets = Some(assets);
                        world.receipt["instances"] = instances;
                        world.receipt["upload"] = receipt.clone();
                        world.upload = receipt;
                        uploaded_to_portal = true;
                    } else {
                        assets.set_length(old_js_len);
                        world.scene.assets.truncate(old_len);
                    }
                } else {
                    assets.set_length(old_js_len);
                    world.scene.assets.truncate(old_len);
                }
            } else {
                uploaded_to_portal = true;
            }
        }
    }

    let rec = DynamicAssetRecord {
        id: asset.id,
        owner_id: owner_id.to_string(),
        kind,
        url: asset.url,
        sha256: digest,
        bytes: raw.len(),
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

#[cfg(target_arch = "wasm32")]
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

    fn sample_contribution(id: &str, contributor: &str, scope: &str, tris: u64, competes: Vec<&str>) -> WorldContribution {
        WorldContribution {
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
                signature_alg: Some("ed25519".into()),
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
        }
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
        let mut c = sample_contribution("contrib-bay-7", "did:webizen:steward", "community-ground", 5_000, vec![]);
        c.stewardship.kind = "host-agreed-installation".into();
        c.stewardship.host_agreement_iri = None;
        assert!(c.validate().is_err());

        c.stewardship.host_agreement_iri = Some("https://civics.au/agreements/cotter-bay-7".into());
        assert!(c.validate().is_ok());
    }
}
