//! Native renderer admission, capability tiering, bounded WebGPU fallback, and observable initialisation diagnostics.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

pub(crate) const READING_FALLBACK_URL: &str = "/publication/reading.html";
pub(crate) const DEFAULT_WEBGPU_TIMEOUT_MS: u32 = 3_500;
/// Cold WebGPU shader/pipeline compilation budget once `navigator.gpu.requestAdapter()` has
/// already succeeded (prevents false timeout aborts on first-visit cold browser GPU caches).
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) const WEBGPU_INIT_COLD_BUDGET_MS: u32 = 10_000;
pub(crate) const MIN_WEBGPU_TIMEOUT_MS: u32 = 500;
pub(crate) const MAX_WEBGPU_TIMEOUT_MS: u32 = 10_000;
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
const MAX_BOOT_PHASE_RECORDS: usize = 128;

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

/// Remaining timeout budget for `portal_init_webgpu` after the adapter pre-probe finishes.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn remaining_init_timeout_ms(total_budget_ms: u32, probe_elapsed_ms: f64) -> u32 {
    let clamped_total = clamp_webgpu_timeout_ms(total_budget_ms);
    let spent = if probe_elapsed_ms.is_finite() && probe_elapsed_ms > 0.0 {
        probe_elapsed_ms.round().min(u32::MAX as f64) as u32
    } else {
        0
    };
    clamp_webgpu_timeout_ms(clamped_total.saturating_sub(spent).max(MIN_WEBGPU_TIMEOUT_MS))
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

#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeviceTier {
    TierA_DesktopWebGPU,
    TierB_DesktopWebGL2_MobileWebGPU,
    TierC_MobileWebGL2,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TierBudget {
    pub tier_id: &'static str,
    pub max_resident_triangles: u64,
    pub max_gpu_memory_bytes: usize,
    pub max_first_paint_bytes: usize,
    pub max_texture_dim: u32,
    pub max_dpr: f64,
    pub preferred_lod: &'static str,
}

impl DeviceTier {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::TierA_DesktopWebGPU => "tier-a",
            Self::TierB_DesktopWebGL2_MobileWebGPU => "tier-b",
            Self::TierC_MobileWebGL2 => "tier-c",
        }
    }

    pub(crate) const fn budget(self) -> TierBudget {
        match self {
            Self::TierA_DesktopWebGPU => TierBudget {
                tier_id: "tier-a",
                max_resident_triangles: 650_000,
                max_gpu_memory_bytes: 384 * 1024 * 1024,
                max_first_paint_bytes: 24 * 1024 * 1024,
                max_texture_dim: 2048,
                max_dpr: 1.5,
                preferred_lod: "lod0",
            },
            Self::TierB_DesktopWebGL2_MobileWebGPU => TierBudget {
                tier_id: "tier-b",
                max_resident_triangles: 320_000,
                max_gpu_memory_bytes: 192 * 1024 * 1024,
                max_first_paint_bytes: 17 * 1024 * 1024,
                max_texture_dim: 1024,
                max_dpr: 1.35,
                preferred_lod: "lod1",
            },
            Self::TierC_MobileWebGL2 => TierBudget {
                tier_id: "tier-c",
                max_resident_triangles: 150_000,
                max_gpu_memory_bytes: 96 * 1024 * 1024,
                max_first_paint_bytes: 12 * 1024 * 1024,
                max_texture_dim: 1024,
                max_dpr: 1.15,
                preferred_lod: "lod1",
            },
        }
    }

    /// Classify capability tier from the honest selected GPU backend and mobile heuristic.
    pub(crate) fn classify(selected_backend: Option<&str>, is_mobile: bool) -> Self {
        match (selected_backend, is_mobile) {
            (Some("webgpu"), false) => Self::TierA_DesktopWebGPU,
            (Some("webgpu"), true) => Self::TierB_DesktopWebGL2_MobileWebGPU,
            (Some("webgl2"), false) => Self::TierB_DesktopWebGL2_MobileWebGPU,
            (Some("webgl2"), true) => Self::TierC_MobileWebGL2,
            (_, false) => Self::TierB_DesktopWebGL2_MobileWebGPU,
            (_, true) => Self::TierC_MobileWebGL2,
        }
    }

    /// Classify capability tier while honouring a deterministic `?backend=webgl2` / `data-backend="webgl2"` cap.
    pub(crate) fn classify_with_request(
        selected_backend: Option<&str>,
        requested_backend: &str,
        is_mobile: bool,
    ) -> Self {
        if requested_backend.eq_ignore_ascii_case("webgl2") {
            Self::classify(Some("webgl2"), is_mobile)
        } else {
            Self::classify(selected_backend, is_mobile)
        }
    }

    /// Conservative pre-initialisation tier used to bound initial canvas framebuffer allocation.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub(crate) fn pre_init_estimate(requested_backend: &str, is_mobile: bool) -> Self {
        if requested_backend.eq_ignore_ascii_case("webgl2") {
            Self::classify(Some("webgl2"), is_mobile)
        } else if is_mobile {
            Self::TierB_DesktopWebGL2_MobileWebGPU
        } else {
            Self::TierA_DesktopWebGPU
        }
    }
}

/// Mobile/tablet viewport heuristic combining pointer coarseness and viewport dimensions.
pub(crate) fn is_mobile_viewport(width: f64, height: f64, coarse_pointer: bool) -> bool {
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return coarse_pointer;
    }
    if width >= 1024.0 && height >= 640.0 {
        return false;
    }
    coarse_pointer || width <= 900.0 || height <= 500.0
}

/// Parse `?backend=webgl2` (highest priority) or `<canvas data-backend="webgl2">`.
pub(crate) fn parse_requested_backend(query: &str, canvas_data_backend: Option<&str>) -> &'static str {
    for pair in query.trim_start_matches('?').split('&') {
        if let Some(value) = pair.strip_prefix("backend=") {
            if value.eq_ignore_ascii_case("webgl2") {
                return "webgl2";
            }
            if value.eq_ignore_ascii_case("webgpu") {
                return "webgpu";
            }
        }
    }
    if let Some(attr) = canvas_data_backend {
        let trimmed = attr.trim();
        if trimmed.eq_ignore_ascii_case("webgl2") {
            return "webgl2";
        }
        if trimmed.eq_ignore_ascii_case("webgpu") {
            return "webgpu";
        }
    }
    "webgpu-or-webgl2"
}

/// Return `true` when the resolved backend request explicitly forces WebGL2 (`Backends::GL`).
pub(crate) fn should_force_webgl2(requested_backend: &str) -> bool {
    requested_backend.eq_ignore_ascii_case("webgl2")
}

