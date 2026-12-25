//! Convertible craft flight, propulsion loader, orbital entry, warp toggle, and vehicle input publishing.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(crate) fn is_convertible_craft_flying() -> bool {
    PLAY_BRIDGE.with(|b| {
        b.try_borrow()
            .map(|br| br.convertible_craft.flight_enabled)
            .unwrap_or(false)
    })
}

pub(crate) fn convertible_craft_identity() -> (String, String) {
    PLAY_BRIDGE.with(|b| match b.try_borrow() {
        Ok(br) => {
            let spec = &br.convertible_craft.spec;
            (spec.craft_slug.clone(), spec.craft_did.clone())
        }
        Err(_) => {
            let d = crate::propulsion::CraftPropulsionSpec::default();
            (d.craft_slug, d.craft_did)
        }
    })
}

pub(crate) fn convertible_craft_hud_telemetry() -> (crate::propulsion::PropulsionStage, f64, bool) {
    let alt = super::super::locomotion::with_core_mut(|c| c.altitude_m());
    PLAY_BRIDGE.with(|b| match b.try_borrow() {
        Ok(br) => {
            let stage = br
                .convertible_craft
                .resolve_stage(br.convertible_craft.flight_enabled, alt);
            (
                stage,
                br.last_flight_speed_mps,
                br.convertible_craft.warp_engaged,
            )
        }
        Err(_) => (crate::propulsion::PropulsionStage::GroundDrive, 0.0, false),
    })
}

pub(crate) fn apply_drive_mouse_orbit(dx: f32, dy: f32) -> bool {
    if !is_vehicle_active() {
        return false;
    }
    let dyaw = -(dx as f64) * 0.0052;
    let dpitch = (dy as f64) * 0.0040;
    PLAY_BRIDGE.with(|b| {
        b.borrow_mut().vehicle_camera.apply_mouse_orbit(dyaw, dpitch);
    });
    true
}

pub(crate) fn apply_drive_wheel_zoom(dy: f32) -> bool {
    if !is_vehicle_active() {
        return false;
    }
    PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        let delta = (dy as f64 * 0.012).clamp(-1.8, 1.8);
        br.vehicle_camera.spec.chase_distance_m =
            (br.vehicle_camera.spec.chase_distance_m + delta).clamp(4.2, 16.0);
        br.vehicle_camera.spec.wide_tow_distance_m =
            (br.vehicle_camera.spec.wide_tow_distance_m + delta).clamp(6.8, 22.0);
    });
    true
}

