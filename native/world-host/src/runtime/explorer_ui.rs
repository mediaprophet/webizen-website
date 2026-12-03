//! Native Rust/WASM Explorer Character Creator, Active Focus Switch (`Character` <-> `Car`),
//! Community Grounds Establishment Tracker, and Bush Time-of-Day Controller.
//!
//! All domain rules, defaults, options, milestones, and time-of-day ecology notes are authored
//! in VibeScript (`/world/explorer-character.vibe`) and evaluated natively via `PoetSnapshot`
//! (`crate::policy::evaluate`). Zero authored JavaScript.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

#![cfg(target_arch = "wasm32")]

use super::*;
use super::instruments::civics_kit_hud::{self, TimeViewport};
use std::collections::BTreeSet;

const VIBE_URL: &str = "/world/explorer-character.vibe";
const PROFILE_STORAGE_KEY: &str = "webizen.character-profile.v1";
const CG_STORAGE_KEY: &str = "webizen.community-grounds-progress.v1";
const SHARED_CONSTRUCT_RULES: &str =
    "OCS v2.2.0 Cosmic Coordinates · 30 cm world-grid-suite.q42 · Q42VOL v4";

#[derive(Clone, Debug)]
struct ExplorerUiState {
    vibe_source: String,
    sex: String,
    name: String,
    role: String,
    height_scale: f64,
    field_kit: String,
    roles: Vec<String>,
    kits: Vec<String>,
    milestones: Vec<Value>,
    time_presets: Vec<Value>,
    postures: Vec<Value>,
    nav_routes: Vec<Value>,
    construct_uri: String,
    shared_rules: String,
    manifolds: Vec<Value>,
    chart_routes: Vec<Value>,
    completed_milestones: BTreeSet<String>,
    drawer_open: bool,
    active_tab: String,
    active_time: String,
    active_zone: String,
    embed_mode: bool,
    copied_uri_feedback: bool,
    in_car: bool,
    clean_view: bool,
    show_radar: bool,
    show_tools: bool,
    show_lenses: bool,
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
            construct_uri: "qualia://construct/webizen".into(),
            shared_rules: SHARED_CONSTRUCT_RULES.into(),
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
    static UI_STATE: RefCell<ExplorerUiState> = RefCell::new(ExplorerUiState::default());
    static LAST_VEIL_OPACITY: std::cell::Cell<f64> = const { std::cell::Cell::new(-1.0) };
}

fn storage_get(key: &str) -> Option<String> {
    web_sys::window()?
        .local_storage()
        .ok()??
        .get_item(key)
        .ok()?
}

fn storage_set(key: &str, val: &str) {
    if let Some(Ok(Some(st))) = web_sys::window().map(|w| w.local_storage()) {
        let _ = st.set_item(key, val);
    }
}

