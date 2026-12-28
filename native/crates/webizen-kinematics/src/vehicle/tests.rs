//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Unit tests for suspension, steering, braking, surface friction, trailer hitching, and obstacles.

use super::*;
use std::f64::consts::FRAC_PI_2;

#[test]
fn suspension_equilibrium_and_sloped_pitch_roll() {
    // 1. Flat ground static equilibrium
    let mut rig = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 2.0);
    rig.enter();
    for _ in 0..120 {
        rig.step_with_terrain(
            VehicleInput { handbrake: true, ..Default::default() },
            1.0 / 60.0,
            |_, _| 2.0,
            Some(SurfaceType::BitumenRoad),
            &[],
        );
    }
    let expected_sag = PASSAT_KERB_MASS_KG * GRAVITY_MPS2 * 0.25 / SUSPENSION_K_SPRING_NPM;
    for c in rig.wheels.compression {
        assert!(
            (c - expected_sag).abs() < 0.015,
            "wheel compression {c:.4} should settle near static sag {expected_sag:.4}"
        );
    }
    assert!(rig.pitch_rad.abs() < 0.02, "flat pitch should be near 0");
    assert!(rig.roll_rad.abs() < 0.02, "flat roll should be near 0");

    // 2. Sloped terrain (10 deg uphill along +X and 7 deg right-side drop along +Z)
    let slope_fn = |x: f64, z: f64| 2.0 + x * 10.0_f64.to_radians().tan() - z * 7.0_f64.to_radians().tan();
    let mut sloped = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, slope_fn);
    sloped.enter();
    for _ in 0..180 {
        sloped.step_with_terrain(
            VehicleInput { handbrake: true, ..Default::default() },
            1.0 / 60.0,
            slope_fn,
            Some(SurfaceType::GravelTrack),
            &[],
        );
    }
    assert!(
        sloped.pitch_rad.to_degrees() > 6.0,
        "uphill terrain should produce positive nose-up pitch, got {:.2} deg",
        sloped.pitch_rad.to_degrees()
    );
    assert!(
        sloped.roll_rad.to_degrees() > 3.5,
        "right-side-down terrain should produce positive roll, got {:.2} deg",
        sloped.roll_rad.to_degrees()
    );
}

#[test]
fn acceleration_gear_shifts_ackermann_steering_and_braking_distance() {
    let mut rig = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 0.0);
    rig.enter();
    let mut saw_d1 = false;
    let mut saw_d2 = false;
    let mut saw_d3 = false;

    // Accelerate full throttle for 6 seconds on flat bitumen
    for _ in 0..360 {
        rig.step_with_terrain(
            VehicleInput { throttle: 1.0, ..Default::default() },
            1.0 / 60.0,
            |_, _| 0.0,
            Some(SurfaceType::BitumenRoad),
            &[],
        );
        match rig.gear {
            Gear::D1 => saw_d1 = true,
            Gear::D2 => saw_d2 = true,
            Gear::D3 => saw_d3 = true,
            _ => {}
        }
    }
    assert!(saw_d1 && saw_d2 && saw_d3, "expected automatic shifts D1 -> D2 -> D3");
    let speed_before_brake = rig.speed_mps;
    assert!(speed_before_brake > 18.0, "expected >18 m/s after 6s throttle, got {speed_before_brake:.2}");

    // Hard braking: measure braking distance and verify nose-dive pitch (< 0)
    let x_start_brake = rig.x;
    let mut min_pitch_deg = 0.0_f64;
    for _ in 0..240 {
        rig.step_with_terrain(
            VehicleInput { brake: 1.0, ..Default::default() },
            1.0 / 60.0,
            |_, _| 0.0,
            Some(SurfaceType::BitumenRoad),
            &[],
        );
        min_pitch_deg = min_pitch_deg.min(rig.pitch_rad.to_degrees());
        if rig.speed_mps <= 0.05 {
            break;
        }
    }
    let brake_dist = rig.x - x_start_brake;
    assert!(
        brake_dist > 8.0 && brake_dist < 60.0,
        "realistic bitumen braking distance expected in (8..60) m, got {brake_dist:.2} m"
    );
    assert!(
        min_pitch_deg < -0.5,
        "hard braking should induce nose-dive pitch < -0.5 deg, got {min_pitch_deg:.2} deg"
    );

    // Ackermann geometry: right turn => inner wheel (FR) turns sharper than outer wheel (FL)
    let (fl, fr) = ackermann_wheel_angles(0.42, PASSAT_WHEELBASE_M, PASSAT_TRACK_WIDTH_M);
    assert!(fr > fl && fl > 0.0, "right turn Ackermann requires FR ({fr:.4}) > FL ({fl:.4}) > 0");
    let (fl_l, fr_l) = ackermann_wheel_angles(-0.42, PASSAT_WHEELBASE_M, PASSAT_TRACK_WIDTH_M);
    assert!(fl_l < fr_l && fr_l < 0.0, "left turn Ackermann requires |FL| > |FR|");
}

