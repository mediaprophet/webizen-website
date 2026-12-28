//! Atlas drawer installation, open lifecycle, base style switchers, layer toggles, and map controls.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::canvas_painter::schedule_redraw;
use super::features::ensure_plenum_index_loaded;
use super::inspector_dom::{refresh_selected_card_dom, refresh_zone_list_dom};
use super::interactions::install_canvas_interactions;
use super::mercator::live_explorer_wgs84;
use super::types::{BaseMapStyle, AUS_MAP};
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{Element, HtmlInputElement};

pub(in super::super) fn on_atlas_open(open: bool) {
    AUS_MAP.with(|m| {
        m.borrow_mut().open = open;
    });
    if open {
        ensure_plenum_index_loaded();
        refresh_zone_list_dom();
        refresh_selected_card_dom();
        schedule_redraw();
    }
}

pub(in super::super) fn install_atlas_drawer() -> Result<(), JsValue> {
    let d = super::super::doc();
    let drawer = super::super::element("native-atlas-drawer", "aside")?;
    drawer.set_attribute("role", "dialog")?;
    drawer.set_attribute(
        "aria-label",
        "Australian OpenStreetMap and Multi-Layer GIS Atlas",
    )?;
    drawer.set_attribute("hidden", "")?;
    drawer.set_text_content(None);

    // Top Header Bar with Quick Jump Presets
    let head = d.create_element("div")?;
    head.set_class_name("atlas-head");

    let title_wrap = d.create_element("div")?;
    title_wrap.set_class_name("atlas-title-wrap");
    let title = d.create_element("h2")?;
    title.set_text_content(Some("Australian GIS & OpenStreetMap Multi-Layer Atlas"));
    title_wrap.append_child(&title)?;

    let presets = d.create_element("div")?;
    presets.set_class_name("aus-preset-bar");
    for (label, lat, lon, zm) in [
        ("Australia", -27.2, 134.8, 4.35),
        ("Canberra & ACT", -35.308, 149.06, 11.2),
        ("Cotter Camp", crate::runtime::ocs_frames::COTTER_DATUM_LAT_DEG, crate::runtime::ocs_frames::COTTER_DATUM_LON_DEG, 15.6),
        ("Alps & Omeo 1834", -36.75, 148.10, 8.6),
        ("Melbourne", -37.815, 144.964, 12.6),
        ("Sydney", -33.868, 151.209, 12.4),
        ("Daintree FNQ", -16.25, 145.42, 10.2),
        ("Perth", -31.952, 115.86, 12.0),
    ] {
        let pbtn = d.create_element("button")?;
        pbtn.set_attribute("type", "button")?;
        pbtn.set_class_name("aus-preset-pill");
        pbtn.set_text_content(Some(label));
        super::super::event(pbtn.unchecked_ref(), "click", move |_| {
            AUS_MAP.with(|m| {
                let mut st = m.borrow_mut();
                st.center_lat = lat;
                st.center_lon = lon;
                st.zoom = zm;
            });
            schedule_redraw();
        })?;
        presets.append_child(&pbtn)?;
    }
    title_wrap.append_child(&presets)?;
    head.append_child(&title_wrap)?;

    let close_btn = super::super::ui::button(&head, "✕")?;
    close_btn.set_id("native-atlas-close");
    close_btn.set_class_name("atlas-close");
    close_btn.set_attribute("aria-label", "Close Australian GIS Atlas")?;
    super::super::event(close_btn.unchecked_ref(), "click", move |_| {
        super::super::ui::close_atlas_drawer_public();
    })?;
    drawer.append_child(&head)?;

    // Main 2-column Workspace: Left Layer/Search Sidebar + Right Interactive Slippy Canvas
    let body = d.create_element("div")?;
    body.set_class_name("aus-atlas-body");

    let sidebar = d.create_element("div")?;
    sidebar.set_class_name("aus-atlas-sidebar");

    // 1. Base Map Style Switcher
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
        b.set_class_name(if active {
            "aus-base-btn is-active"
        } else {
            "aus-base-btn"
        });
        b.set_text_content(Some(text_lbl));
        super::super::event(b.unchecked_ref(), "click", move |_| {
            AUS_MAP.with(|m| m.borrow_mut().base_style = style_val);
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

    // 2. Multi-Layer Overlay Toggles
    let ov_lbl = d.create_element("div")?;
    ov_lbl.set_class_name("atlas-section-title");
    ov_lbl.set_text_content(Some("GIS & Semantic Layers"));
    sidebar.append_child(&ov_lbl)?;

    let layers_box = d.create_element("div")?;
    layers_box.set_class_name("aus-layers-list");
    for (key, swatch, label_txt) in [
        ("zones", "#49d6b8", "150 Spatial Zones & OSM Footprints"),
        ("hydro", "#2ca8ff", "Rivers & Catchment Hydrology"),
        ("corridors", "#d99cff", "22 Australian Highway Corridors"),
        ("biomes", "#5cd87e", "7 Natural Bioregions & Ecosystems"),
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

    // 3. Era Filter + Search Input + Scrollable Zone List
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
        eb.set_class_name(if era_id == "all" {
            "aus-era-pill is-active"
        } else {
            "aus-era-pill"
        });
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
    search.set_attribute("placeholder", "Filter 150 Australian zones, towns, biomes…")?;
    search.set_attribute("aria-label", "Filter Australian GIS zones")?;
    super::super::event(search.unchecked_ref(), "input", move |ev| {
        let val = ev
            .target()
            .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
            .map(|i| i.value())
            .unwrap_or_default();
        AUS_MAP.with(|m| m.borrow_mut().search_query = val);
        refresh_zone_list_dom();
        schedule_redraw();
    })?;
    sidebar.append_child(&search)?;

    let count_el = d.create_element("div")?;
    count_el.set_id("native-aus-map-count");
    count_el.set_class_name("aus-zone-count");
    count_el.set_text_content(Some("Loading 150 GIS zones…"));
    sidebar.append_child(&count_el)?;

    let zone_list = d.create_element("div")?;
    zone_list.set_id("native-atlas-zone-list");
    zone_list.set_class_name("atlas-zone-list");
    sidebar.append_child(&zone_list)?;

    let ref_links = d.create_element("div")?;
    ref_links.set_class_name("atlas-ref-links");
    for (href, lbl) in [
        ("/atlas/world-zones.html", "150 Zones Table ↗"),
        ("/atlas/world-expansion.html", "3D Asset Gallery ↗"),
        ("/history-beyond-the-limits.html", "Alps 1834–1866 ↗"),
    ] {
        let a = d.create_element("a")?;
        a.set_class_name("atlas-ref-link");
        a.set_attribute("href", &super::super::resolve_fetch_url(href))?;
        a.set_text_content(Some(lbl));
        ref_links.append_child(&a)?;
    }
    sidebar.append_child(&ref_links)?;
    body.append_child(&sidebar)?;

    // Right Slippy Map Stage
    let stage = d.create_element("div")?;
    stage.set_class_name("aus-map-stage");

    let canvas = d.create_element("canvas")?;
    canvas.set_id("native-aus-map-canvas");
    canvas.set_class_name("aus-map-canvas");
    canvas.set_attribute(
        "aria-label",
        "Interactive pan and zoom OpenStreetMap and GIS canvas of Australia",
    )?;
    install_canvas_interactions(&canvas)?;
    stage.append_child(&canvas)?;

    // Floating Zoom & Locate Controls
    let ctrls = d.create_element("div")?;
    ctrls.set_class_name("aus-map-controls");
    let z_in = super::super::ui::button(&ctrls, "+")?;
    z_in.set_attribute("title", "Zoom in")?;
    super::super::event(z_in.unchecked_ref(), "click", move |_| {
        AUS_MAP.with(|m| {
            let mut st = m.borrow_mut();
            st.zoom = (st.zoom + 1.0).clamp(3.3, 18.0);
        });
        schedule_redraw();
    })?;
    let z_out = super::super::ui::button(&ctrls, "−")?;
    z_out.set_attribute("title", "Zoom out")?;
    super::super::event(z_out.unchecked_ref(), "click", move |_| {
        AUS_MAP.with(|m| {
            let mut st = m.borrow_mut();
            st.zoom = (st.zoom - 1.0).clamp(3.3, 18.0);
        });
        schedule_redraw();
    })?;
    let loc_btn = super::super::ui::button(&ctrls, "◎")?;
    loc_btn.set_attribute("title", "Center on current 3D Explorer position")?;
    super::super::event(loc_btn.unchecked_ref(), "click", move |_| {
        let (la, lo, _) = live_explorer_wgs84();
        AUS_MAP.with(|m| {
            let mut st = m.borrow_mut();
            st.center_lat = la;
            st.center_lon = lo;
            st.zoom = 15.4;
        });
        schedule_redraw();
    })?;
    stage.append_child(&ctrls)?;

    // Floating Selected Feature Inspector Card
    let inspector = d.create_element("div")?;
    inspector.set_id("native-aus-map-inspector");
    inspector.set_class_name("aus-map-inspector");
    stage.append_child(&inspector)?;

    // Bottom Telemetry & Scale Bar
    let hud_bar = d.create_element("div")?;
    hud_bar.set_class_name("aus-map-hudbar");
    let coords = d.create_element("span")?;
    coords.set_id("native-aus-map-coords");
    coords.set_text_content(Some("WGS84 -28.4000°, 136.2000° · Zoom z4.4"));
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
