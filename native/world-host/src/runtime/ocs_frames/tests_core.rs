// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Core unit tests for OCS colocated infosphere, geodetic transforms, and ENU floating origin.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::colocated::*;
use super::origin::*;
use crate::runtime::catalog::{ColocatedLayer, Place};
use vibe::cosmic::usri::RealmClass;

fn public_place() -> Place {
    Place {
        id: "canberra-public-reference".into(),
        title: "Southern Tablelands".into(),
        crs: "EPSG:4326".into(),
        bbox_wsen: [149.06, -35.30, 149.08, -35.28],
        elevation_m: [541.0, 677.0],
        gis_terrain_id: "canberra-reference-terrain".into(),
        authored_ground_id: "habitat-terrain".into(),
        usri: "urn:omni:v1:physical:observable:standard:earth:wgs84".into(),
        realm_class: "physical".into(),
        colocated: vec![ColocatedLayer {
            id: "canberra-public-infosphere".into(),
            label: "infosphere".into(),
            realm_class: "noosphere".into(),
            usri: "urn:omni:v1:noosphere:webizen:public:world/canberra-public-reference".into(),
            grounding: "EmpiricallyAnchored".into(),
            anchor_iri: "https://webizen.au/world/canberra-public-reference".into(),
        }],
        base: Vec::new(),
        enhancement: Vec::new(),
    }
}

#[test]
fn colocated_stack_is_physical_earth_plus_noosphere() {
    let place = public_place();
    let stack = colocated_stack(&place).expect("public place");
    assert_eq!(stack.layers.len(), 2);
    assert!(stack.layers[0].is_physical_base);
    assert!(!stack.layers[1].is_physical_base);
    assert_eq!(
        physical_usri(&place),
        Some("urn:omni:v1:physical:observable:standard:earth:wgs84")
    );
    assert_eq!(realm_class("noosphere"), Some(RealmClass::Noosphere));
    assert_eq!(realm_class("cyber"), None);
}

#[test]
fn infosphere_rejects_cyber_realm_and_keeps_public_iris() {
    let mut place = public_place();
    place.colocated[0].realm_class = "cyber".into();
    assert!(colocated_stack(&place).is_err());
    place.colocated[0].realm_class = "noosphere".into();
    place.colocated[0].usri = "urn:omni:v1:cyber:example".into();
    assert!(colocated_stack(&place).is_err());
    let valid_place = public_place();
    let layer = infosphere_layer(&valid_place).expect("noosphere layer");
    assert_eq!(
        layer.anchor_iri,
        "https://webizen.au/world/canberra-public-reference"
    );
}

#[test]
fn floating_origin_eliminates_f32_jitter_at_one_au() {
    // Earth at ~1 AU (~1.496e11 m) from the Sun in ICRF; two objects 0.05 m apart.
    let camera = WorldPos64::new(
        88_500_030_005.589_98,
        108_798_923_991.076_6,
        47_161_666_865.260_02,
    );
    let leaf = WorldPos64::new(camera.x + 0.05, camera.y + 1.25, camera.z - 0.75);
    let origin = FloatingOrigin::new(camera, ScaleRegime::HeliocentricIcrf);
    let rel = rebase_to_camera_f32(leaf, &origin);
    // At 1 AU (~10^11 m), f64 ULP is ~15 micrometres vs ~8.2 km in naive f32.
    assert!((rel[0] - 0.05_f32).abs() < 1e-4);
    assert!((rel[1] - 1.25_f32).abs() < 1e-4);
    assert!((rel[2] + 0.75_f32).abs() < 1e-4);
}

