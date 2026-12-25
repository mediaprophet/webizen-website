mod download;
mod reference;
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TopDrawer {
    Tour,
    DashPhone,
    FieldGuide,
    Stats,
    Debug,
    WorldPanel,
}

#[derive(Default)]
struct HudUiState {
    clean_view: bool,
    help_open: bool,
    last_heading_text: String,
    last_zone_text: String,
    last_ocs_text: String,
    last_ocs_regime: String,
    last_compass_aria_space: Option<bool>,
    last_drive_active: Option<bool>,
    last_mode_ui_sig: Option<(u8, bool, bool, bool, bool, bool)>,
    last_taxi_hud_visible: bool,
    last_speed_text: String,
    last_speed_unit_text: String,
    last_speed_pct: u8,
    last_stage_slug: String,
    last_stage_label: String,
    last_gear_text: String,
    last_pitch_text: String,
    last_roll_text: String,
    last_traction_text: String,
    last_hitch_attached: Option<bool>,
    last_lights_on: Option<bool>,
    last_cam_text: String,
    last_craft_flight: Option<bool>,
    last_warp_engaged: Option<bool>,
    last_prompt_sig: String,
    last_minimap_sig: String,
    last_minimap_title: String,
    anatomy_subject_id: String,
    anatomy_selected_organ: String,
}

