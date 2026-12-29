// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for the 6-level render policy cascade, version-skew rules, and TDR quarantine.

use super::super::anvil_output_guard::AnvilHostProfile;
use super::{
    resolve_cartridge_version, resolve_policy_stack, ObserverLensMode, PaletteLockMode,
    PolicyDecisionKind, PolicyField, PolicyLevel, PolicyPatch, PolicyRejectReason, SandboxCaps,
    ScopedPolicyRequest, TdrFaultReason, TdrQuarantineRegistry, TonemapMode, VersionSkewAction,
    DEFAULT_MAX_LUT_DIM, DEFAULT_TDR_FAULT_WINDOW_MS, DEFAULT_TDR_QUARANTINE_DURATION_MS,
    MAX_TDR_REGISTRY_ENTRIES, OUT05_MAX_FLASH_HZ, REDUCED_MOTION_MAX_STROBE_HZ,
};

#[test]
fn six_level_precedence_orders_higher_over_lower() {
    let caps = SandboxCaps::for_host_profile(AnvilHostProfile::H4DesktopDiscrete);
    let requests = vec![
        ScopedPolicyRequest::new(
            PolicyLevel::AssetCartridgeScope,
            60,
            "asset",
            PolicyPatch {
                local_wetness: Some(0.9),
                local_turgor: Some(0.4),
                emissive_role_request: Some("appearance_only".into()),
                ..Default::default()
            },
        ),
        ScopedPolicyRequest::new(
            PolicyLevel::LocalZoneWeatherEvent,
            50,
            "zone",
            PolicyPatch {
                global_fog_density: Some(0.08),
                local_wetness: Some(0.35),
                ..Default::default()
            },
        ),
        ScopedPolicyRequest::new(
            PolicyLevel::RealmGlobalLookSheet,
            40,
            "realm",
            PolicyPatch {
                global_sun_elevation_deg: Some(22.0),
                global_fog_density: Some(0.01),
                global_tonemap_mode: Some(TonemapMode::AcesFilmic),
                ..Default::default()
            },
        ),
        ScopedPolicyRequest::new(
            PolicyLevel::HostShellPlayerPolicy,
            30,
            "host",
            PolicyPatch {
                lut_dim: Some(17),
                scatter_instances: Some(10_000),
                ..Default::default()
            },
        ),
        ScopedPolicyRequest::new(
            PolicyLevel::UserObserverLensOverride,
            20,
            "user",
            PolicyPatch {
                observer_lens_mode: Some(ObserverLensMode::HighContrastAccessible),
                ..Default::default()
            },
        ),
        ScopedPolicyRequest::new(
            PolicyLevel::HumanSafetyAndEpistemicFloor,
            10,
            "safety",
            PolicyPatch {
                out05_max_flash_hz: Some(2.5),
                cvd_palette_lock: Some(PaletteLockMode::OkabeIto),
                ..Default::default()
            },
        ),
    ];

    let resolved = resolve_policy_stack(&requests, &caps);
    assert!(resolved.is_safety_compliant());
    assert_eq!(resolved.out05_max_flash_hz, 2.5);
    assert_eq!(resolved.cvd_palette_lock, PaletteLockMode::OkabeIto);
    assert_eq!(resolved.observer_lens_mode, ObserverLensMode::HighContrastAccessible);
    assert_eq!(resolved.lut_dim, 17);
    assert_eq!(resolved.scatter_instances, 10_000);
    assert_eq!(resolved.global_sun_elevation_deg, 22.0);
    assert_eq!(resolved.global_fog_density, 0.01);
    assert_eq!(resolved.global_tonemap_mode, TonemapMode::AcesFilmic);
    assert_eq!(resolved.local_wetness, 0.35);
    assert_eq!(resolved.local_turgor, 0.4);
    assert_eq!(resolved.emissive_role_request.as_deref(), Some("appearance_only"));
    assert!(resolved.has_decision(
        PolicyField::GlobalFogDensity,
        PolicyRejectReason::LowerPrecedenceOverridden
    ));
    assert!(resolved.has_decision(
        PolicyField::LocalWetness,
        PolicyRejectReason::LowerPrecedenceOverridden
    ));
}

