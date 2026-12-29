//! WASM boot phase telemetry, canvas fallback replacement, and probed graphics session cache.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::adapter_facts::AdapterProbeFacts;
use super::device_tier::{DeviceTier, TierBudget};
use super::settings::{normalize_boot_backend, round_ms, MAX_BOOT_PHASE_RECORDS};

#[derive(Clone, Debug)]
pub(crate) struct ProbedGraphicsSession {
    pub selected_backend: Option<String>,
    #[allow(dead_code)]
    pub device_tier: DeviceTier,
    pub tier_budget: TierBudget,
    pub is_mobile: bool,
    #[allow(dead_code)]
    pub is_integrated_laptop: bool,
    #[allow(dead_code)]
    pub adapter_facts: AdapterProbeFacts,
    pub anvil_limits: super::super::anvil_output_guard::AnvilAdapterLimits,
}

#[wasm_bindgen::prelude::wasm_bindgen(inline_js = r#"
export function install_webgpu_device_tracker_js() {
  if (typeof globalThis === "undefined" || globalThis.__webizenGpuDeviceHookInstalled) {
    return;
  }
  if (typeof GPUAdapter === "undefined" || !GPUAdapter.prototype || typeof GPUAdapter.prototype.requestDevice !== "function") {
    return;
  }
  globalThis.__webizenGpuDeviceHookInstalled = true;
  const origRequestDevice = GPUAdapter.prototype.requestDevice;
  GPUAdapter.prototype.requestDevice = async function (...args) {
    const dev = await origRequestDevice.apply(this, args);
    globalThis.__webizenActiveGpuDevice = dev;
    return dev;
  };
}
export function set_webgpu_software_adapter_js(isSoftware) {
  if (typeof globalThis !== "undefined") {
    globalThis.__webizenWebGpuIsSoftware = Boolean(isSoftware);
  }
}
export function request_next_webgpu_frame_js(cb) {
  if (typeof window === "undefined" || typeof window.requestAnimationFrame !== "function") {
    return;
  }
  const dev = typeof globalThis !== "undefined" ? globalThis.__webizenActiveGpuDevice : null;
  if (!dev || !dev.queue || typeof dev.queue.onSubmittedWorkDone !== "function") {
    window.requestAnimationFrame(cb);
    return;
  }
  const isSoft = Boolean(globalThis.__webizenWebGpuIsSoftware);
  if (!isSoft) {
    window.requestAnimationFrame(cb);
    return;
  }
  let scheduled = false;
  const scheduleNext = () => {
    if (scheduled) {
      return;
    }
    scheduled = true;
    if (isSoft) {
      setTimeout(() => window.requestAnimationFrame(cb), 180);
    } else {
      window.requestAnimationFrame(cb);
    }
  };
  const watchdog = setTimeout(scheduleNext, 3500);
  const done = () => {
    clearTimeout(watchdog);
    scheduleNext();
  };
  try {
    dev.queue.onSubmittedWorkDone().then(done, done);
  } catch (_err) {
    done();
  }
}
export function request_next_webgl2_frame_js(cb) {
  if (typeof window === "undefined" || typeof window.requestAnimationFrame !== "function") {
    return;
  }
  const isSoft = Boolean(globalThis.__webizenWebGpuIsSoftware);
  if (isSoft) {
    setTimeout(() => window.requestAnimationFrame(cb), 120);
  } else {
    window.requestAnimationFrame(cb);
  }
}
"#)]
extern "C" {
    fn install_webgpu_device_tracker_js();
    fn set_webgpu_software_adapter_js(is_software: bool);
    fn request_next_webgpu_frame_js(cb: &js_sys::Function);
    fn request_next_webgl2_frame_js(cb: &js_sys::Function);
}

pub(in super::super) fn install_webgpu_device_tracker() {
    install_webgpu_device_tracker_js();
}

pub(in super::super) fn set_webgpu_software_adapter(is_software: bool) {
    set_webgpu_software_adapter_js(is_software);
}

pub(in super::super) fn request_next_webgpu_frame(cb: &js_sys::Function) {
    request_next_webgpu_frame_js(cb);
}

pub(in super::super) fn request_next_webgl2_frame(cb: &js_sys::Function) {
    request_next_webgl2_frame_js(cb);
}

thread_local! {
    pub(super) static LAST_PROBED_GRAPHICS_SESSION: RefCell<Option<ProbedGraphicsSession>> =
        const { RefCell::new(None) };
}

pub(crate) fn last_probed_graphics_session() -> Option<ProbedGraphicsSession> {
    LAST_PROBED_GRAPHICS_SESSION.with(|slot| slot.borrow().clone())
}

pub(in super::super) struct GraphicsInit {
    pub canvas: HtmlCanvasElement,
    pub report: Value,
    pub selected_backend: Option<String>,
    pub requested_backend: &'static str,
    pub device_tier: DeviceTier,
    pub tier_budget: TierBudget,
    pub is_mobile: bool,
    pub is_integrated_laptop: bool,
    #[allow(dead_code)]
    pub adapter_facts: AdapterProbeFacts,
    #[allow(dead_code)]
    pub webgpu_probe_ms: Option<f64>,
    #[allow(dead_code)]
    pub webgpu_fallback_reason: Option<String>,
}

/// Replace a `<canvas>` whose context slot was already claimed by a timed-out or failed
/// WebGPU surface attempt with a fresh shallow clone preserving all attributes and dimensions.
/// Per HTML Canvas specification, once `getContext("webgpu")` is invoked on a canvas,
/// `getContext("webgl2")` on that same element always returns `null`.
pub(super) fn replace_canvas_for_webgl2_fallback(old: &HtmlCanvasElement) -> HtmlCanvasElement {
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

pub(super) fn js_error(value: &JsValue) -> String {
    value
        .as_string()
        .or_else(|| {
            js_sys::Reflect::get(value, &"message".into())
                .ok()
                .and_then(|v| v.as_string())
        })
        .unwrap_or_else(|| format!("{value:?}"))
}

fn safe_now_ms() -> f64 {
    web_sys::window()
        .and_then(|w| w.performance())
        .map(|p| p.now())
        .filter(|v| v.is_finite())
        .unwrap_or_else(js_sys::Date::now)
}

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
pub(in super::super) fn record_boot_phase(name: &str, note: Option<&str>) {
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
pub(in super::super) fn sync_boot_phase_summary(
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
#[allow(dead_code)]
pub(in super::super) fn mark_first_frame(selected_backend: Option<&str>) {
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

pub(in super::super) fn publish(report: &Value) -> Result<(), JsValue> {
    let value = js_sys::JSON::parse(&report.to_string())?;
    js_sys::Reflect::set(
        &web_sys::window().unwrap(),
        &"__webizenNativeInit".into(),
        &value,
    )?;
    Ok(())
}

pub(in super::super) fn tier_budget_json(budget: &TierBudget) -> Value {
    json!({
        "tier_id": budget.tier_id,
        "max_resident_triangles": budget.max_resident_triangles,
        "max_gpu_memory_bytes": budget.max_gpu_memory_bytes,
        "max_first_paint_bytes": budget.max_first_paint_bytes,
        "max_texture_dim": budget.max_texture_dim,
        "max_render_dim": budget.max_render_dim,
        "max_dpr": budget.max_dpr,
        "enable_ssao": budget.enable_ssao,
        "water_quality": budget.water_quality,
        "is_integrated_gpu": budget.is_integrated_gpu,
        "preferred_lod": budget.preferred_lod,
    })
}
