//! Navigator capability hints, WebGPU GPUAdapter fact extraction, and WebGL2 fallback renderer probe.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::adapter_facts::AdapterProbeFacts;
use super::dpr_viewport::is_mobile_viewport_with_hints;
use qualia_core_db::render::portal::portal_gpu_backend;

pub(super) fn read_navigator_hints(
    window: &web_sys::Window,
) -> (Option<f64>, Option<u32>, u32, String) {
    let Ok(nav) = js_sys::Reflect::get(window, &JsValue::from_str("navigator")) else {
        return (None, None, 0, String::new());
    };
    if nav.is_null() || nav.is_undefined() {
        return (None, None, 0, String::new());
    }
    let device_memory = js_sys::Reflect::get(&nav, &JsValue::from_str("deviceMemory"))
        .ok()
        .and_then(|v| v.as_f64())
        .filter(|v| v.is_finite() && *v > 0.0);
    let hw_concurrency = js_sys::Reflect::get(&nav, &JsValue::from_str("hardwareConcurrency"))
        .ok()
        .and_then(|v| v.as_f64())
        .filter(|v| v.is_finite() && *v > 0.0)
        .map(|v| v.round() as u32);
    let max_touch_points = js_sys::Reflect::get(&nav, &JsValue::from_str("maxTouchPoints"))
        .ok()
        .and_then(|v| v.as_f64())
        .filter(|v| v.is_finite() && *v >= 0.0)
        .map(|v| v.round() as u32)
        .unwrap_or(0);
    let user_agent = js_sys::Reflect::get(&nav, &JsValue::from_str("userAgent"))
        .ok()
        .and_then(|v| v.as_string())
        .unwrap_or_default();
    (device_memory, hw_concurrency, max_touch_points, user_agent)
}

pub(super) fn extract_gpu_adapter_facts(
    adapter: &JsValue,
    window: Option<&web_sys::Window>,
) -> AdapterProbeFacts {
    let (device_memory_gib, hardware_concurrency, _, _) = window
        .map(read_navigator_hints)
        .unwrap_or((None, None, 0, String::new()));
    let mut facts = AdapterProbeFacts {
        probed: true,
        device_memory_gib,
        hardware_concurrency,
        ..AdapterProbeFacts::default()
    };
    if adapter.is_null() || adapter.is_undefined() {
        return facts;
    }

    let get_str = |obj: &JsValue, key: &str| -> String {
        js_sys::Reflect::get(obj, &JsValue::from_str(key))
            .ok()
            .and_then(|v| v.as_string())
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };
    let get_bool = |obj: &JsValue, key: &str| -> Option<bool> {
        js_sys::Reflect::get(obj, &JsValue::from_str(key))
            .ok()
            .and_then(|v| v.as_bool())
    };
    let get_u64 = |obj: &JsValue, key: &str| -> u64 {
        js_sys::Reflect::get(obj, &JsValue::from_str(key))
            .ok()
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite() && *v > 0.0)
            .map(|v| v.round() as u64)
            .unwrap_or(0)
    };

    if let Some(top_fb) = get_bool(adapter, "isFallbackAdapter") {
        facts.is_fallback_adapter |= top_fb;
    }
    if let Ok(info) = js_sys::Reflect::get(adapter, &JsValue::from_str("info")) {
        if info.is_object() && !info.is_null() {
            facts.vendor = get_str(&info, "vendor");
            facts.architecture = get_str(&info, "architecture");
            facts.device = get_str(&info, "device");
            facts.description = get_str(&info, "description");
            if let Some(info_fb) = get_bool(&info, "isFallbackAdapter") {
                facts.is_fallback_adapter |= info_fb;
            }
        }
    }
    if let Ok(limits) = js_sys::Reflect::get(adapter, &JsValue::from_str("limits")) {
        if limits.is_object() && !limits.is_null() {
            facts.max_buffer_size = get_u64(&limits, "maxBufferSize");
            facts.max_storage_buffer_binding_size =
                get_u64(&limits, "maxStorageBufferBindingSize");
            facts.max_texture_dimension_2d =
                get_u64(&limits, "maxTextureDimension2D").min(u64::from(u32::MAX)) as u32;
            facts.max_storage_buffers_per_shader_stage = get_u64(
                &limits,
                "maxStorageBuffersPerShaderStage",
            )
            .min(u64::from(u32::MAX)) as u32;
            facts.max_sampled_textures_per_shader_stage = get_u64(
                &limits,
                "maxSampledTexturesPerShaderStage",
            )
            .min(u64::from(u32::MAX)) as u32;
            facts.max_compute_workgroup_size_x =
                get_u64(&limits, "maxComputeWorkgroupSizeX").min(u64::from(u32::MAX)) as u32;
        }
    }
    if let Ok(features) = js_sys::Reflect::get(adapter, &JsValue::from_str("features")) {
        if features.is_object() && !features.is_null() {
            if let Ok(has_fn_val) = js_sys::Reflect::get(&features, &JsValue::from_str("has")) {
                if let Ok(has_fn) = has_fn_val.dyn_into::<js_sys::Function>() {
                    let check = |name: &str| -> bool {
                        has_fn
                            .call1(&features, &JsValue::from_str(name))
                            .ok()
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false)
                    };
                    facts.supports_bc = check("texture-compression-bc");
                    facts.supports_etc2 = check("texture-compression-etc2");
                    facts.supports_astc = check("texture-compression-astc");
                    facts.supports_f16 = check("shader-f16");
                    facts.supports_subgroups = check("subgroups");
                    facts.supports_timestamp_query = check("timestamp-query");
                }
            }
        }
    }
    populate_webgl2_renderer_facts_if_missing(&mut facts);
    facts
}

