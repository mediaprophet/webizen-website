//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Unit tests for multi-rig descriptors, tow braking/thermals, camp deploy, deflection, and telemetry.

use super::*;
use std::f64::consts::FRAC_PI_2;

fn parse_yaml_ld(raw: &str) -> Result<VehicleDescriptor, String> {
    let val: serde_json::Value = serde_yaml::from_str(raw)
        .map_err(|e| format!("Invalid vehicle descriptor YAML-LD: {e}"))?;
    VehicleDescriptor::from_semantic_value(val)
}

#[test]
fn parse_all_five_declarative_vehicle_descriptors_and_apply() {
    let fixtures: [(&str, &str, RigClass, bool, bool); 5] = [
        (
            include_str!("../../../../../data/ewm/vehicles/passat-b7-solo.q42.yaml"),
            "passat-b7-solo",
            RigClass::SoloCar,
            false,
            false,
        ),
        (
            include_str!("../../../../../data/ewm/vehicles/passat-b7-jayco.q42.yaml"),
            "passat-b7-jayco",
            RigClass::CarCamperTrailer,
            true,
            false,
        ),
        (
            include_str!("../../../../../data/ewm/vehicles/campervan-hiace.q42.yaml"),
            "campervan-hiace",
            RigClass::Campervan,
            false,
            false,
        ),
        (
            include_str!("../../../../../data/ewm/vehicles/4wd-caravan.q42.yaml"),
            "4wd-caravan",
            RigClass::FourWdCaravan,
            true,
            true,
        ),
        (
            include_str!("../../../../../data/ewm/vehicles/4wd-rooftop-tent.q42.yaml"),
            "4wd-rooftop-tent",
            RigClass::FourWdRooftopTent,
            false,
            false,
        ),
    ];

    for (raw, expected_id, expected_class, expect_trailer, expect_occluded) in fixtures {
        let desc = parse_yaml_ld(raw)
            .unwrap_or_else(|e| panic!("failed to parse {expected_id}: {e}"));
        assert_eq!(desc.id, expected_id);
        assert_eq!(desc.rig_class, expected_class);
        assert_eq!(desc.trailer.is_some(), expect_trailer);
        assert!(desc.context.is_some());

        let mut rig = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 2.0);
        rig.apply_descriptor(&desc);
        assert_eq!(rig.descriptor.id, expected_id);
        assert_eq!(rig.trailer_present, expect_trailer);
        assert_eq!(rig.rear_mirror_occluded(), expect_occluded);

        if !expect_trailer {
            assert!(
                !rig.toggle_hitch(),
                "solo/non-trailer rig {expected_id} must not attach a trailer"
            );
        }
    }

    // Reject mismatched schema version and missing @context
    let bad = "schema: wrong/v0\nid: bad\n";
    assert!(parse_yaml_ld(bad).is_err());
}