#[test]
fn wgs84_geodetic_ecef_and_enu_roundtrip() {
    let eq = geodetic_to_ecef_m(0.0, 0.0, 0.0);
    assert!((eq.x - WGS84_A_M).abs() < 1e-6);
    assert!(eq.y.abs() < 1e-6);
    assert!(eq.z.abs() < 1e-6);

    let pole = geodetic_to_ecef_m(90.0, 0.0, 0.0);
    let wgs84_b = WGS84_A_M * (1.0 - WGS84_F);
    assert!(pole.x.abs() < 1e-6);
    assert!((pole.z - wgs84_b).abs() < 1e-6);

    // Unified Cotter Reserve local ENU -> ECEF -> ENU round-trip
    let local = [125.5, -240.25, 37.8];
    let ecef = enu_to_ecef(
        local,
        COTTER_DATUM_LAT_DEG,
        COTTER_DATUM_LON_DEG,
        COTTER_DATUM_ELEV_AHD_M,
    );
    let back = ecef_to_enu(
        ecef,
        COTTER_DATUM_LAT_DEG,
        COTTER_DATUM_LON_DEG,
        COTTER_DATUM_ELEV_AHD_M,
    );
    assert!((back[0] - local[0]).abs() < 1e-6);
    assert!((back[1] - local[1]).abs() < 1e-6);
    assert!((back[2] - local[2]).abs() < 1e-6);
}

#[test]
fn scale_regime_transitions_and_hysteresis() {
    assert_eq!(select_regime_for_altitude_m(1.0), ScaleRegime::LocalEnu);
    assert_eq!(select_regime_for_altitude_m(600.0), ScaleRegime::LocalEnu);
    assert_eq!(
        select_regime_for_altitude_m(6_371_000.0),
        ScaleRegime::PlanetaryWgs84
    );
    assert_eq!(
        select_regime_for_altitude_m(1.496e11),
        ScaleRegime::HeliocentricIcrf
    );
    assert_eq!(
        select_regime_for_altitude_m(2.0e12),
        ScaleRegime::HeliocentricIcrf
    );
    assert_eq!(
        select_regime_for_altitude_m(2.0e16),
        ScaleRegime::GalacticCosmos
    );

    // Hysteresis prevents chatter around 10 km seam (8.5 km .. 11.5 km)
    assert_eq!(
        select_regime_with_hysteresis(ScaleRegime::LocalEnu, 10_500.0),
        ScaleRegime::LocalEnu
    );
    assert_eq!(
        select_regime_with_hysteresis(ScaleRegime::LocalEnu, 12_000.0),
        ScaleRegime::PlanetaryWgs84
    );
    assert_eq!(
        select_regime_with_hysteresis(ScaleRegime::PlanetaryWgs84, 9_500.0),
        ScaleRegime::PlanetaryWgs84
    );
    assert_eq!(
        select_regime_with_hysteresis(ScaleRegime::PlanetaryWgs84, 8_000.0),
        ScaleRegime::LocalEnu
    );
}

#[test]
fn enu_floating_origin_sub_millimeter_precision_across_10km_drive() {
    let mut origin = FloatingOrigin::for_enu([0.0, 0.0], 500.0);
    let mut rebase_count = 0usize;
    let mut total_delta = [0.0_f64; 2];

    // Drive 10 km along a diagonal corridor (8 km east, 6 km north) in 25 m steps.
    let steps = 400;
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        let pos = [t * 8_000.0 + 0.123_456, t * 6_000.0 - 0.654_321];
        let y = 540.0 + 180.0 * (t * std::f64::consts::PI).sin();

        if let Some(delta) = origin.maybe_rebase(pos) {
            rebase_count += 1;
            total_delta[0] += delta[0];
            total_delta[1] += delta[1];
        }

        let local = origin.world_to_local_f32(pos, y);
        // Local horizontal coordinates stay strictly within the rebase radius.
        let local_dist = (local[0] as f64).hypot(local[2] as f64);
        assert!(
            local_dist < origin.rebase_threshold_m + 1e-3,
            "step {i}: local distance {local_dist} exceeded threshold"
        );

        // Round-trip error remains strictly sub-millimeter (< 1e-3 m, actually < 1e-4 m).
        let back = origin.local_to_world_f64(local);
        assert!(
            (back[0] - pos[0]).abs() < 1e-4,
            "step {i}: X round-trip error {}",
            (back[0] - pos[0]).abs()
        );
        assert!(
            (back[1] - y).abs() < 1e-4,
            "step {i}: Y round-trip error {}",
            (back[1] - y).abs()
        );
        assert!(
            (back[2] - pos[1]).abs() < 1e-4,
            "step {i}: Z round-trip error {}",
            (back[2] - pos[1]).abs()
        );

        // Relative separation between two nearby objects (5 cm apart) stays < 0.1 mm.
        let neighbor = [pos[0] + 0.05, pos[1] - 0.03];
        let local_neighbor = origin.world_to_local_f32(neighbor, y + 0.02);
        assert!(((local_neighbor[0] - local[0]) as f64 - 0.05).abs() < 1e-4);
        assert!(((local_neighbor[1] - local[1]) as f64 - 0.02).abs() < 1e-4);
        assert!(((local_neighbor[2] - local[2]) as f64 + 0.03).abs() < 1e-4);
    }

    // 10,000 m / 500 m = 20 rebases across the 10 km drive.
    assert!(rebase_count >= 19, "expected ~20 rebases, got {rebase_count}");
    assert!((origin.anchor_enu[0] - total_delta[0]).abs() < 1e-9);
    assert!((origin.anchor_enu[1] - total_delta[1]).abs() < 1e-9);
}

