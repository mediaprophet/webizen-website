// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Pure-Rust deterministic unit tests for the single-owner 6-DOF `CameraDirector`
//! (`REQ-SIM-03`, `REQ-RENDER-04`).

use super::*;
use webizen_kinematics::camera_boundary::CameraObstacle3d;

#[test]
fn shortest_arc_slerp_negates_antipodal_quaternion_without_360_flip() {
    let a0 = 10.0_f32.to_radians() * 0.5;
    let a1 = -10.0_f32.to_radians() * 0.5;
    let q0 = [0.0, a0.sin(), 0.0, a0.cos()];
    let q1_antipodal = [0.0, -a1.sin(), 0.0, -a1.cos()];
    let raw_dot = q0[0] * q1_antipodal[0]
        + q0[1] * q1_antipodal[1]
        + q0[2] * q1_antipodal[2]
        + q0[3] * q1_antipodal[3];
    assert!(raw_dot < 0.0);

    let mid = slerp_quat_shortest_arc(q0, q1_antipodal, 0.5);
    let fwd_mid = quat_rotate_vec3(mid, [0.0, 0.0, -1.0]);
    assert!(fwd_mid[0].abs() < 1.0e-5 && (fwd_mid[2] - (-1.0)).abs() < 1.0e-5);
}

#[test]
fn c1_endpoint_continuity_and_350_to_650ms_transition_completion() {
    let mut dir = CameraDirector::new();
    let e0 = [-22.0_f32, 6.14, 28.0];
    let e1 = [-10.0_f32, 14.5, 42.0];
    let (_, q0) = orbit_camera_to_pose_6dof(e0, 0.2, 0.15, 3.4);
    let (_, q1) = orbit_camera_to_pose_6dof(e1, -0.6, 0.35, 16.0);

    // Duration is clamped within [350, 650] ms.
    dir.begin_transition(e0, q0, 45.0, 400.0);
    assert!(dir.is_active());
    assert!((dir.transition.duration_ms() - 400.0).abs() < 1e-4);

    let s0 = dir.evaluate(1000.0, e1, q1, 52.0, false);
    assert!(s0.active && (s0.progress_u - 0.0).abs() < 1.0e-6);

    // C1 zero velocity at u=0.
    let s_eps = dir.evaluate(1000.4, e1, q1, 52.0, false);
    let v_start = ((s_eps.eye[0] - s0.eye[0]) / 0.001).abs();
    assert!(v_start < 0.05, "C1 start velocity must vanish near u=0, got {v_start}");

    // Midpoint u = 0.5.
    let s_mid = dir.evaluate(1200.0, e1, q1, 52.0, false);
    assert!(s_mid.active);
    for i in 0..3 {
        assert!((s_mid.eye[i] - 0.5 * (e0[i] + e1[i])).abs() < 1.0e-4);
    }

    // Complete at u = 1.0 (t = 1400 ms).
    let s1 = dir.evaluate(1400.0, e1, q1, 52.0, false);
    assert!(!s1.active && !dir.is_active());
    assert!((s1.fov_y_deg - 52.0).abs() < 1.0e-5);
}

#[test]
fn reduced_motion_snaps_instantly_and_clears_transition() {
    let mut dir = CameraDirector::new();
    dir.begin_transition([0.0, 2.0, 0.0], [0.0, 0.0, 0.0, 1.0], 45.0, 420.0);
    assert!(dir.is_active());
    let target_eye = [12.0, 5.5, -18.0];
    let (_, target_quat) = orbit_camera_to_pose_6dof(target_eye, 1.1, 0.25, 4.0);
    let snapped = dir.evaluate(1000.0, target_eye, target_quat, 48.0, true);
    assert!(!snapped.active && !dir.is_active());
    assert_eq!(snapped.eye, target_eye);
}

#[test]
fn hor_plus_fov_preserves_at_least_52_deg_horizontal_on_390x844_portrait() {
    let (fov_y, fov_x) = resolve_hor_plus_fov(390.0, 844.0, 45.0);
    assert!(
        fov_x >= 51.99,
        "390x844 portrait MUST preserve >= 52 deg horizontal FOV, got {fov_x} (fov_y={fov_y})"
    );
    assert!(fov_y > 80.0, "portrait vertical FOV must expand via Hor+, got {fov_y}");

    let (desk_y, desk_x) = resolve_hor_plus_fov(1280.0, 720.0, 45.0);
    assert!((desk_y - 45.0).abs() < 1e-4);
    assert!(desk_x > 70.0);
}

