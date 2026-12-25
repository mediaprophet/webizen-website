//! Guided ecological tour stops, manifold bookmarks, hash navigation, and Star Taxi pad shortcut.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::drawers::set_active_top_drawer;
use super::events_sky::{apply_atmosphere_spec, apply_time_of_day, emit_custom_event};
use super::hud_sync::sync_dynamic_hud;
use super::state::{clean_label, is_driving_now};
use super::touch_controls::clear_drive_touch_inputs;

pub(super) fn apply_initial_hash_tour_stop(state: &Shared) -> Result<(), JsValue> {
    let Some(win) = web_sys::window() else {
        return Ok(());
    };
    let loc = win.location();
    let hash = loc.hash().unwrap_or_default();
    let requested = hash.trim_start_matches('#');
    let search = loc.search().unwrap_or_default();
    let query_stop = search
        .trim_start_matches('?')
        .split('&')
        .filter_map(|p| p.split_once('='))
        .find_map(|(k, v)| if k == "stop" { Some(v) } else { None });
    let canvas_spawn = doc()
        .get_element_by_id("native-world")
        .and_then(|c| {
            c.get_attribute("data-default-spawn")
                .filter(|s| !s.trim().is_empty() && s != "field-studio")
                .or_else(|| c.get_attribute("data-place-uri"))
        });

    let candidate = if !requested.is_empty() {
        Some(requested.to_string())
    } else if let Some(qs) = query_stop {
        Some(qs.to_string())
    } else {
        canvas_spawn
    };

    if let Some(ref slug) = candidate {
        if let Some(stop) = super::super::instruments::species::find_tour_stop(slug) {
            if stop.id != "campsite-clearing" || !requested.is_empty() {
                apply_tour_stop(&mut state.borrow_mut(), stop)?;
            }
        }
    }
    sync_construct_manifold_pills();
    Ok(())
}

pub(super) fn apply_location_hash_manifold(state: &Shared) {
    let Some(win) = web_sys::window() else {
        return;
    };
    let hash = win.location().hash().unwrap_or_default();
    let requested = hash.trim_start_matches('#');
    if requested.is_empty() {
        return;
    }
    if requested == "native-proof-lab" || requested == "lab" {
        if let Some(lab) = doc().get_element_by_id("native-proof-lab") {
            let _ = lab.remove_attribute("hidden");
            let _ = lab.set_attribute("open", "");
        }
        return;
    }
    if super::super::space_taxi::is_boarded() && requested != "earth-solar-orbit" {
        if let Ok(mut w) = state.try_borrow_mut() {
            let _ = super::super::space_taxi::try_alight_world(&mut w);
        }
    }
    if let Some(stop) = super::super::instruments::species::find_tour_stop(requested) {
        if let Ok(mut w) = state.try_borrow_mut() {
            let _ = apply_tour_stop(&mut w, stop);
        }
        sync_construct_manifold_pills();
        sync_dynamic_hud(state);
        return;
    }
    let has_place = state
        .try_borrow()
        .ok()
        .and_then(|w| {
            w.graph
                .places
                .as_array()
                .map(|arr| arr.iter().any(|p| p["id"].as_str() == Some(requested)))
        })
        .unwrap_or(false);
    if has_place {
        if let Ok(mut w) = state.try_borrow_mut() {
            if super::super::space_taxi::is_boarded() {
                let _ = super::super::space_taxi::try_alight_world(&mut w);
            }
            let _ = super::super::locomotion::set_mode(
                &mut w,
                super::super::locomotion::MovementMode::ObserveOrbit,
            );
            let _ = place(&mut w, requested);
            apply_time_of_day(
                &mut w,
                super::super::instruments::species::current_time_of_day(),
            );
        }
        sync_construct_manifold_pills();
        sync_dynamic_hud(state);
    }
}

