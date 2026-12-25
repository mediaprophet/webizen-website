//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! WebGL2 backend constraints, LOD hysteresis, EMF policy, and `step_frame_budget` unit tests.

use super::*;

#[test]
fn webgl2_backends_strictly_use_explicit_mesh_lod_impo_or_culled_never_holo() {
    for backend in [RenderBackendKind::DesktopWebGl2, RenderBackendKind::MobileWebGl2] {
        assert!(!backend.supports_holo_depth_raymarch());
        assert!(!backend.supports_gpu_dq_skinning());
        let gov = PlenumQualityGovernor::new(backend);
        let mut saw_mesh = false;
        let mut saw_impo = false;
        let mut saw_culled = false;

        for is_skinned in [false, true] {
            for dist in [2.0, 10.0, 30.0, 80.0, 180.0, 800.0] {
                let input = InstanceRenderInput {
                    bounding_sphere_m: 1.5,
                    distance_m: dist,
                    viewport_height_px: 1080.0,
                    has_holo_0306: true,
                    holo_segment_count: 64,
                    is_skinned_rig: is_skinned,
                    rig_joint_count: if is_skinned { 28 } else { 0 },
                    has_impostor: true,
                    prev_lod_tier: None,
                };
                let choice = select_instance_representation(&gov, input);
                assert!(
                    !matches!(choice, RepresentationChoice::HoloRaymarch { .. }),
                    "WebGL2 backend {:?} must never select HoloRaymarch",
                    backend
                );
                match choice {
                    RepresentationChoice::ExplicitMeshLod { gpu_skinned, .. } => {
                        assert!(!gpu_skinned, "WebGL2 must never enable GPU DQ skinning");
                        saw_mesh = true;
                    }
                    RepresentationChoice::OctahedralImpostor => saw_impo = true,
                    RepresentationChoice::Culled => saw_culled = true,
                    RepresentationChoice::HoloRaymarch { .. } => unreachable!(),
                }
            }
        }
        assert!(saw_mesh && saw_impo && saw_culled);
    }
}

#[test]
fn bucket_selection_covers_holo_lod_hysteresis_impo_culled_and_gpu_rig_caps() {
    let mut gpu_gov = PlenumQualityGovernor::new(RenderBackendKind::NativeEtalon);
    let base_static = InstanceRenderInput {
        bounding_sphere_m: 1.5,
        distance_m: 15.0,
        viewport_height_px: 1080.0,
        has_holo_0306: true,
        holo_segment_count: 24,
        is_skinned_rig: false,
        rig_joint_count: 0,
        has_impostor: true,
        prev_lod_tier: None,
    };

    // NativeEtalon selects HoloRaymarch for mid-range static HOLO asset
    assert!(matches!(
        select_instance_representation(&gpu_gov, base_static),
        RepresentationChoice::HoloRaymarch { .. }
    ));

    // Publish-as-is triangle fallback (no HOLO 0x0306) routes cleanly to ExplicitMeshLod
    let no_holo = InstanceRenderInput { has_holo_0306: false, ..base_static };
    assert!(matches!(
        select_instance_representation(&gpu_gov, no_holo),
        RepresentationChoice::ExplicitMeshLod { gpu_skinned: false, .. }
    ));

    // Low quality (q < 0.45) + < 48 px routes static HOLO asset to IMPO instead of raymarch
    gpu_gov.quality_q = 0.35;
    let mid_far_low_q = InstanceRenderInput { distance_m: 50.0, ..base_static }; // ~37.3 px
    assert_eq!(
        select_instance_representation(&gpu_gov, mid_far_low_q),
        RepresentationChoice::OctahedralImpostor
    );

    // Far solid-angle floor culls instance
    let very_far = InstanceRenderInput { distance_m: 1000.0, ..base_static };
    assert_eq!(
        select_instance_representation(&gpu_gov, very_far),
        RepresentationChoice::Culled
    );

    // 0.10 LOD hysteresis prevents thrashing at t01 boundary
    gpu_gov.quality_q = 1.0; // t01 = 150 * 0.9 = 135 px; band = [121.5, 148.5]
    let near_boundary = InstanceRenderInput {
        has_holo_0306: false,
        distance_m: 14.5, // screen_px ~= 128.5 px (inside hysteresis band)
        prev_lod_tier: Some(0),
        ..base_static
    };
    assert_eq!(
        select_instance_representation(&gpu_gov, near_boundary),
        RepresentationChoice::ExplicitMeshLod { lod_tier: 0, gpu_skinned: false }
    );
    let near_boundary_from_1 = InstanceRenderInput {
        prev_lod_tier: Some(1),
        ..near_boundary
    };
    assert_eq!(
        select_instance_representation(&gpu_gov, near_boundary_from_1),
        RepresentationChoice::ExplicitMeshLod { lod_tier: 1, gpu_skinned: false }
    );

    // GPU skinning caps: > 128 joints or >= 512 active rigs fall back to CPU skinning
    let over_joints = InstanceRenderInput {
        is_skinned_rig: true,
        rig_joint_count: MAX_GPU_RIG_JOINTS + 1,
        ..base_static
    };
    assert!(matches!(
        select_instance_representation(&gpu_gov, over_joints),
        RepresentationChoice::ExplicitMeshLod { gpu_skinned: false, .. }
    ));

    gpu_gov.active_gpu_rigs = MAX_GPU_SKELETON_INSTANCES;
    let capped_rigs = InstanceRenderInput {
        is_skinned_rig: true,
        rig_joint_count: 28,
        ..base_static
    };
    assert!(matches!(
        select_instance_representation(&gpu_gov, capped_rigs),
        RepresentationChoice::ExplicitMeshLod { gpu_skinned: false, .. }
    ));
}

