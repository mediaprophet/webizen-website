//! Anvil Host Profile Specialization (`H0`..`H5`), `OUT-05` ITU-R BT.1702 Harding
//! Flash Guard (`< 3.0 Hz`), and `OUT-06` Morton Z-Order 2D Atlas Packing.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
//!
//! Platform-neutral runtime module compiling cleanly on both native targets and
//! `wasm32-unknown-unknown`. Mirrors Etalon's `etalon::anvil::overrides` specialization
//! constants (`overrides.wesl` / `anvil_bridge.rs`) and `output_adaptation_out01_06.wgsl`
//! (`OUT-05` / `OUT-06`) contracts.

use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::plenum_render_governor::{
    PlenumQualityGovernor, QualityGovernorCeiling, QualityStepAction, RenderBackendKind,
    GOVERNOR_REDUCED_DPR_SCALE,
};

/// Canonical default maximum Harding flash rate (`< 3.0 Hz`, duty-of-care headroom at `2.95 Hz`).
pub const DEFAULT_HARDING_MAX_FLASH_HZ: f32 = 2.95;

/// Strict ITU-R BT.1702 ceiling (Hz).
pub const ITU_BT1702_HARDING_CEILING_HZ: f32 = 3.0;

/// Minimum opposing relative-luminance transition (`|ΔY| >= 0.10`) counted as a flash edge.
pub const HARDING_MIN_LUMA_DELTA: f32 = 0.10;

/// Darker-frame relative luminance ceiling (`Y_dark <= 0.80`) under ITU-R BT.1702.
pub const HARDING_DARKER_LUMA_CEILING: f32 = 0.80;

/// Minimum saturated-red transition delta (`|Δ(R - max(G, B))| >= 0.20`) under ITU-R BT.1702.
pub const HARDING_MIN_RED_DELTA: f32 = 0.20;

/// Maximum safe single-step relative luminance slew when damping an active flash (`< 0.10`).
pub const HARDING_DAMPED_MAX_LUMA_STEP: f32 = 0.085;

/// Maximum texture units guaranteed on WebGL2 GLSL ES 3.00 (`H0WebGl2Safe`).
pub const H0_WEBGL2_MAX_TEXTURE_UNITS: u32 = 14;

/// Baseline sampled/storage texture units on WebGPU compat (`H1WebGpuCompat`).
pub const H1_WEBGPU_COMPAT_TEXTURE_UNITS: u32 = 16;

/// Exact ordered list of all 18 canonical `etalon::anvil::overrides` constants (`overrides.wesl`).
pub const ETALON_ANVIL_OVERRIDE_NAMES: [&str; 18] = [
    "ANVIL_HW_PROFILE",
    "FIDELITY_TIER",
    "ASSURANCE_CLASS",
    "WORKGROUP_SIZE",
    "WORKGROUP_SIZE_X",
    "WORKGROUP_SIZE_Y",
    "SIMD_WIDTH",
    "SIMD_SUBGROUP_WIDTH",
    "USE_DP4A",
    "USE_COOP_MATRIX",
    "USE_HW_RT",
    "ENABLE_SPECTRAL_STOKES_EMF",
    "ENABLE_KULISCH_DETERMINISM",
    "SANCTUARY_VIS_ONLY_GATE",
    "MAX_VOLUMETRIC_STEPS",
    "RENDER_LENS_MODE",
    "COLOR_OUTPUT_ENCODING",
    "EMF_OUTPUT_SINK_MODE",
];

/// Canonical runtime Anvil host hardware specialization tier (`H0`..`H5`).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AnvilHostProfile {
    /// `H0`: WebGL2 GLSL ES 3.00 safe tier (`14` texture units, zero fragment storage buffers,
    /// zero subgroups, `OUT-06` 2D Morton atlas fallback).
    H0WebGl2Safe = 0,
    /// `H1`: WebGPU compatibility / subgroup-free tier (`16` storage/sampled textures,
    /// compute enabled, zero subgroups).
    H1WebGpuCompat = 1,
    /// `H2`: Mobile / tile-based WebGPU tier (`32` texture units, compute enabled,
    /// `<= 48` volumetric steps).
    H2MobileTile = 2,
    /// `H3`: Desktop integrated / unified-memory GPU (`64` texture units, DP4A,
    /// `<= 64` volumetric steps, spectral Stokes EMF).
    H3DesktopIntegrated = 3,
    /// `H4`: Desktop discrete GPU (`64` texture units, hardware RT / cooperative matrix capable,
    /// `<= 96` volumetric steps).
    H4DesktopDiscrete = 4,
    /// `H5`: Workstation ultra / cinema tier (`128` texture units, Kulisch determinism,
    /// `<= 128` volumetric steps).
    H5WorkstationUltra = 5,
}

impl AnvilHostProfile {
    /// Integer tier index (`0..=5`) matching `ANVIL_HW_PROFILE`.
    #[must_use]
    pub const fn as_u32(self) -> u32 {
        self as u32
    }

    /// Canonical short tier identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::H0WebGl2Safe => "H0-webgl2-safe",
            Self::H1WebGpuCompat => "H1-webgpu-compat",
            Self::H2MobileTile => "H2-mobile-tile",
            Self::H3DesktopIntegrated => "H3-desktop-integrated",
            Self::H4DesktopDiscrete => "H4-desktop-discrete",
            Self::H5WorkstationUltra => "H5-workstation-ultra",
        }
    }

    /// Texture unit cap enforced for this tier.
    #[must_use]
    pub const fn default_max_texture_units(self) -> u32 {
        match self {
            Self::H0WebGl2Safe => H0_WEBGL2_MAX_TEXTURE_UNITS,
            Self::H1WebGpuCompat => H1_WEBGPU_COMPAT_TEXTURE_UNITS,
            Self::H2MobileTile => 32,
            Self::H3DesktopIntegrated => 64,
            Self::H4DesktopDiscrete => 64,
            Self::H5WorkstationUltra => 128,
        }
    }

    /// Default volumetric march step cap (`MAX_VOLUMETRIC_STEPS`) for this tier.
    #[must_use]
    pub const fn default_max_volumetric_steps(self) -> u32 {
        match self {
            Self::H0WebGl2Safe => 24,
            Self::H1WebGpuCompat => 31,
            Self::H2MobileTile => 48,
            Self::H3DesktopIntegrated => 64,
            Self::H4DesktopDiscrete => 96,
            Self::H5WorkstationUltra => 128,
        }
    }

    /// Default Etalon `FIDELITY_TIER` (`1..=5`) for this tier.
    #[must_use]
    pub const fn default_fidelity_tier(self) -> u32 {
        match self {
            Self::H0WebGl2Safe => 1,
            Self::H1WebGpuCompat => 2,
            Self::H2MobileTile => 2,
            Self::H3DesktopIntegrated => 3,
            Self::H4DesktopDiscrete => 4,
            Self::H5WorkstationUltra => 5,
        }
    }

    /// Returns `true` when fragment shaders may bind `var<storage, read>` buffers directly.
    #[must_use]
    pub const fn supports_fragment_storage_buffers(self) -> bool {
        !matches!(self, Self::H0WebGl2Safe)
    }

    /// Returns `true` when compute dispatches are supported on this tier.
    #[must_use]
    pub const fn supports_compute(self) -> bool {
        !matches!(self, Self::H0WebGl2Safe)
    }

    /// Returns `true` when `OUT-06` 2D Morton atlas packing is required for texture-unit compaction.
    #[must_use]
    pub const fn requires_morton_atlas(self) -> bool {
        matches!(self, Self::H0WebGl2Safe)
    }

    /// Parse a short profile selector (`"H0"`..`"H5"`) or full canonical label (`"H3-desktop-integrated"`).
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        match code.trim() {
            "H0" | "h0" | "H0-webgl2-safe" => Some(Self::H0WebGl2Safe),
            "H1" | "h1" | "H1-webgpu-compat" => Some(Self::H1WebGpuCompat),
            "H2" | "h2" | "H2-mobile-tile" => Some(Self::H2MobileTile),
            "H3" | "h3" | "H3-desktop-integrated" => Some(Self::H3DesktopIntegrated),
            "H4" | "h4" | "H4-desktop-discrete" => Some(Self::H4DesktopDiscrete),
            "H5" | "h5" | "H5-workstation-ultra" => Some(Self::H5WorkstationUltra),
            _ => None,
        }
    }

    /// Canonical [`AnvilAdapterLimits`] preset corresponding to this profile.
    #[must_use]
    pub const fn canonical_adapter_limits(self) -> AnvilAdapterLimits {
        match self {
            Self::H0WebGl2Safe => AnvilAdapterLimits::webgl2_safe(),
            Self::H1WebGpuCompat => AnvilAdapterLimits::webgpu_compat(),
            Self::H2MobileTile => AnvilAdapterLimits::mobile_tile(),
            Self::H3DesktopIntegrated => AnvilAdapterLimits::desktop_integrated(),
            Self::H4DesktopDiscrete => AnvilAdapterLimits::desktop_discrete(),
            Self::H5WorkstationUltra => AnvilAdapterLimits::workstation_ultra(),
        }
    }

    /// Map this hardware profile to the corresponding [`RenderBackendKind`] for frame-time governing.
    #[must_use]
    pub const fn render_backend_kind(self) -> RenderBackendKind {
        match self {
            Self::H0WebGl2Safe => RenderBackendKind::DesktopWebGl2,
            Self::H1WebGpuCompat => RenderBackendKind::DesktopWebGpu,
            Self::H2MobileTile => RenderBackendKind::MobileWebGpu,
            Self::H3DesktopIntegrated | Self::H4DesktopDiscrete => RenderBackendKind::DesktopWebGpu,
            Self::H5WorkstationUltra => RenderBackendKind::NativeEtalon,
        }
    }

    /// Concrete `QualiaPortal` render-pass, DPR, texture-dimension, and water-quality policy for this profile.
    #[must_use]
    pub const fn recommended_portal_policy(self) -> AnvilPortalPolicy {
        match self {
            Self::H0WebGl2Safe => AnvilPortalPolicy {
                profile: self,
                enable_ssao: false,
                ssao_sample_count: 0,
                enable_temporal_cie_xyz: false,
                enable_shadows: false,
                water_quality: 0,
                max_dpr: 1.0,
                max_texture_dim: 1024,
                max_render_dim: 1600,
            },
            Self::H1WebGpuCompat => AnvilPortalPolicy {
                profile: self,
                enable_ssao: false,
                ssao_sample_count: 0,
                enable_temporal_cie_xyz: false,
                enable_shadows: false,
                water_quality: 0,
                max_dpr: 1.0,
                max_texture_dim: 1024,
                max_render_dim: 1280,
            },
            Self::H2MobileTile => AnvilPortalPolicy {
                profile: self,
                enable_ssao: false,
                ssao_sample_count: 0,
                enable_temporal_cie_xyz: false,
                enable_shadows: false,
                water_quality: 0,
                max_dpr: 1.25,
                max_texture_dim: 512,
                max_render_dim: 1600,
            },
            Self::H3DesktopIntegrated => AnvilPortalPolicy {
                profile: self,
                enable_ssao: false,
                ssao_sample_count: 0,
                enable_temporal_cie_xyz: false,
                enable_shadows: false,
                water_quality: 1,
                max_dpr: 1.0,
                max_texture_dim: 1024,
                max_render_dim: 1920,
            },
            Self::H4DesktopDiscrete => AnvilPortalPolicy {
                profile: self,
                enable_ssao: true,
                ssao_sample_count: 8,
                enable_temporal_cie_xyz: true,
                enable_shadows: true,
                water_quality: 2,
                max_dpr: 1.5,
                max_texture_dim: 2048,
                max_render_dim: 4096,
            },
            Self::H5WorkstationUltra => AnvilPortalPolicy {
                profile: self,
                enable_ssao: true,
                ssao_sample_count: 16,
                enable_temporal_cie_xyz: true,
                enable_shadows: true,
                water_quality: 2,
                max_dpr: 2.0,
                max_texture_dim: 4096,
                max_render_dim: 4096,
            },
        }
    }

    /// Derive the [`QualityGovernorCeiling`] enforcing this hardware profile's upper pass bounds.
    #[must_use]
    pub const fn governor_ceiling(self) -> QualityGovernorCeiling {
        let p = self.recommended_portal_policy();
        QualityGovernorCeiling {
            allow_ssao: p.enable_ssao,
            max_water_quality: p.water_quality,
            allow_temporal: p.enable_temporal_cie_xyz,
            max_dpr_scale: 1.0,
            min_dpr_scale: GOVERNOR_REDUCED_DPR_SCALE,
        }
    }
}

/// Live `QualiaPortal` GPU pass, DPR, texture-ceiling, and water-tier configuration associated
/// with an [`AnvilHostProfile`] (`H0..=H5`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnvilPortalPolicy {
    pub profile: AnvilHostProfile,
    pub enable_ssao: bool,
    pub ssao_sample_count: u32,
    pub enable_temporal_cie_xyz: bool,
    pub enable_shadows: bool,
    pub water_quality: u32,
    pub max_dpr: f64,
    pub max_texture_dim: u32,
    pub max_render_dim: u32,
}

/// Live runtime GPU adapter limits & capability flags used to select an [`AnvilHostProfile`].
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

