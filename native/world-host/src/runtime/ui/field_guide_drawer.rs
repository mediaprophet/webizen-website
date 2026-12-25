//! Expandable SE Australian species field guide drawer and Escape capture handler.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::drawers::{
    active_top_drawer, set_active_top_drawer, set_atlas_drawer_open, set_field_guide_open,
};
use super::events_sky::emit_custom_event;
use super::help_hud::set_help_modal_open;
use super::state::{button, is_element_open, HUD_UI};

pub(super) fn install_field_guide_drawer(
    state: &Shared,
    fg_toggle: &Element,
) -> Result<(), JsValue> {
    use super::super::instruments::species::{
        discovery_badge_text, is_audio_opt_in_granted, set_bush_soundscape,
        set_field_guide_filter, sync_field_guide_ui,
    };

    // Expandable Species Field Guide Drawer
    let drawer = element("native-field-guide-drawer", "aside")?;
    drawer.set_attribute("role", "dialog")?;
    drawer.set_attribute("aria-modal", "false")?;
    drawer.set_attribute("aria-label", "SE Australian Species Field Guide")?;
    drawer.set_attribute("hidden", "")?;
    drawer.set_text_content(None);

    let header = doc().create_element("div")?;
    header.set_class_name("fg-drawer-header");
    let head_title = doc().create_element("div")?;
    let h2 = doc().create_element("h2")?;
    h2.set_text_content(Some("SE Australia Field Guide"));
    let count = doc().create_element("p")?;
    count.set_id("native-field-guide-count");
    count.set_text_content(Some(&discovery_badge_text()));
    head_title.append_child(&h2)?;
    head_title.append_child(&count)?;
    header.append_child(&head_title)?;

    let close_btn = button(&header, "Close")?;
    close_btn.set_id("native-field-guide-close");
    close_btn.set_class_name("native-pill");
    close_btn.set_attribute("aria-label", "Close species field guide (Escape)")?;
    drawer.append_child(&header)?;

    let filters = doc().create_element("div")?;
    filters.set_id("native-fg-filters");
    filters.set_attribute("role", "group")?;
    filters.set_attribute("aria-label", "Filter species by kingdom")?;
    for (id, label, filter_val, active) in [
        ("native-fg-filter-all", "All (17)", None, true),
        ("native-fg-filter-flora", "Flora (11)", Some("flora"), false),
        ("native-fg-filter-fauna", "Fauna (6)", Some("fauna"), false),
    ] {
        let fb = button(&filters, label)?;
        fb.set_id(id);
        fb.set_class_name("native-pill");
        fb.set_attribute("aria-pressed", if active { "true" } else { "false" })?;
        event(fb.unchecked_ref(), "click", move |_| {
            set_field_guide_filter(filter_val);
        })?;
    }
    drawer.append_child(&filters)?;

    let list = doc().create_element("div")?;
    list.set_id("native-field-guide-list");
    drawer.append_child(&list)?;
    sync_field_guide_ui();

    event(fg_toggle.unchecked_ref(), "click", move |_| {
        let is_open = doc()
            .get_element_by_id("native-field-guide-drawer")
            .map(|el| !el.has_attribute("hidden"))
            .unwrap_or(false);
        set_field_guide_open(!is_open, is_open);
    })?;

    event(close_btn.unchecked_ref(), "click", move |_| {
        set_field_guide_open(false, true);
    })?;

    let s = state.clone();
    event(list.unchecked_ref(), "click", move |e| {
        let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        let mut cur = Some(target);
        while let Some(el) = cur {
            if let Some(slug) = el.get_attribute("data-focus-species") {
                if !slug.is_empty() {
                    super::super::instruments::species::focus_species_in_world(
                        &mut s.borrow_mut(),
                        &slug,
                    );
                    return;
                }
            }
            if let Some(qac_url) = el.get_attribute("data-vocalize-qac") {
                if !qac_url.is_empty() {
                    let slug = el.get_attribute("data-species-slug").unwrap_or_default();
                    if !slug.is_empty() {
                        super::super::instruments::species::mark_species_discovered(&slug);
                    }
                    let reduced = s.borrow().reduced;
                    if !is_audio_opt_in_granted() {
                        let enabled = set_bush_soundscape(true, reduced);
                        if enabled {
                            if let Some(sb) = doc().get_element_by_id("native-sound-toggle") {
                                sb.set_text_content(Some("Sound: On"));
                                let _ = sb.set_attribute("aria-pressed", "true");
                            }
                            emit_custom_event(
                                "webizen:audio-toggle",
                                &json!({
                                    "enabled": true,
                                    "muted": false,
                                    "opt_in_granted": true,
                                    "reduced_motion": reduced,
                                }),
                            );
                        }
                    }
                    let dispatch =
                        super::super::instruments::species::vocalize_species_call(&qac_url, 6.0);
                    text("native-world-status", &dispatch.status);
                    return;
                }
            }
            cur = el.parent_element();
        }
    })?;

    // Capture-phase Escape handler so closing any HUD drawer never exits Walk/Fly mode unexpectedly.
    if let Some(win) = web_sys::window() {
        let closure = Closure::<dyn FnMut(Event)>::new(move |e: Event| {
            let Ok(k) = e.dyn_into::<KeyboardEvent>() else {
                return;
            };
            if k.key() != "Escape" {
                return;
            }
            if super::super::input::is_pointer_locked() {
                doc().exit_pointer_lock();
                return;
            }
            if HUD_UI.with(|h| h.borrow().help_open) {
                k.prevent_default();
                k.stop_propagation();
                k.stop_immediate_propagation();
                set_help_modal_open(false);
                return;
            }
            #[cfg(target_arch = "wasm32")]
            if super::super::explorer_ui::is_drawer_open() {
                k.prevent_default();
                k.stop_propagation();
                k.stop_immediate_propagation();
                super::super::explorer_ui::close_drawer();
                return;
            }
            if is_element_open(&doc(), "native-atlas-drawer") {
                k.prevent_default();
                k.stop_propagation();
                k.stop_immediate_propagation();
                set_atlas_drawer_open(false);
                return;
            }
            if active_top_drawer().is_some() {
                k.prevent_default();
                k.stop_propagation();
                k.stop_immediate_propagation();
                set_active_top_drawer(None, true);
            }
        });
        let target: &web_sys::EventTarget = win.unchecked_ref();
        target.add_event_listener_with_callback_and_bool(
            "keydown",
            closure.as_ref().unchecked_ref(),
            true,
        )?;
        closure.forget();
    }

    Ok(())
}