#[test]
fn slab_vram_evictor_evicts_in_strict_lru_order_and_never_evicts_pinned_or_referenced() {
    let mut ev = SlabVramEvictor::new(100);
    ev.acquire("pinned-slab", 30 * 1024 * 1024, true, 1);
    ev.acquire("old-unpinned", 30 * 1024 * 1024, false, 2);
    ev.acquire("newer-unpinned", 30 * 1024 * 1024, false, 5);
    ev.acquire("active-ref", 5 * 1024 * 1024, false, 3);

    // Release pinned + both unpinned; keep active-ref referenced
    ev.release("pinned-slab");
    ev.release("old-unpinned");
    ev.release("newer-unpinned");

    // Resident = 95 MiB; target = 78 MiB; evicting oldest (30 MiB) reaches 65 MiB <= 78 MiB
    let evicted = ev.evict_lru_to_target();
    assert_eq!(evicted, vec!["old-unpinned".to_string()]);
    assert_eq!(ev.resident_bytes, 65 * 1024 * 1024);
}

#[test]
fn mobile_webgl2_emf_policy_enforces_14_tu_ubo_16kb_and_sink0_sink1_fallbacks() {
    let p_low = RenderBackendKind::MobileWebGl2.mobile_webgl2_emf_policy(false, false);
    assert!(p_low.glsl_es300_active);
    assert_eq!(p_low.max_combined_texture_units, 14);
    assert_eq!(p_low.max_ubo_bytes, 16_384);
    assert_eq!(p_low.max_holo_raymarch_steps, 24);
    assert_eq!(p_low.max_dpr_cap_hundredths, 145);
    assert!(!p_low.sink0_use_float_fbo);
    assert!(p_low.sink0_fallback_rgbm8_or_dither_rgba8);
    assert!(p_low.sink1_ecological_use_rgba32ui_fbo);
    assert!(p_low.sink1_pack_log2_rgba8);

    let p_hf = RenderBackendKind::MobileWebGl2.mobile_webgl2_emf_policy(true, false);
    assert!(p_hf.sink0_use_float_fbo);
    assert!(!p_hf.sink0_fallback_rgbm8_or_dither_rgba8);
    assert!(!p_hf.sink1_pack_log2_rgba8);
}

#[test]
fn step_frame_budget_steps_down_and_recovers_within_device_tier_ceiling() {
    // 1. Discrete TierA ceiling: SSAO(true) -> Water(2) -> DPR(1.0)
    let mut gov_a = PlenumQualityGovernor::with_ceiling(
        RenderBackendKind::DesktopWebGpu,
        QualityGovernorCeiling::tier_a_discrete(),
    );
    assert!(gov_a.live_ssao_enabled);
    assert_eq!(gov_a.live_water_quality, 2);
    assert!((gov_a.live_dpr_scale - 1.0).abs() < 1e-6);

    let mut actions = Vec::new();
    // Drive 4 * 45 = 180 slow 30 ms frames -> SSAO(false), Water(1), Water(0), DPR(0.85)
    for _ in 0..180 {
        if let Some(act) = gov_a.step_frame_budget(30.0) {
            actions.push(act);
        }
    }
    assert_eq!(
        actions,
        vec![
            QualityStepAction::SetSsaoEnabled(false),
            QualityStepAction::SetWaterQuality(1),
            QualityStepAction::SetWaterQuality(0),
            QualityStepAction::SetDprScale(GOVERNOR_REDUCED_DPR_SCALE),
        ]
    );

    // Now drive fast 8.5 ms frames; wait for EMA to drop < 11.0 ms + 180-frame streaks
    let mut up_actions = Vec::new();
    for _ in 0..800 {
        if let Some(act) = gov_a.step_frame_budget(8.5) {
            up_actions.push(act);
        }
    }
    assert_eq!(
        up_actions,
        vec![
            QualityStepAction::SetDprScale(1.0),
            QualityStepAction::SetWaterQuality(1),
            QualityStepAction::SetWaterQuality(2),
            QualityStepAction::SetSsaoEnabled(true),
        ]
    );

    // 2. Integrated laptop TierB ceiling: SSAO forbidden, max water = 1
    let mut gov_b = PlenumQualityGovernor::with_ceiling(
        RenderBackendKind::DesktopWebGpu,
        QualityGovernorCeiling::tier_b_integrated(),
    );
    assert!(!gov_b.live_ssao_enabled);
    assert_eq!(gov_b.live_water_quality, 1);

    let mut down_b = Vec::new();
    for _ in 0..95 {
        if let Some(act) = gov_b.step_frame_budget(29.0) {
            down_b.push(act);
        }
    }
    assert_eq!(
        down_b,
        vec![
            QualityStepAction::SetWaterQuality(0),
            QualityStepAction::SetDprScale(GOVERNOR_REDUCED_DPR_SCALE),
        ]
    );

    let mut up_b = Vec::new();
    for _ in 0..600 {
        if let Some(act) = gov_b.step_frame_budget(8.0) {
            up_b.push(act);
        }
    }
    // Must recover DPR 1.0 and water quality 1, and NEVER promote water to 2 or SSAO to true!
    assert_eq!(
        up_b,
        vec![
            QualityStepAction::SetDprScale(1.0),
            QualityStepAction::SetWaterQuality(1),
        ]
    );
    assert!(!gov_b.live_ssao_enabled);
    assert_eq!(gov_b.live_water_quality, 1);
}
