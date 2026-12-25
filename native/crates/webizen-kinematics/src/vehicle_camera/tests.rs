//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Unit tests for GTA-style critically-damped chase and cockpit camera.

use super::*;
use crate::vehicle::{wrap_angle, DriveCameraMode};
use std::f64::consts::{FRAC_PI_2, PI};

fn sample_snapshot(mode: DriveCameraMode) -> ChaseTargetSnapshot {
    ChaseTargetSnapshot {
        x: 0.0,
        y: 2.3,
        z: 0.0,
        yaw: -FRAC_PI_2,
        pitch_rad: 0.0,
        roll_rad: 0.0,
        speed_mps: 0.0,
        top_speed_kmh: 120.0,
        steer_rad: 0.0,
        throttle: 0.0,
        mode,
        trailer_attached: false,
        trailer_x: -5.3,
        trailer_z: 0.0,
    }
}

#[test]
fn critically_damped_spring_converges_without_overshoot() {
    let mut x = 0.0;
    let mut v = 0.0;
    let target = 10.0;
    for _ in 0..180 {
        let (nx, nv) = spring_critically_damped(x, v, target, 8.0, 1.0 / 60.0);
        assert!(
            nx <= target + 1e-9,
            "critically damped spring from rest must not overshoot target: {nx:.6}"
        );
        x = nx;
        v = nv;
    }
    assert!(
        (x - target).abs() < 1e-4,
        "spring should converge to target within 1e-4, got {x:.6}"
    );

    // Angle wrap convergence across the +-PI seam
    let mut ang = PI - 0.12;
    let mut ang_v = 0.0;
    let target_ang = -PI + 0.10;
    for _ in 0..180 {
        let (na, nav) = spring_critically_damped_angle(ang, ang_v, target_ang, 7.0, 1.0 / 60.0);
        ang = na;
        ang_v = nav;
    }
    assert!(
        wrap_angle(ang - target_ang).abs() < 1e-3,
        "angle spring should cross +-PI seam cleanly, residual={:.5}",
        wrap_angle(ang - target_ang)
    );
}

#[test]
fn speed_reactive_fov_scales_and_clamps_within_bounds() {
    let mut cam = GtaChaseCamera::new();
    let mut snap = sample_snapshot(DriveCameraMode::ChaseFollow);

    // Stationary -> fov_min_deg (54.0)
    let f_idle = cam.step_snapshot(snap, 1.0 / 60.0, |_, _| 2.0);
    assert!((f_idle.fov_deg - 54.0).abs() < 0.05);

    // Cruise at 75 km/h -> strictly between min and max
    snap.speed_mps = 75.0 / 3.6;
    let mut f_mid = f_idle;
    for _ in 0..180 {
        f_mid = cam.step_snapshot(snap, 1.0 / 60.0, |_, _| 2.0);
        assert!(
            f_mid.fov_deg >= 54.0 - 1e-4 && f_mid.fov_deg <= 68.0 + 1e-4,
            "FOV out of bounds: {:.2}",
            f_mid.fov_deg
        );
    }
    assert!(
        f_mid.fov_deg > 58.0 && f_mid.fov_deg < 67.5,
        "mid-speed FOV should breathe smoothly between 54 and 68, got {:.2}",
        f_mid.fov_deg
    );

    // Overspeed (180 km/h) -> strictly clamped at fov_max_deg (68.0)
    snap.speed_mps = 50.0;
    let mut f_fast = f_mid;
    for _ in 0..240 {
        f_fast = cam.step_snapshot(snap, 1.0 / 60.0, |_, _| 2.0);
    }
    assert!(
        (f_fast.fov_deg - 68.0).abs() < 0.05,
        "high-speed FOV should clamp at 68.0 deg, got {:.2}",
        f_fast.fov_deg
    );
}

