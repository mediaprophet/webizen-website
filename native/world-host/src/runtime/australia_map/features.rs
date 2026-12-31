// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Plenum spatial index loading, dynamic vector overlay loading, bookmark registration into
//! `open_earth_viewport`, feature filtering, and category marker styling.

use super::canvas_painter::schedule_redraw;
use super::inspector_dom::{refresh_selected_card_dom, refresh_zone_list_dom};
use super::types::{
    MapFeature, MarkerAction, RawPlenumIndex, VectorFallbackData, AUS_MAP, COTTER_ANCHOR_LAT,
    COTTER_ANCHOR_LON, VECTOR_FALLBACK_URL,
};
use crate::runtime::world_grid::open_earth_viewport::{
    open_earth_register_bookmarks, OpenEarthBookmark,
};
use wasm_bindgen_futures::spawn_local;

fn feature_to_bookmark(f: &MapFeature) -> OpenEarthBookmark {
    OpenEarthBookmark {
        id: f.id.clone(),
        title: f.title.clone(),
        region: f.region.clone(),
        category: f.category.clone(),
        lat_deg: f.lat,
        lon_deg: f.lon,
        alt_m: f.alt_m,
        default_zoom: if f.priority >= 96 { 15.0 } else { 13.5 },
        default_tilt_deg: 0.0,
        source_url: f.repo_url.clone(),
    }
}

fn ensure_vector_fallback_loaded() {
    let should_fetch = AUS_MAP.with(|m| {
        let mut st = m.borrow_mut();
        if st.vector_loaded || st.vector_loading {
            false
        } else {
            st.vector_loading = true;
            true
        }
    });
    if !should_fetch {
        return;
    }
    spawn_local(async move {
        let url = super::super::resolve_fetch_url(VECTOR_FALLBACK_URL);
        if let Ok(raw) = super::super::bytes(&url, 1024 * 1024).await {
            match serde_json::from_slice::<VectorFallbackData>(&raw) {
                Ok(mut parsed) => {
                    AUS_MAP.with(|m| {
                        let mut st = m.borrow_mut();
                        st.vector_loaded = true;
                        st.vector_loading = false;
                        if st.biomes.is_empty() && !parsed.default_biomes.is_empty() {
                            st.biomes = std::mem::take(&mut parsed.default_biomes);
                        }
                        for core in std::mem::take(&mut parsed.core_features) {
                            let f = core.into_map_feature();
                            if !st.features.iter().any(|existing| existing.id == f.id) {
                                st.features.push(f);
                            }
                        }
                        if st.selected_id.is_none() && st.features.iter().any(|f| f.id == "field-studio") {
                            st.selected_id = Some("field-studio".to_string());
                        }
                        st.vector_data = parsed;
                    });
                    let bookmarks: Vec<OpenEarthBookmark> = AUS_MAP.with(|m| {
                        m.borrow().features.iter().map(feature_to_bookmark).collect()
                    });
                    open_earth_register_bookmarks(bookmarks);
                    refresh_zone_list_dom();
                    refresh_selected_card_dom();
                    schedule_redraw();
                    return;
                }
                Err(e) => {
                    web_sys::console::warn_1(&super::super::err(format!(
                        "Open Earth vector fallback decode failed ({VECTOR_FALLBACK_URL}): {e}"
                    )));
                }
            }
        }
        AUS_MAP.with(|m| {
            m.borrow_mut().vector_loading = false;
        });
    });
}

