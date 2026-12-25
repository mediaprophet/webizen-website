//! Pedagogical choreography, portable story beats, custodianship charters, and civics counterfactuals.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::plenum_world::WorldPos64;
use super::safety_gate::ObserverModality;
use super::stage::{
    resolve_stage_mark_in_zone, shacl_role_matches, solve_attention_and_proxemics_for_modality,
    ProxemicsAttentionPose, TerrainZoneContext, TopologicalStageMark,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Pedagogical & Procedural Choreography state (`InstructionalGhost`, `InspectStructure`, Diagnostic Beats).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PedagogicalAuraState {
    pub instructional_ghost_active: bool,
    pub explode_structure_factor_01: f64,
    pub cross_section_plane_y: Option<f64>,
    pub completed_preconditions: Vec<String>,
    pub active_diagnostic_beat: Option<String>,
}

impl PedagogicalAuraState {
    /// Enforce causal precondition gates: missing preconditions branch cleanly to a Diagnostic Beat.
    pub fn attempt_step(
        &mut self,
        required_precondition: &str,
        diagnostic_beat_id: &str,
    ) -> bool {
        if self
            .completed_preconditions
            .iter()
            .any(|p| p == required_precondition)
        {
            self.active_diagnostic_beat = None;
            true
        } else {
            self.active_diagnostic_beat = Some(diagnostic_beat_id.to_string());
            false
        }
    }

    /// Trigger `pulse::InspectStructure` (`.10d` exploded view + optional cross-section plane).
    pub fn trigger_inspect_structure(
        &mut self,
        explode_factor_01: f64,
        cross_section_plane_y: Option<f64>,
    ) {
        let clamped = if explode_factor_01.is_finite() {
            explode_factor_01.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.explode_structure_factor_01 = clamped;
        self.cross_section_plane_y = cross_section_plane_y.filter(|y| y.is_finite());
    }

    /// Exit `pulse::InspectStructure`, restoring assembled `.10d` state.
    pub fn exit_inspect_structure(&mut self) {
        self.explode_structure_factor_01 = 0.0;
        self.cross_section_plane_y = None;
    }

    /// Toggle `aura::InstructionalGhost` 360-degree shadowing overlay.
    pub fn set_instructional_ghost(&mut self, active: bool) {
        self.instructional_ghost_active = active;
    }

    /// Record a satisfied causal precondition (idempotent).
    pub fn complete_precondition(&mut self, precondition: impl Into<String>) {
        let p = precondition.into();
        if !self.completed_preconditions.iter().any(|existing| existing == &p) {
            self.completed_preconditions.push(p);
        }
    }
}

/// Portable topological story beat executable on any terrain zone and observer modality.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PortableStoryBeat {
    pub beat_id: String,
    pub stage_mark: TopologicalStageMark,
    pub required_precondition: Option<String>,
    pub diagnostic_beat_id: Option<String>,
    pub fork_branch_id: Option<String>,
}

/// Deterministic execution summary of a `PortableStoryBeat` on a specific terrain zone.
#[derive(Clone, Debug, PartialEq)]
pub struct StoryBeatExecutionResult {
    pub zone_id: String,
    pub beat_id: String,
    pub cast_matched: bool,
    pub resolved_actor_pos: WorldPos64,
    pub modality: ObserverModality,
    pub proxemics: ProxemicsAttentionPose,
    pub forked_branch: Option<String>,
    pub diagnostic_fallback: Option<String>,
    pub paused_for_observer: bool,
}

/// Execute a portable topological story beat on any `TerrainZoneContext` across any `ObserverModality`.
pub fn execute_portable_story_beat(
    beat: &PortableStoryBeat,
    zone: &TerrainZoneContext,
    candidate_entity_caps: &[String],
    observer_pos: WorldPos64,
    personal_space_m: f64,
    qac_remaining_ms: f64,
    modality: ObserverModality,
    pedagogy: &mut PedagogicalAuraState,
) -> StoryBeatExecutionResult {
    let cast_matched =
        shacl_role_matches(&beat.stage_mark.required_capabilities, candidate_entity_caps);
    let resolved_actor_pos = resolve_stage_mark_in_zone(zone, &beat.stage_mark);
    let proxemics = solve_attention_and_proxemics_for_modality(
        resolved_actor_pos,
        zone.observer_yaw_rad,
        observer_pos,
        personal_space_m,
        qac_remaining_ms,
        modality,
    );
    let diagnostic_fallback = match (&beat.required_precondition, &beat.diagnostic_beat_id) {
        (Some(req), Some(diag)) => {
            if pedagogy.attempt_step(req, diag) {
                None
            } else {
                Some(diag.clone())
            }
        }
        _ => None,
    };
    let forked_branch = if modality.can_fork_narrative_state() && diagnostic_fallback.is_none() {
        beat.fork_branch_id.clone()
    } else {
        None
    };
    StoryBeatExecutionResult {
        zone_id: zone.zone_id.clone(),
        beat_id: beat.beat_id.clone(),
        cast_matched,
        resolved_actor_pos,
        modality,
        proxemics,
        forked_branch,
        diagnostic_fallback,
        paused_for_observer: modality.waits_for_pacing_cues(),
    }
}

/// Four pluralistic Custodianship & Asset Charter topologies for `dev.civics.au` Civics Crowdfunding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CustodianshipModel {
    CommunityCooperative,
    CommunityLandTrustCommons,
    ConditionalCivicHandoverWithRevert,
    FederatedMobileDisasterFleet,
}

