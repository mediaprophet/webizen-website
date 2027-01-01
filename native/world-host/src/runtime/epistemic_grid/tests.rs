// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for OCS epistemic grid, socket mounts, exclusion masks, and proximity halos.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::plenum_world::{BitemporalEarthClock, ScenarioBranch};
use super::classification::*;
use super::proximity::*;
use super::semantics::*;
use super::spatial::*;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

#[test]
fn resolve_asset_epistemic_decodes_q42_tokens_and_emf_schema_134() {
    for tok in ["EMPIRICAL", "measured-gis", "CalibratedMeasurement"] {
        let cls = resolve_asset_epistemic(Some(tok), None);
        assert_eq!(cls, EpistemicClass::Empirical, "expected Empirical for {tok}");
        assert_eq!(cls.label(), "EMPIRICAL");
        assert!(cls.is_objective_base_coat());
    }

    for tok in ["HYPOTHESIS", "proposal"] {
        let cls = resolve_asset_epistemic(Some(tok), None);
        assert_eq!(cls, EpistemicClass::Hypothesis);
        assert_eq!(cls.label(), "HYPOTHESIS");
    }

    let cf = resolve_asset_epistemic(Some("COUNTERFACTUAL"), None);
    assert_eq!(cf, EpistemicClass::Counterfactual);
    assert_eq!(cf.label(), "COUNTERFACTUAL");

    let fic = resolve_asset_epistemic(None, Some(7));
    assert_eq!(fic, EpistemicClass::Fictional);
    assert_eq!(fic.label(), "FICTIONAL");
    assert!(fic.is_segregated_fiction());

    let fallback = resolve_asset_epistemic(Some("unrecognized-token"), None);
    assert_eq!(fallback, EpistemicClass::ModelEstimate);
    assert_eq!(fallback.label(), "MODEL ESTIMATE");
}

#[test]
fn ocs_grid_anchor_roundtrips_wgs84_and_local_enu() {
    let anchor = OcsGridAnchor::from_graph_record(-35.3247, 148.9438, 494.0, 16)
        .expect("valid graph anchor");
    assert!(OcsGridAnchor::from_graph_record(95.0, 148.9, 0.0, 16).is_err());
    let origin = anchor.wgs84_to_local_xz(anchor.lat_deg, anchor.lon_deg);
    assert!(origin[0].abs() < 1.0e-9);
    assert!(origin[1].abs() < 1.0e-9);

    // Moving 120 m East (+X) and 85 m North (-Z)
    let (lat, lon) = anchor.local_xz_to_wgs84(120.0, -85.0);
    assert!(lat > anchor.lat_deg);
    assert!(lon > anchor.lon_deg);
    let [x, z] = anchor.wgs84_to_local_xz(lat, lon);
    assert!((x - 120.0).abs() < 1.0e-6);
    assert!((z - (-85.0)).abs() < 1.0e-6);
    assert!(anchor.hilbert_cell_span_m() > 0.0);
}

#[test]
fn parent_socket_mount_rotates_and_gates_visibility_on_camp_deployed() {
    let mount = ParentSocketMount::from_socket_descriptor(
        "parent-camper",
        "child-terminal",
        [0.0, 2.71, -0.35],
        0.0,
        true,
    );

    // Deployed at yaw = 0: direct translation of [0.0, 2.71, -0.35]
    let deployed_0 = mount.resolve(10.0, 2.0, 20.0, 0.0, 0.0, 0.0, true);
    assert!(deployed_0.visible);
    assert!((deployed_0.position[0] - 10.0).abs() < 1.0e-9);
    assert!((deployed_0.position[1] - 4.71).abs() < 1.0e-9);
    assert!((deployed_0.position[2] - 19.65).abs() < 1.0e-9);

    // Deployed at yaw = +90 deg (+PI/2): local [0, 2.71, -0.35] rotates to [-0.35, 2.71, 0.0]
    let deployed_90 = mount.resolve(10.0, 2.0, 20.0, FRAC_PI_2, 0.0, 0.0, true);
    assert!(deployed_90.visible);
    assert!((deployed_90.position[0] - 9.65).abs() < 1.0e-9);
    assert!((deployed_90.position[1] - 4.71).abs() < 1.0e-9);
    assert!((deployed_90.position[2] - 20.0).abs() < 1.0e-9);

    // Deployed at yaw = 180 deg (PI): local [0, 2.71, -0.35] rotates to [0.0, 2.71, +0.35]
    let deployed_180 = mount.resolve(10.0, 2.0, 20.0, PI, 0.0, 0.0, true);
    assert!(deployed_180.visible);
    assert!((deployed_180.position[0] - 10.0).abs() < 1.0e-9);
    assert!((deployed_180.position[1] - 4.71).abs() < 1.0e-9);
    assert!((deployed_180.position[2] - 20.35).abs() < 1.0e-9);

    // Hitched / packed: stowed cleanly (visible == false)
    let stowed = mount.resolve(10.0, 2.0, 20.0, FRAC_PI_2, 0.0, 0.0, false);
    assert!(!stowed.visible);
    assert_eq!(stowed.position, deployed_90.position);
}

