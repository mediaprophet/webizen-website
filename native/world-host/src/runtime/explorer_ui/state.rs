//! Explorer UI thread-local state, local storage sync, manifolds, and atmospheric veil.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::instruments::civics_kit_hud;
use super::super::*;
use std::collections::BTreeSet;

pub(super) const VIBE_URL: &str = "/world/explorer-character.vibe";
pub(super) const PROFILE_STORAGE_KEY: &str = "webizen.character-profile.v2";
pub(super) const CG_STORAGE_KEY: &str = "webizen.community-grounds-progress.v1";
const SHARED_SPATIAL_RULES: &str =
    "Multi-scale spatial field models · Streamed Q42, VibeScript & HMC";

#[derive(Clone, Debug)]
pub(super) struct ExplorerUiState {
    pub vibe_source: String,
    pub sex: String,
    pub name: String,
    pub role: String,
    pub height_scale: f64,
    pub field_kit: String,
    pub roles: Vec<String>,
    pub kits: Vec<String>,
    pub milestones: Vec<Value>,
    pub time_presets: Vec<Value>,
    pub postures: Vec<Value>,
    pub nav_routes: Vec<Value>,
    pub spatial_uri: String,
    pub shared_rules: String,
    pub manifolds: Vec<Value>,
    pub chart_routes: Vec<Value>,
    pub completed_milestones: BTreeSet<String>,
    pub drawer_open: bool,
    pub active_tab: String,
    pub active_time: String,
    pub active_zone: String,
    pub embed_mode: bool,
    pub copied_uri_feedback: bool,
    pub in_car: bool,
    pub clean_view: bool,
    pub show_radar: bool,
    pub show_tools: bool,
    pub show_lenses: bool,
}

impl Default for ExplorerUiState {
    fn default() -> Self {
        Self {
            vibe_source: String::new(),
            sex: "male".into(),
            name: "Tim".into(),
            role: "Community Builder".into(),
            height_scale: 1.0,
            field_kit: "Field Notebook & Survey Kit".into(),
            roles: vec![
                "Community Builder".into(),
                "Field Ecologist".into(),
                "Commons Steward".into(),
                "Overland Traveller".into(),
            ],
            kits: vec![
                "Field Notebook & Survey Kit".into(),
                "Solar & Workshop Tool Roll".into(),
                "Binoculars & Acoustic Recorder".into(),
                "Seedbank & Garden Trowel".into(),
            ],
            milestones: Vec::new(),
            time_presets: Vec::new(),
            postures: Vec::new(),
            nav_routes: Vec::new(),
            spatial_uri: "qualia://spatial/webizen".into(),
            shared_rules: SHARED_SPATIAL_RULES.into(),
            manifolds: Vec::new(),
            chart_routes: Vec::new(),
            completed_milestones: BTreeSet::new(),
            drawer_open: false,
            active_tab: "character".into(),
            active_time: "golden-hour".into(),
            active_zone: "community-grounds".into(),
            embed_mode: false,
            copied_uri_feedback: false,
            in_car: false,
            clean_view: false,
            show_radar: false,
            show_tools: false,
            show_lenses: false,
        }
    }
}

thread_local! {
    pub(super) static UI_STATE: RefCell<ExplorerUiState> = RefCell::new(ExplorerUiState::default());
    static LAST_VEIL_OPACITY: std::cell::Cell<f64> = const { std::cell::Cell::new(-1.0) };
}

pub(super) fn storage_get(key: &str) -> Option<String> {
    web_sys::window()?
        .local_storage()
        .ok()??
        .get_item(key)
        .ok()?
}

pub(super) fn storage_set(key: &str, val: &str) {
    if let Some(Ok(Some(st))) = web_sys::window().map(|w| w.local_storage()) {
        let _ = st.set_item(key, val);
    }
}

