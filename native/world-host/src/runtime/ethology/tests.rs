// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for `runtime::ethology` (`EthologyMobScheduler`, drift-free rational 60 Hz clock,
//! real DEM `OwnedNavMesh3D` funnel steering, live `.n3` cartridge parsing, solar-ephemeris
//! canopy radiative balance, and honest GPU wind uniform upload tracking).

use super::*;

#[test]
fn parses_macropus_and_monaro_n3_cartridges_and_audits_solar_radiative_conservation() {
    let p = parse_ethology_cartridge_n3(CANONICAL_COTTER_ETHOLOGY_N3);
    assert_eq!(p.cartridge_id, "macropus_giganteus_ethology.n3");
    assert_eq!(p.flora_cartridge_id, "monaro_flora_rules.n3");
    assert_eq!(p.max_posture_id, 7);
    assert_eq!(p.max_speed_q16, 131_072);
    assert_eq!(p.max_turn_q16, 65_536);
    assert_eq!(p.max_accel_q16, 32_768);
    assert_eq!(p.gust_alert_mm_s, 9_500);
    assert!(p.biomechanical_limits().is_valid());

    // Low grazing sun has higher Fresnel canopy albedo than overhead midday sun, and both conserve energy.
    let low = derive_canopy_radiative_bps(8.0, 0.10);
    let high = derive_canopy_radiative_bps(65.0, 0.10);
    assert!(low.0 > high.0);
    assert!(audit_monaro_radiative_balance(low.0, low.1, low.2));
    assert!(audit_monaro_radiative_balance(high.0, high.1, high.2));
    assert!(!audit_monaro_radiative_balance(4_000, 4_000, 3_000));
}

#[test]
fn ethology_mob_scheduler_runs_drift_free_60hz_without_double_stepping_or_truncating_throttled_frames() {
    let mut world = LivingEthologyWorld::new_cotter_default();
    let dem = |x: f64, z: f64| 541.0 + 0.04 * x - 0.02 * z + 0.35 * (x * 0.05).sin();
    assert_eq!(world.navmesh_polygon_count(), 0);
    world.ensure_live_dem_navmesh([-12.0, 22.0], &dem);
    assert!(world.navmesh_polygon_count() >= 64);

    let idx0 = world
        .ensure_actor("macropus-giganteus", 0, [-12.0, 22.0], 14.0, HABITAT_TERRESTRIAL_DRY, dem(-12.0, 22.0))
        .expect("spawn roo 0");
    let idx1 = world
        .ensure_actor("macropus-giganteus", 1, [-6.0, 18.0], 12.0, HABITAT_TERRESTRIAL_DRY, dem(-6.0, 18.0))
        .expect("spawn roo 1");
    assert_eq!((idx0, idx1), (0, 1));

    // Fast 120 Hz sub-frame (8.333 ms) must NOT double-step: 2 frames == exactly 1 rational 60 Hz tick!
    world.step_frame(1.0 / 120.0, [80.0, 80.0], [0.0, 0.0], false, &dem);
    assert_eq!(world.telemetry_snapshot(WindCohortEngine::new_monaro_default().telemetry_snapshot()).rational_60hz_ticks, 0);
    world.step_frame(1.0 / 120.0, [80.0, 80.0], [0.0, 0.0], false, &dem);
    assert_eq!(world.telemetry_snapshot(WindCohortEngine::new_monaro_default().telemetry_snapshot()).rational_60hz_ticks, 1);

    let start_pos0 = world.actors()[0].pos_xz;
    let mut wind = WindCohortEngine::new_monaro_default();
    // Advance 299 more 60 Hz frames -> total 300 ticks == exact 5_000_000 us.
    for _ in 0..299 {
        let wt = wind.step(1.0 / 60.0, None);
        world.step_frame(1.0 / 60.0, [80.0, 80.0], [0.0, 0.0], wt.gust_alert_active, &dem);
    }
    let snap = world.telemetry_snapshot(wind.telemetry_snapshot());
    assert_eq!(snap.rational_60hz_ticks, 300);
    assert_eq!(snap.elapsed_us, 5_000_000, "Rational60HzClock must be drift-free (5.000000 s)");
    assert!(snap.navmesh_built_from_live_dem);
    assert!(snap.cues_enqueued >= 4 && snap.cues_drained >= 4);
    assert!(!snap.frozen_ellipse_fallback);

    let moved_m = (world.actors()[0].pos_xz[0] - start_pos0[0])
        .hypot(world.actors()[0].pos_xz[1] - start_pos0[1]);
    assert!(moved_m > 1.0, "expected continuous navmesh movement, moved {moved_m:.3} m");
}

#[test]
fn monaro_westerly_gust_triggers_alert_and_gpu_wind_upload_flag_stays_false_until_portal_upload() {
    let mut wind = WindCohortEngine::new_monaro_default();
    let calm = wind.step(1.0 / 60.0, Some([2.0, 0.0]));
    assert!(!calm.gust_alert_active);
    assert!(!calm.biome_wind_uniform_updated, "must not claim GPU upload before portal upload");
    wind.mark_gpu_uploaded();
    let gust = wind.step(1.0 / 60.0, Some([12.5, 0.0]));
    assert!(gust.gust_alert_active);
    assert!(gust.biome_wind_uniform_updated);
    assert!(gust.max_cantilever_deflection_m > calm.max_cantilever_deflection_m * 3.0);

    // inject_wind_gust_mps must NOT manually advance rational_60hz_ticks (MAJOR #8).
    let before = current_ethology_telemetry().rational_60hz_ticks;
    let after = inject_wind_gust_mps(12.5);
    assert_eq!(after.rational_60hz_ticks, before);
    assert!(after.wind_cohorts.gust_alert_active);

    let mut world = LivingEthologyWorld::new_cotter_default();
    let dem = |_: f64, _: f64| 541.0;
    world
        .ensure_actor("macropus-giganteus", 0, [-12.0, 22.0], 14.0, HABITAT_TERRESTRIAL_DRY, 541.0)
        .expect("spawn sentinel roo");
    for _ in 0..130 {
        world.step_frame(1.0 / 60.0, [90.0, 90.0], [0.0, 0.0], true, &dem);
    }
    let snap = world.telemetry_snapshot(gust);
    assert!(snap.alarm_cascades_triggered >= 1);
    assert_eq!(world.actors()[0].active_posture, 1);
    assert_eq!(posture_to_clip(world.actors()[0].active_posture), "alert");
}
