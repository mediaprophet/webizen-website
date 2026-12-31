// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for 14+ Solar System catalog, true-scale `R = 6,371,010 m` planetary CDLOD,
//! Rayleigh/Mie limb scattering, Reverse-Z Infinite `Depth32Float`, and J2000 ephemeris sanity.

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
fn earth_limb_geometry_at_38_2_km_matches_167_48_deg() {
    let limb = compute_earth_limb_geometry(EARTH_MEAN_RADIUS_M, 38_200.0);
    assert!((limb.radius_m - 6_371_010.0).abs() < 1.0e-6);
    assert!((limb.center_distance_m - 6_409_210.0).abs() < 1.0e-6);
    assert!(
        (limb.horizon_distance_m - 698_716.25).abs() < 1.0,
        "horizon distance {} m",
        limb.horizon_distance_m
    );
    assert!(
        (limb.horizon_dip_deg - 6.2587).abs() < 0.01,
        "horizon dip {} deg",
        limb.horizon_dip_deg
    );
    assert!(
        (limb.angular_diameter_deg - 167.4826).abs() < 0.01,
        "Earth angular diameter at 38.2 km must be 167.48 deg, got {}",
        limb.angular_diameter_deg
    );
    assert!((limb.angular_diameter_deg + 2.0 * limb.horizon_dip_deg - 180.0).abs() < 1.0e-9);
}

#[test]
fn continuous_cdlod_transition_across_10km_38km_400km_and_lunar_distance() {
    let alts = [0.0, 10_000.0, 38_200.0, 400_000.0, 384_400_000.0];
    let mut prev_level = u8::MAX;
    for alt in alts {
        let level = select_cdlod_level(alt);
        assert!(
            level <= prev_level,
            "CDLOD level increased unexpectedly at {alt} m: {level} > {prev_level}"
        );
        prev_level = level;
        let cam = [0.0, EARTH_MEAN_RADIUS_M + alt, 0.0];
        let patches = select_visible_cdlod_patches(
            cam,
            EARTH_MEAN_RADIUS_M,
            900.0,
            54.0_f64.to_radians(),
            2.0,
            level.min(6),
        );
        assert!(!patches.is_empty(), "empty CDLOD patch set at {alt} m");
    }
    let close_patches = select_visible_cdlod_patches(
        [0.0, EARTH_MEAN_RADIUS_M + 38_200.0, 0.0],
        EARTH_MEAN_RADIUS_M,
        900.0,
        54.0_f64.to_radians(),
        4.0,
        4,
    );
    let has_backface_south_pole = close_patches
        .iter()
        .any(|p| p.face == CubeFace::NegY && p.level > 0);
    assert!(
        !has_backface_south_pole,
        "opposite pole should be horizon-culled at 38.2 km"
    );
}

#[test]
fn cubed_sphere_globe_and_patches_have_zero_polar_pinch() {
    let globe = synthesize_cubed_sphere_globe_mesh(8, EARTH_MEAN_RADIUS_M as f32, 1.0 / 298.257_223_563);
    assert_eq!(globe.positions.len(), 6 * 9 * 9);
    assert_eq!(globe.indices.len(), 6 * 8 * 8 * 6);
    assert!(globe.positions.iter().all(|p| p.iter().all(|c| c.is_finite())));
    for n in &globe.normals {
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        assert!((len - 1.0).abs() < 1.0e-4);
    }
    // Check zero degenerate triangles on the north pole face (PosY)
    let pole_patch = synthesize_cubed_sphere_patch_mesh(
        CdlodPatchKey { face: CubeFace::PosY, level: 0, x: 0, y: 0 },
        8,
        EARTH_MEAN_RADIUS_M,
        1.0 / 298.257_223_563,
    );
    for tri in pole_patch.indices.chunks_exact(3) {
        let a = pole_patch.positions[tri[0] as usize];
        let b = pole_patch.positions[tri[1] as usize];
        let c = pole_patch.positions[tri[2] as usize];
        let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let cross = [
            ab[1] * ac[2] - ab[2] * ac[1],
            ab[2] * ac[0] - ab[0] * ac[2],
            ab[0] * ac[1] - ab[1] * ac[0],
        ];
        let area2 = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
        assert!(area2 > 1.0e9, "degenerate polar triangle area2={area2}");
    }
}

#[test]
fn rayleigh_mie_atmosphere_limb_and_reverse_z_infinite_depth() {
    let params = earth_atmosphere_limb_params();
    assert!((params.planet_radius_m - EARTH_MEAN_RADIUS_M).abs() < 1.0);
    assert!(params.atmosphere_radius_m > EARTH_MEAN_RADIUS_M + 90_000.0);
    let limb_rgb = evaluate_atmosphere_limb_transmittance_rgb(38_200.0, 0.12, 0.5, &params);
    assert!(limb_rgb.iter().all(|c| c.is_finite() && *c >= 0.0));
    assert!(limb_rgb[2] > limb_rgb[0], "Rayleigh limb blue must exceed red: {limb_rgb:?}");
    assert_eq!(evaluate_atmosphere_limb_transmittance_rgb(f64::NAN, 0.2, 0.5, &params), [0.0; 3]);

    let m = reverse_z_infinite_perspective(54.0_f64.to_radians(), 16.0 / 9.0, 1.0);
    assert_eq!(m[2][2], 0.0);
    assert_eq!(m[2][3], -1.0);
    assert_eq!(m[3][2], 1.0);
    assert_eq!(reverse_z_depth_at_distance(1.0, 1.0), 1.0);
    let d10 = reverse_z_depth_at_distance(1.0, 10_000.0);
    let d38 = reverse_z_depth_at_distance(1.0, 38_200.0);
    let d400 = reverse_z_depth_at_distance(1.0, 400_000.0);
    let dmoon = reverse_z_depth_at_distance(1.0, 384_400_000.0);
    assert!(d10 > d38 && d38 > d400 && d400 > dmoon && dmoon > 0.0);
}