pub(super) fn save_profile_and_sync(state: &Shared) {
    let (vibe, sex, name, role, height_scale, field_kit) = UI_STATE.with(|u| {
        let s = u.borrow();
        (
            s.vibe_source.clone(),
            s.sex.clone(),
            s.name.clone(),
            s.role.clone(),
            s.height_scale,
            s.field_kit.clone(),
        )
    });

    let normalized = if !vibe.is_empty() {
        state.try_borrow_mut().ok().and_then(|mut w| {
            crate::policy::evaluate(
                &mut w.host,
                &vibe,
                "normalize_profile",
                &[
                    json!(sex),
                    json!(name),
                    json!(role),
                    json!(height_scale),
                    json!(field_kit),
                ],
            )
            .ok()
        })
    } else {
        None
    };

    let (clean_sex, clean_name, clean_role, clean_scale, clean_kit) =
        if let Some(ref v) = normalized {
            (
                v["sex"].as_str().unwrap_or(&sex).to_string(),
                v["name"].as_str().unwrap_or(&name).to_string(),
                v["role"].as_str().unwrap_or(&role).to_string(),
                v["height_scale"].as_f64().unwrap_or(height_scale),
                v["field_kit"].as_str().unwrap_or(&field_kit).to_string(),
            )
        } else {
            (sex, name, role, height_scale.clamp(0.92, 1.08), field_kit)
        };

    UI_STATE.with(|u| {
        let mut s = u.borrow_mut();
        s.sex = clean_sex.clone();
        s.name = clean_name.clone();
        s.role = clean_role.clone();
        s.height_scale = clean_scale;
        s.field_kit = clean_kit.clone();
    });

    let stored = json!({
        "sex": clean_sex,
        "name": clean_name,
        "role": clean_role,
        "height_scale": clean_scale,
        "field_kit": clean_kit,
    });
    storage_set(PROFILE_STORAGE_KEY, &stored.to_string());

    super::super::ui::emit_custom_event(
        "webizen:character-config",
        &json!({
            "sex": clean_sex,
            "name": clean_name,
            "role": clean_role,
            "height_scale": clean_scale,
            "field_kit": clean_kit,
        }),
    );
}

pub(super) fn save_milestones() {
    let completed: Vec<String> =
        UI_STATE.with(|u| u.borrow().completed_milestones.iter().cloned().collect());
    storage_set(CG_STORAGE_KEY, &json!({ "completed": completed }).to_string());
}

pub(super) fn esc_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub(super) fn default_manifolds() -> Vec<Value> {
    vec![
        json!({
            "id": "M2",
            "label": "Field Studio & Space Camp",
            "short_label": "Field Studio & Camp",
            "href": "#field-studio",
            "desc": "Bushland riparian clearing, solar camper rig, 30 native SE Australian species, and Star Taxi pad"
        }),
        json!({
            "id": "M1",
            "label": "Cotter & Community Grounds",
            "short_label": "Community Grounds",
            "href": "#community-grounds",
            "desc": "Downstream river terrace, cooperative camp bays, solar microgrid, living water, and 5-epoch history"
        }),
        json!({
            "id": "M0",
            "label": "Earth & Solar System",
            "short_label": "Earth & Solar System",
            "href": "#earth-solar-orbit",
            "desc": "Earth globe, Moon, Sun, Mars, Jupiter, Saturn, Orbital Roadster exhibit, and space weather fields"
        }),
    ]
}

pub(super) fn default_chart_routes() -> Vec<Value> {
    vec![
        json!({ "id": "camp-to-moon",    "label": "Moon",    "desc": "Ascend from camp through low orbit to the Moon" }),
        json!({ "id": "camp-to-mars",    "label": "Mars",    "desc": "Heliocentric transfer to Mars" }),
        json!({ "id": "camp-to-jupiter", "label": "Jupiter", "desc": "Outer solar system transfer to Jupiter" }),
        json!({ "id": "camp-to-saturn",  "label": "Saturn",  "desc": "Ringed system transfer to Saturn" }),
        json!({ "id": "camp-to-sun",     "label": "Sun",     "desc": "Solar photosphere and magnetic field approach" }),
        json!({ "id": "camp-to-starman", "label": "Orbital Roadster", "desc": "Heliocentric ellipse exhibit rendezvous" }),
    ]
}

pub(super) fn select_chart_route(route_id: &str) {
    super::super::ui::emit_custom_event(
        "webizen:select-space-path",
        &json!({ "path_id": route_id }),
    );
    if let Some(win) = web_sys::window() {
        let _ = win.location().set_hash("#earth-solar-orbit");
    }
    super::super::ui::emit_custom_event(
        "webizen:manifold-select",
        &json!({ "hash": "earth-solar-orbit", "path_id": route_id }),
    );
}

fn atmospheric_veil_opacity(altitude_m: f64) -> f64 {
    if !altitude_m.is_finite() || altitude_m <= 7_500.0 || altitude_m >= 13_500.0 {
        return 0.0;
    }
    let t = if altitude_m <= 10_000.0 {
        (altitude_m - 7_500.0) / 2_500.0
    } else {
        (13_500.0 - altitude_m) / 3_500.0
    };
    let smooth = t * t * (3.0 - 2.0 * t);
    (0.72 * smooth).clamp(0.0, 0.72)
}

