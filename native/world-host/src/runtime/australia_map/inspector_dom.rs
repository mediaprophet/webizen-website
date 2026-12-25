//! Sidebar zone list and selected-feature inspector DOM synchronization.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::canvas_painter::schedule_redraw;
use super::features::feature_matches_filters;
use super::types::{MapFeature, MarkerAction, AUS_MAP};
use wasm_bindgen::JsCast;

pub(super) fn refresh_zone_list_dom() {
    let d = super::super::doc();
    let Some(list_el) = d.get_element_by_id("native-atlas-zone-list") else {
        return;
    };
    list_el.set_text_content(None);

    let (items, total_count, sel_id) = AUS_MAP.with(|m| {
        let st = m.borrow();
        let q = st.search_query.trim().to_ascii_lowercase();
        let mut filtered: Vec<MapFeature> = st
            .features
            .iter()
            .filter(|f| feature_matches_filters(f, &st.era_filter, &q))
            .cloned()
            .collect();
        filtered.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.title.cmp(&b.title)));
        let total = filtered.len();
        filtered.truncate(80);
        (filtered, total, st.selected_id.clone())
    });

    super::super::ui::set_text_if_present(
        "native-aus-map-count",
        &format!("{total_count} matching GIS zones"),
    );

    for f in items {
        let Ok(btn) = d.create_element("button") else {
            continue;
        };
        let _ = btn.set_attribute("type", "button");
        let is_sel = sel_id.as_deref() == Some(f.id.as_str());
        btn.set_class_name(if is_sel {
            "atlas-zone-btn is-selected"
        } else {
            "atlas-zone-btn"
        });
        let _ = btn.set_attribute("data-zone-id", &f.id);

        if let Ok(t) = d.create_element("span") {
            t.set_class_name("atlas-zone-title");
            t.set_text_content(Some(&f.title));
            let _ = btn.append_child(&t);
        }
        if let Ok(c) = d.create_element("span") {
            c.set_class_name("atlas-zone-coords");
            c.set_text_content(Some(&format!(
                "{} · {:.3}°, {:.3}°",
                f.region, f.lat, f.lon
            )));
            let _ = btn.append_child(&c);
        }

        let fid = f.id.clone();
        let flat = f.lat;
        let flon = f.lon;
        let _ = super::super::event(btn.unchecked_ref(), "click", move |_| {
            AUS_MAP.with(|m| {
                let mut st = m.borrow_mut();
                st.selected_id = Some(fid.clone());
                st.center_lat = flat;
                st.center_lon = flon;
                if st.zoom < 13.5 {
                    st.zoom = 14.2;
                }
            });
            refresh_zone_list_dom();
            refresh_selected_card_dom();
            schedule_redraw();
        });
        let _ = list_el.append_child(&btn);
    }
}

pub(super) fn refresh_selected_card_dom() {
    let d = super::super::doc();
    let Some(card) = d.get_element_by_id("native-aus-map-inspector") else {
        return;
    };
    let selected = AUS_MAP.with(|m| {
        let st = m.borrow();
        let id = st.selected_id.as_deref()?;
        st.features.iter().find(|f| f.id == id).cloned()
    });

    card.set_text_content(None);
    let Some(f) = selected else {
        let _ = card.set_attribute("hidden", "");
        return;
    };
    let _ = card.remove_attribute("hidden");

    if let Ok(h) = d.create_element("strong") {
        h.set_class_name("aus-insp-title");
        h.set_text_content(Some(&f.title));
        let _ = card.append_child(&h);
    }
    if let Ok(meta) = d.create_element("div") {
        meta.set_class_name("aus-insp-meta");
        meta.set_text_content(Some(&format!(
            "{} · WGS84 {:.4}°, {:.4}° · {:.0} m AHD{}",
            f.region,
            f.lat,
            f.lon,
            f.alt_m,
            f.osm_elements
                .map(|n| format!(" · {n} OSM elements (ODbL-1.0)"))
                .unwrap_or_default()
        )));
        let _ = card.append_child(&meta);
    }
    if let Ok(note) = d.create_element("p") {
        note.set_class_name("aus-insp-note");
        note.set_text_content(Some(&f.note));
        let _ = card.append_child(&note);
    }

    if let Ok(row) = d.create_element("div") {
        row.set_class_name("aus-insp-actions");

        // Primary 3D transition button
        if let Ok(go_btn) = d.create_element("button") {
            let _ = go_btn.set_attribute("type", "button");
            go_btn.set_class_name("aus-btn-primary");
            match f.action {
                MarkerAction::Cotter3d(target_slug) => {
                    go_btn.set_text_content(Some("Enter 3D Terrain Here →"));
                    let lbl = f.title.clone();
                    let la = f.lat;
                    let lo = f.lon;
                    let _ = super::super::event(go_btn.unchecked_ref(), "click", move |_| {
                        super::super::ui::navigate_world_zone(target_slug, &lbl, la, lo);
                    });
                }
                MarkerAction::HistoryAlps1834 => {
                    go_btn.set_text_content(Some("Open 1834–1866 Alps & Omeo 3D Terrain →"));
                    let _ = super::super::event(go_btn.unchecked_ref(), "click", move |_| {
                        if let Some(w) = web_sys::window() {
                            let url = super::super::resolve_fetch_url(
                                "/history-beyond-the-limits.html",
                            );
                            let _ = w.location().set_href(&url);
                        }
                    });
                }
                MarkerAction::PlenumZone => {
                    go_btn.set_text_content(Some("View WGS84 Earth Globe →"));
                    let lbl = f.title.clone();
                    let la = f.lat;
                    let lo = f.lon;
                    let _ = super::super::event(go_btn.unchecked_ref(), "click", move |_| {
                        super::super::ui::navigate_world_zone("earth-solar-orbit", &lbl, la, lo);
                    });
                }
            }
            let _ = row.append_child(&go_btn);
        }

        // Street-level OSM zoom button
        if let Ok(zm_btn) = d.create_element("button") {
            let _ = zm_btn.set_attribute("type", "button");
            zm_btn.set_class_name("aus-btn-secondary");
            zm_btn.set_text_content(Some("Street Zoom (z16)"));
            let la = f.lat;
            let lo = f.lon;
            let _ = super::super::event(zm_btn.unchecked_ref(), "click", move |_| {
                AUS_MAP.with(|m| {
                    let mut st = m.borrow_mut();
                    st.center_lat = la;
                    st.center_lon = lo;
                    st.zoom = 16.0;
                });
                schedule_redraw();
            });
            let _ = row.append_child(&zm_btn);
        }

        if let Some(repo) = &f.repo_url {
            if let Ok(a) = d.create_element("a") {
                a.set_class_name("aus-btn-link");
                let _ = a.set_attribute("href", repo);
                let _ = a.set_attribute("target", "_blank");
                let _ = a.set_attribute("rel", "noopener");
                a.set_text_content(Some("Decentralised Repo ↗"));
                let _ = row.append_child(&a);
            }
        }

        let _ = card.append_child(&row);
    }
}