/// Executable Civic Asset parametric summary & counterfactual Branch A vs. Branch B ledger.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CivicsCounterfactualComparison {
    pub jurisdiction_pack_iri: String,
    pub shared_budget_aud: f64,
    pub branch_a_admin_observation_spend_aud: f64,
    pub branch_a_residual_community_equity_aud: f64,
    pub branch_b_infrastructure_capex_aud: f64,
    pub branch_b_residual_community_equity_aud: f64,
    pub branch_b_custodianship: CustodianshipModel,
    pub aermp_hot_shower_stalls: u8,
    pub diy_workshop_bays: u8,
    pub ima_safe_pads: u8,
    pub human_rights_instruments: Vec<String>,
}

impl CivicsCounterfactualComparison {
    /// Canonical `dev.civics.au` 36-month comparison over identical `$450,000` annual pools.
    pub fn canonical_community_grounds_baseline(jurisdiction_pack_iri: impl Into<String>) -> Self {
        Self {
            jurisdiction_pack_iri: jurisdiction_pack_iri.into(),
            shared_budget_aud: 450_000.0,
            branch_a_admin_observation_spend_aud: 450_000.0,
            branch_a_residual_community_equity_aud: 0.0,
            branch_b_infrastructure_capex_aud: 450_000.0,
            branch_b_residual_community_equity_aud: 390_000.0,
            branch_b_custodianship: CustodianshipModel::CommunityCooperative,
            aermp_hot_shower_stalls: 6,
            diy_workshop_bays: 2,
            ima_safe_pads: 12,
            human_rights_instruments: vec![
                "ICESCR:Art11".into(),
                "ICESCR:Art12".into(),
                "CEDAW".into(),
                "ICCPR:Art17".into(),
                "CRPD".into(),
                "CRC".into(),
            ],
        }
    }

    pub fn budgets_reconcile(&self) -> bool {
        (self.branch_a_admin_observation_spend_aud - self.shared_budget_aud).abs() < 1e-6
            && (self.branch_b_infrastructure_capex_aud - self.shared_budget_aud).abs() < 1e-6
    }
}

/// Bifurcated WellFair Evidentiary Counter-Record holding Institutional Claim alongside
/// Contemporaneous Citizen Record without overwriting either.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BifurcatedCounterRecord {
    pub institutional_claims: BTreeMap<String, String>,
    pub citizen_empirical_records: BTreeMap<String, String>,
}