#[test]
fn solo_vs_towed_braking_distance_and_climb_thermal_scaling() {
    let solo_desc = parse_yaml_ld(include_str!(
        "../../../../../data/ewm/vehicles/passat-b7-solo.q42.yaml"
    ))
    .unwrap();
    let caravan_desc = parse_yaml_ld(include_str!(
        "../../../../../data/ewm/vehicles/4wd-caravan.q42.yaml"
    ))
    .unwrap();

    let measure_stop_from_18mps = |desc: &VehicleDescriptor| -> f64 {
        let mut rig = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 0.0);
        rig.apply_descriptor(desc);
        rig.enter();
        rig.vx = 18.0;
        rig.speed_mps = 18.0;
        let start_x = rig.x;
        for _ in 0..480 {
            rig.step_with_terrain(
                VehicleInput { brake: 1.0, ..Default::default() },
                1.0 / 60.0,
                |_, _| 0.0,
                Some(SurfaceType::BitumenRoad),
                &[],
            );
            if rig.speed_mps <= 0.05 {
                break;
            }
        }
        rig.x - start_x
    };

    let d_solo = measure_stop_from_18mps(&solo_desc);
    let d_caravan = measure_stop_from_18mps(&caravan_desc);
    assert!(
        d_caravan > d_solo * 1.45,
        "heavy 4WD+caravan braking ({d_caravan:.1} m) must exceed solo car ({d_solo:.1} m)"
    );

    // Thermal climb scaling: heavy 4WD+caravan climbing 10% grade in 34C heats faster & hotter
    let mut solo_rig = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 0.0);
    solo_rig.apply_descriptor(&solo_desc);
    solo_rig.speed_mps = 8.0;

    let mut tow_rig = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 0.0);
    tow_rig.apply_descriptor(&caravan_desc);
    tow_rig.speed_mps = 8.0;

    for _ in 0..90 {
        solo_rig.step_thermal(0.5, 10.0, 0.95, 34.0);
        tow_rig.step_thermal(0.5, 10.0, 0.95, 34.0);
    }
    assert!(
        tow_rig.thermal.coolant_temp_c > solo_rig.thermal.coolant_temp_c + 4.0,
        "heavy tow climb coolant ({:.1}C) should exceed solo ({:.1}C)",
        tow_rig.thermal.coolant_temp_c,
        solo_rig.thermal.coolant_temp_c
    );
    assert!(
        tow_rig.thermal.oil_temp_c > solo_rig.thermal.oil_temp_c + 6.0,
        "heavy tow climb oil ({:.1}C) should exceed solo ({:.1}C)",
        tow_rig.thermal.oil_temp_c,
        solo_rig.thermal.oil_temp_c
    );
    assert!(
        tow_rig.thermal.thermal_warning,
        "sustained heavy 10% climb in 34C should trigger thermal_warning"
    );
}

#[test]
fn jackknife_warning_threshold_at_55_degrees() {
    let mut rig = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 0.0);
    assert!(rig.toggle_hitch());

    rig.trailer.hitch_angle_rad = 42.0_f64.to_radians();
    let (deg_ok, warn_ok) = rig.articulation_status();
    assert!((deg_ok - 42.0).abs() < 1e-6);
    assert!(!warn_ok, "42 deg articulation should not warn");

    rig.trailer.hitch_angle_rad = 55.0_f64.to_radians();
    let (_, warn_edge) = rig.articulation_status();
    assert!(!warn_edge, "exact 55.0 deg must not trigger > 55 deg warning");

    rig.trailer.hitch_angle_rad = -58.5_f64.to_radians();
    let (deg_warn, warn_hi) = rig.articulation_status();
    assert!((deg_warn + 58.5).abs() < 1e-6);
    assert!(warn_hi, "|angle| > 55 deg must trigger jackknife_warning");

    // Unhitched trailer produces (0.0, false)
    rig.set_hitch_attached(false);
    assert_eq!(rig.articulation_status(), (0.0, false));
}

#[test]
fn camp_deploy_speed_guard_and_drive_throttle_lock() {
    // Solo car without camp fit-out refuses deploy politely
    let solo_desc = parse_yaml_ld(include_str!(
        "../../../../../data/ewm/vehicles/passat-b7-solo.q42.yaml"
    ))
    .unwrap();
    let mut solo = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 0.0);
    solo.apply_descriptor(&solo_desc);
    assert!(solo.toggle_camp_deploy().is_err());

    // Passat + Jayco camper supports camp deploy only when speed < 1.0 km/h
    let mut rig = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 0.0);
    rig.enter();
    rig.speed_mps = 3.0; // 10.8 km/h
    assert!(
        rig.toggle_camp_deploy().is_err(),
        "must refuse camp deploy while moving >= 1 km/h"
    );

    rig.speed_mps = 0.0;
    rig.vx = 0.0;
    rig.vz = 0.0;
    assert_eq!(rig.toggle_camp_deploy(), Ok(true));
    assert!(rig.camp_deployed);
    assert_eq!(rig.gear, Gear::Park);

    // Pressing throttle while camp is deployed must stay parked and set friendly message
    let parked_x = rig.x;
    for _ in 0..30 {
        rig.step_with_terrain(
            VehicleInput { throttle: 1.0, ..Default::default() },
            1.0 / 60.0,
            |_, _| 0.0,
            Some(SurfaceType::GrassClearing),
            &[],
        );
    }
    assert!((rig.x - parked_x).abs() < 1e-4, "rig must stay parked while camp deployed");
    assert_eq!(rig.last_drive_block_reason, Some(CAMP_DEPLOY_DRIVE_BLOCK_MSG));

    // Pack camp (K) and verify driving resumes cleanly
    assert_eq!(rig.toggle_camp_deploy(), Ok(false));
    assert!(!rig.camp_deployed);
    for _ in 0..60 {
        rig.step_with_terrain(
            VehicleInput { throttle: 0.9, ..Default::default() },
            1.0 / 60.0,
            |_, _| 0.0,
            Some(SurfaceType::BitumenRoad),
            &[],
        );
    }
    assert!(rig.x > parked_x + 1.0, "rig should drive cleanly after packing camp");
    assert_eq!(rig.last_drive_block_reason, None);
}

