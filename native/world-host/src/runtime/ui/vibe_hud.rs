// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! VibeScript v0.02 live HUD stylesheet and layout projection boundary
//! (`PoetSnapshot` -> `ui.stylesheet` + `ui.patch_batch` DOM boundary, REQ-CORE-07 / ENF-13).
//! Sources are loaded dynamically at runtime from `/world/hud-layout.vibe` and
//! `/world/hud-style.vibe` (no compile-time string baking).

use serde_json::{json, Value};
#[cfg(target_arch = "wasm32")]
use std::cell::{Cell, RefCell};

#[cfg(target_arch = "wasm32")]
const HUD_LAYOUT_VIBE_URL: &str = "/world/hud-layout.vibe";
#[cfg(target_arch = "wasm32")]
const HUD_STYLE_VIBE_URL: &str = "/world/hud-style.vibe";
#[cfg(target_arch = "wasm32")]
const VIBE_STYLE_ID: &str = "webizen-vibe-stylesheet";

const ALLOWED_TARGETS: &[&str] = &[
    "native-explore-dock",
    "webizen-explorer-bar",
    "native-compass-scale",
    "native-minimap",
    "native-asset-pill",
    "native-mode-bar",
    "native-world-status",
    "native-context-prompt",
    "native-proof-lab",
    "native-tour-drawer",
    "native-field-guide-drawer",
    "native-stats-drawer",
    "native-debug-drawer",
    "native-anatomy-drawer",
    "native-atlas-drawer",
    "native-world-ui",
    "webizen-explorer-drawer",
    "webizen-civics-inspector",
    "native-dash-phone",
    "native-asset-drawer",
    "native-play-toolbox",
    "history-epoch-bar",
    "history-story-drawer",
    "history-clock-minimized",
    "native-vehicle-cluster",
    "native-fly-controls",
    "native-drive-touch",
    "native-touch-joystick",
    "star-taxi-hud",
];

const ALLOWED_PROPS: &[&str] = &[
    "top",
    "left",
    "right",
    "bottom",
    "width",
    "max-width",
    "max-height",
    "display",
    "flex-wrap",
    "overflow",
    "overflow-x",
    "justify-content",
    "transform",
    "box-sizing",
    "text-align",
    "line-height",
    "-webkit-line-clamp",
];

const PX_PROPS: &[&str] = &[
    "top",
    "left",
    "right",
    "bottom",
    "width",
    "max-width",
    "max-height",
];

#[cfg(target_arch = "wasm32")]
thread_local! {
    static ACTIVE_HUD_VIBE: RefCell<String> = const { RefCell::new(String::new()) };
    static ACTIVE_STYLE_VIBE: RefCell<String> = const { RefCell::new(String::new()) };
    static LAST_LAYOUT_SIG: RefCell<String> = const { RefCell::new(String::new()) };
    static LAST_STYLE_SIG: RefCell<String> = const { RefCell::new(String::new()) };
    static LAST_STYLE_RULES: Cell<usize> = const { Cell::new(0) };
    static FORCE_REFRESH: Cell<bool> = const { Cell::new(false) };
    static LIVE_FETCH_STARTED: Cell<bool> = const { Cell::new(false) };
}

/// Request a forced re-evaluation of `hud-style.vibe` and `hud-layout.vibe` on the next HUD sync.
#[cfg(target_arch = "wasm32")]
pub(crate) fn request_vibe_hud_refresh() {
    LAST_LAYOUT_SIG.with(|s| s.borrow_mut().clear());
    LAST_STYLE_SIG.with(|s| s.borrow_mut().clear());
    FORCE_REFRESH.with(|f| f.set(true));
}

