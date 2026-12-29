// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! WASM graphics initialisation orchestration, fallback admission, and report publication.

use super::super::*;
use super::adapter_facts::AdapterProbeFacts;
use super::device_tier::DeviceTier;
use super::adapter_probe_wasm::{
    detect_mobile_viewport, populate_webgl2_renderer_facts_if_missing, read_navigator_hints,
    selected_backend_from_gpu,
};
use super::probe::{probe_webgpu_adapter_bounded, race_portal_webgpu_init, BoundedPortalInit};
use super::settings::{
    decide_fallback, normalize_boot_backend, remaining_init_timeout_ms, round_ms,
    BootFallbackPolicy, FallbackDecision, WebGpuProbeOutcome, READING_FALLBACK_URL,
    WEBGPU_INIT_COLD_BUDGET_MS,
};
use super::telemetry_wasm::{
    js_error, publish, record_boot_phase, replace_canvas_for_webgl2_fallback,
    sync_boot_phase_summary, tier_budget_json, GraphicsInit, ProbedGraphicsSession,
    LAST_PROBED_GRAPHICS_SESSION,
};
use qualia_core_db::render::portal::portal_init_with_backend;

pub(in super::super) async fn initialise(canvas: HtmlCanvasElement) -> Result<Value, JsValue> {
    let query = web_sys::window()
        .and_then(|w| js_sys::Reflect::get(&w, &"location".into()).ok())
        .and_then(|loc| js_sys::Reflect::get(&loc, &"search".into()).ok())
        .and_then(|s| s.as_string())
        .unwrap_or_default();
    Ok(initialise_with_query(canvas, &query).await?.report)
}

