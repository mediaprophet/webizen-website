//! Species lookup and toolbox DOM rendering / teardown helpers.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(super) fn species_for_asset<'a>(w: &'a World, asset_id: &str) -> Option<&'a super::super::catalog::SpeciesCatalogEntry> {
    let ewm = w.ewm.as_ref()?;
    let norm = asset_id.strip_suffix("-rhizosphere").unwrap_or(asset_id);
    ewm.catalog
        .species
        .iter()
        .find(|s| norm == s.slug || norm.starts_with(&format!("{}-", s.slug)) || norm.contains(&s.slug))
}

pub(super) fn instrument_species_for_asset(
    w: &World,
    placement_id: &str,
    asset_id: &str,
) -> Option<(InstrumentSpeciesEntry, InstanceState64, f32)> {
    let norm = asset_id.strip_suffix("-rhizosphere").unwrap_or(asset_id);
    let cam_target = w.camera.target;

    let from_bridge = PLAY_BRIDGE.with(|b| {
        let br = b.borrow();
        let entry = br
            .species_entries
            .iter()
            .find(|s| norm == s.slug || norm.starts_with(&format!("{}-", s.slug)) || norm.contains(&s.slug))
            .cloned()?;
        let matched_placement = br
            .placements
            .iter()
            .find(|p| p.id == placement_id && p.slug == entry.slug)
            .or_else(|| {
                br.placements
                    .iter()
                    .filter(|p| p.slug == entry.slug)
                    .min_by(|a, b| {
                        let da = (a.pos[0] - cam_target[0]).powi(2)
                            + (a.pos[1] - cam_target[1]).powi(2)
                            + (a.pos[2] - cam_target[2]).powi(2);
                        let db = (b.pos[0] - cam_target[0]).powi(2)
                            + (b.pos[1] - cam_target[1]).powi(2)
                            + (b.pos[2] - cam_target[2]).powi(2);
                        da.total_cmp(&db)
                    })
            });
        let (state64, dist_m) = if let Some(p) = matched_placement {
            let dx = p.pos[0] - cam_target[0];
            let dy = p.pos[1] - cam_target[1];
            let dz = p.pos[2] - cam_target[2];
            (p.state64, (dx * dx + dy * dy + dz * dz).sqrt())
        } else {
            (InstanceState64::new(1, 0.85, 1.0, 1.0, [0.1; 4]), 12.0)
        };
        Some((entry, state64, dist_m))
    });
    if from_bridge.is_some() {
        return from_bridge;
    }
    let cat_entry = species_for_asset(w, asset_id)?;
    let fallback = InstrumentSpeciesEntry::from_catalog_entry(
        cat_entry,
        &cat_entry.ecological_zone,
        if cat_entry.kingdom.eq_ignore_ascii_case("flora") {
            "sessile_flora"
        } else {
            "saltatorial"
        },
        "SE Australian Country (custodial attribution in taxon.q42)",
        None,
    );
    Some((
        fallback,
        InstanceState64::new(1, 0.85, 1.0, 1.0, [0.1; 4]),
        12.0,
    ))
}