/// Clamp device pixel ratio against Vibe settings and the resolved `TierBudget::max_dpr`.
pub(crate) fn clamp_dpr(
    device_pixel_ratio: f64,
    settings_max_dpr: Option<f64>,
    budget: &TierBudget,
) -> f64 {
    let raw_dpr = if device_pixel_ratio.is_finite() && device_pixel_ratio > 0.0 {
        device_pixel_ratio
    } else {
        1.0
    };
    let settings_cap = settings_max_dpr
        .filter(|v| v.is_finite())
        .unwrap_or(1.5)
        .clamp(1.0, 2.0);
    raw_dpr.min(settings_cap).min(budget.max_dpr)
}

#[cfg(target_arch = "wasm32")]
use super::*;
#[cfg(target_arch = "wasm32")]
use qualia_core_db::render::portal::{portal_gpu_backend, portal_init_with_backend};
#[cfg(target_arch = "wasm32")]
use std::cell::Cell;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::future_to_promise;

#[cfg(target_arch = "wasm32")]
pub(super) struct GraphicsInit {
    pub canvas: HtmlCanvasElement,
    pub report: Value,
    pub selected_backend: Option<String>,
    pub requested_backend: &'static str,
    pub device_tier: DeviceTier,
    pub tier_budget: TierBudget,
    pub is_mobile: bool,
    #[allow(dead_code)]
    pub webgpu_probe_ms: Option<f64>,
    #[allow(dead_code)]
    pub webgpu_fallback_reason: Option<String>,
}

/// Replace a `<canvas>` whose context slot was already claimed by a timed-out or failed
/// WebGPU surface attempt with a fresh shallow clone preserving all attributes and dimensions.
/// Per HTML Canvas specification, once `getContext("webgpu")` is invoked on a canvas,
/// `getContext("webgl2")` on that same element always returns `null`.
#[cfg(target_arch = "wasm32")]
fn replace_canvas_for_webgl2_fallback(old: &HtmlCanvasElement) -> HtmlCanvasElement {
    let cloned = old
        .clone_node_with_deep(false)
        .ok()
        .and_then(|n| n.dyn_into::<HtmlCanvasElement>().ok());
    let Some(fresh) = cloned else {
        return old.clone();
    };
    fresh.set_width(old.width());
    fresh.set_height(old.height());
    if let Some(parent) = old.parent_node() {
        if parent.replace_child(&fresh, old).is_ok() {
            return fresh;
        }
    }
    old.clone()
}

#[cfg(target_arch = "wasm32")]
fn js_error(value: &JsValue) -> String {
    value
        .as_string()
        .or_else(|| {
            js_sys::Reflect::get(value, &"message".into())
                .ok()
                .and_then(|v| v.as_string())
        })
        .unwrap_or_else(|| format!("{value:?}"))
}

#[cfg(target_arch = "wasm32")]
fn safe_now_ms() -> f64 {
    web_sys::window()
        .and_then(|w| w.performance())
        .map(|p| p.now())
        .filter(|v| v.is_finite())
        .unwrap_or_else(js_sys::Date::now)
}

#[cfg(target_arch = "wasm32")]
fn ensure_boot_phases_object(window: &web_sys::Window) -> Option<JsValue> {
    let key = JsValue::from_str("__webizenBootPhases");
    if let Ok(existing) = js_sys::Reflect::get(window, &key) {
        if existing.is_object() && !existing.is_null() {
            return Some(existing);
        }
    }
    let obj = js_sys::Object::new();
    let _ = js_sys::Reflect::set(
        &obj,
        &JsValue::from_str("startedMs"),
        &JsValue::from_f64(round_ms(safe_now_ms())),
    );
    let _ = js_sys::Reflect::set(
        &obj,
        &JsValue::from_str("selectedBackend"),
        &JsValue::from_str("fallback"),
    );
    let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("webgpuProbeMs"), &JsValue::NULL);
    let _ = js_sys::Reflect::set(
        &obj,
        &JsValue::from_str("webgpuFallbackReason"),
        &JsValue::NULL,
    );
    let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("firstFrameMs"), &JsValue::NULL);
    let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("phases"), &js_sys::Array::new());
    let val: JsValue = obj.into();
    let _ = js_sys::Reflect::set(window, &key, &val);
    Some(val)
}

/// Safely record a startup phase into `window.__webizenBootPhases` (calling
/// `window.__webizenRecordBootPhase` when present, or updating the mirror directly).
/// Never throws even if browser telemetry globals are absent or non-writable.
#[cfg(target_arch = "wasm32")]
pub(super) fn record_boot_phase(name: &str, note: Option<&str>) {
    let Some(window) = web_sys::window() else {
        return;
    };
    if let Ok(func_val) = js_sys::Reflect::get(&window, &JsValue::from_str("__webizenRecordBootPhase")) {
        if let Ok(func) = func_val.dyn_into::<js_sys::Function>() {
            let note_val = note
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(JsValue::from_str)
                .unwrap_or(JsValue::UNDEFINED);
            let _ = func.call2(&window, &JsValue::from_str(name), &note_val);
            return;
        }
    }
    let Some(state) = ensure_boot_phases_object(&window) else {
        return;
    };
    let started_ms = js_sys::Reflect::get(&state, &JsValue::from_str("startedMs"))
        .ok()
        .and_then(|v| v.as_f64())
        .filter(|v| v.is_finite())
        .unwrap_or_else(safe_now_ms);
    let elapsed = round_ms(safe_now_ms() - started_ms);
    let entry = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&entry, &JsValue::from_str("name"), &JsValue::from_str(name));
    let _ = js_sys::Reflect::set(&entry, &JsValue::from_str("ms"), &JsValue::from_f64(elapsed));
    if let Some(clean_note) = note.map(str::trim).filter(|s| !s.is_empty()) {
        let _ = js_sys::Reflect::set(
            &entry,
            &JsValue::from_str("note"),
            &JsValue::from_str(clean_note),
        );
    }
    if let Ok(phases_val) = js_sys::Reflect::get(&state, &JsValue::from_str("phases")) {
        if let Ok(phases) = phases_val.dyn_into::<js_sys::Array>() {
            if (phases.length() as usize) < MAX_BOOT_PHASE_RECORDS {
                phases.push(&entry);
            }
        }
    }
}

