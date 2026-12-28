// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for `runtime::ethology` (`EthologyMobScheduler`, rational 60 Hz clock,
//! `OwnedNavMesh3D` funnel steering, `macropus_ethology` & `monaro_flora` cartridges,
//! and Euler-Bernoulli GPU cohort wind sway).

use super::*;

#[test]
fn parses_macropus_and_monaro_n3_cartridges_and_audits_radiative_conservation() {
    let macropus_n3 = r#"
<qualia://p64/macropus-giganteus-ethology/v5>
    p64:maxPostureId 7 ;
    p64:maxSpeedQ16 131072 ;
    p64:maxTurnQ16 65536 ;
    p64:maxAccelQ16 32768 .
"#;
    let p = parse_ethology_cartridge_n3(macropus_n3);
    assert_eq!(p.max_posture_id, 7);
    assert_eq!(p.max_speed_q16, 131_072);
    assert_eq!(p.max_turn_q16, 65_536);
    assert_eq!(p.max_accel_q16, 32_768);
    assert!(p.biomechanical_limits().is_valid());

    assert!(audit_monaro_radiative_balance(1_850, 5_650, 2_200));
    assert!(!audit_monaro_radiative_balance(4_000, 4_000, 3_000));
}

#[test]
fn ethology_mob_scheduler_runs_drift_free_60hz_navmesh_cues_without_frozen_ellipses() {
    let mut world = LivingEthologyWorld::new_cotter_default();
    assert!(world.navmesh_polygon_count() >= 64);

    let idx0 = world
        .ensure_actor("macropus-giganteus", 0, [-12.0, 22.0], 14.0, HABITAT_TERRESTRIAL_DRY, 4.0)
        .expect("spawn roo 0");
    let idx1 = world
        .ensure_actor("macropus-giganteus", 1, [-6.0, 18.0], 12.0, HABITAT_TERRESTRIAL_DRY, 4.0)
        .expect("spawn roo 1");
    assert_eq!(idx0, 0);
    assert_eq!(idx1, 1);

    let start_pos0 = world.actors()[0].pos_xz;
    let mut wind = WindCohortEngine::new_monaro_default();

    // Advance exactly 300 frames at 1/60 s (= 5.000 s exact on Rational60HzClock).
    for _ in 0..300 {
        let wt = wind.step(1.0 / 60.0, None);
        world.step_frame(1.0 / 60.0, [80.0, 80.0], [0.0, 0.0], wt.gust_alert_active, |_, _| 4.0);
    }
    let snap = world.telemetry_snapshot(wind.telemetry_snapshot());
    assert_eq!(snap.rational_60hz_ticks, 300);
    assert_eq!(snap.elapsed_us, 5_000_000, "Rational60HzClock must be drift-free (5.000000 s)");
    assert_eq!(snap.active_individuals, 2);
    assert!(snap.cues_enqueued >= 4 && snap.cues_drained >= 4);
    assert!(snap.navmesh_paths_solved >= 2);
    assert!(!snap.frozen_ellipse_fallback);

    let moved_m = (world.actors()[0].pos_xz[0] - start_pos0[0])
        .hypot(world.actors()[0].pos_xz[1] - start_pos0[1]);
    assert!(
        moved_m > 1.0,
        "expected continuous navmesh movement via EthologyMobScheduler, moved only {moved_m:.3} m"
    );
}

#[test]
fn monaro_westerly_gust_triggers_ethology_alert_cascade_and_scales_cohort_cantilever_deflection() {
    let mut wind = WindCohortEngine::new_monaro_default();
    let calm = wind.step(1.0 / 60.0, Some([2.0, 0.0]));
    assert!(!calm.gust_alert_active);
    assert!(calm.biome_wind_uniform_updated);
    assert!(calm.max_cantilever_deflection_m > 0.0);

    // Trigger > 9.5 m/s westerly gust per `monaro_flora_rules.n3` `WesterlyGustAndAcousticAlert`.
    let gust = wind.step(1.0 / 60.0, Some([12.5, 0.0]));
    assert!(gust.gust_alert_active);
    assert!(gust.max_cantilever_deflection_m > calm.max_cantilever_deflection_m * 3.0);
    assert!(gust.total_flutter_energy_j > calm.total_flutter_energy_j * 5.0);

    let mut world = LivingEthologyWorld::new_cotter_default();
    world
        .ensure_actor("macropus-giganteus", 0, [-12.0, 22.0], 14.0, HABITAT_TERRESTRIAL_DRY, 4.0)
        .expect("spawn sentinel roo");
    // Step > 2.0 s so cue rate limiter admits the gust alert cue.
    for _ in 0..130 {
        world.step_frame(1.0 / 60.0, [90.0, 90.0], [0.0, 0.0], true, |_, _| 4.0);
    }
    let snap = world.telemetry_snapshot(gust);
    assert!(snap.alarm_cascades_triggered >= 1);
    assert_eq!(world.actors()[0].active_posture, 1);
    assert_eq!(posture_to_clip(world.actors()[0].active_posture), "alert");
}