#[test]
fn soft_deflect_and_upright_recovery_and_bridge_telemetry_contract() {
    let mut rig = VehicleRig::spawn_at(10.0, 5.0, -FRAC_PI_2, |_, _| 2.0);
    rig.enter();
    assert!(rig.toggle_hitch());
    rig.vx = 10.0;
    rig.vz = 2.0;
    rig.speed_mps = 10.0;

    // Soft deflection pushing west (-X) by 0.4 m
    rig.soft_deflect([-1.0, 0.0], 0.4);
    assert!((rig.x - 9.6).abs() < 1e-6, "position must clear penetration cleanly");
    assert!(rig.vx <= 0.0, "inward velocity into obstacle must be arrested gently");
    assert!(rig.vx.abs() < 2.0, "deflection must be gentle (no violent rebound)");
    assert!(rig.vz.abs() < 2.0, "tangential slide should gently damp");

    // Perturb pitch, roll, height, and trailer angle, then run upright recovery (R)
    rig.pitch_rad = 0.55;
    rig.roll_rad = -0.48;
    rig.y = 6.5;
    rig.trailer.hitch_angle_rad = 1.1;
    rig.trailer.pitch_rad = 0.4;
    rig.trailer.roll_rad = -0.4;
    rig.recover_upright(3.0);

    assert!(rig.pitch_rad.abs() < 1e-9 && rig.roll_rad.abs() < 1e-9);
    assert!(rig.speed_mps.abs() < 1e-9);
    assert!(rig.y > 3.0 && rig.y < 3.5);
    assert!(rig.trailer.hitch_angle_rad.abs() < 1e-9);
    assert!(rig.trailer.pitch_rad.abs() < 1e-9 && rig.trailer.roll_rad.abs() < 1e-9);

    // Polite horn (G)
    assert!(rig.set_horn(true));
    assert!(rig.horn_active);

    // Verify exact window.__webizenVehicleState bridge contract keys
    let snap = rig.telemetry_snapshot(Some("tile-0-0"), [12.5, -4.0]);
    let required_keys = [
        "x",
        "z",
        "y",
        "heading_rad",
        "speed_kmh",
        "gear",
        "surface",
        "driving",
        "hitched",
        "headlights",
        "camera_mode",
        "rig_id",
        "rig_class",
        "trailer_present",
        "trailer_x",
        "trailer_z",
        "trailer_heading_rad",
        "articulation_deg",
        "jackknife_warning",
        "rear_mirror_occluded",
        "grade_percent",
        "coolant_temp_c",
        "oil_temp_c",
        "thermal_warning",
        "camp_deployed",
        "solar_watts",
        "battery_pct",
        "water_pct",
        "active_tile_id",
        "floating_origin_enu",
    ];
    for key in required_keys {
        assert!(
            snap.get(key).is_some(),
            "telemetry_snapshot missing required bridge contract key '{key}'"
        );
    }
    assert_eq!(snap["rig_id"], "passat-b7-jayco");
    assert_eq!(snap["rig_class"], "car-camper-trailer");
    assert_eq!(snap["active_tile_id"], "tile-0-0");
    assert!(matches!(
        snap["surface"].as_str(),
        Some("bitumen" | "gravel" | "grass" | "silt" | "creek_bank" | "water")
    ));
    rig.surface = SurfaceType::BitumenRoad;
    assert_eq!(
        rig.telemetry_snapshot(Some("tile-0-0"), [0.0, 0.0])["surface"],
        "bitumen"
    );
}