pub(crate) fn format_patch_value(prop: &str, val: &Value) -> Option<String> {
    let raw = match val {
        Value::String(s) => s.clone(),
        Value::Number(n) => {
            let f = n.as_f64()?;
            if !f.is_finite() {
                return None;
            }
            if PX_PROPS.contains(&prop) {
                format!("{:.0}px", f.max(0.0).round())
            } else {
                format!("{f}")
            }
        }
        _ => return None,
    };
    crate::runtime::vibe_theme::is_safe_css_token(&raw).then_some(raw)
}

pub(crate) fn evaluate_hud_layout_vibe(
    host: &mut qualia_core_db::vibe_host::PoetSnapshot,
    source: &str,
    ctx: &Value,
) -> Result<Value, String> {
    let out = crate::policy::evaluate(host, source, "hud_layout", std::slice::from_ref(ctx))?;
    if out.get("op").and_then(Value::as_str) != Some("ui.patch_batch") {
        return Err("hud_layout must return ui.patch_batch(...)".into());
    }
    Ok(out)
}

pub(crate) fn evaluate_hud_style_vibe(
    host: &mut qualia_core_db::vibe_host::PoetSnapshot,
    source: &str,
    ctx: &Value,
) -> Result<Value, String> {
    let out = crate::policy::evaluate(host, source, "hud_stylesheet", std::slice::from_ref(ctx))?;
    if out.get("kind").and_then(Value::as_str) != Some("ui.stylesheet") {
        return Err("hud_stylesheet must return ui.stylesheet(...)".into());
    }
    Ok(out)
}

#[cfg(target_arch = "wasm32")]
pub(super) fn ensure_live_hud_vibe_loaded(state: super::super::Shared) {
    let first = LIVE_FETCH_STARTED.with(|f| {
        if f.get() { false } else { f.set(true); true }
    });
    if !first {
        return;
    }
    wasm_bindgen_futures::spawn_local(async move {
        let style_slot: std::rc::Rc<std::cell::RefCell<Option<String>>> = Default::default();
        let layout_slot: std::rc::Rc<std::cell::RefCell<Option<String>>> = Default::default();
        let promises = js_sys::Array::new();
        {
            let slot = style_slot.clone();
            promises.push(&wasm_bindgen_futures::future_to_promise(async move {
                if let Ok(raw) = super::super::bytes(HUD_STYLE_VIBE_URL, 192 * 1024).await {
                    if let Ok(src) = String::from_utf8(raw) {
                        if src.contains("fn hud_stylesheet") {
                            *slot.borrow_mut() = Some(src);
                        }
                    }
                }
                Ok(wasm_bindgen::JsValue::UNDEFINED)
            }));
        }
        {
            let slot = layout_slot.clone();
            promises.push(&wasm_bindgen_futures::future_to_promise(async move {
                if let Ok(raw) = super::super::bytes(HUD_LAYOUT_VIBE_URL, 128 * 1024).await {
                    if let Ok(src) = String::from_utf8(raw) {
                        if src.contains("fn hud_layout") {
                            *slot.borrow_mut() = Some(src);
                        }
                    }
                }
                Ok(wasm_bindgen::JsValue::UNDEFINED)
            }));
        }
        let _ = wasm_bindgen_futures::JsFuture::from(js_sys::Promise::all(&promises)).await;
        let mut updated = false;
        if let Some(src) = style_slot.borrow_mut().take() {
            ACTIVE_STYLE_VIBE.with(|s| *s.borrow_mut() = src);
            updated = true;
        }
        if let Some(src) = layout_slot.borrow_mut().take() {
            ACTIVE_HUD_VIBE.with(|s| *s.borrow_mut() = src);
            updated = true;
        }
        if updated {
            request_vibe_hud_refresh();
            sync_vibe_hud_layout(&state, true);
        }
    });
}

#[cfg(target_arch = "wasm32")]
fn el_rect_wh(id: &str) -> (f64, f64, bool) {
    let Some(el) = super::super::doc().get_element_by_id(id) else {
        return (0.0, 0.0, false);
    };
    if el.has_attribute("hidden") {
        return (0.0, 0.0, false);
    }
    let r = el.get_bounding_client_rect();
    let w = r.width();
    let h = r.height();
    (w.max(0.0), h.max(0.0), w >= 2.0 && h >= 2.0)
}

