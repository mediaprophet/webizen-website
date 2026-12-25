//! Unit tests for graphics tier classification, adapter probing, viewport detection, and clamping.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;

#[test]
fn classifies_desktop_webgpu_as_tier_a() {
    assert_eq!(
        DeviceTier::classify(Some("webgpu"), false),
        DeviceTier::TierA_DesktopWebGPU
    );
    assert_eq!(DeviceTier::TierA_DesktopWebGPU.as_str(), "tier-a");
}

#[test]
fn classifies_desktop_webgl2_and_mobile_webgpu_as_tier_b() {
    assert_eq!(
        DeviceTier::classify(Some("webgl2"), false),
        DeviceTier::TierB_DesktopWebGL2_MobileWebGPU
    );
    assert_eq!(
        DeviceTier::classify(Some("webgpu"), true),
        DeviceTier::TierB_DesktopWebGL2_MobileWebGPU
    );
    assert_eq!(
        DeviceTier::TierB_DesktopWebGL2_MobileWebGPU.as_str(),
        "tier-b"
    );
}

#[test]
fn classifies_mobile_webgl2_as_tier_c() {
    assert_eq!(
        DeviceTier::classify(Some("webgl2"), true),
        DeviceTier::TierC_MobileWebGL2
    );
    assert_eq!(DeviceTier::TierC_MobileWebGL2.as_str(), "tier-c");
}

#[test]
fn mobile_viewport_heuristic_handles_dimensions_and_touchscreen_laptops() {
    assert!(!is_mobile_viewport(1440.0, 900.0, false));
    assert!(!is_mobile_viewport(1280.0, 720.0, false));
    // Dell 1920x1080 @ 150% Windows DPI touchscreen laptop (1280x570 CSS px, coarse=true)
    // MUST NOT be misclassified as a mobile phone!
    assert!(!is_mobile_viewport(1280.0, 570.0, true));
    assert!(!is_mobile_viewport(1366.0, 768.0, true));
    assert!(!is_mobile_viewport_with_hints(
        1280.0,
        560.0,
        true,
        10,
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0.0.0"
    ));
    // True phones & narrow tablets
    assert!(is_mobile_viewport(800.0, 600.0, false));
    assert!(is_mobile_viewport(390.0, 844.0, true));
    assert!(is_mobile_viewport(932.0, 430.0, true));
    assert!(is_mobile_viewport_with_hints(
        1024.0,
        1366.0,
        true,
        5,
        "Mozilla/5.0 (iPad; CPU OS 18_1 like Mac OS X) Mobile/15E148"
    ));
    assert!(!is_mobile_viewport(0.0, 0.0, false));
    assert!(is_mobile_viewport(0.0, 0.0, true));
}

#[test]
fn parses_backend_override_from_query_and_canvas_attribute() {
    assert_eq!(parse_requested_backend("?backend=webgl2", None), "webgl2");
    assert_eq!(
        parse_requested_backend("?ewm=1&backend=WebGL2&gpu-timing=1", None),
        "webgl2"
    );
    assert_eq!(
        parse_requested_backend("?ewm=1", Some("webgl2")),
        "webgl2"
    );
    assert_eq!(
        parse_requested_backend("?backend=webgpu", Some("webgl2")),
        "webgpu"
    );
    assert_eq!(
        parse_requested_backend("?ewm=1", None),
        "webgpu-or-webgl2"
    );
    assert_eq!(
        parse_requested_backend("?backend=unknown", Some("invalid")),
        "webgpu-or-webgl2"
    );
}

#[test]
fn webgl2_request_enforces_tier_b_desktop_and_tier_c_mobile_caps() {
    assert_eq!(
        DeviceTier::classify_with_request(Some("webgpu"), "webgl2", false),
        DeviceTier::TierB_DesktopWebGL2_MobileWebGPU
    );
    assert_eq!(
        DeviceTier::classify_with_request(Some("webgpu"), "webgl2", true),
        DeviceTier::TierC_MobileWebGL2
    );
    assert_eq!(
        DeviceTier::classify_with_request(Some("webgpu"), "webgpu-or-webgl2", false),
        DeviceTier::TierA_DesktopWebGPU
    );
}

