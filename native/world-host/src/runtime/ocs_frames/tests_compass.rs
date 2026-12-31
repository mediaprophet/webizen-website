// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for OCS frame tree, Q42 merge, cosmic compass, and HEALPix/atmospheric layers.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::colocated::*;
use super::compass::*;
use super::origin::*;
use super::tree::*;
use std::collections::BTreeMap;
use vibe::cosmic::cb_usri::HierarchyLevel;

#[test]
fn default_webizen_cosmos_tree_spans_all_four_regimes() {
    let tree = OcsFrameTree::default_webizen_cosmos();
    assert_eq!(tree.nodes_in_regime(ScaleRegime::GalacticCosmos).len(), 1);
    assert_eq!(tree.nodes_in_regime(ScaleRegime::HeliocentricIcrf).len(), 5);
    assert_eq!(tree.nodes_in_regime(ScaleRegime::PlanetaryWgs84).len(), 4);
    assert_eq!(tree.nodes_in_regime(ScaleRegime::LocalEnu).len(), 1);
    let chain = tree.ancestors("canberra-public-reference");
    assert_eq!(chain.len(), 5);
    assert_eq!(chain[0].id, "canberra-public-reference");
    assert_eq!(chain[1].id, "did:q42:bioregion:snowy-mountains-alpine");
    assert_eq!(chain[2].id, "did:q42:cosmos:earth");
    assert_eq!(chain[3].id, "did:q42:cosmos:sun");
    assert_eq!(chain[4].id, "did:q42:cosmos:milky-way");
    let starman = tree
        .get("did:q42:cosmos:orbital-roadster-exhibit")
        .expect("SPACE-04 Starman node");
    assert_eq!(starman.parent_id.as_deref(), Some("did:q42:cosmos:sun"));
    assert_eq!(
        starman.usri,
        "urn:omni:v1:physical:observable:standard:sol:orbital-roadster-exhibit"
    );
    let earth = tree.get("did:q42:cosmos:earth").expect("earth");
    assert!((earth.origin_world.x - 88_500_030_005.589_98).abs() < 1e-6);
    let moon = tree.get("did:q42:cosmos:moon").expect("moon");
    assert!((moon.origin_world.x - 241_295_645.756_724_5).abs() < 1e-6);
    assert!((starman.origin_world.x - 198_522_702_615.152_5).abs() < 1e-4);
}

