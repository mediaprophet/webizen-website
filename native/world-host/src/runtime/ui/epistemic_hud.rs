// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Epistemic placement filter HUD popover and read-only `webizen.audit-telemetry/v1` DOM contract.

use super::super::*;
use super::events_sky::current_altitude_m;
use super::state::button;
use serde_json::{json, Value};

pub(super) const WEBIZEN_ENV_VERSION: &str = "0.0.41.8";
pub(super) const AUDIT_TELEMETRY_SCRIPT_ID: &str = "webizen-audit-telemetry";
pub(super) const AUDIT_TELEMETRY_SCHEMA: &str = "webizen.audit-telemetry/v1";
pub(super) const HELIOCENTRIC_TO_GALACTIC_M: f64 = 1.0e16;

const EPISTEMIC_LAYERS: [(&str, &str); 5] = [
    ("empirical", "Empirical (Measured)"),
    ("model_estimate", "Model Estimate"),
    ("hypothesis", "Hypothesis"),
    ("counterfactual", "Counterfactual"),
    ("fictional", "Fictional (Segregated)"),
];

#[cfg(feature = "qualia-runtime")]
fn current_epistemic_telemetry() -> Value {
    let (year, branch) = super::super::plenum_world::with_live_plenum_world(|p| {
        (p.clock.valid_year, p.clock.scenario_branch)
    });
    super::super::epistemic_grid::epistemic_placement_telemetry_json(year, branch)
}

#[cfg(not(feature = "qualia-runtime"))]
fn current_epistemic_telemetry() -> Value {
    json!({
        "total_registered": 0,
        "visible_count": 0,
        "wgs84_anchored_count": 0,
        "policy": {
            "empirical": true,
            "model_estimate": true,
            "hypothesis": true,
            "counterfactual": true,
            "fictional": false
        },
        "active_year": 2026.0,
        "active_branch": "EmpiricalBaseline"
    })
}

