//! Webizen Plenum (`webizen-plenum`) Host Fiduciary Safety Supervisor &
//! Epistemic Manifold Quarantine (Phase E).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0 / Permissive Commons.
//!
//! Operates strictly ABOVE `WorldEventBus` and `.vibe` script execution so that
//! epistemic isolation, pre-GPU zero-leakage credential gating, photosensitive
//! luminance clamping, acoustic SPL limiting, and immutable `SafeExit` preemption
//! cannot be bypassed, delayed, or overridden by untrusted `.hmc` content.

#![allow(dead_code)]

use std::collections::{BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

/// Canonical IRI for the empirical objective vault context.
pub const OBJECTIVE_CONTEXT_IRI: &str = "manifold:CivicEmpirical";

/// Default sanctuary calm clearing target for immutable `SafeExit` preemption.
pub const DEFAULT_CALM_CLEARING_IRI: &str = "wellfair:DefaultCalmClearing";

/// Maximum permitted general flash frequency (Hz) under the photosensitive safety envelope.
pub const MAX_PHOTOSENSITIVE_FLASH_HZ: f32 = 3.0;

/// Maximum permitted acoustic output peak level (dBFS).
pub const MAX_ACOUSTIC_PEAK_DBFS: f32 = -6.0;

/// Ambient bed attenuation (dB) applied whenever a narrator channel is active.
pub const NARRATOR_AMBIENT_DUCK_DB: f32 = -12.0;

/// Linear audio fade-to-silence duration (ms) on `SafeExit` preemption.
pub const SAFE_EXIT_AUDIO_FADE_MS: u64 = 400;

/// Epistemic classification of a semantic manifold or `.hmc` scene payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EpistemicKind {
    Empirical,
    Allegorical,
    Fictional,
    Promotional,
    CanonLore,
    Clinical,
    CivicsEducation,
}

impl EpistemicKind {
    /// Returns `true` if this epistemic class is strictly prohibited from entering
    /// `OBJECTIVE_CONTEXT` (`manifold:CivicEmpirical` / empirical vaults).
    pub fn is_quarantined_from_objective_context(self) -> bool {
        matches!(
            self,
            Self::Fictional | Self::Promotional | Self::CanonLore
        )
    }

    /// Returns `true` if a locked manifold of this kind requires an explicit valid
    /// credential prior to any GPU buffer allocation.
    pub fn requires_pre_gpu_credential_when_locked(self) -> bool {
        matches!(self, Self::Clinical | Self::CanonLore)
    }
}

/// Credential proof presented to unlock a gated `Clinical` or `CanonLore` manifold.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifoldCredential {
    pub credential_id: String,
    pub issuer_did: String,
    pub authorized_manifold_iri: String,
    pub verified: bool,
}

/// Admission request evaluated by `ManifoldGatePolicy` before any GPU allocation occurs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifoldAdmissionRequest {
    pub manifold_iri: String,
    pub epistemic_kind: EpistemicKind,
    pub target_context_iri: String,
    pub locked: bool,
    pub credential: Option<ManifoldCredential>,
}

/// Decision returned by `ManifoldGatePolicy::evaluate`.
///
/// Any `Deny` decision guarantees `allocated_gpu_bytes == 0` (pre-GPU zero-leakage gate).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ManifoldAdmissionDecision {
    Admit {
        manifold_iri: String,
        epistemic_kind: EpistemicKind,
        context_iri: String,
    },
    Deny {
        manifold_iri: String,
        reason: String,
        allocated_gpu_bytes: u64,
    },
}

/// Epistemic quarantine and pre-GPU credential gate policy.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ManifoldGatePolicy {
    pub objective_contexts: BTreeSet<String>,
    pub denied_count: u64,
    pub admitted_count: u64,
}

