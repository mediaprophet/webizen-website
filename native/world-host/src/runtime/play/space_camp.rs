// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Space-camp 6-DOF flight simulation, orbital arrival, and regime transition orchestrator.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(super) struct SpaceCampTickCtx<'a> {
    pub(super) dt_s: f64,
    pub(super) regime_now: ScaleRegime,
    pub(super) alt_now: f64,
    pub(super) core_pos: [f64; 3],
    pub(super) core_yaw: f32,
    pub(super) core_pitch: f32,
    pub(super) third_person: bool,
    pub(super) space_clock_s: f64,
    pub(super) craft_spec: &'a crate::propulsion::CraftPropulsionSpec,
    pub(super) craft_flying: bool,
    pub(super) conversion_t: f64,
    pub(super) hover_offset: f64,
    pub(super) bank_roll_rad: f64,
    pub(super) stage: crate::propulsion::PropulsionStage,
    pub(super) warp_bubble_t: f64,
    pub(super) booster_stage_active: bool,
    pub(super) is_dusk_or_night: bool,
    pub(super) moved: bool,
    pub(super) selected_path: Option<String>,
    pub(super) active_frame_id: Option<String>,
    pub(super) taxi_boarded: bool,
    pub(super) keys_fwd: bool,
    pub(super) keys_back: bool,
    pub(super) keys_up: bool,
    pub(super) keys_down: bool,
    pub(super) keys_sprint: bool,
}

