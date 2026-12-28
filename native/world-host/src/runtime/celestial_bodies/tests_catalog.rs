//! Unit tests for celestial Enhancement catalog, cartridge SHA resolution, and placement math.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::runtime::ocs_frames::{OcsFrameTree, ScaleRegime, WorldPos64};

const AU_M: f64 = 149_597_870_700.0;
const MOON_MEAN_M: f64 = 384_400_000.0;
const MOON_BAND_M: f64 = 20_000_000.0;

fn tree() -> OcsFrameTree {
    OcsFrameTree::default_webizen_cosmos()
}

fn is_woodland_first_paint_id(id: &str) -> bool {
    id.starts_with("car-passat-b7--")
        || id.starts_with("vintage-windup-camper--")
        || id.starts_with("field-studio-operator-")
        || id.starts_with("solar-array-")
        || id.starts_with("starlink-mini--")
        || id.starts_with("canopy--")
        || id.starts_with("tidal-vessel--")
        || id == "habitat-terrain"
}

#[test]
fn composed_moon_and_starman_match_horizons_bands() {
    let tree = tree();
    let earth = composed_origin_world(&tree, FRAME_EARTH).unwrap();
    let moon = composed_origin_world(&tree, FRAME_MOON).unwrap();
    let starman = composed_origin_world(&tree, FRAME_STARMAN).unwrap();
    let moon_dist = moon.distance(earth);
    assert!(
        (moon_dist - MOON_MEAN_M).abs() < MOON_BAND_M,
        "Moon distance {moon_dist} m"
    );
    let starman_au = starman.length() / AU_M;
    assert!(
        (0.99..=1.66).contains(&starman_au),
        "Starman heliocentric {starman_au} AU"
    );
}