/// Resolved Anvil shader specialization overrides and canonical override constant map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnvilShaderOverrides {
    pub profile: AnvilHostProfile,
    pub fidelity_tier: u32,
    pub assurance_class: u32,
    pub max_texture_units: u32,
    pub max_texture_dimension_2d: u32,
    pub max_storage_buffers_per_shader_stage: u32,
    pub max_workgroup_size: u32,
    pub workgroup_size_y: u32,
    pub subgroup_size: u32,
    pub compute_enabled: bool,
    pub use_dp4a: bool,
    pub use_coop_matrix: bool,
    pub enable_ray_query: bool,
    pub enable_f16: bool,
    pub enable_bindless: bool,
    pub enable_mesh_shaders: bool,
    pub enable_spectral_stokes_emf: bool,
    pub enable_kulisch_determinism: bool,
    pub sanctuary_vis_only_gate: bool,
    pub harding_max_flash_hz: f32,
    pub morton_atlas_enabled: bool,
    pub morton_atlas_tiles_per_side_log2: u32,
    pub max_volumetric_steps: u32,
    pub render_lens_mode: u32,
    pub color_output_encoding: u32,
    pub emf_output_sink_mode: u32,
    pub override_map: BTreeMap<String, f64>,
}

impl AnvilShaderOverrides {
    /// Lookup an override constant value by exact `ANVIL_*` or `etalon::anvil::overrides` key.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<f64> {
        self.override_map.get(key).copied()
    }

    /// Emit strictly the 18 canonical `etalon::anvil::overrides` declarations matching `overrides.wesl`.
    #[must_use]
    pub fn to_etalon_overrides_block(&self) -> String {
        format!(
            concat!(
                "override ANVIL_HW_PROFILE: u32 = {}u;\n",
                "override FIDELITY_TIER: u32 = {}u;\n",
                "override ASSURANCE_CLASS: u32 = {}u;\n",
                "override WORKGROUP_SIZE: u32 = {}u;\n",
                "override WORKGROUP_SIZE_X: u32 = {}u;\n",
                "override WORKGROUP_SIZE_Y: u32 = {}u;\n",
                "override SIMD_WIDTH: u32 = {}u;\n",
                "override SIMD_SUBGROUP_WIDTH: u32 = {}u;\n",
                "override USE_DP4A: bool = {};\n",
                "override USE_COOP_MATRIX: bool = {};\n",
                "override USE_HW_RT: bool = {};\n",
                "override ENABLE_SPECTRAL_STOKES_EMF: bool = {};\n",
                "override ENABLE_KULISCH_DETERMINISM: bool = {};\n",
                "override SANCTUARY_VIS_ONLY_GATE: bool = {};\n",
                "override MAX_VOLUMETRIC_STEPS: u32 = {}u;\n",
                "override RENDER_LENS_MODE: u32 = {}u;\n",
                "override COLOR_OUTPUT_ENCODING: u32 = {}u;\n",
                "override EMF_OUTPUT_SINK_MODE: u32 = {}u;\n"
            ),
            self.profile.as_u32(),
            self.fidelity_tier,
            self.assurance_class,
            self.max_workgroup_size,
            self.max_workgroup_size,
            self.workgroup_size_y,
            self.subgroup_size,
            self.subgroup_size,
            self.use_dp4a,
            self.use_coop_matrix,
            self.enable_ray_query,
            self.enable_spectral_stokes_emf,
            self.enable_kulisch_determinism,
            self.sanctuary_vis_only_gate,
            self.max_volumetric_steps,
            self.render_lens_mode,
            self.color_output_encoding,
            self.emf_output_sink_mode,
        )
    }

    /// Emit all 18 canonical `etalon::anvil::overrides` constants plus host `ANVIL_*` diagnostics.
    #[must_use]
    pub fn to_wgsl_override_block(&self) -> String {
        let mut block = self.to_etalon_overrides_block();
        block.push_str(&format!(
            concat!(
                "override ANVIL_MAX_WORKGROUP_SIZE: u32 = {}u;\n",
                "override ANVIL_SUBGROUP_SIZE: u32 = {}u;\n",
                "override ANVIL_ENABLE_RAY_QUERY: bool = {};\n",
                "override ANVIL_ENABLE_F16: bool = {};\n",
                "override ANVIL_ENABLE_BINDLESS: bool = {};\n",
                "override ANVIL_ENABLE_MESH_SHADERS: bool = {};\n",
                "override ANVIL_OUT05_HARDING_MAX_HZ: f32 = {:.4};\n",
                "override ANVIL_OUT06_MORTON_ATLAS: bool = {};\n"
            ),
            self.max_workgroup_size,
            self.subgroup_size,
            self.enable_ray_query,
            self.enable_f16,
            self.enable_bindless,
            self.enable_mesh_shaders,
            self.harding_max_flash_hz,
            self.morton_atlas_enabled,
        ));
        block
    }
}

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

/// Linear RGB primary space used when converting RGB frames into ITU-R BT.1702 relative luminance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ColorPrimaries {
    /// ITU-R BT.709 / linear sRGB primaries (`Y = 0.2126729 R + 0.7151522 G + 0.0721750 B`).
    #[default]
    Bt709,
    /// ITU-R BT.2020 wide-gamut primaries (`Y = 0.2627002 R + 0.6779981 G + 0.0593017 B`).
    Bt2020,
}

impl ColorPrimaries {
    /// Compute linear relative luminance `Y` from finite, non-negative linear RGB.
    #[must_use]
    pub fn relative_luminance(self, linear_rgb: [f32; 3]) -> f32 {
        let r = sanitize_nonneg(linear_rgb[0]);
        let g = sanitize_nonneg(linear_rgb[1]);
        let b = sanitize_nonneg(linear_rgb[2]);
        let y_lin = match self {
            Self::Bt709 => 0.212_672_9 * r + 0.715_152_2 * g + 0.072_175_0 * b,
            Self::Bt2020 => 0.262_700_2 * r + 0.677_998_1 * g + 0.059_301_7 * b,
        };
        // Identity on SDR [0, 1]; smoothly compressed into [0, 1] above reference white.
        if y_lin <= 1.0 {
            y_lin
        } else {
            let excess = y_lin - 1.0;
            1.0 - (0.001 / (1.0 + excess))
        }
    }
}

#[inline]
fn sanitize_nonneg(v: f32) -> f32 {
    if v.is_finite() {
        v.max(0.0)
    } else {
        0.0
    }
}

#[inline]
fn compute_saturated_red_metrics(linear_rgb: [f32; 3]) -> (f32, bool) {
    let r = sanitize_nonneg(linear_rgb[0]).min(1.0);
    let g = sanitize_nonneg(linear_rgb[1]).min(1.0);
    let b = sanitize_nonneg(linear_rgb[2]).min(1.0);
    let red_excess = r - g.max(b);
    let sum = (r + g + b).max(1.0e-5);
    let is_saturated_red = r >= HARDING_MIN_RED_DELTA && (r / sum) >= 0.80;
    (red_excess, is_saturated_red)
}

/// Real-time decision produced by [`HardingFlashGuard`] for an incoming frame.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HardingFrameDecision {
    pub requested_luminance: f32,
    pub emitted_luminance: f32,
    /// Multiplicative luminance damping scale factor strictly in `(0.0, 1.0]`.
    pub clamp_scale: f32,
    /// Temporal blend weight toward incoming frame (`1.0` = full incoming, `< 1.0` = slewed toward prev).
    pub temporal_blend: f32,
    /// Current 1.0-second rolling flash rate (Hz) after evaluating this frame.
    pub observed_flash_hz: f32,
    /// Projected 1.0-second flash rate (Hz) if the incoming transition were emitted unclamped.
    pub projected_flash_hz: f32,
    /// Number of active opposing transitions in the rolling 1.0-second window.
    pub transitions_in_window: u32,
    /// `true` when this frame was smoothly damped to uphold `< max_flash_hz`.
    pub clamped: bool,
    pub luma_flash_clamped: bool,
    pub red_flash_clamped: bool,
    pub red_delta: f32,
    /// Target damped saturated-red excess (`R - max(G, B)`) after regulation.
    #[serde(default)]
    pub emitted_red_excess: f32,
    /// Color primary space used when evaluating luminance.
    #[serde(default)]
    pub primaries: ColorPrimaries,
}

impl HardingFrameDecision {
    /// Apply the guard decision to a frame's linear RGB pixel or mean color, optionally
    /// blending with the previous frame when available for bidirectional bright<->dark slewing.
    #[must_use]
    pub fn apply_to_rgb(&self, curr_rgb: [f32; 3], prev_rgb: Option<[f32; 3]>) -> [f32; 3] {
        let c = [
            sanitize_nonneg(curr_rgb[0]),
            sanitize_nonneg(curr_rgb[1]),
            sanitize_nonneg(curr_rgb[2]),
        ];
        if !self.clamped {
            return c;
        }
        if let Some(prev) = prev_rgb {
            let p = [
                sanitize_nonneg(prev[0]),
                sanitize_nonneg(prev[1]),
                sanitize_nonneg(prev[2]),
            ];
            let t = self.temporal_blend.clamp(0.0, 1.0);
            return [
                p[0] + (c[0] - p[0]) * t,
                p[1] + (c[1] - p[1]) * t,
                p[2] + (c[2] - p[2]) * t,
            ];
        }

        let mut out = c;

        // 1. Luminance regulation without `prev_rgb`:
        //    - Falling flash (`dy < 0.0`, i.e. `emitted_luminance > requested_luminance`):
        //      slew dark `curr_rgb` UPWARD toward `emitted_luminance` (NEVER multiply dark pixels by `< 1.0`).
        //    - Rising flash (`emitted_luminance <= requested_luminance`):
        //      damp bright pixels cleanly down toward `emitted_luminance`.
        if self.luma_flash_clamped {
            let target_y = self.emitted_luminance.clamp(0.0, 1.0);
            let curr_y = self.primaries.relative_luminance(out);
            if self.emitted_luminance > self.requested_luminance {
                if curr_y < target_y {
                    let alpha = ((target_y - curr_y) / (1.0 - curr_y).max(1.0e-5)).clamp(0.0, 1.0);
                    out = [
                        out[0] + (1.0 - out[0]).max(0.0) * alpha,
                        out[1] + (1.0 - out[1]).max(0.0) * alpha,
                        out[2] + (1.0 - out[2]).max(0.0) * alpha,
                    ];
                }
            } else {
                let s = if self.requested_luminance < 0.99 && curr_y > target_y && curr_y > 1.0e-5 {
                    (target_y / curr_y).clamp(0.01, 1.0)
                } else {
                    self.clamp_scale.clamp(0.01, 1.0)
                };
                out = [out[0] * s, out[1] * s, out[2] * s];
            }
        }

        // 2. Saturated-red excess (`R - max(G, B)`) regulation when `red_flash_clamped` is true.
        if self.red_flash_clamped {
            let gb_max = out[1].max(out[2]);
            let curr_red_excess = out[0] - gb_max;
            let target_red_excess = self.emitted_red_excess.clamp(-1.0, 1.0);
            if curr_red_excess > target_red_excess {
                let y = self.primaries.relative_luminance(out).clamp(0.0, 1.0);
                if target_red_excess >= 0.0 && curr_red_excess > 1.0e-5 {
                    let t = (1.0 - (target_red_excess / curr_red_excess)).clamp(0.0, 1.0);
                    out = [
                        out[0] + (y - out[0]) * t,
                        out[1] + (y - out[1]) * t,
                        out[2] + (y - out[2]) * t,
                    ];
                } else {
                    let neutral = [y, y, y];
                    let max_gb = neutral[1].max(neutral[2]);
                    if target_red_excess >= -max_gb {
                        let desired_r = (max_gb + target_red_excess).max(0.0);
                        out = [desired_r, neutral[1], neutral[2]];
                    } else {
                        let boosted_gb = (-target_red_excess).clamp(0.0, 1.0);
                        out = [0.0, boosted_gb.max(neutral[1]), boosted_gb.max(neutral[2])];
                    }
                }
            } else if curr_red_excess < target_red_excess {
                let desired_r = gb_max + target_red_excess;
                if desired_r <= 1.0 {
                    out[0] = desired_r.clamp(0.0, 1.0);
                } else {
                    out[0] = 1.0;
                    let cap_gb = (1.0 - target_red_excess).clamp(0.0, 1.0);
                    out[1] = out[1].min(cap_gb);
                    out[2] = out[2].min(cap_gb);
                }
            }
        }

        out
    }
}

#[derive(Clone, Copy)]
struct GuardThresholds {
    max_flash_hz: f32,
    luma_delta_threshold: f32,
    darker_luma_ceiling: f32,
    red_delta_threshold: f32,
    damped_max_luma_step: f32,
}

#[derive(Clone, Debug, Default)]
struct HardingChannelState {
    initialized: bool,
    anchor_y: f32,
    last_luma_dir: i8,
    luma_window_saturated: bool,
    anchor_red_excess: f32,
    anchor_is_sat_red: bool,
    last_red_dir: i8,
    red_window_saturated: bool,
    luma_transitions_sec: VecDeque<f64>,
    red_transitions_sec: VecDeque<f64>,
}

impl HardingChannelState {
    fn reset(&mut self) {
        self.initialized = false;
        self.anchor_y = 0.0;
        self.last_luma_dir = 0;
        self.luma_window_saturated = false;
        self.anchor_red_excess = 0.0;
        self.anchor_is_sat_red = false;
        self.last_red_dir = 0;
        self.red_window_saturated = false;
        self.luma_transitions_sec.clear();
        self.red_transitions_sec.clear();
    }

