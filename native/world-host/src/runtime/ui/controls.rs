//! World guide side panel controls, path selection, chapter switcher, and boot UI orchestration.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::anatomy_drawer::install_anatomy_drawer;
use super::hud_styles::install_compass_scale;
use super::dash_phone::install_dash_phone;
use super::diagnostics_drawer::{install_debug_drawer, install_window_debug_api};
use super::drawers::install_atlas_drawer;
use super::events_sky::refresh_streaming_status_pill;
use super::explore_hud::install_explore_hud;
use super::help_hud::install_interaction_and_help_hud;
use super::hud_listeners::install_hud_listeners;
use super::hud_sync::{start_hud_sync_loop, sync_dynamic_hud};
use super::minimap::install_corner_minimap;
use super::mode_bar::{install_mode_bar, sync_mode_ui};
use super::radial_orb::install_radial_orb_menu;
use super::star_taxi_overlay::install_star_taxi_cabin_overlay;
use super::state::{button, clean_label};
use super::stats_drawer::install_stats_drawer;
use super::touch_controls::{install_drive_touch, install_touch_joystick};
use super::tour_controls::apply_initial_hash_tour_stop;
use super::vehicle_hud::install_vehicle_cluster;

fn routes(state: &Shared, purpose: &str) -> Result<(), JsValue> {
    let order = {
        let mut w = state.borrow_mut();
        let places = w.graph.places.clone();
        let edges = w.graph.edges.clone();
        let result = eval(&mut w, "observer_path", &[places, edges, json!(purpose)])?;
        let ids: Vec<String> = serde_json::from_value(result).map_err(err)?;
        let expected: BTreeSet<String> = w
            .graph
            .places
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|p| p["id"].as_str().map(String::from))
            .collect();
        if ids.len() != expected.len() || ids.iter().cloned().collect::<BTreeSet<_>>() != expected {
            return Err(err(
                "Vibe observer path must preserve every public place exactly once",
            ));
        }
        w.receipt["purpose"] = json!(purpose);
        w.receipt["path"] = json!(ids);
        ids
    };
    let list = doc()
        .get_element_by_id("native-place-list")
        .ok_or(err("No place controls"))?;
    list.set_text_content(None);
    for id in &order {
        let title = clean_label(
            state
                .borrow()
                .graph
                .places
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["id"].as_str() == Some(id))
                .and_then(|p| p["title"].as_str())
                .unwrap_or(id),
        )
        .to_string();
        let b = button(&list, &title)?;
        let id = id.clone();
        let state = state.clone();
        event(b.unchecked_ref(), "click", move |_| {
            if let Err(e) = place(&mut state.borrow_mut(), &id) {
                show_error(e)
            }
        })?;
    }
    Ok(())
}

pub(in super::super) fn set_purpose(state: &Shared, purpose: &str) -> Result<(), JsValue> {
    routes(state, purpose)
}

fn install_historical_epoch_bar(state: &Shared) -> Result<(), JsValue> {
    super::super::history_dossier::install_spatio_temporal_navigator(state)
}

