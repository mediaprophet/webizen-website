//! Unit tests for celestial instancing, floating-origin rebase, and chase camera placement.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::runtime::ocs_frames::{FloatingOrigin, OcsFrameTree, ScaleRegime, WorldPos64};

fn tree() -> OcsFrameTree {
    OcsFrameTree::default_webizen_cosmos()
}

fn assert_finite(inst: &CelestialInstance) {
    assert!(
        inst.translation_finite(),
        "{} translation {:?} scale {} must be finite",
        inst.id,
        inst.translation,
        inst.scale
    );
    assert!(inst.world.x.is_finite() && inst.world.y.is_finite() && inst.world.z.is_finite());
    assert!(!inst.translation.iter().any(|c| c.is_nan()));
    assert!(!inst.scale.is_nan());
}

#[test]
fn camera_at_y_12500000_has_earth_instance_finite_no_nan() {
    let tree = tree();
    let (camera, regime) = camera_above_earth(&tree, 12_500_000.0);
    assert_eq!(
        camera.y - composed_origin_world(&tree, FRAME_EARTH).unwrap().y,
        12_500_000.0
    );
    assert_eq!(regime, ScaleRegime::HeliocentricIcrf);
    let instances = instance_celestial_bodies(&tree, camera, regime);
    let earth = find_instance(&instances, ID_EARTH).expect("Earth instance present");
    assert_finite(earth);
    let atm = find_instance(&instances, ID_EARTH_ATMOSPHERE).expect("atmosphere");
    assert_finite(atm);
    assert_eq!(earth.translation[0], 0.0);
    assert!((earth.translation[1] + 12_500_000.0).abs() < 1.0);
    assert_eq!(earth.translation[2], 0.0);
    assert!(orbit_view_has_earth(&instances));
    assert!(
        !instances.is_empty(),
        "earth-solar-orbit is not a blank navy screen"
    );
}

#[test]
fn earth_solar_orbit_helper_matches_tour_stop_not_option_b() {
    assert_eq!(EARTH_SOLAR_ORBIT_ALTITUDE_M, 12_500_000.0);
    assert_ne!(EARTH_SOLAR_ORBIT_ALTITUDE_M, OPTION_B_TELEPORT_ALTITUDE_M);
    let instances = instances_at_earth_solar_orbit(&tree());
    assert!(orbit_view_has_earth(&instances));
    assert!(find_instance(&instances, ID_EARTH_ATMOSPHERE).is_some());
}

#[test]
fn heliocentric_look_at_moon_sun_starman_distinct_rebased_positions() {
    let tree = tree();
    let earth = composed_origin_world(&tree, FRAME_EARTH).expect("earth");
    let instances = instance_celestial_bodies(&tree, earth, ScaleRegime::HeliocentricIcrf);
    let moon = find_instance(&instances, ID_MOON).expect("Moon");
    let sun = find_instance(&instances, ID_SUN).expect("Sun");
    let starman = find_instance(&instances, ID_STARMAN).expect("Starman");
    assert_finite(moon);
    assert_finite(sun);
    assert_finite(starman);
    let pos = |i: &CelestialInstance| (i.translation[0], i.translation[1], i.translation[2]);
    assert_ne!(pos(moon), pos(sun));
    assert_ne!(pos(moon), pos(starman));
    assert_ne!(pos(sun), pos(starman));
    assert_eq!(moon.usri, USRI_MOON);
    assert_eq!(sun.usri, USRI_SUN);
    assert_eq!(starman.usri, USRI_STARMAN);
    assert_eq!(starman.design_did, DID_STARMAN);
    assert_ne!(starman.design_did, PLAYABLE_CRAFT_DID);
}

#[test]
fn zero_jitter_across_local_enu_planetary_heliocentric() {
    let tree = tree();
    let samples = [
        (100.0, ScaleRegime::LocalEnu),
        (50_000.0, ScaleRegime::PlanetaryWgs84),
        (12_500_000.0, ScaleRegime::HeliocentricIcrf),
    ];
    for (alt, expect_regime) in samples {
        let (camera, regime) = camera_above_earth(&tree, alt);
        assert_eq!(regime, expect_regime);
        let instances = instance_celestial_bodies(&tree, camera, regime);
        if regime == ScaleRegime::LocalEnu {
            assert!(
                instances.is_empty(),
                "LocalEnu must not GPU-instance celestial meshes"
            );
            continue;
        }
        let earth = find_instance(&instances, ID_EARTH).expect("Earth");
        assert_finite(earth);

        let step = 0.05;
        let camera_b = WorldPos64::new(camera.x + step, camera.y, camera.z);
        let inst_b = instance_celestial_bodies(&tree, camera_b, regime);
        let earth_b = find_instance(&inst_b, ID_EARTH).expect("Earth after 0.05 m step");
        assert_finite(earth_b);
        let dx = (earth.translation[0] - earth_b.translation[0]).abs();
        assert!(
            (dx as f64 - step).abs() < 1e-4,
            "rebase must preserve a 0.05 m camera step; got dx={dx}"
        );
        if regime == ScaleRegime::HeliocentricIcrf {
            let naive_dx = ((earth.world.x as f32) - (camera.x as f32))
                - ((earth.world.x as f32) - (camera_b.x as f32));
            assert!(
                (naive_dx as f64).abs() < 1e-3,
                "naive f32 world subtract collapses a 0.05 m step at 1 AU (got {naive_dx})"
            );
        }
    }
    assert_eq!(local_enu_rebase_threshold_m(), 500.0);
    let mut enu = FloatingOrigin::for_enu([0.0, 0.0], 500.0);
    assert!(enu.maybe_rebase([499.0, 0.0]).is_none());
    assert!(enu.maybe_rebase([500.0, 0.0]).is_some());
}