    fn prune_window(queue: &mut VecDeque<f64>, now_sec: f64) {
        const WINDOW_EPS_SEC: f64 = 1.0e-6;
        let cutoff = now_sec - 1.0 + WINDOW_EPS_SEC;
        while let Some(&front) = queue.front() {
            if front <= cutoff {
                queue.pop_front();
            } else {
                break;
            }
        }
    }

    fn evaluate(
        &mut self,
        now_sec: f64,
        curr_y: f32,
        curr_red_excess: f32,
        curr_is_sat_red: bool,
        params: GuardThresholds,
        primaries: ColorPrimaries,
    ) -> HardingFrameDecision {
        Self::prune_window(&mut self.luma_transitions_sec, now_sec);
        Self::prune_window(&mut self.red_transitions_sec, now_sec);

        if !self.initialized {
            self.initialized = true;
            self.anchor_y = curr_y;
            self.anchor_red_excess = curr_red_excess;
            self.anchor_is_sat_red = curr_is_sat_red;
            return HardingFrameDecision {
                requested_luminance: curr_y,
                emitted_luminance: curr_y,
                clamp_scale: 1.0,
                temporal_blend: 1.0,
                observed_flash_hz: 0.0,
                projected_flash_hz: 0.0,
                transitions_in_window: 0,
                clamped: false,
                luma_flash_clamped: false,
                red_flash_clamped: false,
                red_delta: 0.0,
                emitted_red_excess: curr_red_excess,
                primaries,
            };
        }

        // 1. Luminance transition evaluation (|ΔY| >= 0.10, darker <= 0.80)
        let dy = curr_y - self.anchor_y;
        let darker = curr_y.min(self.anchor_y);
        let luma_significant =
            dy.abs() >= params.luma_delta_threshold && darker <= params.darker_luma_ceiling;
        let luma_dir: i8 = if dy >= 0.0 { 1 } else { -1 };
        let luma_opposing = luma_significant && luma_dir != self.last_luma_dir;
        let luma_window_at_cap =
            (self.luma_transitions_sec.len() as f32 + 1.0) * 0.5 >= params.max_flash_hz;
        if !luma_window_at_cap {
            self.luma_window_saturated = false;
        }
        let projected_luma_hz = if luma_opposing {
            (self.luma_transitions_sec.len() as f32 + 1.0) * 0.5
        } else {
            self.luma_transitions_sec.len() as f32 * 0.5
        };

        let mut luma_flash_clamped = false;
        let mut luma_scale = 1.0f32;
        let mut luma_blend = 1.0f32;
        let mut emitted_y = curr_y;

        if luma_significant && (luma_opposing || (self.luma_window_saturated && luma_window_at_cap)) {
            if projected_luma_hz >= params.max_flash_hz
                || (self.luma_window_saturated && luma_window_at_cap)
            {
                luma_flash_clamped = true;
                self.luma_window_saturated = true;
                let max_step = params
                    .damped_max_luma_step
                    .clamp(0.01, (params.luma_delta_threshold - 0.005).max(0.01));
                luma_blend = (max_step / dy.abs().max(max_step)).clamp(0.02, 1.0);
                if dy > 0.0 {
                    let target_y = (self.anchor_y + max_step).min(curr_y).clamp(0.0, 1.0);
                    emitted_y = target_y;
                    luma_scale = (target_y / curr_y.max(1.0e-5)).clamp(0.01, 0.999);
                } else {
                    emitted_y = (self.anchor_y - max_step).max(curr_y).clamp(0.0, 1.0);
                    luma_scale = (max_step / dy.abs().max(max_step)).clamp(0.05, 0.95);
                }
                // Advance anchor to the damped emitted luminance so future deltas track real output.
                self.anchor_y = emitted_y;
            } else {
                self.luma_transitions_sec.push_back(now_sec);
                self.last_luma_dir = luma_dir;
                self.anchor_y = curr_y;
            }
        } else if luma_significant {
            // Same-direction monotonic shift (e.g. steady fade in/out): advance anchor without counting flash.
            self.anchor_y = curr_y;
        } else if self.luma_window_saturated && luma_window_at_cap {
            // Sub-threshold step emitted during an active clamped burst: keep anchor aligned to emitted output.
            self.anchor_y = curr_y;
        }

        // 2. Saturated-red transition evaluation (|Δ(R - max(G, B))| >= 0.20 with saturated red)
        let red_delta = curr_red_excess - self.anchor_red_excess;
        let red_significant = (curr_is_sat_red || self.anchor_is_sat_red)
            && red_delta.abs() >= params.red_delta_threshold;
        let red_dir: i8 = if red_delta >= 0.0 { 1 } else { -1 };
        let red_opposing = red_significant && red_dir != self.last_red_dir;
        let red_window_at_cap =
            (self.red_transitions_sec.len() as f32 + 1.0) * 0.5 >= params.max_flash_hz;
        if !red_window_at_cap {
            self.red_window_saturated = false;
        }
        let projected_red_hz = if red_opposing {
            (self.red_transitions_sec.len() as f32 + 1.0) * 0.5
        } else {
            self.red_transitions_sec.len() as f32 * 0.5
        };

        let mut red_flash_clamped = false;
        let mut red_scale = 1.0f32;
        let mut red_blend = 1.0f32;
        let mut emitted_red_excess = curr_red_excess;

        if red_significant && (red_opposing || (self.red_window_saturated && red_window_at_cap)) {
            if projected_red_hz >= params.max_flash_hz
                || (self.red_window_saturated && red_window_at_cap)
            {
                red_flash_clamped = true;
                self.red_window_saturated = true;
                let max_red_step = (params.red_delta_threshold * 0.85)
                    .clamp(0.05, (params.red_delta_threshold - 0.005).max(0.05));
                let ratio =
                    (max_red_step / red_delta.abs().max(max_red_step)).clamp(0.05, 0.95);
                red_blend = ratio;
                red_scale = ratio;
                emitted_red_excess = if red_delta > 0.0 {
                    (self.anchor_red_excess + max_red_step)
                        .min(curr_red_excess)
                        .clamp(-1.0, 1.0)
                } else {
                    (self.anchor_red_excess - max_red_step)
                        .max(curr_red_excess)
                        .clamp(-1.0, 1.0)
                };
                // Advance saturated-red anchor to the damped emitted value.
                self.anchor_red_excess = emitted_red_excess;
                self.anchor_is_sat_red =
                    curr_is_sat_red || emitted_red_excess >= params.red_delta_threshold;
            } else {
                self.red_transitions_sec.push_back(now_sec);
                self.last_red_dir = red_dir;
                self.anchor_red_excess = curr_red_excess;
                self.anchor_is_sat_red = curr_is_sat_red;
            }
        } else if red_significant {
            self.anchor_red_excess = curr_red_excess;
            self.anchor_is_sat_red = curr_is_sat_red;
        } else if self.red_window_saturated && red_window_at_cap {
            self.anchor_red_excess = curr_red_excess;
            self.anchor_is_sat_red = curr_is_sat_red;
        }

        let clamped = luma_flash_clamped || red_flash_clamped;
        let transitions_in_window = self
            .luma_transitions_sec
            .len()
            .max(self.red_transitions_sec.len()) as u32;
        let observed_flash_hz = transitions_in_window as f32 * 0.5;
        let projected_flash_hz = projected_luma_hz.max(projected_red_hz);

        let clamp_scale = if clamped {
            luma_scale.min(red_scale).clamp(0.01, 0.999)
        } else {
            1.0
        };
        let temporal_blend = if clamped {
            luma_blend.min(red_blend).clamp(0.02, 0.999)
        } else {
            1.0
        };

        HardingFrameDecision {
            requested_luminance: curr_y,
            emitted_luminance: emitted_y,
            clamp_scale,
            temporal_blend,
            observed_flash_hz,
            projected_flash_hz,
            transitions_in_window,
            clamped,
            luma_flash_clamped,
            red_flash_clamped,
            red_delta: red_delta.abs(),
            emitted_red_excess,
            primaries,
        }
    }
}

/// Real-time `OUT-05` ITU-R BT.1702 Harding (`< 3.0 Hz`) luminance & saturated-red flash guard.
///
/// Maintains rolling `1.0`-second windows of opposing relative-luminance transitions
/// (`|ΔY| >= 0.10` with darker frame `<= 0.80`) and saturated-red transitions (`R - max(G, B)`)
/// across BOTH global frame mean and a `2x2` viewport quadrant grid (`25%` ITU-R BT.1702 hazard
/// area threshold per quadrant).
#[derive(Clone, Debug)]
pub struct HardingFlashGuard {
    pub max_flash_hz: f32,
    pub luma_delta_threshold: f32,
    pub darker_luma_ceiling: f32,
    pub red_delta_threshold: f32,
    pub damped_max_luma_step: f32,
    last_time_sec: f64,
    global: HardingChannelState,
    quadrants: [HardingChannelState; 4],
    pub total_frames: u64,
    pub clamped_frames: u64,
}

impl Default for HardingFlashGuard {
    fn default() -> Self {
        Self::new(DEFAULT_HARDING_MAX_FLASH_HZ)
    }
}

impl HardingFlashGuard {
    /// Construct a guard enforcing `< max_flash_hz` (clamped safely to `[0.5, 2.99]`).
    #[must_use]
    pub fn new(max_flash_hz: f32) -> Self {
        let safe_hz = if max_flash_hz.is_finite() {
            max_flash_hz.clamp(0.5, 2.99)
        } else {
            DEFAULT_HARDING_MAX_FLASH_HZ
        };
        Self {
            max_flash_hz: safe_hz,
            luma_delta_threshold: HARDING_MIN_LUMA_DELTA,
            darker_luma_ceiling: HARDING_DARKER_LUMA_CEILING,
            red_delta_threshold: HARDING_MIN_RED_DELTA,
            damped_max_luma_step: HARDING_DAMPED_MAX_LUMA_STEP,
            last_time_sec: 0.0,
            global: HardingChannelState::default(),
            quadrants: [
                HardingChannelState::default(),
                HardingChannelState::default(),
                HardingChannelState::default(),
                HardingChannelState::default(),
            ],
            total_frames: 0,
            clamped_frames: 0,
        }
    }

    /// Reset all rolling transition history and anchors (global and all `2x2` quadrants).
    pub fn reset(&mut self) {
        self.last_time_sec = 0.0;
        self.global.reset();
        for q in &mut self.quadrants {
            q.reset();
        }
        self.total_frames = 0;
        self.clamped_frames = 0;
    }

    fn thresholds(&self) -> GuardThresholds {
        GuardThresholds {
            max_flash_hz: self.max_flash_hz,
            luma_delta_threshold: self.luma_delta_threshold,
            darker_luma_ceiling: self.darker_luma_ceiling,
            red_delta_threshold: self.red_delta_threshold,
            damped_max_luma_step: self.damped_max_luma_step,
        }
    }

    fn advance_timestamp(&mut self, timestamp_sec: f64) -> f64 {
        let now_sec = if timestamp_sec.is_finite() && timestamp_sec >= 0.0 {
            if self.global.initialized && timestamp_sec < self.last_time_sec {
                self.last_time_sec
            } else {
                timestamp_sec
            }
        } else {
            self.last_time_sec
        };
        self.last_time_sec = now_sec;
        self.total_frames = self.total_frames.saturating_add(1);
        now_sec
    }

    /// Evaluate a frame using relative luminance `Y` in `[0.0, 1.0]` (no saturated-red channel).
    pub fn evaluate_luminance(
        &mut self,
        timestamp_sec: f64,
        relative_luminance: f32,
    ) -> HardingFrameDecision {
        let y = sanitize_nonneg(relative_luminance).min(1.0);
        let now_sec = self.advance_timestamp(timestamp_sec);
        let params = self.thresholds();
        let dec = self
            .global
            .evaluate(now_sec, y, 0.0, false, params, ColorPrimaries::Bt709);
        for q in &mut self.quadrants {
            let _ = q.evaluate(now_sec, y, 0.0, false, params, ColorPrimaries::Bt709);
        }
        if dec.clamped {
            self.clamped_frames = self.clamped_frames.saturating_add(1);
        }
        dec
    }

    /// Evaluate a frame from its linear RGB color and primary space (`BT.709` or `BT.2020`).
    pub fn evaluate_rgb(
        &mut self,
        timestamp_sec: f64,
        linear_rgb: [f32; 3],
        primaries: ColorPrimaries,
    ) -> HardingFrameDecision {
        let y = primaries.relative_luminance(linear_rgb);
        let (red_excess, is_sat_red) = compute_saturated_red_metrics(linear_rgb);
        let now_sec = self.advance_timestamp(timestamp_sec);
        let params = self.thresholds();
        let dec = self
            .global
            .evaluate(now_sec, y, red_excess, is_sat_red, params, primaries);
        for q in &mut self.quadrants {
            let _ = q.evaluate(now_sec, y, red_excess, is_sat_red, params, primaries);
        }
        if dec.clamped {
            self.clamped_frames = self.clamped_frames.saturating_add(1);
        }
        dec
    }