fn publish_epistemic_global(tel: &Value) {
    #[cfg(target_arch = "wasm32")]
    if let Some(win) = web_sys::window() {
        if let Ok(js) = js_sys::JSON::parse(&tel.to_string()) {
            let _ = js_sys::Reflect::set(&win, &JsValue::from_str("__webizenEpistemicState"), &js);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = tel;
}

pub(super) fn build_audit_telemetry_json(
    selected_backend: &str,
    adapter_name: &str,
    vendor: &str,
    is_software_fallback: bool,
    cross_origin_isolated: bool,
    avg_ms: f64,
    p95_ms: f64,
    max_ms: f64,
    sample_count: u64,
    meshes_uploaded: u64,
    placements_submitted: u64,
    physics_substeps: u64,
    camera_position: [f64; 3],
    ocs_regime: &str,
    altitude_m: f64,
    epistemic_tel: Value,
) -> Value {
    let safe_avg = if avg_ms.is_finite() && avg_ms > 0.0 {
        avg_ms
    } else {
        16.67
    };
    let safe_p95 = if p95_ms.is_finite() && p95_ms > 0.0 {
        p95_ms
    } else {
        safe_avg
    };
    let safe_max = if max_ms.is_finite() && max_ms > 0.0 {
        max_ms
    } else {
        safe_p95
    };
    let fps_avg = 1000.0 / safe_avg;
    let fps_min = 1000.0 / safe_max;
    json!({
        "schema": AUDIT_TELEMETRY_SCHEMA,
        "gpu": {
            "requested_backend": "webgpu",
            "selected_backend": selected_backend,
            "adapter_name": adapter_name,
            "vendor": vendor,
            "is_software_fallback": is_software_fallback,
            "cross_origin_isolated": cross_origin_isolated,
        },
        "frames": {
            "sample_count": sample_count.max(1),
            "avg_ms": safe_avg,
            "p95_ms": safe_p95,
            "p99_ms": safe_max,
            "max_ms": safe_max,
            "fps_avg": fps_avg,
            "fps_min": fps_min,
        },
        "scene": {
            "meshes_uploaded": meshes_uploaded,
            "placements_submitted": placements_submitted,
            "physics_substeps": physics_substeps,
            "cpu_skinning_fallback": false,
            "cpu_uploaded_vertices": 0,
            "lru_evictions": 0,
            "initial_pull_ratio": 1.0,
            "merkle_verified_chunks": 0,
            "quarantined_peers": 0,
        },
        "camera_position": [
            if camera_position[0].is_finite() { camera_position[0] } else { 0.0 },
            if camera_position[1].is_finite() { camera_position[1] } else { 0.0 },
            if camera_position[2].is_finite() { camera_position[2] } else { 0.0 },
        ],
        "extra": {
            "version": WEBIZEN_ENV_VERSION,
            "ocs_regime": ocs_regime,
            "altitude_m": if altitude_m.is_finite() { altitude_m } else { 0.0 },
            "heliocentric_to_galactic_m": HELIOCENTRIC_TO_GALACTIC_M,
            "texture_encoding_pipeline": "emf->rgba8",
            "emf_rgba_conversions": super::super::textures::emf_rgba_conversions_count(),
            "epistemic_placement": epistemic_tel,
        }
    })
}

fn format_summary(tel: &Value) -> String {
    let total = tel["total_registered"].as_u64().unwrap_or(0);
    let visible = tel["visible_count"].as_u64().unwrap_or(0);
    let wgs84 = tel["wgs84_anchored_count"].as_u64().unwrap_or(0);
    let year = tel["active_year"].as_f64().unwrap_or(2026.0);
    let branch = tel["active_branch"]
        .as_str()
        .unwrap_or("EmpiricalBaseline");
    format!("Registered {total} · Visible {visible} · WGS84 {wgs84} · {branch} · {year:.0}")
}

fn sync_epistemic_dom_with(tel: &Value) {
    let d = doc();
    let policy = &tel["policy"];
    let fictional_on = policy["fictional"].as_bool().unwrap_or(false);
    if let Some(toggle) = d.get_element_by_id("native-epistemic-toggle") {
        let _ = toggle.set_attribute(
            "data-epistemic-fictional",
            if fictional_on { "true" } else { "false" },
        );
    }
    if let Some(summary) = d.get_element_by_id("native-epistemic-summary") {
        summary.set_text_content(Some(&format_summary(tel)));
    }
    for (key, _) in EPISTEMIC_LAYERS {
        let id = format!("native-epistemic-layer-{key}");
        if let Some(btn) = d.get_element_by_id(&id) {
            let on = policy[key].as_bool().unwrap_or(key != "fictional");
            let _ = btn.set_attribute("aria-pressed", if on { "true" } else { "false" });
            let _ = btn.set_attribute(
                "style",
                if on {
                    "display:flex;align-items:center;justify-content:space-between;width:100%;padding:6px 10px;\
                     border-radius:8px;cursor:pointer;font-size:11.5px;font-weight:600;\
                     background:rgba(72,188,158,0.22);color:#e9fbf5;border:1px solid rgba(114,224,194,0.48);"
                } else {
                    "display:flex;align-items:center;justify-content:space-between;width:100%;padding:6px 10px;\
                     border-radius:8px;cursor:pointer;font-size:11.5px;font-weight:500;\
                     background:rgba(255,255,255,0.05);color:#9eb5ae;border:1px solid rgba(180,220,210,0.18);"
                },
            );
        }
    }
}

pub(super) fn sync_epistemic_hud_dom() {
    let tel = current_epistemic_telemetry();
    sync_epistemic_dom_with(&tel);
}

fn write_audit_telemetry_script(payload: &Value) {
    let d = doc();
    let json_text = payload.to_string();
    if let Some(el) = d.get_element_by_id(AUDIT_TELEMETRY_SCRIPT_ID) {
        el.set_text_content(Some(&json_text));
        return;
    }
    let Ok(script) = d.create_element("script") else {
        return;
    };
    script.set_id(AUDIT_TELEMETRY_SCRIPT_ID);
    let _ = script.set_attribute("type", "application/json");
    script.set_text_content(Some(&json_text));
    if let Some(body) = d.body() {
        let _ = body.append_child(&script);
    } else if let Some(root) = d.document_element() {
        let _ = root.append_child(&script);
    }
}

pub(super) fn sync_audit_telemetry_dom(state: &Shared) {
    let tel = current_epistemic_telemetry();
    sync_epistemic_dom_with(&tel);

    let (
        selected_backend,
        adapter_name,
        vendor,
        is_sw,
        avg_ms,
        p95_ms,
        sample_count,
        meshes_uploaded,
        placements_submitted,
        physics_substeps,
        camera_position,
        ocs_regime,
        altitude_m,
    ) = match state.try_borrow() {
        Ok(w) => {
            let backend = w
                .receipt
                .get("backend")
                .and_then(Value::as_str)
                .or_else(|| w.receipt.pointer("/gpu/backend").and_then(Value::as_str))
                .unwrap_or("webgl2")
                .to_string();
            let adapter = w
                .receipt
                .get("adapter")
                .and_then(Value::as_str)
                .or_else(|| w.receipt.pointer("/gpu/adapter").and_then(Value::as_str))
                .unwrap_or("unknown")
                .to_string();
            let vendor = w
                .receipt
                .pointer("/gpu/vendor")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string();
            let is_sw = w
                .receipt
                .pointer("/gpu/is_software_fallback")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let avg = w
                .receipt
                .pointer("/frame_timing/raf_interval_ms/p50")
                .and_then(Value::as_f64)
                .unwrap_or(16.67);
            let p95 = w
                .receipt
                .pointer("/frame_timing/raf_interval_ms/p95")
                .and_then(Value::as_f64)
                .unwrap_or(avg);
            let samples = w
                .receipt
                .pointer("/frame_timing/sample_count")
                .and_then(Value::as_u64)
                .unwrap_or(1);
            let meshes = w.scene.assets.len() as u64;
            let placements = w
                .receipt
                .pointer("/instances/placements_submitted")
                .or_else(|| w.receipt.get("placements_submitted"))
                .and_then(Value::as_u64)
                .unwrap_or(meshes);
            let phys = w
                .receipt
                .pointer("/physics/substeps")
                .and_then(Value::as_u64)
                .unwrap_or(w.frames);
            let cam = [
                w.camera.target[0] as f64,
                w.camera.target[1] as f64,
                w.camera.target[2] as f64,
            ];
            let reg = super::super::locomotion::current_regime()
                .as_str()
                .to_string();
            let alt = current_altitude_m(&w);
            (backend, adapter, vendor, is_sw, avg, p95, samples, meshes, placements, phys, cam, reg, alt)
        }
        Err(_) => (
            "webgl2".to_string(),
            "unknown".to_string(),
            "unknown".to_string(),
            false,
            16.67,
            16.67,
            1,
            0,
            0,
            0,
            [0.0, 0.0, 0.0],
            "LocalEnu".to_string(),
            0.0,
        ),
    };

    let coi = web_sys::window()
        .and_then(|win| js_sys::Reflect::get(&win, &JsValue::from_str("crossOriginIsolated")).ok())
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let payload = build_audit_telemetry_json(
        &selected_backend,
        &adapter_name,
        &vendor,
        is_sw,
        coi,
        avg_ms,
        p95_ms,
        p95_ms,
        sample_count,
        meshes_uploaded,
        placements_submitted,
        physics_substeps,
        camera_position,
        &ocs_regime,
        altitude_m,
        tel,
    );
    write_audit_telemetry_script(&payload);
}

#[cfg(feature = "qualia-runtime")]
fn toggle_epistemic_layer(layer: &str, state: &Shared) {
    let mut policy = super::super::epistemic_grid::active_epistemic_policy();
    match layer {
        "empirical" => policy.empirical = !policy.empirical,
        "model_estimate" => policy.model_estimate = !policy.model_estimate,
        "hypothesis" => policy.hypothesis = !policy.hypothesis,
        "counterfactual" => policy.counterfactual = !policy.counterfactual,
        "fictional" => policy.fictional = !policy.fictional,
        _ => return,
    }
    super::super::epistemic_grid::set_epistemic_policy(policy);
    super::super::instances::invalidate_fast_pack_cache();
    super::super::stream::request_coalesced_force_tick();
    let tel = current_epistemic_telemetry();
    publish_epistemic_global(&tel);
    sync_epistemic_dom_with(&tel);
    sync_audit_telemetry_dom(state);
}

#[cfg(not(feature = "qualia-runtime"))]
fn toggle_epistemic_layer(_layer: &str, state: &Shared) {
    sync_audit_telemetry_dom(state);
}

pub(super) fn install_epistemic_hud(dock: &Element, state: &Shared) -> Result<(), JsValue> {
    let d = doc();
    let toggle_btn = button(dock, "Epistemic")?;
    toggle_btn.set_id("native-epistemic-toggle");
    toggle_btn.set_class_name("native-pill");
    toggle_btn.set_attribute("aria-controls", "native-epistemic-popover")?;
    toggle_btn.set_attribute("aria-expanded", "false")?;
    toggle_btn.set_attribute("aria-pressed", "false")?;
    toggle_btn.set_attribute("data-epistemic-fictional", "false")?;
    toggle_btn.set_attribute(
        "title",
        "Epistemic placement layers (Empirical / Model / Hypothesis / Counterfactual / Segregated Fiction)",
    )?;

    let popover = if let Some(existing) = d.get_element_by_id("native-epistemic-popover") {
        existing.set_text_content(None);
        existing
    } else {
        let el = d.create_element("section")?;
        el.set_id("native-epistemic-popover");
        if let Some(body) = d.body() {
            body.append_child(&el)?;
        }
        el
    };
    popover.set_attribute("role", "region")?;
    popover.set_attribute("aria-label", "Epistemic placement filter")?;
    popover.set_attribute("hidden", "")?;
    popover.set_attribute(
        "style",
        "position:fixed;top:98px;right:14px;z-index:60;width:270px;padding:10px 12px;\
         border-radius:12px;background:rgba(10,20,24,0.92);backdrop-filter:blur(12px);\
         border:1px solid rgba(132,220,196,0.28);box-shadow:0 12px 32px rgba(0,0,0,0.45);\
         color:#e9fbf5;font-family:system-ui,-apple-system,sans-serif;",
    )?;

    let head = d.create_element("div")?;
    head.set_attribute(
        "style",
        "display:flex;align-items:center;justify-content:space-between;gap:6px;\
         padding-bottom:6px;margin-bottom:6px;border-bottom:1px solid rgba(180,220,210,0.16);",
    )?;
    let title = d.create_element("strong")?;
    title.set_attribute("style", "font-size:12px;letter-spacing:0.02em;color:#f0fbf7;")?;
    title.set_text_content(Some("Epistemic Placement Filter"));
    head.append_child(&title)?;

    let close_btn = button(&head, "✕")?;
    close_btn.set_id("native-epistemic-close");
    close_btn.set_attribute("aria-label", "Close Epistemic Placement Filter")?;
    close_btn.set_attribute(
        "style",
        "width:22px;height:22px;padding:0;border-radius:999px;cursor:pointer;\
         border:1px solid rgba(180,220,210,0.24);background:rgba(255,255,255,0.06);\
         color:#d8ece6;font-size:10.5px;line-height:1;",
    )?;
    popover.append_child(&head)?;

    let summary = d.create_element("p")?;
    summary.set_id("native-epistemic-summary");
    summary.set_attribute(
        "style",
        "margin:0 0 8px;font-size:10.5px;line-height:1.35;color:rgba(195,228,218,0.86);",
    )?;
    popover.append_child(&summary)?;

    let list = d.create_element("div")?;
    list.set_attribute("style", "display:flex;flex-direction:column;gap:5px;")?;
    for (key, label) in EPISTEMIC_LAYERS {
        let btn = button(&list, label)?;
        btn.set_id(&format!("native-epistemic-layer-{key}"));
        btn.set_attribute("data-epistemic-layer", key)?;
        btn.set_attribute("aria-pressed", if key == "fictional" { "false" } else { "true" })?;
        let s_layer = state.clone();
        event(btn.unchecked_ref(), "click", move |_| {
            toggle_epistemic_layer(key, &s_layer);
        })?;
    }
    popover.append_child(&list)?;

    event(toggle_btn.unchecked_ref(), "click", move |_| {
        let d = doc();
        let Some(pop) = d.get_element_by_id("native-epistemic-popover") else {
            return;
        };
        let open_now = pop.has_attribute("hidden");
        if open_now {
            let _ = pop.remove_attribute("hidden");
            sync_epistemic_hud_dom();
        } else {
            let _ = pop.set_attribute("hidden", "");
        }
        if let Some(btn) = d.get_element_by_id("native-epistemic-toggle") {
            let _ = btn.set_attribute("aria-expanded", if open_now { "true" } else { "false" });
            let _ = btn.set_attribute("aria-pressed", if open_now { "true" } else { "false" });
        }
    })?;

    event(close_btn.unchecked_ref(), "click", move |_| {
        let d = doc();
        if let Some(pop) = d.get_element_by_id("native-epistemic-popover") {
            let _ = pop.set_attribute("hidden", "");
        }
        if let Some(btn) = d.get_element_by_id("native-epistemic-toggle") {
            let _ = btn.set_attribute("aria-expanded", "false");
            let _ = btn.set_attribute("aria-pressed", "false");
        }
    })?;

    sync_audit_telemetry_dom(state);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audit_telemetry_json_matches_v1_contract_and_segregates_fiction() {
        let epi = current_epistemic_telemetry();
        let val = build_audit_telemetry_json(
            "webgl2",
            "Test GPU",
            "Test Vendor",
            false,
            false,
            16.0,
            20.0,
            24.0,
            12,
            5,
            42,
            10,
            [1.0, 2.0, 3.0],
            "LocalEnu",
            7.5,
            epi,
        );
        assert_eq!(val["schema"], "webizen.audit-telemetry/v1");
        assert_eq!(val["extra"]["version"], "0.0.41.8");
        assert_eq!(val["extra"]["heliocentric_to_galactic_m"], 1.0e16);
        assert_eq!(val["extra"]["epistemic_placement"]["policy"]["fictional"], false);
        assert_eq!(val["scene"]["placements_submitted"], 42);
        assert_eq!(val["scene"]["meshes_uploaded"], 5);
        assert_eq!(val["camera_position"], json!([1.0, 2.0, 3.0]));
    }
}