pub(super) fn populate_webgl2_renderer_facts_if_missing(facts: &mut AdapterProbeFacts) {
    if !facts.device.is_empty() || !facts.description.is_empty() {
        return;
    }
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Ok(el) = doc.create_element("canvas") else {
        return;
    };
    let Ok(c) = el.dyn_into::<HtmlCanvasElement>() else {
        return;
    };
    c.set_width(1);
    c.set_height(1);
    if let Ok(Some(ctx_obj)) = c.get_context("webgl2") {
        let get_ext = js_sys::Reflect::get(&ctx_obj, &JsValue::from_str("getExtension"))
            .ok()
            .and_then(|v| v.dyn_into::<js_sys::Function>().ok());
        let get_param = js_sys::Reflect::get(&ctx_obj, &JsValue::from_str("getParameter"))
            .ok()
            .and_then(|v| v.dyn_into::<js_sys::Function>().ok());
        if let (Some(ext_fn), Some(param_fn)) = (&get_ext, &get_param) {
            let dbg_ext = ext_fn
                .call1(&ctx_obj, &JsValue::from_str("WEBGL_debug_renderer_info"))
                .ok()
                .filter(|v| !v.is_null() && !v.is_undefined());
            if dbg_ext.is_some() {
                // UNMASKED_VENDOR_WEBGL = 0x9245, UNMASKED_RENDERER_WEBGL = 0x9246
                if facts.vendor.is_empty() {
                    if let Some(v) = param_fn
                        .call1(&ctx_obj, &JsValue::from_f64(0x9245 as f64))
                        .ok()
                        .and_then(|v| v.as_string())
                    {
                        facts.vendor = v.trim().to_string();
                    }
                }
                if let Some(r) = param_fn
                    .call1(&ctx_obj, &JsValue::from_f64(0x9246 as f64))
                    .ok()
                    .and_then(|v| v.as_string())
                {
                    facts.description = r.trim().to_string();
                }
            }
            // Fallback to standard VENDOR (0x1F00) / RENDERER (0x1F01) if debug extension is disabled.
            if facts.description.is_empty() {
                if let Some(r) = param_fn
                    .call1(&ctx_obj, &JsValue::from_f64(0x1F01 as f64))
                    .ok()
                    .and_then(|v| v.as_string())
                {
                    facts.description = r.trim().to_string();
                }
            }
            if facts.vendor.is_empty() {
                if let Some(v) = param_fn
                    .call1(&ctx_obj, &JsValue::from_f64(0x1F00 as f64))
                    .ok()
                    .and_then(|v| v.as_string())
                {
                    facts.vendor = v.trim().to_string();
                }
            }
            if let Some(lose_ext) = ext_fn
                .call1(&ctx_obj, &JsValue::from_str("WEBGL_lose_context"))
                .ok()
                .filter(|v| !v.is_null() && !v.is_undefined())
            {
                if let Some(lose_fn) =
                    js_sys::Reflect::get(&lose_ext, &JsValue::from_str("loseContext"))
                        .ok()
                        .and_then(|v| v.dyn_into::<js_sys::Function>().ok())
                {
                    let _ = lose_fn.call0(&lose_ext);
                }
            }
        }
    }
}

pub(in super::super) fn detect_mobile_viewport() -> bool {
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
    let (_, _, max_touch_points, user_agent) = read_navigator_hints(&window);
    is_mobile_viewport_with_hints(
        width,
        height,
        coarse_pointer,
        max_touch_points,
        &user_agent,
    )
}

/// Honest live adapter from pending/adopted `PortalGpu`. Not `navigator.gpu`.
pub(super) fn selected_backend_from_gpu() -> Option<String> {
    match portal_gpu_backend().as_deref() {
        Some("webgpu") => Some("webgpu".to_string()),
        Some("webgl2") => Some("webgl2".to_string()),
        _ => None,
    }
}
