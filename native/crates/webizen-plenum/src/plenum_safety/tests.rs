//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Phase E fiduciary safety supervisor unit tests.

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
