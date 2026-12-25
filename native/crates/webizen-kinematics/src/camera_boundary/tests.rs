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