/// Synchronise backend selection, WebGPU probe latency, and fallback reason into
/// `window.__webizenBootPhases`. Never throws.
#[cfg(target_arch = "wasm32")]
pub(super) fn sync_boot_phase_summary(
    selected_backend: Option<&str>,
    webgpu_probe_ms: Option<f64>,
    webgpu_fallback_reason: Option<&str>,
) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let normalized = normalize_boot_backend(selected_backend);
    let reason_js = webgpu_fallback_reason
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(JsValue::from_str)
        .unwrap_or(JsValue::NULL);
    let probe_js = webgpu_probe_ms
        .map(round_ms)
        .map(JsValue::from_f64)
        .unwrap_or(JsValue::NULL);

    if let Ok(func_val) = js_sys::Reflect::get(&window, &JsValue::from_str("__webizenSetBootBackend")) {
        if let Ok(func) = func_val.dyn_into::<js_sys::Function>() {
            let _ = func.call3(&window, &JsValue::from_str(normalized), &reason_js, &probe_js);
            return;
        }
    }
    let Some(state) = ensure_boot_phases_object(&window) else {
        return;
    };
    let _ = js_sys::Reflect::set(
        &state,
        &JsValue::from_str("selectedBackend"),
        &JsValue::from_str(normalized),
    );
    let _ = js_sys::Reflect::set(&state, &JsValue::from_str("webgpuProbeMs"), &probe_js);
    let _ = js_sys::Reflect::set(
        &state,
        &JsValue::from_str("webgpuFallbackReason"),
        &reason_js,
    );
}

/// Mark the first rendered frame in `window.__webizenBootPhases` (for coordinator wiring).
#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
pub(super) fn mark_first_frame(selected_backend: Option<&str>) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let normalized = normalize_boot_backend(selected_backend);
    if let Ok(func_val) = js_sys::Reflect::get(&window, &JsValue::from_str("__webizenMarkFirstFrame")) {
        if let Ok(func) = func_val.dyn_into::<js_sys::Function>() {
            let _ = func.call1(&window, &JsValue::from_str(normalized));
            return;
        }
    }
    let Some(state) = ensure_boot_phases_object(&window) else {
        return;
    };
    let _ = js_sys::Reflect::set(
        &state,
        &JsValue::from_str("selectedBackend"),
        &JsValue::from_str(normalized),
    );
    let already_marked = js_sys::Reflect::get(&state, &JsValue::from_str("firstFrameMs"))
        .ok()
        .map(|v| !v.is_null() && !v.is_undefined())
        .unwrap_or(false);
    if !already_marked {
        let started_ms = js_sys::Reflect::get(&state, &JsValue::from_str("startedMs"))
            .ok()
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite())
            .unwrap_or_else(safe_now_ms);
        let elapsed = round_ms(safe_now_ms() - started_ms);
        let _ = js_sys::Reflect::set(
            &state,
            &JsValue::from_str("firstFrameMs"),
            &JsValue::from_f64(elapsed),
        );
        record_boot_phase("first-frame", Some(normalized));
    }
}

#[cfg(target_arch = "wasm32")]
pub(super) fn publish(report: &Value) -> Result<(), JsValue> {
    let value = js_sys::JSON::parse(&report.to_string())?;
    js_sys::Reflect::set(
        &web_sys::window().unwrap(),
        &"__webizenNativeInit".into(),
        &value,
    )?;
    Ok(())
}

#[cfg(target_arch = "wasm32")]
pub(super) fn tier_budget_json(budget: &TierBudget) -> Value {
    json!({
        "tier_id": budget.tier_id,
        "max_resident_triangles": budget.max_resident_triangles,
        "max_gpu_memory_bytes": budget.max_gpu_memory_bytes,
        "max_first_paint_bytes": budget.max_first_paint_bytes,
        "max_texture_dim": budget.max_texture_dim,
        "max_dpr": budget.max_dpr,
        "preferred_lod": budget.preferred_lod,
    })
}

#[cfg(target_arch = "wasm32")]
pub(super) fn detect_mobile_viewport() -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    let width = window
        .inner_width()
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let height = window
        .inner_height()
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let coarse_pointer = window
        .match_media("(pointer: coarse)")
        .ok()
        .flatten()
        .map(|m| m.matches())
        .unwrap_or(false);
    is_mobile_viewport(width, height, coarse_pointer)
}

/// Honest live adapter from pending/adopted `PortalGpu`. Not `navigator.gpu`.
#[cfg(target_arch = "wasm32")]
fn selected_backend_from_gpu() -> Option<String> {
    match portal_gpu_backend().as_deref() {
        Some("webgpu") => Some("webgpu".to_string()),
        Some("webgl2") => Some("webgl2".to_string()),
        _ => None,
    }
}