pub(super) fn ensure_plenum_index_loaded() {
    ensure_vector_fallback_loaded();
    let should_fetch = AUS_MAP.with(|m| {
        let mut st = m.borrow_mut();
        if st.index_loaded || st.index_loading {
            false
        } else {
            st.index_loading = true;
            true
        }
    });
    if !should_fetch {
        return;
    }

    spawn_local(async move {
        let url = super::super::resolve_fetch_url("/data/ewm/plenum-world-index.q42.yaml");
        let fetched = super::super::yaml_ld_file(&url, 16 * 1024 * 1024).await;
        if let Ok(val) = fetched {
            if let Ok(parsed) = serde_json::from_value::<RawPlenumIndex>(val) {
                AUS_MAP.with(|m| {
                    let mut st = m.borrow_mut();
                    st.index_loaded = true;
                    st.index_loading = false;
                    if !parsed.biomes.is_empty() {
                        st.biomes = parsed.biomes;
                    }
                    for z in parsed.zones {
                        if z.zone_id.starts_with("aaa-") {
                            continue;
                        }
                        if !z.wgs84_anchor.lat_deg.is_finite()
                            || !z.wgs84_anchor.lon_deg.is_finite()
                            || (z.wgs84_anchor.lat_deg == 0.0 && z.wgs84_anchor.lon_deg == 0.0)
                        {
                            continue;
                        }
                        if st.features.iter().any(|f| f.id == z.zone_id) {
                            continue;
                        }
                        let title = z
                            .title
                            .clone()
                            .filter(|t| !t.trim().is_empty())
                            .unwrap_or_else(|| humanize_slug(&z.zone_id));
                        let repo_url = if z.relative_dir.starts_with("/poiesis/") {
                            Some(format!(
                                "https://github.com/qualia-poiesis/{}",
                                z.relative_dir.trim_start_matches("/poiesis/")
                            ))
                        } else if z.relative_dir.starts_with("/intenteco/") {
                            Some(format!(
                                "https://github.com/intenteco/{}",
                                z.relative_dir.trim_start_matches("/intenteco/")
                            ))
                        } else {
                            None
                        };
                        let bounds = z
                            .wgs84_bounds
                            .map(|b| (b.minlat, b.minlon, b.maxlat, b.maxlon));
                        let is_cotter_local = (z.wgs84_anchor.lat_deg - COTTER_ANCHOR_LAT).abs()
                            < 0.02
                            && (z.wgs84_anchor.lon_deg - COTTER_ANCHOR_LON).abs() < 0.02;
                        let action = if is_cotter_local {
                            MarkerAction::Cotter3d("field-studio")
                        } else {
                            MarkerAction::PlenumZone
                        };
                        let priority = match z.zone_category.as_str() {
                            "canberra_civic_precinct" | "epoch_navigator" => 84,
                            "interstate_city_precinct" => 82,
                            "natural_biome_kit" => 78,
                            "highway_corridor" => 72,
                            "regional_showground" => 70,
                            _ => 64,
                        };
                        let note = if z.osm_surveyed {
                            format!(
                                "OSM surveyed precinct (ODbL-1.0{}) · {}",
                                z.osm_element_count
                                    .map(|n| format!(", {n} elements"))
                                    .unwrap_or_default(),
                                if z.region_group.is_empty() {
                                    &z.zone_category
                                } else {
                                    &z.region_group
                                }
                            )
                        } else {
                            format!(
                                "Plenum spatial zone · {}",
                                if z.region_group.is_empty() {
                                    &z.zone_category
                                } else {
                                    &z.region_group
                                }
                            )
                        };
                        st.features.push(MapFeature {
                            id: z.zone_id,
                            title,
                            category: z.zone_category,
                            region: if z.region_group.is_empty() {
                                "Australia".into()
                            } else {
                                z.region_group
                            },
                            lat: z.wgs84_anchor.lat_deg,
                            lon: z.wgs84_anchor.lon_deg,
                            alt_m: z.wgs84_anchor.alt_m,
                            bounds,
                            osm_elements: z.osm_element_count,
                            repo_url,
                            epochs: if z.epoch_tags.is_empty() {
                                vec!["2013-2026".into()]
                            } else {
                                z.epoch_tags
                            },
                            note,
                            action,
                            priority,
                        });
                    }
                });
                let bookmarks: Vec<OpenEarthBookmark> = AUS_MAP.with(|m| {
                    m.borrow().features.iter().map(feature_to_bookmark).collect()
                });
                open_earth_register_bookmarks(bookmarks);
                refresh_zone_list_dom();
                refresh_selected_card_dom();
                schedule_redraw();
                return;
            }
        }
        AUS_MAP.with(|m| {
            m.borrow_mut().index_loading = false;
        });
    });
}

fn humanize_slug(slug: &str) -> String {
    slug.split('-')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut ch = w.chars();
            match ch.next() {
                Some(first) => first.to_uppercase().collect::<String>() + ch.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn feature_matches_filters(f: &MapFeature, era: &str, query_lower: &str) -> bool {
    if era != "all" && !f.epochs.iter().any(|e| e.eq_ignore_ascii_case(era)) {
        return false;
    }
    if !query_lower.is_empty() {
        let hay = format!(
            "{} {} {} {}",
            f.title.to_ascii_lowercase(),
            f.id.to_ascii_lowercase(),
            f.region.to_ascii_lowercase(),
            f.category.to_ascii_lowercase()
        );
        if !hay.contains(query_lower) {
            return false;
        }
    }
    true
}

pub(super) fn marker_color(category: &str) -> (&'static str, &'static str) {
    match category {
        "core_3d_catchment" => ("#f4c45a", "#182419"),
        "history_1834" => ("#ef8a4b", "#24130a"),
        "canberra_civic_precinct"
        | "canberra_hackathon_campus"
        | "canberra_cityscape_precinct"
        | "epoch_navigator" => ("#49d6b8", "#07211c"),
        "interstate_city_precinct" => ("#5eb8ff", "#081b2b"),
        "natural_biome_kit" => ("#7fe07a", "#0c240d"),
        "highway_corridor" => ("#d99cff", "#1f0d2b"),
        "regional_showground" | "showground_town_kit" => ("#f0a868", "#261709"),
        _ => ("#9be6d2", "#0b221c"),
    }
}