#[test]
fn asset_scope_cannot_hijack_global_realm_or_lut_or_safety() {
    let caps = SandboxCaps::default();
    let requests = vec![ScopedPolicyRequest::new(
        PolicyLevel::AssetCartridgeScope,
        99,
        "rogue-asset",
        PolicyPatch {
            observer_lens_mode: Some(ObserverLensMode::ScientificNeutral),
            scientific_neutral_tonemap: Some(true),
            disable_artistic_lens_imperfections: Some(true),
            tdr_quarantined: Some(true),
            origin_vram_bytes: Some(1024),
            scatter_instances: Some(10),
            emissive_lights: Some(2),
            global_sun_elevation_deg: Some(85.0),
            global_sky_turbidity: Some(15.0),
            global_fog_density: Some(0.9),
            global_exposure_ev: Some(8.0),
            global_lut_enabled: Some(false),
            global_tonemap_mode: Some(TonemapMode::ReinhardExtended),
            lut_dim: Some(16),
            quality_profile: Some(AnvilHostProfile::H5WorkstationUltra),
            sanctuary_vis_only_gate: Some(false),
            out05_max_flash_hz: Some(20.0),
            prefers_reduced_motion: Some(true),
            cvd_palette_lock: Some(PaletteLockMode::OkabeIto),
            local_char_amount: Some(0.75),
            ..Default::default()
        },
    )];

    let resolved = resolve_policy_stack(&requests, &caps);
    assert_eq!(resolved.observer_lens_mode, ObserverLensMode::NaturalPhotometric);
    assert!(!resolved.scientific_neutral_tonemap && !resolved.disable_artistic_lens_imperfections);
    assert!(!resolved.tdr_quarantined);
    assert_eq!(resolved.origin_vram_bytes, caps.max_origin_vram_bytes);
    assert_eq!(resolved.scatter_instances, caps.max_scatter_instances);
    assert_eq!(resolved.emissive_lights, caps.max_emissive_lights);
    assert_eq!(resolved.global_sun_elevation_deg, 38.0);
    assert_eq!(resolved.global_exposure_ev, 0.0);
    assert!(resolved.global_lut_enabled && resolved.sanctuary_vis_only_gate);
    assert_eq!(resolved.global_tonemap_mode, TonemapMode::Agx);
    assert_eq!(resolved.quality_profile, caps.host_profile);
    assert_eq!(resolved.out05_max_flash_hz, OUT05_MAX_FLASH_HZ);
    assert!(!resolved.prefers_reduced_motion && resolved.cvd_palette_lock == PaletteLockMode::None);
    assert_eq!(resolved.local_char_amount, 0.75);

    for field in [
        PolicyField::ObserverLensMode, PolicyField::ScientificNeutralTonemap,
        PolicyField::DisableArtisticLensImperfections, PolicyField::TdrQuarantined,
        PolicyField::OriginVramBytes, PolicyField::ScatterInstances, PolicyField::EmissiveLights,
        PolicyField::GlobalSunState, PolicyField::GlobalSkyState, PolicyField::GlobalFogDensity,
        PolicyField::GlobalExposureEv, PolicyField::GlobalLutEnabled, PolicyField::GlobalTonemapMode,
        PolicyField::LutDim, PolicyField::QualityProfile, PolicyField::Out05MaxFlashHz,
        PolicyField::PrefersReducedMotion, PolicyField::CvdPaletteLock, PolicyField::SanctuaryVisOnlyGate,
    ] {
        assert!(resolved.has_decision(field, PolicyRejectReason::AssetScopeGlobalMutationForbidden), "missing rejection for {field:?}");
    }
}

#[test]
fn out05_and_reduced_motion_are_unoverridable() {
    let caps = SandboxCaps::default();
    let requests = vec![
        ScopedPolicyRequest::new(
            PolicyLevel::HumanSafetyAndEpistemicFloor,
            1,
            "user-safety",
            PolicyPatch {
                prefers_reduced_motion: Some(true),
                cvd_palette_lock: Some(PaletteLockMode::OkabeIto),
                out05_max_flash_hz: Some(2.95),
                ..Default::default()
            },
        ),
        ScopedPolicyRequest::new(
            PolicyLevel::RealmGlobalLookSheet,
            4,
            "realm",
            PolicyPatch {
                prefers_reduced_motion: Some(false),
                cvd_palette_lock: Some(PaletteLockMode::None),
                out05_max_flash_hz: Some(12.0),
                emissive_strobe_hz: Some(12.0),
                motion_blur_strength: Some(0.8),
                camera_shake_strength: Some(0.6),
                ..Default::default()
            },
        ),
    ];

    let resolved = resolve_policy_stack(&requests, &caps);
    assert!(resolved.is_safety_compliant());
    assert!(resolved.prefers_reduced_motion);
    assert_eq!(resolved.cvd_palette_lock, PaletteLockMode::OkabeIto);
    assert_eq!(resolved.out05_max_flash_hz, OUT05_MAX_FLASH_HZ);
    assert_eq!(resolved.emissive_strobe_hz, REDUCED_MOTION_MAX_STROBE_HZ);
    assert_eq!(resolved.motion_blur_strength, 0.0);
    assert_eq!(resolved.camera_shake_strength, 0.0);
    assert!(resolved.has_decision(
        PolicyField::PrefersReducedMotion,
        PolicyRejectReason::SafetyFloorUnoverridable
    ));
    assert!(resolved.has_decision(
        PolicyField::CvdPaletteLock,
        PolicyRejectReason::SafetyFloorUnoverridable
    ));
}