pub(crate) fn proximity_interaction_hint(w: &World) -> Option<ProximityPrompt> {
    if is_vehicle_active() || is_convertible_craft_flying() || super::super::space_taxi::is_boarded() {
        return None;
    }
    let mode = super::super::locomotion::current_mode();
    if mode == MovementMode::ObserveOrbit
        || super::super::locomotion::current_regime() != ScaleRegime::LocalEnu
    {
        return None;
    }
    let (pos, _, _, _) = super::super::locomotion::walker_pose();
    let Some((car_dist, camper_dist, hitched, deployed, craft_title)) = PLAY_BRIDGE.with(|b| {
        let br = b.try_borrow().ok()?;
        let car_dy = pos[1] - br.vehicle.y;
        let cd = ((pos[0] - br.vehicle.x).powi(2)
            + car_dy * car_dy
            + (pos[2] - br.vehicle.z).powi(2))
        .sqrt();
        let td = if br.vehicle.trailer_present {
            let t_dy = pos[1] - br.vehicle.trailer.y;
            ((pos[0] - br.vehicle.trailer.x).powi(2)
                + t_dy * t_dy
                + (pos[2] - br.vehicle.trailer.z).powi(2))
            .sqrt()
        } else {
            f64::INFINITY
        };
        Some((
            cd,
            td,
            br.vehicle.trailer.hitch_attached,
            br.vehicle.camp_deployed,
            br.convertible_craft.spec.display_name.clone(),
        ))
    }) else {
        return None;
    };
    if car_dist < 6.0 {
        return Some(ProximityPrompt {
            key_badge: "F",
            label: format!("Drive {craft_title}"),
            sub_hint: "Press T inside to convert to Aero-Flight".into(),
            action_kind: "drive",
        });
    }
    if camper_dist < 6.0 {
        return Some(ProximityPrompt {
            key_badge: "K",
            label: if deployed {
                "Pack Solar Camp".into()
            } else {
                "Deploy Solar Camp".into()
            },
            sub_hint: if hitched {
                "Press G to unhitch trailer".into()
            } else {
                "Press G to hitch trailer".into()
            },
            action_kind: "camp",
        });
    }
    let origin = [pos[0] as f32, pos[1] as f32, pos[2] as f32];
    let nearest_sp = PLAY_BRIDGE.with(|b| {
        let br = b.try_borrow().ok()?;
        find_nearest_catchment_placement(origin, &br.placements, 8.5)
            .map(|(_, idx)| br.placements[idx].slug.clone())
    });
    if let Some(slug) = nearest_sp {
        let pretty = species_for_asset(w, &slug)
            .map(|s| s.vernacular_name.clone())
            .unwrap_or_else(|| slug.replace('-', " "));
        return Some(ProximityPrompt {
            key_badge: "E",
            label: format!("Inspect {pretty}"),
            sub_hint: "Ecology, botany & soundscape".into(),
            action_kind: "inspect",
        });
    }
    None
}

#[cfg(target_arch = "wasm32")]
pub(super) fn spawn_craft_propulsion_vibe_loader() {
    wasm_bindgen_futures::spawn_local(async move {
        let Ok(raw) = super::super::bytes("/world/craft-propulsion.vibe", 128 * 1024).await else {
            return;
        };
        let Ok(source) = String::from_utf8(raw) else {
            return;
        };
        let mut host = PoetSnapshot::default();
        if let Ok(val) = crate::policy::evaluate(&mut host, &source, "convertible_wagon_spec", &[])
        {
            if let Ok(spec) =
                serde_json::from_value::<crate::propulsion::CraftPropulsionSpec>(val)
            {
                PLAY_BRIDGE.with(|b| {
                    b.borrow_mut().convertible_craft.apply_vibe_spec(spec);
                });
            }
        }
    });
}

/// Called when navigating to `#earth-solar-orbit`: if the visitor was driving the convertible craft
/// (or already converted), smoothly transitions it into orbital flight and clears ground-pedal capture.
pub(crate) fn prepare_orbital_entry_from_place(orbit_alt: f64) -> bool {
    PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        let use_craft = br.vehicle.active || br.convertible_craft.flight_enabled;
        if use_craft {
            if br.vehicle.trailer.hitch_attached {
                let _ = br.vehicle.set_hitch_attached(false);
            }
            br.vehicle.active = false;
            br.vehicle_keys = VehicleKeyState::default();
            br.vehicle_pedal = VehicleInput::default();
            br.convertible_craft.flight_enabled = true;
            br.convertible_craft.conversion_t = 1.0;
        }
        let earth = super::super::celestial_bodies::composed_origin_world(
            &br.ocs_tree,
            super::super::celestial_bodies::FRAME_EARTH,
        )
        .unwrap_or_else(WorldPos64::zero);
        br.convertible_craft.space_pos_m =
            [earth.x, earth.y + orbit_alt * 0.22, earth.z + orbit_alt * 0.975];
        br.convertible_craft.space_seeded_for_heliocentric = true;
        br.convertible_craft.space_seeded_for_planetary = false;
        use_craft
    })
}

pub(crate) fn on_terrestrial_place_selected() {
    PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        br.convertible_craft.warp_engaged = false;
        br.convertible_craft.warp_bubble_t = 0.0;
        br.convertible_craft.space_seeded_for_heliocentric = false;
        br.convertible_craft.space_seeded_for_planetary = false;
        br.celestial_stream_attempted.clear();
        br.last_celestial_flush_s = -1.0;
        br.last_star_dome_render_s = -1.0;
    });
}

