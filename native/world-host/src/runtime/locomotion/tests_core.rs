// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

use super::math::*;
use super::terrain::*;
use super::types::*;
use super::*;

#[test]
fn movement_mode_transitions_and_parsing() {
    let mut core = LocomotionCore::new();
    assert_eq!(core.mode, MovementMode::ObserveOrbit);
    assert_eq!(MovementMode::from_str("2"), Some(MovementMode::WalkExplore));
    assert_eq!(MovementMode::from_str("fly"), Some(MovementMode::FlyGlide));
    assert_eq!(MovementMode::from_str("observe"), Some(MovementMode::ObserveOrbit));

    assert!(core.set_mode(MovementMode::WalkExplore, 0.5, 0.2, 18.0, [-22.0, 5.49, 28.0]));
    assert_eq!(core.mode, MovementMode::WalkExplore);
    assert!(!core.set_mode(MovementMode::WalkExplore, 0.5, 0.2, 18.0, [-22.0, 5.49, 28.0]));

    assert!(core.set_mode(MovementMode::FlyGlide, 0.5, 0.2, 0.15, [-22.0, 6.14, 28.0]));
    assert_eq!(core.mode, MovementMode::FlyGlide);

    assert!(core.set_mode(MovementMode::ObserveOrbit, 0.5, 0.2, 0.25, [-22.0, 20.0, 28.0]));
    assert_eq!(core.mode, MovementMode::ObserveOrbit);
    assert_eq!(MovementMode::ObserveOrbit.next(), MovementMode::WalkExplore);
    assert_eq!(MovementMode::WalkExplore.next(), MovementMode::FlyGlide);
    assert_eq!(MovementMode::FlyGlide.next(), MovementMode::ObserveOrbit);
}

#[test]
fn fly_descend_keys_and_arrow_camera_look_work_reliably() {
    let mut core = LocomotionCore::new();
    core.set_mode(MovementMode::FlyGlide, 0.0, 0.0, 0.25, [-22.0, 120.0, 28.0]);
    core.pos[1] = 120.0;
    core.eye_y = 120.0;

    for key in ["KeyQ", "ControlLeft", "ControlRight", "KeyC"] {
        let y_before = core.pos[1];
        assert!(core.keydown(key, false, false), "{key} should engage Fly descend");
        core.step(0.05, false);
        assert!(core.pos[1] < y_before, "{key} should descend in FlyGlide");
        assert!(core.keyup(key), "{key} keyup should release Fly descend");
        assert!(!core.keys_down);
    }

    for mode in [MovementMode::FlyGlide, MovementMode::WalkExplore] {
        let mut cam = LocomotionCore::new();
        cam.set_mode(mode, 0.0, 0.0, 0.25, [-22.0, 20.0, 28.0]);
        let yaw0 = cam.yaw;
        assert!(cam.keydown("ArrowRight", false, false));
        cam.step(0.05, false);
        assert!(cam.yaw < yaw0);
        assert!(-cam.yaw.sin() > 0.0);
        cam.keyup("ArrowRight");

        let yaw1 = cam.yaw;
        assert!(cam.keydown("ArrowLeft", false, false));
        cam.step(0.05, false);
        assert!(cam.yaw > yaw1);
        cam.keyup("ArrowLeft");

        let pitch0 = cam.pitch;
        assert!(cam.keydown("ArrowUp", false, false));
        cam.step(0.05, false);
        assert!(cam.pitch < pitch0);
        cam.keyup("ArrowUp");

        let pitch1 = cam.pitch;
        assert!(cam.keydown("ArrowDown", false, false));
        cam.step(0.05, false);
        assert!(cam.pitch > pitch1);
        cam.keyup("ArrowDown");
    }
}

