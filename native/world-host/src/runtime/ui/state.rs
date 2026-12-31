// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Shared UI state, JS property readers, clean-view state, and DOM convenience helpers.

use super::super::*;
use super::drawers::{set_active_top_drawer, set_atlas_drawer_open};
use super::events_sky::emit_custom_event;
use super::radial_orb::close_radial_orb;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TopDrawer {
    Tour,
    DashPhone,
    FieldGuide,
    Stats,
    Debug,
    WorldPanel,
}

#[derive(Default)]
pub(super) struct HudUiState {
    pub(super) clean_view: bool,
    pub(super) help_open: bool,
    pub(super) last_heading_text: String,
    pub(super) last_zone_text: String,
    pub(super) last_ocs_text: String,
    pub(super) last_ocs_regime: String,
    pub(super) last_compass_aria_space: Option<bool>,
    pub(super) last_drive_active: Option<bool>,
    pub(super) last_mode_ui_sig: Option<(u8, bool, bool, bool, bool, bool)>,
    pub(super) last_taxi_hud_visible: bool,
    pub(super) last_speed_text: String,
    pub(super) last_speed_unit_text: String,
    pub(super) last_speed_pct: u8,
    pub(super) last_stage_slug: String,
    pub(super) last_stage_label: String,
    pub(super) last_gear_text: String,
    pub(super) last_pitch_text: String,
    pub(super) last_roll_text: String,
    pub(super) last_traction_text: String,
    pub(super) last_hitch_attached: Option<bool>,
    pub(super) last_lights_on: Option<bool>,
    pub(super) last_cam_text: String,
    pub(super) last_craft_flight: Option<bool>,
    pub(super) last_warp_engaged: Option<bool>,
    pub(super) last_prompt_sig: String,
    pub(super) last_minimap_sig: String,
    pub(super) last_minimap_title: String,
    pub(super) anatomy_subject_id: String,
    pub(super) anatomy_selected_organ: String,
}

#[derive(Default)]
pub(super) struct TouchDriveState {
    pub(super) left: bool,
    pub(super) right: bool,
    pub(super) brake: bool,
    pub(super) accel: bool,
    pub(super) pointers: [Option<i32>; 4],
}

thread_local! {
    pub(super) static HUD_UI: RefCell<HudUiState> = RefCell::new(HudUiState::default());
    pub(super) static TOUCH_DRIVE: RefCell<TouchDriveState> = RefCell::new(TouchDriveState::default());
    pub(super) static CELESTIAL_SKY: RefCell<super::super::celestial_sky::SkySession> =
        RefCell::new(super::super::celestial_sky::SkySession::new());
}

pub(super) fn clean_label(s: &str) -> &str {
    let trimmed = s.trim();
    if let Some(stripped) = trimmed
        .strip_suffix("@en-AU")
        .or_else(|| trimmed.strip_suffix("@en-au"))
        .or_else(|| trimmed.strip_suffix("@en-GB"))
        .or_else(|| trimmed.strip_suffix("@en-US"))
        .or_else(|| trimmed.strip_suffix("@en"))
    {
        stripped.trim_end()
    } else {
        trimmed
    }
}

pub(super) fn normalize_play_toggle_label(d: &web_sys::Document) {
    if let Some(play_btn) = d.get_element_by_id("native-play-toggle") {
        let pressed = play_btn.get_attribute("aria-pressed").as_deref() == Some("true");
        let txt = play_btn.text_content();
        if pressed || txt.as_deref() == Some("Observe") {
            if txt.as_deref() != Some("Exit Play") {
                play_btn.set_text_content(Some("Exit Play"));
            }
            let _ = play_btn.set_attribute("aria-label", "Exit play mode and return to observe");
        }
    }
}

pub(super) fn is_element_open(d: &web_sys::Document, id: &str) -> bool {
    d.get_element_by_id(id)
        .map(|el| !el.has_attribute("hidden"))
        .unwrap_or(false)
}

pub(super) fn any_right_drawer_open(d: &web_sys::Document) -> bool {
    let explorer_open = {
        #[cfg(target_arch = "wasm32")]
        {
            super::super::explorer_ui::is_drawer_open()
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            false
        }
    };
    explorer_open
        || is_element_open(d, "native-dash-phone")
        || is_element_open(d, "native-anatomy-drawer")
        || is_element_open(d, "native-atlas-drawer")
        || is_element_open(d, "webizen-explorer-drawer")
        || is_element_open(d, "native-explorer-drawer")
        || is_element_open(d, "native-inspect-dialog")
        || is_element_open(d, "native-play-toolbox")
}

pub(super) fn sync_minimap_visibility() {
    let d = doc();
    let Some(mm) = d.get_element_by_id("native-minimap") else {
        return;
    };
    let should_hide =
        is_clean_view() || any_right_drawer_open(&d) || is_element_open(&d, "native-atlas-drawer");
    if should_hide {
        let _ = mm.set_attribute("hidden", "");
        if let Ok(style) = js_sys::Reflect::get(mm.as_ref(), &"style".into()) {
            if let Ok(set_prop) = js_sys::Reflect::get(&style, &"setProperty".into()) {
                if let Some(f) = wasm_bindgen::JsCast::dyn_ref::<js_sys::Function>(&set_prop) {
                    let _ = f.call3(&style, &"display".into(), &"none".into(), &"important".into());
                }
            }
        }
    } else {
        let _ = mm.remove_attribute("hidden");
        #[cfg(target_arch = "wasm32")]
        super::vibe_hud::request_vibe_hud_refresh();
    }
}

