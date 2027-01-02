// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Platform-free Construct runtime core (`world-canvas-core`).
//!
//! Zero `web_sys`, `js_sys`, or `wasm_bindgen` dependencies. Compiles on native
//! `x86_64` / `aarch64` hosts and `wasm32-unknown-unknown` alike.

#![forbid(unsafe_code)]

pub mod actuation_caps;
pub mod error;
pub mod hmc_toc;
pub mod holo;
pub mod hooks;
pub mod runtime;
pub mod vibe_runtime;

pub use actuation_caps::{
    actuation_capability_domain, invoke_actuation_capability, is_actuation_capability_id,
    resolve_actuation_capability, ActuationLocalHost, ACTUATION_CAPABILITY_PREFIXES,
};
pub use error::CoreError;
pub use hmc_toc::{
    decode_hmc_toc, probe_hmc_header, HmcByteRangeRequest, HmcTocHandle, MAX_HMC_TOC_BYTES,
    MAX_RANGED_ENTRY_BYTES,
};
pub use holo::{
    build_proxy_lens_triangles, validate_10d_holo_container, validate_holo_payload,
    MountedHolo10d, HOLOGRAPHIC_FIELD_KIND, MAX_MOUNTED_HOLO_SEGMENTS, MAX_MOUNTED_WAVEFIELDS,
};
pub use hooks::{
    CivicsSimHook, ConstructStepReport, JournalHook, LocalQ42jJournal, NoopCivicsSimHook,
    Q42jRecord, SimTickSummary, LOCAL_Q42J_STORAGE_SCOPE, Q42J_RECORD_SCHEMA,
};
pub use runtime::ConstructRuntimeCore;
pub use vibe_runtime::{CompiledVibeController, VibeControllerBank};