    /// Evaluate a full RGBA frame buffer across global mean AND a `2x2` quadrant grid
    /// (each quadrant covers `25%` of the viewport — the ITU-R BT.1702 hazard area threshold).
    pub fn evaluate_rgba_frame(
        &mut self,
        timestamp_sec: f64,
        pixels_rgba: &[[f32; 4]],
        primaries: ColorPrimaries,
    ) -> HardingFrameDecision {
        if pixels_rgba.is_empty() {
            return self.evaluate_luminance(timestamp_sec, 0.0);
        }
        if let Some((w, h)) = infer_framebuffer_dims(pixels_rgba.len()) {
            return self.evaluate_rgba_frame_grid(
                timestamp_sec,
                w as u32,
                h as u32,
                pixels_rgba,
                primaries,
            );
        }
        self.evaluate_rgba_frame_grid(
            timestamp_sec,
            pixels_rgba.len() as u32,
            1,
            pixels_rgba,
            primaries,
        )
    }

    /// Evaluate a `width x height` RGBA framebuffer across global mean AND a `2x2` spatial
    /// quadrant grid (`(0,0)`, `(1,0)`, `(0,1)`, `(1,1)`), returning the worst-case hazard decision.
    pub fn evaluate_rgba_frame_grid(
        &mut self,
        timestamp_sec: f64,
        width: u32,
        height: u32,
        pixels_rgba: &[[f32; 4]],
        primaries: ColorPrimaries,
    ) -> HardingFrameDecision {
        if pixels_rgba.is_empty() {
            return self.evaluate_luminance(timestamp_sec, 0.0);
        }
        let n = pixels_rgba.len();
        if n < 4 {
            let mut sum_rgb = [0.0f64; 3];
            let mut valid_count = 0u64;
            for px in pixels_rgba {
                if px[0].is_finite() && px[1].is_finite() && px[2].is_finite() {
                    sum_rgb[0] += f64::from(px[0].max(0.0));
                    sum_rgb[1] += f64::from(px[1].max(0.0));
                    sum_rgb[2] += f64::from(px[2].max(0.0));
                    valid_count += 1;
                }
            }
            let mean_rgb = if valid_count > 0 {
                let inv = 1.0 / (valid_count as f64);
                [
                    (sum_rgb[0] * inv) as f32,
                    (sum_rgb[1] * inv) as f32,
                    (sum_rgb[2] * inv) as f32,
                ]
            } else {
                [0.0, 0.0, 0.0]
            };
            return self.evaluate_rgb(timestamp_sec, mean_rgb, primaries);
        }

        let mut global_sum = [0.0f64; 3];
        let mut global_count = 0u64;
        let mut quad_sums = [[0.0f64; 3]; 4];
        let mut quad_counts = [0u64; 4];

        let w = width as usize;
        let h = height as usize;
        let use_2d = w >= 2 && h >= 2 && w.saturating_mul(h) <= n;

        for (idx, px) in pixels_rgba.iter().enumerate() {
            if !(px[0].is_finite() && px[1].is_finite() && px[2].is_finite()) {
                continue;
            }
            let r = f64::from(px[0].max(0.0));
            let g = f64::from(px[1].max(0.0));
            let b = f64::from(px[2].max(0.0));
            global_sum[0] += r;
            global_sum[1] += g;
            global_sum[2] += b;
            global_count += 1;

            let q_idx = if use_2d {
                let x = idx % w;
                let y = (idx / w).min(h - 1);
                let qx = (x * 2) / w;
                let qy = (y * 2) / h;
                (qy.min(1) * 2) + qx.min(1)
            } else {
                ((idx * 4) / n).min(3)
            };
            quad_sums[q_idx][0] += r;
            quad_sums[q_idx][1] += g;
            quad_sums[q_idx][2] += b;
            quad_counts[q_idx] += 1;
        }

        let global_rgb = if global_count > 0 {
            let inv = 1.0 / (global_count as f64);
            [
                (global_sum[0] * inv) as f32,
                (global_sum[1] * inv) as f32,
                (global_sum[2] * inv) as f32,
            ]
        } else {
            [0.0, 0.0, 0.0]
        };

        let now_sec = self.advance_timestamp(timestamp_sec);
        let params = self.thresholds();

        let global_y = primaries.relative_luminance(global_rgb);
        let (global_red_excess, global_sat_red) = compute_saturated_red_metrics(global_rgb);
        let global_dec = self.global.evaluate(
            now_sec,
            global_y,
            global_red_excess,
            global_sat_red,
            params,
            primaries,
        );

        let mut quad_decs = [global_dec; 4];
        for qi in 0..4 {
            let q_rgb = if quad_counts[qi] > 0 {
                let inv = 1.0 / (quad_counts[qi] as f64);
                [
                    (quad_sums[qi][0] * inv) as f32,
                    (quad_sums[qi][1] * inv) as f32,
                    (quad_sums[qi][2] * inv) as f32,
                ]
            } else {
                global_rgb
            };
            let q_y = primaries.relative_luminance(q_rgb);
            let (q_red_excess, q_sat_red) = compute_saturated_red_metrics(q_rgb);
            quad_decs[qi] = self.quadrants[qi].evaluate(
                now_sec,
                q_y,
                q_red_excess,
                q_sat_red,
                params,
                primaries,
            );
        }

        let mut luma_flash_clamped = global_dec.luma_flash_clamped;
        let mut red_flash_clamped = global_dec.red_flash_clamped;
        let mut observed_flash_hz = global_dec.observed_flash_hz;
        let mut projected_flash_hz = global_dec.projected_flash_hz;
        let mut transitions_in_window = global_dec.transitions_in_window;
        let mut red_delta = global_dec.red_delta;
        let mut min_clamp_scale = global_dec.clamp_scale;
        let mut min_temporal_blend = global_dec.temporal_blend;
        let mut driver = global_dec;
        let mut driver_score = if global_dec.clamped {
            1.0 - global_dec.clamp_scale + global_dec.red_delta * 0.1
        } else {
            -1.0
        };

        for qd in quad_decs {
            luma_flash_clamped |= qd.luma_flash_clamped;
            red_flash_clamped |= qd.red_flash_clamped;
            observed_flash_hz = observed_flash_hz.max(qd.observed_flash_hz);
            projected_flash_hz = projected_flash_hz.max(qd.projected_flash_hz);
            transitions_in_window = transitions_in_window.max(qd.transitions_in_window);
            red_delta = red_delta.max(qd.red_delta);
            if qd.clamped {
                min_clamp_scale = min_clamp_scale.min(qd.clamp_scale);
                min_temporal_blend = min_temporal_blend.min(qd.temporal_blend);
                let score = 1.0 - qd.clamp_scale + qd.red_delta * 0.1;
                if score > driver_score {
                    driver = qd;
                    driver_score = score;
                }
            }
        }

        let clamped = luma_flash_clamped || red_flash_clamped;
        if clamped {
            self.clamped_frames = self.clamped_frames.saturating_add(1);
        }

        HardingFrameDecision {
            requested_luminance: driver.requested_luminance,
            emitted_luminance: driver.emitted_luminance,
            clamp_scale: if clamped {
                min_clamp_scale.clamp(0.01, 0.999)
            } else {
                1.0
            },
            temporal_blend: if clamped {
                min_temporal_blend.clamp(0.02, 0.999)
            } else {
                1.0
            },
            observed_flash_hz,
            projected_flash_hz,
            transitions_in_window,
            clamped,
            luma_flash_clamped,
            red_flash_clamped,
            red_delta,
            emitted_red_excess: driver.emitted_red_excess,
            primaries,
        }
    }
}

fn infer_framebuffer_dims(len: usize) -> Option<(usize, usize)> {
    if len < 4 {
        return None;
    }
    let mut h = (len as f64).sqrt().floor() as usize;
    while h >= 2 {
        if len % h == 0 {
            let w = len / h;
            if w >= 2 {
                return Some((w, h));
            }
        }
        h -= 1;
    }
    None
}

/// 2D integer tile coordinate decoded from a Morton Z-order index.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MortonTileCoord {
    pub x: u16,
    pub y: u16,
}

/// Bit-interleaving 2D Morton Z-order encoder (`16-bit x, 16-bit y -> u32`).
///
/// Even bits (`0, 2, 4, ...`) encode `x`; odd bits (`1, 3, 5, ...`) encode `y`.
#[must_use]
pub const fn morton_encode_2d(x: u16, y: u16) -> u32 {
    let mut mx = x as u32;
    let mut my = y as u32;
    mx = (mx | (mx << 8)) & 0x00FF_00FF;
    mx = (mx | (mx << 4)) & 0x0F0F_0F0F;
    mx = (mx | (mx << 2)) & 0x3333_3333;
    mx = (mx | (mx << 1)) & 0x5555_5555;
    my = (my | (my << 8)) & 0x00FF_00FF;
    my = (my | (my << 4)) & 0x0F0F_0F0F;
    my = (my | (my << 2)) & 0x3333_3333;
    my = (my | (my << 1)) & 0x5555_5555;
    mx | (my << 1)
}

/// Inverse 2D Morton Z-order decoder (`u32 -> MortonTileCoord { x, y }`).
#[must_use]
pub const fn morton_decode_2d(code: u32) -> MortonTileCoord {
    let mut x = code & 0x5555_5555;
    let mut y = (code >> 1) & 0x5555_5555;
    x = (x | (x >> 1)) & 0x3333_3333;
    x = (x | (x >> 2)) & 0x0F0F_0F0F;
    x = (x | (x >> 4)) & 0x00FF_00FF;
    x = (x | (x >> 8)) & 0x0000_FFFF;
    y = (y | (y >> 1)) & 0x3333_3333;
    y = (y | (y >> 2)) & 0x0F0F_0F0F;
    y = (y | (y >> 4)) & 0x00FF_00FF;
    y = (y | (y >> 8)) & 0x0000_FFFF;
    MortonTileCoord {
        x: x as u16,
        y: y as u16,
    }
}

/// Raw and half-texel-gutter-inset UV bounds for a single tile in [`MortonAtlas2D`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MortonTileUvBounds {
    pub tile_index: u32,
    pub coord: MortonTileCoord,
    pub raw_u0: f32,
    pub raw_v0: f32,
    pub raw_u1: f32,
    pub raw_v1: f32,
    pub u_min: f32,
    pub v_min: f32,
    pub u_max: f32,
    pub v_max: f32,
}

/// `OUT-06` 2D Morton Z-order atlas packer and half-texel gutter UV resolver for
/// `H0WebGl2Safe` 14-texture-unit emulation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MortonAtlas2D {
    pub atlas_width_px: u32,
    pub atlas_height_px: u32,
    pub tiles_per_side_log2: u32,
    pub gutter_texels: f32,
    occupied: Vec<bool>,
    key_to_tile: BTreeMap<String, u32>,
}

impl Default for MortonAtlas2D {
    fn default() -> Self {
        // Default 2048x2048 atlas with 4x4 (16) Morton tiles (512x512 px per tile).
        Self::new(2048, 2048, 2)
    }
}

impl MortonAtlas2D {
    /// Construct a `2^tiles_per_side_log2 x 2^tiles_per_side_log2` Morton Z-order atlas
    /// with default `0.5`-texel half-texel gutter clamping.
    #[must_use]
    pub fn new(atlas_width_px: u32, atlas_height_px: u32, tiles_per_side_log2: u32) -> Self {
        let log2 = tiles_per_side_log2.min(8);
        let side = 1u32 << log2;
        let min_atlas_px = side * 4;
        let width = atlas_width_px.max(min_atlas_px);
        let height = atlas_height_px.max(min_atlas_px);
        let cap = (side * side) as usize;
        Self {
            atlas_width_px: width,
            atlas_height_px: height,
            tiles_per_side_log2: log2,
            gutter_texels: 0.5,
            occupied: vec![false; cap],
            key_to_tile: BTreeMap::new(),
        }
    }

    /// Override the texel gutter inset (clamped to `[0.5, tile_px * 0.25]`).
    #[must_use]
    pub fn with_gutter_texels(mut self, gutter_texels: f32) -> Self {
        if gutter_texels.is_finite() {
            let side = self.tiles_per_side() as f32;
            let max_gutter = ((self.atlas_width_px.min(self.atlas_height_px) as f32) / side) * 0.25;
            self.gutter_texels = gutter_texels.clamp(0.5, max_gutter.max(0.5));
        }
        self
    }

    /// Number of tiles along each axis (`2^tiles_per_side_log2`).
    #[must_use]
    pub const fn tiles_per_side(&self) -> u32 {
        1u32 << self.tiles_per_side_log2
    }

    /// Total tile capacity (`tiles_per_side^2`).
    #[must_use]
    pub const fn tile_capacity(&self) -> u32 {
        let side = self.tiles_per_side();
        side * side
    }

    /// Width and height of one tile in atlas texels.
    #[must_use]
    pub const fn tile_pixel_size(&self) -> [u32; 2] {
        let side = self.tiles_per_side();
        [self.atlas_width_px / side, self.atlas_height_px / side]
    }

    /// Decode `tile_index` if it lies within `[0, tile_capacity())`.
    #[must_use]
    pub const fn tile_coord(&self, tile_index: u32) -> Option<MortonTileCoord> {
        let side = self.tiles_per_side();
        let coord = morton_decode_2d(tile_index);
        if (coord.x as u32) < side && (coord.y as u32) < side {
            Some(coord)
        } else {
            None
        }
    }

