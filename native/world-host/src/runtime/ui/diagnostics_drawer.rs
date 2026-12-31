//! Diagnostics snapshot builder, console table logger, JSON copy/download, and `window.__webizenDebug` API.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::drawers::{active_top_drawer, is_top_drawer_open, set_active_top_drawer, toggle_top_drawer};
use super::state::{
    button, is_driving_now, read_js_f64, read_js_prop, read_js_string, read_js_u64,
    read_window_global, TopDrawer, HUD_UI,
};
use super::stats_drawer::{format_backend_label, format_tier_label, sync_stats_drawer};

fn build_diagnostics_snapshot() -> js_sys::Object {
    let snap = js_sys::Object::new();
    let set = |obj: &js_sys::Object, key: &str, val: &JsValue| {
        let _ = js_sys::Reflect::set(obj, &JsValue::from_str(key), val);
    };

    let ts = js_sys::Date::new_0().to_iso_string();
    set(&snap, "timestamp", &ts.into());

    let vp = js_sys::Object::new();
    if let Some(win) = web_sys::window() {
        let iw = win.inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
        let ih = win.inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
        set(&vp, "width", &JsValue::from_f64(iw));
        set(&vp, "height", &JsValue::from_f64(ih));
        set(&vp, "dpr", &JsValue::from_f64(win.device_pixel_ratio()));
        let nav = read_js_prop(&win.into(), "navigator");
        let ua = read_js_string(&nav, "userAgent").unwrap_or_default();
        set(&snap, "userAgent", &JsValue::from_str(&ua));
    }
    if let Some(canvas) = doc()
        .get_element_by_id("native-world")
        .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
    {
        set(&vp, "canvas_width", &JsValue::from_f64(canvas.width() as f64));
        set(&vp, "canvas_height", &JsValue::from_f64(canvas.height() as f64));
    }
    set(&snap, "viewport", &vp.into());

    let hud = js_sys::Object::new();
    set(
        &hud,
        "mode",
        &JsValue::from_str(super::super::locomotion::current_mode().as_str()),
    );
    set(&hud, "driving", &JsValue::from_bool(is_driving_now()));
    set(
        &hud,
        "clean_view",
        &JsValue::from_bool(HUD_UI.with(|h| h.borrow().clean_view)),
    );
    set(
        &hud,
        "rhizosphere_xray",
        &JsValue::from_bool(super::super::locomotion::rhizosphere_xray_active()),
    );
    set(
        &hud,
        "anatomy_xray",
        &JsValue::from_bool(super::super::locomotion::anatomy_xray_active()),
    );
    let active_drawer = match active_top_drawer() {
        Some(TopDrawer::Tour) => "tour",
        Some(TopDrawer::DashPhone) => "dash-phone",
        Some(TopDrawer::FieldGuide) => "field-guide",
        Some(TopDrawer::Stats) => "stats",
        Some(TopDrawer::Debug) => "debug",
        Some(TopDrawer::WorldPanel) => "world-panel",
        None => "none",
    };
    set(&hud, "active_drawer", &JsValue::from_str(active_drawer));
    set(&snap, "hud", &hud.into());

    for (field, global_key) in [
        ("nativeInit", "__webizenNativeInit"),
        ("nativeUpload", "__webizenNativeUpload"),
        ("frameStats", "__webizenFrameStats"),
        ("ewmState", "__webizenEwmState"),
        ("streamStats", "__webizenStreamStats"),
        ("vehicleState", "__webizenVehicleState"),
        ("catchmentStreamNote", "__webizenCatchmentStreamNote"),
        ("nativeWorld", "__webizenNativeWorld"),
    ] {
        let val = read_window_global(global_key);
        let null_val = JsValue::NULL;
        set(&snap, field, if val.is_undefined() { &null_val } else { &val });
    }

    snap
}

fn call_console_method(name: &str, arg: Option<&JsValue>) {
    let Some(win) = web_sys::window() else {
        return;
    };
    let console = read_js_prop(&win.into(), "console");
    let func_val = read_js_prop(&console, name);
    if let Ok(func) = func_val.dyn_into::<js_sys::Function>() {
        let _ = match arg {
            Some(a) => func.call1(&console, a),
            None => func.call0(&console),
        };
    }
}

