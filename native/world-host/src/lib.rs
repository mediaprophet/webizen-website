//! Webizen world-host: platform-neutral QualiaDB/Vibe core + Anvil/Etalon/:4242 bridge
//! with thin `wasm32` browser DOM/WebGPU fallback entrypoint.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

#[cfg(feature = "qualia-runtime")]
pub mod graph;
pub mod native_accelerator;
#[cfg(feature = "qualia-runtime")]
pub mod policy;
pub mod port_4242_bridge;
#[cfg(feature = "qualia-runtime")]
pub mod proof;
pub mod qecp_signatures;

/// Install `aws-lc-rs` (with hybrid post-quantum `X25519MLKEM768` TLS 1.3 key exchange)
/// as the process-wide `rustls` crypto provider on native targets.
#[cfg(not(target_arch = "wasm32"))]
pub fn install_native_tls_provider() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
mod runtime;

#[cfg(any(all(test, not(target_arch = "wasm32")), not(feature = "qualia-runtime")))]
pub mod pack_host {
    #[path = "../runtime/activity.rs"]
    pub mod activity;
    #[cfg(test)]
    #[path = "../runtime/admission.rs"]
    pub mod admission;
    #[path = "../runtime/civics_sim.rs"]
    pub mod civics_sim;
    #[path = "../runtime/dynamic_world.rs"]
    pub mod dynamic_world;
    #[path = "../runtime/journal.rs"]
    pub mod journal;

    #[cfg(all(test, not(target_arch = "wasm32")))]
    #[test]
    fn native_rustls_aws_lc_rs_prefers_x25519_mlkem768() {
        super::install_native_tls_provider();
        super::install_native_tls_provider();
        let provider = rustls::crypto::aws_lc_rs::default_provider();
        assert!(!provider.kx_groups.is_empty());
        assert_eq!(
            provider.kx_groups[0].name(),
            rustls::NamedGroup::X25519MLKEM768
        );
    }
}

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
fn native_4242_already_active() -> bool {
    let Some(win) = web_sys::window() else {
        return false;
    };
    let Ok(bridge) = js_sys::Reflect::get(&win, &JsValue::from_str("__webizenNative4242")) else {
        return false;
    };
    if bridge.is_null() || bridge.is_undefined() {
        return false;
    }
    let mode = js_sys::Reflect::get(&bridge, &JsValue::from_str("executionMode"))
        .ok()
        .and_then(|v| v.as_string());
    let fallback = js_sys::Reflect::get(&bridge, &JsValue::from_str("wasmFallbackActive"))
        .ok()
        .and_then(|v| v.as_bool());
    mode.as_deref() == Some("native-connected") && fallback == Some(false)
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn select_accelerator_plan_json(probe_json: &str) -> Result<String, JsValue> {
    let input: native_accelerator::AcceleratorProbeInput = serde_json::from_str(probe_json)
        .map_err(|e| JsValue::from_str(&format!("Invalid AcceleratorProbeInput JSON: {e}")))?;
    let plan = native_accelerator::select_accelerator(&input);
    serde_json::to_string(&plan)
        .map_err(|e| JsValue::from_str(&format!("Serialization error: {e}")))
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn reconcile_port_4242_state_json(
    base_url: &str,
    health_json: Option<String>,
    qdnf_json: Option<String>,
    pair_json: Option<String>,
    probe_json: Option<String>,
) -> Result<String, JsValue> {
    let clean_url = port_4242_bridge::validate_loopback_base_url(base_url)
        .map_err(|e| JsValue::from_str(&e))?;
    let health = health_json
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|e| JsValue::from_str(&format!("Invalid health JSON: {e}")))?;
    let qdnf = qdnf_json
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|e| JsValue::from_str(&format!("Invalid qdnf status JSON: {e}")))?;
    let pair = pair_json
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|e| JsValue::from_str(&format!("Invalid pair-session JSON: {e}")))?;
    let probe = match probe_json.as_deref() {
        Some(raw) => serde_json::from_str(raw)
            .map_err(|e| JsValue::from_str(&format!("Invalid probe JSON: {e}")))?,
        None => native_accelerator::AcceleratorProbeInput::default(),
    };
    let state = port_4242_bridge::reconcile_discovery(
        &clean_url,
        health,
        qdnf,
        pair,
        &probe,
        None,
    );
    serde_json::to_string(&state)
        .map_err(|e| JsValue::from_str(&format!("Serialization error: {e}")))
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&format!("PANIC: {info}").into());
    }));
    if native_4242_already_active() {
        return;
    }
    wasm_bindgen_futures::spawn_local(async {
        if let Err(error) = runtime::boot().await {
            runtime::fail(&error);
        }
    });
}
