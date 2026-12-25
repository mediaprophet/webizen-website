//! Mutually exclusive top-drawer coordination, atlas drawer toggles, and world-guide panel toggle.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::anatomy_drawer::set_anatomy_drawer_open;
use super::diagnostics_drawer::log_diagnostics_to_console;
use super::events_sky::emit_custom_event;
use super::state::{is_element_open, sync_minimap_visibility, TopDrawer, HUD_UI};
use super::stats_drawer::sync_stats_drawer;

pub(super) fn set_atlas_drawer_open(open: bool) {
    let d = doc();
    if open {
        #[cfg(target_arch = "wasm32")]
        super::super::explorer_ui::close_drawer();
        set_anatomy_drawer_open(false);
        set_active_top_drawer(None, false);
        HUD_UI.with(|h| h.borrow_mut().help_open = false);
        if let Some(modal) = d.get_element_by_id("native-help-modal") {
            let _ = modal.set_attribute("hidden", "");
        }
        if let Some(btn) = d.get_element_by_id("native-help-toggle") {
            let _ = btn.set_attribute("aria-expanded", "false");
            let _ = btn.set_attribute("aria-pressed", "false");
        }
    }
    if let Some(drawer) = d.get_element_by_id("native-atlas-drawer") {
        let _ = if open {
            drawer.remove_attribute("hidden")
        } else {
            drawer.set_attribute("hidden", "")
        };
    }
    if let Some(btn) = d.get_element_by_id("native-world-map-link") {
        let _ = btn.set_attribute("aria-expanded", if open { "true" } else { "false" });
        let _ = btn.set_attribute("aria-pressed", if open { "true" } else { "false" });
    }
    sync_minimap_visibility();
    #[cfg(target_arch = "wasm32")]
    super::super::australia_map::on_atlas_open(open);
}

pub(in super::super) fn close_atlas_drawer_public() {
    set_atlas_drawer_open(false);
}

pub(super) fn toggle_atlas_drawer() -> bool {
    let d = doc();
    let next = !is_element_open(&d, "native-atlas-drawer");
    set_atlas_drawer_open(next);
    next
}

pub(in super::super) fn navigate_world_zone(zone_id: &str, label: &str, lat: f64, lon: f64) {
    set_atlas_drawer_open(false);
    set_active_top_drawer(None, false);
    emit_custom_event(
        "webizen:navigate-zone",
        &json!({
            "zone_id": zone_id,
            "label": label,
            "lat": lat,
            "lon": lon,
        }),
    );
    text("native-world-status", &format!("Navigating to {label}…"));
}

pub(super) fn install_atlas_drawer() -> Result<(), JsValue> {
    #[cfg(target_arch = "wasm32")]
    {
        return super::super::australia_map::install_atlas_drawer();
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        Ok(())
    }
}

pub(super) fn is_top_drawer_open(drawer: TopDrawer) -> bool {
    let id = match drawer {
        TopDrawer::Tour => "native-tour-drawer",
        TopDrawer::DashPhone => "native-dash-phone",
        TopDrawer::FieldGuide => "native-field-guide-drawer",
        TopDrawer::Stats => "native-stats-drawer",
        TopDrawer::Debug => "native-debug-drawer",
        TopDrawer::WorldPanel => "native-world-ui",
    };
    doc()
        .get_element_by_id(id)
        .map(|el| !el.has_attribute("hidden"))
        .unwrap_or(false)
}

pub(super) fn active_top_drawer() -> Option<TopDrawer> {
    for drawer in [
        TopDrawer::DashPhone,
        TopDrawer::FieldGuide,
        TopDrawer::Stats,
        TopDrawer::Debug,
        TopDrawer::Tour,
        TopDrawer::WorldPanel,
    ] {
        if is_top_drawer_open(drawer) {
            return Some(drawer);
        }
    }
    None
}