pub(in super::super) async fn initialise_with_query(
    canvas: HtmlCanvasElement,
    query: &str,
) -> Result<GraphicsInit, JsValue> {
    let started = now();
    super::telemetry_wasm::install_webgpu_device_tracker();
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
    let is_primary_world_canvas = active_canvas.id() == "native-world";
    let has_explicit_timeout = query
        .trim_start_matches('?')
        .split('&')
        .any(|p| p.starts_with("webgpu-timeout="));
    let mut webgpu_probe_ms: Option<f64> = None;
    let mut webgpu_fallback_reason: Option<String> = None;
    let mut webgpu_init_error: Option<String> = None;
    let mut adapter_facts = web_sys::window()
        .map(|w| {
            let (device_memory_gib, hardware_concurrency, _, _) = read_navigator_hints(&w);
            AdapterProbeFacts {
                device_memory_gib,
                hardware_concurrency,
                ..AdapterProbeFacts::default()
            }
        })
        .unwrap_or_default();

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
        let (probe_outcome, probe_ms, probe_detail, probed_facts) =
            probe_webgpu_adapter_bounded(policy.webgpu_timeout_ms).await;
        adapter_facts = probed_facts;
        super::telemetry_wasm::set_webgpu_software_adapter(adapter_facts.is_software_or_fallback());
        webgpu_probe_ms = Some(probe_ms);
        match decide_fallback(&policy, probe_outcome) {
            FallbackDecision::AttemptWebGpu
                if policy.allow_webgl2_fallback && adapter_facts.is_software_or_fallback() =>
            {
                let soft_reason = "software-webgpu-adapter-prefer-webgl2".to_string();
                record_boot_phase("webgpu-probe-fallback", Some(&soft_reason));
                webgpu_fallback_reason = Some(soft_reason);
                sync_boot_phase_summary(
                    None,
                    webgpu_probe_ms,
                    webgpu_fallback_reason.as_deref(),
                );
                record_boot_phase("webgl2-fallback-start", webgpu_fallback_reason.as_deref());
                portal_init_with_backend(active_canvas.clone(), true).await
            }
            FallbackDecision::AttemptWebGpu => {
                record_boot_phase(
                    "webgpu-probe-ok",
                    Some(&format!(
                        "probe_ms={probe_ms};vendor={};integrated={};fallback={}",
                        if adapter_facts.vendor.is_empty() {
                            "unknown"
                        } else {
                            adapter_facts.vendor.as_str()
                        },
                        adapter_facts.is_integrated_or_shared_laptop_gpu(),
                        adapter_facts.is_fallback_adapter
                    )),
                );
                let init_budget_ms = if has_explicit_timeout
                    && policy.webgpu_timeout_ms < super::settings::DEFAULT_WEBGPU_TIMEOUT_MS
                {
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
                        webgpu_init_error = Some(match &failure {
                            Err(e) => js_error(e),
                            Ok(false) => "portal_init_webgpu returned false".to_string(),
                            Ok(true) => String::new(),
                        });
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

    populate_webgl2_renderer_facts_if_missing(&mut adapter_facts);
    super::telemetry_wasm::set_webgpu_software_adapter(adapter_facts.is_software_or_fallback());
    report["duration_ms"] = json!(round_ms(now() - started));
    report["webgpu_probe_ms"] = match webgpu_probe_ms {
        Some(ms) => json!(ms),
        None => Value::Null,
    };
    report["webgpu_fallback_reason"] = match webgpu_fallback_reason.as_deref() {
        Some(reason) => json!(reason),
        None => Value::Null,
    };
    report["adapter_probe"] = json!({
        "probed": adapter_facts.probed,
        "vendor": adapter_facts.vendor,
        "architecture": adapter_facts.architecture,
        "device": adapter_facts.device,
        "description": adapter_facts.description,
        "is_fallback_adapter": adapter_facts.is_fallback_adapter,
        "max_buffer_size": adapter_facts.max_buffer_size,
        "max_storage_buffer_binding_size": adapter_facts.max_storage_buffer_binding_size,
        "max_texture_dimension_2d": adapter_facts.max_texture_dimension_2d,
        "supports_bc": adapter_facts.supports_bc,
        "supports_etc2": adapter_facts.supports_etc2,
        "supports_astc": adapter_facts.supports_astc,
        "supports_f16": adapter_facts.supports_f16,
        "supports_subgroups": adapter_facts.supports_subgroups,
        "device_memory_gib": adapter_facts.device_memory_gib,
        "hardware_concurrency": adapter_facts.hardware_concurrency,
    });

    match outcome {
        Ok(true) => {
            let selected_backend = selected_backend_from_gpu();
            let (device_tier, tier_budget, is_integrated_laptop) = DeviceTier::resolve_with_adapter(
                selected_backend.as_deref(),
                requested_backend,
                is_mobile,
                Some(&adapter_facts),
            );
            let anvil_limits =
                adapter_facts.to_anvil_adapter_limits(selected_backend.as_deref(), is_mobile);
            let anvil_profile =
                super::super::anvil_output_guard::select_anvil_host_profile(&anvil_limits).profile;
            report["state"] = json!("ready");
            report["selected_backend"] = match selected_backend.as_deref() {
                Some(b) => json!(b),
                None => Value::Null,
            };
            report["requested_backend"] = json!(requested_backend);
            report["device_tier"] = json!(device_tier.as_str());
            report["anvil_hw_profile"] = json!(anvil_profile.as_str());
            report["tier_budget"] = tier_budget_json(&tier_budget);
            report["is_mobile"] = json!(is_mobile);
            report["is_integrated_laptop"] = json!(is_integrated_laptop);
            report["webgpu_error"] = match webgpu_init_error.as_deref() {
                Some(s) if !s.is_empty() => json!(s),
                _ => Value::Null,
            };
            report["reading_fallback"] = json!(READING_FALLBACK_URL);
            let _ = active_canvas.set_attribute(
                "data-gpu-backend",
                selected_backend.as_deref().unwrap_or("unknown"),
            );
            if let Some(detail) = webgpu_init_error.as_deref().filter(|s| !s.is_empty()) {
                let _ = active_canvas.set_attribute("data-webgpu-fallback-detail", detail);
            }
            sync_boot_phase_summary(
                selected_backend.as_deref(),
                webgpu_probe_ms,
                webgpu_fallback_reason.as_deref(),
            );
            record_boot_phase(
                "graphics-ready",
                Some(normalize_boot_backend(selected_backend.as_deref())),
            );
            if is_primary_world_canvas
                || LAST_PROBED_GRAPHICS_SESSION.with(|slot| slot.borrow().is_none())
            {
                LAST_PROBED_GRAPHICS_SESSION.with(|slot| {
                    *slot.borrow_mut() = Some(ProbedGraphicsSession {
                        selected_backend: selected_backend.clone(),
                        device_tier,
                        tier_budget,
                        is_mobile,
                        is_integrated_laptop,
                        adapter_facts: adapter_facts.clone(),
                        anvil_limits,
                    });
                });
                publish(&report)?;
            }
            Ok(GraphicsInit {
                canvas: active_canvas,
                report,
                selected_backend,
                requested_backend,
                device_tier,
                tier_budget,
                is_mobile,
                is_integrated_laptop,
                adapter_facts,
                webgpu_probe_ms,
                webgpu_fallback_reason,
            })
        }
        failure => {
            let (device_tier, tier_budget, is_integrated_laptop) = DeviceTier::resolve_with_adapter(
                None,
                requested_backend,
                is_mobile,
                Some(&adapter_facts),
            );
            // False is deliberately not assigned a fabricated reason: the core API
            // returns it for missing API, timeout, no adapter or aborted init.
            report["state"] = json!("refused");
            report["selected_backend"] = Value::Null;
            report["requested_backend"] = json!(requested_backend);
            report["device_tier"] = json!(device_tier.as_str());
            report["tier_budget"] = tier_budget_json(&tier_budget);
            report["is_mobile"] = json!(is_mobile);
            report["is_integrated_laptop"] = json!(is_integrated_laptop);
            let final_error = match failure {
                Err(e) => js_error(&e),
                _ => "Native WebGPU initialisation returned false (missing API, timeout, unavailable adapter or aborted initialisation)".into(),
            };
            report["error"] = json!(final_error);
            report["webgpu_error"] = match webgpu_init_error.as_deref() {
                Some(s) if !s.is_empty() => json!(s),
                _ => Value::Null,
            };
            let _ = active_canvas.set_attribute(
                "data-gpu-init-error",
                &format!(
                    "webgpu={} | final={}",
                    webgpu_init_error.as_deref().unwrap_or("none"),
                    report["error"].as_str().unwrap_or("")
                ),
            );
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
            if is_primary_world_canvas {
                publish(&report)?;
            }
            web_sys::console::error_2(
                &format!(
                    "Webizen native WebGPU initialisation failed [webgpu={} | final={}]",
                    webgpu_init_error.as_deref().unwrap_or("none"),
                    report["error"].as_str().unwrap_or("")
                )
                .into(),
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
