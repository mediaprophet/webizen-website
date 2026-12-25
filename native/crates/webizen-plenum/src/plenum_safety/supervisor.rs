//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Host Fiduciary Safety Supervisor and immutable `SafeExit` preemption.

use serde::{Deserialize, Serialize};

use super::{
    AcousticMixOutput, AcousticSplLimiter, DEFAULT_CALM_CLEARING_IRI, LuminanceFrameOutcome,
    ManifoldAdmissionDecision, ManifoldAdmissionRequest, ManifoldGatePolicy,
    PhotosensitiveEnvelope,
};

/// Immutable receipt emitted when `FiduciarySafetySupervisor::trigger_safe_exit` preempts a session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SafeExitReceipt {
    pub preempted_within_ms: u64,
    pub target_clearing: String,
    pub phases_revoked: Vec<String>,
    pub audio_fade_ms: u64,
    pub triggered_at_ms: u64,
}

/// Host Fiduciary Safety Supervisor operating strictly ABOVE `WorldEventBus` and `.vibe` scripts.
///
/// Owns epistemic manifold admission, photosensitive luminance clamping, acoustic SPL
/// limiting, and non-blockable `SafeExit` preemption.
#[derive(Clone, Debug)]
pub struct FiduciarySafetySupervisor {
    pub manifold_gate: ManifoldGatePolicy,
    pub photosensitive: PhotosensitiveEnvelope,
    pub acoustic: AcousticSplLimiter,
    pub default_calm_clearing: String,
    pub active_scene_target: String,
    pub active_story_phases: Vec<String>,
    pub safe_exit_active: bool,
    pub last_safe_exit_receipt: Option<SafeExitReceipt>,
}

impl Default for FiduciarySafetySupervisor {
    fn default() -> Self {
        Self {
            manifold_gate: ManifoldGatePolicy::default(),
            photosensitive: PhotosensitiveEnvelope::default(),
            acoustic: AcousticSplLimiter::default(),
            default_calm_clearing: DEFAULT_CALM_CLEARING_IRI.to_string(),
            active_scene_target: DEFAULT_CALM_CLEARING_IRI.to_string(),
            active_story_phases: Vec::new(),
            safe_exit_active: false,
            last_safe_exit_receipt: None,
        }
    }
}

impl FiduciarySafetySupervisor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_active_scene(&mut self, scene_iri: impl Into<String>) {
        self.active_scene_target = scene_iri.into();
        self.safe_exit_active = false;
        self.acoustic.clear_safe_exit_fade();
    }

    pub fn register_story_phase(&mut self, phase_id: impl Into<String>) {
        self.active_story_phases.push(phase_id.into());
    }

    pub fn evaluate_manifold_admission(
        &mut self,
        req: &ManifoldAdmissionRequest,
    ) -> ManifoldAdmissionDecision {
        self.manifold_gate.evaluate(req)
    }

    pub fn filter_luminance(
        &mut self,
        now_ms: u64,
        requested_luminance: f32,
    ) -> LuminanceFrameOutcome {
        self.photosensitive.evaluate_frame(now_ms, requested_luminance)
    }

    pub fn mix_audio(
        &mut self,
        now_ms: u64,
        ambient_dbfs: f32,
        narrator_dbfs: Option<f32>,
    ) -> AcousticMixOutput {
        self.acoustic.mix_frame(now_ms, ambient_dbfs, narrator_dbfs)
    }

    /// Immutable, zero-latency `SafeExit` preemption operating above `WorldEventBus`.
    ///
    /// Immediately revokes all active story phases, redirects the active scene target to
    /// `"wellfair:DefaultCalmClearing"`, starts the `400 ms` linear audio fade-to-silence
    /// ramp, and returns a `SafeExitReceipt` without waiting for `WorldEventBus` or `.vibe` scripts.
    pub fn trigger_safe_exit(&mut self, now_ms: u64) -> SafeExitReceipt {
        let phases_revoked = std::mem::take(&mut self.active_story_phases);
        self.active_scene_target = self.default_calm_clearing.clone();
        self.acoustic.begin_safe_exit_fade(now_ms);
        self.safe_exit_active = true;

        let receipt = SafeExitReceipt {
            preempted_within_ms: 0,
            target_clearing: self.default_calm_clearing.clone(),
            phases_revoked,
            audio_fade_ms: self.acoustic.safe_exit_fade_ms,
            triggered_at_ms: now_ms,
        };
        self.last_safe_exit_receipt = Some(receipt.clone());
        receipt
    }
}
