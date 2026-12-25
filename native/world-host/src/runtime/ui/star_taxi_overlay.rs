//! Star Taxi cabin HUD overlay, camera view switcher, and charted path picker.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::events_sky::emit_custom_event;
use super::state::{read_js_string, HUD_UI};

const STAR_TAXI_PATH_PICKER_ID: &str = "star-taxi-path-picker";
const STAR_TAXI_CAM_BAR_ID: &str = "star-taxi-cam-bar";

fn sync_star_taxi_cam_buttons(active_view: &str) {
    let Some(bar) = doc().get_element_by_id(STAR_TAXI_CAM_BAR_ID) else {
        return;
    };
    if let Ok(nodes) = bar.query_selector_all("button[data-star-taxi-cam]") {
        for i in 0..nodes.length() {
            if let Some(btn) = nodes.get(i).and_then(|n| n.dyn_into::<Element>().ok()) {
                let is_active = btn
                    .get_attribute("data-star-taxi-cam")
                    .as_deref()
                    .map(|v| v.eq_ignore_ascii_case(active_view))
                    .unwrap_or(false);
                let _ = btn.set_attribute("aria-pressed", if is_active { "true" } else { "false" });
            }
        }
    }
}

pub(super) fn install_star_taxi_cabin_overlay() -> Result<(), JsValue> {
    super::super::instruments::star_taxi_hud::install()?;
    let Some(root) = doc().get_element_by_id(super::super::instruments::star_taxi_hud::HUD_ROOT_ID)
    else {
        return Ok(());
    };
    if doc().get_element_by_id(STAR_TAXI_CAM_BAR_ID).is_none() {
        let cam_row = doc().create_element("div")?;
        cam_row.set_id(STAR_TAXI_CAM_BAR_ID);
        cam_row.set_attribute("role", "group")?;
        cam_row.set_attribute("aria-label", "Star Taxi camera view")?;

        let cam_label = doc().create_element("span")?;
        cam_label.set_class_name("star-taxi-cam-label");
        cam_label.set_text_content(Some("CAM"));
        cam_row.append_child(&cam_label)?;

        for (view, label) in [
            ("chase", "Chase"),
            ("thruster", "Thruster"),
            ("cockpit", "Cockpit"),
        ] {
            let btn = doc().create_element("button")?;
            btn.set_attribute("type", "button")?;
            btn.set_class_name("native-pill star-taxi-cam-btn");
            btn.set_attribute("data-star-taxi-cam", view)?;
            btn.set_attribute("aria-pressed", if view == "chase" { "true" } else { "false" })?;
            btn.set_attribute("aria-label", &format!("Switch Star Taxi camera to {label}"))?;
            btn.set_text_content(Some(label));
            let view_name = view.to_string();
            event(btn.unchecked_ref(), "click", move |_| {
                sync_star_taxi_cam_buttons(&view_name);
                emit_custom_event("webizen:star-taxi-camera", &json!({ "view": view_name }));
            })?;
            cam_row.append_child(&btn)?;
        }

        if let Some(path_panel) =
            doc().get_element_by_id(super::super::instruments::star_taxi_hud::PANEL_PATH_ID)
        {
            let _ = root.insert_before(&cam_row, Some(&path_panel));
        } else {
            root.append_child(&cam_row)?;
        }

        if let Some(win) = web_sys::window() {
            event(win.unchecked_ref(), "webizen:star-taxi-camera", move |e| {
                if let Ok(detail) = js_sys::Reflect::get(e.as_ref(), &"detail".into()) {
                    if let Some(view) = read_js_string(&detail, "view") {
                        sync_star_taxi_cam_buttons(&view);
                    }
                }
            })?;
        }
    }
    if doc().get_element_by_id(STAR_TAXI_PATH_PICKER_ID).is_some() {
        return Ok(());
    }
    let row = doc().create_element("label")?;
    row.set_attribute("style", "display:flex;gap:8px;align-items:center;margin:4px 0 8px;")?;
    let caption = doc().create_element("span")?;
    caption.set_text_content(Some("PATH"));
    row.append_child(&caption)?;
    let select = doc().create_element("select")?;
    select.set_id(STAR_TAXI_PATH_PICKER_ID);
    select.set_attribute("aria-label", "Charted path; free-fly remains available")?;
    let free = doc().create_element("option")?;
    free.set_attribute("value", "")?;
    free.set_text_content(Some("Free-fly"));
    select.append_child(&free)?;
    fill_star_taxi_path_picker(&select)?;
    event(select.unchecked_ref(), "change", move |e| {
        if let Some(select) = e
            .target()
            .and_then(|t| t.dyn_into::<HtmlSelectElement>().ok())
        {
            let _ = super::super::play::select_charted_path(&select.value());
        }
    })?;
    row.append_child(&select)?;
    if let Some(path_panel) =
        doc().get_element_by_id(super::super::instruments::star_taxi_hud::PANEL_PATH_ID)
    {
        let _ = root.insert_before(&row, Some(&path_panel));
    } else {
        root.append_child(&row)?;
    }
    Ok(())
}