pub(crate) fn tick_space_camp(state: &Shared, w: &mut World, dt_ms: f32) -> Result<(), JsValue> {
    let craft_flying_initial = is_convertible_craft_flying();
    if super::super::locomotion::current_regime() != ScaleRegime::LocalEnu
        && current_mode() != MovementMode::ObserveOrbit
        && !super::super::space_taxi::is_boarded()
        && !craft_flying_initial
    {
        super::super::locomotion::with_core_mut(|core| {
            super::super::space_taxi::ensure_boarded_chase(core);
        });
    }
    super::super::space_taxi::note_world_pose();
    let taxi_boarded = super::super::space_taxi::is_boarded() && !craft_flying_initial;
    let any_craft = taxi_boarded || craft_flying_initial;
    w.receipt["pilot_spacesuit"] = json!(taxi_boarded);
    if craft_flying_initial {
        let (craft_slug, craft_did) = convertible_craft_identity();
        w.receipt["boarded_craft"] = json!(craft_slug);
        w.receipt["boarded_craft_did"] = json!(craft_did);
        w.receipt["walk_avatar_hidden"] = json!(true);
        w.receipt["camera_parented_to_cabin"] = json!(true);
        w.receipt["camera_flourish_skipped"] = json!(w.reduced);
    } else {
        super::super::space_taxi::with_session(|session| {
            w.receipt["boarded_craft"] = json!(session.boarded_craft());
            w.receipt["boarded_craft_did"] = json!(session.boarded_craft_did());
            w.receipt["walk_avatar_hidden"] = json!(session.walk_avatar_hidden());
            w.receipt["camera_parented_to_cabin"] = json!(session.camera_parented_to_cabin());
            w.receipt["camera_flourish_skipped"] = json!(session.camera_flourish_skipped());
        });
    }

    let dt_s = (dt_ms as f64 / 1000.0).clamp(0.0, 0.05);
    let (
        mut regime_now,
        mut alt_now,
        core_pos,
        core_yaw,
        core_pitch,
        third_person,
        keys_fwd,
        keys_back,
        keys_left,
        keys_right,
        keys_up,
        keys_down,
        keys_sprint,
        joy,
    ) = super::super::locomotion::with_core_mut(|core| {
        (
            core.regime,
            core.altitude_m(),
            core.pos,
            core.yaw,
            core.pitch,
            core.third_person,
            core.keys_forward,
            core.keys_back,
            core.keys_left,
            core.keys_right,
            core.keys_up,
            core.keys_down,
            core.keys_sprint,
            core.joystick,
        )
    });

    // Clear terrestrial .hmc river geometry & wakes whenever in space; restore on return to LocalEnu!
    super::super::set_space_water_hidden(w, regime_now != ScaleRegime::LocalEnu)?;

    let (
        selected_path,
        active_frame_id,
        moved,
        space_clock_s,
        craft_spec,
        craft_flying,
        conversion_t,
        hover_offset,
        bank_roll_rad,
        stage,
        warp_bubble_t,
        dropped_warp_arrival,
    ) = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        br.space_clock_s += dt_s;
        let space_clock_s = br.space_clock_s;
        let tree = Rc::clone(&br.ocs_tree);

        // Smoothly bank the convertible craft during turns/strafe
        let steer_in =
            (if keys_right { 1.0 } else { 0.0 } - if keys_left { 1.0 } else { 0.0 }) + joy[0];
        let target_bank = (-steer_in * 0.30).clamp(-0.35, 0.35);
        br.convertible_craft.bank_roll_rad +=
            (target_bank - br.convertible_craft.bank_roll_rad) * (dt_s * 6.5).clamp(0.0, 1.0);

        let mut moved = false;
        let mut dropped_warp_arrival = false;

        if regime_now == ScaleRegime::LocalEnu {
            br.convertible_craft.space_seeded_for_planetary = false;
            br.convertible_craft.space_seeded_for_heliocentric = false;
            if any_craft {
                if let Some(player) = br.path_player.as_mut() {
                    if player.is_guiding() {
                        moved = super::super::locomotion::with_core_mut(|core| {
                            player.step_flyglide(core, &tree, dt_s)
                        });
                    }
                }
            }
            let spd = super::super::locomotion::with_core_mut(|c| {
                regime_now = c.regime;
                alt_now = c.altitude_m();
                if keys_fwd || keys_back || keys_left || keys_right || keys_up || keys_down {
                    super::super::locomotion::fly_speed_mps(alt_now, keys_sprint)
                } else {
                    c.last_speed_mps
                }
            });
            br.last_flight_speed_mps = spd;
        } else {
            // Seed true 64-bit space coordinates cleanly on regime entry
            if regime_now == ScaleRegime::PlanetaryWgs84
                && !br.convertible_craft.space_seeded_for_planetary
            {
                let (seeded, _) =
                    super::super::celestial_bodies::chase_space_camera_world(&tree, core_pos, alt_now);
                br.convertible_craft.space_pos_m = [seeded.x, seeded.y, seeded.z];
                br.convertible_craft.space_seeded_for_planetary = true;
                br.convertible_craft.space_seeded_for_heliocentric = false;
            } else if (regime_now == ScaleRegime::HeliocentricIcrf
                || regime_now == ScaleRegime::GalacticCosmos)
                && !br.convertible_craft.space_seeded_for_heliocentric
            {
                let (seeded, _) =
                    super::super::celestial_bodies::chase_space_camera_world(&tree, core_pos, alt_now);
                br.convertible_craft.space_pos_m = [seeded.x, seeded.y, seeded.z];
                br.convertible_craft.space_seeded_for_heliocentric = true;
                br.convertible_craft.space_seeded_for_planetary = false;
            }

            let cur_world = WorldPos64::new(
                br.convertible_craft.space_pos_m[0],
                br.convertible_craft.space_pos_m[1],
                br.convertible_craft.space_pos_m[2],
            );
            let nearest_surf_m =
                super::super::celestial_bodies::nearest_body_surface_distance_m(&tree, cur_world, regime_now);

            let manual_fly = keys_fwd
                || keys_back
                || keys_left
                || keys_right
                || keys_up
                || keys_down
                || joy[0].abs() > 1e-4
                || joy[1].abs() > 1e-4;

            // Charted route guidance in true 64-bit space (auto-engages Warp on interplanetary legs!)
            let mut guided_step = false;
            if any_craft && !manual_fly {
                if let Some(wp) = br
                    .path_player
                    .as_ref()
                    .filter(|p| p.is_guiding())
                    .and_then(|p| p.current_waypoint())
                    .cloned()
                {
                    if wp.regime == ScaleRegime::LocalEnu || wp.regime == ScaleRegime::PlanetaryWgs84
                    {
                        if let Some(player) = br.path_player.as_mut() {
                            moved = super::super::locomotion::with_core_mut(|core| {
                                player.step_flyglide(core, &tree, dt_s)
                            });
                            guided_step = moved;
                        }
                    } else if let Some(node) = super::super::space_paths::resolve_node(&tree, &wp) {
                        if let Some(body_pos) =
                            super::super::celestial_bodies::body_world_pos(&tree, &node.id, regime_now)
                        {
                            let standoff = (node.radius_m * 2.4).max(45_000.0);
                            let goal = WorldPos64::new(
                                body_pos.x,
                                body_pos.y + standoff * 0.25,
                                body_pos.z + standoff,
                            );
                            let dx = goal.x - cur_world.x;
                            let dy = goal.y - cur_world.y;
                            let dz = goal.z - cur_world.z;
                            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                            if dist <= (node.radius_m * 0.6).max(25_000.0) {
                                if let Some(player) = br.path_player.as_mut() {
                                    let prev_idx = player.waypoint_index();
                                    let _ = super::super::locomotion::with_core_mut(|core| {
                                        player.step_flyglide(core, &tree, 0.0)
                                    });
                                    let _ = prev_idx;
                                }
                                if br.convertible_craft.warp_engaged {
                                    br.convertible_craft.warp_engaged = false;
                                    dropped_warp_arrival = true;
                                }
                                br.last_flight_speed_mps = 0.0;
                            } else if dist.is_finite() && dist > 1.0 {
                                if dist > node.radius_m.max(100_000.0) * 10.0 {
                                    br.convertible_craft.warp_engaged = true;
                                } else if dist < node.radius_m.max(100_000.0) * 3.8
                                    && br.convertible_craft.warp_engaged
                                {
                                    br.convertible_craft.warp_engaged = false;
                                    dropped_warp_arrival = true;
                                }
                                let stg = br.convertible_craft.resolve_stage(true, alt_now);
                                let spd = crate::propulsion::stage_flight_speed_mps(
                                    stg,
                                    alt_now,
                                    dist.min(nearest_surf_m),
                                    keys_sprint,
                                );
                                let step_d = (spd * dt_s).min(dist);
                                let inv = step_d / dist;
                                br.convertible_craft.space_pos_m[0] += dx * inv;
                                br.convertible_craft.space_pos_m[1] += dy * inv;
                                br.convertible_craft.space_pos_m[2] += dz * inv;
                                br.last_flight_speed_mps = spd;
                                moved = true;
                                guided_step = true;
                            }
                        }
                    }
                }
            }

            if !guided_step && any_craft && current_mode() == MovementMode::FlyGlide {
                let stg = br.convertible_craft.resolve_stage(true, alt_now);
                let fwd_in = (if keys_fwd { 1.0 } else { 0.0 }
                    - if keys_back { 1.0 } else { 0.0 })
                    + joy[1];
                let strafe_in = steer_in;
                let vert_in =
                    if keys_up { 1.0 } else { 0.0 } - if keys_down { 1.0 } else { 0.0 };

                let eff_fwd = if stg == crate::propulsion::PropulsionStage::MetricWarp
                    && fwd_in.abs() < 1e-4
                {
                    0.85
                } else {
                    fwd_in
                };

                let sin_y = (core_yaw as f64).sin();
                let cos_y = (core_yaw as f64).cos();
                let cos_p = (core_pitch as f64).cos();
                let sin_p = -(core_pitch as f64).sin();

                let vx = -sin_y * cos_p * eff_fwd + cos_y * strafe_in;
                let vy = sin_p * eff_fwd + vert_in;
                let vz = -cos_y * cos_p * eff_fwd - sin_y * strafe_in;
                let vlen = (vx * vx + vy * vy + vz * vz).sqrt();
                if vlen > 1e-4 {
                    let (nx, ny, nz) = if vlen > 1.0 {
                        (vx / vlen, vy / vlen, vz / vlen)
                    } else {
                        (vx, vy, vz)
                    };
                    let spd = crate::propulsion::stage_flight_speed_mps(
                        stg,
                        alt_now,
                        nearest_surf_m,
                        keys_sprint,
                    );
                    br.convertible_craft.space_pos_m[0] += nx * spd * dt_s;
                    br.convertible_craft.space_pos_m[1] += ny * spd * dt_s;
                    br.convertible_craft.space_pos_m[2] += nz * spd * dt_s;
                    br.last_flight_speed_mps = spd * vlen.min(1.0);
                    moved = true;
                } else {
                    br.last_flight_speed_mps = 0.0;
                }
            }

            // Enforce safe planetary exclusion radius & automatic orbital warp drop-out!
            let raw_pos = WorldPos64::new(
                br.convertible_craft.space_pos_m[0],
                br.convertible_craft.space_pos_m[1],
                br.convertible_craft.space_pos_m[2],
            );
            let (safe_pos, in_capture) =
                super::super::celestial_bodies::enforce_body_exclusion(&tree, raw_pos, regime_now);
            br.convertible_craft.space_pos_m = [safe_pos.x, safe_pos.y, safe_pos.z];
            if in_capture && br.convertible_craft.warp_engaged && !keys_sprint {
                br.convertible_craft.warp_engaged = false;
                dropped_warp_arrival = true;
            }
        }

        br.convertible_craft.step_timers(dt_s, alt_now, any_craft);
        let stage = br.convertible_craft.resolve_stage(any_craft, alt_now);

        let selected_path = br
            .path_player
            .as_ref()
            .and_then(|p| p.selected_id().map(str::to_string));
        let active_frame_id = br
            .path_player
            .as_ref()
            .and_then(|p| p.current_waypoint())
            .map(|wp| wp.frame_id.clone());
        (
            selected_path,
            active_frame_id,
            moved,
            space_clock_s,
            br.convertible_craft.spec.clone(),
            br.convertible_craft.flight_enabled,
            br.convertible_craft.conversion_t,
            br.convertible_craft.hover_offset_m(space_clock_s),
            br.convertible_craft.bank_roll_rad,
            stage,
            br.convertible_craft.warp_bubble_t,
            dropped_warp_arrival,
        )
    });

    if dropped_warp_arrival {
        text(
            "native-world-status",
            "Orbital arrival — Alcubierre warp bubble disengaged, Xenon Hall-effect ion thrusters online.",
        );
    }

    w.receipt["charted_path"] = json!(selected_path);
    w.receipt["propulsion_stage"] = json!(stage.as_str());
    w.receipt["convertible_craft_flight"] = json!(craft_flying);
    w.receipt["passat_mib_flight"] = json!(craft_flying);
    w.receipt["warp_bubble_active"] =
        json!(stage == crate::propulsion::PropulsionStage::MetricWarp);

    if moved {
        let regime_str = regime_now.as_str();
        w.receipt["ocs_regime"] = json!(regime_str);
        if let Some(loc) = w.receipt.get_mut("locomotion").and_then(Value::as_object_mut) {
            loc.insert("altitude_m".into(), json!(alt_now));
            loc.insert("ocs_regime".into(), json!(regime_str));
        }
    }

    #[cfg(target_arch = "wasm32")]
    super::super::explorer_ui::sync_atmospheric_transition_veil(alt_now);

    let is_dusk_or_night = w
        .receipt
        .get("time_of_day")
        .and_then(Value::as_str)
        .is_some_and(|s| {
            let l = s.to_ascii_lowercase();
            l.contains("dusk") || l.contains("night")
        });

    let booster_stage_active =
        stage == crate::propulsion::PropulsionStage::AtmosphericThrusters;

    let ctx = SpaceCampTickCtx {
        dt_s,
        regime_now,
        alt_now,
        core_pos,
        core_yaw,
        core_pitch,
        third_person,
        space_clock_s,
        craft_spec: &craft_spec,
        craft_flying,
        conversion_t,
        hover_offset,
        bank_roll_rad,
        stage,
        warp_bubble_t,
        booster_stage_active,
        is_dusk_or_night,
        moved,
        selected_path,
        active_frame_id,
        taxi_boarded,
        keys_fwd,
        keys_back,
        keys_up,
        keys_down,
        keys_sprint,
    };
    if ctx.regime_now == ScaleRegime::LocalEnu {
        return tick_space_camp_local_enu(state, w, &ctx);
    }
    apply_space_camp_scene_and_camera(state, w, ctx)
}
