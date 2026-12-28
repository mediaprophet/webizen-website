//! Unit tests for proximity scheduler, stillness LODs, and ambient wildlife encounters.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::stream::selection::LodLevel;
use super::scheduler::SchedulerState;
use super::*;

#[test]
fn evaluates_vibe_policy_via_poet_snapshot_without_let_scraping() {
    let bare_let_src = r#"
        module ambient_encounters;
        let moving_horizon_m = 120.0;
        let magpie_slug = "must-not-be-scraped";
    "#;
    let p_bare = evaluate_vibe_policy(bare_let_src);
    assert_eq!(p_bare.moving_horizon_m, ProximityPolicy::default().moving_horizon_m);
    assert!(p_bare.magpie_slug.is_empty());

    let real_src = include_str!("../../../../../site/world/ambient-encounters.vibe");
    let p_real = evaluate_vibe_policy(real_src);
    assert_eq!(p_real.moving_horizon_m, 135.0);
    assert_eq!(p_real.idle_horizon_m, 340.0);
    assert_eq!(p_real.magpie_slug, "ambient-gymnorhina-family");
    assert_eq!(p_real.kangaroo_graze_slug, "ambient-macropus-graze");

    let fn_src = r#"
        module ambient_encounters;
        pure fn ambient_policy() -> Record {
            return {
                moving_horizon_m: 150.0,
                idle_horizon_m: 410.0,
                emerge_wildlife_after_s: 3.2,
                magpie_slug: "ambient-magpie-vibe-fn"
            };
        }
    "#;
    let p_fn = evaluate_vibe_policy(fn_src);
    assert_eq!(p_fn.moving_horizon_m, 150.0);
    assert_eq!(p_fn.idle_horizon_m, 410.0);
    assert!((p_fn.emerge_wildlife_after_s - 3.2).abs() < 1e-6);
    assert_eq!(p_fn.magpie_slug, "ambient-magpie-vibe-fn");
}

#[test]
fn stillness_expands_horizon_and_camera_pan_keeps_wildlife_calm() {
    let mut st = SchedulerState::default();
    // Moving briskly keeps phase = Moving and emergence = 0
    let s0 = st.step(0.1, [0.0, 4.0, 0.0], 0.0, 0.0, 3.0, false);
    assert_eq!(s0.phase, ActivityPhase::Moving);
    assert_eq!(s0.encounter_emergence, 0.0);
    assert_eq!(
        species_horizon_m(&s0.policy, s0.phase),
        s0.policy.moving_horizon_m
    );

    // Pause for 2.5 s -> Calm
    for _ in 0..25 {
        st.step(0.1, [1.0, 4.0, 0.0], 0.0, 0.0, 0.0, false);
    }
    let s_calm = st.snapshot();
    assert_eq!(s_calm.phase, ActivityPhase::Calm);
    assert!(s_calm.should_prefetch_wildlife);
    assert_eq!(
        species_horizon_m(&s_calm.policy, s_calm.phase),
        s_calm.policy.calm_horizon_m
    );

    // Pause another 3.0 s while panning the camera gently -> wildlife still emerges!
    let mut yaw = 0.0_f32;
    for _ in 0..30 {
        yaw += 0.02;
        st.step(0.1, [1.0, 4.0, 0.0], yaw, 0.0, 0.0, false);
    }
    let s_idle = st.snapshot();
    assert_eq!(s_idle.phase, ActivityPhase::Idle);
    assert!(s_idle.encounter_emergence > 0.15);
    assert_eq!(
        adjust_lod_for_activity(
            LodLevel::Lod1,
            9.5,
            s_idle.phase,
            &s_idle.policy,
            "tier-a",
            false
        ),
        LodLevel::Lod0
    );
    assert_eq!(
        adjust_lod_for_activity(
            LodLevel::Lod1,
            55.0,
            s_idle.phase,
            &s_idle.policy,
            "tier-a",
            false
        ),
        LodLevel::Lod2
    );

    // Sprinting startles wildlife into smooth retreat (not instant pop)
    let prev_e = s_idle.encounter_emergence;
    let s_startled = st.step(0.2, [2.0, 4.0, 0.0], yaw, 0.0, 4.5, false);
    assert!(s_startled.encounter_emergence < prev_e);
    assert!(s_startled.encounter_emergence > 0.0);
}

#[test]
fn ambient_encounter_places_kangaroos_and_magpie_family_on_dry_ground() {
    let mut st = SchedulerState::default();
    for _ in 0..80 {
        st.step(0.1, [-14.0, 4.4, 24.0], 0.0, 0.0, 0.0, false);
    }
    let snap = st.snapshot();
    assert!(snap.encounter_emergence > 0.5);
    let upd = compute_ambient_encounter_update(
        &snap,
        4.0,
        false,
        [-18.0, 25.0],
        [-18.0, 19.0],
        |_x, _z| 4.2,
    );
    assert!(upd.active);
    assert_eq!(upd.magpie_placements.len(), 4);
    assert_eq!(upd.roo_graze_placements.len(), 3);
    assert_eq!(upd.roo_play_placements.len(), 2);
    assert!(upd.magpie_placements[0].scale[0] > 0.8);
    assert!(upd.magpie_placements[2].scale[0] < upd.magpie_placements[0].scale[0]);
}