#[test]
fn creek_wading_and_sprint_scale_walk_velocity() {
    use super::terrain::{clear_dem_heightfield, register_dem_heightfield_f32};
    // Dry bank at 1.5 m with a shallow creek bed at 0.0 m along x = 0.0.
    let mut dem = vec![1.5_f32; 33 * 33];
    for gz in 0..33 {
        for gx in 0..33 {
            let x = -64.0 + (gx as f64) * 4.0;
            if x.abs() <= 4.0 {
                dem[gz * 33 + gx] = 0.0;
            }
        }
    }
    register_dem_heightfield_f32(-64.0, 64.0, -64.0, 64.0, 33, 33, dem).unwrap();
    let mut dry = LocomotionCore::new();
    dry.set_mode(MovementMode::WalkExplore, 0.0, 0.0, 0.15, [-22.0, 5.49, 28.0]);
    dry.keys_forward = true;
    let start_z = dry.pos[2];
    dry.step(0.05, false);
    let walk_dz = (start_z - dry.pos[2]).abs();

    let mut sprint = LocomotionCore::new();
    sprint.set_mode(MovementMode::WalkExplore, 0.0, 0.0, 0.15, [-22.0, 5.49, 28.0]);
    sprint.keys_forward = true;
    sprint.keys_sprint = true;
    sprint.step(0.05, false);
    let sprint_dz = (start_z - sprint.pos[2]).abs();
    assert!((sprint_dz / walk_dz - SPRINT_MULT).abs() < 1e-3);

    let rx = catchment_river_x(16.0);
    let mut wade = LocomotionCore::new();
    wade.set_mode(MovementMode::WalkExplore, 0.0, 0.0, 0.15, [rx as f32, 0.0, 16.0]);
    wade.keys_forward = true;
    assert!(wade.is_wading());
    let wade_start_z = wade.pos[2];
    wade.step(0.05, false);
    let wade_dz = (wade_start_z - wade.pos[2]).abs();
    clear_dem_heightfield();
    assert!(wade_dz < walk_dz * 0.75, "creek wading should slow walk ({wade_dz} vs {walk_dz})");
}

#[test]
fn walk_explore_conforms_to_terrain_and_supports_hop() {
    use super::terrain::{clear_dem_heightfield, register_dem_heightfield_f32};
    register_dem_heightfield_f32(-64.0, 64.0, -64.0, 64.0, 9, 9, vec![2.5_f32; 81]).unwrap();
    let mut core = LocomotionCore::new();
    core.set_mode(MovementMode::WalkExplore, 0.0, 0.0, 0.15, [-22.0, 5.49, 28.0]);
    let start_ground = terrain_height_at(core.pos[0], core.pos[2]);
    let start_eye = core.eye_y;
    assert!((start_eye - (start_ground + EYE_HEIGHT_M)).abs() < 1e-5);
    core.trigger_hop();
    assert!(!core.grounded);
    core.step(0.05, false);
    assert!(core.pos[1] > start_ground, "hop should lift feet off ground");
    for _ in 0..40 {
        core.step(0.05, false);
    }
    clear_dem_heightfield();
    assert!(core.grounded, "player should land back on catchment");
}

#[test]
fn portrait_framing_leaves_desktop_landscape_untouched() {
    assert_eq!(portrait_observe_framing_offset(1280.0, 720.0), (0.0, 0.0));
    assert_eq!(portrait_observe_framing_offset(600.0, 600.0), (0.0, 0.0));
    assert_eq!(portrait_observe_framing_offset(0.0, 844.0), (0.0, 0.0));
    let (yaw, target) = apply_portrait_observe_offset(-0.5586, [-22.0, 5.49, 28.0], 1280.0, 720.0);
    assert_eq!(yaw, -0.5586);
    assert_eq!(target, [-22.0, 5.49, 28.0]);
}

#[test]
fn portrait_framing_offsets_narrow_mobile_viewport() {
    let (dyaw, dtx) = portrait_observe_framing_offset(390.0, 844.0);
    assert!((dyaw - 0.52).abs() < 1e-4);
    assert!((dtx - 0.9).abs() < 1e-4);
    let (yaw, target) = apply_portrait_observe_offset(-0.5586, [-22.0, 5.49, 28.0], 390.0, 844.0);
    assert!((yaw - (-0.0386)).abs() < 1e-4);
    assert!((target[0] - (-21.1)).abs() < 1e-4);
    assert_eq!(target[1], 5.49);
    assert_eq!(target[2], 28.0);
}

#[test]
fn drive_vehicle_mode_hands_off_camera_and_inputs() {
    assert_eq!(MovementMode::from_str("4"), Some(MovementMode::DriveVehicle));
    assert_eq!(MovementMode::from_str("drive"), Some(MovementMode::DriveVehicle));
    assert_eq!(MovementMode::DriveVehicle.as_str(), "drive");
    assert_eq!(MovementMode::DriveVehicle.label(), "Drive");
    assert_eq!(MovementMode::DriveVehicle.next(), MovementMode::WalkExplore);

    let mut core = LocomotionCore::new();
    assert!(core.set_mode(MovementMode::DriveVehicle, 0.5, 0.2, 18.0, [-22.0, 5.49, 28.0]));
    assert_eq!(core.mode, MovementMode::DriveVehicle);
    assert!(!core.keydown("w", false, false));
    assert!(!core.keydown("a", false, false));
    assert!(!core.keyup("w"));
    let pos_before = core.pos;
    core.keys_forward = true;
    core.step(0.05, false);
    assert_eq!(core.pos, pos_before);
    assert!(core.set_mode(MovementMode::WalkExplore, 0.5, 0.2, 6.5, [-22.0, 5.49, 28.0]));
    assert_eq!(core.mode, MovementMode::WalkExplore);
}

