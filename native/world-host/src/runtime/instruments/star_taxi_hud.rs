//! Live diegetic OCS Star Taxi cabin HUD (SPACE-08).
//!
//! Four additive panels (regime, USRI, path, Grok). Visible only while boarded
//! on `did:q42:design:ocs_star_taxi`. Live strings; not the produce PNG.
//! Does not write native HUD bar ids (`native-compass-*`, `native-veh-*`).
//! Grok is local (no network). Integrator overlays from `ui.rs` when
//! `boarded_craft` is set; HUD no-ops until then.

#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use web_sys::Element;

/// Playable cabin DID. Starman exhibit is not this craft.
pub const PLAYABLE_CRAFT_DID: &str = "did:q42:design:ocs_star_taxi";
/// Scene slug / boarding receipt value from SPACE-07.
pub const PLAYABLE_CRAFT_SLUG: &str = "ocs-star-taxi";

pub const HUD_ROOT_ID: &str = "star-taxi-hud";
pub const PANEL_REGIME_ID: &str = "star-taxi-hud-regime";
pub const PANEL_USRI_ID: &str = "star-taxi-hud-usri";
pub const PANEL_PATH_ID: &str = "star-taxi-hud-path";
pub const PANEL_COPILOT_ID: &str = "star-taxi-hud-copilot";
pub const MINIMIZE_BUTTON_ID: &str = "star-taxi-hud-minimize";
pub const SWX_DETAILS_ID: &str = "star-taxi-hud-swx";
pub const SWX_MODE_BADGE_ID: &str = "star-taxi-swx-mode";
pub const SWX_SOLAR_WIND_ID: &str = "star-taxi-swx-l1";
pub const SWX_GEOMAG_ID: &str = "star-taxi-swx-geomag";
pub const SWX_TOGGLE_BUTTON_ID: &str = "star-taxi-swx-toggle";
pub const STARS_TOGGLE_BUTTON_ID: &str = "star-taxi-stars-toggle";

pub const PANEL_IDS: [&str; 4] = [
    PANEL_REGIME_ID,
    PANEL_USRI_ID,
    PANEL_PATH_ID,
    PANEL_COPILOT_ID,
];

const LABEL_REGIME: &str = "REGIME";
const LABEL_USRI: &str = "USRI";
const LABEL_PATH: &str = "PATH";
const LABEL_GROK: &str = "GROK";
const LABEL_MINIMISE: &str = "Minimise";
const LABEL_EXPAND: &str = "Expand";

const DEFAULT_PATH_ID: &str = "camp-to-moon";
const PATH_CAMP_TO_MOON: &str = "camp-to-moon";
const PATH_CAMP_TO_SUN: &str = "camp-to-sun";
const PATH_CAMP_TO_STARMAN: &str = "camp-to-starman";

/// Host catalog USRIs (same tokens as `data/ewm/cosmos-catalog.ttl`).
const USRI_EARTH_WGS84: &str = "urn:omni:v1:physical:observable:standard:earth:wgs84";
const USRI_SUN_ICRF: &str = "urn:omni:v1:physical:observable:standard:sun:icrf";
const USRI_MOON_ICRF: &str = "urn:omni:v1:physical:observable:standard:moon:icrf";
const USRI_STARMAN: &str = "urn:omni:v1:physical:observable:standard:sol:starman-roadster";
const USRI_GALACTIC: &str = "urn:omni:v1:physical:observable:standard:cosmos:galactic";
const USRI_MARS_ICRF: &str = "urn:omni:v1:physical:observable:standard:mars:icrf";

const FRAME_CAMP: &str = "canberra-public-reference";
const FRAME_EARTH: &str = "did:q42:cosmos:earth";
const FRAME_SUN: &str = "did:q42:cosmos:sun";
const FRAME_MOON: &str = "did:q42:cosmos:moon";
const FRAME_STARMAN: &str = "did:q42:cosmos:starman-roadster";
const FRAME_MILKY_WAY: &str = "did:q42:cosmos:milky-way";
const FRAME_MARS: &str = "did:q42:cosmos:mars";