pub(super) fn log_diagnostics_to_console() -> JsValue {
    let snap = build_diagnostics_snapshot();
    let snap_js: JsValue = snap.clone().into();

    call_console_method(
        "groupCollapsed",
        Some(&JsValue::from_str("[Webizen Diagnostics]")),
    );
    call_console_method("log", Some(&snap_js));

    let table = js_sys::Object::new();
    let put_row = |section: &str, val: JsValue| {
        let _ = js_sys::Reflect::set(&table, &JsValue::from_str(section), &val);
    };
    let frame = read_window_global("__webizenFrameStats");
    let stream = read_window_global("__webizenStreamStats");
    let init = read_window_global("__webizenNativeInit");
    let ewm = read_window_global("__webizenEwmState");
    let make_row = |a: &str, b: &str| -> JsValue {
        let o = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&o, &JsValue::from_str("value"), &JsValue::from_str(a));
        let _ = js_sys::Reflect::set(&o, &JsValue::from_str("detail"), &JsValue::from_str(b));
        o.into()
    };
    put_row(
        "graphics",
        make_row(
            &format_backend_label(read_js_string(&init, "selected_backend").as_deref()),
            &format_tier_label(read_js_string(&init, "device_tier").as_deref()),
        ),
    );
    put_row(
        "frame_timing",
        make_row(
            &format!("{:.1} fps", read_js_f64(&frame, "fps").unwrap_or(0.0)),
            &format!(
                "avg {:.1}ms / p95 {:.1}ms / dropped {}",
                read_js_f64(&frame, "avg_ms").unwrap_or(0.0),
                read_js_f64(&frame, "p95_ms").unwrap_or(0.0),
                read_js_u64(&frame, "dropped").unwrap_or(0)
            ),
        ),
    );
    put_row(
        "streaming",
        make_row(
            &read_js_string(&stream, "phase")
                .or_else(|| read_js_string(&ewm, "phase"))
                .unwrap_or_else(|| "first-paint".to_string()),
            &format!(
                "resident {} (+{} / -{})",
                read_js_u64(&stream, "resident_assets").unwrap_or(0),
                read_js_u64(&stream, "streamed_in").unwrap_or(0),
                read_js_u64(&stream, "evicted").unwrap_or(0)
            ),
        ),
    );
    put_row(
        "biosphere",
        make_row(
            &format!(
                "{} species loaded",
                super::super::instruments::species::species_count_loaded()
            ),
            super::super::locomotion::current_mode().as_str(),
        ),
    );
    call_console_method("table", Some(&table.into()));
    call_console_method("groupEnd", None);

    let summary_preview = format!(
        "Logged [Webizen Diagnostics] to console.\nBackend: {} ({}) | FPS: {:.1} | Mode: {}",
        format_backend_label(read_js_string(&init, "selected_backend").as_deref()),
        format_tier_label(read_js_string(&init, "device_tier").as_deref()),
        read_js_f64(&frame, "fps").unwrap_or(0.0),
        super::super::locomotion::current_mode().as_str(),
    );
    text("native-debug-output", &summary_preview);
    snap_js
}

fn stringify_snapshot_pretty() -> String {
    let snap = build_diagnostics_snapshot();
    js_sys::JSON::stringify_with_replacer_and_space(
        &snap.into(),
        &JsValue::NULL,
        &JsValue::from_f64(2.0),
    )
    .ok()
    .map(String::from)
    .unwrap_or_else(|| "{}".to_string())
}

fn copy_diagnostics_json() {
    let json_text = stringify_snapshot_pretty();
    let Some(win) = web_sys::window() else {
        return;
    };
    let nav = read_js_prop(&win.clone().into(), "navigator");
    let clip = read_js_prop(&nav, "clipboard");
    let write_fn = read_js_prop(&clip, "writeText");
    if let Ok(func) = write_fn.dyn_into::<js_sys::Function>() {
        let _ = func.call1(&clip, &JsValue::from_str(&json_text));
        if let Some(btn) = doc().get_element_by_id("native-debug-copy") {
            btn.set_text_content(Some("Copied!"));
            let reset = Closure::<dyn FnMut()>::new(move || {
                if let Some(b) = doc().get_element_by_id("native-debug-copy") {
                    b.set_text_content(Some("Copy JSON"));
                }
            });
            let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(
                reset.as_ref().unchecked_ref(),
                1800,
            );
            reset.forget();
        }
        text(
            "native-debug-output",
            &format!(
                "Copied {} bytes of diagnostics JSON to clipboard.",
                json_text.len()
            ),
        );
    } else {
        text(
            "native-debug-output",
            "Clipboard API unavailable in this browser context; use Download JSON or Log to Console.",
        );
    }
}

