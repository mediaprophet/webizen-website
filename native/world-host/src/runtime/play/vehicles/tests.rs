// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Pure-Rust deterministic tests for 5-rig 6-DOF vehicles, hierarchical wheel transforms,
//! articulated towing, jackknife guard, `drive-simulation.vibe`, and Dismount Anywhere (`REQ-SIM-02`).

use super::*;
use webizen_kinematics::vehicle::{RigClass, VehicleInput};

#[test]
fn all_five_vehicle_descriptor_v1_rigs_load_and_step_etalon_sim_6dof() {
    let vibe_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("site")
        .join("world")
        .join("drive-simulation.vibe");
    let source = std::fs::read_to_string(&vibe_path).expect("read drive-simulation.vibe");
    super::thermal_vibe::set_live_drive_vibe_source(source);
    let classes = [
        RigClass::SoloCar,
        RigClass::Campervan,
        RigClass::CarCamperTrailer,
        RigClass::FourWdCaravan,
        RigClass::FourWdRooftopTent,
    ];
    for rig_class in classes {
        let mut ctrl = LiveVehicleController::from_rig_class(rig_class, [0.0, 0.0, 0.0], 0.0)
            .unwrap_or_else(|e| panic!("failed to load {rig_class:?}: {e}"));
        assert_eq!(ctrl.descriptor.rig_class, rig_class);
        assert_eq!(ctrl.descriptor.schema, "webizen.vehicle-descriptor/v1");
        ctrl.active = true;

        // Settle suspension on flat ground, then accelerate forward with right steer.
        for _ in 0..48 {
            ctrl.step_frame(
                1.0 / 64.0,
                VehicleInput::default(),
                22.0,
                None,
                |_x, _z| (0.0, [0.0, 1.0, 0.0]),
            );
        }
        let accel = VehicleInput {
            throttle: 0.85,
            brake: 0.0,
            steer: 0.35,
            handbrake: false,
        };
        for _ in 0..96 {
            ctrl.step_frame(1.0 / 64.0, accel, 22.0, None, |_x, _z| (0.0, [0.0, 1.0, 0.0]));
        }
        assert!(
            ctrl.vehicle.forward_speed() > 1.5,
            "{rig_class:?} failed to accelerate: speed={}",
            ctrl.vehicle.forward_speed()
        );
        assert!(
            ctrl.vibe_evaluated_count >= 96,
            "drive-simulation.vibe must evaluate every frame for {rig_class:?}"
        );
    }
}

#[test]
fn hierarchical_wheel_child_transforms_spin_steer_and_compress_every_frame() {
    let mut ctrl = LiveVehicleController::from_rig_class(RigClass::SoloCar, [0.0, 0.0, 0.0], 0.0)
        .expect("solo-car loads");
    ctrl.active = true;
    for _ in 0..48 {
        ctrl.step_frame(
            1.0 / 64.0,
            VehicleInput::default(),
            22.0,
            None,
            |_x, _z| (0.0, [0.0, 1.0, 0.0]),
        );
    }
    let drive = VehicleInput {
        throttle: 0.75,
        brake: 0.0,
        steer: 0.8,
        handbrake: false,
    };
    for _ in 0..64 {
        ctrl.step_frame(1.0 / 64.0, drive, 22.0, None, |_x, _z| (0.0, [0.0, 1.0, 0.0]));
    }
    // Front wheels steer (> 0.25 rad), rear wheels stay straight (0.0), all 4 wheels spin & compress!
    assert!(ctrl.wheels[0].steer_rad > 0.25 && ctrl.wheels[1].steer_rad > 0.25);
    assert!(ctrl.wheels[2].steer_rad.abs() < 1e-4 && ctrl.wheels[3].steer_rad.abs() < 1e-4);
    for w in &ctrl.wheels {
        assert!(w.in_contact, "{} must be grounded", w.joint_name);
        assert!(w.suspension_travel_m > 0.02, "{} compression={}", w.joint_name, w.suspension_travel_m);
        assert!(w.spin_rad.abs() > 1.0, "{} spin_rad={}", w.joint_name, w.spin_rad);
    }
}