#[test]
fn reverse_z_infinite_far_plane_distinguishes_005m_leaf_earth_and_384400km_moon() {
    let near = 0.05_f32;
    let proj = reverse_z_infinite_perspective_rh((22.5_f32.to_radians()).tan(), 16.0 / 9.0, near);
    assert_eq!(proj[2][2], 0.0);
    assert_eq!(proj[2][3], -1.0);
    assert!((proj[3][2] - near).abs() < 1e-7);

    let z_leaf = reverse_z_ndc_depth(near, 0.05);
    let z_tree = reverse_z_ndc_depth(near, 100.0);
    let z_earth = reverse_z_ndc_depth(near, 6_371_000.0);
    let z_moon = reverse_z_ndc_depth(near, 384_400_000.0);
    assert!((z_leaf - 1.0).abs() < 1e-6);
    assert!(z_leaf > z_tree && z_tree > z_earth && z_earth > z_moon && z_moon > 0.0);
    assert!(
        (z_earth - z_moon) > 1e-10,
        "Reverse-Z Depth32Float must distinguish Earth vs 384,400 km Moon without Z-fighting"
    );
}

#[test]
fn yaw_wrap_shortest_arc_and_non_ratcheting_orbit_pan_025m_to_400000km() {
    assert!((wrap_angle_pi_f32(std::f32::consts::TAU + 0.2) - 0.2).abs() < 1e-5);
    assert!((shortest_arc_yaw_delta(3.0, -3.0) - (std::f32::consts::TAU - 6.0)).abs() < 1e-5);

    // Zoom spans full 0.25 m to 400,000 km (`400_000_000.0 m`).
    assert!((apply_orbit_zoom(0.3, -10_000.0) - ORBIT_ZOOM_MIN_M).abs() < 1e-5);
    assert!((apply_orbit_zoom(100_000_000.0, 20_000.0) - ORBIT_ZOOM_MAX_M).abs() < 1.0);

    // Repeated back-and-forth pan strokes never ratchet target Y!
    let start = [-22.0_f32, 6.0, 28.0];
    let p1 = compute_yaw_aligned_orbit_pan(start, 0.75, 16.0, 120.0, -80.0);
    let p2 = compute_yaw_aligned_orbit_pan(p1, 0.75, 16.0, -120.0, 80.0);
    assert!((p1[1] - start[1]).abs() < 1e-6, "orbit pan must not ratchet Y");
    assert!((p2[0] - start[0]).abs() < 1e-4 && (p2[2] - start[2]).abs() < 1e-4);
}

#[test]
fn first_person_zero_pivot_eye_heights_165_105_085_and_88_deg_pitch() {
    let foot = [10.0, 4.0, -5.0];
    for (h, expected_y) in [
        (EYE_HEIGHT_STANDING_M, 5.65),
        (EYE_HEIGHT_CROUCH_M, 5.05),
        (EYE_HEIGHT_SITTING_M, 4.85),
    ] {
        let (eye, _q, pivot_off) = evaluate_first_person_pose(foot, h, 0.4, 2.0);
        assert_eq!(pivot_off, 0.0, "1st-person eye-pivot offset must be exact 0.0 m");
        assert!((eye[0] - 10.0).abs() < 1e-5);
        assert!((eye[1] - expected_y as f32).abs() < 1e-5);
        assert!((eye[2] - (-5.0)).abs() < 1e-5);
    }
    let (_, q_up, _) = evaluate_first_person_pose(foot, EYE_HEIGHT_STANDING_M, 0.0, -2.5);
    let fwd = quat_rotate_vec3(q_up, [0.0, 0.0, -1.0]);
    let elev_deg = fwd[1].asin().to_degrees();
    assert!((elev_deg - 88.0).abs() < 0.1, "expected +88 deg up pitch, got {elev_deg}");
}

#[test]
fn cockpit_and_bonnet_chassis_parented_zero_lag_at_100kmh_and_115_deg_head_look() {
    // At 100 km/h (27.78 m/s), chassis advances 0.463 m per 60 Hz frame; camera stays strictly 0.0 m lag!
    let mount = [0.36, 1.18, -0.22];
    let p_t0 = [0.0, 1.0, 0.0];
    let p_t1 = [0.0, 1.0, -27.78 * (1.0 / 60.0)];
    let (e0, _, lag0) = evaluate_chassis_parented_vehicle_pose(p_t0, 0.0, 0.0, 0.0, mount, 0.0, 0.0);
    let (e1, q1, lag1) = evaluate_chassis_parented_vehicle_pose(p_t1, 0.0, 0.0, 0.0, mount, 3.0, 0.0);
    assert_eq!(lag0, 0.0);
    assert_eq!(lag1, 0.0);
    let dz_chassis = (p_t1[2] - p_t0[2]) as f32;
    let dz_eye = e1[2] - e0[2];
    assert!(
        (dz_eye - dz_chassis).abs() < 1e-5,
        "chassis-parented cockpit must have 0.0 m lag at 100 km/h: eye_dz={dz_eye}, chassis_dz={dz_chassis}"
    );
    // Head-look yaw clamped to +-115 deg (2.0071 rad).
    let fwd = quat_rotate_vec3(q1, [0.0, 0.0, -1.0]);
    let looked_yaw = (-fwd[0]).atan2(-fwd[2]);
    assert!(
        (looked_yaw.to_degrees() - 115.0).abs() < 0.5,
        "head-look yaw should clamp to 115 deg, got {}",
        looked_yaw.to_degrees()
    );
}