#[test]
fn surface_friction_differences_and_steep_slope_stall() {
    let run_surface = |surf: SurfaceType| -> f64 {
        let mut rig = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 0.0);
        rig.enter();
        for _ in 0..180 {
            rig.step_with_terrain(
                VehicleInput { throttle: 1.0, ..Default::default() },
                1.0 / 60.0,
                |_, _| 0.0,
                Some(surf),
                &[],
            );
        }
        rig.speed_mps
    };
    let v_bitumen = run_surface(SurfaceType::BitumenRoad);
    let v_gravel = run_surface(SurfaceType::GravelTrack);
    let v_silt = run_surface(SurfaceType::AlluvialSilt);
    assert!(
        v_bitumen > v_gravel && v_gravel > v_silt,
        "expected Bitumen ({v_bitumen:.2}) > Gravel ({v_gravel:.2}) > AlluvialSilt ({v_silt:.2})"
    );

    // Steep >28 deg slope (35 deg ramp) must lose traction and stall
    let steep_ramp = |x: f64, _z: f64| x * 35.0_f64.to_radians().tan();
    let mut climber = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, steep_ramp);
    climber.enter();
    for _ in 0..180 {
        climber.step_with_terrain(
            VehicleInput { throttle: 1.0, ..Default::default() },
            1.0 / 60.0,
            steep_ramp,
            Some(SurfaceType::GravelTrack),
            &[],
        );
    }
    assert!(
        climber.slope_deg > STEEP_SLOPE_CLAMP_DEG,
        "slope_deg should exceed 28 deg, got {:.2}",
        climber.slope_deg
    );
    assert!(
        climber.speed_mps <= 0.1,
        "vehicle must stall/slip on 35 deg ramp, got speed {:.2} m/s",
        climber.speed_mps
    );
    assert!(
        climber.traction < 0.15,
        "traction must collapse on >28 deg slope, got {:.3}",
        climber.traction
    );
}

