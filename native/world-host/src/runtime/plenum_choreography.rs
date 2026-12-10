//! Webizen Plenum (`webizen-plenum`) — Relational Choreography, Host Fiduciary Safety Supervisor,
//! Pre-GPU Manifold Gate, Pedagogical Affordances & `civics.au` / `WellFair` Counterfactual Engine.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Architecture invariants:
//! - **Publish-First Policy (`EnforcementMode::Advisory` default; `Strict` opt-in):**
//!   Un-gated / public work publishes and mounts as-is with transparent completeness reports.
//!   Explicitly locked `Clinical` / `CanonLore` / `RestrictedProcedure` manifolds enforce
//!   pre-GPU `ManifoldGate` checks (allocating `0` GPU slab bytes without a matching credential).
//! - **Host Fiduciary Safety Supervisor ABOVE `WorldEventBus` & `.vibe`:**
//!   `pulse::SafeExit` (`<= 400 ms` `.qac` fade + `DefaultCalmClearing`), `PhotosensitiveEnvelope`
//!   (`<= 3 Hz`), and `AcousticSPLCap` cannot be suppressed or delayed by any `.hmc` script.
//! - **Zero Hardcoded Australian Rules:** Jurisdiction, statutory, linguistic, and biosphere packs
//!   are swappable `.q42` packs anchored to universal UN Human Rights instruments.

#![allow(dead_code)]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::plenum_world::WorldPos64;

/// Maximum permitted `.emf` luminance flash frequency (Hz) under `safety:PhotosensitiveEnvelope`.
pub const MAX_SAFE_PHOTOSENSITIVE_HZ: f64 = 3.0;
/// Maximum allowed `pulse::SafeExit` audio fade-to-calm transition duration (ms).
pub const SAFE_EXIT_MAX_FADE_MS: f64 = 400.0;
/// Conversational turn-taking gaze lead before `.qac` phrase completion (ms).
pub const GAZE_TURN_TAKING_LEAD_MS: f64 = 200.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnforcementMode {
    /// Publish-First default: emit structured advisory warnings without blocking public work.
    Advisory,
    /// Opt-in strict fail-closed enforcement (activated after human authoring apps ship).
    Strict,
}

impl Default for EnforcementMode {
    fn default() -> Self {
        Self::Advisory
    }
}

/// Epistemic modality aligned with `qualia-core-db::entity_view::bifurcation::EpistemicKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EpistemicTrack {
    Empirical,
    Allegorical,
    CulturalTradition,
    Fictional,
    Promotional,
    UnverifiedPersonalAccount,
}

impl EpistemicTrack {
    /// Only `Empirical` assertions may ever enter `OBJECTIVE_CONTEXT` / the user's empirical `.q42`.
    pub const fn may_enter_objective_context(self) -> bool {
        matches!(self, Self::Empirical)
    }
}

/// Typed world manifolds keeping lore, clinical narratives, commercial claims, and empirical
/// civics strictly quarantined in named `.q42` graphs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ManifoldClass {
    CivicEmpirical,
    Clinical,
    LivedExperience,
    CanonLore,
    Commercial,
    PracticalSkill,
    EmpiricalScience,
    CivicsEducation,
}

/// Observer relationship to a relational choreography beat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObserverModality {
    /// Unseen witness; free to walk around blocking or scrub clocks.
    GhostWitness,
    /// Acknowledged by cast; actors make eye contact and wait for pacing cues.
    Addressee,
    /// Active participant whose affordance choices fork N3Logic narrative state.
    CoActor,
}

impl ObserverModality {
    /// Unseen witnesses may freely scrub the story clock without disrupting cast blocking.
    pub const fn allows_free_clock_scrub(self) -> bool {
        matches!(self, Self::GhostWitness)
    }

    /// Cast members make eye contact and yield personal space to Addressees and CoActors.
    pub const fn actors_acknowledge_observer(self) -> bool {
        matches!(self, Self::Addressee | Self::CoActor)
    }

