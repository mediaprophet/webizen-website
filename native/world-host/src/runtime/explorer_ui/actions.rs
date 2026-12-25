//! Explorer UI `data-act` action dispatcher.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::instruments::civics_kit_hud;
use super::super::*;
use super::bar_render::{render_bar, sync_focus_state};
use super::drawer_render::render_drawer;
use super::state::{current_manifold_id, current_origin, manifold_route_slug, sync_panel_visibility_classes, UI_STATE};

pub(super) fn dispatch_action(state: &Shared, act: &str, tab: Option<String>) {
    match act {
        "toggle-drawer" => {
            let next_tab = tab.unwrap_or_else(|| "character".into());
            let opened = UI_STATE.with(|u| {
                let mut s = u.borrow_mut();
                if s.drawer_open && s.active_tab == next_tab {
                    s.drawer_open = false;
                    false
                } else {
                    s.active_tab = next_tab;
                    s.drawer_open = true;
                    true
                }
            });
            if opened {
                super::super::ui::emit_custom_event("webizen:explorer-drawer-open", &json!({}));
            }
            render_bar();
            render_drawer();
        }
        "toggle-menu" => {
            let opened = UI_STATE.with(|u| {
                let mut s = u.borrow_mut();
                s.drawer_open = !s.drawer_open;
                s.drawer_open
            });
            if opened {
                super::super::ui::emit_custom_event("webizen:explorer-drawer-open", &json!({}));
            }
            render_bar();
            render_drawer();
        }
        "close" => {
            UI_STATE.with(|u| u.borrow_mut().drawer_open = false);
            render_bar();
            render_drawer();
        }
        "toggle-clean-view" => {
            let _ = super::super::ui::toggle_clean_view();
        }
        "toggle-radar" => {
            UI_STATE.with(|u| {
                let mut s = u.borrow_mut();
                s.show_radar = !s.show_radar;
            });
            sync_panel_visibility_classes();
            render_drawer();
        }
        "toggle-tools" => {
            UI_STATE.with(|u| {
                let mut s = u.borrow_mut();
                s.show_tools = !s.show_tools;
            });
            sync_panel_visibility_classes();
            render_drawer();
        }
        "toggle-lenses" => {
            UI_STATE.with(|u| {
                let mut s = u.borrow_mut();
                s.show_lenses = !s.show_lenses;
            });
            sync_panel_visibility_classes();
            render_drawer();
        }
        "toggle-touch" => {
            if let Some(btn) = doc()
                .get_element_by_id("webizen-touch-optin-btn")
                .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok())
            {
                btn.click();
            }
        }
        "focus-character" => {
            super::super::ui::emit_custom_event("webizen:drive-toggle", &json!({ "active": false }));
            sync_focus_state(false);
        }
        "focus-car" => {
            super::super::ui::emit_custom_event("webizen:drive-toggle", &json!({ "active": true }));
            sync_focus_state(true);
        }
        "toggle-view" => {
            super::super::ui::emit_custom_event(
                "webizen:character-action",
                &json!({ "action": "toggle-perspective" }),
            );
        }
        "char-interact" => {
            super::super::ui::emit_custom_event(
                "webizen:character-action",
                &json!({ "action": "interact" }),
            );
        }
        "char-wave" => {
            super::super::ui::emit_custom_event(
                "webizen:character-action",
                &json!({ "action": "wave" }),
            );
        }
        "goto-grounds" => {
            UI_STATE.with(|u| {
                u.borrow_mut().active_zone = "community-grounds".into();
            });
            super::super::ui::emit_custom_event(
                "webizen:tour-stop",
                &json!({ "stop": "community-grounds" }),
            );
            render_drawer();
        }
        "goto-field-studio" => {
            UI_STATE.with(|u| {
                u.borrow_mut().active_zone = "field-studio".into();
            });
            super::super::ui::emit_custom_event(
                "webizen:tour-stop",
                &json!({ "stop": "cotter-field-studio" }),
            );
            render_drawer();
        }
        "inspect-kit" => {
            civics_kit_hud::open_default_kit_inspector();
        }
        "open-noticeboard" => {
            civics_kit_hud::open_noticeboard();
        }
        "copy-place-uri" => {
            let origin = current_origin();
            let manifold = manifold_route_slug(current_manifold_id());
            let zone = UI_STATE.with(|u| {
                let mut s = u.borrow_mut();
                s.copied_uri_feedback = true;
                s.active_zone.clone()
            });
            let _ = civics_kit_hud::trigger_copy_place_uri_and_embed(
                &origin,
                manifold,
                &zone,
                civics_kit_hud::current_epoch(),
                None,
            );
            render_bar();
            render_drawer();
        }
        _ => {}
    }
    let _ = state;
}