fn clean_label(s: &str) -> &str {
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

fn normalize_play_toggle_label(d: &web_sys::Document) {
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

fn is_element_open(d: &web_sys::Document, id: &str) -> bool {
    d.get_element_by_id(id)
        .map(|el| !el.has_attribute("hidden"))
        .unwrap_or(false)
}

fn any_right_drawer_open(d: &web_sys::Document) -> bool {
    let explorer_open = {
        #[cfg(target_arch = "wasm32")]
        {
            super::explorer_ui::is_drawer_open()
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

fn sync_minimap_visibility() {
    let d = doc();
    let Some(mm) = d.get_element_by_id("native-minimap") else {
        return;
    };
    let should_hide = is_clean_view() || any_right_drawer_open(&d);
    if should_hide {
        let _ = mm.set_attribute("hidden", "");
    } else {
        let _ = mm.remove_attribute("hidden");
    }
}

#[derive(Default)]
struct TouchDriveState {
    left: bool,
    right: bool,
    brake: bool,
    accel: bool,
    pointers: [Option<i32>; 4],
}

thread_local! {
    static HUD_UI: RefCell<HudUiState> = RefCell::new(HudUiState::default());
    static TOUCH_DRIVE: RefCell<TouchDriveState> = RefCell::new(TouchDriveState::default());
    static CELESTIAL_SKY: RefCell<super::celestial_sky::SkySession> =
        RefCell::new(super::celestial_sky::SkySession::new());
}

pub(super) fn button(parent: &Element, label: &str) -> Result<Element, JsValue> {
    let b = doc().create_element("button")?;
    b.set_attribute("type", "button")?;
    b.set_text_content(Some(label));
    parent.append_child(&b)?;
    Ok(b)
}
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
pub(super) fn set_purpose(state: &Shared, purpose: &str) -> Result<(), JsValue> {
    routes(state, purpose)
}

fn install_historical_epoch_bar(state: &Shared) -> Result<(), JsValue> {
    super::history_dossier::install_spatio_temporal_navigator(state)
}

pub(super) fn install_controls(state: &Shared) -> Result<(), JsValue> {
    if state.borrow().receipt["presentation_settings"]["scene_mode"] == "reference-model" {
        return reference::install(state);
    }
    let ui = element("native-world-ui", "aside")?;
    ui.set_attribute("aria-label", "Explore the spatial field study")?;
    ui.set_class_name("native-panel");
    ui.set_attribute("hidden", "")?;
    let h = doc().create_element("h1")?;
    h.set_text_content(Some("Field studies & shared inquiry"));
    ui.append_child(&h)?;
    if super::instances::historical_epoch_year().is_some() {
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
    download::install(&ui)?;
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
                if let Err(e) = super::macros::fire(&mut s.borrow_mut(), &id) {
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
    super::rdf_diagnostics::install_download_indicator_hud();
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
        super::locomotion::current_mode(),
        super::locomotion::rhizosphere_xray_active(),
    );
    sync_dynamic_hud(state);
    refresh_streaming_status_pill(&state.borrow());
    start_hud_sync_loop(state)?;
    Ok(())
}

fn is_driving_now() -> bool {
    super::locomotion::current_mode() == super::locomotion::MovementMode::DriveVehicle
        || super::play::is_vehicle_active()
        || read_vehicle_active_js()
}

pub(super) fn is_clean_view() -> bool {
    HUD_UI.with(|h| h.borrow().clean_view)
}

pub(super) fn toggle_clean_view() -> bool {
    let next = !is_clean_view();
    set_clean_view(next);
    next
}

pub(super) fn set_clean_view(active: bool) {
    HUD_UI.with(|h| {
        h.borrow_mut().clean_view = active;
    });
    super::play::html_class(active, "clean-view");
    #[cfg(target_arch = "wasm32")]
    super::explorer_ui::sync_clean_view(active);
    if active {
        set_active_top_drawer(None, false);
        set_help_modal_open(false);
        set_anatomy_drawer_open(false);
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

const STAR_TAXI_PATH_PICKER_ID: &str = "star-taxi-path-picker";
const STAR_TAXI_CAM_BAR_ID: &str = "star-taxi-cam-bar";
const RADIAL_ORB_ID: &str = "native-radial-orb";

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

fn install_star_taxi_cabin_overlay() -> Result<(), JsValue> {
    super::instruments::star_taxi_hud::install()?;
    let Some(root) = doc().get_element_by_id(super::instruments::star_taxi_hud::HUD_ROOT_ID) else {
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
            doc().get_element_by_id(super::instruments::star_taxi_hud::PANEL_PATH_ID)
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
            let _ = super::play::select_charted_path(&select.value());
        }
    })?;
    row.append_child(&select)?;
    if let Some(path_panel) =
        doc().get_element_by_id(super::instruments::star_taxi_hud::PANEL_PATH_ID)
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
    let entries = super::play::charted_path_picker_entries();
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

fn overlay_star_taxi_cabin_hud() {
    let live = super::play::cabin_hud_live();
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
            super::instruments::star_taxi_hud::set_minimized(true);
        }
    }
    let input = super::instruments::star_taxi_hud::CabinHudInput {
        boarded_craft: live.boarded_craft.as_deref(),
        regime: live.regime,
        active_ocs_frame: &live.active_ocs_frame,
        frame_usri: live.frame_usri.as_deref(),
        path_id: live.path_id.as_deref(),
        copilot_line: live.copilot_line.as_deref(),
        chrome_hidden,
    };
    let _ = super::instruments::star_taxi_hud::overlay_when_boarded(&input);
    HUD_UI.with(|h| h.borrow_mut().last_taxi_hud_visible = should_show);
    if should_show {
        if let Ok(Some(title_el)) = doc().query_selector("#star-taxi-hud .star-taxi-hud-head strong") {
            let want_title = if super::play::is_convertible_craft_flying() {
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

fn close_radial_orb() {
    let Some(orb) = doc().get_element_by_id(RADIAL_ORB_ID) else {
        return;
    };
    let _ = orb.set_attribute("data-open", "false");
    let _ = orb.set_attribute("hidden", "");
}

fn radial_orb_pills_for_kind(kind: &str) -> &'static [(&'static str, &'static str)] {
    match kind.trim().to_ascii_lowercase().as_str() {
        "vehicle" => &[
            ("Drive (F)", "drive"),
            ("Hitch / Unhitch", "hitch"),
            ("Lights (L)", "lights"),
            ("Inspect", "inspect"),
        ],
        "camper" => &[
            ("Pack / Deploy Camp", "pack-camp"),
            ("Hitch to Car", "hitch"),
            ("Inspect", "inspect"),
            ("Community Grounds", "community-grounds"),
        ],
        "camp-gear" => &[
            ("Pack / Deploy Gear", "pack-camp"),
            ("Inspect", "inspect"),
        ],
        "explorer" => &[
            ("My Anatomy Dyad", "anatomy"),
            ("Inspect", "inspect"),
        ],
        "fauna" => &[
            ("Inspect Species", "inspect"),
            ("Anatomy Layer", "anatomy"),
        ],
        "flora" => &[
            ("Inspect Species", "inspect"),
            ("Rhizosphere X-Ray", "rhizosphere"),
            ("Anatomy Layer", "anatomy"),
        ],
        "structure" => &[
            ("Inspect Structure", "inspect"),
            ("Community Grounds", "community-grounds"),
        ],
        _ => &[("Inspect", "inspect")],
    }
}

fn normalize_radial_epistemic(raw: &str) -> (&'static str, String) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return ("empirical", "EMPIRICAL".to_string());
    }
    let norm = trimmed.to_ascii_lowercase().replace(['_', '-'], " ");
    match norm.as_str() {
        "empirical" | "calibratedmeasurement" | "calibrated measurement" | "measured gis"
        | "measured" => ("empirical", "EMPIRICAL".to_string()),
        "model estimate" | "biophysical prospect" => ("model-estimate", "MODEL ESTIMATE".to_string()),
        "hypothesis" => ("hypothesis", "HYPOTHESIS".to_string()),
        "counterfactual" => ("counterfactual", "COUNTERFACTUAL".to_string()),
        "fictional" | "canonlore" | "canon lore" => ("fictional", "FICTIONAL".to_string()),
        _ => ("empirical", trimmed.replace('_', " ").to_ascii_uppercase()),
    }
}

fn install_radial_orb_menu(
    doc: &web_sys::Document,
    win: &web_sys::Window,
) -> Result<(), JsValue> {
    if doc.get_element_by_id(RADIAL_ORB_ID).is_some() {
        return Ok(());
    }
    let orb = doc.create_element("div")?;
    orb.set_id(RADIAL_ORB_ID);
    orb.set_attribute("role", "menu")?;
    orb.set_attribute("aria-label", "Poet contextual activity orb")?;
    orb.set_attribute("data-open", "false")?;
    orb.set_attribute("hidden", "")?;
    if let Some(body) = doc.body() {
        body.append_child(&orb)?;
    }

    event(orb.unchecked_ref(), "click", move |e| {
        let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        let mut cur = Some(target);
        while let Some(el) = cur {
            if el.get_attribute("data-orb-close").as_deref() == Some("1") {
                e.stop_propagation();
                close_radial_orb();
                return;
            }
            if let Some(action) = el.get_attribute("data-orb-action") {
                e.stop_propagation();
                let asset_id = el.get_attribute("data-orb-asset-id").unwrap_or_default();
                let label = el.get_attribute("data-orb-label").unwrap_or_default();
                emit_custom_event(
                    "webizen:orb-action",
                    &json!({
                        "action": action,
                        "asset_id": asset_id,
                        "label": label,
                    }),
                );
                close_radial_orb();
                return;
            }
            if el.id() == RADIAL_ORB_ID {
                break;
            }
            cur = el.parent_element();
        }
    })?;

    let doc_open = doc.clone();
    let win_open = win.clone();
    event(win.unchecked_ref(), "webizen:radial-orb-open", move |e| {
        let Ok(detail) = js_sys::Reflect::get(e.as_ref(), &"detail".into()) else {
            return;
        };
        let Some(orb) = doc_open.get_element_by_id(RADIAL_ORB_ID) else {
            return;
        };
        let vw = win_open
            .inner_width()
            .ok()
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(1280.0);
        let vh = win_open
            .inner_height()
            .ok()
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(720.0);
        let raw_x = read_js_f64(&detail, "x").unwrap_or(vw * 0.5);
        let raw_y = read_js_f64(&detail, "y").unwrap_or(vh * 0.5);
        let cx = if vw <= 312.0 {
            vw * 0.5
        } else {
            raw_x.clamp(156.0, vw - 156.0)
        };
        let cy = if vh <= 312.0 {
            vh * 0.5
        } else {
            raw_y.clamp(156.0, vh - 156.0)
        };
        let asset_id = read_js_string(&detail, "asset_id").unwrap_or_default();
        let label_raw = read_js_string(&detail, "label").unwrap_or_else(|| "Object".to_string());
        let label = clean_label(&label_raw).to_string();
        let kind = read_js_string(&detail, "kind").unwrap_or_default();
        let epistemic_raw = read_js_string(&detail, "epistemic").unwrap_or_default();
        let (epistemic_slug, epistemic_label) = normalize_radial_epistemic(&epistemic_raw);
        let ocs_coords = read_js_string(&detail, "ocs_coords").unwrap_or_default();

        orb.set_text_content(None);
        let _ = orb.set_attribute("data-asset-id", &asset_id);
        let _ = orb.set_attribute("data-kind", &kind);
        let _ = orb.set_attribute("data-epistemic", epistemic_slug);
        let _ = orb.set_attribute("style", &format!("left:{cx:.1}px;top:{cy:.1}px;"));

        if let Ok(ring) = doc_open.create_element("div") {
            ring.set_class_name("radial-orb-ring");
            let _ = ring.set_attribute("aria-hidden", "true");
            let _ = orb.append_child(&ring);
        }

        if let Ok(ep_wrap) = doc_open.create_element("div") {
            ep_wrap.set_class_name("radial-orb-epistemic-wrap");
            let _ = ep_wrap.set_attribute("aria-label", &format!("Epistemic 10D class: {epistemic_label}"));
            if let Ok(ep_badge) = doc_open.create_element("span") {
                ep_badge.set_class_name("radial-orb-epistemic");
                let _ = ep_badge.set_attribute("data-epistemic", epistemic_slug);
                ep_badge.set_text_content(Some(&format!("10D · {epistemic_label}")));
                let _ = ep_wrap.append_child(&ep_badge);
            }
            if !ocs_coords.trim().is_empty() {
                if let Ok(ocs_el) = doc_open.create_element("span") {
                    ocs_el.set_class_name("radial-orb-ocs");
                    ocs_el.set_text_content(Some(ocs_coords.trim()));
                    let _ = ep_wrap.append_child(&ocs_el);
                }
            }
            let _ = orb.append_child(&ep_wrap);
        }

        if let Ok(center) = doc_open.create_element("button") {
            let _ = center.set_attribute("type", "button");
            center.set_class_name("radial-orb-center");
            let _ = center.set_attribute("data-orb-close", "1");
            let _ = center.set_attribute("aria-label", &format!("Close {label} menu"));
            if let Ok(title_el) = doc_open.create_element("span") {
                title_el.set_class_name("radial-orb-title");
                title_el.set_text_content(Some(&label));
                let _ = center.append_child(&title_el);
            }
            if let Ok(close_el) = doc_open.create_element("span") {
                close_el.set_class_name("radial-orb-close");
                close_el.set_text_content(Some("×"));
                let _ = close_el.set_attribute("aria-hidden", "true");
                let _ = center.append_child(&close_el);
            }
            let _ = orb.append_child(&center);
        }

        let pills = radial_orb_pills_for_kind(&kind);
        let count = pills.len().min(5);
        for (idx, (pill_label, action)) in pills.iter().take(count).enumerate() {
            let angle = -std::f64::consts::FRAC_PI_2
                + std::f64::consts::TAU * (idx as f64) / (count.max(1) as f64);
            let px = 140.0 + 108.0 * angle.cos();
            let py = 140.0 + 108.0 * angle.sin();
            if let Ok(btn) = doc_open.create_element("button") {
                let _ = btn.set_attribute("type", "button");
                let _ = btn.set_attribute("role", "menuitem");
                btn.set_class_name("radial-orb-pill");
                let _ = btn.set_attribute("data-orb-action", action);
                let _ = btn.set_attribute("data-orb-asset-id", &asset_id);
                let _ = btn.set_attribute("data-orb-label", &label);
                let _ = btn.set_attribute("style", &format!("left:{px:.1}px;top:{py:.1}px;"));
                btn.set_text_content(Some(pill_label));
                let _ = orb.append_child(&btn);
            }
        }

        let _ = orb.remove_attribute("hidden");
        let _ = orb.set_attribute("data-open", "true");
    })?;

    let doc_esc = doc.clone();
    event(win.unchecked_ref(), "keydown", move |e| {
        let Ok(k) = e.dyn_into::<KeyboardEvent>() else {
            return;
        };
        if k.key() == "Escape" && is_element_open(&doc_esc, RADIAL_ORB_ID) {
            close_radial_orb();
        }
    })?;

    Ok(())
}

fn install_compass_scale() -> Result<(), JsValue> {
    let pill = element("native-compass-scale", "aside")?;
    pill.set_attribute("aria-label", "Heading compass, corridor zone, and OCS scale frame")?;
    pill.set_attribute("data-ocs-regime", "LocalEnu")?;
    pill.set_text_content(None);

    let heading = doc().create_element("span")?;
    heading.set_id("native-compass-heading");
    heading.set_class_name("compass-chip");
    heading.set_text_content(Some("N · 000°"));
    pill.append_child(&heading)?;

    let sep1 = doc().create_element("span")?;
    sep1.set_class_name("compass-sep");
    sep1.set_attribute("aria-hidden", "true")?;
    sep1.set_text_content(Some("·"));
    pill.append_child(&sep1)?;

    let zone = doc().create_element("span")?;
    zone.set_id("native-compass-zone");
    zone.set_class_name("compass-chip");
    zone.set_text_content(Some("Field Studio"));
    pill.append_child(&zone)?;

    let sep2 = doc().create_element("span")?;
    sep2.set_class_name("compass-sep");
    sep2.set_attribute("aria-hidden", "true")?;
    sep2.set_text_content(Some("·"));
    pill.append_child(&sep2)?;

    let ocs = doc().create_element("span")?;
    ocs.set_id("native-compass-ocs");
    ocs.set_class_name("compass-chip compass-ocs");
    ocs.set_text_content(Some("5 m"));
    pill.append_child(&ocs)?;

    let sep3 = doc().create_element("span")?;
    sep3.set_class_name("compass-sep");
    sep3.set_attribute("aria-hidden", "true")?;
    sep3.set_text_content(Some("·"));
    pill.append_child(&sep3)?;

    let ver = doc().create_element("span")?;
    ver.set_id("native-hud-ver");
    ver.set_class_name("hud-ver");
    ver.set_attribute("title", "Webizen environment version")?;
    ver.set_text_content(Some("v0.0.3.4+r7"));
    pill.append_child(&ver)?;

    install_hud_layout_styles()?;

    Ok(())
}

fn install_hud_layout_styles() -> Result<(), JsValue> {
    const STYLE_ID: &str = "native-v034-hud-layout";
    const CSS: &str = concat!(
        "header nav { gap: 6px; font-size: 12px; flex-wrap: nowrap; }",
        "header nav a { font-size: 12px; white-space: nowrap; }",
        "#native-mode-bar { bottom: 10px !important; max-height: calc(100dvh - 20px); }",
        "#native-mode-bar .native-pill[aria-pressed=\"true\"], #native-mode-bar #native-play-toggle[aria-pressed=\"true\"], #native-play-toggle[aria-pressed=\"true\"] { background: #d2a866; color: #0e1714 !important; border-color: #f5e5ba; font-weight: 700; }",
        "#native-view-toggle[aria-pressed=\"true\"], #native-freelook-toggle[aria-pressed=\"true\"], #native-rhizosphere-toggle[aria-pressed=\"true\"], #native-explore-dock .native-pill[aria-pressed=\"true\"], #native-explore-dock .native-pill[aria-expanded=\"true\"], #webizen-explorer-bar button[aria-pressed=\"true\"], #webizen-explorer-bar button[aria-expanded=\"true\"] { background: #1d4e46; color: #eef6f2 !important; border-color: rgba(158,216,199,0.55); }",
        "#native-world-map-link, #native-world-map-link:hover, #native-world-map-link:visited { text-decoration: none !important; }",
        "#native-vehicle-cluster .veh-gear-box { display: inline-flex; align-items: baseline; gap: 6px !important; }",
        "#native-tour-drawer { top: 108px !important; max-height: calc(100dvh - 178px) !important; }",
        "#star-taxi-hud, .star-taxi-hud { top: 116px !important; left: 16px !important; right: auto !important; width: min(300px, calc(100vw - 32px)) !important; max-width: 300px !important; max-height: calc(100dvh - 280px) !important; overflow-y: auto !important; }",
        "#star-taxi-cam-bar { display: flex; align-items: center; gap: 5px; margin: 4px 0 8px; flex-wrap: wrap; }",
        "#star-taxi-cam-bar .star-taxi-cam-label { font-size: 10px; font-weight: 700; letter-spacing: 0.08em; color: #b8f0d4; margin-right: 2px; }",
        "#star-taxi-cam-bar .star-taxi-cam-btn { min-height: 24px; padding: 3px 8px; font-size: 10.5px; border-radius: 999px; border: 1px solid rgba(182, 222, 196, 0.28); background: rgba(16, 44, 36, 0.86); color: #eef6f2; cursor: pointer; }",
        "#star-taxi-cam-bar .star-taxi-cam-btn:hover { border-color: rgba(223, 192, 119, 0.6); color: #fff6dc; }",
        "#star-taxi-cam-bar .star-taxi-cam-btn[aria-pressed=\"true\"] { background: #d2a866; color: #0e1714 !important; border-color: #f5e5ba; font-weight: 700; }",
        "#native-fly-controls { right: 16px !important; left: auto !important; bottom: 336px !important; }",
        "#native-radial-orb { width: 280px; height: 280px; position: fixed; z-index: 950; pointer-events: none; transform: translate(-50%, -50%) scale(0.92); opacity: 0; transition: opacity 140ms ease, transform 160ms cubic-bezier(0.22, 1, 0.36, 1); }",
        "#native-radial-orb[data-open=\"true\"] { opacity: 1; transform: translate(-50%, -50%) scale(1); }",
        "#native-radial-orb[hidden], html.clean-view #native-radial-orb { display: none !important; }",
        "#native-radial-orb .radial-orb-ring { position: absolute; left: 50%; top: 50%; width: 214px; height: 214px; transform: translate(-50%, -50%); border-radius: 50%; border: 1px solid rgba(223, 192, 119, 0.30); background: radial-gradient(circle, rgba(16, 46, 38, 0.34) 0%, rgba(9, 26, 21, 0.12) 62%, transparent 74%); box-shadow: 0 0 36px rgba(223, 192, 119, 0.16), inset 0 0 24px rgba(140, 229, 190, 0.08); pointer-events: none; }",
        "#native-radial-orb .radial-orb-epistemic-wrap { position: absolute; left: 50%; bottom: calc(50% + 52px); transform: translateX(-50%); display: flex; flex-direction: column; align-items: center; gap: 2px; pointer-events: none; z-index: 3; max-width: 196px; }",
        "#native-radial-orb .radial-orb-epistemic { display: inline-flex; align-items: center; padding: 2px 8px; border-radius: 999px; font-size: 8.5px; font-weight: 800; letter-spacing: 0.09em; text-transform: uppercase; white-space: nowrap; backdrop-filter: blur(12px) saturate(140%); -webkit-backdrop-filter: blur(12px) saturate(140%); box-shadow: 0 4px 14px rgba(2, 10, 8, 0.62); border: 1px solid rgba(110, 231, 183, 0.58); background: rgba(12, 68, 52, 0.90); color: #6ee7b7; }",
        "#native-radial-orb .radial-orb-epistemic[data-epistemic=\"empirical\"] { border-color: rgba(110, 231, 183, 0.62); background: rgba(10, 62, 48, 0.92); color: #7ef2c4; }",
        "#native-radial-orb .radial-orb-epistemic[data-epistemic=\"model-estimate\"] { border-color: rgba(242, 207, 102, 0.64); background: rgba(74, 58, 16, 0.92); color: #f6d97e; }",
        "#native-radial-orb .radial-orb-epistemic[data-epistemic=\"hypothesis\"] { border-color: rgba(125, 211, 252, 0.64); background: rgba(14, 52, 78, 0.92); color: #9be0ff; }",
        "#native-radial-orb .radial-orb-epistemic[data-epistemic=\"counterfactual\"] { border-color: rgba(196, 181, 253, 0.64); background: rgba(48, 28, 86, 0.92); color: #d6cbff; }",
        "#native-radial-orb .radial-orb-epistemic[data-epistemic=\"fictional\"] { border-color: rgba(249, 168, 212, 0.64); background: rgba(84, 22, 54, 0.92); color: #fbbce0; }",
        "#native-radial-orb .radial-orb-ocs { font: 600 8.5px/1.15 var(--font-mono, ui-monospace, SFMono-Regular, Menlo, monospace); color: rgba(218, 238, 229, 0.88); background: rgba(7, 20, 16, 0.78); padding: 1px 6px; border-radius: 999px; border: 1px solid rgba(182, 222, 196, 0.22); white-space: nowrap; max-width: 192px; overflow: hidden; text-overflow: ellipsis; }",
        "#native-radial-orb .radial-orb-center { position: absolute; left: 50%; top: 50%; width: 96px; height: 96px; font-size: 10.5px; line-height: 1.2; padding: 8px; transform: translate(-50%, -50%); border-radius: 50%; border: 1.5px solid rgba(223, 192, 119, 0.80); background: radial-gradient(circle at 32% 28%, rgba(34, 84, 68, 0.94), rgba(10, 26, 21, 0.96)); box-shadow: 0 8px 28px rgba(2, 10, 8, 0.74), 0 0 22px rgba(223, 192, 119, 0.28); backdrop-filter: blur(16px) saturate(145%); -webkit-backdrop-filter: blur(16px) saturate(145%); color: #fff7df; pointer-events: auto; cursor: pointer; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 2px; text-align: center; transition: transform 120ms ease, border-color 120ms ease, box-shadow 120ms ease; }",
        "#native-radial-orb .radial-orb-center:hover, #native-radial-orb .radial-orb-center:focus-visible { border-color: #f6e3a8; box-shadow: 0 10px 32px rgba(2, 10, 8, 0.82), 0 0 26px rgba(223, 192, 119, 0.44); transform: translate(-50%, -50%) scale(1.05); outline: none; }",
        "#native-radial-orb .radial-orb-title { font-size: 10.5px; font-weight: 700; line-height: 1.2; color: #fff6dc; max-width: 80px; overflow: hidden; text-overflow: ellipsis; display: -webkit-box; -webkit-line-clamp: 3; -webkit-box-orient: vertical; word-break: break-word; }",
        "#native-radial-orb .radial-orb-close { font-size: 12px; line-height: 1; color: #dfc077; font-weight: 700; }",
        "#native-radial-orb .radial-orb-pill { position: absolute; transform: translate(-50%, -50%); pointer-events: auto; padding: 6px 11px; border-radius: 999px; border: 1px solid rgba(182, 222, 196, 0.38); background: rgba(11, 30, 24, 0.92); color: #f6f3e8; font-size: 11px; font-weight: 600; white-space: nowrap; cursor: pointer; box-shadow: 0 8px 22px rgba(2, 10, 8, 0.68), 0 0 14px rgba(223, 192, 119, 0.16); backdrop-filter: blur(14px) saturate(140%); -webkit-backdrop-filter: blur(14px) saturate(140%); transition: background-color 120ms ease, border-color 120ms ease, transform 120ms ease, color 120ms ease; }",
        "#native-radial-orb .radial-orb-pill:hover, #native-radial-orb .radial-orb-pill:focus-visible { background: rgba(210, 168, 102, 0.95); color: #0e1714; border-color: #f6e7bd; transform: translate(-50%, -50%) scale(1.06); outline: none; }",
        "#native-world-status, html.drive-mode #native-world-status, #native-hud-toast, #native-status-toast { left: 50% !important; right: auto !important; bottom: 60px !important; transform: translateX(-50%) !important; text-align: center !important; max-width: min(520px, calc(100vw - 440px)) !important; }",
        "#native-mode-bar button:focus:not(:focus-visible), #native-explore-dock button:focus:not(:focus-visible), #webizen-explorer-bar button:focus:not(:focus-visible), #native-fly-controls button:focus:not(:focus-visible), #native-anatomy-drawer button:focus:not(:focus-visible), #native-atlas-drawer button:focus:not(:focus-visible) { outline: none !important; box-shadow: none !important; }",
        "#native-mode-bar button:focus-visible, #native-explore-dock button:focus-visible, #webizen-explorer-bar button:focus-visible, #native-fly-controls button:focus-visible, #native-anatomy-drawer button:focus-visible, #native-atlas-drawer button:focus-visible { outline: 2.5px solid var(--accent-gold, #dfc077) !important; outline-offset: 2px !important; }",
        "#native-anatomy-drawer { position: fixed; top: 108px; right: 16px; left: auto; z-index: 13; width: min(340px, calc(100vw - 32px)); max-height: calc(100dvh - 184px); overflow-y: auto; padding: 14px 16px; border-radius: 16px; background: rgba(10, 26, 21, 0.92); border: 1px solid rgba(182, 222, 196, 0.24); box-shadow: 0 20px 56px rgba(2, 10, 8, 0.72); backdrop-filter: blur(18px) saturate(145%); -webkit-backdrop-filter: blur(18px) saturate(145%); color: #f4f1e6; font-size: 12px; line-height: 1.45; pointer-events: auto; overscroll-behavior: contain; }",
        "#native-anatomy-drawer .anat-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding-bottom: 9px; margin-bottom: 10px; border-bottom: 1px solid rgba(182, 222, 196, 0.18); }",
        "#native-anatomy-drawer .anat-head h2 { margin: 0; font: 700 17px/1.15 var(--font-serif, Georgia, serif); color: #fff7df; }",
        "#native-anatomy-drawer .anat-close { width: 26px; height: 26px; padding: 0; border-radius: 999px; border: 1px solid rgba(182, 222, 196, 0.28); background: rgba(20, 58, 48, 0.85); color: #f4f1e6; font-size: 12px; line-height: 1; cursor: pointer; }",
        "#native-anatomy-drawer .anat-subject { display: flex; flex-direction: column; gap: 2px; padding: 8px 10px; margin-bottom: 10px; border-radius: 10px; background: rgba(16, 44, 36, 0.82); border: 1px solid rgba(223, 192, 119, 0.34); }",
        "#native-anatomy-drawer .anat-subject small { font-size: 9.5px; letter-spacing: 0.08em; text-transform: uppercase; color: #dfc077; font-weight: 700; }",
        "#native-anatomy-drawer .anat-subject strong { font-size: 12.5px; color: #fff8e6; }",
        "#native-anatomy-drawer .anat-card { padding: 10px 11px; border-radius: 12px; background: rgba(14, 38, 31, 0.78); border: 1px solid rgba(182, 222, 196, 0.18); display: flex; flex-direction: column; gap: 8px; }",
        "#native-anatomy-drawer .anat-card h3 { margin: 0; font-size: 12px; font-weight: 700; color: #f6e7bd; }",
        "#native-anatomy-drawer .anat-custody { margin: 0; padding: 6px 8px; border-radius: 8px; background: rgba(7, 20, 16, 0.82); border-left: 2.5px solid #8ce5be; font: 500 10.5px/1.4 var(--font-mono, monospace); color: #bfe3d3; }",
        "#native-anatomy-drawer .anat-organ-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px; }",
        "#native-anatomy-drawer .anat-organ-btn { padding: 6px 8px; border-radius: 9px; border: 1px solid rgba(182, 222, 196, 0.24); background: rgba(20, 56, 46, 0.86); color: #eef5f0; font-size: 11px; font-weight: 600; text-align: left; cursor: pointer; transition: background-color 110ms ease, border-color 110ms ease; }",
        "#native-anatomy-drawer .anat-organ-btn:hover { background: rgba(31, 82, 67, 0.92); border-color: rgba(223, 192, 119, 0.52); }",
        "#native-anatomy-drawer .anat-organ-btn[aria-pressed=\"true\"] { background: #7f382f; color: #fff1e8; border-color: #f0a899; font-weight: 700; }",
        "#native-anatomy-drawer .anat-organ-btn[data-organ=\"whole-body-ecorche\"] { grid-column: 1 / -1; text-align: center; }",
        "#native-anatomy-drawer .anat-status { margin: 0; font-size: 11px; color: #c2d1c4; }",
        "#native-anatomy-drawer .anat-switch-btn { width: 100%; padding: 7px 11px; border-radius: 999px; border: 1px solid rgba(223, 192, 119, 0.55); background: rgba(223, 192, 119, 0.18); color: #fff4d2; font-size: 11.5px; font-weight: 700; cursor: pointer; }",
        "#native-anatomy-drawer .anat-switch-btn:hover { background: #dfc077; color: #10261f; }",
        "html.clean-view #native-anatomy-drawer { display: none !important; }",
        "#native-atlas-drawer { position: fixed; top: 92px; left: 16px; right: 16px; bottom: 66px; z-index: 48; width: auto; max-height: none; display: flex; flex-direction: column; overflow: hidden; padding: 12px 14px; border-radius: 18px; background: rgba(8, 22, 18, 0.95); border: 1px solid rgba(182, 222, 196, 0.32); box-shadow: 0 24px 64px rgba(2, 10, 8, 0.82); backdrop-filter: blur(20px) saturate(150%); -webkit-backdrop-filter: blur(20px) saturate(150%); color: #f4f1e6; font-size: 12px; line-height: 1.4; pointer-events: auto; overscroll-behavior: contain; }",
        "#native-atlas-drawer[hidden] { display: none !important; }",
        "#native-atlas-drawer .atlas-head { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding-bottom: 8px; margin-bottom: 8px; border-bottom: 1px solid rgba(182, 222, 196, 0.18); flex-shrink: 0; }",
        "#native-atlas-drawer .atlas-title-wrap { display: flex; align-items: center; flex-wrap: wrap; gap: 8px 14px; min-width: 0; }",
        "#native-atlas-drawer .atlas-head h2 { margin: 0; font: 700 16.5px/1.15 var(--font-serif, Georgia, serif); color: #fff7df; white-space: nowrap; }",
        "#native-atlas-drawer .aus-preset-bar { display: flex; flex-wrap: wrap; gap: 4px; }",
        "#native-atlas-drawer .aus-preset-pill { padding: 3px 8px; border-radius: 999px; border: 1px solid rgba(158, 216, 199, 0.28); background: rgba(18, 52, 43, 0.85); color: #dcf4ea; font-size: 10.5px; font-weight: 600; cursor: pointer; }",
        "#native-atlas-drawer .aus-preset-pill:hover { border-color: #dfc077; color: #fff7df; background: rgba(28, 76, 62, 0.95); }",
        "#native-atlas-drawer .atlas-close { width: 28px; height: 28px; padding: 0; border-radius: 999px; border: 1px solid rgba(182, 222, 196, 0.3); background: rgba(20, 58, 48, 0.88); color: #f4f1e6; font-size: 13px; line-height: 1; cursor: pointer; flex-shrink: 0; }",
        "#native-atlas-drawer .aus-atlas-body { flex: 1; min-height: 0; display: grid; grid-template-columns: 296px minmax(0, 1fr); gap: 12px; }",
        "#native-atlas-drawer .aus-atlas-sidebar { display: flex; flex-direction: column; gap: 6px; min-height: 0; overflow-y: auto; padding-right: 4px; }",
        "#native-atlas-drawer .atlas-section-title { margin: 2px 0 1px; font-size: 10px; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase; color: #dfc077; }",
        "#native-atlas-drawer .aus-base-switcher { display: grid; grid-template-columns: repeat(3, 1fr); gap: 4px; }",
        "#native-atlas-drawer .aus-base-btn { padding: 5px 6px; border-radius: 8px; border: 1px solid rgba(158, 216, 199, 0.24); background: rgba(14, 38, 32, 0.82); color: #cbe6da; font-size: 11px; font-weight: 600; cursor: pointer; }",
        "#native-atlas-drawer .aus-base-btn.is-active { background: rgba(42, 112, 88, 0.95); border-color: #dfc077; color: #fff9e8; }",
        "#native-atlas-drawer .aus-layers-list { display: flex; flex-direction: column; gap: 3px; padding: 6px 8px; border-radius: 10px; background: rgba(12, 33, 28, 0.72); border: 1px solid rgba(158, 216, 199, 0.16); }",
        "#native-atlas-drawer .aus-layer-toggle { display: flex; align-items: center; gap: 6px; font-size: 11px; color: #e6f4ed; cursor: pointer; user-select: none; }",
        "#native-atlas-drawer .aus-layer-dot { width: 8px; height: 8px; border-radius: 999px; flex-shrink: 0; }",
        "#native-atlas-drawer .aus-era-bar { display: flex; flex-wrap: wrap; gap: 3px; }",
        "#native-atlas-drawer .aus-era-pill { padding: 2px 7px; border-radius: 999px; border: 1px solid rgba(158, 216, 199, 0.22); background: rgba(14, 38, 32, 0.76); color: #bfdacf; font-size: 10px; font-weight: 600; cursor: pointer; }",
        "#native-atlas-drawer .aus-era-pill.is-active { background: rgba(131, 89, 33, 0.9); border-color: #dfc077; color: #fff8e6; }",
        "#native-atlas-drawer .aus-search-input { width: 100%; box-sizing: border-box; padding: 6px 9px; border-radius: 8px; border: 1px solid rgba(158, 216, 199, 0.28); background: rgba(6, 18, 15, 0.86); color: #f5f9f7; font-size: 11.5px; }",
        "#native-atlas-drawer .aus-zone-count { font-size: 10px; color: #9ed8c7; font-weight: 600; }",
        "#native-atlas-drawer .atlas-zone-list { flex: 1; min-height: 110px; overflow-y: auto; display: flex; flex-direction: column; gap: 4px; padding-right: 2px; }",
        "#native-atlas-drawer .atlas-zone-btn { display: flex; flex-direction: column; align-items: flex-start; gap: 1px; width: 100%; padding: 6px 9px; border-radius: 9px; border: 1px solid rgba(158, 216, 199, 0.2); background: rgba(16, 44, 37, 0.82); color: #f4f7f3; text-align: left; cursor: pointer; }",
        "#native-atlas-drawer .atlas-zone-btn:hover, #native-atlas-drawer .atlas-zone-btn.is-selected { background: rgba(28, 78, 63, 0.95); border-color: rgba(223, 192, 119, 0.75); }",
        "#native-atlas-drawer .atlas-zone-title { font-size: 11.5px; font-weight: 700; color: #fff8e6; }",
        "#native-atlas-drawer .atlas-zone-coords { font: 500 10px/1.25 var(--font-mono, monospace); color: #9be6d2; }",
        "#native-atlas-drawer .atlas-ref-links { display: flex; flex-wrap: wrap; gap: 4px; padding-top: 4px; border-top: 1px solid rgba(182, 222, 196, 0.14); }",
        "#native-atlas-drawer .atlas-ref-link { display: inline-flex; align-items: center; padding: 3px 7px; border-radius: 999px; border: 1px solid rgba(182, 222, 196, 0.22); background: rgba(12, 32, 27, 0.72); color: #bfe3d3; font-size: 10px; text-decoration: none; }",
        "#native-atlas-drawer .atlas-ref-link:hover { border-color: rgba(223, 192, 119, 0.55); color: #fff4d2; }",
        "#native-atlas-drawer .aus-map-stage { position: relative; min-width: 0; min-height: 260px; border-radius: 13px; overflow: hidden; border: 1px solid rgba(158, 216, 199, 0.28); background: #0c2233; }",
        "#native-atlas-drawer .aus-map-canvas { width: 100%; height: 100%; display: block; touch-action: none; cursor: grab; }",
        "#native-atlas-drawer .aus-map-canvas:active { cursor: grabbing; }",
        "#native-atlas-drawer .aus-map-controls { position: absolute; top: 10px; right: 10px; display: flex; flex-direction: column; gap: 5px; z-index: 3; }",
        "#native-atlas-drawer .aus-map-controls button { width: 32px; height: 32px; padding: 0; border-radius: 9px; border: 1px solid rgba(182, 222, 196, 0.36); background: rgba(8, 24, 20, 0.9); color: #fff7df; font-size: 16px; font-weight: 700; cursor: pointer; box-shadow: 0 4px 14px rgba(0,0,0,0.45); }",
        "#native-atlas-drawer .aus-map-controls button:hover { border-color: #dfc077; background: rgba(22, 62, 50, 0.96); }",
        "#native-atlas-drawer .aus-map-inspector { position: absolute; left: 10px; bottom: 34px; max-width: min(430px, calc(100% - 20px)); padding: 10px 12px; border-radius: 12px; background: rgba(8, 22, 19, 0.93); border: 1px solid rgba(223, 192, 119, 0.48); box-shadow: 0 10px 28px rgba(0,0,0,0.6); z-index: 3; display: flex; flex-direction: column; gap: 4px; }",
        "#native-atlas-drawer .aus-map-inspector[hidden] { display: none !important; }",
        "#native-atlas-drawer .aus-insp-title { font-size: 13px; color: #fff6dc; }",
        "#native-atlas-drawer .aus-insp-meta { font: 500 10.5px/1.3 var(--font-mono, monospace); color: #9be6d2; }",
        "#native-atlas-drawer .aus-insp-note { margin: 0; font-size: 11px; color: #d8ebe2; line-height: 1.35; }",
        "#native-atlas-drawer .aus-insp-actions { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 3px; }",
        "#native-atlas-drawer .aus-btn-primary { padding: 5px 10px; border-radius: 8px; border: 1px solid #dfc077; background: linear-gradient(180deg, #2d7a5e, #1d5742); color: #fffaf0; font-size: 11px; font-weight: 700; cursor: pointer; }",
        "#native-atlas-drawer .aus-btn-secondary, #native-atlas-drawer .aus-btn-link { padding: 5px 9px; border-radius: 8px; border: 1px solid rgba(158, 216, 199, 0.32); background: rgba(16, 46, 38, 0.9); color: #d8f2e7; font-size: 11px; font-weight: 600; text-decoration: none; cursor: pointer; }",
        "#native-atlas-drawer .aus-map-hudbar { position: absolute; left: 0; right: 0; bottom: 0; padding: 4px 10px; background: rgba(5, 14, 12, 0.86); border-top: 1px solid rgba(158, 216, 199, 0.18); display: flex; align-items: center; justify-content: space-between; gap: 10px; font-size: 10.5px; color: #cde6dc; z-index: 2; }",
        "#native-atlas-drawer .aus-scale-pill { padding: 1px 8px; border-left: 2px solid #9be6d2; border-right: 2px solid #9be6d2; border-bottom: 2px solid #9be6d2; font: 600 10px/1.1 var(--font-mono, monospace); color: #fff6dc; }",
        "#native-atlas-drawer .aus-map-attrib { font-size: 10px; color: rgba(205, 230, 220, 0.82); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }",
        "@media (max-width: 860px) { #native-atlas-drawer .aus-atlas-body { grid-template-columns: 1fr; grid-template-rows: minmax(200px, 42%) minmax(0, 1fr); } }",
        "html.clean-view #native-atlas-drawer { display: none !important; }",
        "#native-minimap[hidden] { display: none !important; }",
        "#native-minimap .mm-layer, #native-minimap .mm-arrow-mode { display: none; }",
        "#native-minimap[data-minimap-mode=\"walk\"] { border-color: rgba(186,204,128,0.38) !important; background: rgba(18,22,14,0.86) !important; }",
        "#native-minimap[data-minimap-mode=\"walk\"] #native-minimap-title { color: #cfd990 !important; }",
        "#native-minimap[data-minimap-mode=\"walk\"] #mm-layer-walk, #native-minimap[data-minimap-mode=\"walk\"] #mm-base-chevron { display: inline; }",
        "#native-minimap[data-minimap-mode=\"drive\"] { border-color: rgba(88,196,248,0.42) !important; background: rgba(10,16,24,0.88) !important; }",
        "#native-minimap[data-minimap-mode=\"drive\"] #native-minimap-title { color: #6ad4ff !important; }",
        "#native-minimap[data-minimap-mode=\"drive\"] #mm-layer-drive, #native-minimap[data-minimap-mode=\"drive\"] #mm-drive-cone, #native-minimap[data-minimap-mode=\"drive\"] #mm-base-chevron { display: inline; }",
        "#native-minimap[data-minimap-mode=\"fly\"] { border-color: rgba(126,238,154,0.42) !important; background: rgba(8,19,22,0.88) !important; }",
        "#native-minimap[data-minimap-mode=\"fly\"] #native-minimap-title { color: #8ff5a4 !important; }",
        "#native-minimap[data-minimap-mode=\"fly\"] #mm-layer-fly, #native-minimap[data-minimap-mode=\"fly\"] #mm-fly-vector { display: inline; }",
        "#native-minimap[data-minimap-mode=\"orbit\"] { border-color: rgba(164,170,255,0.46) !important; background: rgba(9,10,24,0.90) !important; }",
        "#native-minimap[data-minimap-mode=\"orbit\"] #native-minimap-title { color: #b8beff !important; }",
        "#native-minimap[data-minimap-mode=\"orbit\"] #mm-layer-orbit, #native-minimap[data-minimap-mode=\"orbit\"] #mm-orbit-craft { display: inline; }",
        "input[type=\"range\"] { accent-color: #d2a866; }",
        "@media (min-width: 1181px) {",
        "  #native-explore-dock { left: 14px; padding: 3px; gap: 2px; flex-wrap: nowrap; max-width: calc(62vw - 96px); }",
        "  #native-explore-dock .native-pill { min-height: 28px; padding: 4px 6.5px; font-size: 11px; gap: 4px; }",
        "  #native-compass-scale { left: 64%; transform: translateX(-50%); min-height: 34px; padding: 5px 10px; gap: 6px; font-size: 11px; max-width: min(260px, 21vw); }",
        "  #webizen-explorer-bar { right: 14px; padding: 3px; gap: 2px; max-width: none; justify-content: flex-start; }",
        "  #webizen-explorer-bar button { min-height: 28px; padding: 4px 9px; font-size: 11.5px; }",
        "}",
        "@media (max-width: 1600px) {",
        "  body > header { padding: 0 12px !important; gap: 8px !important; }",
        "  .brand { gap: 6px; }",
        "  .brand b { font-size: 22px; }",
        "  .brand span { font-size: 14px; }",
        "  .brand small { font-size: 7px; letter-spacing: 0.11em; }",
        "  body > header nav { gap: 4px !important; }",
        "  body > header nav a { padding: 4px 8px !important; font-size: 11.5px !important; }",
        "  body > header nav a.manifold-nav { padding: 4px 8px !important; font-size: 11.5px !important; }",
        "  .locale { padding: 3px 8px !important; font-size: 10px !important; }",
        "  #native-explore-dock { left: 10px; padding: 3px; gap: 2px; max-width: calc(100vw - 336px) !important; }",
        "  #native-explore-dock .native-pill { min-height: 28px; padding: 4px 6.5px; gap: 3px; font-size: 11px; }",
        "  #native-compass-scale { top: 94px !important; left: 50% !important; transform: translateX(-50%) !important; min-height: 30px; padding: 4px 10px; gap: 5px; font-size: 10.5px; max-width: min(340px, calc(100vw - 24px)) !important; }",
        "  #webizen-explorer-bar { right: 10px; padding: 3px; gap: 3px; max-width: none; justify-content: flex-start; }",
        "  #webizen-explorer-bar button { min-height: 28px; padding: 4px 8px; font-size: 11.5px; }",
        "}",
        "@media (max-width: 1120px) {",
        "  body > header { padding: 0 10px !important; gap: 8px !important; }",
        "  .brand { gap: 6px; }",
        "  .brand b { font-size: 20px; }",
        "  .brand span { font-size: 13px; }",
        "  .brand small { font-size: 6.5px; letter-spacing: 0.10em; }",
        "  body > header nav { gap: 4px !important; flex: 1 1 auto; min-width: 0; overflow-x: auto; flex-wrap: nowrap; }",
        "  body > header nav a { font-size: 11px !important; padding: 4px 7px !important; }",
        "  body > header nav a.manifold-nav { font-size: 11px !important; padding: 4px 8px !important; }",
        "  .locale { padding: 3px 7px !important; font-size: 9.5px !important; }",
        "  #native-mode-bar { padding: 3px 5px !important; gap: 2px !important; max-width: calc(100vw - 20px) !important; overflow-x: auto; flex-wrap: nowrap; }",
        "  #native-mode-bar .native-pill, #native-mode-bar #native-play-toggle { min-height: 30px !important; padding: 4px 8px !important; font-size: 11px !important; gap: 4px !important; }",
        "  #native-mode-bar .dock-sep { margin: 0 1px !important; height: 16px !important; }",
        "}",
        "@media (min-width: 821px) and (max-width: 1180px) {",
        "  #native-explore-dock { left: 10px !important; top: 54px; padding: 3px; gap: 2px; max-width: calc(100vw - 336px) !important; overflow-x: auto; flex-wrap: nowrap; }",
        "  #native-explore-dock .native-pill { min-height: 27px; padding: 4px 6px; font-size: 10.5px; gap: 3px; }",
        "  #webizen-explorer-bar { right: 10px !important; top: 54px; padding: 3px; gap: 2px; max-width: min(316px, calc(100vw - 20px)) !important; justify-content: flex-start !important; overflow-x: auto; }",
        "  #webizen-explorer-bar button { min-height: 27px; padding: 4px 7px; font-size: 10.5px; }",
        "  #native-compass-scale { top: 94px !important; left: 50% !important; transform: translateX(-50%) !important; min-height: 30px; padding: 4px 10px; gap: 5px; font-size: 10.5px; max-width: min(320px, calc(100vw - 24px)) !important; }",
        "  #native-tour-drawer, #native-field-guide-drawer, #native-stats-drawer, #native-debug-drawer, #native-world-ui.native-panel, #webizen-explorer-drawer, #native-anatomy-drawer { top: 132px !important; max-height: calc(100dvh - 202px) !important; }",
        "  #star-taxi-hud, .star-taxi-hud { top: 134px !important; }",
        "}",
        "html[data-active-input=\"mouse\"] #native-touch-joystick, html[data-active-input=\"keyboard\"] #native-touch-joystick, html[data-active-input=\"mouse\"] #native-drive-touch, html[data-active-input=\"keyboard\"] #native-drive-touch { display: none !important; }",
        "@media (max-width: 960px) {",
        "  html[data-active-input=\"touch\"] button[data-key]::after { display: none !important; }",
        "}",
        "@media (max-width: 820px) {",
        "  #native-compass-scale { top: 128px !important; max-width: calc(100vw - 20px) !important; }",
        "  #native-hud-toast, #native-status-toast { max-width: calc(100vw - 24px) !important; }",
        "  #native-fly-controls { right: 12px !important; bottom: 62px !important; }",
        "  #native-world-status, html.drive-mode #native-world-status { left: 12px !important; right: 12px !important; bottom: 56px !important; transform: none !important; max-width: calc(100vw - 24px) !important; }",
        "  #native-anatomy-drawer { top: 88px !important; left: 10px !important; right: 10px !important; width: auto !important; max-height: calc(100dvh - 160px) !important; }",
        "  #native-dash-phone { top: 88px !important; left: 10px !important; right: 10px !important; width: auto !important; max-height: max(220px, min(65dvh, calc(100dvh - 160px))) !important; }",
        "}",
        "#star-taxi-hud, #native-tour-drawer, #native-field-guide, #native-field-guide-drawer, #native-world-guide, #native-world-ui, #native-explorer-drawer, #webizen-explorer-drawer, #native-inspect-dialog, #native-play-toolbox, #native-dash-phone, #native-stats-drawer, #native-debug-drawer, #native-anatomy-drawer, #native-atlas-drawer { scrollbar-width: thin; scrollbar-color: rgba(255,255,255,0.28) transparent; }",
        "#star-taxi-hud::-webkit-scrollbar, #native-tour-drawer::-webkit-scrollbar, #native-field-guide::-webkit-scrollbar, #native-field-guide-drawer::-webkit-scrollbar, #native-world-guide::-webkit-scrollbar, #native-world-ui::-webkit-scrollbar, #native-explorer-drawer::-webkit-scrollbar, #webizen-explorer-drawer::-webkit-scrollbar, #native-inspect-dialog::-webkit-scrollbar, #native-play-toolbox::-webkit-scrollbar, #native-dash-phone::-webkit-scrollbar, #native-stats-drawer::-webkit-scrollbar, #native-debug-drawer::-webkit-scrollbar, #native-anatomy-drawer::-webkit-scrollbar, #native-atlas-drawer::-webkit-scrollbar { width: 5px; height: 5px; }",
        "#star-taxi-hud::-webkit-scrollbar-track, #native-tour-drawer::-webkit-scrollbar-track, #native-field-guide::-webkit-scrollbar-track, #native-field-guide-drawer::-webkit-scrollbar-track, #native-world-guide::-webkit-scrollbar-track, #native-world-ui::-webkit-scrollbar-track, #native-explorer-drawer::-webkit-scrollbar-track, #webizen-explorer-drawer::-webkit-scrollbar-track, #native-inspect-dialog::-webkit-scrollbar-track, #native-play-toolbox::-webkit-scrollbar-track, #native-dash-phone::-webkit-scrollbar-track, #native-stats-drawer::-webkit-scrollbar-track, #native-debug-drawer::-webkit-scrollbar-track, #native-anatomy-drawer::-webkit-scrollbar-track, #native-atlas-drawer::-webkit-scrollbar-track { background: transparent; }",
        "#star-taxi-hud::-webkit-scrollbar-thumb, #native-tour-drawer::-webkit-scrollbar-thumb, #native-field-guide::-webkit-scrollbar-thumb, #native-field-guide-drawer::-webkit-scrollbar-thumb, #native-world-guide::-webkit-scrollbar-thumb, #native-world-ui::-webkit-scrollbar-thumb, #native-explorer-drawer::-webkit-scrollbar-thumb, #webizen-explorer-drawer::-webkit-scrollbar-thumb, #native-inspect-dialog::-webkit-scrollbar-thumb, #native-play-toolbox::-webkit-scrollbar-thumb, #native-dash-phone::-webkit-scrollbar-thumb, #native-stats-drawer::-webkit-scrollbar-thumb, #native-debug-drawer::-webkit-scrollbar-thumb, #native-anatomy-drawer::-webkit-scrollbar-thumb, #native-atlas-drawer::-webkit-scrollbar-thumb { background: rgba(255,255,255,0.28); border-radius: 999px; }",
        "#star-taxi-hud::-webkit-scrollbar-thumb:hover, #native-tour-drawer::-webkit-scrollbar-thumb:hover, #native-field-guide::-webkit-scrollbar-thumb:hover, #native-field-guide-drawer::-webkit-scrollbar-thumb:hover, #native-world-guide::-webkit-scrollbar-thumb:hover, #native-world-ui::-webkit-scrollbar-thumb:hover, #native-explorer-drawer::-webkit-scrollbar-thumb:hover, #webizen-explorer-drawer::-webkit-scrollbar-thumb:hover, #native-inspect-dialog::-webkit-scrollbar-thumb:hover, #native-play-toolbox::-webkit-scrollbar-thumb:hover, #native-dash-phone::-webkit-scrollbar-thumb:hover, #native-stats-drawer::-webkit-scrollbar-thumb:hover, #native-debug-drawer::-webkit-scrollbar-thumb:hover, #native-anatomy-drawer::-webkit-scrollbar-thumb:hover, #native-atlas-drawer::-webkit-scrollbar-thumb:hover { background: rgba(255,255,255,0.44); }",
    );
    let d = doc();
    if let Some(existing) = d.get_element_by_id(STYLE_ID) {
        existing.set_text_content(Some(CSS));
        return Ok(());
    }
    let style = d.create_element("style")?;
    style.set_id(STYLE_ID);
    style.set_text_content(Some(CSS));
    if let Some(head) = d.query_selector("head").ok().flatten() {
        head.append_child(&style)?;
    } else if let Some(root) = d.document_element() {
        root.append_child(&style)?;
    }
    Ok(())
}

fn append_dock_sep(parent: &Element) -> Result<(), JsValue> {
    let sep = doc().create_element("span")?;
    sep.set_class_name("dock-sep");
    sep.set_attribute("aria-hidden", "true")?;
    parent.append_child(&sep)?;
    Ok(())
}

fn set_help_modal_open(open: bool) {
    HUD_UI.with(|h| h.borrow_mut().help_open = open);
    if open {
        set_active_top_drawer(None, false);
        set_atlas_drawer_open(false);
        #[cfg(target_arch = "wasm32")]
        super::explorer_ui::close_drawer();
    }
    if let Some(modal) = doc().get_element_by_id("native-help-modal") {
        let _ = if open {
            modal.remove_attribute("hidden")
        } else {
            modal.set_attribute("hidden", "")
        };
    }
    if let Some(btn) = doc().get_element_by_id("native-help-toggle") {
        let _ = btn.set_attribute("aria-expanded", if open { "true" } else { "false" });
        let _ = btn.set_attribute("aria-pressed", if open { "true" } else { "false" });
    }
}

fn toggle_help_modal() -> bool {
    let next = HUD_UI.with(|h| !h.borrow().help_open);
    set_help_modal_open(next);
    next
}

fn install_interaction_and_help_hud(state: &Shared) -> Result<(), JsValue> {
    let reticle = element("native-reticle", "div")?;
    reticle.set_attribute("aria-hidden", "true")?;
    reticle.set_attribute("hidden", "")?;

    let prompt = element("native-context-prompt", "button")?;
    prompt.set_attribute("type", "button")?;
    prompt.set_attribute("hidden", "")?;
    prompt.set_attribute("aria-live", "polite")?;
    let s = state.clone();
    event(prompt.unchecked_ref(), "click", move |_| {
        let action = doc()
            .get_element_by_id("native-context-prompt")
            .and_then(|el| el.get_attribute("data-action-kind"))
            .unwrap_or_default();
        match action.as_str() {
            "drive" => {
                emit_custom_event(
                    "webizen:drive-toggle",
                    &json!({ "active": true, "source": "context-prompt" }),
                );
            }
            "board-taxi" => {
                handle_star_taxi_pad_button(&s);
            }
            "camp" => {
                emit_custom_event("webizen:hitch-toggle", &json!({ "source": "context-prompt" }));
            }
            _ => {
                if let Ok(mut w) = s.try_borrow_mut() {
                    let _ = super::play::interact_nearest(&mut w);
                }
            }
        }
        sync_dynamic_hud(&s);
    })?;

    let modal = element("native-help-modal", "aside")?;
    modal.set_attribute("role", "dialog")?;
    modal.set_attribute("aria-modal", "false")?;
    modal.set_attribute("aria-label", "Controls and keyboard shortcuts")?;
    modal.set_attribute("hidden", "")?;
    modal.set_inner_html(concat!(
        r#"<div class="help-head"><div><h2>Controls &amp; Interactions</h2><p>Seamless ground, creek, road, aero-orbital, and interplanetary controls</p></div><button type="button" id="native-help-close" class="native-pill">Close</button></div>"#,
        r#"<div class="help-grid">"#,
        r#"<section class="help-card"><h3>Explore &amp; Camera</h3><ul>"#,
        r#"<li><span>Modes</span><span><kbd>1</kbd> Observe <kbd>2</kbd> Walk <kbd>3</kbd> Fly</span></li>"#,
        r#"<li><span>Move &amp; Sprint</span><span><kbd>WASD</kbd> + <kbd>Shift</kbd></span></li>"#,
        r#"<li><span>Smooth Mouse Look</span><span><kbd>M</kbd> Lock / Right-Drag</span></li>"#,
        r#"<li><span>1st / 3rd Perspective</span><span><kbd>V</kbd></span></li>"#,
        r#"<li><span>Hop / Crouch / Sit</span><span><kbd>Space</kbd> / <kbd>C</kbd> / <kbd>X</kbd></span></li>"#,
        r#"</ul></section>"#,
        r#"<section class="help-card"><h3>Road &amp; Solar Camp Rig</h3><ul>"#,
        r#"<li><span>Enter / Exit Wagon</span><span><kbd>F</kbd></span></li>"#,
        r#"<li><span>Hitch / Unhitch Camper</span><span><kbd>H</kbd> or <kbd>G</kbd></span></li>"#,
        r#"<li><span>Deploy / Pack Solar Camp</span><span><kbd>K</kbd></span></li>"#,
        r#"<li><span>Headlights &amp; Chase Cam</span><span><kbd>L</kbd> / <kbd>C</kbd></span></li>"#,
        r#"<li><span>Handbrake / Recover</span><span><kbd>Space</kbd> / <kbd>Backspace</kbd></span></li>"#,
        r#"</ul></section>"#,
        r#"<section class="help-card"><h3>Aero-Orbital &amp; Warp</h3><ul>"#,
        r#"<li><span>Convert Wagon &harr; Flight</span><span><kbd>T</kbd></span></li>"#,
        r#"<li><span>Climb / Descend</span><span><kbd>Space</kbd> / <kbd>Q</kbd> or <kbd>Ctrl</kbd></span></li>"#,
        r#"<li><span>Xenon Ion Thrusters</span><span>Auto &ge; 80 km</span></li>"#,
        r#"<li><span>Alcubierre Warp Bubble</span><span><kbd>B</kbd> (&ge; 2.5 km)</span></li>"#,
        r#"</ul></section>"#,
        r#"<section class="help-card"><h3>Ecology &amp; HUD</h3><ul>"#,
        r#"<li><span>Inspect Species / Station</span><span><kbd>E</kbd> or Click</span></li>"#,
        r#"<li><span>Rhizosphere Root X-Ray</span><span><kbd>R</kbd></span></li>"#,
        r#"<li><span>Clean View (Hide HUD)</span><span><kbd>U</kbd></span></li>"#,
        r#"<li><span>Live Telemetry / Stats</span><span><kbd>F3</kbd></span></li>"#,
        r#"<li><span>Close Drawer / Unlock</span><span><kbd>Esc</kbd></span></li>"#,
        r#"</ul></section>"#,
        r#"</div>"#
    ));
    if let Some(close_btn) = doc().get_element_by_id("native-help-close") {
        event(close_btn.unchecked_ref(), "click", move |_| {
            set_help_modal_open(false);
        })?;
    }
    Ok(())
}

fn install_mode_bar(state: &Shared) -> Result<(), JsValue> {
    use super::locomotion::MovementMode;

    let bar = element("native-mode-bar", "nav")?;
    bar.set_attribute("role", "toolbar")?;
    bar.set_attribute("aria-label", "Exploration modes, camera perspective, and X-Ray lenses")?;
    bar.set_text_content(None);

    let modes = [
        (
            "native-mode-observe",
            MovementMode::ObserveOrbit,
            "Observe",
            "1",
            "Observe orbit mode (key 1)",
            "Observe mode: drag to orbit, scroll to zoom, or select a tour stop.",
        ),
        (
            "native-mode-walk",
            MovementMode::WalkExplore,
            "Walk",
            "2",
            "Walk explore mode (key 2)",
            "Walk mode: WASD walk, M mouse free-look, F drive wagon, E inspect species.",
        ),
    ];
    for (id, mode, label, kbd, aria, status_copy) in modes {
        let b = button(&bar, label)?;
        b.set_id(id);
        b.set_class_name("native-pill");
        b.set_attribute("data-key", kbd)?;
        b.set_attribute("aria-label", aria)?;
        b.set_attribute(
            "aria-pressed",
            if mode == MovementMode::ObserveOrbit { "true" } else { "false" },
        )?;
        let s = state.clone();
        event(b.unchecked_ref(), "click", move |_| {
            let was_driving = is_driving_now() || super::play::is_convertible_craft_flying();
            if was_driving {
                clear_drive_touch_inputs();
                emit_custom_event(
                    "webizen:drive-toggle",
                    &json!({ "active": false, "source": "mode-bar", "target_mode": mode.as_str() }),
                );
            }
            {
                let mut w = s.borrow_mut();
                if let Err(e) = super::locomotion::set_mode(&mut w, mode) {
                    show_error(e);
                    return;
                }
                text("native-world-status", status_copy);
            }
            sync_dynamic_hud(&s);
        })?;
    }

    let drive_btn = button(&bar, "Drive")?;
    drive_btn.set_id("native-mode-drive");
    drive_btn.set_class_name("native-pill");
    drive_btn.set_attribute("data-key", "F")?;
    drive_btn.set_attribute("aria-pressed", "false")?;
    drive_btn.set_attribute("aria-label", "Drive touring wagon and camper (key F)")?;
    let s = state.clone();
    event(drive_btn.unchecked_ref(), "click", move |_| {
        let next_active = !(is_driving_now() || super::play::is_convertible_craft_flying());
        if !next_active {
            clear_drive_touch_inputs();
        }
        emit_custom_event(
            "webizen:drive-toggle",
            &json!({ "active": next_active, "source": "mode-bar" }),
        );
        sync_dynamic_hud(&s);
    })?;

    let fly_btn = button(&bar, "Fly")?;
    fly_btn.set_id("native-mode-fly");
    fly_btn.set_class_name("native-pill");
    fly_btn.set_attribute("data-key", "3")?;
    fly_btn.set_attribute("aria-pressed", "false")?;
    fly_btn.set_attribute("aria-label", "Fly glide mode (key 3)")?;
    let s = state.clone();
    event(fly_btn.unchecked_ref(), "click", move |_| {
        let was_driving = is_driving_now();
        if was_driving {
            clear_drive_touch_inputs();
            emit_custom_event(
                "webizen:drive-toggle",
                &json!({ "active": false, "source": "mode-bar", "target_mode": "fly" }),
            );
        }
        {
            let mut w = s.borrow_mut();
            if let Err(e) = super::locomotion::set_mode(&mut w, MovementMode::FlyGlide) {
                show_error(e);
                return;
            }
            text(
                "native-world-status",
                "Fly mode: Space ascend, Q/Ctrl descend, climb from creek to orbit.",
            );
        }
        sync_dynamic_hud(&s);
    })?;

    append_dock_sep(&bar)?;

    let view_btn = button(&bar, "1st/3rd")?;
    view_btn.set_id("native-view-toggle");
    view_btn.set_class_name("native-pill");
    view_btn.set_attribute("data-key", "V")?;
    view_btn.set_attribute("aria-pressed", "false")?;
    view_btn.set_attribute("title", "Toggle 1st / 3rd person perspective (V)")?;
    view_btn.set_attribute("aria-label", "Toggle 1st or 3rd person camera perspective (key V)")?;
    let s = state.clone();
    event(view_btn.unchecked_ref(), "click", move |_| {
        let first_person = {
            let mut w = s.borrow_mut();
            !super::locomotion::toggle_perspective(&mut w)
        };
        emit_custom_event(
            "webizen:camera-perspective-toggle",
            &json!({
                "first_person": first_person,
                "perspective": if first_person { "first-person" } else { "third-person-chase" }
            }),
        );
        sync_dynamic_hud(&s);
    })?;

    let freelook_btn = button(&bar, "Free-Look")?;
    freelook_btn.set_id("native-freelook-toggle");
    freelook_btn.set_class_name("native-pill dock-desktop-pill");
    freelook_btn.set_attribute("data-key", "M")?;
    freelook_btn.set_attribute("aria-pressed", "false")?;
    freelook_btn.set_attribute("title", "Lock mouse cursor for smooth mouselook (M, Esc to unlock)")?;
    freelook_btn.set_attribute("aria-label", "Toggle pointer-locked mouselook (key M)")?;
    let s = state.clone();
    event(freelook_btn.unchecked_ref(), "click", move |_| {
        let was_locked = doc().pointer_lock_element().is_some();
        {
            let w = s.borrow();
            let _ = super::input::toggle_pointer_lock(w.canvas.unchecked_ref());
        }
        let locked = doc().pointer_lock_element().is_some();
        if let Some(btn) = doc().get_element_by_id("native-freelook-toggle") {
            let _ = btn.set_attribute("aria-pressed", if locked { "true" } else { "false" });
        }
        if locked {
            text(
                "native-world-status",
                "Mouse Free-Look locked — move mouse to steer camera; press M or Esc to release.",
            );
        } else if was_locked {
            text("native-world-status", "Mouse cursor released.");
        }
    })?;

    append_dock_sep(&bar)?;

    let rhizo = button(&bar, "Rhizosphere")?;
    rhizo.set_id("native-rhizosphere-toggle");
    rhizo.set_class_name("native-pill");
    rhizo.set_attribute("data-key", "R")?;
    rhizo.set_attribute("aria-pressed", "false")?;
    rhizo.set_attribute("title", "Toggle Rhizosphere & Mycelium X-Ray Lens (R)")?;
    rhizo.set_attribute("aria-label", "Toggle Rhizosphere X-Ray Lens (key R)")?;
    let s = state.clone();
    event(rhizo.unchecked_ref(), "click", move |_| {
        let active = {
            let mut w = s.borrow_mut();
            super::locomotion::toggle_rhizosphere_xray(&mut w)
        };
        emit_custom_event("webizen:rhizosphere-toggle", &json!({ "active": active }));
        sync_dynamic_hud(&s);
    })?;

    let anatomy = button(&bar, "Anatomy")?;
    anatomy.set_id("native-anatomy-toggle");
    anatomy.set_class_name("native-pill");
    anatomy.set_attribute("aria-controls", "native-anatomy-drawer")?;
    anatomy.set_attribute("aria-expanded", "false")?;
    anatomy.set_attribute("aria-pressed", "false")?;
    anatomy.set_attribute("title", "Inspect Anatomy & Personal Wellbeing Dyad")?;
    anatomy.set_attribute(
        "aria-label",
        "Toggle subject-aware anatomy inspection and personal wellbeing dyad drawer",
    )?;
    let s = state.clone();
    event(anatomy.unchecked_ref(), "click", move |_| {
        let active = {
            let mut w = s.borrow_mut();
            super::locomotion::toggle_anatomy_xray(&mut w)
        };
        super::play::html_class(active, "anatomy-xray");
        set_anatomy_drawer_open(active);
        let subject = current_anatomy_subject_id();
        let organ = current_anatomy_organ();
        emit_custom_event(
            "webizen:anatomy-toggle",
            &json!({ "active": active, "subject": subject, "organ": organ }),
        );
        emit_custom_event("webizen:anatomy-xray-toggle", &json!({ "active": active }));
        sync_dynamic_hud(&s);
    })?;

    let inspect = button(&bar, "Inspect")?;
    inspect.set_id("native-inspect-action");
    inspect.set_class_name("native-pill");
    inspect.set_attribute("data-key", "E")?;
    inspect.set_attribute("title", "Inspect nearest species or exhibit (E)")?;
    inspect.set_attribute("aria-label", "Inspect nearest species or exhibit (key E)")?;
    let s = state.clone();
    event(inspect.unchecked_ref(), "click", move |_| {
        let mut w = s.borrow_mut();
        if let Err(e) = super::play::interact_nearest(&mut w) {
            show_error(e);
        } else {
            #[cfg(target_arch = "wasm32")]
            {
                let place_id = w.receipt["place"]
                    .as_str()
                    .unwrap_or("nearest")
                    .to_string();
                let payload = json!({
                    "source": "hud-inspect",
                    "place": place_id,
                })
                .to_string();
                dispatch_chora_inspect_dataset("inspect", &place_id, &payload);
            }
        }
    })?;

    if let Some(play_btn) = doc().get_element_by_id("native-play-toggle") {
        play_btn.set_class_name("native-pill native-play-dock-btn");
        bar.append_child(&play_btn)?;
        normalize_play_toggle_label(&doc());
        event(play_btn.unchecked_ref(), "click", move |_| {
            normalize_play_toggle_label(&doc());
        })?;
    }

    let fly_nav = element("native-fly-controls", "nav")?;
    fly_nav.set_attribute("aria-label", "Vertical flight controls")?;
    fly_nav.set_attribute("hidden", "")?;
    fly_nav.set_text_content(None);

    let up_btn = button(&fly_nav, "Ascend")?;
    up_btn.set_id("native-fly-up");
    up_btn.set_class_name("native-pill");
    up_btn.set_attribute("data-key", "Space")?;
    up_btn.set_attribute("aria-label", "Ascend in flight")?;
    event(up_btn.unchecked_ref(), "pointerdown", move |e| {
        e.stop_propagation();
        super::locomotion::set_vertical_input(Some(true), None);
    })?;
    for ev_name in ["pointerup", "pointercancel", "pointerleave"] {
        event(up_btn.unchecked_ref(), ev_name, move |_| {
            super::locomotion::set_vertical_input(Some(false), None);
        })?;
    }

    let down_btn = button(&fly_nav, "Descend")?;
    down_btn.set_id("native-fly-down");
    down_btn.set_class_name("native-pill");
    down_btn.set_attribute("data-key", "Q")?;
    down_btn.set_attribute("aria-label", "Descend in flight")?;
    event(down_btn.unchecked_ref(), "pointerdown", move |e| {
        e.stop_propagation();
        super::locomotion::set_vertical_input(None, Some(true));
    })?;
    for ev_name in ["pointerup", "pointercancel", "pointerleave"] {
        event(down_btn.unchecked_ref(), ev_name, move |_| {
            super::locomotion::set_vertical_input(None, Some(false));
        })?;
    }

    Ok(())
}

const ANATOMY_DEFAULT_SUBJECT_ID: &str = "explorer-tim";
const ANATOMY_DEFAULT_SUBJECT_LABEL: &str = "Tim · Homo sapiens (Adult Male XY)";
const ANATOMY_DEFAULT_ORGAN: &str = "whole-body-ecorche";
const ANATOMY_ORGANS: [(&str, &str); 9] = [
    ("whole-body-ecorche", "Whole-Body Écorché"),
    ("heart", "Heart"),
    ("brain", "Brain"),
    ("lungs", "Lungs"),
    ("liver", "Liver"),
    ("kidneys", "Kidneys"),
    ("spine", "Spine"),
    ("ribcage", "Ribcage"),
    ("pelvis", "Pelvis"),
];

fn current_anatomy_subject_id() -> String {
    HUD_UI.with(|h| {
        let s = h.borrow();
        if s.anatomy_subject_id.is_empty() {
            ANATOMY_DEFAULT_SUBJECT_ID.to_string()
        } else {
            s.anatomy_subject_id.clone()
        }
    })
}

fn current_anatomy_organ() -> String {
    HUD_UI.with(|h| {
        let s = h.borrow();
        if s.anatomy_selected_organ.is_empty() {
            ANATOMY_DEFAULT_ORGAN.to_string()
        } else {
            s.anatomy_selected_organ.clone()
        }
    })
}

fn set_anatomy_drawer_open(open: bool) {
    let d = doc();
    if open {
        #[cfg(target_arch = "wasm32")]
        super::explorer_ui::close_drawer();
        set_atlas_drawer_open(false);
        if is_element_open(&d, "native-dash-phone") {
            set_active_top_drawer(None, false);
        }
    }
    if let Some(drawer) = d.get_element_by_id("native-anatomy-drawer") {
        let _ = if open {
            drawer.remove_attribute("hidden")
        } else {
            drawer.set_attribute("hidden", "")
        };
    }
    if let Some(btn) = d.get_element_by_id("native-anatomy-toggle") {
        let _ = btn.set_attribute("aria-expanded", if open { "true" } else { "false" });
    }
    sync_minimap_visibility();
}

fn sync_anatomy_organ_buttons(selected_slug: &str) {
    let d = doc();
    let norm = selected_slug.trim().to_ascii_lowercase();
    let mut matched_label: Option<&str> = None;
    for (slug, label) in ANATOMY_ORGANS {
        let btn_id = format!("native-anatomy-organ-{slug}");
        let active = slug == norm.as_str();
        if active {
            matched_label = Some(label);
        }
        if let Some(btn) = d.get_element_by_id(&btn_id) {
            let _ = btn.set_attribute("aria-pressed", if active { "true" } else { "false" });
        }
    }
    if let Some(label) = matched_label {
        text(
            "native-anatomy-organ-status",
            &format!("Active anatomical focus: {label} ({norm})."),
        );
    }
}

fn select_anatomy_organ(slug: &str, label: &str) {
    set_anatomy_drawer_subject_view(
        false,
        ANATOMY_DEFAULT_SUBJECT_ID,
        ANATOMY_DEFAULT_SUBJECT_LABEL,
        None,
    );
    HUD_UI.with(|h| {
        let mut st = h.borrow_mut();
        st.anatomy_subject_id = ANATOMY_DEFAULT_SUBJECT_ID.to_string();
        st.anatomy_selected_organ = slug.to_string();
    });
    sync_anatomy_organ_buttons(slug);
    text(
        "native-anatomy-organ-status",
        &format!("Active anatomical focus: {label} ({slug})."),
    );
    emit_custom_event(
        "webizen:anatomy-select-organ",
        &json!({
            "organ": slug,
            "label": label,
            "subject": ANATOMY_DEFAULT_SUBJECT_ID,
        }),
    );
}

fn set_anatomy_drawer_subject_view(
    is_species: bool,
    subject_id: &str,
    subject_label: &str,
    species_status: Option<&str>,
) {
    let d = doc();
    HUD_UI.with(|h| {
        h.borrow_mut().anatomy_subject_id = subject_id.to_string();
    });
    text(
        "native-anatomy-subject-kind",
        if is_species {
            "Active Species Anatomy Target"
        } else {
            "Active Personal Dyad Target"
        },
    );
    text("native-anatomy-subject-name", subject_label);
    if let Some(tim_card) = d.get_element_by_id("native-anatomy-tim-card") {
        let _ = if is_species {
            tim_card.set_attribute("hidden", "")
        } else {
            tim_card.remove_attribute("hidden")
        };
    }
    if let Some(sp_card) = d.get_element_by_id("native-anatomy-species-card") {
        let _ = if is_species {
            sp_card.remove_attribute("hidden")
        } else {
            sp_card.set_attribute("hidden", "")
        };
    }
    if is_species {
        text("native-anatomy-species-uri", subject_id);
        text(
            "native-anatomy-species-status",
            species_status.unwrap_or(
                "Anatomical & rhizosphere inspection active for selected intenteco species.",
            ),
        );
    }
}

fn reset_anatomy_to_tim() {
    set_anatomy_drawer_subject_view(
        false,
        ANATOMY_DEFAULT_SUBJECT_ID,
        ANATOMY_DEFAULT_SUBJECT_LABEL,
        None,
    );
    select_anatomy_organ(ANATOMY_DEFAULT_ORGAN, "Whole-Body Écorché");
    emit_custom_event(
        "webizen:anatomy-toggle",
        &json!({
            "active": true,
            "subject": ANATOMY_DEFAULT_SUBJECT_ID,
            "organ": ANATOMY_DEFAULT_ORGAN,
        }),
    );
}

fn apply_anatomy_state(detail: &JsValue) {
    let kind = read_js_string(detail, "kind");
    let species_class = read_js_string(detail, "species_class");
    let taxon_raw = read_js_string(detail, "taxon")
        .or_else(|| read_js_string(detail, "species"))
        .or_else(|| read_js_string(detail, "uri"))
        .or_else(|| read_js_string(detail, "subject_id"))
        .or_else(|| read_js_string(detail, "id"))
        .unwrap_or_default();
    let label_raw = read_js_string(detail, "subject_label")
        .or_else(|| read_js_string(detail, "label"))
        .or_else(|| read_js_string(detail, "name"))
        .or_else(|| read_js_string(detail, "subject"))
        .unwrap_or_default();
    let status_raw = read_js_string(detail, "status")
        .or_else(|| read_js_string(detail, "rhizosphere_status"))
        .or_else(|| read_js_string(detail, "summary"));
    let organ_raw = read_js_string(detail, "organ");
    let open_opt = read_js_bool(detail, "open").or_else(|| read_js_bool(detail, "active"));

    let taxon_norm = taxon_raw.trim().to_ascii_lowercase();
    let is_tim_subject = species_class
        .as_deref()
        .map(|s| s.eq_ignore_ascii_case("homo-sapiens-male"))
        .unwrap_or(false)
        || matches!(
            taxon_norm.as_str(),
            "explorer-tim"
                | "tim"
                | "tim-homo-sapiens"
                | "homo-sapiens"
                | "homo_sapiens"
                | "homo-sapiens-male"
                | "self"
        );

    let is_species = !is_tim_subject
        && (kind.as_deref() == Some("species")
            || species_class.as_deref() == Some("species")
            || taxon_raw.starts_with("intenteco/")
            || label_raw.starts_with("intenteco/")
            || !taxon_raw.is_empty());

    if is_species {
        let id = if !taxon_raw.is_empty() {
            taxon_raw
        } else {
            label_raw.clone()
        };
        let label = if !label_raw.is_empty() {
            clean_label(&label_raw).to_string()
        } else {
            id.clone()
        };
        set_anatomy_drawer_subject_view(true, &id, &label, status_raw.as_deref());
    } else if is_tim_subject || !taxon_raw.is_empty() || !label_raw.is_empty() {
        let label = if !label_raw.is_empty() {
            clean_label(&label_raw).to_string()
        } else {
            ANATOMY_DEFAULT_SUBJECT_LABEL.to_string()
        };
        set_anatomy_drawer_subject_view(false, ANATOMY_DEFAULT_SUBJECT_ID, &label, None);
    }

    if let Some(organ_slug) = organ_raw {
        if !organ_slug.is_empty() {
            HUD_UI.with(|h| h.borrow_mut().anatomy_selected_organ = organ_slug.clone());
            sync_anatomy_organ_buttons(&organ_slug);
        }
    }

    if let Some(open) = open_opt {
        set_anatomy_drawer_open(open);
    }
}

fn install_anatomy_drawer(state: &Shared) -> Result<(), JsValue> {
    let drawer = element("native-anatomy-drawer", "aside")?;
    drawer.set_attribute("role", "region")?;
    drawer.set_attribute(
        "aria-label",
        "Subject-aware anatomy and personal health and wellbeing dyad reflection",
    )?;
    drawer.set_attribute("hidden", "")?;
    drawer.set_text_content(None);

    let head = doc().create_element("div")?;
    head.set_class_name("anat-head");
    let title = doc().create_element("h2")?;
    title.set_text_content(Some("Anatomy & Wellbeing Dyad"));
    head.append_child(&title)?;

    let close_btn = button(&head, "✕")?;
    close_btn.set_id("native-anatomy-close");
    close_btn.set_class_name("anat-close");
    close_btn.set_attribute("aria-label", "Close Anatomy and Wellbeing Dyad drawer")?;
    let s_close = state.clone();
    event(close_btn.unchecked_ref(), "click", move |_| {
        set_anatomy_drawer_open(false);
        if super::locomotion::anatomy_xray_active() {
            if let Ok(mut w) = s_close.try_borrow_mut() {
                let _ = super::locomotion::toggle_anatomy_xray(&mut w);
            }
            super::play::html_class(false, "anatomy-xray");
        }
        let subject = current_anatomy_subject_id();
        let organ = current_anatomy_organ();
        emit_custom_event(
            "webizen:anatomy-toggle",
            &json!({ "active": false, "subject": subject, "organ": organ }),
        );
        emit_custom_event("webizen:anatomy-xray-toggle", &json!({ "active": false }));
        sync_dynamic_hud(&s_close);
    })?;
    drawer.append_child(&head)?;

    let subject_box = doc().create_element("div")?;
    subject_box.set_class_name("anat-subject");
    let subject_kind = doc().create_element("small")?;
    subject_kind.set_id("native-anatomy-subject-kind");
    subject_kind.set_text_content(Some("Active Personal Dyad Target"));
    let subject_name = doc().create_element("strong")?;
    subject_name.set_id("native-anatomy-subject-name");
    subject_name.set_text_content(Some(ANATOMY_DEFAULT_SUBJECT_LABEL));
    subject_box.append_child(&subject_kind)?;
    subject_box.append_child(&subject_name)?;
    drawer.append_child(&subject_box)?;

    let tim_card = doc().create_element("section")?;
    tim_card.set_id("native-anatomy-tim-card");
    tim_card.set_class_name("anat-card");
    tim_card.set_attribute("aria-label", "Personal Health and Wellbeing Reflection")?;

    let tim_heading = doc().create_element("h3")?;
    tim_heading.set_text_content(Some("Personal Health & Wellbeing Reflection"));
    tim_card.append_child(&tim_heading)?;

    let custody = doc().create_element("p")?;
    custody.set_class_name("anat-custody");
    custody.set_text_content(Some(
        "Private Sanctuary Custody · Zero-RGBA Q42EMF64 v4 · Non-Diagnostic Co-Inquiry · clinicalReleaseGate: held-pending-qualified-review",
    ));
    tim_card.append_child(&custody)?;

    let organ_grid = doc().create_element("div")?;
    organ_grid.set_id("native-anatomy-organ-grid");
    organ_grid.set_class_name("anat-organ-grid");
    organ_grid.set_attribute("role", "group")?;
    organ_grid.set_attribute("aria-label", "Anatomical focus selector")?;

    for (slug, label) in ANATOMY_ORGANS {
        let btn = button(&organ_grid, label)?;
        btn.set_id(&format!("native-anatomy-organ-{slug}"));
        btn.set_class_name("anat-organ-btn");
        btn.set_attribute("data-organ", slug)?;
        btn.set_attribute(
            "aria-pressed",
            if slug == ANATOMY_DEFAULT_ORGAN { "true" } else { "false" },
        )?;
        event(btn.unchecked_ref(), "click", move |_| {
            select_anatomy_organ(slug, label);
        })?;
    }
    tim_card.append_child(&organ_grid)?;

    let organ_status = doc().create_element("p")?;
    organ_status.set_id("native-anatomy-organ-status");
    organ_status.set_class_name("anat-status");
    organ_status.set_text_content(Some(
        "Active anatomical focus: Whole-Body Écorché (whole-body-ecorche).",
    ));
    tim_card.append_child(&organ_status)?;
    drawer.append_child(&tim_card)?;

    let species_card = doc().create_element("section")?;
    species_card.set_id("native-anatomy-species-card");
    species_card.set_class_name("anat-card");
    species_card.set_attribute("aria-label", "Species Anatomy and Rhizosphere Inspection")?;
    species_card.set_attribute("hidden", "")?;

    let sp_heading = doc().create_element("h3")?;
    sp_heading.set_text_content(Some("Species Anatomy & Rhizosphere Inspection"));
    species_card.append_child(&sp_heading)?;

    let sp_uri = doc().create_element("p")?;
    sp_uri.set_id("native-anatomy-species-uri");
    sp_uri.set_class_name("anat-custody");
    sp_uri.set_text_content(Some("intenteco/*"));
    species_card.append_child(&sp_uri)?;

    let sp_status = doc().create_element("p")?;
    sp_status.set_id("native-anatomy-species-status");
    sp_status.set_class_name("anat-status");
    sp_status.set_text_content(Some(
        "Anatomical & rhizosphere inspection active for selected species.",
    ));
    species_card.append_child(&sp_status)?;

    let switch_tim = button(&species_card, "Inspect My Dyad (Tim)")?;
    switch_tim.set_id("native-anatomy-switch-tim");
    switch_tim.set_class_name("anat-switch-btn");
    event(switch_tim.unchecked_ref(), "click", move |_| {
        reset_anatomy_to_tim();
    })?;
    drawer.append_child(&species_card)?;

    Ok(())
}

fn set_atlas_drawer_open(open: bool) {
    let d = doc();
    if open {
        #[cfg(target_arch = "wasm32")]
        super::explorer_ui::close_drawer();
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
    super::australia_map::on_atlas_open(open);
}

pub(super) fn close_atlas_drawer_public() {
    set_atlas_drawer_open(false);
}

pub(super) fn set_text_if_present(id: &str, value: &str) {
    if let Some(el) = doc().get_element_by_id(id) {
        el.set_text_content(Some(value));
    }
}

fn toggle_atlas_drawer() -> bool {
    let d = doc();
    let next = !is_element_open(&d, "native-atlas-drawer");
    set_atlas_drawer_open(next);
    next
}

pub(super) fn navigate_world_zone(zone_id: &str, label: &str, lat: f64, lon: f64) {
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

fn install_atlas_drawer() -> Result<(), JsValue> {
    #[cfg(target_arch = "wasm32")]
    {
        return super::australia_map::install_atlas_drawer();
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        Ok(())
    }
}

fn install_vehicle_cluster(state: &Shared) -> Result<(), JsValue> {
    let cluster = element("native-vehicle-cluster", "aside")?;
    cluster.set_attribute("role", "region")?;
    cluster.set_attribute("aria-label", "Touring wagon and aero-orbital instrument cluster")?;
    cluster.set_attribute("hidden", "")?;
    cluster.set_text_content(None);

    let head = doc().create_element("div")?;
    head.set_class_name("veh-cluster-head");
    let stage_badge = doc().create_element("span")?;
    stage_badge.set_id("native-veh-stage-badge");
    stage_badge.set_class_name("veh-stage-badge");
    stage_badge.set_attribute("data-stage", "ground-drive")?;
    stage_badge.set_text_content(Some("ROAD DRIVE"));
    head.append_child(&stage_badge)?;
    let speed_bar = doc().create_element("div")?;
    speed_bar.set_class_name("veh-speed-bar");
    speed_bar.set_attribute("aria-hidden", "true")?;
    let speed_fill = doc().create_element("span")?;
    speed_fill.set_id("native-veh-speed-fill");
    speed_fill.set_class_name("veh-speed-fill");
    speed_bar.append_child(&speed_fill)?;
    head.append_child(&speed_bar)?;
    cluster.append_child(&head)?;

    let row = doc().create_element("div")?;
    row.set_class_name("veh-telemetry-row");

    let speed_box = doc().create_element("div")?;
    speed_box.set_class_name("veh-metric veh-speed-box");
    let speed_val = doc().create_element("span")?;
    speed_val.set_id("native-veh-speed");
    speed_val.set_class_name("veh-speed-val");
    speed_val.set_text_content(Some("0"));
    let speed_unit = doc().create_element("span")?;
    speed_unit.set_id("native-veh-speed-unit");
    speed_unit.set_class_name("veh-speed-unit");
    speed_unit.set_text_content(Some("km/h"));
    speed_box.append_child(&speed_val)?;
    speed_box.append_child(&speed_unit)?;
    row.append_child(&speed_box)?;

    let gear_box = doc().create_element("div")?;
    gear_box.set_class_name("veh-metric veh-gear-box");
    let gear_lbl = doc().create_element("span")?;
    gear_lbl.set_class_name("veh-label");
    gear_lbl.set_text_content(Some("REGIME"));
    let gear_val = doc().create_element("span")?;
    gear_val.set_id("native-veh-gear");
    gear_val.set_class_name("veh-gear-val");
    gear_val.set_text_content(Some("P"));
    gear_box.append_child(&gear_lbl)?;
    gear_box.append_child(&gear_val)?;
    row.append_child(&gear_box)?;

    let incline_box = doc().create_element("div")?;
    incline_box.set_class_name("veh-metric veh-incline-box");
    let inc_lbl = doc().create_element("span")?;
    inc_lbl.set_class_name("veh-label");
    inc_lbl.set_text_content(Some("ATTITUDE"));
    let inc_vals = doc().create_element("span")?;
    inc_vals.set_class_name("veh-incline-vals");
    let pitch_el = doc().create_element("span")?;
    pitch_el.set_id("native-veh-pitch");
    pitch_el.set_text_content(Some("+0.0°"));
    let slash = doc().create_element("span")?;
    slash.set_text_content(Some(" / "));
    let roll_el = doc().create_element("span")?;
    roll_el.set_id("native-veh-roll");
    roll_el.set_text_content(Some("+0.0°"));
    inc_vals.append_child(&pitch_el)?;
    inc_vals.append_child(&slash)?;
    inc_vals.append_child(&roll_el)?;
    incline_box.append_child(&inc_lbl)?;
    incline_box.append_child(&inc_vals)?;
    row.append_child(&incline_box)?;

    let traction_box = doc().create_element("div")?;
    traction_box.set_class_name("veh-metric veh-traction-box");
    let tr_lbl = doc().create_element("span")?;
    tr_lbl.set_class_name("veh-label");
    tr_lbl.set_text_content(Some("MEDIUM"));
    let tr_val = doc().create_element("span")?;
    tr_val.set_id("native-veh-traction");
    tr_val.set_class_name("veh-traction-val");
    tr_val.set_attribute("data-surface", "Bitumen")?;
    tr_val.set_text_content(Some("Bitumen"));
    traction_box.append_child(&tr_lbl)?;
    traction_box.append_child(&tr_val)?;
    row.append_child(&traction_box)?;

    cluster.append_child(&row)?;

    let actions = doc().create_element("div")?;
    actions.set_class_name("veh-actions-row");
    actions.set_attribute("role", "group")?;
    actions.set_attribute("aria-label", "Vehicle, conversion, and warp quick actions")?;

    let mib_btn = button(&actions, "Aero-Flight")?;
    mib_btn.set_id("native-veh-mib");
    mib_btn.set_class_name("native-pill veh-action-pill veh-convert-pill");
    mib_btn.set_attribute("data-key", "T")?;
    mib_btn.set_attribute("aria-pressed", "false")?;
    mib_btn.set_attribute(
        "aria-label",
        "Toggle road-to-aero-orbital flight conversion (key T)",
    )?;
    let s = state.clone();
    event(mib_btn.unchecked_ref(), "click", move |_| {
        emit_custom_event(
            "webizen:craft-convert-toggle",
            &json!({ "source": "vehicle-cluster" }),
        );
        sync_dynamic_hud(&s);
    })?;

    let warp_btn = button(&actions, "Warp")?;
    warp_btn.set_id("native-veh-warp");
    warp_btn.set_class_name("native-pill veh-action-pill veh-warp-pill");
    warp_btn.set_attribute("data-key", "B")?;
    warp_btn.set_attribute("aria-pressed", "false")?;
    warp_btn.set_attribute(
        "aria-label",
        "Engage or disengage Alcubierre warp bubble above 2.5 km altitude (key B)",
    )?;
    let s = state.clone();
    event(warp_btn.unchecked_ref(), "click", move |_| {
        emit_custom_event(
            "webizen:warp-toggle",
            &json!({ "source": "vehicle-cluster" }),
        );
        sync_dynamic_hud(&s);
    })?;

    let hitch_btn = button(&actions, "Hitch")?;
    hitch_btn.set_id("native-veh-hitch");
    hitch_btn.set_class_name("native-pill veh-action-pill");
    hitch_btn.set_attribute("data-key", "H")?;
    hitch_btn.set_attribute("aria-pressed", "false")?;
    hitch_btn.set_attribute("aria-label", "Hitch or unhitch camper trailer (key H)")?;
    let s = state.clone();
    event(hitch_btn.unchecked_ref(), "click", move |_| {
        emit_custom_event("webizen:hitch-toggle", &json!({ "source": "vehicle-cluster" }));
        sync_dynamic_hud(&s);
    })?;

    let lights_btn = button(&actions, "Lights")?;
    lights_btn.set_id("native-veh-lights");
    lights_btn.set_class_name("native-pill veh-action-pill");
    lights_btn.set_attribute("data-key", "L")?;
    lights_btn.set_attribute("aria-pressed", "false")?;
    lights_btn.set_attribute("aria-label", "Toggle headlights (key L)")?;
    let s = state.clone();
    event(lights_btn.unchecked_ref(), "click", move |_| {
        emit_custom_event(
            "webizen:headlights-toggle",
            &json!({ "source": "vehicle-cluster" }),
        );
        sync_dynamic_hud(&s);
    })?;

    let cam_btn = button(&actions, "Cam: Chase")?;
    cam_btn.set_id("native-veh-cam");
    cam_btn.set_class_name("native-pill veh-action-pill");
    cam_btn.set_attribute("data-key", "C")?;
    cam_btn.set_attribute("aria-label", "Cycle driving camera: Chase, Bonnet, or Cockpit (key C)")?;
    let s = state.clone();
    event(cam_btn.unchecked_ref(), "click", move |_| {
        emit_custom_event(
            "webizen:drive-camera-toggle",
            &json!({ "source": "vehicle-cluster" }),
        );
        sync_dynamic_hud(&s);
    })?;

    let exit_btn = button(&actions, "Exit")?;
    exit_btn.set_id("native-veh-exit");
    exit_btn.set_class_name("native-pill veh-action-pill veh-exit-pill");
    exit_btn.set_attribute("data-key", "F")?;
    exit_btn.set_attribute("aria-label", "Exit vehicle (key F)")?;
    let s = state.clone();
    event(exit_btn.unchecked_ref(), "click", move |_| {
        clear_drive_touch_inputs();
        emit_custom_event(
            "webizen:drive-toggle",
            &json!({ "active": false, "source": "vehicle-cluster" }),
        );
        sync_dynamic_hud(&s);
    })?;

    cluster.append_child(&actions)?;
    Ok(())
}

fn emit_touch_pedal_state() {
    let (throttle, brake, steer, l, r, b, a) = TOUCH_DRIVE.with(|t| {
        let st = t.borrow();
        let steer = (if st.right { 1.0_f64 } else { 0.0_f64 })
            - (if st.left { 1.0_f64 } else { 0.0_f64 });
        let throttle = if st.accel { 1.0_f64 } else { 0.0_f64 };
        let brake = if st.brake { 1.0_f64 } else { 0.0_f64 };
        (throttle, brake, steer, st.left, st.right, st.brake, st.accel)
    });
    let d = doc();
    for (id, pressed) in [
        ("native-drive-steer-left", l),
        ("native-drive-steer-right", r),
        ("native-drive-brake", b),
        ("native-drive-accel", a),
    ] {
        if let Some(el) = d.get_element_by_id(id) {
            let _ = el.set_attribute("aria-pressed", if pressed { "true" } else { "false" });
        }
    }
    emit_custom_event(
        "webizen:pedal-input",
        &json!({ "throttle": throttle, "brake": brake, "steer": steer }),
    );
}

fn clear_drive_touch_inputs() {
    let had_any = TOUCH_DRIVE.with(|t| {
        let mut st = t.borrow_mut();
        let any = st.left || st.right || st.brake || st.accel;
        *st = TouchDriveState::default();
        any
    });
    if had_any {
        emit_touch_pedal_state();
    }
}

fn bind_drive_touch_button(btn: &Element, slot: usize) -> Result<(), JsValue> {
    let btn_down = btn.clone();
    event(btn.unchecked_ref(), "pointerdown", move |e| {
        e.prevent_default();
        e.stop_propagation();
        if let Ok(p) = e.dyn_into::<PointerEvent>() {
            let _ = btn_down.set_pointer_capture(p.pointer_id());
            TOUCH_DRIVE.with(|t| {
                let mut st = t.borrow_mut();
                st.pointers[slot] = Some(p.pointer_id());
                match slot {
                    0 => st.left = true,
                    1 => st.right = true,
                    2 => st.brake = true,
                    _ => st.accel = true,
                }
            });
            emit_touch_pedal_state();
        }
    })?;
    for ev_name in ["pointerup", "pointercancel", "lostpointercapture"] {
        let btn_up = btn.clone();
        event(btn.unchecked_ref(), ev_name, move |e| {
            e.stop_propagation();
            if let Ok(p) = e.dyn_into::<PointerEvent>() {
                let changed = TOUCH_DRIVE.with(|t| {
                    let mut st = t.borrow_mut();
                    if st.pointers[slot] == Some(p.pointer_id()) || st.pointers[slot].is_none() {
                        let _ = btn_up.release_pointer_capture(p.pointer_id());
                        st.pointers[slot] = None;
                        match slot {
                            0 => st.left = false,
                            1 => st.right = false,
                            2 => st.brake = false,
                            _ => st.accel = false,
                        }
                        true
                    } else {
                        false
                    }
                });
                if changed {
                    emit_touch_pedal_state();
                }
            }
        })?;
    }
    Ok(())
}

fn install_drive_touch() -> Result<(), JsValue> {
    let root = element("native-drive-touch", "div")?;
    root.set_attribute("role", "group")?;
    root.set_attribute("aria-label", "Touch driving steering and pedals")?;
    root.set_attribute("hidden", "")?;
    root.set_text_content(None);

    let steer_group = doc().create_element("div")?;
    steer_group.set_class_name("drive-touch-steer");
    let left_btn = button(&steer_group, "◀ Left")?;
    left_btn.set_id("native-drive-steer-left");
    left_btn.set_class_name("native-pill drive-touch-btn");
    left_btn.set_attribute("aria-pressed", "false")?;
    left_btn.set_attribute("aria-label", "Steer left")?;
    bind_drive_touch_button(&left_btn, 0)?;

    let right_btn = button(&steer_group, "Right ▶")?;
    right_btn.set_id("native-drive-steer-right");
    right_btn.set_class_name("native-pill drive-touch-btn");
    right_btn.set_attribute("aria-pressed", "false")?;
    right_btn.set_attribute("aria-label", "Steer right")?;
    bind_drive_touch_button(&right_btn, 1)?;
    root.append_child(&steer_group)?;

    let pedal_group = doc().create_element("div")?;
    pedal_group.set_class_name("drive-touch-pedals");
    let brake_btn = button(&pedal_group, "Brake")?;
    brake_btn.set_id("native-drive-brake");
    brake_btn.set_class_name("native-pill drive-touch-btn drive-pedal-brake");
    brake_btn.set_attribute("aria-pressed", "false")?;
    brake_btn.set_attribute("aria-label", "Brake or reverse")?;
    bind_drive_touch_button(&brake_btn, 2)?;

    let accel_btn = button(&pedal_group, "Accel")?;
    accel_btn.set_id("native-drive-accel");
    accel_btn.set_class_name("native-pill drive-touch-btn drive-pedal-accel");
    accel_btn.set_attribute("aria-pressed", "false")?;
    accel_btn.set_attribute("aria-label", "Accelerate")?;
    bind_drive_touch_button(&accel_btn, 3)?;
    root.append_child(&pedal_group)?;

    Ok(())
}

fn install_touch_joystick() -> Result<(), JsValue> {
    let joy = element("native-touch-joystick", "div")?;
    joy.set_attribute("role", "application")?;
    joy.set_attribute("aria-label", "Virtual movement thumbstick")?;
    joy.set_attribute("hidden", "")?;
    joy.set_text_content(None);
    let knob = doc().create_element("span")?;
    knob.set_id("native-touch-knob");
    knob.set_attribute("aria-hidden", "true")?;
    joy.append_child(&knob)?;

    let active_pointer: std::rc::Rc<std::cell::RefCell<Option<(i32, f64, f64)>>> =
        std::rc::Rc::new(std::cell::RefCell::new(None));

    let joy_down = joy.clone();
    let knob_down = knob.clone();
    let ptr_down = active_pointer.clone();
    event(joy.unchecked_ref(), "pointerdown", move |e| {
        e.stop_propagation();
        e.prevent_default();
        if let Ok(p) = e.dyn_into::<PointerEvent>() {
            let _ = joy_down.set_pointer_capture(p.pointer_id());
            let rect = joy_down.get_bounding_client_rect();
            let cx = rect.left() + rect.width() * 0.5;
            let cy = rect.top() + rect.height() * 0.5;
            *ptr_down.borrow_mut() = Some((p.pointer_id(), cx, cy));
            update_joystick_knob(&knob_down, p.client_x() as f64 - cx, p.client_y() as f64 - cy);
        }
    })?;

    let knob_move = knob.clone();
    let ptr_move = active_pointer.clone();
    event(joy.unchecked_ref(), "pointermove", move |e| {
        e.stop_propagation();
        if let Ok(p) = e.dyn_into::<PointerEvent>() {
            if let Some((id, cx, cy)) = *ptr_move.borrow() {
                if id == p.pointer_id() {
                    update_joystick_knob(
                        &knob_move,
                        p.client_x() as f64 - cx,
                        p.client_y() as f64 - cy,
                    );
                }
            }
        }
    })?;

    for ev_name in ["pointerup", "pointercancel"] {
        let joy_end = joy.clone();
        let knob_end = knob.clone();
        let ptr_end = active_pointer.clone();
        event(joy.unchecked_ref(), ev_name, move |e| {
            e.stop_propagation();
            if let Ok(p) = e.dyn_into::<PointerEvent>() {
                if let Some((id, _, _)) = *ptr_end.borrow() {
                    if id == p.pointer_id() {
                        let _ = joy_end.release_pointer_capture(id);
                        *ptr_end.borrow_mut() = None;
                        let _ = knob_end.set_attribute("style", "transform:translate(0px,0px)");
                        super::locomotion::clear_joystick_input();
                    }
                }
            }
        })?;
    }

    Ok(())
}

fn update_joystick_knob(knob: &Element, dx: f64, dy: f64) {
    let max_r = super::locomotion::JOYSTICK_MAX_RADIUS_PX;
    let len = (dx * dx + dy * dy).sqrt();
    let (kx, ky) = if len > max_r && len > 1e-6 {
        (dx * max_r / len, dy * max_r / len)
    } else {
        (dx, dy)
    };
    let _ = knob.set_attribute(
        "style",
        &format!("transform:translate({kx:.1}px,{ky:.1}px)"),
    );
    super::locomotion::set_joystick_input(dx, dy, max_r);
}

fn read_vehicle_active_js() -> bool {
    let veh = read_window_global("__webizenVehicleState");
    read_js_bool(&veh, "active")
        .or_else(|| read_js_bool(&veh, "driving"))
        .unwrap_or(false)
}

pub(super) fn sync_mode_ui(mode: super::locomotion::MovementMode, rhizosphere: bool) {
    use super::locomotion::MovementMode;
    use super::play::html_class;

    let is_driving = mode == MovementMode::DriveVehicle
        || super::play::is_vehicle_active()
        || read_vehicle_active_js();
    let craft_flying = super::play::is_convertible_craft_flying();
    let anatomy = super::locomotion::anatomy_xray_active();
    let first_person = !super::locomotion::third_person_active();
    let mode_code = match mode {
        MovementMode::ObserveOrbit => 0,
        MovementMode::WalkExplore => 1,
        MovementMode::FlyGlide => 2,
        MovementMode::DriveVehicle => 3,
    };
    let sig = (mode_code, is_driving, craft_flying, rhizosphere, anatomy, first_person);
    let d = doc();
    normalize_play_toggle_label(&d);
    let dom_ready = d.get_element_by_id("native-mode-bar").is_some();
    if dom_ready && HUD_UI.with(|h| h.borrow().last_mode_ui_sig == Some(sig)) {
        return;
    }

    html_class(mode == MovementMode::ObserveOrbit && !is_driving, "mode-observe");
    html_class(mode == MovementMode::WalkExplore && !is_driving, "mode-walk");
    html_class(mode == MovementMode::FlyGlide && !is_driving, "mode-fly");
    html_class(is_driving || craft_flying, "drive-mode");
    html_class(rhizosphere, "rhizosphere-xray");
    html_class(anatomy, "anatomy-xray");

    if let Some(reticle) = d.get_element_by_id("native-reticle") {
        let show_reticle = !is_driving
            && (mode == MovementMode::WalkExplore || mode == MovementMode::FlyGlide);
        if show_reticle {
            let _ = reticle.remove_attribute("hidden");
        } else {
            let _ = reticle.set_attribute("hidden", "");
        }
    }

    let mode_buttons = [
        ("native-mode-observe", mode == MovementMode::ObserveOrbit && !is_driving && !craft_flying),
        ("native-mode-walk", mode == MovementMode::WalkExplore && !is_driving && !craft_flying),
        ("native-mode-drive", is_driving || craft_flying),
        ("native-mode-fly", mode == MovementMode::FlyGlide && !is_driving && !craft_flying),
    ];
    for (id, active) in mode_buttons {
        if let Some(el) = d.get_element_by_id(id) {
            let _ = el.set_attribute("aria-pressed", if active { "true" } else { "false" });
        }
    }
    if let Some(focused) = d.active_element() {
        let focused_id = focused.id();
        if mode_buttons.iter().any(|(id, active)| !*active && *id == focused_id) {
            if let Ok(html_el) = focused.dyn_into::<web_sys::HtmlElement>() {
                let _ = html_el.blur();
            }
        }
    }
    for (id, active) in [
        ("native-view-toggle", first_person),
        ("native-rhizosphere-toggle", rhizosphere),
        ("native-anatomy-toggle", anatomy),
    ] {
        if let Some(el) = d.get_element_by_id(id) {
            let _ = el.set_attribute("aria-pressed", if active { "true" } else { "false" });
        }
    }
    if let Some(anat_btn) = d.get_element_by_id("native-anatomy-toggle") {
        let drawer_open = is_element_open(&d, "native-anatomy-drawer");
        let _ = anat_btn.set_attribute("aria-expanded", if drawer_open { "true" } else { "false" });
    }
    if let Some(view_btn) = d.get_element_by_id("native-view-toggle") {
        let _ = view_btn.set_attribute(
            "aria-label",
            if first_person {
                "Camera view: 1st-person explorer (press V for 3rd-person)"
            } else {
                "Camera view: 3rd-person chase (press V for 1st-person)"
            },
        );
    }
    if let Some(joy) = d.get_element_by_id("native-touch-joystick") {
        if is_driving || mode == MovementMode::ObserveOrbit {
            let _ = joy.set_attribute("hidden", "");
            super::locomotion::clear_joystick_input();
        } else {
            let _ = joy.remove_attribute("hidden");
        }
    }
    if let Some(fly_nav) = d.get_element_by_id("native-fly-controls") {
        if !is_driving && mode == MovementMode::FlyGlide {
            let _ = fly_nav.remove_attribute("hidden");
        } else {
            let _ = fly_nav.set_attribute("hidden", "");
            super::locomotion::set_vertical_input(Some(false), Some(false));
        }
    }
    if let Some(cluster) = d.get_element_by_id("native-vehicle-cluster") {
        if is_driving || craft_flying {
            let _ = cluster.remove_attribute("hidden");
        } else {
            let _ = cluster.set_attribute("hidden", "");
        }
    }
    if let Some(drive_touch) = d.get_element_by_id("native-drive-touch") {
        if is_driving {
            let _ = drive_touch.remove_attribute("hidden");
        } else {
            let _ = drive_touch.set_attribute("hidden", "");
            clear_drive_touch_inputs();
        }
    }
    if dom_ready {
        HUD_UI.with(|h| h.borrow_mut().last_mode_ui_sig = Some(sig));
    }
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
    let selected = {
        let w = state.borrow();
        if w.graph
            .places
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["id"].as_str() == Some(requested))
        {
            requested.to_string()
        } else {
            "field-studio".into()
        }
    };
    place(&mut state.borrow_mut(), &selected)?;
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

fn apply_initial_hash_tour_stop(state: &Shared) -> Result<(), JsValue> {
    let Some(win) = web_sys::window() else {
        return Ok(());
    };
    let loc = win.location();
    let hash = loc.hash().unwrap_or_default();
    let requested = hash.trim_start_matches('#');
    let search = loc.search().unwrap_or_default();
    let query_stop = search
        .trim_start_matches('?')
        .split('&')
        .filter_map(|p| p.split_once('='))
        .find_map(|(k, v)| if k == "stop" { Some(v) } else { None });
    let canvas_spawn = doc()
        .get_element_by_id("native-world")
        .and_then(|c| {
            c.get_attribute("data-default-spawn")
                .filter(|s| !s.trim().is_empty() && s != "field-studio")
                .or_else(|| c.get_attribute("data-place-uri"))
        });

    let candidate = if !requested.is_empty() {
        Some(requested.to_string())
    } else if let Some(qs) = query_stop {
        Some(qs.to_string())
    } else {
        canvas_spawn
    };

    if let Some(ref slug) = candidate {
        if let Some(stop) = super::instruments::species::find_tour_stop(slug) {
            if stop.id != "campsite-clearing" || !requested.is_empty() {
                apply_tour_stop(&mut state.borrow_mut(), stop)?;
            }
        }
    }
    sync_construct_manifold_pills();
    Ok(())
}

fn apply_location_hash_manifold(state: &Shared) {
    let Some(win) = web_sys::window() else {
        return;
    };
    let hash = win.location().hash().unwrap_or_default();
    let requested = hash.trim_start_matches('#');
    if requested.is_empty() {
        return;
    }
    if requested == "native-proof-lab" || requested == "lab" {
        if let Some(lab) = doc().get_element_by_id("native-proof-lab") {
            let _ = lab.remove_attribute("hidden");
            let _ = lab.set_attribute("open", "");
        }
        return;
    }
    if super::space_taxi::is_boarded() && requested != "earth-solar-orbit" {
        if let Ok(mut w) = state.try_borrow_mut() {
            let _ = super::space_taxi::try_alight_world(&mut w);
        }
    }
    if let Some(stop) = super::instruments::species::find_tour_stop(requested) {
        if let Ok(mut w) = state.try_borrow_mut() {
            let _ = apply_tour_stop(&mut w, stop);
        }
        sync_construct_manifold_pills();
        sync_dynamic_hud(state);
        return;
    }
    let has_place = state
        .try_borrow()
        .ok()
        .and_then(|w| {
            w.graph
                .places
                .as_array()
                .map(|arr| arr.iter().any(|p| p["id"].as_str() == Some(requested)))
        })
        .unwrap_or(false);
    if has_place {
        if let Ok(mut w) = state.try_borrow_mut() {
            if super::space_taxi::is_boarded() {
                let _ = super::space_taxi::try_alight_world(&mut w);
            }
            let _ = super::locomotion::set_mode(
                &mut w,
                super::locomotion::MovementMode::ObserveOrbit,
            );
            let _ = place(&mut w, requested);
            apply_time_of_day(&mut w, super::instruments::species::current_time_of_day());
        }
        sync_construct_manifold_pills();
        sync_dynamic_hud(state);
    }
}

fn sync_construct_manifold_pills() {
    let active = {
        #[cfg(target_arch = "wasm32")]
        {
            super::explorer_ui::current_manifold_id()
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            "M2"
        }
    };
    let d = doc();
    for id in ["M0", "M1", "M2"] {
        if let Some(btn) = d.get_element_by_id(&format!("native-manifold-{id}")) {
            let is_cur = id == active;
            let _ = btn.set_attribute("aria-pressed", if is_cur { "true" } else { "false" });
            let _ = btn.set_attribute("aria-current", if is_cur { "page" } else { "false" });
        }
    }
    let active_region_slug = match active {
        "M0" => "earth-solar-orbit",
        "M1" => "community-grounds",
        _ => "field-studio",
    };
    if let Ok(nodes) = d.query_selector_all("header a[data-region-nav]") {
        for i in 0..nodes.length() {
            if let Some(el) = nodes.item(i).and_then(|n| n.dyn_into::<Element>().ok()) {
                let is_cur =
                    el.get_attribute("data-region-nav").as_deref() == Some(active_region_slug);
                if is_cur {
                    let _ = el.set_attribute("aria-current", "page");
                } else {
                    let _ = el.remove_attribute("aria-current");
                }
            }
        }
    }
}

fn navigate_manifold_href(href: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        super::explorer_ui::navigate_to_manifold(href);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(win) = web_sys::window() {
            let _ = win.location().assign(href);
        }
    }
}

fn handle_star_taxi_pad_button(state: &Shared) {
    if super::space_taxi::is_boarded() {
        if let Ok(mut w) = state.try_borrow_mut() {
            let _ = super::space_taxi::try_alight_world(&mut w);
        }
        set_active_top_drawer(None, false);
        sync_dynamic_hud(state);
        return;
    }

    let (pos, _, _, _) = super::locomotion::walker_pose();
    let on_foot =
        super::locomotion::current_mode() == super::locomotion::MovementMode::WalkExplore;
    if on_foot && super::space_taxi::near_visitor(pos[0], pos[2]) {
        if let Ok(mut w) = state.try_borrow_mut() {
            let _ = super::space_taxi::try_board_world(&mut w);
        }
        set_active_top_drawer(None, false);
        #[cfg(target_arch = "wasm32")]
        super::explorer_ui::close_drawer();
        sync_dynamic_hud(state);
        return;
    }

    if is_driving_now() {
        clear_drive_touch_inputs();
        emit_custom_event(
            "webizen:drive-toggle",
            &json!({ "active": false, "source": "star-taxi-pad" }),
        );
    }
    let pad_x = super::space_taxi::TAXI_PARK_X;
    let pad_z = super::space_taxi::TAXI_PARK_Z - 2.4;
    let ground = super::locomotion::catchment_height_at(pad_x, pad_z);
    if let Ok(mut w) = state.try_borrow_mut() {
        super::locomotion::place_walker_at(
            &mut w,
            pad_x,
            ground,
            pad_z,
            std::f32::consts::PI,
            true,
        );
    }
    text(
        "native-world-status",
        "At the OCS Star Taxi pad — press E to board cabin or 3 / Fly to ascend.",
    );
    set_active_top_drawer(None, false);
    sync_dynamic_hud(state);
}

fn is_top_drawer_open(drawer: TopDrawer) -> bool {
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

fn active_top_drawer() -> Option<TopDrawer> {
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

fn set_active_top_drawer(target: Option<TopDrawer>, restore_focus: bool) {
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
        super::explorer_ui::close_drawer();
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
        super::instruments::species::sync_field_guide_ui();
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

fn toggle_top_drawer(drawer: TopDrawer) -> bool {
    let currently_open = is_top_drawer_open(drawer);
    let next_open = !currently_open;
    set_active_top_drawer(if next_open { Some(drawer) } else { None }, currently_open);
    next_open
}

pub(super) fn install_panel_toggle() -> Result<(), JsValue> {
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

pub(crate) fn emit_custom_event(name: &str, detail: &Value) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(detail_js) = js_sys::JSON::parse(&detail.to_string()) else {
        return;
    };
    let Ok(ctor_val) = js_sys::Reflect::get(&window, &"CustomEvent".into()) else {
        return;
    };
    let Ok(ctor) = ctor_val.dyn_into::<js_sys::Function>() else {
        return;
    };
    let init = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&init, &"detail".into(), &detail_js);
    let _ = js_sys::Reflect::set(&init, &"bubbles".into(), &JsValue::TRUE);
    let _ = js_sys::Reflect::set(&init, &"composed".into(), &JsValue::TRUE);
    let args = js_sys::Array::of2(&JsValue::from_str(name), &init);
    if let Ok(ev_val) = js_sys::Reflect::construct(&ctor, &args) {
        if let Ok(ev) = ev_val.dyn_into::<web_sys::Event>() {
            let _ = doc().dispatch_event(&ev);
        }
    }
}

/// Dispatch a `webizen:inspect-dataset` CustomEvent on `window` so Chora (or a
/// companion tablet host) can intercept and render botany, cooperative funding,
/// and place demographic dataset UI/UX natively.
#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
pub(crate) fn dispatch_chora_inspect_dataset(kind: &str, id: &str, payload_json: &str) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(ctor_val) = js_sys::Reflect::get(&window, &"CustomEvent".into()) else {
        return;
    };
    let Ok(ctor) = ctor_val.dyn_into::<js_sys::Function>() else {
        return;
    };
    let payload_val = serde_json::from_str::<Value>(payload_json)
        .unwrap_or_else(|_| json!({ "raw": payload_json }));
    let detail_json = json!({
        "kind": kind,
        "id": id,
        "payload": payload_val,
        "version": "0.0.3.4+r7",
    })
    .to_string();
    let Ok(detail_js) = js_sys::JSON::parse(&detail_json) else {
        return;
    };
    let init = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&init, &"detail".into(), &detail_js);
    let _ = js_sys::Reflect::set(&init, &"bubbles".into(), &JsValue::TRUE);
    let _ = js_sys::Reflect::set(&init, &"composed".into(), &JsValue::TRUE);
    let _ = js_sys::Reflect::set(&init, &"cancelable".into(), &JsValue::TRUE);
    let args = js_sys::Array::of2(&JsValue::from_str("webizen:inspect-dataset"), &init);
    if let Ok(ev_val) = js_sys::Reflect::construct(&ctor, &args) {
        if let Ok(ev) = ev_val.dyn_into::<web_sys::Event>() {
            let _ = window.dispatch_event(&ev);
        }
    }
}

pub(crate) fn apply_atmosphere_spec(
    w: &mut World,
    spec: super::instruments::species::AtmosphereLightingSpec,
) {
    w.portal.set_sky_preset(spec.sky_preset);
    w.portal.set_clear_color(
        spec.clear_color[0],
        spec.clear_color[1],
        spec.clear_color[2],
        spec.clear_color[3],
    );
    w.portal
        .set_lighting(spec.sun[0], spec.sun[1], spec.sun[2], spec.sun[3], spec.sun[4]);
    w.portal.set_exposure_compensation(spec.exposure_ev);
    super::play::html_class(spec.starfield_active, "orbital-starfield");
    w.receipt["time_of_day"] = json!({
        "id": spec.id,
        "label": spec.label,
        "sky_preset": spec.sky_preset,
        "starfield_active": spec.starfield_active,
        "sun": spec.sun,
        "clear_color": spec.clear_color,
    });
    overlay_celestial_sky(w);
}

fn celestial_mesh_availability(w: &World) -> super::celestial_sky::MeshAvailability {
    let has = |id: &str| w.scene.assets.iter().any(|a| a.id == id);
    super::celestial_sky::MeshAvailability {
        earth: has(super::celestial_sky::MESH_EARTH),
        earth_atmosphere: has(super::celestial_sky::MESH_EARTH_ATMOSPHERE),
        moon: has(super::celestial_sky::MESH_MOON),
        sun: has(super::celestial_sky::MESH_SUN),
        starman: has(super::celestial_sky::MESH_STARMAN),
    }
}

/// SPACE-11: starfield / dark clear_color when boarded or regime != LocalEnu.
/// Does not teleport `earth-solar-orbit` to 420 m.
fn overlay_celestial_sky(w: &mut World) {
    use super::celestial_sky::{GroundAtmosphere, SkyAuthority, SkyTickInput};
    let boarded = super::space_taxi::is_boarded() || super::play::is_convertible_craft_flying();
    let regime = super::locomotion::current_regime();
    let altitude_m = current_altitude_m(w);
    let preset = super::instruments::species::current_time_of_day();
    let ground_spec = preset.spec();
    let input = SkyTickInput {
        boarded,
        regime,
        altitude_m,
        reduced_motion: w.reduced,
        meshes: celestial_mesh_availability(w),
        ground: GroundAtmosphere {
            sky_preset: ground_spec.sky_preset,
            clear_color: ground_spec.clear_color,
            sun: ground_spec.sun,
            exposure_ev: ground_spec.exposure_ev,
        },
    };
    let frame = CELESTIAL_SKY.with(|s| s.borrow_mut().tick(input));
    if frame.authority != SkyAuthority::Apply {
        return;
    }
    w.portal.set_sky_preset(frame.sky_preset);
    w.portal.set_clear_color(
        frame.clear_color[0],
        frame.clear_color[1],
        frame.clear_color[2],
        frame.clear_color[3],
    );
    w.portal.set_lighting(
        frame.sun[0],
        frame.sun[1],
        frame.sun[2],
        frame.sun[3],
        frame.sun[4],
    );
    w.portal.set_exposure_compensation(frame.exposure_ev);
    super::play::html_class(frame.html_class_orbital_starfield, "orbital-starfield");
    w.receipt["celestial_sky"] = json!({
        "sky_preset": frame.sky_preset,
        "starfield_active": frame.starfield_active,
        "star_twinkle": frame.star_twinkle,
        "clear_color": frame.clear_color,
        "ground_atmosphere": frame.ground_atmosphere,
        "celestial_mesh_ids": frame.celestial_mesh_ids,
        "sun_disk_mesh_id": frame.sun_disk_mesh_id,
        "earth_solar_orbit_y_m": frame.earth_solar_orbit_y_m,
        "nav04_option_b_rejected": super::celestial_sky::NAV04_OPTION_B_REJECTED,
    });
}

fn read_window_global(key: &str) -> JsValue {
    web_sys::window()
        .and_then(|win| js_sys::Reflect::get(&win, &key.into()).ok())
        .unwrap_or(JsValue::UNDEFINED)
}

fn read_js_string(obj: &JsValue, key: &str) -> Option<String> {
    if obj.is_null() || obj.is_undefined() || !obj.is_object() {
        return None;
    }
    js_sys::Reflect::get(obj, &key.into())
        .ok()
        .and_then(|v| v.as_string())
        .filter(|s| !s.trim().is_empty())
}

fn read_js_bool(obj: &JsValue, key: &str) -> Option<bool> {
    if obj.is_null() || obj.is_undefined() || !obj.is_object() {
        return None;
    }
    js_sys::Reflect::get(obj, &key.into())
        .ok()
        .and_then(|v| v.as_bool())
}

fn read_js_usize(obj: &JsValue, key: &str) -> Option<usize> {
    if obj.is_null() || obj.is_undefined() || !obj.is_object() {
        return None;
    }
    js_sys::Reflect::get(obj, &key.into())
        .ok()
        .and_then(|v| v.as_f64())
        .filter(|n| n.is_finite() && *n >= 0.0)
        .map(|n| n as usize)
}

fn read_js_f64(obj: &JsValue, key: &str) -> Option<f64> {
    if obj.is_null() || obj.is_undefined() || !obj.is_object() {
        return None;
    }
    js_sys::Reflect::get(obj, &key.into())
        .ok()
        .and_then(|v| v.as_f64())
        .filter(|n| n.is_finite())
}

pub(crate) fn refresh_streaming_status_pill(w: &World) {
    let Some(el) = doc().get_element_by_id("native-stream-status") else {
        return;
    };
    let window = web_sys::window();
    let init_obj = window
        .as_ref()
        .and_then(|win| js_sys::Reflect::get(win, &"__webizenNativeInit".into()).ok())
        .unwrap_or(JsValue::UNDEFINED);
    let ewm_obj = window
        .as_ref()
        .and_then(|win| js_sys::Reflect::get(win, &"__webizenEwmState".into()).ok())
        .unwrap_or(JsValue::UNDEFINED);

    let backend = read_js_string(&init_obj, "selected_backend")
        .or_else(|| w.receipt.get("renderer").and_then(Value::as_str).map(str::to_string));
    let tier = read_js_string(&init_obj, "device_tier")
        .or_else(|| w.receipt.get("device_tier").and_then(Value::as_str).map(str::to_string));
    let is_mobile = read_js_bool(&init_obj, "is_mobile")
        .or_else(|| w.receipt.get("is_mobile").and_then(Value::as_bool))
        .unwrap_or(false);

    let loaded_species = super::instruments::species::species_count_loaded();
    let ewm_species = read_js_usize(&ewm_obj, "species_count")
        .or_else(|| {
            w.receipt
                .get("catchment_species_count")
                .and_then(Value::as_u64)
                .map(|n| n as usize)
        })
        .unwrap_or(0);
    let species_count = loaded_species.max(ewm_species);

    let ewm_phase = read_js_string(&ewm_obj, "phase")
        .or_else(|| read_js_string(&ewm_obj, "status"))
        .or_else(|| read_js_string(&ewm_obj, "state"));

    let label = super::instruments::species::format_streaming_status_pill(
        backend.as_deref(),
        tier.as_deref(),
        is_mobile,
        species_count,
        ewm_phase.as_deref(),
    );
    el.set_text_content(Some(&label));
}

fn current_altitude_m(w: &World) -> f64 {
    if super::locomotion::current_mode() == super::locomotion::MovementMode::ObserveOrbit {
        let ground =
            super::locomotion::terrain_datum_at(w.camera.target[0] as f64, w.camera.target[2] as f64);
        return (w.camera.target[1] as f64 - ground).max(0.0);
    }
    w.receipt
        .get("locomotion")
        .and_then(|l| l.get("altitude_m"))
        .and_then(Value::as_f64)
        .unwrap_or_else(|| (w.camera.target[1] as f64).max(0.0))
}

pub(super) fn apply_time_of_day(w: &mut World, preset: super::instruments::species::TimeOfDayPreset) {
    use super::instruments::species::{
        resolve_atmosphere_for_altitude, set_current_time_of_day, TimeOfDayPreset,
    };

    set_current_time_of_day(preset);
    let alt_m = current_altitude_m(w);
    let spec = resolve_atmosphere_for_altitude(preset, alt_m);
    apply_atmosphere_spec(w, spec);

    for p in TimeOfDayPreset::all() {
        let btn_id = format!("native-time-{}", p.as_str());
        if let Some(btn) = doc().get_element_by_id(&btn_id) {
            let _ = btn.set_attribute("aria-pressed", if *p == preset { "true" } else { "false" });
        }
    }

    text("native-world-status", spec.description_en_au);
    #[cfg(target_arch = "wasm32")]
    super::explorer_ui::sync_time_preset(preset.as_str());
    emit_custom_event(
        "webizen:time-of-day",
        &json!({
            "id": spec.id,
            "label": spec.label,
            "sky_preset": spec.sky_preset,
            "sun": spec.sun,
            "clear_color": spec.clear_color,
            "starfield": spec.starfield_active,
        }),
    );
}

fn apply_tour_stop(
    w: &mut World,
    stop: &super::instruments::species::EcologicalTourStop,
) -> Result<(), JsValue> {
    use super::instruments::species::{
        current_time_of_day, mark_species_discovered, resolve_atmosphere_for_altitude,
        ECOLOGICAL_TOUR_STOPS,
    };
    use super::locomotion::{set_mode, set_rhizosphere_xray, MovementMode};

    let mode = MovementMode::from_str(stop.movement_mode).unwrap_or(MovementMode::ObserveOrbit);
    let _ = set_mode(w, mode)?;

    let alt_m = stop.altitude_m.unwrap_or_else(|| {
        let ground = super::locomotion::terrain_datum_at(
            stop.target[0] as f64,
            stop.target[2] as f64,
        );
        (stop.target[1] as f64 - ground).max(0.0)
    });

    if stop.id == "earth-solar-orbit" || stop.ocs_regime != "LocalEnu" {
        if let Some(ewm) = w.ewm.as_mut() {
            let prev = ewm.abort.borrow_mut().take();
            super::stream::selection::abort_in_flight(prev.as_deref());
            ewm.selection.place_id = stop.id.to_string();
            ewm.enhancement_pending = false;
            ewm.place_volume_pending = false;
        }
        super::set_space_water_hidden(w, true)?;
        let flying_convertible = super::play::prepare_orbital_entry_from_place(alt_m);
        let _ = super::locomotion::set_mode(w, MovementMode::FlyGlide)?;
        let perspective = super::locomotion::with_core_mut(|core| {
            core.pos = [0.0, alt_m, 0.0];
            core.eye_y = alt_m;
            core.yaw = stop.yaw;
            core.pitch = stop.pitch;
            core.regime = super::ocs_frames::select_regime_for_altitude_m(alt_m);
            if flying_convertible {
                core.set_third_person(true);
            } else {
                super::space_taxi::ensure_boarded_chase(core);
            }
            w.camera.yaw = core.yaw;
            w.camera.pitch = core.pitch;
            w.camera.zoom = if core.third_person {
                super::space_taxi::CHASE_ZOOM
            } else {
                super::space_taxi::COCKPIT_FIRST_PERSON_ZOOM
            };
            w.camera.target = [0.0, 0.20, 0.0];
            w.goal = w.camera.clone();
            core.last_camera_target = w.goal.target;
            core.perspective_str()
        });
        set_camera(w)?;
        w.portal.invalidate_temporal_history();
        let regime_str = super::locomotion::current_regime().as_str();
        w.receipt["movement_mode"] = json!(MovementMode::FlyGlide.as_str());
        w.receipt["camera_perspective"] = json!(perspective);
        w.receipt["ocs_regime"] = json!(regime_str);
    } else {
        super::set_space_water_hidden(w, false)?;
        w.goal.target = stop.target;
        w.goal.yaw = stop.yaw;
        w.goal.pitch = stop.pitch;
        w.goal.zoom = stop.zoom;
        if w.reduced {
            w.camera = w.goal.clone();
            set_camera(w)?;
            w.portal.invalidate_temporal_history();
        }
    }

    let _ = set_rhizosphere_xray(w, stop.activate_rhizosphere);
    if let Some(slug) = stop.focus_species_slug {
        mark_species_discovered(slug);
    }

    let atmo = resolve_atmosphere_for_altitude(current_time_of_day(), alt_m);
    apply_atmosphere_spec(w, atmo);

    let ocs_tree = super::ocs_frames::OcsFrameTree::default_webizen_cosmos();
    let earth_node = ocs_tree.get("did:q42:cosmos:earth");
    let sun_node = ocs_tree.get("did:q42:cosmos:sun");
    w.receipt["tour_stop"] = json!({
        "id": stop.id,
        "title": stop.title,
        "zone_label": stop.zone_label,
        "movement_mode": stop.movement_mode,
        "rhizosphere_xray": stop.activate_rhizosphere,
        "ocs_regime": stop.ocs_regime,
        "altitude_m": alt_m,
        "focus_species": stop.focus_species_slug,
    });
    w.receipt["ocs_frame_context"] = json!({
        "epoch_tdb": ocs_tree.epoch_tdb,
        "active_regime": stop.ocs_regime,
        "earth_id": earth_node.map(|n| n.id.as_str()),
        "sun_id": sun_node.map(|n| n.id.as_str()),
    });

    for candidate in ECOLOGICAL_TOUR_STOPS {
        let btn_id = format!("native-tour-stop-{}", candidate.id);
        if let Some(btn) = doc().get_element_by_id(&btn_id) {
            let _ = btn.set_attribute(
                "aria-pressed",
                if candidate.id == stop.id { "true" } else { "false" },
            );
        }
    }

    text("native-world-status", clean_label(stop.summary_en_au));
    emit_custom_event(
        "webizen:tour-stop",
        &json!({
            "id": stop.id,
            "title": stop.title,
            "ocs_regime": stop.ocs_regime,
            "movement_mode": stop.movement_mode,
            "rhizosphere_xray": stop.activate_rhizosphere,
            "target": stop.target,
            "altitude_m": alt_m,
            "focus_species": stop.focus_species_slug,
        }),
    );
    Ok(())
}

fn set_field_guide_open(open: bool, restore_focus: bool) {
    set_active_top_drawer(
        if open {
            Some(TopDrawer::FieldGuide)
        } else {
            None
        },
        restore_focus,
    );
}

fn install_explore_hud(state: &Shared) -> Result<(), JsValue> {
    use super::instruments::species::{
        discovery_badge_text, is_audio_opt_in_granted, set_bush_soundscape,
        set_field_guide_filter, sync_field_guide_ui, TimeOfDayPreset, ECOLOGICAL_TOUR_STOPS,
    };

    let status_pill = element("native-stream-status", "div")?;
    status_pill.set_attribute("role", "status")?;
    status_pill.set_attribute("aria-live", "polite")?;
    status_pill.set_attribute("aria-label", "Graphics tier and progressive streaming status")?;
    status_pill.set_attribute("hidden", "")?;

    let dock = element("native-explore-dock", "nav")?;
    dock.set_attribute(
        "aria-label",
        "Places, world map, sat-nav, field guide, world guide, soundscape, and clean view",
    )?;
    dock.set_text_content(None);

    let tour_toggle = button(&dock, "Places")?;
    tour_toggle.set_id("native-tour-toggle");
    tour_toggle.set_class_name("native-pill");
    tour_toggle.set_attribute("aria-controls", "native-tour-drawer")?;
    tour_toggle.set_attribute("aria-expanded", "false")?;
    tour_toggle.set_attribute("title", "Regions, guided stops & time of day")?;
    tour_toggle.set_attribute("aria-label", "Toggle guided places and lighting")?;

    let world_map_btn = button(&dock, "World Map")?;
    world_map_btn.set_id("native-world-map-link");
    world_map_btn.set_class_name("native-pill");
    world_map_btn.set_attribute("aria-controls", "native-atlas-drawer")?;
    world_map_btn.set_attribute("aria-expanded", "false")?;
    world_map_btn.set_attribute("aria-pressed", "false")?;
    world_map_btn.set_attribute("title", "In-World 3D Atlas & Coordinate Navigator")?;
    world_map_btn.set_attribute(
        "aria-label",
        "Toggle In-World 3D Atlas and Coordinate Navigator",
    )?;
    event(world_map_btn.unchecked_ref(), "click", move |_| {
        let _ = toggle_atlas_drawer();
    })?;

    let dash_toggle = button(&dock, "Sat-Nav")?;
    dash_toggle.set_id("native-dash-phone-toggle");
    dash_toggle.set_class_name("native-pill");
    dash_toggle.set_attribute("aria-controls", "native-dash-phone")?;
    dash_toggle.set_attribute("aria-expanded", "false")?;
    dash_toggle.set_attribute("aria-pressed", "false")?;
    dash_toggle.set_attribute(
        "title",
        "Dashboard Phone Sat-Nav: era vehicles, Buddy, weather & destinations",
    )?;
    dash_toggle.set_attribute("aria-label", "Toggle Dashboard Phone Sat-Nav")?;
    event(dash_toggle.unchecked_ref(), "click", move |_| {
        toggle_top_drawer(TopDrawer::DashPhone);
    })?;

    let fg_toggle = button(&dock, "Field Guide")?;
    fg_toggle.set_id("native-field-guide-toggle");
    fg_toggle.set_class_name("native-pill");
    fg_toggle.set_attribute("aria-controls", "native-field-guide-drawer")?;
    fg_toggle.set_attribute("aria-expanded", "false")?;
    fg_toggle.set_attribute("title", &discovery_badge_text())?;
    fg_toggle.set_attribute("aria-label", "Open SE Australian species field guide")?;

    if let Some(panel_btn) = doc().get_element_by_id("native-panel-toggle") {
        panel_btn.set_class_name("native-pill");
        dock.append_child(&panel_btn)?;
    }

    let sound_btn = button(
        &dock,
        if is_audio_opt_in_granted() {
            "Sound: On"
        } else {
            "Sound"
        },
    )?;
    sound_btn.set_id("native-sound-toggle");
    sound_btn.set_class_name("native-pill");
    sound_btn.set_attribute(
        "aria-pressed",
        if is_audio_opt_in_granted() { "true" } else { "false" },
    )?;
    sound_btn.set_attribute("title", "Toggle bush soundscape & spatial fauna calls")?;
    sound_btn.set_attribute(
        "aria-label",
        "Toggle opt-in bush soundscape and spatial fauna vocalisations (muted by default)",
    )?;

    let clean_btn = button(&dock, "Clean View")?;
    clean_btn.set_id("native-clean-view-toggle");
    clean_btn.set_class_name("native-pill");
    clean_btn.set_attribute("data-key", "U")?;
    clean_btn.set_attribute("aria-pressed", "false")?;
    clean_btn.set_attribute("title", "Toggle Clean View (U)")?;
    clean_btn.set_attribute(
        "aria-label",
        "Hide HUD chrome for unobstructed sightseeing (key U)",
    )?;
    event(clean_btn.unchecked_ref(), "click", move |_| {
        let next = HUD_UI.with(|h| !h.borrow().clean_view);
        set_clean_view(next);
    })?;

    let help_btn = button(&dock, "Controls")?;
    help_btn.set_id("native-help-toggle");
    help_btn.set_class_name("native-pill");
    help_btn.set_attribute("data-key", "?")?;
    help_btn.set_attribute("aria-controls", "native-help-modal")?;
    help_btn.set_attribute("aria-expanded", "false")?;
    help_btn.set_attribute("aria-pressed", "false")?;
    help_btn.set_attribute("title", "Controls & keyboard shortcuts (?)")?;
    help_btn.set_attribute("aria-label", "Open controls and keyboard shortcuts (?)")?;
    event(help_btn.unchecked_ref(), "click", move |_| {
        let _ = toggle_help_modal();
    })?;

    let tour_drawer = element("native-tour-drawer", "nav")?;
    tour_drawer.set_attribute("aria-label", "World regions, guided stops, and time of day lighting")?;
    tour_drawer.set_attribute("hidden", "")?;
    tour_drawer.set_text_content(None);

    let construct_box = doc().create_element("section")?;
    construct_box.set_class_name("construct-manifolds");
    construct_box.set_attribute("aria-label", "World regions")?;
    let construct_head = doc().create_element("div")?;
    construct_head.set_class_name("construct-head");
    let construct_title = doc().create_element("strong")?;
    construct_title.set_text_content(Some("World Regions · Semantic Hypermedia Bookmarks"));
    construct_head.append_child(&construct_title)?;
    construct_box.append_child(&construct_head)?;

    let coord_note = doc().create_element("p")?;
    coord_note.set_attribute(
        "style",
        "margin:2px 0 6px;font-size:10.5px;line-height:1.32;color:rgba(210,234,226,0.78);",
    )?;
    coord_note.set_text_content(Some(
        "Coordinate-first world: place names are Semantic Hypermedia Bookmarks anchored over WGS84 / OCS coordinates.",
    ));
    construct_box.append_child(&coord_note)?;

    let manifold_pills = doc().create_element("div")?;
    manifold_pills.set_class_name("construct-pills");
    for (mid, short_label, sub_label, href, aria) in [
        (
            "M2",
            "Field Studio & Camp · -35.3250°, 148.9516°",
            "Bushland clearing · Solar camper · 30 species",
            "#field-studio",
            "Move to Field Studio and Space Camp at WGS84 -35.3250 degrees, 148.9516 degrees",
        ),
        (
            "M1",
            "Cotter Campground · -35.3250°, 148.9516°",
            "Community Grounds · River terrace · 5 epochs",
            "#community-grounds",
            "Move to Cotter Campground and Community Grounds at WGS84 -35.3250 degrees, 148.9516 degrees",
        ),
        (
            "M0",
            "Earth & Solar System · WGS84 / ICRF",
            "Earth globe · Moon · Sun · Starman",
            "#earth-solar-orbit",
            "Move to Earth and Solar System in WGS84 and ICRF coordinates",
        ),
    ] {
        let mb = doc().create_element("button")?;
        mb.set_attribute("type", "button")?;
        mb.set_id(&format!("native-manifold-{mid}"));
        mb.set_class_name("native-pill manifold-pill");
        mb.set_attribute("data-manifold-id", mid)?;
        mb.set_attribute("data-manifold-href", href)?;
        mb.set_attribute("aria-label", aria)?;
        let lbl_el = doc().create_element("span")?;
        lbl_el.set_class_name("tour-stop-title");
        lbl_el.set_text_content(Some(short_label));
        let sub_el = doc().create_element("small")?;
        sub_el.set_text_content(Some(sub_label));
        mb.append_child(&lbl_el)?;
        mb.append_child(&sub_el)?;
        let target_href = href.to_string();
        event(mb.unchecked_ref(), "click", move |_| {
            set_active_top_drawer(None, false);
            navigate_manifold_href(&target_href);
        })?;
        manifold_pills.append_child(&mb)?;
    }
    construct_box.append_child(&manifold_pills)?;
    let cotter_timeline_note = doc().create_element("p")?;
    cotter_timeline_note.set_id("native-cotter-timeline-note");
    cotter_timeline_note.set_attribute(
        "style",
        "margin:6px 0 0;padding:6px 8px;border-radius:8px;font-size:10.5px;line-height:1.35;\
         color:#f4e6c8;background:rgba(210,168,102,0.12);border:1px solid rgba(210,168,102,0.3);",
    )?;
    cotter_timeline_note.set_text_content(Some(
        "Cotter Campground (-35.3250°, 148.9516°) — Oct–Dec: Grey/orange dome tent pitched beside the Cotter BBQ shelter — before acquiring the Jayco camper trailer in January.",
    ));
    construct_box.append_child(&cotter_timeline_note)?;
    tour_drawer.append_child(&construct_box)?;
    sync_construct_manifold_pills();

    let atlas_box = doc().create_element("section")?;
    atlas_box.set_class_name("construct-manifolds");
    atlas_box.set_attribute("aria-label", "Atlas, Timeline and World Expansion")?;
    let atlas_head = doc().create_element("div")?;
    atlas_head.set_class_name("construct-head");
    let atlas_title = doc().create_element("strong")?;
    atlas_title.set_text_content(Some("Atlas & World Timeline"));
    atlas_head.append_child(&atlas_title)?;
    atlas_box.append_child(&atlas_head)?;

    let atlas_pills = doc().create_element("div")?;
    atlas_pills.set_class_name("construct-pills");
    {
        let btn = doc().create_element("button")?;
        btn.set_attribute("type", "button")?;
        btn.set_id("native-atlas-talbingo-jounama");
        btn.set_class_name("native-pill manifold-pill");
        btn.set_attribute(
            "aria-label",
            "Navigate in 3D world to Talbingo and Jounama Pondage at WGS84 -35.5850 degrees, 148.3000 degrees",
        )?;
        let lbl_el = doc().create_element("span")?;
        lbl_el.set_class_name("tour-stop-title");
        lbl_el.set_text_content(Some("Talbingo / Jounama · -35.5850°, 148.3000°"));
        let sub_el = doc().create_element("small")?;
        sub_el.set_text_content(Some("Snowy Mountains pondage · In-World Coordinate Jump"));
        btn.append_child(&lbl_el)?;
        btn.append_child(&sub_el)?;
        event(btn.unchecked_ref(), "click", move |_| {
            navigate_world_zone(
                "talbingo-jounama",
                "Talbingo / Jounama Pondage",
                -35.5850,
                148.3000,
            );
        })?;
        atlas_pills.append_child(&btn)?;
    }
    {
        let btn = doc().create_element("button")?;
        btn.set_attribute("type", "button")?;
        btn.set_id("native-atlas-world-zones");
        btn.set_class_name("native-pill manifold-pill");
        btn.set_attribute(
            "aria-label",
            "Open In-World 3D Atlas and 150-Zone Coordinate Navigator",
        )?;
        let lbl_el = doc().create_element("span")?;
        lbl_el.set_class_name("tour-stop-title");
        lbl_el.set_text_content(Some("150-Zone Australian Timeline Map"));
        let sub_el = doc().create_element("small")?;
        sub_el.set_text_content(Some("Open In-World 3D Atlas & Coordinate Navigator (WGS84)"));
        btn.append_child(&lbl_el)?;
        btn.append_child(&sub_el)?;
        event(btn.unchecked_ref(), "click", move |_| {
            set_active_top_drawer(None, false);
            set_atlas_drawer_open(true);
        })?;
        atlas_pills.append_child(&btn)?;
    }
    {
        let link = doc().create_element("a")?;
        link.set_id("native-atlas-history-exhibit-01");
        link.set_class_name("native-pill manifold-pill");
        link.set_attribute("href", "/history-beyond-the-limits.html")?;
        link.set_attribute(
            "aria-label",
            "Open history.civics.au Exhibit 01 — Beyond the Limits (1834–1866)",
        )?;
        let lbl_el = doc().create_element("span")?;
        lbl_el.set_class_name("tour-stop-title");
        lbl_el.set_text_content(Some("Alps & Omeo (1834–1866) · Beyond the Limits"));
        let sub_el = doc().create_element("small")?;
        sub_el.set_text_content(Some("history.civics.au · Lhotsky, McFarlane & Snowy River (Native Q42/HMC)"));
        link.append_child(&lbl_el)?;
        link.append_child(&sub_el)?;
        atlas_pills.append_child(&link)?;
    }
    {
        let link = doc().create_element("a")?;
        link.set_id("native-atlas-world-expansion");
        link.set_class_name("native-pill manifold-pill");
        link.set_attribute("href", "/atlas/world-expansion.html")?;
        link.set_attribute("target", "_blank")?;
        link.set_attribute("rel", "noopener")?;
        link.set_attribute(
            "aria-label",
            "Open 148-Model World Expansion Gallery reference doc in a new tab",
        )?;
        let lbl_el = doc().create_element("span")?;
        lbl_el.set_class_name("tour-stop-title");
        lbl_el.set_text_content(Some("148-Model World Expansion Gallery ↗"));
        let sub_el = doc().create_element("small")?;
        sub_el.set_text_content(Some("Reference catalog (opens new tab)"));
        link.append_child(&lbl_el)?;
        link.append_child(&sub_el)?;
        atlas_pills.append_child(&link)?;
    }
    atlas_box.append_child(&atlas_pills)?;
    tour_drawer.append_child(&atlas_box)?;

    let time_bar = doc().create_element("div")?;
    time_bar.set_id("native-time-bar");
    time_bar.set_attribute("role", "group")?;
    time_bar.set_attribute("aria-label", "SE Australian time of day lighting")?;
    for preset in TimeOfDayPreset::all() {
        let btn = button(&time_bar, preset.label())?;
        btn.set_id(&format!("native-time-{}", preset.as_str()));
        btn.set_class_name("native-pill native-time-pill");
        let active = *preset == TimeOfDayPreset::Midday;
        btn.set_attribute("aria-pressed", if active { "true" } else { "false" })?;
        btn.set_attribute(
            "aria-label",
            &format!("Set lighting to {} in SE Australia", preset.label()),
        )?;
        let s = state.clone();
        let chosen = *preset;
        event(btn.unchecked_ref(), "click", move |_| {
            apply_time_of_day(&mut s.borrow_mut(), chosen);
        })?;
    }
    tour_drawer.append_child(&time_bar)?;

    let stops_grid = doc().create_element("div")?;
    stops_grid.set_class_name("tour-stops-grid");
    for stop in ECOLOGICAL_TOUR_STOPS {
        let btn = doc().create_element("button")?;
        btn.set_attribute("type", "button")?;
        btn.set_id(&format!("native-tour-stop-{}", stop.id));
        btn.set_class_name("native-pill native-tour-stop");
        btn.set_attribute("aria-pressed", "false")?;
        let clean_title = clean_label(stop.title);
        let clean_zone = clean_label(stop.zone_label);
        btn.set_attribute(
            "aria-label",
            &format!("Go to {clean_title} ({clean_zone})"),
        )?;
        let title_span = doc().create_element("span")?;
        title_span.set_class_name("tour-stop-title");
        title_span.set_text_content(Some(clean_title));
        let zone_small = doc().create_element("small")?;
        zone_small.set_class_name("tour-stop-zone");
        zone_small.set_text_content(Some(clean_zone));
        btn.append_child(&title_span)?;
        btn.append_child(&zone_small)?;
        stops_grid.append_child(&btn)?;

        let s = state.clone();
        event(btn.unchecked_ref(), "click", move |_| {
            if let Err(e) = apply_tour_stop(&mut s.borrow_mut(), stop) {
                show_error(e);
            }
        })?;
    }
    tour_drawer.append_child(&stops_grid)?;

    event(tour_toggle.unchecked_ref(), "click", move |_| {
        toggle_top_drawer(TopDrawer::Tour);
    })?;

    let s = state.clone();
    event(sound_btn.unchecked_ref(), "click", move |_| {
        let next = !is_audio_opt_in_granted();
        let reduced = s.borrow().reduced;
        let enabled = set_bush_soundscape(next, reduced);
        if let Some(btn) = doc().get_element_by_id("native-sound-toggle") {
            btn.set_text_content(Some(if enabled { "Sound: On" } else { "Sound" }));
            let _ = btn.set_attribute("aria-pressed", if enabled { "true" } else { "false" });
        }
        s.borrow_mut().receipt["audio_soundscape"] = json!({
            "enabled": enabled,
            "muted": !enabled,
            "reduced_motion": reduced,
        });
        text(
            "native-world-status",
            if enabled {
                "Bush soundscape enabled: gentle creek, canopy wind, and spatial .qac fauna calls active."
            } else {
                "Bush soundscape muted."
            },
        );
        emit_custom_event(
            "webizen:audio-toggle",
            &json!({
                "enabled": enabled,
                "muted": !enabled,
                "opt_in_granted": enabled,
                "reduced_motion": reduced,
            }),
        );
    })?;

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
                    super::instruments::species::focus_species_in_world(&mut s.borrow_mut(), &slug);
                    return;
                }
            }
            if let Some(qac_url) = el.get_attribute("data-vocalize-qac") {
                if !qac_url.is_empty() {
                    let slug = el.get_attribute("data-species-slug").unwrap_or_default();
                    if !slug.is_empty() {
                        super::instruments::species::mark_species_discovered(&slug);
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
                    let dispatch = super::instruments::species::vocalize_species_call(&qac_url, 6.0);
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
            if super::input::is_pointer_locked() {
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
            if super::explorer_ui::is_drawer_open() {
                k.prevent_default();
                k.stop_propagation();
                k.stop_immediate_propagation();
                super::explorer_ui::close_drawer();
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

fn install_corner_minimap() -> Result<(), JsValue> {
    let card = element("native-minimap", "aside")?;
    card.set_attribute("aria-label", "Mode-adaptive corner mini-map")?;
    card.set_attribute("data-minimap-mode", "walk")?;
    card.set_attribute(
        "style",
        "position:fixed;right:16px;bottom:122px;z-index:42;width:152px;padding:8px;\
         border-radius:14px;background:rgba(12,18,22,0.82);backdrop-filter:blur(12px);\
         -webkit-backdrop-filter:blur(12px);border:1px solid rgba(180,220,210,0.22);\
         box-shadow:0 8px 24px rgba(0,0,0,0.42);color:#e8f1ee;\
         font-family:system-ui,-apple-system,sans-serif;font-size:11px;line-height:1.3;",
    )?;
    card.set_text_content(None);

    let head = doc().create_element("div")?;
    head.set_attribute(
        "style",
        "display:flex;align-items:center;justify-content:space-between;gap:6px;",
    )?;
    let title = doc().create_element("strong")?;
    title.set_id("native-minimap-title");
    title.set_attribute(
        "style",
        "font-size:10.5px;letter-spacing:0.06em;text-transform:uppercase;color:#9ed8c7;",
    )?;
    title.set_text_content(Some("WALK · TOPO"));
    head.append_child(&title)?;

    let toggle = button(&head, "−")?;
    toggle.set_id("native-minimap-collapse");
    toggle.set_attribute("aria-expanded", "true")?;
    toggle.set_attribute("aria-controls", "native-minimap-body")?;
    toggle.set_attribute("title", "Collapse or expand corner mini-map")?;
    toggle.set_attribute(
        "style",
        "width:20px;height:20px;padding:0;border-radius:6px;\
         border:1px solid rgba(180,220,210,0.28);background:rgba(255,255,255,0.06);\
         color:#d8ece6;font-size:12px;line-height:1;cursor:pointer;",
    )?;
    card.append_child(&head)?;

    let body = doc().create_element("div")?;
    body.set_id("native-minimap-body");
    body.set_attribute(
        "style",
        "margin-top:6px;display:flex;flex-direction:column;gap:6px;align-items:center;",
    )?;

    let svg_wrap = doc().create_element("div")?;
    svg_wrap.set_attribute(
        "style",
        "width:128px;height:128px;border-radius:10px;overflow:hidden;\
         border:1px solid rgba(158,216,199,0.22);background:rgba(8,14,18,0.9);",
    )?;
    let is_hist_epoch = super::instances::historical_epoch_year().is_some();
    let walk_labels = if is_hist_epoch {
        concat!(
            r##"<path d="M 106 24 Q 88 46, 74 64 T 58 58 Q 42 42, 24 26" fill="none" stroke="#f3c668" stroke-width="1.6" stroke-dasharray="3 2" stroke-linecap="round"/>"##,
            r##"<path d="M 74 64 Q 56 64, 44 62 T 18 82" fill="none" stroke="#e4874b" stroke-width="1.4" stroke-dasharray="2 2" stroke-linecap="round"/>"##,
            r##"<path d="M 74 64 Q 90 76, 108 94" fill="none" stroke="#98c97a" stroke-width="1.2" stroke-dasharray="2 2" stroke-linecap="round"/>"##,
            r##"<text x="24" y="22" text-anchor="middle" fill="#f3c668" font-size="4.8" font-weight="700">MT WILLIAM</text>"##,
            r##"<text x="44.5" y="35" text-anchor="middle" fill="#f6d186" font-size="5.6" font-weight="700" letter-spacing="0.4">OMEO</text>"##,
            r##"<polygon points="31,61 36,69 26,69" fill="rgba(244,132,64,0.45)" stroke="#f48c42" stroke-width="1.1"/>"##,
            r##"<text x="31" y="76" text-anchor="middle" fill="#f7b37e" font-size="5.5" font-weight="700" letter-spacing="0.3">KARIWON</text>"##,
            r##"<text x="72" y="92" text-anchor="middle" fill="#cfd99a" font-size="5.6" font-weight="600" letter-spacing="0.4">SNOWY RIVER</text>"##,
        )
    } else {
        concat!(
            r##"<text x="44.5" y="35" text-anchor="middle" fill="#f6d186" font-size="6" font-weight="700" letter-spacing="0.4">CAMPER</text>"##,
            r##"<polygon points="31,61 36,69 26,69" fill="rgba(244,132,64,0.45)" stroke="#f48c42" stroke-width="1.1"/>"##,
            r##"<text x="31" y="76" text-anchor="middle" fill="#f7b37e" font-size="5.8" font-weight="700" letter-spacing="0.3">TENT</text>"##,
            r##"<text x="72" y="92" text-anchor="middle" fill="#cfd99a" font-size="6" font-weight="600" letter-spacing="0.4">COTTER CAMP</text>"##,
        )
    };
    let minimap_svg = format!(
        concat!(
            r##"<svg viewBox="0 0 128 128" width="128" height="128" xmlns="http://www.w3.org/2000/svg" role="img" aria-label="Mode-adaptive schematic mini-map: Walk Topo, Drive Sat-Nav, Fly VFR, or Orbit Space">"##,
            r##"<defs>"##,
            r##"<radialGradient id="mm-walk-bg" cx="50%" cy="50%" r="58%"><stop offset="0%" stop-color="#2c331f" stop-opacity="0.96"/><stop offset="100%" stop-color="#141910" stop-opacity="0.98"/></radialGradient>"##,
            r##"<linearGradient id="mm-drive-cone-grad" x1="0%" y1="100%" x2="0%" y2="0%"><stop offset="0%" stop-color="#39d5ff" stop-opacity="0.46"/><stop offset="100%" stop-color="#39d5ff" stop-opacity="0.0"/></linearGradient>"##,
            r##"<radialGradient id="mm-orbit-bg" cx="42%" cy="58%" r="65%"><stop offset="0%" stop-color="#101533" stop-opacity="1"/><stop offset="100%" stop-color="#050611" stop-opacity="1"/></radialGradient>"##,
            r##"<radialGradient id="mm-earth-grad" cx="35%" cy="35%" r="65%"><stop offset="0%" stop-color="#58b9ff"/><stop offset="60%" stop-color="#2168b5"/><stop offset="100%" stop-color="#0d2547"/></radialGradient>"##,
            r##"</defs>"##,
            r##"<g id="mm-layer-walk" class="mm-layer">"##,
            r##"<rect width="128" height="128" fill="url(#mm-walk-bg)"/>"##,
            r##"<ellipse cx="58" cy="64" rx="52" ry="44" fill="none" stroke="rgba(196,208,134,0.16)" stroke-width="0.9" stroke-dasharray="4 3"/>"##,
            r##"<ellipse cx="56" cy="64" rx="39" ry="32" fill="none" stroke="rgba(196,208,134,0.24)" stroke-width="1"/>"##,
            r##"<ellipse cx="54" cy="62" rx="24" ry="19" fill="rgba(132,148,86,0.18)" stroke="rgba(210,222,150,0.34)" stroke-width="1"/>"##,
            r##"<path d="M 8 110 Q 34 95, 56 75 T 96 42 Q 110 31, 122 18" fill="none" stroke="rgba(56,178,214,0.26)" stroke-width="9" stroke-linecap="round"/>"##,
            r##"<path d="M 8 110 Q 34 95, 56 75 T 96 42 Q 110 31, 122 18" fill="none" stroke="#4cc9e6" stroke-width="2.8" stroke-linecap="round"/>"##,
            r##"<ellipse cx="86" cy="54" rx="9" ry="4.5" transform="rotate(-28 86 54)" fill="rgba(76,201,230,0.42)" stroke="#7ce0f5" stroke-width="0.8"/>"##,
            r##"<rect x="38" y="39" width="13" height="8" rx="2" fill="rgba(245,186,88,0.28)" stroke="#f5ba58" stroke-width="1.1"/>"##,
            r##"<circle cx="44.5" cy="43" r="1.8" fill="#f7c86a"/>"##,
            "{}",
            r##"<text x="64" y="11" text-anchor="middle" fill="#cfd990" font-size="7.2" font-weight="700">N</text>"##,
            r##"</g>"##,
        ),
        walk_labels
    );
    svg_wrap.set_inner_html(&format!("{}{}", minimap_svg, concat!(
        // Layer 2: DRIVE · SAT-NAV (dark road-map, Cotter loop road curve, active route line)
        r##"<g id="mm-layer-drive" class="mm-layer">"##,
        r##"<rect width="128" height="128" fill="#0b1118"/>"##,
        r##"<path d="M 0 32 H 128 M 0 64 H 128 M 0 96 H 128 M 32 0 V 128 M 64 0 V 128 M 96 0 V 128" stroke="rgba(120,164,204,0.08)" stroke-width="0.8"/>"##,
        r##"<path d="M 10 112 Q 36 96, 56 76 T 102 44" fill="none" stroke="rgba(48,144,186,0.34)" stroke-width="3" stroke-linecap="round"/>"##,
        r##"<path d="M 16 120 C 16 86, 26 42, 56 26 C 84 12, 112 28, 108 60 C 104 90, 74 108, 48 102 C 30 98, 22 86, 26 70" fill="none" stroke="#2c3d4f" stroke-width="8.5" stroke-linecap="round"/>"##,
        r##"<path d="M 16 120 C 16 86, 26 42, 56 26 C 84 12, 112 28, 108 60 C 104 90, 74 108, 48 102 C 30 98, 22 86, 26 70" fill="none" stroke="#18232e" stroke-width="5.6" stroke-linecap="round"/>"##,
        r##"<path d="M 16 120 C 16 86, 26 42, 56 26 C 84 12, 112 28, 108 60 C 104 90, 74 108, 48 102" fill="none" stroke="rgba(218,236,250,0.32)" stroke-width="0.9" stroke-dasharray="3 3"/>"##,
        r##"<path d="M 48 102 C 74 108, 104 90, 108 60 C 110 42, 102 28, 86 24" fill="none" stroke="rgba(57,213,255,0.28)" stroke-width="6" stroke-linecap="round"/>"##,
        r##"<path d="M 48 102 C 74 108, 104 90, 108 60 C 110 42, 102 28, 86 24" fill="none" stroke="#39d5ff" stroke-width="2.4" stroke-linecap="round"/>"##,
        r##"<circle cx="86" cy="24" r="3.4" fill="#ffb84d" stroke="#08141c" stroke-width="1"/>"##,
        r##"<text x="86" y="16" text-anchor="middle" fill="#ffd28a" font-size="6" font-weight="700" letter-spacing="0.4">COTTER LOOP</text>"##,
        r##"<text x="12" y="12" fill="#6ad4ff" font-size="6.5" font-weight="700">N</text>"##,
        r##"<text x="118" y="121" text-anchor="end" fill="rgba(164,218,244,0.78)" font-size="5.8" font-family="ui-monospace,monospace">WGS84</text>"##,
        r##"</g>"##,
        // Layer 3: FLY · VFR (aviation VFR chart, compass cardinal ticks N/E/S/W, 100m/500m range rings)
        r##"<g id="mm-layer-fly" class="mm-layer">"##,
        r##"<rect width="128" height="128" fill="#071419"/>"##,
        r##"<line x1="64" y1="16" x2="64" y2="112" stroke="rgba(141,245,158,0.14)" stroke-width="0.8"/>"##,
        r##"<line x1="16" y1="64" x2="112" y2="64" stroke="rgba(141,245,158,0.14)" stroke-width="0.8"/>"##,
        r##"<circle cx="64" cy="64" r="52" fill="none" stroke="rgba(141,245,158,0.36)" stroke-width="1"/>"##,
        r##"<circle cx="64" cy="64" r="40" fill="none" stroke="rgba(141,245,158,0.28)" stroke-width="0.9" stroke-dasharray="3 3"/>"##,
        r##"<circle cx="64" cy="64" r="20" fill="none" stroke="rgba(141,245,158,0.36)" stroke-width="0.9" stroke-dasharray="2 2"/>"##,
        r##"<path d="M 64 12 V 16 M 64 112 V 116 M 12 64 H 16 M 112 64 H 116 M 90 19 L 88 23 M 109 38 L 105 40 M 109 90 L 105 88 M 90 109 L 88 105 M 38 109 L 40 105 M 19 90 L 23 88 M 19 38 L 23 40 M 38 19 L 40 23" stroke="rgba(141,245,158,0.58)" stroke-width="1"/>"##,
        r##"<text x="64" y="10" text-anchor="middle" fill="#9effb0" font-size="7.2" font-weight="700">N</text>"##,
        r##"<text x="121" y="66.5" text-anchor="middle" fill="#8df59e" font-size="6.8" font-weight="700">E</text>"##,
        r##"<text x="64" y="124" text-anchor="middle" fill="#8df59e" font-size="6.8" font-weight="700">S</text>"##,
        r##"<text x="7" y="66.5" text-anchor="middle" fill="#8df59e" font-size="6.8" font-weight="700">W</text>"##,
        r##"<text x="84" y="54" fill="rgba(164,248,180,0.8)" font-size="5.5" font-family="ui-monospace,monospace">100m</text>"##,
        r##"<text x="95" y="34" fill="rgba(164,248,180,0.72)" font-size="5.5" font-family="ui-monospace,monospace">500m</text>"##,
        r##"</g>"##,
        // Layer 4: ORBIT · SPACE (deep-space orbital reticle, Earth-Moon trajectory arc, celestial coordinates)
        r##"<g id="mm-layer-orbit" class="mm-layer">"##,
        r##"<rect width="128" height="128" fill="url(#mm-orbit-bg)"/>"##,
        r##"<circle cx="16" cy="22" r="0.9" fill="#d8e2ff" opacity="0.7"/><circle cx="34" cy="14" r="0.7" fill="#ffffff" opacity="0.55"/><circle cx="84" cy="18" r="0.8" fill="#c6d4ff" opacity="0.65"/><circle cx="112" cy="54" r="0.9" fill="#ffffff" opacity="0.6"/><circle cx="106" cy="96" r="0.8" fill="#b8c4ff" opacity="0.65"/><circle cx="22" cy="102" r="0.7" fill="#ffffff" opacity="0.5"/><circle cx="72" cy="110" r="0.9" fill="#d2dbff" opacity="0.55"/>"##,
        r##"<circle cx="64" cy="64" r="46" fill="none" stroke="rgba(164,174,255,0.22)" stroke-width="0.9"/>"##,
        r##"<circle cx="64" cy="64" r="26" fill="none" stroke="rgba(164,174,255,0.18)" stroke-width="0.8" stroke-dasharray="2 3"/>"##,
        r##"<path d="M 64 14 V 22 M 64 106 V 114 M 14 64 H 22 M 106 64 H 114" stroke="rgba(182,190,255,0.44)" stroke-width="1"/>"##,
        r##"<path d="M 46 76 Q 66 30, 96 36" fill="none" stroke="#9aa8ff" stroke-width="1.3" stroke-dasharray="3 2.5"/>"##,
        r##"<circle cx="46" cy="76" r="12.5" fill="none" stroke="rgba(96,196,255,0.34)" stroke-width="1.4"/>"##,
        r##"<circle cx="46" cy="76" r="10.2" fill="url(#mm-earth-grad)"/>"##,
        r##"<text x="46" y="96" text-anchor="middle" fill="#9cd2ff" font-size="5.8" font-weight="700" letter-spacing="0.4">EARTH</text>"##,
        r##"<circle cx="96" cy="36" r="4.4" fill="#d8e0ec" stroke="#8a96b2" stroke-width="0.8"/>"##,
        r##"<text x="96" y="28" text-anchor="middle" fill="#dce4f2" font-size="5.8" font-weight="700" letter-spacing="0.4">MOON</text>"##,
        r##"<text x="8" y="12" fill="#b8beff" font-size="5.8" font-family="ui-monospace,monospace">ICRF · E-M ARC</text>"##,
        r##"<text id="native-minimap-celestial" x="64" y="122" text-anchor="middle" fill="#cdd4ff" font-size="5.6" font-family="ui-monospace,monospace">RA 00h00m · Dec +00.0°</text>"##,
        r##"</g>"##,
        // Live heading & mode-adaptive craft/walker arrow
        r##"<g id="native-minimap-arrow" transform="translate(64,64) rotate(0)">"##,
        r##"<path id="mm-drive-cone" class="mm-arrow-mode" d="M 0,0 L -13,-28 A 30,30 0 0,1 13,-28 Z" fill="url(#mm-drive-cone-grad)"/>"##,
        r##"<g id="mm-fly-vector" class="mm-arrow-mode">"##,
        r##"<line x1="0" y1="0" x2="0" y2="-44" stroke="#8df59e" stroke-width="1.3" stroke-dasharray="3 2"/>"##,
        r##"<polygon points="0,-10 6,6 0,2.5 -6,6" fill="#8df59e" stroke="#061412" stroke-width="1"/>"##,
        r##"<circle cx="0" cy="0" r="1.6" fill="#ffffff"/>"##,
        r##"</g>"##,
        r##"<g id="mm-orbit-craft" class="mm-arrow-mode">"##,
        r##"<circle cx="0" cy="0" r="6.5" fill="none" stroke="#c8ceff" stroke-width="1"/>"##,
        r##"<polygon points="0,-9 3.6,0 0,3.6 -3.6,0" fill="#e6eaff" stroke="#080a1c" stroke-width="0.9"/>"##,
        r##"</g>"##,
        r##"<g id="mm-base-chevron" class="mm-arrow-mode">"##,
        r##"<polygon points="0,-9 5.5,6 0,2.6 -5.5,6" fill="#6fffe0" stroke="#081418" stroke-width="1"/>"##,
        r##"<circle cx="0" cy="0" r="1.8" fill="#ffffff"/>"##,
        r##"</g>"##,
        r##"</g></svg>"##,
    )));
    body.append_child(&svg_wrap)?;

    let expand_btn = doc().create_element("button")?;
    expand_btn.set_attribute("type", "button")?;
    expand_btn.set_id("native-minimap-expand");
    expand_btn.set_attribute("aria-controls", "native-atlas-drawer")?;
    expand_btn.set_attribute(
        "aria-label",
        "Open In-World 3D Atlas and 150-Zone Coordinate Navigator",
    )?;
    expand_btn.set_attribute(
        "style",
        "display:block;width:100%;box-sizing:border-box;text-align:center;\
         padding:4px 6px;border-radius:8px;cursor:pointer;\
         background:rgba(94,196,170,0.16);border:1px solid rgba(132,220,196,0.34);\
         color:#d8fff2;font-size:10.5px;font-weight:600;",
    )?;
    expand_btn.set_text_content(Some("Expand 150-Zone Map →"));
    event(expand_btn.unchecked_ref(), "click", move |_| {
        set_atlas_drawer_open(true);
    })?;
    body.append_child(&expand_btn)?;
    card.append_child(&body)?;

    event(toggle.unchecked_ref(), "click", move |_| {
        let d = doc();
        if let Some(b) = d.get_element_by_id("native-minimap-body") {
            let currently_hidden = b.has_attribute("hidden");
            if currently_hidden {
                let _ = b.remove_attribute("hidden");
            } else {
                let _ = b.set_attribute("hidden", "");
            }
            if let Some(btn) = d.get_element_by_id("native-minimap-collapse") {
                btn.set_text_content(Some(if currently_hidden { "−" } else { "+" }));
                let _ = btn.set_attribute(
                    "aria-expanded",
                    if currently_hidden { "true" } else { "false" },
                );
            }
        }
    })?;

    Ok(())
}

fn install_dash_phone() -> Result<(), JsValue> {
    const VEHICLES: [(&str, &str, &str); 4] = [
        (
            "peugeot-306-cabriolet",
            "Red Peugeot 306 Cabriolet",
            "1998 · Open-top touring",
        ),
        (
            "subaru-liberty-1996",
            "1996 White Subaru Liberty Wagon",
            "AWD · Country gravel",
        ),
        (
            "volvo-xc70-2006",
            "2006 Grey Volvo XC70",
            "Cross-country · Solar camper",
        ),
        (
            "audi-a4-avant-2009",
            "2009 Silver Audi A4 Avant",
            "Highway · Telemetry rig",
        ),
    ];
    const WEATHERS: [(&str, &str); 5] = [
        ("clear-cirrus", "Clear Cirrus"),
        ("fair-cumulus", "Fair Cumulus"),
        ("overcast", "Overcast"),
        ("squall-rain", "Squall Rain"),
        ("thunderstorm", "Thunderstorm"),
    ];

    fn veh_btn_style(active: bool) -> &'static str {
        if active {
            "width:100%;box-sizing:border-box;text-align:left;padding:4px 6px;border-radius:8px;cursor:pointer;\
             display:flex;flex-direction:column;gap:1px;color:#f2fffb;\
             background:rgba(82,196,164,0.24);border:1px solid rgba(126,232,202,0.58);"
        } else {
            "width:100%;box-sizing:border-box;text-align:left;padding:4px 6px;border-radius:8px;cursor:pointer;\
             display:flex;flex-direction:column;gap:1px;color:#d6e6e1;\
             background:rgba(255,255,255,0.04);border:1px solid rgba(180,220,210,0.16);"
        }
    }
    fn wx_btn_style(active: bool) -> &'static str {
        if active {
            "padding:3px 7px;border-radius:999px;cursor:pointer;font-size:10px;font-weight:600;line-height:1.2;\
             color:#f2fffb;background:rgba(76,184,218,0.28);border:1px solid rgba(124,224,245,0.62);"
        } else {
            "padding:3px 7px;border-radius:999px;cursor:pointer;font-size:10px;font-weight:500;line-height:1.2;\
             color:#cde0dc;background:rgba(255,255,255,0.05);border:1px solid rgba(180,220,210,0.18);"
        }
    }

    let phone = element("native-dash-phone", "aside")?;
    phone.set_attribute("role", "dialog")?;
    phone.set_attribute("aria-modal", "false")?;
    phone.set_attribute("aria-label", "Dashboard Phone Sat-Nav")?;
    phone.set_attribute("hidden", "")?;
    phone.set_attribute(
        "style",
        "position:fixed;right:16px;top:100px;width:min(336px,calc(100vw - 24px));max-height:max(220px,calc(100dvh - 180px));\
         overflow-y:auto;scrollbar-width:thin;scrollbar-color:rgba(255,255,255,0.28) transparent;\
         z-index:48;padding:7px 10px 9px;border-radius:18px;box-sizing:border-box;\
         background:linear-gradient(180deg,rgba(14,20,26,0.94),rgba(9,14,19,0.96));\
         backdrop-filter:blur(16px);-webkit-backdrop-filter:blur(16px);\
         border:1.5px solid rgba(140,196,184,0.28);\
         box-shadow:0 14px 36px rgba(0,0,0,0.56),inset 0 1px 0 rgba(255,255,255,0.12);\
         color:#eaf2ef;font-family:system-ui,-apple-system,sans-serif;font-size:11px;line-height:1.25;",
    )?;
    phone.set_text_content(None);

    let notch = doc().create_element("div")?;
    notch.set_attribute("aria-hidden", "true")?;
    notch.set_attribute(
        "style",
        "width:44px;height:3px;margin:0 auto 5px;border-radius:999px;background:rgba(200,232,224,0.26);",
    )?;
    phone.append_child(&notch)?;

    let head = doc().create_element("div")?;
    head.set_attribute(
        "style",
        "display:flex;align-items:center;justify-content:space-between;gap:6px;\
         padding-bottom:5px;margin-bottom:6px;border-bottom:1px solid rgba(180,220,210,0.16);",
    )?;
    let title_wrap = doc().create_element("div")?;
    title_wrap.set_attribute("style", "display:flex;align-items:center;gap:6px;")?;
    let title = doc().create_element("strong")?;
    title.set_attribute("style", "font-size:12px;letter-spacing:0.02em;color:#f0fbf7;")?;
    title.set_text_content(Some("Dash Sat-Nav"));
    let ver_badge = doc().create_element("span")?;
    ver_badge.set_attribute(
        "style",
        "font-size:9px;padding:1px 5px;border-radius:999px;\
         background:rgba(94,196,170,0.18);color:#9be6d2;border:1px solid rgba(132,220,196,0.3);",
    )?;
    ver_badge.set_text_content(Some("v0.0.3.4+r7"));
    title_wrap.append_child(&title)?;
    title_wrap.append_child(&ver_badge)?;
    head.append_child(&title_wrap)?;

    let close_btn = button(&head, "✕")?;
    close_btn.set_id("native-dash-phone-close");
    close_btn.set_attribute("aria-label", "Close Dashboard Phone Sat-Nav")?;
    close_btn.set_attribute(
        "style",
        "width:22px;height:22px;padding:0;border-radius:999px;cursor:pointer;\
         border:1px solid rgba(180,220,210,0.24);background:rgba(255,255,255,0.06);\
         color:#d8ece6;font-size:10.5px;line-height:1;",
    )?;
    event(close_btn.unchecked_ref(), "click", move |_| {
        set_active_top_drawer(None, true);
    })?;
    phone.append_child(&head)?;

    // Section 1: Active Vehicle selector (2-column compact grid)
    let veh_sec = doc().create_element("section")?;
    veh_sec.set_attribute("aria-label", "Active era vehicle selector")?;
    veh_sec.set_attribute("style", "margin-bottom:6px;")?;
    let veh_head_row = doc().create_element("div")?;
    veh_head_row.set_attribute(
        "style",
        "display:flex;align-items:center;justify-content:space-between;gap:6px;margin-bottom:4px;",
    )?;
    let veh_head = doc().create_element("div")?;
    veh_head.set_attribute(
        "style",
        "font-size:9.5px;text-transform:uppercase;letter-spacing:0.07em;color:#8ecab8;font-weight:700;flex-shrink:0;",
    )?;
    veh_head.set_text_content(Some("Active Vehicle"));
    veh_head_row.append_child(&veh_head)?;

    let veh_status = doc().create_element("div")?;
    veh_status.set_id("native-dash-vehicle-status");
    veh_status.set_attribute("role", "status")?;
    veh_status.set_attribute("aria-live", "polite")?;
    veh_status.set_attribute(
        "style",
        "font-size:9.5px;color:#9ee6d0;padding:1px 6px;border-radius:999px;\
         background:rgba(46,118,98,0.22);border:1px solid rgba(118,214,186,0.24);\
         overflow:hidden;text-overflow:ellipsis;white-space:nowrap;max-width:212px;",
    )?;
    veh_status.set_text_content(Some("Active: Red Peugeot 306 Cabriolet"));
    veh_head_row.append_child(&veh_status)?;
    veh_sec.append_child(&veh_head_row)?;

    let veh_list = doc().create_element("div")?;
    veh_list.set_attribute("style", "display:grid;grid-template-columns:1fr 1fr;gap:4px;")?;
    for (idx, (vid, label, sub)) in VEHICLES.iter().enumerate() {
        let btn = doc().create_element("button")?;
        btn.set_attribute("type", "button")?;
        btn.set_id(&format!("native-dash-veh-{vid}"));
        let active = idx == 0;
        btn.set_attribute("aria-pressed", if active { "true" } else { "false" })?;
        btn.set_attribute("style", veh_btn_style(active))?;
        let name_el = doc().create_element("span")?;
        name_el.set_attribute("style", "font-size:10.5px;font-weight:600;line-height:1.18;")?;
        name_el.set_text_content(Some(label));
        let sub_el = doc().create_element("small")?;
        sub_el.set_attribute("style", "font-size:9.2px;line-height:1.15;color:#9eb8b2;")?;
        sub_el.set_text_content(Some(sub));
        btn.append_child(&name_el)?;
        btn.append_child(&sub_el)?;
        veh_list.append_child(&btn)?;

        let chosen_id = *vid;
        let chosen_label = *label;
        event(btn.unchecked_ref(), "click", move |_| {
            let d = doc();
            for (other_id, _, _) in VEHICLES {
                if let Some(el) = d.get_element_by_id(&format!("native-dash-veh-{other_id}")) {
                    let is_sel = other_id == chosen_id;
                    let _ = el.set_attribute("aria-pressed", if is_sel { "true" } else { "false" });
                    let _ = el.set_attribute("style", veh_btn_style(is_sel));
                }
            }
            text("native-dash-vehicle-status", &format!("Active: {chosen_label}"));
            emit_custom_event(
                "webizen:select-era-vehicle",
                &json!({
                    "id": chosen_id,
                    "label": chosen_label,
                    "source": "dash-phone",
                }),
            );
        })?;
    }
    veh_sec.append_child(&veh_list)?;
    phone.append_child(&veh_sec)?;

    // Section 2: Buddy Companion status (compact card)
    let buddy_card = doc().create_element("section")?;
    buddy_card.set_attribute("aria-label", "Buddy companion status")?;
    buddy_card.set_attribute(
        "style",
        "margin-bottom:6px;padding:5px 8px;border-radius:9px;\
         background:rgba(36,84,68,0.22);border:1px solid rgba(128,216,184,0.26);",
    )?;
    let buddy_head = doc().create_element("div")?;
    buddy_head.set_attribute(
        "style",
        "display:flex;align-items:center;gap:5px;font-size:9.5px;text-transform:uppercase;\
         letter-spacing:0.07em;color:#8ecab8;font-weight:700;margin-bottom:2px;",
    )?;
    let buddy_dot = doc().create_element("span")?;
    buddy_dot.set_attribute("aria-hidden", "true")?;
    buddy_dot.set_attribute(
        "style",
        "width:6px;height:6px;border-radius:999px;background:#59f2a8;\
         box-shadow:0 0 6px rgba(89,242,168,0.75);display:inline-block;",
    )?;
    let buddy_lbl = doc().create_element("span")?;
    buddy_lbl.set_text_content(Some("Buddy Companion"));
    buddy_head.append_child(&buddy_dot)?;
    buddy_head.append_child(&buddy_lbl)?;
    let buddy_val = doc().create_element("div")?;
    buddy_val.set_id("native-dash-buddy-status");
    buddy_val.set_attribute("style", "font-size:10px;color:#e6f7f0;word-break:break-word;")?;
    buddy_val.set_text_content(Some("did:q42:companion:buddy · Shotgun / Tailgate Ready"));
    buddy_card.append_child(&buddy_head)?;
    buddy_card.append_child(&buddy_val)?;
    phone.append_child(&buddy_card)?;

    // Section 3: Weather Regime selector (2-row flex-wrap pills)
    let wx_sec = doc().create_element("section")?;
    wx_sec.set_attribute("aria-label", "Weather regime selector")?;
    wx_sec.set_attribute("style", "margin-bottom:6px;")?;
    let wx_head_row = doc().create_element("div")?;
    wx_head_row.set_attribute(
        "style",
        "display:flex;align-items:center;justify-content:space-between;gap:6px;margin-bottom:4px;",
    )?;
    let wx_head = doc().create_element("div")?;
    wx_head.set_attribute(
        "style",
        "font-size:9.5px;text-transform:uppercase;letter-spacing:0.07em;color:#8ecab8;font-weight:700;",
    )?;
    wx_head.set_text_content(Some("Weather Regime"));
    wx_head_row.append_child(&wx_head)?;

    let wx_status = doc().create_element("div")?;
    wx_status.set_id("native-dash-weather-status");
    wx_status.set_attribute("role", "status")?;
    wx_status.set_attribute("aria-live", "polite")?;
    wx_status.set_attribute("style", "font-size:9.5px;color:#9bdcf0;")?;
    wx_status.set_text_content(Some("Regime: Clear Cirrus"));
    wx_head_row.append_child(&wx_status)?;
    wx_sec.append_child(&wx_head_row)?;

    let wx_pills = doc().create_element("div")?;
    wx_pills.set_attribute("style", "display:flex;flex-wrap:wrap;gap:4px;")?;
    for (idx, (wid, label)) in WEATHERS.iter().enumerate() {
        let btn = button(&wx_pills, label)?;
        btn.set_id(&format!("native-dash-wx-{wid}"));
        let active = idx == 0;
        btn.set_attribute("aria-pressed", if active { "true" } else { "false" })?;
        btn.set_attribute("style", wx_btn_style(active))?;

        let chosen_id = *wid;
        let chosen_label = *label;
        event(btn.unchecked_ref(), "click", move |_| {
            let d = doc();
            for (other_id, _) in WEATHERS {
                if let Some(el) = d.get_element_by_id(&format!("native-dash-wx-{other_id}")) {
                    let is_sel = other_id == chosen_id;
                    let _ = el.set_attribute("aria-pressed", if is_sel { "true" } else { "false" });
                    let _ = el.set_attribute("style", wx_btn_style(is_sel));
                }
            }
            text("native-dash-weather-status", &format!("Regime: {chosen_label}"));
            emit_custom_event(
                "webizen:select-weather-regime",
                &json!({
                    "id": chosen_id,
                    "label": chosen_label,
                    "source": "dash-phone",
                }),
            );
        })?;
    }
    wx_sec.append_child(&wx_pills)?;
    phone.append_child(&wx_sec)?;

    // Section 4: Coordinate-First Semantic Hypermedia Bookmarks (compact 2-column grid)
    let dest_sec = doc().create_element("section")?;
    dest_sec.set_attribute("aria-label", "Semantic Hypermedia Bookmarks over WGS84 coordinates")?;
    let dest_head = doc().create_element("div")?;
    dest_head.set_attribute(
        "style",
        "font-size:9.5px;text-transform:uppercase;letter-spacing:0.07em;color:#8ecab8;margin-bottom:4px;font-weight:700;",
    )?;
    dest_head.set_text_content(Some("Semantic Hypermedia Bookmarks · WGS84"));
    dest_sec.append_child(&dest_head)?;

    let dest_list = doc().create_element("div")?;
    dest_list.set_attribute("style", "display:grid;grid-template-columns:1fr 1fr;gap:4px;")?;
    let dest_item_style = "display:flex;flex-direction:column;align-items:flex-start;justify-content:center;gap:1px;width:100%;\
         box-sizing:border-box;padding:4px 6px;border-radius:8px;text-decoration:none;\
         text-align:left;cursor:pointer;font-size:10px;font-weight:600;line-height:1.18;color:#e4f2ee;\
         background:rgba(255,255,255,0.045);border:1px solid rgba(180,220,210,0.16);";
    let dest_coord_style = "font-size:8.6px;font-weight:500;font-family:ui-monospace,SFMono-Regular,Menlo,monospace;color:#9ed4c4;";

    for (id, label, coord, href) in [
        (
            "native-dash-jump-studio",
            "Field Studio & Camp →",
            "-35.3250°, 148.9516°",
            "#field-studio",
        ),
        (
            "native-dash-jump-cotter",
            "Cotter Campground →",
            "-35.3250°, 148.9516°",
            "#community-grounds",
        ),
    ] {
        let btn = doc().create_element("button")?;
        btn.set_attribute("type", "button")?;
        btn.set_id(id);
        btn.set_attribute("style", dest_item_style)?;
        let title_el = doc().create_element("span")?;
        title_el.set_text_content(Some(label));
        let coord_el = doc().create_element("small")?;
        coord_el.set_attribute("style", dest_coord_style)?;
        coord_el.set_text_content(Some(coord));
        btn.append_child(&title_el)?;
        btn.append_child(&coord_el)?;
        dest_list.append_child(&btn)?;
        let target_href = href.to_string();
        event(btn.unchecked_ref(), "click", move |_| {
            set_active_top_drawer(None, false);
            navigate_manifold_href(&target_href);
        })?;
    }

    {
        let btn = doc().create_element("button")?;
        btn.set_attribute("type", "button")?;
        btn.set_id("native-dash-jump-talbingo");
        btn.set_attribute("style", dest_item_style)?;
        let title_el = doc().create_element("span")?;
        title_el.set_text_content(Some("Talbingo / Jounama →"));
        let coord_el = doc().create_element("small")?;
        coord_el.set_attribute("style", dest_coord_style)?;
        coord_el.set_text_content(Some("-35.5850°, 148.3000°"));
        btn.append_child(&title_el)?;
        btn.append_child(&coord_el)?;
        event(btn.unchecked_ref(), "click", move |_| {
            navigate_world_zone(
                "talbingo-jounama",
                "Talbingo / Jounama Pondage",
                -35.5850,
                148.3000,
            );
        })?;
        dest_list.append_child(&btn)?;
    }
    {
        let btn = doc().create_element("button")?;
        btn.set_attribute("type", "button")?;
        btn.set_id("native-dash-jump-zones");
        btn.set_attribute("style", dest_item_style)?;
        let title_el = doc().create_element("span")?;
        title_el.set_text_content(Some("150-Zone Timeline Map →"));
        let coord_el = doc().create_element("small")?;
        coord_el.set_attribute("style", dest_coord_style)?;
        coord_el.set_text_content(Some("In-World 3D Atlas · WGS84"));
        btn.append_child(&title_el)?;
        btn.append_child(&coord_el)?;
        event(btn.unchecked_ref(), "click", move |_| {
            set_active_top_drawer(None, false);
            set_atlas_drawer_open(true);
        })?;
        dest_list.append_child(&btn)?;
    }

    for (id, label, coord, href, external) in [
        (
            "native-dash-jump-gallery",
            "148-Model Neural Gallery ↗",
            "Reference Doc",
            "/atlas/world-expansion.html",
            true,
        ),
        (
            "native-dash-jump-civics",
            "civics.au Grounds ↗",
            "Community Realm",
            "https://civics.au/",
            true,
        ),
    ] {
        let a = doc().create_element("a")?;
        a.set_id(id);
        a.set_attribute("href", href)?;
        if external {
            a.set_attribute("target", "_blank")?;
            a.set_attribute("rel", "noopener noreferrer")?;
        }
        a.set_attribute("style", dest_item_style)?;
        let title_el = doc().create_element("span")?;
        title_el.set_text_content(Some(label));
        let coord_el = doc().create_element("small")?;
        coord_el.set_attribute("style", dest_coord_style)?;
        coord_el.set_text_content(Some(coord));
        a.append_child(&title_el)?;
        a.append_child(&coord_el)?;
        dest_list.append_child(&a)?;
    }

    dest_sec.append_child(&dest_list)?;
    let dash_cotter_note = doc().create_element("p")?;
    dash_cotter_note.set_id("native-dash-cotter-note");
    dash_cotter_note.set_attribute(
        "style",
        "margin:5px 0 0;padding:5px 7px;border-radius:8px;font-size:9.3px;line-height:1.3;\
         color:#f2e2c4;background:rgba(210,168,102,0.11);border:1px solid rgba(210,168,102,0.26);",
    )?;
    dash_cotter_note.set_text_content(Some(
        "Cotter Campground · -35.3250°, 148.9516° — Oct–Dec: Grey/orange dome tent pitched beside the Cotter BBQ shelter — before acquiring the Jayco camper trailer in January.",
    ));
    dest_sec.append_child(&dash_cotter_note)?;
    phone.append_child(&dest_sec)?;

    Ok(())
}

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

fn install_hud_listeners(state: &Shared) -> Result<(), JsValue> {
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
                        if let Some(stop) = super::instruments::species::find_tour_stop(&stop_slug) {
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
                        let ground = super::locomotion::catchment_height_at(x, z);
                        if let Ok(mut w) = s.try_borrow_mut() {
                            let _ = super::locomotion::set_mode(
                                &mut w,
                                super::locomotion::MovementMode::ObserveOrbit,
                            );
                            w.goal.target = [x as f32, (ground + 1.8) as f32, z as f32];
                            w.goal.zoom = 16.0;
                            if w.reduced {
                                w.camera = w.goal.clone();
                                let _ = set_camera(&mut w);
                            }
                            if let Some(lbl) = read_js_string(&detail, "label") {
                                text("native-world-status", &format!("Visiting {}.", clean_label(&lbl)));
                            }
                        }
                    }
                }
                sync_construct_manifold_pills();
                sync_dynamic_hud(&s);
            });
            let target: &web_sys::EventTarget = win.unchecked_ref();
            target.add_event_listener_with_callback("webizen:tour-stop", cb.as_ref().unchecked_ref())?;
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
                super::explorer_ui::refresh_manifolds();
            })?;
        }
    }

    let d = doc();
    let s_doc = state.clone();
    event(d.unchecked_ref(), "click", move |e| {
        let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        let mut cur = Some(target);
        while let Some(el) = cur {
            if let Some(region_slug) = el.get_attribute("data-region-nav") {
                e.prevent_default();
                set_active_top_drawer(None, false);
                set_atlas_drawer_open(false);
                #[cfg(target_arch = "wasm32")]
                super::explorer_ui::close_drawer();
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
                        set_active_top_drawer(None, false);
                    }
                }
                return;
            }
            cur = el.parent_element();
        }
    })?;

    Ok(())
}

fn sync_dynamic_hud(state: &Shared) {
    let ewm = read_window_global("__webizenEwmState");
    let veh = read_window_global("__webizenVehicleState");

    let (yaw_rad, pitch_rad, pos_x, pos_z, alt_fallback, regime_fallback) = match state.try_borrow() {
        Ok(w) => (
            w.camera.yaw,
            w.camera.pitch,
            w.camera.target[0] as f64,
            w.camera.target[2] as f64,
            current_altitude_m(&w),
            w.receipt
                .get("ocs_regime")
                .and_then(Value::as_str)
                .map(str::to_string),
        ),
        Err(_) => (0.0, 0.0, -22.0, 28.0, 1.7, None),
    };

    let mode = super::locomotion::current_mode();
    let rhizo = super::locomotion::rhizosphere_xray_active();
    let is_driving = mode == super::locomotion::MovementMode::DriveVehicle
        || super::play::is_vehicle_active()
        || read_js_bool(&veh, "active")
            .or_else(|| read_js_bool(&veh, "driving"))
            .unwrap_or(false);

    sync_mode_ui(mode, rhizo);
    normalize_play_toggle_label(&doc());
    sync_minimap_visibility();

    let bearing_deg = if is_driving {
        read_js_f64(&veh, "heading_deg")
            .or_else(|| read_js_f64(&veh, "bearing_deg"))
            .unwrap_or_else(|| bearing_deg_from_yaw(yaw_rad))
    } else {
        bearing_deg_from_yaw(yaw_rad)
    };

    let veh_x = read_js_f64(&veh, "x").unwrap_or(pos_x);
    let veh_z = read_js_f64(&veh, "z").unwrap_or(pos_z);
    let raw_zone = if is_driving {
        read_js_string(&veh, "corridor_zone")
            .or_else(|| read_js_string(&veh, "zone_label"))
            .or_else(|| read_js_string(&ewm, "corridor_zone"))
    } else {
        read_js_string(&ewm, "corridor_zone")
            .or_else(|| read_js_string(&ewm, "zone_label"))
            .or_else(|| read_js_string(&veh, "corridor_zone"))
    };

    let ocs_regime = read_js_string(&ewm, "ocs_regime").or(regime_fallback);
    let alt_m = read_js_f64(&ewm, "altitude_m").unwrap_or(alt_fallback);
    let _ocs_raw_text = format_ocs_scale_label(ocs_regime.as_deref(), alt_m);
    let regime_attr = normalize_ocs_regime_attr(ocs_regime.as_deref(), alt_m).to_string();
    let (raw_heading, raw_zone_resolved, compass_aria) = resolve_compass_hud_fields(
        &regime_attr,
        yaw_rad,
        pitch_rad,
        bearing_deg,
        raw_zone.as_deref(),
        if is_driving { veh_x } else { pos_x },
        if is_driving { veh_z } else { pos_z },
        alt_m,
    );
    let is_space = regime_attr != "LocalEnu";

    let cur_x = if is_driving { veh_x } else { pos_x };
    let cur_z = if is_driving { veh_z } else { pos_z };
    let heading_text = if is_space {
        match regime_attr.as_str() {
            "PlanetaryWgs84" => "Earth Orbit".to_string(),
            "HeliocentricIcrf" => "Solar System".to_string(),
            _ => "Deep Space".to_string(),
        }
    } else {
        raw_heading
    };
    let zone_text = if let Some((y0, y1)) = super::instances::historical_epoch_band() {
        if y0 == y1 {
            format!("Snowy River · {y0}")
        } else {
            format!("Snowy River · {y0}–{y1}")
        }
    } else if is_space {
        if alt_m < 1_000_000.0 {
            "Low & Medium Orbit".to_string()
        } else {
            "Heliocentric Space".to_string()
        }
    } else if (cur_x - 52.0).hypot(cur_z - 148.0) <= 62.0 || cur_x >= 260.0 {
        "Community Grounds".to_string()
    } else if raw_zone_resolved == "Forest Campsite" {
        "Field Studio".to_string()
    } else {
        clean_label(&raw_zone_resolved).to_string()
    };
    let safe_alt = if alt_m.is_finite() && alt_m >= 0.0 { alt_m } else { 0.0 };
    let ocs_text = if safe_alt < 1_000.0 {
        format!("{:.0} m", safe_alt)
    } else if safe_alt < 1_000_000.0 {
        format!("{:.0} km", safe_alt / 1_000.0)
    } else if safe_alt < 1.0e10 {
        format!("{:.0}k km", safe_alt / 1_000_000.0)
    } else {
        format!("{:.2} AU", safe_alt / 1.495_978_707e11)
    };

    let craft_flying_now = super::play::is_convertible_craft_flying();
    let (minimap_mode, minimap_title) = if safe_alt > 2_000.0 {
        ("orbit", "ORBIT · SPACE")
    } else if mode == super::locomotion::MovementMode::FlyGlide || craft_flying_now {
        ("fly", "FLY · VFR")
    } else if is_driving {
        ("drive", "DRIVE · SAT-NAV")
    } else {
        ("walk", "WALK · TOPO")
    };

    let taxi_boarded = super::space_taxi::is_boarded();
    if let Some(taxi_btn) = doc().get_element_by_id("native-mode-taxi") {
        let _ = taxi_btn.set_attribute("aria-pressed", if taxi_boarded { "true" } else { "false" });
        taxi_btn.set_text_content(Some(if taxi_boarded { "Alight Taxi" } else { "Star Taxi" }));
    }

    HUD_UI.with(|h| {
        let mut st = h.borrow_mut();
        if st.last_heading_text != heading_text {
            text("native-compass-heading", &heading_text);
            if minimap_mode == "orbit" {
                text("native-minimap-celestial", &heading_text);
            }
            st.last_heading_text = heading_text;
        }
        if st.last_zone_text != zone_text {
            text("native-compass-zone", &zone_text);
            st.last_zone_text = zone_text;
        }
        if st.last_ocs_text != ocs_text {
            text("native-compass-ocs", &ocs_text);
            st.last_ocs_text = ocs_text;
        }
        if st.last_minimap_title != minimap_title {
            text("native-minimap-title", minimap_title);
            if let Some(card) = doc().get_element_by_id("native-minimap") {
                let _ = card.set_attribute("data-minimap-mode", minimap_mode);
            }
            if minimap_mode == "orbit" {
                text("native-minimap-celestial", &st.last_heading_text);
            }
            st.last_minimap_title = minimap_title.to_string();
        }
        let (mm_x, mm_y) = if minimap_mode == "orbit" {
            (64, 64)
        } else {
            (
                (64.0 + (cur_x + 22.0) * 0.35).clamp(16.0, 112.0).round() as i32,
                (64.0 + (cur_z - 28.0) * 0.35).clamp(16.0, 112.0).round() as i32,
            )
        };
        let mm_hdg = if bearing_deg.is_finite() {
            bearing_deg.rem_euclid(360.0).round() as i32
        } else {
            0
        };
        let mm_sig = format!("{minimap_mode}:{mm_x},{mm_y},{mm_hdg}");
        if st.last_minimap_sig != mm_sig {
            if let Some(arrow) = doc().get_element_by_id("native-minimap-arrow") {
                let _ = arrow.set_attribute(
                    "transform",
                    &format!("translate({mm_x},{mm_y}) rotate({mm_hdg})"),
                );
            }
            st.last_minimap_sig = mm_sig;
        }
        let regime_changed = st.last_ocs_regime != regime_attr;
        let aria_changed = st.last_compass_aria_space != Some(is_space);
        if regime_changed || aria_changed {
            if let Some(pill) = doc().get_element_by_id("native-compass-scale") {
                if regime_changed {
                    let _ = pill.set_attribute("data-ocs-regime", &regime_attr);
                }
                if aria_changed {
                    let _ = pill.set_attribute("aria-label", compass_aria);
                }
            }
            st.last_ocs_regime = regime_attr;
            st.last_compass_aria_space = Some(is_space);
        }
        let craft_flying = super::play::is_convertible_craft_flying();
        st.last_drive_active = Some(is_driving || craft_flying);

        let prox_hint = if !st.clean_view {
            state
                .try_borrow()
                .ok()
                .and_then(|w| super::play::proximity_interaction_hint(&w))
        } else {
            None
        };
        let prompt_sig = match &prox_hint {
            Some(p) => format!("{}|{}|{}|{}", p.key_badge, p.label, p.sub_hint, p.action_kind),
            None => String::new(),
        };
        if st.last_prompt_sig != prompt_sig {
            let d = doc();
            if let Some(el) = d.get_element_by_id("native-context-prompt") {
                if let Some(p) = &prox_hint {
                    let _ = el.remove_attribute("hidden");
                    let _ = el.set_attribute("data-action-kind", p.action_kind);
                    el.set_text_content(None);
                    if let Ok(kbd) = d.create_element("kbd") {
                        kbd.set_class_name("ctx-kbd");
                        kbd.set_text_content(Some(p.key_badge));
                        let _ = el.append_child(&kbd);
                    }
                    if let Ok(body) = d.create_element("span") {
                        body.set_class_name("ctx-body");
                        if let Ok(strong) = d.create_element("strong") {
                            strong.set_text_content(Some(clean_label(&p.label)));
                            let _ = body.append_child(&strong);
                        }
                        if let Ok(small) = d.create_element("small") {
                            small.set_text_content(Some(clean_label(&p.sub_hint)));
                            let _ = body.append_child(&small);
                        }
                        let _ = el.append_child(&body);
                    }
                } else {
                    let _ = el.set_attribute("hidden", "");
                }
            }
            if let Some(ret) = d.get_element_by_id("native-reticle") {
                let _ = ret.set_attribute(
                    "data-active-target",
                    if prox_hint.is_some() { "true" } else { "false" },
                );
            }
            st.last_prompt_sig = prompt_sig;
        }

        if !is_driving && !craft_flying {
            return;
        }

        let (speed_text, speed_unit, speed_pct, stage_slug, stage_lbl, gear_text, traction_text, warp_on) =
            if craft_flying {
                let (stage, spd_mps, warp_engaged) = super::play::convertible_craft_hud_telemetry();
                let (s_txt, s_unit, pct) = if spd_mps >= 2_997_924.58 {
                    let c_mult = spd_mps / 299_792_458.0;
                    (
                        format!("{:.2}", c_mult),
                        "c",
                        ((c_mult / 3.0).clamp(0.08, 1.0) * 100.0).round() as u8,
                    )
                } else if spd_mps >= 1_000.0 {
                    let kms = spd_mps / 1_000.0;
                    (
                        format!("{:.0}", kms),
                        "km/s",
                        ((kms.ln_1p() / 8.5).clamp(0.10, 1.0) * 100.0).round() as u8,
                    )
                } else {
                    let kmh = (spd_mps * 3.6).round();
                    (
                        format!("{:.0}", kmh),
                        "km/h",
                        ((kmh / 900.0).clamp(0.05, 1.0) * 100.0).round() as u8,
                    )
                };
                (
                    s_txt,
                    s_unit.to_string(),
                    pct,
                    stage.as_str().to_string(),
                    stage.hud_label().to_uppercase(),
                    stage.short_gear_badge().to_string(),
                    stage.hud_label().to_string(),
                    warp_engaged,
                )
            } else {
                let speed_kmh = read_js_f64(&veh, "speed_kmh")
                    .or_else(|| read_js_f64(&veh, "speed_mps").map(|v| v * 3.6))
                    .unwrap_or(0.0);
                let raw_surface = read_js_string(&veh, "surface")
                    .or_else(|| read_js_string(&veh, "surface_traction"));
                let pct = ((speed_kmh.abs() / 130.0).clamp(0.0, 1.0) * 100.0).round() as u8;
                (
                    format!("{:.0}", speed_kmh.abs().round()),
                    "km/h".to_string(),
                    pct,
                    "ground-drive".to_string(),
                    "ROAD DRIVE".to_string(),
                    read_js_string(&veh, "gear").unwrap_or_else(|| "P".to_string()),
                    format_surface_traction(raw_surface.as_deref()).to_string(),
                    false,
                )
            };

        if st.last_stage_slug != stage_slug || st.last_stage_label != stage_lbl {
            if let Some(badge) = doc().get_element_by_id("native-veh-stage-badge") {
                badge.set_text_content(Some(&stage_lbl));
                let _ = badge.set_attribute("data-stage", &stage_slug);
            }
            st.last_stage_slug = stage_slug;
            st.last_stage_label = stage_lbl;
        }

        if st.last_speed_pct != speed_pct {
            if let Some(fill) = doc().get_element_by_id("native-veh-speed-fill") {
                let _ = fill.set_attribute("style", &format!("width:{speed_pct}%"));
            }
            st.last_speed_pct = speed_pct;
        }

        if st.last_speed_text != speed_text {
            text("native-veh-speed", &speed_text);
            st.last_speed_text = speed_text;
        }
        if st.last_speed_unit_text != speed_unit {
            text("native-veh-speed-unit", &speed_unit);
            st.last_speed_unit_text = speed_unit;
        }

        if st.last_gear_text != gear_text {
            text("native-veh-gear", &gear_text);
            st.last_gear_text = gear_text;
        }

        let pitch_deg = if craft_flying {
            -(pitch_rad as f64).to_degrees()
        } else {
            read_js_f64(&veh, "pitch_deg").unwrap_or(0.0)
        };
        let pitch_text = format!("{pitch_deg:+.1}°");
        if st.last_pitch_text != pitch_text {
            text("native-veh-pitch", &pitch_text);
            st.last_pitch_text = pitch_text;
        }

        let roll_deg = read_js_f64(&veh, "roll_deg").unwrap_or(0.0);
        let roll_text = format!("{roll_deg:+.1}°");
        if st.last_roll_text != roll_text {
            text("native-veh-roll", &roll_text);
            st.last_roll_text = roll_text;
        }

        if st.last_traction_text != traction_text {
            if let Some(el) = doc().get_element_by_id("native-veh-traction") {
                el.set_text_content(Some(&traction_text));
                let _ = el.set_attribute("data-surface", &traction_text);
            }
            st.last_traction_text = traction_text;
        }

        if st.last_craft_flight != Some(craft_flying) {
            if let Some(cluster) = doc().get_element_by_id("native-vehicle-cluster") {
                let _ = cluster.set_attribute("data-flying", if craft_flying { "true" } else { "false" });
            }
            if let Some(btn) = doc().get_element_by_id("native-veh-mib") {
                btn.set_text_content(Some(if craft_flying {
                    "Road Mode"
                } else {
                    "Aero-Flight"
                }));
                let _ = btn.set_attribute("aria-pressed", if craft_flying { "true" } else { "false" });
            }
            st.last_craft_flight = Some(craft_flying);
        }

        if st.last_warp_engaged != Some(warp_on) {
            if let Some(btn) = doc().get_element_by_id("native-veh-warp") {
                btn.set_text_content(Some(if warp_on {
                    "Warp: ON"
                } else {
                    "Warp"
                }));
                let _ = btn.set_attribute("aria-pressed", if warp_on { "true" } else { "false" });
            }
            st.last_warp_engaged = Some(warp_on);
        }

        let hitched = read_js_bool(&veh, "hitch_attached")
            .or_else(|| read_js_bool(&veh, "hitched"))
            .unwrap_or(false);
        if st.last_hitch_attached != Some(hitched) {
            if let Some(btn) = doc().get_element_by_id("native-veh-hitch") {
                btn.set_text_content(Some(if hitched { "Unhitch" } else { "Hitch" }));
                let _ = btn.set_attribute("aria-pressed", if hitched { "true" } else { "false" });
            }
            st.last_hitch_attached = Some(hitched);
        }

        let lights = read_js_bool(&veh, "headlights")
            .or_else(|| read_js_bool(&veh, "headlights_on"))
            .unwrap_or(false);
        if st.last_lights_on != Some(lights) {
            if let Some(btn) = doc().get_element_by_id("native-veh-lights") {
                btn.set_text_content(Some(if lights {
                    "Lights: On"
                } else {
                    "Lights"
                }));
                let _ = btn.set_attribute("aria-pressed", if lights { "true" } else { "false" });
            }
            st.last_lights_on = Some(lights);
        }

        let raw_cam = read_js_string(&veh, "camera_mode")
            .or_else(|| read_js_string(&veh, "drive_camera"));
        let cam_text = format_drive_camera_label(raw_cam.as_deref()).to_string();
        if st.last_cam_text != cam_text {
            text("native-veh-cam", &cam_text);
            st.last_cam_text = cam_text;
        }
    });
}

fn start_hud_sync_loop(state: &Shared) -> Result<(), JsValue> {
    let Some(win) = web_sys::window() else {
        return Ok(());
    };
    let s = state.clone();
    let last_sync = Rc::new(RefCell::new(0.0f64));
    let last_stats_sync = Rc::new(RefCell::new(0.0f64));
    let cb = Closure::<dyn FnMut()>::new(move || {
        if doc().hidden() {
            return;
        }
        let stamp = now();
        let drive_changed = HUD_UI.with(|h| h.borrow().last_drive_active != Some(is_driving_now()));
        let interval_ms = 200.0;
        let due = {
            let mut prev = last_sync.borrow_mut();
            if drive_changed || (stamp - *prev) >= interval_ms {
                *prev = stamp;
                true
            } else {
                false
            }
        };
        if due {
            sync_dynamic_hud(&s);
            overlay_star_taxi_cabin_hud();
            if let Ok(mut w) = s.try_borrow_mut() {
                overlay_celestial_sky(&mut w);
            }
        }
        if is_top_drawer_open(TopDrawer::Stats) {
            let stats_due = {
                let mut prev = last_stats_sync.borrow_mut();
                if (stamp - *prev) >= 250.0 {
                    *prev = stamp;
                    true
                } else {
                    false
                }
            };
            if stats_due {
                sync_stats_drawer();
            }
        }
    });
    win.set_interval_with_callback_and_timeout_and_arguments_0(
        cb.as_ref().unchecked_ref(),
        200,
    )?;
    cb.forget();
    Ok(())
}

fn read_js_prop(obj: &JsValue, key: &str) -> JsValue {
    if obj.is_null() || obj.is_undefined() || !obj.is_object() {
        return JsValue::UNDEFINED;
    }
    js_sys::Reflect::get(obj, &JsValue::from_str(key)).unwrap_or(JsValue::UNDEFINED)
}

fn read_js_u64(obj: &JsValue, key: &str) -> Option<u64> {
    read_js_f64(obj, key)
        .filter(|n| *n >= 0.0)
        .map(|n| n.round() as u64)
}

fn add_stat_row(parent: &Element, label: &str, value_id: &str, initial: &str) -> Result<Element, JsValue> {
    let row = doc().create_element("div")?;
    row.set_class_name("stats-row");
    let dt = doc().create_element("span")?;
    dt.set_class_name("stats-k");
    dt.set_text_content(Some(label));
    let dd = doc().create_element("span")?;
    dd.set_id(value_id);
    dd.set_class_name("stats-v");
    dd.set_text_content(Some(initial));
    row.append_child(&dt)?;
    row.append_child(&dd)?;
    parent.append_child(&row)?;
    Ok(dd)
}

fn add_stat_bar(parent: &Element, label: &str, value_id: &str, bar_id: &str, initial: &str) -> Result<(), JsValue> {
    let wrap = doc().create_element("div")?;
    wrap.set_class_name("stats-bar-wrap");
    let head = doc().create_element("div")?;
    head.set_class_name("stats-row");
    let dt = doc().create_element("span")?;
    dt.set_class_name("stats-k");
    dt.set_text_content(Some(label));
    let dd = doc().create_element("span")?;
    dd.set_id(value_id);
    dd.set_class_name("stats-v");
    dd.set_text_content(Some(initial));
    head.append_child(&dt)?;
    head.append_child(&dd)?;
    let track = doc().create_element("div")?;
    track.set_class_name("stats-bar-track");
    let fill = doc().create_element("div")?;
    fill.set_id(bar_id);
    fill.set_class_name("stats-bar-fill");
    fill.set_attribute("style", "width:0%")?;
    track.append_child(&fill)?;
    wrap.append_child(&head)?;
    wrap.append_child(&track)?;
    parent.append_child(&wrap)?;
    Ok(())
}

fn install_stats_drawer() -> Result<(), JsValue> {
    let drawer = element("native-stats-drawer", "aside")?;
    drawer.set_attribute("role", "region")?;
    drawer.set_attribute("aria-label", "Technical Statistics Panel")?;
    drawer.set_attribute("hidden", "")?;
    drawer.set_text_content(None);

    let head = doc().create_element("div")?;
    head.set_class_name("hud-drawer-head");
    let title_wrap = doc().create_element("div")?;
    let h2 = doc().create_element("h2")?;
    h2.set_text_content(Some("Technical Statistics"));
    let sub = doc().create_element("span")?;
    sub.set_id("native-stat-fps-badge");
    sub.set_class_name("stats-fps-badge");
    sub.set_text_content(Some("-- FPS"));
    title_wrap.append_child(&h2)?;
    title_wrap.append_child(&sub)?;
    head.append_child(&title_wrap)?;

    let close_btn = button(&head, "Close")?;
    close_btn.set_id("native-stats-close");
    close_btn.set_class_name("native-pill hud-drawer-close");
    close_btn.set_attribute("aria-label", "Close technical statistics panel (Escape or F3)")?;
    event(close_btn.unchecked_ref(), "click", move |_| {
        set_active_top_drawer(None, true);
    })?;
    drawer.append_child(&head)?;

    let body = doc().create_element("div")?;
    body.set_class_name("stats-sections");

    // 1. Graphics & Timing
    let s1 = doc().create_element("section")?;
    s1.set_class_name("stats-section");
    let h_s1 = doc().create_element("h3")?;
    h_s1.set_text_content(Some("1. Graphics & Timing"));
    s1.append_child(&h_s1)?;
    add_stat_row(&s1, "Backend", "native-stat-backend", "--")?;
    add_stat_row(&s1, "Device Tier", "native-stat-tier", "--")?;
    add_stat_row(&s1, "Live FPS", "native-stat-fps", "--")?;
    add_stat_row(&s1, "Frame avg / p95", "native-stat-framems", "--")?;
    add_stat_row(&s1, "Dropped (>33.3ms)", "native-stat-dropped", "0")?;
    add_stat_row(&s1, "DPR / Canvas", "native-stat-resolution", "--")?;
    body.append_child(&s1)?;

    // 2. Streaming & Residency (Add / Unload)
    let s2 = doc().create_element("section")?;
    s2.set_class_name("stats-section");
    let h_s2 = doc().create_element("h3")?;
    h_s2.set_text_content(Some("2. Streaming & Residency"));
    s2.append_child(&h_s2)?;
    add_stat_row(&s2, "Phase", "native-stat-phase", "first-paint")?;
    add_stat_row(&s2, "Resident Assets", "native-stat-resident", "--")?;
    add_stat_row(&s2, "Streamed In / Evicted", "native-stat-io", "+0 / -0")?;
    add_stat_bar(&s2, "Triangles", "native-stat-tris", "native-stat-tris-bar", "--")?;
    add_stat_bar(&s2, "GPU Memory", "native-stat-gpu", "native-stat-gpu-bar", "--")?;
    add_stat_row(&s2, "Web Worker", "native-stat-worker", "idle")?;
    add_stat_row(&s2, "3×3 Tile / Zone", "native-stat-tile", "(0, 0) · Forest Campsite")?;
    body.append_child(&s2)?;

    // 3. Biosphere & Simulation
    let s3 = doc().create_element("section")?;
    s3.set_class_name("stats-section");
    let h_s3 = doc().create_element("h3")?;
    h_s3.set_text_content(Some("3. Biosphere & Simulation"));
    s3.append_child(&h_s3)?;
    add_stat_row(&s3, "Streamed Species", "native-stat-species", "0 / 17")?;
    add_stat_row(&s3, "Placements", "native-stat-placements", "317")?;
    add_stat_row(&s3, "Rhizosphere X-Ray", "native-stat-rhizo", "Off")?;
    add_stat_row(&s3, "Anatomy X-Ray", "native-stat-anatomy", "Off")?;
    add_stat_row(&s3, "Movement Mode", "native-stat-mode", "Observe")?;
    add_stat_row(&s3, "Vehicle", "native-stat-vehicle", "Parked")?;
    add_stat_row(&s3, "OCS Frame / Origin Err", "native-stat-ocs", "Local ENU · 0.00 m")?;
    body.append_child(&s3)?;

    // 4. Admission & Health
    let s4 = doc().create_element("section")?;
    s4.set_class_name("stats-section");
    let h_s4 = doc().create_element("h3")?;
    h_s4.set_text_content(Some("4. Admission & Health"));
    s4.append_child(&h_s4)?;
    add_stat_row(&s4, "Last Stream Note", "native-stat-note", "Ready")?;
    add_stat_row(&s4, "Refused Count", "native-stat-refused", "0")?;
    let err_el = add_stat_row(&s4, "Health / Error", "native-stat-error", "OK")?;
    err_el.set_attribute("data-health", "ok")?;
    body.append_child(&s4)?;

    drawer.append_child(&body)?;
    Ok(())
}

fn format_tier_label(raw: Option<&str>) -> String {
    match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("tier-a") | Some("tiera") | Some("a") => "TierA".to_string(),
        Some("tier-b") | Some("tierb") | Some("b") => "TierB".to_string(),
        Some("tier-c") | Some("tierc") | Some("c") => "TierC".to_string(),
        Some(other) if !other.is_empty() => other.to_string(),
        _ => "TierB".to_string(),
    }
}

