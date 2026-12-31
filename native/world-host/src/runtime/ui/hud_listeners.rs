// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Global window/document HUD keyboard shortcuts, custom event bindings, and region nav clicks.

use super::super::*;
use super::anatomy_drawer::{apply_anatomy_state, set_anatomy_drawer_open};
use super::drawers::{set_active_top_drawer, set_atlas_drawer_open, toggle_top_drawer};
use super::help_hud::toggle_help_modal;
use super::hud_sync::sync_dynamic_hud;
use super::state::{
    clean_label, read_js_f64, read_js_string, set_clean_view, sync_minimap_visibility, TopDrawer,
    HUD_UI,
};
use super::touch_controls::clear_drive_touch_inputs;
use super::tour_controls::{
    apply_location_hash_manifold, apply_tour_stop, sync_construct_manifold_pills,
};

fn is_editable_target(target: Option<web_sys::EventTarget>) -> bool {
    let Some(el) = target.and_then(|t| t.dyn_into::<Element>().ok()) else {
        return false;
    };
    let tag = el.tag_name();
    tag.eq_ignore_ascii_case("INPUT")
        || tag.eq_ignore_ascii_case("SELECT")
        || tag.eq_ignore_ascii_case("TEXTAREA")
        || el.has_attribute("contenteditable")
}

