// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! 6-level human-safety-first render policy precedence cascade, version-skew
//! migration/fallback rules, and GPU TDR watchdog quarantine.

mod cascade;
mod tdr_quarantine;
mod version_skew;

#[cfg(test)]
mod tests;

pub use cascade::{
    resolve_policy_stack, ObserverLensMode, PaletteLockMode, PolicyDecisionKind,
    PolicyDecisionRecord, PolicyField, PolicyLevel, PolicyPatch, PolicyRejectReason,
    ResolvedRenderPolicy, SandboxCaps, ScopedPolicyRequest, TonemapMode,
    DEFAULT_MAX_EMISSIVE_LIGHTS, DEFAULT_MAX_LUT_DIM, DEFAULT_MAX_ORIGIN_VRAM_BYTES,
    DEFAULT_MAX_SCATTER_INSTANCES, OUT05_HARDING_CEILING_HZ, OUT05_MAX_FLASH_HZ,
    REDUCED_MOTION_MAX_STROBE_HZ,
};
pub use tdr_quarantine::{
    TdrEntry, TdrFaultReason, TdrQuarantinePolicy, TdrQuarantineRegistry,
    DEFAULT_TDR_FAULT_THRESHOLD, DEFAULT_TDR_FAULT_WINDOW_MS, DEFAULT_TDR_QUARANTINE_DURATION_MS,
    MAX_TDR_REGISTRY_ENTRIES,
};
pub use version_skew::{
    resolve_cartridge_version, MigrationStep, SemVerTuple, VersionSkewAction,
};