pub(super) fn toggle_warp_drive(desired: Option<bool>) {
    let alt = super::super::locomotion::with_core_mut(|c| c.altitude_m());
    let (can_warp, engaged, karman_m, warp_floor_m) = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        let karman_m = br.convertible_craft.spec.karman_line_m;
        let warp_floor_m = br.convertible_craft.spec.min_warp_altitude_m;
        let active_craft =
            br.convertible_craft.flight_enabled || super::super::space_taxi::is_boarded();
        if !active_craft || alt < warp_floor_m {
            br.convertible_craft.warp_engaged = false;
            return (false, false, karman_m, warp_floor_m);
        }
        let next = desired.unwrap_or(!br.convertible_craft.warp_engaged);
        br.convertible_craft.warp_engaged = next;
        (true, next, karman_m, warp_floor_m)
    });
    if !can_warp {
        text(
            "native-world-status",
            &format!(
                "Climb above {:.1} km altitude before engaging the Alcubierre warp bubble.",
                warp_floor_m / 1_000.0
            ),
        );
    } else if engaged {
        text(
            "native-world-status",
            "Alcubierre warp bubble ENGAGED — superluminal interplanetary cruise active (WASD steer, B to drop out of warp).",
        );
    } else {
        text(
            "native-world-status",
            if alt >= karman_m {
                "Dropped out of warp — Xenon Hall-effect ion thrusters active."
            } else {
                "Dropped out of warp — atmospheric aero-thrusters active."
            },
        );
    }
}

pub(crate) fn toggle_convertible_craft_flight(state: &Shared, desired: Option<bool>) {
    let regime = super::super::locomotion::current_regime();
    let cur_flying = is_convertible_craft_flying();
    let target = desired.unwrap_or(!cur_flying);
    if target == cur_flying {
        return;
    }
    if target {
        let (rig, unhitched_camper, craft_name) = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let was_hitched = br.vehicle.trailer.hitch_attached;
            if was_hitched {
                let _ = br.vehicle.set_hitch_attached(false);
            }
            br.vehicle.active = false;
            br.vehicle_keys = VehicleKeyState::default();
            br.vehicle_pedal = VehicleInput::default();
            br.convertible_craft.flight_enabled = true;
            br.convertible_craft.warp_engaged = false;
            (
                br.vehicle.clone(),
                was_hitched,
                br.convertible_craft.spec.display_name.clone(),
            )
        });
        if let Ok(mut w) = state.try_borrow_mut() {
            let start_y = rig.y + 1.45;
            super::super::locomotion::with_core_mut(|core| {
                core.pos = [rig.x, start_y, rig.z];
                core.eye_y = start_y;
                core.yaw = rig.yaw as f32;
                core.pitch = 0.16;
                core.set_third_person(true);
                core.mode = MovementMode::FlyGlide;
                w.camera.yaw = core.yaw;
                w.camera.pitch = core.pitch;
                w.camera.zoom = super::super::space_taxi::CHASE_ZOOM;
                w.camera.target = [rig.x as f32, (start_y + 0.15) as f32, rig.z as f32];
                w.goal = w.camera.clone();
                core.last_camera_target = w.camera.target;
            });
            let _ = set_camera(&mut w);
            super::super::ui::sync_mode_ui(MovementMode::FlyGlide, rhizosphere_xray_active());
        }
        publish_vehicle_state(&rig);
        text(
            "native-world-status",
            &if unhitched_camper {
                format!(
                    "Camper safely unhitched — {craft_name} converting to Aero-Orbital Flight! Space/C climb/descend, WASD fly, B Warp (>2.5 km), T Road Mode."
                )
            } else {
                format!(
                    "{craft_name} converting to Aero-Orbital Flight! Space/C climb/descend, WASD fly, Ion >80 km, B Warp, T Road Mode."
                )
            },
        );
    } else {
        if regime != ScaleRegime::LocalEnu {
            text(
                "native-world-status",
                "Descend below 10 km into the terrestrial atmosphere (or select Field Studio) before retracting flight pods to Road Mode.",
            );
            return;
        }
        let (core_pos, core_yaw) = super::super::locomotion::with_core_mut(|c| (c.pos, c.yaw));
        let (rig, craft_name) = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let gy = live_ground_at(core_pos[0], core_pos[2], br.drive_region.as_deref());
            br.convertible_craft.flight_enabled = false;
            br.convertible_craft.warp_engaged = false;
            br.convertible_craft.warp_bubble_t = 0.0;
            br.vehicle.x = core_pos[0];
            br.vehicle.z = core_pos[2];
            br.vehicle.yaw = core_yaw as f64;
            br.vehicle.recover_upright(gy);
            br.vehicle.active = true;
            let rig = br.vehicle.clone();
            br.vehicle_camera.snap_to_rig(&rig);
            (rig, br.convertible_craft.spec.display_name.clone())
        });
        if let Ok(mut w) = state.try_borrow_mut() {
            let _ = super::super::locomotion::set_mode(&mut w, MovementMode::DriveVehicle);
            let _ = apply_vehicle_scene_placements(&mut w, &rig);
            apply_vehicle_camera(&mut w, &rig);
            flush_resident_instances(&mut w);
            super::super::ui::sync_mode_ui(MovementMode::DriveVehicle, rhizosphere_xray_active());
        }
        publish_vehicle_state(&rig);
        text(
            "native-world-status",
            &format!(
                "Aero-nacelles & hover pods retracting — {craft_name} back on road tyres! Press T anytime to convert to flight."
            ),
        );
    }
}