    /// Story pacing pauses for observer cues in Addressee and CoActor modalities.
    pub const fn waits_for_pacing_cues(self) -> bool {
        matches!(self, Self::Addressee | Self::CoActor)
    }

    /// Only CoActors may invoke affordances that fork N3Logic narrative state.
    pub const fn can_fork_narrative_state(self) -> bool {
        matches!(self, Self::CoActor)
    }
}

/// Sensory & physiological safety envelope declared in `.hmc` headers and evaluated by the host.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SensorySafetyEnvelope {
    pub flash_hz_max: f64,
    pub acoustic_spl_db_max: f64,
    pub vestibular_comfort_mode: bool,
    pub trigger_tags: Vec<String>,
}

impl Default for SensorySafetyEnvelope {
    fn default() -> Self {
        Self {
            flash_hz_max: 1.0,
            acoustic_spl_db_max: 75.0,
            vestibular_comfort_mode: true,
            trigger_tags: Vec::new(),
        }
    }
}

/// Local observer's WellFair safety tolerances and held Semantic Instruments (verified locally).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LocalObserverFiduciaryProfile {
    pub verified_age_years: Option<u8>,
    pub photosensitive_limit_hz: f64,
    pub acoustic_spl_limit_db: f64,
    pub comfort_horizon_required: bool,
    pub abstraction_aura_preferred: bool,
    pub held_instrument_classes: Vec<String>,
    pub learner_expertise_level: u8,
}

impl LocalObserverFiduciaryProfile {
    pub fn default_safe() -> Self {
        Self {
            verified_age_years: None,
            photosensitive_limit_hz: MAX_SAFE_PHOTOSENSITIVE_HZ,
            acoustic_spl_limit_db: 80.0,
            comfort_horizon_required: false,
            abstraction_aura_preferred: false,
            held_instrument_classes: Vec::new(),
            learner_expertise_level: 1,
        }
    }
}

/// Manifold Gate header carried inside an `.hmc` container manifest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ManifoldGateHeader {
    pub manifold_uri: String,
    pub manifold_class: ManifoldClass,
    pub epistemic_track: EpistemicTrack,
    pub minimum_age_years: Option<u8>,
    pub required_instrument_class: Option<String>,
    pub encrypted_payload: bool,
    pub safety: SensorySafetyEnvelope,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ManifoldGateDecision {
    pub permitted: bool,
    pub gpu_slab_allocation_allowed: bool,
    pub clamp_flash_hz_to: Option<f64>,
    pub clamp_acoustic_db_to: Option<f64>,
    pub force_abstraction_aura: bool,
    pub force_commercial_disclosure: bool,
    pub reason: String,
}

/// Evaluate pre-GPU zero-leakage Manifold Gate locally against WellFair / Semantic Instruments.
/// Locked Clinical / CanonLore / encrypted manifolds allocate `0` GPU slab bytes without a
/// matching verified credential; sensory mismatches apply graceful adaptation clamps.
pub fn evaluate_manifold_gate(
    header: &ManifoldGateHeader,
    observer: &LocalObserverFiduciaryProfile,
) -> ManifoldGateDecision {
    if let Some(req_age) = header.minimum_age_years {
        let ok_age = observer
            .verified_age_years
            .map(|a| a >= req_age)
            .unwrap_or(false);
        if !ok_age {
            return ManifoldGateDecision {
                permitted: false,
                gpu_slab_allocation_allowed: false,
                clamp_flash_hz_to: None,
                clamp_acoustic_db_to: None,
                force_abstraction_aura: false,
                force_commercial_disclosure: false,
                reason: format!("Age threshold not satisfied (requires >= {req_age})"),
            };
        }
    }

    if let Some(ref req_inst) = header.required_instrument_class {
        let held = observer
            .held_instrument_classes
            .iter()
            .any(|c| c == req_inst);
        if !held {
            return ManifoldGateDecision {
                permitted: false,
                gpu_slab_allocation_allowed: false,
                clamp_flash_hz_to: None,
                clamp_acoustic_db_to: None,
                force_abstraction_aura: false,
                force_commercial_disclosure: false,
                reason: format!("Missing required SemanticInstrument `{req_inst}`"),
            };
        }
    }

    let max_hz = observer
        .photosensitive_limit_hz
        .min(MAX_SAFE_PHOTOSENSITIVE_HZ);
    let clamp_flash = if header.safety.flash_hz_max > max_hz {
        Some(max_hz)
    } else {
        None
    };
    let clamp_db = if header.safety.acoustic_spl_db_max > observer.acoustic_spl_limit_db {
        Some(observer.acoustic_spl_limit_db)
    } else {
        None
    };
    let force_abstraction = observer.abstraction_aura_preferred
        && matches!(
            header.manifold_class,
            ManifoldClass::Clinical | ManifoldClass::LivedExperience
        );
    let force_commercial = header.manifold_class == ManifoldClass::Commercial;

    ManifoldGateDecision {
        permitted: true,
        gpu_slab_allocation_allowed: true,
        clamp_flash_hz_to: clamp_flash,
        clamp_acoustic_db_to: clamp_db,
        force_abstraction_aura: force_abstraction,
        force_commercial_disclosure: force_commercial,
        reason: "Permitted".into(),
    }
}

