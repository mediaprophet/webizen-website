//! Fiduciary safety supervisor, pre-GPU manifold gate, observer modality, and chronotope clocks.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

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