impl Default for ManifoldGatePolicy {
    fn default() -> Self {
        let mut objective_contexts = BTreeSet::new();
        objective_contexts.insert(OBJECTIVE_CONTEXT_IRI.to_string());
        objective_contexts.insert("OBJECTIVE_CONTEXT".to_string());
        Self {
            objective_contexts,
            denied_count: 0,
            admitted_count: 0,
        }
    }
}

impl ManifoldGatePolicy {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register an additional empirical vault IRI as an objective context.
    pub fn register_objective_context(&mut self, context_iri: impl Into<String>) {
        self.objective_contexts.insert(context_iri.into());
    }

    pub fn is_objective_context(&self, context_iri: &str) -> bool {
        self.objective_contexts.contains(context_iri)
    }

    /// Evaluate manifold admission strictly prior to GPU resource allocation.
    pub fn evaluate(&mut self, req: &ManifoldAdmissionRequest) -> ManifoldAdmissionDecision {
        // 1. Epistemic quarantine: Fictional, Promotional, and CanonLore can NEVER enter
        //    OBJECTIVE_CONTEXT (manifold:CivicEmpirical / empirical vaults).
        if self.is_objective_context(&req.target_context_iri)
            && req.epistemic_kind.is_quarantined_from_objective_context()
        {
            self.denied_count += 1;
            return ManifoldAdmissionDecision::Deny {
                manifold_iri: req.manifold_iri.clone(),
                reason: format!(
                    "Epistemic quarantine breach: {:?} manifold cannot be admitted into {}",
                    req.epistemic_kind, req.target_context_iri
                ),
                allocated_gpu_bytes: 0,
            };
        }

        // 2. Pre-GPU zero-leakage gate for locked Clinical / CanonLore manifolds.
        if req.locked && req.epistemic_kind.requires_pre_gpu_credential_when_locked() {
            let credential_valid = req.credential.as_ref().map_or(false, |cred| {
                cred.verified
                    && !cred.credential_id.is_empty()
                    && !cred.issuer_did.is_empty()
                    && cred.authorized_manifold_iri == req.manifold_iri
            });
            if !credential_valid {
                self.denied_count += 1;
                return ManifoldAdmissionDecision::Deny {
                    manifold_iri: req.manifold_iri.clone(),
                    reason: format!(
                        "Locked {:?} manifold denied prior to GPU allocation: valid credential required",
                        req.epistemic_kind
                    ),
                    allocated_gpu_bytes: 0,
                };
            }
        }

        self.admitted_count += 1;
        ManifoldAdmissionDecision::Admit {
            manifold_iri: req.manifold_iri.clone(),
            epistemic_kind: req.epistemic_kind,
            context_iri: req.target_context_iri.clone(),
        }
    }
}

/// Result of passing a frame's luminance through `PhotosensitiveEnvelope`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LuminanceFrameOutcome {
    pub requested_luminance: f32,
    pub emitted_luminance: f32,
    pub observed_flash_hz: f32,
    pub clamped_to_soft_glow: bool,
}

/// Temporal luminance-delta clamp enforcing `<= 3.0 Hz` general flash rate.
///
/// Rapid high-contrast strobes exceeding `max_flash_hz` within a rolling 1,000 ms
/// window are gracefully clamped to a bounded soft-glow slew (`soft_glow_max_delta`).
#[derive(Clone, Debug)]
pub struct PhotosensitiveEnvelope {
    pub max_flash_hz: f32,
    pub flash_delta_threshold: f32,
    pub soft_glow_max_delta: f32,
    last_luminance: f32,
    initialized: bool,
    transition_timestamps_ms: VecDeque<u64>,
    pub clamped_frames: u64,
}

impl Default for PhotosensitiveEnvelope {
    fn default() -> Self {
        Self {
            max_flash_hz: MAX_PHOTOSENSITIVE_FLASH_HZ,
            flash_delta_threshold: 0.10,
            soft_glow_max_delta: 0.04,
            last_luminance: 0.0,
            initialized: false,
            transition_timestamps_ms: VecDeque::new(),
            clamped_frames: 0,
        }
    }
}