pub(in super::super) fn button(parent: &Element, label: &str) -> Result<Element, JsValue> {
    let b = doc().create_element("button")?;
    b.set_attribute("type", "button")?;
    b.set_text_content(Some(label));
    parent.append_child(&b)?;
    Ok(b)
}

pub(super) fn is_driving_now() -> bool {
    super::super::locomotion::current_mode() == super::super::locomotion::MovementMode::DriveVehicle
        || super::super::play::is_vehicle_active()
        || read_vehicle_active_js()
}

pub(super) fn read_vehicle_active_js() -> bool {
    let veh = read_window_global("__webizenVehicleState");
    read_js_bool(&veh, "active")
        .or_else(|| read_js_bool(&veh, "driving"))
        .unwrap_or(false)
}

pub(in super::super) fn is_clean_view() -> bool {
    HUD_UI.with(|h| h.borrow().clean_view)
}

pub(in super::super) fn toggle_clean_view() -> bool {
    let next = !is_clean_view();
    set_clean_view(next);
    next
}

pub(in super::super) fn set_clean_view(active: bool) {
    HUD_UI.with(|h| {
        h.borrow_mut().clean_view = active;
    });
    super::super::play::html_class(active, "clean-view");
    #[cfg(target_arch = "wasm32")]
    super::super::explorer_ui::sync_clean_view(active);
    if active {
        set_active_top_drawer(None, false);
        super::help_hud::set_help_modal_open(false);
        super::anatomy_drawer::set_anatomy_drawer_open(false);
        set_atlas_drawer_open(false);
        close_radial_orb();
    }
    sync_minimap_visibility();
    if let Some(btn) = doc().get_element_by_id("native-clean-view-toggle") {
        btn.set_text_content(Some(if active { "Show HUD" } else { "Clean View" }));
        let _ = btn.set_attribute("aria-pressed", if active { "true" } else { "false" });
        let _ = btn.set_attribute(
            "aria-label",
            if active {
                "Restore HUD chrome (key U)"
            } else {
                "Hide HUD chrome for unobstructed sightseeing (key U)"
            },
        );
    }
    text(
        "native-world-status",
        if active {
            "Clean View active: press U or Show HUD to restore controls."
        } else {
            "HUD controls restored."
        },
    );
    emit_custom_event("webizen:clean-view-toggle", &json!({ "clean_view": active }));
}

pub(in super::super) fn set_text_if_present(id: &str, value: &str) {
    if let Some(el) = doc().get_element_by_id(id) {
        el.set_text_content(Some(value));
    }
}

pub(super) fn read_window_global(key: &str) -> JsValue {
    web_sys::window()
        .and_then(|win| js_sys::Reflect::get(&win, &key.into()).ok())
        .unwrap_or(JsValue::UNDEFINED)
}

pub(super) fn read_js_string(obj: &JsValue, key: &str) -> Option<String> {
    if obj.is_null() || obj.is_undefined() || !obj.is_object() {
        return None;
    }
    js_sys::Reflect::get(obj, &key.into())
        .ok()
        .and_then(|v| v.as_string())
        .filter(|s| !s.trim().is_empty())
}

pub(super) fn read_js_bool(obj: &JsValue, key: &str) -> Option<bool> {
    if obj.is_null() || obj.is_undefined() || !obj.is_object() {
        return None;
    }
    js_sys::Reflect::get(obj, &key.into())
        .ok()
        .and_then(|v| v.as_bool())
}

pub(super) fn read_js_usize(obj: &JsValue, key: &str) -> Option<usize> {
    if obj.is_null() || obj.is_undefined() || !obj.is_object() {
        return None;
    }
    js_sys::Reflect::get(obj, &key.into())
        .ok()
        .and_then(|v| v.as_f64())
        .filter(|n| n.is_finite() && *n >= 0.0)
        .map(|n| n as usize)
}

pub(super) fn read_js_f64(obj: &JsValue, key: &str) -> Option<f64> {
    if obj.is_null() || obj.is_undefined() || !obj.is_object() {
        return None;
    }
    js_sys::Reflect::get(obj, &key.into())
        .ok()
        .and_then(|v| v.as_f64())
        .filter(|n| n.is_finite())
}

pub(super) fn read_js_prop(obj: &JsValue, key: &str) -> JsValue {
    if obj.is_null() || obj.is_undefined() || !obj.is_object() {
        return JsValue::UNDEFINED;
    }
    js_sys::Reflect::get(obj, &JsValue::from_str(key)).unwrap_or(JsValue::UNDEFINED)
}

pub(super) fn read_js_u64(obj: &JsValue, key: &str) -> Option<u64> {
    read_js_f64(obj, key)
        .filter(|n| *n >= 0.0)
        .map(|n| n.round() as u64)
}
