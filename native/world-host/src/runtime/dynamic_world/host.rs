//! Unified WASM-authoritative dynamic world host (`DynamicWorldHost`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::activity::{WorldPack, WorldPackRegistry};
use super::super::civics_sim::{evaluate_decision, DecisionReceipt, LifeChapterRoleState};
use super::super::journal::LocalFieldJournal;
use super::social::SocialContributionRegistry;
use super::types::{
    DynamicAssetRecord, LoadedQ42Receipt, LoadedVibeReceipt, DYNAMIC_WORLD_RECEIPT_SCHEMA,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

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

    /// Register a standalone verified `.vibe` module (e.g. `rig-workshop` or `statistics-sphere`)
    /// in the dynamic world host registry so `webizen:vibe-eval` and runtime diagnostics can evaluate it.
    pub fn register_vibe_module(
        &mut self,
        module_id: impl Into<String>,
        source: String,
        receipt: LoadedVibeReceipt,
    ) {
        let id = module_id.into();
        self.vibe_sources.insert(id.clone(), source);
        self.vibe_receipts.insert(id, receipt);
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
                let fresh =
                    LifeChapterRoleState::from_pack_role(&profile_id, role_ref, timestamp_iso);
                self.journal.upsert_role_state(&profile_id, fresh)?;
            } else {
                return Err(format!("No role state available for '{profile_id}'"));
            }
        }

        let state = self
            .journal
            .role_state_mut(&profile_id)
            .ok_or_else(|| format!("Missing mutable role state '{profile_id}'"))?;
        let receipt =
            evaluate_decision(state, &pack, scenario_id, node_id, choice_id, timestamp_iso);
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
