//! Space Weather HUD thread-local state and WASM Aurora Australis veil synchronization.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::types::{EmfHeaderSummary, SpaceWeatherMode, SpaceWeatherSnapshot};
use crate::runtime::knowledge::QuinIndex;
use std::cell::{Cell, RefCell};

#[cfg(target_arch = "wasm32")]
use super::AURORA_VEIL_ID;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use web_sys::Element;

thread_local! {
    static SWX_MODE: Cell<SpaceWeatherMode> = const { Cell::new(SpaceWeatherMode::Cycle25BenchmarkStorm) };
    static SWX_HYDRATED: RefCell<SpaceWeatherSnapshot> = RefCell::new(SpaceWeatherSnapshot::cycle25_benchmark_default());
    static STAR_LABELS_VISIBLE: Cell<bool> = const { Cell::new(true) };
    static LAST_EMF_HEADER: Cell<Option<EmfHeaderSummary>> = const { Cell::new(None) };
    static AURORA_VEIL_USER_ENABLED: Cell<bool> = const { Cell::new(false) };
}

pub fn aurora_veil_user_enabled() -> bool {
    AURORA_VEIL_USER_ENABLED.with(Cell::get)
}

pub fn current_mode() -> SpaceWeatherMode {
    SWX_MODE.with(Cell::get)
}

pub fn set_mode(mode: SpaceWeatherMode) {
    SWX_MODE.with(|cell| cell.set(mode));
    AURORA_VEIL_USER_ENABLED.with(|cell| cell.set(true));
}

pub fn toggle_mode() -> SpaceWeatherMode {
    let next = current_mode().toggle();
    set_mode(next);
    next
}

pub fn current_snapshot() -> SpaceWeatherSnapshot {
    let mode = current_mode();
    SWX_HYDRATED.with(|snap| snap.borrow().for_mode(mode))
}

pub fn hydrate_from_quin_index(idx: &QuinIndex) -> SpaceWeatherSnapshot {
    let mut parsed = SpaceWeatherSnapshot::from_quin_index(idx);
    if LAST_EMF_HEADER.with(Cell::get).is_some() {
        parsed.emf_verified = true;
    }
    SWX_HYDRATED.with(|snap| {
        *snap.borrow_mut() = parsed.clone();
    });
    parsed.for_mode(current_mode())
}

pub fn mark_emf_verified(summary: EmfHeaderSummary) {
    LAST_EMF_HEADER.with(|cell| cell.set(Some(summary)));
    SWX_HYDRATED.with(|snap| {
        snap.borrow_mut().emf_verified = true;
    });
}

pub fn emf_header_summary() -> Option<EmfHeaderSummary> {
    LAST_EMF_HEADER.with(Cell::get)
}

pub fn star_labels_visible() -> bool {
    STAR_LABELS_VISIBLE.with(Cell::get)
}

pub fn set_star_labels_visible(visible: bool) {
    STAR_LABELS_VISIBLE.with(|cell| cell.set(visible));
}

pub fn toggle_star_labels() -> bool {
    let next = !star_labels_visible();
    set_star_labels_visible(next);
    next
}

/// Dispatch a bubbling `CustomEvent` on `document` so `play.rs` `window` listeners receive it.
#[cfg(target_arch = "wasm32")]
pub fn emit_custom_event_json(name: &str, detail_json: &str) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(doc) = window.document() else {
        return;
    };
    let Ok(detail_js) = js_sys::JSON::parse(detail_json) else {
        return;
    };
    let Ok(ctor_val) = js_sys::Reflect::get(&window, &"CustomEvent".into()) else {
        return;
    };
    let Ok(ctor) = ctor_val.dyn_into::<js_sys::Function>() else {
        return;
    };
    let init = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&init, &"detail".into(), &detail_js);
    let _ = js_sys::Reflect::set(&init, &"bubbles".into(), &JsValue::TRUE);
    let _ = js_sys::Reflect::set(&init, &"composed".into(), &JsValue::TRUE);
    let args = js_sys::Array::of2(&JsValue::from_str(name), &init);
    if let Ok(ev_val) = js_sys::Reflect::construct(&ctor, &args) {
        if let Ok(ev) = ev_val.dyn_into::<web_sys::Event>() {
            let _ = doc.dispatch_event(&ev);
        }
    }
}