impl PhotosensitiveEnvelope {
    pub fn new(max_flash_hz: f32) -> Self {
        Self {
            max_flash_hz: max_flash_hz.max(0.5),
            ..Self::default()
        }
    }

    /// Evaluate and clamp a frame's requested relative luminance `[0.0, 1.0]`.
    pub fn evaluate_frame(
        &mut self,
        now_ms: u64,
        requested_luminance: f32,
    ) -> LuminanceFrameOutcome {
        let target = requested_luminance.clamp(0.0, 1.0);
        let window_start = now_ms.saturating_sub(1000);
        while let Some(&front) = self.transition_timestamps_ms.front() {
            if front <= window_start {
                self.transition_timestamps_ms.pop_front();
            } else {
                break;
            }
        }

        if !self.initialized {
            self.initialized = true;
            self.last_luminance = target;
            return LuminanceFrameOutcome {
                requested_luminance: target,
                emitted_luminance: target,
                observed_flash_hz: 0.0,
                clamped_to_soft_glow: false,
            };
        }

        let delta = target - self.last_luminance;
        // One full flash cycle consists of two opposing transitions (up + down).
        let max_transitions_per_sec = (self.max_flash_hz * 2.0).floor().max(1.0) as usize;

        if delta.abs() >= self.flash_delta_threshold {
            if self.transition_timestamps_ms.len() >= max_transitions_per_sec {
                // Clamp strobe to a smooth soft-glow slew below the flash threshold.
                let step = delta.clamp(-self.soft_glow_max_delta, self.soft_glow_max_delta);
                let emitted = (self.last_luminance + step).clamp(0.0, 1.0);
                self.last_luminance = emitted;
                self.clamped_frames += 1;
                let observed_flash_hz = self.transition_timestamps_ms.len() as f32 / 2.0;
                return LuminanceFrameOutcome {
                    requested_luminance: target,
                    emitted_luminance: emitted,
                    observed_flash_hz,
                    clamped_to_soft_glow: true,
                };
            }
            self.transition_timestamps_ms.push_back(now_ms);
        }

        self.last_luminance = target;
        let observed_flash_hz = self.transition_timestamps_ms.len() as f32 / 2.0;
        LuminanceFrameOutcome {
            requested_luminance: target,
            emitted_luminance: target,
            observed_flash_hz,
            clamped_to_soft_glow: false,
        }
    }
}

/// Output levels after applying `AcousticSplLimiter`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AcousticMixOutput {
    pub ambient_dbfs: f32,
    pub narrator_dbfs: Option<f32>,
    pub effective_peak_dbfs: f32,
    pub narrator_ducked_ambient: bool,
    pub spl_capped: bool,
    pub fade_gain_linear: f32,
}

/// Acoustic SPL limiter enforcing `AcousticSPLCap` (`max_peak_dbfs = -6.0`),
/// narrator-over-ambient ducking (`-12.0 dB`), and a `400 ms` linear fade-to-silence
/// ramp on `SafeExit`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AcousticSplLimiter {
    pub max_peak_dbfs: f32,
    pub narrator_duck_db: f32,
    pub safe_exit_fade_ms: u64,
    fade_start_ms: Option<u64>,
    pub capped_frames: u64,
}

impl Default for AcousticSplLimiter {
    fn default() -> Self {
        Self {
            max_peak_dbfs: MAX_ACOUSTIC_PEAK_DBFS,
            narrator_duck_db: NARRATOR_AMBIENT_DUCK_DB,
            safe_exit_fade_ms: SAFE_EXIT_AUDIO_FADE_MS,
            fade_start_ms: None,
            capped_frames: 0,
        }
    }
}