fn format_backend_label(raw: Option<&str>) -> String {
    match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("webgpu") => "WebGPU".to_string(),
        Some("webgl2") => "WebGL2".to_string(),
        Some(other) if !other.is_empty() => other.to_string(),
        _ => "Pending".to_string(),
    }
}

fn set_bar_percent(bar_id: &str, used: f64, budget: f64) {
    let pct = if budget > 0.0 && used.is_finite() {
        ((used / budget) * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    if let Some(el) = doc().get_element_by_id(bar_id) {
        let _ = el.set_attribute("style", &format!("width:{pct:.1}%"));
        let tone = if pct >= 90.0 {
            "high"
        } else if pct >= 70.0 {
            "mid"
        } else {
            "ok"
        };
        let _ = el.set_attribute("data-level", tone);
    }
}

fn sync_stats_drawer() {
    let init = read_window_global("__webizenNativeInit");
    let upload = read_window_global("__webizenNativeUpload");
    let frame = read_window_global("__webizenFrameStats");
    let ewm = read_window_global("__webizenEwmState");
    let stream = read_window_global("__webizenStreamStats");
    let veh = read_window_global("__webizenVehicleState");
    let note_global = read_window_global("__webizenCatchmentStreamNote");

    // 1. Graphics & Timing
    let backend = format_backend_label(
        read_js_string(&init, "selected_backend")
            .or_else(|| read_js_string(&init, "backend"))
            .as_deref(),
    );
    let tier = format_tier_label(
        read_js_string(&init, "device_tier")
            .or_else(|| read_js_string(&init, "tier"))
            .as_deref(),
    );
    let fps = read_js_f64(&frame, "fps");
    let avg_ms = read_js_f64(&frame, "avg_ms");
    let p95_ms = read_js_f64(&frame, "p95_ms");
    let dropped = read_js_u64(&frame, "dropped").unwrap_or(0);
    let total_frames = read_js_u64(&frame, "total_frames").unwrap_or(0);

    text("native-stat-backend", &backend);
    text("native-stat-tier", &tier);
    if let Some(f) = fps {
        text("native-stat-fps", &format!("{f:.1} fps ({total_frames} f)"));
        text("native-stat-fps-badge", &format!("{f:.0} FPS"));
    } else {
        text("native-stat-fps", "--");
        text("native-stat-fps-badge", "-- FPS");
    }
    match (avg_ms, p95_ms) {
        (Some(a), Some(p)) => text("native-stat-framems", &format!("{a:.1} / {p:.1} ms")),
        (Some(a), None) => text("native-stat-framems", &format!("{a:.1} ms")),
        _ => text("native-stat-framems", "--"),
    }
    text("native-stat-dropped", &format!("{dropped}"));

    let dpr = web_sys::window()
        .map(|w| w.device_pixel_ratio())
        .unwrap_or(1.0);
    let (cw, ch) = doc()
        .get_element_by_id("native-world")
        .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
        .map(|c| (c.width(), c.height()))
        .unwrap_or((0, 0));
    text("native-stat-resolution", &format!("{dpr:.2}× · {cw}×{ch}"));

    // 2. Streaming & Residency (Add / Unload)
    let phase = read_js_string(&stream, "phase")
        .or_else(|| read_js_string(&ewm, "phase"))
        .or_else(|| read_js_string(&ewm, "status"))
        .unwrap_or_else(|| "first-paint".to_string());
    let resident_assets = read_js_u64(&stream, "resident_assets")
        .or_else(|| read_js_u64(&stream, "resident_count"))
        .or_else(|| read_js_u64(&upload, "resident_assets"))
        .or_else(|| read_js_u64(&upload, "asset_count"))
        .or_else(|| read_js_u64(&ewm, "resident_count"))
        .unwrap_or(0);
    let streamed_in = read_js_u64(&stream, "streamed_in")
        .or_else(|| read_js_u64(&stream, "added_count"))
        .or_else(|| read_js_u64(&stream, "loaded_count"))
        .unwrap_or(0);
    let evicted = read_js_u64(&stream, "evicted")
        .or_else(|| read_js_u64(&stream, "evicted_count"))
        .or_else(|| read_js_u64(&stream, "unloaded_count"))
        .unwrap_or(0);

    let tier_budget = read_js_prop(&init, "tier_budget");
    let res_tris = read_js_u64(&stream, "resident_triangles")
        .or_else(|| read_js_u64(&stream, "triangles"))
        .or_else(|| read_js_u64(&upload, "resident_triangles"))
        .or_else(|| read_js_u64(&upload, "triangles"))
        .unwrap_or(0);
    let max_tris = read_js_u64(&stream, "triangle_budget")
        .or_else(|| read_js_u64(&stream, "max_resident_triangles"))
        .or_else(|| read_js_u64(&tier_budget, "max_resident_triangles"))
        .unwrap_or(320_000);

    let gpu_bytes = read_js_f64(&stream, "gpu_bytes")
        .or_else(|| read_js_f64(&stream, "resident_bytes"))
        .or_else(|| read_js_f64(&upload, "gpu_bytes"))
        .or_else(|| read_js_f64(&upload, "bytes"))
        .unwrap_or(0.0);
    let max_gpu_bytes = read_js_f64(&stream, "gpu_budget_bytes")
        .or_else(|| read_js_f64(&stream, "max_gpu_memory_bytes"))
        .or_else(|| read_js_f64(&tier_budget, "max_gpu_memory_bytes"))
        .unwrap_or(192.0 * 1024.0 * 1024.0);

    let worker_obj = read_js_prop(&stream, "worker");
    let worker_active = read_js_bool(&stream, "worker_active")
        .or_else(|| read_js_bool(&worker_obj, "active"))
        .unwrap_or(false);
    let worker_inflight = read_js_u64(&stream, "worker_inflight")
        .or_else(|| read_js_u64(&worker_obj, "inflight"))
        .unwrap_or(0);
    let worker_completed = read_js_u64(&stream, "worker_completed")
        .or_else(|| read_js_u64(&worker_obj, "completed"))
        .unwrap_or(0);

    let tile_x = read_js_f64(&stream, "tile_x")
        .or_else(|| read_js_f64(&ewm, "tile_x"))
        .map(|v| v.round() as i32)
        .unwrap_or(0);
    let tile_y = read_js_f64(&stream, "tile_y")
        .or_else(|| read_js_f64(&ewm, "tile_y"))
        .map(|v| v.round() as i32)
        .unwrap_or(0);
    let zone = HUD_UI.with(|h| {
        let z = h.borrow().last_zone_text.clone();
        if z.is_empty() {
            "Forest Campsite".to_string()
        } else {
            z
        }
    });

    text("native-stat-phase", &phase);
    text("native-stat-resident", &format!("{resident_assets}"));
    text("native-stat-io", &format!("+{streamed_in} / -{evicted}"));
    text(
        "native-stat-tris",
        &format!("{}k / {}k", res_tris / 1000, max_tris / 1000),
    );
    set_bar_percent("native-stat-tris-bar", res_tris as f64, max_tris as f64);
    text(
        "native-stat-gpu",
        &format!(
            "{:.1} / {:.0} MiB",
            gpu_bytes / (1024.0 * 1024.0),
            max_gpu_bytes / (1024.0 * 1024.0)
        ),
    );
    set_bar_percent("native-stat-gpu-bar", gpu_bytes, max_gpu_bytes);
    text(
        "native-stat-worker",
        &format!(
            "{} · {} in / {} done",
            if worker_active { "active" } else { "idle" },
            worker_inflight,
            worker_completed
        ),
    );
    text("native-stat-tile", &format!("({tile_x}, {tile_y}) · {zone}"));

    // 3. Biosphere & Simulation
    let loaded_species = super::instruments::species::species_count_loaded();
    let ewm_species = read_js_usize(&ewm, "species_count")
        .or_else(|| read_js_usize(&stream, "species_count"))
        .unwrap_or(0);
    let species_count = loaded_species.max(ewm_species);
    let placements = read_js_u64(&ewm, "placements")
        .or_else(|| read_js_u64(&stream, "placements"))
        .unwrap_or(317);
    let rhizo = super::locomotion::rhizosphere_xray_active();
    let anatomy = super::locomotion::anatomy_xray_active();
    let mode_label = if is_driving_now() {
        "Drive"
    } else {
        match super::locomotion::current_mode() {
            super::locomotion::MovementMode::ObserveOrbit => "Observe",
            super::locomotion::MovementMode::WalkExplore => "Walk",
            super::locomotion::MovementMode::DriveVehicle => "Drive",
            super::locomotion::MovementMode::FlyGlide => "Fly",
        }
    };
    let veh_summary = if is_driving_now() {
        let kmh = read_js_f64(&veh, "speed_kmh")
            .or_else(|| read_js_f64(&veh, "speed_mps").map(|v| v * 3.6))
            .unwrap_or(0.0);
        let gear = read_js_string(&veh, "gear").unwrap_or_else(|| "D".to_string());
        let pitch = read_js_f64(&veh, "pitch_deg").unwrap_or(0.0);
        let roll = read_js_f64(&veh, "roll_deg").unwrap_or(0.0);
        let hitched = read_js_bool(&veh, "hitch_attached")
            .or_else(|| read_js_bool(&veh, "hitched"))
            .unwrap_or(false);
        format!(
            "{:.0} km/h · {} · {:+.1}°/{:+.1}° · {}",
            kmh.abs(),
            gear,
            pitch,
            roll,
            if hitched { "Hitched" } else { "Solo" }
        )
    } else {
        "Parked (press F)".to_string()
    };
    let ocs_text = HUD_UI.with(|h| {
        let s = h.borrow().last_ocs_text.clone();
        if s.is_empty() {
            "Local ENU".to_string()
        } else {
            s
        }
    });
    let origin_err = read_js_f64(&ewm, "floating_origin_error_m")
        .or_else(|| read_js_f64(&stream, "floating_origin_error_m"))
        .unwrap_or(0.0);

    text("native-stat-species", &format!("{species_count} / 17"));
    text("native-stat-placements", &format!("{placements}"));
    text("native-stat-rhizo", if rhizo { "Active" } else { "Off" });
    text("native-stat-anatomy", if anatomy { "Active" } else { "Off" });
    text("native-stat-mode", mode_label);
    text("native-stat-vehicle", &veh_summary);
    text("native-stat-ocs", &format!("{ocs_text} · err {origin_err:.2} m"));

    // 4. Admission & Health
    let last_note = note_global
        .as_string()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| read_js_string(&stream, "last_note"))
        .or_else(|| read_js_string(&ewm, "last_note"))
        .unwrap_or_else(|| "Ready".to_string());
    let refused = read_js_u64(&stream, "refused_count")
        .or_else(|| read_js_u64(&stream, "refused"))
        .or_else(|| read_js_u64(&ewm, "refused_count"))
        .unwrap_or(0);
    let last_err = read_js_string(&stream, "last_error")
        .or_else(|| read_js_string(&ewm, "last_error"))
        .or_else(|| read_js_string(&init, "last_error"));

    text("native-stat-note", &last_note);
    text("native-stat-refused", &format!("{refused}"));
    if let Some(el) = doc().get_element_by_id("native-stat-error") {
        if let Some(msg) = last_err {
            el.set_text_content(Some(&msg));
            let _ = el.set_attribute("data-health", "error");
        } else if refused > 0 {
            el.set_text_content(Some(&format!("Warn ({refused} refused)")));
            let _ = el.set_attribute("data-health", "warn");
        } else {
            el.set_text_content(Some("OK"));
            let _ = el.set_attribute("data-health", "ok");
        }
    }
}

fn build_diagnostics_snapshot() -> js_sys::Object {
    let snap = js_sys::Object::new();
    let set = |obj: &js_sys::Object, key: &str, val: &JsValue| {
        let _ = js_sys::Reflect::set(obj, &JsValue::from_str(key), val);
    };

    let ts = js_sys::Date::new_0().to_iso_string();
    set(&snap, "timestamp", &ts.into());

    let vp = js_sys::Object::new();
    if let Some(win) = web_sys::window() {
        let iw = win.inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
        let ih = win.inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
        set(&vp, "width", &JsValue::from_f64(iw));
        set(&vp, "height", &JsValue::from_f64(ih));
        set(&vp, "dpr", &JsValue::from_f64(win.device_pixel_ratio()));
        let nav = read_js_prop(&win.into(), "navigator");
        let ua = read_js_string(&nav, "userAgent").unwrap_or_default();
        set(&snap, "userAgent", &JsValue::from_str(&ua));
    }
    if let Some(canvas) = doc()
        .get_element_by_id("native-world")
        .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
    {
        set(&vp, "canvas_width", &JsValue::from_f64(canvas.width() as f64));
        set(&vp, "canvas_height", &JsValue::from_f64(canvas.height() as f64));
    }
    set(&snap, "viewport", &vp.into());

    let hud = js_sys::Object::new();
    set(&hud, "mode", &JsValue::from_str(super::locomotion::current_mode().as_str()));
    set(&hud, "driving", &JsValue::from_bool(is_driving_now()));
    set(&hud, "clean_view", &JsValue::from_bool(HUD_UI.with(|h| h.borrow().clean_view)));
    set(&hud, "rhizosphere_xray", &JsValue::from_bool(super::locomotion::rhizosphere_xray_active()));
    set(&hud, "anatomy_xray", &JsValue::from_bool(super::locomotion::anatomy_xray_active()));
    let active_drawer = match active_top_drawer() {
        Some(TopDrawer::Tour) => "tour",
        Some(TopDrawer::DashPhone) => "dash-phone",
        Some(TopDrawer::FieldGuide) => "field-guide",
        Some(TopDrawer::Stats) => "stats",
        Some(TopDrawer::Debug) => "debug",
        Some(TopDrawer::WorldPanel) => "world-panel",
        None => "none",
    };
    set(&hud, "active_drawer", &JsValue::from_str(active_drawer));
    set(&snap, "hud", &hud.into());

    for (field, global_key) in [
        ("nativeInit", "__webizenNativeInit"),
        ("nativeUpload", "__webizenNativeUpload"),
        ("frameStats", "__webizenFrameStats"),
        ("ewmState", "__webizenEwmState"),
        ("streamStats", "__webizenStreamStats"),
        ("vehicleState", "__webizenVehicleState"),
        ("catchmentStreamNote", "__webizenCatchmentStreamNote"),
        ("nativeWorld", "__webizenNativeWorld"),
    ] {
        let val = read_window_global(global_key);
        let null_val = JsValue::NULL;
        set(&snap, field, if val.is_undefined() { &null_val } else { &val });
    }

    snap
}

fn call_console_method(name: &str, arg: Option<&JsValue>) {
    let Some(win) = web_sys::window() else {
        return;
    };
    let console = read_js_prop(&win.into(), "console");
    let func_val = read_js_prop(&console, name);
    if let Ok(func) = func_val.dyn_into::<js_sys::Function>() {
        let _ = match arg {
            Some(a) => func.call1(&console, a),
            None => func.call0(&console),
        };
    }
}

fn log_diagnostics_to_console() -> JsValue {
    let snap = build_diagnostics_snapshot();
    let snap_js: JsValue = snap.clone().into();

    call_console_method(
        "groupCollapsed",
        Some(&JsValue::from_str("[Webizen Diagnostics]")),
    );
    call_console_method("log", Some(&snap_js));

    let table = js_sys::Object::new();
    let put_row = |section: &str, val: JsValue| {
        let _ = js_sys::Reflect::set(&table, &JsValue::from_str(section), &val);
    };
    let frame = read_window_global("__webizenFrameStats");
    let stream = read_window_global("__webizenStreamStats");
    let init = read_window_global("__webizenNativeInit");
    let ewm = read_window_global("__webizenEwmState");
    let make_row = |a: &str, b: &str| -> JsValue {
        let o = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&o, &JsValue::from_str("value"), &JsValue::from_str(a));
        let _ = js_sys::Reflect::set(&o, &JsValue::from_str("detail"), &JsValue::from_str(b));
        o.into()
    };
    put_row(
        "graphics",
        make_row(
            &format_backend_label(read_js_string(&init, "selected_backend").as_deref()),
            &format_tier_label(read_js_string(&init, "device_tier").as_deref()),
        ),
    );
    put_row(
        "frame_timing",
        make_row(
            &format!("{:.1} fps", read_js_f64(&frame, "fps").unwrap_or(0.0)),
            &format!(
                "avg {:.1}ms / p95 {:.1}ms / dropped {}",
                read_js_f64(&frame, "avg_ms").unwrap_or(0.0),
                read_js_f64(&frame, "p95_ms").unwrap_or(0.0),
                read_js_u64(&frame, "dropped").unwrap_or(0)
            ),
        ),
    );
    put_row(
        "streaming",
        make_row(
            &read_js_string(&stream, "phase")
                .or_else(|| read_js_string(&ewm, "phase"))
                .unwrap_or_else(|| "first-paint".to_string()),
            &format!(
                "resident {} (+{} / -{})",
                read_js_u64(&stream, "resident_assets").unwrap_or(0),
                read_js_u64(&stream, "streamed_in").unwrap_or(0),
                read_js_u64(&stream, "evicted").unwrap_or(0)
            ),
        ),
    );
    put_row(
        "biosphere",
        make_row(
            &format!("{} / 17 species", super::instruments::species::species_count_loaded()),
            super::locomotion::current_mode().as_str(),
        ),
    );
    call_console_method("table", Some(&table.into()));
    call_console_method("groupEnd", None);

    let summary_preview = format!(
        "Logged [Webizen Diagnostics] to console.\nBackend: {} ({}) | FPS: {:.1} | Mode: {}",
        format_backend_label(read_js_string(&init, "selected_backend").as_deref()),
        format_tier_label(read_js_string(&init, "device_tier").as_deref()),
        read_js_f64(&frame, "fps").unwrap_or(0.0),
        super::locomotion::current_mode().as_str(),
    );
    text("native-debug-output", &summary_preview);
    snap_js
}

