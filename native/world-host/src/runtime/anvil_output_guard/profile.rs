//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

use super::super::plenum_render_governor::{
    QualityGovernorCeiling, RenderBackendKind, GOVERNOR_REDUCED_DPR_SCALE,
};
use super::adapter_limits::AnvilAdapterLimits;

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

    /// Map to canonical `anvil_core::AnvilHwProfile` (`H0..=H5`) with zero artificial tier clamp.
    #[must_use]
    pub const fn to_anvil_core_hw_profile(self) -> anvil_core::AnvilHwProfile {
        match self {
            Self::H0WebGl2Safe => anvil_core::AnvilHwProfile::H0,
            Self::H1WebGpuCompat => anvil_core::AnvilHwProfile::H1,
            Self::H2MobileTile => anvil_core::AnvilHwProfile::H2,
            Self::H3DesktopIntegrated => anvil_core::AnvilHwProfile::H3,
            Self::H4DesktopDiscrete => anvil_core::AnvilHwProfile::H4,
            Self::H5WorkstationUltra => anvil_core::AnvilHwProfile::H5,
        }
    }

    /// Construct [`AnvilHostProfile`] from canonical `anvil_core::AnvilHwProfile`.
    #[must_use]
    pub const fn from_anvil_core_hw_profile(hw: anvil_core::AnvilHwProfile) -> Self {
        match hw {
            anvil_core::AnvilHwProfile::H0 => Self::H0WebGl2Safe,
            anvil_core::AnvilHwProfile::H1 => Self::H1WebGpuCompat,
            anvil_core::AnvilHwProfile::H2 => Self::H2MobileTile,
            anvil_core::AnvilHwProfile::H3 => Self::H3DesktopIntegrated,
            anvil_core::AnvilHwProfile::H4 => Self::H4DesktopDiscrete,
            anvil_core::AnvilHwProfile::H5 => Self::H5WorkstationUltra,
        }
    }

    /// Canonical `etalon_render::AnvilRuntimeProfile` ordinal (`0..=6`) passed directly to
    /// `QualiaPortal::apply_anvil_runtime_tier` -> `PortalGpu::apply_anvil_profile`.
    #[must_use]
    pub const fn to_portal_runtime_tier_u8(self, multi_display_rig: bool) -> u8 {
        if multi_display_rig {
            6
        } else {
            self.to_anvil_core_hw_profile().as_u8()
        }
    }

    /// Resolve `(anvil_core::AnvilHwProfile, AnvilHostProfile)` from live `anvil_wasm::WasmProbe`
    /// facts applied to `anvil_core::AnvilContext` plus probed [`AnvilAdapterLimits`].
    #[must_use]
    pub fn resolve_with_wasm_probe(
        probe: anvil_wasm::WasmProbe,
        limits: &AnvilAdapterLimits,
    ) -> (anvil_core::AnvilHwProfile, Self) {
        let mut ctx = anvil_core::AnvilContext::empty();
        probe.apply(&mut ctx);
        let selected = super::profile_select::select_anvil_host_profile(limits).profile;
        let resolved = if !probe.webgpu && probe.webgl2 {
            Self::H0WebGl2Safe
        } else {
            selected
        };
        let hw = resolved.to_anvil_core_hw_profile();
        let _ = ctx.capabilities;
        (hw, resolved)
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
    /// Directional shadows (`>= 1024^2 x 2` Vogel PCF) remain enabled across `H0` (WebGL2),
    /// `H1WebGpuCompat`, `H2MobileTile`, `H3DesktopIntegrated`, `H4DesktopDiscrete`, and `H5WorkstationUltra`.
    #[must_use]
    pub const fn recommended_portal_policy(self) -> AnvilPortalPolicy {
        match self {
            Self::H0WebGl2Safe => AnvilPortalPolicy {
                profile: self,
                enable_ssao: false,
                ssao_sample_count: 0,
                enable_temporal_cie_xyz: false,
                enable_shadows: true,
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
                enable_shadows: true,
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
                enable_shadows: true,
                water_quality: 0,
                max_dpr: 1.25,
                max_texture_dim: 512,
                max_render_dim: 1600,
            },
            Self::H3DesktopIntegrated => AnvilPortalPolicy {
                profile: self,
                enable_ssao: false,
                ssao_sample_count: 0,
                enable_temporal_cie_xyz: true,
                enable_shadows: true,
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