pub(in super::super) fn install_controls(state: &Shared) -> Result<(), JsValue> {
    if state.borrow().receipt["presentation_settings"]["scene_mode"] == "reference-model" {
        return super::reference::install(state);
    }
    let ui = element("native-world-ui", "aside")?;
    ui.set_attribute("aria-label", "Explore the spatial field study")?;
    ui.set_class_name("native-panel");
    ui.set_attribute("hidden", "")?;
    let h = doc().create_element("h1")?;
    h.set_text_content(Some("Field studies & shared inquiry"));
    ui.append_child(&h)?;
    if super::super::instances::historical_epoch_year().is_some() {
        install_historical_epoch_bar(state)?;
    }
    let label = doc().create_element("label")?;
    label.set_text_content(Some("Choose a path "));
    let select = doc().create_element("select")?;
    select.set_id("native-purpose");
    for (value, name) in [
        ("learn", "Understand the ecosystem"),
        ("research", "Explore the evidence"),
        ("create", "Make something"),
        ("participate", "Take part"),
    ] {
        let o = doc().create_element("option")?;
        o.set_attribute("value", value)?;
        o.set_text_content(Some(name));
        select.append_child(&o)?;
    }
    label.append_child(&select)?;
    ui.append_child(&label)?;
    let s = state.clone();
    event(select.unchecked_ref(), "change", move |e| {
        if let Some(select) = e
            .target()
            .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
        {
            if let Err(e) = routes(&s, &select.value()) {
                show_error(e)
            }
        }
    })?;
    let list = doc().create_element("nav")?;
    list.set_id("native-place-list");
    list.set_class_name("native-controls");
    list.set_attribute("aria-label", "Places to explore")?;
    ui.append_child(&list)?;
    let title = doc().create_element("h2")?;
    title.set_id("native-place-title");
    ui.append_child(&title)?;
    let about = doc().create_element("details")?;
    about.set_id("native-place-details");
    let summary = doc().create_element("summary")?;
    summary.set_text_content(Some("About this place"));
    about.append_child(&summary)?;
    let description = doc().create_element("p")?;
    description.set_id("native-place-description");
    about.append_child(&description)?;
    ui.append_child(&about)?;
    let reading = doc().create_element("a")?;
    reading.set_id("native-reading");
    reading.set_class_name("native-reading");
    reading.set_attribute("href", "/publication/reading.html")?;
    reading.set_text_content(Some("Read about this place"));
    ui.append_child(&reading)?;
    super::download::install(&ui)?;
    super::cartridge_deck_ui::install_cartridge_deck(&ui, state)?;
    let camp_actions: Vec<(String, String, String)> = state
        .borrow()
        .macros
        .as_ref()
        .map(|live| {
            live.actions()
                .iter()
                .map(|a| (a.id.clone(), a.label.clone(), live.panel_label().to_string()))
                .collect()
        })
        .unwrap_or_default();
    if !camp_actions.is_empty() {
        let camp = doc().create_element("nav")?;
        camp.set_id("native-camp-controls");
        camp.set_class_name("native-controls");
        camp.set_attribute("aria-label", &camp_actions[0].2)?;
        for (id, label, _) in camp_actions {
            let b = button(&camp, &label)?;
            let s = state.clone();
            event(b.unchecked_ref(), "click", move |_| {
                if let Err(e) = super::super::macros::fire(&mut s.borrow_mut(), &id) {
                    show_error(e)
                }
            })?;
        }
        ui.append_child(&camp)?;
    }
    let camera_controls = doc().create_element("nav")?;
    camera_controls.set_id("native-camera-controls");
    camera_controls.set_class_name("native-camera-controls");
    camera_controls.set_attribute("aria-label", "Camera controls")?;
    for (label, glyph, dy) in [
        ("Move closer", "+", -200.),
        ("Move further away", "-", 200.),
    ] {
        let b = button(&camera_controls, glyph)?;
        b.set_attribute("aria-label", label)?;
        b.set_attribute("title", label)?;
        let s = state.clone();
        event(b.unchecked_ref(), "click", move |_| {
            if let Err(e) = camera_input(&mut s.borrow_mut(), "zoom", 0., dy) {
                show_error(e)
            }
        })?;
    }
    ui.append_child(&camera_controls)?;
    let motion = doc().create_element("label")?;
    let check = doc()
        .create_element("input")?
        .dyn_into::<HtmlInputElement>()?;
    check.set_type("checkbox");
    check.set_checked(state.borrow().reduced);
    motion.append_child(&check)?;
    let motion_text = doc().create_element("span")?;
    motion_text.set_text_content(Some(" Reduce motion"));
    motion.append_child(&motion_text)?;
    ui.append_child(&motion)?;
    let s = state.clone();
    event(check.unchecked_ref(), "change", move |e| {
        if let Some(input) = e
            .target()
            .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
        {
            let mut w = s.borrow_mut();
            w.reduced = input.checked();
            let reduced = w.reduced;
            w.portal.set_animation_reduced_motion(reduced);
            w.camera = w.goal.clone();
            if let Err(e) = set_camera(&mut w) {
                show_error(e)
            }
        }
    })?;
    let help = doc().create_element("p")?;
    help.set_text_content(Some("Modes: 1 Observe, 2 Walk, 3 Fly, F Drive. WASD or Arrow keys move/drive; drag to look; V toggles 1st/3rd person; Shift sprints; Space hops, ascends, or handbrakes; Q or Ctrl descends; E inspects; R toggles Rhizosphere X-Ray; U toggles Clean View; Backspace recovers vehicle; Escape returns to Observe."));
    about.append_child(&help)?;
    let journey = doc().create_element("details")?;
    let summary = doc().create_element("summary")?;
    summary.set_text_content(Some("Landscape chapters"));
    journey.append_child(&summary)?;
    let chapters = state.borrow().graph.chapters.clone();
    let selector = doc().create_element("select")?;
    selector.set_id("native-chapter");
    selector.set_attribute("aria-label", "Landscape chapter")?;
    let initial = doc().create_element("option")?;
    initial.set_attribute("value", "")?;
    initial.set_text_content(Some("Choose a landscape chapter"));
    selector.append_child(&initial)?;
    for c in chapters.as_array().unwrap() {
        let option = doc().create_element("option")?;
        option.set_attribute("value", c["id"].as_str().unwrap_or(""))?;
        option.set_text_content(c["title"].as_str().map(clean_label));
        selector.append_child(&option)?;
    }
    journey.append_child(&selector)?;
    for (id, tag) in [
        ("native-chapter-title", "h3"),
        ("native-chapter-copy", "p"),
        ("native-chapter-months", "p"),
    ] {
        let item = doc().create_element(tag)?;
        item.set_id(id);
        journey.append_child(&item)?;
    }
    let s = state.clone();
    event(selector.unchecked_ref(), "change", move |e| {
        if let Some(select) = e
            .target()
            .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
        {
            if !select.value().is_empty() {
                if let Err(e) = apply_chapter(&mut s.borrow_mut(), &select.value()) {
                    show_error(e)
                }
            }
        }
    })?;
    let method = doc().create_element("p")?;
    method.set_text_content(Some(&state.borrow().graph.chapter_method));
    journey.append_child(&method)?;
    ui.append_child(&journey)?;
    routes(state, "learn")?;
    initialise_selection(state)?;
    // On-foot keyboard locomotion & posture keys are handled centrally in capture-phase
    // by `play.rs` + `input.rs` on `window` so toggle keys (`V`/`C`/`X`) never double-fire.
    install_compass_scale()?;
    super::super::rdf_diagnostics::install_download_indicator_hud();
    install_mode_bar(state)?;
    install_anatomy_drawer(state)?;
    install_atlas_drawer()?;
    install_interaction_and_help_hud(state)?;
    install_touch_joystick()?;
    install_vehicle_cluster(state)?;
    install_drive_touch()?;
    install_explore_hud(state)?;
    install_dash_phone()?;
    install_corner_minimap()?;
    install_stats_drawer()?;
    install_debug_drawer()?;
    install_window_debug_api()?;
    install_hud_listeners(state)?;
    install_star_taxi_cabin_overlay()?;
    if let Some(win) = web_sys::window() {
        install_radial_orb_menu(&doc(), &win)?;
    }
    apply_initial_hash_tour_stop(state)?;
    sync_mode_ui(
        super::super::locomotion::current_mode(),
        super::super::locomotion::rhizosphere_xray_active(),
    );
    sync_dynamic_hud(state);
    super::vibe_hud::sync_vibe_hud_layout(state, true);
    super::vibe_hud::ensure_live_hud_vibe_loaded(state.clone());
    refresh_streaming_status_pill(&state.borrow());
    start_hud_sync_loop(state)?;
    Ok(())
}

