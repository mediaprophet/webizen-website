// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Composable default-deny Open Earth geospatial layer stack (9 layers) and `1788..=2050`
//! four-stratum bitemporal clock with window hooks for `runtime/mod.rs` wiring.

pub mod bitemporal;
pub mod catalog_parse;
pub mod consent_gate;
pub mod geodesy_bridge;
pub mod registry;

#[cfg(test)]
mod tests;

pub use bitemporal::{
    parse_scenario_branch, BitemporalClockState, StratumBlendWeights, StratumEvaluation,
    TemporalStratum, BITEMPORAL_DEFAULT_TX_UNIX_S, BITEMPORAL_DEFAULT_YEAR, BITEMPORAL_MAX_YEAR,
    BITEMPORAL_MIN_YEAR,
};
pub use catalog_parse::{
    embedded_default_catalog, parse_geospatial_layers_n3, parse_geospatial_layers_yaml,
};
pub use consent_gate::{
    extract_https_host, is_safe_same_origin_path, normalize_host, normalize_origin_host,
    valid_layer_id, BlockedRequestRecord, GisConsentGate,
};
pub use registry::{
    GisLayerCatalog, GisLayerManager, GisLayerSpec, GisLayerState, CANONICAL_GIS_LAYER_IDS,
    CIVICS_GIS_NS, GIS_LAYERS_N3_URL, GIS_LAYERS_Q42_URL, GIS_LAYERS_YAML_URL, HUMAN_REVIEW_STATUS,
};

use serde_json::{json, Value};
use std::cell::RefCell;

thread_local! {
    static GIS_LAYERS: RefCell<GisLayerManager> = RefCell::new(GisLayerManager::new_default_deny());
    #[cfg(target_arch = "wasm32")]
    static GIS_HOOKS_INSTALLED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn current_unix_s() -> i64 {
    #[cfg(target_arch = "wasm32")]
    {
        (js_sys::Date::now() / 1000.0) as i64
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(BITEMPORAL_DEFAULT_TX_UNIX_S)
    }
}

/// Toggle a composable GIS layer; fails closed when unconsented and `allow_consent == false`.
pub(crate) fn set_gis_layer_state(
    layer_id: &str,
    enabled: bool,
    allow_consent: bool,
) -> Result<Value, String> {
    let now_s = current_unix_s();
    let res = GIS_LAYERS.with(|cell| {
        let mut mgr = cell.borrow_mut();
        mgr.set_layer_enabled(layer_id, enabled, allow_consent, now_s)
    });
    publish_gis_layers_telemetry();
    match res {
        Ok(state) => Ok(json!({
            "ok": true,
            "layer": state,
            "telemetry": gis_layers_telemetry_snapshot(),
        })),
        Err(err) => Err(err),
    }
}

/// Update the `1788..=2050` four-stratum bitemporal clock and publish telemetry.
pub(crate) fn set_bitemporal_year(year: f64) -> Result<StratumEvaluation, String> {
    let now_s = current_unix_s();
    let eval = GIS_LAYERS.with(|cell| cell.borrow_mut().set_bitemporal_year(year, now_s))?;
    publish_gis_layers_telemetry();
    Ok(eval)
}

/// Update the bitemporal clock with an explicit scenario branch.
pub(crate) fn set_bitemporal_year_with_branch(
    year: f64,
    branch_slug: &str,
) -> Result<StratumEvaluation, String> {
    let branch = parse_scenario_branch(branch_slug)
        .ok_or_else(|| format!("Unknown scenario branch '{branch_slug}'"))?;
    let now_s = current_unix_s();
    let eval = GIS_LAYERS
        .with(|cell| cell.borrow_mut().set_bitemporal_year_with_branch(year, branch, now_s))?;
    publish_gis_layers_telemetry();
    Ok(eval)
}

/// Read the live telemetry JSON snapshot for all 9 layers and the bitemporal clock.
pub(crate) fn gis_layers_telemetry_snapshot() -> Value {
    GIS_LAYERS.with(|cell| cell.borrow().telemetry_json())
}

/// Hydrate the runtime catalog from same-origin N3 text (zero Rust recompile).
pub(crate) fn hydrate_gis_layers_from_n3(n3_text: &str) -> Result<usize, String> {
    let n = GIS_LAYERS.with(|cell| cell.borrow_mut().hydrate_from_n3(n3_text))?;
    publish_gis_layers_telemetry();
    Ok(n)
}

/// Hydrate the runtime catalog from same-origin `yaml-ld-q42/v2` bytes.
pub(crate) fn hydrate_gis_layers_from_yaml(raw: &[u8]) -> Result<usize, String> {
    let n = GIS_LAYERS.with(|cell| cell.borrow_mut().hydrate_from_yaml(raw))?;
    publish_gis_layers_telemetry();
    Ok(n)
}

/// Authorize a candidate URL against both layer enablement and the default-deny consent gate.
pub(crate) fn authorize_gis_layer_request(layer_id: &str, url: &str) -> Result<(), String> {
    let res = GIS_LAYERS.with(|cell| cell.borrow_mut().authorize_layer_url(layer_id, url));
    publish_gis_layers_telemetry();
    res
}

/// Revoke all external GIS consent grants and disable all 9 layers fail-closed.
pub(crate) fn revoke_all_gis_layer_consent() {
    GIS_LAYERS.with(|cell| cell.borrow_mut().revoke_all_consent());
    publish_gis_layers_telemetry();
}

/// Fetch and hydrate `/data/ewm/gis/geospatial-layers.n3` (fallback `.q42.yaml`) strictly same-origin.
#[cfg(target_arch = "wasm32")]
pub(crate) async fn load_gis_layers_catalog_from_same_origin(
) -> Result<usize, wasm_bindgen::JsValue> {
    if let Ok(raw) = crate::runtime::http_fetch::bytes(GIS_LAYERS_N3_URL, 256 * 1024).await {
        if let Ok(text) = core::str::from_utf8(&raw) {
            if let Ok(count) = hydrate_gis_layers_from_n3(text) {
                return Ok(count);
            }
        }
    }
    let raw_yaml = crate::runtime::http_fetch::bytes(GIS_LAYERS_YAML_URL, 256 * 1024).await?;
    hydrate_gis_layers_from_yaml(&raw_yaml).map_err(|e| wasm_bindgen::JsValue::from_str(&e))
}

#[cfg(target_arch = "wasm32")]
fn value_to_js(val: &Value) -> wasm_bindgen::JsValue {
    js_sys::JSON::parse(&val.to_string()).unwrap_or(wasm_bindgen::JsValue::NULL)
}

/// Publish live telemetry JSON onto `window.__webizenGisLayersTelemetry` (`wasm32`).
pub(crate) fn publish_gis_layers_telemetry() {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(win) = web_sys::window() {
            let snap = gis_layers_telemetry_snapshot();
            let _ = js_sys::Reflect::set(
                &win,
                &wasm_bindgen::JsValue::from_str("__webizenGisLayersTelemetry"),
                &value_to_js(&snap),
            );
        }
    }
}

