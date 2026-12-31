// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for charted USRI paths, FlyGlide climb guidance, split-precision
//! `OcsGalacticPose64` route arcs, and Q42 index loading.

use super::*;
use crate::runtime::knowledge::{QuinIndex, REL};
use crate::runtime::locomotion::{LocomotionCore, MovementMode};
use crate::runtime::ocs_frames::{
    FloatingOrigin, OcsFrameNode, OcsFrameTree, OcsGalacticPose64, ScaleRegime, WorldPos64,
    AU_M, DEFAULT_POSE_CELL_SIZE_M, HELIOCENTRIC_TO_GALACTIC_M, KILOPARSEC_M, PARSEC_M,
};
use std::collections::BTreeMap;

fn wp(
    id: &str,
    seq: u32,
    frame_id: &str,
    usri: &str,
    regime: ScaleRegime,
    altitude_m: f64,
    card: &str,
    enu: Option<[f64; 3]>,
) -> Waypoint {
    Waypoint {
        id: id.into(),
        seq,
        frame: frame_id.into(),
        frame_id: frame_id.into(),
        usri: usri.into(),
        regime,
        altitude_m,
        card_token: card.into(),
        enu,
        galactic_pose: None,
    }
}

fn sample_paths() -> Vec<ChartedPath> {
    let camp = wp(
        "wp-camp",
        1,
        "canberra-public-reference",
        "urn:omni:v1:physical:observable:standard:earth:wgs84",
        ScaleRegime::LocalEnu,
        4.4909216892549235,
        "camp",
        Some([-18.0, 4.4909216892549235, 31.0]),
    );
    let leo = wp(
        "wp-leo",
        2,
        "did:q42:cosmos:earth",
        "urn:omni:v1:physical:observable:standard:earth:wgs84",
        ScaleRegime::PlanetaryWgs84,
        400_000.0,
        "LEO",
        None,
    );
    let moon = wp(
        "wp-moon",
        3,
        "did:q42:cosmos:moon",
        "urn:omni:v1:physical:observable:standard:moon:icrf",
        ScaleRegime::HeliocentricIcrf,
        100_000.0,
        "Moon",
        None,
    );
    let sun = wp(
        "wp-sun",
        3,
        "did:q42:cosmos:sun",
        "urn:omni:v1:physical:observable:standard:sun:icrf",
        ScaleRegime::HeliocentricIcrf,
        20_000_000.0,
        "Sun",
        None,
    );
    let starman = wp(
        "wp-starman",
        3,
        "did:q42:cosmos:orbital-roadster-exhibit",
        "urn:omni:v1:physical:observable:standard:sol:orbital-roadster-exhibit",
        ScaleRegime::HeliocentricIcrf,
        1_000.0,
        "Starman",
        None,
    );
    vec![
        ChartedPath {
            id: "camp-to-moon".into(),
            label: "Camp to lunar approach".into(),
            copilot_line: "Charted. LocalEnu camp, PlanetaryWgs84 climb, then HeliocentricIcrf to the Moon.".into(),
            waypoints: vec![camp.clone(), leo.clone(), moon],
        },
        ChartedPath {
            id: "camp-to-sun".into(),
            label: "Camp to solar look".into(),
            copilot_line: "Heat-tile belly toward Sol. We will hold a safe standoff and look at the photosphere.".into(),
            waypoints: vec![camp.clone(), leo.clone(), sun],
        },
        ChartedPath {
            id: "camp-to-starman".into(),
            label: "Camp to Starman exhibit".into(),
            copilot_line: "Starman is still out there on the heliocentric ellipse. Climb through Earth, then rendezvous with the exhibit.".into(),
            waypoints: vec![camp, leo, starman],
        },
    ]
}

fn fly_at(pos: [f64; 3]) -> LocomotionCore {
    let mut core = LocomotionCore::new();
    core.set_mode(
        MovementMode::FlyGlide,
        0.0,
        0.0,
        0.25,
        [pos[0] as f32, pos[1] as f32, pos[2] as f32],
    );
    core.pos = pos;
    core.eye_y = pos[1];
    core
}