#[test]
fn five_ray_spring_arm_pulls_in_without_pitch_whip_and_recovers_smoothly() {
    let mut arm = SpringArm5RaySolver::new();
    let wall = CameraObstacle3d::obb(0.0, 0.0, 2.0, 5.0, 4.0, 0.3, 0.0);
    let target = [0.0_f32, 1.6, 0.0];

    // Desired eye is at z = +4.0 (behind wall at z = 1.7..2.3).
    let hit = arm.resolve(
        target,
        0.0,
        0.15,
        4.0,
        0.35,
        1.0 / 60.0,
        false,
        &[wall],
        |_o, _d, _m| None,
        |_x, _z| 0.0,
    );
    assert!(hit.occluded, "5-ray spring arm must detect wall obstacle");
    assert_eq!(hit.hit_ray_count, 5, "all 5 frustum-whisker rays hit wide wall");
    assert_eq!(hit.pitch_whip_rad, 0.0, "spring-arm occlusion must never whip pitch");
    assert!(hit.distance_m < 1.85, "spring arm must pull in front of wall, got {}", hit.distance_m);

    // Clear obstacle: spring arm recovers smoothly over multiple frames.
    let pulled = hit.distance_m;
    let mut prev = pulled;
    for _ in 0..30 {
        let rec = arm.resolve(
            target,
            0.0,
            0.15,
            4.0,
            0.35,
            1.0 / 60.0,
            false,
            &[],
            |_o, _d, _m| None,
            |_x, _z| 0.0,
        );
        assert!(rec.distance_m >= prev - 1e-5);
        prev = rec.distance_m;
    }
    assert!(prev > pulled + 1.0 && prev <= 4.0);
}

#[test]
fn bounding_sphere_specimen_framing_fits_portrait_and_landscape() {
    let (port_fov_y, _) = resolve_hor_plus_fov(390.0, 844.0, 45.0);
    let framing_port = frame_bounding_sphere_specimen(
        [2.0, 1.0, -3.0],
        1.2,
        port_fov_y,
        390.0 / 844.0,
        0.4,
        0.2,
        1.25,
    );
    assert!(framing_port.distance_m > 2.4 && framing_port.distance_m < 6.0);
    let framing_land =
        frame_bounding_sphere_specimen([2.0, 1.0, -3.0], 1.2, 45.0, 16.0 / 9.0, 0.4, 0.2, 1.25);
    assert!(framing_land.distance_m > 3.0 && framing_land.distance_m < 6.0);
}

#[test]
fn prepare_frame_commit_records_reverse_z_and_single_owner_telemetry() {
    let mut dir = CameraDirector::new();
    let (eye, quat) = orbit_camera_to_pose_6dof([1.0, 2.0, 3.0], 0.25, -1.45, 8.0);
    let commit = CameraPoseCommit {
        mode: CameraMode::ObserveOrbit,
        eye,
        quat,
        orbit_target: Some([1.0, 2.0, 3.0]),
        force_6dof: false,
        yaw: 0.25,
        pitch: -1.45,
        zoom: 8.0,
        fov_y_deg: 50.0,
        viewport_w: 1280.0,
        viewport_h: 720.0,
        near_m: 0.05,
        far_m: 250_000.0,
        occluded: false,
        hit_rays: 0,
        pitch_whip_rad: 0.0,
        cockpit_lag_m: 0.0,
        eye_pivot_offset_m: 8.0,
    };
    let sampled = dir.prepare_frame_commit(100.0, &commit, true, true);
    assert_eq!(sampled.eye, eye);
    let snap = dir.telemetry_snapshot();
    assert_eq!(snap.single_owner, "CameraDirector");
    assert!(snap.reverse_z_infinite);
    assert!((snap.pitch_rad - (-1.45)).abs() < 1e-5);
}