pub(super) fn set_active_top_drawer(target: Option<TopDrawer>, restore_focus: bool) {
    let d = doc();
    let was_dash_open = is_top_drawer_open(TopDrawer::DashPhone);
    let was_fg_open = is_top_drawer_open(TopDrawer::FieldGuide);
    let was_stats_open = is_top_drawer_open(TopDrawer::Stats);
    let was_debug_open = is_top_drawer_open(TopDrawer::Debug);
    let dash_open = target == Some(TopDrawer::DashPhone);
    let fg_open = target == Some(TopDrawer::FieldGuide);
    let tour_open = target == Some(TopDrawer::Tour);
    let stats_open = target == Some(TopDrawer::Stats);
    let debug_open = target == Some(TopDrawer::Debug);
    let panel_open = target == Some(TopDrawer::WorldPanel);

    if target.is_some() {
        #[cfg(target_arch = "wasm32")]
        super::super::explorer_ui::close_drawer();
        set_atlas_drawer_open(false);
        if dash_open {
            set_anatomy_drawer_open(false);
        }
        HUD_UI.with(|h| h.borrow_mut().help_open = false);
        if let Some(modal) = d.get_element_by_id("native-help-modal") {
            let _ = modal.set_attribute("hidden", "");
        }
        if let Some(btn) = d.get_element_by_id("native-help-toggle") {
            let _ = btn.set_attribute("aria-expanded", "false");
            let _ = btn.set_attribute("aria-pressed", "false");
        }
        if let Some(lab) = d.get_element_by_id("native-proof-lab") {
            let _ = lab.remove_attribute("open");
        }
    }

    if let Some(tour_drawer) = d.get_element_by_id("native-tour-drawer") {
        let _ = if tour_open {
            tour_drawer.remove_attribute("hidden")
        } else {
            tour_drawer.set_attribute("hidden", "")
        };
    }
    if let Some(tour_btn) = d.get_element_by_id("native-tour-toggle") {
        let _ = tour_btn.set_attribute("aria-expanded", if tour_open { "true" } else { "false" });
    }

    if let Some(dash_drawer) = d.get_element_by_id("native-dash-phone") {
        let _ = if dash_open {
            dash_drawer.remove_attribute("hidden")
        } else {
            dash_drawer.set_attribute("hidden", "")
        };
    }
    if let Some(dash_btn) = d.get_element_by_id("native-dash-phone-toggle") {
        let _ = dash_btn.set_attribute("aria-expanded", if dash_open { "true" } else { "false" });
        let _ = dash_btn.set_attribute("aria-pressed", if dash_open { "true" } else { "false" });
        if was_dash_open && !dash_open && restore_focus {
            if let Ok(el) = dash_btn.dyn_into::<web_sys::HtmlElement>() {
                let _ = el.focus();
            }
        }
    }

    if let Some(fg_drawer) = d.get_element_by_id("native-field-guide-drawer") {
        let _ = if fg_open {
            fg_drawer.remove_attribute("hidden")
        } else {
            fg_drawer.set_attribute("hidden", "")
        };
    }
    if let Some(fg_btn) = d.get_element_by_id("native-field-guide-toggle") {
        let _ = fg_btn.set_attribute("aria-expanded", if fg_open { "true" } else { "false" });
        if was_fg_open && !fg_open && restore_focus {
            if let Ok(el) = fg_btn.dyn_into::<web_sys::HtmlElement>() {
                let _ = el.focus();
            }
        }
    }
    if fg_open {
        super::super::instruments::species::sync_field_guide_ui();
        if let Some(close_btn) = d
            .get_element_by_id("native-field-guide-close")
            .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
        {
            let _ = close_btn.focus();
        }
    }
    if was_fg_open != fg_open {
        emit_custom_event("webizen:field-guide-toggle", &json!({ "open": fg_open }));
    }

    if let Some(stats_drawer) = d.get_element_by_id("native-stats-drawer") {
        let _ = if stats_open {
            stats_drawer.remove_attribute("hidden")
        } else {
            stats_drawer.set_attribute("hidden", "")
        };
    }
    if let Some(stats_btn) = d.get_element_by_id("native-stats-toggle") {
        let _ = stats_btn.set_attribute("aria-expanded", if stats_open { "true" } else { "false" });
        if was_stats_open && !stats_open && restore_focus {
            if let Ok(el) = stats_btn.dyn_into::<web_sys::HtmlElement>() {
                let _ = el.focus();
            }
        }
    }
    if stats_open {
        sync_stats_drawer();
    }

    if let Some(debug_drawer) = d.get_element_by_id("native-debug-drawer") {
        let _ = if debug_open {
            debug_drawer.remove_attribute("hidden")
        } else {
            debug_drawer.set_attribute("hidden", "")
        };
    }
    if let Some(debug_btn) = d.get_element_by_id("native-debug-toggle") {
        let _ = debug_btn.set_attribute("aria-expanded", if debug_open { "true" } else { "false" });
        if was_debug_open && !debug_open && restore_focus {
            if let Ok(el) = debug_btn.dyn_into::<web_sys::HtmlElement>() {
                let _ = el.focus();
            }
        }
    }
    if debug_open && !was_debug_open {
        let _ = log_diagnostics_to_console();
    }

    if let Some(panel) = d.get_element_by_id("native-world-ui") {
        let _ = if panel_open {
            panel.remove_attribute("hidden")
        } else {
            panel.set_attribute("hidden", "")
        };
    }
    if let Some(panel_btn) = d.get_element_by_id("native-panel-toggle") {
        panel_btn.set_text_content(Some(if panel_open {
            "Close Guide"
        } else {
            "World Guide"
        }));
        let _ = panel_btn.set_attribute("aria-expanded", if panel_open { "true" } else { "false" });
        let _ = panel_btn.set_attribute(
            "aria-label",
            if panel_open {
                "Hide the reading and path guide"
            } else {
                "Open the reading and path guide"
            },
        );
    }

    let active_name = match target {
        Some(TopDrawer::Tour) => "tour",
        Some(TopDrawer::DashPhone) => "dash-phone",
        Some(TopDrawer::FieldGuide) => "field-guide",
        Some(TopDrawer::Stats) => "stats",
        Some(TopDrawer::Debug) => "debug",
        Some(TopDrawer::WorldPanel) => "world-panel",
        None => "none",
    };
    sync_minimap_visibility();
    emit_custom_event("webizen:drawer-change", &json!({ "active": active_name }));
}

pub(super) fn toggle_top_drawer(drawer: TopDrawer) -> bool {
    let currently_open = is_top_drawer_open(drawer);
    let next_open = !currently_open;
    set_active_top_drawer(if next_open { Some(drawer) } else { None }, currently_open);
    next_open
}

pub(in super::super) fn install_panel_toggle() -> Result<(), JsValue> {
    let button = element("native-panel-toggle", "button")?;
    button.set_attribute("type", "button")?;
    button.set_class_name("native-pill");
    button.set_attribute("aria-controls", "native-world-ui")?;
    button.set_attribute("aria-expanded", "false")?;
    button.set_attribute("aria-label", "Open the reading and path guide")?;
    button.set_text_content(Some("World Guide"));
    if let Some(panel) = doc().get_element_by_id("native-world-ui") {
        panel.set_attribute("hidden", "")?;
    }
    event(button.unchecked_ref(), "click", move |_| {
        toggle_top_drawer(TopDrawer::WorldPanel);
    })
}

pub(super) fn set_field_guide_open(open: bool, restore_focus: bool) {
    set_active_top_drawer(
        if open {
            Some(TopDrawer::FieldGuide)
        } else {
            None
        },
        restore_focus,
    );
}