#[test]
fn planetary_wgs84_instances_earth_globe_and_atmosphere_only() {
    let tree = tree();
    let (camera, regime) = camera_above_earth(&tree, 50_000.0);
    assert_eq!(regime, ScaleRegime::PlanetaryWgs84);
    let instances = instance_celestial_bodies(&tree, camera, regime);
    assert_eq!(instances.len(), 2);
    assert!(find_instance(&instances, ID_EARTH).is_some());
    assert!(find_instance(&instances, ID_EARTH_ATMOSPHERE).is_some());
    assert!(find_instance(&instances, ID_MOON).is_none());
    assert!(find_instance(&instances, ID_SUN).is_none());
    assert!(find_instance(&instances, ID_STARMAN).is_none());
    let earth = find_instance(&instances, ID_EARTH).unwrap();
    assert_eq!(earth.world, WorldPos64::zero());
    assert!((earth.scale as f64 - 6_371_010.0).abs() < 1.0);
    let atm = find_instance(&instances, ID_EARTH_ATMOSPHERE).unwrap();
    assert_eq!(atm.scale, earth.scale);
    assert!((ATMOSPHERE_AUTHORED_RADIUS - 1.016).abs() < 1e-9);
}

#[test]
fn as_placement_is_camera_relative_identity_rotation() {
    let tree = tree();
    let instances = instances_at_earth_solar_orbit(&tree);
    let earth = find_instance(&instances, ID_EARTH).unwrap();
    let p = earth.as_placement();
    assert_eq!(p.id, ID_EARTH);
    assert_eq!(p.rotation, [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(p.translation[1] as f32, earth.translation[1]);
    assert_eq!(p.scale[0] as f32, earth.scale);
}

#[test]
fn chase_space_camera_world_places_earth_ahead_along_minus_z() {
    let tree = tree();
    let (cam, regime) = chase_space_camera_world(
        &tree,
        [0.0, EARTH_SOLAR_ORBIT_ALTITUDE_M, 0.0],
        EARTH_SOLAR_ORBIT_ALTITUDE_M,
    );
    assert_eq!(regime, ScaleRegime::HeliocentricIcrf);
    let instances = instance_celestial_bodies(&tree, cam, regime);
    let earth = find_instance(&instances, ID_EARTH).expect("Earth");
    assert!(earth.translation[2] < -10_000_000.0);
    assert!(earth.translation[1] < -2_000_000.0);
    assert!(earth.translation[0].abs() < 1.0);
}

#[test]
fn ascending_through_10km_ramps_far_plane_and_avoids_250km_clipping() {
    assert_eq!(
        recommended_camera_far_plane_m(100.0),
        LOCAL_ENU_CAMERA_FAR_PLANE_M
    );
    let mid_fp = recommended_camera_far_plane_m(7_000.0);
    assert!(mid_fp > LOCAL_ENU_CAMERA_FAR_PLANE_M && mid_fp < CELESTIAL_CAMERA_FAR_PLANE_M);
    // Full 250 km far plane is open prior to the 10 km PlanetaryWgs84 boundary:
    assert_eq!(
        recommended_camera_far_plane_m(9_600.0),
        CELESTIAL_CAMERA_FAR_PLANE_M
    );
    assert_eq!(
        recommended_camera_far_plane_m(10_000.0),
        CELESTIAL_CAMERA_FAR_PLANE_M
    );

    let tree = tree();
    let mut prev_alpha = -1.0;
    for alt in [7_500.0, 9_000.0, 10_000.0, 12_000.0, 16_000.0, 50_000.0] {
        let alpha = celestial_transition_alpha(alt);
        assert!(alpha >= prev_alpha);
        prev_alpha = alpha;
        if alt >= 10_000.0 {
            let (cam, regime) = chase_space_camera_world(&tree, [0.0, alt, 0.0], alt);
            let insts = instance_celestial_bodies(&tree, cam, regime);
            let earth = find_instance(&insts, ID_EARTH).unwrap();
            let p = horizon_gpu_placement_with_spin(earth, alt, regime, 0.0);
            let d = (p.translation[0].powi(2) + p.translation[1].powi(2) + p.translation[2].powi(2))
                .sqrt();
            assert!(
                d - p.scale[0] * ATMOSPHERE_AUTHORED_RADIUS > 250.0,
                "no near-plane clip at {alt} m"
            );
            assert!(
                d + p.scale[0] * ATMOSPHERE_AUTHORED_RADIUS < CELESTIAL_CAMERA_FAR_PLANE_M as f64,
                "no 250 km far-plane clip at {alt} m"
            );
        }
    }
}
