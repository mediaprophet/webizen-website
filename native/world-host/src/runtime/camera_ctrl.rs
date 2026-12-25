//! Camera terrain clamping, spring-arm occlusion, Vibe evaluation, place navigation, and input.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;

#[inline]
pub(crate) fn wrap_angle_pi_f32(a: f32) -> f32 {
    if !a.is_finite() {
        return 0.0;
    }
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

pub(super) fn clamp_camera_to_ground_in_local_enu(c: &mut Camera) {
    if locomotion::current_regime() != ocs_frames::ScaleRegime::LocalEnu {
        return;
    }
    c.yaw = wrap_angle_pi_f32(c.yaw);
    let mode = locomotion::current_mode();
    let is_first_person_or_cockpit = ((mode == locomotion::MovementMode::WalkExplore
        || mode == locomotion::MovementMode::FlyGlide)
        && !locomotion::third_person_active())
        || play::is_interior_or_bonnet_vehicle_camera()
        || c.zoom <= 0.35;

    if is_first_person_or_cockpit {
        let min_floor = if locomotion::rhizosphere_xray_active() {
            0.05
        } else {
            (crate::camera_boundary::FIRST_PERSON_SAFETY_CLEARANCE_M).max(0.55)
        };
        let eye = crate::camera_boundary::orbit_eye_xyz(
            [c.target[0] as f64, c.target[1] as f64, c.target[2] as f64],
            c.yaw as f64,
            c.pitch as f64,
            c.zoom as f64,
        );
        let g_eye = terrain_grid::live_terrain_or_catchment_ground_at(eye[0], eye[2]);
        if g_eye.is_finite() && eye[1] < g_eye + min_floor {
            c.target[1] += ((g_eye + min_floor) - eye[1]) as f32;
        }
        return;
    }

    let min_pivot_margin = if locomotion::rhizosphere_xray_active() {
        -4.0
    } else {
        0.35
    };
    let g_target =
        terrain_grid::live_terrain_or_catchment_ground_at(c.target[0] as f64, c.target[2] as f64);
    if g_target.is_finite() && (c.target[1] as f64) < g_target + min_pivot_margin {
        c.target[1] = (g_target + min_pivot_margin) as f32;
    }
}

fn resolve_submitted_camera_pose(c: &Camera) -> (f32, f32, f32, [f32; 3]) {
    if locomotion::current_regime() != ocs_frames::ScaleRegime::LocalEnu {
        return (c.yaw, c.pitch, c.zoom, c.target);
    }
    let mode = locomotion::current_mode();
    let is_first_person_or_cockpit = ((mode == locomotion::MovementMode::WalkExplore
        || mode == locomotion::MovementMode::FlyGlide)
        && !locomotion::third_person_active())
        || play::is_interior_or_bonnet_vehicle_camera()
        || c.zoom <= 0.35;
    if is_first_person_or_cockpit {
        return (c.yaw, c.pitch, c.zoom, c.target);
    }

    if mode == locomotion::MovementMode::ObserveOrbit && !play::is_vehicle_active() {
        let clearance = if locomotion::rhizosphere_xray_active() {
            -4.0
        } else {
            0.65
        };
        let dist = (c.zoom as f64).max(0.4);
        let mut pitch = c.pitch as f64;
        let mut target = c.target;
        let eye = crate::camera_boundary::orbit_eye_xyz(
            [target[0] as f64, target[1] as f64, target[2] as f64],
            c.yaw as f64,
            pitch,
            dist,
        );
        let g_eye = terrain_grid::live_terrain_or_catchment_ground_at(eye[0], eye[2]);
        if g_eye.is_finite() && eye[1] < g_eye + clearance {
            let req_sin = (((g_eye + clearance) - target[1] as f64) / dist).clamp(-0.45, 0.96);
            pitch = pitch.max(req_sin.asin()).clamp(-0.45, 1.45);
            let eye2 = crate::camera_boundary::orbit_eye_xyz(
                [target[0] as f64, target[1] as f64, target[2] as f64],
                c.yaw as f64,
                pitch,
                dist,
            );
            let g_eye2 = terrain_grid::live_terrain_or_catchment_ground_at(eye2[0], eye2[2]);
            if g_eye2.is_finite() && eye2[1] < g_eye2 + clearance {
                target[1] += ((g_eye2 + clearance) - eye2[1]) as f32;
            }
        }
        return (c.yaw, pitch as f32, c.zoom, target);
    }

    let clearance = if locomotion::rhizosphere_xray_active() {
        crate::camera_boundary::RHIZOSPHERE_CAMERA_CLEARANCE_M
    } else {
        crate::camera_boundary::DEFAULT_CAMERA_GROUND_CLEARANCE_M
    };
    let obstacles = play::active_camera_obstacles_3d();
    let clamped = crate::camera_boundary::resolve_spring_arm_occlusion(
        [c.target[0] as f64, c.target[1] as f64, c.target[2] as f64],
        c.yaw as f64,
        c.pitch as f64,
        c.zoom as f64,
        clearance,
        &obstacles,
        terrain_grid::live_terrain_or_catchment_ground_at,
    );
    (
        c.yaw,
        clamped.pitch as f32,
        clamped.distance as f32,
        [
            clamped.target[0] as f32,
            clamped.target[1] as f32,
            clamped.target[2] as f32,
        ],
    )
}

pub(super) fn set_camera(w: &mut World) -> Result<(), JsValue> {
    clamp_camera_to_ground_in_local_enu(&mut w.camera);
    let (sub_yaw, sub_pitch, sub_zoom, sub_target) = resolve_submitted_camera_pose(&w.camera);
    if camera_director::is_transition_active() {
        let (target_eye, target_quat) =
            camera_director::orbit_camera_to_pose_6dof(sub_target, sub_yaw, sub_pitch, sub_zoom);
        let near_m = if sub_zoom <= 0.35 { 0.04 } else { 0.05 };
        camera_director::apply_pose_with_transition(
            &mut w.portal,
            w.last_frame.max(now()),
            target_eye,
            target_quat,
            45.0,
            near_m,
            w.reduced,
        );
        if !camera_director::is_transition_active() {
            return w.portal.set_camera_target(
                sub_yaw,
                sub_pitch,
                sub_zoom,
                sub_target[0],
                sub_target[1],
                sub_target[2],
            );
        }
        return Ok(());
    }
    w.portal.set_camera_target(
        sub_yaw,
        sub_pitch,
        sub_zoom,
        sub_target[0],
        sub_target[1],
        sub_target[2],
    )
}

pub(super) fn eval(w: &mut World, name: &str, args: &[Value]) -> Result<Value, JsValue> {
    policy::evaluate(&mut w.host, &w.source, name, args).map_err(err)
}

pub(super) fn place(w: &mut World, id: &str) -> Result<(), JsValue> {
    play::note_manual_camera_pan(false);
    let places = w.graph.places.clone();
    let chosen = eval(w, "select_place", &[places, json!(id)])?;
    let camera = Camera::place(&chosen).map_err(err)?;
    let rect = w.canvas.get_bounding_client_rect();
    let viewport = json!({"width":rect.width().max(1.),"height":rect.height().max(1.)});
    let aspect = rect.width().max(1.) / rect.height().max(1.);
    let fitted = eval(
        w,
        "fit_view",
        &[serde_json::to_value(camera).map_err(err)?, json!(aspect)],
    )?;
    let mut camera: Camera = serde_json::from_value(fitted).map_err(err)?;
    camera.yaw = wrap_angle_pi_f32(camera.yaw);
    camera.validate().map_err(err)?;
    w.receipt["framing_viewport"] = viewport;
    w.portal.set_camera_fov(45.0);
    w.goal = camera;
    if w.reduced {
        w.camera = w.goal.clone();
        set_camera(w)?;
    }
    text(
        "native-place-title",
        chosen["title"].as_str().unwrap_or("Explore"),
    );
    text(
        "native-place-description",
        chosen["description"].as_str().unwrap_or(""),
    );
    if let Some(a) = doc().get_element_by_id("native-reading") {
        let route = chosen["reading_route"]
            .as_str()
            .unwrap_or("/publication/reading.html");
        same_origin(route)?;
        a.set_attribute("href", route)?;
    }
    w.receipt["selected_place"] = json!(id);
    let is_orbital = id == "earth-solar-orbit"
        || w.goal.target[1] as f64 >= ocs_frames::LOCAL_TO_PLANETARY_M;
    if let Some(ewm) = w.ewm.as_mut() {
        let prev = ewm.abort.borrow_mut().take();
        stream::selection::abort_in_flight(prev.as_deref());
        ewm.selection.place_id = id.to_string();
        if is_orbital {
            ewm.enhancement_pending = false;
            ewm.place_volume_pending = false;
        } else {
            ewm.enhancement_pending = true;
            ewm.place_volume_pending = true;
        }
        w.receipt["ewm_live_place"] = json!(id);
        w.receipt["ewm_live_place_base"] = json!(ewm.catalog.live_place_base(id));
        w.receipt["ewm_unload"] = json!(stream::selection::V1_UNLOAD);
    }
    if is_orbital {
        let orbit_alt = celestial_bodies::EARTH_SOLAR_ORBIT_ALTITUDE_M;
        set_space_water_hidden(w, true)?;
        let flying_convertible = play::prepare_orbital_entry_from_place(orbit_alt);
        let _ = locomotion::set_mode(w, locomotion::MovementMode::FlyGlide)?;
        let perspective = locomotion::with_core_mut(|core| {
            core.pos = [0.0, orbit_alt, 0.0];
            core.eye_y = orbit_alt;
            core.yaw = 0.0;
            core.pitch = 0.18;
            core.regime = ocs_frames::select_regime_for_altitude_m(orbit_alt);
            if flying_convertible {
                core.set_third_person(true);
            } else {
                space_taxi::ensure_boarded_chase(core);
            }
            w.camera.yaw = core.yaw;
            w.camera.pitch = core.pitch;
            w.camera.zoom = if core.third_person {
                space_taxi::CHASE_ZOOM
            } else {
                space_taxi::COCKPIT_FIRST_PERSON_ZOOM
            };
            w.camera.target = [0.0, 0.20, 0.0];
            w.goal = w.camera.clone();
            core.last_camera_target = w.goal.target;
            core.perspective_str()
        });
        set_camera(w)?;
        let regime_str = locomotion::current_regime().as_str();
        w.receipt["movement_mode"] = json!(locomotion::MovementMode::FlyGlide.as_str());
        w.receipt["camera_perspective"] = json!(perspective);
        w.receipt["ocs_regime"] = json!(regime_str);
        if flying_convertible {
            let (craft_slug, craft_did) = play::convertible_craft_identity();
            w.receipt["boarded_craft"] = json!(craft_slug);
            w.receipt["boarded_craft_did"] = json!(craft_did);
            w.receipt["walk_avatar_hidden"] = json!(true);
            w.receipt["camera_parented_to_cabin"] = json!(true);
            w.receipt["camera_flourish_skipped"] = json!(w.reduced);
        } else {
            space_taxi::with_session(|session| {
                w.receipt["boarded_craft"] = json!(session.boarded_craft());
                w.receipt["boarded_craft_did"] = json!(session.boarded_craft_did());
                w.receipt["walk_avatar_hidden"] = json!(session.walk_avatar_hidden());
                w.receipt["camera_parented_to_cabin"] = json!(session.camera_parented_to_cabin());
                w.receipt["camera_flourish_skipped"] = json!(session.camera_flourish_skipped());
            });
        }
        if let Some(loc) = w.receipt.get_mut("locomotion").and_then(Value::as_object_mut) {
            loc.insert("mode".into(), json!(locomotion::MovementMode::FlyGlide.as_str()));
            loc.insert("altitude_m".into(), json!(orbit_alt));
            loc.insert("ocs_regime".into(), json!(regime_str));
            loc.insert("camera_perspective".into(), json!(perspective));
        } else {
            w.receipt["locomotion"] = json!({
                "mode": locomotion::MovementMode::FlyGlide.as_str(),
                "altitude_m": orbit_alt,
                "ocs_regime": regime_str,
                "camera_perspective": perspective,
            });
        }
    } else {
        set_space_water_hidden(w, false)?;
        play::on_terrestrial_place_selected();
        stream::request_coalesced_force_tick();
        if let Some(pos) = chosen["position"].as_array() {
            if pos.len() >= 3 {
                let x = pos[0].as_f64().unwrap_or(0.) as f32;
                let z = pos[2].as_f64().unwrap_or(0.) as f32;
                macros::travel_with_place(w, x, z)?;
            }
        }
        clamp_camera_to_ground_in_local_enu(&mut w.goal);
    }
    Ok(())
}

pub(super) fn camera_input(w: &mut World, kind: &str, dx: f32, dy: f32) -> Result<(), JsValue> {
    if !dx.is_finite() || !dy.is_finite() {
        return Ok(());
    }
    if kind == "pan" {
        play::note_manual_camera_pan(true);
    }
    let mut next = w.camera.clone();
    match kind {
        "orbit" => {
            next.yaw = wrap_angle_pi_f32(next.yaw - dx * 0.0052);
            next.pitch = (next.pitch + dy * 0.0048).clamp(-0.45, 1.45);
        }
        "zoom" => {
            let factor = (dy * 0.0011).exp();
            next.zoom = (next.zoom * factor).clamp(1.2, 4500.0);
        }
        "pan" => {
            let (sin_y, cos_y) = next.yaw.sin_cos();
            let scale = (next.zoom * 0.0015).max(0.004);
            let px = (-dx * cos_y - dy * sin_y) * scale;
            let pz = (dx * sin_y - dy * cos_y) * scale;
            let pan_bound = (next.zoom * 0.85).clamp(296.0, 2400.0);
            let old_g = terrain_grid::live_terrain_or_catchment_ground_at(
                next.target[0] as f64,
                next.target[2] as f64,
            );
            let agl = if old_g.is_finite() {
                (next.target[1] as f64 - old_g).clamp(0.45, 60.0)
            } else {
                1.2
            };
            let tx = (next.target[0] + px).clamp(-pan_bound, pan_bound);
            let tz = (next.target[2] + pz).clamp(-pan_bound, pan_bound);
            let new_g = terrain_grid::live_terrain_or_catchment_ground_at(tx as f64, tz as f64);
            let ty = if new_g.is_finite() {
                (new_g + agl) as f32
            } else {
                next.target[1]
            };
            next.target = [tx, ty, tz];
        }
        _ => {}
    }
    next.validate().map_err(err)?;
    clamp_camera_to_ground_in_local_enu(&mut next);
    w.camera = next;
    w.goal = w.camera.clone();
    w.portal.set_camera_fov(45.0);
    set_camera(w)
}
