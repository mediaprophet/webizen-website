//! Webizen Plenum (`webizen-plenum`) Dynamic Client-Side Render Budget Governor,
//! `HOLO 0x0306` vs. Triangle Representation Selector, and LRU Slab VRAM Evictor.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Aligned with Etalon's `QualityRuntimePolicy` (`4` over-budget frames, `120` recovery frames,
//! `8_000 ms` minimum dwell), `IndirectCullPipelineGpu` (`DEFAULT_LOD_HYSTERESIS = 0.10`),
//! `MeshSlabArenaGpu`, and `etalon-render::skeletal::gpu_skin::GpuJointMotorPair` (`<= 128` joints,
//! `<= 512` concurrent GPU-skinned rigs).

#![allow(dead_code)]

use std::collections::BTreeMap;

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
/// [`PlenumQualityGovernor::step_frame_budget`].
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

/// Device-tier capability ceiling ensuring [`PlenumQualityGovernor::step_frame_budget`] never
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

/// Closed-loop frame-time governor implementing Etalon's `QualityRuntimePolicy` hysteresis
/// plus zero-heap per-frame discrete pass/DPR regulation (`step_frame_budget`).
#[derive(Clone, Debug)]
pub struct PlenumQualityGovernor {
    pub backend: RenderBackendKind,
    pub target_frame_ms: f64,
    pub quality_q: f64,
    pub over_budget_streak: u32,
    pub under_budget_streak: u32,
    pub ms_since_last_change: f64,
    pub active_gpu_rigs: usize,
    pub ema_frame_ms: f64,
    pub ema_initialized: bool,
    pub slow_ema_streak: u32,
    pub fast_ema_streak: u32,
    pub ceiling: QualityGovernorCeiling,
    pub live_ssao_enabled: bool,
    pub live_water_quality: u32,
    pub live_dpr_scale: f64,
    pub live_temporal_enabled: bool,
}

impl PlenumQualityGovernor {
    pub fn new(backend: RenderBackendKind) -> Self {
        Self::with_ceiling(backend, QualityGovernorCeiling::for_backend(backend))
    }

    pub fn with_ceiling(backend: RenderBackendKind, ceiling: QualityGovernorCeiling) -> Self {
        let initial_q = match backend {
            RenderBackendKind::NativeEtalon => 1.0,
            RenderBackendKind::DesktopWebGpu => {
                if ceiling.allow_ssao {
                    0.90
                } else {
                    0.75
                }
            }
            RenderBackendKind::DesktopWebGl2 => 0.70,
            RenderBackendKind::MobileWebGpu => 0.65,
            RenderBackendKind::MobileWebGl2 => 0.45,
        };
        let max_dpr_scale = if ceiling.max_dpr_scale.is_finite() && ceiling.max_dpr_scale > 0.0 {
            ceiling.max_dpr_scale.clamp(0.5, 1.0)
        } else {
            1.0
        };
        Self {
            backend,
            target_frame_ms: backend.target_frame_ms(),
            quality_q: initial_q,
            over_budget_streak: 0,
            under_budget_streak: 0,
            ms_since_last_change: DEFAULT_MINIMUM_DWELL_MS,
            active_gpu_rigs: 0,
            ema_frame_ms: backend.target_frame_ms(),
            ema_initialized: false,
            slow_ema_streak: 0,
            fast_ema_streak: 0,
            ceiling,
            live_ssao_enabled: ceiling.allow_ssao,
            live_water_quality: ceiling.max_water_quality,
            live_dpr_scale: max_dpr_scale,
            live_temporal_enabled: ceiling.allow_temporal,
        }
    }

    /// Update the hardware capability ceiling (e.g. when `AnvilHostProfile` or `DeviceTier`
    /// resolves) and clamp active live quality knobs to never exceed the new ceiling.
    pub fn set_ceiling(&mut self, ceiling: QualityGovernorCeiling) {
        self.ceiling = ceiling;
        if !ceiling.allow_ssao {
            self.live_ssao_enabled = false;
        }
        if self.live_water_quality > ceiling.max_water_quality {
            self.live_water_quality = ceiling.max_water_quality;
        }
        if !ceiling.allow_temporal {
            self.live_temporal_enabled = false;
        }
        let min_scale = ceiling.min_dpr_scale.clamp(0.5, 1.0);
        let max_scale = ceiling.max_dpr_scale.clamp(min_scale, 1.0);
        self.live_dpr_scale = self.live_dpr_scale.clamp(min_scale, max_scale);
        self.slow_ema_streak = 0;
        self.fast_ema_streak = 0;
    }