fn apply_chapter(w: &mut World, id: &str) -> Result<(), JsValue> {
    let chapters = w.graph.chapters.clone();
    let chosen = eval(w, "chapter_settings", &[chapters, json!(id)])?;
    if chosen["id"].as_str() != Some(id) {
        return Err(err("Vibe chapter selection did not resolve"));
    }
    text(
        "native-chapter-title",
        clean_label(chosen["title"].as_str().unwrap_or("")),
    );
    text(
        "native-chapter-copy",
        clean_label(chosen["landscape_copy"].as_str().unwrap_or("")),
    );
    if let Some(months) = chosen["month_bands"].as_array() {
        text(
            "native-chapter-months",
            &months
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", "),
        );
    }
    if !chosen["sky_colour"].is_null() {
        let colour: [f64; 4] = serde_json::from_value(chosen["sky_colour"].clone()).map_err(err)?;
        if !colour
            .iter()
            .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
        {
            return Err(err("Invalid chapter sky colour"));
        }
        w.portal
            .set_clear_color(colour[0], colour[1], colour[2], colour[3]);
    }
    if !chosen["sun"].is_null() {
        let sun: [f32; 5] = serde_json::from_value(chosen["sun"].clone()).map_err(err)?;
        if !sun.iter().all(|v| v.is_finite()) {
            return Err(err("Invalid chapter lighting"));
        }
        w.portal
            .set_lighting(sun[0], sun[1], sun[2], sun[3], sun[4]);
    }
    w.receipt["chapter"] = chosen;
    Ok(())
}