fn stringify_snapshot_pretty() -> String {
    let snap = build_diagnostics_snapshot();
    js_sys::JSON::stringify_with_replacer_and_space(
        &snap.into(),
        &JsValue::NULL,
        &JsValue::from_f64(2.0),
    )
    .ok()
    .map(String::from)
    .unwrap_or_else(|| "{}".to_string())
}

fn copy_diagnostics_json() {
    let json_text = stringify_snapshot_pretty();
    let Some(win) = web_sys::window() else {
        return;
    };
    let nav = read_js_prop(&win.clone().into(), "navigator");
    let clip = read_js_prop(&nav, "clipboard");
    let write_fn = read_js_prop(&clip, "writeText");
    if let Ok(func) = write_fn.dyn_into::<js_sys::Function>() {
        let _ = func.call1(&clip, &JsValue::from_str(&json_text));
        if let Some(btn) = doc().get_element_by_id("native-debug-copy") {
            btn.set_text_content(Some("Copied!"));
            let reset = Closure::<dyn FnMut()>::new(move || {
                if let Some(b) = doc().get_element_by_id("native-debug-copy") {
                    b.set_text_content(Some("Copy JSON"));
                }
            });
            let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(
                reset.as_ref().unchecked_ref(),
                1800,
            );
            reset.forget();
        }
        text(
            "native-debug-output",
            &format!("Copied {} bytes of diagnostics JSON to clipboard.", json_text.len()),
        );
    } else {
        text(
            "native-debug-output",
            "Clipboard API unavailable in this browser context; use Download JSON or Log to Console.",
        );
    }
}

