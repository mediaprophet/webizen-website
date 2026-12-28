//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::plenum_render_governor::QualityStepAction;
use super::*;

#[test]
fn anvil_host_profile_h0_through_h5_and_all_18_canonical_overrides_match_wesl() {
    let tiers = [
        (
            AnvilAdapterLimits::webgl2_safe(),
            AnvilHostProfile::H0WebGl2Safe,
            0u32,
            0u32,
            24u32,
        ),
        (
            AnvilAdapterLimits::webgpu_compat(),
            AnvilHostProfile::H1WebGpuCompat,
            1u32,
            0u32,
            31u32,
        ),
        (
            AnvilAdapterLimits::mobile_tile(),
            AnvilHostProfile::H2MobileTile,
            2u32,
            16u32,
            48u32,
        ),
        (
            AnvilAdapterLimits::desktop_integrated(),
            AnvilHostProfile::H3DesktopIntegrated,
            3u32,
            16u32,
            64u32,
        ),
        (
            AnvilAdapterLimits::desktop_native(),
            AnvilHostProfile::H4DesktopDiscrete,
            4u32,
            32u32,
            96u32,
        ),
        (
            AnvilAdapterLimits::workstation_ultra(),
            AnvilHostProfile::H5WorkstationUltra,
            5u32,
            32u32,
            128u32,
        ),
    ];

    for (limits, expected_profile, expected_u32, expected_simd, expected_steps) in tiers {
        let resolved = select_anvil_host_profile(&limits);
        assert_eq!(resolved.profile, expected_profile);
        assert_eq!(resolved.profile.as_u32(), expected_u32);
        assert_eq!(resolved.subgroup_size, expected_simd);
        assert_eq!(resolved.max_volumetric_steps, expected_steps);
        assert_eq!(
            resolved.get("ANVIL_HW_PROFILE"),
            Some(f64::from(expected_u32))
        );
        assert_eq!(resolved.get("SIMD_WIDTH"), Some(f64::from(expected_simd)));
        assert_eq!(
            resolved.get("SIMD_SUBGROUP_WIDTH"),
            Some(f64::from(expected_simd))
        );
        assert_eq!(
            resolved.get("MAX_VOLUMETRIC_STEPS"),
            Some(f64::from(expected_steps))
        );
        assert_eq!(resolved.get("SANCTUARY_VIS_ONLY_GATE"), Some(1.0));

        let wgsl = resolved.to_wgsl_override_block();
        assert!(
            wgsl.contains(&format!("override ANVIL_HW_PROFILE: u32 = {expected_u32}u;")),
            "missing ANVIL_HW_PROFILE for {expected_profile:?}"
        );
        assert!(
            wgsl.contains(&format!("override SIMD_WIDTH: u32 = {expected_simd}u;")),
            "SIMD_WIDTH mismatch for {expected_profile:?}:\n{wgsl}"
        );
        assert!(
            wgsl.contains(&format!(
                "override SIMD_SUBGROUP_WIDTH: u32 = {expected_simd}u;"
            )),
            "SIMD_SUBGROUP_WIDTH mismatch for {expected_profile:?}:\n{wgsl}"
        );
        for name in ETALON_ANVIL_OVERRIDE_NAMES {
            assert!(
                resolved.get(name).is_some(),
                "override_map missing canonical key `{name}` for {expected_profile:?}"
            );
            assert!(
                wgsl.contains(&format!("override {name}: ")),
                "to_wgsl_override_block missing canonical `{name}` for {expected_profile:?}"
            );
        }
    }

    // `desktop_native()` MUST select H4DesktopDiscrete (4u), NEVER 2u.
    let native = select_anvil_host_profile(&AnvilAdapterLimits::desktop_native());
    assert_eq!(native.profile, AnvilHostProfile::H4DesktopDiscrete);
    assert_ne!(native.profile.as_u32(), 2);
    assert!(native.enable_ray_query);
    assert!(native.enable_f16);
    assert!(native.enable_bindless);
    assert!(native.enable_mesh_shaders);
    assert!(native.use_dp4a);
    assert!(native.use_coop_matrix);

    // H0/H1 must explicitly emit SIMD_WIDTH = 0u and SIMD_SUBGROUP_WIDTH = 0u.
    let h0 = select_anvil_host_profile(&AnvilAdapterLimits::webgl2_safe());
    assert!(h0.morton_atlas_enabled);
    assert!(!h0.compute_enabled);
    assert_eq!(h0.get("SIMD_WIDTH"), Some(0.0));
    assert_eq!(h0.get("COLOR_OUTPUT_ENCODING"), Some(2.0));
    assert!(h0
        .to_wgsl_override_block()
        .contains("override SIMD_WIDTH: u32 = 0u;"));

    let h1 = select_anvil_host_profile(&AnvilAdapterLimits::webgpu_compat());
    assert!(h1.compute_enabled);
    assert_eq!(h1.get("SIMD_WIDTH"), Some(0.0));
    assert!(h1
        .to_wgsl_override_block()
        .contains("override SIMD_WIDTH: u32 = 0u;"));

    // Even if capability flags claim ray query/f16/bindless, WebGL2 must clamp them off.
    let h0_forced = select_anvil_host_profile(&AnvilAdapterLimits {
        max_texture_dimension_2d: 16384,
        max_storage_buffers_per_shader_stage: 0,
        is_webgl2: true,
        supports_subgroups: true,
        supports_ray_query: true,
        supports_f16: true,
        supports_bindless: true,
        supports_mesh_shaders: true,
        ..AnvilAdapterLimits::webgl2_safe()
    });
    assert_eq!(h0_forced.profile, AnvilHostProfile::H0WebGl2Safe);
    assert_eq!(h0_forced.get("SIMD_WIDTH"), Some(0.0));
    assert!(!h0_forced.enable_ray_query);
    assert!(!h0_forced.enable_bindless);
    assert!(!h0_forced.enable_mesh_shaders);
    assert!(h0_forced.morton_atlas_enabled);

    // H5 workstation ultra sets Kulisch determinism & A4 assurance class.
    let h5 = select_anvil_host_profile(&AnvilAdapterLimits::workstation_ultra());
    assert_eq!(h5.get("ASSURANCE_CLASS"), Some(4.0));
    assert_eq!(h5.get("ENABLE_KULISCH_DETERMINISM"), Some(1.0));
    assert!(h5
        .to_wgsl_override_block()
        .contains("override ENABLE_KULISCH_DETERMINISM: bool = true;"));
}