/// Smoothly updates the `8.5–11.5 km` (7.5–13.5 km envelope) Rayleigh atmospheric scatter
/// and upper-stratosphere horizon veil during ascent and re-entry across `10,000 m`.
pub(in super::super) fn sync_atmospheric_transition_veil(altitude_m: f64) {
    let raw = atmospheric_veil_opacity(altitude_m);
    let rounded = if raw <= 0.005 {
        0.0
    } else {
        (raw * 50.0).round() / 50.0
    };
    let prev = LAST_VEIL_OPACITY.with(|c| c.get());
    if prev >= 0.0 && (rounded - prev).abs() < 0.02 && !(rounded == 0.0 && prev > 0.0) {
        return;
    }
    if prev < 0.0 && rounded == 0.0 && doc().get_element_by_id("webizen-atmo-veil").is_none() {
        LAST_VEIL_OPACITY.with(|c| c.set(0.0));
        return;
    }
    LAST_VEIL_OPACITY.with(|c| c.set(rounded));

    let Ok(veil) = super::super::element("webizen-atmo-veil", "div") else {
        return;
    };
    let _ = veil.set_attribute("aria-hidden", "true");
    if rounded <= 0.0 {
        let _ = veil.set_attribute("hidden", "");
        let _ = veil.set_attribute("style", "opacity:0;");
    } else {
        let _ = veil.remove_attribute("hidden");
        let _ = veil.set_attribute("style", &format!("opacity:{rounded:.2};"));
    }
}

pub(in super::super) fn current_manifold_id() -> &'static str {
    let Some(win) = web_sys::window() else {
        return "M2";
    };
    let loc = win.location();
    let hash = loc.hash().unwrap_or_default();
    let h = hash.trim_start_matches('#');
    if h == "earth-solar-orbit" || h == "heliosphere" || h == "saturn" {
        return "M0";
    }
    if h == "community-grounds" || h == "skid-plant" || h == "living-water" {
        return "M1";
    }
    if !h.is_empty() {
        return "M2";
    }
    let path = loc.pathname().unwrap_or_default();
    if path.contains("/p/heliosphere/") {
        "M0"
    } else if path.contains("/p/cotter-corridor/") || path.contains("/cotter") {
        "M1"
    } else {
        "M2"
    }
}

pub(super) fn route_zone_slug_from_pathname() -> Option<String> {
    let win = web_sys::window()?;
    let path = win.location().pathname().ok()?;
    let rest = path.strip_prefix("/p/")?;
    let mut parts = rest.split('/').filter(|s| !s.is_empty());
    let _manifold = parts.next()?;
    let zone = parts.next()?;
    Some(zone.to_string())
}

pub(in super::super) fn is_embed_mode() -> bool {
    let Some(win) = web_sys::window() else {
        return false;
    };
    let Ok(search) = win.location().search() else {
        return false;
    };
    civics_kit_hud::parse_query_param(&search, "embed")
        .map(|v| {
            let trimmed = v.trim();
            trimmed == "1" || trimmed.eq_ignore_ascii_case("true")
        })
        .unwrap_or(false)
}

pub(super) fn current_origin() -> String {
    web_sys::window()
        .and_then(|w| w.location().origin().ok())
        .filter(|s| !s.is_empty() && s != "null")
        .unwrap_or_else(|| "https://webizen.au".into())
}

pub(super) fn manifold_route_slug(manifold_id: &str) -> &'static str {
    match manifold_id {
        "M0" => "heliosphere",
        "M2" => "field-studio",
        _ => "cotter-corridor",
    }
}

pub(super) fn default_zone_for_manifold(manifold_id: &str) -> &'static str {
    match manifold_id {
        "M0" => "earth-orbit",
        "M2" => "riparian-creek",
        _ => "community-grounds",
    }
}

pub(super) fn current_place_title(manifold_id: &str) -> &'static str {
    match manifold_id {
        "M0" => "Earth & Solar System",
        "M1" => "Cotter & Community Grounds",
        _ => "Field Studio & Space Camp",
    }
}

use super::super::instruments::civics_kit_hud::TimeViewport;
pub(super) fn open_construct_href(manifold_id: &str, epoch: TimeViewport) -> String {
    match manifold_id {
        "M0" => format!("/?epoch={}#earth-solar-orbit", epoch.as_slug()),
        "M1" => format!("/?epoch={}#community-grounds", epoch.as_slug()),
        _ => format!("/?epoch={}#field-studio", epoch.as_slug()),
    }
}

pub(super) fn is_narrow_viewport() -> bool {
    web_sys::window()
        .and_then(|w| w.inner_width().ok())
        .and_then(|v| v.as_f64())
        .map(|w| w <= 820.0)
        .unwrap_or(false)
}

pub(super) fn sync_panel_visibility_classes() {
    let (radar, tools, lenses, embed) = UI_STATE.with(|u| {
        let s = u.borrow();
        (s.show_radar, s.show_tools, s.show_lenses, s.embed_mode)
    });
    super::super::play::html_class(radar, "webizen-show-radar");
    super::super::play::html_class(!radar, "webizen-hide-radar");
    super::super::play::html_class(tools, "webizen-show-tools");
    super::super::play::html_class(!tools, "webizen-hide-tools");
    super::super::play::html_class(lenses, "webizen-show-lenses");
    super::super::play::html_class(!lenses, "webizen-hide-lenses");
    super::super::play::html_class(embed, "webizen-embed-mode");
}