#[test]
fn three_charted_paths_and_ascii_copilot() {
    let player = PathPlayer::from_paths(sample_paths()).unwrap();
    assert_eq!(
        player.path_ids(),
        vec!["camp-to-moon", "camp-to-sun", "camp-to-starman"]
    );
    assert!(player.copilot_line_for("camp-to-moon").unwrap().contains("Moon"));
    assert_eq!(VOLUME_URL, "/data/ewm/space-camp/space-paths.q42");
    for line in [
        player.copilot_line_for("camp-to-moon"),
        player.copilot_line_for("camp-to-sun"),
        player.copilot_line_for("camp-to-starman"),
    ] {
        let line = line.unwrap();
        assert!(!line.chars().any(|c| c.is_control() && c != '\n' && c != '\t'));
        let lower = line.to_ascii_lowercase();
        assert!(!lower.contains("tesla"));
        assert!(!lower.contains("spacex"));
        assert!(!lower.contains("elon"));
    }
    assert!(player.free_fly_available());
    assert_eq!(PLAYABLE_CRAFT, "did:q42:design:ocs_star_taxi");
}

#[test]
fn utf8_copilot_lines_allowed_control_chars_rejected() {
    let mut paths = sample_paths();
    paths[0].copilot_line = "G’day — charted to Luna (384,400 km).".into();
    let player = PathPlayer::from_paths(paths.clone()).unwrap();
    assert!(player.copilot_line_for("camp-to-moon").unwrap().contains('’'));
    paths[0].copilot_line = "Bad\x07bell".into();
    assert!(PathPlayer::from_paths(paths).is_err());
}

#[test]
fn destinations_resolve_via_usri_not_path_id_branch() {
    let tree = OcsFrameTree::default_webizen_cosmos();
    let player = PathPlayer::from_paths(sample_paths()).unwrap();
    let here = [-18.0, 10.0, 31.0];
    let mut targets = Vec::new();
    for path in player.paths() {
        let dest = path.waypoints.last().unwrap();
        let node = resolve_node(&tree, dest).expect("host catalog USRI must resolve");
        assert_eq!(node.usri, dest.usri);
        assert_eq!(node.id, dest.frame_id);
        let t = waypoint_target(dest, &tree, here).unwrap();
        assert!(t[1].is_finite() && t[0].is_finite() && t[2].is_finite());
        assert!(t[1] >= ScaleRegime::HeliocentricIcrf.min_altitude_m());
        targets.push((path.id.clone(), t));
    }
    assert_ne!(targets[0].1, targets[1].1);
    assert_ne!(targets[0].1, targets[2].1);
    assert_ne!(targets[1].1, targets[2].1);
    const SRC: &str = concat!(
        include_str!("mod.rs"),
        "\n",
        include_str!("player.rs"),
        "\n",
        include_str!("q42_loader.rs")
    );
    let moon_branch = String::from("path == ") + "\"moon\"";
    let scene_mod = String::from("mod space_") + "scene";
    assert!(!SRC.contains(&moon_branch));
    assert!(!SRC.contains(&scene_mod));
}

#[test]
fn selected_path_climbs_through_tested_regime_boundaries() {
    let mut player = PathPlayer::from_paths(sample_paths()).unwrap();
    player.select("camp-to-moon").unwrap();
    assert_eq!(player.path_card_ascii(), "camp -> LEO -> Moon");
    let mut core = fly_at([-18.0, 16.0, 31.0]);
    let tree = OcsFrameTree::default_webizen_cosmos();
    let mut saw_planetary = false;
    let mut saw_heliocentric = false;
    let mut prev_y = core.pos[1];
    for _ in 0..800 {
        player.step_flyglide(&mut core, &tree, 0.05);
        assert!(
            core.pos[1] >= prev_y - 1e-9,
            "orbital ascent must climb monotonically: prev={prev_y}, now={}",
            core.pos[1]
        );
        prev_y = core.pos[1];
        if core.regime == ScaleRegime::PlanetaryWgs84 {
            saw_planetary = true;
        }
        if core.regime == ScaleRegime::HeliocentricIcrf {
            saw_heliocentric = true;
            break;
        }
    }
    assert!(saw_planetary, "expected climb through PlanetaryWgs84");
    assert!(saw_heliocentric, "expected climb into HeliocentricIcrf");
}

