//! Plenum spatial index loading, feature filtering, and category marker styling.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::canvas_painter::schedule_redraw;
use super::inspector_dom::{refresh_selected_card_dom, refresh_zone_list_dom};
use super::types::{
    MapFeature, MarkerAction, RawPlenumIndex, AUS_MAP, COTTER_ANCHOR_LAT, COTTER_ANCHOR_LON,
};
use wasm_bindgen_futures::spawn_local;

pub(super) fn ensure_plenum_index_loaded() {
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
