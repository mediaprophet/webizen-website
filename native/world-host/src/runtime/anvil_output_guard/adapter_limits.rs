//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

use super::profile::{H0_WEBGL2_MAX_TEXTURE_UNITS, H1_WEBGPU_COMPAT_TEXTURE_UNITS};

/// Live runtime GPU adapter limits & capability flags used to select an [`super::AnvilHostProfile`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnvilAdapterLimits {
    pub max_texture_dimension_2d: u32,
    pub max_storage_buffers_per_shader_stage: u32,
    pub is_webgl2: bool,
    pub supports_subgroups: bool,
    pub max_compute_workgroup_size_x: u32,
    pub max_sampled_textures_per_shader_stage: u32,
    pub subgroup_size: u32,
    pub supports_ray_query: bool,
    pub supports_f16: bool,
    pub supports_bindless: bool,
    pub supports_mesh_shaders: bool,
}

impl Default for AnvilAdapterLimits {
    /// Conservative WebGPU-compat baseline (`H1WebGpuCompat`).
    fn default() -> Self {
        Self::webgpu_compat()
    }
}

impl AnvilAdapterLimits {
    /// Construct adapter limits directly from the four primary runtime capability probes.
    #[must_use]
    pub const fn from_core_limits(
        max_texture_dimension_2d: u32,
        max_storage_buffers_per_shader_stage: u32,
        is_webgl2: bool,
        supports_subgroups: bool,
    ) -> Self {
        let is_webgl2_tier =
            is_webgl2 || max_storage_buffers_per_shader_stage < 4 || max_texture_dimension_2d < 4096;
        let is_compat_tier = !is_webgl2_tier
            && (!supports_subgroups
                || max_storage_buffers_per_shader_stage < 8
                || max_texture_dimension_2d < 8192);
        let is_mobile_tile = !is_webgl2_tier && !is_compat_tier && max_texture_dimension_2d < 16384;
        Self {
            max_texture_dimension_2d,
            max_storage_buffers_per_shader_stage,
            is_webgl2,
            supports_subgroups,
            max_compute_workgroup_size_x: if is_webgl2_tier {
                0
            } else if is_compat_tier {
                64
            } else if is_mobile_tile {
                128
            } else {
                256
            },
            max_sampled_textures_per_shader_stage: if is_webgl2_tier {
                H0_WEBGL2_MAX_TEXTURE_UNITS
            } else if is_compat_tier {
                H1_WEBGPU_COMPAT_TEXTURE_UNITS
            } else if is_mobile_tile {
                32
            } else {
                64
            },
            subgroup_size: if is_webgl2_tier || is_compat_tier || !supports_subgroups {
                0
            } else if is_mobile_tile {
                16
            } else {
                32
            },
            supports_ray_query: false,
            supports_f16: !is_webgl2_tier && !is_compat_tier,
            supports_bindless: false,
            supports_mesh_shaders: false,
        }
    }

    /// Canonical `H0WebGl2Safe` adapter limits (`14` texture units, no storage buffers, no subgroups).
    #[must_use]
    pub const fn webgl2_safe() -> Self {
        Self {
            max_texture_dimension_2d: 4096,
            max_storage_buffers_per_shader_stage: 0,
            is_webgl2: true,
            supports_subgroups: false,
            max_compute_workgroup_size_x: 0,
            max_sampled_textures_per_shader_stage: H0_WEBGL2_MAX_TEXTURE_UNITS,
            subgroup_size: 0,
            supports_ray_query: false,
            supports_f16: false,
            supports_bindless: false,
            supports_mesh_shaders: false,
        }
    }

    /// Canonical `H1WebGpuCompat` adapter limits (`16` sampled/storage textures, compute enabled, no subgroups).
    #[must_use]
    pub const fn webgpu_compat() -> Self {
        Self {
            max_texture_dimension_2d: 8192,
            max_storage_buffers_per_shader_stage: 16,
            is_webgl2: false,
            supports_subgroups: false,
            max_compute_workgroup_size_x: 64,
            max_sampled_textures_per_shader_stage: H1_WEBGPU_COMPAT_TEXTURE_UNITS,
            subgroup_size: 0,
            supports_ray_query: false,
            supports_f16: false,
            supports_bindless: false,
            supports_mesh_shaders: false,
        }
    }

    /// Canonical `H2MobileTile` adapter limits (mobile/tile WebGPU with subgroups).
    #[must_use]
    pub const fn mobile_tile() -> Self {
        Self {
            max_texture_dimension_2d: 8192,
            max_storage_buffers_per_shader_stage: 8,
            is_webgl2: false,
            supports_subgroups: true,
            max_compute_workgroup_size_x: 128,
            max_sampled_textures_per_shader_stage: 32,
            subgroup_size: 16,
            supports_ray_query: false,
            supports_f16: true,
            supports_bindless: false,
            supports_mesh_shaders: false,
        }
    }

    /// Canonical `H3DesktopIntegrated` adapter limits (unified-memory desktop iGPU / APU).
    #[must_use]
    pub const fn desktop_integrated() -> Self {
        Self {
            max_texture_dimension_2d: 16384,
            max_storage_buffers_per_shader_stage: 16,
            is_webgl2: false,
            supports_subgroups: true,
            max_compute_workgroup_size_x: 128,
            max_sampled_textures_per_shader_stage: 64,
            subgroup_size: 16,
            supports_ray_query: false,
            supports_f16: true,
            supports_bindless: false,
            supports_mesh_shaders: false,
        }
    }

    /// Canonical `H4DesktopDiscrete` adapter limits (discrete Vulkan/DX12/Metal desktop GPU).
    #[must_use]
    pub const fn desktop_discrete() -> Self {
        Self {
            max_texture_dimension_2d: 16384,
            max_storage_buffers_per_shader_stage: 16,
            is_webgl2: false,
            supports_subgroups: true,
            max_compute_workgroup_size_x: 256,
            max_sampled_textures_per_shader_stage: 64,
            subgroup_size: 32,
            supports_ray_query: true,
            supports_f16: true,
            supports_bindless: true,
            supports_mesh_shaders: true,
        }
    }

    /// Canonical desktop-native adapter limits (selects `H4DesktopDiscrete`).
    #[must_use]
    pub const fn desktop_native() -> Self {
        Self::desktop_discrete()
    }

    /// Canonical `H5WorkstationUltra` adapter limits (workstation / cinema multi-GPU / A100/H100).
    #[must_use]
    pub const fn workstation_ultra() -> Self {
        Self {
            max_texture_dimension_2d: 32768,
            max_storage_buffers_per_shader_stage: 32,
            is_webgl2: false,
            supports_subgroups: true,
            max_compute_workgroup_size_x: 1024,
            max_sampled_textures_per_shader_stage: 128,
            subgroup_size: 32,
            supports_ray_query: true,
            supports_f16: true,
            supports_bindless: true,
            supports_mesh_shaders: true,
        }
    }
}
