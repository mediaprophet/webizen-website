//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Deterministic 28-joint `SKL2` posture evaluation across standing, gait, crouch, sit,
//! inspect, airborne, and seated driver poses.

use super::skl2_skeleton::{
    joint, rest_pose_28, ANKLE_HEIGHT_M, LEG_LOWER_LENGTH_M, LEG_UPPER_LENGTH_M,
    RESTING_RESPIRATION_HZ, STANDING_HIP_HEIGHT_M,
};
use super::two_bone_ik::{solve_seated_arm_ik, solve_two_bone_ik_2d};
use super::{
    steering_wheel_hand_targets_rel_pelvis, CharacterPose, CharacterPoseState,
    INSPECT_REACH_TARGET_L_M, INSPECT_REACH_TARGET_R_M, SEATED_DRIVER_HIP_PITCH_DEG,
    SEATED_DRIVER_KNEE_PITCH_DEG, SEATED_DRIVER_PELVIS_OFFSET_M,
};
use std::f32::consts::{PI, TAU};

#[inline]
fn deg(d: f32) -> f32 {
    d.to_radians()
}

/// Evaluate the deterministic 28-joint `SKL2` character pose with explicit starting phases.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_character_pose_with_phases(
    state: CharacterPoseState,
    ground_left_y: f32,
    ground_right_y: f32,
    slope_rad: f32,
    steering_angle_rad: f32,
    dt_s: f32,
    reduced_motion: bool,
    gait_phase_in: f32,
    breath_phase_in: f32,
) -> CharacterPose {
    let dt = if dt_s.is_finite() {
        dt_s.clamp(0.0, 0.1)
    } else {
        0.0
    };
    let gl = if ground_left_y.is_finite() {
        ground_left_y
    } else {
        0.0
    };
    let gr = if ground_right_y.is_finite() {
        ground_right_y
    } else {
        0.0
    };
    let slope = if slope_rad.is_finite() {
        slope_rad.clamp(-0.75, 0.75)
    } else {
        0.0
    };
    let steer = if steering_angle_rad.is_finite() {
        steering_angle_rad.clamp(-1.35, 1.35)
    } else {
        0.0
    };

    let motion_scale = if reduced_motion { 0.0 } else { 1.0 };

    // Advance respiratory and gait phases deterministically.
    let breath_rate_hz = match state {
        CharacterPoseState::Sprinting => 0.55,
        CharacterPoseState::Jogging => 0.38,
        CharacterPoseState::Walking => 0.28,
        _ => RESTING_RESPIRATION_HZ,
    };
    let breath_phase = (breath_phase_in + dt * TAU * breath_rate_hz * motion_scale).rem_euclid(TAU);
    let chest_expansion_m = 0.012 * (0.5 + 0.5 * breath_phase.sin()) * motion_scale;

    let (gait_freq_hz, stride_half_m, lift_m, arm_swing_rad) = match state {
        CharacterPoseState::Walking => (1.75, 0.34, 0.09, 0.42),
        CharacterPoseState::Jogging => (2.55, 0.48, 0.16, 0.78),
        CharacterPoseState::Sprinting => (3.45, 0.62, 0.24, 1.15),
        _ => (0.0, 0.0, 0.0, 0.0),
    };
    let gait_phase = (gait_phase_in + dt * TAU * gait_freq_hz * motion_scale).rem_euclid(TAU);

    let mut joints = rest_pose_28();
    let ground_center_y = 0.5 * (gl + gr);
    let dh_l = (gl - ground_center_y).clamp(-0.32, 0.32);
    let dh_r = (gr - ground_center_y).clamp(-0.32, 0.32);

    // Apply respiratory ribcage expansion across all postures.
    joints[joint::RIBCAGE_STERNUM].rotation_rad[0] =
        deg(3.5) * (0.5 + 0.5 * breath_phase.sin()) * motion_scale;
    joints[joint::RIBCAGE_STERNUM].local_pos_m[2] += chest_expansion_m;

    // Seated driver branch: ergonomic posture + steering wheel two-bone arm IK.
    if state == CharacterPoseState::SeatedDriver {
        let pelvis = SEATED_DRIVER_PELVIS_OFFSET_M;
        let dy_pelvis = pelvis[1] - STANDING_HIP_HEIGHT_M;
        let dz_pelvis = pelvis[2];
        for j in &mut joints {
            j.local_pos_m[1] += dy_pelvis;
            j.local_pos_m[2] += dz_pelvis;
        }

        joints[joint::PELVIS_ROOT].rotation_rad = [deg(-12.0), 0.0, 0.0];
        joints[joint::SPINE_LUMBAR].rotation_rad = [deg(-8.0), 0.0, 0.0];
        joints[joint::SPINE_THORACIC].rotation_rad = [deg(6.0), 0.0, 0.0];
        joints[joint::SPINE_CERVICAL].rotation_rad = [deg(5.0), 0.0, 0.0];
        joints[joint::NECK].rotation_rad = [deg(4.0), 0.0, 0.0];
        joints[joint::HEAD].rotation_rad = [deg(5.0), steer * 0.18, 0.0];

        // Seated driver legs: hip +95 deg, knee +65 deg (biomechanics.json).
        let hip_pitch = deg(SEATED_DRIVER_HIP_PITCH_DEG);
        let knee_pitch = deg(SEATED_DRIVER_KNEE_PITCH_DEG);
        for (hip_i, knee_i, ankle_i, toe_i, x_sign) in [
            (joint::HIP_L, joint::KNEE_L, joint::ANKLE_L, joint::TOE_L, 1.0_f32),
            (joint::HIP_R, joint::KNEE_R, joint::ANKLE_R, joint::TOE_R, -1.0_f32),
        ] {
            joints[hip_i].rotation_rad = [hip_pitch, deg(4.0 * x_sign), deg(6.0 * x_sign)];
            joints[knee_i].rotation_rad = [knee_pitch, 0.0, 0.0];
            joints[ankle_i].rotation_rad = [deg(if x_sign > 0.0 { -10.0 } else { -14.0 }), 0.0, 0.0];
            joints[toe_i].rotation_rad = [deg(if x_sign > 0.0 { 8.0 } else { 10.0 }), 0.0, 0.0];

            let hip_pos = joints[hip_i].local_pos_m;
            // Forward thigh vector rotated +95 deg from straight down (0, -1).
            let thigh_z = hip_pitch.sin() * LEG_UPPER_LENGTH_M;
            let thigh_y = -hip_pitch.cos() * LEG_UPPER_LENGTH_M;
            let knee_pos = [hip_pos[0], hip_pos[1] + thigh_y, hip_pos[2] + thigh_z];
            let shin_angle = hip_pitch - knee_pitch;
            let shin_z = shin_angle.sin() * LEG_LOWER_LENGTH_M;
            let shin_y = -shin_angle.cos() * LEG_LOWER_LENGTH_M;
            let ankle_pos = [knee_pos[0], knee_pos[1] + shin_y, knee_pos[2] + shin_z];

            joints[knee_i].local_pos_m = knee_pos;
            joints[ankle_i].local_pos_m = ankle_pos;
            joints[toe_i].local_pos_m = [ankle_pos[0], ankle_pos[1] - 0.04, ankle_pos[2] + 0.14];
        }

        // Steering wheel hand targets rotated by steering_angle_rad, solved with two-bone arm IK.
        let (target_l_rel, target_r_rel) = steering_wheel_hand_targets_rel_pelvis(steer);
        let target_l = [
            pelvis[0] + target_l_rel[0],
            pelvis[1] + target_l_rel[1],
            pelvis[2] + target_l_rel[2],
        ];
        let target_r = [
            pelvis[0] + target_r_rel[0],
            pelvis[1] + target_r_rel[1],
            pelvis[2] + target_r_rel[2],
        ];

        solve_seated_arm_ik(
            &mut joints,
            joint::CLAVICLE_L,
            joint::SHOULDER_L,
            joint::ELBOW_L,
            joint::WRIST_L,
            joint::HAND_L,
            joint::THUMB_L,
            target_l,
            1.0,
        );
        solve_seated_arm_ik(
            &mut joints,
            joint::CLAVICLE_R,
            joint::SHOULDER_R,
            joint::ELBOW_R,
            joint::WRIST_R,
            joint::HAND_R,
            joint::THUMB_R,
            target_r,
            -1.0,
        );

        let left_foot_world_y_m =
            ground_center_y + joints[joint::ANKLE_L].local_pos_m[1] - ANKLE_HEIGHT_M;
        let right_foot_world_y_m =
            ground_center_y + joints[joint::ANKLE_R].local_pos_m[1] - ANKLE_HEIGHT_M;

        return CharacterPose {
            state,
            joints,
            pelvis_offset_m: pelvis,
            left_foot_world_y_m,
            right_foot_world_y_m,
            gait_phase_rad: gait_phase,
            breath_phase_rad: breath_phase,
            chest_expansion_m,
            slope_lean_rad: 0.0,
            steering_angle_rad: steer,
            left_hand_target_local_m: target_l,
            right_hand_target_local_m: target_r,
        };
    }

    // Standing / Walking / Jogging / Sprinting / Airborne / Inspecting branch.
    let slope_lean_rad = (slope * 0.45).clamp(-0.30, 0.30);
    let gait_bob_m = if stride_half_m > 0.0 {
        -0.025 * (2.0 * gait_phase).cos().abs() * motion_scale
    } else {
        0.004 * breath_phase.sin() * motion_scale
    };

    // Drop pelvis on slopes or in crouch/sitting postures while staying within 2-bone IK reach.
    let pelvis_drop_m = match state {
        CharacterPoseState::Airborne => 0.06,
        CharacterPoseState::Crouching => -0.40 + dh_l.min(dh_r).min(0.0),
        CharacterPoseState::SittingGround => -0.58 + dh_l.min(dh_r).min(0.0),
        _ => dh_l.min(dh_r).min(0.0) - 0.015,
    };
    let pelvis_offset_m = [0.0, STANDING_HIP_HEIGHT_M + pelvis_drop_m + gait_bob_m, 0.0];
    let dy_root = pelvis_offset_m[1] - STANDING_HIP_HEIGHT_M;

    for j in &mut joints {
        j.local_pos_m[1] += dy_root;
    }

    // Spine lean into uphill slope + counter-rotation during gait.
    let torso_twist = if stride_half_m > 0.0 {
        0.10 * gait_phase.sin() * motion_scale
    } else {
        0.0
    };
    let forward_lean = slope_lean_rad
        + match state {
            CharacterPoseState::Walking => 0.05,
            CharacterPoseState::Jogging => 0.12,
            CharacterPoseState::Sprinting => 0.22,
            CharacterPoseState::Crouching => 0.24,
            CharacterPoseState::SittingGround => 0.08,
            CharacterPoseState::Inspecting => 0.16,
            _ => 0.0,
        };
    joints[joint::SPINE_LUMBAR].rotation_rad = [forward_lean * 0.45, torso_twist * 0.5, 0.0];
    joints[joint::SPINE_THORACIC].rotation_rad = [forward_lean * 0.55, torso_twist, 0.0];
    joints[joint::HEAD].rotation_rad = [-forward_lean * 0.35, 0.0, 0.0];

    // Arms: neutral relaxed arms-down, gait counter-swing, or inspecting reach.
    let mut left_hand_target_local_m = [0.22, pelvis_offset_m[1] - 0.12, 0.05];
    let mut right_hand_target_local_m = [-0.22, pelvis_offset_m[1] - 0.12, 0.05];

    if state == CharacterPoseState::Inspecting {
        left_hand_target_local_m = [
            pelvis_offset_m[0] + INSPECT_REACH_TARGET_L_M[0],
            pelvis_offset_m[1] + INSPECT_REACH_TARGET_L_M[1],
            pelvis_offset_m[2] + INSPECT_REACH_TARGET_L_M[2],
        ];
        right_hand_target_local_m = [
            pelvis_offset_m[0] + INSPECT_REACH_TARGET_R_M[0],
            pelvis_offset_m[1] + INSPECT_REACH_TARGET_R_M[1],
            pelvis_offset_m[2] + INSPECT_REACH_TARGET_R_M[2],
        ];
        solve_seated_arm_ik(
            &mut joints,
            joint::CLAVICLE_L,
            joint::SHOULDER_L,
            joint::ELBOW_L,
            joint::WRIST_L,
            joint::HAND_L,
            joint::THUMB_L,
            left_hand_target_local_m,
            1.0,
        );
        solve_seated_arm_ik(
            &mut joints,
            joint::CLAVICLE_R,
            joint::SHOULDER_R,
            joint::ELBOW_R,
            joint::WRIST_R,
            joint::HAND_R,
            joint::THUMB_R,
            right_hand_target_local_m,
            -1.0,
        );
    } else {
        let swing = arm_swing_rad * gait_phase.sin() * motion_scale;
        joints[joint::SHOULDER_L].rotation_rad = [-swing, 0.0, deg(-82.0)];
        joints[joint::SHOULDER_R].rotation_rad = [swing, 0.0, deg(82.0)];
        let elbow_bend = if stride_half_m > 0.0 {
            deg(22.0) + 0.35 * arm_swing_rad
        } else {
            deg(8.0)
        };
        joints[joint::ELBOW_L].rotation_rad = [elbow_bend, 0.0, 0.0];
        joints[joint::ELBOW_R].rotation_rad = [elbow_bend, 0.0, 0.0];
    }

    // Two-bone leg IK for ground-contacting feet (left phase = gait_phase, right = gait_phase + PI).
    let (foot_l_z, foot_l_lift) = if state == CharacterPoseState::Airborne {
        (0.10, 0.22)
    } else {
        let s = gait_phase.sin() * motion_scale;
        let lift = (gait_phase.cos().max(0.0)) * lift_m * motion_scale;
        (s * stride_half_m, lift)
    };
    let (foot_r_z, foot_r_lift) = if state == CharacterPoseState::Airborne {
        (-0.08, 0.16)
    } else {
        let phase_r = gait_phase + PI;
        let s = phase_r.sin() * motion_scale;
        let lift = (phase_r.cos().max(0.0)) * lift_m * motion_scale;
        (s * stride_half_m, lift)
    };

    let target_ankle_l = [foot_l_z, dh_l + ANKLE_HEIGHT_M + foot_l_lift];
    let target_ankle_r = [foot_r_z, dh_r + ANKLE_HEIGHT_M + foot_r_lift];

    let hip_l_pos = joints[joint::HIP_L].local_pos_m;
    let ik_l = solve_two_bone_ik_2d(
        [hip_l_pos[2], hip_l_pos[1]],
        target_ankle_l,
        LEG_UPPER_LENGTH_M,
        LEG_LOWER_LENGTH_M,
        1.0,
    );
    joints[joint::HIP_L].rotation_rad = [ik_l.upper_angle_rad, 0.0, 0.0];
    joints[joint::KNEE_L].rotation_rad = [ik_l.mid_bend_rad, 0.0, 0.0];
    joints[joint::ANKLE_L].rotation_rad =
        [slope - ik_l.upper_angle_rad + ik_l.mid_bend_rad * 0.5, 0.0, 0.0];
    joints[joint::KNEE_L].local_pos_m = [hip_l_pos[0], ik_l.mid_pos[1], ik_l.mid_pos[0]];
    joints[joint::ANKLE_L].local_pos_m = [hip_l_pos[0], ik_l.end_pos[1], ik_l.end_pos[0]];
    joints[joint::TOE_L].local_pos_m = [
        hip_l_pos[0],
        ik_l.end_pos[1] - 0.055,
        ik_l.end_pos[0] + 0.140,
    ];

    let hip_r_pos = joints[joint::HIP_R].local_pos_m;
    let ik_r = solve_two_bone_ik_2d(
        [hip_r_pos[2], hip_r_pos[1]],
        target_ankle_r,
        LEG_UPPER_LENGTH_M,
        LEG_LOWER_LENGTH_M,
        1.0,
    );
    joints[joint::HIP_R].rotation_rad = [ik_r.upper_angle_rad, 0.0, 0.0];
    joints[joint::KNEE_R].rotation_rad = [ik_r.mid_bend_rad, 0.0, 0.0];
    joints[joint::ANKLE_R].rotation_rad =
        [slope - ik_r.upper_angle_rad + ik_r.mid_bend_rad * 0.5, 0.0, 0.0];
    joints[joint::KNEE_R].local_pos_m = [hip_r_pos[0], ik_r.mid_pos[1], ik_r.mid_pos[0]];
    joints[joint::ANKLE_R].local_pos_m = [hip_r_pos[0], ik_r.end_pos[1], ik_r.end_pos[0]];
    joints[joint::TOE_R].local_pos_m = [
        hip_r_pos[0],
        ik_r.end_pos[1] - 0.055,
        ik_r.end_pos[0] + 0.140,
    ];

    let left_foot_world_y_m = ground_center_y + ik_l.end_pos[1] - ANKLE_HEIGHT_M;
    let right_foot_world_y_m = ground_center_y + ik_r.end_pos[1] - ANKLE_HEIGHT_M;

    CharacterPose {
        state,
        joints,
        pelvis_offset_m,
        left_foot_world_y_m,
        right_foot_world_y_m,
        gait_phase_rad: gait_phase,
        breath_phase_rad: breath_phase,
        chest_expansion_m,
        slope_lean_rad,
        steering_angle_rad: 0.0,
        left_hand_target_local_m,
        right_hand_target_local_m,
    }
}

/// Pure stateless entry point for evaluating the 28-joint `SKL2` pose from a zero phase baseline.
pub fn evaluate_character_pose(
    state: CharacterPoseState,
    ground_left_y: f32,
    ground_right_y: f32,
    slope_rad: f32,
    steering_angle_rad: f32,
    dt_s: f32,
    reduced_motion: bool,
) -> CharacterPose {
    evaluate_character_pose_with_phases(
        state,
        ground_left_y,
        ground_right_y,
        slope_rad,
        steering_angle_rad,
        dt_s,
        reduced_motion,
        0.0,
        0.0,
    )
}
