//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Governor hysteresis, representation routing, and VRAM eviction unit tests.

use super::*;

#[test]
fn governor_scales_down_after_4_dropped_frames_and_waits_120_frames_plus_8s_to_recover() {
    let mut gov = PlenumQualityGovernor::new(RenderBackendKind::DesktopWebGpu);
    let q0 = gov.quality_q;
    for _ in 0..4 {
        gov.record_frame_ms(24.0);
    }
    assert!(gov.quality_q < q0, "must scale down after 4 over-budget frames");
    let q_low = gov.quality_q;

    // 120 fast frames (10 ms each = 1.2 s < 8.0 s dwell) must NOT recover yet
    for _ in 0..120 {
        gov.record_frame_ms(10.0);
    }
    assert_eq!(gov.quality_q, q_low, "minimum 8 s dwell must prevent oscillation");

    // After >= 8 s total dwell and sustained recovery, quality steps up smoothly
    for _ in 0..750 {
        gov.record_frame_ms(10.0);
    }
    assert!(gov.quality_q > q_low, "must recover smoothly after dwell + recovery frames");
}

#[test]
fn representation_selector_routes_static_holo_vs_skinned_mesh_vs_webgl2_vs_impo() {
    let gpu_gov = PlenumQualityGovernor::new(RenderBackendKind::DesktopWebGpu);
    let gl2_gov = PlenumQualityGovernor::new(RenderBackendKind::MobileWebGl2);

    // Static rock with HOLO 0x0306 on WebGPU -> HoloRaymarch with adaptive K
    let static_rock = InstanceRenderInput {
        bounding_sphere_m: 1.5,
        distance_m: 15.0,
        viewport_height_px: 1080.0,
        has_holo_0306: true,
        holo_segment_count: 32,
        is_skinned_rig: false,
        rig_joint_count: 0,
        has_impostor: true,
        prev_lod_tier: None,
    };
    assert!(matches!(
        select_instance_representation(&gpu_gov, static_rock),
        RepresentationChoice::HoloRaymarch { harmonic_k, .. } if (1..=12).contains(&harmonic_k)
    ));
    // Same static rock on Mobile WebGL2 -> ExplicitMeshLod (never broken depth_mask(false) shader)
    assert!(matches!(
        select_instance_representation(&gl2_gov, static_rock),
        RepresentationChoice::ExplicitMeshLod { gpu_skinned: false, .. }
    ));

    // Skinned 28-joint kangaroo on WebGPU -> ExplicitMeshLod with GPU DQ skinning
    let kangaroo = InstanceRenderInput {
        is_skinned_rig: true,
        rig_joint_count: 28,
        ..static_rock
    };
    assert!(matches!(
        select_instance_representation(&gpu_gov, kangaroo),
        RepresentationChoice::ExplicitMeshLod { gpu_skinned: true, .. }
    ));

    // Distant kangaroo -> OctahedralImpostor
    let far_roo = InstanceRenderInput { distance_m: 120.0, ..kangaroo };
    assert_eq!(
        select_instance_representation(&gpu_gov, far_roo),
        RepresentationChoice::OctahedralImpostor
    );
}

#[test]
fn slab_vram_evictor_respects_pins_and_aref_refcounts() {
    let mut ev = SlabVramEvictor::new(100); // 100 MiB
    ev.acquire("manifest-pin", 20 * 1024 * 1024, true, 1);
    ev.acquire("lod0-old", 40 * 1024 * 1024, false, 2);
    ev.acquire("lod0-active", 35 * 1024 * 1024, false, 10);
    assert_eq!(ev.pressure(), ResourcePressure::Critical);
    ev.release("lod0-old");
    let evicted = ev.evict_lru_to_target();
    assert_eq!(evicted, vec!["lod0-old".to_string()]);
    assert_eq!(ev.pressure(), ResourcePressure::Nominal);
}

#[test]
fn holo_raymarch_wgsl_writes_frag_depth() {
    assert!(PLENUM_HOLO_RAYMARCH_WGSL.contains("@builtin(frag_depth)"));
    assert!(PLENUM_HOLO_RAYMARCH_WGSL.contains("M64HoloRecord"));
}

#[test]
fn governor_policy_constants_and_exact_boundary_thresholds() {
    assert_eq!(DEFAULT_OVER_BUDGET_FRAMES, 4);
    assert_eq!(DEFAULT_RECOVERY_FRAMES, 120);
    assert_eq!(DEFAULT_MINIMUM_DWELL_MS, 8_000.0);
    assert_eq!(DEFAULT_LOD_HYSTERESIS, 0.10);

    let mut gov = PlenumQualityGovernor::new(RenderBackendKind::DesktopWebGpu);
    let q0 = gov.quality_q;

    // Non-finite and non-positive durations must be ignored safely
    assert_eq!(gov.record_frame_ms(f64::NAN), q0);
    assert_eq!(gov.record_frame_ms(f64::INFINITY), q0);
    assert_eq!(gov.record_frame_ms(0.0), q0);
    assert_eq!(gov.record_frame_ms(-5.0), q0);

    // 3 consecutive over-budget frames must NOT scale down yet
    for _ in 0..3 {
        gov.record_frame_ms(22.0);
    }
    assert_eq!(gov.quality_q, q0);
    // 4th over-budget frame triggers scale-down
    gov.record_frame_ms(22.0);
    assert!(gov.quality_q < q0);
    let q_low = gov.quality_q;

    // Accumulate >= 8_000 ms dwell using nominal (16.0 ms) frames; streaks remain 0
    for _ in 0..510 {
        gov.record_frame_ms(16.0);
    }
    assert!(gov.ms_since_last_change >= DEFAULT_MINIMUM_DWELL_MS);
    assert_eq!(gov.quality_q, q_low);

    // 119 under-budget frames interrupted by 1 nominal frame must reset the recovery streak
    for _ in 0..119 {
        gov.record_frame_ms(10.0);
    }
    assert_eq!(gov.quality_q, q_low);
    gov.record_frame_ms(16.0);
    assert_eq!(gov.under_budget_streak, 0);
    assert_eq!(gov.quality_q, q_low);

    // Exactly 119 consecutive under-budget frames still do not recover; 120th recovers
    for _ in 0..119 {
        gov.record_frame_ms(10.0);
    }
    assert_eq!(gov.quality_q, q_low);
    gov.record_frame_ms(10.0);
    assert!(gov.quality_q > q_low);
}