#[test]
fn articulated_trailer_hitch_proximity_reverse_jackknife_guard_and_mirror_occlusion() {
    let mut ctrl =
        LiveVehicleController::from_rig_class(RigClass::FourWdCaravan, [0.0, 0.0, 0.0], 0.0)
            .expect("4wd-caravan loads");
    assert!(ctrl.trailer.present && ctrl.trailer.hitched);
    // Tall 2.98 m 21ft tandem caravan MUST occlude the rear-view mirror when hitched.
    assert!(ctrl.trailer.rear_mirror_occluded);
    assert!(ctrl.trailer.mirror_occlusion_fraction > 0.5);

    // Unhitching clears mirror occlusion and lowers stabilizer jacks.
    let (pos, yaw, _, _) = extract_world_pose_ypr(&ctrl.vehicle);
    assert_eq!(
        ctrl.trailer
            .set_hitched(false, &ctrl.descriptor, pos, yaw, false),
        Ok(false)
    );
    assert!(!ctrl.trailer.rear_mirror_occluded);
    assert!(!ctrl.trailer.stabilizer_jacks_retracted);

    // Refuse re-hitch when tow vehicle moves > 4.5 m away.
    assert!(ctrl
        .trailer
        .set_hitched(true, &ctrl.descriptor, [pos[0], pos[1], pos[2] - 12.0], yaw, false)
        .is_err());

    // Re-hitch when close, then reverse with sharp steering to verify jackknife guard clamps <= 66 deg!
    assert_eq!(
        ctrl.trailer
            .set_hitched(true, &ctrl.descriptor, pos, yaw, false),
        Ok(true)
    );
    let max_deg = ctrl.trailer.max_articulation_deg;
    assert!((max_deg - 66.0).abs() < 0.1);
    let mut tow_yaw = 0.0_f64;
    let mut tow_pos = pos;
    for _ in 0..400 {
        tow_yaw += 0.45 * (1.0 / 64.0);
        tow_pos[0] -= (-tow_yaw.sin()) * 2.5 * (1.0 / 64.0);
        tow_pos[2] -= (-tow_yaw.cos()) * 2.5 * (1.0 / 64.0);
        ctrl.trailer.step_hitched(
            1.0 / 64.0,
            tow_pos,
            tow_yaw,
            -2.5,
            ctrl.descriptor.tow_vehicle.effective_hitch_offset_z_m(),
            ctrl.descriptor.trailer.as_ref(),
            |_x, _z| 0.0,
        );
    }
    assert!(
        ctrl.trailer.articulation_deg.abs() <= max_deg + 1e-3,
        "jackknife guard must clamp articulation <= {max_deg} deg, got {}",
        ctrl.trailer.articulation_deg
    );
    assert!(ctrl.trailer.jackknife_warning || ctrl.trailer.jackknife_clamped);
}

#[test]
fn deploy_and_pack_camp_rules_across_rigs_and_throttle_guard() {
    let solo = load_canonical_rig_descriptor(RigClass::SoloCar).unwrap();
    assert!(toggle_camp_deploy_state(&solo, false, Some(true), 0.0, false).is_err());

    let camper = load_canonical_rig_descriptor(RigClass::CarCamperTrailer).unwrap();
    // Moving too fast (> 1 km/h) refused.
    assert!(toggle_camp_deploy_state(&camper, false, Some(true), 5.0, false).is_err());
    // Hitched trailer refused until unhitched.
    assert!(toggle_camp_deploy_state(&camper, false, Some(true), 0.0, true).is_err());
    // Stopped & unhitched deploys cleanly, then packs cleanly.
    assert_eq!(toggle_camp_deploy_state(&camper, false, Some(true), 0.0, false), Ok(true));
    assert_eq!(toggle_camp_deploy_state(&camper, true, Some(false), 0.0, false), Ok(false));

    let rtt = load_canonical_rig_descriptor(RigClass::FourWdRooftopTent).unwrap();
    assert_eq!(toggle_camp_deploy_state(&rtt, false, Some(true), 0.0, false), Ok(true));
}