#[test]
fn enu_floating_origin_threshold_and_non_finite_guard() {
    let mut origin = FloatingOrigin::for_enu([100.0, -200.0], 250.0);
    // Inside threshold: no rebase.
    assert_eq!(origin.maybe_rebase([200.0, -100.0]), None);
    assert_eq!(origin.anchor_enu, [100.0, -200.0]);

    // Non-finite inputs are ignored without mutating anchor.
    assert_eq!(origin.maybe_rebase([f64::NAN, 0.0]), None);
    assert_eq!(origin.maybe_rebase([0.0, f64::INFINITY]), None);
    assert_eq!(origin.anchor_enu, [100.0, -200.0]);

    // Reaching >= 250 m triggers rebase and returns exact shift delta.
    let delta = origin
        .maybe_rebase([350.0, -200.0])
        .expect("should rebase at exact threshold");
    assert!((delta[0] - 250.0).abs() < 1e-12);
    assert!(delta[1].abs() < 1e-12);
    assert_eq!(origin.anchor_enu, [350.0, -200.0]);
    assert_eq!(origin.world_to_local_f32([350.0, -200.0], 12.5), [0.0, 12.5, 0.0]);
}

#[test]
fn enu_floating_origin_roundtrip_large_negative_coordinates() {
    let mut origin = FloatingOrigin::for_enu([0.0, 0.0], 500.0);
    let pos = [-12_345.678_9, -9_876.543_2];
    let y = 612.345;
    let delta = origin.maybe_rebase(pos).expect("rebase to negative ENU");
    assert_eq!(delta, pos);
    let local = origin.world_to_local_f32([pos[0] + 123.456, pos[1] - 234.567], y);
    let back = origin.local_to_world_f64(local);
    assert!((back[0] - (pos[0] + 123.456)).abs() < 1e-4);
    assert!((back[1] - y).abs() < 1e-4);
    assert!((back[2] - (pos[1] - 234.567)).abs() < 1e-4);
}

fn parse_yaml_origin_array(src: &str, key: &str) -> [f64; 3] {
    for line in src.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix(key) {
            let inner = rest
                .trim()
                .trim_end_matches(',')
                .trim()
                .trim_start_matches('[')
                .trim_end_matches(']');
            let parts: Vec<f64> = inner
                .split(',')
                .map(|s| s.trim().parse::<f64>().expect("finite origin component"))
                .collect();
            assert_eq!(parts.len(), 3, "expected 3 values for {key}");
            return [parts[0], parts[1], parts[2]];
        }
    }
    panic!("missing key {key}");
}