fn download_diagnostics_json() -> Result<(), JsValue> {
    let json_text = stringify_snapshot_pretty();
    let raw_ts = String::from(js_sys::Date::new_0().to_iso_string());
    let safe_ts = raw_ts.replace(':', "-").replace('.', "-");
    let filename = format!("webizen-diagnostics-{safe_ts}.q42.yaml");
    let snapshot_val = serde_json::from_str::<serde_json::Value>(&json_text).ok();
    let yaml_text = snapshot_val
        .map(|snap| {
            serde_json::json!({
                "@context": {
                    "@vocab": "https://ns.civics.au/qualiadb/core#",
                    "qdb": "https://ns.civics.au/qualiadb/core#",
                    "webizen": "https://ns.civics.au/webizen/fiduciary#",
                    "xsd": "http://www.w3.org/2001/XMLSchema#"
                },
                "@id": format!("urn:qualia:diagnostics:{safe_ts}"),
                "@type": ["HypermediaDocument", "webizen:DiagnosticsSnapshot"],
                "captured_at": raw_ts,
                "snapshot": snap,
            })
        })
        .and_then(|v| webizen_cartridge::encode_yaml_value(&v).ok())
        .unwrap_or_else(|| json_text.clone());

    let yaml_len = yaml_text.len();
    let array = js_sys::Uint8Array::from(yaml_text.as_bytes());
    let parts = js_sys::Array::of1(&array);
    let options = web_sys::BlobPropertyBag::new();
    options.set_type(webizen_cartridge::YAML_LD_Q42_MEDIA_TYPE);
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options)?;
    let href = web_sys::Url::create_object_url_with_blob(&blob)?;
    let a = doc()
        .create_element("a")?
        .dyn_into::<web_sys::HtmlAnchorElement>()?;
    a.set_href(&href);
    a.set_download(&filename);
    a.click();
    let _ = web_sys::Url::revoke_object_url(&href);
    text(
        "native-debug-output",
        &format!("Downloaded {filename} ({yaml_len} bytes)."),
    );
    Ok(())
}

fn call_stream_hook(method_name: &str) -> JsValue {
    let hooks = read_window_global("__webizenStreamHooks");
    let func_val = read_js_prop(&hooks, method_name);
    if let Ok(func) = func_val.dyn_into::<js_sys::Function>() {
        match func.call0(&hooks) {
            Ok(res) => {
                let res_str = js_sys::JSON::stringify(&res)
                    .ok()
                    .map(String::from)
                    .unwrap_or_else(|| "ok".to_string());
                text(
                    "native-debug-output",
                    &format!("__webizenStreamHooks.{method_name}() -> {res_str}"),
                );
                if is_top_drawer_open(TopDrawer::Stats) {
                    sync_stats_drawer();
                }
                res
            }
            Err(e) => {
                let msg = e.as_string().unwrap_or_else(|| "hook error".to_string());
                text(
                    "native-debug-output",
                    &format!("__webizenStreamHooks.{method_name}() failed: {msg}"),
                );
                let out = js_sys::Object::new();
                let _ = js_sys::Reflect::set(&out, &JsValue::from_str("ok"), &JsValue::FALSE);
                let _ = js_sys::Reflect::set(
                    &out,
                    &JsValue::from_str("error"),
                    &JsValue::from_str(&msg),
                );
                out.into()
            }
        }
    } else {
        let msg = format!("window.__webizenStreamHooks.{method_name} is not registered yet.");
        text("native-debug-output", &msg);
        let out = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&out, &JsValue::from_str("available"), &JsValue::FALSE);
        let _ = js_sys::Reflect::set(&out, &JsValue::from_str("reason"), &JsValue::from_str(&msg));
        out.into()
    }
}

