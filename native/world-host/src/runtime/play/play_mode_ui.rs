//! Play mode toggle, toolbox container installation, escape handler, and enter/leave transitions.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(super) fn install_toggle(state: &Shared) -> Result<(), JsValue> {
    let button = element("native-play-toggle", "button")?;
    button.set_attribute("type", "button")?;
    button.set_attribute("aria-pressed", "false")?;
    button.set_attribute("aria-label", "Enter interactive field mode")?;
    button.set_text_content(Some("Play"));
    let s = state.clone();
    event(button.unchecked_ref(), "click", move |_| {
        if let Err(e) = toggle_play(&s) {
            show_error(e);
        }
    })?;
    Ok(())
}

pub(super) fn install_toolbox(state: &Shared) -> Result<(), JsValue> {
    let box_el = element("native-play-toolbox", "aside")?;
    box_el.set_attribute("role", "dialog")?;
    box_el.set_attribute("aria-label", "Actions for the selected thing")?;
    box_el.set_attribute("hidden", "")?;
    let title = doc().create_element("h2")?;
    title.set_id("native-play-toolbox-title");
    title.set_text_content(Some("Toolbox"));
    box_el.append_child(&title)?;
    let copy = doc().create_element("p")?;
    copy.set_id("native-play-toolbox-copy");
    box_el.append_child(&copy)?;
    let actions = doc().create_element("nav")?;
    actions.set_id("native-play-toolbox-actions");
    actions.set_class_name("native-controls");
    actions.set_attribute("aria-label", "Actions")?;
    box_el.append_child(&actions)?;
    let close = super::super::ui::button(&box_el, "Close")?;
    close.set_id("native-play-toolbox-close");
    let s = state.clone();
    event(close.unchecked_ref(), "click", move |_| {
        close_toolbox();
        s.borrow_mut().play_focus_group = None;
    })?;
    let s = state.clone();
    event(box_el.unchecked_ref(), "click", move |e| {
        let Some(start) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        let mut node = Some(start);
        while let Some(el) = node {
            if let Some(action) = el.get_attribute("data-action") {
                if action == "toggle-rhizosphere-xray" {
                    let mut w = s.borrow_mut();
                    let active = super::super::locomotion::toggle_rhizosphere_xray(&mut w);
                    PLAY_BRIDGE.with(|b| {
                        b.borrow_mut().rhizosphere_lens.set_active(active, None);
                    });
                    publish_ewm_state(&mut w);
                    let re_inspect = PLAY_BRIDGE.with(|b| {
                        let br = b.borrow();
                        match (&br.last_inspected_placement, &br.last_inspected_slug) {
                            (Some(p), Some(sl)) => Some((p.clone(), sl.clone())),
                            _ => None,
                        }
                    });
                    if let Some((placement_id, slug)) = re_inspect {
                        let _ = fill_toolbox(&mut w, &placement_id, &slug);
                    }
                    return;
                }
                if action == "vocalize-species-call" {
                    let qac_url = el.get_attribute("data-qac-url").unwrap_or_default();
                    let dist = el
                        .get_attribute("data-distance-m")
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(12.0);
                    set_audio_opt_in(true);
                    let dispatch = vocalize_species_call(&qac_url, dist);
                    let mut w = s.borrow_mut();
                    w.receipt["spatial_audio_dispatch"] = json!({
                        "qac_url": dispatch.qac_url,
                        "distance_m": dispatch.distance_m,
                        "gain": dispatch.gain,
                        "attenuation_db": dispatch.attenuation_db,
                        "lowpass_hz": dispatch.lowpass_hz,
                        "audible": dispatch.audible,
                        "status": dispatch.status,
                    });
                    text("native-world-status", &dispatch.status);
                    publish_ewm_state(&mut w);
                    return;
                }
            }
            node = el.parent_element();
        }
    })?;
    let s = state.clone();
    event(actions.unchecked_ref(), "click", move |e| {
        let Some(start) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        let mut node = Some(start);
        while let Some(el) = node {
            if let Some(action) = el.get_attribute("data-action") {
                if !action.is_empty() {
                    if let Err(err) = macros::fire(&mut s.borrow_mut(), &action) {
                        show_error(err);
                        return;
                    }
                    if let Err(err) = refresh_toolbox(&mut s.borrow_mut()) {
                        show_error(err);
                    }
                    return;
                }
            }
            node = el.parent_element();
        }
    })?;
    Ok(())
}