#[cfg(target_arch = "wasm32")]
fn header_height() -> f64 {
    super::super::doc()
        .query_selector("body > header")
        .ok()
        .flatten()
        .map(|el| el.get_bounding_client_rect().height().max(36.0))
        .unwrap_or(46.0)
}

#[cfg(target_arch = "wasm32")]
fn prefers_reduced_motion() -> bool {
    web_sys::window()
        .and_then(|w| w.match_media("(prefers-reduced-motion: reduce)").ok().flatten())
        .map(|mq| mq.matches())
        .unwrap_or(false)
}

#[cfg(target_arch = "wasm32")]
fn measure_ctx(clean_view: bool, diag: bool, drive_mode: bool) -> (Value, String, String) {
    let d = super::super::doc();
    let (vw, vh) = web_sys::window()
        .map(|w| {
            let iw = w.inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(1440.0);
            let ih = w.inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(900.0);
            (iw.max(240.0), ih.max(240.0))
        })
        .unwrap_or((1440.0, 900.0));
    let root = d.document_element();
    let root_attr = |k: &str| root.as_ref().and_then(|r| r.get_attribute(k));
    let root_classes = root.as_ref().map(|r| r.class_name()).unwrap_or_default();
    let root_has_class = |cls: &str| root_classes.split_whitespace().any(|c| c == cls);
    let active_input = root_attr("data-active-input").unwrap_or_else(|| "mouse".into());
    let is_touch = active_input == "touch";
    let active_movement = root_has_class("mode-walk") || root_has_class("mode-fly") || drive_mode;
    let flying = root_has_class("mode-fly");
    let embed_mode = root_has_class("webizen-embed-mode");
    let reduced_motion = prefers_reduced_motion();
    let historical_realm = d
        .body()
        .and_then(|b| b.get_attribute("data-historical-realm"))
        .as_deref()
        == Some("1");
    let history_drawer_open = d
        .get_element_by_id("history-story-drawer")
        .map(|el| !el.has_attribute("hidden"))
        .unwrap_or(false);
    let star_taxi_minimized = d
        .get_element_by_id("star-taxi-hud")
        .and_then(|el| el.get_attribute("data-minimized"))
        .as_deref()
        == Some("true");
    let hh = header_height();
    let (dw, dh, _) = el_rect_wh("native-explore-dock");
    let (ew, eh, _) = el_rect_wh("webizen-explorer-bar");
    let (cw, ch, _) = el_rect_wh("native-compass-scale");
    let (_, mh, _) = el_rect_wh("native-mode-bar");
    let (sw, sh, s_vis) = el_rect_wh("native-world-status");
    let (pw, ph, p_open) = el_rect_wh("native-context-prompt");
    let ctx = json!({
        "vw": vw,
        "vh": vh,
        "safe_bottom": 0.0,
        "header_h": hh,
        "dock_w": dw,
        "dock_h": if dh > 0.0 { dh } else { 34.0 },
        "explorer_w": ew,
        "explorer_h": if eh > 0.0 { eh } else { 34.0 },
        "compass_w": cw,
        "compass_h": if ch > 0.0 { ch } else { 30.0 },
        "mode_bar_h": if mh > 0.0 { mh } else { 38.0 },
        "status_w": if sw > 0.0 { sw } else { vw - 24.0 },
        "status_h": sh,
        "status_visible": s_vis,
        "prompt_w": if pw > 0.0 { pw } else { 240.0 },
        "prompt_h": if ph > 0.0 { ph } else { 44.0 },
        "prompt_open": p_open,
        "clean_view": clean_view,
        "diag": diag,
        "drive_mode": drive_mode,
        "active_input": active_input,
        "is_touch": is_touch,
        "active_movement": active_movement,
        "flying": flying,
        "embed_mode": embed_mode,
        "reduced_motion": reduced_motion,
        "historical_realm": historical_realm,
        "history_drawer_open": history_drawer_open,
        "star_taxi_minimized": star_taxi_minimized,
    });
    let bp_bucket = if vw <= 960.0 && vh <= 500.0 {
        "land"
    } else if vw <= 820.0 {
        "mob"
    } else if vw <= 860.0 {
        "atlas1"
    } else if vw <= 1120.0 {
        "mid"
    } else if vw <= 1600.0 {
        "cmp"
    } else {
        "wide"
    };
    let style_sig = format!(
        "{bp_bucket}|t{}|rm{}|cv{}|em{}|dg{}|hr{}",
        u8::from(is_touch),
        u8::from(reduced_motion),
        u8::from(clean_view),
        u8::from(embed_mode),
        u8::from(diag),
        u8::from(historical_realm),
    );
    let layout_sig = format!(
        "{:.0}x{:.0}|h{:.0}|d{:.0}|e{:.0}|c{:.0}|m{:.0}|s{:.0}:{:.0}:{}|p{:.0}:{:.0}:{}|am{}|fl{}|hd{}|tm{}|{style_sig}",
        vw, vh, hh, dh, eh, ch, mh, sw, sh, u8::from(s_vis), pw, ph, u8::from(p_open),
        u8::from(active_movement), u8::from(flying), u8::from(history_drawer_open), u8::from(star_taxi_minimized)
    );
    (ctx, style_sig, layout_sig)
}