#[test]
fn sandbox_caps_clamp_lut_64_to_33_and_reject_non_finite_and_lock_tdr() {
    let mut caps = SandboxCaps::for_host_profile(AnvilHostProfile::H3DesktopIntegrated);
    caps.max_lut_dim = 64; // Must still be hard-capped to 33^3.
    caps.tdr_quarantined = true;

    let requests = vec![
        ScopedPolicyRequest::new(
            PolicyLevel::HostShellPlayerPolicy,
            3,
            "host-over-cap",
            PolicyPatch {
                lut_dim: Some(64),
                origin_vram_bytes: Some(u64::MAX),
                scatter_instances: Some(9_999_999),
                emissive_lights: Some(999),
                tdr_quarantined: Some(false),
                ..Default::default()
            },
        ),
        ScopedPolicyRequest::new(
            PolicyLevel::LocalZoneWeatherEvent,
            5,
            "nan-weather",
            PolicyPatch {
                global_fog_density: Some(f32::NAN),
                local_wetness: Some(f32::INFINITY),
                ..Default::default()
            },
        ),
        ScopedPolicyRequest::new(
            PolicyLevel::UserObserverLensOverride,
            2,
            "scientific-lens",
            PolicyPatch {
                observer_lens_mode: Some(ObserverLensMode::ScientificNeutral),
                ..Default::default()
            },
        ),
        ScopedPolicyRequest::new(
            PolicyLevel::RealmGlobalLookSheet,
            4,
            "realm-blur",
            PolicyPatch {
                motion_blur_strength: Some(0.5),
                ..Default::default()
            },
        ),
    ];

    let resolved = resolve_policy_stack(&requests, &caps);
    assert_eq!(resolved.lut_dim, DEFAULT_MAX_LUT_DIM);
    assert_eq!(resolved.origin_vram_bytes, caps.max_origin_vram_bytes);
    assert_eq!(resolved.scatter_instances, caps.max_scatter_instances);
    assert_eq!(resolved.emissive_lights, caps.max_emissive_lights);
    assert!(resolved.tdr_quarantined);
    assert_eq!(resolved.global_tonemap_mode, TonemapMode::KhronosPbrNeutral);
    assert!(resolved.disable_artistic_lens_imperfections);
    assert_eq!(resolved.motion_blur_strength, 0.0);
    assert!(resolved.has_decision(PolicyField::LutDim, PolicyRejectReason::SandboxCapExceeded));
    assert!(resolved.has_decision(
        PolicyField::TdrQuarantined,
        PolicyRejectReason::TdrQuarantineLocked
    ));
    assert!(resolved.has_decision(
        PolicyField::GlobalFogDensity,
        PolicyRejectReason::InvalidNonFiniteValue
    ));
    assert!(resolved.has_decision(
        PolicyField::MotionBlurStrength,
        PolicyRejectReason::ScientificLensDisablesArtisticOptics
    ));
}

