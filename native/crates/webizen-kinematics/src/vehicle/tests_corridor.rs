//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Unit tests for corridor driving, drive camera framing, tour teleport, and rest-to-drive shifting.

use super::*;
use std::f64::consts::FRAC_PI_2;

#[test]
fn full_corridor_drive_forest_campsite_to_community_grounds_zero_nan() {
    let mut rig = VehicleRig::spawn_campsite_with_ground(corridor_height_at);
    rig.enter();
    assert!(rig.toggle_hitch(), "hitch Jayco camper at campsite");
    assert_eq!(rig.corridor_zone, CorridorZone::ForestCampsite);

    let obstacles = default_corridor_obstacles();
    let mut saw_forest = false;
    let mut saw_road = false;
    let mut saw_community = false;

    // Waypoint-guided drive from Forest Campsite (-22, 28) along the bush access track
    // (clearing `river-granite-boulder-s1` at (8.6, 46.0)) -> Paddy's River Road (42, 82) ->
    // Community Grounds CG_TERRACE_ANCHOR (52.0, 148.0)
    let waypoints: [[f64; 2]; 4] = [[-2.0, 35.0], [16.0, 56.0], [42.0, 82.0], CG_TERRACE_ANCHOR_XZ];
    let mut wp_idx = 0usize;
    for _ in 0..2400 {
        let [wx, wz] = waypoints[wp_idx];
        let dx = wx - rig.x;
        let dz = wz - rig.z;
        if dx.hypot(dz) < 12.0 && wp_idx + 1 < waypoints.len() {
            wp_idx += 1;
        }
        let desired_yaw = (-dx).atan2(-dz);
        let yaw_err = wrap_angle(desired_yaw - rig.yaw);
        let steer = (-yaw_err * 1.4).clamp(-1.0, 1.0);
        let throttle = if rig.speed_mps < 11.0 { 0.65 } else { 0.15 };

        rig.step_with_terrain(
            VehicleInput { throttle, steer, ..Default::default() },
            1.0 / 60.0,
            corridor_height_at,
            None,
            &obstacles,
        );

        // Assert zero NaN / Inf across all state channels
        assert!(rig.x.is_finite() && rig.y.is_finite() && rig.z.is_finite());
        assert!(rig.vx.is_finite() && rig.vy.is_finite() && rig.vz.is_finite());
        assert!(rig.pitch_rad.is_finite() && rig.roll_rad.is_finite() && rig.yaw.is_finite());
        assert!(rig.trailer.x.is_finite() && rig.trailer.y.is_finite() && rig.trailer.z.is_finite());
        assert!(rig.trailer.pitch_rad.is_finite() && rig.trailer.roll_rad.is_finite());

        match rig.corridor_zone {
            CorridorZone::ForestCampsite => saw_forest = true,
            CorridorZone::RoadCorridor => saw_road = true,
            CorridorZone::TownOutskirtsCommunityGrounds => saw_community = true,
        }
        if (rig.x - CG_TERRACE_ANCHOR_XZ[0]).hypot(rig.z - CG_TERRACE_ANCHOR_XZ[1]) <= 18.0 {
            break;
        }
    }

    assert!(saw_forest, "trajectory must start in ForestCampsite");
    assert!(saw_road, "trajectory must traverse Paddy's/Cotter RoadCorridor");
    assert!(
        saw_community,
        "trajectory must reach TownOutskirtsCommunityGrounds at (52, 148), ended at ({:.1}, {:.1})",
        rig.x,
        rig.z
    );
}