fn download_diagnostics_json() -> Result<(), JsValue> {
    let json_text = stringify_snapshot_pretty();
    let raw_ts = String::from(js_sys::Date::new_0().to_iso_string());
    let safe_ts = raw_ts.replace(':', "-").replace('.', "-");
    let filename = format!("webizen-diagnostics-{safe_ts}.json");

    let array = js_sys::Uint8Array::from(json_text.as_bytes());
    let parts = js_sys::Array::of1(&array);
    let options = web_sys::BlobPropertyBag::new();
    options.set_type("application/json");
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options)?;
    let href = web_sys::Url::create_object_url_with_blob(&blob)?;
    let a = doc()
        .create_element("a")?
        .dyn_into::<web_sys::HtmlAnchorElement>()?;
    a.set_href(&href);
    a.set_download(&filename);
    a.click();
    let _ = web_sys::Url::revoke_object_url(&href);
    text(
        "native-debug-output",
        &format!("Downloaded {filename} ({} bytes).", json_text.len()),
    );
    Ok(())
}

fn call_stream_hook(method_name: &str) -> JsValue {
    let hooks = read_window_global("__webizenStreamHooks");
    let func_val = read_js_prop(&hooks, method_name);
    if let Ok(func) = func_val.dyn_into::<js_sys::Function>() {
        match func.call0(&hooks) {
            Ok(res) => {
                let res_str = js_sys::JSON::stringify(&res)
                    .ok()
                    .map(String::from)
                    .unwrap_or_else(|| "ok".to_string());
                text(
                    "native-debug-output",
                    &format!("__webizenStreamHooks.{method_name}() -> {res_str}"),
                );
                if is_top_drawer_open(TopDrawer::Stats) {
                    sync_stats_drawer();
                }
                res
            }
            Err(e) => {
                let msg = e.as_string().unwrap_or_else(|| "hook error".to_string());
                text(
                    "native-debug-output",
                    &format!("__webizenStreamHooks.{method_name}() failed: {msg}"),
                );
                let out = js_sys::Object::new();
                let _ = js_sys::Reflect::set(&out, &JsValue::from_str("ok"), &JsValue::FALSE);
                let _ = js_sys::Reflect::set(&out, &JsValue::from_str("error"), &JsValue::from_str(&msg));
                out.into()
            }
        }
    } else {
        let msg = format!("window.__webizenStreamHooks.{method_name} is not registered yet.");
        text("native-debug-output", &msg);
        let out = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&out, &JsValue::from_str("available"), &JsValue::FALSE);
        let _ = js_sys::Reflect::set(&out, &JsValue::from_str("reason"), &JsValue::from_str(&msg));
        out.into()
    }
}