#[test]
fn cotter_manifests_have_zero_datum_drift() {
    let datum_yaml = include_str!("../../../../../data/ewm/cartridges/cotter-datum.q42.yaml");
    let cartridge_yaml =
        include_str!("../../../../../data/ewm/cartridges/cotter-field-study.cartridge.q42.yaml");
    let realm_sources = [
        ("cotter-community-grounds", include_str!("../../../../../site/realms/cotter-community-grounds.vibe")),
        ("field-studio-camp", include_str!("../../../../../site/realms/field-studio-camp.vibe")),
        ("heliosphere-tour", include_str!("../../../../../site/realms/heliosphere-tour.vibe")),
        ("public-field-atlas", include_str!("../../../../../site/realms/public-field-atlas.vibe")),
    ];

    let expected = [
        COTTER_DATUM_LAT_DEG,
        COTTER_DATUM_LON_DEG,
        COTTER_DATUM_ELEV_AHD_M,
    ];
    let datum_origin = parse_yaml_origin_array(datum_yaml, "origin_wgs84:");
    let cart_origin = parse_yaml_origin_array(cartridge_yaml, "origin_wgs84:");
    assert!(cartridge_yaml.contains("/data/ewm/cartridges/cotter-datum.q42.yaml"));

    let tree = super::tree::OcsFrameTree::default_webizen_cosmos();
    let tree_origin = tree
        .get("canberra-public-reference")
        .and_then(|n| n.geodetic_deg)
        .expect("canberra-public-reference node must carry unified geodetic anchor");

    for (label, origin) in [
        ("cotter-datum.q42.yaml", datum_origin),
        ("cotter-field-study.cartridge.q42.yaml", cart_origin),
        ("OcsFrameTree::canberra-public-reference", tree_origin),
    ] {
        let inv = geodesic_inverse(expected[0], expected[1], origin[0], origin[1]);
        assert!(inv.distance_m.abs() < 1e-6, "{label} horiz drift = {} m", inv.distance_m);
        assert!((origin[2] - expected[2]).abs() < 1e-6, "{label} vert drift = {} m", origin[2] - expected[2]);
    }
    for (name, src) in realm_sources {
        assert!(src.contains("/data/ewm/cartridges/cotter-datum.q42.yaml"), "{name} missing datum_ref");
        let ro = parse_yaml_origin_array(src, "origin_wgs84:");
        let inv = geodesic_inverse(expected[0], expected[1], ro[0], ro[1]);
        assert!(inv.distance_m.abs() < 1e-6, "{name} horiz drift = {} m", inv.distance_m);
        assert!((ro[2] - expected[2]).abs() < 1e-6, "{name} vert drift = {} m", ro[2] - expected[2]);
    }
}

#[test]
fn karney_geodesic_and_icrf_galactic_roundtrips() {
    let anchor = cotter_datum_anchor();
    assert_eq!(anchor.srid, COTTER_DATUM_SRID_EPSG);
    assert_eq!(anchor.vertical_datum, COTTER_DATUM_VERTICAL_EPSG);
    assert!(ausgeoid2020_undulation_m(COTTER_DATUM_LAT_DEG, COTTER_DATUM_LON_DEG).is_finite());

    let east50k = geodesic_direct(COTTER_DATUM_LAT_DEG, COTTER_DATUM_LON_DEG, 90.0, 50_000.0);
    let back = geodesic_inverse(
        COTTER_DATUM_LAT_DEG,
        COTTER_DATUM_LON_DEG,
        east50k.lat_deg,
        east50k.lon_deg,
    );
    assert!((back.distance_m - 50_000.0).abs() < 1e-2);

    let ecef = anchor.anchor_ecef_m();
    let earth_icrf = [88_500_030_005.59, 108_798_923_991.08, 47_161_666_865.26];
    let sun_gal = [2.5e20, 0.0, 0.0];
    let unix_t = 1_794_787_200.0;
    let icrf = ecef_to_heliocentric_icrf_m(ecef, unix_t, earth_icrf);
    let ecef_back = heliocentric_icrf_to_ecef_m(icrf, unix_t, earth_icrf);
    assert!((ecef_back.x - ecef.x).abs() < 1e-3);
    assert!((ecef_back.y - ecef.y).abs() < 1e-3);
    assert!((ecef_back.z - ecef.z).abs() < 1e-3);

    let pose = OcsGalacticPose64::from_ecef(ecef, unix_t, earth_icrf, sun_gal);
    let ecef_gal_back = pose.to_ecef();
    assert!((ecef_gal_back.x - ecef.x).abs() < 1e-3);
    assert!((ecef_gal_back.y - ecef.y).abs() < 1e-3);
    assert!((ecef_gal_back.z - ecef.z).abs() < 1e-3);

    #[cfg(feature = "qualia-runtime")]
    {
        let (cx, cy, cz) = core_geodetic::lat_lon_alt_to_ecef(
            COTTER_DATUM_LAT_DEG,
            COTTER_DATUM_LON_DEG,
            anchor.ellipsoidal_height_m(),
        );
        assert!((cx - ecef.x).abs() < 1e-6);
        assert!((cy - ecef.y).abs() < 1e-6);
        assert!((cz - ecef.z).abs() < 1e-6);
    }
}

