//! Native renderer admission, capability tiering, bounded WebGPU fallback, and observable initialisation diagnostics.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

mod adapter_facts;
#[cfg(target_arch = "wasm32")]
mod adapter_probe_wasm;
mod device_tier;
mod dpr_viewport;
#[cfg(target_arch = "wasm32")]
mod init;
#[cfg(target_arch = "wasm32")]
mod probe;
mod settings;
#[cfg(target_arch = "wasm32")]
mod telemetry_wasm;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_policy;

pub(crate) use device_tier::{DeviceTier, TierBudget};
pub(crate) use dpr_viewport::{
    clamp_dpr, clamp_render_dimensions, parse_requested_backend,
};
#[cfg(target_arch = "wasm32")]
pub(crate) use dpr_viewport::resolve_initial_canvas_css_size;
pub(crate) use settings::READING_FALLBACK_URL;

#[cfg(target_arch = "wasm32")]
pub(super) use adapter_probe_wasm::detect_mobile_viewport;
#[cfg(target_arch = "wasm32")]
pub(super) use init::{initialise, initialise_with_query};
#[cfg(target_arch = "wasm32")]
pub(crate) use telemetry_wasm::last_probed_graphics_session;
#[cfg(target_arch = "wasm32")]
pub(super) use telemetry_wasm::{
    mark_first_frame, publish, record_boot_phase, request_next_webgl2_frame,
    request_next_webgpu_frame, tier_budget_json, GraphicsInit,
};