fn install_debug_drawer() -> Result<(), JsValue> {
    let drawer = element("native-debug-drawer", "aside")?;
    drawer.set_attribute("role", "region")?;
    drawer.set_attribute("aria-label", "Diagnostics and Debug Tools")?;
    drawer.set_attribute("hidden", "")?;
    drawer.set_text_content(None);

    let head = doc().create_element("div")?;
    head.set_class_name("hud-drawer-head");
    let h2 = doc().create_element("h2")?;
    h2.set_text_content(Some("Diagnostics & Debug"));
    head.append_child(&h2)?;

    let close_btn = button(&head, "Close")?;
    close_btn.set_id("native-debug-close");
    close_btn.set_class_name("native-pill hud-drawer-close");
    close_btn.set_attribute("aria-label", "Close diagnostics drawer (Escape)")?;
    event(close_btn.unchecked_ref(), "click", move |_| {
        set_active_top_drawer(None, true);
    })?;
    drawer.append_child(&head)?;

    let actions = doc().create_element("div")?;
    actions.set_class_name("debug-actions-grid");
    actions.set_attribute("role", "group")?;
    actions.set_attribute("aria-label", "Diagnostics actions")?;

    let log_btn = button(&actions, "Log to Console")?;
    log_btn.set_id("native-debug-log");
    log_btn.set_class_name("native-pill debug-action-btn");
    event(log_btn.unchecked_ref(), "click", move |_| {
        let _ = log_diagnostics_to_console();
    })?;

    let copy_btn = button(&actions, "Copy JSON")?;
    copy_btn.set_id("native-debug-copy");
    copy_btn.set_class_name("native-pill debug-action-btn");
    event(copy_btn.unchecked_ref(), "click", move |_| {
        copy_diagnostics_json();
    })?;

    let dl_btn = button(&actions, "Download JSON")?;
    dl_btn.set_id("native-debug-download");
    dl_btn.set_class_name("native-pill debug-action-btn");
    event(dl_btn.unchecked_ref(), "click", move |_| {
        if let Err(e) = download_diagnostics_json() {
            show_error(e);
        }
    })?;

    let tick_btn = button(&actions, "Force Stream Tick")?;
    tick_btn.set_id("native-debug-stream-tick");
    tick_btn.set_class_name("native-pill debug-action-btn");
    event(tick_btn.unchecked_ref(), "click", move |_| {
        let _ = call_stream_hook("forceTick");
    })?;

    let evict_btn = button(&actions, "Test LRU Evict")?;
    evict_btn.set_id("native-debug-evict-lru");
    evict_btn.set_class_name("native-pill debug-action-btn");
    event(evict_btn.unchecked_ref(), "click", move |_| {
        let _ = call_stream_hook("evictLru");
    })?;

    drawer.append_child(&actions)?;

    let out = doc().create_element("pre")?;
    out.set_id("native-debug-output");
    out.set_text_content(Some("window.__webizenDebug ready: snapshot(), log(), forceStreamTick(), evictLru(), toggleStats(), toggleDebug()."));
    drawer.append_child(&out)?;

    Ok(())
}