    /// Return the raw and half-texel-gutter-clamped UV bounds for `tile_index`.
    #[must_use]
    pub fn tile_uv_bounds(&self, tile_index: u32) -> Option<MortonTileUvBounds> {
        let coord = self.tile_coord(tile_index)?;
        let side = self.tiles_per_side() as f32;
        let tile_span = 1.0 / side;
        let raw_u0 = f32::from(coord.x) * tile_span;
        let raw_v0 = f32::from(coord.y) * tile_span;
        let raw_u1 = raw_u0 + tile_span;
        let raw_v1 = raw_v0 + tile_span;

        let half_texel_u =
            (self.gutter_texels.max(0.5) / (self.atlas_width_px as f32)).min(tile_span * 0.25);
        let half_texel_v =
            (self.gutter_texels.max(0.5) / (self.atlas_height_px as f32)).min(tile_span * 0.25);

        Some(MortonTileUvBounds {
            tile_index,
            coord,
            raw_u0,
            raw_v0,
            raw_u1,
            raw_v1,
            u_min: raw_u0 + half_texel_u,
            v_min: raw_v0 + half_texel_v,
            u_max: raw_u1 - half_texel_u,
            v_max: raw_v1 - half_texel_v,
        })
    }

    /// Checked UV lookup with half-texel gutter clamping; returns `None` if `tile_index` is out of bounds.
    #[must_use]
    pub fn try_atlas_uv_for_tile(
        &self,
        tile_index: u32,
        local_uv: [f32; 2],
    ) -> Option<[f32; 2]> {
        let bounds = self.tile_uv_bounds(tile_index)?;
        let lu = if local_uv[0].is_finite() {
            local_uv[0].clamp(0.0, 1.0)
        } else {
            0.0
        };
        let lv = if local_uv[1].is_finite() {
            local_uv[1].clamp(0.0, 1.0)
        } else {
            0.0
        };
        let u = bounds.u_min + lu * (bounds.u_max - bounds.u_min);
        let v = bounds.v_min + lv * (bounds.v_max - bounds.v_min);
        Some([u, v])
    }

    /// Map `local_uv` (`[0, 1]^2`) into `tile_index` inside the Morton Z-order atlas with
    /// half-texel gutter clamping to prevent bilinear bleed across adjacent tiles.
    #[must_use]
    pub fn atlas_uv_for_tile(&self, tile_index: u32, local_uv: [f32; 2]) -> [f32; 2] {
        let cap = self.tile_capacity().max(1);
        let safe_index = tile_index % cap;
        self.try_atlas_uv_for_tile(safe_index, local_uv)
            .unwrap_or([0.5, 0.5])
    }

    /// Map `local_uv` into one of the four `OUT-06` 2x2 sub-quadrants (`0..4`: `(0,0)`, `(1,0)`,
    /// `(0,1)`, `(1,1)`) inside `tile_index`, applying half-texel gutter clamping per sub-quadrant.
    #[must_use]
    pub fn atlas_uv_for_subquadrant(
        &self,
        tile_index: u32,
        subquadrant: u8,
        local_uv: [f32; 2],
    ) -> [f32; 2] {
        let cap = self.tile_capacity().max(1);
        let safe_index = tile_index % cap;
        let Some(bounds) = self.tile_uv_bounds(safe_index) else {
            return [0.5, 0.5];
        };
        let sub_span_u = (bounds.raw_u1 - bounds.raw_u0) * 0.5;
        let sub_span_v = (bounds.raw_v1 - bounds.raw_v0) * 0.5;
        let q = subquadrant & 3;
        let qx = f32::from(q & 1);
        let qy = f32::from((q >> 1) & 1);
        let q_u0 = bounds.raw_u0 + qx * sub_span_u;
        let q_v0 = bounds.raw_v0 + qy * sub_span_v;
        let q_u1 = q_u0 + sub_span_u;
        let q_v1 = q_v0 + sub_span_v;

        let half_u =
            (self.gutter_texels.max(0.5) / (self.atlas_width_px as f32)).min(sub_span_u * 0.25);
        let half_v =
            (self.gutter_texels.max(0.5) / (self.atlas_height_px as f32)).min(sub_span_v * 0.25);
        let u_min = q_u0 + half_u;
        let u_max = q_u1 - half_u;
        let v_min = q_v0 + half_v;
        let v_max = q_v1 - half_v;

        let lu = if local_uv[0].is_finite() {
            local_uv[0].clamp(0.0, 1.0)
        } else {
            0.0
        };
        let lv = if local_uv[1].is_finite() {
            local_uv[1].clamp(0.0, 1.0)
        } else {
            0.0
        };
        [u_min + lu * (u_max - u_min), v_min + lv * (v_max - v_min)]
    }

    /// Allocate (or return existing) Morton Z-order tile slot for `asset_key`.
    pub fn allocate_tile(&mut self, asset_key: &str) -> Option<u32> {
        if let Some(&existing) = self.key_to_tile.get(asset_key) {
            return Some(existing);
        }
        let slot = self.occupied.iter().position(|&used| !used)?;
        self.occupied[slot] = true;
        let idx = slot as u32;
        self.key_to_tile.insert(asset_key.to_string(), idx);
        Some(idx)
    }

    /// Lookup already-allocated tile index for `asset_key`.
    #[must_use]
    pub fn tile_for_key(&self, asset_key: &str) -> Option<u32> {
        self.key_to_tile.get(asset_key).copied()
    }

    /// Release an allocated tile slot for `asset_key`.
    pub fn release_tile(&mut self, asset_key: &str) -> bool {
        let Some(idx) = self.key_to_tile.remove(asset_key) else {
            return false;
        };
        if let Some(slot) = self.occupied.get_mut(idx as usize) {
            *slot = false;
        }
        true
    }

    /// Count of currently allocated Morton atlas tiles.
    #[must_use]
    pub fn allocated_tile_count(&self) -> usize {
        self.key_to_tile.len()
    }
}

/// Dynamic per-frame physical luminance & transient stimulus fed into [`AnvilOutputRuntime::evaluate_frame`]
/// (`INST-05`), replacing static 1-pixel `sky_colour` evaluation with sun-elevation glare,
/// camera angular-velocity horizon/canopy contrast estimation, and lightning/thruster transients.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnvilFrameLuminanceInput {
    pub timestamp_ms: f64,
    pub base_exposure_ev: f32,
    pub sky_rgb: [f32; 3],
    pub sun_dir_xyz: [f32; 3],
    pub sun_intensity: f32,
    pub ambient_intensity: f32,
    pub camera_yaw_rad: f32,
    pub camera_pitch_rad: f32,
    pub camera_zoom_m: f32,
    pub camera_target_xyz: [f32; 3],
    pub regime_luminance_scale: f32,
    pub lightning_intensity: f32,
    pub transient_rgb: [f32; 3],
    pub hdr_rgba16f: bool,
}

impl Default for AnvilFrameLuminanceInput {
    fn default() -> Self {
        Self {
            timestamp_ms: 0.0,
            base_exposure_ev: 0.0,
            sky_rgb: [0.36, 0.58, 0.86],
            sun_dir_xyz: [0.35, 0.72, 0.59],
            sun_intensity: 1.0,
            ambient_intensity: 0.35,
            camera_yaw_rad: 0.0,
            camera_pitch_rad: 0.18,
            camera_zoom_m: 18.0,
            camera_target_xyz: [0.0, 2.0, 0.0],
            regime_luminance_scale: 1.0,
            lightning_intensity: 0.0,
            transient_rgb: [0.0, 0.0, 0.0],
            hdr_rgba16f: false,
        }
    }
}

#[inline]
fn wrap_angle_delta_rad(delta: f32) -> f32 {
    if !delta.is_finite() {
        return 0.0;
    }
    let two_pi = std::f32::consts::TAU;
    let mut d = delta % two_pi;
    if d > std::f32::consts::PI {
        d -= two_pi;
    } else if d < -std::f32::consts::PI {
        d += two_pi;
    }
    d
}

/// Unified runtime coupling `AnvilHostProfile` (`H0..=H5`), [`PlenumQualityGovernor`],
/// [`MortonAtlas2D`], and dynamic `2x2`-quadrant [`HardingFlashGuard`] directly to live
/// `QualiaPortal` GPU pipeline controls (`WP-01`, `WP-19`, `INST-05`).
#[derive(Clone, Debug)]
pub struct AnvilOutputRuntime {
    pub overrides: AnvilShaderOverrides,
    pub portal_policy: AnvilPortalPolicy,
    pub harding_guard: HardingFlashGuard,
    pub morton_atlas: MortonAtlas2D,
    pub quality_governor: PlenumQualityGovernor,
    pub last_decision: HardingFrameDecision,
    pub last_regulated_rgb: [f32; 3],
    pub last_quad_rgba: [[f32; 4]; 4],
    pub last_quality_action: Option<QualityStepAction>,
    prev_presentation_rgb: Option<[f32; 3]>,
    prev_camera_pose: Option<(f64, f32, f32, f32, [f32; 3])>,
    profile_key: String,
    atlas_keys: Vec<String>,
    pub last_atlas_uv: [f32; 2],
    pub last_subquad_uv: [f32; 2],
    pub last_tile_morton_code: u32,
    pub base_exposure_ev: f32,
    pub base_exposure_captured: bool,
    pub exposure_damped: bool,
    pub water_surface_base: ([f32; 4], f32, f32),
    pub active_max_dpr: f64,
    pub active_max_render_dim: u32,
    pub settings_max_dpr: Option<f64>,
}

impl Default for AnvilOutputRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl AnvilOutputRuntime {
    #[must_use]
    pub fn new() -> Self {
        let overrides = select_anvil_host_profile(&AnvilAdapterLimits::default());
        let portal_policy = overrides.profile.recommended_portal_policy();
        let quality_governor = PlenumQualityGovernor::with_ceiling(
            overrides.profile.render_backend_kind(),
            overrides.profile.governor_ceiling(),
        );
        let harding_guard = HardingFlashGuard::new(overrides.harding_max_flash_hz);
        let morton_atlas = MortonAtlas2D::default().with_gutter_texels(0.5);
        let last_decision = HardingFrameDecision {
            requested_luminance: 0.0,
            emitted_luminance: 0.0,
            clamp_scale: 1.0,
            temporal_blend: 1.0,
            observed_flash_hz: 0.0,
            projected_flash_hz: 0.0,
            transitions_in_window: 0,
            clamped: false,
            luma_flash_clamped: false,
            red_flash_clamped: false,
            red_delta: 0.0,
            emitted_red_excess: 0.0,
            primaries: ColorPrimaries::Bt709,
        };
        Self {
            overrides,
            portal_policy,
            harding_guard,
            morton_atlas,
            quality_governor,
            last_decision,
            last_regulated_rgb: [0.0, 0.0, 0.0],
            last_quad_rgba: [[0.0, 0.0, 0.0, 1.0]; 4],
            last_quality_action: None,
            prev_presentation_rgb: None,
            prev_camera_pose: None,
            profile_key: String::new(),
            atlas_keys: Vec::new(),
            last_atlas_uv: [0.5, 0.5],
            last_subquad_uv: [0.5, 0.5],
            last_tile_morton_code: 0,
            base_exposure_ev: 0.0,
            base_exposure_captured: false,
            exposure_damped: false,
            water_surface_base: ([0.11, 0.16, 0.09, 0.66], 0.048, 2.15),
            active_max_dpr: portal_policy.max_dpr,
            active_max_render_dim: portal_policy.max_render_dim,
            settings_max_dpr: None,
        }
    }

    /// Synchronize [`AnvilHostProfile`], [`AnvilPortalPolicy`], [`PlenumQualityGovernor`] ceiling,
    /// and [`MortonAtlas2D`] tile allocations from resolved [`AnvilAdapterLimits`].
    /// Returns `true` whenever the profile or texture key signature changed.
    pub fn sync_from_limits(
        &mut self,
        limits: &AnvilAdapterLimits,
        texture_keys_and_roles: &[(&str, u8)],
    ) -> bool {
        let resolved = select_anvil_host_profile(limits);
        let key = format!(
            "{}:{}:{}:{}:{}",
            resolved.profile.as_str(),
            resolved.max_texture_dimension_2d,
            resolved.max_storage_buffers_per_shader_stage,
            resolved.subgroup_size,
            texture_keys_and_roles.len()
        );
        if self.profile_key == key {
            return false;
        }
        let first_sync = self.profile_key.is_empty();
        let profile_changed = first_sync || self.overrides.profile != resolved.profile;
        self.profile_key = key;

        self.portal_policy = resolved.profile.recommended_portal_policy();
        self.active_max_dpr = self.portal_policy.max_dpr;
        self.active_max_render_dim = self
            .portal_policy
            .max_render_dim
            .min(resolved.max_texture_dimension_2d.max(512));
        self.overrides = resolved;

        if profile_changed {
            self.quality_governor.backend = self.overrides.profile.render_backend_kind();
            self.quality_governor.target_frame_ms = self.quality_governor.backend.target_frame_ms();
            self.quality_governor
                .set_ceiling(self.overrides.profile.governor_ceiling());
            self.quality_governor.reset_to_ceiling();
        }
        if first_sync {
            self.harding_guard.reset();
        }
        self.harding_guard.max_flash_hz = self
            .overrides
            .harding_max_flash_hz
            .min(ITU_BT1702_HARDING_CEILING_HZ - 0.05);

        let side_log2 = self.overrides.morton_atlas_tiles_per_side_log2.max(2);
        self.morton_atlas = MortonAtlas2D::new(2048, 2048, side_log2).with_gutter_texels(0.5);
        for old_key in self.atlas_keys.drain(..) {
            let _ = self.morton_atlas.release_tile(&old_key);
        }
        for &(tex_key, role) in texture_keys_and_roles {
            if let Some(slot) = self.morton_atlas.allocate_tile(tex_key) {
                self.atlas_keys.push(tex_key.to_string());
                if let Some(checked) = self.morton_atlas.tile_for_key(tex_key) {
                    if let Some(bounds) = self.morton_atlas.tile_uv_bounds(checked) {
                        self.last_tile_morton_code =
                            morton_encode_2d(bounds.coord.x, bounds.coord.y);
                    }
                    self.last_atlas_uv = self
                        .morton_atlas
                        .try_atlas_uv_for_tile(checked, [0.5, 0.5])
                        .unwrap_or_else(|| self.morton_atlas.atlas_uv_for_tile(checked, [0.5, 0.5]));
                    self.last_subquad_uv =
                        self.morton_atlas
                            .atlas_uv_for_subquadrant(checked, role & 3, [0.5, 0.5]);
                } else {
                    self.last_atlas_uv = self.morton_atlas.atlas_uv_for_tile(slot, [0.5, 0.5]);
                }
            }
        }
        if texture_keys_and_roles.is_empty() {
            if let Some(bounds) = self.morton_atlas.tile_uv_bounds(0) {
                self.last_tile_morton_code = morton_encode_2d(bounds.coord.x, bounds.coord.y);
            }
            self.last_atlas_uv = self
                .morton_atlas
                .try_atlas_uv_for_tile(0, [0.5, 0.5])
                .unwrap_or_else(|| self.morton_atlas.atlas_uv_for_tile(0, [0.5, 0.5]));
            self.last_subquad_uv = self.morton_atlas.atlas_uv_for_subquadrant(0, 0, [0.5, 0.5]);
        }
        profile_changed
    }

