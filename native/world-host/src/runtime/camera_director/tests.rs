//! Unit tests for the `SE(3)` quaternion-SLERP camera transition director.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;

fn quat_rotate(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let [qx, qy, qz, qw] = q;
    let tx = 2.0 * (qy * v[2] - qz * v[1]);
    let ty = 2.0 * (qz * v[0] - qx * v[2]);
    let tz = 2.0 * (qx * v[1] - qy * v[0]);
    [
        v[0] + qw * tx + (qy * tz - qz * ty),
        v[1] + qw * ty + (qz * tx - qx * tz),
        v[2] + qw * tz + (qx * ty - qy * tx),
    ]
}

#[test]
fn shortest_arc_slerp_negates_antipodal_quaternion_without_360_flip() {
    // q0 = +10 deg yaw around +Y; q1 = -10 deg yaw encoded in the antipodal hemisphere (-q1)
    let a0 = 10.0_f32.to_radians() * 0.5;
    let a1 = -10.0_f32.to_radians() * 0.5;
    let q0 = [0.0, a0.sin(), 0.0, a0.cos()];
    let q1_antipodal = [0.0, -a1.sin(), 0.0, -a1.cos()]; // dot(q0, q1_antipodal) < 0!
    let raw_dot = q0[0] * q1_antipodal[0]
        + q0[1] * q1_antipodal[1]
        + q0[2] * q1_antipodal[2]
        + q0[3] * q1_antipodal[3];
    assert!(raw_dot < 0.0, "test setup requires negative dot product");

    let mid = slerp_quat_shortest_arc(q0, q1_antipodal, 0.5);
    // Midpoint between +10 deg and -10 deg yaw MUST look straight along -Z (0 deg), NOT +Z (180 deg)!
    let fwd_mid = quat_rotate(mid, [0.0, 0.0, -1.0]);
    assert!(
        fwd_mid[0].abs() < 1.0e-5 && (fwd_mid[2] - (-1.0)).abs() < 1.0e-5,
        "shortest-arc midpoint forward must be [0, 0, -1], got {:?}",
        fwd_mid
    );
}

#[test]
fn c1_endpoint_continuity_and_transition_completion() {
    let mut dir = CameraDirector::new();
    let e0 = [-22.0_f32, 6.14, 28.0];
    let e1 = [-10.0_f32, 14.5, 42.0];
    let (_, q0) = orbit_camera_to_pose_6dof(e0, 0.2, 0.15, 3.4);
    let (_, q1) = orbit_camera_to_pose_6dof(e1, -0.6, 0.35, 16.0);

    dir.begin_transition(e0, q0, 45.0, 380.0);
    assert!(dir.is_active());

    // u = 0.0 at t = 1000.0 ms
    let s0 = dir.evaluate(1000.0, e1, q1, 52.0, false);
    assert!(s0.active);
    assert!((s0.progress_u - 0.0).abs() < 1.0e-6);
    for i in 0..3 {
        assert!((s0.eye[i] - e0[i]).abs() < 1.0e-5);
    }
    assert!((s0.fov_y_deg - 45.0).abs() < 1.0e-5);

    // Near-zero derivative at endpoints: step 0.38 ms (du = 0.001) -> ds = ~3e-6
    let s_eps = dir.evaluate(1000.38, e1, q1, 52.0, false);
    let v_start = ((s_eps.eye[0] - s0.eye[0]) / 0.001).abs();
    assert!(
        v_start < 0.05,
        "C1 start velocity should vanish near u=0, got {v_start}"
    );

    // Midpoint u = 0.5 at t = 1190.0 ms -> smoothstep(0.5) = 0.5
    let s_mid = dir.evaluate(1190.0, e1, q1, 52.0, false);
    assert!(s_mid.active);
    for i in 0..3 {
        let expected = 0.5 * (e0[i] + e1[i]);
        assert!((s_mid.eye[i] - expected).abs() < 1.0e-4);
    }

    // u = 1.0 at t = 1380.0 ms -> reaches target & clears active transition
    let s1 = dir.evaluate(1380.0, e1, q1, 52.0, false);
    assert!(!s1.active);
    assert!(!dir.is_active());
    for i in 0..3 {
        assert!((s1.eye[i] - e1[i]).abs() < 1.0e-5);
    }
    assert!((s1.fov_y_deg - 52.0).abs() < 1.0e-5);
}

#[test]
fn reduced_motion_snaps_instantly_and_clears_transition() {
    let mut dir = CameraDirector::new();
    dir.begin_transition([0.0, 2.0, 0.0], [0.0, 0.0, 0.0, 1.0], 45.0, 380.0);
    assert!(dir.is_active());

    let target_eye = [12.0, 5.5, -18.0];
    let (_, target_quat) = orbit_camera_to_pose_6dof(target_eye, 1.1, 0.25, 4.0);
    let snapped = dir.evaluate(1000.0, target_eye, target_quat, 48.0, true);
    assert!(!snapped.active);
    assert!(!dir.is_active());
    assert_eq!(snapped.eye, target_eye);
    assert!((snapped.fov_y_deg - 48.0).abs() < 1.0e-6);
}

#[test]
fn pose_from_camera_vectors_round_trips_arbitrary_6dof_orientations() {
    for &(yaw, pitch) in &[
        (0.0_f32, 0.0_f32),
        (0.63, 0.18),
        (-1.25, -0.42),
        (2.4, 0.95),
    ] {
        let (eye, q) = orbit_camera_to_pose_6dof([3.0, 4.0, -5.0], yaw, pitch, 8.0);
        let fwd = quat_rotate(q, [0.0, 0.0, -1.0]);
        let up = quat_rotate(q, [0.0, 1.0, 0.0]);
        let pose_9 = [
            eye[0], eye[1], eye[2], fwd[0], fwd[1], fwd[2], up[0], up[1], up[2],
        ];
        let (rec_eye, rec_q) = pose_from_camera_vectors(&pose_9).expect("valid pose_9");
        for i in 0..3 {
            assert!((rec_eye[i] - eye[i]).abs() < 1.0e-5);
        }
        let dot = (rec_q[0] * q[0] + rec_q[1] * q[1] + rec_q[2] * q[2] + rec_q[3] * q[3]).abs();
        assert!(
            (dot - 1.0).abs() < 1.0e-4,
            "reconstructed quaternion must represent identical 3D orientation (|dot|={dot})"
        );
    }
}

#[test]
fn avatar_proximity_fade_ramps_smoothly_between_035_and_085_metres() {
    assert_eq!(avatar_proximity_fade_alpha(0.20), 0.0);
    assert_eq!(avatar_proximity_fade_alpha(0.35), 0.0);
    let mid = avatar_proximity_fade_alpha(0.60);
    assert!((mid - 0.5).abs() < 1.0e-5);
    assert_eq!(avatar_proximity_fade_alpha(0.85), 1.0);
    assert_eq!(avatar_proximity_fade_alpha(3.40), 1.0);
}