fn install_window_debug_api() -> Result<(), JsValue> {
    let Some(win) = web_sys::window() else {
        return Ok(());
    };
    let api = js_sys::Object::new();

    let attach_fn = |name: &str, closure: Closure<dyn FnMut() -> JsValue>| -> Result<(), JsValue> {
        js_sys::Reflect::set(&api, &JsValue::from_str(name), closure.as_ref().unchecked_ref())?;
        closure.forget();
        Ok(())
    };

    attach_fn(
        "snapshot",
        Closure::new(move || build_diagnostics_snapshot().into()),
    )?;
    attach_fn("log", Closure::new(move || log_diagnostics_to_console()))?;
    attach_fn(
        "forceStreamTick",
        Closure::new(move || call_stream_hook("forceTick")),
    )?;
    attach_fn(
        "evictLru",
        Closure::new(move || call_stream_hook("evictLru")),
    )?;
    attach_fn(
        "toggleStats",
        Closure::new(move || JsValue::from_bool(toggle_top_drawer(TopDrawer::Stats))),
    )?;
    attach_fn(
        "toggleDebug",
        Closure::new(move || JsValue::from_bool(toggle_top_drawer(TopDrawer::Debug))),
    )?;

    js_sys::Reflect::set(&win, &JsValue::from_str("__webizenDebug"), &api)?;
    Ok(())
}

