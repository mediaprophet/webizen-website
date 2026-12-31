// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for HYG v4.2 star catalog, `hygX/Y/Z_pc` parsing, retired SVG flag, and Crux/Pointers.

use super::catalog::{NAV_STAR_CLASS, OCS_NS, RDF_TYPE_IRI};
use super::*;
use crate::runtime::knowledge::QuinIndex;
use crate::runtime::ocs_frames::{camera_icrf_unit_vec, icrf_vec_to_scene_vec};
use std::collections::BTreeMap;

#[test]
fn fallback_seed_contains_sixteen_brightest_and_crux_pointers() {
    let dome = HygStarDome::fallback_seed();
    assert!(dome.stars.len() >= 16);
    for required in [
        "Sirius",
        "Canopus",
        "Rigil Kentaurus",
        "Hadar",
        "Acrux",
        "Mimosa",
        "Gacrux",
        "Imai",
        "Achernar",
        "Betelgeuse",
        "Rigel",
        "Vega",
        "Arcturus",
        "Antares",
        "Spica",
        "Fomalhaut",
        "Aldebaran",
    ] {
        assert!(
            dome.stars.iter().any(|s| s.iau_name == required),
            "missing seed star {required}"
        );
    }
}

#[test]
fn bv_color_index_maps_to_expected_spectral_palette() {
    assert_eq!(HygStarDome::bv_to_rgb_hex(-0.243), "#9bb8ff");
    assert_eq!(HygStarDome::bv_to_rgb_hex(0.009), "#f4f7ff");
    assert_eq!(HygStarDome::bv_to_rgb_hex(0.71), "#fff1cc");
    assert_eq!(HygStarDome::bv_to_rgb_hex(1.538), "#ffb578");
}

#[test]
fn from_quin_index_parses_hyg_star_triples() {
    let mut idx: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    let subj = "<did:q42:star:hip-32349>";
    idx.insert(
        (subj.into(), format!("<{RDF_TYPE_IRI}>")),
        vec![format!("<{NAV_STAR_CLASS}>")],
    );
    idx.insert(
        (subj.into(), format!("<{OCS_NS}iauName>")),
        vec!["\"Sirius\"".into()],
    );
    idx.insert(
        (subj.into(), format!("<{OCS_NS}constellation>")),
        vec!["\"CMa\"".into()],
    );
    idx.insert(
        (subj.into(), format!("<{OCS_NS}raDeg>")),
        vec!["\"101.287215\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
    );
    idx.insert(
        (subj.into(), format!("<{OCS_NS}decDeg>")),
        vec!["\"-16.716116\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
    );
    idx.insert(
        (subj.into(), format!("<{OCS_NS}visualMagnitude>")),
        vec!["\"-1.44\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
    );
    idx.insert(
        (subj.into(), format!("<{OCS_NS}bvColorIndex>")),
        vec!["\"0.009\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
    );
    idx.insert(
        (subj.into(), format!("<{OCS_NS}distancePc>")),
        vec!["\"2.6371\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
    );
    idx.insert(
        (subj.into(), format!("<{OCS_NS}usri>")),
        vec!["\"urn:omni:v1:physical:observable:standard:star:hip-32349\"".into()],
    );

    let qi = QuinIndex {
        index: idx,
        rows: 9,
    };
    let dome = HygStarDome::from_quin_index(&qi);
    assert_eq!(dome.stars.len(), 1);
    let sirius = &dome.stars[0];
    assert_eq!(sirius.hip_id, 32349);
    assert_eq!(sirius.iau_name, "Sirius");
    assert_eq!(sirius.constellation, "CMa");
    assert!((sirius.ra_deg - 101.287215).abs() < 1e-6);
    assert!((sirius.dec_deg + 16.716116).abs() < 1e-6);
    assert!((sirius.visual_magnitude + 1.44).abs() < 1e-6);
    assert!((sirius.bv_color_index - 0.009).abs() < 1e-6);
    assert!(dome.gpu_star_renderer_active(), "SVG dome must be retired when GPU is active");
    let norm = (sirius.hyg_pos_pc[0].powi(2)
        + sirius.hyg_pos_pc[1].powi(2)
        + sirius.hyg_pos_pc[2].powi(2))
    .sqrt();
    assert!((norm - 2.6371).abs() < 1e-4, "hyg_pos_pc norm must preserve distance_pc");
    let aria = dome.aria_fallback_summary(0.0, 0.0, 16.0 / 9.0);
    assert!(aria.contains("Starfield accessibility view"));
}

#[test]
fn shared_sky_basis_centers_acrux_and_projects_southern_cross_and_pointers() {
    let dome = HygStarDome::fallback_seed();
    let acrux = dome
        .stars
        .iter()
        .find(|s| s.iau_name == "Acrux")
        .expect("Acrux");

    // Derive camera (yaw, pitch) directly from Acrux's ICRF vector via inverse sky basis.
    let scene_fwd = icrf_vec_to_scene_vec(acrux.icrf_unit);
    let pitch = (-scene_fwd[1]).asin() as f32;
    let yaw = (-scene_fwd[0]).atan2(-scene_fwd[2]) as f32;

    // Verify camera_icrf_unit_vec matches Acrux's ICRF vector.
    let cam_icrf = camera_icrf_unit_vec(yaw, pitch);
    for i in 0..3 {
        assert!((cam_icrf[i] - acrux.icrf_unit[i]).abs() < 1e-5);
    }

    let visible = dome.project_visible_stars(yaw, pitch, 16.0 / 9.0, HYG_DEFAULT_FOV_Y_RAD);
    let proj_acrux = visible
        .iter()
        .find(|s| s.iau_name == "Acrux")
        .expect("Acrux visible");
    assert!((proj_acrux.x_norm - 0.5).abs() < 1e-4);
    assert!((proj_acrux.y_norm - 0.5).abs() < 1e-4);

    // Non-mirrored orientation check: Gacrux (Dec -57.1°) appears ABOVE Acrux (Dec -63.1°),
    // and Mimosa (East of Crux) appears to the LEFT of Imai when looking at the Southern sky.
    let proj_gacrux = visible
        .iter()
        .find(|s| s.iau_name == "Gacrux")
        .expect("Gacrux visible");
    let proj_mimosa = visible
        .iter()
        .find(|s| s.iau_name == "Mimosa")
        .expect("Mimosa visible");
    let proj_imai = visible
        .iter()
        .find(|s| s.iau_name == "Imai")
        .expect("Imai visible");
    assert!(proj_gacrux.y_norm < proj_acrux.y_norm);
    assert!(proj_mimosa.x_norm < proj_imai.x_norm);

    let segs = dome.project_constellation_segments(yaw, pitch, 16.0 / 9.0, HYG_DEFAULT_FOV_Y_RAD);
    assert!(segs.iter().any(|s| s.constellation == "Cru"));
    assert!(segs.iter().any(|s| s.constellation == "Cen"));
}
