//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Frame-time quality governor, `HOLO 0x0306` vs. explicit mesh LOD selector, and LRU slab VRAM evictor.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::tiers::{
    DEFAULT_LOD_HYSTERESIS, DEFAULT_MINIMUM_DWELL_MS, DEFAULT_OVER_BUDGET_FRAMES,
    DEFAULT_RECOVERY_FRAMES, GOVERNOR_FRAME_EMA_ALPHA, MAX_GPU_RIG_JOINTS,
    MAX_GPU_SKELETON_INSTANCES, QualityGovernorCeiling, QualityStepAction, RenderBackendKind,
    ResourcePressure, STEP_DOWN_FRAME_EMA_MS, STEP_DOWN_HYSTERESIS_FRAMES, STEP_UP_FRAME_EMA_MS,
    STEP_UP_HYSTERESIS_FRAMES,
};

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
