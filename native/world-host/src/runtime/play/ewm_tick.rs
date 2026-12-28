// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Single-scheduler EWM, 64 Hz vehicle physics, wildlife fleet, and proximity tick (LOOP-01).

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(crate) fn tick_ewm_and_vehicles(
    state: &Shared,
    w: &mut World,
    stamp: f64,
    dt_ms: f32,
) -> Result<(), JsValue> {
    let in_local_enu = super::super::locomotion::current_regime() == ScaleRegime::LocalEnu;
    if in_local_enu {
        super::geometry_obstacles::cook_resident_10d_colliders(w);
        sync_dynamic_obstacles_from_scene(&w.scene.assets);
    }
    let mode = current_mode();
    let rhizo = rhizosphere_xray_active();
    let (mut w_pos_pre, _w_yaw_pre, w_spd_pre, _w_spr_pre, _w_gnd_pre, _w_post_pre, w_dir_pre) =
        super::super::locomotion::walker_full_state();

    // Step vehicle dynamics, atomic multi-mode floating-origin rebase, and wildlife fleet (`dt_ms`).
    let (vehicle_snapshot, vehicle_active, wall_dt_s, sim_dt_s, rebase_shift, budget_max_triangles) =
        PLAY_BRIDGE.with(|b| {
            let mut br_guard = b.borrow_mut();
            let br: &mut LivePlayBridge = &mut *br_guard;
            let mut rebase_shift: Option<crate::runtime::plenum_world::RebaseDelta> = None;
            let raw_dt = if br.last_vehicle_stamp_ms > 0.0 {
                ((stamp - br.last_vehicle_stamp_ms) * 0.001).clamp(0.0, 3.0)
            } else {
                (dt_ms as f64 * 0.001).clamp(0.0, 0.05)
            };
            let dt_s = if dt_ms.is_finite() && dt_ms > 0.0 {
                (dt_ms as f64 * 0.001).clamp(0.001, 0.05)
            } else {
                raw_dt.min(0.05)
            };
            br.last_vehicle_stamp_ms = stamp;
            if in_local_enu {
                br.wildlife_clock_s += raw_dt.min(0.35);
                if dt_s > 0.0 && (br.vehicle.active || br.vehicle.speed_mps.abs() > 0.02) {
                    let mut input = if br.vehicle.active {
                        combined_vehicle_input(br.vehicle_keys, br.vehicle_pedal)
                    } else {
                        VehicleInput {
                            handbrake: true,
                            ..VehicleInput::default()
                        }
                    };
                    if br.vehicle.speed_mps < -0.15 && input.throttle >= 0.05 {
                        input.throttle = 0.0;
                        input.handbrake = true;
                    } else if br.vehicle.speed_mps.abs() < 0.18
                        && input.throttle < 0.02
                        && input.brake < 0.02
                    {
                        input.handbrake = true;
                    }
                    let obstacles = br.vehicle_obstacles.clone();
                    let nearest_fauna_d: Option<f64> = br
                        .wildlife
                        .actors
                        .iter()
                        .map(|a| (a.pos_enu[0] - br.vehicle.x).hypot(a.pos_enu[1] - br.vehicle.z))
                        .fold(None, |acc, d| Some(acc.map_or(d, |m: f64| m.min(d))));
                    let mut out_of_region_restore: Option<(f64, f64, Rc<super::super::drive_region::DriveRegion>)> = None;
                    let (prev_x, prev_z) = (br.vehicle.x, br.vehicle.z);
                    if let Some(region) = br.drive_region.clone() {
                        let _ = super::vehicles::step_active_vehicle_and_sync_rig(
                            &mut br.vehicle,
                            dt_s,
                            input,
                            22.0,
                            nearest_fauna_d,
                            &obstacles,
                            |x, z| {
                                let h = region.height(x, z);
                                let n = super::super::terrain_grid::live_terrain_normal_at(x, z)
                                    .unwrap_or([0.0, 1.0, 0.0]);
                                (h, n)
                            },
                        );
                        out_of_region_restore = Some((prev_x, prev_z, region));
                    } else {
                        let _ = super::vehicles::step_active_vehicle_and_sync_rig(
                            &mut br.vehicle,
                            dt_s,
                            input,
                            22.0,
                            nearest_fauna_d,
                            &obstacles,
                            |x, z| {
                                let h = live_ground_at(x, z, None);
                                let n = super::super::terrain_grid::live_terrain_normal_at(x, z)
                                    .unwrap_or([0.0, 1.0, 0.0]);
                                (h, n)
                            },
                        );
                    }
                    let rig_for_clamp = br.vehicle.clone();
                    let slide = slide_outside_dynamic_obstacles(
                        br.vehicle.x,
                        br.vehicle.y,
                        br.vehicle.z,
                        br.vehicle.vx,
                        br.vehicle.vz,
                        1.25,
                        1.6,
                        &rig_for_clamp,
                        &[],
                        false,
                        !br.vehicle.trailer.hitch_attached,
                        0.0,
                    );
                    if slide.hit_count > 0 {
                        br.vehicle.x = slide.x;
                        br.vehicle.z = slide.z;
                        br.vehicle.vx = slide.vx;
                        br.vehicle.vz = slide.vz;
                        let (fx, fz) = (-br.vehicle.yaw.sin(), -br.vehicle.yaw.cos());
                        br.vehicle.speed_mps = slide.vx * fx + slide.vz * fz;
                        super::vehicles::sync_controller_from_rig(&br.vehicle);
                    }
                    if let Some((x, z, region)) = out_of_region_restore {
                        if !region.contains(br.vehicle.x, br.vehicle.z) {
                            let yaw = br.vehicle.yaw;
                            br.vehicle.teleport_to(x, z, yaw, |x, z| region.height(x, z));
                            br.vehicle.enter();
                            super::vehicles::sync_controller_from_rig(&br.vehicle);
                        }
                    }
                }
                if mode != MovementMode::WalkExplore && dt_s > 0.0 {
                    super::physics::with_world_physics_mut(|phys| {
                        let _ = phys.step_world_physics_idle(dt_s);
                    });
                }

                // Atomic quantized floating-origin rebase across ALL locomotion modes
                // (`Drive`, `WalkExplore`, `FlyGlide`, and `ObserveOrbit`).
                br.plenum.frame_counter = br.plenum.frame_counter.wrapping_add(1);
                let observer_local_m = if br.vehicle.active {
                    [br.vehicle.x, br.vehicle.y, br.vehicle.z]
                } else if matches!(mode, MovementMode::WalkExplore | MovementMode::FlyGlide) {
                    w_pos_pre
                } else {
                    [
                        w.camera.target[0] as f64,
                        w.camera.target[1] as f64,
                        w.camera.target[2] as f64,
                    ]
                };
                let mut vehicle_xz = [br.vehicle.x, br.vehicle.z];
                let mut trailer_xz = [br.vehicle.trailer.x, br.vehicle.trailer.z];
                let floating_origin = &mut br.floating_origin;
                let camp_gear_homes = &mut br.camp_gear_homes;
                let wildlife_homes = &mut br.wildlife_homes;
                let placements = &mut br.placements;
                let vehicle_obstacles = &mut br.vehicle_obstacles;
                let last_macro_focus = &mut br.last_macro_focus;
                let camera_target = &mut w.camera.target;
                let goal_target = &mut w.goal.target;
                let scene_assets = &mut w.scene.assets;
                let play_observer = &mut w.play_observer;
                if let Some(delta) =
                    super::super::plenum_world::RebaseSceneFrame::recenter_quantized_live_world(
                        floating_origin,
                        observer_local_m,
                        camera_target,
                        goal_target,
                        &mut vehicle_xz,
                        Some(&mut trailer_xz),
                        &mut w_pos_pre,
                        |dx, dz| {
                            super::bridge::shift_rebase_caches(
                                scene_assets,
                                play_observer,
                                camp_gear_homes,
                                wildlife_homes,
                                placements,
                                vehicle_obstacles,
                                last_macro_focus,
                                dx,
                                dz,
                            );
                        },
                    )
                {
                    br.vehicle.x = vehicle_xz[0];
                    br.vehicle.z = vehicle_xz[1];
                    br.vehicle.trailer.x = trailer_xz[0];
                    br.vehicle.trailer.z = trailer_xz[1];
                    br.vehicle.floating_origin_enu = br.floating_origin.anchor_enu;
                    super::vehicles::sync_controller_from_rig(&br.vehicle);
                    br.vehicle_camera.snap_to_rig(&br.vehicle);
                    br.plenum.rebase_count = br.plenum.rebase_count.saturating_add(1);
                    br.plenum.last_rebase_delta = Some(delta);
                    rebase_shift = Some(delta);
                }

                // Step ambient peaceful wildlife Catmull-Rom splines & yield corridor continuously (`WP-28`).
                if dt_s > 0.0 {
                    let (yield_pos, yield_vel, safety_r) = if br.vehicle.active
                        || br.vehicle.speed_mps.abs() > 0.02
                    {
                        let vx = -br.vehicle.yaw.sin() * br.vehicle.speed_mps;
                        let vz = -br.vehicle.yaw.cos() * br.vehicle.speed_mps;
                        ([br.vehicle.x, br.vehicle.z], [vx, vz], 2.4)
                    } else if mode == MovementMode::WalkExplore {
                        (
                            [w_pos_pre[0], w_pos_pre[2]],
                            [w_dir_pre[0] * w_spd_pre, w_dir_pre[1] * w_spd_pre],
                            1.4,
                        )
                    } else {
                        ([br.vehicle.x, br.vehicle.z], [0.0, 0.0], 2.0)
                    };
                    let _ = br.wildlife.step(dt_s, yield_pos, yield_vel, safety_r);
                }
            }
            (
                br.vehicle.clone(),
                br.vehicle.active,
                raw_dt,
                dt_s,
                rebase_shift,
                br.telemetry.budget_max_triangles,
            )
        });

    let rebase_moved = if rebase_shift.is_some() {
        let _ = super::super::set_camera(w);
        if !w.upload.is_null() {
            if super::super::instances::bind_budgeted_resident(
                &mut w.portal,
                &w.scene,
                &w.upload,
                w.macros.as_ref(),
                w.camera.target,
                budget_max_triangles.max(650_000),
            )
            .is_err()
            {
                flush_resident_instances(w);
            }
        }
        true
    } else {
        false
    };

    let (actively_walking, explorer_moved_or_posed, env_instances_moved) = if in_local_enu {
        let phys_delta = super::super::hmc_physics::step_pontoon_and_sway(stamp * 0.001, 3.2);
        let physics_moved = super::super::hmc_physics::apply_physics_placements_to_assets(
            &phys_delta,
            &mut w.scene.assets,
        );
        let cam_alt_m = ((w.camera.target[1] as f64) + (w.camera.zoom as f64)).max(0.0);
        let world_grid_moved = super::super::world_grid::tick_world_grid_with_live_plenum_in_world(
            state,
            w,
            w.camera.target[0] as f64,
            w.camera.target[2] as f64,
            cam_alt_m,
        );
        sync_dynamic_scene_lights(w, &vehicle_snapshot, vehicle_active);
        if mode == MovementMode::WalkExplore && !vehicle_active {
            let dyn_obstacles = PLAY_BRIDGE.with(|b| b.borrow().vehicle_obstacles.clone());
            super::super::locomotion::with_core_mut(|core| {
                let slide = slide_outside_dynamic_obstacles(
                    core.pos[0],
                    core.pos[1],
                    core.pos[2],
                    0.0,
                    0.0,
                    0.42,
                    1.75,
                    &vehicle_snapshot,
                    &dyn_obstacles,
                    true,
                    true,
                    webizen_kinematics::collision_slide::DEFAULT_MAX_STEP_UP_M,
                );
                if slide.hit_count > 0 || slide.stepped_up {
                    core.pos[0] = slide.x;
                    core.pos[1] = slide.y;
                    core.pos[2] = slide.z;
                }
            });
        }
        let (w_pos, w_yaw, walk_speed, _w_sprint, w_grounded, w_posture, _) =
            super::super::locomotion::walker_full_state();
        let explorer_sig = PLAY_BRIDGE.with(|b| {
            let br = b.borrow();
            let act_tag = br
                .player_explorer
                .action_override
                .as_ref()
                .map(|(a, _)| a.clone())
                .unwrap_or_default();
            let p_code = match w_posture {
                super::super::locomotion::ExplorerPosture::Standing => 0u8,
                super::super::locomotion::ExplorerPosture::Crouching => 1u8,
                super::super::locomotion::ExplorerPosture::Sitting => 2u8,
            } | if !w_grounded { 4u8 } else { 0u8 };
            (
                (w_pos[0] * 100.0).round() as i64,
                (w_pos[1] * 100.0).round() as i64,
                (w_pos[2] * 100.0).round() as i64,
                (w_yaw * 100.0).round() as i32,
                p_code,
                act_tag,
            )
        });
        let changed = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let changed = br.last_explorer_sig != explorer_sig;
            if changed {
                br.last_explorer_sig = explorer_sig;
            }
            changed
        });
        let walking =
            mode == MovementMode::WalkExplore && (walk_speed > 0.02 || !w_grounded || changed);
        (walking, changed, physics_moved || world_grid_moved || rebase_moved)
    } else {
        w.portal.clear_scene_lights();
        LAST_SCENE_LIGHTS_SIG.with(|c| c.set(0));
        (false, false, false)
    };
    let _ = explorer_moved_or_posed;

    let act_snap = if in_local_enu {
        super::super::proximity_scheduler::ensure_vibe_policy_streamed();
        let (cam_t, cam_yaw, cam_pitch) = (w.camera.target, w.camera.yaw, w.camera.pitch);
        let (vis_pos, explicit_spd) = if vehicle_active {
            (
                [vehicle_snapshot.x, vehicle_snapshot.y, vehicle_snapshot.z],
                vehicle_snapshot.speed_mps.abs(),
            )
        } else if mode == MovementMode::WalkExplore {
            let (wp, _, ws, _, _, _, _) = super::super::locomotion::walker_full_state();
            (wp, ws)
        } else {
            let fwd_x = -(cam_yaw as f64).sin();
            let fwd_z = -(cam_yaw as f64).cos();
            (
                [
                    (cam_t[0] as f64) - fwd_x * 7.5,
                    cam_t[1] as f64,
                    (cam_t[2] as f64) - fwd_z * 7.5,
                ],
                0.0,
            )
        };
        let snap = super::super::proximity_scheduler::step_visitor_activity(
            wall_dt_s,
            vis_pos,
            cam_yaw,
            cam_pitch,
            explicit_spd,
            vehicle_active || is_convertible_craft_flying(),
        );
        let cam_agl = PLAY_BRIDGE.with(|b| {
            let br = b.borrow();
            let gy = live_ground_at(vis_pos[0], vis_pos[2], br.drive_region.as_deref());
            (vis_pos[1] - gy).max((cam_t[1] as f64) - gy)
        });
        let announce = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            if cam_agl > 18.0 {
                false
            } else if snap.encounter_emergence >= 0.28 && !br.last_encounter_announced {
                br.last_encounter_announced = true;
                true
            } else {
                if snap.encounter_emergence < 0.04 {
                    br.last_encounter_announced = false;
                }
                false
            }
        });
        if announce && super::super::instances::historical_epoch_year().is_none() {
            text(
                "native-world-status",
                "Quiet bush clearing — a magpie family and eastern grey kangaroos have come out to forage and play.",
            );
        }
        Some(snap)
    } else {
        None
    };

    let encounter_animating = act_snap
        .as_ref()
        .map(|sn| sn.encounter_emergence > 0.002)
        .unwrap_or(false);
    let (
        should_publish,
        should_animate_wildlife,
        should_publish_vehicle,
        vehicle_mode_changed,
        camp_anim_dirty,
        last_asset_count,
        last_upload_parts,
    ) = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        let veh_changed = vehicle_active != br.last_vehicle_active;
        let camp_target = if vehicle_snapshot.camp_deployed
            && !vehicle_snapshot.trailer.hitch_attached
        {
            1.0_f64
        } else {
            0.0_f64
        };
        let camp_step = (wall_dt_s * 2.4).clamp(0.01, 0.25);
        let prev_t = br.camp_deploy_t;
        if (br.camp_deploy_t - camp_target).abs() <= camp_step {
            br.camp_deploy_t = camp_target;
        } else if br.camp_deploy_t < camp_target {
            br.camp_deploy_t += camp_step;
        } else {
            br.camp_deploy_t -= camp_step;
        }
        let camp_changed = vehicle_snapshot.camp_deployed != br.last_camp_deployed
            || (br.camp_deploy_t - prev_t).abs() > 1e-5;
        br.last_camp_deployed = vehicle_snapshot.camp_deployed;
        let pub_now = mode != br.last_mode
            || rhizo != br.last_rhizosphere_active
            || veh_changed
            || (stamp - br.last_publish_ms) >= 500.0;
        let anim_now = if !in_local_enu {
            false
        } else if vehicle_active || actively_walking {
            (stamp - br.last_wildlife_sync_ms) >= 40.0
        } else if encounter_animating {
            (stamp - br.last_wildlife_sync_ms) >= 60.0
        } else {
            (stamp - br.last_wildlife_sync_ms) >= 75.0
        };
        // Throttle `publish_vehicle_state` JSON/JS bridge writes to 10 Hz (`100 ms`) instead of 60 Hz (`LOOP-02`).
        let veh_pub = in_local_enu
            && (veh_changed
                || pub_now
                || (vehicle_active && (stamp - br.last_vehicle_publish_ms) >= 100.0));
        if veh_pub {
            br.last_vehicle_publish_ms = stamp;
        }
        (
            pub_now,
            anim_now,
            veh_pub,
            veh_changed,
            camp_changed || br.last_scene_asset_count == 0,
            br.last_scene_asset_count,
            br.last_upload_part_count,
        )
    });

    if should_publish {
        if let Some(ref sn) = act_snap {
            super::super::proximity_scheduler::publish_proximity_telemetry(sn);
        }
        #[cfg(target_arch = "wasm32")]
        super::physics::publish_physics_telemetry();
    }
    if should_publish_vehicle {
        publish_vehicle_state(&vehicle_snapshot);
        #[cfg(target_arch = "wasm32")]
        super::vehicles::publish_vehicle_physics_telemetry();
    }

    ewm_tick_sync_and_publish(
        state,
        w,
        stamp,
        sim_dt_s,
        in_local_enu,
        vehicle_active,
        actively_walking,
        should_animate_wildlife,
        env_instances_moved,
        camp_anim_dirty,
        vehicle_mode_changed,
        should_publish,
        last_asset_count,
        last_upload_parts,
        &vehicle_snapshot,
    )
}