    /// Reset active live passes to the current `ceiling` defaults (e.g. on manual profile switch).
    pub fn reset_to_ceiling(&mut self) {
        let min_scale = self.ceiling.min_dpr_scale.clamp(0.5, 1.0);
        let max_scale = self.ceiling.max_dpr_scale.clamp(min_scale, 1.0);
        self.live_ssao_enabled = self.ceiling.allow_ssao;
        self.live_water_quality = self.ceiling.max_water_quality;
        self.live_dpr_scale = max_scale;
        self.live_temporal_enabled = self.ceiling.allow_temporal;
        self.slow_ema_streak = 0;
        self.fast_ema_streak = 0;
        self.ema_initialized = false;
    }

    /// Record one observed frame duration (ms) and update `quality_q` with hysteresis + dwell protection.
    pub fn record_frame_ms(&mut self, frame_ms: f64) -> f64 {
        if !frame_ms.is_finite() || frame_ms <= 0.0 {
            return self.quality_q;
        }
        self.ms_since_last_change += frame_ms;
        if frame_ms > self.target_frame_ms * 1.12 {
            self.over_budget_streak += 1;
            self.under_budget_streak = 0;
            if self.over_budget_streak >= DEFAULT_OVER_BUDGET_FRAMES {
                self.quality_q = (self.quality_q - 0.12).clamp(0.15, 1.0);
                self.over_budget_streak = 0;
                self.ms_since_last_change = 0.0;
            }
        } else if frame_ms < self.target_frame_ms * 0.80 {
            self.under_budget_streak += 1;
            self.over_budget_streak = 0;
            if self.under_budget_streak >= DEFAULT_RECOVERY_FRAMES
                && self.ms_since_last_change >= DEFAULT_MINIMUM_DWELL_MS
            {
                self.quality_q = (self.quality_q + 0.06).clamp(0.15, 1.0);
                self.under_budget_streak = 0;
                self.ms_since_last_change = 0.0;
            }
        } else {
            self.over_budget_streak = 0;
            self.under_budget_streak = 0;
        }
        self.quality_q
    }

    /// Zero-heap per-frame budget regulator ready to be called directly from `runtime::frame`.
    ///
    /// - When exponential-moving-average frame duration exceeds `24.0 ms` for `45` consecutive
    ///   frames, steps down one rung at a time: `SSAO off` -> `water quality tier - 1` ->
    ///   `DPR scale 0.85` -> `temporal resolve off`.
    /// - When EMA frame duration remains below `11.0 ms` for `180` consecutive frames, steps
    ///   symmetrically back up strictly bounded by `self.ceiling` (`TierBudget` / `AnvilHostProfile`).
    pub fn step_frame_budget(&mut self, frame_ms: f64) -> Option<QualityStepAction> {
        if !frame_ms.is_finite() || frame_ms <= 0.0 {
            return None;
        }
        let sample_ms = frame_ms.min(250.0);
        let _ = self.record_frame_ms(sample_ms);
        if !self.ema_initialized {
            self.ema_frame_ms = sample_ms;
            self.ema_initialized = true;
        } else {
            self.ema_frame_ms += GOVERNOR_FRAME_EMA_ALPHA * (sample_ms - self.ema_frame_ms);
        }

        let min_dpr = self.ceiling.min_dpr_scale.clamp(0.5, 1.0);
        let max_dpr = self.ceiling.max_dpr_scale.clamp(min_dpr, 1.0);

        if self.ema_frame_ms > STEP_DOWN_FRAME_EMA_MS {
            self.slow_ema_streak = self.slow_ema_streak.saturating_add(1);
            self.fast_ema_streak = 0;
            if self.slow_ema_streak >= STEP_DOWN_HYSTERESIS_FRAMES {
                self.slow_ema_streak = 0;
                if self.live_ssao_enabled {
                    self.live_ssao_enabled = false;
                    return Some(QualityStepAction::SetSsaoEnabled(false));
                }
                if self.live_water_quality > 0 {
                    self.live_water_quality -= 1;
                    return Some(QualityStepAction::SetWaterQuality(self.live_water_quality));
                }
                if self.live_dpr_scale > min_dpr + 1.0e-4 {
                    self.live_dpr_scale = min_dpr;
                    return Some(QualityStepAction::SetDprScale(min_dpr));
                }
                if self.live_temporal_enabled {
                    self.live_temporal_enabled = false;
                    return Some(QualityStepAction::SetTemporalEnabled(false));
                }
            }
            return None;
        }

        if self.ema_frame_ms < STEP_UP_FRAME_EMA_MS {
            self.fast_ema_streak = self.fast_ema_streak.saturating_add(1);
            self.slow_ema_streak = 0;
            if self.fast_ema_streak >= STEP_UP_HYSTERESIS_FRAMES {
                self.fast_ema_streak = 0;
                if !self.live_temporal_enabled && self.ceiling.allow_temporal {
                    self.live_temporal_enabled = true;
                    return Some(QualityStepAction::SetTemporalEnabled(true));
                }
                if self.live_dpr_scale + 1.0e-4 < max_dpr {
                    self.live_dpr_scale = max_dpr;
                    return Some(QualityStepAction::SetDprScale(max_dpr));
                }
                if self.live_water_quality < self.ceiling.max_water_quality {
                    self.live_water_quality += 1;
                    return Some(QualityStepAction::SetWaterQuality(self.live_water_quality));
                }
                if !self.live_ssao_enabled && self.ceiling.allow_ssao {
                    self.live_ssao_enabled = true;
                    return Some(QualityStepAction::SetSsaoEnabled(true));
                }
            }
            return None;
        }

        self.slow_ema_streak = 0;
        self.fast_ema_streak = 0;
        None
    }
}

