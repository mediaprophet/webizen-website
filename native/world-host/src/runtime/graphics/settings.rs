// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Bounded WebGPU timeout policy, fallback decision rules, and boot phase telemetry.

use super::dpr_viewport::{parse_requested_backend, should_force_webgl2};

pub(crate) const READING_FALLBACK_URL: &str = "/publication/reading.html";
pub(crate) const DEFAULT_WEBGPU_TIMEOUT_MS: u32 = 8_000;
/// Cold WebGPU shader/pipeline compilation budget once `navigator.gpu.requestAdapter()` has
/// already succeeded (prevents false timeout aborts on first-visit cold browser GPU caches).
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) const WEBGPU_INIT_COLD_BUDGET_MS: u32 = 45_000;
pub(crate) const MIN_WEBGPU_TIMEOUT_MS: u32 = 500;
pub(crate) const MAX_WEBGPU_TIMEOUT_MS: u32 = 10_000;
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) const MAX_PORTAL_INIT_TIMEOUT_MS: u32 = 45_000;
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub(super) const MAX_BOOT_PHASE_RECORDS: usize = 128;

/// Default bounded WebGPU probe timeout (milliseconds) before automatic WebGL2 fallback.
pub(crate) const fn default_webgpu_timeout_ms() -> u32 {
    DEFAULT_WEBGPU_TIMEOUT_MS
}

/// Clamp any WebGPU probe timeout into the safe bounded window `500..=10000` ms.
pub(crate) fn clamp_webgpu_timeout_ms(ms: u32) -> u32 {
    ms.clamp(MIN_WEBGPU_TIMEOUT_MS, MAX_WEBGPU_TIMEOUT_MS)
}

/// Parse optional `?webgpu-timeout=<ms>` query override, defaulting to `3500` and clamping `500..=10000`.
pub(crate) fn parse_webgpu_timeout_ms(query: &str) -> u32 {
    for pair in query.trim_start_matches('?').split('&') {
        if let Some(value) = pair.strip_prefix("webgpu-timeout=") {
            if let Ok(parsed) = value.trim().parse::<u32>() {
                return clamp_webgpu_timeout_ms(parsed);
            }
        }
    }
    default_webgpu_timeout_ms()
}

/// Clamp portal WebGPU init timeout budget (`500..=45000` ms) to accommodate cold D3D12 caches
/// without relaxing the pre-canvas adapter probe ceiling (`500..=10000` ms).
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn clamp_portal_init_timeout_ms(ms: u32) -> u32 {
    ms.clamp(MIN_WEBGPU_TIMEOUT_MS, MAX_PORTAL_INIT_TIMEOUT_MS)
}

/// Remaining timeout budget for `portal_init_webgpu` after the adapter pre-probe finishes.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn remaining_init_timeout_ms(total_budget_ms: u32, probe_elapsed_ms: f64) -> u32 {
    let clamped_total = clamp_portal_init_timeout_ms(total_budget_ms);
    let spent = if probe_elapsed_ms.is_finite() && probe_elapsed_ms > 0.0 {
        probe_elapsed_ms.round().min(u32::MAX as f64) as u32
    } else {
        0
    };
    clamp_portal_init_timeout_ms(clamped_total.saturating_sub(spent).max(MIN_WEBGPU_TIMEOUT_MS))
}

/// Outcome of the bounded pre-canvas WebGPU probe or portal init race.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WebGpuProbeOutcome {
    AdapterReady,
    TimedOut,
    ApiUnavailable,
    AdapterNull,
    Rejected,
    InitFailed,
}

impl WebGpuProbeOutcome {
    pub(crate) const fn fallback_reason(self) -> &'static str {
        match self {
            Self::AdapterReady => "webgpu-ready",
            Self::TimedOut => "webgpu-probe-timeout",
            Self::ApiUnavailable => "navigator-gpu-unavailable",
            Self::AdapterNull => "webgpu-adapter-null",
            Self::Rejected => "webgpu-adapter-rejected",
            Self::InitFailed => "webgpu-init-failed",
        }
    }
}