/// Host-enforced Fiduciary Safety Supervisor operating ABOVE `WorldEventBus` and `.vibe`.
/// No `.hmc` script can override `trigger_safe_exit()` or bypass sensory clamps.
#[derive(Clone, Debug)]
pub struct HostFiduciarySafetySupervisor {
    pub safe_exit_active: bool,
    pub safe_exit_fade_ms: f64,
    pub active_safe_harbor: String,
    pub clamped_flash_hz: f64,
    pub clamped_acoustic_db: f64,
    pub narrator_ducking_gain: f64,
    pub local_private_journal_events: Vec<String>,
}

impl Default for HostFiduciarySafetySupervisor {
    fn default() -> Self {
        Self {
            safe_exit_active: false,
            safe_exit_fade_ms: 0.0,
            active_safe_harbor: "wellfair:DefaultCalmClearing".into(),
            clamped_flash_hz: MAX_SAFE_PHOTOSENSITIVE_HZ,
            clamped_acoustic_db: 80.0,
            narrator_ducking_gain: 1.0,
            local_private_journal_events: Vec::new(),
        }
    }
}

impl HostFiduciarySafetySupervisor {
    /// Immutable `pulse::SafeExit` preempting any running or stuck `.vibe` story beat immediately.
    pub fn trigger_safe_exit(&mut self, fade_ms: f64) {
        self.safe_exit_active = true;
        self.safe_exit_fade_ms = fade_ms.clamp(50.0, SAFE_EXIT_MAX_FADE_MS);
        self.narrator_ducking_gain = 0.0;
    }

    pub fn resume_from_safe_harbor(&mut self) {
        self.safe_exit_active = false;
        self.safe_exit_fade_ms = 0.0;
        self.narrator_ducking_gain = 1.0;
    }

    /// Enforce `PhotosensitiveEnvelope` (`<= 3 Hz`) on any incoming `.emf` luminance strobe rate.
    pub fn clamp_emf_flash_hz(&self, requested_hz: f64) -> f64 {
        requested_hz.clamp(0.0, self.clamped_flash_hz.min(MAX_SAFE_PHOTOSENSITIVE_HZ))
    }

    /// Enforce `AcousticSPLCap` + narrator-over-ambient ducking on `.qac` mixer buses.
    pub fn clamp_qac_spl_db(&self, requested_db: f64, narrator_speaking: bool) -> f64 {
        let base = requested_db.min(self.clamped_acoustic_db);
        if narrator_speaking {
            (base - 8.0).max(0.0)
        } else {
            base
        }
    }

    /// Record pedagogical/clinical diagnostic telemetry strictly inside local-private-opfs.
    pub fn record_local_only_diagnostic(&mut self, note: impl Into<String>) {
        self.local_private_journal_events.push(note.into());
    }
}