fn save_profile_and_sync(state: &Shared) {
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

    // Normalize via VibeScript `PoetSnapshot` when loaded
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

    let (clean_sex, clean_name, clean_role, clean_scale, clean_kit) = if let Some(ref v) = normalized {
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

    super::ui::emit_custom_event(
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

fn save_milestones() {
    let completed: Vec<String> = UI_STATE.with(|u| {
        u.borrow().completed_milestones.iter().cloned().collect()
    });
    storage_set(CG_STORAGE_KEY, &json!({ "completed": completed }).to_string());
}

fn esc_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn default_manifolds() -> Vec<Value> {
    vec![
        json!({
            "id": "M0",
            "label": "M0 · Heliosphere & Solar System",
            "short_label": "M0 · Heliosphere",
            "href": "/native.html?ewm=1#earth-solar-orbit",
            "desc": "Solar ICRF, Earth/Moon/Sun/Starman, Space Weather .emf"
        }),
        json!({
            "id": "M1",
            "label": "M1 · Cotter Valley & Stromlo Corridor",
            "short_label": "M1 · Cotter Corridor",
            "href": "/",
            "desc": "4.2 km ACT GIS corridor, Community Grounds, Mount Stromlo Observatory Ridge, 30 cm world-grid-suite.q42"
        }),
        json!({
            "id": "M2",
            "label": "M2 · Bushland Field Studio & Space Camp",
            "short_label": "M2 · Field Studio",
            "href": "/native.html?ewm=1#field-studio",
            "desc": "600 m biosphere catchment, 30 intenteco species, OCS Star Taxi pad"
        }),
    ]
}

fn default_chart_routes() -> Vec<Value> {
    vec![
        json!({ "id": "camp-to-moon",    "label": "Moon",    "desc": "LocalEnu -> LEO -> Lunar ICRF" }),
        json!({ "id": "camp-to-mars",    "label": "Mars",    "desc": "Heliocentric Mars transfer" }),
        json!({ "id": "camp-to-jupiter", "label": "Jupiter", "desc": "Outer Jovian transfer" }),
        json!({ "id": "camp-to-saturn",  "label": "Saturn",  "desc": "Ringed system transfer" }),
        json!({ "id": "camp-to-sun",     "label": "Sun",     "desc": "Photosphere & magnetics" }),
        json!({ "id": "camp-to-starman", "label": "Starman", "desc": "Heliocentric ellipse rendezvous" }),
    ]
}

fn select_chart_route(route_id: &str) {
    super::ui::emit_custom_event(
        "webizen:select-space-path",
        &json!({ "path_id": route_id }),
    );
    let Some(win) = web_sys::window() else {
        return;
    };
    let loc = win.location();
    let path = loc.pathname().unwrap_or_default();
    if !path.ends_with("native.html")
        && !path.contains("/p/heliosphere/")
        && !path.contains("/p/field-studio/")
    {
        if let Ok(Some(ss)) = win.session_storage() {
            let _ = ss.set_item("webizen.pending-space-path.v1", route_id);
        }
        let _ = loc.assign("/native.html?ewm=1#earth-solar-orbit");
    }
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
pub(super) fn sync_atmospheric_transition_veil(altitude_m: f64) {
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

    let Ok(veil) = super::element("webizen-atmo-veil", "div") else {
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

pub(super) fn current_manifold_id() -> &'static str {
    let Some(win) = web_sys::window() else {
        return "M1";
    };
    let loc = win.location();
    let path = loc.pathname().unwrap_or_default();
    if path.contains("/p/heliosphere/") {
        "M0"
    } else if path.contains("/p/field-studio/") {
        "M2"
    } else if path.ends_with("native.html") {
        let hash = loc.hash().unwrap_or_default();
        if hash == "#earth-solar-orbit" {
            "M0"
        } else {
            "M2"
        }
    } else {
        "M1"
    }
}

fn route_zone_slug_from_pathname() -> Option<String> {
    let win = web_sys::window()?;
    let path = win.location().pathname().ok()?;
    let rest = path.strip_prefix("/p/")?;
    let mut parts = rest.split('/').filter(|s| !s.is_empty());
    let _manifold = parts.next()?;
    let zone = parts.next()?;
    Some(zone.to_string())
}

pub(super) fn refresh_epoch_chrome() {
    render_bar();
    render_drawer();
}

pub(super) fn navigate_to_manifold(href: &str) {
    let Some(win) = web_sys::window() else {
        return;
    };
    let loc = win.location();
    let path = loc.pathname().unwrap_or_default();
    if path.ends_with("native.html") && href.starts_with("/native.html") {
        if let Some((_, hash)) = href.split_once('#') {
            let target_hash = format!("#{hash}");
            let cur_hash = loc.hash().unwrap_or_default();
            if cur_hash != target_hash {
                let _ = loc.set_hash(&target_hash);
            }
            super::ui::emit_custom_event("webizen:manifold-select", &json!({ "hash": hash }));
            return;
        }
    }
    let _ = loc.assign(href);
}

pub(super) fn sync_focus_state(in_car: bool) {
    let changed = UI_STATE.with(|u| {
        let mut s = u.borrow_mut();
        if s.in_car != in_car {
            s.in_car = in_car;
            true
        } else {
            false
        }
    });
    if changed {
        render_bar();
        render_drawer();
    }
}

pub(super) fn sync_time_preset(preset_id: &str) {
    let changed = UI_STATE.with(|u| {
        let mut s = u.borrow_mut();
        if s.active_time != preset_id {
            s.active_time = preset_id.to_string();
            true
        } else {
            false
        }
    });
    if changed {
        render_bar();
        render_drawer();
    }
}

pub(super) fn sync_clean_view(active: bool) {
    let changed = UI_STATE.with(|u| {
        let mut s = u.borrow_mut();
        let prev = s.clean_view;
        s.clean_view = active;
        if active {
            s.drawer_open = false;
        }
        prev != active || active
    });
    if changed {
        render_bar();
        render_drawer();
    }
}

pub(super) fn refresh_manifolds() {
    let should_render = UI_STATE.with(|u| {
        let s = u.borrow();
        s.drawer_open && s.active_tab == "nav"
    });
    if should_render {
        render_drawer();
    }
}

pub(super) fn is_embed_mode() -> bool {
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

fn current_origin() -> String {
    web_sys::window()
        .and_then(|w| w.location().origin().ok())
        .filter(|s| !s.is_empty() && s != "null")
        .unwrap_or_else(|| "https://webizen.au".into())
}

fn manifold_route_slug(manifold_id: &str) -> &'static str {
    match manifold_id {
        "M0" => "heliosphere",
        "M2" => "field-studio",
        _ => "cotter-corridor",
    }
}

fn default_zone_for_manifold(manifold_id: &str) -> &'static str {
    match manifold_id {
        "M0" => "earth-orbit",
        "M2" => "riparian-creek",
        _ => "community-grounds",
    }
}

fn current_place_title(manifold_id: &str) -> &'static str {
    match manifold_id {
        "M0" => "M0 · Heliosphere & Solar System",
        "M2" => "M2 · Bushland Field Studio",
        _ => "M1 · Cotter Valley & Community Grounds",
    }
}

fn open_construct_href(manifold_id: &str, epoch: TimeViewport) -> String {
    match manifold_id {
        "M0" => format!("/native.html?ewm=1&epoch={}#earth-solar-orbit", epoch.as_slug()),
        "M2" => format!("/native.html?ewm=1&epoch={}#field-studio", epoch.as_slug()),
        _ => format!("/?stop=community-grounds&epoch={}", epoch.as_slug()),
    }
}

fn render_epoch_and_embed_block(
    manifold_id: &str,
    zone_slug: &str,
    copied_feedback: bool,
) -> String {
    let epoch = civics_kit_hud::current_epoch();
    let origin = current_origin();
    let route_manifold = manifold_route_slug(manifold_id);
    let zone = if zone_slug.trim().is_empty() {
        default_zone_for_manifold(manifold_id)
    } else {
        zone_slug
    };
    let place_uri = civics_kit_hud::build_place_uri(route_manifold, zone, epoch);
    let embed_iframe =
        civics_kit_hud::build_embed_iframe_html(&origin, route_manifold, zone, epoch);
    let mut epoch_btns = String::new();
    for vp in TimeViewport::ALL {
        let pressed = vp == epoch;
        epoch_btns.push_str(&format!(
            r#"<button type="button" class="wex-epoch-pill" data-epoch="{}" aria-pressed="{}" title="{}" style="flex:1 1 auto;min-width:68px;border:1px solid {};background:{};color:#f4f7f2;border-radius:8px;padding:6px 7px;font-size:11px;font-weight:600;cursor:pointer;">{}</button>"#,
            vp.as_slug(),
            if pressed { "true" } else { "false" },
            esc_html(vp.epistemic_note()),
            if pressed { "rgba(154, 232, 179, 0.85)" } else { "rgba(255, 255, 255, 0.18)" },
            if pressed { "rgba(74, 154, 102, 0.45)" } else { "rgba(255, 255, 255, 0.06)" },
            esc_html(vp.short_label()),
        ));
    }
    let copy_status = if copied_feedback {
        r#"<span style="font-size:11px;color:#9edfb3;font-weight:600;">Copied URI &amp; iframe (or select below)</span>"#
    } else {
        ""
    };
    format!(
        concat!(
            r#"<div class="wex-field" style="border:1px solid rgba(164,219,173,0.24);background:rgba(255,255,255,0.03);border-radius:10px;padding:9px 10px;">"#,
            r#"<label>5-Epoch Time Viewport</label>"#,
            r#"<div class="wex-epoch-bar" style="display:flex;flex-wrap:wrap;gap:5px;margin-bottom:6px;">{}</div>"#,
            r#"<p class="wex-note" style="margin:0 0 8px 0;"><strong>{}:</strong> {}</p>"#,
            r#"<div class="civics-uri-row" style="display:flex;flex-wrap:wrap;align-items:center;gap:6px;margin-bottom:6px;">"#,
            r#"<button type="button" data-act="copy-place-uri" style="border:1px solid rgba(154,232,179,0.55);background:rgba(74,154,102,0.34);color:#ffffff;border-radius:8px;padding:6px 10px;font-size:11.5px;font-weight:600;cursor:pointer;">Copy Place URI / dev.civics.au Embed</button>"#,
            r#"{}"#,
            r#"</div>"#,
            r#"<label for="wex-place-uri" style="margin-top:4px;">Place URI</label>"#,
            r#"<input id="wex-place-uri" type="text" readonly value="{}" style="font-size:11px;padding:5px 8px;margin-bottom:6px;">"#,
            r#"<label for="wex-place-embed">dev.civics.au Embed</label>"#,
            r#"<input id="wex-place-embed" type="text" readonly value="{}" style="font-size:11px;padding:5px 8px;">"#,
            r#"</div>"#
        ),
        epoch_btns,
        esc_html(epoch.short_label()),
        esc_html(epoch.epistemic_note()),
        copy_status,
        esc_html(&place_uri),
        esc_html(&embed_iframe),
    )
}

fn is_narrow_viewport() -> bool {
    web_sys::window()
        .and_then(|w| w.inner_width().ok())
        .and_then(|v| v.as_f64())
        .map(|w| w <= 820.0)
        .unwrap_or(false)
}

fn sync_panel_visibility_classes() {
    let (radar, tools, lenses, embed) = UI_STATE.with(|u| {
        let s = u.borrow();
        (s.show_radar, s.show_tools, s.show_lenses, s.embed_mode)
    });
    super::play::html_class(radar, "webizen-show-radar");
    super::play::html_class(!radar, "webizen-hide-radar");
    super::play::html_class(tools, "webizen-show-tools");
    super::play::html_class(!tools, "webizen-hide-tools");
    super::play::html_class(lenses, "webizen-show-lenses");
    super::play::html_class(!lenses, "webizen-hide-lenses");
    super::play::html_class(embed, "webizen-embed-mode");
}

fn render_bar() {
    let Some(bar) = doc().get_element_by_id("webizen-explorer-bar") else {
        return;
    };
    let manifold_id = current_manifold_id();
    let epoch = civics_kit_hud::current_epoch();
    let html = UI_STATE.with(|u| {
        let s = u.borrow();
        if s.embed_mode {
            let mut pills = String::new();
            for vp in TimeViewport::ALL {
                let pressed = vp == epoch;
                pills.push_str(&format!(
                    r#"<button type="button" class="wex-epoch-pill" data-epoch="{}" aria-pressed="{}" style="padding:4px 8px;font-size:11px;{};">{}</button>"#,
                    vp.as_slug(),
                    if pressed { "true" } else { "false" },
                    if pressed {
                        "background:#4fa96e;color:#08140d;border-color:rgba(154,232,179,0.9);font-weight:700"
                    } else {
                        "background:rgba(14,21,18,0.86);color:#f4f7f2"
                    },
                    esc_html(vp.embed_pill_label()),
                ));
            }
            let copy_lbl = if s.copied_uri_feedback { "Copied ✓" } else { "Copy URI" };
            let open_href = open_construct_href(manifold_id, epoch);
            return format!(
                concat!(
                    r#"<span class="wex-embed-title" style="padding:4px 10px;border-radius:999px;background:rgba(10,16,13,0.9);border:1px solid rgba(164,219,173,0.36);color:#f4f7f2;font-size:11.5px;font-weight:600;">{}</span>"#,
                    r#"<span class="wex-embed-epochs wex-epoch-bar" role="group" aria-label="Time Viewport Epochs" style="display:inline-flex;gap:3px;align-items:center;flex-wrap:wrap;">{}</span>"#,
                    r#"<button type="button" data-act="copy-place-uri">{}</button>"#,
                    r#"<a href="{}" target="_blank" rel="noopener" style="display:inline-flex;align-items:center;padding:5px 10px;border-radius:999px;background:rgba(14,21,18,0.88);border:1px solid rgba(164,219,173,0.45);color:#cfead6;font-size:11.5px;font-weight:600;text-decoration:none;">Open Construct ↗</a>"#
                ),
                esc_html(current_place_title(manifold_id)),
                pills,
                copy_lbl,
                esc_html(&open_href),
            );
        }

        let sex_lbl = if s.sex == "female" { "Female" } else { "Male" };
        let done_count = s.completed_milestones.len();
        let total_cg = s.milestones.len().max(6);
        let time_lbl = s
            .time_presets
            .iter()
            .find(|t| t["id"].as_str() == Some(s.active_time.as_str()))
            .and_then(|t| t["label"].as_str())
            .unwrap_or("Golden Hr");
        let hide_label = if s.clean_view { "Show UI" } else { "Hide UI" };
        let epoch_chip = if manifold_id == "M1" {
            format!(
                r#"<button type="button" class="wex-desktop-only" data-act="toggle-drawer" data-tab="grounds" title="Time Viewport Epoch ({})">{}</button>"#,
                esc_html(epoch.short_label()),
                esc_html(epoch.bar_chip_label()),
            )
        } else {
            String::new()
        };
        format!(
            concat!(
                r#"<span class="wex-focus-switch" role="group" aria-label="Active interactive focus">"#,
                r#"<button type="button" data-act="focus-character" aria-pressed="{}">Character</button>"#,
                r#"<button type="button" data-act="focus-car" aria-pressed="{}">Car<span class="wex-kbd-hint"> (F)</span></button>"#,
                r#"</span>"#,
                r#"<button type="button" class="wex-desktop-only" data-act="toggle-drawer" data-tab="character">{} ({})</button>"#,
                r#"<button type="button" class="wex-desktop-only" data-act="toggle-drawer" data-tab="grounds">Community Grounds ({}/{})</button>"#,
                r#"{}"#,
                r#"<button type="button" class="wex-desktop-only" data-act="toggle-drawer" data-tab="time">World: {}</button>"#,
                r#"<button type="button" class="wex-desktop-only" data-act="toggle-drawer" data-tab="nav">Manifolds</button>"#,
                r#"<button type="button" class="wex-menu-btn" data-act="toggle-menu" aria-expanded="{}">Menu</button>"#,
                r#"<button type="button" class="wex-clean-btn" data-act="toggle-clean-view" aria-pressed="{}">{}</button>"#
            ),
            if !s.in_car { "true" } else { "false" },
            if s.in_car { "true" } else { "false" },
            esc_html(&s.name),
            sex_lbl,
            done_count,
            total_cg,
            epoch_chip,
            esc_html(time_lbl),
            if s.drawer_open { "true" } else { "false" },
            if s.clean_view { "true" } else { "false" },
            hide_label,
        )
    });
    bar.set_inner_html(&html);
}

fn render_drawer() {
    let Some(drawer) = doc().get_element_by_id("webizen-explorer-drawer") else {
        return;
    };
    let is_open = UI_STATE.with(|u| u.borrow().drawer_open);
    if !is_open {
        let _ = drawer.set_attribute("hidden", "");
        return;
    }
    let _ = drawer.remove_attribute("hidden");

    let html = UI_STATE.with(|u| {
        let s = u.borrow();
        let body = match s.active_tab.as_str() {
            "character" => {
                let role_opts: String = s
                    .roles
                    .iter()
                    .map(|r| {
                        let sel = if *r == s.role { " selected" } else { "" };
                        format!(r#"<option value="{0}"{1}>{0}</option>"#, esc_html(r), sel)
                    })
                    .collect();
                let kit_opts: String = s
                    .kits
                    .iter()
                    .map(|k| {
                        let sel = if *k == s.field_kit { " selected" } else { "" };
                        format!(r#"<option value="{0}"{1}>{0}</option>"#, esc_html(k), sel)
                    })
                    .collect();
                let pct = (s.height_scale * 100.0).round() as i32;
                let mut posture_btns = String::new();
                if s.postures.is_empty() {
                    for (act, lbl) in [
                        ("stand", "Stand Ready"),
                        ("crouch", "Crouch (C)"),
                        ("sit", "Sit Down (X)"),
                        ("jump", "Jump (Space)"),
                        ("interact", "Inspect / Work (E)"),
                        ("wave", "Wave / Greet (Q)"),
                    ] {
                        posture_btns.push_str(&format!(
                            r#"<button type="button" data-posture="{}">{}</button>"#,
                            act, lbl
                        ));
                    }
                } else {
                    for p in &s.postures {
                        let act = p["action"].as_str().unwrap_or("stand");
                        let lbl = p["label"].as_str().unwrap_or(act);
                        posture_btns.push_str(&format!(
                            r#"<button type="button" data-posture="{}">{}</button>"#,
                            esc_html(act),
                            esc_html(lbl)
                        ));
                    }
                }
                format!(
                    concat!(
                        r#"<div class="wex-field"><label>Character Body / Frame (SKL1 Articulated Rig)</label>"#,
                        r#"<div class="wex-seg">"#,
                        r#"<button type="button" data-sex="male" aria-pressed="{}">Male Explorer</button>"#,
                        r#"<button type="button" data-sex="female" aria-pressed="{}">Female Explorer</button>"#,
                        r#"</div></div>"#,
                        r#"<div class="wex-field"><label for="wex-name">Character Name</label>"#,
                        r#"<input id="wex-name" type="text" maxlength="32" value="{}"></div>"#,
                        r#"<div class="wex-field"><label for="wex-role">Community Role</label>"#,
                        r#"<select id="wex-role">{}</select></div>"#,
                        r#"<div class="wex-field"><label for="wex-kit">Field Kit</label>"#,
                        r#"<select id="wex-kit">{}</select></div>"#,
                        r#"<div class="wex-field"><label for="wex-height">Build / Stature Scale: {}%</label>"#,
                        r#"<input id="wex-height" type="range" min="0.92" max="1.08" step="0.02" value="{:.2}" style="width:100%"></div>"#,
                        r#"<div class="wex-field"><label>Movement &amp; Postures</label><div class="wex-actions" style="margin-top:0;">{}</div></div>"#,
                        r#"<div class="wex-actions">"#,
                        r#"<button type="button" data-act="focus-character">Focus Character (On Foot)</button>"#,
                        r#"<button type="button" data-act="focus-car">Focus Car (Drive)</button>"#,
                        r#"<button type="button" data-act="toggle-view">1st / 3rd Person (V)</button>"#,
                        r#"<button type="button" data-act="goto-grounds">Go to Community Grounds</button>"#,
                        r#"</div>"#,
                        r#"<p class="wex-note">Powered by <code>explorer-character.vibe</code> in Rust/WASM. Controls: <strong>WASD / Arrows</strong> walk, <strong>Shift</strong> run, <strong>C</strong> crouch, <strong>X</strong> sit, <strong>Space</strong> jump, <strong>E</strong> interact, <strong>Q</strong> wave, <strong>V</strong> camera, <strong>F</strong> Car.</p>"#
                    ),
                    if s.sex == "male" { "true" } else { "false" },
                    if s.sex == "female" { "true" } else { "false" },
                    esc_html(&s.name),
                    role_opts,
                    kit_opts,
                    pct,
                    s.height_scale,
                    posture_btns,
                )
            }
            "grounds" => {
                let active_manifold = current_manifold_id();
                let epoch_embed =
                    render_epoch_and_embed_block(active_manifold, &s.active_zone, s.copied_uri_feedback);
                let mut cards = String::new();
                for m in &s.milestones {
                    let id = m["id"].as_str().unwrap_or("");
                    let title = m["title"].as_str().unwrap_or("");
                    let detail = m["detail"].as_str().unwrap_or("");
                    let done = s.completed_milestones.contains(id);
                    cards.push_str(&format!(
                        concat!(
                            r#"<div class="wex-cg-card {}"><h4>{}{}</h4><p>{}</p>"#,
                            r#"<div class="wex-cg-row">"#,
                            r#"<button type="button" data-cg-visit="{}">Visit Station</button>"#,
                            r#"<button type="button" data-cg-toggle="{}">{}</button>"#,
                            r#"</div></div>"#
                        ),
                        if done { "done" } else { "" },
                        if done { "✓ " } else { "" },
                        esc_html(title),
                        esc_html(detail),
                        esc_html(id),
                        esc_html(id),
                        if done { "Established ✓" } else { "Establish Here (Work)" },
                    ));
                }
                format!(
                    concat!(
                        r#"<div class="wex-actions" style="margin-top:0;margin-bottom:10px;">"#,
                        r#"<button type="button" data-act="goto-grounds">Go to Community Grounds</button>"#,
                        r#"<button type="button" data-act="goto-field-studio">Return to Field Studio</button>"#,
                        r#"<button type="button" data-act="inspect-kit">Inspect Kit</button>"#,
                        r#"<button type="button" data-act="open-noticeboard">Noticeboard</button>"#,
                        r#"</div>"#,
                        r#"{}"#,
                        r#"<p class="wex-note" style="margin-top:0;margin-bottom:10px;"><strong>Establishing the Community Grounds</strong> ({}/{} established) — walk or drive to each station and press <strong>E</strong> or mark it established below.</p>{}"#
                    ),
                    epoch_embed,
                    s.completed_milestones.len(),
                    s.milestones.len().max(6),
                    cards,
                )
            }
            "nav" => {
                let active_manifold = current_manifold_id();
                let epoch_embed =
                    render_epoch_and_embed_block(active_manifold, &s.active_zone, s.copied_uri_feedback);
                let sex_lbl = if s.sex == "female" { "Female" } else { "Male" };
                let manifolds = if s.manifolds.is_empty() {
                    default_manifolds()
                } else {
                    s.manifolds.clone()
                };
                let mut manifold_cards = String::new();
                for m in &manifolds {
                    let id = m["id"].as_str().unwrap_or("");
                    let label = m["label"].as_str().unwrap_or(id);
                    let href = m["href"].as_str().unwrap_or("/");
                    let desc = m["desc"].as_str().unwrap_or("");
                    let is_cur = id == active_manifold;
                    let pill_lbl = if is_cur { "Active" } else { "Launch Manifold" };
                    manifold_cards.push_str(&format!(
                        concat!(
                            r#"<button type="button" class="wex-nav-link wex-manifold-card" data-manifold-href="{}"{} aria-current="{}">"#,
                            r#"<span class="wex-manifold-card-head"><strong>{}</strong><span class="wex-manifold-pill-cta">{}</span></span>"#,
                            r#"<span>{}</span></button>"#
                        ),
                        esc_html(href),
                        if is_cur { r#" data-active="true""# } else { "" },
                        if is_cur { "page" } else { "false" },
                        esc_html(label),
                        pill_lbl,
                        esc_html(desc)
                    ));
                }
                let chart_routes = if s.chart_routes.is_empty() {
                    default_chart_routes()
                } else {
                    s.chart_routes.clone()
                };
                let mut chart_btns = String::new();
                for cr in &chart_routes {
                    let id = cr["id"].as_str().unwrap_or("");
                    let label = cr["label"].as_str().unwrap_or(id);
                    let desc = cr["desc"].as_str().unwrap_or("");
                    chart_btns.push_str(&format!(
                        r#"<button type="button" class="wex-chart-btn" data-chart-route="{}" title="{}">{}</button>"#,
                        esc_html(id),
                        esc_html(desc),
                        esc_html(label)
                    ));
                }
                chart_btns.push_str(
                    r#"<button type="button" class="wex-chart-btn wex-chart-btn-orbit" data-manifold-href="/native.html?ewm=1#earth-solar-orbit" title="Jump directly to Earth & Solar Orbit manifold">Earth Orbit</button>"#,
                );
                let mut links = String::new();
                if s.nav_routes.is_empty() {
                    for (href, label, desc) in [
                        ("/publication/reading.html", "Read the world", "Accessible text & diagrams"),
                        ("/?stop=community-grounds", "Community Grounds", "Establish the shared precinct"),
                        ("/cotter/", "Cotter drive", "Cotter Valley open-world corridor"),
                        ("/atlas/", "The ecosystem", "Species, habitat & commons atlas"),
                        ("/lab/", "Tests & benchmarks", "Live WebGPU & Q42 verification"),
                        ("/journey/", "The journey", "Overland stages & story"),
                    ] {
                        links.push_str(&format!(
                            r#"<a class="wex-nav-link" href="{}"><strong>{}</strong><span>{}</span></a>"#,
                            href, label, desc
                        ));
                    }
                } else {
                    for r in &s.nav_routes {
                        let href = r["href"].as_str().unwrap_or("/");
                        let label = r["label"].as_str().unwrap_or(href);
                        let desc = r["desc"].as_str().unwrap_or("");
                        links.push_str(&format!(
                            r#"<a class="wex-nav-link" href="{}"><strong>{}</strong><span>{}</span></a>"#,
                            esc_html(href),
                            esc_html(label),
                            esc_html(desc)
                        ));
                    }
                }
                format!(
                    concat!(
                        r#"<div class="wex-construct-header">"#,
                        r#"<div class="wex-construct-top"><code>{}</code><span class="wex-manifold-badge">{} Active</span></div>"#,
                        r#"<div class="wex-construct-explorer">Explorer: <strong>{} ({})</strong></div>"#,
                        r#"<p class="wex-construct-rules">{}</p>"#,
                        r#"</div>"#,
                        r#"<div class="wex-field"><label>Construct Manifolds</label>"#,
                        r#"<div class="wex-nav-list">{}</div></div>"#,
                        r#"{}"#,
                        r#"<div class="wex-field wex-chart-bar"><label>Solar System Quick-Chart Jump Bar</label>"#,
                        r#"<div class="wex-chart-grid">{}</div></div>"#,
                        r#"<div class="wex-field"><label>Pages &amp; Routes</label>"#,
                        r#"<div class="wex-nav-list">{}</div></div>"#,
                        r#"<div class="wex-actions" style="margin-top:12px;">"#,
                        r#"<button type="button" data-act="toggle-clean-view">Hide All UI (Clean View)</button>"#,
                        r#"<button type="button" data-act="toggle-touch">Toggle Touch Controls</button>"#,
                        r#"</div>"#
                    ),
                    esc_html(&s.construct_uri),
                    active_manifold,
                    esc_html(&s.name),
                    sex_lbl,
                    esc_html(&s.shared_rules),
                    manifold_cards,
                    epoch_embed,
                    chart_btns,
                    links
                )
            }
            _ => {
                let mut btns = String::new();
                let mut active_note = String::new();
                for t in &s.time_presets {
                    let id = t["id"].as_str().unwrap_or("");
                    let label = t["label"].as_str().unwrap_or("");
                    let hour = t["hour"].as_str().unwrap_or("");
                    let wildlife = t["wildlife"].as_str().unwrap_or("");
                    let pressed = id == s.active_time;
                    if pressed {
                        active_note = format!(
                            r#"<strong>{} ({}):</strong> {}"#,
                            esc_html(label),
                            esc_html(hour),
                            esc_html(wildlife)
                        );
                    }
                    btns.push_str(&format!(
                        r#"<button type="button" data-time="{}" aria-pressed="{}">{}<br><small style="opacity:.75;font-weight:400">{}</small></button>"#,
                        esc_html(id),
                        if pressed { "true" } else { "false" },
                        esc_html(label),
                        esc_html(hour),
                    ));
                }
                format!(
                    concat!(
                        r#"<div class="wex-field"><label>Screen Overlays (Show / Hide Boxes)</label>"#,
                        r#"<div class="wex-actions" style="margin-top:0;">"#,
                        r#"<button type="button" data-act="toggle-radar" aria-pressed="{}">Radar &amp; Speed: {}</button>"#,
                        r#"<button type="button" data-act="toggle-tools" aria-pressed="{}">Tools &amp; Sound: {}</button>"#,
                        r#"<button type="button" data-act="toggle-lenses" aria-pressed="{}">X-Ray Lenses: {}</button>"#,
                        r#"<button type="button" data-act="toggle-clean-view" aria-pressed="{}">Hide All UI</button>"#,
                        r#"</div></div>"#,
                        r#"<div class="wex-field"><label>Bush Time of Day</label>"#,
                        r#"<div class="wex-time-grid">{}</div></div>"#,
                        r#"<p class="wex-note">{}</p>"#,
                        r#"<p class="wex-note">In the Australian bush, birds appear intermittently through the day while kangaroos, wallabies, wombats &amp; platypus emerge mainly at <strong>Dawn</strong>, <strong>Golden Hour</strong>, and <strong>Dusk</strong>.</p>"#
                    ),
                    if s.show_radar { "true" } else { "false" },
                    if s.show_radar { "Shown" } else { "Hidden" },
                    if s.show_tools { "true" } else { "false" },
                    if s.show_tools { "Shown" } else { "Hidden" },
                    if s.show_lenses { "true" } else { "false" },
                    if s.show_lenses { "Shown" } else { "Hidden" },
                    if s.clean_view { "true" } else { "false" },
                    btns,
                    active_note,
                )
            }
        };

        format!(
            concat!(
                r#"<div class="wex-head"><h2>Webizen Menu</h2>"#,
                r#"<button type="button" class="wex-close" data-act="close">× Close</button></div>"#,
                r#"<div class="wex-tabs wex-tabs-4" role="tablist">"#,
                r#"<button type="button" role="tab" data-tab="character" aria-selected="{}">Character</button>"#,
                r#"<button type="button" role="tab" data-tab="grounds" aria-selected="{}">Grounds</button>"#,
                r#"<button type="button" role="tab" data-tab="time" aria-selected="{}">World</button>"#,
                r#"<button type="button" role="tab" data-tab="nav" aria-selected="{}">Manifolds</button>"#,
                r#"</div>{}"#
            ),
            if s.active_tab == "character" { "true" } else { "false" },
            if s.active_tab == "grounds" { "true" } else { "false" },
            if s.active_tab == "time" { "true" } else { "false" },
            if s.active_tab == "nav" { "true" } else { "false" },
            body,
        )
    });
    drawer.set_inner_html(&html);
}

fn dispatch_action(state: &Shared, act: &str, tab: Option<String>) {
    match act {
        "toggle-drawer" => {
            let next_tab = tab.unwrap_or_else(|| "character".into());
            UI_STATE.with(|u| {
                let mut s = u.borrow_mut();
                if s.drawer_open && s.active_tab == next_tab {
                    s.drawer_open = false;
                } else {
                    s.active_tab = next_tab;
                    s.drawer_open = true;
                }
            });
            render_bar();
            render_drawer();
        }
        "toggle-menu" => {
            UI_STATE.with(|u| {
                let mut s = u.borrow_mut();
                s.drawer_open = !s.drawer_open;
            });
            render_bar();
            render_drawer();
        }
        "close" => {
            UI_STATE.with(|u| u.borrow_mut().drawer_open = false);
            render_bar();
            render_drawer();
        }
        "toggle-clean-view" => {
            let _ = super::ui::toggle_clean_view();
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
            super::ui::emit_custom_event("webizen:drive-toggle", &json!({ "active": false }));
            sync_focus_state(false);
        }
        "focus-car" => {
            super::ui::emit_custom_event("webizen:drive-toggle", &json!({ "active": true }));
            sync_focus_state(true);
        }
        "toggle-view" => {
            super::ui::emit_custom_event(
                "webizen:character-action",
                &json!({ "action": "toggle-perspective" }),
            );
        }
        "char-interact" => {
            super::ui::emit_custom_event(
                "webizen:character-action",
                &json!({ "action": "interact" }),
            );
        }
        "char-wave" => {
            super::ui::emit_custom_event(
                "webizen:character-action",
                &json!({ "action": "wave" }),
            );
        }
        "goto-grounds" => {
            UI_STATE.with(|u| {
                u.borrow_mut().active_zone = "community-grounds".into();
            });
            super::ui::emit_custom_event(
                "webizen:tour-stop",
                &json!({ "stop": "community-grounds" }),
            );
            render_drawer();
        }
        "goto-field-studio" => {
            UI_STATE.with(|u| {
                u.borrow_mut().active_zone = "field-studio".into();
            });
            super::ui::emit_custom_event(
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

fn wire_dom_events(state: &Shared, bar: &Element, drawer: &Element) -> Result<(), JsValue> {
    let s_bar = state.clone();
    super::event(bar.unchecked_ref(), "click", move |e| {
        let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        let Ok(Some(btn)) = target.closest("button") else {
            return;
        };
        if let Ok(he) = btn.clone().dyn_into::<web_sys::HtmlElement>() {
            let _ = he.blur();
        }
        if let Some(epoch_slug) = btn.get_attribute("data-epoch") {
            if let Some(vp) = TimeViewport::from_slug(&epoch_slug) {
                UI_STATE.with(|u| u.borrow_mut().copied_uri_feedback = false);
                civics_kit_hud::set_epoch(vp);
                render_bar();
                render_drawer();
            }
            return;
        }
        if let Some(route_id) = btn.get_attribute("data-chart-route") {
            UI_STATE.with(|u| u.borrow_mut().drawer_open = false);
            render_bar();
            render_drawer();
            select_chart_route(&route_id);
            return;
        }
        if let Some(manifold_href) = btn.get_attribute("data-manifold-href") {
            UI_STATE.with(|u| u.borrow_mut().drawer_open = false);
            render_bar();
            render_drawer();
            navigate_to_manifold(&manifold_href);
            return;
        }
        if let Some(act) = btn.get_attribute("data-act") {
            dispatch_action(&s_bar, &act, btn.get_attribute("data-tab"));
        }
    })?;

    let s_drw = state.clone();
    super::event(drawer.unchecked_ref(), "click", move |e| {
        let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        if let Ok(Some(inp)) = target.closest("input[readonly]") {
            if let Ok(hi) = inp.dyn_into::<HtmlInputElement>() {
                hi.select();
            }
            return;
        }
        let Ok(Some(btn)) = target.closest("button") else {
            return;
        };
        if let Ok(he) = btn.clone().dyn_into::<web_sys::HtmlElement>() {
            let _ = he.blur();
        }
        if let Some(epoch_slug) = btn.get_attribute("data-epoch") {
            if let Some(vp) = TimeViewport::from_slug(&epoch_slug) {
                UI_STATE.with(|u| u.borrow_mut().copied_uri_feedback = false);
                civics_kit_hud::set_epoch(vp);
                render_bar();
                render_drawer();
            }
            return;
        }
        if let Some(posture_act) = btn.get_attribute("data-posture") {
            super::ui::emit_custom_event(
                "webizen:character-action",
                &json!({ "action": posture_act }),
            );
            return;
        }
        if let Some(tab) = btn.get_attribute("data-tab") {
            UI_STATE.with(|u| u.borrow_mut().active_tab = tab);
            render_drawer();
            return;
        }
        if let Some(sex) = btn.get_attribute("data-sex") {
            UI_STATE.with(|u| {
                u.borrow_mut().sex = if sex == "female" { "female".into() } else { "male".into() };
            });
            save_profile_and_sync(&s_drw);
            render_bar();
            render_drawer();
            return;
        }
        if let Some(time_id) = btn.get_attribute("data-time") {
            sync_time_preset(&time_id);
            super::ui::emit_custom_event("webizen:time-of-day-set", &json!({ "preset": time_id }));
            return;
        }
        if let Some(visit_id) = btn.get_attribute("data-cg-visit") {
            let coords = UI_STATE.with(|u| {
                u.borrow()
                    .milestones
                    .iter()
                    .find(|m| m["id"].as_str() == Some(visit_id.as_str()))
                    .map(|m| {
                        (
                            m["x"].as_f64().unwrap_or(330.0),
                            m["z"].as_f64().unwrap_or(55.1),
                            m["station"].as_str().unwrap_or("Community Grounds").to_string(),
                        )
                    })
            });
            if let Some((x, z, label)) = coords {
                super::ui::emit_custom_event(
                    "webizen:tour-stop",
                    &json!({ "x": x, "z": z, "label": label }),
                );
            }
            return;
        }
        if let Some(toggle_id) = btn.get_attribute("data-cg-toggle") {
            let (completed, total) = UI_STATE.with(|u| {
                let mut s = u.borrow_mut();
                let now_done = if s.completed_milestones.contains(&toggle_id) {
                    s.completed_milestones.remove(&toggle_id);
                    false
                } else {
                    s.completed_milestones.insert(toggle_id.clone());
                    true
                };
                (now_done, s.completed_milestones.len())
            });
            save_milestones();
            super::ui::emit_custom_event("webizen:character-action", &json!({ "action": "interact" }));
            super::ui::emit_custom_event(
                "webizen:community-grounds-milestone",
                &json!({ "id": toggle_id, "completed": completed, "total": total }),
            );
            render_bar();
            render_drawer();
            return;
        }
        if let Some(epoch_slug) = btn.get_attribute("data-epoch") {
            if let Some(vp) = TimeViewport::from_slug(&epoch_slug) {
                UI_STATE.with(|u| u.borrow_mut().copied_uri_feedback = false);
                civics_kit_hud::set_epoch(vp);
                render_bar();
                render_drawer();
            }
            return;
        }
        if let Some(route_id) = btn.get_attribute("data-chart-route") {
            UI_STATE.with(|u| u.borrow_mut().drawer_open = false);
            render_bar();
            render_drawer();
            select_chart_route(&route_id);
            return;
        }
        if let Some(manifold_href) = btn.get_attribute("data-manifold-href") {
            UI_STATE.with(|u| u.borrow_mut().drawer_open = false);
            render_bar();
            render_drawer();
            navigate_to_manifold(&manifold_href);
            return;
        }
        if let Some(act) = btn.get_attribute("data-act") {
            dispatch_action(&s_drw, &act, btn.get_attribute("data-tab"));
        }
    })?;

    let s_inp = state.clone();
    super::event(drawer.unchecked_ref(), "input", move |e| {
        let Some(el) = e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else {
            return;
        };
        let id = el.id();
        if id == "wex-name" {
            let val = el.value().trim().to_string();
            UI_STATE.with(|u| u.borrow_mut().name = if val.is_empty() { "Tim".into() } else { val });
            save_profile_and_sync(&s_inp);
            render_bar();
        } else if id == "wex-height" {
            if let Ok(v) = el.value().parse::<f64>() {
                UI_STATE.with(|u| u.borrow_mut().height_scale = v.clamp(0.92, 1.08));
                save_profile_and_sync(&s_inp);
                if let Some(lbl) = doc()
                    .query_selector(r#"label[for="wex-height"]"#)
                    .ok()
                    .flatten()
                {
                    lbl.set_text_content(Some(&format!(
                        "Build / Stature Scale: {}%",
                        (v.clamp(0.92, 1.08) * 100.0).round() as i32
                    )));
                }
            }
        }
    })?;

    let s_chg = state.clone();
    super::event(drawer.unchecked_ref(), "change", move |e| {
        let Some(el) = e.target().and_then(|t| t.dyn_into::<HtmlSelectElement>().ok()) else {
            return;
        };
        let id = el.id();
        if id == "wex-role" {
            UI_STATE.with(|u| u.borrow_mut().role = el.value());
            save_profile_and_sync(&s_chg);
        } else if id == "wex-kit" {
            UI_STATE.with(|u| u.borrow_mut().field_kit = el.value());
            save_profile_and_sync(&s_chg);
        }
    })?;

    if let Some(win) = web_sys::window() {
        super::event(win.unchecked_ref(), "message", move |e| {
            let Ok(data) = js_sys::Reflect::get(e.as_ref(), &"data".into()) else {
                return;
            };
            let parsed: Option<Value> = if let Some(raw_str) = data.as_string() {
                serde_json::from_str::<Value>(&raw_str).ok()
            } else if data.is_object() {
                js_sys::JSON::stringify(&data)
                    .ok()
                    .and_then(|s| s.as_string())
                    .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
            } else {
                None
            };
            let Some(msg) = parsed else {
                return;
            };
            if msg["type"].as_str() != Some("webizen:place-intent") {
                return;
            }
            if let Some(epoch_raw) = msg["epoch"].as_str() {
                if let Some(vp) = TimeViewport::from_slug(epoch_raw) {
                    UI_STATE.with(|u| u.borrow_mut().copied_uri_feedback = false);
                    civics_kit_hud::set_epoch(vp);
                    render_bar();
                    render_drawer();
                }
            }
            if let Some(focus_slug) = msg["focusSlug"]
                .as_str()
                .or_else(|| msg["focus_slug"].as_str())
            {
                let trimmed = focus_slug.trim();
                if !trimmed.is_empty() {
                    UI_STATE.with(|u| u.borrow_mut().active_zone = trimmed.to_string());
                    super::ui::emit_custom_event(
                        civics_kit_hud::EVENT_FOCUS_HMC_SLUG,
                        &json!({ "slug": trimmed }),
                    );
                    if trimmed == "noticeboard" || trimmed == "community-noticeboard" {
                        civics_kit_hud::open_noticeboard();
                    } else if let Some(card) = civics_kit_hud::CivicsArtefactCard::preset(trimmed) {
                        civics_kit_hud::open_inspector(card);
                    }
                    render_drawer();
                }
            }
        })?;

        super::event(win.unchecked_ref(), civics_kit_hud::EVENT_EPOCH_SELECT, move |e| {
            if let Ok(detail) = js_sys::Reflect::get(e.as_ref(), &"detail".into()) {
                if let Ok(epoch_val) = js_sys::Reflect::get(&detail, &"epoch".into()) {
                    if let Some(slug) = epoch_val.as_string() {
                        if let Some(vp) = TimeViewport::from_slug(&slug) {
                            civics_kit_hud::set_epoch_silent(vp);
                        }
                    }
                }
            }
            render_bar();
            render_drawer();
        })?;
    }

    Ok(())
}

/// Async-load `/world/explorer-character.vibe`, evaluate via `PoetSnapshot`,
/// hydrate saved local preferences, and mount the native Rust/WASM HUD bar & drawer.
pub(super) fn spawn_mount(state: Shared) {
    spawn_local(async move {
        let vibe_source = match super::bytes(VIBE_URL, 128 * 1024).await {
            Ok(raw) => String::from_utf8(raw).unwrap_or_default(),
            Err(_) => String::new(),
        };

        // Evaluate VibeScript definitions inside PoetSnapshot
        let (defaults, options, milestones, presets, postures, nav_routes, construct_meta) = if !vibe_source.is_empty() {
            if let Ok(mut w) = state.try_borrow_mut() {
                let d = crate::policy::evaluate(&mut w.host, &vibe_source, "character_defaults", &[]).ok();
                let o = crate::policy::evaluate(&mut w.host, &vibe_source, "character_options", &[]).ok();
                let m = crate::policy::evaluate(&mut w.host, &vibe_source, "community_grounds_milestones", &[]).ok();
                let t = crate::policy::evaluate(&mut w.host, &vibe_source, "bush_time_presets", &[]).ok();
                let p = crate::policy::evaluate(&mut w.host, &vibe_source, "explorer_postures", &[]).ok();
                let n = crate::policy::evaluate(&mut w.host, &vibe_source, "site_nav_routes", &[]).ok();
                let c = crate::policy::evaluate(&mut w.host, &vibe_source, "construct_manifolds", &[]).ok();
                (d, o, m, t, p, n, c)
            } else {
                (None, None, None, None, None, None, None)
            }
        } else {
            (None, None, None, None, None, None, None)
        };

        let narrow = is_narrow_viewport();
        let embed = is_embed_mode();
        let canvas_default_epoch = doc()
            .get_element_by_id("native-world")
            .and_then(|el| el.get_attribute("data-default-epoch"))
            .and_then(|slug| TimeViewport::from_slug(&slug));
        let initial_epoch = web_sys::window()
            .and_then(|w| w.location().search().ok())
            .and_then(|search| civics_kit_hud::parse_query_param(&search, "epoch"))
            .and_then(|slug| TimeViewport::from_slug(&slug))
            .or(canvas_default_epoch);
        if let Some(vp) = initial_epoch {
            civics_kit_hud::set_epoch_silent(vp);
        }
        let route_zone = route_zone_slug_from_pathname();
        UI_STATE.with(|u| {
            let mut s = u.borrow_mut();
            s.vibe_source = vibe_source;
            s.embed_mode = embed;
            if let Some(z) = route_zone {
                s.active_zone = z;
            }
            // On mobile (<= 820px) or ?embed=1, start with a clean unobstructed 3D viewport!
            // Users can opt-in any box (Radar, Tools, Lenses) from Menu -> World.
            s.show_radar = !narrow && !embed;
            s.show_tools = !narrow && !embed;
            s.show_lenses = !narrow && !embed;
            s.clean_view = super::ui::is_clean_view();
            if let Some(d) = defaults {
                if let Some(v) = d["sex"].as_str() { s.sex = v.into(); }
                if let Some(v) = d["name"].as_str() { s.name = v.into(); }
                if let Some(v) = d["role"].as_str() { s.role = v.into(); }
                if let Some(v) = d["height_scale"].as_f64() { s.height_scale = v; }
                if let Some(v) = d["field_kit"].as_str() { s.field_kit = v.into(); }
            }
            if let Some(o) = options {
                if let Some(arr) = o["roles"].as_array() {
                    let list: Vec<String> = arr.iter().filter_map(|v| v.as_str().map(String::from)).collect();
                    if !list.is_empty() { s.roles = list; }
                }
                if let Some(arr) = o["kits"].as_array() {
                    let list: Vec<String> = arr.iter().filter_map(|v| v.as_str().map(String::from)).collect();
                    if !list.is_empty() { s.kits = list; }
                }
            }
            if let Some(Value::Array(arr)) = milestones {
                s.milestones = arr;
            }
            if let Some(Value::Array(arr)) = presets {
                s.time_presets = arr;
            }
            if let Some(Value::Array(arr)) = postures {
                s.postures = arr;
            }
            if let Some(Value::Array(arr)) = nav_routes {
                s.nav_routes = arr;
            }
            if let Some(c) = construct_meta {
                if let Some(uri) = c["construct_uri"].as_str() {
                    if !uri.trim().is_empty() {
                        s.construct_uri = uri.to_string();
                    }
                }
                if let Some(rules) = c["shared_rules"].as_str() {
                    if !rules.trim().is_empty() {
                        s.shared_rules = rules.to_string();
                    }
                }
                if let Some(Value::Array(arr)) = c.get("manifolds").cloned() {
                    if !arr.is_empty() {
                        s.manifolds = arr;
                    }
                }
                if let Some(Value::Array(arr)) = c.get("chart_routes").cloned() {
                    if !arr.is_empty() {
                        s.chart_routes = arr;
                    }
                }
            }
            // Hydrate saved local profile & milestones (migrating legacy "Alex" default to "Tim")
            if let Some(raw) = storage_get(PROFILE_STORAGE_KEY) {
                if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                    if let Some(x) = v["sex"].as_str() { s.sex = x.into(); }
                    if let Some(x) = v["name"].as_str() {
                        if !x.trim().is_empty() && x != "Alex" {
                            s.name = x.into();
                        }
                    }
                    if let Some(x) = v["role"].as_str() { s.role = x.into(); }
                    if let Some(x) = v["height_scale"].as_f64().or_else(|| v["heightScale"].as_f64()) {
                        s.height_scale = x.clamp(0.92, 1.08);
                    }
                    if let Some(x) = v["field_kit"].as_str().or_else(|| v["fieldKit"].as_str()) {
                        s.field_kit = x.into();
                    }
                }
            }
            if let Some(raw) = storage_get(CG_STORAGE_KEY) {
                if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                    if let Some(arr) = v["completed"].as_array() {
                        for item in arr {
                            if let Some(id) = item.as_str() {
                                s.completed_milestones.insert(id.to_string());
                            }
                        }
                    }
                }
            }
            s.in_car = super::play::is_vehicle_active();
        });

        // Create native DOM bar & drawer (zero JS)
        let Ok(bar) = super::element("webizen-explorer-bar", "div") else { return; };
        let _ = bar.set_attribute("role", "region");
        let _ = bar.set_attribute("aria-label", "Explorer character, focus switch, Community Grounds, and bush time");
        let Ok(drawer) = super::element("webizen-explorer-drawer", "aside") else { return; };
        let _ = drawer.set_attribute("hidden", "");

        let _ = wire_dom_events(&state, &bar, &drawer);
        sync_panel_visibility_classes();
        save_profile_and_sync(&state);
        render_bar();
        if let Some(vp) = initial_epoch {
            civics_kit_hud::set_epoch(vp);
        }

        // Deep-link support: `/?stop=community-grounds`
        if let Some(win) = web_sys::window() {
            if let Ok(search) = win.location().search() {
                if search.contains("stop=community-grounds") {
                    super::ui::emit_custom_event(
                        "webizen:tour-stop",
                        &json!({ "stop": "community-grounds" }),
                    );
                }
            }
        }
    });
}
