//! Animated wildlife placement updates across Plenum VBC1 actors, WildlifeFleet splines, and ambient encounters.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(super) fn apply_wildlife_scene_placements(w: &mut World, rig: &VehicleRig, anim_s: f64) -> bool {
    if w.upload.is_null() {
        return false;
    }
    let region = PLAY_BRIDGE.with(|b| b.borrow().drive_region.clone());
    let in_cotter_catchment = region.is_none();
    let sample_ground = |x: f64, z: f64| -> f64 { live_ground_at(x, z, region.as_deref()) };

    // Capture initial home translations, rest rotations, scales, and authored AGL elevation offsets
    // (`home[1] - ground_y(home.xz)`) generically for all animated actors (`B-07`).
    let (dt_s, fleet_actors) = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        let now_ms = js_sys::Date::now();
        let frame_ms = if br.plenum.last_frame_stamp_ms > 0.0 {
            (now_ms - br.plenum.last_frame_stamp_ms).clamp(1.0, 250.0)
        } else {
            16.67
        };
        br.plenum.last_frame_stamp_ms = now_ms;
        let _delivered = br.plenum.event_bus.swap_and_drain_sorted();

        for asset in &w.scene.assets {
            let is_plenum_actor = br.plenum.actor_manifests.contains_key(&asset.id)
                || br.plenum.program_cache.get(&asset.id).is_some()
                || (!asset.placements.is_empty()
                    && !asset.id.starts_with("ambient-")
                    && (asset.url.contains("skl1") || asset.url.contains("skl2")));
            if is_plenum_actor && !br.wildlife_homes.contains_key(&asset.id) {
                let homes: Vec<([f64; 3], [f64; 4], [f64; 3], f64)> = asset
                    .placements
                    .iter()
                    .map(|p| {
                        let base_gy = live_ground_at(
                            p.translation[0],
                            p.translation[2],
                            br.drive_region.as_deref(),
                        );
                        let agl = if p.translation[1].is_finite() && base_gy.is_finite() {
                            (p.translation[1] - base_gy).max(0.0)
                        } else {
                            0.0
                        };
                        (p.translation, p.rotation, p.scale, agl)
                    })
                    .collect();
                br.wildlife_homes.insert(asset.id.clone(), homes);
            }
        }
        (frame_ms * 0.001, br.wildlife.actors.clone())
    });

    let act_snap = super::super::proximity_scheduler::current_activity_snapshot();
    let has_ambient_wildlife = w
        .scene
        .assets
        .iter()
        .any(|a| a.id.starts_with("ambient-"));
    let homes_map = PLAY_BRIDGE.with(|b| b.borrow().wildlife_homes.clone());
    if homes_map.is_empty() && !has_ambient_wildlife {
        return false;
    }

    let tod = super::super::instruments::species::current_time_of_day();
    let is_midday = matches!(tod, super::super::instruments::species::TimeOfDayPreset::Midday);
    let is_dusk = matches!(tod, super::super::instruments::species::TimeOfDayPreset::Dusk);

    let intermittent_cycle = |t: f64, period: f64, active_frac: f64, phase_off: f64| -> (bool, f64) {
        let shifted = (t + phase_off).max(0.0);
        let cycle_idx = (shifted / period).floor();
        let frac = (shifted / period) - cycle_idx;
        let active_dur = period * active_frac;
        let in_burst = frac < active_frac;
        let local_active = if in_burst { frac * period } else { active_dur };
        (in_burst, cycle_idx * active_dur + local_active)
    };

    let switch_species_clip = |portal: &mut QualiaPortal, root_name: &str, clip_name: &str| {
        let needs_switch = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let same = br
                .wildlife_clips
                .get(root_name)
                .map(|c| c == clip_name)
                .unwrap_or(false);
            if !same {
                br.wildlife_clips
                    .insert(root_name.to_string(), clip_name.to_string());
                true
            } else {
                false
            }
        });
        if needs_switch {
            let _ = portal.select_scene_animation_clip(q_hash(root_name), q_hash(clip_name), 0.35);
        }
    };

    let hide_placement = |p: &mut super::super::instances::Placement, home: [f64; 3]| {
        p.translation = [home[0], home[1] - 40.0, home[2]];
        p.scale = [0.001, 0.001, 0.001];
    };

    let mut new_aquatic_wakes: Vec<[f32; 6]> = Vec::with_capacity(6);
    if in_cotter_catchment && rig.speed_mps.abs() > 0.15 {
        let car_rdist = (rig.x - super::super::locomotion::catchment_river_x(rig.z)).abs();
        if car_rdist < 8.2 {
            let vx = -rig.yaw.sin() * rig.speed_mps;
            let vz = -rig.yaw.cos() * rig.speed_mps;
            let amp = (rig.speed_mps.abs() * 0.018).clamp(0.022, 0.085) as f32;
            new_aquatic_wakes.push([
                rig.x as f32,
                rig.z as f32,
                1.35_f32,
                vx as f32,
                vz as f32,
                amp,
            ]);
        }
    }

    let mut changed = false;
    let mut pending_clips: Vec<(String, String)> = Vec::new();
    for asset in &mut w.scene.assets {
        let Some(homes) = homes_map.get(&asset.id) else {
            continue;
        };
        let id_lower = asset.id.to_ascii_lowercase();
        let manifest_opt =
            PLAY_BRIDGE.with(|b| b.borrow().plenum.actor_manifests.get(&asset.id).cloned());
        let schedule = manifest_opt
            .as_ref()
            .map(|m| m.activity_schedule.as_str())
            .unwrap_or("crepuscular")
            .to_string();
        let avoid_r = manifest_opt
            .as_ref()
            .map(|m| m.avoidance_radius_m)
            .unwrap_or(5.5);
        let clip_spec = manifest_opt
            .as_ref()
            .and_then(|m| m.clip("active").or_else(|| m.clips.first()))
            .cloned()
            .unwrap_or(super::super::plenum_actor::PlenumClipSpec {
                name: "active".into(),
                duration_s: 0.667,
                looping: true,
                propulsion_window: [0.36, 0.96],
                stride_m: 1.0,
                max_bank_rad: 0.18,
            });
        let root_joint = manifest_opt
            .as_ref()
            .map(|m| m.root_joint_name.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| default_fauna_root_joint(&asset.id));

        // Step Tier 1 "VBC1" bytecode controller if cached & read back its computed state (`ANIM-06`).
        let vbc1_pose = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let prog = br.plenum.program_cache.get(&asset.id);
            let slot = br.plenum.actor_slots.get(&asset.id).copied();
            if let (Some(prog), Some(slot)) = (prog, slot) {
                let first_home = homes.first().map(|h| h.0).unwrap_or([0.0; 3]);
                let dist_m = (first_home[0] - rig.x).hypot(first_home[2] - rig.z);
                let PlenumRuntimeState {
                    ref mut vm_workspace,
                    ref mut actor_bank,
                    ..
                } = br.plenum;
                let _ = super::super::plenum_actor::tick_vbc1_actor_pooled(
                    vm_workspace,
                    &prog,
                    actor_bank,
                    slot,
                    dt_s,
                    anim_s,
                    dist_m,
                );
                if slot < actor_bank.world_pos64.len() {
                    Some([
                        actor_bank.world_pos64[slot][0],
                        actor_bank.world_pos64[slot][2],
                    ])
                } else {
                    Some([0.0, 0.0])
                }
            } else {
                None
            }
        });

        // Match optional `WildlifeFleet` Catmull-Rom spline actor (`wildlife_yield.rs`) for this species.
        let matching_fleet_kind = if id_lower.contains("macropus") || id_lower.contains("kangaroo") {
            Some(crate::runtime::wildlife_yield::WildlifeKind::EasternGreyKangaroo)
        } else if id_lower.contains("vombatus") || id_lower.contains("wombat") {
            Some(crate::runtime::wildlife_yield::WildlifeKind::Wombat)
        } else if id_lower.contains("malurus") || id_lower.contains("wren") {
            Some(crate::runtime::wildlife_yield::WildlifeKind::SuperbFairyWren)
        } else if id_lower.contains("platycercus") || id_lower.contains("rosella") {
            Some(crate::runtime::wildlife_yield::WildlifeKind::CrimsonRosella)
        } else {
            None
        };

        let inactive_tod = match schedule.as_str() {
            "diurnal" => is_dusk,
            "always" => false,
            _ => is_midday,
        };
        let phase_seed = (q_hash(&asset.id) % 31) as f64;
        let (in_burst, active_t) = intermittent_cycle(anim_s, 28.0, 0.28, phase_seed);
        let step_count = super::super::plenum_actor::clip_propulsion_step(active_t, &clip_spec);
        let mut any_stepping = false;

        for (i, (p, &(home, rest_q, sc, agl_offset))) in
            asset.placements.iter_mut().zip(homes.iter()).enumerate()
        {
            if inactive_tod && i >= 2 {
                hide_placement(p, home);
                continue;
            }
            let habitat = classify_fauna_habitat(&asset.id, agl_offset);
            let off = (i as f64) * 1.91;

            // Check if a stepped WildlifeFleet spline actor lies near this placement's home territory.
            let fleet_actor = matching_fleet_kind.and_then(|kind| {
                fleet_actors
                    .iter()
                    .filter(|a| a.kind == kind)
                    .nth(i)
                    .filter(|a| (a.pos_enu[0] - home[0]).hypot(a.pos_enu[1] - home[2]) <= 65.0)
            });

            let (raw_x, raw_z, heading_override) = if let Some(fa) = fleet_actor {
                (
                    fa.pos_enu[0],
                    fa.pos_enu[1],
                    if fa.vel_enu[0].hypot(fa.vel_enu[1]) > 0.05 {
                        Some(fa.vel_enu[0].atan2(fa.vel_enu[1]))
                    } else {
                        None
                    },
                )
            } else {
                let r = if vbc1_pose.is_some() || in_burst || habitat == FaunaHabitatKind::ObligateAquatic {
                    3.2 + ((i % 3) as f64) * 1.1
                } else {
                    0.0
                };
                let (vbx, vbz) = vbc1_pose
                    .map(|v| (v[0].clamp(-2.5, 2.5), v[1].clamp(-2.5, 2.5)))
                    .unwrap_or((0.0, 0.0));
                let theta = step_count * 0.28 + off;
                (
                    home[0] + r * theta.cos() + vbx,
                    home[2] + r * 0.78 * theta.sin() + vbz,
                    None,
                )
            };

            let (ax, az) = avoid_vehicle_xz(raw_x, raw_z, rig, avoid_r);
            let x = enforce_cotter_habitat_xz(ax, az, home[0], home[2], habitat, in_cotter_catchment);
            let z = az;
            let prev_xz = [p.translation[0], p.translation[2]];
            let moved = (x - home[0]).hypot(z - home[2]) > 0.05;
            if moved {
                any_stepping = true;
            }
            let gy = sample_ground(x, z);
            let world_y = match habitat {
                FaunaHabitatKind::ObligateAquatic => {
                    let submergence = if id_lower.contains("maccullochella")
                        || id_lower.contains("cod")
                    {
                        0.22
                    } else {
                        0.04
                    };
                    let swim_y =
                        (super::super::locomotion::CATCHMENT_WATER_LEVEL_M - submergence).max(gy + 0.02);
                    if new_aquatic_wakes.len() < 6 {
                        let vx = ((x - prev_xz[0]) / dt_s.max(0.016)).clamp(-2.5, 2.5);
                        let vz = ((z - prev_xz[1]) / dt_s.max(0.016)).clamp(-2.5, 2.5);
                        new_aquatic_wakes.push([
                            x as f32,
                            z as f32,
                            0.35_f32,
                            vx as f32,
                            vz as f32,
                            0.020_f32,
                        ]);
                    }
                    swim_y
                }
                FaunaHabitatKind::AvianOrArboreal => {
                    let soar_bob = if agl_offset > 1.5 {
                        0.32 * (anim_s * 1.15 + off).sin()
                    } else {
                        0.0
                    };
                    gy + agl_offset + soar_bob
                }
                FaunaHabitatKind::TerrestrialDry => gy,
            };

            p.translation = [x, world_y, z];
            let (slope_pitch, slope_roll) = if matches!(habitat, FaunaHabitatKind::TerrestrialDry) {
                let n = super::super::locomotion::catchment_normal_at(x, z);
                let hdg = heading_override.unwrap_or_else(|| {
                    let theta = step_count * 0.28 + off;
                    (-theta.sin()).atan2(0.78 * theta.cos())
                });
                let fx = -hdg.sin();
                let fz = -hdg.cos();
                let rx = hdg.cos();
                let rz = -hdg.sin();
                let ny = (n[1] as f64).max(0.25);
                let p_rad = (-(n[0] as f64 * fx + n[2] as f64 * fz) / ny)
                    .atan()
                    .clamp(-0.42, 0.42);
                let r_rad = ((n[0] as f64 * rx + n[2] as f64 * rz) / ny)
                    .atan()
                    .clamp(-0.35, 0.35);
                (p_rad, r_rad)
            } else {
                (0.0, 0.0)
            };
            p.rotation = if let Some(hdg) = heading_override {
                quat_yaw_pitch_roll(hdg, slope_pitch, slope_roll)
            } else if moved {
                let theta = step_count * 0.28 + off;
                let dx = -theta.sin();
                let dz = 0.78 * theta.cos();
                let bank = if !inactive_tod && in_burst {
                    -clip_spec.max_bank_rad
                } else {
                    0.0
                };
                quat_yaw_pitch_roll(dx.atan2(dz), slope_pitch, slope_roll + bank)
            } else {
                rest_q
            };
            p.scale = sc;
        }
        let target_clip = if !inactive_tod && in_burst {
            "active"
        } else if any_stepping {
            "walk"
        } else {
            "rest"
        };
        pending_clips.push((root_joint, target_clip.to_string()));
        changed = true;
    }

    PLAY_BRIDGE.with(|b| {
        b.borrow_mut().active_aquatic_wakes = new_aquatic_wakes;
    });
    if has_ambient_wildlife && homes_map.is_empty() {
        changed |= apply_ambient_encounters(
            w,
            rig,
            anim_s,
            is_dusk,
            in_cotter_catchment,
            region.as_deref(),
            &act_snap,
            &mut pending_clips,
        );
    }

    for (root_name, clip_name) in &pending_clips {
        switch_species_clip(&mut w.portal, root_name, clip_name);
    }
    changed
}