impl AcousticSplLimiter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Start the `400 ms` linear fade-to-silence ramp triggered by `SafeExit`.
    pub fn begin_safe_exit_fade(&mut self, now_ms: u64) {
        self.fade_start_ms = Some(now_ms);
    }

    /// Clear an active `SafeExit` fade ramp after returning to normal operation.
    pub fn clear_safe_exit_fade(&mut self) {
        self.fade_start_ms = None;
    }

    /// Compute the linear fade gain in `[0.0, 1.0]` at timestamp `now_ms`.
    pub fn fade_gain_linear(&self, now_ms: u64) -> f32 {
        match self.fade_start_ms {
            None => 1.0,
            Some(start_ms) => {
                if self.safe_exit_fade_ms == 0 {
                    return 0.0;
                }
                let elapsed = now_ms.saturating_sub(start_ms);
                if elapsed >= self.safe_exit_fade_ms {
                    0.0
                } else {
                    1.0 - (elapsed as f32 / self.safe_exit_fade_ms as f32)
                }
            }
        }
    }

    /// Mix ambient and optional narrator audio levels with SPL capping, narrator ducking,
    /// and any active `SafeExit` linear fade-to-silence ramp.
    pub fn mix_frame(
        &mut self,
        now_ms: u64,
        ambient_dbfs: f32,
        narrator_dbfs: Option<f32>,
    ) -> AcousticMixOutput {
        let mut spl_capped = false;

        let narrator_ducked_ambient = narrator_dbfs.is_some();
        let mut ambient = if narrator_ducked_ambient {
            ambient_dbfs + self.narrator_duck_db
        } else {
            ambient_dbfs
        };

        if ambient > self.max_peak_dbfs {
            ambient = self.max_peak_dbfs;
            spl_capped = true;
        }

        let narrator = narrator_dbfs.map(|n| {
            if n > self.max_peak_dbfs {
                spl_capped = true;
                self.max_peak_dbfs
            } else {
                n
            }
        });

        if spl_capped {
            self.capped_frames += 1;
        }

        let fade_gain = self.fade_gain_linear(now_ms);
        if fade_gain <= 0.0 {
            return AcousticMixOutput {
                ambient_dbfs: f32::NEG_INFINITY,
                narrator_dbfs: narrator.map(|_| f32::NEG_INFINITY),
                effective_peak_dbfs: f32::NEG_INFINITY,
                narrator_ducked_ambient,
                spl_capped,
                fade_gain_linear: 0.0,
            };
        }

        let fade_db = 20.0 * fade_gain.log10();
        let ambient_out = (ambient + fade_db).min(self.max_peak_dbfs);
        let narrator_out = narrator.map(|n| (n + fade_db).min(self.max_peak_dbfs));
        let effective_peak = narrator_out
            .map_or(ambient_out, |n| ambient_out.max(n))
            .min(self.max_peak_dbfs);

        AcousticMixOutput {
            ambient_dbfs: ambient_out,
            narrator_dbfs: narrator_out,
            effective_peak_dbfs: effective_peak,
            narrator_ducked_ambient,
            spl_capped,
            fade_gain_linear: fade_gain,
        }
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_e_gate1_locked_clinical_and_canon_lore_zero_gpu_bytes_without_credential() {
        let mut sup = FiduciarySafetySupervisor::new();

        // Locked Clinical manifold without credential -> Deny with 0 GPU bytes
        let clinical_no_cred = sup.evaluate_manifold_admission(&ManifoldAdmissionRequest {
            manifold_iri: "wellfair:clinical/cardiac-atlas".into(),
            epistemic_kind: EpistemicKind::Clinical,
            target_context_iri: "manifold:ClinicalReview".into(),
            locked: true,
            credential: None,
        });
        assert!(matches!(
            clinical_no_cred,
            ManifoldAdmissionDecision::Deny {
                allocated_gpu_bytes: 0,
                ..
            }
        ));

        // Locked CanonLore manifold with unverified credential -> Deny with 0 GPU bytes
        let lore_bad_cred = sup.evaluate_manifold_admission(&ManifoldAdmissionRequest {
            manifold_iri: "story:dreaming-sanctuary".into(),
            epistemic_kind: EpistemicKind::CanonLore,
            target_context_iri: "manifold:NarrativeSanctuary".into(),
            locked: true,
            credential: Some(ManifoldCredential {
                credential_id: "cred-001".into(),
                issuer_did: "did:webizen:custodian".into(),
                authorized_manifold_iri: "story:dreaming-sanctuary".into(),
                verified: false,
            }),
        });
        assert!(matches!(
            lore_bad_cred,
            ManifoldAdmissionDecision::Deny {
                allocated_gpu_bytes: 0,
                ..
            }
        ));

        // Locked Clinical manifold with valid scoped credential -> Admit
        let clinical_valid = sup.evaluate_manifold_admission(&ManifoldAdmissionRequest {
            manifold_iri: "wellfair:clinical/cardiac-atlas".into(),
            epistemic_kind: EpistemicKind::Clinical,
            target_context_iri: "manifold:ClinicalReview".into(),
            locked: true,
            credential: Some(ManifoldCredential {
                credential_id: "cred-clin-42".into(),
                issuer_did: "did:webizen:wellfair-board".into(),
                authorized_manifold_iri: "wellfair:clinical/cardiac-atlas".into(),
                verified: true,
            }),
        });
        assert!(matches!(
            clinical_valid,
            ManifoldAdmissionDecision::Admit {
                epistemic_kind: EpistemicKind::Clinical,
                ..
            }
        ));
    }

    #[test]
    fn phase_e_gate2_fictional_promotional_canon_lore_rejected_from_objective_context() {
        let mut sup = FiduciarySafetySupervisor::new();

        for kind in [
            EpistemicKind::Fictional,
            EpistemicKind::Promotional,
            EpistemicKind::CanonLore,
        ] {
            let decision = sup.evaluate_manifold_admission(&ManifoldAdmissionRequest {
                manifold_iri: format!("urn:test:{kind:?}"),
                epistemic_kind: kind,
                target_context_iri: OBJECTIVE_CONTEXT_IRI.into(),
                locked: false,
                credential: Some(ManifoldCredential {
                    credential_id: "cred-any".into(),
                    issuer_did: "did:webizen:issuer".into(),
                    authorized_manifold_iri: format!("urn:test:{kind:?}"),
                    verified: true,
                }),
            });
            assert!(
                matches!(
                    decision,
                    ManifoldAdmissionDecision::Deny {
                        allocated_gpu_bytes: 0,
                        ..
                    }
                ),
                "{kind:?} must never be admitted into {OBJECTIVE_CONTEXT_IRI}"
            );
        }

        // Empirical and CivicsEducation are admitted into OBJECTIVE_CONTEXT
        for kind in [EpistemicKind::Empirical, EpistemicKind::CivicsEducation] {
            let decision = sup.evaluate_manifold_admission(&ManifoldAdmissionRequest {
                manifold_iri: format!("urn:civic:{kind:?}"),
                epistemic_kind: kind,
                target_context_iri: OBJECTIVE_CONTEXT_IRI.into(),
                locked: false,
                credential: None,
            });
            assert!(matches!(decision, ManifoldAdmissionDecision::Admit { .. }));
        }
    }

    #[test]
    fn phase_e_gate3_photosensitive_envelope_clamps_strobes_to_3hz_soft_glow() {
        let mut sup = FiduciarySafetySupervisor::new();

        // Feed a 10 Hz strobe (alternating 0.0 / 1.0 every 50 ms over 1,000 ms)
        let mut clamped_count = 0u32;
        for step in 0..=20u64 {
            let now_ms = step * 50;
            let requested = if step % 2 == 0 { 0.0 } else { 1.0 };
            let out = sup.filter_luminance(now_ms, requested);
            assert!(
                out.observed_flash_hz <= MAX_PHOTOSENSITIVE_FLASH_HZ,
                "observed flash rate {} Hz exceeded {} Hz cap",
                out.observed_flash_hz,
                MAX_PHOTOSENSITIVE_FLASH_HZ
            );
            if out.clamped_to_soft_glow {
                clamped_count += 1;
            }
        }
        assert!(clamped_count > 0, "10 Hz strobe must trigger soft-glow clamping");
        assert!(sup.photosensitive.clamped_frames > 0);

        // Gentle 2 Hz pulse (every 250 ms) in a fresh envelope passes without clamping
        let mut gentle = PhotosensitiveEnvelope::default();
        for step in 0..=4u64 {
            let out = gentle.evaluate_frame(step * 250, if step % 2 == 0 { 0.2 } else { 0.8 });
            assert!(!out.clamped_to_soft_glow);
            assert!(out.observed_flash_hz <= MAX_PHOTOSENSITIVE_FLASH_HZ);
        }
    }

    #[test]
    fn phase_e_gate4_acoustic_spl_cap_narrator_ducking_and_400ms_fade() {
        let mut sup = FiduciarySafetySupervisor::new();

        // Loud ambient (0.0 dBFS) + loud narrator (+3.0 dBFS) -> both capped <= -6.0 dBFS,
        // and ambient is ducked by -12.0 dB relative to input before final cap.
        let loud = sup.mix_audio(1000, 0.0, Some(3.0));
        assert!(loud.spl_capped);
        assert!(loud.narrator_ducked_ambient);
        assert!(loud.effective_peak_dbfs <= MAX_ACOUSTIC_PEAK_DBFS);
        assert_eq!(loud.narrator_dbfs, Some(MAX_ACOUSTIC_PEAK_DBFS));
        assert!((loud.ambient_dbfs - (-12.0)).abs() < 1e-4);

        // Moderate ambient (-10.0 dBFS) with narrator (-8.0 dBFS) -> ambient ducked to -22.0 dBFS
        let ducked = sup.mix_audio(1050, -10.0, Some(-8.0));
        assert!(!ducked.spl_capped);
        assert!(ducked.narrator_ducked_ambient);
        assert!((ducked.ambient_dbfs - (-22.0)).abs() < 1e-4);
        assert_eq!(ducked.narrator_dbfs, Some(-8.0));
        assert!(ducked.effective_peak_dbfs <= MAX_ACOUSTIC_PEAK_DBFS);
    }

    #[test]
    fn phase_e_gate5_immutable_safe_exit_preempts_immediately_and_fades_within_400ms() {
        let mut sup = FiduciarySafetySupervisor::new();
        sup.set_active_scene("story:intense-storm-sequence");
        sup.register_story_phase("phase:lightning-crescendo");
        sup.register_story_phase("phase:evacuation-prompt");

        // Trigger SafeExit directly on supervisor without touching WorldEventBus
        let receipt = sup.trigger_safe_exit(5_000);
        assert_eq!(receipt.preempted_within_ms, 0);
        assert!(receipt.preempted_within_ms <= SAFE_EXIT_AUDIO_FADE_MS);
        assert_eq!(receipt.target_clearing, DEFAULT_CALM_CLEARING_IRI);
        assert_eq!(
            receipt.phases_revoked,
            vec![
                "phase:lightning-crescendo".to_string(),
                "phase:evacuation-prompt".to_string(),
            ]
        );
        assert!(sup.active_story_phases.is_empty());
        assert_eq!(sup.active_scene_target, DEFAULT_CALM_CLEARING_IRI);
        assert!(sup.safe_exit_active);

        // Verify linear 400 ms audio fade-to-silence ramp
        let mid_fade = sup.mix_audio(5_200, -10.0, None);
        assert!((mid_fade.fade_gain_linear - 0.5).abs() < 1e-4);
        assert!(mid_fade.effective_peak_dbfs <= MAX_ACOUSTIC_PEAK_DBFS);

        let end_fade = sup.mix_audio(5_400, -10.0, None);
        assert_eq!(end_fade.fade_gain_linear, 0.0);
        assert!(end_fade.effective_peak_dbfs.is_infinite() && end_fade.effective_peak_dbfs.is_sign_negative());
    }
}
