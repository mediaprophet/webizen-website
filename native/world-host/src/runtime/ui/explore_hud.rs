//! Explore dock, Places & Regions tour drawer, time-of-day bar, and soundscape toggle.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::drawers::{
    navigate_world_zone, set_active_top_drawer, set_atlas_drawer_open, toggle_atlas_drawer,
    toggle_top_drawer,
};
use super::events_sky::{apply_time_of_day, emit_custom_event};
use super::field_guide_drawer::install_field_guide_drawer;
use super::help_hud::toggle_help_modal;
use super::state::{button, clean_label, set_clean_view, TopDrawer, HUD_UI};
use super::tour_controls::{apply_tour_stop, navigate_manifold_href, sync_construct_manifold_pills};

pub(super) fn install_explore_hud(state: &Shared) -> Result<(), JsValue> {
    use super::super::instruments::species::{
        discovery_badge_text, is_audio_opt_in_granted, set_bush_soundscape, TimeOfDayPreset,
        ECOLOGICAL_TOUR_STOPS,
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

    super::epistemic_hud::install_epistemic_hud(&dock, state)?;

    let tour_drawer = element("native-tour-drawer", "nav")?;
    tour_drawer.set_attribute(
        "aria-label",
        "World regions, guided stops, and time of day lighting",
    )?;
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
            "Bushland clearing · Solar camper · Living biosphere",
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
            "Earth globe · Moon · Sun · Orbital Roadster",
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
        "Cotter Campground (-35.3250°, 148.9516°) — Oct–Dec: Grey/orange dome tent pitched beside the Cotter BBQ shelter — before acquiring the vintage fold-out camper trailer in January.",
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
        sub_el.set_text_content(Some(
            "history.civics.au · Lhotsky, McFarlane & Snowy River (Native Q42/HMC)",
        ));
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
        btn.set_attribute("aria-label", &format!("Go to {clean_title} ({clean_zone})"))?;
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
        super::super::anvil_output_guard::set_audio_worklet_muted(!enabled);
        let worklet_receipt = serde_json::to_value(
            super::super::anvil_output_guard::audio_worklet_receipt(),
        )
        .unwrap_or(Value::Null);
        if let Some(btn) = doc().get_element_by_id("native-sound-toggle") {
            btn.set_text_content(Some(if enabled { "Sound: On" } else { "Sound" }));
            let _ = btn.set_attribute("aria-pressed", if enabled { "true" } else { "false" });
        }
        s.borrow_mut().receipt["audio_soundscape"] = json!({
            "enabled": enabled,
            "muted": !enabled,
            "reduced_motion": reduced,
            "audio_worklet": worklet_receipt,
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

    install_field_guide_drawer(state, &fg_toggle)?;
    Ok(())
}
