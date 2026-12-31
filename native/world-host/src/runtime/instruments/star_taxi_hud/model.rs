//! Pure-Rust Star Taxi cabin HUD state, USRI mapping, path rendering, and Space Weather card.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{
    PANEL_IDS, PLAYABLE_CRAFT_DID, PLAYABLE_CRAFT_SLUG,
};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

pub(super) const LABEL_REGIME: &str = "REGIME";
pub(super) const LABEL_USRI: &str = "USRI";
pub(super) const LABEL_PATH: &str = "PATH";
pub(super) const LABEL_GROK: &str = "GROK";
pub(super) const LABEL_MINIMISE: &str = "Minimise";
pub(super) const LABEL_EXPAND: &str = "Expand";

pub(super) const DEFAULT_PATH_ID: &str = "camp-to-moon";
pub(super) const PATH_CAMP_TO_MOON: &str = "camp-to-moon";
pub(super) const PATH_CAMP_TO_SUN: &str = "camp-to-sun";
pub(super) const PATH_CAMP_TO_STARMAN: &str = "camp-to-starman";

/// Host catalog USRIs (same tokens as `data/ewm/cosmos-catalog.ttl`).
pub(super) const USRI_EARTH_WGS84: &str = "urn:omni:v1:physical:observable:standard:earth:wgs84";
pub(super) const USRI_SUN_ICRF: &str = "urn:omni:v1:physical:observable:standard:sun:icrf";
pub(super) const USRI_MOON_ICRF: &str = "urn:omni:v1:physical:observable:standard:moon:icrf";
pub(super) const USRI_STARMAN: &str = "urn:omni:v1:physical:observable:standard:sol:orbital-roadster-exhibit";
pub(super) const USRI_GALACTIC: &str = "urn:omni:v1:physical:observable:standard:cosmos:galactic";
pub(super) const USRI_MARS_ICRF: &str = "urn:omni:v1:physical:observable:standard:mars:icrf";

pub(super) const FRAME_CAMP: &str = "canberra-public-reference";
pub(super) const FRAME_EARTH: &str = "did:q42:cosmos:earth";
pub(super) const FRAME_SUN: &str = "did:q42:cosmos:sun";
pub(super) const FRAME_MOON: &str = "did:q42:cosmos:moon";
pub(super) const FRAME_STARMAN: &str = "did:q42:cosmos:orbital-roadster-exhibit";
pub(super) const FRAME_MILKY_WAY: &str = "did:q42:cosmos:milky-way";
pub(super) const FRAME_MARS: &str = "did:q42:cosmos:mars";

/// Fallback `ocs:copilotLine` from `poiesis/ocs-star-taxi/ontology/charted-path.n3`.
pub(super) const COPILOT_CAMP_TO_MOON: &str =
    "Charted. LocalEnu camp, PlanetaryWgs84 climb, then HeliocentricIcrf to the Moon.";
pub(super) const COPILOT_CAMP_TO_STARMAN: &str =
    "Orbital Roadster is still out there. Climb through Earth, then rendezvous on the heliocentric ellipse.";
pub(super) const COPILOT_CAMP_TO_SUN: &str =
    "Heat-tile belly toward Sol. HUD will overlay the photosphere, then the magnetics prosthetic when the field pack is on.";

pub(super) const GROK_LOCAL_ENU: &str =
    "G'day. LocalEnu over the Canberra public catchment. Charted path is optional; free-fly stays yours.";
pub(super) const GROK_PLANETARY: &str =
    "PlanetaryWgs84. Earth globe should be in the window. Keep climbing for heliocentric.";
pub(super) const GROK_HELIOCENTRIC: &str =
    "HeliocentricIcrf. Sun is the nav frame of truth. Moon and Orbital Roadster are exhibits, not the cabin.";
pub(super) const GROK_GALACTIC: &str = "GalacticCosmos. Milky Way catalog is the outer frame.";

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
        "orbital-roadster-exhibit" => Some(USRI_STARMAN),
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
        PATH_CAMP_TO_STARMAN => "Orbital Roadster",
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
    let snap = crate::runtime::instruments::space_weather_hud::current_snapshot();
    SpaceWeatherHudCard {
        title: "Heliosphere & Space Weather (Sun -> L1 -> Canberra)",
        mode_badge: snap.mode_summary(),
        l1_line: snap.l1_summary(),
        geomag_line: snap.geomag_summary(),
        storm_active: snap.aurora_australis_active(),
        star_labels_visible: crate::runtime::instruments::space_weather_hud::star_labels_visible(),
    }
}

#[cfg(test)]
pub(super) fn trademark_banned(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("tesla") || lower.contains("spacex") || lower.contains("elon")
}