/// Install `window.__webizenSetGisLayer`, `window.__webizenSetBitemporalYear`, and
/// `window.__webizenGetGisLayersTelemetry` idempotently on `wasm32` (no-op on native).
pub(crate) fn install_gis_layers_window_hooks() {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::{closure::Closure, JsValue};
        if GIS_HOOKS_INSTALLED.with(|c| c.get()) {
            return;
        }
        let Some(win) = web_sys::window() else {
            return;
        };
        GIS_HOOKS_INSTALLED.with(|c| c.set(true));

        let set_layer_cb = Closure::wrap(Box::new(
            |layer_id: String, enabled_js: JsValue, opt_in_js: JsValue| -> JsValue {
                let enabled = enabled_js.as_bool().unwrap_or(false);
                let allow_consent = opt_in_js.as_bool().unwrap_or(false);
                let out = match set_gis_layer_state(&layer_id, enabled, allow_consent) {
                    Ok(ok_json) => ok_json,
                    Err(err_msg) => json!({
                        "ok": false,
                        "error": err_msg,
                        "layer_id": layer_id,
                        "telemetry": gis_layers_telemetry_snapshot(),
                    }),
                };
                value_to_js(&out)
            },
        ) as Box<dyn FnMut(String, JsValue, JsValue) -> JsValue>);
        let _ = js_sys::Reflect::set(
            &win,
            &JsValue::from_str("__webizenSetGisLayer"),
            set_layer_cb.as_ref(),
        );
        set_layer_cb.forget();

        let set_year_cb =
            Closure::wrap(Box::new(|year: f64, branch_js: JsValue| -> JsValue {
                let res = match branch_js.as_string() {
                    Some(slug) if !slug.trim().is_empty() => {
                        set_bitemporal_year_with_branch(year, &slug)
                    }
                    _ => set_bitemporal_year(year),
                };
                let out = match res {
                    Ok(eval) => json!({
                        "ok": true,
                        "bitemporal": eval,
                        "telemetry": gis_layers_telemetry_snapshot(),
                    }),
                    Err(err_msg) => json!({
                        "ok": false,
                        "error": err_msg,
                        "telemetry": gis_layers_telemetry_snapshot(),
                    }),
                };
                value_to_js(&out)
            }) as Box<dyn FnMut(f64, JsValue) -> JsValue>);
        let _ = js_sys::Reflect::set(
            &win,
            &JsValue::from_str("__webizenSetBitemporalYear"),
            set_year_cb.as_ref(),
        );
        set_year_cb.forget();

        let get_tel_cb = Closure::wrap(Box::new(|| -> JsValue {
            value_to_js(&gis_layers_telemetry_snapshot())
        }) as Box<dyn FnMut() -> JsValue>);
        let _ = js_sys::Reflect::set(
            &win,
            &JsValue::from_str("__webizenGetGisLayersTelemetry"),
            get_tel_cb.as_ref(),
        );
        get_tel_cb.forget();

        publish_gis_layers_telemetry();
    }
}
