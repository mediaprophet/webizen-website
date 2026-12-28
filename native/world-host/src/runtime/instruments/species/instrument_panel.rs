// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! WASM Infosphere Laboratory panel (`#native-lab-species`) controls, Q42 SPARQL installer,
//! fail-visible Rhizosphere X-Ray buffer streaming, and live Wave 4 telemetry hook registration.

use super::card_renderer::render_species_card_html_with_lens;
use super::entry::{
    clean_species_display_name, merge_supplemental_riparian_entries, SpeciesCatalogEntry,
};
use super::field_guide_wasm::{
    install_biosphere_poller, set_controller_placements, sync_field_guide_ui,
};
use super::q42_index::{
    collect_species_entries_from_index, qindex_number, qindex_rel, qindex_text, qindex_u64,
    strip_angle_brackets,
};
use super::rhizosphere_lens::{
    compute_rhizosphere_layers, ensure_rhizosphere_window_hooks, mount_or_fail_rhizosphere_async,
    RhizosphereLensState,
};
use super::vocalization::{set_audio_opt_in, vocalize_species_call_at};
use crate::runtime::instances::InstanceState64;
use crate::runtime::instruments::{add, button, option, select_value, Lab};
use crate::runtime::knowledge::{self, QuinIndex};
use crate::runtime::{bytes, doc, err, event, json};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::HtmlSelectElement;

const CATCHMENT_PLACE_Q42: &str = "/data/ewm/places/se-australia-catchment.q42";
const SPECIES_CATALOG_Q42: &str = "/data/ewm/species-catalog.q42";

struct SpeciesInstrumentState {
    entries: Vec<SpeciesCatalogEntry>,
    placements: Vec<(String, String, InstanceState64, [f32; 3])>,
    lens: RhizosphereLensState,
    selected_slug: String,
    selected_placement: usize,
}

pub(in crate::runtime::instruments) fn controls(lab: &Lab) -> Result<(), JsValue> {
    let root = doc()
        .get_element_by_id("native-lab-species")
        .ok_or_else(|| err("Missing species biosphere panel"))?;
    add(&root, "h3", "", "SE Australia Living Biosphere (13 Species)")?;
    add(
        &root,
        "p",
        "",
        "Inspect Q42 species cards, toggle the Rhizosphere & Mycelium X-Ray lens for verified subsurface .10d/.emf/.m64 buffers, or opt in to spatial .qac fauna vocalizations.",
    )?;
    let xray_btn = button(
        &root,
        "native-rhizosphere-xray-toggle",
        "Rhizosphere & Mycelium X-Ray Lens: Off",
    )?;
    xray_btn.set_attribute("aria-pressed", "false")?;

    let err_banner = add(&root, "div", "native-rhizosphere-error", "")?;
    err_banner.set_attribute("hidden", "")?;
    err_banner.set_attribute("role", "alert")?;

    let species_lbl = add(&root, "label", "", "Catchment species")?;
    species_lbl.set_attribute("for", "native-species-select")?;
    add(&root, "select", "native-species-select", "")?;

    let inst_lbl = add(&root, "label", "", "Placed individual (InstanceState64)")?;
    inst_lbl.set_attribute("for", "native-species-instance")?;
    add(&root, "select", "native-species-instance", "")?;

    add(&root, "div", "native-species-card", "")?;
    let _ = lab;
    Ok(())
}