/// Three independent chronotope clocks for relational storytelling.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChronotopeClocks {
    /// Elastic dramatic pacing clock (pauses while awaiting observer triggers).
    pub story_clock_s: f64,
    pub story_paused: bool,
    /// Diurnal / solar ephemeris clock (hours `0.0..24.0`).
    pub diurnal_hour: f64,
    /// Historical epoch year (e.g., `1820`, `1920`, `2026`, `2050`) swapping `.m64`/`.10d` strata.
    pub historical_epoch_year: i32,
}

impl Default for ChronotopeClocks {
    fn default() -> Self {
        Self {
            story_clock_s: 0.0,
            story_paused: false,
            diurnal_hour: 16.5,
            historical_epoch_year: 2026,
        }
    }
}

impl ChronotopeClocks {
    /// Advance independent clocks: `diurnal_hour` progresses continuously even when `story_paused`.
    pub fn advance(&mut self, dt_s: f64, diurnal_hours_per_sec: f64) {
        if !dt_s.is_finite() || dt_s < 0.0 {
            return;
        }
        if !self.story_paused {
            self.story_clock_s += dt_s;
        }
        if diurnal_hours_per_sec.is_finite() && diurnal_hours_per_sec >= 0.0 {
            self.diurnal_hour = (self.diurnal_hour + dt_s * diurnal_hours_per_sec).rem_euclid(24.0);
        }
    }

    /// Scrub the elastic story clock; permitted only in `GhostWitness` modality.
    pub fn scrub_story_clock(&mut self, target_s: f64, modality: ObserverModality) -> bool {
        if !modality.allows_free_clock_scrub() || !target_s.is_finite() || target_s < 0.0 {
            return false;
        }
        self.story_clock_s = target_s;
        true
    }
}

/// Portable topological stage mark resolved against any local terrain/zone geometry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TopologicalStageMark {
    pub role_iri: String,
    pub required_capabilities: Vec<String>,
    pub relative_distance_m: f64,
    pub relative_bearing_rad: f64,
    pub requires_water_edge: bool,
    pub requires_high_bank: bool,
}

/// Local terrain zone anchor used to resolve portable topological stage marks identically
/// across distinct geographic zones (e.g., Cotter Riverbank vs. Murray Floodplain).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TerrainZoneContext {
    pub zone_id: String,
    pub stage_origin: WorldPos64,
    pub observer_yaw_rad: f64,
    pub water_edge_anchor: Option<WorldPos64>,
    pub high_bank_elevation_m: f64,
}

/// Resolve a relative stage mark to a concrete world coordinate around an observer/anchor.
pub fn resolve_topological_stage_mark(
    stage_origin: WorldPos64,
    observer_yaw_rad: f64,
    mark: &TopologicalStageMark,
) -> WorldPos64 {
    let angle = observer_yaw_rad + mark.relative_bearing_rad;
    WorldPos64::new(
        stage_origin.x + mark.relative_distance_m * angle.sin(),
        stage_origin.y + if mark.requires_high_bank { 1.8 } else { 0.0 },
        stage_origin.z + mark.relative_distance_m * angle.cos(),
    )
}

/// Resolve a portable `TopologicalStageMark` against a concrete `TerrainZoneContext`.
/// Anchors to `water_edge_anchor` when `requires_water_edge` is set and elevates by
/// `high_bank_elevation_m` when `requires_high_bank` is set.
pub fn resolve_stage_mark_in_zone(
    zone: &TerrainZoneContext,
    mark: &TopologicalStageMark,
) -> WorldPos64 {
    let base_origin = if mark.requires_water_edge {
        zone.water_edge_anchor.unwrap_or(zone.stage_origin)
    } else {
        zone.stage_origin
    };
    let angle = zone.observer_yaw_rad + mark.relative_bearing_rad;
    let y_offset = if mark.requires_high_bank {
        zone.high_bank_elevation_m
    } else {
        0.0
    };
    WorldPos64::new(
        base_origin.x + mark.relative_distance_m * angle.sin(),
        base_origin.y + y_offset,
        base_origin.z + mark.relative_distance_m * angle.cos(),
    )
}