#[test]
fn slope_grounded_y_embeds_on_flat_and_25_degree_slopes() {
    // Flat ground: only min_embed_m applied
    let flat_y = slope_grounded_y(12.5, 0.40, 0.0, 0.08);
    assert!((flat_y - 12.42).abs() < 1.0e-9);

    // 25-degree slope: center_y - r * tan(25 deg) - min_embed_m
    let slope_25 = 25.0_f64.to_radians();
    let expected_25 = 12.5 - 0.40 * slope_25.tan() - 0.08;
    let grounded_25 = slope_grounded_y(12.5, 0.40, slope_25, 0.08);
    assert!((grounded_25 - expected_25).abs() < 1.0e-9);
    assert!(grounded_25 < flat_y);

    // Steep cliff (> 60 deg): tan clamped to 1.5 so trunk never sinks to infinity
    let cliff = 80.0_f64.to_radians();
    let expected_cliff = 12.5 - 0.40 * 1.5 - 0.08;
    assert!((slope_grounded_y(12.5, 0.40, cliff, 0.08) - expected_cliff).abs() < 1.0e-9);
}

#[test]
fn exclusion_mask_blocks_pads_slabs_and_roads() {
    let mut mask = ExclusionMask::new();
    mask.add_circle(5.0, 5.0, 2.5, "cotter-dome-tent-a");
    mask.add_rect(20.0, 10.0, 3.0, 2.0, 0.0, "cotter-bbq-shelter-slab");
    mask.add_road_segment(-10.0, 0.0, 30.0, 0.0, 2.2, "cotter-access-road");

    assert_eq!(mask.zone_count(), 3);
    // Inside tent circle
    assert!(mask.is_excluded(6.0, 5.5));
    // Inside BBQ concrete slab
    assert!(mask.is_excluded(22.5, 11.5));
    // Inside road corridor
    assert!(mask.is_excluded(12.0, 1.5));
    // Clear open grassy ground
    assert!(!mask.is_excluded(12.0, 15.0));
    // Clearance check near road edge
    assert!(!mask.is_excluded(12.0, 2.5));
    assert!(mask.is_excluded_with_clearance(12.0, 2.5, 0.5));
}

#[test]
fn tree_proximity_halo_is_deterministic_and_respects_exclusion() {
    let empty = ExclusionMask::new();
    let trunk_r = 0.35;
    let halo_a = generate_tree_proximity_halo(10.0, -4.0, trunk_r, 42_007, &empty);
    let halo_b = generate_tree_proximity_halo(10.0, -4.0, trunk_r, 42_007, &empty);

    // Strict determinism
    assert_eq!(halo_a, halo_b);
    assert!((4..=8).contains(&halo_a.len()));

    // Every point lies strictly within [trunk_r + 0.45 ..= trunk_r + 2.2]
    let r_min = trunk_r + 0.45 - 1.0e-9;
    let r_max = trunk_r + 2.2 + 1.0e-9;
    for &[px, pz, yaw] in &halo_a {
        let r = (px - 10.0).hypot(pz - (-4.0));
        assert!(r >= r_min && r <= r_max, "radius {r} out of bounds");
        assert!((0.0..TAU).contains(&yaw));
    }

    // Partial exclusion (road right next to the tree)
    let mut partial = ExclusionMask::new();
    partial.add_rect(11.5, -4.0, 2.0, 4.0, 0.0, "camper-pad");
    let filtered = generate_tree_proximity_halo(10.0, -4.0, trunk_r, 42_007, &partial);
    assert!(filtered.len() < halo_a.len());
    for &[px, pz, _] in &filtered {
        assert!(!partial.is_excluded(px, pz));
    }

    // Full exclusion covering the tree yields zero placements
    let mut full = ExclusionMask::new();
    full.add_circle(10.0, -4.0, 5.0, "bbq-plaza");
    let none = generate_tree_proximity_halo(10.0, -4.0, trunk_r, 42_007, &full);
    assert!(none.is_empty());
}

#[test]
fn bitemporal_cell_epistemic_confidence_distinguishes_lidar_historical_and_scenario() {
    let clk_2026 = BitemporalEarthClock::from_legacy_epoch("present", 1_798_000_000);
    assert_eq!(
        evaluate_cell_epistemic_confidence(&clk_2026, true, 1.0),
        EpistemicConfidence::SurveyedLidar
    );
    assert_eq!(
        evaluate_cell_epistemic_confidence(&clk_2026, false, 0.0),
        EpistemicConfidence::HistoricalReconstruction
    );

    let clk_1834 = BitemporalEarthClock::from_legacy_epoch("1834", 1_798_000_000);
    let hist = evaluate_cell_epistemic_confidence(&clk_1834, true, 0.0);
    assert_eq!(hist, EpistemicConfidence::HistoricalReconstruction);
    assert_eq!(hist.to_epistemic_class(), EpistemicClass::ModelEstimate);

    let clk_2050 = BitemporalEarthClock::from_legacy_epoch("2050", 1_798_000_000);
    let proj = evaluate_cell_epistemic_confidence(&clk_2050, true, 1.0);
    assert_eq!(proj, EpistemicConfidence::ScenarioProjection);
    assert_eq!(proj.to_epistemic_class(), EpistemicClass::Counterfactual);

    let clk_drought = clk_2026.with_branch(ScenarioBranch::DroughtStressRegime);
    assert_eq!(
        evaluate_cell_epistemic_confidence(&clk_drought, true, 1.0),
        EpistemicConfidence::ScenarioProjection
    );
}

