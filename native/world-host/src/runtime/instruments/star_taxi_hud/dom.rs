//! WASM DOM overlay mounting and painting for `#star-taxi-hud`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::model::{
    compose, compose_space_weather_card, toggle_minimized, CabinHudFrame, CabinHudInput,
    LABEL_EXPAND, LABEL_GROK, LABEL_MINIMISE, LABEL_PATH, LABEL_REGIME, LABEL_USRI,
};
use super::{
    HUD_ROOT_ID, MINIMIZE_BUTTON_ID, PANEL_COPILOT_ID, PANEL_IDS, PANEL_PATH_ID, PANEL_REGIME_ID,
    PANEL_USRI_ID, STARS_TOGGLE_BUTTON_ID, SWX_DETAILS_ID, SWX_GEOMAG_ID, SWX_MODE_BADGE_ID,
    SWX_SOLAR_WIND_ID, SWX_TOGGLE_BUTTON_ID,
};
use crate::runtime::instruments::space_weather_hud;
use std::cell::Cell;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::Element;

thread_local! {
    static LAST_IN_SPACE: Cell<bool> = const { Cell::new(false) };
}

/// Integrator: mount the overlay once from `ui.rs` `install_controls`.
pub fn install() -> Result<(), JsValue> {
    let root = element(HUD_ROOT_ID, "aside")?;
    if root.get_attribute("data-star-taxi-hud") == Some("1".into()) {
        return Ok(());
    }
    root.set_attribute("data-star-taxi-hud", "1")?;
    root.set_class_name("star-taxi-hud");
    root.set_attribute("role", "region")?;
    root.set_attribute("aria-label", "Star Taxi cabin instruments")?;
    root.set_attribute("hidden", "")?;
    root.set_text_content(None);

    let head = doc().create_element("div")?;
    head.set_class_name("star-taxi-hud-head");
    let title = doc().create_element("strong")?;
    title.set_text_content(Some("Star Taxi Cabin"));
    head.append_child(&title)?;
    let min_btn = doc().create_element("button")?;
    min_btn.set_id(MINIMIZE_BUTTON_ID);
    min_btn.set_attribute("type", "button")?;
    min_btn.set_class_name("native-pill");
    min_btn.set_text_content(Some(LABEL_MINIMISE));
    min_btn.set_attribute("aria-pressed", "false")?;
    min_btn.set_attribute("aria-label", "Minimise cabin HUD")?;
    head.append_child(&min_btn)?;
    root.append_child(&head)?;

    for (id, label) in [
        (PANEL_REGIME_ID, LABEL_REGIME),
        (PANEL_USRI_ID, LABEL_USRI),
        (PANEL_PATH_ID, LABEL_PATH),
        (PANEL_COPILOT_ID, LABEL_GROK),
    ] {
        let panel = doc().create_element("section")?;
        panel.set_id(id);
        panel.set_class_name("star-taxi-hud-panel");
        panel.set_attribute("data-panel", label.to_ascii_lowercase().as_str())?;
        panel.set_attribute("aria-label", label)?;
        panel.set_text_content(Some(label));
        root.append_child(&panel)?;
    }

    let swx_details = doc().create_element("details")?;
    swx_details.set_id(SWX_DETAILS_ID);
    swx_details.set_class_name("star-taxi-hud-swx");
    swx_details.set_attribute(
        "style",
        "margin-top:6px;padding-top:6px;border-top:1px solid rgba(213,216,181,0.22);",
    )?;
    let swx_summary = doc().create_element("summary")?;
    swx_summary.set_attribute("style", "cursor:pointer;font-weight:600;color:#b8f0d4;")?;
    swx_summary.set_text_content(Some("Heliosphere & Space Weather (Sun -> L1 -> Canberra)"));
    swx_details.append_child(&swx_summary)?;

    for (id, style) in [
        (SWX_MODE_BADGE_ID, "margin:4px 0 2px;color:#d6f5e3;font-weight:600;"),
        (SWX_SOLAR_WIND_ID, "margin:2px 0;color:#f4f1ea;"),
        (SWX_GEOMAG_ID, "margin:2px 0 6px;color:#f4d4ea;"),
    ] {
        let row = doc().create_element("div")?;
        row.set_id(id);
        row.set_attribute("style", style)?;
        swx_details.append_child(&row)?;
    }

    let swx_actions = doc().create_element("div")?;
    swx_actions.set_attribute("style", "display:flex;flex-wrap:wrap;gap:6px;")?;

    let swx_toggle_btn = doc().create_element("button")?;
    swx_toggle_btn.set_id(SWX_TOGGLE_BUTTON_ID);
    swx_toggle_btn.set_attribute("type", "button")?;
    swx_toggle_btn.set_class_name("native-pill");
    swx_toggle_btn.set_text_content(Some("Toggle CME Storm / Aurora"));
    swx_toggle_btn.set_attribute("aria-label", "Toggle CME Storm and Aurora Australis mode")?;
    swx_actions.append_child(&swx_toggle_btn)?;

    let stars_toggle_btn = doc().create_element("button")?;
    stars_toggle_btn.set_id(STARS_TOGGLE_BUTTON_ID);
    stars_toggle_btn.set_attribute("type", "button")?;
    stars_toggle_btn.set_class_name("native-pill");
    stars_toggle_btn.set_text_content(Some("Star Chart Labels"));
    stars_toggle_btn.set_attribute("aria-label", "Toggle Star Chart Labels")?;
    swx_actions.append_child(&stars_toggle_btn)?;

    swx_details.append_child(&swx_actions)?;
    root.append_child(&swx_details)?;
    refresh_space_weather_dom(LAST_IN_SPACE.with(Cell::get));

    let swx_btn_el: web_sys::HtmlElement = swx_toggle_btn.dyn_into()?;
    let swx_closure = Closure::<dyn FnMut()>::new(move || {
        let next_mode = space_weather_hud::toggle_mode();
        let snap = space_weather_hud::current_snapshot();
        let in_space = LAST_IN_SPACE.with(Cell::get);
        refresh_space_weather_dom(in_space);
        space_weather_hud::sync_aurora_veil(
            snap.aurora_australis_active(),
            snap.kp_index,
            in_space,
        );
        let detail = format!(
            r#"{{"mode":"{}","stormActive":{},"kpIndex":{:.2},"imfBzNt":{:.2},"solarWindKmS":{:.1}}}"#,
            next_mode.as_str(),
            snap.aurora_australis_active(),
            snap.kp_index,
            snap.imf_bz_nt,
            snap.solar_wind_km_s,
        );
        space_weather_hud::emit_custom_event_json(
            space_weather_hud::EVENT_SPACE_WEATHER_TOGGLE,
            &detail,
        );
    });
    swx_btn_el.set_onclick(Some(swx_closure.as_ref().unchecked_ref()));
    swx_closure.forget();

    let stars_btn_el: web_sys::HtmlElement = stars_toggle_btn.dyn_into()?;
    let stars_closure = Closure::<dyn FnMut()>::new(move || {
        let visible = space_weather_hud::toggle_star_labels();
        refresh_space_weather_dom(LAST_IN_SPACE.with(Cell::get));
        let detail = format!(r#"{{"visible":{visible}}}"#);
        space_weather_hud::emit_custom_event_json(
            space_weather_hud::EVENT_STAR_CHART_TOGGLE,
            &detail,
        );
    });
    stars_btn_el.set_onclick(Some(stars_closure.as_ref().unchecked_ref()));
    stars_closure.forget();

    let btn: web_sys::HtmlElement = min_btn.dyn_into()?;
    let closure = Closure::<dyn FnMut()>::new(move || {
        let minimized = toggle_minimized();
        if let Some(root) = doc().get_element_by_id(HUD_ROOT_ID) {
            apply_minimized_dom(&root, minimized);
        }
        if let Some(b) = doc().get_element_by_id(MINIMIZE_BUTTON_ID) {
            b.set_text_content(Some(if minimized {
                LABEL_EXPAND
            } else {
                LABEL_MINIMISE
            }));
            let _ = b.set_attribute("aria-pressed", if minimized { "true" } else { "false" });
        }
    });
    btn.set_onclick(Some(closure.as_ref().unchecked_ref()));
    closure.forget();
    Ok(())
}

/// Integrator: call from the HUD tick with live regime / USRI / path. No produce rebuild.
pub fn overlay_when_boarded(input: &CabinHudInput<'_>) -> Result<(), JsValue> {
    let _ = install();
    let frame = compose(input);
    paint(&frame)
}

pub fn sync(input: &CabinHudInput<'_>) -> Result<(), JsValue> {
    overlay_when_boarded(input)
}

fn friendly_regime_display(raw_badge: &str) -> &'static str {
    if raw_badge.ends_with("GalacticCosmos") {
        "Envelope · Milky Way Sector"
    } else if raw_badge.ends_with("HeliocentricIcrf") {
        "Envelope · Deep Space (Solar System)"
    } else if raw_badge.ends_with("PlanetaryWgs84") {
        "Envelope · Earth Orbit (10–10,000 km)"
    } else {
        "Envelope · Canberra Catchment (< 10 km)"
    }
}