#[test]
fn celestial_meshes_are_enhancement_not_first_paint() {
    assert_eq!(FIRST_PAINT_FOUR_TUPLE, 24);
    for spec in CELESTIAL_ASSETS {
        assert_eq!(spec.role, ROLE_ENHANCEMENT);
        assert!(is_celestial_or_space_enhancement_url(spec.url));
        assert!(!spec.url.contains(".json"));
        assert!(spec.url.ends_with(".10d"));
        assert_eq!(spec.sha256.len(), 64);
        assert!(spec.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
        assert!(!spec.url.starts_with("data:"));
        assert_ne!(spec.design_did, PLAYABLE_CRAFT_DID);
        assert!(!is_woodland_first_paint_id(spec.mesh_id));
        assert!(!is_woodland_first_paint_id(spec.instance_id));
        let asset = spec.to_scene_asset();
        assert_eq!(asset.id, spec.mesh_id);
        assert_eq!(asset.url, spec.url);
        assert_eq!(asset.sha256, resolved_celestial_sha256(spec));
        assert!(asset.placements.is_empty());
    }
    assert_eq!(bodies_for_regime(ScaleRegime::LocalEnu).len(), 0);
    assert_eq!(bodies_for_regime(ScaleRegime::PlanetaryWgs84).len(), 2);
    assert_eq!(bodies_for_regime(ScaleRegime::HeliocentricIcrf).len(), 9);
}

#[test]
fn no_tesla_spacex_elon_in_ids() {
    let mut blob = String::new();
    for spec in CELESTIAL_ASSETS {
        blob.push_str(spec.instance_id);
        blob.push_str(spec.mesh_id);
        blob.push_str(spec.design_did);
        blob.push_str(spec.frame_id);
        blob.push_str(spec.usri);
        blob.push_str(spec.url);
    }
    blob.push_str(PLAYABLE_CRAFT_DID);
    let lower = blob.to_ascii_lowercase();
    for banned in ["tesla", "spacex", "elon", "roadster-tesla"] {
        assert!(!lower.contains(banned), "banned token {banned} in {lower}");
    }
    assert!(lower.contains("starman-roadster"));
    assert!(is_celestial_mesh_id(MESH_EARTH));
    assert!(!is_celestial_mesh_id("car-passat-b7--red"));
}

#[test]
fn horizon_gpu_placement_projects_along_true_direction_inside_frustum() {
    let tree = tree();
    let instances = instances_at_earth_solar_orbit(&tree);
    for inst in &instances {
        let p = horizon_gpu_placement(
            inst,
            EARTH_SOLAR_ORBIT_ALTITUDE_M,
            ScaleRegime::HeliocentricIcrf,
        );
        let shell_dist =
            (p.translation[0].powi(2) + p.translation[1].powi(2) + p.translation[2].powi(2)).sqrt();
        assert!(
            (HORIZON_SHELL_MIN_M * 0.80..=HORIZON_SHELL_MAX_M + 1.0).contains(&shell_dist),
            "{} shell distance {shell_dist} outside [{}, {}]",
            inst.id,
            HORIZON_SHELL_MIN_M * 0.80,
            HORIZON_SHELL_MAX_M
        );
        assert!(p.scale[0].is_finite() && p.scale[0] >= 0.5);
        assert!(
            shell_dist + p.scale[0] * ATMOSPHERE_AUTHORED_RADIUS
                < CELESTIAL_CAMERA_FAR_PLANE_M as f64,
            "{} outer limb {} exceeds 250 km far plane",
            inst.id,
            shell_dist + p.scale[0] * ATMOSPHERE_AUTHORED_RADIUS
        );
        let raw_len = ((inst.translation[0] as f64).powi(2)
            + (inst.translation[1] as f64).powi(2)
            + (inst.translation[2] as f64).powi(2))
        .sqrt();
        if raw_len > 1e-6 {
            let dot = (p.translation[0] / shell_dist) * (inst.translation[0] as f64 / raw_len)
                + (p.translation[1] / shell_dist) * (inst.translation[1] as f64 / raw_len)
                + (p.translation[2] / shell_dist) * (inst.translation[2] as f64 / raw_len);
            assert!(dot > 0.999, "{} direction drifted: dot={dot}", inst.id);
        }
    }
}

#[test]
fn sidereal_spin_and_planet_close_approach_scale() {
    let saturn_q0 = sidereal_spin_quat(MESH_SATURN, 0.0);
    assert!(
        saturn_q0[0].abs() > 0.2,
        "Saturn 26.73 deg obliquity tilt present at t=0"
    );
    let len = (saturn_q0[0].powi(2)
        + saturn_q0[1].powi(2)
        + saturn_q0[2].powi(2)
        + saturn_q0[3].powi(2))
    .sqrt();
    assert!((len - 1.0).abs() < 1e-9);
    assert!(
        sidereal_spin_quat(MESH_VENUS, 10.0)[1] < 0.0,
        "Venus retrograde spin"
    );
    assert_eq!(sidereal_spin_quat(MESH_STARMAN, 42.0), [0.0, 0.0, 0.0, 1.0]);

    let far_inst = CelestialInstance {
        id: ID_SATURN,
        mesh_id: MESH_SATURN,
        design_did: DID_SATURN,
        frame_id: FRAME_SATURN,
        usri: USRI_SATURN,
        translation: [1.3e12, 0.0, 0.0],
        scale: 58_232_000.0,
        radius_m: 58_232_000.0,
        world: WorldPos64::new(1.3e12, 0.0, 0.0),
    };
    let far_p = horizon_gpu_placement_with_spin(
        &far_inst,
        EARTH_SOLAR_ORBIT_ALTITUDE_M,
        ScaleRegime::HeliocentricIcrf,
        10.0,
    );
    assert!((far_p.scale[0] - 2_025.0).abs() < 1e-6);

    let close_inst = CelestialInstance {
        translation: [58_232_000.0 * 3.0, 0.0, 0.0],
        ..far_inst
    };
    let close_p = horizon_gpu_placement_with_spin(
        &close_inst,
        EARTH_SOLAR_ORBIT_ALTITUDE_M,
        ScaleRegime::HeliocentricIcrf,
        10.0,
    );
    assert!(close_p.scale[0] > 7_500.0 && close_p.scale[0] <= 9_300.0);
}

#[test]
fn recommended_camera_near_far_maintains_depth_ratio_and_covers_earth_moon_500m_km() {
    assert_eq!(recommended_camera_near_far_m(0.0), (0.05, 35_000.0));
    assert_eq!(recommended_camera_near_far_m(1_500.0), (0.05, 35_000.0));
    assert_eq!(recommended_camera_near_far_m(10_000.0), (2.0, 250_000.0));
    assert_eq!(
        recommended_camera_near_far_m(250_000.0),
        (120.0, 250_000_000.0)
    );
    assert_eq!(
        recommended_camera_near_far_m(250_001.0),
        (250.0, 500_000_000.0)
    );
    assert_eq!(
        recommended_camera_near_far_m(EARTH_SOLAR_ORBIT_ALTITUDE_M),
        (250.0, 500_000_000.0)
    );

    // Verify strict monotonicity and `far / near <= 2.5e6` across all intermediate altitudes:
    let mut prev_near = 0.0_f32;
    let mut prev_far = 0.0_f32;
    for alt in [
        0.0,
        500.0,
        1_500.0,
        2_500.0,
        5_000.0,
        8_500.0,
        10_000.0,
        15_000.0,
        35_000.0,
        80_000.0,
        160_000.0,
        250_000.0,
        300_000.0,
        12_500_000.0,
    ] {
        let (near, far) = recommended_camera_near_far_m(alt);
        assert!(
            near >= prev_near,
            "near plane decreased at {alt}: {near} < {prev_near}"
        );
        assert!(
            far >= prev_far,
            "far plane decreased at {alt}: {far} < {prev_far}"
        );
        let ratio = (far as f64) / (near as f64);
        assert!(
            ratio <= 2.5e6,
            "depth ratio far/near = {ratio:.1} exceeds 2.5e6 at altitude {alt} m"
        );
        prev_near = near;
        prev_far = far;
    }
    // True metric Earth radius (6,371 km) + Moon orbit (384,400 km) fits inside 500,000 km:
    assert!(500_000_000.0_f64 > MOON_MEAN_M + 6_371_010.0 * 2.0);
}

#[test]
fn cold_boot_wgs84_globe_synthesizes_finite_closed_mesh() {
    let globe = synthesize_cold_boot_globe_mesh(16, 32, 1.0, 1.0 / 298.257_223_563);
    assert_eq!(globe.positions.len(), 17 * 33);
    assert_eq!(globe.normals.len(), globe.positions.len());
    assert_eq!(globe.uvs.len(), globe.positions.len());
    assert_eq!(globe.indices.len(), 16 * 32 * 6);
    assert!(globe
        .positions
        .iter()
        .all(|p| p.iter().all(|c| c.is_finite())));
    assert!(globe.normals.iter().all(|n| {
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        (len - 1.0).abs() < 1e-4
    }));
}
