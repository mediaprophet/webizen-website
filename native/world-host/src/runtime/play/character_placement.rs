//! Player explorer SKL1/SKL2 placement, angle wrapping, and resident instance flushing.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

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

/// Update the visible Male/Female playable `SKL1` Explorer placement & clip crossfade
/// (`idle`, `walk`, `run`, `crouch`, `crouch_walk`, `sit`, `jump`, `interact`, `wave`, `seated`).
pub(super) fn apply_player_explorer_placement(w: &mut World, rig: &VehicleRig, anim_s: f64) -> bool {
    if w.upload.is_null() {
        return false;
    }
    let has_explorer = w
        .scene
        .assets
        .iter()
        .any(|a| a.id == "player-explorer-male" || a.id == "player-explorer-female");
    if !has_explorer {
        return false;
    }

    let mode = current_mode();
    let (walk_pos, walk_yaw, walk_speed, sprinting, grounded, posture, move_dir) =
        super::super::locomotion::walker_full_state();
    let region = PLAY_BRIDGE.with(|b| b.borrow().drive_region.clone());

    let mut seated_ik_joints: Option<[(&'static str, [f64; 4]); 8]> = None;
    let mut clear_seated_ik = false;

    let (sex, scale_h, desired_clip, root_name, target_pos, target_yaw, hide_in_cockpit) =
        PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            // Clear expired action overrides (wave / interact)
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
                // Seated inside the VW Passat driver seat (Australian right-hand drive: right offset +0.36 m)
                // Evaluate 28-joint `character.rs` seated driver & 2-bone steering-wheel arm IK (`WP-26`, `WP-43`).
                let seated_pose = super::super::character::evaluate_character_pose(
                    super::super::character::CharacterPoseState::SeatedDriver,
                    rig.y as f32,
                    rig.y as f32,
                    rig.pitch_rad as f32,
                    rig.steer_rad as f32,
                    0.016,
                    w.reduced,
                );
                seated_ik_joints = Some(super::super::character::seated_driver_ik_joint_quats(&seated_pose));
                br.seated_ik_active = true;

                let fwd_x = -rig.yaw.sin();
                let fwd_z = -rig.yaw.cos();
                let right_x = rig.yaw.cos();
                let right_z = -rig.yaw.sin();
                let seat_x = rig.x + right_x * 0.36 - fwd_x * 0.24;
                let seat_z = rig.z + right_z * 0.36 - fwd_z * 0.24;
                let seat_y = rig.y + 0.04;
                let hide = matches!(
                    rig.camera_mode,
                    DriveCameraMode::CockpitDriver | DriveCameraMode::BonnetHood
                );
                br.player_explorer.facing_yaw = rig.yaw + std::f64::consts::PI;
                (
                    sex,
                    h_scale * 0.86,
                    "seated".to_string(),
                    root,
                    [seat_x, seat_y, seat_z],
                    br.player_explorer.facing_yaw,
                    hide,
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

                let clip = if let Some((ref act, _)) = br.player_explorer.action_override {
                    act.clone()
                } else if !grounded {
                    "jump".to_string()
                } else if posture == super::super::locomotion::ExplorerPosture::Sitting {
                    "sit".to_string()
                } else if posture == super::super::locomotion::ExplorerPosture::Crouching {
                    if walk_speed > 0.20 {
                        "crouch_walk".to_string()
                    } else {
                        "crouch".to_string()
                    }
                } else if walk_speed > 5.2 || (walk_speed > 0.35 && sprinting) {
                    "run".to_string()
                } else if walk_speed > 0.20 {
                    "walk".to_string()
                } else {
                    "idle".to_string()
                };
                // Smooth C^1 Hermite proximity scale/offset ramp across `0.85 m -> 0.35 m` (`WP-43`).
                let (prox_scale, prox_dy) = super::super::character::avatar_proximity_ramp_for_zoom(
                    super::super::locomotion::third_person_active(),
                    super::super::locomotion::active_walk_zoom(),
                );
                let hide_fp = prox_scale <= 0.01;
                (
                    sex,
                    h_scale * (prox_scale.max(0.01) as f64),
                    clip,
                    root,
                    [walk_pos[0], base_y + (prox_dy as f64), walk_pos[2]],
                    facing,
                    hide_fp,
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
                (sex, h_scale, clip, root, [stand_x, gy, stand_z], br.player_explorer.facing_yaw, false)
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
    let anatomy_mesh_mounted = !anatomy_active_asset_ids.is_empty()
        && anatomy_active_asset_ids
            .iter()
            .any(|aid| w.scene.assets.iter().any(|a| &a.id == aid));

    let mut changed = false;
    for asset in &mut w.scene.assets {
        if asset.id == "player-explorer-male" || asset.id == "player-explorer-female" {
            let show = asset.id == active_asset_id
                && !hide_in_cockpit
                && !super::super::space_taxi::walk_avatar_hidden()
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
            } else {
                changed |= upsert_single_placement(
                    asset,
                    &aid,
                    [target_pos[0], target_pos[1] - 60.0, target_pos[2]],
                    [0.0, 0.0, 0.0, 1.0],
                    [0.001, 0.001, 0.001],
                );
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
            } else {
                changed |= upsert_single_placement(
                    asset,
                    &aid,
                    [target_pos[0], target_pos[1] - 60.0, target_pos[2]],
                    [0.0, 0.0, 0.0, 1.0],
                    [0.001, 0.001, 0.001],
                );
            }
        } else if matches!(
            asset.id.as_str(),
            "field-studio-operator-opt"
                | "field-studio-operator-shirt"
                | "field-studio-operator-shorts"
                | "field-studio-operator-hair"
        ) {
            let aid = format!("stowed-{}", asset.id);
            changed |= upsert_single_placement(
                asset,
                &aid,
                [0.0, -500.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [0.001, 0.001, 0.001],
            );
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
    // Apply live `SeatedDriver` 8-joint IK Motor deltas to `QualiaPortal` (`WP-43`), or reset to
    // identity on exit so on-foot walk/idle clips remain unbent.
    if let Some(joints) = seated_ik_joints {
        for (joint_name, quat_wxyz) in joints {
            let motor = qualia_core_db::render::skeletal::Motor::from_rotation_translation(
                quat_wxyz,
                [0.0, 0.0, 0.0],
            );
            let _ = w
                .portal
                .set_scene_joint_delta(root_hash, q_hash(joint_name), motor);
        }
    } else if clear_seated_ik {
        let ident = qualia_core_db::render::skeletal::Motor::identity();
        for joint_name in [
            "shoulder_l",
            "elbow_l",
            "shoulder_r",
            "elbow_r",
            "hip_l",
            "knee_l",
            "hip_r",
            "knee_r",
        ] {
            let _ = w
                .portal
                .set_scene_joint_delta(root_hash, q_hash(joint_name), ident);
        }
    }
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