#[test]
fn drive_camera_modes_lights_and_tour_stop_teleport() {
    let mut rig = VehicleRig::spawn_campsite_with_ground(corridor_height_at);
    assert_eq!(rig.camera_mode, DriveCameraMode::ChaseFollow);
    assert_eq!(rig.cycle_camera_mode(), DriveCameraMode::WideTowChase);
    assert_eq!(rig.cycle_camera_mode(), DriveCameraMode::BonnetHood);
    assert_eq!(rig.cycle_camera_mode(), DriveCameraMode::CockpitDriver);
    assert_eq!(rig.cycle_camera_mode(), DriveCameraMode::ChaseFollow);
    assert_eq!(
        DriveCameraMode::parse_lossy("WideTowChase"),
        Some(DriveCameraMode::WideTowChase)
    );

    assert!(!rig.headlights_on);
    assert!(rig.toggle_headlights());
    assert!(rig.headlights_on);

    rig.enter();
    assert!(rig.toggle_hitch());
    let chase = rig.compute_drive_camera();
    assert!(chase.zoom >= 10.0, "hitched chase camera should zoom out to frame trailer");
    rig.camera_mode = DriveCameraMode::WideTowChase;
    let wide = rig.compute_drive_camera();
    assert!(
        wide.zoom > chase.zoom,
        "WideTowChase ({:.2}) should pull further back than ChaseFollow ({:.2})",
        wide.zoom,
        chase.zoom
    );
    rig.camera_mode = DriveCameraMode::ChaseFollow;

    // Teleport to Community Grounds CG_TERRACE_ANCHOR (52.0, 148.0)
    rig.teleport_to(
        CG_TERRACE_ANCHOR_XZ[0],
        CG_TERRACE_ANCHOR_XZ[1],
        -FRAC_PI_2,
        corridor_height_at,
    );
    let t = rig.telemetry();
    assert!(t.active);
    assert!(t.hitch_attached);
    assert_eq!(t.corridor_zone, "TownOutskirtsCommunityGrounds");
    assert_eq!(
        surface_type_at(CG_TERRACE_ANCHOR_XZ[0], CG_TERRACE_ANCHOR_XZ[1], 2.25),
        SurfaceType::GravelTrack
    );
    assert_eq!(surface_type_at(-20.0, 148.0, 2.25), SurfaceType::BitumenRoad);
    assert_eq!(
        SurfaceType::from_plenum_geomechanics(950.0, 0.0),
        SurfaceType::BitumenRoad
    );
    assert_eq!(
        SurfaceType::from_plenum_geomechanics(210.0, 0.0),
        SurfaceType::GravelTrack
    );
    assert_eq!(
        SurfaceType::from_plenum_geomechanics(120.0, 0.25),
        SurfaceType::Water
    );
    assert!(t.headlights);
    assert!(t.x.is_finite() && t.y.is_finite() && t.z.is_finite());
}

#[test]
fn enter_from_rest_shifts_to_d1_and_accelerates_above_10_kmh() {
    let mut rig = VehicleRig::spawn_campsite_with_ground(corridor_height_at);
    assert_eq!(rig.gear, Gear::Park);
    rig.enter();
    assert!(rig.active);
    assert_eq!(rig.gear, Gear::Neutral);

    // Hold full throttle (KeyW) for 1.0s (60 frames)
    for _ in 0..60 {
        rig.step_corridor(
            VehicleInput {
                throttle: 1.0,
                steer: 0.25,
                ..Default::default()
            },
            1.0 / 60.0,
        );
    }
    let t = rig.telemetry();
    assert_eq!(t.gear, "D1", "expected shift from Neutral to D1, got {}", t.gear);
    assert!(
        t.speed_kmh > 10.0,
        "expected speed_kmh > 10.0 after 1.0s throttle, got {:.2}",
        t.speed_kmh
    );
    assert!(
        t.x > CAMPSITE_SPAWN_X + 1.0,
        "expected Passat to move east from campsite, x={:.2}",
        t.x
    );
    assert!(
        t.steer_deg.abs() > 2.0,
        "expected steering angle to respond, got {:.2} deg",
        t.steer_deg
    );

    // From rest, holding brake engages Reverse
    let mut rev = VehicleRig::spawn_campsite_with_ground(corridor_height_at);
    rev.enter();
    for _ in 0..30 {
        rev.step_corridor(VehicleInput { brake: 1.0, ..Default::default() }, 1.0 / 60.0);
    }
    assert_eq!(rev.gear, Gear::Reverse, "brake from rest must engage Reverse");
    assert!(rev.speed_mps < -0.5, "expected negative reverse velocity, got {:.2}", rev.speed_mps);
}