#[test]
fn morton_encode_decode_2d_bijection_and_atlas_gutter_uv_bounds() {
    // Exhaustive bijection verification across 0..256 x 0..256 (65,536 coordinates)
    let mut seen = vec![false; 65_536];
    for y in 0..256u16 {
        for x in 0..256u16 {
            let code = morton_encode_2d(x, y);
            assert!(code < 65_536);
            assert!(!seen[code as usize], "duplicate Morton code {code} for ({x},{y})");
            seen[code as usize] = true;
            assert_eq!(morton_decode_2d(code), MortonTileCoord { x, y });
        }
    }
    assert!(seen.into_iter().all(|v| v));

    // 16-bit full-range corners
    assert_eq!(morton_encode_2d(0, 0), 0);
    assert_eq!(morton_encode_2d(1, 0), 1);
    assert_eq!(morton_encode_2d(0, 1), 2);
    assert_eq!(morton_encode_2d(1, 1), 3);
    assert_eq!(morton_encode_2d(u16::MAX, u16::MAX), u32::MAX);
    assert_eq!(
        morton_decode_2d(u32::MAX),
        MortonTileCoord {
            x: u16::MAX,
            y: u16::MAX
        }
    );

    // OUT-06 MortonAtlas2D half-texel gutter bounds verification (2048x2048, 4x4 = 16 tiles)
    let mut atlas = MortonAtlas2D::new(2048, 2048, 2);
    assert_eq!(atlas.tiles_per_side(), 4);
    assert_eq!(atlas.tile_capacity(), 16);
    assert_eq!(atlas.tile_pixel_size(), [512, 512]);

    let expected_half_texel = 0.5 / 2048.0;
    for tile_idx in 0..16u32 {
        let bounds = atlas.tile_uv_bounds(tile_idx).expect("valid tile");
        assert!((bounds.u_min - (bounds.raw_u0 + expected_half_texel)).abs() < 1e-7);
        assert!((bounds.u_max - (bounds.raw_u1 - expected_half_texel)).abs() < 1e-7);
        assert!((bounds.v_min - (bounds.raw_v0 + expected_half_texel)).abs() < 1e-7);
        assert!((bounds.v_max - (bounds.raw_v1 - expected_half_texel)).abs() < 1e-7);

        // Clamped and extreme local UVs stay strictly inside the half-texel gutter
        for uv_in in [[0.0, 0.0], [1.0, 1.0], [-0.5, 1.75], [0.5, 0.5]] {
            let mapped = atlas.atlas_uv_for_tile(tile_idx, uv_in);
            assert!(
                mapped[0] >= bounds.u_min && mapped[0] <= bounds.u_max,
                "u={} leaked outside gutter [{}, {}] for tile {}",
                mapped[0],
                bounds.u_min,
                bounds.u_max,
                tile_idx
            );
            assert!(
                mapped[1] >= bounds.v_min && mapped[1] <= bounds.v_max,
                "v={} leaked outside gutter [{}, {}] for tile {}",
                mapped[1],
                bounds.v_min,
                bounds.v_max,
                tile_idx
            );
        }

        // 2x2 sub-quadrant UVs remain inside their quadrant gutters too
        for q in 0..4u8 {
            let sub = atlas.atlas_uv_for_subquadrant(tile_idx, q, [0.0, 1.0]);
            assert!(sub[0] > bounds.raw_u0 && sub[0] < bounds.raw_u1);
            assert!(sub[1] > bounds.raw_v0 && sub[1] < bounds.raw_v1);
        }
    }
    assert!(atlas.tile_uv_bounds(16).is_none());

    // Tile allocation & release
    let t0 = atlas.allocate_tile("eucalyptus_bark").expect("slot 0");
    let t1 = atlas.allocate_tile("granite_boulder").expect("slot 1");
    assert_eq!(t0, 0);
    assert_eq!(t1, 1);
    assert_eq!(atlas.allocate_tile("eucalyptus_bark"), Some(0));
    assert_eq!(atlas.allocated_tile_count(), 2);
    assert!(atlas.release_tile("eucalyptus_bark"));
    assert_eq!(atlas.allocate_tile("river_silt"), Some(0));
}