fn friendly_usri_display(raw_usri: &str) -> &'static str {
    if raw_usri.contains("moon:icrf") {
        "Reference Body · Moon (Luna)"
    } else if raw_usri.contains("sun:icrf") {
        "Reference Body · Sun (Sol)"
    } else if raw_usri.contains("orbital-roadster-exhibit") {
        "Reference Body · Orbital Roadster Exhibit"
    } else if raw_usri.contains("mars:icrf") {
        "Reference Body · Mars"
    } else if raw_usri.contains("cosmos:galactic") {
        "Reference Body · Milky Way"
    } else {
        "Reference Body · Earth"
    }
}

fn friendly_path_display(raw_path: &str) -> String {
    let body = raw_path.strip_prefix("PATH ").unwrap_or(raw_path);
    format!(
        "Route · {}",
        body.replace("camp", "Camp")
            .replace("LEO", "Low Orbit")
            .replace(" -> ", " → ")
    )
}

fn friendly_copilot_display(raw_copilot: &str) -> String {
    let body = raw_copilot.strip_prefix("GROK ").unwrap_or(raw_copilot);
    body.replace("LocalEnu", "Canberra bushland")
        .replace("PlanetaryWgs84 climb", "Earth orbital climb")
        .replace("PlanetaryWgs84", "Earth orbit")
        .replace("HeliocentricIcrf", "Solar System space")
        .replace("GalacticCosmos", "Galactic space")
}