pub(super) fn sync_construct_manifold_pills() {
    let active = {
        #[cfg(target_arch = "wasm32")]
        {
            super::super::explorer_ui::current_manifold_id()
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            "M2"
        }
    };
    let d = doc();
    for id in ["M0", "M1", "M2"] {
        if let Some(btn) = d.get_element_by_id(&format!("native-manifold-{id}")) {
            let is_cur = id == active;
            let _ = btn.set_attribute("aria-pressed", if is_cur { "true" } else { "false" });
            let _ = btn.set_attribute("aria-current", if is_cur { "page" } else { "false" });
        }
    }
    let active_region_slug = match active {
        "M0" => "earth-solar-orbit",
        "M1" => "community-grounds",
        _ => "field-studio",
    };
    if let Ok(nodes) = d.query_selector_all("header a[data-region-nav]") {
        for i in 0..nodes.length() {
            if let Some(el) = nodes.item(i).and_then(|n| n.dyn_into::<Element>().ok()) {
                let is_cur =
                    el.get_attribute("data-region-nav").as_deref() == Some(active_region_slug);
                if is_cur {
                    let _ = el.set_attribute("aria-current", "page");
                } else {
                    let _ = el.remove_attribute("aria-current");
                }
            }
        }
    }
}

pub(super) fn navigate_manifold_href(href: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        super::super::explorer_ui::navigate_to_manifold(href);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(win) = web_sys::window() {
            let _ = win.location().assign(href);
        }
    }
}

pub(super) fn handle_star_taxi_pad_button(state: &Shared) {
    if super::super::space_taxi::is_boarded() {
        if let Ok(mut w) = state.try_borrow_mut() {
            let _ = super::super::space_taxi::try_alight_world(&mut w);
        }
        set_active_top_drawer(None, false);
        sync_dynamic_hud(state);
        return;
    }

    let (pos, _, _, _) = super::super::locomotion::walker_pose();
    let on_foot =
        super::super::locomotion::current_mode() == super::super::locomotion::MovementMode::WalkExplore;
    if on_foot && super::super::space_taxi::near_visitor(pos[0], pos[2]) {
        if let Ok(mut w) = state.try_borrow_mut() {
            let _ = super::super::space_taxi::try_board_world(&mut w);
        }
        set_active_top_drawer(None, false);
        #[cfg(target_arch = "wasm32")]
        super::super::explorer_ui::close_drawer();
        sync_dynamic_hud(state);
        return;
    }

    if is_driving_now() {
        clear_drive_touch_inputs();
        emit_custom_event(
            "webizen:drive-toggle",
            &json!({ "active": false, "source": "star-taxi-pad" }),
        );
    }
    let pad_x = super::super::space_taxi::TAXI_PARK_X;
    let pad_z = super::super::space_taxi::TAXI_PARK_Z - 2.4;
    let ground = super::super::locomotion::catchment_height_at(pad_x, pad_z);
    if let Ok(mut w) = state.try_borrow_mut() {
        super::super::locomotion::place_walker_at(
            &mut w,
            pad_x,
            ground,
            pad_z,
            std::f32::consts::PI,
            true,
        );
    }
    text(
        "native-world-status",
        "At the OCS Star Taxi pad — press E to board cabin or 3 / Fly to ascend.",
    );
    set_active_top_drawer(None, false);
    sync_dynamic_hud(state);
}

