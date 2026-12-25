//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::collections::BTreeMap;

use super::adapter_limits::AnvilAdapterLimits;
use super::harding_decision::DEFAULT_HARDING_MAX_FLASH_HZ;
use super::overrides::AnvilShaderOverrides;
use super::profile::{AnvilHostProfile, H1_WEBGPU_COMPAT_TEXTURE_UNITS};

#[inline]
const fn bool_f64(flag: bool) -> f64 {
    if flag {
        1.0
    } else {
        0.0
    }
}

/// Deterministically select [`AnvilHostProfile`] (`H0..=H5`) and derive all 18 canonical
/// `etalon::anvil::overrides` specialization constants from live runtime adapter limits.
#[must_use]
pub fn select_anvil_host_profile(limits: &AnvilAdapterLimits) -> AnvilShaderOverrides {
    let profile = if limits.is_webgl2
        || limits.max_storage_buffers_per_shader_stage < 4
        || limits.max_texture_dimension_2d < 4096
    {
        AnvilHostProfile::H0WebGl2Safe
    } else if !limits.supports_subgroups
        || limits.max_storage_buffers_per_shader_stage < 8
        || limits.max_texture_dimension_2d < 8192
    {
        AnvilHostProfile::H1WebGpuCompat
    } else if limits.max_texture_dimension_2d < 16384
        || limits.max_compute_workgroup_size_x < 128
        || limits.max_sampled_textures_per_shader_stage < 32
    {
        AnvilHostProfile::H2MobileTile
    } else if limits.max_texture_dimension_2d >= 32768
        && limits.max_storage_buffers_per_shader_stage >= 32
        && limits.max_compute_workgroup_size_x >= 512
        && limits.max_sampled_textures_per_shader_stage >= 128
        && limits.supports_f16
        && limits.supports_bindless
        && (limits.supports_ray_query || limits.supports_mesh_shaders)
    {
        AnvilHostProfile::H5WorkstationUltra
    } else if limits.supports_ray_query
        || limits.supports_mesh_shaders
        || (limits.supports_bindless
            && limits.max_compute_workgroup_size_x >= 256
            && limits.subgroup_size >= 32)
    {
        AnvilHostProfile::H4DesktopDiscrete
    } else {
        AnvilHostProfile::H3DesktopIntegrated
    };

    let fidelity_tier = profile.default_fidelity_tier();
    let max_volumetric_steps = profile.default_max_volumetric_steps();
    let workgroup_size_y = 1u32;
    let sanctuary_vis_only_gate = true;
    let render_lens_mode = 0u32;
    let emf_output_sink_mode = 0u32;

    let (
        assurance_class,
        max_texture_units,
        max_texture_dimension_2d,
        max_storage_buffers_per_shader_stage,
        max_workgroup_size,
        subgroup_size,
        compute_enabled,
        use_dp4a,
        use_coop_matrix,
        enable_ray_query,
        enable_f16,
        enable_bindless,
        enable_mesh_shaders,
        enable_spectral_stokes_emf,
        enable_kulisch_determinism,
        morton_atlas_enabled,
        morton_atlas_tiles_per_side_log2,
        color_output_encoding,
    ) = match profile {
        AnvilHostProfile::H0WebGl2Safe => (
            3u32,
            profile.default_max_texture_units(),
            limits.max_texture_dimension_2d.clamp(1024, 4096),
            0u32,
            64u32,
            0u32,
            false,
            false,
            false,
            false,
            false,
            false,
            false,
            false,
            false,
            true,
            2u32,
            2u32,
        ),
        AnvilHostProfile::H1WebGpuCompat => {
            let wg = if limits.max_compute_workgroup_size_x == 0 {
                64
            } else {
                limits.max_compute_workgroup_size_x.clamp(64, 128)
            };
            let sampled = if limits.max_sampled_textures_per_shader_stage == 0 {
                profile.default_max_texture_units()
            } else {
                limits
                    .max_sampled_textures_per_shader_stage
                    .min(profile.default_max_texture_units())
            };
            (
                3u32,
                sampled,
                limits.max_texture_dimension_2d.clamp(4096, 8192),
                limits.max_storage_buffers_per_shader_stage.clamp(4, 16),
                wg,
                0u32,
                profile.supports_compute(),
                false,
                false,
                false,
                limits.supports_f16,
                false,
                false,
                false,
                false,
                profile.requires_morton_atlas(),
                0u32,
                0u32,
            )
        }
        AnvilHostProfile::H2MobileTile => {
            let wg = if limits.max_compute_workgroup_size_x == 0 {
                64
            } else {
                limits.max_compute_workgroup_size_x.clamp(64, 128)
            };
            let sg = if limits.subgroup_size == 0 {
                0
            } else {
                limits.subgroup_size.clamp(4, 128)
            };
            let sampled = limits
                .max_sampled_textures_per_shader_stage
                .clamp(H1_WEBGPU_COMPAT_TEXTURE_UNITS, profile.default_max_texture_units());
            (
                3u32,
                sampled,
                limits.max_texture_dimension_2d.clamp(8192, 16384),
                limits.max_storage_buffers_per_shader_stage.clamp(8, 16),
                wg,
                sg,
                profile.supports_compute(),
                false,
                false,
                false,
                limits.supports_f16,
                false,
                false,
                false,
                false,
                profile.requires_morton_atlas(),
                0u32,
                0u32,
            )
        }
        AnvilHostProfile::H3DesktopIntegrated => {
            let wg = if limits.max_compute_workgroup_size_x == 0 {
                128
            } else {
                limits.max_compute_workgroup_size_x.clamp(64, 256)
            };
            let sg = if limits.subgroup_size == 0 {
                0
            } else {
                limits.subgroup_size.clamp(4, 128)
            };
            let sampled = limits
                .max_sampled_textures_per_shader_stage
                .max(profile.default_max_texture_units());
            (
                3u32,
                sampled,
                limits.max_texture_dimension_2d.max(16384),
                limits.max_storage_buffers_per_shader_stage.max(8),
                wg,
                sg,
                profile.supports_compute(),
                true,
                false,
                limits.supports_ray_query,
                limits.supports_f16,
                limits.supports_bindless,
                limits.supports_mesh_shaders,
                true,
                false,
                profile.requires_morton_atlas(),
                0u32,
                0u32,
            )
        }
        AnvilHostProfile::H4DesktopDiscrete => {
            let wg = if limits.max_compute_workgroup_size_x == 0 {
                256
            } else {
                limits.max_compute_workgroup_size_x.clamp(64, 256)
            };
            let sg = if limits.subgroup_size == 0 {
                0
            } else {
                limits.subgroup_size.clamp(4, 128)
            };
            let sampled = limits
                .max_sampled_textures_per_shader_stage
                .max(profile.default_max_texture_units());
            (
                3u32,
                sampled,
                limits.max_texture_dimension_2d.max(16384),
                limits.max_storage_buffers_per_shader_stage.max(16),
                wg,
                sg,
                profile.supports_compute(),
                true,
                limits.supports_f16 && limits.supports_mesh_shaders,
                limits.supports_ray_query,
                limits.supports_f16,
                limits.supports_bindless,
                limits.supports_mesh_shaders,
                true,
                false,
                profile.requires_morton_atlas(),
                0u32,
                0u32,
            )
        }
        AnvilHostProfile::H5WorkstationUltra => {
            let wg = if limits.max_compute_workgroup_size_x == 0 {
                256
            } else {
                limits.max_compute_workgroup_size_x.clamp(64, 256)
            };
            let sg = if limits.subgroup_size == 0 {
                0
            } else {
                limits.subgroup_size.clamp(4, 128)
            };
            let sampled = limits
                .max_sampled_textures_per_shader_stage
                .max(profile.default_max_texture_units());
            (
                4u32,
                sampled,
                limits.max_texture_dimension_2d.max(32768),
                limits.max_storage_buffers_per_shader_stage.max(32),
                wg,
                sg,
                profile.supports_compute(),
                true,
                true,
                limits.supports_ray_query,
                limits.supports_f16,
                limits.supports_bindless,
                limits.supports_mesh_shaders,
                true,
                true,
                profile.requires_morton_atlas(),
                0u32,
                0u32,
            )
        }
    };

    let harding_max_flash_hz = DEFAULT_HARDING_MAX_FLASH_HZ;

    let mut override_map = BTreeMap::new();
    // 18 canonical `etalon::anvil::overrides` stdlib keys (exact match with `overrides.wesl`)
    override_map.insert("ANVIL_HW_PROFILE".into(), f64::from(profile.as_u32()));
    override_map.insert("FIDELITY_TIER".into(), f64::from(fidelity_tier));
    override_map.insert("ASSURANCE_CLASS".into(), f64::from(assurance_class));
    override_map.insert("WORKGROUP_SIZE".into(), f64::from(max_workgroup_size));
    override_map.insert("WORKGROUP_SIZE_X".into(), f64::from(max_workgroup_size));
    override_map.insert("WORKGROUP_SIZE_Y".into(), f64::from(workgroup_size_y));
    override_map.insert("SIMD_WIDTH".into(), f64::from(subgroup_size));
    override_map.insert("SIMD_SUBGROUP_WIDTH".into(), f64::from(subgroup_size));
    override_map.insert("USE_DP4A".into(), bool_f64(use_dp4a));
    override_map.insert("USE_COOP_MATRIX".into(), bool_f64(use_coop_matrix));
    override_map.insert("USE_HW_RT".into(), bool_f64(enable_ray_query));
    override_map.insert(
        "ENABLE_SPECTRAL_STOKES_EMF".into(),
        bool_f64(enable_spectral_stokes_emf),
    );
    override_map.insert(
        "ENABLE_KULISCH_DETERMINISM".into(),
        bool_f64(enable_kulisch_determinism),
    );
    override_map.insert(
        "SANCTUARY_VIS_ONLY_GATE".into(),
        bool_f64(sanctuary_vis_only_gate),
    );
    override_map.insert(
        "MAX_VOLUMETRIC_STEPS".into(),
        f64::from(max_volumetric_steps),
    );
    override_map.insert("RENDER_LENS_MODE".into(), f64::from(render_lens_mode));
    override_map.insert(
        "COLOR_OUTPUT_ENCODING".into(),
        f64::from(color_output_encoding),
    );
    override_map.insert(
        "EMF_OUTPUT_SINK_MODE".into(),
        f64::from(emf_output_sink_mode),
    );

    // Host capability & OUT-05/OUT-06 guard diagnostics (`ANVIL_*`)
    override_map.insert("ANVIL_MAX_TEXTURE_UNITS".into(), f64::from(max_texture_units));
    override_map.insert(
        "ANVIL_MAX_TEXTURE_DIM_2D".into(),
        f64::from(max_texture_dimension_2d),
    );
    override_map.insert(
        "ANVIL_MAX_STORAGE_BUFFERS".into(),
        f64::from(max_storage_buffers_per_shader_stage),
    );
    override_map.insert("ANVIL_ENABLE_COMPUTE".into(), bool_f64(compute_enabled));
    override_map.insert("ANVIL_MAX_WORKGROUP_SIZE".into(), f64::from(max_workgroup_size));
    override_map.insert("ANVIL_SUBGROUP_SIZE".into(), f64::from(subgroup_size));
    override_map.insert("ANVIL_ENABLE_RAY_QUERY".into(), bool_f64(enable_ray_query));
    override_map.insert("ANVIL_ENABLE_F16".into(), bool_f64(enable_f16));
    override_map.insert("ANVIL_ENABLE_BINDLESS".into(), bool_f64(enable_bindless));
    override_map.insert(
        "ANVIL_ENABLE_MESH_SHADERS".into(),
        bool_f64(enable_mesh_shaders),
    );
    override_map.insert(
        "ANVIL_OUT05_HARDING_MAX_HZ".into(),
        f64::from(harding_max_flash_hz),
    );
    override_map.insert(
        "ANVIL_OUT06_MORTON_ATLAS".into(),
        bool_f64(morton_atlas_enabled),
    );
    override_map.insert(
        "ANVIL_OUT06_ATLAS_SIDE_LOG2".into(),
        f64::from(morton_atlas_tiles_per_side_log2),
    );

    AnvilShaderOverrides {
        profile,
        fidelity_tier,
        assurance_class,
        max_texture_units,
        max_texture_dimension_2d,
        max_storage_buffers_per_shader_stage,
        max_workgroup_size,
        workgroup_size_y,
        subgroup_size,
        compute_enabled,
        use_dp4a,
        use_coop_matrix,
        enable_ray_query,
        enable_f16,
        enable_bindless,
        enable_mesh_shaders,
        enable_spectral_stokes_emf,
        enable_kulisch_determinism,
        sanctuary_vis_only_gate,
        harding_max_flash_hz,
        morton_atlas_enabled,
        morton_atlas_tiles_per_side_log2,
        max_volumetric_steps,
        render_lens_mode,
        color_output_encoding,
        emf_output_sink_mode,
        override_map,
    }
}