#[test]
fn anvil_output_runtime_unifies_portal_policy_governor_and_dynamic_flash_evaluation() {
    let mut rt = AnvilOutputRuntime::new();

    // Syncing to H3 Desktop Integrated disables SSAO, sets water_quality = 1, max_texture_dim = 1024
    assert!(rt.sync_from_limits(
        &AnvilAdapterLimits::desktop_integrated(),
        &[("foliage_sha", 0), ("bark_sha", 1)],
    ));
    assert_eq!(rt.overrides.profile, AnvilHostProfile::H3DesktopIntegrated);
    assert!(!rt.portal_policy.enable_ssao);
    assert!(!rt.quality_governor.live_ssao_enabled);
    assert_eq!(rt.portal_policy.water_quality, 1);
    assert_eq!(rt.quality_governor.live_water_quality, 1);
    assert_eq!(rt.portal_policy.max_texture_dim, 1024);

    // Sustained > 24 ms frames step down water quality 1 -> 0 -> DPR 0.85 on H3
    let mut saw_water_down = false;
    for _ in 0..50 {
        if rt.step_frame_budget(28.0) == Some(QualityStepAction::SetWaterQuality(0)) {
            saw_water_down = true;
        }
    }
    assert!(saw_water_down);

    // Dynamic evaluate_frame catches 6 Hz lightning / camera-whip glare bursts (< 3.0 Hz ceiling)
    let mut clamped_count = 0u32;
    for step in 0..=20u32 {
        let burst = step % 2 == 1;
        let input = AnvilFrameLuminanceInput {
            timestamp_ms: f64::from(step) * (1000.0 / 12.0),
            camera_yaw_rad: if burst { 0.55 } else { -1.8 },
            camera_pitch_rad: if burst { -0.45 } else { 0.65 },
            sun_dir_xyz: [0.45, if burst { 0.55 } else { 0.05 }, 0.70],
            sun_intensity: if burst { 2.6 } else { 0.4 },
            lightning_intensity: if burst { 2.2 } else { 0.0 },
            ..AnvilFrameLuminanceInput::default()
        };
        let dec = rt.evaluate_frame(&input);
        assert!(dec.observed_flash_hz < ITU_BT1702_HARDING_CEILING_HZ);
        if dec.clamped {
            clamped_count += 1;
            assert!(rt.recommended_exposure_ev() != rt.base_exposure_ev);
        }
    }
    assert!(
        clamped_count >= 3,
        "dynamic 6 Hz camera-glare + lightning strobe must be damped (got {clamped_count})"
    );

    // Real 16x16 HardingFramebufferRing 6 Hz strobe clamping via drain_harding_ring
    let mut fb_clamped = 0u32;
    let bright_16x16 = [248u8; HARDING_STAGING_BYTES];
    let dark_16x16 = [18u8; HARDING_STAGING_BYTES];
    for step in 0..=24u32 {
        let t_ms = f64::from(step) * (1000.0 / 12.0);
        let px = if step % 2 == 1 { &bright_16x16 } else { &dark_16x16 };
        assert!(rt.harding_ring.submit_rgba8_16x16(
            t_ms,
            px,
            ColorPrimaries::Bt709,
            HardingReadbackSource::SyntheticTestStrobe,
        ));
        let dec = rt.drain_harding_ring(0.22).expect("ready 16x16 strobe slot");
        assert!(dec.observed_flash_hz < ITU_BT1702_HARDING_CEILING_HZ);
        if dec.clamped {
            fb_clamped += 1;
        }
    }
    assert!(
        fb_clamped >= 6,
        "16x16 HardingFramebufferRing must clamp 6 Hz strobe (got {fb_clamped})"
    );

    let receipt = rt.to_receipt_json();
    assert_eq!(receipt["hw_profile"], "H3-desktop-integrated");
    assert_eq!(receipt["anvil_core_hw_profile_u8"], 3);
    assert_eq!(receipt["portal_runtime_tier_u8"], 3);
    assert_eq!(receipt["portal_policy"]["enable_shadows"], true);
    assert_eq!(receipt["portal_policy"]["max_texture_dim"], 1024);
    assert_eq!(receipt["morton_atlas"]["allocated_tiles"], 2);
}