fn initialise_selection(state: &Shared) -> Result<(), JsValue> {
    let location = js_sys::Reflect::get(&web_sys::window().unwrap(), &"location".into())?;
    let hash = js_sys::Reflect::get(&location, &"hash".into())?
        .as_string()
        .unwrap_or_default();
    let requested = hash.trim_start_matches('#');
    let has_requested_place = !requested.is_empty() && {
        let w = state.borrow();
        w.graph
            .places
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["id"].as_str() == Some(requested))
    };
    if has_requested_place {
        place(&mut state.borrow_mut(), requested)?;
    } else {
        let mut w = state.borrow_mut();
        let rect = w.canvas.get_bounding_client_rect();
        let aspect = rect.width().max(1.) / rect.height().max(1.);
        let cam_json = serde_json::to_value(&w.camera).map_err(err)?;
        let fitted = eval(&mut w, "fit_view", &[cam_json, json!(aspect)])?;
        let mut fitted_cam: Camera = serde_json::from_value(fitted).map_err(err)?;
        fitted_cam.yaw = wrap_angle_pi_f32(fitted_cam.yaw);
        fitted_cam.validate().map_err(err)?;
        w.portal.set_camera_fov(45.0);
        w.camera = fitted_cam.clone();
        w.goal = fitted_cam;
        set_camera(&mut w)?;
        text("native-place-title", "Field Studio");
    }
    let query = js_sys::Reflect::get(&location, &"search".into())?
        .as_string()
        .unwrap_or_default();
    if let Some(chapter) = query
        .trim_start_matches('?')
        .split('&')
        .filter_map(|v| v.split_once('='))
        .find_map(|(key, value)| if key == "chapter" { Some(value) } else { None })
    {
        let valid = state
            .borrow()
            .graph
            .chapters
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["id"].as_str() == Some(chapter));
        if valid {
            if let Some(selector) = doc()
                .get_element_by_id("native-chapter")
                .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
            {
                selector.set_value(chapter);
            }
            apply_chapter(&mut state.borrow_mut(), chapter)?;
        }
    }
    Ok(())
}