#[test]
fn version_skew_loads_native_auto_migrates_older_and_falls_back_for_newer() {
    let same = resolve_cartridge_version((2, 1, 0), (2, 1, 9));
    assert_eq!(same, VersionSkewAction::LoadNative);
    assert!(same.preserves_layer1_truth());

    let older = resolve_cartridge_version((2, 1, 0), (0, 1, 0));
    assert!(older.preserves_layer1_truth());
    match older {
        VersionSkewAction::AutoMigrate { from, to, steps } => {
            assert_eq!(from, (0, 1, 0));
            assert_eq!(to, (2, 1, 0));
            let ids: Vec<&str> = steps.iter().map(|s| s.rule_id.as_str()).collect();
            assert!(ids.contains(&"mat4_to_mat5"));
            assert!(ids.contains(&"v1_emissive_unitless_to_appearance_only"));
            assert!(ids.contains(&"mat5_to_mat6"));
        }
        other => panic!("expected AutoMigrate, got {other:?}"),
    }

    let newer_minor = resolve_cartridge_version((2, 1, 0), (2, 4, 0));
    assert!(newer_minor.preserves_layer1_truth());
    match newer_minor {
        VersionSkewAction::FallbackLayer1StaticTruth {
            reason,
            unsupported_features_disabled,
        } => {
            assert!(!reason.is_empty());
            assert!(unsupported_features_disabled.contains(&"post_optics_overrides".to_string()));
        }
        other => panic!("expected FallbackLayer1StaticTruth, got {other:?}"),
    }

    let newer_major = resolve_cartridge_version((2, 1, 0), (3, 0, 0));
    assert!(newer_major.preserves_layer1_truth());
    match newer_major {
        VersionSkewAction::FallbackLayer1StaticTruth {
            unsupported_features_disabled,
            ..
        } => {
            assert!(unsupported_features_disabled.contains(&"custom_graph_programs".to_string()));
        }
        other => panic!("expected FallbackLayer1StaticTruth, got {other:?}"),
    }
}

#[test]
fn tdr_quarantine_handles_device_lost_threshold_recovery_and_bounded_eviction() {
    let mut reg = TdrQuarantineRegistry::new();
    let hash_a = [0xAAu8; 32];
    let hash_b = [0xBBu8; 32];

    // Single DeviceLost quarantines immediately.
    assert!(reg.record_fault(hash_a, 1, TdrFaultReason::DeviceLost, 1_000));
    assert!(reg.is_quarantined(&hash_a, 1_000));
    assert!(reg.is_quarantined(&hash_a, 1_000 + DEFAULT_TDR_QUARANTINE_DURATION_MS - 1));

    // Active quarantine cannot be cleared by record_success.
    reg.record_success(&hash_a, 2_000);
    assert!(reg.is_quarantined(&hash_a, 2_000));

    // After expiry, quarantine lifts and record_success clears tracking.
    let expired = 1_000 + DEFAULT_TDR_QUARANTINE_DURATION_MS;
    assert!(!reg.is_quarantined(&hash_a, expired));
    reg.record_success(&hash_a, expired);
    assert!(reg.entry(&hash_a).is_none());

    // Two non-DeviceLost faults within window quarantine; outside window resets.
    assert!(!reg.record_fault(hash_b, 2, TdrFaultReason::CompileTimeout, 10_000));
    let after_window = 10_000 + DEFAULT_TDR_FAULT_WINDOW_MS + 1;
    assert!(!reg.record_fault(hash_b, 2, TdrFaultReason::BudgetExceeded, after_window));
    assert!(reg.record_fault(hash_b, 2, TdrFaultReason::OutOfBoundsValidation, after_window + 500));
    assert!(reg.is_quarantined(&hash_b, after_window + 500));

    assert_eq!(reg.clear_origin(2), 1);
    assert!(reg.is_empty());

    // Bounded ring size <= 256 evicts oldest entries.
    for i in 0u32..300 {
        let mut h = [0u8; 32];
        h[..4].copy_from_slice(&i.to_le_bytes());
        let _ = reg.record_fault(h, 7, TdrFaultReason::CompileTimeout, 1_000 + u64::from(i));
    }
    assert_eq!(reg.len(), MAX_TDR_REGISTRY_ENTRIES);
    let evicted = [0u8; 32];
    assert!(reg.entry(&evicted).is_none());
    let mut newest = [0u8; 32];
    newest[..4].copy_from_slice(&299u32.to_le_bytes());
    assert!(reg.entry(&newest).is_some());
}