/// Bounded pre-canvas `navigator.gpu.requestAdapter()` probe raced against a `setTimeout`
/// watchdog (`500..=10000` ms, default `3500` ms). Never touches the canvas element so a
/// timed-out or missing WebGPU adapter can fall back cleanly to WebGL2.
#[cfg(target_arch = "wasm32")]
async fn probe_webgpu_adapter_bounded(timeout_ms: u32) -> (WebGpuProbeOutcome, f64, Option<String>) {
    let bounded_ms = clamp_webgpu_timeout_ms(timeout_ms);
    let probe_start = now();
    record_boot_phase("webgpu-probe-start", Some(&format!("timeout={bounded_ms}ms")));

    let Some(window) = web_sys::window() else {
        let elapsed = round_ms(now() - probe_start);
        return (
            WebGpuProbeOutcome::ApiUnavailable,
            elapsed,
            Some("navigator-gpu-unavailable".to_string()),
        );
    };

    let gpu = js_sys::Reflect::get(&window, &JsValue::from_str("navigator"))
        .ok()
        .and_then(|nav| {
            if nav.is_null() || nav.is_undefined() {
                None
            } else {
                js_sys::Reflect::get(&nav, &JsValue::from_str("gpu")).ok()
            }
        })
        .filter(|v| !v.is_null() && !v.is_undefined());

    let Some(gpu) = gpu else {
        let elapsed = round_ms(now() - probe_start);
        return (
            WebGpuProbeOutcome::ApiUnavailable,
            elapsed,
            Some("navigator-gpu-unavailable".to_string()),
        );
    };

    let request_adapter = js_sys::Reflect::get(&gpu, &JsValue::from_str("requestAdapter"))
        .ok()
        .and_then(|v| v.dyn_into::<js_sys::Function>().ok());

    let Some(request_adapter) = request_adapter else {
        let elapsed = round_ms(now() - probe_start);
        return (
            WebGpuProbeOutcome::ApiUnavailable,
            elapsed,
            Some("navigator-gpu-unavailable".to_string()),
        );
    };

    let adapter_promise = match request_adapter.call0(&gpu) {
        Ok(val) => match val.dyn_into::<js_sys::Promise>() {
            Ok(promise) => promise,
            Err(_) => {
                let elapsed = round_ms(now() - probe_start);
                return (
                    WebGpuProbeOutcome::Rejected,
                    elapsed,
                    Some("webgpu-adapter-rejected: non-promise result".to_string()),
                );
            }
        },
        Err(e) => {
            let elapsed = round_ms(now() - probe_start);
            return (
                WebGpuProbeOutcome::Rejected,
                elapsed,
                Some(format!("webgpu-adapter-rejected: {}", js_error(&e))),
            );
        }
    };

    let settled = Rc::new(Cell::new(false));
    let timer_id: Rc<Cell<Option<i32>>> = Rc::new(Cell::new(None));

    let race_promise = js_sys::Promise::new(&mut |resolve, _reject| {
        let settled_timer = settled.clone();
        let resolve_timer = resolve.clone();
        let timeout_cb = Closure::once(move || {
            if !settled_timer.replace(true) {
                let _ = resolve_timer.call1(&JsValue::NULL, &JsValue::from_str("timeout"));
            }
        });
        if let Ok(id) = window.set_timeout_with_callback_and_timeout_and_arguments_0(
            timeout_cb.as_ref().unchecked_ref(),
            bounded_ms as i32,
        ) {
            timer_id.set(Some(id));
        }
        timeout_cb.forget();

        let settled_ok = settled.clone();
        let timer_id_ok = timer_id.clone();
        let resolve_ok = resolve.clone();
        let on_fulfilled = Closure::<dyn FnMut(JsValue)>::new(move |adapter: JsValue| {
            if !settled_ok.replace(true) {
                if let (Some(w), Some(id)) = (web_sys::window(), timer_id_ok.take()) {
                    w.clear_timeout_with_handle(id);
                }
                let tag = if adapter.is_null() || adapter.is_undefined() {
                    "null"
                } else {
                    "ready"
                };
                let _ = resolve_ok.call1(&JsValue::NULL, &JsValue::from_str(tag));
            }
        });

        let settled_err = settled.clone();
        let timer_id_err = timer_id.clone();
        let resolve_err = resolve.clone();
        let on_rejected = Closure::<dyn FnMut(JsValue)>::new(move |err_val: JsValue| {
            if !settled_err.replace(true) {
                if let (Some(w), Some(id)) = (web_sys::window(), timer_id_err.take()) {
                    w.clear_timeout_with_handle(id);
                }
                let msg = format!("rejected:{}", js_error(&err_val));
                let _ = resolve_err.call1(&JsValue::NULL, &JsValue::from_str(&msg));
            }
        });

        let _ = adapter_promise.then2(&on_fulfilled, &on_rejected);
        on_fulfilled.forget();
        on_rejected.forget();
    });

    let tag = match JsFuture::from(race_promise).await {
        Ok(v) => v.as_string().unwrap_or_else(|| "timeout".to_string()),
        Err(e) => format!("rejected:{}", js_error(&e)),
    };
    let elapsed = round_ms(now() - probe_start);
    match tag.as_str() {
        "ready" => (WebGpuProbeOutcome::AdapterReady, elapsed, None),
        "null" => (
            WebGpuProbeOutcome::AdapterNull,
            elapsed,
            Some("webgpu-adapter-null".to_string()),
        ),
        "timeout" => (
            WebGpuProbeOutcome::TimedOut,
            elapsed,
            Some(format!("webgpu-probe-timeout-{bounded_ms}ms")),
        ),
        other => {
            let detail = other.strip_prefix("rejected:").unwrap_or(other);
            (
                WebGpuProbeOutcome::Rejected,
                elapsed,
                Some(format!("webgpu-adapter-rejected: {detail}")),
            )
        }
    }
}

#[cfg(target_arch = "wasm32")]
enum BoundedPortalInit {
    Completed(Result<bool, JsValue>),
    TimedOut,
}

/// Race `portal_init_webgpu` against a bounded `js_sys::Promise` timeout so device/surface
/// creation can never inherit the legacy 20s stall before falling back to WebGL2.
#[cfg(target_arch = "wasm32")]
async fn race_portal_webgpu_init(canvas: HtmlCanvasElement, timeout_ms: u32) -> BoundedPortalInit {
    let bounded_ms = clamp_webgpu_timeout_ms(timeout_ms);
    let settled = Rc::new(Cell::new(false));
    let timer_id: Rc<Cell<Option<i32>>> = Rc::new(Cell::new(None));
    let outcome_slot: Rc<RefCell<Option<Result<bool, JsValue>>>> = Rc::new(RefCell::new(None));

    let race_promise = js_sys::Promise::new(&mut |resolve, _reject| {
        let settled_timer = settled.clone();
        let resolve_timer = resolve.clone();
        let timeout_cb = Closure::once(move || {
            if !settled_timer.replace(true) {
                portal_abort_webgpu();
                let _ = resolve_timer.call1(&JsValue::NULL, &JsValue::from_str("timeout"));
            }
        });
        if let Some(window) = web_sys::window() {
            if let Ok(id) = window.set_timeout_with_callback_and_timeout_and_arguments_0(
                timeout_cb.as_ref().unchecked_ref(),
                bounded_ms as i32,
            ) {
                timer_id.set(Some(id));
            }
        }
        timeout_cb.forget();

        let settled_work = settled.clone();
        let timer_id_work = timer_id.clone();
        let outcome_slot_work = outcome_slot.clone();
        let resolve_work = resolve.clone();
        let canvas_work = canvas.clone();
        let work_promise = future_to_promise(async move {
            let outcome = portal_init_webgpu(canvas_work).await;
            if !settled_work.replace(true) {
                if let (Some(w), Some(id)) = (web_sys::window(), timer_id_work.take()) {
                    w.clear_timeout_with_handle(id);
                }
                *outcome_slot_work.borrow_mut() = Some(outcome);
                let _ = resolve_work.call1(&JsValue::NULL, &JsValue::from_str("done"));
            }
            Ok(JsValue::UNDEFINED)
        });
        let noop_err = Closure::<dyn FnMut(JsValue)>::new(move |_err: JsValue| {});
        let _ = work_promise.catch(&noop_err);
        noop_err.forget();
    });

    match JsFuture::from(race_promise).await {
        Ok(val) if val.as_string().as_deref() == Some("done") => {
            if let Some(outcome) = outcome_slot.borrow_mut().take() {
                BoundedPortalInit::Completed(outcome)
            } else {
                BoundedPortalInit::TimedOut
            }
        }
        _ => BoundedPortalInit::TimedOut,
    }
}

