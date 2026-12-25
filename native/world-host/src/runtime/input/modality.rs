//! Input modality detection, pointer-lock management, and look/zoom delta routing.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use std::cell::{Cell, RefCell};

thread_local! {
    pub(super) static RIGHT_DRAGGED: Cell<bool> = const { Cell::new(false) };
    static LAST_INPUT_MODALITY: Cell<&'static str> = const { Cell::new("") };
    pub(super) static ACTIVE_TOUCH_POINTERS: RefCell<Vec<(i32, f32, f32)>> =
        const { RefCell::new(Vec::new()) };
    pub(super) static PINCH_GESTURE_ACTIVE: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn set_active_input_modality(modality: &'static str) {
    let changed = LAST_INPUT_MODALITY.with(|m| {
        if m.get() == modality {
            false
        } else {
            m.set(modality);
            true
        }
    });
    if changed {
        if let Some(root) = doc().document_element() {
            let _ = root.set_attribute("data-active-input", modality);
        }
    }
}

pub(super) fn modality_for_pointer_type(pointer_type: &str) -> &'static str {
    if pointer_type.eq_ignore_ascii_case("touch") {
        "touch"
    } else {
        "mouse"
    }
}

pub(super) fn detect_initial_input_modality() -> &'static str {
    let Some(win) = web_sys::window() else {
        return "mouse";
    };
    let fine_hover = win
        .match_media("(any-hover: hover) and (any-pointer: fine)")
        .ok()
        .flatten()
        .map(|m| m.matches())
        .unwrap_or(false);
    if fine_hover {
        "mouse"
    } else {
        let coarse_only = win
            .match_media("(pointer: coarse)")
            .ok()
            .flatten()
            .map(|m| m.matches())
            .unwrap_or(false);
        if coarse_only {
            "touch"
        } else {
            "mouse"
        }
    }
}

pub(super) fn is_editable_target(target: Option<web_sys::EventTarget>) -> bool {
    let Some(el) = target.and_then(|t| t.dyn_into::<Element>().ok()) else {
        return false;
    };
    let tag = el.tag_name();
    tag.eq_ignore_ascii_case("INPUT")
        || tag.eq_ignore_ascii_case("SELECT")
        || tag.eq_ignore_ascii_case("TEXTAREA")
        || el.has_attribute("contenteditable")
}

pub(super) fn is_interactive_control_target(target: Option<web_sys::EventTarget>) -> bool {
    let Some(el) = target.and_then(|t| t.dyn_into::<Element>().ok()) else {
        return false;
    };
    let tag = el.tag_name();
    tag.eq_ignore_ascii_case("BUTTON")
        || tag.eq_ignore_ascii_case("A")
        || tag.eq_ignore_ascii_case("SUMMARY")
        || is_editable_target(Some(el.into()))
}

pub(crate) fn is_pointer_locked() -> bool {
    doc().pointer_lock_element().is_some()
}

/// Request or exit pointer lock safely without uncaught Promise rejections on touch/mobile devices.
/// Returns `true` only if pointer lock is synchronously active; asynchronous lock acquisition updates
/// HUD state via the `pointerlockchange` / `pointerlockerror` listeners.
pub(crate) fn toggle_pointer_lock(canvas: &Element) -> bool {
    let d = doc();
    if d.pointer_lock_element().is_some() {
        d.exit_pointer_lock();
        return false;
    }
    if LAST_INPUT_MODALITY.with(Cell::get) == "touch" {
        return false;
    }
    if let Ok(req_fn) = js_sys::Reflect::get(canvas, &"requestPointerLock".into())
        .and_then(|v| v.dyn_into::<js_sys::Function>())
    {
        if let Ok(ret) = req_fn.call0(canvas) {
            if ret.is_object() {
                if let Ok(catch_fn) = js_sys::Reflect::get(&ret, &"catch".into())
                    .and_then(|v| v.dyn_into::<js_sys::Function>())
                {
                    let noop = Closure::<dyn FnMut(JsValue)>::new(|_err: JsValue| {
                        text(
                            "native-world-status",
                            "Free-Look pointer lock unavailable — drag to steer camera.",
                        );
                    });
                    let _ = catch_fn.call1(&ret, noop.as_ref().unchecked_ref());
                    noop.forget();
                }
            }
        }
    }
    d.pointer_lock_element().is_some()
}

pub(super) fn route_look_delta(w: &mut World, dx: f32, dy: f32, pan_modifier: bool) {
    if dx.abs() < 0.01 && dy.abs() < 0.01 {
        return;
    }
    if super::super::play::apply_drive_mouse_orbit(dx, dy) {
        return;
    }
    match super::super::locomotion::apply_look_input(w, dx, dy) {
        Ok(true) => {}
        Ok(false) => {
            let kind = if pan_modifier { "pan" } else { "orbit" };
            if let Err(e) = camera_input(w, kind, dx, dy) {
                show_error(e);
            }
        }
        Err(e) => show_error(e),
    }
}

pub(super) fn route_zoom_delta(w: &mut World, dy: f32) {
    if !dy.is_finite() || dy.abs() < 0.01 {
        return;
    }
    if super::super::play::apply_drive_wheel_zoom(dy) {
        return;
    }
    match super::super::locomotion::apply_zoom_input(w, dy) {
        Ok(true) => {}
        Ok(false) => {
            if let Err(e) = camera_input(w, "zoom", 0., dy) {
                show_error(e);
            }
        }
        Err(e) => show_error(e),
    }
}

pub(super) fn normalize_wheel_delta_y(e: &WheelEvent) -> f32 {
    let mut dy = e.delta_y();
    match e.delta_mode() {
        1 => dy *= 24.0,  // DOM_DELTA_LINE
        2 => dy *= 320.0, // DOM_DELTA_PAGE
        _ => {}
    }
    if e.ctrl_key() {
        dy *= 6.5;
    }
    dy.clamp(-400.0, 400.0) as f32
}