#[test]
fn bounding_kangaroos_lift_at_mid_hop_and_land_cleanly_in_stance_and_rest() {
    let mut st = SchedulerState::default();
    for _ in 0..120 {
        st.step(0.1, [-14.0, 4.4, 24.0], 0.0, 0.0, 0.0, false);
    }
    let snap = st.snapshot();
    assert!((snap.encounter_emergence - 1.0).abs() < 1e-6);

    let gy = 4.2_f64;
    // Mid-hop: hop_cycles = 3.66 => hop_u = (0.66 - 0.36) / 0.60 = 0.5
    let anim_mid_hop = 3.66 * 0.667 - 1.5;
    let upd_mid = compute_ambient_encounter_update(
        &snap,
        anim_mid_hop,
        false,
        [100.0, 100.0],
        [110.0, 110.0],
        |_x, _z| gy,
    );
    assert_eq!(upd_mid.roo_play_clip, "active");
    for p in &upd_mid.roo_play_placements {
        assert!(
            p.translation[1] - gy >= 0.45,
            "expected mid-hop lift >= 0.45 m, got {}",
            p.translation[1] - gy
        );
    }

    // Ground-contact stance during active hop cycle: hop_cycles = 3.15 => hop_u = 0.0
    let anim_stance = 3.15 * 0.667 - 1.5;
    let upd_stance = compute_ambient_encounter_update(
        &snap,
        anim_stance,
        false,
        [100.0, 100.0],
        [110.0, 110.0],
        |_x, _z| gy,
    );
    assert_eq!(upd_stance.roo_play_clip, "active");
    for p in &upd_stance.roo_play_placements {
        assert!(
            (p.translation[1] - gy).abs() < 1e-9,
            "expected stance y == gy, got diff {}",
            p.translation[1] - gy
        );
    }

    // Rest pause: play_cycle_frac = 10.0 / 14.0 >= 0.58 => play_hopping == false
    let upd_rest = compute_ambient_encounter_update(
        &snap,
        8.5,
        false,
        [100.0, 100.0],
        [110.0, 110.0],
        |_x, _z| gy,
    );
    assert_eq!(upd_rest.roo_play_clip, "rest");
    for p in &upd_rest.roo_play_placements {
        assert!(
            (p.translation[1] - gy).abs() < 1e-9,
            "expected rest y == gy, got diff {}",
            p.translation[1] - gy
        );
    }
}

#[test]
fn grazing_kangaroos_stay_planted_horizontally_during_stance() {
    let mut st = SchedulerState::default();
    // Step into mid-emergence (e < 0.99)
    for _ in 0..70 {
        st.step(0.1, [-14.0, 4.4, 24.0], 0.0, 0.0, 0.0, false);
    }
    let snap0 = st.snapshot();
    assert!(snap0.encounter_emergence > 0.2 && snap0.encounter_emergence < 0.8);

    // Both anim_s_0 and anim_s_1 lie in walk_idx = 2 stance (frac 0.02 -> 0.17, walk_u == 0.0)
    // with graze_walk_frac < 0.34.
    let anim_s_0 = 2.02 * 1.333 - 2.0;
    let dt = 0.20;
    let anim_s_1 = anim_s_0 + dt;

    let upd0 = compute_ambient_encounter_update(
        &snap0,
        anim_s_0,
        false,
        [100.0, 100.0],
        [110.0, 110.0],
        |_x, _z| 4.2,
    );
    let snap1 = st.step(dt, [-14.0, 4.4, 24.0], 0.0, 0.0, 0.0, false);
    assert!(snap1.encounter_emergence > snap0.encounter_emergence);
    let upd1 = compute_ambient_encounter_update(
        &snap1,
        anim_s_1,
        false,
        [100.0, 100.0],
        [110.0, 110.0],
        |_x, _z| 4.2,
    );
    for i in 0..3 {
        let dx = (upd1.roo_graze_placements[i].translation[0]
            - upd0.roo_graze_placements[i].translation[0])
            .abs();
        let dz = (upd1.roo_graze_placements[i].translation[2]
            - upd0.roo_graze_placements[i].translation[2])
            .abs();
        assert!(
            dx < 1e-6 && dz < 1e-6,
            "grazing kangaroo {i} slid horizontally during mid-emergence stance: dx={dx}, dz={dz}"
        );
    }

    // Also verify zero horizontal sliding once fully emerged (e == 1.0)
    for _ in 0..60 {
        st.step(0.1, [-14.0, 4.4, 24.0], 0.0, 0.0, 0.0, false);
    }
    let snap_full = st.snapshot();
    assert!((snap_full.encounter_emergence - 1.0).abs() < 1e-6);
    let upd_full_0 = compute_ambient_encounter_update(
        &snap_full,
        anim_s_0,
        false,
        [100.0, 100.0],
        [110.0, 110.0],
        |_x, _z| 4.2,
    );
    let upd_full_1 = compute_ambient_encounter_update(
        &snap_full,
        anim_s_1,
        false,
        [100.0, 100.0],
        [110.0, 110.0],
        |_x, _z| 4.2,
    );
    for i in 0..3 {
        let dx = (upd_full_1.roo_graze_placements[i].translation[0]
            - upd_full_0.roo_graze_placements[i].translation[0])
            .abs();
        let dz = (upd_full_1.roo_graze_placements[i].translation[2]
            - upd_full_0.roo_graze_placements[i].translation[2])
            .abs();
        assert!(
            dx < 1e-9 && dz < 1e-9,
            "grazing kangaroo {i} slid horizontally during fully-emerged stance: dx={dx}, dz={dz}"
        );
    }
}
