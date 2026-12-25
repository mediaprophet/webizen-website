//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Backend capabilities, hardware quality ceilings, EMF WebGL2 policies, and governor thresholds.

use serde::{Deserialize, Serialize};

pub const DEFAULT_OVER_BUDGET_FRAMES: u32 = 4;
pub const DEFAULT_RECOVERY_FRAMES: u32 = 120;
pub const DEFAULT_MINIMUM_DWELL_MS: f64 = 8_000.0;
pub const DEFAULT_LOD_HYSTERESIS: f64 = 0.10;
pub const MAX_GPU_RIG_JOINTS: usize = 128;
pub const MAX_GPU_SKELETON_INSTANCES: usize = 512;

/// Exponential moving average smoothing factor for per-frame budget evaluation (`zero-heap`).
pub const GOVERNOR_FRAME_EMA_ALPHA: f64 = 0.12;
/// Sustained slow-frame EMA threshold (`> 24.0 ms`) triggering a discrete pipeline step-down.
pub const STEP_DOWN_FRAME_EMA_MS: f64 = 24.0;
/// Number of consecutive frames with `ema_frame_ms > 24.0 ms` required before stepping down.
pub const STEP_DOWN_HYSTERESIS_FRAMES: u32 = 45;
/// Sustained fast-frame EMA threshold (`< 11.0 ms`) required before stepping a pass back up.
pub const STEP_UP_FRAME_EMA_MS: f64 = 11.0;
/// Number of consecutive frames with `ema_frame_ms < 11.0 ms` required before stepping up.
pub const STEP_UP_HYSTERESIS_FRAMES: u32 = 180;
/// Dynamic framebuffer DPR multiplier under sustained frame-time pressure.
pub const GOVERNOR_REDUCED_DPR_SCALE: f64 = 0.85;

/// WGSL source for the depth-interleaved (`@builtin(frag_depth)`) `M64HoloRecord` SSBO raymarch pass.
pub const PLENUM_HOLO_RAYMARCH_WGSL: &str = include_str!("plenum_holo_raymarch.wgsl");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RenderBackendKind {
    NativeEtalon,
    DesktopWebGpu,
    MobileWebGpu,
    DesktopWebGl2,
    MobileWebGl2,
}

impl RenderBackendKind {
    pub const fn supports_holo_depth_raymarch(self) -> bool {
        matches!(self, Self::NativeEtalon | Self::DesktopWebGpu | Self::MobileWebGpu)
    }

    pub const fn supports_gpu_dq_skinning(self) -> bool {
        matches!(self, Self::NativeEtalon | Self::DesktopWebGpu | Self::MobileWebGpu)
    }

    pub const fn target_frame_ms(self) -> f64 {
        match self {
            Self::NativeEtalon | Self::DesktopWebGpu | Self::DesktopWebGl2 => 16.67,
            Self::MobileWebGpu | Self::MobileWebGl2 => 33.33,
        }
    }

    pub const fn default_vram_budget_mib(self) -> u64 {
        match self {
            Self::NativeEtalon => 2048,
            Self::DesktopWebGpu => 1024,
            Self::DesktopWebGl2 => 512,
            Self::MobileWebGpu => 384,
            Self::MobileWebGl2 => 256,
        }
    }

    pub const fn mobile_webgl2_emf_policy(
        self,
        ext_color_buffer_half_float: bool,
        ext_color_buffer_float: bool,
    ) -> MobileWebGl2EmfPolicy {
        let has_float_fbo = ext_color_buffer_half_float || ext_color_buffer_float;
        let is_mobile = matches!(self, Self::MobileWebGl2 | Self::MobileWebGpu);
        MobileWebGl2EmfPolicy {
            glsl_es300_active: matches!(self, Self::DesktopWebGl2 | Self::MobileWebGl2),
            max_combined_texture_units: 14,
            max_ubo_bytes: 16_384,
            max_holo_raymarch_steps: if is_mobile { 24 } else { 31 },
            max_dpr_cap_hundredths: if is_mobile { 145 } else { 200 },
            sink0_use_float_fbo: has_float_fbo,
            sink0_fallback_rgbm8_or_dither_rgba8: !has_float_fbo,
            sink1_ecological_use_rgba32ui_fbo: matches!(self, Self::DesktopWebGl2 | Self::MobileWebGl2),
            sink1_pack_log2_rgba8: !has_float_fbo,
        }
    }
}