#[test]
fn free_fly_wasd_skips_auto_step() {
    let mut player = PathPlayer::from_paths(sample_paths()).unwrap();
    player.select("camp-to-sun").unwrap();
    let mut core = fly_at([-18.0, 10.0, 31.0]);
    core.keys_forward = true;
    let tree = OcsFrameTree::default_webizen_cosmos();
    let before = core.pos;
    assert!(!player.step_flyglide(&mut core, &tree, 0.05));
    assert_eq!(core.pos, before);
    assert_eq!(player.selected_id(), Some("camp-to-sun"));
    core.keys_forward = false;
    assert!(player.step_flyglide(&mut core, &tree, 0.05));
    player.clear();
    assert!(player.selected_id().is_none());
    assert!(!player.step_flyglide(&mut core, &tree, 0.05));
}

#[test]
fn resealed_facts_change_destination_without_code_branch() {
    let mut paths = sample_paths();
    paths[0].waypoints[2].altitude_m = 30_000_000.0;
    let player = PathPlayer::from_paths(paths).unwrap();
    let dest = player.paths()[0].waypoints.last().unwrap();
    let tree = OcsFrameTree::default_webizen_cosmos();
    let target = waypoint_target(dest, &tree, [-18.0, 10.0, 31.0]).unwrap();
    assert!((target[1] - 30_000_000.0).abs() < 1.0);
}