#[test]
fn perspective_toggle_v_key_and_anatomy_xray_state() {
    let mut core = LocomotionCore::new();
    assert!(!core.third_person);
    assert_eq!(core.perspective_str(), "first-person");
    assert!(!core.anatomy_xray);

    core.set_mode(MovementMode::WalkExplore, 0.0, 0.0, 0.15, [-22.0, 5.49, 28.0]);
    assert!(core.keydown("v", false, false));
    assert!(core.third_person);
    assert_eq!(core.perspective_str(), "third-person-chase");
    assert!((core.walk_zoom - 3.4).abs() < 1e-4);

    assert!(core.keydown("V", false, false));
    assert!(!core.third_person);
    assert_eq!(core.perspective_str(), "first-person");
    assert!((core.walk_zoom - FIRST_PERSON_WALK_ZOOM).abs() < 1e-4);

    core.set_mode(MovementMode::DriveVehicle, 0.0, 0.0, 6.5, [-22.0, 5.49, 28.0]);
    assert!(core.keydown("v", false, false));
    assert!(core.third_person);

    assert!(core.toggle_anatomy_xray());
    assert!(core.anatomy_xray);
    assert!(!core.toggle_anatomy_xray());
    assert!(!core.anatomy_xray);
}

#[test]
fn observer_saved_restores_overview_zoom_and_pitch_above_current_walker_position() {
    let mut core = LocomotionCore::new();
    core.set_mode(MovementMode::WalkExplore, 0.42, 0.08, 4.5, [-22.0, 5.49, 28.0]);
    core.pos[0] = -14.0;
    core.pos[2] = 18.0;
    core.set_mode(MovementMode::FlyGlide, 0.42, 0.1, 0.05, [-14.0, 6.0, 18.0]);
    core.set_mode(MovementMode::ObserveOrbit, 0.42, 0.1, 0.05, [-14.0, 6.0, 18.0]);
    let (yaw, pitch, zoom, target) = core.take_restored_observer_camera();
    assert!((yaw - 0.42).abs() < 1e-4);
    assert!(pitch >= 0.24);
    assert!(zoom >= 12.0);
    assert!((target[0] - (-14.0)).abs() < 1e-4);
    assert!((target[2] - 18.0).abs() < 1e-4);
}

#[test]
fn crouch_and_sit_lower_eye_height_with_full_88_deg_first_person_vertical_pitch() {
    let mut core = LocomotionCore::new();
    core.set_mode(MovementMode::WalkExplore, 0.0, 0.0, 18.0, [-25.6, 5.49, 31.4]);
    let ground = core.pos[1];
    core.toggle_crouch();
    core.step(0.05, true);
    assert!((core.eye_y - (ground + CROUCH_EYE_HEIGHT_M)).abs() < 1e-5);
    core.toggle_sit();
    core.step(0.05, true);
    assert!((core.eye_y - (ground + SIT_EYE_HEIGHT_M)).abs() < 1e-5);
    // 1st-person permits full +-88 deg vertical pitch (`REQ-SIM-03`).
    core.apply_look_delta(0.0, -500.0);
    assert!((core.pitch - (-PITCH_LIMIT_FIRST_PERSON)).abs() < 1e-4);
    assert!((core.pitch.to_degrees().abs() - 88.0).abs() < 0.05);
}

#[test]
fn walk_explore_clamps_64hz_substeps_to_4_on_tab_freeze() {
    let mut core = LocomotionCore::new();
    core.set_mode(MovementMode::WalkExplore, 0.0, 0.0, 0.15, [-22.0, 5.49, 28.0]);
    core.keys_forward = true;
    core.step(5.0, false);
    assert_eq!(core.last_substeps, LOCOMOTION_MAX_SUBSTEPS);
    assert_eq!(LOCOMOTION_MAX_SUBSTEPS, 4);
}

#[test]
fn engine_refcell_reentrancy_while_stepping_never_panics() {
    use super::core::LocomotionEngineCell;
    let cell = LocomotionEngineCell::new();
    {
        let mut core = cell.engine.borrow_mut();
        core.set_mode(MovementMode::WalkExplore, 0.0, 0.0, 0.15, [-22.0, 5.49, 28.0]);
        core.keys_forward = true;
        cell.sync_from(&core);
        // Hold mutable borrow across step + re-entrant snapshot reads (current_mode / current_regime / walker_full_state).
        core.step(0.05, false);
        let snap_while_borrowed = cell.snapshot();
        assert_eq!(snap_while_borrowed.mode, MovementMode::WalkExplore);
        cell.sync_from(&core);
    }
    let post = cell.snapshot();
    assert_eq!(post.mode, MovementMode::WalkExplore);
    assert!(post.last_speed_mps > 0.0);
}