/// Fallback `ocs:copilotLine` from `poiesis/ocs-star-taxi/ontology/charted-path.n3`.
const COPILOT_CAMP_TO_MOON: &str =
    "Charted. LocalEnu camp, PlanetaryWgs84 climb, then HeliocentricIcrf to the Moon.";
const COPILOT_CAMP_TO_STARMAN: &str =
    "Starman is still out there. Climb through Earth, then rendezvous on the heliocentric ellipse.";
const COPILOT_CAMP_TO_SUN: &str =
    "Heat-tile belly toward Sol. HUD will overlay the photosphere, then the magnetics prosthetic when the field pack is on.";

const GROK_LOCAL_ENU: &str =
    "G'day. LocalEnu over the Canberra public catchment. Charted path is optional; free-fly stays yours.";
const GROK_PLANETARY: &str =
    "PlanetaryWgs84. Earth globe should be in the window. Keep climbing for heliocentric.";
const GROK_HELIOCENTRIC: &str =
    "HeliocentricIcrf. Sun is the nav frame of truth. Moon and Starman are exhibits, not the cabin.";
const GROK_GALACTIC: &str = "GalacticCosmos. Milky Way catalog is the outer frame.";

/// Live tick the integrator (ui.rs) feeds after SPACE-07 sets `boarded_craft`.
#[derive(Clone, Copy, Debug, Default)]
pub struct CabinHudInput<'a> {
    /// SPACE-07 receipt: `ocs-star-taxi` or `did:q42:design:ocs_star_taxi`.
    pub boarded_craft: Option<&'a str>,
    /// `ScaleRegime::as_str()` (`LocalEnu`, `PlanetaryWgs84`, ...).
    pub regime: &'a str,
    /// `play::resolve_active_ocs_frame` result.
    pub active_ocs_frame: &'a str,
    /// Host-catalog USRI from the resolved `OcsFrameNode`, when the caller has the tree.
    pub frame_usri: Option<&'a str>,
    /// SPACE-09 path id (`camp-to-moon`, `camp-to-sun`, `camp-to-starman`).
    pub path_id: Option<&'a str>,
    /// Live `ocs:copilotLine` from SPACE-09; fallback book is used when None.
    pub copilot_line: Option<&'a str>,
    /// Native Clean View: hide this overlay too, without touching native bar ids.
    pub chrome_hidden: bool,
}

/// Painted four-panel snapshot. Strings update on regime change with no produce rebuild.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CabinHudFrame {
    pub visible: bool,
    pub minimized: bool,
    pub regime_badge: String,
    pub usri_header: String,
    pub path_card: String,
    pub copilot_line: String,
}

impl CabinHudFrame {
    pub fn hidden() -> Self {
        Self {
            visible: false,
            minimized: false,
            regime_badge: String::new(),
            usri_header: String::new(),
            path_card: String::new(),
            copilot_line: String::new(),
        }
    }

    pub fn panel_ids() -> [&'static str; 4] {
        PANEL_IDS
    }
}

/// Local Grok line book. SPACE-09 ingests `ocs:copilotLine` here; no network.
#[derive(Clone, Debug, Default)]
pub struct CopilotBook {
    lines: BTreeMap<String, String>,
}

impl CopilotBook {
    pub fn fallback() -> Self {
        let mut book = Self::default();
        book.ingest(PATH_CAMP_TO_MOON, COPILOT_CAMP_TO_MOON);
        book.ingest(PATH_CAMP_TO_SUN, COPILOT_CAMP_TO_SUN);
        book.ingest(PATH_CAMP_TO_STARMAN, COPILOT_CAMP_TO_STARMAN);
        book
    }

    pub fn ingest(&mut self, path_id: &str, line: &str) {
        let id = normalize_path_id(path_id);
        if id.is_empty() {
            return;
        }
        self.lines.insert(id, line.trim().to_string());
    }

    pub fn line_for(&self, path_id: &str) -> Option<&str> {
        let id = normalize_path_id(path_id);
        self.lines.get(&id).map(String::as_str)
    }
}