pub(super) fn install_escape(state: &Shared) -> Result<(), JsValue> {
    let s = state.clone();
    event(
        web_sys::window().unwrap().unchecked_ref(),
        "keydown",
        move |e| {
            let Ok(k) = e.dyn_into::<KeyboardEvent>() else {
                return;
            };
            if k.key() != "Escape" {
                return;
            }
            let toolbox_open = doc()
                .get_element_by_id("native-play-toolbox")
                .map(|el| !el.has_attribute("hidden"))
                .unwrap_or(false);
            if toolbox_open {
                k.prevent_default();
                close_toolbox();
                s.borrow_mut().play_focus_group = None;
                return;
            }
            if is_vehicle_active() {
                k.prevent_default();
                set_vehicle_active(&s, Some(false));
                return;
            }
            let not_observe =
                super::super::locomotion::current_mode() != super::super::locomotion::MovementMode::ObserveOrbit;
            if not_observe {
                k.prevent_default();
                let mut w = s.borrow_mut();
                if let Err(err) = super::super::locomotion::set_mode(
                    &mut w,
                    super::super::locomotion::MovementMode::ObserveOrbit,
                ) {
                    show_error(err);
                }
                drop(w);
                if s.borrow().play_mode {
                    if let Err(err) = leave_play(&s) {
                        show_error(err);
                    }
                } else {
                    text("native-world-status", OBSERVE_STATUS);
                }
                return;
            }
            if s.borrow().play_mode {
                k.prevent_default();
                if let Err(err) = leave_play(&s) {
                    show_error(err);
                }
            }
        },
    )?;
    Ok(())
}

pub(super) fn toggle_play(state: &Shared) -> Result<(), JsValue> {
    if state.borrow().play_mode {
        leave_play(state)
    } else {
        enter_play(state)
    }
}

pub(super) fn enter_play(state: &Shared) -> Result<(), JsValue> {
    {
        let mut w = state.borrow_mut();
        if w.play_mode {
            return Ok(());
        }
        w.play_observer = Some(w.camera.clone());
        w.play_purpose = w
            .receipt
            .get("purpose")
            .and_then(Value::as_str)
            .unwrap_or("learn")
            .to_string();
        w.play_mode = true;
        if w.goal.zoom > 18.0 {
            w.goal.zoom = PLAY_ZOOM;
        }
        if w.goal.pitch < PLAY_PITCH_FLOOR {
            w.goal.pitch = PLAY_PITCH_FLOOR;
        }
        w.camera.zoom = w.goal.zoom;
        w.camera.pitch = w.goal.pitch;
        if let Some(live) = w.macros.as_ref() {
            let target = live.focus_world();
            if target.iter().all(|v| v.is_finite()) {
                w.camera.target = target;
                w.goal.target = target;
            }
        }
        set_camera(&mut w)?;
        w.receipt["play_mode"] = json!(true);
        w.canvas.set_attribute(
            "aria-label",
            "Play mode. WASD moves you. Click something to see what you can do. Escape returns you to observing.",
        )?;
        let canvas_el: web_sys::HtmlElement = w.canvas.clone().unchecked_into();
        let _ = canvas_el.focus();
    }
    html_class(true, "play-mode");
    if let Some(button) = doc().get_element_by_id("native-play-toggle") {
        button.set_text_content(Some("Observe"));
        button.set_attribute("aria-pressed", "true")?;
        button.set_attribute("aria-label", "Leave play mode and observe the world")?;
    }
    if let Some(select) = doc()
        .get_element_by_id("native-purpose")
        .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
    {
        select.set_value("participate");
    }
    super::super::ui::set_purpose(state, "participate")?;
    if super::super::locomotion::current_mode() == super::super::locomotion::MovementMode::ObserveOrbit {
        if let Err(err) = super::super::locomotion::set_mode(
            &mut state.borrow_mut(),
            super::super::locomotion::MovementMode::WalkExplore,
        ) {
            show_error(err);
        }
    }
    text("native-world-status", PLAY_STATUS);
    Ok(())
}

pub(super) fn leave_play(state: &Shared) -> Result<(), JsValue> {
    if super::super::locomotion::current_mode() != super::super::locomotion::MovementMode::ObserveOrbit {
        let _ = super::super::locomotion::set_mode(
            &mut state.borrow_mut(),
            super::super::locomotion::MovementMode::ObserveOrbit,
        );
    }
    let purpose = {
        let mut w = state.borrow_mut();
        if !w.play_mode {
            return Ok(());
        }
        w.play_mode = false;
        w.play_focus_group = None;
        if let Some(prev) = w.play_observer.take() {
            w.goal.yaw = prev.yaw;
            w.goal.pitch = prev.pitch;
            w.goal.zoom = prev.zoom;
            w.camera.yaw = prev.yaw;
            w.camera.pitch = prev.pitch;
            w.camera.zoom = prev.zoom;
        }
        set_camera(&mut w)?;
        w.receipt["play_mode"] = json!(false);
        w.receipt["play_toolbox"] = Value::Null;
        w.canvas.set_attribute(
            "aria-label",
            "Interactive native world. Use arrow keys to look around, plus and minus to zoom.",
        )?;
        w.play_purpose.clone()
    };
    html_class(false, "play-mode");
    close_toolbox();
    if let Some(button) = doc().get_element_by_id("native-play-toggle") {
        button.set_text_content(Some("Play"));
        button.set_attribute("aria-pressed", "false")?;
        button.set_attribute("aria-label", "Enter interactive field mode")?;
    }
    let restore = if purpose.is_empty() {
        "learn".to_string()
    } else {
        purpose
    };
    if let Some(select) = doc()
        .get_element_by_id("native-purpose")
        .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
    {
        select.set_value(&restore);
    }
    super::super::ui::set_purpose(state, &restore)?;
    text("native-world-status", OBSERVE_STATUS);
    Ok(())
}