#[cfg(target_arch = "wasm32")]
fn project_stylesheet(css_text: &str) -> bool {
    let d = super::super::doc();
    if let Some(existing) = d.get_element_by_id(VIBE_STYLE_ID) {
        existing.set_text_content(Some(css_text));
        return true;
    }
    let Ok(style) = d.create_element("style") else {
        return false;
    };
    style.set_id(VIBE_STYLE_ID);
    let _ = style.set_attribute("data-vibe-engine", "vibescript-0.2");
    style.set_text_content(Some(css_text));
    if let Some(head) = d.query_selector("head").ok().flatten() {
        head.append_child(&style).is_ok()
    } else if let Some(root) = d.document_element() {
        root.append_child(&style).is_ok()
    } else {
        false
    }
}

#[cfg(target_arch = "wasm32")]
fn apply_patch_batch(batch: &Value) -> usize {
    let Some(patches) = batch.get("patches").and_then(Value::as_array) else {
        return 0;
    };
    let d = super::super::doc();
    let mut applied = 0usize;
    for patch in patches {
        let Some(target_id) = patch.get("target_id").and_then(Value::as_str) else { continue };
        let Some(prop) = patch.get("property").and_then(Value::as_str) else { continue };
        if !ALLOWED_TARGETS.contains(&target_id) || !ALLOWED_PROPS.contains(&prop) {
            continue;
        }
        let Some(val_str) = patch.get("value").and_then(|v| format_patch_value(prop, v)) else {
            continue;
        };
        let Some(el) = d.get_element_by_id(target_id) else { continue };
        let effective_val = if prop == "display" && el.has_attribute("hidden") {
            "none"
        } else {
            val_str.as_str()
        };
        if let Ok(style) = js_sys::Reflect::get(el.as_ref(), &"style".into()) {
            if let Ok(set_prop) = js_sys::Reflect::get(&style, &"setProperty".into()) {
                if let Some(f) = wasm_bindgen::JsCast::dyn_ref::<js_sys::Function>(&set_prop) {
                    if f.call3(&style, &prop.into(), &effective_val.into(), &"important".into()).is_ok() {
                        applied += 1;
                    }
                }
            }
        }
    }
    applied
}