/// Match a candidate entity's SHACL capabilities against a semantic role's required capabilities.
pub fn shacl_role_matches(required_caps: &[String], entity_caps: &[String]) -> bool {
    required_caps
        .iter()
        .all(|req| entity_caps.iter().any(|have| have == req))
}

/// Attention, Sightline & Proxemics Solver output feeding `GpuJointMotorPair` additive IK.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProxemicsAttentionPose {
    pub step_back_m: f64,
    pub head_look_yaw_rad: f64,
    pub cue_next_speaker_gaze: bool,
}

pub fn solve_attention_and_proxemics(
    actor_pos: WorldPos64,
    observer_pos: WorldPos64,
    personal_space_m: f64,
    qac_remaining_ms: f64,
) -> ProxemicsAttentionPose {
    let dx = observer_pos.x - actor_pos.x;
    let dz = observer_pos.z - actor_pos.z;
    let dist = dx.hypot(dz);
    let step_back_m = if dist < personal_space_m {
        (personal_space_m - dist).clamp(0.0, 1.5)
    } else {
        0.0
    };
    ProxemicsAttentionPose {
        step_back_m,
        head_look_yaw_rad: dx.atan2(dz),
        cue_next_speaker_gaze: qac_remaining_ms <= GAZE_TURN_TAKING_LEAD_MS && qac_remaining_ms > 0.0,
    }
}

