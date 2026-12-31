// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for 14+ Solar System ephemeris instancing, floating-origin rebase, and chase camera.

use super::catalog::*;
use super::instancing::*;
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
}

#[test]
fn camera_at_y_12500000_has_earth_and_all_solar_system_bodies_finite() {
    let tree = tree();
    let (camera, regime) = camera_above_earth(&tree, 12_500_000.0);
    assert_eq!(regime, ScaleRegime::HeliocentricIcrf);
    let instances = instance_celestial_bodies(&tree, camera, regime);
    assert_eq!(instances.len(), 16, "14 Solar System bodies + atmosphere + Starman");
    let earth = find_instance(&instances, ID_EARTH).expect("Earth instance present");
    assert_finite(earth);
    assert_finite(find_instance(&instances, ID_EARTH_ATMOSPHERE).expect("atmosphere"));
    assert!((earth.translation[1] + 12_500_000.0).abs() < 1.0);
    assert!(orbit_view_has_earth(&instances));
}

#[cfg(feature = "qualia-runtime")]
#[test]
fn j2000_ephemeris_instancing_places_all_14_bodies_accurately() {
    let tree = tree();
    let instances = instance_celestial_bodies_at_jd(
        &tree,
        WorldPos64::zero(),
        ScaleRegime::HeliocentricIcrf,
        J2000_JD,
    );
    assert_eq!(instances.len(), 16);
    for inst in &instances {
        assert_finite(inst);
    }
    let au_m = 149_597_870_700.0;
    let sun = find_instance(&instances, ID_SUN).unwrap();
    let earth = find_instance(&instances, ID_EARTH).unwrap();
    let moon = find_instance(&instances, ID_MOON).unwrap();
    let mars = find_instance(&instances, ID_MARS).unwrap();
    let jupiter = find_instance(&instances, ID_JUPITER).unwrap();
    let phobos = find_instance(&instances, ID_PHOBOS).unwrap();
    let deimos = find_instance(&instances, ID_DEIMOS).unwrap();
    let ceres = find_instance(&instances, ID_CERES).unwrap();
    let pluto = find_instance(&instances, ID_PLUTO).unwrap();

    assert_eq!(sun.world.length(), 0.0);
    let earth_au = earth.world.length() / au_m;
    let moon_km = moon.world.distance(earth.world) / 1_000.0;
    let mars_au = mars.world.length() / au_m;
    let jup_au = jupiter.world.length() / au_m;
    let phobos_km = phobos.world.distance(mars.world) / 1_000.0;
    let deimos_km = deimos.world.distance(mars.world) / 1_000.0;
    let ceres_au = ceres.world.length() / au_m;
    let pluto_au = pluto.world.length() / au_m;

    assert!((0.98..=1.02).contains(&earth_au), "Earth {earth_au} AU");
    assert!((356_000.0..=407_000.0).contains(&moon_km), "Moon {moon_km} km");
    assert!((1.38..=1.67).contains(&mars_au), "Mars {mars_au} AU");
    assert!((4.95..=5.46).contains(&jup_au), "Jupiter {jup_au} AU");
    assert!((9_200.0..=9_600.0).contains(&phobos_km), "Phobos {phobos_km} km");
    assert!((23_300.0..=23_600.0).contains(&deimos_km), "Deimos {deimos_km} km");
    assert!((2.55..=2.99).contains(&ceres_au), "Ceres {ceres_au} AU");
    assert!((29.5..=49.5).contains(&pluto_au), "Pluto {pluto_au} AU");
    assert_ne!(moon.translation, sun.translation);
    assert_eq!(epoch_tdb_to_jd("2000-01-01T12:00:00Z"), J2000_JD);
    assert!((epoch_tdb_to_jd("2026-11-16T00:00:00Z") - 2_461_360.5).abs() < 1.0e-9);
}

#[test]
fn earth_solar_orbit_helper_matches_tour_stop_not_option_b() {
    assert_eq!(EARTH_SOLAR_ORBIT_ALTITUDE_M, 12_500_000.0);
    assert_ne!(EARTH_SOLAR_ORBIT_ALTITUDE_M, placement::OPTION_B_TELEPORT_ALTITUDE_M);
    let instances = instances_at_earth_solar_orbit(&tree());
    assert!(orbit_view_has_earth(&instances));
    assert!(find_instance(&instances, ID_EARTH_ATMOSPHERE).is_some());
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
            assert!(instances.is_empty());
            continue;
        }
        let earth = find_instance(&instances, ID_EARTH).expect("Earth");
        assert_finite(earth);
        let step = 0.05;
        let camera_b = WorldPos64::new(camera.x + step, camera.y, camera.z);
        let earth_b = find_instance(&instance_celestial_bodies(&tree, camera_b, regime), ID_EARTH).unwrap();
        let dx = (earth.translation[0] - earth_b.translation[0]).abs();
        assert!((dx as f64 - step).abs() < 1.0e-4, "rebase step dx={dx}");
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
    let earth = find_instance(&instances, ID_EARTH).unwrap();
    let atm = find_instance(&instances, ID_EARTH_ATMOSPHERE).unwrap();
    assert_eq!(earth.world, WorldPos64::zero());
    assert!((earth.scale as f64 - EARTH_MEAN_RADIUS_M).abs() < 1.0);
    assert_eq!(atm.scale, earth.scale);
    assert!((ATMOSPHERE_AUTHORED_RADIUS - 1.016).abs() < 1.0e-9);
    assert!(find_instance(&instances, ID_MOON).is_none());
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
    let earth = find_instance(&instance_celestial_bodies(&tree, cam, regime), ID_EARTH).unwrap();
    assert!(earth.translation[2] < -10_000_000.0);
    assert!(earth.translation[1] < -2_000_000.0);
    assert!(earth.translation[0].abs() < 1.0);
}
