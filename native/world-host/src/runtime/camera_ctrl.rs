// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Single-owner camera ground clearance, 5-ray spring-arm occlusion, `Hor+` FOV,
//! non-ratcheting orbit pan (`0.25 m .. 400,000 km`), Vibe evaluation, and place navigation.

use super::*;

#[inline]
pub(crate) fn wrap_angle_pi_f32(a: f32) -> f32 {
    camera_director::wrap_angle_pi_f32(a)
}

fn slope_padded_clearance(base_clearance: f64, x: f64, z: f64) -> f64 {
    let ny = terrain_grid::live_terrain_normal_at(x, z)
        .map(|n| (n[1] as f64).clamp(0.25, 1.0))
        .unwrap_or(1.0);
    base_clearance + (1.0 - ny) * 0.45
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
        let base_floor = if locomotion::rhizosphere_xray_active() {
            0.05
        } else {
            crate::camera_boundary::FIRST_PERSON_SAFETY_CLEARANCE_M.max(0.12)
        };
        let eye = crate::camera_boundary::orbit_eye_xyz(
            [c.target[0] as f64, c.target[1] as f64, c.target[2] as f64],
            c.yaw as f64,
            c.pitch as f64,
            c.zoom as f64,
        );
        let min_floor = slope_padded_clearance(base_floor, eye[0], eye[2]);
        let g_eye = terrain_grid::live_terrain_or_catchment_ground_at(eye[0], eye[2]);
        if g_eye.is_finite() && eye[1] < g_eye + min_floor {
            c.target[1] += ((g_eye + min_floor) - eye[1]) as f32;
        }
        return;
    }

    let min_pivot_margin = if locomotion::rhizosphere_xray_active() {
        -4.0
    } else {
        slope_padded_clearance(0.45, c.target[0] as f64, c.target[2] as f64)
    };
    let g_target =
        terrain_grid::live_terrain_or_catchment_ground_at(c.target[0] as f64, c.target[2] as f64);
    if g_target.is_finite() && (c.target[1] as f64) < g_target + min_pivot_margin {
        c.target[1] = (g_target + min_pivot_margin) as f32;
    }
}

fn resolve_submitted_camera_pose(
    c: &Camera,
    dt_s: f32,
    reduced: bool,
) -> (f32, f32, f32, [f32; 3], bool, u8) {
    if locomotion::current_regime() != ocs_frames::ScaleRegime::LocalEnu {
        return (c.yaw, c.pitch, c.zoom, c.target, false, 0);
    }
    let mode = locomotion::current_mode();
    let is_first_person_or_cockpit = ((mode == locomotion::MovementMode::WalkExplore
        || mode == locomotion::MovementMode::FlyGlide)
        && !locomotion::third_person_active())
        || play::is_interior_or_bonnet_vehicle_camera()
        || c.zoom <= 0.35;
    if is_first_person_or_cockpit {
        return (c.yaw, c.pitch, c.zoom, c.target, false, 0);
    }

    let base_clearance = if locomotion::rhizosphere_xray_active() {
        crate::camera_boundary::RHIZOSPHERE_CAMERA_CLEARANCE_M as f32
    } else {
        crate::camera_boundary::DEFAULT_CAMERA_GROUND_CLEARANCE_M.max(0.55) as f32
    };
    let obstacles = play::active_camera_obstacles_3d();
    // 5-ray damped spring-arm occlusion (`QuadBvh64` + OBB/cylinder + terrain, ZERO pitch whip!).
    let arm = camera_director::with_director_mut(|dir| {
        dir.spring_arm.resolve(
            c.target,
            c.yaw,
            c.pitch,
            c.zoom,
            base_clearance,
            dt_s,
            reduced,
            &obstacles,
            |orig, ray_dir, max_t| {
                play::physics::raycast_world_bvh(orig, ray_dir, max_t).map(|(_, toi, _)| toi)
            },
            |x, z| {
                let g = terrain_grid::live_terrain_or_catchment_ground_at(x, z);
                if locomotion::rhizosphere_xray_active() {
                    g
                } else {
                    g + slope_padded_clearance(0.0, x, z)
                }
            },
        )
    });
    let mut final_dist = arm.distance_m;
    if !locomotion::rhizosphere_xray_active() && final_dist > 1.0 {
        let eye = crate::camera_boundary::orbit_eye_xyz(
            [c.target[0] as f64, c.target[1] as f64, c.target[2] as f64],
            c.yaw as f64,
            c.pitch as f64,
            final_dist as f64,
        );
        if let Some((t_hit, _)) = terrain_grid::raycast_live_terrain(
            [c.target[0] as f64, c.target[1] as f64, c.target[2] as f64],
            eye,
        ) {
            final_dist = (final_dist * (t_hit as f32 - 0.04).max(0.0)).max(0.55);
        }
    }
    (c.yaw, c.pitch, final_dist, c.target, arm.occluded, arm.hit_ray_count)
}