pub(in crate::runtime::instruments) async fn install(lab: &Lab) -> Result<(), JsValue> {
    let world_rc_init = lab.borrow().world.clone();
    // Register live Wave 4 rigging, 60 Hz ethology, and rhizosphere hooks immediately on boot.
    crate::runtime::rigging::ensure_rigging_window_hooks(&world_rc_init);
    crate::runtime::ethology::ensure_ethology_window_hooks(&world_rc_init);
    ensure_rhizosphere_window_hooks(&world_rc_init);

    let ewm_active = world_rc_init
        .try_borrow()
        .map(|w| w.ewm.is_some())
        .unwrap_or(false);
    let mut admitted_via_ewm = false;
    if ewm_active {
        for _ in 0..24 {
            let ready = world_rc_init
                .try_borrow()
                .map(|w| {
                    QuinIndex::from_host(&w.host)
                        .map(|idx| !collect_species_entries_from_index(&idx, &[]).is_empty())
                        .unwrap_or(false)
                })
                .unwrap_or(false);
            if ready {
                admitted_via_ewm = true;
                break;
            }
            crate::runtime::stream::sleep_ms(250).await;
        }
    }
    let mut needs_species_catalog = false;
    if !admitted_via_ewm {
        let raw = bytes(CATCHMENT_PLACE_Q42, 4 * 1024 * 1024).await?;
        let world_rc = lab.borrow().world.clone();
        let mut world = world_rc.borrow_mut();
        knowledge::admit(&mut world.host, &raw, "catchment", "se-australia-catchment.q42")
            .map_err(err)?;
        if let Ok(index) = QuinIndex::from_host(&world.host) {
            needs_species_catalog = collect_species_entries_from_index(&index, &[]).is_empty();
        }
    }
    if needs_species_catalog {
        if let Ok(catalog_raw) = bytes(SPECIES_CATALOG_Q42, 2 * 1024 * 1024).await {
            let world_rc = lab.borrow().world.clone();
            let mut world = world_rc.borrow_mut();
            let _ = knowledge::admit(
                &mut world.host,
                &catalog_raw,
                "species-catalog",
                "species-catalog.q42",
            );
        }
    }

    let (entries, placements) = {
        let world_rc = lab.borrow().world.clone();
        let mut world = world_rc.borrow_mut();
        let sparql_res = knowledge::sparql(
            &mut world.host,
            "SELECT ?taxon ?slug WHERE { ?taxon <https://webizen.au/relation/slug> ?slug }",
        )
        .unwrap_or(vibe::Value::Null);
        let sparql_iris = knowledge::sparql_iris(&world.host, &sparql_res, 0);
        let index = QuinIndex::from_host(&world.host).map_err(err)?;
        let mut entries = collect_species_entries_from_index(&index, &sparql_iris);
        merge_supplemental_riparian_entries(&mut entries);
        entries.sort_by(|a, b| a.slug.cmp(&b.slug));

        let mut placements = Vec::new();
        for raw_p_iri in qindex_rel(
            &index,
            "https://webizen.au/catalog/place/se-australia-catchment",
            "hasPlacement",
        ) {
            let p_iri = strip_angle_brackets(&raw_p_iri);
            let Some(slug) = qindex_text(&index, p_iri, "speciesSlug") else { continue };
            let id = qindex_text(&index, p_iri, "id").unwrap_or_default();
            let seed = qindex_u64(&index, p_iri, "seed").unwrap_or(1);
            let age = qindex_number(&index, p_iri, "ontogeneticAgeNorm").unwrap_or(0.8) as f32;
            let hs = qindex_number(&index, p_iri, "heightScale").unwrap_or(1.0) as f32;
            let sv = qindex_number(&index, p_iri, "siteVigor").unwrap_or(1.0) as f32;
            let sw = qindex_number(&index, p_iri, "stressWind").unwrap_or(0.1) as f32;
            let pos = [
                qindex_number(&index, p_iri, "translationX").unwrap_or(0.0) as f32,
                qindex_number(&index, p_iri, "translationY").unwrap_or(0.0) as f32,
                qindex_number(&index, p_iri, "translationZ").unwrap_or(0.0) as f32,
            ];
            placements.push((
                slug,
                id,
                InstanceState64::new(seed, age, hs, sv, [sw, 0.08, 0.08, 0.08]),
                pos,
            ));
        }
        world.receipt["catchment_species_count"] = json!(entries.len());
        world.receipt["catchment_placement_count"] = json!(placements.len());
        (entries, placements)
    };

    if entries.is_empty() {
        return Ok(());
    }

    let merged_entries = set_controller_placements(entries, placements.clone());
    sync_field_guide_ui();
    {
        let world_rc = lab.borrow().world.clone();
        let w = world_rc.borrow();
        crate::runtime::ui::refresh_streaming_status_pill(&w);
        install_biosphere_poller(world_rc.clone());
    }

    let state = Rc::new(RefCell::new(SpeciesInstrumentState {
        selected_slug: merged_entries[0].slug.clone(),
        entries: merged_entries,
        placements,
        lens: RhizosphereLensState::default(),
        selected_placement: 0,
    }));

    if let Some(sel) = doc().get_element_by_id("native-species-select") {
        sel.set_text_content(None);
        for e in &state.borrow().entries {
            option(
                &sel,
                &e.slug,
                &format!(
                    "{} ({})",
                    clean_species_display_name(&e.vernacular_name),
                    clean_species_display_name(&e.scientific_name)
                ),
            )?;
        }
        let s = state.clone();
        let l = lab.clone();
        event(sel.unchecked_ref(), "change", move |_| {
            let slug = select_value("native-species-select");
            {
                let mut st = s.borrow_mut();
                st.selected_slug = slug;
                st.selected_placement = 0;
            }
            let _ = refresh_species_view(&s, &l);
        })?;
    }

    if let Some(inst_sel) = doc().get_element_by_id("native-species-instance") {
        let s = state.clone();
        let l = lab.clone();
        event(inst_sel.unchecked_ref(), "change", move |_| {
            let idx = select_value("native-species-instance").parse::<usize>().unwrap_or(0);
            s.borrow_mut().selected_placement = idx;
            let _ = refresh_species_view(&s, &l);
        })?;
    }

    if let Some(xray_btn) = doc().get_element_by_id("native-rhizosphere-xray-toggle") {
        let s = state.clone();
        let l = lab.clone();
        event(xray_btn.unchecked_ref(), "click", move |_| {
            toggle_rhizosphere_from_panel(&s, &l);
        })?;
    }

    refresh_species_view(&state, lab)
}