pub(super) fn apply_tour_stop(
    w: &mut World,
    stop: &super::super::instruments::species::EcologicalTourStop,
) -> Result<(), JsValue> {
    use super::super::instruments::species::{
        current_time_of_day, mark_species_discovered, resolve_atmosphere_for_altitude,
        ECOLOGICAL_TOUR_STOPS,
    };
    use super::super::locomotion::{set_mode, set_rhizosphere_xray, MovementMode};

    let mode = MovementMode::from_str(stop.movement_mode).unwrap_or(MovementMode::ObserveOrbit);
    let _ = set_mode(w, mode)?;

    let alt_m = stop.altitude_m.unwrap_or_else(|| {
        let ground = super::super::locomotion::terrain_datum_at(
            stop.target[0] as f64,
            stop.target[2] as f64,
        );
        (stop.target[1] as f64 - ground).max(0.0)
    });

    if stop.id == "earth-solar-orbit" || stop.ocs_regime != "LocalEnu" {
        if let Some(ewm) = w.ewm.as_mut() {
            let prev = ewm.abort.borrow_mut().take();
            super::super::stream::selection::abort_in_flight(prev.as_deref());
            ewm.selection.place_id = stop.id.to_string();
            ewm.enhancement_pending = false;
            ewm.place_volume_pending = false;
        }
        super::super::set_space_water_hidden(w, true)?;
        let flying_convertible = super::super::play::prepare_orbital_entry_from_place(alt_m);
        let _ = super::super::locomotion::set_mode(w, MovementMode::FlyGlide)?;
        let perspective = super::super::locomotion::with_core_mut(|core| {
            core.pos = [0.0, alt_m, 0.0];
            core.eye_y = alt_m;
            core.yaw = stop.yaw;
            core.pitch = stop.pitch;
            core.regime = super::super::ocs_frames::select_regime_for_altitude_m(alt_m);
            if flying_convertible {
                core.set_third_person(true);
            } else {
                super::super::space_taxi::ensure_boarded_chase(core);
            }
            w.camera.yaw = core.yaw;
            w.camera.pitch = core.pitch;
            w.camera.zoom = if core.third_person {
                super::super::space_taxi::CHASE_ZOOM
            } else {
                super::super::space_taxi::COCKPIT_FIRST_PERSON_ZOOM
            };
            w.camera.target = [0.0, 0.20, 0.0];
            w.goal = w.camera.clone();
            core.last_camera_target = w.goal.target;
            core.perspective_str()
        });
        set_camera(w)?;
        w.portal.invalidate_temporal_history();
        let regime_str = super::super::locomotion::current_regime().as_str();
        w.receipt["movement_mode"] = json!(MovementMode::FlyGlide.as_str());
        w.receipt["camera_perspective"] = json!(perspective);
        w.receipt["ocs_regime"] = json!(regime_str);
    } else {
        super::super::set_space_water_hidden(w, false)?;
        w.goal.target = stop.target;
        w.goal.yaw = stop.yaw;
        w.goal.pitch = stop.pitch;
        w.goal.zoom = stop.zoom;
        if w.reduced {
            w.camera = w.goal.clone();
            set_camera(w)?;
            w.portal.invalidate_temporal_history();
        }
    }

    let _ = set_rhizosphere_xray(w, stop.activate_rhizosphere);
    if let Some(slug) = stop.focus_species_slug {
        mark_species_discovered(slug);
    }

    let atmo = resolve_atmosphere_for_altitude(current_time_of_day(), alt_m);
    apply_atmosphere_spec(w, atmo);

    let ocs_tree = super::super::ocs_frames::OcsFrameTree::default_webizen_cosmos();
    let earth_node = ocs_tree.get("did:q42:cosmos:earth");
    let sun_node = ocs_tree.get("did:q42:cosmos:sun");
    w.receipt["tour_stop"] = json!({
        "id": stop.id,
        "title": stop.title,
        "zone_label": stop.zone_label,
        "movement_mode": stop.movement_mode,
        "rhizosphere_xray": stop.activate_rhizosphere,
        "ocs_regime": stop.ocs_regime,
        "altitude_m": alt_m,
        "focus_species": stop.focus_species_slug,
    });
    w.receipt["ocs_frame_context"] = json!({
        "epoch_tdb": ocs_tree.epoch_tdb,
        "active_regime": stop.ocs_regime,
        "earth_id": earth_node.map(|n| n.id.as_str()),
        "sun_id": sun_node.map(|n| n.id.as_str()),
    });

    for candidate in ECOLOGICAL_TOUR_STOPS {
        let btn_id = format!("native-tour-stop-{}", candidate.id);
        if let Some(btn) = doc().get_element_by_id(&btn_id) {
            let _ = btn.set_attribute(
                "aria-pressed",
                if candidate.id == stop.id { "true" } else { "false" },
            );
        }
    }

    text("native-world-status", clean_label(stop.summary_en_au));
    emit_custom_event(
        "webizen:tour-stop",
        &json!({
            "id": stop.id,
            "title": stop.title,
            "ocs_regime": stop.ocs_regime,
            "movement_mode": stop.movement_mode,
            "rhizosphere_xray": stop.activate_rhizosphere,
            "target": stop.target,
            "altitude_m": alt_m,
            "focus_species": stop.focus_species_slug,
        }),
    );
    Ok(())
}