pub(super) fn install_debug_drawer() -> Result<(), JsValue> {
    let drawer = element("native-debug-drawer", "aside")?;
    drawer.set_attribute("role", "region")?;
    drawer.set_attribute("aria-label", "Diagnostics and Debug Tools")?;
    drawer.set_attribute("hidden", "")?;
    drawer.set_text_content(None);

    let head = doc().create_element("div")?;
    head.set_class_name("hud-drawer-head");
    let h2 = doc().create_element("h2")?;
    h2.set_text_content(Some("Diagnostics & Debug"));
    head.append_child(&h2)?;

    let close_btn = button(&head, "Close")?;
    close_btn.set_id("native-debug-close");
    close_btn.set_class_name("native-pill hud-drawer-close");
    close_btn.set_attribute("aria-label", "Close diagnostics drawer (Escape)")?;
    event(close_btn.unchecked_ref(), "click", move |_| {
        set_active_top_drawer(None, true);
    })?;
    drawer.append_child(&head)?;

    let actions = doc().create_element("div")?;
    actions.set_class_name("debug-actions-grid");
    actions.set_attribute("role", "group")?;
    actions.set_attribute("aria-label", "Diagnostics actions")?;

    let log_btn = button(&actions, "Log to Console")?;
    log_btn.set_id("native-debug-log");
    log_btn.set_class_name("native-pill debug-action-btn");
    event(log_btn.unchecked_ref(), "click", move |_| {
        let _ = log_diagnostics_to_console();
    })?;

    let copy_btn = button(&actions, "Copy JSON")?;
    copy_btn.set_id("native-debug-copy");
    copy_btn.set_class_name("native-pill debug-action-btn");
    event(copy_btn.unchecked_ref(), "click", move |_| {
        copy_diagnostics_json();
    })?;

    let dl_btn = button(&actions, "Download JSON")?;
    dl_btn.set_id("native-debug-download");
    dl_btn.set_class_name("native-pill debug-action-btn");
    event(dl_btn.unchecked_ref(), "click", move |_| {
        if let Err(e) = download_diagnostics_json() {
            show_error(e);
        }
    })?;

    let tick_btn = button(&actions, "Force Stream Tick")?;
    tick_btn.set_id("native-debug-stream-tick");
    tick_btn.set_class_name("native-pill debug-action-btn");
    event(tick_btn.unchecked_ref(), "click", move |_| {
        let _ = call_stream_hook("forceTick");
    })?;

    let evict_btn = button(&actions, "Test LRU Evict")?;
    evict_btn.set_id("native-debug-evict-lru");
    evict_btn.set_class_name("native-pill debug-action-btn");
    event(evict_btn.unchecked_ref(), "click", move |_| {
        let _ = call_stream_hook("evictLru");
    })?;

    drawer.append_child(&actions)?;

    let out = doc().create_element("pre")?;
    out.set_id("native-debug-output");
    out.set_text_content(Some("window.__webizenDebug ready: snapshot(), log(), forceStreamTick(), evictLru(), toggleStats(), toggleDebug()."));
    drawer.append_child(&out)?;

    Ok(())
}

pub(super) fn install_window_debug_api() -> Result<(), JsValue> {
    let Some(win) = web_sys::window() else {
        return Ok(());
    };
    let api = js_sys::Object::new();

    let attach_fn = |name: &str, closure: Closure<dyn FnMut() -> JsValue>| -> Result<(), JsValue> {
        js_sys::Reflect::set(&api, &JsValue::from_str(name), closure.as_ref().unchecked_ref())?;
        closure.forget();
        Ok(())
    };

    attach_fn(
        "snapshot",
        Closure::new(move || build_diagnostics_snapshot().into()),
    )?;
    attach_fn("log", Closure::new(move || log_diagnostics_to_console()))?;
    attach_fn(
        "forceStreamTick",
        Closure::new(move || call_stream_hook("forceTick")),
    )?;
    attach_fn(
        "evictLru",
        Closure::new(move || call_stream_hook("evictLru")),
    )?;
    attach_fn(
        "toggleStats",
        Closure::new(move || JsValue::from_bool(toggle_top_drawer(TopDrawer::Stats))),
    )?;
    attach_fn(
        "toggleDebug",
        Closure::new(move || JsValue::from_bool(toggle_top_drawer(TopDrawer::Debug))),
    )?;

    js_sys::Reflect::set(&win, &JsValue::from_str("__webizenDebug"), &api)?;
    Ok(())
}
