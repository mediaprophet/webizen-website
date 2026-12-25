//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Unit tests for peaceful ambient wildlife spline & vehicle-yield controller.

use super::*;

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

#[test]
fn closed_spline_loops_smoothly_and_is_periodic() {
    let loop_pts = vec![[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]];
    let (p_start, t_start) = evaluate_closed_catmull_rom(&loop_pts, 0.0);
    let (p_end, t_end) = evaluate_closed_catmull_rom(&loop_pts, 1.0);
    assert!(dist(p_start, p_end) < 1e-9);
    assert!(dist(t_start, t_end) < 1e-9);

    let mut actor = WildlifeActor::new(
        "test-loop",
        WildlifeKind::EasternGreyKangaroo,
        loop_pts,
        0.98,
    );
    let mut fleet = WildlifeFleet::new(vec![actor.clone()]);
    for _ in 0..200 {
        fleet.step(0.1, [500.0, 500.0], [0.0, 0.0], 2.0);
    }
    actor = fleet.actors.remove(0);
    assert!((0.0..1.0).contains(&actor.spline_progress));
    assert!(actor.calm_grazing);
    assert!(!actor.yielding);
}

#[test]
fn head_on_vehicle_approach_triggers_lateral_yield_and_never_breaches_safety_envelope() {
    let actor = WildlifeActor::new(
        "roo-corridor",
        WildlifeKind::EasternGreyKangaroo,
        vec![[-2.0, 2.0], [4.0, 4.0], [10.0, -4.0], [-4.0, -6.0]],
        0.0,
    );
    let mut fleet = WildlifeFleet::new(vec![actor]);

    let mut veh_x = -48.0;
    let veh_z = 2.0;
    let veh_vx = 16.67; // ~60 km/h head-on along +X
    let dt = 0.05;
    let mut saw_yield = false;
    let mut saw_caution_hint = false;

    for _ in 0..500 {
        veh_x += veh_vx * dt;
        let summary = fleet.step(dt, [veh_x, veh_z], [veh_vx, 0.0], 2.0);
        assert!(
            summary.min_separation_m >= ABSOLUTE_MIN_SEPARATION_M,
            "separation breached safety floor: {}",
            summary.min_separation_m
        );
        if summary.yielding_count > 0 {
            saw_yield = true;
        }
        if summary.hud_hint == Some("Wildlife ahead — yielding")
            && summary.recommended_caution_speed_kmh.is_some()
        {
            saw_caution_hint = true;
        }
    }

    assert!(saw_yield, "expected actor to enter yielding state during head-on approach");
    assert!(saw_caution_hint, "expected caution speed and HUD hint during approach");
}

#[test]
fn minimum_separation_guaranteed_even_on_sudden_close_spawn() {
    let actor = WildlifeActor::new(
        "wombat-close",
        WildlifeKind::Wombat,
        vec![[0.0, 0.0], [15.0, 0.0], [15.0, 15.0], [0.0, 15.0]],
        0.0,
    );
    let vehicle_safety_radius_m = 2.4;
    let expected_min = (vehicle_safety_radius_m + actor.personal_buffer_m).max(ABSOLUTE_MIN_SEPARATION_M);
    let mut fleet = WildlifeFleet::new(vec![actor]);

    // Place vehicle directly on top of the actor's initial spline coordinate.
    for _ in 0..500 {
        let summary = fleet.step(0.05, [0.0, 0.0], [8.0, 0.0], vehicle_safety_radius_m);
        assert!(
            summary.min_separation_m >= expected_min - 1e-6,
            "expected >= {expected_min}, got {}",
            summary.min_separation_m
        );
        assert!(summary.min_separation_m >= ABSOLUTE_MIN_SEPARATION_M);
    }
}

#[test]
fn returns_to_calm_grazing_after_vehicle_passes() {
    let actor = WildlifeActor::new(
        "wren-creek",
        WildlifeKind::SuperbFairyWren,
        vec![[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]],
        0.0,
    );
    let mut fleet = WildlifeFleet::new(vec![actor]);

    // Trigger yielding with a close vehicle pass
    for _ in 0..40 {
        fleet.step(0.05, [2.0, 1.0], [10.0, 0.0], 2.0);
    }
    assert!(fleet.actors[0].yielding);
    assert!(!fleet.actors[0].calm_grazing);

    // Vehicle drives far away and parks
    for _ in 0..250 {
        fleet.step(0.1, [220.0, 220.0], [0.0, 0.0], 2.0);
    }

    let a = &fleet.actors[0];
    assert!(!a.yielding, "expected yielding to clear after vehicle left");
    assert!(a.calm_grazing, "expected actor to resume calm grazing");
    assert!(
        a.lateral_offset_m.abs() < 0.1,
        "expected lateral offset to settle near 0, got {}",
        a.lateral_offset_m
    );
}

#[test]
fn stationary_parked_camp_vehicle_far_away_leaves_wildlife_calm() {
    let mut fleet = WildlifeFleet::cotter_woodland_default();
    let summary = fleet.step(0.1, [900.0, 900.0], [0.0, 0.0], 2.5);
    assert_eq!(summary.yielding_count, 0);
    assert_eq!(summary.recommended_caution_speed_kmh, None);
    assert_eq!(summary.hud_hint, None);
    assert!(fleet.actors.iter().all(|a| a.calm_grazing && !a.yielding));
}

#[test]
fn fleet_default_covers_all_four_species_and_handles_edge_dt() {
    let mut fleet = WildlifeFleet::cotter_woodland_default();
    assert_eq!(fleet.actors.len(), 4);
    assert!(fleet.actors.iter().any(|a| a.kind == WildlifeKind::EasternGreyKangaroo));
    assert!(fleet.actors.iter().any(|a| a.kind == WildlifeKind::SuperbFairyWren));
    assert!(fleet.actors.iter().any(|a| a.kind == WildlifeKind::CrimsonRosella));
    assert!(fleet.actors.iter().any(|a| a.kind == WildlifeKind::Wombat));

    let summary_nan = fleet.step(f64::NAN, [0.0, 12.0], [0.0, 0.0], 2.0);
    assert!(summary_nan.nearest_wildlife_m.is_finite());
    assert!(summary_nan.min_separation_m >= ABSOLUTE_MIN_SEPARATION_M);
    assert!(summary_nan.nearest_kind.is_some());
}

#[test]
fn lateral_yield_chooses_consistent_corridor_side() {
    let left_actor = WildlifeActor::new(
        "left-side",
        WildlifeKind::CrimsonRosella,
        vec![[0.0, 5.0], [20.0, 5.0], [20.0, 25.0], [0.0, 25.0]],
        0.0,
    );
    let right_actor = WildlifeActor::new(
        "right-side",
        WildlifeKind::CrimsonRosella,
        vec![[0.0, -5.0], [20.0, -5.0], [20.0, -25.0], [0.0, -25.0]],
        0.0,
    );
    let mut fleet = WildlifeFleet::new(vec![left_actor, right_actor]);

    for _ in 0..30 {
        let summary = fleet.step(0.05, [-8.0, 0.0], [12.0, 0.0], 2.0);
        assert!(summary.min_separation_m >= ABSOLUTE_MIN_SEPARATION_M);
    }

    // Left-side actor should stay on +Z side, right-side actor on -Z side.
    assert!(fleet.actors[0].pos_enu[1] > 5.0);
    assert!(fleet.actors[1].pos_enu[1] < -5.0);
}
