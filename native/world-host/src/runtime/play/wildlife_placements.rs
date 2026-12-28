// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Living 60 Hz wildlife animation backed by `runtime::ethology` (`EthologyMobScheduler` +
//! `OwnedNavMesh3D` funnel steering + GPU structural cohort wind sway) — zero frozen ellipses (`REQ-RIG-03`).

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

fn sample_surface_normal(
    x: f64,
    z: f64,
    region: Option<&super::super::drive_region::DriveRegion>,
) -> [f32; 3] {
    if let Some(n) = crate::terrain_grid::live_terrain_normal_at(x, z) {
        return n;
    }
    let hx = live_ground_at(x + 0.4, z, region) - live_ground_at(x - 0.4, z, region);
    let hz = live_ground_at(x, z + 0.4, region) - live_ground_at(x, z - 0.4, region);
    let nx = (-hx / 0.8) as f32;
    let nz = (-hz / 0.8) as f32;
    let len = (nx * nx + 1.0 + nz * nz).sqrt().max(1e-6);
    [nx / len, 1.0 / len, nz / len]
}

/// Update live animated fauna placements from the 60 Hz `EthologyMobScheduler` & `OwnedNavMesh3D`
/// plus GPU structural cohort wind forcing and ambient encounters (retiring frozen 28 s ellipses).
pub(super) fn apply_wildlife_scene_placements(
    w: &mut World,
    rig: &VehicleRig,
    anim_s: f64,
) -> bool {
    if w.upload.is_null() {
        return false;
    }
    let region = PLAY_BRIDGE.with(|b| b.borrow().drive_region.clone());
    let apply_cotter_bounds = region.is_none();

    let (visitor_xz, visitor_vel_xz) = if rig.active {
        (
            [rig.x, rig.z],
            [-rig.yaw.sin() * rig.speed_mps, -rig.yaw.cos() * rig.speed_mps],
        )
    } else if current_mode() == MovementMode::WalkExplore {
        let (wp, _, ws, _, _, _, wd) = super::super::locomotion::walker_full_state();
        ([wp[0], wp[2]], [wd[0] * ws, wd[1] * ws])
    } else {
        ([w.camera.target[0] as f64, w.camera.target[2] as f64], [0.0, 0.0])
    };

    // 1. Register fauna home transforms and drain Plenum event bus.
    let mut fauna_meta: Vec<(
        usize,
        String,
        FaunaHabitatKind,
        Option<super::super::plenum_actor::PlenumActorManifest>,
    )> = Vec::new();
    let _delivered = PLAY_BRIDGE.with(|b| b.borrow_mut().plenum.event_bus.swap_and_drain_sorted());

    for (asset_idx, asset) in w.scene.assets.iter().enumerate() {
        if asset.placements.is_empty() {
            continue;
        }
        let Some(manifest_opt) = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let manifest = br.plenum.actor_manifests.get(&asset.id).cloned();
            let is_plenum_actor = manifest.is_some()
                || br.plenum.program_cache.get(&asset.id).is_some()
                || (!asset.id.starts_with("ambient-")
                    && (asset.url.contains("skl1") || asset.url.contains("skl2")));
            if !is_plenum_actor {
                return None;
            }
            if !br.wildlife_homes.contains_key(&asset.id) {
                let homes: Vec<([f64; 3], [f64; 4], [f64; 3], f64)> = asset
                    .placements
                    .iter()
                    .map(|p| {
                        let g = live_ground_at(p.translation[0], p.translation[2], region.as_deref());
                        let agl = if p.translation[1].is_finite() && g.is_finite() {
                            (p.translation[1] - g).max(0.0)
                        } else {
                            0.0
                        };
                        (p.translation, p.rotation, p.scale, agl)
                    })
                    .collect();
                br.wildlife_homes.insert(asset.id.clone(), homes);
            }
            Some(manifest)
        }) else {
            continue;
        };
        let home_agl = PLAY_BRIDGE.with(|b| {
            b.borrow()
                .wildlife_homes
                .get(&asset.id)
                .and_then(|v| v.first())
                .map(|h| h.3)
                .unwrap_or(0.0)
        });
        let habitat = classify_fauna_habitat(&asset.id, home_agl);
        fauna_meta.push((asset_idx, asset.id.clone(), habitat, manifest_opt));
    }

    // 2. Step GPU wind cohorts & 60 Hz `EthologyMobScheduler` with live terrain ground height.
    let ethology_poses = super::super::ethology::ETHOLOGY_STATE.with(|s| {
        let mut st = s.borrow_mut();
        let dt_s = if st.last_anim_s > 0.0 && anim_s >= st.last_anim_s {
            (anim_s - st.last_anim_s).clamp(1.0 / 120.0, 0.1)
        } else {
            1.0 / 60.0
        };
        st.last_anim_s = anim_s;

        for (_, asset_id, habitat, _) in &fauna_meta {
            let homes = PLAY_BRIDGE.with(|b| b.borrow().wildlife_homes.get(asset_id).cloned());
            if let Some(homes) = homes {
                for (p_idx, home) in homes.iter().enumerate() {
                    let patrol_r = match habitat {
                        FaunaHabitatKind::AvianOrArboreal => 16.0,
                        FaunaHabitatKind::ObligateAquatic => 10.0,
                        FaunaHabitatKind::TerrestrialDry => 13.0,
                    };
                    let gy = live_ground_at(home.0[0], home.0[2], region.as_deref());
                    let _ = st.world.ensure_actor(
                        asset_id,
                        p_idx,
                        [home.0[0], home.0[2]],
                        patrol_r,
                        habitat.to_ethology_code(),
                        gy,
                    );
                }
            }
        }
        // Keep ambient sentinel mob alive even before remote fauna .10d meshes finish streaming.
        if st.world.actors().is_empty() {
            let gy = live_ground_at(-14.0, 22.0, region.as_deref());
            let _ = st.world.ensure_actor(
                "cotter-macropus-mob-sentinel",
                0,
                [-14.0, 22.0],
                14.0,
                super::super::ethology::HABITAT_TERRESTRIAL_DRY,
                gy,
            );
        }

        let wind_tel = st.wind.step(dt_s as f32, None);
        st.world.step_frame(
            dt_s,
            visitor_xz,
            visitor_vel_xz,
            wind_tel.gust_alert_active,
            |px, pz| live_ground_at(px, pz, region.as_deref()),
        );

        let mut poses = BTreeMap::<(String, usize), ([f64; 2], f64, u16, f64)>::new();
        for a in st.world.actors() {
            poses.insert(
                (a.asset_id.clone(), a.placement_idx),
                (a.pos_xz, a.yaw_rad, a.active_posture, a.speed_mps),
            );
        }
        poses
    });

    let mut changed = false;
    let mut wakes: Vec<[f32; 6]> = Vec::with_capacity(8);
    let mut pending_clips: Vec<(String, String)> = Vec::new();

    // 3. Apply live `EthologyMobScheduler` poses, terrain surface alignment, and posture clips.
    for (asset_idx, asset_id, habitat, manifest_opt) in fauna_meta {
        let Some(homes) = PLAY_BRIDGE.with(|b| b.borrow().wildlife_homes.get(&asset_id).cloned())
        else {
            continue;
        };
        let asset = &mut w.scene.assets[asset_idx];
        let mut lead_clip = "walk";

        for (p_idx, placement) in asset.placements.iter_mut().enumerate() {
            let Some(&(home_pos, _home_rot, home_scale, home_agl)) = homes.get(p_idx) else {
                continue;
            };
            let Some(&(raw_xz, yaw, posture_id, speed_mps)) =
                ethology_poses.get(&(asset_id.clone(), p_idx))
            else {
                continue;
            };
            let mut x = enforce_cotter_habitat_xz(
                raw_xz[0],
                raw_xz[1],
                home_pos[0],
                home_pos[2],
                habitat,
                apply_cotter_bounds,
            );
            let mut z = raw_xz[1];
            if habitat == FaunaHabitatKind::TerrestrialDry {
                let (cx, cz) = clamp_outside_camp_obstacles(x, z, 0.72);
                x = cx;
                z = cz;
            }
            let ground_y = live_ground_at(x, z, region.as_deref());
            let y = match habitat {
                FaunaHabitatKind::ObligateAquatic => {
                    let water_y = super::super::vehicle::CATCHMENT_WATER_LEVEL_M;
                    let submerge = if asset_id.contains("cod") || asset_id.contains("maccullochella")
                    {
                        -0.28
                    } else {
                        -0.02
                    };
                    if wakes.len() < 8 && speed_mps > 0.05 {
                        wakes.push([
                            x as f32,
                            z as f32,
                            0.36,
                            (yaw.sin() * speed_mps) as f32,
                            (yaw.cos() * speed_mps) as f32,
                            (speed_mps * 0.022).clamp(0.012, 0.045) as f32,
                        ]);
                    }
                    (water_y + submerge).max(ground_y + 0.04)
                }
                FaunaHabitatKind::AvianOrArboreal => {
                    let soar = if home_agl >= 3.0 {
                        0.45 * (anim_s * 0.9 + (p_idx as f64)).sin()
                    } else {
                        0.0
                    };
                    ground_y + home_agl + soar
                }
                FaunaHabitatKind::TerrestrialDry => ground_y,
            };

            let (pitch, roll) = if habitat == FaunaHabitatKind::TerrestrialDry {
                let norm = sample_surface_normal(x, z, region.as_deref());
                let fwd_slope = (norm[0] as f64) * yaw.sin() + (norm[2] as f64) * yaw.cos();
                let side_slope = (norm[0] as f64) * yaw.cos() - (norm[2] as f64) * yaw.sin();
                ((-fwd_slope).clamp(-0.35, 0.35), side_slope.clamp(-0.28, 0.28))
            } else {
                (0.0, 0.0)
            };

            placement.translation = [x, y, z];
            placement.rotation = quat_yaw_pitch_roll(yaw, pitch, roll);
            placement.scale = home_scale;
            changed = true;
            if p_idx == 0 {
                lead_clip = super::super::ethology::posture_to_clip(posture_id);
            }
        }

        let root_name = manifest_opt
            .as_ref()
            .map(|m| m.root_joint_name.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| default_fauna_root_joint(&asset_id));
        pending_clips.push((root_name.to_string(), lead_clip.to_string()));
    }

    // 4. Step emergent quiet-clearing ambient encounters routed through `EthologyMobScheduler`.
    let act_snap = super::super::proximity_scheduler::current_activity_snapshot();
    let is_dusk = matches!(
        super::super::instruments::species::current_time_of_day(),
        super::super::instruments::species::TimeOfDayPreset::Dusk
    );
    changed |= apply_ambient_encounters(
        w,
        rig,
        anim_s,
        is_dusk,
        apply_cotter_bounds,
        region.as_deref(),
        &act_snap,
        &mut pending_clips,
    );

    // 5. Apply only changed skeletal clips on `QualiaPortal`.
    for (root_name, clip_name) in pending_clips {
        let need_clip = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let prev = br.wildlife_clips.get(&root_name).map(String::as_str);
            if prev != Some(clip_name.as_str()) {
                br.wildlife_clips.insert(root_name.clone(), clip_name.clone());
                true
            } else {
                false
            }
        });
        if need_clip {
            let _ = w
                .portal
                .select_scene_animation_clip(q_hash(&root_name), q_hash(&clip_name), 0.35);
        }
    }

    PLAY_BRIDGE.with(|b| {
        b.borrow_mut().active_aquatic_wakes = wakes;
    });
    let _ = super::super::ethology::publish_live_ethology_telemetry();
    changed
}
