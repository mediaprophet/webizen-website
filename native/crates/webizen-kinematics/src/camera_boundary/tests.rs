//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Unit tests for camera boundary and 3D spring-arm occlusion.

use super::*;

#[test]
fn third_person_negative_pitch_pulls_in_above_flat_ground_preserving_upward_look() {
    let res = clamp_orbit_camera_above_ground(
        [0.0, 1.65, 0.0],
        0.0,
        -0.85,
        4.2,
        DEFAULT_CAMERA_GROUND_CLEARANCE_M,
        |_, _| 0.0,
    );
    assert!(res.clamped);
    assert!(
        res.eye[1] >= DEFAULT_CAMERA_GROUND_CLEARANCE_M - 1e-4,
        "eye Y ({:.3}) must respect flat ground clearance",
        res.eye[1]
    );
    assert!(
        (res.pitch - (-0.85)).abs() < 1e-4,
        "spring-arm pull-in must preserve upward-looking negative pitch (-0.85), got {:.4}",
        res.pitch
    );
    assert!(
        res.distance < 2.0 && res.distance >= MIN_SPRING_ARM_DISTANCE_M,
        "distance should pull inward smoothly, got {:.3}",
        res.distance
    );
}

#[test]
fn intermediate_ridge_crest_pulls_spring_arm_inward_without_pitch_whip() {
    let ridge = |_x: f64, z: f64| {
        let d = (z - 6.0).abs();
        if d < 2.5 {
            4.8 * (1.0 - d / 2.5)
        } else {
            0.0
        }
    };
    let res = clamp_orbit_camera_above_ground(
        [0.0, 1.5, 0.0],
        0.0,
        0.08,
        12.0,
        DEFAULT_CAMERA_GROUND_CLEARANCE_M,
        ridge,
    );
    assert!(
        res.clamped,
        "intermediate ridge between target and eye must trigger spring-arm pull-in"
    );
    assert!(
        res.distance < 5.0 && res.distance >= MIN_SPRING_ARM_DISTANCE_M,
        "camera distance ({:.2}) must pull in front of ridge at z=6.0",
        res.distance
    );
    assert!(
        (res.pitch - 0.08).abs() < 1e-4,
        "spring-arm pull-in must NOT whip pitch overhead (expected 0.08, got {:.4})",
        res.pitch
    );
    let g_eye = ridge(res.eye[0], res.eye[2]);
    assert!(res.eye[1] >= g_eye + DEFAULT_CAMERA_GROUND_CLEARANCE_M - 1e-4);
}

#[test]
fn panned_underground_target_and_steep_escarpment_stay_above_terrain() {
    let escarpment = |x: f64, z: f64| 12.0 + 0.85 * x.max(0.0) + 0.65 * z.max(0.0);
    let res = clamp_orbit_camera_above_ground(
        [20.0, 2.0, 15.0],
        0.6,
        0.05,
        18.0,
        DEFAULT_CAMERA_GROUND_CLEARANCE_M,
        escarpment,
    );
    assert!(res.clamped);
    let g_tgt = escarpment(res.target[0], res.target[2]);
    let g_eye = escarpment(res.eye[0], res.eye[2]);
    assert!(
        res.target[1] >= g_tgt + 0.22 - 1e-3,
        "target Y ({:.2}) must rise above escarpment ({:.2})",
        res.target[1],
        g_tgt
    );
    assert!(
        res.eye[1] >= g_eye + DEFAULT_CAMERA_GROUND_CLEARANCE_M - 1e-3,
        "eye Y ({:.2}) must clear escarpment ({:.2})",
        res.eye[1],
        g_eye
    );
}

#[test]
fn building_and_camper_obb_pull_spring_arm_in_front_of_wall() {
    let camper = CameraObstacle3d::obb(0.0, 0.0, 2.4, 1.15, 2.6, 0.8, 0.0);
    let res = resolve_spring_arm_occlusion(
        [0.0, 1.5, 0.0],
        0.0,
        0.12,
        4.5,
        DEFAULT_CAMERA_GROUND_CLEARANCE_M,
        &[camper],
        |_, _| 0.0,
    );
    assert!(
        res.clamped,
        "camper OBB blocking sightline must pull camera in"
    );
    assert!(
        res.eye[2] <= 1.60,
        "camera eye Z ({:.3}) must stop in front of camper front wall at z=1.6",
        res.eye[2]
    );
    assert!(
        (res.pitch - 0.12).abs() < 1e-4,
        "wall occlusion must preserve user pitch"
    );
}