#[test]
fn responsive_accel_camp_turn_hill_hold_exit_park_and_water_medium() {
    // P4-02: Responsive 0-50 km/h on grass while towing Jayco trailer (~5-6s)
    let mut tow = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 2.0);
    tow.enter();
    assert!(tow.toggle_hitch());
    for _ in 0..360 {
        tow.step_with_terrain(
            VehicleInput { throttle: 1.0, ..Default::default() },
            1.0 / 60.0,
            |_, _| 2.0,
            Some(SurfaceType::GrassClearing),
            &[],
        );
    }
    let speed_kmh = tow.speed_mps * 3.6;
    assert!(
        speed_kmh >= 45.0,
        "towing on grass should reach ~50 km/h in 6s, got {speed_kmh:.1} km/h"
    );

    // P4-03: Camp-speed 90-degree turn completes in ~2.5-3s
    let mut turner = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 2.0);
    turner.enter();
    turner.vx = 3.0;
    turner.speed_mps = 3.0;
    let mut total_turn_rad = 0.0;
    for _ in 0..180 {
        turner.step_with_terrain(
            VehicleInput { throttle: 0.18, steer: 1.0, ..Default::default() },
            1.0 / 60.0,
            |_, _| 2.0,
            Some(SurfaceType::GrassClearing),
            &[],
        );
        total_turn_rad += turner.yaw_rate.abs() * (1.0 / 60.0);
    }
    let turned_deg = total_turn_rad.to_degrees();
    assert!(
        turned_deg >= 75.0,
        "camp-speed full-lock turn over 3s should turn >= 75 deg, got {turned_deg:.1} deg"
    );

    // P4-04 & P0-10: Steep slope brake/handbrake + exiting Drive mode zeroes speed & holds Park
    let steep_downhill = |x: f64, _z: f64| 10.0 - x * 22.0_f64.to_radians().tan();
    let mut parked = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, steep_downhill);
    parked.enter();
    parked.vx = 6.0;
    parked.speed_mps = 6.0;
    parked.exit();
    assert_eq!(parked.gear, Gear::Park);
    assert!(parked.speed_mps.abs() < 1e-9);
    let exit_x = parked.x;
    for _ in 0..120 {
        parked.step_with_terrain(
            VehicleInput::default(),
            1.0 / 60.0,
            steep_downhill,
            Some(SurfaceType::GrassClearing),
            &[],
        );
    }
    assert!(
        (parked.x - exit_x).abs() < 0.05 && parked.speed_mps.abs() < 0.02,
        "exited car on 22 deg slope must never roll away (dx={:.3}, v={:.3})",
        parked.x - exit_x,
        parked.speed_mps
    );

    // P4-17: Water medium detection (y <= 0.88 m) and hydrodynamic water drag
    let mut wader = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 0.45);
    wader.enter();
    wader.vx = 10.0;
    wader.speed_mps = 10.0;
    for _ in 0..60 {
        wader.step_with_terrain(
            VehicleInput::default(),
            1.0 / 60.0,
            |_, _| 0.45,
            None,
            &[],
        );
    }
    assert_eq!(wader.surface, SurfaceType::Water);
    assert_eq!(wader.telemetry().surface, "Water");
    assert!(
        wader.speed_mps < 6.0,
        "hydrodynamic water drag should decelerate wading vehicle, got {:.2} m/s",
        wader.speed_mps
    );

    // P4-07: Human-readable display_label()
    assert_eq!(DriveCameraMode::ChaseFollow.display_label(), "Chase");
    assert_eq!(DriveCameraMode::WideTowChase.display_label(), "Wide Tow");
    assert_eq!(DriveCameraMode::BonnetHood.display_label(), "Bonnet");
    assert_eq!(DriveCameraMode::CockpitDriver.display_label(), "Cockpit");
}
