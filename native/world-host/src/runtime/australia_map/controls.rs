// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unified Earth viewport drawer installation, tilt/zoom controls, style switchers, and presets.

use super::canvas_painter::schedule_redraw;
use super::features::ensure_plenum_index_loaded;
use super::inspector_dom::{refresh_selected_card_dom, refresh_zone_list_dom};
use super::interactions::install_canvas_interactions;
use super::mercator::live_explorer_wgs84;
use super::types::{BaseMapStyle, AUS_MAP};
use crate::runtime::world_grid::open_earth_viewport::{
    install_open_earth_window_hooks, open_earth_fly_to, open_earth_set_base_style,
    open_earth_set_redraw_hook, open_earth_set_search_query, open_earth_telemetry,
};
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{Element, HtmlInputElement};

pub(in super::super) fn on_atlas_open(open: bool) {
    let show_initial_overview = AUS_MAP.with(|m| {
        let mut st = m.borrow_mut();
        st.open = open;
        if open && !st.initial_overview_shown {
            st.initial_overview_shown = true;
            true
        } else {
            false
        }
    });
    if open {
        if show_initial_overview {
            let _ = open_earth_fly_to(-35.31, 149.04, 7.4, 0.0);
        }
        ensure_plenum_index_loaded();
        refresh_zone_list_dom();
        refresh_selected_card_dom();
        schedule_redraw();
    }
}