thread_local! {
    static COPILOT: RefCell<CopilotBook> = RefCell::new(CopilotBook::fallback());
    static MINIMIZED: Cell<bool> = Cell::new(false);
    static LAST_IN_SPACE: Cell<bool> = Cell::new(false);
}

pub fn ingest_copilot_line(path_id: &str, line: &str) {
    COPILOT.with(|book| book.borrow_mut().ingest(path_id, line));
}

pub fn reset_copilot_book() {
    COPILOT.with(|book| *book.borrow_mut() = CopilotBook::fallback());
}

pub fn is_minimized() -> bool {
    MINIMIZED.with(Cell::get)
}

pub fn set_minimized(minimized: bool) {
    MINIMIZED.with(|cell| cell.set(minimized));
}

pub fn toggle_minimized() -> bool {
    let next = !is_minimized();
    set_minimized(next);
    next
}

pub fn is_playable_craft(id: &str) -> bool {
    let t = id.trim();
    t.eq_ignore_ascii_case(PLAYABLE_CRAFT_DID)
        || t.eq_ignore_ascii_case(PLAYABLE_CRAFT_SLUG)
        || crate::propulsion::CraftPropulsionSpec::default().matches_playable_id(t)
        || t.starts_with("did:q42:design:convertible_")
        || t.ends_with("-aero")
}

pub fn is_boarded(boarded_craft: Option<&str>) -> bool {
    boarded_craft
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .is_some_and(is_playable_craft)
}

/// Preferred OCS frame id, matching `play::resolve_active_ocs_frame`.
pub fn preferred_frame_id_for_regime(regime: &str) -> &'static str {
    match normalize_regime(regime) {
        "LocalEnu" => FRAME_CAMP,
        "PlanetaryWgs84" => FRAME_EARTH,
        "HeliocentricIcrf" => FRAME_SUN,
        "GalacticCosmos" => FRAME_MILKY_WAY,
        _ => FRAME_CAMP,
    }
}

/// Host-catalog USRI for a resolved frame id. Does not invent tokens.
pub fn catalog_usri_for_frame(frame_id: &str) -> Option<&'static str> {
    let id = frame_id.trim();
    let slug = id.rsplit('/').next().unwrap_or(id);
    let slug = slug.strip_prefix("did:q42:cosmos:").unwrap_or(slug);
    let slug = slug.strip_prefix("did:q42:place:").unwrap_or(slug);
    match slug {
        "canberra-public-reference" | "earth" => Some(USRI_EARTH_WGS84),
        "sun" => Some(USRI_SUN_ICRF),
        "moon" => Some(USRI_MOON_ICRF),
        "starman-roadster" => Some(USRI_STARMAN),
        "milky-way" => Some(USRI_GALACTIC),
        "mars" => Some(USRI_MARS_ICRF),
        _ => None,
    }
}

pub fn usri_header_for(regime: &str, active_ocs_frame: &str, frame_usri: Option<&str>) -> String {
    if let Some(usri) = frame_usri.map(str::trim).filter(|s| !s.is_empty()) {
        return usri.to_string();
    }
    let frame = if active_ocs_frame.trim().is_empty() {
        preferred_frame_id_for_regime(regime)
    } else {
        active_ocs_frame.trim()
    };
    catalog_usri_for_frame(frame)
        .or_else(|| catalog_usri_for_frame(preferred_frame_id_for_regime(regime)))
        .unwrap_or(USRI_EARTH_WGS84)
        .to_string()
}

pub fn compose(input: &CabinHudInput<'_>) -> CabinHudFrame {
    if input.chrome_hidden || !is_boarded(input.boarded_craft) {
        return CabinHudFrame::hidden();
    }
    let regime = normalize_regime(input.regime);
    let frame_id = if input.active_ocs_frame.trim().is_empty() {
        preferred_frame_id_for_regime(regime)
    } else {
        input.active_ocs_frame.trim()
    };
    let path_id = input
        .path_id
        .map(normalize_path_id)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_PATH_ID.to_string());
    let copilot = input
        .copilot_line
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            COPILOT.with(|book| book.borrow().line_for(&path_id).map(str::to_string))
        })
        .unwrap_or_else(|| grok_line_for_regime(regime).to_string());
    CabinHudFrame {
        visible: true,
        minimized: is_minimized(),
        regime_badge: format!("{LABEL_REGIME} {regime}"),
        usri_header: format!(
            "{LABEL_USRI} {}",
            usri_header_for(regime, frame_id, input.frame_usri)
        ),
        path_card: format!("{LABEL_PATH} {}", path_card_ascii(&path_id, regime)),
        copilot_line: format!("{LABEL_GROK} {copilot}"),
    }
}