#[test]
fn wide_tow_chase_frames_further_than_chase_follow_and_turn_look_ahead_leads() {
    let mut cam_chase = GtaChaseCamera::new();
    let mut cam_wide = GtaChaseCamera::new();

    let mut s_chase = sample_snapshot(DriveCameraMode::ChaseFollow);
    s_chase.trailer_attached = true;
    s_chase.speed_mps = 15.0;
    s_chase.steer_rad = 0.35; // turning right -> negative yaw lead

    let mut s_wide = s_chase;
    s_wide.mode = DriveCameraMode::WideTowChase;

    let mut f_chase = cam_chase.step_snapshot(s_chase, 1.0 / 60.0, |_, _| 2.0);
    let mut f_wide = cam_wide.step_snapshot(s_wide, 1.0 / 60.0, |_, _| 2.0);
    for _ in 0..120 {
        f_chase = cam_chase.step_snapshot(s_chase, 1.0 / 60.0, |_, _| 2.0);
        f_wide = cam_wide.step_snapshot(s_wide, 1.0 / 60.0, |_, _| 2.0);
    }

    assert!(
        f_wide.pose.zoom > f_chase.pose.zoom + 2.0,
        "WideTowChase zoom ({:.2}) must exceed ChaseFollow ({:.2})",
        f_wide.pose.zoom,
        f_chase.pose.zoom
    );
    assert!(
        f_chase.look_ahead_yaw_rad < -0.05,
        "right steering at speed should induce smooth negative yaw lead, got {:.4}",
        f_chase.look_ahead_yaw_rad
    );
    // WideTowChase target should shift rearward toward trailer_x (-5.3)
    assert!(
        f_wide.pose.target[0] < f_chase.pose.target[0] - 1.0,
        "WideTowChase target X ({:.2}) should frame rearward toward trailer vs ChaseFollow ({:.2})",
        f_wide.pose.target[0],
        f_chase.pose.target[0]
    );
}

#[test]
fn mouse_orbit_holds_then_auto_recenters_after_2_2s_forward_acceleration() {
    let mut cam = GtaChaseCamera::new();
    let mut snap = sample_snapshot(DriveCameraMode::ChaseFollow);
    cam.step_snapshot(snap, 1.0 / 60.0, |_, _| 2.0);

    cam.apply_mouse_orbit(0.85, 0.22);
    let (oy0, op0) = cam.orbit_offsets();
    assert!((oy0 - 0.85).abs() < 1e-6 && (op0 - 0.22).abs() < 1e-6);

    // Accelerate forward for 1.5s (< 2.2s): orbit offset must still hold
    snap.throttle = 0.8;
    snap.speed_mps = 12.0;
    for _ in 0..90 {
        cam.step_snapshot(snap, 1.0 / 60.0, |_, _| 2.0);
    }
    let (oy_mid, _) = cam.orbit_offsets();
    assert!(
        (oy_mid - 0.85).abs() < 1e-4,
        "orbit offset should hold before 2.2s delay, got {oy_mid:.4}"
    );

    // Continue accelerating forward for 3.0s more (total 4.5s > 2.2s): orbit must recenter
    for _ in 0..180 {
        cam.step_snapshot(snap, 1.0 / 60.0, |_, _| 2.0);
    }
    let (oy_end, op_end) = cam.orbit_offsets();
    assert!(
        oy_end.abs() < 0.02 && op_end.abs() < 0.02,
        "orbit offset should auto-recenter after 2.2s forward drive, got ({oy_end:.4}, {op_end:.4})"
    );
}

#[test]
fn terrain_ground_clearance_clamp_prevents_underground_clipping() {
    let mut cam = GtaChaseCamera::new();
    let snap = sample_snapshot(DriveCameraMode::ChaseFollow);
    // Steep bank rising sharply behind the vehicle (to the west, x < 0)
    let steep_bank_behind = |x: f64, _z: f64| {
        if x < -2.0 {
            2.0 + (-2.0 - x) * 1.15
        } else {
            2.0
        }
    };

    let frame = cam.step_snapshot(snap, 1.0 / 60.0, steep_bank_behind);
    let ground_at_eye = steep_bank_behind(frame.eye_position[0], frame.eye_position[2]);
    assert!(
        frame.ground_clamped,
        "steep bank behind vehicle should activate ground clearance clamp"
    );
    assert!(
        frame.eye_position[1] >= ground_at_eye + cam.min_ground_clearance_m - 1e-4,
        "camera eye Y ({:.2}) must stay >= terrain ({:.2}) + clearance ({:.2})",
        frame.eye_position[1],
        ground_at_eye,
        cam.min_ground_clearance_m
    );
}