/// Pure policy decision governing whether boot proceeds with WebGPU, falls back immediately
/// to WebGL2 (`Backends::GL`), or refuses under an explicit WebGPU-only override.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FallbackDecision {
    AttemptWebGpu,
    UseWebGl2 { reason: &'static str },
    Refuse { reason: &'static str },
}

/// Pure Rust policy controlling WebGPU probe timeout and WebGL2 fallback admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BootFallbackPolicy {
    pub requested_backend: &'static str,
    pub webgpu_timeout_ms: u32,
    pub allow_webgl2_fallback: bool,
}

impl BootFallbackPolicy {
    /// Construct a policy from resolved request string and optional timeout override.
    pub(crate) fn new(requested_backend: &'static str, timeout_ms: Option<u32>) -> Self {
        let webgpu_timeout_ms = timeout_ms
            .map(clamp_webgpu_timeout_ms)
            .unwrap_or_else(default_webgpu_timeout_ms);
        let allow_webgl2_fallback = !requested_backend.eq_ignore_ascii_case("webgpu");
        Self {
            requested_backend,
            webgpu_timeout_ms,
            allow_webgl2_fallback,
        }
    }

    /// Resolve policy directly from URL query string and optional `<canvas data-backend="...">`.
    pub(crate) fn from_query(query: &str, canvas_data_backend: Option<&str>) -> Self {
        let requested_backend = parse_requested_backend(query, canvas_data_backend);
        let timeout_ms = parse_webgpu_timeout_ms(query);
        Self::new(requested_backend, Some(timeout_ms))
    }

    /// Return `true` when boot should run the bounded WebGPU probe before choosing WebGL2.
    pub(crate) fn should_probe_webgpu(&self) -> bool {
        !should_force_webgl2(self.requested_backend)
    }
}

/// Decide the next graphics initialisation action from the policy and probe outcome.
pub(crate) fn decide_fallback(
    policy: &BootFallbackPolicy,
    probe: WebGpuProbeOutcome,
) -> FallbackDecision {
    if should_force_webgl2(policy.requested_backend) {
        return FallbackDecision::UseWebGl2 {
            reason: "forced-webgl2",
        };
    }
    match probe {
        WebGpuProbeOutcome::AdapterReady => FallbackDecision::AttemptWebGpu,
        failure => {
            let reason = failure.fallback_reason();
            if policy.allow_webgl2_fallback {
                FallbackDecision::UseWebGl2 { reason }
            } else {
                FallbackDecision::Refuse { reason }
            }
        }
    }
}

/// Normalise any backend identifier into the frozen `WebizenBootPhases.selectedBackend` union.
pub(crate) fn normalize_boot_backend(selected_backend: Option<&str>) -> &'static str {
    match selected_backend {
        Some(b) if b.eq_ignore_ascii_case("webgpu") => "webgpu",
        Some(b) if b.eq_ignore_ascii_case("webgl2") => "webgl2",
        _ => "fallback",
    }
}

/// Round elapsed milliseconds cleanly to 2 decimal places, clamping non-finite/negative values to `0.0`.
pub(crate) fn round_ms(value: f64) -> f64 {
    if value.is_finite() && value >= 0.0 {
        (value * 100.0).round() / 100.0
    } else {
        0.0
    }
}

/// Structured startup phase entry matching `schemas/open-world/bridge-events.md` (`OW-01`).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub(crate) struct BootPhaseRecord {
    pub name: String,
    pub ms: f64,
    pub note: Option<String>,
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
impl BootPhaseRecord {
    pub(crate) fn new(name: impl Into<String>, elapsed_ms: f64, note: Option<&str>) -> Self {
        let raw_name = name.into();
        let clean_name = if raw_name.trim().is_empty() {
            "unnamed".to_string()
        } else {
            raw_name.trim().to_string()
        };
        let clean_note = note
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        Self {
            name: clean_name,
            ms: round_ms(elapsed_ms),
            note: clean_note,
        }
    }