pub fn grok_line_for_regime(regime: &str) -> &'static str {
    match normalize_regime(regime) {
        "PlanetaryWgs84" => GROK_PLANETARY,
        "HeliocentricIcrf" => GROK_HELIOCENTRIC,
        "GalacticCosmos" => GROK_GALACTIC,
        _ => GROK_LOCAL_ENU,
    }
}

pub fn path_card_ascii(path_id: &str, regime: &str) -> String {
    let dest = path_destination_label(path_id);
    let current = match normalize_regime(regime) {
        "PlanetaryWgs84" => 1usize,
        "HeliocentricIcrf" | "GalacticCosmos" => 2,
        _ => 0,
    };
    let steps = ["camp", "LEO", dest];
    let mut out = String::new();
    for (i, step) in steps.iter().enumerate() {
        if i > 0 {
            out.push_str(" -> ");
        }
        if i == current {
            out.push('[');
            out.push_str(step);
            out.push(']');
        } else {
            out.push_str(step);
        }
    }
    out
}

pub fn path_destination_label(path_id: &str) -> &'static str {
    match normalize_path_id(path_id).as_str() {
        PATH_CAMP_TO_SUN => "Sun",
        PATH_CAMP_TO_STARMAN => "Starman",
        _ => "Moon",
    }
}

pub fn ascii_labels() -> [&'static str; 6] {
    [
        LABEL_REGIME,
        LABEL_USRI,
        LABEL_PATH,
        LABEL_GROK,
        LABEL_MINIMISE,
        LABEL_EXPAND,
    ]
}

fn normalize_regime(regime: &str) -> &'static str {
    match regime.trim() {
        "LocalEnu" | "local-enu" | "local_enu" | "LOCALENU" => "LocalEnu",
        "PlanetaryWgs84" | "planetary-wgs84" | "planetary_wgs84" | "PLANETARYWGS84" => {
            "PlanetaryWgs84"
        }
        "HeliocentricIcrf" | "heliocentric-icrf" | "heliocentric_icrf" | "HELIOCENTRICICRF" => {
            "HeliocentricIcrf"
        }
        "GalacticCosmos" | "galactic-cosmos" | "galactic_cosmos" | "GALACTICCOSMOS" => {
            "GalacticCosmos"
        }
        _ => "LocalEnu",
    }
}

fn normalize_path_id(path_id: &str) -> String {
    let t = path_id.trim();
    let t = t.rsplit('/').next().unwrap_or(t);
    let t = t.strip_prefix("urn:qualia:design:ocs-star-taxi:path:").unwrap_or(t);
    let t = t.strip_prefix("path:").unwrap_or(t);
    t.to_ascii_lowercase()
}

/// Compact Space Weather telemetry projection embedded inside `#star-taxi-hud`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpaceWeatherHudCard {
    pub title: &'static str,
    pub mode_badge: String,
    pub l1_line: String,
    pub geomag_line: String,
    pub storm_active: bool,
    pub star_labels_visible: bool,
}

pub fn compose_space_weather_card() -> SpaceWeatherHudCard {
    let snap = super::space_weather_hud::current_snapshot();
    SpaceWeatherHudCard {
        title: "Heliosphere & Space Weather (Sun -> L1 -> Canberra)",
        mode_badge: snap.mode_summary(),
        l1_line: snap.l1_summary(),
        geomag_line: snap.geomag_summary(),
        storm_active: snap.aurora_australis_active(),
        star_labels_visible: super::space_weather_hud::star_labels_visible(),
    }
}