#[test]
fn display_labels_and_improved_chase_wide_tow_and_bonnet_framing() {
    // P4-07: Human-readable display_label()
    assert_eq!(display_label(DriveCameraMode::ChaseFollow), "Chase");
    assert_eq!(display_label(DriveCameraMode::WideTowChase), "Wide Tow");
    assert_eq!(display_label(DriveCameraMode::BonnetHood), "Bonnet");
    assert_eq!(display_label(DriveCameraMode::CockpitDriver), "Cockpit");
    assert_eq!(GtaChaseCamera::display_label(DriveCameraMode::WideTowChase), "Wide Tow");

    // P4-08: Chase camera pulled back +1.2 m (9.0 m solo) with lower pitch
    let mut cam = GtaChaseCamera::new();
    let chase = cam.step_snapshot(sample_snapshot(DriveCameraMode::ChaseFollow), 1.0 / 60.0, |_, _| 2.0);
    assert!(chase.pose.zoom >= 8.95, "Chase zoom should be ~9.0 m, got {:.2}", chase.pose.zoom);
    assert!(chase.pose.pitch < 0.28, "Chase pitch should be lower (~0.24 rad), got {:.3}", chase.pose.pitch);

    // P4-09: WideTowChase raised & pulled back behind hitched trailer
    let mut cam_wide = GtaChaseCamera::new();
    let mut s_wide = sample_snapshot(DriveCameraMode::WideTowChase);
    s_wide.trailer_attached = true;
    let wide = cam_wide.step_snapshot(s_wide, 1.0 / 60.0, |_, _| 2.0);
    assert!(wide.pose.zoom >= 17.0, "WideTowChase hitched zoom should be >= 17 m, got {:.2}", wide.pose.zoom);
    assert!(wide.eye_position[1] >= s_wide.y + 6.5, "WideTowChase eye should sit high above trailer, got {:.2}", wide.eye_position[1]);

    // P4-10: Bonnet camera eye sits forward on the front hood (+2.15 m along +X) ahead of roof cargo pod
    let mut cam_bonnet = GtaChaseCamera::new();
    let bonnet = cam_bonnet.step_snapshot(sample_snapshot(DriveCameraMode::BonnetHood), 1.0 / 60.0, |_, _| 2.0);
    assert!(
        bonnet.eye_position[0] >= 1.85,
        "Bonnet eye X ({:.2}) must be forward on front hood ahead of windshield/roof pod",
        bonnet.eye_position[0]
    );
}

#[test]
fn cockpit_driver_has_zero_high_speed_drift_and_supports_115_deg_head_look() {
    let mut cam = GtaChaseCamera::new();
    let mut snap = sample_snapshot(DriveCameraMode::CockpitDriver);
    // Steady 100 km/h (27.78 m/s) along +X (yaw = -PI/2 -> fx = +1, rx = (0, +1))
    snap.speed_mps = 100.0 / 3.6;
    let dt = 1.0 / 60.0;
    let mut frame = cam.step_snapshot(snap, dt, |_, _| 2.0);
    for _ in 0..180 {
        snap.x += snap.speed_mps * dt;
        frame = cam.step_snapshot(snap, dt, |_, _| 2.0);
    }
    // Expected driver seat eye at steady cruise: snap.x + 0.12 m fwd, snap.y + 1.18 m up, snap.z + 0.38 m right
    assert!(
        (frame.eye_position[0] - (snap.x + 0.12)).abs() < 1e-4,
        "Cockpit eye X ({:.4}) drifted from driver seat ({:.4}) at 100 km/h!",
        frame.eye_position[0],
        snap.x + 0.12
    );
    assert!((frame.eye_position[1] - (snap.y + 1.18)).abs() < 1e-4);
    assert!((frame.eye_position[2] - (snap.z + 0.38)).abs() < 1e-4);
    assert!(frame.pose_6dof.is_some());

    // Head-look at intersection (+95 deg yaw, -25 deg pitch) rotates view without swinging eye pivot!
    let seat_eye_before = frame.eye_position;
    cam.apply_mouse_orbit(1.65, -0.42);
    let looked = cam.step_snapshot(snap, dt, |_, _| 2.0);
    assert!((looked.eye_position[0] - seat_eye_before[0]).abs() < 1e-5);
    assert!((looked.eye_position[2] - seat_eye_before[2]).abs() < 1e-5);
    assert!((wrap_angle(looked.pose.yaw as f64 - snap.yaw) - 1.65).abs() < 1e-3);
    assert!(looked.pose.pitch < -0.35);
}