/// Hardware-bounded `.emf` boundary-collapse & `GLSL ES 3.00` runtime policy for `QualiaPortal` WebGL2 clients.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MobileWebGl2EmfPolicy {
    pub glsl_es300_active: bool,
    pub max_combined_texture_units: u8,
    pub max_ubo_bytes: u32,
    pub max_holo_raymarch_steps: u16,
    pub max_dpr_cap_hundredths: u16,
    pub sink0_use_float_fbo: bool,
    pub sink0_fallback_rgbm8_or_dither_rgba8: bool,
    pub sink1_ecological_use_rgba32ui_fbo: bool,
    pub sink1_pack_log2_rgba8: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResourcePressure {
    Nominal,
    Elevated,
    High,
    Critical,
}

/// Zero-heap discrete GPU pipeline step-down or step-up action emitted by
/// [`super::PlenumQualityGovernor::step_frame_budget`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum QualityStepAction {
    /// Toggle full-screen screen-space ambient occlusion (`portal.set_screen_space_ao_enabled`).
    SetSsaoEnabled(bool),
    /// Adjust `water.wgsl` quality tier (`0` = low/no-copy, `1` = medium, `2` = high).
    SetWaterQuality(u32),
    /// Multiply the tier-clamped DPR by `scale` (`0.85` under load, `1.0` nominal).
    SetDprScale(f64),
    /// Toggle CIE-XYZ temporal history resolve pass under severe sustained load.
    SetTemporalEnabled(bool),
}

/// Device-tier capability ceiling ensuring [`super::PlenumQualityGovernor::step_frame_budget`] never
/// promotes passes above the hardware budget established by `DeviceTier` / `AnvilHostProfile`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct QualityGovernorCeiling {
    pub allow_ssao: bool,
    pub max_water_quality: u32,
    pub allow_temporal: bool,
    pub max_dpr_scale: f64,
    pub min_dpr_scale: f64,
}

impl QualityGovernorCeiling {
    #[must_use]
    pub const fn tier_a_discrete() -> Self {
        Self {
            allow_ssao: true,
            max_water_quality: 2,
            allow_temporal: true,
            max_dpr_scale: 1.0,
            min_dpr_scale: GOVERNOR_REDUCED_DPR_SCALE,
        }
    }

    #[must_use]
    pub const fn tier_b_integrated() -> Self {
        Self {
            allow_ssao: false,
            max_water_quality: 1,
            allow_temporal: true,
            max_dpr_scale: 1.0,
            min_dpr_scale: GOVERNOR_REDUCED_DPR_SCALE,
        }
    }

    #[must_use]
    pub const fn tier_c_mobile_or_webgl2() -> Self {
        Self {
            allow_ssao: false,
            max_water_quality: 0,
            allow_temporal: false,
            max_dpr_scale: 1.0,
            min_dpr_scale: GOVERNOR_REDUCED_DPR_SCALE,
        }
    }

    #[must_use]
    pub const fn for_backend(backend: RenderBackendKind) -> Self {
        match backend {
            RenderBackendKind::NativeEtalon | RenderBackendKind::DesktopWebGpu => {
                Self::tier_a_discrete()
            }
            RenderBackendKind::MobileWebGpu => Self {
                allow_ssao: false,
                max_water_quality: 0,
                allow_temporal: false,
                max_dpr_scale: 1.0,
                min_dpr_scale: GOVERNOR_REDUCED_DPR_SCALE,
            },
            RenderBackendKind::DesktopWebGl2 | RenderBackendKind::MobileWebGl2 => {
                Self::tier_c_mobile_or_webgl2()
            }
        }
    }
}