    /// Zero-heap per-frame budget evaluation delegating to [`PlenumQualityGovernor::step_frame_budget`].
    pub fn step_frame_budget(&mut self, frame_ms: f64) -> Option<QualityStepAction> {
        let action = self.quality_governor.step_frame_budget(frame_ms);
        if action.is_some() {
            self.last_quality_action = action;
        }
        action
    }

    /// Evaluate a dynamic `2x2` spatial quadrant luminance & saturated-red field incorporating
    /// solar elevation/azimuth glare, camera angular/translational contrast velocity, sky luminance,
    /// water Fresnel glint, and lightning/thruster transients (`INST-05`).
    pub fn evaluate_frame(&mut self, input: &AnvilFrameLuminanceInput) -> HardingFrameDecision {
        let now_sec = if input.timestamp_ms.is_finite() && input.timestamp_ms >= 0.0 {
            input.timestamp_ms * 0.001
        } else {
            0.0
        };
        let base_ev = if input.base_exposure_ev.is_finite() {
            input.base_exposure_ev.clamp(-8.0, 8.0)
        } else {
            0.0
        };
        self.base_exposure_ev = base_ev;
        self.base_exposure_captured = true;

        let yaw = if input.camera_yaw_rad.is_finite() {
            input.camera_yaw_rad
        } else {
            0.0
        };
        let pitch = if input.camera_pitch_rad.is_finite() {
            input.camera_pitch_rad.clamp(-1.55, 1.55)
        } else {
            0.0
        };
        let zoom = if input.camera_zoom_m.is_finite() {
            input.camera_zoom_m.max(0.05)
        } else {
            10.0
        };
        let tgt = [
            if input.camera_target_xyz[0].is_finite() {
                input.camera_target_xyz[0]
            } else {
                0.0
            },
            if input.camera_target_xyz[1].is_finite() {
                input.camera_target_xyz[1]
            } else {
                0.0
            },
            if input.camera_target_xyz[2].is_finite() {
                input.camera_target_xyz[2]
            } else {
                0.0
            },
        ];

        let (omega_rad_s, speed_m_s) = if let Some((prev_t, py, pp, pz, pt)) = self.prev_camera_pose
        {
            let dt = ((now_sec - prev_t) as f32).clamp(1.0 / 240.0, 0.5);
            let dy = wrap_angle_delta_rad(yaw - py);
            let dp = pitch - pp;
            let dz = (zoom - pz).abs();
            let dist = ((tgt[0] - pt[0]).powi(2)
                + (tgt[1] - pt[1]).powi(2)
                + (tgt[2] - pt[2]).powi(2))
            .sqrt()
                + dz * 0.5;
            (dy.hypot(dp) / dt, dist / dt)
        } else {
            (0.0, 0.0)
        };
        self.prev_camera_pose = Some((now_sec, yaw, pitch, zoom, tgt));

        let sx = sanitize_nonneg(input.sun_dir_xyz[0] + 10.0) - 10.0;
        let sy = sanitize_nonneg(input.sun_dir_xyz[1] + 10.0) - 10.0;
        let sz = sanitize_nonneg(input.sun_dir_xyz[2] + 10.0) - 10.0;
        let s_len = (sx * sx + sy * sy + sz * sz).sqrt();
        let sun_dir = if s_len > 1.0e-4 {
            [sx / s_len, sy / s_len, sz / s_len]
        } else {
            [0.35, 0.72, 0.59]
        };
        let sun_elev = sun_dir[1].clamp(-1.0, 1.0);
        let sun_gain = sanitize_nonneg(input.sun_intensity).clamp(0.0, 6.0);
        let ambient = sanitize_nonneg(input.ambient_intensity).clamp(0.0, 2.0);
        let daylight = ((sun_elev + 0.14) / 0.64).clamp(0.03, 1.0);
        let horizon_warmth =
            (1.0 - (sun_elev.abs() / 0.30).min(1.0)).max(0.0) * (sun_gain * 0.35).min(0.85);

        let sky = [
            sanitize_nonneg(input.sky_rgb[0]),
            sanitize_nonneg(input.sky_rgb[1]),
            sanitize_nonneg(input.sky_rgb[2]),
        ];
        let regime_scale = sanitize_nonneg(input.regime_luminance_scale).clamp(0.04, 2.0);
        let exp_scale = 2.0_f32.powf(base_ev) * regime_scale;

        // Camera basis vectors for projecting solar glare & horizon contrast into 2x2 quadrants
        let (sin_y, cos_y) = yaw.sin_cos();
        let (sin_p, cos_p) = pitch.sin_cos();
        let fwd = [sin_y * cos_p, -sin_p, cos_y * cos_p];
        let right = [cos_y, 0.0, -sin_y];
        let up = [
            right[1] * fwd[2] - right[2] * fwd[1],
            right[2] * fwd[0] - right[0] * fwd[2],
            right[0] * fwd[1] - right[1] * fwd[0],
        ];
        let sun_x = sun_dir[0] * right[0] + sun_dir[1] * right[1] + sun_dir[2] * right[2];
        let sun_y = sun_dir[0] * up[0] + sun_dir[1] * up[1] + sun_dir[2] * up[2];
        let sun_z = sun_dir[0] * fwd[0] + sun_dir[1] * fwd[1] + sun_dir[2] * fwd[2];

        let motion_excitation =
            ((omega_rad_s - 0.8).max(0.0) / 7.5 + (speed_m_s - 8.0).max(0.0) / 45.0).clamp(0.0, 1.0);
        let heading_phase =
            yaw * 3.0 + pitch * 2.5 + (tgt[0] * 0.12 + tgt[2] * 0.12);
        let lightning = sanitize_nonneg(input.lightning_intensity).min(6.0);
        let transient = [
            sanitize_nonneg(input.transient_rgb[0]).min(6.0),
            sanitize_nonneg(input.transient_rgb[1]).min(6.0),
            sanitize_nonneg(input.transient_rgb[2]).min(6.0),
        ];

        // Quadrant centers: 0 = top-left (-0.5, +0.5), 1 = top-right (+0.5, +0.5),
        // 2 = bottom-left (-0.5, -0.5), 3 = bottom-right (+0.5, -0.5).
        let q_offsets: [(f32, f32); 4] = [(-0.5, 0.5), (0.5, 0.5), (-0.5, -0.5), (0.5, -0.5)];
        let mut quad_rgba = [[0.0f32; 4]; 4];
        let mut mean_rgb = [0.0f32; 3];

        for (qi, &(qx, qy)) in q_offsets.iter().enumerate() {
            // Sky-vs-ground split shifts vertically with camera pitch
            let sky_weight = (0.52 + qy * 0.45 - pitch * 0.42).clamp(0.08, 0.96);
            let canopy_albedo_scale = 0.20 + 0.15 * ambient;
            let base_luma_mix =
                daylight * (sky_weight + (1.0 - sky_weight) * canopy_albedo_scale);

            // Direct solar aureole glare in the sun-facing viewport quadrant
            let glare = if sun_z > 0.05 && sun_elev > -0.08 {
                let dx = sun_x - qx * 0.65;
                let dy = sun_y - qy * 0.65;
                let angular_prox = (1.0 - (dx * dx + dy * dy).sqrt()).max(0.0);
                sun_z.powi(2) * angular_prox * angular_prox * sun_gain * 0.55 * daylight
            } else {
                0.0
            };

            // Specular water-surface Fresnel glint in lower quadrants when looking toward river sun reflection
            let water_glint = if qy < 0.0 && pitch > 0.04 && sun_z > 0.0 && sun_elev > 0.0 {
                let horiz_align = (1.0 - (sun_x - qx * 0.5).abs()).max(0.0);
                horiz_align * sun_z * sun_gain * 0.22 * daylight
            } else {
                0.0
            };

            // Rapid camera sweep across bright sky gaps vs dark forest canopy / horizon silhouettes
            let quad_phase = heading_phase + (qi as f32) * 0.85;
            let motion_chop = 1.0 + motion_excitation * 0.55 * quad_phase.sin();

            // Lightning flash concentrates in upper sky quadrants; thruster/alarm transient in lower/active quadrants
            let lightning_q = lightning * (0.55 + 0.45 * sky_weight);
            let transient_q = if qy < 0.0 { 1.0 } else { 0.65 };

            let r = ((sky[0] * base_luma_mix + glare * (1.0 + horizon_warmth) + water_glint)
                * motion_chop
                + horizon_warmth * sky_weight * 0.4
                + lightning_q * 0.88
                + transient[0] * transient_q)
                * exp_scale;
            let g = ((sky[1] * base_luma_mix + glare * (0.94 - horizon_warmth * 0.25) + water_glint * 0.96)
                * motion_chop
                + lightning_q * 0.94
                + transient[1] * transient_q)
                * exp_scale;
            let b = ((sky[2] * base_luma_mix + glare * (0.85 - horizon_warmth * 0.50) + water_glint)
                * motion_chop
                + lightning_q * 1.05
                + transient[2] * transient_q)
                * exp_scale;

            let clamped_rgb = [
                sanitize_nonneg(r).min(8.0),
                sanitize_nonneg(g).min(8.0),
                sanitize_nonneg(b).min(8.0),
            ];
            quad_rgba[qi] = [clamped_rgb[0], clamped_rgb[1], clamped_rgb[2], 1.0];
            mean_rgb[0] += clamped_rgb[0] * 0.25;
            mean_rgb[1] += clamped_rgb[1] * 0.25;
            mean_rgb[2] += clamped_rgb[2] * 0.25;
        }

        let primaries = if input.hdr_rgba16f {
            ColorPrimaries::Bt2020
        } else {
            ColorPrimaries::Bt709
        };
        let decision =
            self.harding_guard
                .evaluate_rgba_frame_grid(now_sec, 2, 2, &quad_rgba, primaries);
        let regulated = decision.apply_to_rgb(mean_rgb, self.prev_presentation_rgb);
        self.prev_presentation_rgb = Some(regulated);
        self.last_regulated_rgb = regulated;
        self.last_quad_rgba = quad_rgba;
        self.last_decision = decision;
        decision
    }

    /// Compute the regulated exposure EV to apply to `QualiaPortal::set_exposure_compensation`
    /// when [`HardingFlashGuard`] damps an active photosensitive flash.
    #[must_use]
    pub fn recommended_exposure_ev(&self) -> f32 {
        if self.last_decision.clamped {
            let ratio = (self.last_decision.emitted_luminance
                / self.last_decision.requested_luminance.max(1.0e-4))
            .clamp(0.1, 4.0);
            (self.base_exposure_ev + ratio.log2()).clamp(-8.0, 8.0)
        } else {
            self.base_exposure_ev
        }
    }