pub(super) fn combined_vehicle_input(keys: VehicleKeyState, pedal: VehicleInput) -> VehicleInput {
    let key_throttle: f64 = if keys.throttle { 1.0 } else { 0.0 };
    let key_brake: f64 = if keys.brake { 1.0 } else { 0.0 };
    let key_steer: f64 = (if keys.right { 1.0 } else { 0.0 }) - (if keys.left { 1.0 } else { 0.0 });
    VehicleInput {
        throttle: key_throttle.max(pedal.throttle.clamp(0.0, 1.0)),
        brake: key_brake.max(pedal.brake.clamp(0.0, 1.0)),
        steer: if key_steer.abs() > 0.01 {
            key_steer
        } else {
            pedal.steer.clamp(-1.0, 1.0)
        },
        handbrake: keys.handbrake || pedal.handbrake,
    }
}

pub(super) fn publish_vehicle_state(rig: &VehicleRig) {
    publish_vehicle_state_with_policy(rig, true);
}

/// Throttled (`>= 100 ms` `10 Hz` interval unless `force_discrete == true`) vehicle telemetry
/// publisher so `js_sys::JSON::parse` never runs at `60 Hz` (`WP-44`).
pub(super) fn publish_vehicle_state_with_policy(rig: &VehicleRig, force_discrete: bool) {
    let now_ms = js_sys::Date::now();
    let should_emit = PLAY_BRIDGE.with(|b| {
        let Ok(mut br) = b.try_borrow_mut() else {
            return None;
        };
        if !force_discrete && (now_ms - br.last_vehicle_publish_ms) < 100.0 {
            return None;
        }
        br.last_vehicle_publish_ms = now_ms;
        Some((br.active_tile_id.clone(), br.floating_origin.anchor_enu))
    });
    let Some((active_tile, floating_origin_enu)) = should_emit else {
        return;
    };
    let payload = rig.telemetry_snapshot(active_tile.as_deref(), floating_origin_enu);
    if let Some(win) = web_sys::window() {
        if let Ok(parsed) = js_sys::JSON::parse(&payload.to_string()) {
            let _ = js_sys::Reflect::set(&win, &"__webizenVehicleState".into(), &parsed);
        }
    }
}


