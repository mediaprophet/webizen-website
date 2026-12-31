// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Player explorer `SKL2`/`SKL1` placement, 13/13 Explorer IK with live `QuadBvh64` slope
//! foot/toe raycasts, real frame `dt_s`, clean omission of hidden placements, and single-writer
//! 26-joint vehicle-exit reset including `head` (`REQ-RIG-02`, Wave 4 `MAJOR #5`, `MEDIUM #3`).

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(super) fn wrap_angle_pi(a: f64) -> f64 {
    let mut r = (a + std::f64::consts::PI) % std::f64::consts::TAU;
    if r < 0.0 {
        r += std::f64::consts::TAU;
    }
    r - std::f64::consts::PI
}

/// Update the visible Male/Female playable Explorer placement, clip crossfade, 13/13 Explorer IK
/// (`pelvis_root` hip drop, spine, ribcage, `head`, bilateral hips/knees/ankles/toes) raycasted
/// against live `QuadBvh64`, and clean 26-joint vehicle-exit reset (`REQ-RIG-02`).
pub(super) fn apply_player_explorer_placement(w: &mut World, rig: &VehicleRig, anim_s: f64) -> bool {
    if w.upload.is_null() {
        return false;
    }
    let ik_dt_s = super::super::rigging::next_explorer_ik_dt_s(anim_s);
    let has_explorer = w
        .scene
        .assets
        .iter()
        .any(|a| a.id == "player-explorer-male" || a.id == "player-explorer-female");
    if !has_explorer {
        // Still drain any queued vehicle-exit reset so telemetry reflects dismounts cleanly.
        let _ = super::super::rigging::consume_vehicle_exit_reset();
        super::super::rigging::publish_live_rigging_telemetry(w);
        return false;
    }

    let mode = current_mode();
    let (walk_pos, walk_yaw, walk_speed, sprinting, grounded, posture, move_dir) =
        super::super::locomotion::walker_full_state();
    let region = PLAY_BRIDGE.with(|b| b.borrow().drive_region.clone());

    let mut clear_seated_ik = false;
    let (sex, scale_h, desired_clip, root_name, target_pos, target_yaw, hide_in_cockpit, pose_state) =
        PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            if let Some((_, until_s)) = br.player_explorer.action_override {
                if anim_s >= until_s {
                    br.player_explorer.action_override = None;
                }
            }
            let sex = br.player_explorer.sex.clone();
            let root = if sex == "female" {
                "explorer_female_root"
            } else {
                "explorer_male_root"
            };
            let h_scale = br.player_explorer.height_scale.clamp(0.88, 1.12);

            if rig.active {
                br.seated_ik_active = true;
                let fwd_x = -rig.yaw.sin();
                let fwd_z = -rig.yaw.cos();
                let right_x = rig.yaw.cos();
                let right_z = -rig.yaw.sin();
                let seat_x = rig.x + right_x * 0.36 - fwd_x * 0.18;
                let seat_z = rig.z + right_z * 0.36 - fwd_z * 0.18;
                // Anchor driver seat to live terrain when `rig.y` is stale so the Explorer never floats above the roof.
                let ground_y = live_ground_at(seat_x, seat_z, region.as_deref());
                let seat_y = if (rig.y - ground_y).abs() > 1.8 {
                    ground_y + 0.05
                } else {
                    (rig.y - 0.30).max(ground_y - 0.05)
                };
                let is_open_top = br
                    .active_era_vehicle_asset_id
                    .as_deref()
                    .is_some_and(|id| id.contains("cabriolet"))
                    || rig.descriptor.id.contains("cabriolet");
                let hide = !is_open_top
                    || matches!(
                        rig.camera_mode,
                        DriveCameraMode::CockpitDriver | DriveCameraMode::BonnetHood
                    );
                br.player_explorer.facing_yaw = rig.yaw + std::f64::consts::PI;
                (
                    sex,
                    h_scale * 0.78,
                    "seated".to_string(),
                    root,
                    [seat_x, seat_y, seat_z],
                    br.player_explorer.facing_yaw,
                    hide,
                    super::super::character::CharacterPoseState::SeatedDriver,
                )
            } else if mode == MovementMode::WalkExplore {
                if br.seated_ik_active {
                    br.seated_ik_active = false;
                    clear_seated_ik = true;
                }
                let gy = live_ground_at(walk_pos[0], walk_pos[2], region.as_deref());
                let base_y = if !grounded { walk_pos[1].max(gy) } else { gy };
                let desired_facing = if walk_speed > 0.18
                    && (move_dir[0] * move_dir[0] + move_dir[1] * move_dir[1]) > 1e-4
                {
                    move_dir[0].atan2(move_dir[1])
                } else {
                    (walk_yaw as f64) + std::f64::consts::PI
                };
                let delta = wrap_angle_pi(desired_facing - br.player_explorer.facing_yaw);
                br.player_explorer.facing_yaw += delta * 0.32;
                let facing = br.player_explorer.facing_yaw;

                let is_crouch = posture == super::super::locomotion::ExplorerPosture::Crouching;
                let is_sit = posture == super::super::locomotion::ExplorerPosture::Sitting;
                let clip = if let Some((ref act, _)) = br.player_explorer.action_override {
                    act.clone()
                } else if !grounded {
                    "jump".to_string()
                } else if is_sit {
                    "sit".to_string()
                } else if is_crouch {
                    if walk_speed > 0.20 { "crouch_walk".to_string() } else { "crouch".to_string() }
                } else if walk_speed > 5.2 || (walk_speed > 0.35 && sprinting) {
                    "run".to_string()
                } else if walk_speed > 0.20 {
                    "walk".to_string()
                } else {
                    "idle".to_string()
                };
                let p_state = super::super::character::CharacterPoseState::classify_with_posture(
                    walk_speed as f32,
                    grounded,
                    br.player_explorer.action_override.is_some(),
                    false,
                    is_crouch,
                    is_sit,
                );
                let is_third_person = super::super::locomotion::third_person_active();
                let (prox_scale, prox_dy) = super::super::character::avatar_proximity_ramp_for_zoom(
                    is_third_person,
                    super::super::locomotion::active_walk_zoom(),
                );
                let hide_fp = !is_third_person || prox_scale <= 0.01;
                (
                    sex,
                    h_scale * (prox_scale.max(0.01) as f64),
                    clip,
                    root,
                    [walk_pos[0], base_y + (prox_dy as f64), walk_pos[2]],
                    facing,
                    hide_fp,
                    p_state,
                )
            } else {
                if br.seated_ik_active {
                    br.seated_ik_active = false;
                    clear_seated_ik = true;
                }
                let (stand_x, stand_z) = if region.is_some() {
                    let right_x = rig.yaw.cos();
                    let right_z = -rig.yaw.sin();
                    (rig.x + right_x * 1.85, rig.z + right_z * 1.85)
                } else {
                    (-17.85, 28.45)
                };
                let gy = live_ground_at(stand_x, stand_z, region.as_deref());
                let clip = br
                    .player_explorer
                    .action_override
                    .as_ref()
                    .map(|(a, _)| a.clone())
                    .unwrap_or_else(|| "idle".to_string());
                let hide_fp = mode == MovementMode::FlyGlide
                    && !super::super::locomotion::third_person_active();
                (
                    sex,
                    h_scale,
                    clip,
                    root,
                    [stand_x, gy, stand_z],
                    br.player_explorer.facing_yaw,
                    hide_fp,
                    super::super::character::CharacterPoseState::IdleBreathing,
                )
            }
        });

    let active_asset_id = if sex == "female" {
        "player-explorer-female"
    } else {
        "player-explorer-male"
    };
    let anatomy_active_asset_ids: Vec<String> = if super::super::locomotion::anatomy_xray_active() {
        PLAY_BRIDGE.with(|b| {
            let br = b.borrow();
            if is_explorer_tim_subject(&br.active_subject_id) {
                humancentrichealth_asset_specs(&br.active_anatomy_organ)
                    .into_iter()
                    .map(|(id, _)| id)
                    .collect()
            } else {
                Vec::new()
            }
        })
    } else {
        Vec::new()
    };
    let anatomy_mesh_mounted = super::anatomy_stream::is_anatomy_xray_slot_mounted()
        || (!anatomy_active_asset_ids.is_empty()
            && anatomy_active_asset_ids
                .iter()
                .any(|aid| w.scene.assets.iter().any(|a| &a.id == aid)));

    let mut changed = false;
    for asset in &mut w.scene.assets {
        if asset.id == "player-explorer-male" || asset.id == "player-explorer-female" {
            let show = asset.id == active_asset_id
                && !hide_in_cockpit
                && !super::super::space_taxi::walk_avatar_hidden()
                && !super::super::locomotion::rhizosphere_xray_active()
                && !anatomy_mesh_mounted;
            let aid = asset.id.clone();
            if show {
                changed |= upsert_single_placement(
                    asset,
                    &aid,
                    target_pos,
                    quat_yaw_pitch_roll(target_yaw, 0.0, 0.0),
                    [scale_h, scale_h, scale_h],
                );
            } else if !asset.placements.is_empty() {
                // Omit hidden explorer placements cleanly (zero subterranean y-60 sentinel).
                asset.placements.clear();
                changed = true;
            }
        } else if asset.id.starts_with("humancentrichealth-") {
            let show = anatomy_active_asset_ids.iter().any(|aid| aid == &asset.id)
                && !hide_in_cockpit
                && !super::super::space_taxi::walk_avatar_hidden();
            let aid = asset.id.clone();
            if show {
                changed |= upsert_single_placement(
                    asset,
                    &aid,
                    target_pos,
                    quat_yaw_pitch_roll(target_yaw, 0.0, 0.0),
                    [scale_h, scale_h, scale_h],
                );
            } else if !asset.placements.is_empty() {
                asset.placements.clear();
                changed = true;
            }
        } else if matches!(
            asset.id.as_str(),
            "field-studio-operator-opt"
                | "field-studio-operator-shirt"
                | "field-studio-operator-shorts"
                | "field-studio-operator-hair"
        ) {
            if !asset.placements.is_empty() {
                asset.placements.clear();
                changed = true;
            }
        }
    }

    let need_clip_switch = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        if br.player_explorer.active_clip != desired_clip {
            br.player_explorer.active_clip = desired_clip.clone();
            true
        } else {
            false
        }
    });
    let root_hash = q_hash(root_name);
    if need_clip_switch {
        let _ = w
            .portal
            .select_scene_animation_clip(root_hash, q_hash(&desired_clip), 0.22);
    }

    // Single authoritative Explorer IK writer (`MAJOR #5`):
    // 1. Seated driving: apply full seated driver joints (including `head` turn into corners).
    // 2. Vehicle exit (`consume_vehicle_exit_reset` or `clear_seated_ik`): apply ALL 26 identity
    //    resets cleanly and do NOT overwrite with `step_on_foot` in the same frame!
    // 3. On foot: cast 4 foot/toe rays against live `QuadBvh64` (`with_static_trimesh_bvh`) and
    //    step all 13/13 joints with real elapsed `ik_dt_s`.
    if rig.active {
        let seated_deltas = super::super::rigging::RIGGING_STATE.with(|s| {
            s.borrow_mut().explorer_ik.step_seated_driver(
                rig.y as f32,
                rig.pitch_rad as f32,
                rig.steer_rad as f32,
                ik_dt_s,
                w.reduced,
            )
        });
        let _ = super::super::rigging::explorer_ik::apply_joint_deltas_to_portal(
            &mut w.portal,
            root_hash,
            &seated_deltas,
        );
    } else if let Some(resets) = super::super::rigging::consume_vehicle_exit_reset().or_else(|| {
        clear_seated_ik.then(|| {
            super::super::rigging::RIGGING_STATE
                .with(|s| s.borrow_mut().explorer_ik.on_vehicle_exit())
        })
    }) {
        let _ = super::super::rigging::explorer_ik::apply_identity_resets_to_portal(
            &mut w.portal,
            root_hash,
            &resets,
        );
    } else {
        let contacts = super::physics::with_static_trimesh_bvh(|bvh| {
            super::super::rigging::raycast_feet_on_bvh(target_pos, target_yaw, bvh, |px, pz| {
                if let Some(surf) = crate::terrain_grid::sample_active_terrain_surface(px, pz) {
                    surf
                } else {
                    let h = live_ground_at(px, pz, region.as_deref());
                    let hx = live_ground_at(px + 0.35, pz, region.as_deref())
                        - live_ground_at(px - 0.35, pz, region.as_deref());
                    let hz = live_ground_at(px, pz + 0.35, region.as_deref())
                        - live_ground_at(px, pz - 0.35, region.as_deref());
                    let nx = (-hx / 0.70) as f32;
                    let nz = (-hz / 0.70) as f32;
                    let len = (nx * nx + 1.0 + nz * nz).sqrt().max(1e-6);
                    (h, [nx / len, 1.0 / len, nz / len])
                }
            })
        });
        let ik_sol = super::super::rigging::RIGGING_STATE.with(|s| {
            s.borrow_mut()
                .explorer_ik
                .step_on_foot(pose_state, contacts, ik_dt_s, w.reduced)
        });
        let _ = super::super::rigging::explorer_ik::apply_joint_deltas_to_portal(
            &mut w.portal,
            root_hash,
            &ik_sol.joints,
        );
    }
    super::super::rigging::publish_live_rigging_telemetry(w);
    changed
}

pub(super) fn flush_resident_instances(w: &mut World) {
    let cam_xz = [w.camera.target[0] as f64, w.camera.target[2] as f64];
    if let Err(e) = super::super::instances::bind_resident_culled_fast(
        &mut w.portal,
        &w.scene,
        &w.upload,
        w.macros.as_ref(),
        cam_xz,
    ) {
        web_sys::console::warn_1(&e);
    }
}

pub(super) fn sync_vehicle_scene_placements(w: &mut World, rig: &VehicleRig) {
    if apply_vehicle_scene_placements(w, rig) {
        flush_resident_instances(w);
    }
}