#[cfg(target_arch = "wasm32")]
pub(super) async fn initialise(canvas: HtmlCanvasElement) -> Result<Value, JsValue> {
    let query = web_sys::window()
        .and_then(|w| js_sys::Reflect::get(&w, &"location".into()).ok())
        .and_then(|loc| js_sys::Reflect::get(&loc, &"search".into()).ok())
        .and_then(|s| s.as_string())
        .unwrap_or_default();
    Ok(initialise_with_query(canvas, &query).await?.report)
}

#[cfg(target_arch = "wasm32")]
pub(super) async fn initialise_with_query(
    canvas: HtmlCanvasElement,
    query: &str,
) -> Result<GraphicsInit, JsValue> {
    let started = now();
    let canvas_backend_attr = canvas.get_attribute("data-backend");
    let policy = BootFallbackPolicy::from_query(query, canvas_backend_attr.as_deref());
    let requested_backend = policy.requested_backend;
    let is_mobile = detect_mobile_viewport();
    let pre_tier = DeviceTier::pre_init_estimate(requested_backend, is_mobile);
    let pre_budget = pre_tier.budget();
    record_boot_phase(
        "graphics-init-start",
        Some(&format!(
            "requested={requested_backend};timeout_ms={}",
            policy.webgpu_timeout_ms
        )),
    );
    let mut report = json!({
        "schema": "webizen.native-graphics-init/v1",
        "requested": requested_backend,
        "requested_backend": requested_backend,
        "state": "initialising",
        "selected_backend": Value::Null,
        "device_tier": pre_tier.as_str(),
        "tier_budget": tier_budget_json(&pre_budget),
        "is_mobile": is_mobile,
        "reading_fallback": READING_FALLBACK_URL,
        "canvas_width": canvas.width(),
        "canvas_height": canvas.height(),
        "webgpu_timeout_ms": policy.webgpu_timeout_ms,
        "webgpu_probe_ms": Value::Null,
        "webgpu_fallback_reason": Value::Null,
    });
    publish(&report)?;

    let mut active_canvas = canvas;
    let has_explicit_timeout = query
        .trim_start_matches('?')
        .split('&')
        .any(|p| p.starts_with("webgpu-timeout="));
    let mut webgpu_probe_ms: Option<f64> = None;
    let mut webgpu_fallback_reason: Option<String> = None;

    // When `?backend=webgl2` or `data-backend="webgl2"` is set, force `Backends::GL` (WebGL2)
    // directly in `qualia-core-db`. Otherwise run the bounded WebGPU probe (default 3500ms),
    // allow up to 10s for cold WebGPU shader/device init once the adapter is confirmed ready,
    // and replace any WebGPU-claimed canvas with a fresh element before falling back to WebGL2.
    let outcome: Result<bool, JsValue> = if !policy.should_probe_webgpu() {
        webgpu_fallback_reason = Some("forced-webgl2".to_string());
        record_boot_phase("graphics-backend-select", Some("forced-webgl2"));
        sync_boot_phase_summary(None, None, webgpu_fallback_reason.as_deref());
        portal_init_with_backend(active_canvas.clone(), true).await
    } else {
        let (probe_outcome, probe_ms, probe_detail) =
            probe_webgpu_adapter_bounded(policy.webgpu_timeout_ms).await;
        webgpu_probe_ms = Some(probe_ms);
        match decide_fallback(&policy, probe_outcome) {
            FallbackDecision::AttemptWebGpu => {
                record_boot_phase("webgpu-probe-ok", Some(&format!("probe_ms={probe_ms}")));
                let init_budget_ms = if has_explicit_timeout {
                    policy.webgpu_timeout_ms
                } else {
                    policy.webgpu_timeout_ms.max(WEBGPU_INIT_COLD_BUDGET_MS)
                };
                let init_timeout_ms = remaining_init_timeout_ms(init_budget_ms, probe_ms);
                match race_portal_webgpu_init(active_canvas.clone(), init_timeout_ms).await {
                    BoundedPortalInit::Completed(Ok(true)) => {
                        if selected_backend_from_gpu().as_deref() == Some("webgl2") {
                            webgpu_fallback_reason =
                                Some("portal-internal-webgl2-fallback".to_string());
                        }
                        Ok(true)
                    }
                    BoundedPortalInit::TimedOut => {
                        let detail = format!("webgpu-init-timeout-{init_budget_ms}ms");
                        record_boot_phase("webgpu-init-timeout", Some(&detail));
                        match decide_fallback(&policy, WebGpuProbeOutcome::TimedOut) {
                            FallbackDecision::UseWebGl2 { .. } => {
                                webgpu_fallback_reason = Some(detail);
                                sync_boot_phase_summary(
                                    None,
                                    webgpu_probe_ms,
                                    webgpu_fallback_reason.as_deref(),
                                );
                                record_boot_phase(
                                    "webgl2-fallback-start",
                                    webgpu_fallback_reason.as_deref(),
                                );
                                active_canvas = replace_canvas_for_webgl2_fallback(&active_canvas);
                                portal_init_with_backend(active_canvas.clone(), true).await
                            }
                            FallbackDecision::Refuse { reason } => {
                                webgpu_fallback_reason = Some(detail);
                                Err(err(format!(
                                    "Explicit WebGPU initialisation timed out ({reason})"
                                )))
                            }
                            FallbackDecision::AttemptWebGpu => Ok(false),
                        }
                    }
                    BoundedPortalInit::Completed(failure) => {
                        match decide_fallback(&policy, WebGpuProbeOutcome::InitFailed) {
                            FallbackDecision::UseWebGl2 { reason } => {
                                webgpu_fallback_reason = Some(reason.to_string());
                                sync_boot_phase_summary(
                                    None,
                                    webgpu_probe_ms,
                                    webgpu_fallback_reason.as_deref(),
                                );
                                record_boot_phase("webgl2-fallback-start", Some(reason));
                                active_canvas = replace_canvas_for_webgl2_fallback(&active_canvas);
                                portal_init_with_backend(active_canvas.clone(), true).await
                            }
                            FallbackDecision::Refuse { reason } => {
                                webgpu_fallback_reason = Some(reason.to_string());
                                failure
                            }
                            FallbackDecision::AttemptWebGpu => failure,
                        }
                    }
                }
            }
            FallbackDecision::UseWebGl2 { reason } => {
                let effective_reason = probe_detail.unwrap_or_else(|| reason.to_string());
                let phase_name = if probe_outcome == WebGpuProbeOutcome::TimedOut {
                    "webgpu-probe-timeout"
                } else {
                    "webgpu-probe-fallback"
                };
                record_boot_phase(phase_name, Some(&effective_reason));
                webgpu_fallback_reason = Some(effective_reason);
                sync_boot_phase_summary(
                    None,
                    webgpu_probe_ms,
                    webgpu_fallback_reason.as_deref(),
                );
                record_boot_phase("webgl2-fallback-start", webgpu_fallback_reason.as_deref());
                portal_init_with_backend(active_canvas.clone(), true).await
            }
            FallbackDecision::Refuse { reason } => {
                let effective_reason = probe_detail.unwrap_or_else(|| reason.to_string());
                record_boot_phase("webgpu-probe-refused", Some(&effective_reason));
                webgpu_fallback_reason = Some(effective_reason.clone());
                Err(err(format!(
                    "Explicit WebGPU request could not initialise: {effective_reason}"
                )))
            }
        }
    };

    report["duration_ms"] = json!(round_ms(now() - started));
    report["webgpu_probe_ms"] = match webgpu_probe_ms {
        Some(ms) => json!(ms),
        None => Value::Null,
    };
    report["webgpu_fallback_reason"] = match webgpu_fallback_reason.as_deref() {
        Some(reason) => json!(reason),
        None => Value::Null,
    };

    match outcome {
        Ok(true) => {
            let selected_backend = selected_backend_from_gpu();
            let device_tier = DeviceTier::classify_with_request(
                selected_backend.as_deref(),
                requested_backend,
                is_mobile,
            );
            let tier_budget = device_tier.budget();
            report["state"] = json!("ready");
            report["selected_backend"] = match selected_backend.as_deref() {
                Some(b) => json!(b),
                None => Value::Null,
            };
            report["requested_backend"] = json!(requested_backend);
            report["device_tier"] = json!(device_tier.as_str());
            report["tier_budget"] = tier_budget_json(&tier_budget);
            report["is_mobile"] = json!(is_mobile);
            report["reading_fallback"] = json!(READING_FALLBACK_URL);
            sync_boot_phase_summary(
                selected_backend.as_deref(),
                webgpu_probe_ms,
                webgpu_fallback_reason.as_deref(),
            );
            record_boot_phase(
                "graphics-ready",
                Some(normalize_boot_backend(selected_backend.as_deref())),
            );
            publish(&report)?;
            Ok(GraphicsInit {
                canvas: active_canvas,
                report,
                selected_backend,
                requested_backend,
                device_tier,
                tier_budget,
                is_mobile,
                webgpu_probe_ms,
                webgpu_fallback_reason,
            })
        }
        failure => {
            let device_tier = DeviceTier::classify_with_request(None, requested_backend, is_mobile);
            let tier_budget = device_tier.budget();
            // False is deliberately not assigned a fabricated reason: the core API
            // returns it for missing API, timeout, no adapter or aborted init.
            report["state"] = json!("refused");
            report["selected_backend"] = Value::Null;
            report["requested_backend"] = json!(requested_backend);
            report["device_tier"] = json!(device_tier.as_str());
            report["tier_budget"] = tier_budget_json(&tier_budget);
            report["is_mobile"] = json!(is_mobile);
            report["error"] = json!(match failure {
                Err(e) => js_error(&e),
                _ => "Native WebGPU initialisation returned false (missing API, timeout, unavailable adapter or aborted initialisation)".into(),
            });
            report["reading_fallback"] = json!(READING_FALLBACK_URL);
            sync_boot_phase_summary(
                Some("fallback"),
                webgpu_probe_ms,
                webgpu_fallback_reason.as_deref(),
            );
            record_boot_phase(
                "graphics-refused",
                webgpu_fallback_reason.as_deref().or(Some("init-refused")),
            );
            publish(&report)?;
            web_sys::console::error_2(
                &"Webizen native WebGPU initialisation failed".into(),
                &report.to_string().into(),
            );
            portal_abort_webgpu();
            // This existing native probe uses detached canvases and does not request
            // a second device. Run only after failure to avoid normal boot overhead.
            match probe_portal_graphics().await {
                Ok(v) => {
                    report["capabilities"] = js_sys::JSON::stringify(&v)
                        .ok()
                        .and_then(|s| s.as_string())
                        .and_then(|s| serde_json::from_str(&s).ok())
                        .unwrap_or(Value::Null)
                }
                Err(e) => report["capability_probe_error"] = json!(js_error(&e)),
            }
            publish(&report)?;
            Err(err("This landscape needs WebGPU or WebGL2 to display its native materials. Your browser could not start either. Please use the reading view to explore the same places and evidence."))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_desktop_webgpu_as_tier_a() {
        assert_eq!(
            DeviceTier::classify(Some("webgpu"), false),
            DeviceTier::TierA_DesktopWebGPU
        );
        assert_eq!(DeviceTier::TierA_DesktopWebGPU.as_str(), "tier-a");
    }

    #[test]
    fn classifies_desktop_webgl2_and_mobile_webgpu_as_tier_b() {
        assert_eq!(
            DeviceTier::classify(Some("webgl2"), false),
            DeviceTier::TierB_DesktopWebGL2_MobileWebGPU
        );
        assert_eq!(
            DeviceTier::classify(Some("webgpu"), true),
            DeviceTier::TierB_DesktopWebGL2_MobileWebGPU
        );
        assert_eq!(
            DeviceTier::TierB_DesktopWebGL2_MobileWebGPU.as_str(),
            "tier-b"
        );
    }

    #[test]
    fn classifies_mobile_webgl2_as_tier_c() {
        assert_eq!(
            DeviceTier::classify(Some("webgl2"), true),
            DeviceTier::TierC_MobileWebGL2
        );
        assert_eq!(DeviceTier::TierC_MobileWebGL2.as_str(), "tier-c");
    }

    #[test]
    fn mobile_viewport_heuristic_handles_dimensions_and_coarse_pointer() {
        assert!(!is_mobile_viewport(1440.0, 900.0, false));
        assert!(!is_mobile_viewport(1280.0, 720.0, false));
        assert!(is_mobile_viewport(800.0, 600.0, false));
        assert!(is_mobile_viewport(390.0, 844.0, true));
        assert!(is_mobile_viewport(1366.0, 1024.0, true));
        assert!(is_mobile_viewport(932.0, 430.0, false));
        assert!(!is_mobile_viewport(0.0, 0.0, false));
        assert!(is_mobile_viewport(0.0, 0.0, true));
    }

    #[test]
    fn parses_backend_override_from_query_and_canvas_attribute() {
        assert_eq!(parse_requested_backend("?backend=webgl2", None), "webgl2");
        assert_eq!(
            parse_requested_backend("?ewm=1&backend=WebGL2&gpu-timing=1", None),
            "webgl2"
        );
        assert_eq!(
            parse_requested_backend("?ewm=1", Some("webgl2")),
            "webgl2"
        );
        assert_eq!(
            parse_requested_backend("?backend=webgpu", Some("webgl2")),
            "webgpu"
        );
        assert_eq!(
            parse_requested_backend("?ewm=1", None),
            "webgpu-or-webgl2"
        );
        assert_eq!(
            parse_requested_backend("?backend=unknown", Some("invalid")),
            "webgpu-or-webgl2"
        );
    }

    #[test]
    fn webgl2_request_enforces_tier_b_desktop_and_tier_c_mobile_caps() {
        assert_eq!(
            DeviceTier::classify_with_request(Some("webgpu"), "webgl2", false),
            DeviceTier::TierB_DesktopWebGL2_MobileWebGPU
        );
        assert_eq!(
            DeviceTier::classify_with_request(Some("webgpu"), "webgl2", true),
            DeviceTier::TierC_MobileWebGL2
        );
        assert_eq!(
            DeviceTier::classify_with_request(Some("webgpu"), "webgpu-or-webgl2", false),
            DeviceTier::TierA_DesktopWebGPU
        );
    }

    #[test]
    fn tier_budgets_match_specification_and_monotonic_invariants() {
        let a = DeviceTier::TierA_DesktopWebGPU.budget();
        let b = DeviceTier::TierB_DesktopWebGL2_MobileWebGPU.budget();
        let c = DeviceTier::TierC_MobileWebGL2.budget();

        assert_eq!(a.tier_id, "tier-a");
        assert_eq!(a.max_resident_triangles, 650_000);
        assert_eq!(a.max_gpu_memory_bytes, 384 * 1024 * 1024);
        assert_eq!(a.max_first_paint_bytes, 24 * 1024 * 1024);
        assert_eq!(a.max_texture_dim, 2048);
        assert_eq!(a.max_dpr, 1.5);
        assert_eq!(a.preferred_lod, "lod0");

        assert_eq!(b.tier_id, "tier-b");
        assert_eq!(b.max_resident_triangles, 320_000);
        assert_eq!(b.max_gpu_memory_bytes, 192 * 1024 * 1024);
        assert_eq!(b.max_first_paint_bytes, 17 * 1024 * 1024);
        assert_eq!(b.max_texture_dim, 1024);
        assert_eq!(b.max_dpr, 1.35);
        assert_eq!(b.preferred_lod, "lod1");

        assert_eq!(c.tier_id, "tier-c");
        assert_eq!(c.max_resident_triangles, 150_000);
        assert_eq!(c.max_gpu_memory_bytes, 96 * 1024 * 1024);
        assert_eq!(c.max_first_paint_bytes, 12 * 1024 * 1024);
        assert_eq!(c.max_texture_dim, 1024);
        assert_eq!(c.max_dpr, 1.15);
        assert_eq!(c.preferred_lod, "lod1");

        assert!(a.max_resident_triangles > b.max_resident_triangles);
        assert!(b.max_resident_triangles > c.max_resident_triangles);
        assert!(a.max_gpu_memory_bytes > b.max_gpu_memory_bytes);
        assert!(b.max_gpu_memory_bytes > c.max_gpu_memory_bytes);
        assert!(a.max_first_paint_bytes > b.max_first_paint_bytes);
        assert!(b.max_first_paint_bytes > c.max_first_paint_bytes);
        assert!(a.max_texture_dim >= b.max_texture_dim);
        assert!(b.max_texture_dim >= c.max_texture_dim);
        assert!(a.max_dpr > b.max_dpr);
        assert!(b.max_dpr > c.max_dpr);
    }

    #[test]
    fn dpr_clamping_respects_tier_budget() {
        let a = DeviceTier::TierA_DesktopWebGPU.budget();
        let b = DeviceTier::TierB_DesktopWebGL2_MobileWebGPU.budget();
        let c = DeviceTier::TierC_MobileWebGL2.budget();
        assert_eq!(clamp_dpr(3.0, Some(2.0), &a), 1.5);
        assert_eq!(clamp_dpr(3.0, Some(2.0), &b), 1.35);
        assert_eq!(clamp_dpr(3.0, Some(2.0), &c), 1.15);
        assert_eq!(clamp_dpr(1.0, Some(1.5), &c), 1.0);
        assert_eq!(clamp_dpr(f64::NAN, None, &c), 1.0);
        assert_eq!(READING_FALLBACK_URL, "/publication/reading.html");
    }

    #[test]
    fn forced_webgl2_switch_triggers_only_on_explicit_webgl2_request() {
        assert!(should_force_webgl2("webgl2"));
        assert!(should_force_webgl2("WebGL2"));
        assert!(!should_force_webgl2("webgpu"));
        assert!(!should_force_webgl2("webgpu-or-webgl2"));
        assert!(should_force_webgl2(parse_requested_backend(
            "?backend=webgl2",
            None
        )));
        assert!(should_force_webgl2(parse_requested_backend(
            "?ewm=1",
            Some("webgl2")
        )));
        assert!(!should_force_webgl2(parse_requested_backend(
            "?backend=webgpu",
            Some("webgl2")
        )));
        assert!(!should_force_webgl2(parse_requested_backend("", None)));
    }

    #[test]
    fn webgpu_timeout_defaults_and_clamps_within_bounds() {
        assert_eq!(default_webgpu_timeout_ms(), 3_500);
        assert_eq!(clamp_webgpu_timeout_ms(0), 500);
        assert_eq!(clamp_webgpu_timeout_ms(499), 500);
        assert_eq!(clamp_webgpu_timeout_ms(500), 500);
        assert_eq!(clamp_webgpu_timeout_ms(3_500), 3_500);
        assert_eq!(clamp_webgpu_timeout_ms(10_000), 10_000);
        assert_eq!(clamp_webgpu_timeout_ms(20_000), 10_000);
        assert_eq!(clamp_webgpu_timeout_ms(u32::MAX), 10_000);

        assert_eq!(parse_webgpu_timeout_ms(""), 3_500);
        assert_eq!(parse_webgpu_timeout_ms("?webgpu-timeout=250"), 500);
        assert_eq!(parse_webgpu_timeout_ms("?ewm=1&webgpu-timeout=4200"), 4_200);
        assert_eq!(parse_webgpu_timeout_ms("?webgpu-timeout=99999"), 10_000);
        assert_eq!(parse_webgpu_timeout_ms("?webgpu-timeout=invalid"), 3_500);

        assert_eq!(remaining_init_timeout_ms(3_500, 120.0), 3_380);
        assert_eq!(remaining_init_timeout_ms(3_500, 3_400.0), 500);
        assert_eq!(remaining_init_timeout_ms(3_500, f64::NAN), 3_500);
    }

    #[test]
    fn boot_fallback_policy_honours_forced_backend_overrides() {
        let default_policy = BootFallbackPolicy::from_query("", None);
        assert_eq!(default_policy.requested_backend, "webgpu-or-webgl2");
        assert_eq!(default_policy.webgpu_timeout_ms, 3_500);
        assert!(default_policy.should_probe_webgpu());
        assert!(default_policy.allow_webgl2_fallback);

        let webgl2_policy = BootFallbackPolicy::from_query("?backend=webgl2", None);
        assert_eq!(webgl2_policy.requested_backend, "webgl2");
        assert!(!webgl2_policy.should_probe_webgpu());
        assert!(webgl2_policy.allow_webgl2_fallback);
        assert_eq!(
            decide_fallback(&webgl2_policy, WebGpuProbeOutcome::AdapterReady),
            FallbackDecision::UseWebGl2 {
                reason: "forced-webgl2"
            }
        );

        let webgpu_policy =
            BootFallbackPolicy::from_query("?backend=webgpu&webgpu-timeout=2000", Some("webgl2"));
        assert_eq!(webgpu_policy.requested_backend, "webgpu");
        assert_eq!(webgpu_policy.webgpu_timeout_ms, 2_000);
        assert!(webgpu_policy.should_probe_webgpu());
        assert!(!webgpu_policy.allow_webgl2_fallback);
        assert_eq!(
            decide_fallback(&webgpu_policy, WebGpuProbeOutcome::AdapterReady),
            FallbackDecision::AttemptWebGpu
        );
        assert_eq!(
            decide_fallback(&webgpu_policy, WebGpuProbeOutcome::TimedOut),
            FallbackDecision::Refuse {
                reason: "webgpu-probe-timeout"
            }
        );
        assert_eq!(
            decide_fallback(&webgpu_policy, WebGpuProbeOutcome::ApiUnavailable),
            FallbackDecision::Refuse {
                reason: "navigator-gpu-unavailable"
            }
        );
    }

    #[test]
    fn timeout_and_unavailable_probes_fall_back_immediately_to_webgl2_by_default() {
        let policy = BootFallbackPolicy::from_query("?ewm=1", None);
        assert_eq!(
            decide_fallback(&policy, WebGpuProbeOutcome::AdapterReady),
            FallbackDecision::AttemptWebGpu
        );
        assert_eq!(
            decide_fallback(&policy, WebGpuProbeOutcome::TimedOut),
            FallbackDecision::UseWebGl2 {
                reason: "webgpu-probe-timeout"
            }
        );
        assert_eq!(
            decide_fallback(&policy, WebGpuProbeOutcome::ApiUnavailable),
            FallbackDecision::UseWebGl2 {
                reason: "navigator-gpu-unavailable"
            }
        );
        assert_eq!(
            decide_fallback(&policy, WebGpuProbeOutcome::AdapterNull),
            FallbackDecision::UseWebGl2 {
                reason: "webgpu-adapter-null"
            }
        );
        assert_eq!(
            decide_fallback(&policy, WebGpuProbeOutcome::Rejected),
            FallbackDecision::UseWebGl2 {
                reason: "webgpu-adapter-rejected"
            }
        );
        assert_eq!(
            decide_fallback(&policy, WebGpuProbeOutcome::InitFailed),
            FallbackDecision::UseWebGl2 {
                reason: "webgpu-init-failed"
            }
        );
    }

    #[test]
    fn phase_telemetry_formatting_matches_bridge_contract() {
        assert_eq!(normalize_boot_backend(Some("webgpu")), "webgpu");
        assert_eq!(normalize_boot_backend(Some("WebGL2")), "webgl2");
        assert_eq!(normalize_boot_backend(Some("other")), "fallback");
        assert_eq!(normalize_boot_backend(None), "fallback");

        let mut telemetry = BootPhasesTelemetry::new(100.0);
        telemetry.record_phase("graphics-init-start", 112.345, Some("timeout=3500ms"));
        telemetry.record_phase("webgpu-probe-timeout", 3612.5, Some("stall \"quoted\"\nline"));
        telemetry.set_backend(Some("webgl2"), Some(3500.126), Some("webgpu-probe-timeout"));
        telemetry.mark_first_frame(3890.0, Some("webgl2"));
        // Second call must preserve the original firstFrameMs.
        telemetry.mark_first_frame(9999.0, Some("webgl2"));

        assert_eq!(telemetry.selected_backend, "webgl2");
        assert_eq!(telemetry.webgpu_probe_ms, Some(3500.13));
        assert_eq!(
            telemetry.webgpu_fallback_reason.as_deref(),
            Some("webgpu-probe-timeout")
        );
        assert_eq!(telemetry.first_frame_ms, Some(3790.0));
        assert_eq!(telemetry.phases.len(), 3);

        let json = telemetry.to_json_string();
        assert!(json.contains("\"startedMs\":100"));
        assert!(json.contains("\"selectedBackend\":\"webgl2\""));
        assert!(json.contains("\"webgpuProbeMs\":3500.13"));
        assert!(json.contains("\"webgpuFallbackReason\":\"webgpu-probe-timeout\""));
        assert!(json.contains("\"firstFrameMs\":3790"));
        assert!(json.contains("\"name\":\"graphics-init-start\",\"ms\":12.35,\"note\":\"timeout=3500ms\""));
        assert!(json.contains("\"note\":\"stall \\\"quoted\\\"\\nline\""));
        assert!(json.contains("\"name\":\"first-frame\",\"ms\":3790,\"note\":\"webgl2\""));

        let no_note = BootPhaseRecord::new("  telemetry-ready  ", -5.0, Some("   "));
        assert_eq!(no_note.to_json_string(), "{\"name\":\"telemetry-ready\",\"ms\":0}");
    }
}