/// Per-instance representation decision produced by the Plenum Render Governor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RepresentationChoice {
    /// Depth-writing `HOLO 0x0306` raymarch inside 12-tri proxy box (WebGPU/Native static/rigid only).
    HoloRaymarch { harmonic_k: u8, max_steps: u16 },
    /// Quantized mesh LOD (`0` = hero, `1` = mid, `2` = low) with optional GPU dual-quaternion skinning.
    ExplicitMeshLod { lod_tier: u8, gpu_skinned: bool },
    /// Octahedral impostor (`IMPO`) for distant silhouettes.
    OctahedralImpostor,
    /// Culled beyond solid-angle floor.
    Culled,
}

#[derive(Clone, Copy, Debug)]
pub struct InstanceRenderInput {
    pub bounding_sphere_m: f64,
    pub distance_m: f64,
    pub viewport_height_px: f64,
    pub has_holo_0306: bool,
    pub holo_segment_count: u16,
    pub is_skinned_rig: bool,
    pub rig_joint_count: usize,
    pub has_impostor: bool,
    pub prev_lod_tier: Option<u8>,
}

/// Select the optimal representation (`HOLO 0x0306` vs. `ExplicitMeshLod` vs. `IMPO` vs. `Culled`)
/// purely from hardware capability, live `quality_q`, screen-space solid angle, and hysteresis.
pub fn select_instance_representation(
    gov: &PlenumQualityGovernor,
    input: InstanceRenderInput,
) -> RepresentationChoice {
    let d = input.distance_m.max(0.25);
    let r = input.bounding_sphere_m.max(0.05);
    let screen_px = (r / d) * input.viewport_height_px * 1.15;

    // Far solid-angle cull (zero hardcoded species checks!)
    let cull_px = 4.0 + (1.0 - gov.quality_q) * 6.0;
    if screen_px < cull_px {
        return RepresentationChoice::Culled;
    }

    // Skinned SKL1/SKL2 organic actors ALWAYS use ExplicitMeshLod (or IMPO at distance) — never static HOLO
    if input.is_skinned_rig {
        let base_impo_thresh = 42.0 * (1.25 - 0.35 * gov.quality_q);
        let impo_thresh = if gov.quality_q < 0.45 {
            base_impo_thresh.max(48.0)
        } else {
            base_impo_thresh
        };
        if input.has_impostor && screen_px < impo_thresh {
            return RepresentationChoice::OctahedralImpostor;
        }
        let lod_tier = pick_mesh_lod_with_hysteresis(screen_px, gov.quality_q, input.prev_lod_tier);
        let gpu_skinned = gov.backend.supports_gpu_dq_skinning()
            && input.rig_joint_count <= MAX_GPU_RIG_JOINTS
            && gov.active_gpu_rigs < MAX_GPU_SKELETON_INSTANCES;
        return RepresentationChoice::ExplicitMeshLod {
            lod_tier,
            gpu_skinned,
        };
    }

    // Distant impostor fallback (including < 48 px under low quality_q < 0.45)
    let base_impo_thresh = 18.0 + (1.0 - gov.quality_q) * 24.0;
    let impo_thresh = if gov.quality_q < 0.45 {
        base_impo_thresh.max(48.0)
    } else {
        base_impo_thresh
    };
    if input.has_impostor && screen_px < impo_thresh {
        return RepresentationChoice::OctahedralImpostor;
    }

    // Static / rigid-articulated assets: prefer depth-writing HOLO 0x0306 on WebGPU/Native when eligible
    if gov.backend.supports_holo_depth_raymarch()
        && input.has_holo_0306
        && input.holo_segment_count > 0
        && screen_px >= 18.0
        && screen_px <= input.viewport_height_px * 0.85
    {
        let k_f = (2.0 + (screen_px / 28.0) * gov.quality_q).clamp(1.0, 12.0);
        let harmonic_k = k_f.round() as u8;
        let max_steps = if gov.quality_q > 0.75 { 28 } else if gov.quality_q > 0.45 { 20 } else { 14 };
        return RepresentationChoice::HoloRaymarch {
            harmonic_k,
            max_steps,
        };
    }

    let lod_tier = pick_mesh_lod_with_hysteresis(screen_px, gov.quality_q, input.prev_lod_tier);
    RepresentationChoice::ExplicitMeshLod {
        lod_tier,
        gpu_skinned: false,
    }
}