#[test]
fn semantic_placement_registry_filters_epistemic_branch_epoch_and_projects_wgs84() {
    reset_placement_semantics_for_test();

    // Empirical base-coat always visible across branches when empirical=true
    register_placement_semantics(PlacementSemanticRecord {
        placement_id: "cotter-slab".into(),
        epistemic_class: EpistemicClass::Empirical,
        scenario_branch: Some(ScenarioBranch::EmpiricalBaseline),
        valid_from_year: Some(1980),
        valid_to_year: Some(2050),
        wgs84: Some([-35.325045, 148.951647, 480.12]),
        ocs_frame_id: Some("canberra-public-reference".into()),
        parent_socket: None,
    });
    // Proposed counterfactual microgrid bay only visible on CooperativeCommons2050 & >= 2027
    register_placement_semantics(PlacementSemanticRecord {
        placement_id: "bay-2035".into(),
        epistemic_class: EpistemicClass::Counterfactual,
        scenario_branch: Some(ScenarioBranch::CooperativeCommons2050),
        valid_from_year: Some(2027),
        valid_to_year: Some(2050),
        wgs84: None,
        ocs_frame_id: None,
        parent_socket: None,
    });
    // Fictional realm segregated by default
    register_placement_semantics(PlacementSemanticRecord {
        placement_id: "fantasy-spire".into(),
        epistemic_class: EpistemicClass::Fictional,
        scenario_branch: None,
        valid_from_year: None,
        valid_to_year: None,
        wgs84: None,
        ocs_frame_id: None,
        parent_socket: None,
    });

    assert!(is_placement_epistemically_visible(
        "cotter-slab",
        Some(2026.0),
        ScenarioBranch::EmpiricalBaseline
    ));
    assert!(is_placement_epistemically_visible(
        "cotter-slab",
        Some(2035.0),
        ScenarioBranch::CooperativeCommons2050
    ));
    assert!(!is_placement_epistemically_visible(
        "cotter-slab",
        Some(1834.0),
        ScenarioBranch::EmpiricalBaseline
    ));
    assert!(!is_placement_epistemically_visible(
        "bay-2035",
        Some(2026.0),
        ScenarioBranch::EmpiricalBaseline
    ));
    assert!(!is_placement_epistemically_visible(
        "bay-2035",
        Some(2035.0),
        ScenarioBranch::EmpiricalBaseline
    ));
    assert!(is_placement_epistemically_visible(
        "bay-2035",
        Some(2035.0),
        ScenarioBranch::CooperativeCommons2050
    ));
    assert!(!is_placement_epistemically_visible(
        "fantasy-spire",
        Some(2026.0),
        ScenarioBranch::EmpiricalBaseline
    ));

    let mut pol = active_epistemic_policy();
    pol.fictional = true;
    set_epistemic_policy(pol);
    assert!(is_placement_epistemically_visible(
        "fantasy-spire",
        Some(2026.0),
        ScenarioBranch::EmpiricalBaseline
    ));

    // WGS84 projection sanity (~111 m north per 0.001 deg latitude -> negative Z in ENU)
    let enu = resolve_wgs84_to_local_enu(
        -35.324045,
        148.951647,
        482.12,
        -35.325045,
        148.951647,
        480.12,
    )
    .expect("valid WGS84 projection");
    assert!(enu[0].abs() < 0.01);
    assert!((enu[1] - 2.0).abs() < 0.01);
    assert!((enu[2] + 110.95).abs() < 1.0);

    let tel = epistemic_placement_telemetry_json(2035.0, ScenarioBranch::CooperativeCommons2050);
    assert_eq!(tel["total_registered"].as_u64(), Some(3));
    assert_eq!(tel["visible_count"].as_u64(), Some(3));
    assert_eq!(tel["wgs84_anchored_count"].as_u64(), Some(1));
    assert_eq!(tel["ocs_frame_anchored_count"].as_u64(), Some(1));
    assert_eq!(tel["bitemporal_bounded_count"].as_u64(), Some(2));
    assert_eq!(
        parse_scenario_branch_token("cooperative-commons-2050"),
        Some(ScenarioBranch::CooperativeCommons2050)
    );
    assert_eq!(
        parse_scenario_branch_token("counterfactual:7"),
        Some(ScenarioBranch::Counterfactual(7))
    );

    reset_placement_semantics_for_test();
}