pub(super) fn install_hud_listeners(state: &Shared) -> Result<(), JsValue> {
    if let Some(win) = web_sys::window() {
        event(win.unchecked_ref(), "keydown", move |e| {
            let Ok(k) = e.dyn_into::<KeyboardEvent>() else {
                return;
            };
            if is_editable_target(k.target()) || k.ctrl_key() || k.meta_key() || k.alt_key() {
                return;
            }
            match k.key().as_str() {
                "u" | "U" => {
                    k.prevent_default();
                    let next = HUD_UI.with(|h| !h.borrow().clean_view);
                    set_clean_view(next);
                }
                "?" | "/" => {
                    k.prevent_default();
                    if HUD_UI.with(|h| h.borrow().clean_view) {
                        set_clean_view(false);
                    }
                    let _ = toggle_help_modal();
                }
                "F3" | "`" => {
                    k.prevent_default();
                    if HUD_UI.with(|h| h.borrow().clean_view) {
                        set_clean_view(false);
                    }
                    let _ = toggle_top_drawer(TopDrawer::Stats);
                }
                _ => {}
            }
        })?;

        event(win.unchecked_ref(), "blur", move |_| {
            clear_drive_touch_inputs();
        })?;

        let s_resize = state.clone();
        event(win.unchecked_ref(), "resize", move |_| {
            super::vibe_hud::sync_vibe_hud_layout(&s_resize, false);
        })?;

        for ev_name in [
            "webizen:vehicle-state",
            "webizen:drive-toggle",
            "webizen:hitch-toggle",
            "webizen:headlights-toggle",
            "webizen:drive-camera-toggle",
            "webizen:ewm-state",
        ] {
            let s = state.clone();
            event(win.unchecked_ref(), ev_name, move |_| {
                sync_dynamic_hud(&s);
            })?;
        }

        {
            let s = state.clone();
            let cb = wasm_bindgen::closure::Closure::<dyn Fn(Event)>::new(move |e: Event| {
                if let Ok(detail) = js_sys::Reflect::get(e.as_ref(), &"detail".into()) {
                    if let Some(stop_slug) = read_js_string(&detail, "stop") {
                        if let Some(stop) =
                            super::super::instruments::species::find_tour_stop(&stop_slug)
                        {
                            if let Ok(mut w) = s.try_borrow_mut() {
                                let _ = apply_tour_stop(&mut w, stop);
                            }
                            if let Some(w) = web_sys::window() {
                                let _ = w.location().set_hash(&format!("#{}", stop.id));
                            }
                        }
                    } else if let (Some(x), Some(z)) =
                        (read_js_f64(&detail, "x"), read_js_f64(&detail, "z"))
                    {
                        let ground = super::super::locomotion::terrain_height_at(x, z);
                        if let Ok(mut w) = s.try_borrow_mut() {
                            let _ = super::super::locomotion::set_mode(
                                &mut w,
                                super::super::locomotion::MovementMode::ObserveOrbit,
                            );
                            w.goal.target = [x as f32, (ground + 1.8) as f32, z as f32];
                            w.goal.zoom = 16.0;
                            if w.reduced {
                                w.camera = w.goal.clone();
                                let _ = set_camera(&mut w);
                            }
                            if let Some(lbl) = read_js_string(&detail, "label") {
                                text(
                                    "native-world-status",
                                    &format!("Visiting {}.", clean_label(&lbl)),
                                );
                            }
                        }
                    }
                }
                sync_construct_manifold_pills();
                sync_dynamic_hud(&s);
            });
            let target: &web_sys::EventTarget = win.unchecked_ref();
            target.add_event_listener_with_callback(
                "webizen:tour-stop",
                cb.as_ref().unchecked_ref(),
            )?;
            cb.forget();
        }

        event(win.unchecked_ref(), "webizen:explorer-drawer-open", move |_| {
            set_active_top_drawer(None, false);
            set_anatomy_drawer_open(false);
            set_atlas_drawer_open(false);
            sync_minimap_visibility();
        })?;

        {
            let cb = wasm_bindgen::closure::Closure::<dyn Fn(Event)>::new(move |e: Event| {
                if let Ok(detail) = js_sys::Reflect::get(e.as_ref(), &"detail".into()) {
                    apply_anatomy_state(&detail);
                }
            });
            let target: &web_sys::EventTarget = win.unchecked_ref();
            target.add_event_listener_with_callback(
                "webizen:anatomy-state",
                cb.as_ref().unchecked_ref(),
            )?;
            cb.forget();
        }

        for ev_name in ["hashchange", "webizen:manifold-select"] {
            let s = state.clone();
            event(win.unchecked_ref(), ev_name, move |_| {
                apply_location_hash_manifold(&s);
                sync_construct_manifold_pills();
                #[cfg(target_arch = "wasm32")]
                super::super::explorer_ui::refresh_manifolds();
            })?;
        }
    }

    let d = doc();
    let s_doc = state.clone();
    event(d.unchecked_ref(), "click", move |e| {
        let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        let is_pointer_click = e
            .dyn_ref::<MouseEvent>()
            .map(|m| m.detail() > 0)
            .unwrap_or(false);
        let mut inside_orb = false;
        let mut clicked_button: Option<Element> = None;
        let mut cur = Some(target);
        while let Some(el) = cur {
            if el.id() == "native-radial-orb" {
                inside_orb = true;
            }
            if clicked_button.is_none() && el.tag_name().eq_ignore_ascii_case("BUTTON") {
                clicked_button = Some(el.clone());
            }
            if let Some(region_slug) = el.get_attribute("data-region-nav") {
                e.prevent_default();
                super::radial_orb::close_radial_orb();
                set_active_top_drawer(None, false);
                set_atlas_drawer_open(false);
                #[cfg(target_arch = "wasm32")]
                super::super::explorer_ui::close_drawer();
                if let Some(win) = web_sys::window() {
                    let _ = win.location().set_hash(&format!("#{region_slug}"));
                }
                apply_location_hash_manifold(&s_doc);
                sync_construct_manifold_pills();
                return;
            }
            if el.tag_name().eq_ignore_ascii_case("SUMMARY") {
                if let Some(parent) = el.parent_element() {
                    if parent.id() == "native-proof-lab" && !parent.has_attribute("open") {
                        super::radial_orb::close_radial_orb();
                        set_active_top_drawer(None, false);
                    }
                }
                return;
            }
            cur = el.parent_element();
        }
        if let Some(btn) = clicked_button {
            if !inside_orb {
                super::radial_orb::close_radial_orb();
            }
            if is_pointer_click && !inside_orb {
                // Return keyboard focus to the canvas after pointer HUD clicks so Space/Enter
                // never accidentally re-triggers the last-clicked toolbar button.
                if let Ok(blur_fn) = js_sys::Reflect::get(&btn, &"blur".into())
                    .and_then(|v| v.dyn_into::<js_sys::Function>())
                {
                    let _ = blur_fn.call0(&btn);
                }
                if let Some(canvas) = doc().get_element_by_id("native-world") {
                    if let Ok(focus_fn) = js_sys::Reflect::get(&canvas, &"focus".into())
                        .and_then(|v| v.dyn_into::<js_sys::Function>())
                    {
                        let _ = focus_fn.call0(&canvas);
                    }
                }
            }
        }
    })?;

    Ok(())
}