fn toggle_rhizosphere_from_panel(state: &Rc<RefCell<SpeciesInstrumentState>>, lab: &Lab) {
    let (next_active, lens, entry_opt, chosen_pos) = {
        let mut st = state.borrow_mut();
        let lens = st.lens.toggle();
        let entry = st.entries.iter().find(|e| e.slug == st.selected_slug).cloned();
        let pos = st
            .placements
            .iter()
            .filter(|(slug, ..)| slug == &st.selected_slug)
            .nth(st.selected_placement)
            .map(|(_, _, _, p)| *p)
            .unwrap_or([0.0; 3]);
        (lens.active, lens, entry, pos)
    };
    let world_rc = lab.borrow().world.clone();
    if let Ok(mut world) = world_rc.try_borrow_mut() {
        crate::runtime::locomotion::set_rhizosphere_xray(&mut world, next_active);
    }
    if let Some(entry) = entry_opt {
        mount_or_fail_rhizosphere_async(world_rc, entry, lens, chosen_pos);
    }
    crate::runtime::ui::emit_custom_event(
        "webizen:rhizosphere-toggle",
        &json!({ "active": next_active }),
    );
    let _ = refresh_species_view(state, lab);
}

fn refresh_species_view(
    state: &Rc<RefCell<SpeciesInstrumentState>>,
    lab: &Lab,
) -> Result<(), JsValue> {
    let (entry, state64, chosen_pos, distance_m, lens, matching_ids) = {
        let st = state.borrow();
        let entry = st
            .entries
            .iter()
            .find(|e| e.slug == st.selected_slug)
            .cloned()
            .ok_or_else(|| err("Missing selected species"))?;
        let matching: Vec<(usize, String, InstanceState64, [f32; 3])> = st
            .placements
            .iter()
            .enumerate()
            .filter(|(_, (slug, _, _, _))| slug == &entry.slug)
            .map(|(i, (_, id, s64, pos))| (i, id.clone(), *s64, *pos))
            .collect();
        let chosen = matching
            .get(st.selected_placement)
            .or_else(|| matching.first())
            .cloned()
            .unwrap_or((0, "default".into(), InstanceState64::new(1, 0.85, 1.0, 1.0, [0.1; 4]), [0.0; 3]));
        let cam_target = lab.borrow().world.borrow().camera.target;
        let dx = chosen.3[0] - cam_target[0];
        let dy = chosen.3[1] - cam_target[1];
        let dz = chosen.3[2] - cam_target[2];
        let distance_m = (dx * dx + dy * dy + dz * dz).sqrt();
        (
            entry,
            chosen.2,
            chosen.3,
            distance_m,
            st.lens,
            matching
                .into_iter()
                .enumerate()
                .map(|(local_idx, (_, id, _, pos))| {
                    (local_idx.to_string(), format!("{id} @ ({:.1}, {:.1}, {:.1})", pos[0], pos[1], pos[2]))
                })
                .collect::<Vec<_>>(),
        )
    };

    if let Some(inst_sel) = doc().get_element_by_id("native-species-instance") {
        inst_sel.set_text_content(None);
        for (val, label) in matching_ids {
            option(&inst_sel, &val, &label)?;
        }
        if let Ok(sel) = inst_sel.dyn_into::<HtmlSelectElement>() {
            sel.set_value(&state.borrow().selected_placement.to_string());
        }
    }

    if let Some(btn) = doc().get_element_by_id("native-rhizosphere-xray-toggle") {
        btn.set_attribute("aria-pressed", if lens.active { "true" } else { "false" })?;
        btn.set_text_content(Some(if lens.active {
            "Rhizosphere & Mycelium X-Ray Lens: Active (Cutaway)"
        } else {
            "Rhizosphere & Mycelium X-Ray Lens: Off"
        }));
    }

    let layers = compute_rhizosphere_layers(&lens, &entry);
    {
        let world_rc = lab.borrow().world.clone();
        let mut world = world_rc.borrow_mut();
        world.receipt["rhizosphere_lens"] = json!({
            "active": lens.active,
            "ground_opacity": layers.ground_opacity,
            "terrain_cutaway": layers.terrain_cutaway,
            "show_emf_overlay": lens.show_emf_overlay,
            "active_tiers": layers.active_tiers,
            "aboveground_url": layers.aboveground_url,
            "rhizosphere_url": layers.rhizosphere_url,
            "field_emf_url": layers.field_emf_url,
        });
    }

    if let Some(card_host) = doc().get_element_by_id("native-species-card") {
        let html = render_species_card_html_with_lens(&entry, &state64, &lens, distance_m);
        card_host.set_inner_html(&html);

        if let Some(xray_card_btn) = card_host
            .query_selector("[data-action='toggle-rhizosphere-xray']")
            .ok()
            .flatten()
        {
            let s = state.clone();
            let l = lab.clone();
            event(xray_card_btn.unchecked_ref(), "click", move |_| {
                toggle_rhizosphere_from_panel(&s, &l);
            })?;
        }
        if let Some(call_btn) = card_host
            .query_selector("[data-action='vocalize-species-call']")
            .ok()
            .flatten()
        {
            let qac_url = call_btn.get_attribute("data-qac-url").unwrap_or_default();
            let l = lab.clone();
            event(call_btn.unchecked_ref(), "click", move |_| {
                set_audio_opt_in(true);
                let (listener_pos, listener_yaw) = {
                    let world_rc = l.borrow().world.clone();
                    let w = world_rc.borrow();
                    let horiz = w.camera.pitch.cos() * w.camera.zoom;
                    (
                        [
                            w.camera.target[0] + w.camera.yaw.sin() * horiz,
                            w.camera.target[1] + w.camera.pitch.sin() * w.camera.zoom,
                            w.camera.target[2] + w.camera.yaw.cos() * horiz,
                        ],
                        w.camera.yaw,
                    )
                };
                let dispatch = vocalize_species_call_at(&qac_url, chosen_pos, listener_pos, listener_yaw);
                let world_rc = l.borrow().world.clone();
                world_rc.borrow_mut().receipt["spatial_audio_dispatch"] = json!({
                    "qac_url": dispatch.qac_url, "distance_m": dispatch.distance_m,
                    "gain": dispatch.gain, "attenuation_db": dispatch.attenuation_db,
                    "lowpass_hz": dispatch.lowpass_hz, "audible": dispatch.audible,
                    "status": dispatch.status,
                });
            })?;
        }
    }
    Ok(())
}