#[test]
fn six_charted_paths_load_in_index_order_and_resolve_planets() {
    let mut tree = OcsFrameTree::default_webizen_cosmos();
    tree.add_node(OcsFrameNode {
        id: "did:q42:cosmos:jupiter".into(),
        label: "Jupiter (JPL 599)".into(),
        usri: "urn:omni:v1:physical:observable:standard:jupiter:icrf".into(),
        regime: ScaleRegime::HeliocentricIcrf,
        parent_id: Some("did:q42:cosmos:sun".into()),
        origin_world: WorldPos64::new(-5.0e11, 6.0e11, 1.0e10),
        pose_galactic: None,
        velocity_m_s: None,
        geodetic_deg: None,
        radius_m: 69_911_000.0,
        min_altitude_m: 1.0e7,
        max_altitude_m: HELIOCENTRIC_TO_GALACTIC_M,
    });
    tree.add_node(OcsFrameNode {
        id: "did:q42:cosmos:saturn".into(),
        label: "Saturn (JPL 699)".into(),
        usri: "urn:omni:v1:physical:observable:standard:saturn:icrf".into(),
        regime: ScaleRegime::HeliocentricIcrf,
        parent_id: Some("did:q42:cosmos:sun".into()),
        origin_world: WorldPos64::new(1.3e12, 4.0e11, -2.0e11),
        pose_galactic: None,
        velocity_m_s: None,
        geodetic_deg: None,
        radius_m: 58_232_000.0,
        min_altitude_m: 1.0e7,
        max_altitude_m: HELIOCENTRIC_TO_GALACTIC_M,
    });

    let mut idx: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    idx.insert(
        (INDEX_IRI.into(), format!("{REL}schema")),
        vec![format!("\"{SCHEMA}\"")],
    );

    let routes = [
        ("camp-to-moon", 0, "did:q42:cosmos:moon", "urn:omni:v1:physical:observable:standard:moon:icrf", "Moon", 100_000.0),
        ("camp-to-sun", 1, "did:q42:cosmos:sun", "urn:omni:v1:physical:observable:standard:sun:icrf", "Sun", 20_000_000.0),
        ("camp-to-orbital-roadster", 2, "did:q42:cosmos:orbital-roadster-exhibit", "urn:omni:v1:physical:observable:standard:sol:orbital-roadster-exhibit", "Orbital Roadster", 1_000.0),
        ("camp-to-mars", 3, "did:q42:cosmos:mars", "urn:omni:v1:physical:observable:standard:mars:icrf", "Mars", 15_000_000.0),
        ("camp-to-jupiter", 4, "did:q42:cosmos:jupiter", "urn:omni:v1:physical:observable:standard:jupiter:icrf", "Jupiter", 80_000_000.0),
        ("camp-to-saturn", 5, "did:q42:cosmos:saturn", "urn:omni:v1:physical:observable:standard:saturn:icrf", "Saturn", 90_000_000.0),
    ];

    for (pid, order, frame_id, usri, token, alt_m) in routes {
        let p_iri = format!("https://webizen.au/space-camp/path/{pid}");
        idx.entry((INDEX_IRI.into(), format!("{REL}hasPath")))
            .or_default()
            .push(p_iri.clone());
        idx.insert((p_iri.clone(), format!("{REL}id")), vec![format!("\"{pid}\"")]);
        idx.insert((p_iri.clone(), format!("{REL}index")), vec![order.to_string()]);
        idx.insert((p_iri.clone(), format!("{REL}label")), vec![format!("\"Camp to {token}\"")]);
        idx.insert((p_iri.clone(), format!("{REL}copilotLine")), vec![format!("\"Charted to {token}.\"")]);

        let wp1 = format!("{p_iri}/wp1");
        let wp2 = format!("{p_iri}/wp2");
        idx.insert((p_iri, format!("{REL}hasWaypoint")), vec![wp1.clone(), wp2.clone()]);

        idx.insert((wp1.clone(), format!("{REL}seq")), vec!["1".into()]);
        idx.insert((wp1.clone(), format!("{REL}frameId")), vec!["\"canberra-public-reference\"".into()]);
        idx.insert((wp1.clone(), format!("{REL}usri")), vec!["\"urn:omni:v1:physical:observable:standard:earth:wgs84\"".into()]);
        idx.insert((wp1.clone(), format!("{REL}scaleRegime")), vec!["\"LocalEnu\"".into()]);
        idx.insert((wp1.clone(), format!("{REL}altitudeM")), vec!["4.49".into()]);
        idx.insert((wp1, format!("{REL}cardToken")), vec!["\"camp\"".into()]);

        idx.insert((wp2.clone(), format!("{REL}seq")), vec!["2".into()]);
        idx.insert((wp2.clone(), format!("{REL}frameId")), vec![format!("\"{frame_id}\"")]);
        idx.insert((wp2.clone(), format!("{REL}usri")), vec![format!("\"{usri}\"")]);
        idx.insert((wp2.clone(), format!("{REL}scaleRegime")), vec!["\"HeliocentricIcrf\"".into()]);
        idx.insert((wp2.clone(), format!("{REL}altitudeM")), vec![alt_m.to_string()]);
        idx.insert((wp2, format!("{REL}cardToken")), vec![format!("\"{token}\"")]);
    }

    let qi = QuinIndex { index: idx, rows: 1 };
    let player = PathPlayer::from_index(&qi).expect("6 routes load cleanly");
    assert_eq!(
        player.path_ids(),
        vec![
            "camp-to-moon",
            "camp-to-sun",
            "camp-to-starman",
            "camp-to-mars",
            "camp-to-jupiter",
            "camp-to-saturn",
        ]
    );
    for path in player.paths() {
        let dest = path.waypoints.last().unwrap();
        let node = resolve_node(&tree, dest).expect("planet frame resolves");
        assert_eq!(node.id, dest.frame_id);
        let target = waypoint_target(dest, &tree, [0.0, 12_500_000.0, 0.0]).unwrap();
        assert!(target.iter().all(|v| v.is_finite()));
    }
}