/// Modality-aware Attention & Proxemics solver feeding `GpuJointMotorPair` additive IK.
/// In `GhostWitness` modality, the actor neither yields personal space nor gazes at the unseen
/// observer (retaining `actor_default_yaw_rad`), while preserving `<= 200 ms` turn-taking gaze cues.
pub fn solve_attention_and_proxemics_for_modality(
    actor_pos: WorldPos64,
    actor_default_yaw_rad: f64,
    observer_pos: WorldPos64,
    personal_space_m: f64,
    qac_remaining_ms: f64,
    modality: ObserverModality,
) -> ProxemicsAttentionPose {
    if !modality.actors_acknowledge_observer() {
        return ProxemicsAttentionPose {
            step_back_m: 0.0,
            head_look_yaw_rad: actor_default_yaw_rad,
            cue_next_speaker_gaze: qac_remaining_ms <= GAZE_TURN_TAKING_LEAD_MS
                && qac_remaining_ms > 0.0,
        };
    }
    solve_attention_and_proxemics(actor_pos, observer_pos, personal_space_m, qac_remaining_ms)
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_e_manifold_gate_blocks_gpu_allocation_without_vc_and_clamps_sensory() {
        let locked_clinical = ManifoldGateHeader {
            manifold_uri: "urn:manifold:clinical:exposure-01".into(),
            manifold_class: ManifoldClass::Clinical,
            epistemic_track: EpistemicTrack::Empirical,
            minimum_age_years: Some(18),
            required_instrument_class: Some("wellfair:ClinicalCareCredential".into()),
            encrypted_payload: true,
            safety: SensorySafetyEnvelope {
                flash_hz_max: 6.0,
                acoustic_spl_db_max: 95.0,
                vestibular_comfort_mode: true,
                trigger_tags: vec!["distress".into()],
            },
        };
        let unverified = LocalObserverFiduciaryProfile::default_safe();
        let blocked = evaluate_manifold_gate(&locked_clinical, &unverified);
        assert!(!blocked.permitted);
        assert!(!blocked.gpu_slab_allocation_allowed);

        let mut verified = LocalObserverFiduciaryProfile::default_safe();
        verified.verified_age_years = Some(29);
        verified.abstraction_aura_preferred = true;
        verified
            .held_instrument_classes
            .push("wellfair:ClinicalCareCredential".into());
        let ok = evaluate_manifold_gate(&locked_clinical, &verified);
        assert!(ok.permitted);
        assert!(ok.gpu_slab_allocation_allowed);
        assert_eq!(ok.clamp_flash_hz_to, Some(MAX_SAFE_PHOTOSENSITIVE_HZ));
        assert_eq!(ok.clamp_acoustic_db_to, Some(80.0));
        assert!(ok.force_abstraction_aura);
        assert!(!EpistemicTrack::Fictional.may_enter_objective_context());
        assert!(EpistemicTrack::Empirical.may_enter_objective_context());
    }

    #[test]
    fn phase_e_host_safe_exit_preempts_within_400ms_and_clamps_audio() {
        let mut sup = HostFiduciarySafetySupervisor::default();
        assert_eq!(sup.clamp_emf_flash_hz(12.0), 3.0);
        assert_eq!(sup.clamp_qac_spl_db(92.0, true), 72.0);
        sup.trigger_safe_exit(1200.0);
        assert!(sup.safe_exit_active);
        assert!(sup.safe_exit_fade_ms <= SAFE_EXIT_MAX_FADE_MS);
        assert_eq!(sup.active_safe_harbor, "wellfair:DefaultCalmClearing");
    }

    #[test]
    fn phase_f_topological_stage_shacl_casting_pedagogy_and_civics_branch_reconcile() {
        let mark = TopologicalStageMark {
            role_iri: "role::ElderGuide".into(),
            required_capabilities: vec!["cap:Locomotion".into(), "cap:Vocalization".into()],
            relative_distance_m: 3.5,
            relative_bearing_rad: 0.0,
            requires_water_edge: true,
            requires_high_bank: true,
        };
        assert!(shacl_role_matches(
            &mark.required_capabilities,
            &["cap:Locomotion".into(), "cap:Vocalization".into(), "cap:GazeIK".into()]
        ));
        let p_cotter = resolve_topological_stage_mark(WorldPos64::new(0.0, 0.0, 0.0), 0.0, &mark);
        let p_murray = resolve_topological_stage_mark(WorldPos64::new(1000.0, 12.0, -400.0), 1.57, &mark);
        assert!((p_cotter.y - 1.8).abs() < 1e-6);
        assert!((p_murray.y - 13.8).abs() < 1e-6);

        let prox = solve_attention_and_proxemics(
            WorldPos64::new(0.0, 0.0, 0.0),
            WorldPos64::new(0.0, 0.0, 0.8),
            1.5,
            150.0,
        );
        assert!(prox.step_back_m > 0.6);
        assert!(prox.cue_next_speaker_gaze);

        let mut ped = PedagogicalAuraState::default();
        assert!(!ped.attempt_step("FastenerTorqued(bolt_A)", "diag:WobblePreview"));
        assert_eq!(ped.active_diagnostic_beat.as_deref(), Some("diag:WobblePreview"));
        ped.completed_preconditions.push("FastenerTorqued(bolt_A)".into());
        assert!(ped.attempt_step("FastenerTorqued(bolt_A)", "diag:WobblePreview"));

        let cmp = CivicsCounterfactualComparison::canonical_community_grounds_baseline(
            "https://ns.webcivics.net/au/act",
        );
        assert!(cmp.budgets_reconcile());
        assert!(cmp.branch_b_residual_community_equity_aud > cmp.branch_a_residual_community_equity_aud);
    }

    #[test]
    fn phase_f_same_topological_story_executes_on_two_zones_across_all_three_modalities() {
        let beat = PortableStoryBeat {
            beat_id: "beat:aermp-assembly-01".into(),
            stage_mark: TopologicalStageMark {
                role_iri: "role::ElderGuide".into(),
                required_capabilities: vec!["cap:Locomotion".into(), "cap:Vocalization".into()],
                relative_distance_m: 4.0,
                relative_bearing_rad: 0.0,
                requires_water_edge: true,
                requires_high_bank: true,
            },
            required_precondition: Some("FastenerTorqued(bolt_A)".into()),
            diagnostic_beat_id: Some("diag:WobblePreview".into()),
            fork_branch_id: Some("branch:CommunityGrounds".into()),
        };

        let zone_cotter = TerrainZoneContext {
            zone_id: "zone:cotter-riverbank".into(),
            stage_origin: WorldPos64::new(0.0, 480.0, 0.0),
            observer_yaw_rad: 0.0,
            water_edge_anchor: Some(WorldPos64::new(10.0, 478.0, 20.0)),
            high_bank_elevation_m: 2.2,
        };
        let zone_murray = TerrainZoneContext {
            zone_id: "zone:murray-floodplain".into(),
            stage_origin: WorldPos64::new(12_000.0, 140.0, -4_500.0),
            observer_yaw_rad: std::f64::consts::FRAC_PI_2,
            water_edge_anchor: Some(WorldPos64::new(12_050.0, 138.0, -4_480.0)),
            high_bank_elevation_m: 3.5,
        };
        let entity_caps = vec![
            "cap:Locomotion".into(),
            "cap:Vocalization".into(),
            "cap:VisualSignaling".into(),
        ];

        for zone in [&zone_cotter, &zone_murray] {
            let expected_actor = resolve_stage_mark_in_zone(zone, &beat.stage_mark);
            let close_observer = WorldPos64::new(
                expected_actor.x,
                expected_actor.y,
                expected_actor.z + 0.7,
            );

            // 1. GhostWitness: unseen, no step-back, free clock scrub, no narrative fork
            let mut ped_ghost = PedagogicalAuraState::default();
            ped_ghost.complete_precondition("FastenerTorqued(bolt_A)");
            let ghost_res = execute_portable_story_beat(
                &beat,
                zone,
                &entity_caps,
                close_observer,
                1.5,
                150.0,
                ObserverModality::GhostWitness,
                &mut ped_ghost,
            );
            assert!(ghost_res.cast_matched);
            assert_eq!(ghost_res.resolved_actor_pos, expected_actor);
            assert_eq!(ghost_res.proxemics.step_back_m, 0.0);
            assert!(!ghost_res.paused_for_observer);
            assert_eq!(ghost_res.forked_branch, None);
            assert!(ghost_res.proxemics.cue_next_speaker_gaze);

            let mut clocks = ChronotopeClocks::default();
            assert!(clocks.scrub_story_clock(42.0, ObserverModality::GhostWitness));
            assert_eq!(clocks.story_clock_s, 42.0);
            assert!(!clocks.scrub_story_clock(10.0, ObserverModality::Addressee));
            assert!(!clocks.scrub_story_clock(10.0, ObserverModality::CoActor));

            // 2. Addressee: acknowledged, yields personal space, pauses for cues, cannot fork
            let mut ped_addr = PedagogicalAuraState::default();
            ped_addr.complete_precondition("FastenerTorqued(bolt_A)");
            let addr_res = execute_portable_story_beat(
                &beat,
                zone,
                &entity_caps,
                close_observer,
                1.5,
                150.0,
                ObserverModality::Addressee,
                &mut ped_addr,
            );
            assert!(addr_res.proxemics.step_back_m > 0.7);
            assert!(addr_res.paused_for_observer);
            assert_eq!(addr_res.forked_branch, None);

            // 3. CoActor: missing precondition triggers diagnostic fallback; satisfied precondition forks
            let mut ped_co = PedagogicalAuraState::default();
            let co_diag = execute_portable_story_beat(
                &beat,
                zone,
                &entity_caps,
                close_observer,
                1.5,
                150.0,
                ObserverModality::CoActor,
                &mut ped_co,
            );
            assert_eq!(co_diag.diagnostic_fallback.as_deref(), Some("diag:WobblePreview"));
            assert_eq!(co_diag.forked_branch, None);

            ped_co.complete_precondition("FastenerTorqued(bolt_A)");
            let co_ok = execute_portable_story_beat(
                &beat,
                zone,
                &entity_caps,
                close_observer,
                1.5,
                150.0,
                ObserverModality::CoActor,
                &mut ped_co,
            );
            assert_eq!(co_ok.diagnostic_fallback, None);
            assert_eq!(co_ok.forked_branch.as_deref(), Some("branch:CommunityGrounds"));
            assert!(co_ok.paused_for_observer);
        }

        // Verify the two zones resolved to distinct terrain-anchored world coordinates
        let p_cotter = resolve_stage_mark_in_zone(&zone_cotter, &beat.stage_mark);
        let p_murray = resolve_stage_mark_in_zone(&zone_murray, &beat.stage_mark);
        assert!((p_cotter.y - 480.2).abs() < 1e-6);
        assert!((p_murray.y - 141.5).abs() < 1e-6);
        assert!((p_cotter.x - 10.0).abs() < 1e-6);
        assert!((p_murray.x - 12_054.0).abs() < 1e-6);
    }

    #[test]
    fn phase_f_attention_proxemics_boundaries_and_turn_taking_gaze() {
        let actor = WorldPos64::new(0.0, 0.0, 0.0);

        // Outside personal space -> 0.0 step back; > 200 ms -> no turn-taking gaze yet
        let far = solve_attention_and_proxemics(actor, WorldPos64::new(0.0, 0.0, 3.0), 1.5, 250.0);
        assert_eq!(far.step_back_m, 0.0);
        assert!(!far.cue_next_speaker_gaze);

        // Coincident observer -> clamped to max 1.5 m step back; exact 200 ms boundary -> cues gaze
        let coincident = solve_attention_and_proxemics(actor, actor, 3.0, GAZE_TURN_TAKING_LEAD_MS);
        assert_eq!(coincident.step_back_m, 1.5);
        assert!(coincident.cue_next_speaker_gaze);

        // 0.0 ms remaining -> phrase already finished, no lookahead cue
        let finished = solve_attention_and_proxemics(actor, WorldPos64::new(1.0, 0.0, 0.0), 1.5, 0.0);
        assert!(!finished.cue_next_speaker_gaze);
        assert!((finished.head_look_yaw_rad - std::f64::consts::FRAC_PI_2).abs() < 1e-6);

        // GhostWitness keeps actor's default yaw and does not yield personal space
        let ghost = solve_attention_and_proxemics_for_modality(
            actor,
            1.25,
            WorldPos64::new(0.2, 0.0, 0.2),
            1.5,
            120.0,
            ObserverModality::GhostWitness,
        );
        assert_eq!(ghost.step_back_m, 0.0);
        assert_eq!(ghost.head_look_yaw_rad, 1.25);
        assert!(ghost.cue_next_speaker_gaze);
    }

    #[test]
    fn phase_f_inspect_structure_instructional_ghost_and_chronotope_clocks() {
        let mut ped = PedagogicalAuraState::default();
        ped.set_instructional_ghost(true);
        assert!(ped.instructional_ghost_active);

        ped.trigger_inspect_structure(1.75, Some(1.25));
        assert_eq!(ped.explode_structure_factor_01, 1.0);
        assert_eq!(ped.cross_section_plane_y, Some(1.25));

        ped.trigger_inspect_structure(f64::NAN, Some(f64::INFINITY));
        assert_eq!(ped.explode_structure_factor_01, 0.0);
        assert_eq!(ped.cross_section_plane_y, None);

        ped.trigger_inspect_structure(0.6, Some(0.9));
        ped.exit_inspect_structure();
        assert_eq!(ped.explode_structure_factor_01, 0.0);
        assert_eq!(ped.cross_section_plane_y, None);

        ped.complete_precondition("ValveClosed");
        ped.complete_precondition("ValveClosed");
        assert_eq!(ped.completed_preconditions.len(), 1);

        let mut clocks = ChronotopeClocks {
            story_clock_s: 12.0,
            story_paused: true,
            diurnal_hour: 23.5,
            historical_epoch_year: 1820,
        };
        clocks.advance(10.0, 0.1);
        assert_eq!(clocks.story_clock_s, 12.0);
        assert!((clocks.diurnal_hour - 0.5).abs() < 1e-6);
        assert_eq!(clocks.historical_epoch_year, 1820);

        clocks.story_paused = false;
        clocks.advance(5.0, 0.0);
        assert_eq!(clocks.story_clock_s, 17.0);
    }
}