#[test]
fn merge_from_quin_index_updates_and_inserts_nodes() {
    let mut tree = OcsFrameTree::default_webizen_cosmos();
    let mut idx: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    let rdf_type = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>";
    let rdfs_label = "<http://www.w3.org/2000/01/rdf-schema#label>";
    let ocs_node = "<https://webizen.au/ontology/ocs#OcsFrameNode>";
    let ocs = "https://webizen.au/ontology/ocs#";

    // Insert a new Jupiter node using Turtle <...> and ^^<xsd:double> encoding
    let jupiter = "<did:q42:cosmos:jupiter>";
    idx.insert((jupiter.into(), rdf_type.into()), vec![ocs_node.into()]);
    idx.insert((jupiter.into(), rdfs_label.into()), vec!["\"Jupiter (JPL 599)\"".into()]);
    idx.insert((jupiter.into(), format!("<{ocs}scaleRegime>")), vec!["\"HeliocentricIcrf\"".into()]);
    idx.insert(
        (jupiter.into(), format!("<{ocs}usri>")),
        vec!["\"urn:omni:v1:physical:observable:standard:jupiter:icrf\"".into()],
    );
    idx.insert(
        (jupiter.into(), format!("<{ocs}parentFrame>")),
        vec!["<did:q42:cosmos:sun>".into()],
    );
    idx.insert(
        (jupiter.into(), format!("<{ocs}icrfX_m>")),
        vec!["\"-500000000000.0\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
    );
    idx.insert(
        (jupiter.into(), format!("<{ocs}icrfY_m>")),
        vec!["\"600000000000.0\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
    );
    idx.insert(
        (jupiter.into(), format!("<{ocs}icrfZ_m>")),
        vec!["\"10000000000.0\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
    );
    idx.insert(
        (jupiter.into(), format!("<{ocs}radiusM>")),
        vec!["\"69911000.0\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
    );

    let qi = crate::runtime::knowledge::QuinIndex {
        index: idx,
        rows: 9,
    };
    let merged = tree.merge_from_quin_index(&qi);
    assert_eq!(merged, 1);
    let jup = tree.get("did:q42:cosmos:jupiter").expect("Jupiter inserted");
    assert_eq!(jup.regime, ScaleRegime::HeliocentricIcrf);
    assert_eq!(jup.parent_id.as_deref(), Some("did:q42:cosmos:sun"));
    assert!((jup.origin_world.x + 500_000_000_000.0).abs() < 1e-3);
    assert!((jup.radius_m - 69_911_000.0).abs() < 1e-3);
}

#[test]
fn ocs_hierarchy_levels_map_canonically() {
    assert_eq!(ocs_hierarchy_level(ScaleRegime::LocalEnu), HierarchyLevel::L6);
    assert_eq!(ocs_hierarchy_level(ScaleRegime::PlanetaryWgs84), HierarchyLevel::L5);
    assert_eq!(ocs_hierarchy_level(ScaleRegime::HeliocentricIcrf), HierarchyLevel::L7);
    assert_eq!(ocs_hierarchy_level(ScaleRegime::GalacticCosmos), HierarchyLevel::L9);
    assert_eq!(ocs_hierarchy_label(ScaleRegime::LocalEnu), "OCS L6");
    assert_eq!(ocs_hierarchy_label(ScaleRegime::PlanetaryWgs84), "OCS L5");
    assert_eq!(ocs_hierarchy_label(ScaleRegime::HeliocentricIcrf), "OCS L7");
    assert_eq!(ocs_hierarchy_label(ScaleRegime::GalacticCosmos), "OCS L9");
}

#[test]
fn camera_icrf_unit_vec_origin_pitch_and_so3_roundtrip() {
    let origin = camera_icrf_unit_vec(0.0, 0.0);
    assert!((origin[0] - 1.0).abs() < 1e-12);
    assert!(origin[1].abs() < 1e-12);
    assert!(origin[2].abs() < 1e-12);
    let (ra0, dec0) = icrf_unit_to_ra_dec_deg(origin);
    assert_eq!(format_icrf_ra_dec(ra0, dec0), "RA 00h00m · Dec +00.0°");

    // Pitching up (pitch < 0) increases Declination toward +90°
    let north_up = camera_icrf_unit_vec(0.0, -1.1);
    let (_, dec_up) = icrf_unit_to_ra_dec_deg(north_up);
    assert!(dec_up > 60.0);

    // Pitching down (pitch > 0) looks into the Southern sky (Dec < 0°, e.g. Crux -63°)
    let south_down = camera_icrf_unit_vec(std::f32::consts::PI, 1.101287);
    let (ra_south, dec_south) = icrf_unit_to_ra_dec_deg(south_down);
    assert!((ra_south - 180.0).abs() < 1e-3);
    assert!((dec_south + 63.1).abs() < 0.1);

    // Exact SO(3) round-trip for Acrux
    let acrux = ra_dec_deg_to_icrf_unit(186.649665, -63.099092);
    let back = scene_vec_to_icrf_vec(icrf_vec_to_scene_vec(acrux));
    for i in 0..3 {
        assert!((acrux[i] - back[i]).abs() < 1e-12);
    }
    let (ra_a, dec_a) = icrf_unit_to_ra_dec_deg(acrux);
    assert!((ra_a - 186.649665).abs() < 1e-6);
    assert!((dec_a + 63.099092).abs() < 1e-6);
    assert_eq!(format_icrf_ra_dec(ra_a, dec_a), "RA 12h27m · Dec -63.1°");
}

#[test]
fn galactic_j2000_matrix_maps_sgr_a_and_ngp_accurately() {
    let ngp = ra_dec_deg_to_icrf_unit(192.85948, 27.12825);
    let (_, b_ngp) = icrf_unit_to_galactic_deg(ngp);
    assert!((b_ngp - 90.0).abs() < 1e-3, "NGP b={b_ngp}");

    let sgr_a = ra_dec_deg_to_icrf_unit(266.4168, -29.0078);
    let (l_sgr, b_sgr) = icrf_unit_to_galactic_deg(sgr_a);
    assert!(l_sgr > 359.8 || l_sgr < 0.2, "Sgr A* l={l_sgr}");
    assert!(b_sgr.abs() < 0.15, "Sgr A* b={b_sgr}");
    let formatted = format_galactic_coords(96.4, -60.2);
    assert_eq!(formatted, "Gal l 096.4° · b -60.2°");
}

#[test]
fn healpix_and_planetary_atmospheric_layers_match_ocs_v220() {
    let acrux = ra_dec_deg_to_icrf_unit(186.649665, -63.099092);
    let pix = icrf_healpix_sector(acrux);
    assert!(pix < 12 * 64 * 64);
    assert_eq!(pix, icrf_healpix_sector(acrux));

    assert_eq!(planetary_atmospheric_layer_label(25_000.0), "Stratosphere");
    assert_eq!(planetary_atmospheric_layer_label(65_000.0), "Mesosphere");
    assert_eq!(planetary_atmospheric_layer_label(400_000.0), "Thermosphere");
    assert_eq!(planetary_atmospheric_layer_label(1_200_000.0), "Exosphere");

    let (h_p, z_p) = format_cosmic_compass(ScaleRegime::PlanetaryWgs84, 0.0, 0.0, 400_000.0);
    assert!(h_p.starts_with("RA "));
    assert!(z_p.starts_with("OCS L5 · HPX #"));
    assert!(z_p.ends_with(" · Thermosphere"));

    let (h_h, z_h) = format_cosmic_compass(ScaleRegime::HeliocentricIcrf, 0.0, 0.0, 12_500_000.0);
    assert!(h_h.starts_with("RA "));
    assert!(z_h.starts_with("OCS L7 · HPX #"));
    assert!(z_h.ends_with(" · Sol Sector"));

    let (h_g, z_g) = format_cosmic_compass(ScaleRegime::GalacticCosmos, 0.0, 0.0, 2.0e16);
    assert!(h_g.starts_with("Gal l "));
    assert!(z_g.starts_with("OCS L9 · HPX #"));
    assert!(z_g.ends_with(" · Galactic"));
}

#[test]
fn cosmos_taxi_and_orbital_q42_volumes_admit_into_poet_snapshot_and_merge_tree() {
    use crate::runtime::knowledge::{self, QuinIndex, REL};
    use qualia_core_db::vibe_host::PoetSnapshot;
    use std::path::PathBuf;

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");

    // 1. cosmos-catalog.q42 -> PoetSnapshot + OcsFrameTree merge
    let cosmos_raw = std::fs::read(root.join("data/ewm/cosmos-catalog.q42")).expect("cosmos-catalog.q42");
    let mut cosmos_host = PoetSnapshot::live();
    let cosmos_quins = knowledge::admit(&mut cosmos_host, &cosmos_raw, "/data/ewm/cosmos-catalog.q42", "cosmos")
        .expect("admit cosmos-catalog.q42");
    assert!(cosmos_quins > 20);
    let cosmos_idx = QuinIndex::from_host(&cosmos_host).expect("cosmos QuinIndex");
    let mut tree = OcsFrameTree::default_webizen_cosmos();
    tree.merge_from_quin_index(&cosmos_idx);
    for (did, expected_usri) in [
        ("did:q42:cosmos:sun", "urn:omni:v1:physical:observable:standard:sun:icrf"),
        ("did:q42:cosmos:earth", "urn:omni:v1:physical:observable:standard:earth:wgs84"),
        ("did:q42:cosmos:moon", "urn:omni:v1:physical:observable:standard:moon:icrf"),
        ("did:q42:cosmos:mars", "urn:omni:v1:physical:observable:standard:mars:icrf"),
        ("did:q42:cosmos:orbital-roadster-exhibit", "urn:omni:v1:physical:observable:standard:sol:orbital-roadster-exhibit"),
    ] {
        let node = tree.get(did).unwrap_or_else(|| panic!("missing {did} in merged OcsFrameTree"));
        assert_eq!(node.usri, expected_usri);
    }

    // 2. taxi-park.q42 -> EnhancementFragment sidecar without firstPaint mutation
    let taxi_raw = std::fs::read(root.join("data/ewm/space-camp/taxi-park.q42")).expect("taxi-park.q42");
    let mut taxi_host = PoetSnapshot::live();
    let taxi_quins = knowledge::admit(&mut taxi_host, &taxi_raw, "/data/ewm/space-camp/taxi-park.q42", "taxi-park")
        .expect("admit taxi-park.q42");
    assert!(taxi_quins > 20);
    let taxi_idx = QuinIndex::from_host(&taxi_host).expect("taxi QuinIndex");
    assert!(
        taxi_idx.index.iter().any(|((_, p), vals)| p == &format!("{REL}kind") && vals.iter().any(|v| v == "https://webizen.au/catalog/EnhancementFragment")),
        "taxi-park.q42 must declare EnhancementFragment"
    );
    assert!(
        !taxi_idx.index.iter().any(|((_, p), _)| p.ends_with("/firstPaint")),
        "taxi-park.q42 must never mutate firstPaint"
    );

    // 3. orbital-catalog.q42 -> EnhancementFragment + InspectionLens
    let orb_raw = std::fs::read(root.join("data/ewm/space-camp/orbital-catalog.q42")).expect("orbital-catalog.q42");
    let mut orb_host = PoetSnapshot::live();
    let orb_quins = knowledge::admit(&mut orb_host, &orb_raw, "/data/ewm/space-camp/orbital-catalog.q42", "orbital")
        .expect("admit orbital-catalog.q42");
    assert!(orb_quins > 200);
    let orb_idx = QuinIndex::from_host(&orb_host).expect("orbital QuinIndex");
    assert!(
        orb_idx.index.iter().any(|((_, p), vals)| p == &format!("{REL}kind") && vals.iter().any(|v| v == "https://webizen.au/catalog/InspectionLens")),
        "orbital-catalog.q42 must declare InspectionLens"
    );
}

#[test]
fn ewm_catalog_q42_admits_into_poet_snapshot_and_composes_per_place_windows() {
    use crate::runtime::catalog::Catalog;
    use crate::runtime::knowledge;
    use qualia_core_db::vibe_host::PoetSnapshot;
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cat_raw = std::fs::read(root.join("data/ewm/catalog.q42")).expect("data/ewm/catalog.q42");
    let mut host = PoetSnapshot::live();
    let quins = knowledge::admit(&mut host, &cat_raw, "/data/ewm/catalog.q42", "catalog")
        .expect("admit catalog.q42");
    assert!(quins > 2000);

    let catalog = Catalog::from_host(&mut host).expect("Catalog::from_host");
    assert_eq!(catalog.first_paint.len(), 24);
    assert!(!catalog.streaming_default);
    assert!(!catalog.inner_ranges);

    let studio_base = catalog.live_place_base("field-studio");
    assert_eq!(studio_base.len(), 24);
    assert_eq!(studio_base, catalog.first_paint);

    let river_base = catalog.live_place_base("river");
    assert!(!river_base.is_empty());
    assert!(river_base.len() <= 64);
    let river_set: BTreeSet<&str> = river_base.iter().map(String::as_str).collect();
    assert!(
        !river_set.contains("vintage-windup-camper--chassis"),
        "river place Base must omit field-studio camper organs on place switch"
    );
}