pub(super) fn fill_toolbox(w: &mut World, placement_id: &str, asset_id: &str) -> Result<(), JsValue> {
    let group_id = w
        .macros
        .as_ref()
        .and_then(|live| live.group_id_for_asset(asset_id))
        .map(str::to_string);
    let Some(group_id) = group_id else {
        w.play_focus_group = None;
        if let Some((species, state64, dist_m)) =
            instrument_species_for_asset(w, placement_id, asset_id)
        {
            let title = if species.vernacular_name.is_empty() {
                species.scientific_name.clone()
            } else {
                format!("{} ({})", species.vernacular_name, species.scientific_name)
            };
            let rhizo_active = rhizosphere_xray_active();
            let lens = PLAY_BRIDGE.with(|b| {
                let mut br = b.borrow_mut();
                if br.rhizosphere_lens.active != rhizo_active {
                    br.rhizosphere_lens.set_active(rhizo_active, None);
                }
                br.last_inspected_slug = Some(species.slug.clone());
                br.last_inspected_placement = Some(placement_id.to_string());
                br.active_subject_id = species.slug.clone();
                br.active_subject_label = title.clone();
                br.rhizosphere_lens
            });
            let card_html =
                render_species_card_html_with_lens(&species, &state64, &lens, dist_m);
            if let Some(box_el) = doc().get_element_by_id("native-play-toolbox") {
                box_el.remove_attribute("hidden")?;
                text("native-play-toolbox-title", &title);
                if let Some(copy_el) = doc().get_element_by_id("native-play-toolbox-copy") {
                    copy_el.set_inner_html(&card_html);
                    if let Some(call_btn) = copy_el
                        .query_selector("[data-action='vocalize-species-call']")
                        .ok()
                        .flatten()
                    {
                        let _ =
                            call_btn.set_attribute("data-distance-m", &format!("{dist_m:.2}"));
                    }
                }
                text("native-world-status", &format!("Inspecting {title}."));
                if let Some(nav) = doc().get_element_by_id("native-play-toolbox-actions") {
                    nav.set_text_content(None);
                }
            }
            if is_audio_opt_in_granted() {
                if let Some(ref qac_url) = species.call_qac_url {
                    let dispatch = vocalize_species_call(qac_url, dist_m);
                    w.receipt["spatial_audio_dispatch"] = json!({
                        "qac_url": dispatch.qac_url,
                        "distance_m": dispatch.distance_m,
                        "gain": dispatch.gain,
                        "attenuation_db": dispatch.attenuation_db,
                        "lowpass_hz": dispatch.lowpass_hz,
                        "audible": dispatch.audible,
                        "status": dispatch.status,
                    });
                }
            }
            w.receipt["inspected_species"] = json!({
                "taxon_iri": species.taxon_iri,
                "slug": species.slug,
                "scientific_name": species.scientific_name,
                "vernacular_name": species.vernacular_name,
                "kingdom": species.kingdom,
                "ecological_zone": species.ecological_zone,
                "catchment_zone": species.catchment_zone,
                "distance_m": dist_m,
                "has_rhizosphere": species.rhizosphere_url.is_some(),
                "has_field_emf": !species.field_emf_url.is_empty(),
                "has_call_qac": species.call_qac_url.is_some(),
                "placement": placement_id,
                "asset": asset_id
            });
            publish_ewm_state(w);
            return Ok(());
        }
        show_empty_toolbox(asset_id);
        w.receipt["play_toolbox"] = json!({
            "group": Value::Null,
            "placement": placement_id,
            "asset": asset_id,
            "sparql_hits": 0,
            "actions": []
        });
        return Ok(());
    };
    let label = w
        .macros
        .as_ref()
        .and_then(|live| live.group_label_for(&group_id))
        .unwrap_or(group_id.as_str())
        .to_string();
    let query = knowledge::actions_about_group_query(&group_id);
    let sparql_ids: Vec<String> = match query.as_ref() {
        Some(q) => match knowledge::sparql(&mut w.host, q) {
            Ok(result) => knowledge::sparql_iris(&w.host, &result, 0)
                .into_iter()
                .filter_map(|iri| iri.rsplit('/').next().map(str::to_string))
                .collect(),
            Err(_) => Vec::new(),
        },
        None => Vec::new(),
    };
    let sparql_hits = sparql_ids.len();
    let permitted: Vec<(String, String)> = w
        .macros
        .as_ref()
        .map(|live| {
            live.permitted_actions_about(&group_id)
                .into_iter()
                .map(|a| (a.id.clone(), a.label.clone()))
                .collect()
        })
        .unwrap_or_default();
    let actions: Vec<(String, String)> = if sparql_hits == 0 {
        permitted
    } else {
        permitted
            .into_iter()
            .filter(|(id, _)| sparql_ids.iter().any(|s| s == id))
            .collect()
    };
    w.play_focus_group = Some(group_id.clone());
    w.receipt["play_toolbox"] = json!({
        "group": group_id,
        "placement": placement_id,
        "asset": asset_id,
        "sparql_hits": sparql_hits,
        "actions": actions.iter().map(|(id, _)| id).cloned().collect::<Vec<_>>()
    });
    render_toolbox(&group_id, &label, &actions, sparql_hits)?;
    Ok(())
}

pub(super) fn render_toolbox(
    group_id: &str,
    label: &str,
    actions: &[(String, String)],
    _sparql_hits: usize,
) -> Result<(), JsValue> {
    let Some(box_el) = doc().get_element_by_id("native-play-toolbox") else {
        return Ok(());
    };
    box_el.remove_attribute("hidden")?;
    text("native-play-toolbox-title", label);
    let copy = if actions.is_empty() {
        EMPTY_COPY.to_string()
    } else {
        format!("Things you can do with the {label}.")
    };
    text("native-play-toolbox-copy", &copy);
    text("native-world-status", &copy);
    let Some(nav) = doc().get_element_by_id("native-play-toolbox-actions") else {
        return Ok(());
    };
    nav.set_text_content(None);
    nav.set_attribute("data-group", group_id)?;
    for (id, label) in actions {
        let b = super::super::ui::button(&nav, label)?;
        b.set_attribute("data-action", id)?;
    }
    if actions.is_empty() {
        text("native-world-status", EMPTY_COPY);
    }
    Ok(())
}

pub(super) fn show_empty_toolbox(what: &str) {
    let _ = what;
    let _ = render_toolbox("", "This", &[], 0);
}

pub(super) fn close_toolbox() {
    if let Some(el) = doc().get_element_by_id("native-play-toolbox") {
        let _ = el.set_attribute("hidden", "");
    }
    if let Some(nav) = doc().get_element_by_id("native-play-toolbox-actions") {
        nav.set_text_content(None);
    }
}

pub(super) fn placement_for_semantic(w: &World, hex: &str) -> Option<(String, String)> {
    for asset in &w.scene.assets {
        if asset.placements.is_empty() {
            let token = format!("urn:webizen:placement:{}", asset.id);
            if format!("{:016x}", hash_token(&token)) == hex {
                return Some((asset.id.clone(), asset.id.clone()));
            }
            continue;
        }
        for placement in &asset.placements {
            let token = format!("urn:webizen:placement:{}", placement.id);
            if format!("{:016x}", hash_token(&token)) == hex {
                return Some((placement.id.clone(), asset.id.clone()));
            }
        }
    }
    None
}