#[cfg(target_arch = "wasm32")]
pub(super) fn sync_vibe_hud_layout(state: &super::super::Shared, force_arg: bool) {
    let force = force_arg || FORCE_REFRESH.with(|f| f.replace(false));
    let clean_view = super::state::is_clean_view();
    let diag = super::super::recovery::diagnostics_requested();
    let drive_mode = super::super::play::is_vehicle_active();
    let (ctx, style_sig, layout_sig) = measure_ctx(clean_view, diag, drive_mode);
    let need_style = force || LAST_STYLE_SIG.with(|s| *s.borrow() != style_sig);
    let need_layout = force || need_style || LAST_LAYOUT_SIG.with(|s| *s.borrow() != layout_sig);
    if !need_style && !need_layout {
        return;
    }

    let mut tmp_host = qualia_core_db::vibe_host::PoetSnapshot::default();
    let mut style_rules = LAST_STYLE_RULES.with(Cell::get);
    if need_style {
        let style_src = ACTIVE_STYLE_VIBE.with(|s| s.borrow().clone());
        if !style_src.is_empty() {
            match evaluate_hud_style_vibe(&mut tmp_host, &style_src, &ctx) {
                Ok(sheet) => {
                    if let Some(css_text) = sheet.get("css_text").and_then(Value::as_str) {
                        if project_stylesheet(css_text) {
                            style_rules = sheet.get("rule_count").and_then(Value::as_u64).unwrap_or(0) as usize;
                            LAST_STYLE_RULES.with(|c| c.set(style_rules));
                            LAST_STYLE_SIG.with(|s| *s.borrow_mut() = style_sig);
                        }
                    }
                }
                Err(e) => web_sys::console::warn_1(&format!("[webizen::vibe_style] {e}").into()),
            }
        }
    }

    let vibe_src = state
        .try_borrow()
        .ok()
        .and_then(|w| w.source.contains("fn hud_layout").then(|| w.source.clone()))
        .unwrap_or_else(|| ACTIVE_HUD_VIBE.with(|s| s.borrow().clone()));
    if vibe_src.is_empty() {
        return;
    }
    let mut total_applied = 0usize;
    let mut final_ctx = ctx;
    let mut final_sig = layout_sig;
    for _pass in 0..2 {
        let batch = match evaluate_hud_layout_vibe(&mut tmp_host, &vibe_src, &final_ctx) {
            Ok(b) => b,
            Err(e) => {
                web_sys::console::warn_1(&format!("[webizen::vibe_hud] {e}").into());
                return;
            }
        };
        total_applied = apply_patch_batch(&batch);
        let (next_ctx, _, next_sig) = measure_ctx(clean_view, diag, drive_mode);
        if next_sig == final_sig {
            final_ctx = next_ctx;
            break;
        }
        final_ctx = next_ctx;
        final_sig = next_sig;
    }
    LAST_LAYOUT_SIG.with(|s| *s.borrow_mut() = final_sig);
    let bp = if final_ctx["vw"].as_f64().unwrap_or(1440.0) <= 960.0
        && final_ctx["vh"].as_f64().unwrap_or(900.0) <= 500.0
    {
        "landscape_phone"
    } else if final_ctx["vw"].as_f64().unwrap_or(1440.0) <= 820.0 {
        "portrait_mobile"
    } else if final_ctx["vw"].as_f64().unwrap_or(1440.0) <= 1180.0 {
        "tablet"
    } else {
        "desktop"
    };
    if let Some(win) = web_sys::window() {
        let meta = json!({
            "schema": "webizen.vibe-hud-layout/v2",
            "engine": "vibescript-0.2",
            "stylesheet_rules": style_rules,
            "patch_count": total_applied,
            "breakpoint": bp,
            "viewport": [final_ctx["vw"], final_ctx["vh"]],
        });
        if let Ok(js_val) = js_sys::JSON::parse(&meta.to_string()) {
            let _ = js_sys::Reflect::set(&win, &"__webizenVibeHudLayout".into(), &js_val);
        }
    }
}