    /// Emit deterministic receipt JSON compatible with `wesl_forge_hud` and `output_guard_hud`,
    /// augmented with live `portal_policy` and `plenum_quality_governor` state.
    #[must_use]
    pub fn to_receipt_json(&self) -> Value {
        let d = &self.last_decision;
        let last_action_str = match self.last_quality_action {
            Some(QualityStepAction::SetSsaoEnabled(true)) => Some("ssao-on"),
            Some(QualityStepAction::SetSsaoEnabled(false)) => Some("ssao-off"),
            Some(QualityStepAction::SetWaterQuality(0)) => Some("water-tier-0"),
            Some(QualityStepAction::SetWaterQuality(1)) => Some("water-tier-1"),
            Some(QualityStepAction::SetWaterQuality(_)) => Some("water-tier-2"),
            Some(QualityStepAction::SetDprScale(_)) => Some("dpr-scale-update"),
            Some(QualityStepAction::SetTemporalEnabled(true)) => Some("temporal-on"),
            Some(QualityStepAction::SetTemporalEnabled(false)) => Some("temporal-off"),
            None => None,
        };
        json!({
            "hw_profile": self.overrides.profile.as_str(),
            "anvil_hw_profile_u32": self.overrides.profile.as_u32(),
            "fidelity_tier": self.overrides.fidelity_tier,
            "assurance_class": self.overrides.assurance_class,
            "max_texture_units": self.overrides.max_texture_units,
            "default_max_texture_units": self.overrides.profile.default_max_texture_units(),
            "max_texture_dimension_2d": self.overrides.max_texture_dimension_2d,
            "max_storage_buffers": self.overrides.max_storage_buffers_per_shader_stage,
            "compute_enabled": self.overrides.compute_enabled,
            "supports_fragment_storage_buffers": self.overrides.profile.supports_fragment_storage_buffers(),
            "canonical_override_count": ETALON_ANVIL_OVERRIDE_NAMES.len(),
            "canonical_overrides": ETALON_ANVIL_OVERRIDE_NAMES,
            "anvil_hw_profile_override": self.overrides.get("ANVIL_HW_PROFILE"),
            "simd_width_override": self.overrides.get("SIMD_WIDTH"),
            "wgsl_overrides": self.overrides.to_wgsl_override_block(),
            "portal_policy": {
                "enable_ssao": self.quality_governor.live_ssao_enabled,
                "ssao_sample_count": self.portal_policy.ssao_sample_count,
                "enable_temporal_cie_xyz": self.quality_governor.live_temporal_enabled,
                "enable_shadows": self.portal_policy.enable_shadows,
                "water_quality": self.quality_governor.live_water_quality,
                "max_dpr": self.active_max_dpr,
                "dpr_scale": self.quality_governor.live_dpr_scale,
                "max_texture_dim": self.portal_policy.max_texture_dim,
                "max_render_dim": self.active_max_render_dim,
                "ema_frame_ms": self.quality_governor.ema_frame_ms,
                "last_quality_action": last_action_str,
            },
            "morton_atlas": {
                "enabled": self.overrides.morton_atlas_enabled,
                "side_log2": self.overrides.morton_atlas_tiles_per_side_log2,
                "tiles_per_side": self.morton_atlas.tiles_per_side(),
                "tile_capacity": self.morton_atlas.tile_capacity(),
                "tile_pixel_size": self.morton_atlas.tile_pixel_size(),
                "allocated_tiles": self.morton_atlas.allocated_tile_count(),
                "last_tile_morton_code": self.last_tile_morton_code,
                "last_atlas_uv": self.last_atlas_uv,
                "last_subquadrant_uv": self.last_subquad_uv,
            },
            "out05_harding": {
                "ceiling_hz": ITU_BT1702_HARDING_CEILING_HZ,
                "max_flash_hz": self.harding_guard.max_flash_hz,
                "total_frames": self.harding_guard.total_frames,
                "clamped_frames": self.harding_guard.clamped_frames,
                "observed_flash_hz": d.observed_flash_hz,
                "projected_flash_hz": d.projected_flash_hz,
                "transitions_in_window": d.transitions_in_window,
                "clamped": d.clamped,
                "luma_flash_clamped": d.luma_flash_clamped,
                "red_flash_clamped": d.red_flash_clamped,
                "requested_luminance": d.requested_luminance,
                "emitted_luminance": d.emitted_luminance,
                "clamp_scale": d.clamp_scale,
                "temporal_blend": d.temporal_blend,
                "red_delta": d.red_delta,
                "emitted_red_excess": d.emitted_red_excess,
                "regulated_rgb": self.last_regulated_rgb,
                "quadrant_rgba": self.last_quad_rgba,
            }
        })
    }
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
mod wasm_portal_bridge {
    use std::cell::RefCell;

    use wasm_bindgen::JsCast;

    use super::*;

    thread_local! {
        static SHARED_ANVIL_RUNTIME: RefCell<AnvilOutputRuntime> =
            RefCell::new(AnvilOutputRuntime::new());
    }

    #[allow(dead_code)]
    pub(crate) fn with_shared_runtime_mut<R>(f: impl FnOnce(&mut AnvilOutputRuntime) -> R) -> R {
        SHARED_ANVIL_RUNTIME.with(|rt| f(&mut rt.borrow_mut()))
    }

    #[allow(dead_code)]
    pub(crate) fn active_governor_dpr_scale() -> f64 {
        SHARED_ANVIL_RUNTIME.with(|rt| {
            rt.try_borrow()
                .map(|r| r.quality_governor.live_dpr_scale.clamp(0.5, 1.0))
                .unwrap_or(1.0)
        })
    }

    fn read_hud_forced_profile() -> Option<AnvilHostProfile> {
        let win = web_sys::window()?;
        let doc = win.document()?;
        if let Some(sel) = doc
            .get_element_by_id("native-wesl-profile")
            .and_then(|e| e.dyn_into::<web_sys::HtmlSelectElement>().ok())
        {
            let val = sel.value();
            if !val.is_empty() && val != "detected" {
                return AnvilHostProfile::from_code(&val);
            }
        }
        None
    }

    impl AnvilOutputRuntime {
        #[allow(dead_code)]
        pub(crate) fn apply_live_water_quality(
            &self,
            portal: &mut qualia_core_db::QualiaPortal,
            quality: u32,
        ) {
            let (rgba, amp, freq) = self.water_surface_base;
            portal.set_water_surface(rgba[0], rgba[1], rgba[2], rgba[3], amp, freq, quality);
        }

        #[allow(dead_code)]
        pub(crate) fn apply_live_dpr_resize(
            &self,
            portal: &mut qualia_core_db::QualiaPortal,
            canvas: &web_sys::HtmlCanvasElement,
        ) {
            let raw_dpr = web_sys::window()
                .map(|win| win.device_pixel_ratio())
                .filter(|v| v.is_finite() && *v > 0.0)
                .unwrap_or(1.0);
            let settings_cap = self
                .settings_max_dpr
                .filter(|v| v.is_finite())
                .unwrap_or(1.5)
                .clamp(1.0, 2.0);
            let effective_dpr = raw_dpr
                .min(settings_cap)
                .min(self.active_max_dpr)
                * self.quality_governor.live_dpr_scale.clamp(0.5, 1.0);
            let rect = canvas.get_bounding_client_rect();
            let css_w = if rect.width() > 0.0 {
                rect.width()
            } else {
                f64::from(canvas.width().max(1))
            };
            let css_h = if rect.height() > 0.0 {
                rect.height()
            } else {
                f64::from(canvas.height().max(1))
            };
            let (target_w, target_h) = super::super::graphics::clamp_render_dimensions(
                css_w,
                css_h,
                effective_dpr,
                self.active_max_render_dim,
            );
            if target_w != canvas.width() || target_h != canvas.height() {
                let _ = portal.resize(canvas.clone(), target_w, target_h);
            }
        }

        #[allow(dead_code)]
        pub(crate) fn apply_portal_policy(
            &self,
            portal: &mut qualia_core_db::QualiaPortal,
            canvas: &web_sys::HtmlCanvasElement,
            reduced_motion: bool,
            water_hidden: bool,
        ) {
            let runtime_tier_u8 = match self.overrides.profile {
                AnvilHostProfile::H0WebGl2Safe | AnvilHostProfile::H1WebGpuCompat => 0,
                AnvilHostProfile::H2MobileTile | AnvilHostProfile::H3DesktopIntegrated => 1,
                AnvilHostProfile::H4DesktopDiscrete => 3,
                AnvilHostProfile::H5WorkstationUltra => 4,
            };
            let _ = portal.apply_anvil_runtime_tier(runtime_tier_u8);
            portal.set_screen_space_ao_enabled(self.quality_governor.live_ssao_enabled);
            if self.portal_policy.ssao_sample_count > 0 {
                portal.set_screen_space_ao_sample_count(self.portal_policy.ssao_sample_count);
            }
            portal.set_auto_temporal_enabled(
                self.quality_governor.live_temporal_enabled && !reduced_motion,
            );
            portal.set_shadows_enabled(self.portal_policy.enable_shadows);
            portal.set_max_texture_dimension(self.portal_policy.max_texture_dim);
            if !water_hidden {
                self.apply_live_water_quality(portal, self.quality_governor.live_water_quality);
            }
            self.apply_live_dpr_resize(portal, canvas);
            let _ = canvas.set_attribute("data-anvil-profile", self.overrides.profile.as_str());
        }

        /// Synchronize `AnvilOutputRuntime` with `graphics.rs`'s probed hardware adapter tier
        /// (plus any manual `#native-wesl-profile` override) and apply real `QualiaPortal`
        /// pass/DPR/water/texture-dimension settings whenever the profile changes.
        #[allow(dead_code)]
        pub(crate) fn sync_world(&mut self, w: &mut super::super::World) -> bool {
            self.settings_max_dpr = w.receipt["presentation_settings"]["max_dpr"].as_f64();
            if let Some(ref water) = w.scene.water {
                if let Some(ref hyd) = water.hydrology {
                    self.water_surface_base =
                        (hyd.colour_rgba, hyd.wave_amplitude, hyd.wave_frequency);
                } else {
                    let cfg = &w.receipt["presentation_settings"]["water"];
                    let amp = cfg["amplitude"].as_f64().unwrap_or(0.048).max(0.025) as f32;
                    let freq = cfg["frequency"].as_f64().unwrap_or(2.15).max(1.0) as f32;
                    self.water_surface_base = ([0.11, 0.16, 0.09, 0.66], amp, freq);
                }
            }

            let probed = super::super::graphics::last_probed_graphics_session();
            let renderer = probed
                .as_ref()
                .and_then(|p| p.selected_backend.as_deref())
                .or_else(|| w.receipt["renderer"].as_str())
                .unwrap_or("");
            let is_webgl2 = renderer.eq_ignore_ascii_case("webgl2");
            let forced_hud = read_hud_forced_profile().map(|prof| {
                if is_webgl2 {
                    AnvilHostProfile::H0WebGl2Safe
                } else {
                    prof
                }
            });

            let limits = if let Some(forced) = forced_hud {
                forced.canonical_adapter_limits()
            } else if let Some(ref session) = probed {
                session.anvil_limits
            } else if is_webgl2 {
                AnvilAdapterLimits::webgl2_safe()
            } else if w.receipt["is_mobile"].as_bool().unwrap_or(false) {
                AnvilAdapterLimits::mobile_tile()
            } else if w.receipt["device_tier"].as_str() == Some("tier-a") {
                AnvilAdapterLimits::desktop_discrete()
            } else {
                AnvilAdapterLimits::desktop_integrated()
            };

            let tex_refs: Vec<(&str, u8)> = w
                .scene
                .textures
                .iter()
                .map(|t| {
                    let key = if t.sha256.is_empty() {
                        t.url.as_str()
                    } else {
                        t.sha256.as_str()
                    };
                    (key, t.role)
                })
                .collect();

            let changed = self.sync_from_limits(&limits, &tex_refs);

            // In hardware-detected mode, align DPR, render-target ceiling, water tier, and SSAO
            // strictly with `graphics.rs`'s probed `TierBudget` ceiling.
            if forced_hud.is_none() {
                if let Some(ref session) = probed {
                    let b = &session.tier_budget;
                    let is_discrete_tier_a =
                        !is_webgl2 && !session.is_mobile && !b.is_integrated_gpu;
                    self.active_max_dpr = b.max_dpr;
                    self.active_max_render_dim = b.max_render_dim;
                    self.portal_policy.max_dpr = b.max_dpr;
                    self.portal_policy.max_render_dim = b.max_render_dim;
                    self.portal_policy.max_texture_dim = b.max_texture_dim;
                    self.portal_policy.enable_shadows = is_discrete_tier_a;
                    self.portal_policy.enable_ssao = b.enable_ssao;
                    self.portal_policy.enable_temporal_cie_xyz = is_discrete_tier_a;
                    self.portal_policy.water_quality = b.water_quality;
                    let refined_ceiling = QualityGovernorCeiling {
                        allow_ssao: b.enable_ssao,
                        max_water_quality: b.water_quality,
                        allow_temporal: is_discrete_tier_a,
                        max_dpr_scale: 1.0,
                        min_dpr_scale: GOVERNOR_REDUCED_DPR_SCALE,
                    };
                    if changed {
                        self.quality_governor.set_ceiling(refined_ceiling);
                        self.quality_governor.reset_to_ceiling();
                    } else {
                        self.quality_governor.set_ceiling(refined_ceiling);
                    }
                }
            }

            if changed {
                self.apply_portal_policy(
                    &mut w.portal,
                    &w.canvas,
                    w.reduced,
                    w.water_hidden_for_space,
                );
            }
            changed
        }