#[test]
fn articulated_jayco_trailer_towing_jackknife_clamp_and_unhitch() {
    let mut rig = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 0.0);
    rig.enter();
    assert!(!rig.trailer.hitch_attached, "spawns ready to hitch");
    assert!(rig.toggle_hitch(), "should hitch cleanly when aligned behind Passat");
    assert!(rig.trailer.hitch_attached);

    let initial_tx = rig.trailer.x;
    // Tow forward while turning right
    for _ in 0..240 {
        rig.step_with_terrain(
            VehicleInput { throttle: 0.45, steer: 0.65, ..Default::default() },
            1.0 / 60.0,
            |_, _| 0.0,
            Some(SurfaceType::BitumenRoad),
            &[],
        );
        assert!(
            rig.trailer.hitch_angle_rad.to_degrees().abs() <= JAYCO_MAX_JACKKNIFE_DEG + 1e-6,
            "hitch angle exceeded 72 deg jackknife clamp: {:.2}",
            rig.trailer.hitch_angle_rad.to_degrees()
        );
    }
    assert!(
        (rig.trailer.x - initial_tx).abs() > 4.0,
        "hitched Jayco trailer should follow Passat"
    );
    assert!(
        (rig.trailer.yaw - (-FRAC_PI_2)).abs() > 0.15,
        "trailer yaw should articulate along turn"
    );

    // Aggressive reverse full-lock steering to stress jackknife clamp
    for _ in 0..360 {
        rig.step_with_terrain(
            VehicleInput { brake: 0.7, steer: 1.0, ..Default::default() },
            1.0 / 60.0,
            |_, _| 0.0,
            Some(SurfaceType::BitumenRoad),
            &[],
        );
        assert!(
            rig.trailer.hitch_angle_rad.to_degrees().abs() <= JAYCO_MAX_JACKKNIFE_DEG + 1e-6,
            "reverse articulation exceeded 72 deg jackknife clamp: {:.2}",
            rig.trailer.hitch_angle_rad.to_degrees()
        );
    }

    // Unhitch and drive away — trailer must remain parked!
    assert!(!rig.toggle_hitch(), "toggle_hitch should detach camper");
    let parked_tx = rig.trailer.x;
    let parked_tz = rig.trailer.z;
    for _ in 0..180 {
        rig.step_with_terrain(
            VehicleInput { throttle: 0.6, ..Default::default() },
            1.0 / 60.0,
            |_, _| 0.0,
            Some(SurfaceType::BitumenRoad),
            &[],
        );
    }
    let trailer_drift = ((rig.trailer.x - parked_tx).powi(2) + (rig.trailer.z - parked_tz).powi(2)).sqrt();
    assert!(
        trailer_drift < 1.5,
        "unhitched trailer must stay parked, drifted {trailer_drift:.2} m"
    );
    assert!(
        rig.hitch_distance_m() > 5.0,
        "Passat should have driven away from unhitched camper"
    );
}

#[test]
fn tree_and_campsite_obstacle_collision_clamping() {
    let obstacles = [CircleObstacle {
        x: 10.0,
        z: 0.0,
        radius: 2.0,
        label: "test-eucalyptus-trunk",
    }];
    let mut rig = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 0.0);
    rig.enter();
    let mut collided = false;
    for _ in 0..240 {
        rig.step_with_terrain(
            VehicleInput { throttle: 0.8, ..Default::default() },
            1.0 / 60.0,
            |_, _| 0.0,
            Some(SurfaceType::GravelTrack),
            &obstacles,
        );
        let dist = ((rig.x - 10.0).powi(2) + rig.z.powi(2)).sqrt();
        assert!(
            dist >= PASSAT_COLLISION_RADIUS_M + 2.0 - 1e-4,
            "vehicle penetrated obstacle: dist={dist:.4}"
        );
        if rig.last_collision == Some("test-eucalyptus-trunk") {
            collided = true;
        }
    }
    assert!(collided, "expected collision response with tree trunk obstacle");
}

#[test]
fn campsite_wheels_sit_on_supplied_dem_ground_not_corridor_pad() {
    let dem_ground = |x: f64, z: f64| 4.5 + 0.01 * (x - CAMPSITE_SPAWN_X) - 0.005 * (z - CAMPSITE_SPAWN_Z);
    let rig = VehicleRig::spawn_campsite_with_ground(dem_ground);
    let gy = dem_ground(CAMPSITE_SPAWN_X, CAMPSITE_SPAWN_Z);
    let corridor = corridor_height_at(CAMPSITE_SPAWN_X, CAMPSITE_SPAWN_Z);
    assert!(
        (corridor - gy).abs() > 1.0,
        "corridor pad {corridor} must not override supplied DEM ground {gy}"
    );
    for cy in rig.wheels.contact_y {
        assert!(
            (cy - gy).abs() < 1e-6,
            "wheel contact {cy} must match supplied DEM ground {gy}"
        );
    }
    assert!(
        rig.y > gy,
        "chassis {rig_y} must sit above ground {gy}",
        rig_y = rig.y
    );
    let trailer_soil = dem_ground(rig.trailer.x, rig.trailer.z);
    assert!(
        rig.trailer.y >= trailer_soil + JAYCO_WHEEL_RADIUS_M - 0.02,
        "Jayco axle {} must sit on DEM ground {} + wheel radius",
        rig.trailer.y,
        trailer_soil
    );
    let flat_rig = VehicleRig::spawn_campsite();
    for cy in flat_rig.wheels.contact_y {
        assert!(cy.abs() < 1e-6, "default spawn_campsite rests on 0.0 m datum, got {cy}");
    }
}