fn paint(frame: &CabinHudFrame) -> Result<(), JsValue> {
    let Some(root) = doc().get_element_by_id(HUD_ROOT_ID) else {
        return Ok(());
    };
    if frame.visible {
        root.remove_attribute("hidden")?;
    } else {
        root.set_attribute("hidden", "")?;
        return Ok(());
    }
    apply_minimized_dom(&root, frame.minimized);
    for (id, raw_val, human_val) in [
        (
            PANEL_REGIME_ID,
            frame.regime_badge.as_str(),
            friendly_regime_display(&frame.regime_badge).to_string(),
        ),
        (
            PANEL_USRI_ID,
            frame.usri_header.as_str(),
            friendly_usri_display(&frame.usri_header).to_string(),
        ),
        (
            PANEL_PATH_ID,
            frame.path_card.as_str(),
            friendly_path_display(&frame.path_card),
        ),
        (
            PANEL_COPILOT_ID,
            frame.copilot_line.as_str(),
            friendly_copilot_display(&frame.copilot_line),
        ),
    ] {
        if let Some(el) = doc().get_element_by_id(id) {
            let _ = el.set_attribute("data-raw", raw_val);
            el.set_text_content(Some(&human_val));
        }
    }
    let in_space = !frame.regime_badge.ends_with("LocalEnu");
    LAST_IN_SPACE.with(|c| c.set(in_space));
    refresh_space_weather_dom(in_space);
    let snap = space_weather_hud::current_snapshot();
    space_weather_hud::sync_aurora_veil(
        snap.aurora_australis_active(),
        snap.kp_index,
        in_space,
    );
    if let Some(btn) = doc().get_element_by_id(MINIMIZE_BUTTON_ID) {
        btn.set_text_content(Some(if frame.minimized {
            LABEL_EXPAND
        } else {
            LABEL_MINIMISE
        }));
        let _ = btn.set_attribute(
            "aria-pressed",
            if frame.minimized { "true" } else { "false" },
        );
    }
    Ok(())
}

fn refresh_space_weather_dom(_in_space: bool) {
    let card = compose_space_weather_card();
    text(SWX_MODE_BADGE_ID, &card.mode_badge);
    text(SWX_SOLAR_WIND_ID, &card.l1_line);
    text(SWX_GEOMAG_ID, &card.geomag_line);
    if let Some(b) = doc().get_element_by_id(SWX_TOGGLE_BUTTON_ID) {
        let _ = b.set_attribute("aria-pressed", if card.storm_active { "true" } else { "false" });
    }
    if let Some(b) = doc().get_element_by_id(STARS_TOGGLE_BUTTON_ID) {
        let _ = b.set_attribute(
            "aria-pressed",
            if card.star_labels_visible { "true" } else { "false" },
        );
    }
}

fn apply_minimized_dom(root: &Element, minimized: bool) {
    let _ = root.set_attribute("data-minimized", if minimized { "true" } else { "false" });
    for id in PANEL_IDS.into_iter().chain([SWX_DETAILS_ID]) {
        if let Some(panel) = doc().get_element_by_id(id) {
            if minimized {
                let _ = panel.set_attribute("hidden", "");
            } else {
                let _ = panel.remove_attribute("hidden");
            }
        }
    }
}

fn doc() -> web_sys::Document {
    web_sys::window()
        .expect("window")
        .document()
        .expect("document")
}

fn element(id: &str, tag: &str) -> Result<Element, JsValue> {
    let d = doc();
    if let Some(e) = d.get_element_by_id(id) {
        return Ok(e);
    }
    let e = d.create_element(tag)?;
    e.set_id(id);
    d.body()
        .ok_or_else(|| JsValue::from_str("No document body"))?
        .append_child(&e)?;
    Ok(e)
}

fn text(id: &str, value: &str) {
    if let Some(e) = doc().get_element_by_id(id) {
        e.set_text_content(Some(value));
    }
}
