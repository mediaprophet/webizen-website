//! Bounded pre-canvas WebGPU adapter probing and portal WebGPU init timeout race.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::adapter_facts::AdapterProbeFacts;
use super::adapter_probe_wasm::{extract_gpu_adapter_facts, read_navigator_hints};
use super::settings::{clamp_portal_init_timeout_ms, round_ms, WebGpuProbeOutcome};
use super::telemetry_wasm::{js_error, record_boot_phase};
use std::cell::Cell;
use wasm_bindgen_futures::future_to_promise;

/// Bounded pre-canvas `navigator.gpu.requestAdapter()` probe raced against a `setTimeout`
/// watchdog (`500..=10000` ms, default `3500` ms). Never touches the canvas element so a
/// timed-out or missing WebGPU adapter can fall back cleanly to WebGL2, and captures full
/// `GPUAdapter` capability facts (`adapter.info`, `isFallbackAdapter`, `limits`, `features`).
pub(super) async fn probe_webgpu_adapter_bounded(
    timeout_ms: u32,
) -> (WebGpuProbeOutcome, f64, Option<String>, AdapterProbeFacts) {
    let bounded_ms = clamp_portal_init_timeout_ms(timeout_ms);
    let probe_start = now();
    record_boot_phase("webgpu-probe-start", Some(&format!("timeout={bounded_ms}ms")));

    let Some(window) = web_sys::window() else {
        let elapsed = round_ms(now() - probe_start);
        return (
            WebGpuProbeOutcome::ApiUnavailable,
            elapsed,
            Some("navigator-gpu-unavailable".to_string()),
            AdapterProbeFacts::default(),
        );
    };
    let (device_memory_gib, hardware_concurrency, _, _) = read_navigator_hints(&window);
    let baseline_facts = AdapterProbeFacts {
        device_memory_gib,
        hardware_concurrency,
        ..AdapterProbeFacts::default()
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
            baseline_facts,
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
            baseline_facts,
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
                    baseline_facts,
                );
            }
        },
        Err(e) => {
            let elapsed = round_ms(now() - probe_start);
            return (
                WebGpuProbeOutcome::Rejected,
                elapsed,
                Some(format!("webgpu-adapter-rejected: {}", js_error(&e))),
                baseline_facts,
            );
        }
    };

    let settled = Rc::new(Cell::new(false));
    let timer_id: Rc<Cell<Option<i32>>> = Rc::new(Cell::new(None));
    let facts_slot: Rc<RefCell<AdapterProbeFacts>> = Rc::new(RefCell::new(baseline_facts.clone()));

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
        let facts_ok = facts_slot.clone();
        let resolve_ok = resolve.clone();
        let on_fulfilled = Closure::<dyn FnMut(JsValue)>::new(move |adapter: JsValue| {
            if !settled_ok.replace(true) {
                let win_opt = web_sys::window();
                if let (Some(w), Some(id)) = (win_opt.as_ref(), timer_id_ok.take()) {
                    w.clear_timeout_with_handle(id);
                }
                let tag = if adapter.is_null() || adapter.is_undefined() {
                    "null"
                } else {
                    *facts_ok.borrow_mut() = extract_gpu_adapter_facts(&adapter, win_opt.as_ref());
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
    let captured_facts = facts_slot.borrow().clone();
    match tag.as_str() {
        "ready" => (WebGpuProbeOutcome::AdapterReady, elapsed, None, captured_facts),
        "null" => (
            WebGpuProbeOutcome::AdapterNull,
            elapsed,
            Some("webgpu-adapter-null".to_string()),
            captured_facts,
        ),
        "timeout" => (
            WebGpuProbeOutcome::TimedOut,
            elapsed,
            Some(format!("webgpu-probe-timeout-{bounded_ms}ms")),
            captured_facts,
        ),
        other => {
            let detail = other.strip_prefix("rejected:").unwrap_or(other);
            (
                WebGpuProbeOutcome::Rejected,
                elapsed,
                Some(format!("webgpu-adapter-rejected: {detail}")),
                captured_facts,
            )
        }
    }
}

pub(super) enum BoundedPortalInit {
    Completed(Result<bool, JsValue>),
    TimedOut,
}

/// Race `portal_init_webgpu` against a bounded `js_sys::Promise` timeout so device/surface
/// creation can never inherit the legacy 20s stall before falling back to WebGL2.
pub(super) async fn race_portal_webgpu_init(
    canvas: HtmlCanvasElement,
    timeout_ms: u32,
) -> BoundedPortalInit {
    let bounded_ms = clamp_portal_init_timeout_ms(timeout_ms);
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