pub(in super::super) fn install_atlas_drawer() -> Result<(), JsValue> {
    open_earth_set_redraw_hook(schedule_redraw);
    install_open_earth_window_hooks();

    let d = super::super::doc();
    let drawer = super::super::element("native-atlas-drawer", "aside")?;
    drawer.set_attribute("role", "dialog")?;
    drawer.set_attribute(
        "aria-label",
        "Open Earth WGS84/GDA2020 Unified 2D/3D Atlas and GIS Layers",
    )?;
    drawer.set_attribute("hidden", "")?;
    drawer.set_text_content(None);

    let head = d.create_element("div")?;
    head.set_class_name("atlas-head");
    let title_wrap = d.create_element("div")?;
    title_wrap.set_class_name("atlas-title-wrap");
    let title = d.create_element("h2")?;
    title.set_text_content(Some("Open Earth WGS84/GDA2020 · Unified 2D/3D GIS Atlas"));
    title_wrap.append_child(&title)?;

    let presets = d.create_element("div")?;
    presets.set_class_name("aus-preset-bar");
    for (label, lat, lon, zm, tilt) in [
        ("Globe", 0.0, 20.0, 1.2, 0.0),
        ("Australia", -27.2, 134.8, 4.35, 0.0),
        ("Canberra", -35.308, 149.06, 11.2, 0.0),
        ("Cotter 3D", crate::runtime::ocs_frames::COTTER_DATUM_LAT_DEG, crate::runtime::ocs_frames::COTTER_DATUM_LON_DEG, 16.0, 65.0),
        ("Alps 1834", -36.75, 148.10, 8.6, 25.0),
        ("Sydney", -33.868, 151.209, 12.6, 0.0),
        ("Perth", -31.952, 115.86, 12.0, 0.0),
        ("Tokyo", 35.6762, 139.6503, 11.5, 0.0),
        ("London", 51.5074, -0.1278, 11.5, 0.0),
    ] {
        let pbtn = d.create_element("button")?;
        pbtn.set_attribute("type", "button")?;
        pbtn.set_class_name("aus-preset-pill");
        pbtn.set_text_content(Some(label));
        super::super::event(pbtn.unchecked_ref(), "click", move |_| {
            let _ = open_earth_fly_to(lat, lon, zm, tilt);
        })?;
        presets.append_child(&pbtn)?;
    }
    title_wrap.append_child(&presets)?;
    head.append_child(&title_wrap)?;

    let close_btn = super::super::ui::button(&head, "✕")?;
    close_btn.set_id("native-atlas-close");
    close_btn.set_class_name("atlas-close");
    close_btn.set_attribute("aria-label", "Close Open Earth Atlas")?;
    super::super::event(close_btn.unchecked_ref(), "click", move |_| {
        super::super::ui::close_atlas_drawer_public();
    })?;
    drawer.append_child(&head)?;

    let body = d.create_element("div")?;
    body.set_class_name("aus-atlas-body");
    let sidebar = d.create_element("div")?;
    sidebar.set_class_name("aus-atlas-sidebar");

    let base_lbl = d.create_element("div")?;
    base_lbl.set_class_name("atlas-section-title");
    base_lbl.set_text_content(Some("Base Cartography"));
    sidebar.append_child(&base_lbl)?;

    let base_group = d.create_element("div")?;
    base_group.set_class_name("aus-base-switcher");
    for (id, text_lbl, style_val, active) in [
        ("aus-base-osm", "OSM Streets", BaseMapStyle::OsmStreets, true),
        ("aus-base-relief", "GIS Topo", BaseMapStyle::GisRelief, false),
        ("aus-base-sat", "Satellite", BaseMapStyle::Satellite, false),
    ] {
        let b = d.create_element("button")?;
        b.set_id(id);
        b.set_attribute("type", "button")?;
        b.set_class_name(if active { "aus-base-btn is-active" } else { "aus-base-btn" });
        b.set_text_content(Some(text_lbl));
        super::super::event(b.unchecked_ref(), "click", move |_| {
            AUS_MAP.with(|m| m.borrow_mut().base_style = style_val);
            open_earth_set_base_style(style_val.slug());
            for (bid, st_cmp) in [
                ("aus-base-osm", BaseMapStyle::OsmStreets),
                ("aus-base-relief", BaseMapStyle::GisRelief),
                ("aus-base-sat", BaseMapStyle::Satellite),
            ] {
                if let Some(el) = super::super::doc().get_element_by_id(bid) {
                    el.set_class_name(if st_cmp == style_val {
                        "aus-base-btn is-active"
                    } else {
                        "aus-base-btn"
                    });
                }
            }
            schedule_redraw();
        })?;
        base_group.append_child(&b)?;
    }
    sidebar.append_child(&base_group)?;

    let ov_lbl = d.create_element("div")?;
    ov_lbl.set_class_name("atlas-section-title");
    ov_lbl.set_text_content(Some("GIS & Semantic Layers"));
    sidebar.append_child(&ov_lbl)?;

    let layers_box = d.create_element("div")?;
    layers_box.set_class_name("aus-layers-list");
    for (key, swatch, label_txt) in [
        ("zones", "#49d6b8", "Spatial Zones & OSM Footprints"),
        ("hydro", "#2ca8ff", "Rivers & Catchment Hydrology"),
        ("corridors", "#d99cff", "Highway & Transport Corridors"),
        ("biomes", "#5cd87e", "Natural Bioregions & Ecosystems"),
        ("history", "#ef8a4b", "1834–1866 Alps & Omeo Surveys"),
        ("civics", "#ffe082", "First Nations Country & Commons"),
    ] {
        let row = d.create_element("label")?;
        row.set_class_name("aus-layer-toggle");
        let cb = d.create_element("input")?;
        cb.set_attribute("type", "checkbox")?;
        cb.set_attribute("checked", "")?;
        let key_str = key.to_string();
        super::super::event(cb.unchecked_ref(), "change", move |ev| {
            let checked = ev
                .target()
                .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
                .map(|i| i.checked())
                .unwrap_or(true);
            AUS_MAP.with(|m| {
                let mut st = m.borrow_mut();
                match key_str.as_str() {
                    "zones" => st.layer_zones = checked,
                    "hydro" => st.layer_hydro = checked,
                    "corridors" => st.layer_corridors = checked,
                    "biomes" => st.layer_biomes = checked,
                    "history" => st.layer_history = checked,
                    "civics" => st.layer_civics = checked,
                    _ => {}
                }
            });
            schedule_redraw();
        })?;
        row.append_child(&cb)?;
        let dot = d.create_element("span")?;
        dot.set_class_name("aus-layer-dot");
        dot.set_attribute("style", &format!("background:{swatch};"))?;
        row.append_child(&dot)?;
        let sp = d.create_element("span")?;
        sp.set_text_content(Some(label_txt));
        row.append_child(&sp)?;
        layers_box.append_child(&row)?;
    }
    sidebar.append_child(&layers_box)?;

    let era_row = d.create_element("div")?;
    era_row.set_class_name("aus-era-bar");
    for (era_id, era_lbl) in [
        ("all", "All Eras"),
        ("1834-1866", "1834–66"),
        ("Pre-2013", "Pre-2013"),
        ("2013-2026", "2013–26"),
        ("2027+", "2027+"),
    ] {
        let eb = d.create_element("button")?;
        eb.set_attribute("type", "button")?;
        eb.set_attribute("data-aus-era", era_id)?;
        eb.set_class_name(if era_id == "all" { "aus-era-pill is-active" } else { "aus-era-pill" });
        eb.set_text_content(Some(era_lbl));
        let eid = era_id.to_string();
        super::super::event(eb.unchecked_ref(), "click", move |_| {
            AUS_MAP.with(|m| m.borrow_mut().era_filter = eid.clone());
            if let Ok(nodes) =
                super::super::doc().query_selector_all("#native-atlas-drawer [data-aus-era]")
            {
                for idx in 0..nodes.length() {
                    if let Some(el) = nodes.get(idx).and_then(|n| n.dyn_into::<Element>().ok()) {
                        let active =
                            el.get_attribute("data-aus-era").as_deref() == Some(eid.as_str());
                        el.set_class_name(if active {
                            "aus-era-pill is-active"
                        } else {
                            "aus-era-pill"
                        });
                    }
                }
            }
            refresh_zone_list_dom();
            schedule_redraw();
        })?;
        era_row.append_child(&eb)?;
    }
    sidebar.append_child(&era_row)?;

    let search = d.create_element("input")?;
    search.set_id("native-aus-map-search");
    search.set_class_name("aus-search-input");
    search.set_attribute("type", "search")?;
    search.set_attribute("placeholder", "Search Earth places, zones, biomes…")?;
    search.set_attribute("aria-label", "Search Open Earth places and bookmarks")?;
    super::super::event(search.unchecked_ref(), "input", move |ev| {
        let val = ev
            .target()
            .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
            .map(|i| i.value())
            .unwrap_or_default();
        open_earth_set_search_query(&val);
        AUS_MAP.with(|m| m.borrow_mut().search_query = val);
        refresh_zone_list_dom();
        schedule_redraw();
    })?;
    sidebar.append_child(&search)?;

    let count_el = d.create_element("div")?;
    count_el.set_id("native-aus-map-count");
    count_el.set_class_name("aus-zone-count");
    count_el.set_text_content(Some("Loading Open Earth places & zones…"));
    sidebar.append_child(&count_el)?;

    let zone_list = d.create_element("div")?;
    zone_list.set_id("native-atlas-zone-list");
    zone_list.set_class_name("atlas-zone-list");
    sidebar.append_child(&zone_list)?;
    body.append_child(&sidebar)?;

    let stage = d.create_element("div")?;
    stage.set_class_name("aus-map-stage");
    let canvas = d.create_element("canvas")?;
    canvas.set_id("native-aus-map-canvas");
    canvas.set_class_name("aus-map-canvas");
    canvas.set_attribute(
        "aria-label",
        "Unified WGS84/GDA2020 ellipsoidal Earth viewport canvas",
    )?;
    install_canvas_interactions(&canvas)?;
    stage.append_child(&canvas)?;

    let ctrls = d.create_element("div")?;
    ctrls.set_class_name("aus-map-controls");
    let z_in = super::super::ui::button(&ctrls, "+")?;
    z_in.set_attribute("title", "Zoom in (up to z20)")?;
    super::super::event(z_in.unchecked_ref(), "click", move |_| {
        let cur = open_earth_telemetry();
        let _ = open_earth_fly_to(cur.lat, cur.lon, cur.zoom + 1.0, cur.tilt_deg);
    })?;
    let z_out = super::super::ui::button(&ctrls, "−")?;
    z_out.set_attribute("title", "Zoom out (down to z0 globe)")?;
    super::super::event(z_out.unchecked_ref(), "click", move |_| {
        let cur = open_earth_telemetry();
        let _ = open_earth_fly_to(cur.lat, cur.lon, cur.zoom - 1.0, cur.tilt_deg);
    })?;
    for (lbl, tilt_val, title_txt) in [
        ("2D", 0.0, "Top-down 2D ellipsoidal map (tilt 0°)"),
        ("45°", 45.0, "Oblique 3D perspective (tilt 45°)"),
        ("3D", 90.0, "Eye-level 3D exploration (tilt 90°)"),
    ] {
        let tb = super::super::ui::button(&ctrls, lbl)?;
        tb.set_attribute("title", title_txt)?;
        super::super::event(tb.unchecked_ref(), "click", move |_| {
            let cur = open_earth_telemetry();
            let target_z = if tilt_val >= 75.0 { cur.zoom.max(17.0) } else { cur.zoom };
            let _ = open_earth_fly_to(cur.lat, cur.lon, target_z, tilt_val);
        })?;
    }
    let loc_btn = super::super::ui::button(&ctrls, "◎")?;
    loc_btn.set_attribute("title", "Center on live 3D Explorer position")?;
    super::super::event(loc_btn.unchecked_ref(), "click", move |_| {
        let (la, lo, _) = live_explorer_wgs84();
        let _ = open_earth_fly_to(la, lo, 15.4, open_earth_telemetry().tilt_deg);
    })?;
    stage.append_child(&ctrls)?;

    let inspector = d.create_element("div")?;
    inspector.set_id("native-aus-map-inspector");
    inspector.set_class_name("aus-map-inspector");
    stage.append_child(&inspector)?;

    let hud_bar = d.create_element("div")?;
    hud_bar.set_class_name("aus-map-hudbar");
    let coords = d.create_element("span")?;
    coords.set_id("native-aus-map-coords");
    coords.set_text_content(Some("WGS84/GDA2020 -28.4000°, 136.2000° · z4.4 · tilt 0°"));
    hud_bar.append_child(&coords)?;
    let scale_wrap = d.create_element("span")?;
    scale_wrap.set_class_name("aus-scale-pill");
    scale_wrap.set_id("native-aus-map-scale");
    scale_wrap.set_text_content(Some("500 km"));
    hud_bar.append_child(&scale_wrap)?;
    let attrib = d.create_element("span")?;
    attrib.set_id("native-aus-map-attrib");
    attrib.set_class_name("aus-map-attrib");
    attrib.set_text_content(Some("© OpenStreetMap contributors (ODbL-1.0)"));
    hud_bar.append_child(&attrib)?;
    stage.append_child(&hud_bar)?;

    body.append_child(&stage)?;
    drawer.append_child(&body)?;

    refresh_zone_list_dom();
    refresh_selected_card_dom();
    Ok(())
}
