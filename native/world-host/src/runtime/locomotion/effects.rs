// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

use std::cell::Cell;

use serde_json::json;
use wasm_bindgen::JsValue;

use super::super::character::{
    joint, CharacterPose, CharacterPoseState, SKL2_REST_JOINTS, STANDING_HIP_HEIGHT_M,
};
use super::super::ocs_frames::ScaleRegime;
use super::state::ENGINE;
use super::terrain::catchment_river_x;
use super::types::{MovementMode, CATCHMENT_WATER_LEVEL_M};

thread_local! {
    static EXPLORER_IK_WAS_ACTIVE: Cell<bool> = const { Cell::new(false) };
    static LAST_VEHICLE_EXIT_IK_RESET_SEQ: Cell<u64> = const { Cell::new(0) };
}

const ALL_13_IK_JOINTS: &[usize] = &[
    joint::PELVIS_ROOT,
    joint::SPINE_LUMBAR,
    joint::SPINE_THORACIC,
    joint::RIBCAGE_STERNUM,
    joint::HEAD,
    joint::HIP_L,
    joint::KNEE_L,
    joint::ANKLE_L,
    joint::TOE_L,
    joint::HIP_R,
    joint::KNEE_R,
    joint::ANKLE_R,
    joint::TOE_R,
];

const CANDIDATE_EXPLORER_GROUPS: &[&str] = &[
    "explorer_male_root",
    "explorer_female_root",
    "explorer-character",
    "tim-homo-sapiens",
    "homo-sapiens",
    "homo-sapiens-male",
    "field-studio-operator-opt",
    "pelvis_root",
];

#[inline]
fn euler_pitch_yaw_roll_to_motor(
    rot_rad: [f32; 3],
    trans_m: [f64; 3],
) -> qualia_core_db::render::skeletal::Motor {
    let hp = 0.5 * (rot_rad[0] as f64);
    let hy = 0.5 * (rot_rad[1] as f64);
    let hr = 0.5 * (rot_rad[2] as f64);
    let (sp, cp) = hp.sin_cos();
    let (sy, cy) = hy.sin_cos();
    let (sr, cr) = hr.sin_cos();
    let rw = cy * cp * cr + sy * sp * sr;
    let rx = cy * sp * cr + sy * cp * sr;
    let ry = sy * cp * cr - cy * sp * sr;
    let rz = cy * cp * sr - sy * sp * cr;
    qualia_core_db::render::skeletal::Motor::from_rotation_translation([rw, rx, ry, rz], trans_m)
}

/// Resets ALL 13 Explorer IK joints (explicitly including `head` and `pelvis_root`) to identity
/// when exiting a vehicle (`REQ-RIG-02` coordination hook with `w4-sota10`).
pub(super) fn reset_all_13_explorer_ik_joints(portal: &mut qualia_core_db::QualiaPortal) {
    let ident = qualia_core_db::render::skeletal::Motor::identity();
    for group_name in CANDIDATE_EXPLORER_GROUPS {
        let group_hash = qualia_core_db::q_hash(group_name);
        let mut matched_any = false;
        for &j_idx in ALL_13_IK_JOINTS {
            let joint_hash = qualia_core_db::q_hash(SKL2_REST_JOINTS[j_idx].name);
            if let Ok(applied) = portal.set_scene_joint_delta(group_hash, joint_hash, ident) {
                if applied > 0 {
                    matched_any = true;
                }
            }
        }
        for arm_joint in ["shoulder_l", "elbow_l", "shoulder_r", "elbow_r"] {
            let _ = portal.set_scene_joint_delta(group_hash, qualia_core_db::q_hash(arm_joint), ident);
        }
        if matched_any {
            break;
        }
    }
    EXPLORER_IK_WAS_ACTIVE.with(|c| c.set(false));
}

/// Applies non-trivial 28-joint `ExplorerCharacter` pelvis, spine, head, and lower-limb foot IK
/// deltas directly into `QualiaPortal::set_scene_joint_delta`, honouring `on_vehicle_exit` resets.
pub(super) fn apply_explorer_ik_joint_deltas(
    portal: &mut qualia_core_db::QualiaPortal,
    pose: &CharacterPose,
    slope_deg: f64,
) {
    let exit_seq = super::super::play::vehicles::peek_vehicle_exit_seq();
    let needs_exit_reset = LAST_VEHICLE_EXIT_IK_RESET_SEQ.with(|c| {
        if exit_seq > c.get() {
            c.set(exit_seq);
            true
        } else {
            false
        }
    });
    if needs_exit_reset {
        reset_all_13_explorer_ik_joints(portal);
    }

    let foot_step_diff = (pose.left_foot_world_y_m - pose.right_foot_world_y_m).abs();
    let active_ik = pose.state != CharacterPoseState::IdleBreathing
        || slope_deg.abs() > 0.45
        || foot_step_diff > 0.015;
    let was_active = EXPLORER_IK_WAS_ACTIVE.with(|c| {
        let prev = c.get();
        c.set(active_ik);
        prev
    });
    if !active_ik && !was_active {
        return;
    }

    for group_name in CANDIDATE_EXPLORER_GROUPS {
        let group_hash = qualia_core_db::q_hash(group_name);
        let mut matched_any = false;
        for &j_idx in ALL_13_IK_JOINTS {
            let joint_hash = qualia_core_db::q_hash(SKL2_REST_JOINTS[j_idx].name);
            let delta = if active_ik {
                let trans = if j_idx == joint::PELVIS_ROOT {
                    [
                        pose.pelvis_offset_m[0] as f64,
                        (pose.pelvis_offset_m[1] - STANDING_HIP_HEIGHT_M) as f64,
                        pose.pelvis_offset_m[2] as f64,
                    ]
                } else {
                    [0.0, 0.0, 0.0]
                };
                euler_pitch_yaw_roll_to_motor(pose.joints[j_idx].rotation_rad, trans)
            } else {
                qualia_core_db::render::skeletal::Motor::identity()
            };
            if let Ok(applied) = portal.set_scene_joint_delta(group_hash, joint_hash, delta) {
                if applied > 0 {
                    matched_any = true;
                }
            }
        }
        if matched_any {
            break;
        }
    }
}