/// Render or hide the non-blocking CSS/SVG Aurora Australis curtain (`#webizen-aurora-australis`).
#[cfg(target_arch = "wasm32")]
pub fn sync_aurora_veil(active: bool, kp_index: f64, in_space: bool) {
    thread_local! {
        static LAST_AURORA_KEY: Cell<Option<(bool, i32, bool)>> = const { Cell::new(None) };
    }
    let kp_bucket = if kp_index.is_finite() {
        (kp_index * 10.0).round() as i32
    } else {
        0
    };
    let show = active && kp_index.is_finite() && kp_index >= 5.0;
    let key = (show, if show { kp_bucket } else { 0 }, in_space);
    if LAST_AURORA_KEY.with(|c| c.get() == Some(key)) {
        return;
    }

    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(doc) = window.document() else {
        return;
    };
    if !show && doc.get_element_by_id(AURORA_VEIL_ID).is_none() {
        LAST_AURORA_KEY.with(|c| c.set(Some(key)));
        return;
    }
    let veil: Element = if let Some(existing) = doc.get_element_by_id(AURORA_VEIL_ID) {
        existing
    } else {
        let Ok(el) = doc.create_element("div") else {
            return;
        };
        el.set_id(AURORA_VEIL_ID);
        let _ = el.set_attribute("aria-hidden", "true");
        let Some(body) = doc.body() else {
            return;
        };
        if body.append_child(&el).is_err() {
            return;
        }
        el
    };
    LAST_AURORA_KEY.with(|c| c.set(Some(key)));

    if !show {
        let _ = veil.set_attribute("hidden", "");
        let _ = veil.set_attribute(
            "style",
            "position:fixed;inset:0;z-index:2;pointer-events:none;opacity:0;",
        );
        return;
    }

    let strength = ((kp_index - 5.0) / 4.0).clamp(0.25, 1.0);
    let emerald_a = 0.09 + 0.13 * strength;
    let crimson_a = 0.06 + 0.10 * strength;
    let limb_offset = if in_space { "86%" } else { "82%" };
    let height_css = if in_space { "42vh" } else { "36vh" };

    let _ = veil.remove_attribute("hidden");
    let _ = veil.set_attribute("data-kp", &format!("{kp_index:.1}"));
    let _ = veil.set_attribute("data-regime", if in_space { "space" } else { "ground" });
    let _ = veil.set_attribute(
        "style",
        &format!(
            "position:fixed;left:0;right:0;top:auto;bottom:0;height:{height_css};z-index:2;pointer-events:none;overflow:hidden;opacity:1;mix-blend-mode:screen;background:radial-gradient(115% 75% at 50% {limb_offset}, rgba(32, 235, 148, {emerald_a:.3}) 0%, rgba(214, 58, 168, {crimson_a:.3}) 46%, rgba(8, 12, 18, 0.0) 78%);"
        ),
    );
    let svg_markup = format!(
        "<svg viewBox=\"0 0 1200 400\" preserveAspectRatio=\"none\" style=\"width:100%;height:100%;display:block;pointer-events:none;\"><defs><linearGradient id=\"aurora-curtain-grad\" x1=\"0\" y1=\"1\" x2=\"0\" y2=\"0\"><stop offset=\"0%\" stop-color=\"rgba(32, 235, 148, {emerald_a:.3})\"/><stop offset=\"55%\" stop-color=\"rgba(32, 235, 148, {em_mid:.3})\"/><stop offset=\"88%\" stop-color=\"rgba(214, 58, 168, {crimson_a:.3})\"/><stop offset=\"100%\" stop-color=\"rgba(214, 58, 168, 0)\"/></linearGradient></defs><path d=\"M0,340 Q220,180 460,270 T920,210 T1200,290 L1200,400 L0,400 Z\" fill=\"url(#aurora-curtain-grad)\" opacity=\"0.68\"/><path d=\"M0,360 Q310,140 620,250 T1200,230 L1200,400 L0,400 Z\" fill=\"url(#aurora-curtain-grad)\" opacity=\"0.42\"/></svg>",
        em_mid = emerald_a * 0.55,
    );
    veil.set_inner_html(&svg_markup);
}