#[test]
fn route_arcs_and_step_flyglide_operate_in_split_galactic_pose64() {
    let start = OcsGalacticPose64::from_local_enu_m([0.01, 4.5, -0.02], 0.0);
    let alpha_cen_cells = (1.34 * PARSEC_M / DEFAULT_POSE_CELL_SIZE_M).round() as i64;
    let sgr_a_cells = (8.178 * KILOPARSEC_M / DEFAULT_POSE_CELL_SIZE_M).round() as i64;
    let targets = [
        ("38.2 km", OcsGalacticPose64::from_local_enu_m([12.0, 38_200.0, -4.0], 10.0)),
        ("1 AU", OcsGalacticPose64::from_local_enu_m([AU_M, 0.0, 0.0], 100.0)),
        ("Alpha Cen", OcsGalacticPose64::from_split([alpha_cen_cells, 0, 0], [0.25, -0.5, 0.75], 200.0)),
        ("Sgr A*", OcsGalacticPose64::from_split([sgr_a_cells, 1, -1], [-0.125, 0.25, 0.5], 300.0)),
    ];
    for (label, end) in targets {
        let arc = sample_route_arc_poses(&start, &end, 4);
        assert_eq!(arc.len(), 5, "{label}");
        assert!(arc[0].distance_to_m(&start) < 1.0e-6, "{label} start");
        assert!(arc[4].distance_to_m(&end) < 1.0e-6, "{label} end");
        let expected_mid = start.lerp_split(&end, 0.5);
        assert!(arc[2].distance_to_m(&expected_mid) < 1.0e-6, "{label} mid");
    }

    let mut tree = OcsFrameTree::default_webizen_cosmos();
    let dest_pose = OcsGalacticPose64::from_split([sgr_a_cells, 0, 0], [10.0, 20.0, 30.0], 0.0);
    tree.add_node(OcsFrameNode {
        id: "did:q42:cosmos:sgr-a".into(),
        label: "Sagittarius A*".into(),
        usri: "urn:omni:v1:physical:observable:standard:milky-way:sgr-a".into(),
        regime: ScaleRegime::GalacticCosmos,
        parent_id: Some("did:q42:cosmos:milky-way".into()),
        origin_world: WorldPos64::zero(),
        pose_galactic: Some(dest_pose),
        velocity_m_s: None,
        geodetic_deg: None,
        radius_m: 1.2e10,
        min_altitude_m: HELIOCENTRIC_TO_GALACTIC_M,
        max_altitude_m: f64::INFINITY,
    });
    let mut path_wp = wp(
        "wp-sgr",
        1,
        "did:q42:cosmos:sgr-a",
        "urn:omni:v1:physical:observable:standard:milky-way:sgr-a",
        ScaleRegime::GalacticCosmos,
        1.2e10,
        "SgrA*",
        None,
    );
    path_wp.galactic_pose = Some(dest_pose);
    let resolved = waypoint_target_pose(&path_wp, &tree, &start).expect("resolved split pose");
    assert!(resolved.distance_to_m(&dest_pose) < 1.0e-6);

    let mut player = PathPlayer::from_paths(vec![ChartedPath {
        id: "camp-to-sgr-a".into(),
        label: "Camp to Sgr A*".into(),
        copilot_line: "Charted in split Galactic coordinates.".into(),
        waypoints: vec![
            wp("wp-0", 0, "canberra-public-reference", "urn:omni:v1:physical:observable:standard:earth:wgs84", ScaleRegime::LocalEnu, 4.5, "camp", Some([0.0, 4.5, 0.0])),
            path_wp,
        ],
    }])
    .unwrap();
    player.select("camp-to-sgr-a").unwrap();
    let mut core = fly_at([0.0, 4.5, 0.0]);
    let mut origin = FloatingOrigin::for_enu([0.0, 0.0], 512.0);
    origin.pose = start;
    origin.anchor_pose = OcsGalacticPose64::zero();
    assert!(player.step_flyglide_pose(&mut core, &mut origin, &tree, 0.05));
    assert_eq!(player.waypoint_index(), 1);
    assert!(player.step_flyglide_pose(&mut core, &mut origin, &tree, 0.05));
    let expected_rel = origin.pose.relative_to_m(&origin.anchor_pose);
    for axis in 0..3 {
        assert!((core.pos[axis] - expected_rel[axis]).abs() < 1.0e-6);
    }
    assert!(origin.pose.distance_to_m(&start) > 0.1, "must advance toward Sgr A* via lerp_split");
}