        /// Per-frame live execution hook (`runtime::frame` & `boot`):
        /// 1. Synchronizes `AnvilHostProfile` with hardware probe / HUD selector;
        /// 2. Steps `PlenumQualityGovernor::step_frame_budget(frame_ms)` and applies any pass/DPR step to `w.portal`;
        /// 3. Evaluates dynamic `2x2`-quadrant luminance/camera-motion/transient flashes in `HardingFlashGuard`
        ///    and regulates `w.portal.set_exposure_compensation`.
        #[allow(dead_code)]
        pub(crate) fn evaluate_world_frame(
            &mut self,
            w: &mut super::super::World,
            stamp_ms: f64,
            frame_ms: f64,
        ) {
            if w.frames <= 2 || w.frames % 30 == 0 {
                let _ = self.sync_world(w);
            }

            if let Some(action) = self.step_frame_budget(frame_ms) {
                match action {
                    QualityStepAction::SetSsaoEnabled(enabled) => {
                        w.portal.set_screen_space_ao_enabled(enabled);
                    }
                    QualityStepAction::SetWaterQuality(quality) => {
                        if !w.water_hidden_for_space {
                            self.apply_live_water_quality(&mut w.portal, quality);
                        }
                    }
                    QualityStepAction::SetTemporalEnabled(enabled) => {
                        w.portal.set_auto_temporal_enabled(enabled && !w.reduced);
                    }
                    QualityStepAction::SetDprScale(_scale) => {
                        self.apply_live_dpr_resize(&mut w.portal, &w.canvas);
                    }
                }
            }

            let base_ev = if self.base_exposure_captured {
                self.base_exposure_ev
            } else {
                w.receipt["presentation_settings"]["exposure_ev"]
                    .as_f64()
                    .unwrap_or(0.0)
                    .clamp(-8.0, 8.0) as f32
            };
            let sky = &w.receipt["presentation_settings"]["sky_colour"];
            let sky_rgb = [
                sky.get(0).and_then(Value::as_f64).unwrap_or(0.36) as f32,
                sky.get(1).and_then(Value::as_f64).unwrap_or(0.58) as f32,
                sky.get(2).and_then(Value::as_f64).unwrap_or(0.86) as f32,
            ];
            let sun = &w.receipt["presentation_settings"]["sun"];
            let sun_dir_xyz = [
                sun.get(0).and_then(Value::as_f64).unwrap_or(0.35) as f32,
                sun.get(1).and_then(Value::as_f64).unwrap_or(0.72) as f32,
                sun.get(2).and_then(Value::as_f64).unwrap_or(0.59) as f32,
            ];
            let sun_intensity = sun
                .get(3)
                .and_then(Value::as_f64)
                .unwrap_or(1.0)
                .clamp(0.0, 6.0) as f32;
            let ambient_intensity = sun
                .get(4)
                .and_then(Value::as_f64)
                .unwrap_or(0.35)
                .clamp(0.0, 2.0) as f32;
            let regime = super::super::locomotion::current_regime();
            let regime_luminance_scale = match regime {
                super::super::ocs_frames::ScaleRegime::LocalEnu => 1.0_f32,
                super::super::ocs_frames::ScaleRegime::PlanetaryWgs84 => 0.28_f32,
                super::super::ocs_frames::ScaleRegime::HeliocentricIcrf
                | super::super::ocs_frames::ScaleRegime::GalacticCosmos => 0.08_f32,
            };
            let lightning_intensity = w
                .scene
                .water
                .as_ref()
                .and_then(|wt| wt.hydrology.as_ref())
                .map(|hyd| {
                    let rain = hyd.weather[0];
                    let gust = hyd.weather[2];
                    if rain > 0.75 && gust > 0.65 {
                        (((stamp_ms * 0.017).sin() as f32).max(0.0).powi(12)) * rain * 1.4
                    } else {
                        0.0
                    }
                })
                .unwrap_or(0.0);
            let thruster_transient = if regime != super::super::ocs_frames::ScaleRegime::LocalEnu
                && w.play_mode
            {
                let pulse = (((stamp_ms * 0.012).sin() as f32) * 0.5 + 0.5) * 0.18;
                [pulse * 0.85, pulse * 0.42, pulse * 0.15]
            } else {
                [0.0_f32, 0.0_f32, 0.0_f32]
            };
            let hdr_rgba16f = w.receipt["shader_pipeline"]["hdr_scene_rgba16f"]
                .as_bool()
                .unwrap_or(false);

            let input = AnvilFrameLuminanceInput {
                timestamp_ms: stamp_ms,
                base_exposure_ev: base_ev,
                sky_rgb,
                sun_dir_xyz,
                sun_intensity,
                ambient_intensity,
                camera_yaw_rad: w.camera.yaw,
                camera_pitch_rad: w.camera.pitch,
                camera_zoom_m: w.camera.zoom,
                camera_target_xyz: w.camera.target,
                regime_luminance_scale,
                lightning_intensity,
                transient_rgb: thruster_transient,
                hdr_rgba16f,
            };
            let decision = self.evaluate_frame(&input);
            if decision.clamped {
                w.portal
                    .set_exposure_compensation(self.recommended_exposure_ev());
                self.exposure_damped = true;
            } else if self.exposure_damped {
                w.portal.set_exposure_compensation(self.base_exposure_ev);
                self.exposure_damped = false;
            }
        }
    }
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
#[allow(unused_imports)]
pub(crate) use wasm_portal_bridge::{active_governor_dpr_scale, with_shared_runtime_mut};

#[cfg(test)]
mod tests {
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
    fn harding_flash_guard_passes_1hz_clamps_6hz_strobe_and_recovers_after_1s_calm() {
        // 1. Clean 1.0 Hz modulation (switching every 0.5 s) passes 100% unclamped
        let mut clean = HardingFlashGuard::default();
        for step in 0..=8u32 {
            let t = f64::from(step) * 0.5;
            let luma = if step % 2 == 0 { 0.05 } else { 0.90 };
            let d = clean.evaluate_luminance(t, luma);
            assert!(
                !d.clamped,
                "1.0 Hz modulation at t={t:.2}s must pass unclamped (observed={} Hz)",
                d.observed_flash_hz
            );
            assert!((d.clamp_scale - 1.0).abs() < 1e-6);
            assert!(d.observed_flash_hz <= 1.0 + 1e-5);
        }
        assert_eq!(clean.clamped_frames, 0);

        // 2. 6.0 Hz alternating strobe (0.05 <-> 0.90 every 1/12 s) gets caught & clamped < 3.0 Hz
        let mut guard = HardingFlashGuard::default();
        let mut clamped_hits = 0u32;
        for step in 0..=24u32 {
            let t = f64::from(step) / 12.0;
            let luma = if step % 2 == 0 { 0.05 } else { 0.90 };
            let d = guard.evaluate_luminance(t, luma);
            assert!(
                d.observed_flash_hz < ITU_BT1702_HARDING_CEILING_HZ,
                "observed flash rate {} Hz exceeded 3.0 Hz ceiling",
                d.observed_flash_hz
            );
            assert!(d.clamp_scale > 0.0 && d.clamp_scale <= 1.0);
            if d.clamped {
                clamped_hits += 1;
                assert!(d.clamp_scale < 1.0);
                assert!(d.luma_flash_clamped);
            }
        }
        assert!(clamped_hits >= 4, "6.0 Hz strobe must actively clamp frames");
        assert!(guard.clamped_frames >= 4);

        // 3. After a 1.0 s calm window (steady 0.05 from t=2.1..=3.1), 1.0 Hz recovers cleanly
        for i in 1..=11u32 {
            let t = 2.0 + f64::from(i) * 0.1;
            let _ = guard.evaluate_luminance(t, 0.05);
        }
        for step in 0..=4u32 {
            let t = 3.2 + f64::from(step) * 0.5;
            let luma = if step % 2 == 0 { 0.05 } else { 0.90 };
            let d = guard.evaluate_luminance(t, luma);
            assert!(
                !d.clamped,
                "post-calm 1.0 Hz modulation at t={t:.2}s must recover unclamped (observed={} Hz)",
                d.observed_flash_hz
            );
            assert!((d.clamp_scale - 1.0).abs() < 1e-6);
        }

        // 4. Saturated-red 6.0 Hz isoluminant flash also gets caught and clamped
        let mut red_guard = HardingFlashGuard::default();
        let mut red_clamped = 0u32;
        for step in 0..=18u32 {
            let t = f64::from(step) / 12.0;
            let rgb = if step % 2 == 0 {
                [0.95, 0.02, 0.02]
            } else {
                [0.02, 0.30, 0.02]
            };
            let d = red_guard.evaluate_rgb(t, rgb, ColorPrimaries::Bt709);
            assert!(d.observed_flash_hz < ITU_BT1702_HARDING_CEILING_HZ);
            if d.red_flash_clamped {
                red_clamped += 1;
                assert!(d.clamped);
                assert!(d.clamp_scale > 0.0 && d.clamp_scale < 1.0);
                let out = d.apply_to_rgb(rgb, None);
                let out_excess = out[0] - out[1].max(out[2]);
                assert!(
                    (out_excess - d.emitted_red_excess).abs() < 1e-4,
                    "apply_to_rgb must clamp saturated-red excess to {} (got {})",
                    d.emitted_red_excess,
                    out_excess
                );
            }
        }
        assert!(red_clamped > 0, "6.0 Hz saturated-red strobe must be clamped");
    }

    #[test]
    fn harding_flash_guard_catches_localized_25_percent_quadrant_strobe() {
        // 4x4 framebuffer where ONLY top-left 2x2 quadrant (exact 25% viewport area)
        // strobes 0.05 <-> 0.40 at 6 Hz (`ΔY_local = 0.35`, while global mean delta is
        // only `0.25 * 0.35 = 0.0875 < 0.10`, which would evade a global-mean-only guard).
        let mut luma_guard = HardingFlashGuard::default();
        let mut luma_clamped = 0u32;
        for step in 0..=20u32 {
            let t = f64::from(step) / 12.0;
            let q0_val = if step % 2 == 0 { 0.05 } else { 0.40 };
            let mut pixels = vec![[0.05f32, 0.05, 0.05, 1.0]; 16];
            for y in 0..2usize {
                for x in 0..2usize {
                    pixels[y * 4 + x] = [q0_val, q0_val, q0_val, 1.0];
                }
            }
            let d = luma_guard.evaluate_rgba_frame(t, &pixels, ColorPrimaries::Bt709);
            assert!(d.observed_flash_hz < ITU_BT1702_HARDING_CEILING_HZ);
            if d.clamped {
                luma_clamped += 1;
                assert!(d.luma_flash_clamped);
                assert!(d.clamp_scale < 1.0);
            }
        }
        assert!(
            luma_clamped >= 4,
            "25%-area quadrant luminance strobe must be caught and clamped (got {luma_clamped})"
        );

        // Localized 25%-area isoluminant saturated-red flash in bottom-right quadrant of an 8x8 frame
        let mut red_guard = HardingFlashGuard::default();
        let mut red_clamped = 0u32;
        for step in 0..=20u32 {
            let t = f64::from(step) / 12.0;
            let q3_rgb = if step % 2 == 0 {
                [0.95f32, 0.02, 0.02, 1.0]
            } else {
                [0.02f32, 0.30, 0.02, 1.0]
            };
            let mut pixels = vec![[0.22f32, 0.22, 0.22, 1.0]; 64];
            for y in 4..8usize {
                for x in 4..8usize {
                    pixels[y * 8 + x] = q3_rgb;
                }
            }
            let d = red_guard.evaluate_rgba_frame_grid(t, 8, 8, &pixels, ColorPrimaries::Bt709);
            assert!(d.observed_flash_hz < ITU_BT1702_HARDING_CEILING_HZ);
            if d.red_flash_clamped {
                red_clamped += 1;
                assert!(d.clamped);
            }
        }
        assert!(
            red_clamped >= 4,
            "25%-area quadrant saturated-red strobe must be caught and clamped (got {red_clamped})"
        );
    }

    #[test]
    fn harding_falling_flash_with_no_prev_rgb_slews_upward_and_advances_anchor() {
        let mut guard = HardingFlashGuard::default();
        // Drive 5 transitions ending on bright (0.90) at step 5 so step 6 is a bright->dark falling flash.
        let mut falling_decision = None;
        for step in 0..=6u32 {
            let t = f64::from(step) / 12.0;
            let rgb = if step % 2 == 0 {
                [0.05, 0.05, 0.05]
            } else {
                [0.90, 0.90, 0.90]
            };
            let d = guard.evaluate_rgb(t, rgb, ColorPrimaries::Bt709);
            if step == 6 {
                falling_decision = Some(d);
            }
        }
        let d = falling_decision.expect("step 6 decision");
        assert!(d.clamped);
        assert!(d.luma_flash_clamped);
        assert!((d.requested_luminance - 0.05).abs() < 1e-5);
        assert!(
            d.emitted_luminance > 0.80,
            "falling flash must damp only by <= 0.085 from 0.90 (got {})",
            d.emitted_luminance
        );

        // Anchor must have advanced from 0.90 to emitted_luminance (~0.815).
        assert!((guard.global.anchor_y - d.emitted_luminance).abs() < 1e-5);

        // Applying to dark curr_rgb with `prev_rgb = None` MUST slew UPWARD to emitted_luminance,
        // never multiplying dark pixels by < 1.0.
        for dark in [[0.05, 0.05, 0.05], [0.0, 0.0, 0.0], [0.10, 0.02, 0.02]] {
            let dark_y = ColorPrimaries::Bt709.relative_luminance(dark);
            let out = d.apply_to_rgb(dark, None);
            let out_y = ColorPrimaries::Bt709.relative_luminance(out);
            assert!(
                out_y > dark_y,
                "falling flash darkened pixel {dark:?} ({dark_y} -> {out_y})"
            );
            assert!(
                (out_y - d.emitted_luminance).abs() < 1e-4,
                "falling flash output luminance {out_y} did not slew to emitted_luminance {}",
                d.emitted_luminance
            );
        }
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

        let receipt = rt.to_receipt_json();
        assert_eq!(receipt["hw_profile"], "H3-desktop-integrated");
        assert_eq!(receipt["portal_policy"]["max_texture_dim"], 1024);
        assert_eq!(receipt["morton_atlas"]["allocated_tiles"], 2);
    }
}
