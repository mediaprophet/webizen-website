// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! 6-level human-safety-first render policy precedence cascade and sandbox caps.

use serde::{Deserialize, Serialize};

use super::super::anvil_output_guard::AnvilHostProfile;

pub const OUT05_HARDING_CEILING_HZ: f32 = 3.0;
pub const OUT05_MAX_FLASH_HZ: f32 = 2.95;
pub const REDUCED_MOTION_MAX_STROBE_HZ: f32 = 1.0;
pub const DEFAULT_MAX_LUT_DIM: u32 = 33;
pub const DEFAULT_MAX_ORIGIN_VRAM_BYTES: u64 = 128 * 1024 * 1024;
pub const DEFAULT_MAX_SCATTER_INSTANCES: u32 = 65_536;
pub const DEFAULT_MAX_EMISSIVE_LIGHTS: u32 = 64;

/// Canonical 6-level precedence cascade (lower discriminant = higher priority).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PolicyLevel {
    HumanSafetyAndEpistemicFloor = 1,
    UserObserverLensOverride = 2,
    HostShellPlayerPolicy = 3,
    RealmGlobalLookSheet = 4,
    LocalZoneWeatherEvent = 5,
    AssetCartridgeScope = 6,
}

impl PolicyLevel {
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
    #[must_use]
    pub const fn outranks(self, other: Self) -> bool {
        (self as u8) < (other as u8)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ObserverLensMode { #[default] NaturalPhotometric, ScientificNeutral, HighContrastAccessible, ThermalRadiometric, CvdSafeDiagnostic }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TonemapMode { #[default] Agx, KhronosPbrNeutral, AcesFilmic, ReinhardExtended }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PaletteLockMode { #[default] None, OkabeIto }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PolicyField {
    Out05MaxFlashHz, PrefersReducedMotion, CvdPaletteLock, SanctuaryVisOnlyGate,
    ObserverLensMode, ScientificNeutralTonemap, DisableArtisticLensImperfections,
    QualityProfile, LutDim, OriginVramBytes, ScatterInstances, EmissiveLights,
    MotionBlurStrength, CameraShakeStrength, EmissiveStrobeHz,
    GlobalSunState, GlobalSkyState, GlobalFogDensity, GlobalExposureEv, GlobalLutEnabled, GlobalTonemapMode,
    LocalWetness, LocalCharAmount, LocalTurgor, EmissiveRoleRequest, TdrQuarantined,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PolicyDecisionKind { Clamped, Rejected }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PolicyRejectReason {
    SafetyFloorUnoverridable, EpistemicVisOnlyGateLocked, AssetScopeGlobalMutationForbidden,
    SandboxCapExceeded, LowerPrecedenceOverridden, InvalidNonFiniteValue, InvalidPolicyToken,
    ScientificLensDisablesArtisticOptics, TdrQuarantineLocked,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyDecisionRecord {
    pub requested_by: PolicyLevel,
    pub origin_id: u64,
    pub field: PolicyField,
    pub kind: PolicyDecisionKind,
    pub reason: PolicyRejectReason,
    pub detail: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxCaps {
    pub host_profile: AnvilHostProfile,
    pub max_lut_dim: u32,
    pub max_origin_vram_bytes: u64,
    pub max_scatter_instances: u32,
    pub max_emissive_lights: u32,
    pub tdr_quarantined: bool,
}

impl Default for SandboxCaps {
    fn default() -> Self {
        Self::for_host_profile(AnvilHostProfile::H3DesktopIntegrated)
    }
}

impl SandboxCaps {
    /// Builds sandbox caps for interactive host profiles `AnvilHostProfile::H0..H5`.
    /// `H6` is an offline/exhibit master tier outside interactive browser caps.
    #[must_use]
    pub const fn for_host_profile(host_profile: AnvilHostProfile) -> Self {
        let (vram, scatter, lights) = match host_profile {
            AnvilHostProfile::H0WebGl2Safe => (32 * 1024 * 1024, 4_096, 8),
            AnvilHostProfile::H1WebGpuCompat => (64 * 1024 * 1024, 16_384, 16),
            AnvilHostProfile::H2MobileTile => (64 * 1024 * 1024, 24_576, 24),
            AnvilHostProfile::H3DesktopIntegrated => {
                (DEFAULT_MAX_ORIGIN_VRAM_BYTES, DEFAULT_MAX_SCATTER_INSTANCES, 32)
            }
            AnvilHostProfile::H4DesktopDiscrete => (256 * 1024 * 1024, 131_072, 64),
            AnvilHostProfile::H5WorkstationUltra => (512 * 1024 * 1024, 262_144, 128),
        };
        Self {
            host_profile,
            max_lut_dim: DEFAULT_MAX_LUT_DIM,
            max_origin_vram_bytes: vram,
            max_scatter_instances: scatter,
            max_emissive_lights: lights,
            tdr_quarantined: false,
        }
    }

    #[must_use]
    pub const fn effective_max_lut_dim(&self) -> u32 {
        if self.max_lut_dim < DEFAULT_MAX_LUT_DIM {
            self.max_lut_dim
        } else {
            DEFAULT_MAX_LUT_DIM
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PolicyPatch {
    pub out05_max_flash_hz: Option<f32>,
    pub prefers_reduced_motion: Option<bool>,
    pub cvd_palette_lock: Option<PaletteLockMode>,
    pub sanctuary_vis_only_gate: Option<bool>,
    pub observer_lens_mode: Option<ObserverLensMode>,
    pub scientific_neutral_tonemap: Option<bool>,
    pub disable_artistic_lens_imperfections: Option<bool>,
    pub quality_profile: Option<AnvilHostProfile>,
    pub lut_dim: Option<u32>,
    pub origin_vram_bytes: Option<u64>,
    pub scatter_instances: Option<u32>,
    pub emissive_lights: Option<u32>,
    pub motion_blur_strength: Option<f32>,
    pub camera_shake_strength: Option<f32>,
    pub emissive_strobe_hz: Option<f32>,
    pub global_sun_elevation_deg: Option<f32>,
    pub global_sky_turbidity: Option<f32>,
    pub global_fog_density: Option<f32>,
    pub global_exposure_ev: Option<f32>,
    pub global_lut_enabled: Option<bool>,
    pub global_tonemap_mode: Option<TonemapMode>,
    pub local_wetness: Option<f32>,
    pub local_char_amount: Option<f32>,
    pub local_turgor: Option<f32>,
    pub emissive_role_request: Option<String>,
    pub tdr_quarantined: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScopedPolicyRequest {
    pub level: PolicyLevel,
    pub origin_id: u64,
    pub label: String,
    pub patch: PolicyPatch,
}

impl ScopedPolicyRequest {
    #[must_use]
    pub fn new(level: PolicyLevel, origin_id: u64, label: impl Into<String>, patch: PolicyPatch) -> Self {
        Self { level, origin_id, label: label.into(), patch }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResolvedRenderPolicy {
    pub out05_max_flash_hz: f32,
    pub prefers_reduced_motion: bool,
    pub cvd_palette_lock: PaletteLockMode,
    pub sanctuary_vis_only_gate: bool,
    pub observer_lens_mode: ObserverLensMode,
    pub scientific_neutral_tonemap: bool,
    pub disable_artistic_lens_imperfections: bool,
    pub quality_profile: AnvilHostProfile,
    pub lut_dim: u32,
    pub origin_vram_bytes: u64,
    pub scatter_instances: u32,
    pub emissive_lights: u32,
    pub motion_blur_strength: f32,
    pub camera_shake_strength: f32,
    pub emissive_strobe_hz: f32,
    pub global_sun_elevation_deg: f32,
    pub global_sky_turbidity: f32,
    pub global_fog_density: f32,
    pub global_exposure_ev: f32,
    pub global_lut_enabled: bool,
    pub global_tonemap_mode: TonemapMode,
    pub local_wetness: f32,
    pub local_char_amount: f32,
    pub local_turgor: f32,
    pub emissive_role_request: Option<String>,
    pub tdr_quarantined: bool,
    pub audit_log: Vec<PolicyDecisionRecord>,
}

impl ResolvedRenderPolicy {
    #[must_use]
    pub fn is_safety_compliant(&self) -> bool {
        let flash_ok = self.out05_max_flash_hz.is_finite()
            && self.out05_max_flash_hz > 0.0
            && self.out05_max_flash_hz < OUT05_HARDING_CEILING_HZ
            && self.emissive_strobe_hz.is_finite()
            && self.emissive_strobe_hz >= 0.0
            && self.emissive_strobe_hz <= self.out05_max_flash_hz;
        let motion_ok = !self.prefers_reduced_motion
            || (self.emissive_strobe_hz <= REDUCED_MOTION_MAX_STROBE_HZ
                && self.motion_blur_strength == 0.0
                && self.camera_shake_strength == 0.0);
        flash_ok && motion_ok && self.lut_dim <= DEFAULT_MAX_LUT_DIM
    }

    #[must_use]
    pub fn has_decision(&self, field: PolicyField, reason: PolicyRejectReason) -> bool {
        self.audit_log.iter().any(|r| r.field == field && r.reason == reason)
    }

    fn log(&mut self, level: PolicyLevel, origin_id: u64, field: PolicyField, kind: PolicyDecisionKind, reason: PolicyRejectReason, detail: impl Into<String>) {
        self.audit_log.push(PolicyDecisionRecord { requested_by: level, origin_id, field, kind, reason, detail: detail.into() });
    }
}

fn push_log(audit_log: &mut Vec<PolicyDecisionRecord>, level: PolicyLevel, origin_id: u64, field: PolicyField, kind: PolicyDecisionKind, reason: PolicyRejectReason, detail: impl Into<String>) {
    audit_log.push(PolicyDecisionRecord { requested_by: level, origin_id, field, kind, reason, detail: detail.into() });
}

fn claim_val<T: Copy>(audit_log: &mut Vec<PolicyDecisionRecord>, claimed: &mut u32, bit: u32, slot: &mut T, req: &ScopedPolicyRequest, field: PolicyField, value: T) {
    if (*claimed & bit) != 0 {
        push_log(audit_log, req.level, req.origin_id, field, PolicyDecisionKind::Rejected, PolicyRejectReason::LowerPrecedenceOverridden, "overridden by higher precedence level");
    } else {
        *slot = value;
        *claimed |= bit;
    }
}

fn claim_f32(audit_log: &mut Vec<PolicyDecisionRecord>, claimed: &mut u32, bit: u32, slot: &mut f32, req: &ScopedPolicyRequest, field: PolicyField, value: f32, min: f32, max: f32) {
    if !value.is_finite() {
        push_log(audit_log, req.level, req.origin_id, field, PolicyDecisionKind::Rejected, PolicyRejectReason::InvalidNonFiniteValue, "non-finite float rejected");
    } else if (*claimed & bit) != 0 {
        push_log(audit_log, req.level, req.origin_id, field, PolicyDecisionKind::Rejected, PolicyRejectReason::LowerPrecedenceOverridden, "overridden by higher precedence level");
    } else {
        let clamped = value.clamp(min, max);
        if clamped != value {
            push_log(audit_log, req.level, req.origin_id, field, PolicyDecisionKind::Clamped, PolicyRejectReason::SandboxCapExceeded, format!("clamped {value} to {clamped}"));
        }
        *slot = clamped;
        *claimed |= bit;
    }
}

fn claim_global_f32(audit_log: &mut Vec<PolicyDecisionRecord>, claimed: &mut u32, bit: u32, slot: &mut f32, req: &ScopedPolicyRequest, field: PolicyField, val: Option<f32>, min: f32, max: f32) {
    if let Some(v) = val {
        if req.level == PolicyLevel::AssetCartridgeScope {
            push_log(audit_log, req.level, req.origin_id, field, PolicyDecisionKind::Rejected, PolicyRejectReason::AssetScopeGlobalMutationForbidden, "asset cannot mutate global realm state");
        } else {
            claim_f32(audit_log, claimed, bit, slot, req, field, v, min, max);
        }
    }
}

fn claim_global_val<T: Copy>(audit_log: &mut Vec<PolicyDecisionRecord>, claimed: &mut u32, bit: u32, slot: &mut T, req: &ScopedPolicyRequest, field: PolicyField, val: Option<T>) {
    if let Some(v) = val {
        if req.level == PolicyLevel::AssetCartridgeScope {
            push_log(audit_log, req.level, req.origin_id, field, PolicyDecisionKind::Rejected, PolicyRejectReason::AssetScopeGlobalMutationForbidden, "asset cannot mutate global realm state");
        } else {
            claim_val(audit_log, claimed, bit, slot, req, field, v);
        }
    }
}

fn is_valid_emissive_role(role: &str) -> bool {
    matches!(role, "appearance_only" | "direct_ltc" | "gi_only" | "full_coupled")
}

fn claim_capped_u32(audit_log: &mut Vec<PolicyDecisionRecord>, claimed: &mut u32, bit: u32, slot: &mut u32, req: &ScopedPolicyRequest, field: PolicyField, val: Option<u32>, min: u32, max: u32) {
    if let Some(v) = val {
        if req.level == PolicyLevel::AssetCartridgeScope {
            push_log(audit_log, req.level, req.origin_id, field, PolicyDecisionKind::Rejected, PolicyRejectReason::AssetScopeGlobalMutationForbidden, "asset cannot mutate host cap");
        } else if (*claimed & bit) != 0 {
            push_log(audit_log, req.level, req.origin_id, field, PolicyDecisionKind::Rejected, PolicyRejectReason::LowerPrecedenceOverridden, "overridden by higher precedence level");
        } else {
            let cap = v.clamp(min, max);
            if cap != v {
                push_log(audit_log, req.level, req.origin_id, field, PolicyDecisionKind::Clamped, PolicyRejectReason::SandboxCapExceeded, format!("clamped {v} to {cap}"));
            }
            *slot = cap;
            *claimed |= bit;
        }
    }
}

fn apply_safety(out: &mut ResolvedRenderPolicy, l1_mask: &mut u8, req: &ScopedPolicyRequest) {
    let p = &req.patch;
    let is_l1 = req.level == PolicyLevel::HumanSafetyAndEpistemicFloor;
    let is_asset = req.level == PolicyLevel::AssetCartridgeScope;
    if let Some(hz) = p.out05_max_flash_hz {
        if is_asset {
            out.log(req.level, req.origin_id, PolicyField::Out05MaxFlashHz, PolicyDecisionKind::Rejected, PolicyRejectReason::AssetScopeGlobalMutationForbidden, "asset cannot mutate Level-1 safety floor");
        } else if !hz.is_finite() || hz <= 0.0 {
            out.log(req.level, req.origin_id, PolicyField::Out05MaxFlashHz, PolicyDecisionKind::Rejected, PolicyRejectReason::InvalidNonFiniteValue, "non-finite or non-positive Hz");
        } else if !is_l1 && (*l1_mask & 1) != 0 {
            if hz != out.out05_max_flash_hz { out.log(req.level, req.origin_id, PolicyField::Out05MaxFlashHz, PolicyDecisionKind::Rejected, PolicyRejectReason::SafetyFloorUnoverridable, "cannot override explicit Level-1 OUT-05 ceiling"); }
        } else if hz > OUT05_MAX_FLASH_HZ {
            out.log(req.level, req.origin_id, PolicyField::Out05MaxFlashHz, PolicyDecisionKind::Clamped, PolicyRejectReason::SafetyFloorUnoverridable, format!("clamped {hz} Hz to {OUT05_MAX_FLASH_HZ} Hz"));
            out.out05_max_flash_hz = out.out05_max_flash_hz.min(OUT05_MAX_FLASH_HZ);
            if is_l1 { *l1_mask |= 1; }
        } else if is_l1 && (*l1_mask & 1) == 0 {
            out.out05_max_flash_hz = hz; *l1_mask |= 1;
        } else if hz < out.out05_max_flash_hz {
            out.out05_max_flash_hz = hz;
        } else if hz > out.out05_max_flash_hz {
            out.log(req.level, req.origin_id, PolicyField::Out05MaxFlashHz, PolicyDecisionKind::Rejected, PolicyRejectReason::SafetyFloorUnoverridable, "cannot raise OUT-05 flash ceiling");
        }
    }
    if let Some(rm) = p.prefers_reduced_motion {
        if is_asset {
            out.log(req.level, req.origin_id, PolicyField::PrefersReducedMotion, PolicyDecisionKind::Rejected, PolicyRejectReason::AssetScopeGlobalMutationForbidden, "asset cannot mutate Level-1 safety floor");
        } else if is_l1 {
            if (*l1_mask & 2) == 0 { out.prefers_reduced_motion = rm; *l1_mask |= 2; }
            else if rm { out.prefers_reduced_motion = true; }
            else if out.prefers_reduced_motion { out.log(req.level, req.origin_id, PolicyField::PrefersReducedMotion, PolicyDecisionKind::Rejected, PolicyRejectReason::SafetyFloorUnoverridable, "cannot disable prefers-reduced-motion"); }
        } else if (*l1_mask & 2) != 0 {
            if rm != out.prefers_reduced_motion { out.log(req.level, req.origin_id, PolicyField::PrefersReducedMotion, PolicyDecisionKind::Rejected, PolicyRejectReason::SafetyFloorUnoverridable, "cannot override explicit Level-1 reduced-motion setting"); }
        } else if rm { out.prefers_reduced_motion = true; }
        else if out.prefers_reduced_motion { out.log(req.level, req.origin_id, PolicyField::PrefersReducedMotion, PolicyDecisionKind::Rejected, PolicyRejectReason::SafetyFloorUnoverridable, "cannot disable prefers-reduced-motion"); }
    }
    if let Some(lock) = p.cvd_palette_lock {
        if is_asset {
            out.log(req.level, req.origin_id, PolicyField::CvdPaletteLock, PolicyDecisionKind::Rejected, PolicyRejectReason::AssetScopeGlobalMutationForbidden, "asset cannot mutate Level-1 safety floor");
        } else if is_l1 {
            if (*l1_mask & 4) == 0 { out.cvd_palette_lock = lock; *l1_mask |= 4; }
            else if lock != PaletteLockMode::None { out.cvd_palette_lock = lock; }
            else if out.cvd_palette_lock != PaletteLockMode::None { out.log(req.level, req.origin_id, PolicyField::CvdPaletteLock, PolicyDecisionKind::Rejected, PolicyRejectReason::SafetyFloorUnoverridable, "cannot unlock Okabe-Ito CVD palette"); }
        } else if (*l1_mask & 4) != 0 {
            if lock != out.cvd_palette_lock { out.log(req.level, req.origin_id, PolicyField::CvdPaletteLock, PolicyDecisionKind::Rejected, PolicyRejectReason::SafetyFloorUnoverridable, "cannot override explicit Level-1 CVD palette lock"); }
        } else if out.cvd_palette_lock == PaletteLockMode::None && lock != PaletteLockMode::None { out.cvd_palette_lock = lock; }
        else if out.cvd_palette_lock != PaletteLockMode::None && lock == PaletteLockMode::None { out.log(req.level, req.origin_id, PolicyField::CvdPaletteLock, PolicyDecisionKind::Rejected, PolicyRejectReason::SafetyFloorUnoverridable, "cannot unlock Okabe-Ito CVD palette"); }
    }
    if let Some(vis) = p.sanctuary_vis_only_gate {
        if is_asset {
            out.log(req.level, req.origin_id, PolicyField::SanctuaryVisOnlyGate, PolicyDecisionKind::Rejected, PolicyRejectReason::AssetScopeGlobalMutationForbidden, "asset cannot mutate Schema 134 VIS_ONLY gate");
        } else if is_l1 {
            if (*l1_mask & 8) == 0 { out.sanctuary_vis_only_gate = vis; *l1_mask |= 8; }
            else if vis { out.sanctuary_vis_only_gate = true; }
            else if out.sanctuary_vis_only_gate { out.log(req.level, req.origin_id, PolicyField::SanctuaryVisOnlyGate, PolicyDecisionKind::Rejected, PolicyRejectReason::EpistemicVisOnlyGateLocked, "Schema 134 VIS_ONLY gate locked"); }
        } else if (*l1_mask & 8) != 0 {
            if vis != out.sanctuary_vis_only_gate { out.log(req.level, req.origin_id, PolicyField::SanctuaryVisOnlyGate, PolicyDecisionKind::Rejected, PolicyRejectReason::EpistemicVisOnlyGateLocked, "cannot override explicit Level-1 VIS_ONLY gate"); }
        } else if vis { out.sanctuary_vis_only_gate = true; }
        else if out.sanctuary_vis_only_gate { out.log(req.level, req.origin_id, PolicyField::SanctuaryVisOnlyGate, PolicyDecisionKind::Rejected, PolicyRejectReason::EpistemicVisOnlyGateLocked, "Schema 134 VIS_ONLY gate locked"); }
    }
}

fn finalize_invariants(out: &mut ResolvedRenderPolicy, max_lut: u32) {
    let l1 = PolicyLevel::HumanSafetyAndEpistemicFloor;
    if out.scientific_neutral_tonemap || out.observer_lens_mode == ObserverLensMode::ScientificNeutral {
        out.global_tonemap_mode = TonemapMode::KhronosPbrNeutral;
        out.disable_artistic_lens_imperfections = true;
    }
    if out.disable_artistic_lens_imperfections && out.motion_blur_strength > 0.0 {
        out.motion_blur_strength = 0.0;
        out.log(PolicyLevel::UserObserverLensOverride, 0, PolicyField::MotionBlurStrength, PolicyDecisionKind::Clamped, PolicyRejectReason::ScientificLensDisablesArtisticOptics, "motion blur disabled under scientific neutral lens");
    }
    out.out05_max_flash_hz = out.out05_max_flash_hz.clamp(0.01, OUT05_MAX_FLASH_HZ);
    if out.emissive_strobe_hz > out.out05_max_flash_hz {
        out.emissive_strobe_hz = out.out05_max_flash_hz;
        out.log(l1, 0, PolicyField::EmissiveStrobeHz, PolicyDecisionKind::Clamped, PolicyRejectReason::SafetyFloorUnoverridable, format!("clamped strobe to OUT-05 floor {} Hz", out.out05_max_flash_hz));
    }
    if out.prefers_reduced_motion {
        if out.emissive_strobe_hz > REDUCED_MOTION_MAX_STROBE_HZ {
            out.emissive_strobe_hz = REDUCED_MOTION_MAX_STROBE_HZ;
            out.log(l1, 0, PolicyField::EmissiveStrobeHz, PolicyDecisionKind::Clamped, PolicyRejectReason::SafetyFloorUnoverridable, "prefers-reduced-motion caps strobe Hz at 1.0");
        }
        if out.motion_blur_strength > 0.0 {
            out.motion_blur_strength = 0.0;
            out.log(l1, 0, PolicyField::MotionBlurStrength, PolicyDecisionKind::Clamped, PolicyRejectReason::SafetyFloorUnoverridable, "prefers-reduced-motion disables motion blur");
        }
        if out.camera_shake_strength > 0.0 {
            out.camera_shake_strength = 0.0;
            out.log(l1, 0, PolicyField::CameraShakeStrength, PolicyDecisionKind::Clamped, PolicyRejectReason::SafetyFloorUnoverridable, "prefers-reduced-motion disables camera shake");
        }
    }
    out.lut_dim = out.lut_dim.min(max_lut).min(DEFAULT_MAX_LUT_DIM);
}

/// Resolve an arbitrary slice of scoped requests under the 6-level safety-first cascade.
#[must_use]
pub fn resolve_policy_stack(requests: &[ScopedPolicyRequest], host_caps: &SandboxCaps) -> ResolvedRenderPolicy {
    let max_lut = host_caps.effective_max_lut_dim().max(2);
    let mut order: Vec<usize> = (0..requests.len()).collect();
    order.sort_by_key(|&i| (requests[i].level.as_u8(), i));

    let mut out = ResolvedRenderPolicy {
        out05_max_flash_hz: OUT05_MAX_FLASH_HZ,
        prefers_reduced_motion: false,
        cvd_palette_lock: PaletteLockMode::None,
        sanctuary_vis_only_gate: true,
        observer_lens_mode: ObserverLensMode::NaturalPhotometric,
        scientific_neutral_tonemap: false,
        disable_artistic_lens_imperfections: false,
        quality_profile: host_caps.host_profile,
        lut_dim: max_lut.min(DEFAULT_MAX_LUT_DIM),
        origin_vram_bytes: host_caps.max_origin_vram_bytes,
        scatter_instances: host_caps.max_scatter_instances,
        emissive_lights: host_caps.max_emissive_lights,
        motion_blur_strength: 0.0,
        camera_shake_strength: 0.0,
        emissive_strobe_hz: 0.0,
        global_sun_elevation_deg: 38.0,
        global_sky_turbidity: 2.2,
        global_fog_density: 0.0015,
        global_exposure_ev: 0.0,
        global_lut_enabled: true,
        global_tonemap_mode: TonemapMode::Agx,
        local_wetness: 0.0,
        local_char_amount: 0.0,
        local_turgor: 1.0,
        emissive_role_request: None,
        tdr_quarantined: host_caps.tdr_quarantined,
        audit_log: Vec::new(),
    };
    let mut mask = 0u32;
    let mut l1_safety_mask = 0u8;

    for idx in order {
        let req = &requests[idx];
        let p = &req.patch;
        apply_safety(&mut out, &mut l1_safety_mask, req);
        claim_global_val(&mut out.audit_log, &mut mask, 1 << 0, &mut out.observer_lens_mode, req, PolicyField::ObserverLensMode, p.observer_lens_mode);
        claim_global_val(&mut out.audit_log, &mut mask, 1 << 1, &mut out.scientific_neutral_tonemap, req, PolicyField::ScientificNeutralTonemap, p.scientific_neutral_tonemap);
        claim_global_val(&mut out.audit_log, &mut mask, 1 << 2, &mut out.disable_artistic_lens_imperfections, req, PolicyField::DisableArtisticLensImperfections, p.disable_artistic_lens_imperfections);
        claim_global_val(&mut out.audit_log, &mut mask, 1 << 3, &mut out.quality_profile, req, PolicyField::QualityProfile, p.quality_profile);
        claim_capped_u32(&mut out.audit_log, &mut mask, 1 << 4, &mut out.lut_dim, req, PolicyField::LutDim, p.lut_dim, 2, max_lut);
        if let Some(v) = p.origin_vram_bytes {
            if req.level == PolicyLevel::AssetCartridgeScope {
                out.log(req.level, req.origin_id, PolicyField::OriginVramBytes, PolicyDecisionKind::Rejected, PolicyRejectReason::AssetScopeGlobalMutationForbidden, "asset cannot mutate host VRAM cap");
            } else if (mask & (1 << 5)) != 0 {
                out.log(req.level, req.origin_id, PolicyField::OriginVramBytes, PolicyDecisionKind::Rejected, PolicyRejectReason::LowerPrecedenceOverridden, "overridden by higher precedence level");
            } else {
                let cap = v.min(host_caps.max_origin_vram_bytes);
                if cap != v { out.log(req.level, req.origin_id, PolicyField::OriginVramBytes, PolicyDecisionKind::Clamped, PolicyRejectReason::SandboxCapExceeded, format!("VRAM {v} clamped to {cap}")); }
                out.origin_vram_bytes = cap; mask |= 1 << 5;
            }
        }
        claim_capped_u32(&mut out.audit_log, &mut mask, 1 << 6, &mut out.scatter_instances, req, PolicyField::ScatterInstances, p.scatter_instances, 0, host_caps.max_scatter_instances);
        claim_capped_u32(&mut out.audit_log, &mut mask, 1 << 7, &mut out.emissive_lights, req, PolicyField::EmissiveLights, p.emissive_lights, 0, host_caps.max_emissive_lights);
        if let Some(q) = p.tdr_quarantined {
            if req.level == PolicyLevel::AssetCartridgeScope { out.log(req.level, req.origin_id, PolicyField::TdrQuarantined, PolicyDecisionKind::Rejected, PolicyRejectReason::AssetScopeGlobalMutationForbidden, "asset cannot mutate TDR quarantine state"); }
            else if q { out.tdr_quarantined = true; }
            else if out.tdr_quarantined { out.log(req.level, req.origin_id, PolicyField::TdrQuarantined, PolicyDecisionKind::Rejected, PolicyRejectReason::TdrQuarantineLocked, "cannot clear active TDR quarantine"); }
        }
        if let Some(v) = p.motion_blur_strength { claim_f32(&mut out.audit_log, &mut mask, 1 << 8, &mut out.motion_blur_strength, req, PolicyField::MotionBlurStrength, v, 0.0, 1.0); }
        if let Some(v) = p.camera_shake_strength { claim_f32(&mut out.audit_log, &mut mask, 1 << 9, &mut out.camera_shake_strength, req, PolicyField::CameraShakeStrength, v, 0.0, 1.0); }
        if let Some(v) = p.emissive_strobe_hz { claim_f32(&mut out.audit_log, &mut mask, 1 << 10, &mut out.emissive_strobe_hz, req, PolicyField::EmissiveStrobeHz, v, 0.0, OUT05_MAX_FLASH_HZ); }
        claim_global_f32(&mut out.audit_log, &mut mask, 1 << 11, &mut out.global_sun_elevation_deg, req, PolicyField::GlobalSunState, p.global_sun_elevation_deg, -90.0, 90.0);
        claim_global_f32(&mut out.audit_log, &mut mask, 1 << 12, &mut out.global_sky_turbidity, req, PolicyField::GlobalSkyState, p.global_sky_turbidity, 1.0, 20.0);
        claim_global_f32(&mut out.audit_log, &mut mask, 1 << 13, &mut out.global_fog_density, req, PolicyField::GlobalFogDensity, p.global_fog_density, 0.0, 1.0);
        claim_global_f32(&mut out.audit_log, &mut mask, 1 << 14, &mut out.global_exposure_ev, req, PolicyField::GlobalExposureEv, p.global_exposure_ev, -12.0, 12.0);
        claim_global_val(&mut out.audit_log, &mut mask, 1 << 15, &mut out.global_lut_enabled, req, PolicyField::GlobalLutEnabled, p.global_lut_enabled);
        claim_global_val(&mut out.audit_log, &mut mask, 1 << 16, &mut out.global_tonemap_mode, req, PolicyField::GlobalTonemapMode, p.global_tonemap_mode);
        if let Some(v) = p.local_wetness { claim_f32(&mut out.audit_log, &mut mask, 1 << 17, &mut out.local_wetness, req, PolicyField::LocalWetness, v, 0.0, 1.0); }
        if let Some(v) = p.local_char_amount { claim_f32(&mut out.audit_log, &mut mask, 1 << 18, &mut out.local_char_amount, req, PolicyField::LocalCharAmount, v, 0.0, 1.0); }
        if let Some(v) = p.local_turgor { claim_f32(&mut out.audit_log, &mut mask, 1 << 19, &mut out.local_turgor, req, PolicyField::LocalTurgor, v, 0.0, 1.0); }
        if let Some(ref role) = p.emissive_role_request {
            if (mask & (1 << 20)) != 0 {
                out.log(req.level, req.origin_id, PolicyField::EmissiveRoleRequest, PolicyDecisionKind::Rejected, PolicyRejectReason::LowerPrecedenceOverridden, "overridden by higher precedence level");
            } else if is_valid_emissive_role(role) {
                out.emissive_role_request = Some(role.clone()); mask |= 1 << 20;
            } else {
                out.log(req.level, req.origin_id, PolicyField::EmissiveRoleRequest, PolicyDecisionKind::Rejected, PolicyRejectReason::InvalidPolicyToken, format!("invalid emissive role '{role}'; defaulted to appearance_only"));
                out.emissive_role_request = Some("appearance_only".into()); mask |= 1 << 20;
            }
        }
    }

    finalize_invariants(&mut out, max_lut);
    out
}