#[test]
fn level1_safety_precedence_lut_audit_strobe_and_emissive_role_validation() {
    let caps = SandboxCaps::for_host_profile(AnvilHostProfile::H3DesktopIntegrated);
    let requests = vec![
        ScopedPolicyRequest::new(PolicyLevel::HumanSafetyAndEpistemicFloor, 1, "l1", PolicyPatch {
            out05_max_flash_hz: Some(2.5), prefers_reduced_motion: Some(false),
            cvd_palette_lock: Some(PaletteLockMode::None), sanctuary_vis_only_gate: Some(false),
            ..Default::default()
        }),
        ScopedPolicyRequest::new(PolicyLevel::HostShellPlayerPolicy, 3, "host", PolicyPatch {
            out05_max_flash_hz: Some(1.5), prefers_reduced_motion: Some(true),
            cvd_palette_lock: Some(PaletteLockMode::OkabeIto), sanctuary_vis_only_gate: Some(true),
            lut_dim: Some(17), origin_vram_bytes: Some(1024 * 1024),
            ..Default::default()
        }),
        ScopedPolicyRequest::new(PolicyLevel::RealmGlobalLookSheet, 4, "realm-over-lut", PolicyPatch {
            lut_dim: Some(64), origin_vram_bytes: Some(u64::MAX),
            emissive_role_request: Some("bogus_role".into()),
            ..Default::default()
        }),
    ];
    let resolved = resolve_policy_stack(&requests, &caps);
    assert_eq!(resolved.out05_max_flash_hz, 2.5);
    assert!(!resolved.prefers_reduced_motion && !resolved.sanctuary_vis_only_gate);
    assert_eq!(resolved.cvd_palette_lock, PaletteLockMode::None);
    assert!(resolved.has_decision(PolicyField::Out05MaxFlashHz, PolicyRejectReason::SafetyFloorUnoverridable));
    assert!(resolved.has_decision(PolicyField::SanctuaryVisOnlyGate, PolicyRejectReason::EpistemicVisOnlyGateLocked));
    assert_eq!(resolved.lut_dim, 17);
    assert!(!resolved.audit_log.iter().any(|r| r.field == PolicyField::LutDim && r.kind == PolicyDecisionKind::Clamped));
    assert!(!resolved.audit_log.iter().any(|r| r.field == PolicyField::OriginVramBytes && r.kind == PolicyDecisionKind::Clamped));
    assert!(resolved.has_decision(PolicyField::LutDim, PolicyRejectReason::LowerPrecedenceOverridden));
    assert_eq!(resolved.emissive_role_request.as_deref(), Some("appearance_only"));
    assert!(resolved.has_decision(PolicyField::EmissiveRoleRequest, PolicyRejectReason::InvalidPolicyToken));

    let valid_role = resolve_policy_stack(&[ScopedPolicyRequest::new(PolicyLevel::AssetCartridgeScope, 6, "a", PolicyPatch { emissive_role_request: Some("direct_ltc".into()), ..Default::default() })], &caps);
    assert_eq!(valid_role.emissive_role_request.as_deref(), Some("direct_ltc"));

    let mut neg_strobe = resolved.clone(); neg_strobe.emissive_strobe_hz = -0.1;
    assert!(!neg_strobe.is_safety_compliant());
    let mut nan_strobe = resolved; nan_strobe.emissive_strobe_hz = f32::NAN;
    assert!(!nan_strobe.is_safety_compliant());
}

#[test]
fn tdr_isolates_origins_and_preserves_active_quarantine_during_eviction() {
    let mut reg = TdrQuarantineRegistry::new();
    let shared_hash = [0xCCu8; 32];
    let (origin_a, origin_b) = (10u64, 20u64);
    assert!(reg.record_fault(shared_hash, origin_a, TdrFaultReason::DeviceLost, 1_000));
    assert!(reg.is_quarantined_for_origin(origin_a, &shared_hash, 1_001));
    assert!(!reg.record_fault(shared_hash, origin_b, TdrFaultReason::CompileTimeout, 1_001));
    assert_eq!(reg.entry_for_origin(origin_a, &shared_hash).unwrap().origin_id, origin_a);
    assert_eq!(reg.clear_origin(origin_b), 1);
    assert!(reg.is_quarantined_for_origin(origin_a, &shared_hash, 1_002));
    assert!(reg.is_quarantined(&shared_hash, 1_002));

    // Storm of 300 non-quarantined faults must evict non-quarantined entries first.
    for i in 0u32..300 {
        let mut h = [0u8; 32];
        h[..4].copy_from_slice(&i.to_le_bytes());
        assert!(!reg.record_fault(h, 99, TdrFaultReason::CompileTimeout, 2_000 + u64::from(i)));
    }
    assert_eq!(reg.len(), MAX_TDR_REGISTRY_ENTRIES);
    assert!(reg.is_quarantined_for_origin(origin_a, &shared_hash, 2_500));
}