#[test]
fn drive_simulation_vibe_evaluates_real_hill_climb_thermal_and_torque_curve() {
    let vibe_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("site")
        .join("world")
        .join("drive-simulation.vibe");
    let source = std::fs::read_to_string(&vibe_path).expect("read drive-simulation.vibe");
    super::thermal_vibe::set_live_drive_vibe_source(source);
    let tc = eval_torque_curve("4wd-caravan", 2000.0, 1.0, 2).expect("vibe torque_curve_nm");
    assert!(tc.torque_nm > 500.0 && tc.power_kw > 80.0);

    // Sustained 12% hill climb towing 2850 kg caravan must elevate coolant & oil into warning + soft derate.
    let mut coolant = 90.0;
    let mut oil = 96.0;
    let mut warned = false;
    let mut derated = false;
    for _ in 0..80 {
        let step = eval_hill_climb_thermal(ThermalStepParams {
            coolant_c: coolant,
            oil_c: oil,
            grade_pct: 12.0,
            throttle: 1.0,
            speed_kmh: 35.0,
            tow_mass_kg: 2850.0,
            grade_load_factor: 1.75,
            ambient_c: 32.0,
            dt_s: 0.25,
            normal_coolant_c: 90.0,
            warn_coolant_c: 105.0,
            normal_oil_c: 96.0,
            warn_oil_c: 128.0,
        })
        .expect("vibe hill_climb_thermal_step");
        coolant = step.coolant_c;
        oil = step.oil_c;
        warned |= step.thermal_warning;
        derated |= step.power_derate_factor < 0.99;
    }
    assert!(coolant > 105.0, "expected climb coolant > 105 C, got {coolant}");
    assert!(warned && derated, "expected thermal warning and soft power derate on heavy climb");

    let wy = eval_wildlife_yield(6.0, 8.0, 36.0).expect("vibe wildlife_yield_advisory");
    assert!(wy.yield_active && wy.recommended_speed_kmh < 15.0);
}

#[test]
fn dismount_anywhere_persists_exact_3d_pose_and_emits_ik_exit_hook() {
    dismount::reset_dismount_registry_for_test();
    let mut ctrl =
        LiveVehicleController::from_rig_class(RigClass::Campervan, [42.5, 12.0, -78.25], 0.85)
            .expect("campervan loads");
    ctrl.active = true;
    for _ in 0..32 {
        ctrl.step_frame(
            1.0 / 64.0,
            VehicleInput {
                throttle: 0.6,
                brake: 0.0,
                steer: 0.1,
                handbrake: false,
            },
            20.0,
            None,
            |_x, _z| (12.0, [0.0, 1.0, 0.0]),
        );
    }
    let (pre_pos, pre_yaw, _, _) = extract_world_pose_ypr(&ctrl.vehicle);
    let seq_before = peek_vehicle_exit_seq();
    let ev = ctrl.dismount_anywhere(1.2, |_x, _z| 12.0);
    assert!(!ctrl.active);
    assert_eq!(ev.seq, seq_before + 1);
    assert!(ev.reset_all_13_ik_joints_including_head);
    assert!((ev.parked_pose.x - pre_pos[0]).abs() < 1e-6);
    assert!((ev.parked_pose.z - pre_pos[2]).abs() < 1e-6);
    assert!((ev.parked_pose.yaw_rad - pre_yaw).abs() < 1e-6);
    assert!(on_vehicle_exit_pending());

    let persisted = get_parked_vehicle_pose(&ctrl.descriptor.id).expect("parked pose stored");
    assert_eq!(persisted, ev.parked_pose);
    let consumed = take_pending_vehicle_exit().expect("w4-sota10 IK exit hook populated");
    assert_eq!(consumed.seq, ev.seq);
    assert!(!on_vehicle_exit_pending());
}

#[test]
fn sync_from_legacy_rig_settles_all_four_wheels_at_static_equilibrium() {
    let mut ctrl =
        LiveVehicleController::from_rig_class(RigClass::SoloCar, [0.0, 4.5, 0.0], 0.0)
            .expect("solo-car loads");
    let mut rig = VehicleRig::spawn_at(12.0, -18.0, 0.25, |_, _| 4.5);
    rig.descriptor = ctrl.descriptor.clone();
    rig.active = false;
    rig.y = 4.5 + 0.78;
    ctrl.sync_from_legacy_rig(&rig);
    let mut total_n = 0.0_f32;
    for w in &ctrl.wheels {
        assert!(w.in_contact, "{} must be grounded after sync_from_legacy_rig", w.joint_name);
        assert!(
            (2_000.0..=6_500.0).contains(&w.normal_force_n),
            "{} must carry realistic static wheel load (2..6.5 kN), got {} N",
            w.joint_name,
            w.normal_force_n
        );
        assert!(
            (0.02..=0.22).contains(&w.suspension_travel_m),
            "{} travel out of equilibrium range: {} m",
            w.joint_name,
            w.suspension_travel_m
        );
        total_n += w.normal_force_n;
    }
    assert!(
        (10_000.0..=24_000.0).contains(&total_n),
        "total parked normal load must equal curb weight (~16 kN), got {total_n} N"
    );
}