fn trademark_banned(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("tesla") || lower.contains("spacex") || lower.contains("elon")
}

/// Integrator: mount the overlay once from `ui.rs` `install_controls`.
#[cfg(target_arch = "wasm32")]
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
        let next_mode = super::space_weather_hud::toggle_mode();
        let snap = super::space_weather_hud::current_snapshot();
        let in_space = LAST_IN_SPACE.with(Cell::get);
        refresh_space_weather_dom(in_space);
        super::space_weather_hud::sync_aurora_veil(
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
        super::space_weather_hud::emit_custom_event_json(
            super::space_weather_hud::EVENT_SPACE_WEATHER_TOGGLE,
            &detail,
        );
    });
    swx_btn_el.set_onclick(Some(swx_closure.as_ref().unchecked_ref()));
    swx_closure.forget();

    let stars_btn_el: web_sys::HtmlElement = stars_toggle_btn.dyn_into()?;
    let stars_closure = Closure::<dyn FnMut()>::new(move || {
        let visible = super::space_weather_hud::toggle_star_labels();
        refresh_space_weather_dom(LAST_IN_SPACE.with(Cell::get));
        let detail = format!(r#"{{"visible":{visible}}}"#);
        super::space_weather_hud::emit_custom_event_json(
            super::space_weather_hud::EVENT_STAR_CHART_TOGGLE,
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
#[cfg(target_arch = "wasm32")]
pub fn overlay_when_boarded(input: &CabinHudInput<'_>) -> Result<(), JsValue> {
    let _ = install();
    let frame = compose(input);
    paint(&frame)
}

#[cfg(target_arch = "wasm32")]
pub fn sync(input: &CabinHudInput<'_>) -> Result<(), JsValue> {
    overlay_when_boarded(input)
}

#[cfg(target_arch = "wasm32")]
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

#[cfg(target_arch = "wasm32")]
fn friendly_usri_display(raw_usri: &str) -> &'static str {
    if raw_usri.contains("moon:icrf") {
        "Reference Body · Moon (Luna)"
    } else if raw_usri.contains("sun:icrf") {
        "Reference Body · Sun (Sol)"
    } else if raw_usri.contains("starman-roadster") {
        "Reference Body · Starman Exhibit"
    } else if raw_usri.contains("mars:icrf") {
        "Reference Body · Mars"
    } else if raw_usri.contains("cosmos:galactic") {
        "Reference Body · Milky Way"
    } else {
        "Reference Body · Earth"
    }
}

#[cfg(target_arch = "wasm32")]
fn friendly_path_display(raw_path: &str) -> String {
    let body = raw_path.strip_prefix("PATH ").unwrap_or(raw_path);
    format!(
        "Route · {}",
        body.replace("camp", "Camp")
            .replace("LEO", "Low Orbit")
            .replace(" -> ", " → ")
    )
}

#[cfg(target_arch = "wasm32")]
fn friendly_copilot_display(raw_copilot: &str) -> String {
    let body = raw_copilot.strip_prefix("GROK ").unwrap_or(raw_copilot);
    body.replace("LocalEnu", "Canberra bushland")
        .replace("PlanetaryWgs84 climb", "Earth orbital climb")
        .replace("PlanetaryWgs84", "Earth orbit")
        .replace("HeliocentricIcrf", "Solar System space")
        .replace("GalacticCosmos", "Galactic space")
}

#[cfg(target_arch = "wasm32")]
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
    let snap = super::space_weather_hud::current_snapshot();
    super::space_weather_hud::sync_aurora_veil(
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

#[cfg(target_arch = "wasm32")]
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

#[cfg(target_arch = "wasm32")]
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

#[cfg(target_arch = "wasm32")]
fn doc() -> web_sys::Document {
    web_sys::window()
        .expect("window")
        .document()
        .expect("document")
}

#[cfg(target_arch = "wasm32")]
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

#[cfg(target_arch = "wasm32")]
fn text(id: &str, value: &str) {
    if let Some(e) = doc().get_element_by_id(id) {
        e.set_text_content(Some(value));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boarded(regime: &'static str) -> CabinHudInput<'static> {
        CabinHudInput {
            boarded_craft: Some(PLAYABLE_CRAFT_SLUG),
            regime,
            active_ocs_frame: preferred_frame_id_for_regime(regime),
            frame_usri: None,
            path_id: Some(PATH_CAMP_TO_MOON),
            copilot_line: None,
            chrome_hidden: false,
        }
    }

    fn assert_ascii(s: &str) {
        assert!(s.is_ascii(), "HUD copy must be ASCII: {s:?}");
        assert!(!trademark_banned(s), "trademark leak: {s:?}");
    }

    #[test]
    fn hud_hidden_until_boarded() {
        set_minimized(false);
        reset_copilot_book();
        let foot = CabinHudInput {
            boarded_craft: None,
            regime: "LocalEnu",
            ..CabinHudInput::default()
        };
        let hidden = compose(&foot);
        assert!(!hidden.visible);
        assert!(hidden.regime_badge.is_empty());
        assert!(hidden.usri_header.is_empty());

        let roadster = CabinHudInput {
            boarded_craft: Some("did:q42:design:starman_roadster_exhibit"),
            regime: "HeliocentricIcrf",
            active_ocs_frame: FRAME_STARMAN,
            ..CabinHudInput::default()
        };
        assert!(!compose(&roadster).visible);

        let car = CabinHudInput {
            boarded_craft: Some("car"),
            regime: "LocalEnu",
            ..CabinHudInput::default()
        };
        assert!(!compose(&car).visible);
    }

    #[test]
    fn boarded_slug_or_did_shows_four_panels() {
        set_minimized(false);
        reset_copilot_book();
        let slug = compose(&boarded("LocalEnu"));
        assert!(slug.visible);
        assert!(!slug.minimized);
        assert_eq!(CabinHudFrame::panel_ids(), PANEL_IDS);
        assert!(slug.regime_badge.starts_with("REGIME "));
        assert!(slug.usri_header.starts_with("USRI "));
        assert!(slug.path_card.starts_with("PATH "));
        assert!(slug.copilot_line.starts_with("GROK "));

        let did = CabinHudInput {
            boarded_craft: Some(PLAYABLE_CRAFT_DID),
            regime: "LocalEnu",
            active_ocs_frame: FRAME_CAMP,
            ..CabinHudInput::default()
        };
        assert!(compose(&did).visible);
    }

    #[test]
    fn strings_update_on_regime_change_without_produce() {
        set_minimized(false);
        reset_copilot_book();
        let local = compose(&boarded("LocalEnu"));
        let planet = compose(&boarded("PlanetaryWgs84"));
        let helio = compose(&boarded("HeliocentricIcrf"));
        assert_ne!(local.regime_badge, planet.regime_badge);
        assert_ne!(planet.regime_badge, helio.regime_badge);
        assert_eq!(local.regime_badge, "REGIME LocalEnu");
        assert_eq!(planet.regime_badge, "REGIME PlanetaryWgs84");
        assert_eq!(helio.regime_badge, "REGIME HeliocentricIcrf");
        assert_eq!(
            local.usri_header,
            format!("USRI {USRI_EARTH_WGS84}")
        );
        assert_eq!(
            planet.usri_header,
            format!("USRI {USRI_EARTH_WGS84}")
        );
        assert_eq!(helio.usri_header, format!("USRI {USRI_SUN_ICRF}"));
        assert!(local.path_card.contains("[camp] -> LEO -> Moon"));
        assert!(planet.path_card.contains("camp -> [LEO] -> Moon"));
        assert!(helio.path_card.contains("camp -> LEO -> [Moon]"));
        assert_ne!(local.path_card, planet.path_card);
        assert_ne!(planet.path_card, helio.path_card);
    }

    #[test]
    fn usri_header_uses_resolve_active_ocs_frame_ids() {
        assert_eq!(preferred_frame_id_for_regime("LocalEnu"), FRAME_CAMP);
        assert_eq!(preferred_frame_id_for_regime("PlanetaryWgs84"), FRAME_EARTH);
        assert_eq!(
            preferred_frame_id_for_regime("HeliocentricIcrf"),
            FRAME_SUN
        );
        assert_eq!(
            preferred_frame_id_for_regime("GalacticCosmos"),
            FRAME_MILKY_WAY
        );
        assert_eq!(
            usri_header_for("HeliocentricIcrf", FRAME_SUN, None),
            USRI_SUN_ICRF
        );
        assert_eq!(
            usri_header_for("HeliocentricIcrf", FRAME_MOON, None),
            USRI_MOON_ICRF
        );
        assert_eq!(
            usri_header_for("HeliocentricIcrf", FRAME_STARMAN, None),
            USRI_STARMAN
        );
        assert_eq!(
            usri_header_for("LocalEnu", FRAME_CAMP, Some(USRI_EARTH_WGS84)),
            USRI_EARTH_WGS84
        );
        assert_eq!(catalog_usri_for_frame(FRAME_MARS), Some(USRI_MARS_ICRF));
    }

    #[test]
    fn path_card_ascii_camp_leo_moon_and_siblings() {
        assert_eq!(
            path_card_ascii(PATH_CAMP_TO_MOON, "LocalEnu"),
            "[camp] -> LEO -> Moon"
        );
        assert_eq!(
            path_card_ascii(PATH_CAMP_TO_SUN, "HeliocentricIcrf"),
            "camp -> LEO -> [Sun]"
        );
        assert_eq!(
            path_card_ascii(PATH_CAMP_TO_STARMAN, "HeliocentricIcrf"),
            "camp -> LEO -> [Starman]"
        );
        assert!(!path_card_ascii(PATH_CAMP_TO_MOON, "LocalEnu").contains('\u{2192}'));
    }

    #[test]
    fn grok_fallback_matches_charted_path_n3_and_is_local() {
        reset_copilot_book();
        let moon = compose(&boarded("LocalEnu"));
        assert!(moon.copilot_line.contains(COPILOT_CAMP_TO_MOON));
        let sun = CabinHudInput {
            path_id: Some(PATH_CAMP_TO_SUN),
            ..boarded("HeliocentricIcrf")
        };
        assert!(compose(&sun).copilot_line.contains(COPILOT_CAMP_TO_SUN));
        let starman = CabinHudInput {
            path_id: Some(PATH_CAMP_TO_STARMAN),
            ..boarded("HeliocentricIcrf")
        };
        assert!(compose(&starman)
            .copilot_line
            .contains(COPILOT_CAMP_TO_STARMAN));

        ingest_copilot_line(PATH_CAMP_TO_MOON, "Climb the catchment, then look for Luna.");
        let ingested = compose(&boarded("LocalEnu"));
        assert!(ingested
            .copilot_line
            .contains("Climb the catchment, then look for Luna."));
        reset_copilot_book();

        let free = CabinHudInput {
            path_id: None,
            copilot_line: None,
            boarded_craft: Some(PLAYABLE_CRAFT_SLUG),
            regime: "LocalEnu",
            active_ocs_frame: FRAME_CAMP,
            frame_usri: None,
            chrome_hidden: false,
        };
        // Default path is camp-to-moon so the N3 fallback still paints.
        assert!(compose(&free).copilot_line.contains("LocalEnu camp"));
    }

    #[test]
    fn grok_regime_lines_are_australian_english_and_local() {
        for line in [
            GROK_LOCAL_ENU,
            GROK_PLANETARY,
            GROK_HELIOCENTRIC,
            GROK_GALACTIC,
            COPILOT_CAMP_TO_MOON,
            COPILOT_CAMP_TO_SUN,
            COPILOT_CAMP_TO_STARMAN,
        ] {
            assert_ascii(line);
            assert!(!line.contains("http://"));
            assert!(!line.contains("https://"));
            assert!(!line.to_ascii_lowercase().contains("api"));
        }
        assert!(GROK_LOCAL_ENU.contains("G'day"));
        assert!(GROK_HELIOCENTRIC.contains("exhibits, not the cabin"));
        assert!(!GROK_HELIOCENTRIC.to_ascii_lowercase().contains("tesla"));
    }

    #[test]
    fn overlay_is_minimizable_and_does_not_fight_native_bar() {
        set_minimized(false);
        let open = compose(&boarded("LocalEnu"));
        assert!(open.visible && !open.minimized);
        set_minimized(true);
        let mini = compose(&boarded("LocalEnu"));
        assert!(mini.visible && mini.minimized);
        set_minimized(false);
        let chrome = CabinHudInput {
            chrome_hidden: true,
            ..boarded("LocalEnu")
        };
        assert!(!compose(&chrome).visible);
        for id in PANEL_IDS {
            assert!(!id.starts_with("native-compass"));
            assert!(!id.starts_with("native-veh"));
            assert!(!id.starts_with("native-explore"));
            assert!(!id.starts_with("native-mode"));
        }
        assert_eq!(HUD_ROOT_ID, "star-taxi-hud");
        assert_ne!(HUD_ROOT_ID, "native-compass-scale");
    }

    #[test]
    fn labels_are_ascii_and_craft_lock_holds() {
        for label in ascii_labels() {
            assert_ascii(label);
        }
        assert_eq!(PLAYABLE_CRAFT_DID, "did:q42:design:ocs_star_taxi");
        assert_eq!(PLAYABLE_CRAFT_SLUG, "ocs-star-taxi");
        assert!(!PLAYABLE_CRAFT_DID.to_ascii_lowercase().contains("tesla"));
        assert!(!PLAYABLE_CRAFT_SLUG.contains("roadster"));
        assert!(!is_playable_craft("did:q42:cosmos:starman-roadster"));
        assert!(!is_playable_craft("car"));
        let snapshot = compose(&boarded("HeliocentricIcrf"));
        assert_ascii(&snapshot.regime_badge);
        assert_ascii(&snapshot.usri_header);
        assert_ascii(&snapshot.path_card);
        assert_ascii(&snapshot.copilot_line);
    }

    #[test]
    fn embedded_space_weather_section_and_toggles_are_coherent() {
        super::super::space_weather_hud::set_mode(
            super::super::space_weather_hud::SpaceWeatherMode::Cycle25BenchmarkStorm,
        );
        super::super::space_weather_hud::set_star_labels_visible(true);

        let storm = compose_space_weather_card();
        assert_eq!(
            storm.title,
            "Heliosphere & Space Weather (Sun -> L1 -> Canberra)"
        );
        assert!(storm.storm_active);
        assert!(storm.star_labels_visible);
        assert!(storm.l1_line.contains("680 km/s"));
        assert!(storm.l1_line.contains("-14.8 nT"));
        assert!(storm.l1_line.contains("6.37 Re"));
        assert!(storm.geomag_line.contains("Kp 9.0 (G5)"));
        assert!(storm.geomag_line.contains("Aurora Australis ACTIVE"));

        let next_mode = super::super::space_weather_hud::toggle_mode();
        assert_eq!(
            next_mode,
            super::super::space_weather_hud::SpaceWeatherMode::QuietSolarWind
        );
        let next_stars = super::super::space_weather_hud::toggle_star_labels();
        assert!(!next_stars);

        let quiet = compose_space_weather_card();
        assert!(!quiet.storm_active);
        assert!(!quiet.star_labels_visible);
        assert!(quiet.mode_badge.contains("Quiet Kp 2.3"));
        assert!(quiet.l1_line.contains("385 km/s"));
        assert!(!trademark_banned(&quiet.geomag_line));
        assert!(!quiet
            .geomag_line
            .to_ascii_lowercase()
            .contains(&format!("{}eign", "sover")));

        assert_eq!(SWX_DETAILS_ID, "star-taxi-hud-swx");
        assert_eq!(SWX_TOGGLE_BUTTON_ID, "star-taxi-swx-toggle");
        assert_eq!(STARS_TOGGLE_BUTTON_ID, "star-taxi-stars-toggle");

        super::super::space_weather_hud::set_mode(
            super::super::space_weather_hud::SpaceWeatherMode::Cycle25BenchmarkStorm,
        );
        super::super::space_weather_hud::set_star_labels_visible(true);
    }
}