pub(super) fn set_camera(w: &mut World) -> Result<(), JsValue> {
    clamp_camera_to_ground_in_local_enu(&mut w.camera);
    let now_ms = now();
    let dt_s = if w.last_frame > 0.0 && now_ms > w.last_frame {
        ((now_ms - w.last_frame) * 0.001).clamp(0.001, 0.05) as f32
    } else {
        (1.0 / 64.0) as f32
    };
    let (sub_yaw, sub_pitch, sub_zoom, sub_target, occluded, hit_rays) =
        resolve_submitted_camera_pose(&w.camera, dt_s, w.reduced);
    let (vw, vh) = camera_director::canvas_viewport_dims(&w.canvas);
    let (fov_y_deg, _) = camera_director::resolve_hor_plus_fov(vw, vh, 45.0);
    let near_m = if sub_zoom <= 0.35 {
        0.04
    } else if sub_zoom > 50_000.0 {
        (sub_zoom * 1.0e-4).clamp(1.0, 50_000.0)
    } else {
        0.05
    };
    let far_m = (sub_zoom * 80.0).clamp(250_000.0, 1.0e9);
    w.portal.set_camera_fov(fov_y_deg);
    w.portal.set_camera_near_plane(near_m);
    w.portal.set_camera_far_plane(far_m);

    let (target_eye, target_quat) =
        camera_director::orbit_camera_to_pose_6dof(sub_target, sub_yaw, sub_pitch, sub_zoom);
    let cam_mode = match locomotion::current_mode() {
        locomotion::MovementMode::ObserveOrbit => camera_director::CameraMode::ObserveOrbit,
        locomotion::MovementMode::WalkExplore => {
            if locomotion::third_person_active() {
                camera_director::CameraMode::ThirdPersonShoulder
            } else {
                camera_director::CameraMode::FirstPersonWalk
            }
        }
        locomotion::MovementMode::FlyGlide => camera_director::CameraMode::Flight6Dof,
        locomotion::MovementMode::DriveVehicle => camera_director::CameraMode::VehicleChase,
    };
    camera_director::with_director_mut(|d| {
        d.record_frame_telemetry(
            cam_mode,
            target_eye,
            target_quat,
            sub_yaw,
            sub_pitch,
            sub_zoom,
            fov_y_deg,
            vw,
            vh,
            near_m,
            far_m,
            occluded,
            hit_rays,
            0.0,
            if cam_mode == camera_director::CameraMode::FirstPersonWalk { 0.0 } else { sub_zoom },
        );
    });

    if camera_director::is_transition_active() {
        camera_director::apply_pose_with_transition(
            &mut w.portal,
            w.last_frame.max(now_ms),
            target_eye,
            target_quat,
            fov_y_deg,
            near_m,
            w.reduced,
        );
        if !camera_director::is_transition_active() {
            let res = w.portal.set_camera_target(
                sub_yaw,
                sub_pitch,
                sub_zoom,
                sub_target[0],
                sub_target[1],
                sub_target[2],
            );
            camera_director::publish_camera_telemetry();
            return res;
        }
        return Ok(());
    }
    let res = w.portal.set_camera_target(
        sub_yaw,
        sub_pitch,
        sub_zoom,
        sub_target[0],
        sub_target[1],
        sub_target[2],
    );
    camera_director::publish_camera_telemetry();
    res
}

pub(super) fn eval(w: &mut World, name: &str, args: &[Value]) -> Result<Value, JsValue> {
    policy::evaluate(&mut w.host, &w.source, name, args).map_err(err)
}

pub(super) fn place(w: &mut World, id: &str) -> Result<(), JsValue> {
    play::note_manual_camera_pan(false);
    let places = w.graph.places.clone();
    let chosen = eval(w, "select_place", &[places, json!(id)])?;
    let camera = Camera::place(&chosen).map_err(err)?;
    let (vw, vh) = camera_director::canvas_viewport_dims(&w.canvas);
    let viewport = json!({"width": vw, "height": vh});
    let aspect = (vw / vh.max(1.0)) as f64;
    let fitted = eval(
        w,
        "fit_view",
        &[serde_json::to_value(camera).map_err(err)?, json!(aspect)],
    )?;
    let mut camera: Camera = serde_json::from_value(fitted).map_err(err)?;
    camera.yaw = wrap_angle_pi_f32(camera.yaw);
    camera.validate().map_err(err)?;
    w.receipt["framing_viewport"] = viewport;
    let (fov_y, _) = camera_director::resolve_hor_plus_fov(vw, vh, 45.0);
    w.portal.set_camera_fov(fov_y);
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
        if !play::is_vehicle_active() {
            if let Some(pos) = chosen["position"].as_array() {
                if pos.len() >= 3 {
                    let x = pos[0].as_f64().unwrap_or(0.) as f32;
                    let z = pos[2].as_f64().unwrap_or(0.) as f32;
                    macros::travel_with_place(w, x, z)?;
                }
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
            next.pitch = (next.pitch + dy * 0.0048).clamp(-1.45, 1.48);
        }
        "zoom" => {
            // Full scale zoom: 0.25 m macro to 400,000 km lunar orbit (`REQ-SIM-03`).
            next.zoom = camera_director::apply_orbit_zoom(next.zoom, dy);
        }
        "pan" => {
            // Non-ratcheting yaw-aligned orbit pan (`REQ-SIM-03`).
            next.target = camera_director::compute_yaw_aligned_orbit_pan(
                next.target,
                next.yaw,
                next.zoom,
                dx,
                dy,
            );
        }
        _ => {}
    }
    if ![
        next.yaw,
        next.pitch,
        next.zoom,
        next.target[0],
        next.target[1],
        next.target[2],
    ]
    .iter()
    .all(|v| v.is_finite())
        || next.zoom < camera_director::ORBIT_ZOOM_MIN_M
        || next.zoom > camera_director::ORBIT_ZOOM_MAX_M
    {
        return Err(err("Invalid camera input state"));
    }
    clamp_camera_to_ground_in_local_enu(&mut next);
    w.camera = next;
    w.goal = w.camera.clone();
    set_camera(w)
}