#[test]
fn composed_moon_and_starman_match_horizons_bands() {
    let tree = tree();
    let earth = composed_origin_world(&tree, catalog::FRAME_EARTH).unwrap();
    let moon = composed_origin_world(&tree, catalog::FRAME_MOON).unwrap();
    let starman = composed_origin_world(&tree, catalog::FRAME_STARMAN).unwrap();
    assert!((moon.distance(earth) - MOON_MEAN_M).abs() < MOON_BAND_M);
    assert!((0.99..=1.66).contains(&(starman.length() / AU_M)));
}

#[test]
fn celestial_catalog_contains_all_14_solar_system_bodies_as_enhancement() {
    assert_eq!(catalog::FIRST_PAINT_FOUR_TUPLE, 24);
    assert_eq!(bodies_for_regime(ScaleRegime::LocalEnu).len(), 0);
    assert_eq!(bodies_for_regime(ScaleRegime::PlanetaryWgs84).len(), 2);
    assert_eq!(bodies_for_regime(ScaleRegime::HeliocentricIcrf).len(), 16);
    for required in [
        catalog::ID_SUN, catalog::ID_MERCURY, catalog::ID_VENUS, catalog::ID_EARTH,
        catalog::ID_MOON, catalog::ID_MARS, catalog::ID_PHOBOS, catalog::ID_DEIMOS,
        catalog::ID_CERES, catalog::ID_JUPITER, catalog::ID_SATURN, catalog::ID_URANUS,
        catalog::ID_NEPTUNE, catalog::ID_PLUTO, catalog::ID_EARTH_ATMOSPHERE, catalog::ID_STARMAN,
    ] {
        assert!(CELESTIAL_ASSETS.iter().any(|a| a.instance_id == required), "missing {required}");
    }
    for spec in CELESTIAL_ASSETS {
        assert_eq!(spec.role, catalog::ROLE_ENHANCEMENT);
        assert!(is_celestial_or_space_enhancement_url(spec.url));
        assert!(spec.url.ends_with(".10d"));
        assert!(!is_woodland_first_paint_id(spec.mesh_id));
        assert_ne!(spec.design_did, catalog::PLAYABLE_CRAFT_DID);
        let asset = spec.to_scene_asset();
        assert_eq!(asset.sha256, catalog::resolved_celestial_sha256(spec));
    }
}

#[test]
fn true_scale_placement_eliminates_fake_24_175_km_shell() {
    let tree = tree();
    let (cam, regime) = instancing::camera_above_earth(&tree, 38_200.0);
    assert_eq!(regime, ScaleRegime::PlanetaryWgs84);
    let insts = instance_celestial_bodies(
        &tree,
        WorldPos64::new(cam.x, EARTH_MEAN_RADIUS_M + 38_200.0, cam.z),
        regime,
    );
    let earth = insts.iter().find(|i| i.id == catalog::ID_EARTH).unwrap();
    let p = placement::horizon_gpu_placement_with_spin(earth, 38_200.0, regime, 0.0);
    let dist = (p.translation[0].powi(2) + p.translation[1].powi(2) + p.translation[2].powi(2)).sqrt();
    assert!(
        (dist - 6_409_210.0).abs() < 1.0,
        "Earth must be placed at true center distance 6,409,210 m, got {dist} m"
    );
    assert!(
        (p.scale[0] - EARTH_MEAN_RADIUS_M).abs() < 1.0,
        "Earth scale must be true 6,371,010 m, got {}",
        p.scale[0]
    );
    let saturn_q0 = placement::sidereal_spin_quat(catalog::MESH_SATURN, 0.0);
    assert!(saturn_q0[0].abs() > 0.2);
    assert!(placement::sidereal_spin_quat(catalog::MESH_VENUS, 100.0)[1] < 0.0);
}

#[test]
fn recommended_camera_near_far_uses_reverse_z_infinite() {
    let (n0, f0) = recommended_camera_near_far_m(0.0);
    assert_eq!(n0, 0.05);
    assert!(f0.is_infinite());
    let mut prev = 0.0_f32;
    for alt in [0.0, 1_500.0, 10_000.0, 38_200.0, 400_000.0, 384_400_000.0] {
        let (n, f) = recommended_camera_near_far_m(alt);
        assert!(n >= prev && n.is_finite());
        assert!(f.is_infinite());
        prev = n;
    }
}

#[test]
fn no_banned_brand_or_vocabulary_tokens_in_catalog() {
    let mut blob = String::new();
    for spec in CELESTIAL_ASSETS {
        blob.push_str(spec.instance_id);
        blob.push_str(spec.mesh_id);
        blob.push_str(spec.design_did);
        blob.push_str(spec.frame_id);
        blob.push_str(spec.usri);
        blob.push_str(spec.url);
    }
    blob.push_str(catalog::PLAYABLE_CRAFT_DID);
    let lower = blob.to_ascii_lowercase();
    for banned in ["tesla", "spacex", "elon", "roadster-tesla"] {
        assert!(!lower.contains(banned), "banned token {banned} in {lower}");
    }
    assert!(is_celestial_mesh_id(catalog::MESH_EARTH));
    assert!(!is_celestial_mesh_id("car-passat-b7--red"));
}