    /// Format a single `{ "name": ..., "ms": ..., "note"?: ... }` JSON entry.
    pub(crate) fn to_json_string(&self) -> String {
        let mut out = String::from("{\"name\":");
        push_json_escaped_str(&mut out, &self.name);
        out.push_str(",\"ms\":");
        push_json_number(&mut out, self.ms);
        if let Some(ref note) = self.note {
            out.push_str(",\"note\":");
            push_json_escaped_str(&mut out, note);
        }
        out.push('}');
        out
    }
}

/// Pure Rust representation of `window.__webizenBootPhases` (`OW-01`).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub(crate) struct BootPhasesTelemetry {
    pub started_ms: f64,
    pub selected_backend: &'static str,
    pub webgpu_probe_ms: Option<f64>,
    pub webgpu_fallback_reason: Option<String>,
    pub first_frame_ms: Option<f64>,
    pub phases: Vec<BootPhaseRecord>,
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
impl BootPhasesTelemetry {
    pub(crate) fn new(started_ms: f64) -> Self {
        Self {
            started_ms: round_ms(started_ms),
            selected_backend: "fallback",
            webgpu_probe_ms: None,
            webgpu_fallback_reason: None,
            first_frame_ms: None,
            phases: Vec::new(),
        }
    }

    pub(crate) fn record_phase(
        &mut self,
        name: &str,
        now_ms: f64,
        note: Option<&str>,
    ) -> BootPhaseRecord {
        let record = BootPhaseRecord::new(name, now_ms - self.started_ms, note);
        if self.phases.len() < MAX_BOOT_PHASE_RECORDS {
            self.phases.push(record.clone());
        }
        record
    }

    pub(crate) fn set_backend(
        &mut self,
        selected_backend: Option<&str>,
        webgpu_probe_ms: Option<f64>,
        webgpu_fallback_reason: Option<&str>,
    ) {
        self.selected_backend = normalize_boot_backend(selected_backend);
        self.webgpu_probe_ms = webgpu_probe_ms.map(round_ms);
        self.webgpu_fallback_reason = webgpu_fallback_reason
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
    }

    pub(crate) fn mark_first_frame(&mut self, now_ms: f64, selected_backend: Option<&str>) {
        if let Some(backend) = selected_backend {
            self.selected_backend = normalize_boot_backend(Some(backend));
        }
        if self.first_frame_ms.is_none() {
            let elapsed = round_ms(now_ms - self.started_ms);
            self.first_frame_ms = Some(elapsed);
            let backend = self.selected_backend;
            self.record_phase("first-frame", now_ms, Some(backend));
        }
    }

    /// Format deterministic camelCase JSON matching `WebizenBootPhases` in `bridge-events.md`.
    pub(crate) fn to_json_string(&self) -> String {
        let mut out = String::from("{\"startedMs\":");
        push_json_number(&mut out, self.started_ms);
        out.push_str(",\"selectedBackend\":");
        push_json_escaped_str(&mut out, self.selected_backend);
        out.push_str(",\"webgpuProbeMs\":");
        match self.webgpu_probe_ms {
            Some(v) => push_json_number(&mut out, v),
            None => out.push_str("null"),
        }
        out.push_str(",\"webgpuFallbackReason\":");
        match self.webgpu_fallback_reason.as_deref() {
            Some(reason) => push_json_escaped_str(&mut out, reason),
            None => out.push_str("null"),
        }
        out.push_str(",\"firstFrameMs\":");
        match self.first_frame_ms {
            Some(v) => push_json_number(&mut out, v),
            None => out.push_str("null"),
        }
        out.push_str(",\"phases\":[");
        for (idx, phase) in self.phases.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push_str(&phase.to_json_string());
        }
        out.push_str("]}");
        out
    }
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn push_json_number(out: &mut String, value: f64) {
    let clean = round_ms(value);
    if (clean - clean.trunc()).abs() < 1e-9 {
        out.push_str(&format!("{}", clean as u64));
    } else {
        let formatted = format!("{clean:.2}");
        out.push_str(formatted.trim_end_matches('0').trim_end_matches('.'));
    }
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn push_json_escaped_str(out: &mut String, input: &str) {
    out.push('"');
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}