#[test]
fn adapter_probe_routes_dell_igpus_apus_and_fallbacks_to_tier_b_and_discrete_to_tier_a() {
    let dell_iris_xe = AdapterProbeFacts {
        probed: true,
        vendor: "intel".into(),
        architecture: "xe-lpg".into(),
        description: "Intel(R) Iris(R) Xe Graphics".into(),
        device_memory_gib: Some(8.0),
        max_texture_dimension_2d: 16384,
        ..AdapterProbeFacts::default()
    };
    assert!(dell_iris_xe.is_integrated_or_shared_laptop_gpu());
    let (tier_xe, budget_xe, is_int_xe) = DeviceTier::resolve_with_adapter(
        Some("webgpu"),
        "webgpu-or-webgl2",
        false,
        Some(&dell_iris_xe),
    );
    assert_eq!(tier_xe, DeviceTier::TierB_DesktopWebGL2_MobileWebGPU);
    assert!(is_int_xe);
    assert!(!budget_xe.enable_ssao);
    assert_eq!(budget_xe.water_quality, 1);
    assert_eq!(budget_xe.max_texture_dim, 1024);
    assert_eq!(budget_xe.max_dpr, 1.0);
    assert_eq!(budget_xe.preferred_lod, "lod1");

    let amd_phoenix_apu = AdapterProbeFacts {
        probed: true,
        vendor: "amd".into(),
        architecture: "rdna-3".into(),
        description: "AMD Radeon(TM) 780M Graphics".into(),
        device_memory_gib: Some(16.0),
        max_texture_dimension_2d: 16384,
        ..AdapterProbeFacts::default()
    };
    let (tier_apu, budget_apu, is_int_apu) = DeviceTier::resolve_with_adapter(
        Some("webgpu"),
        "webgpu-or-webgl2",
        false,
        Some(&amd_phoenix_apu),
    );
    assert_eq!(tier_apu, DeviceTier::TierB_DesktopWebGL2_MobileWebGPU);
    assert!(is_int_apu);
    assert!(!budget_apu.enable_ssao);
    assert_eq!(budget_apu.max_dpr, 1.25);
    assert_eq!(budget_apu.water_quality, 1);

    let warp_fallback = AdapterProbeFacts {
        probed: true,
        vendor: "microsoft".into(),
        description: "Microsoft Basic Render Driver".into(),
        is_fallback_adapter: true,
        ..AdapterProbeFacts::default()
    };
    assert!(warp_fallback.is_software_or_fallback());
    let (tier_sw, budget_sw, _) = DeviceTier::resolve_with_adapter(
        Some("webgpu"),
        "webgpu-or-webgl2",
        false,
        Some(&warp_fallback),
    );
    assert_eq!(tier_sw, DeviceTier::TierB_DesktopWebGL2_MobileWebGPU);
    assert!(!budget_sw.enable_ssao);
    assert_eq!(budget_sw.water_quality, 0);
    assert_eq!(budget_sw.max_dpr, 1.0);

    let rtx_discrete = AdapterProbeFacts {
        probed: true,
        vendor: "nvidia".into(),
        architecture: "ada".into(),
        description: "NVIDIA GeForce RTX 4070".into(),
        device_memory_gib: Some(8.0), // Chromium caps navigator.deviceMemory at 8 even on 64 GB desktops
        max_texture_dimension_2d: 16384,
        max_buffer_size: 4 * 1024 * 1024 * 1024,
        ..AdapterProbeFacts::default()
    };
    assert!(rtx_discrete.has_discrete_gpu_signature());
    assert!(!rtx_discrete.is_integrated_or_shared_laptop_gpu());
    let (tier_rtx, budget_rtx, is_int_rtx) = DeviceTier::resolve_with_adapter(
        Some("webgpu"),
        "webgpu-or-webgl2",
        false,
        Some(&rtx_discrete),
    );
    assert_eq!(tier_rtx, DeviceTier::TierA_DesktopWebGPU);
    assert!(!is_int_rtx);
    assert!(budget_rtx.enable_ssao);
    assert_eq!(budget_rtx.water_quality, 2);
    assert_eq!(budget_rtx.max_texture_dim, 2048);
    assert_eq!(budget_rtx.max_dpr, 1.5);
    assert_eq!(budget_rtx.max_render_dim, 4096);

    let mobile_phone = AdapterProbeFacts {
        probed: true,
        vendor: "apple".into(),
        description: "Apple A17 GPU".into(),
        max_texture_dimension_2d: 8192,
        ..AdapterProbeFacts::default()
    };
    let (_, budget_mob, _) = DeviceTier::resolve_with_adapter(
        Some("webgpu"),
        "webgpu-or-webgl2",
        true,
        Some(&mobile_phone),
    );
    assert_eq!(budget_mob.max_texture_dim, 512);
    assert_eq!(budget_mob.max_dpr, 1.25);
    assert_eq!(budget_mob.water_quality, 0);
    assert_eq!(budget_mob.max_render_dim, 1600);
    assert!(!budget_mob.enable_ssao);
}

