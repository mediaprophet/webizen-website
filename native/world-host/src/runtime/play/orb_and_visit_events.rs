//! Subject-aware anatomy, Radial Context Orb, Star Taxi camera, and Field Guide visit listeners plus vehicle controls installer.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(super) fn install_vehicle_controls(state: &Shared) -> Result<(), JsValue> {
    let Some(win) = web_sys::window() else {
        return Ok(());
    };
    PLAY_BRIDGE.with(|b| publish_vehicle_state(&b.borrow().vehicle));
    spawn_craft_propulsion_vibe_loader();
    install_keyboard_listeners(state, &win)?;
    install_vehicle_event_listeners(state, &win)?;
    install_dynamic_pack_listeners(state, &win)?;
    install_world_config_listeners(state, &win)?;
    install_orb_and_visit_listeners(state, &win)?;
    continuum_open_earth_hooks::install_continuum_and_open_earth_hooks(state, &win)?;
    Ok(())
}

pub(super) fn install_orb_and_visit_listeners(state: &Shared, win: &web_sys::Window) -> Result<(), JsValue> {
    // Subject-Aware Anatomy CustomEvents:
    // - webizen:anatomy-toggle (+ legacy webizen:anatomy-xray-toggle)
    // - webizen:anatomy-select-organ (streams discrete humancentrichealth .10d organ onto Tim)
    for ev_name in ["webizen:anatomy-toggle", "webizen:anatomy-xray-toggle"] {
        let s_anat = state.clone();
        event(win.unchecked_ref(), ev_name, move |e| {
            let detail = event_detail(&e);
            let desired_active = detail.as_ref().and_then(|d| detail_bool(d, "active"));
            let explicit_subject = detail
                .as_ref()
                .and_then(|d| detail_str(d, "subject_id").or_else(|| detail_str(d, "subject")));
            let explicit_organ = detail.as_ref().and_then(|d| detail_str(d, "organ"));
            apply_subject_aware_anatomy(&s_anat, desired_active, explicit_subject, explicit_organ);
        })?;
    }

    let s_organ = state.clone();
    event(win.unchecked_ref(), "webizen:anatomy-select-organ", move |e| {
        let detail = event_detail(&e);
        let organ = detail
            .as_ref()
            .and_then(|d| detail_str(d, "organ").or_else(|| detail_str(d, "id")))
            .unwrap_or_else(|| "whole-body-ecorche".to_string());
        apply_subject_aware_anatomy(
            &s_organ,
            Some(true),
            Some(EXPLORER_TIM_SUBJECT_ID.to_string()),
            Some(organ),
        );
    })?;

    // Poet Radial Context Orb Action Handler: executes contextual 3D object actions
    // dispatched from the Radial Context Orb (`webizen:orb-action`).
    let s_orb = state.clone();
    event(win.unchecked_ref(), "webizen:orb-action", move |e| {
        let Some(detail) = event_detail(&e) else {
            return;
        };
        let action = detail_str(&detail, "action")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        let asset_id = detail_str(&detail, "asset_id").unwrap_or_default();
        let label = detail_str(&detail, "label").unwrap_or_default();
        match action.as_str() {
            "drive" => {
                set_vehicle_active(&s_orb, Some(true));
            }
            "hitch" => {
                let (was_hitched, too_far, attached, rig) = PLAY_BRIDGE.with(|b| {
                    let mut br = b.borrow_mut();
                    let was_hitched = br.vehicle.trailer.hitch_attached;
                    let dist_to_trailer = if !br.vehicle.trailer_present {
                        f64::INFINITY
                    } else if br.vehicle.active {
                        br.vehicle.hitch_distance_m()
                    } else {
                        let car_d = br.vehicle.hitch_distance_m();
                        if current_mode() == MovementMode::WalkExplore {
                            let (pos, _, _, _) = super::super::locomotion::walker_pose();
                            let walk_d = (pos[0] - br.vehicle.trailer.x)
                                .hypot(pos[2] - br.vehicle.trailer.z);
                            car_d.max(walk_d)
                        } else {
                            car_d
                        }
                    };
                    if !was_hitched && dist_to_trailer > 4.5 {
                        return (false, true, false, br.vehicle.clone());
                    }
                    let attached = br.vehicle.toggle_hitch();
                    if attached && br.vehicle.camp_deployed {
                        br.vehicle.camp_deployed = false;
                    }
                    (was_hitched, false, attached, br.vehicle.clone())
                });
                if let Ok(mut w) = s_orb.try_borrow_mut() {
                    sync_vehicle_scene_placements(&mut w, &rig);
                }
                text(
                    "native-world-status",
                    if too_far || (!was_hitched && !attached) {
                        "Move closer to camper hitch."
                    } else if attached {
                        "Camper trailer hitched — stabilizer jacks retracted (+4 cm clearance)."
                    } else {
                        "Camper trailer unhitched — stabilizer jacks lowered."
                    },
                );
                publish_vehicle_state(&rig);
            }
            "pack-camp" => {
                let (res, rig) = PLAY_BRIDGE.with(|b| {
                    let mut br = b.borrow_mut();
                    let res = br.vehicle.toggle_camp_deploy();
                    (res, br.vehicle.clone())
                });
                if let Ok(mut w) = s_orb.try_borrow_mut() {
                    sync_vehicle_scene_placements(&mut w, &rig);
                }
                match res {
                    Ok(deployed) => text(
                        "native-world-status",
                        if deployed {
                            "Camp deployed — Jayco beds extended & Starlink online"
                        } else {
                            "Camp packed for travel — Jayco wound down & Starlink stowed"
                        },
                    ),
                    Err(reason) => text("native-world-status", reason),
                }
                publish_vehicle_state(&rig);
            }
            "lights" => {
                let (on, rig) = PLAY_BRIDGE.with(|b| {
                    let mut br = b.borrow_mut();
                    let on = br.vehicle.toggle_headlights();
                    (on, br.vehicle.clone())
                });
                if let Ok(mut w) = s_orb.try_borrow_mut() {
                    w.receipt["vehicle_headlights"] = json!({
                        "on": on,
                        "vehicle_id": rig.descriptor.id,
                    });
                }
                text(
                    "native-world-status",
                    if on { "Headlights ON" } else { "Headlights OFF" },
                );
                publish_vehicle_state(&rig);
            }
            "anatomy" => {
                let target_subject = if asset_id.is_empty()
                    || is_explorer_tim_subject(&asset_id)
                    || asset_id.to_ascii_lowercase().contains("explorer")
                {
                    Some(EXPLORER_TIM_SUBJECT_ID.to_string())
                } else {
                    Some(asset_id.clone())
                };
                apply_subject_aware_anatomy(&s_orb, Some(true), target_subject, None);
            }
            "rhizosphere" => {
                if let Ok(mut w) = s_orb.try_borrow_mut() {
                    let active = super::super::locomotion::toggle_rhizosphere_xray(&mut w);
                    PLAY_BRIDGE.with(|b| {
                        b.borrow_mut().rhizosphere_lens.set_active(active, None);
                    });
                    publish_ewm_state(&mut w);
                    text(
                        "native-world-status",
                        if active {
                            "Rhizosphere X-Ray ON — underground root & mycorrhizal network exposed."
                        } else {
                            "Rhizosphere X-Ray OFF."
                        },
                    );
                }
            }
            "inspect" => {
                if let Ok(mut w) = s_orb.try_borrow_mut() {
                    if !asset_id.is_empty() {
                        let placement_id = w
                            .scene
                            .assets
                            .iter()
                            .find(|a| a.id == asset_id)
                            .and_then(|a| a.placements.first())
                            .map(|p| p.id.clone())
                            .unwrap_or_else(|| asset_id.clone());
                        let _ = fill_toolbox(&mut w, &placement_id, &asset_id);
                        if !label.is_empty() {
                            text("native-world-status", &format!("Inspecting {label}."));
                        }
                    } else {
                        let _ = interact_nearest(&mut w);
                    }
                }
            }
            "community-grounds" => {
                relocate_to_place(
                    &s_orb,
                    52.0,
                    148.0,
                    -0.85,
                    "Cotter Campground & Community Grounds",
                    Some("community-grounds"),
                    true,
                );
            }
            _ => {}
        }
    })?;

    // Star Taxi 6-DOF Flight Camera Presets (`webizen:star-taxi-camera`: "chase" | "thruster" | "cockpit")
    let s_taxi_cam = state.clone();
    event(win.unchecked_ref(), "webizen:star-taxi-camera", move |e| {
        let raw_mode = event_detail(&e)
            .and_then(|d| {
                detail_str(&d, "mode")
                    .or_else(|| detail_str(&d, "camera"))
                    .or_else(|| detail_str(&d, "preset"))
            })
            .unwrap_or_else(|| "chase".to_string())
            .trim()
            .to_ascii_lowercase();
        let (mode_key, yaw_off, pitch, zoom, toast) = match raw_mode.as_str() {
            "thruster" | "aft-quarter" | "nozzle" => (
                "thruster",
                0.42_f32,
                0.08_f32,
                6.2_f32,
                "Star Taxi Camera: Thruster Aft-Quarter",
            ),
            "cockpit" | "flight-deck" | "first-person" => (
                "cockpit",
                0.0_f32,
                0.04_f32,
                0.06_f32,
                "Star Taxi Camera: Flight Deck",
            ),
            _ => (
                "chase",
                0.0_f32,
                0.22_f32,
                12.0_f32,
                "Star Taxi Camera: Elevated Chase",
            ),
        };
        PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            br.star_taxi_cam_mode = mode_key.to_string();
            br.star_taxi_cam_yaw_off = yaw_off;
            br.star_taxi_cam_pitch = pitch;
            br.star_taxi_cam_zoom = zoom;
        });
        if let Ok(mut w) = s_taxi_cam.try_borrow_mut() {
            let _ = super::super::locomotion::set_perspective(&mut w, mode_key != "cockpit");
            let in_local_enu = super::super::locomotion::current_regime() == ScaleRegime::LocalEnu;
            let boarded_or_flying =
                super::super::space_taxi::is_boarded() || is_convertible_craft_flying();
            let y_off = if mode_key == "cockpit" {
                0.32_f32
            } else if mode_key == "thruster" {
                0.15_f32
            } else {
                0.45_f32
            };
            let (core_yaw, core_pos) = super::super::locomotion::with_core_mut(|c| {
                c.fly_zoom = zoom;
                (c.yaw, c.pos)
            });
            // In LocalEnu, aim at the actual Star Taxi world coordinates (`core_pos` when boarded,
            // or the parked Star Taxi pad `[-18.0, taxi_y, 31.0]` when parked) — NEVER `[0, 0.45, 0]`! (`CAM-11`)
            let resolved_target = if !in_local_enu {
                [0.0, y_off, 0.0]
            } else if boarded_or_flying {
                [
                    core_pos[0] as f32,
                    core_pos[1] as f32 + y_off,
                    core_pos[2] as f32,
                ]
            } else {
                [
                    super::super::space_taxi::TAXI_PARK_X as f32,
                    super::super::space_taxi::taxi_park_y() as f32 + 1.15 + y_off,
                    super::super::space_taxi::TAXI_PARK_Z as f32,
                ]
            };
            w.camera.yaw = if !in_local_enu || boarded_or_flying {
                core_yaw + yaw_off
            } else {
                -std::f32::consts::FRAC_PI_2 + yaw_off
            };
            w.camera.pitch = pitch;
            w.camera.zoom = zoom;
            w.camera.target = resolved_target;
            w.goal = w.camera.clone();
            let _ = set_camera(&mut w);
        }
        text("native-world-status", toast);
    })?;

    // Field Guide -> Focus in World (`CAM-05` / `WP-42`): `species::focus_species_in_world` frames
    // the camera cleanly in `ObserveOrbit` at bounding-sphere standoff `d = 1.25 R / sin(fov_min/2)`.
    // On click bubble, update `PLAY_BRIDGE` active-subject metadata and move Tim's background
    // explorer pose safely outside canopy/camp obstacles (`sync_camera = false` so orbit framing
    // is never clobbered and Tim never teleports inside tree trunks).
    let s_visit = state.clone();
    event(doc().unchecked_ref(), "click", move |e| {
        let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        let mut cur = Some(target);
        let mut focus_slug: Option<String> = None;
        while let Some(el) = cur {
            if let Some(slug) = el.get_attribute("data-focus-species") {
                if !slug.is_empty() {
                    focus_slug = Some(slug);
                    break;
                }
            }
            cur = el.parent_element();
        }
        let Some(slug) = focus_slug else {
            return;
        };
        PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let label = br
                .species_entries
                .iter()
                .find(|s| s.slug == slug)
                .map(|s| {
                    if s.vernacular_name.is_empty() {
                        s.scientific_name.clone()
                    } else {
                        format!("{} ({})", s.vernacular_name, s.scientific_name)
                    }
                })
                .unwrap_or_else(|| slug.replace('-', " "));
            br.last_inspected_slug = Some(slug.clone());
            br.active_subject_id = slug;
            br.active_subject_label = label;
        });
        let (from_x, from_z) = {
            let (pos, _, _, _) = super::super::locomotion::walker_pose();
            (pos[0], pos[2])
        };
        let (region, rig, anim_s) = PLAY_BRIDGE.with(|b| {
            let br = b.borrow();
            (br.drive_region.clone(), br.vehicle.clone(), br.wildlife_clock_s)
        });
        if let Ok(mut w) = s_visit.try_borrow_mut() {
            let [tx, _ty, tz] = w.goal.target;
            let standoff = (w.goal.zoom as f64).clamp(4.5, 22.0);
            let dx = from_x - (tx as f64);
            let dz = from_z - (tz as f64);
            let d = dx.hypot(dz);
            let (ux, uz) = if d > 1.0e-3 {
                (dx / d, dz / d)
            } else {
                (0.0, 1.0)
            };
            let (land_x, land_z) = clamp_outside_camp_obstacles(
                (tx as f64) + ux * standoff,
                (tz as f64) + uz * standoff,
                0.75,
            );
            let land_y = live_ground_at(land_x, land_z, region.as_deref()).max(0.58);
            let facing_yaw = ((tx as f64) - land_x).atan2((tz as f64) - land_z);
            super::super::locomotion::place_walker_at(
                &mut w,
                land_x,
                land_y,
                land_z,
                facing_yaw as f32,
                false,
            );
            let _ = apply_player_explorer_placement(&mut w, &rig, anim_s);
            flush_resident_instances(&mut w);
        }
    })?;

    // Default Cotter Drive lighting to Golden Hour (warm late-afternoon sun where both bush birds
    // and crepuscular kangaroos/wombats/platypus are visible; switch to Midday to see midday shade rest!)
    if PLAY_BRIDGE.with(|b| b.borrow().drive_region.is_some()) {
        if let Ok(mut w) = state.try_borrow_mut() {
            super::super::ui::apply_time_of_day(
                &mut w,
                super::super::instruments::species::TimeOfDayPreset::GoldenHour,
            );
        }
    }

    Ok(())
}