fn pick_mesh_lod_with_hysteresis(screen_px: f64, quality_q: f64, prev: Option<u8>) -> u8 {
    let t01 = 150.0 * (1.30 - 0.40 * quality_q);
    let t12 = 55.0 * (1.30 - 0.40 * quality_q);
    match prev {
        Some(0) => {
            if screen_px < t01 * (1.0 - DEFAULT_LOD_HYSTERESIS) { 1 } else { 0 }
        }
        Some(1) => {
            if screen_px > t01 * (1.0 + DEFAULT_LOD_HYSTERESIS) {
                0
            } else if screen_px < t12 * (1.0 - DEFAULT_LOD_HYSTERESIS) {
                2
            } else {
                1
            }
        }
        Some(2) => {
            if screen_px > t12 * (1.0 + DEFAULT_LOD_HYSTERESIS) { 1 } else { 2 }
        }
        _ => {
            if screen_px >= t01 { 0 } else if screen_px >= t12 { 1 } else { 2 }
        }
    }
}

/// Deduplicated `(leaf_sha256, rep_bucket)` VRAM slab entry with `AREF` refcount & LRU eviction.
#[derive(Clone, Debug)]
pub struct SlabResidencyEntry {
    pub key: String,
    pub bytes: u64,
    pub pinned: bool,
    pub refcount: u32,
    pub last_visible_frame: u64,
}

#[derive(Clone, Debug)]
pub struct SlabVramEvictor {
    pub budget_bytes: u64,
    pub resident_bytes: u64,
    entries: BTreeMap<String, SlabResidencyEntry>,
}

impl SlabVramEvictor {
    pub fn new(budget_mib: u64) -> Self {
        Self {
            budget_bytes: budget_mib * 1024 * 1024,
            resident_bytes: 0,
            entries: BTreeMap::new(),
        }
    }

    pub fn pressure(&self) -> ResourcePressure {
        let frac = self.resident_bytes as f64 / self.budget_bytes.max(1) as f64;
        if frac >= 0.92 {
            ResourcePressure::Critical
        } else if frac >= 0.80 {
            ResourcePressure::High
        } else if frac >= 0.65 {
            ResourcePressure::Elevated
        } else {
            ResourcePressure::Nominal
        }
    }

    pub fn acquire(&mut self, key: impl Into<String>, bytes: u64, pinned: bool, frame: u64) {
        let k = key.into();
        if let Some(e) = self.entries.get_mut(&k) {
            e.refcount = e.refcount.saturating_add(1);
            e.pinned |= pinned;
            e.last_visible_frame = frame;
            return;
        }
        self.resident_bytes = self.resident_bytes.saturating_add(bytes);
        self.entries.insert(
            k.clone(),
            SlabResidencyEntry {
                key: k,
                bytes,
                pinned,
                refcount: 1,
                last_visible_frame: frame,
            },
        );
    }

    pub fn release(&mut self, key: &str) {
        if let Some(e) = self.entries.get_mut(key) {
            e.refcount = e.refcount.saturating_sub(1);
        }
    }

    /// Evict unpinned, zero-refcount slabs in LRU order until resident VRAM drops below 78% budget.
    pub fn evict_lru_to_target(&mut self) -> Vec<String> {
        let target = (self.budget_bytes as f64 * 0.78) as u64;
        if self.resident_bytes <= target {
            return Vec::new();
        }
        let mut candidates: Vec<(u64, String, u64)> = self
            .entries
            .values()
            .filter(|e| !e.pinned && e.refcount == 0)
            .map(|e| (e.last_visible_frame, e.key.clone(), e.bytes))
            .collect();
        candidates.sort_by_key(|(f, _, _)| *f);

        let mut evicted = Vec::new();
        for (_, k, b) in candidates {
            if self.resident_bytes <= target {
                break;
            }
            self.entries.remove(&k);
            self.resident_bytes = self.resident_bytes.saturating_sub(b);
            evicted.push(k);
        }
        evicted
    }
}

#[cfg(test)]
mod tests {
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
}
