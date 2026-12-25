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

mod pedagogy_civics;
mod safety_gate;
mod stage;

#[cfg(test)]
mod tests;

#[cfg(not(target_arch = "wasm32"))]
pub use pedagogy_civics::{
    execute_portable_story_beat, BifurcatedCounterRecord, CivicsCounterfactualComparison,
    CustodianshipModel, PedagogicalAuraState, PortableStoryBeat, StoryBeatExecutionResult,
};
pub use safety_gate::HostFiduciarySafetySupervisor;
#[cfg(not(target_arch = "wasm32"))]
pub use safety_gate::{
    evaluate_manifold_gate, ChronotopeClocks, EnforcementMode, EpistemicTrack,
    LocalObserverFiduciaryProfile, ManifoldClass, ManifoldGateDecision, ManifoldGateHeader,
    ObserverModality, SensorySafetyEnvelope, GAZE_TURN_TAKING_LEAD_MS, MAX_SAFE_PHOTOSENSITIVE_HZ,
    SAFE_EXIT_MAX_FADE_MS,
};
#[cfg(not(target_arch = "wasm32"))]
pub use stage::{
    resolve_stage_mark_in_zone, resolve_topological_stage_mark, shacl_role_matches,
    solve_attention_and_proxemics, solve_attention_and_proxemics_for_modality,
    ProxemicsAttentionPose, TerrainZoneContext, TopologicalStageMark,
};