#[test]
fn first_person_and_crouch_heights_are_never_forced_to_two_metres() {
    for eye_h in [0.85_f64, 1.05, 1.22, 1.65] {
        let res = clamp_orbit_camera_above_ground(
            [0.0, eye_h, 0.0],
            0.4,
            -0.95,
            0.05,
            FIRST_PERSON_SAFETY_CLEARANCE_M,
            |_, _| 0.0,
        );
        assert!(
            !res.clamped,
            "valid eye height {eye_h} m with upward look must not be clamped"
        );
        assert!((res.target[1] - eye_h).abs() < 1e-6);
        assert!((res.pitch - (-0.95)).abs() < 1e-6);
    }
}

#[test]
fn shortest_arc_slerp_and_avatar_proximity_fade_continuity() {
    let q0 = pose_6dof_quat_from_yaw_pitch_roll(0.20, 0.0, 0.0);
    let q1 = pose_6dof_quat_from_yaw_pitch_roll(-0.20, 0.0, 0.0);
    let q1_neg = [-q1[0], -q1[1], -q1[2], -q1[3]];
    let mid = slerp_quat_shortest_arc(q0, q1_neg, 0.5);
    // Midpoint between +0.20 and -0.20 yaw is identity [0, 0, 0, 1]
    assert!(mid[0].abs() < 1e-5 && mid[1].abs() < 1e-5 && mid[2].abs() < 1e-5);
    assert!((mid[3] - 1.0).abs() < 1e-5);

    assert_eq!(avatar_proximity_fade_alpha(0.35), 0.0);
    assert!((avatar_proximity_fade_alpha(0.60) - 0.5).abs() < 1e-5);
    assert_eq!(avatar_proximity_fade_alpha(0.85), 1.0);
}

#[test]
fn ten_thousand_step_terrain_clearance_fuzz_never_clips_underground() {
    let terrain = |x: f64, z: f64| {
        let ridge = 14.0 * (-(((x - 18.0).powi(2) + (z + 12.0).powi(2)) / 240.0)).exp();
        let valley = 4.0 * (x * 0.065).sin() * (z * 0.055).cos();
        let cliff = 0.72 * (x - 45.0).max(0.0);
        2.0 + ridge + valley + cliff
    };
    let obstacles = [
        CameraObstacle3d::obb(-19.5, terrain(-19.5, 27.0), 27.0, 1.2, 2.5, 2.2, 0.3),
        CameraObstacle3d::cylinder(6.0, terrain(6.0, 4.0), 4.0, 0.9, 14.0),
    ];
    let mut seed: u64 = 0x5EED_CAFE_1234_5678;
    let mut next_u = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as f64) / ((1u64 << 31) as f64)
    };
    let (mut tx, mut tz) = (-22.0_f64, 28.0_f64);
    let (mut yaw, mut pitch, mut dist) = (0.5_f64, 0.15_f64, 16.0_f64);
    for step in 0..10_000 {
        tx = (tx + (next_u() - 0.5) * 9.0).clamp(-80.0, 80.0);
        tz = (tz + (next_u() - 0.5) * 9.0).clamp(-80.0, 80.0);
        let ty = terrain(tx, tz) + (next_u() * 14.0 - 5.0);
        yaw = (yaw + (next_u() - 0.5) * 1.4).rem_euclid(std::f64::consts::TAU);
        pitch = (pitch + (next_u() - 0.5) * 0.9).clamp(-1.35, 1.42);
        dist = if step % 11 == 0 {
            0.06
        } else {
            (dist * (0.65 + next_u() * 0.85)).clamp(0.4, 48.0)
        };
        let margin = if dist <= MIN_SPRING_ARM_DISTANCE_M {
            FIRST_PERSON_SAFETY_CLEARANCE_M
        } else {
            DEFAULT_CAMERA_GROUND_CLEARANCE_M
        };
        let res = resolve_spring_arm_occlusion(
            [tx, ty, tz],
            yaw,
            pitch,
            dist,
            margin,
            &obstacles,
            terrain,
        );
        let g_eye = terrain(res.eye[0], res.eye[2]);
        assert!(
            res.eye[1] >= g_eye + margin - 1e-3,
            "step {step}: eye.y ({:.4}) dipped below terrain ({:.4}) + margin ({:.4})",
            res.eye[1],
            g_eye,
            margin
        );
    }
}