fn bearing_deg_from_yaw(yaw_rad: f32) -> f64 {
    if !yaw_rad.is_finite() {
        return 0.0;
    }
    (-yaw_rad as f64).to_degrees().rem_euclid(360.0)
}

fn cardinal_from_bearing_deg(deg: f64) -> (&'static str, i32) {
    const DIRS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let norm = if deg.is_finite() {
        deg.rem_euclid(360.0)
    } else {
        0.0
    };
    let rounded = (norm.round() as i32).rem_euclid(360);
    let idx = (((norm + 22.5) / 45.0).floor() as usize) % 8;
    (DIRS[idx], rounded)
}

fn format_compass_heading(deg: f64) -> String {
    let (cardinal, rounded) = cardinal_from_bearing_deg(deg);
    format!("{cardinal} · {rounded:03}°")
}

fn format_corridor_zone_label(raw: Option<&str>, x: f64, z: f64) -> &'static str {
    if let Some(s) = raw {
        let lower = s.trim().to_ascii_lowercase();
        if lower.contains("community") || lower.contains("town") {
            return "Community Grounds";
        }
        if lower.contains("road") {
            return "Country Road";
        }
        if lower.contains("campsite") || lower.contains("forest") {
            return "Forest Campsite";
        }
        if lower.contains("riparian") || lower.contains("creek") {
            return "Riparian Creek";
        }
        if lower.contains("montane") || lower.contains("slope") {
            return "Montane Slope";
        }
    }
    if x >= 300.0 {
        "Community Grounds"
    } else if x >= 100.0 {
        "Country Road"
    } else if z >= 100.0 && x <= 100.0 {
        "Riparian Creek"
    } else {
        "Forest Campsite"
    }
}

fn normalize_ocs_regime_attr(regime: Option<&str>, alt_m: f64) -> &'static str {
    if let Some(r) = regime {
        let lower = r.trim().to_ascii_lowercase();
        if lower.contains("galactic") {
            return "GalacticCosmos";
        }
        if lower.contains("helio") || lower.contains("icrf") || lower.contains("solar") {
            return "HeliocentricIcrf";
        }
        if lower.contains("planet") || lower.contains("wgs84") || lower.contains("earth") {
            return "PlanetaryWgs84";
        }
        if lower.contains("local") || lower.contains("enu") {
            return "LocalEnu";
        }
    }
    if alt_m >= 1.0e12 {
        "GalacticCosmos"
    } else if alt_m >= 1.0e7 {
        "HeliocentricIcrf"
    } else if alt_m >= 1.0e4 {
        "PlanetaryWgs84"
    } else {
        "LocalEnu"
    }
}

fn format_ocs_scale_label(regime: Option<&str>, alt_m: f64) -> String {
    let frame = match normalize_ocs_regime_attr(regime, alt_m) {
        "GalacticCosmos" => "Galactic",
        "HeliocentricIcrf" => "Solar ICRF",
        "PlanetaryWgs84" => "Earth WGS84",
        _ => "Local ENU",
    };
    let alt = if alt_m.is_finite() && alt_m >= 0.0 {
        alt_m
    } else {
        0.0
    };
    let alt_text = if alt < 100.0 {
        format!("{alt:.1} m")
    } else if alt < 1_000.0 {
        format!("{alt:.0} m")
    } else if alt < 1_000_000.0 {
        format!("{:.1} km", alt / 1_000.0)
    } else if alt < 1.0e10 {
        format!("{:.2} Mm", alt / 1_000_000.0)
    } else {
        format!("{:.2} AU", alt / 1.495_978_707e11)
    };
    format!("{frame} · {alt_text}")
}

const TERRESTRIAL_COMPASS_ARIA: &str = "Heading compass, corridor zone, and OCS scale frame";
const COSMIC_COMPASS_ARIA: &str =
    "OCS v2.2.0 cosmic coordinates, HEALPix sector, and scale frame";

#[allow(clippy::too_many_arguments)]
fn resolve_compass_hud_fields(
    regime_attr: &str,
    yaw_rad: f32,
    pitch_rad: f32,
    bearing_deg: f64,
    raw_zone: Option<&str>,
    pos_x: f64,
    pos_z: f64,
    alt_m: f64,
) -> (String, String, &'static str) {
    use super::ocs_frames::{format_cosmic_compass, ScaleRegime};
    match regime_attr {
        "PlanetaryWgs84" => {
            let (heading, zone) =
                format_cosmic_compass(ScaleRegime::PlanetaryWgs84, yaw_rad, pitch_rad, alt_m);
            (heading, zone, COSMIC_COMPASS_ARIA)
        }
        "HeliocentricIcrf" => {
            let (heading, zone) =
                format_cosmic_compass(ScaleRegime::HeliocentricIcrf, yaw_rad, pitch_rad, alt_m);
            (heading, zone, COSMIC_COMPASS_ARIA)
        }
        "GalacticCosmos" => {
            let (heading, zone) =
                format_cosmic_compass(ScaleRegime::GalacticCosmos, yaw_rad, pitch_rad, alt_m);
            (heading, zone, COSMIC_COMPASS_ARIA)
        }
        _ => (
            format_compass_heading(bearing_deg),
            format_corridor_zone_label(raw_zone, pos_x, pos_z).to_string(),
            TERRESTRIAL_COMPASS_ARIA,
        ),
    }
}

fn format_surface_traction(raw: Option<&str>) -> &'static str {
    let Some(s) = raw else {
        return "Bitumen";
    };
    let lower = s.trim().to_ascii_lowercase();
    if lower.contains("gravel") {
        "Gravel"
    } else if lower.contains("grass") {
        "Grass"
    } else if lower.contains("silt") || lower.contains("creek") {
        "Silt"
    } else {
        "Bitumen"
    }
}

fn format_drive_camera_label(raw: Option<&str>) -> &'static str {
    let Some(s) = raw else {
        return "Cam: Chase";
    };
    let lower = s.trim().to_ascii_lowercase();
    if lower.contains("bonnet") || lower.contains("hood") {
        "Cam: Bonnet"
    } else if lower.contains("cockpit") || lower.contains("driver") {
        "Cam: Cockpit"
    } else {
        "Cam: Chase"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_label_strips_rdf_english_language_tags() {
        assert_eq!(clean_label("Field Studio@en"), "Field Studio");
        assert_eq!(clean_label("Cotter River@en-AU"), "Cotter River");
        assert_eq!(clean_label("Ghost Gum @en-au "), "Ghost Gum");
        assert_eq!(clean_label("Plain Label"), "Plain Label");
    }

    #[test]
    fn compass_bearing_maps_orbit_yaw_to_cardinal_directions() {
        assert_eq!(format_compass_heading(bearing_deg_from_yaw(0.0)), "N · 000°");
        assert_eq!(
            format_compass_heading(bearing_deg_from_yaw(-std::f32::consts::FRAC_PI_2)),
            "E · 090°"
        );
        assert_eq!(
            format_compass_heading(bearing_deg_from_yaw(std::f32::consts::PI)),
            "S · 180°"
        );
        assert_eq!(
            format_compass_heading(bearing_deg_from_yaw(std::f32::consts::FRAC_PI_2)),
            "W · 270°"
        );
        assert_eq!(format_compass_heading(359.8), "N · 000°");
    }

    #[test]
    fn corridor_zone_and_ocs_scale_format_cleanly() {
        assert_eq!(
            format_corridor_zone_label(Some("ForestCampsite"), 0.0, 0.0),
            "Forest Campsite"
        );
        assert_eq!(
            format_corridor_zone_label(Some("RoadCorridor"), 150.0, 50.0),
            "Country Road"
        );
        assert_eq!(
            format_corridor_zone_label(Some("TownOutskirtsCommunityGrounds"), 340.0, 56.0),
            "Community Grounds"
        );
        assert_eq!(
            format_corridor_zone_label(None, 180.0, 50.0),
            "Country Road"
        );

        assert_eq!(
            format_ocs_scale_label(Some("LocalEnu"), 1.70),
            "Local ENU · 1.7 m"
        );
        assert_eq!(
            format_ocs_scale_label(Some("PlanetaryWgs84"), 420_000.0),
            "Earth WGS84 · 420.0 km"
        );
        assert_eq!(
            format_ocs_scale_label(Some("HeliocentricIcrf"), 1.495_978_707e11),
            "Solar ICRF · 1.00 AU"
        );
    }

    #[test]
    fn vehicle_surface_and_camera_labels_normalize_variants() {
        assert_eq!(format_surface_traction(Some("BitumenRoad")), "Bitumen");
        assert_eq!(format_surface_traction(Some("GravelTrack")), "Gravel");
        assert_eq!(format_surface_traction(Some("GrassClearing")), "Grass");
        assert_eq!(format_surface_traction(Some("AlluvialSilt")), "Silt");
        assert_eq!(format_surface_traction(Some("CreekBank")), "Silt");

        assert_eq!(format_drive_camera_label(Some("ChaseFollow")), "Cam: Chase");
        assert_eq!(format_drive_camera_label(Some("BonnetHood")), "Cam: Bonnet");
        assert_eq!(
            format_drive_camera_label(Some("CockpitDriver")),
            "Cam: Cockpit"
        );
    }

    #[test]
    fn space_regimes_activate_ocs_v220_cosmic_coordinates_instead_of_cardinal_compass() {
        let (h_local, z_local, a_local) = resolve_compass_hud_fields(
            "LocalEnu",
            0.0,
            0.0,
            323.0,
            Some("ForestCampsite"),
            -22.0,
            28.0,
            4.5,
        );
        assert_eq!(h_local, "NW · 323°");
        assert_eq!(z_local, "Forest Campsite");
        assert_eq!(a_local, TERRESTRIAL_COMPASS_ARIA);

        let (h_planet, z_planet, a_planet) = resolve_compass_hud_fields(
            "PlanetaryWgs84",
            0.0,
            0.0,
            323.0,
            Some("ForestCampsite"),
            -22.0,
            28.0,
            400_000.0,
        );
        assert_eq!(h_planet, "RA 00h00m · Dec +00.0°");
        assert!(z_planet.starts_with("OCS L5 · HPX #"));
        assert!(z_planet.ends_with(" · Thermosphere"));
        assert!(!z_planet.contains("Forest Campsite"));
        assert_eq!(a_planet, COSMIC_COMPASS_ARIA);

        let (h_helio, z_helio, a_helio) = resolve_compass_hud_fields(
            "HeliocentricIcrf",
            std::f32::consts::PI,
            1.101287,
            180.0,
            None,
            0.0,
            0.0,
            12_500_000.0,
        );
        assert!(h_helio.starts_with("RA 12h"));
        assert!(h_helio.contains("Dec -63."));
        assert!(!h_helio.starts_with("S · "));
        assert!(z_helio.starts_with("OCS L7 · HPX #"));
        assert!(z_helio.ends_with(" · Sol Sector"));
        assert!(!z_helio.contains("Forest Campsite"));
        assert_eq!(a_helio, COSMIC_COMPASS_ARIA);

        let (h_gal, z_gal, a_gal) = resolve_compass_hud_fields(
            "GalacticCosmos",
            0.0,
            0.0,
            0.0,
            None,
            0.0,
            0.0,
            2.0e12,
        );
        assert!(h_gal.starts_with("Gal l "));
        assert!(h_gal.contains(" · b "));
        assert!(z_gal.starts_with("OCS L9 · HPX #"));
        assert!(z_gal.ends_with(" · Galactic"));
        assert_eq!(a_gal, COSMIC_COMPASS_ARIA);
    }
}