#[test]
fn tier_budgets_match_specification_and_monotonic_invariants() {
    let a = DeviceTier::TierA_DesktopWebGPU.budget();
    let b = DeviceTier::TierB_DesktopWebGL2_MobileWebGPU.budget();
    let c = DeviceTier::TierC_MobileWebGL2.budget();

    assert_eq!(a.tier_id, "tier-a");
    assert_eq!(a.max_resident_triangles, 650_000);
    assert_eq!(a.max_gpu_memory_bytes, 384 * 1024 * 1024);
    assert_eq!(a.max_first_paint_bytes, 24 * 1024 * 1024);
    assert_eq!(a.max_texture_dim, 2048);
    assert_eq!(a.max_render_dim, 4096);
    assert_eq!(a.max_dpr, 1.5);
    assert!(a.enable_ssao);
    assert_eq!(a.water_quality, 2);
    assert_eq!(a.preferred_lod, "lod0");

    assert_eq!(b.tier_id, "tier-b");
    assert_eq!(b.max_resident_triangles, 320_000);
    assert_eq!(b.max_gpu_memory_bytes, 192 * 1024 * 1024);
    assert_eq!(b.max_first_paint_bytes, 17 * 1024 * 1024);
    assert_eq!(b.max_texture_dim, 1024);
    assert_eq!(b.max_render_dim, 2560);
    assert_eq!(b.max_dpr, 1.25);
    assert!(!b.enable_ssao);
    assert_eq!(b.water_quality, 1);
    assert_eq!(b.preferred_lod, "lod1");

    assert_eq!(c.tier_id, "tier-c");
    assert_eq!(c.max_resident_triangles, 150_000);
    assert_eq!(c.max_gpu_memory_bytes, 96 * 1024 * 1024);
    assert_eq!(c.max_first_paint_bytes, 12 * 1024 * 1024);
    assert_eq!(c.max_texture_dim, 512);
    assert_eq!(c.max_render_dim, 1600);
    assert_eq!(c.max_dpr, 1.0);
    assert!(!c.enable_ssao);
    assert_eq!(c.water_quality, 0);
    assert_eq!(c.preferred_lod, "lod1");

    assert!(a.max_resident_triangles > b.max_resident_triangles);
    assert!(b.max_resident_triangles > c.max_resident_triangles);
    assert!(a.max_gpu_memory_bytes > b.max_gpu_memory_bytes);
    assert!(b.max_gpu_memory_bytes > c.max_gpu_memory_bytes);
    assert!(a.max_first_paint_bytes > b.max_first_paint_bytes);
    assert!(b.max_first_paint_bytes > c.max_first_paint_bytes);
    assert!(a.max_texture_dim > b.max_texture_dim);
    assert!(b.max_texture_dim > c.max_texture_dim);
    assert!(a.max_render_dim > b.max_render_dim);
    assert!(b.max_render_dim > c.max_render_dim);
    assert!(a.max_dpr > b.max_dpr);
    assert!(b.max_dpr > c.max_dpr);
}

#[test]
fn dpr_and_render_dimension_clamping_respect_tier_budget_and_aspect_ratio() {
    let a = DeviceTier::TierA_DesktopWebGPU.budget();
    let b = DeviceTier::TierB_DesktopWebGL2_MobileWebGPU.budget();
    let c = DeviceTier::TierC_MobileWebGL2.budget();
    assert_eq!(clamp_dpr(3.0, Some(2.0), &a), 1.5);
    assert_eq!(clamp_dpr(3.0, Some(2.0), &b), 1.25);
    assert_eq!(clamp_dpr(3.0, Some(2.0), &c), 1.0);
    assert_eq!(clamp_dpr(1.0, Some(1.5), &c), 1.0);
    assert_eq!(clamp_dpr(f64::NAN, None, &c), 1.0);
    assert_eq!(READING_FALLBACK_URL, "/publication/reading.html");

    // 5K monitor (5120x2880) at 1.5x DPR clamps cleanly to 4096x2304 preserving 16:9
    assert_eq!(clamp_render_dimensions(5120.0, 2880.0, 1.5, 4096), (4096, 2304));
    // 4K monitor (3840x2160) on TierB (2560 cap) clamps cleanly to 2560x1440 preserving 16:9
    assert_eq!(clamp_render_dimensions(3840.0, 2160.0, 1.25, 2560), (2560, 1440));
    // Portrait tablet (1024x1366 @ 2.0x -> 2048x2732) on 1600 cap clamps to 1200x1600
    assert_eq!(clamp_render_dimensions(1024.0, 1366.0, 2.0, 1600), (1200, 1600));
}