fn fill_star_taxi_path_picker(select: &Element) -> Result<(), JsValue> {
    if select.get_attribute("data-filled").as_deref() == Some("1") {
        return Ok(());
    }
    let entries = super::super::play::charted_path_picker_entries();
    if entries.is_empty() {
        return Ok(());
    }
    for (id, label) in entries {
        let option = doc().create_element("option")?;
        option.set_attribute("value", &id)?;
        option.set_text_content(Some(&label));
        select.append_child(&option)?;
    }
    select.set_attribute("data-filled", "1")?;
    Ok(())
}

pub(super) fn overlay_star_taxi_cabin_hud() {
    let live = super::super::play::cabin_hud_live();
    let chrome_hidden = HUD_UI.with(|h| h.borrow().clean_view);
    let should_show = live.boarded_craft.is_some() && !chrome_hidden;
    let was_shown = HUD_UI.with(|h| h.borrow().last_taxi_hud_visible);
    if !should_show && !was_shown {
        return;
    }
    if should_show && !was_shown {
        let narrow_viewport = web_sys::window()
            .and_then(|w| w.inner_width().ok())
            .and_then(|v| v.as_f64())
            .map(|w| w <= 820.0)
            .unwrap_or(false);
        if narrow_viewport {
            super::super::instruments::star_taxi_hud::set_minimized(true);
        }
    }
    let input = super::super::instruments::star_taxi_hud::CabinHudInput {
        boarded_craft: live.boarded_craft.as_deref(),
        regime: live.regime,
        active_ocs_frame: &live.active_ocs_frame,
        frame_usri: live.frame_usri.as_deref(),
        path_id: live.path_id.as_deref(),
        copilot_line: live.copilot_line.as_deref(),
        chrome_hidden,
    };
    let _ = super::super::instruments::star_taxi_hud::overlay_when_boarded(&input);
    HUD_UI.with(|h| h.borrow_mut().last_taxi_hud_visible = should_show);
    if should_show {
        if let Ok(Some(title_el)) =
            doc().query_selector("#star-taxi-hud .star-taxi-hud-head strong")
        {
            let want_title = if super::super::play::is_convertible_craft_flying() {
                "Aero-Orbital Nav"
            } else {
                "Star Taxi Cabin"
            };
            if title_el.text_content().as_deref() != Some(want_title) {
                title_el.set_text_content(Some(want_title));
            }
        }
        if let Some(select) = doc().get_element_by_id(STAR_TAXI_PATH_PICKER_ID) {
            let _ = fill_star_taxi_path_picker(&select);
            if let Ok(el) = select.dyn_into::<HtmlSelectElement>() {
                let want = live.path_id.as_deref().unwrap_or("");
                if el.value() != want {
                    el.set_value(want);
                }
            }
        }
    }
}