#[test]
fn anvil_core_hw_profile_mapping_and_shadows_across_h0_to_h6() {
    let profiles = [
        (AnvilHostProfile::H0WebGl2Safe, anvil_core::AnvilHwProfile::H0, 0u8),
        (AnvilHostProfile::H1WebGpuCompat, anvil_core::AnvilHwProfile::H1, 1u8),
        (AnvilHostProfile::H2MobileTile, anvil_core::AnvilHwProfile::H2, 2u8),
        (AnvilHostProfile::H3DesktopIntegrated, anvil_core::AnvilHwProfile::H3, 3u8),
        (AnvilHostProfile::H4DesktopDiscrete, anvil_core::AnvilHwProfile::H4, 4u8),
        (AnvilHostProfile::H5WorkstationUltra, anvil_core::AnvilHwProfile::H5, 5u8),
    ];
    for (host_p, core_p, tier_u8) in profiles {
        assert_eq!(host_p.to_anvil_core_hw_profile(), core_p);
        assert_eq!(AnvilHostProfile::from_anvil_core_hw_profile(core_p), host_p);
        assert_eq!(host_p.to_portal_runtime_tier_u8(false), tier_u8);
        assert_eq!(host_p.to_portal_runtime_tier_u8(true), 6);
        assert!(
            host_p.recommended_portal_policy().enable_shadows,
            "directional shadows must remain enabled on {host_p:?}"
        );
    }

    // Verify WasmProbe + discrete GPU limits auto-select H4 (never clamped to 1).
    let mut gpu_probe = anvil_wasm::WasmProbe::empty();
    gpu_probe.webgpu = true;
    let (hw_dgpu, host_dgpu) =
        AnvilHostProfile::resolve_with_wasm_probe(gpu_probe, &AnvilAdapterLimits::desktop_discrete());
    assert_eq!(hw_dgpu, anvil_core::AnvilHwProfile::H4);
    assert_eq!(host_dgpu.to_portal_runtime_tier_u8(false), 4);

    // Verify WebGL2 WasmProbe resolves to H0 with shadows enabled.
    let mut gl_probe = anvil_wasm::WasmProbe::empty();
    gl_probe.webgl2 = true;
    let (hw_gl, host_gl) =
        AnvilHostProfile::resolve_with_wasm_probe(gl_probe, &AnvilAdapterLimits::webgl2_safe());
    assert_eq!(hw_gl, anvil_core::AnvilHwProfile::H0);
    assert!(host_gl.recommended_portal_policy().enable_shadows);
}