pub(super) fn update_riparian_water_wakes(w: &mut super::super::World) -> Result<(), JsValue> {
    if w.water_hidden_for_space || w.reduced || w.scene.water.is_none() {
        return Ok(());
    }
    let t_s = (w.last_frame * 0.001) as f64;
    let mut wakes = Vec::with_capacity(6 * 8);

    let live_aquatic_count = super::super::play::append_live_water_wakes(t_s, &mut wakes);
    if live_aquatic_count == 0 {
        let duck_phase = t_s * 0.14;
        let duck_z = 16.5 + 7.5 * duck_phase.sin();
        let duck_vz = 7.5 * 0.14 * duck_phase.cos();
        let duck_x = catchment_river_x(duck_z) + 2.2 * (duck_phase * 1.7).cos();
        let duck_vx = (catchment_river_x(duck_z + 0.5) - catchment_river_x(duck_z - 0.5)) * duck_vz
            - 2.2 * 1.7 * 0.14 * (duck_phase * 1.7).sin();
        wakes.extend_from_slice(&[
            duck_x as f32,
            duck_z as f32,
            t_s as f32,
            0.38_f32,
            duck_vx as f32,
            duck_vz as f32,
            0.022_f32,
            1.0_f32,
        ]);

        let plat_phase = t_s * 0.19 + 1.4;
        let plat_z = -7.0 + 5.8 * plat_phase.cos();
        let plat_vz = -5.8 * 0.19 * plat_phase.sin();
        let plat_x = catchment_river_x(plat_z) - 1.6 * (plat_phase * 1.3).sin();
        let plat_vx = (catchment_river_x(plat_z + 0.5) - catchment_river_x(plat_z - 0.5)) * plat_vz
            - 1.6 * 1.3 * 0.19 * (plat_phase * 1.3).cos();
        wakes.extend_from_slice(&[
            plat_x as f32,
            plat_z as f32,
            t_s as f32,
            0.32_f32,
            plat_vx as f32,
            plat_vz as f32,
            0.018_f32,
            1.0_f32,
        ]);
    }

    ENGINE.with(|e| {
        let core = e.borrow();
        if core.regime == ScaleRegime::LocalEnu {
            let (px, pz) = (core.pos[0], core.pos[2]);
            let river_dist = (px - catchment_river_x(pz)).abs();
            let ground_y = core.ground_y();
            if river_dist < 8.2 && ground_y <= CATCHMENT_WATER_LEVEL_M + 0.12 {
                let speed = core.last_speed_mps;
                if speed > 0.08 {
                    let vx = core.last_move_dir[0] * speed;
                    let vz = core.last_move_dir[1] * speed;
                    let hull_r = if core.mode == MovementMode::DriveVehicle {
                        1.35_f32
                    } else {
                        0.46_f32
                    };
                    let amp = ((speed * 0.016).clamp(0.018, 0.075)) as f32;
                    wakes.extend_from_slice(&[
                        px as f32,
                        pz as f32,
                        t_s as f32,
                        hull_r,
                        vx as f32,
                        vz as f32,
                        amp,
                        1.0_f32,
                    ]);
                }
            }
        }
    });

    w.portal.set_water_wakes_packed(&wakes)?;
    Ok(())
}

pub(super) fn sync_locomotion_receipt(w: &mut super::super::World) {
    ENGINE.with(|e| {
        let core = e.borrow();
        let ground = core.ground_y();
        let alt = core.altitude_m();
        w.receipt["movement_mode"] = json!(core.mode.as_str());
        w.receipt["rhizosphere_xray"] = json!(core.rhizosphere_xray);
        w.receipt["anatomy_xray"] = json!(core.anatomy_xray);
        w.receipt["camera_perspective"] = json!(core.perspective_str());
        w.receipt["ocs_regime"] = json!(core.regime.as_str());
        w.receipt["locomotion"] = json!({
            "mode": core.mode.as_str(),
            "altitude_m": alt,
            "ground_y_m": ground,
            "wading": core.is_wading(),
            "water_depth_m": core.water_depth_m,
            "slope_deg": core.last_slope_deg,
            "fixed_hz": 64.0,
            "last_substeps": core.last_substeps,
            "ocs_regime": core.regime.as_str(),
            "pos": [core.pos[0], core.eye_y, core.pos[2]],
            "rhizosphere_xray": core.rhizosphere_xray,
            "anatomy_xray": core.anatomy_xray,
            "camera_perspective": core.perspective_str()
        });
    });
}
