// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for logic-sequence macros, hitch proximity, steering, and biosphere helpers.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#[cfg(target_arch = "wasm32")]
use super::super::instruments::species::LocomotionClass;
use super::steer::parked_within_radius;
use super::types::{Action, Group, Norm, Stage, MAX_GROUPS, MAX_NORMS, MAX_STAGES};
use super::*;
use qualia_core_db::modalities::logic::{compile_norm_quin, OP_PERMIT};
use qualia_core_db::q_hash;
use vibe::animation::AnimationFamily;

fn test_live() -> Live {
    let family = AnimationFamily::from_name("physical_dynamics").expect("family");
    let mut live = Live {
        groups: [Group {
            id_hash: 0,
            delta: [0.; 3],
            origin: [0.; 3],
            scale: [1.; 3],
            travels_hitched: true,
            travels_unhitched: false,
        }; MAX_GROUPS],
        group_ids: std::array::from_fn(|_| String::new()),
        prefixes: std::array::from_fn(|_| String::new()),
        group_labels: std::array::from_fn(|_| String::new()),
        group_n: 3,
        stages: [Stage {
            trigger: 0,
            group: 0,
            follow: 0,
            duration_ms: 1,
            goal: 1.,
            clip: 0,
            fold: false,
        }; MAX_STAGES],
        stage_n: 3,
        norms: [Norm {
            quin: compile_norm_quin(0, OP_PERMIT, 0, 0, 0, 0, false),
            gate_defeater: false,
            unhitch_defeater: false,
            near_defeater: false,
        }; MAX_NORMS],
        norm_n: 0,
        actions: vec![
            Action {
                id: "hitch".into(),
                label: "Hitch".into(),
                uri: "urn:webizen:sequence:hitch".into(),
                trigger: "event:hitch".into(),
                message: "Hitching.".into(),
                about: vec!["gate".into(), "standing".into()],
            },
            Action {
                id: "unhitch".into(),
                label: "Unhitch".into(),
                uri: "urn:webizen:sequence:unhitch".into(),
                trigger: "event:unhitch".into(),
                message: "Unhitching.".into(),
                about: vec!["gate".into(), "walker".into()],
            },
            Action {
                id: "walk".into(),
                label: "Walk".into(),
                uri: "urn:webizen:sequence:walk".into(),
                trigger: "event:walk".into(),
                message: "Walking.".into(),
                about: vec!["walker".into()],
            },
        ],
        poses: [0.; MAX_GROUPS],
        goals: [0.; MAX_GROUPS],
        clocks: [0.; MAX_GROUPS],
        folds: [0.; MAX_GROUPS],
        fold_goals: [0.; MAX_GROUPS],
        fold_clocks: [0.; MAX_GROUPS],
        travel_from: [0.; 3],
        travel_to: [0.; 3],
        parked: [[0.; 3]; MAX_GROUPS],
        pose_travel: 1.,
        clock_travel: 0.,
        origin: [0.; 3],
        family,
        preset: "spring_settle".into(),
        party: 0,
        contract: 0,
        seq_hash: 1,
        topic: 1,
        travel_action: q_hash("urn:webizen:sequence:travel"),
        gate_group: 1,
        hitch_anchor: 0,
        follow_event: 0,
        panel_label: "Sequence".into(),
        forbid_message: "Not permitted.".into(),
        travel_message: "Travelling.".into(),
        travel_message_hitched: "Hitched travel.".into(),
        travel_message_unhitched: "Unhitched travel.".into(),
        hitch_radius_m: DEFAULT_HITCH_RADIUS_M,
        steer_mps: DEFAULT_STEER_MPS,
        keys: 0,
        pending_clips: [0; MAX_STAGES],
        pending_joints: [0; MAX_STAGES],
        pending_clip_n: 0,
        biosphere_clock_s: 0.0,
        dirty: true,
    };
    live.groups[0] = Group {
        id_hash: q_hash("group:standing"),
        delta: [0.; 3],
        origin: [0.; 3],
        scale: [1.; 3],
        travels_hitched: true,
        travels_unhitched: false,
    };
    live.groups[1] = Group {
        id_hash: q_hash("group:gate"),
        delta: [2., 0., 0.],
        origin: [0.; 3],
        scale: [1.; 3],
        travels_hitched: true,
        travels_unhitched: true,
    };
    live.groups[2] = Group {
        id_hash: q_hash("group:walker"),
        delta: [0.; 3],
        origin: [0.; 3],
        scale: [1.; 3],
        travels_hitched: true,
        travels_unhitched: true,
    };
    live.group_ids[0] = "standing".into();
    live.group_ids[1] = "gate".into();
    live.group_ids[2] = "walker".into();
    live.group_labels[0] = "Standing camp".into();
    live.group_labels[1] = "Gate".into();
    live.group_labels[2] = "Walker".into();
    live.prefixes[0] = "standing-".into();
    live.prefixes[1] = "gate-".into();
    live.prefixes[2] = "walk-".into();
    live.stages[0] = Stage {
        trigger: q_hash("event:hitch"),
        group: 1,
        follow: 0,
        duration_ms: 1,
        goal: 1.,
        clip: 0,
        fold: false,
    };
    live.stages[1] = Stage {
        trigger: q_hash("event:unhitch"),
        group: 1,
        follow: 0,
        duration_ms: 1,
        goal: 0.,
        clip: 0,
        fold: false,
    };
    live.stages[2] = Stage {
        trigger: q_hash("event:walk"),
        group: 2,
        follow: 0,
        duration_ms: 1,
        goal: 0.,
        clip: q_hash("walk_to_panels"),
        fold: false,
    };
    live
}

#[test]
fn hitch_radius_default_is_four_metres() {
    assert!((DEFAULT_HITCH_RADIUS_M - 4.0).abs() < f32::EPSILON);
    assert!(parked_within_radius(
        Some([0., 0., 0.]),
        Some([3., 0., 0.]),
        DEFAULT_HITCH_RADIUS_M
    ));
    assert!(!parked_within_radius(
        Some([0., 0., 0.]),
        Some([5., 0., 0.]),
        DEFAULT_HITCH_RADIUS_M
    ));
}

#[test]
fn unhitched_steer_skips_standing_groups() {
    let mut live = test_live();
    assert!(live.fire("unhitch", true).is_ok());
    let standing_before = live.overlay("standing-body", true);
    let gate_before = live.overlay("gate-body", true);
    assert!(live.steer_keydown("ArrowRight"));
    assert!(live.tick_steer(1000., true));
    live.tick(0., true);
    let standing_after = live.overlay("standing-body", true);
    let gate_after = live.overlay("gate-body", true);
    assert_eq!(standing_before, standing_after);
    assert!((gate_after[0] - gate_before[0]).abs() > 1.0);
    assert!(!live.hitch_near());
}

#[test]
fn hitched_named_place_moves_travels_hitched_groups() {
    let mut live = test_live();
    assert!(live.fire("hitch", true).is_ok());
    assert!(!live.steer_keydown("ArrowRight"));
    assert!(!live.tick_steer(1000., true));
    assert!(live.travel_to(20., 8., true).ok() == Some(true));
    live.tick(0., true);
    let standing = live.overlay("standing-body", true);
    let gate = live.overlay("gate-body", true);
    assert!((standing[0] - 20.).abs() < 0.01);
    assert!((standing[2] - 8.).abs() < 0.01);
    assert!((gate[0] - 22.).abs() < 0.01);
    assert_eq!(live.travel_status(), "Hitched travel.");
}

#[test]
fn hitch_when_far_is_refused_without_special_case_ids() {
    let mut live = test_live();
    assert!(live.fire("unhitch", true).is_ok());
    live.steer_keydown("d");
    live.tick_steer(4000., true);
    live.tick(0., true);
    assert!(!live.hitch_near());
    assert!(live.fire("hitch", true).is_err());
    assert!(live.poses[1] <= 0.01);
    live.keys = 0;
    live.steer_keydown("a");
    live.tick_steer(4000., true);
    live.tick(0., true);
    assert!(live.hitch_near());
    assert!(live.fire("hitch", true).is_ok());
    assert!(live.poses[1] >= 0.99);
}

#[test]
fn walk_stage_queues_clip_and_still_plays_translation() {
    let mut live = test_live();
    assert!(live.fire("walk", true).is_ok());
    let mut clips = [(0u64, 0u64); MAX_STAGES];
    let n = live.take_pending_clips(&mut clips);
    assert_eq!(n, 1);
    assert_eq!(clips[0].0, q_hash("group:walker"));
    assert_eq!(clips[0].1, q_hash("walk_to_panels"));
    assert!((live.goals[2] - 0.).abs() < f32::EPSILON);
    let n2 = live.take_pending_clips(&mut clips);
    assert_eq!(n2, 0);
}

#[test]
fn travel_copy_is_authored_not_hardcoded() {
    let mut live = test_live();
    assert_eq!(live.travel_status(), "Unhitched travel.");
    assert!(live.fire("hitch", true).is_ok());
    assert_eq!(live.travel_status(), "Hitched travel.");
}

#[test]
fn source_has_no_special_case_car_id() {
    let src = concat!(
        include_str!("mod.rs"),
        include_str!("types.rs"),
        include_str!("live.rs"),
        include_str!("loader.rs"),
        include_str!("steer.rs"),
        include_str!("triggers.rs"),
        include_str!("host_api.rs"),
        include_str!("biosphere.rs"),
    );
    let car = format!("if id == \"{}\"", "car");
    let chassis = format!("if id == \"{}\"", "chassis");
    assert!(!src.contains(&car));
    assert!(!src.contains(&chassis));
}

#[test]
fn actions_about_group_lists_authored_affordances() {
    let live = test_live();
    let gate: Vec<&str> = live
        .permitted_actions_about("gate")
        .iter()
        .map(|a| a.id.as_str())
        .collect();
    assert!(gate.contains(&"hitch"));
    assert!(gate.contains(&"unhitch"));
    assert!(!gate.contains(&"walk"));
    let walker: Vec<&str> = live
        .permitted_actions_about("walker")
        .iter()
        .map(|a| a.id.as_str())
        .collect();
    assert!(walker.contains(&"walk"));
    assert!(walker.contains(&"unhitch"));
    assert!(!walker.contains(&"hitch"));
    assert_eq!(live.group_id_for_asset("gate-body"), Some("gate"));
    assert_eq!(live.group_label_for("gate"), Some("Gate"));
}

#[test]
fn hitched_play_steer_moves_travelling_groups() {
    let mut live = test_live();
    assert!(live.fire("hitch", true).is_ok());
    assert!(!live.steer_keydown("ArrowRight"));
    live.keys = 0;
    let standing_before = live.overlay("standing-body", true);
    let gate_before = live.overlay("gate-body", true);
    assert!(live.steer_keydown_mode("d", true));
    assert!(live.tick_steer_mode(1000., true, true));
    live.tick(0., true);
    let standing_after = live.overlay("standing-body", true);
    let gate_after = live.overlay("gate-body", true);
    assert!((standing_after[0] - standing_before[0]).abs() > 1.0);
    assert!((gate_after[0] - gate_before[0]).abs() > 1.0);
    let focus = live.focus_world();
    assert!((focus[0] as f64 - standing_after[0]).abs() < 0.01);
}

#[test]
fn already_settled_follow_still_plays_hitch() {
    let mut live = test_live();
    live.stages[2].follow = q_hash("event:hitch");
    assert!(live.fire("walk", true).is_ok());
    assert!(live.poses[1] <= 0.01);
    live.tick(16., true);
    assert!(
        live.poses[1] >= 0.99,
        "walk-to-hitch at goal 0 must still follow into hitch"
    );
    assert!(live.gate_ready());
}

#[test]
fn fold_channel_scales_before_stow_translation() {
    let mut live = test_live();
    live.groups[0].scale = [0.4, 1., 1.];
    live.groups[0].delta = [0., 0.4, -4.];
    live.prefixes[0] = "solar-array-three".into();
    live.stages[0] = Stage {
        trigger: q_hash("event:fold_panels"),
        group: 0,
        follow: q_hash("event:stow_panels"),
        duration_ms: 1,
        goal: 1.,
        clip: 0,
        fold: true,
    };
    live.stages[1] = Stage {
        trigger: q_hash("event:stow_panels"),
        group: 0,
        follow: 0,
        duration_ms: 1,
        goal: 1.,
        clip: 0,
        fold: false,
    };
    live.stage_n = 2;
    assert!(live.play_trigger(q_hash("event:fold_panels"), true).is_ok());
    let folded = live.overlay_scale("solar-array-three--panel");
    let stow = live.overlay("solar-array-three--panel", true);
    assert!((folded[0] - 0.4).abs() < 0.01);
    assert!((folded[1] - 1.).abs() < 0.01);
    assert!(stow[2].abs() < 0.01, "fold must not translate yet");
    live.tick(16., true);
    let packed = live.overlay("solar-array-three--panel", true);
    assert!((packed[2] + 4.).abs() < 0.01);
    assert!((live.overlay_scale("solar-array-three--panel")[0] - 0.4).abs() < 0.01);
}

#[cfg(target_arch = "wasm32")]
#[test]
fn generic_fauna_loop_and_flora_wind_sway_advance_deterministically() {
    let mut live = test_live();
    live.tick(500., false);
    assert!(live.biosphere_clock_s > 0.49);
    let actors = vec![
        FaunaLoopActor {
            id: "inst-1".into(),
            locomotion_class: LocomotionClass::Saltatorial,
            seed: 101,
            site_vigor: 1.0,
            base_translation: [10.0, 4.0, -12.0],
        },
        FaunaLoopActor {
            id: "inst-2".into(),
            locomotion_class: LocomotionClass::Avian,
            seed: 202,
            site_vigor: 1.1,
            base_translation: [18.0, 9.5, -6.0],
        },
    ];
    let steps = live.step_biosphere_fauna(&actors, false);
    assert_eq!(steps.len(), 2);
    let wind = live.sample_flora_wind(
        42,
        [12.0, -8.0],
        &FloraWindConfig {
            natural_freq_hz: 0.66,
            crown_height_m: 20.0,
            wind_stress: 0.25,
        },
        false,
    );
    assert!(wind.iter().all(|v| v.is_finite()));
    let reduced_wind = live.sample_flora_wind(
        42,
        [12.0, -8.0],
        &FloraWindConfig {
            natural_freq_hz: 0.66,
            crown_height_m: 20.0,
            wind_stress: 0.25,
        },
        true,
    );
    assert_eq!(reduced_wind, [0.0, 0.0, 0.0]);
}

#[test]
fn camp_q42_and_field_study_vibe_execute_hitch_unhitch_and_about_group_sparql() {
    use super::super::knowledge;
    use qualia_core_db::vibe_host::PoetSnapshot;
    use std::path::PathBuf;

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let camp_bytes = std::fs::read(root.join("data/ewm/camp.q42")).expect("data/ewm/camp.q42");
    let vibe_src =
        std::fs::read_to_string(root.join("site/world/field-study.vibe")).expect("field-study.vibe");

    let mut host = PoetSnapshot::live();
    let quins = knowledge::admit(&mut host, &camp_bytes, "/data/ewm/camp.q42", "camp")
        .expect("admit camp.q42");
    assert!(quins > 40);

    let sparql_q = knowledge::actions_about_group_query("car").expect("valid group query");
    let sparql_res = knowledge::sparql(&mut host, &sparql_q).expect("sparql executes");
    let action_iris = knowledge::sparql_iris(&host, &sparql_res, 0);
    assert!(
        !action_iris.is_empty(),
        "SPARQL actions_about_group_query('car') must return real admitted camp actions"
    );

    let mut live = Live::from_world(&mut host, &vibe_src).expect("Live::from_world executes camp_rig");
    assert!((live.hitch_radius_m() - 4.0).abs() < 1e-5);
    assert!(!live.actions().is_empty());

    // Execute pack_up -> unhitch -> steer far (> 4.0 m) -> hitch refused when far!
    let _ = live.fire("pack_up", true);
    for _ in 0..8 {
        live.tick(50.0, true);
    }
    live.fire("unhitch", true).expect("unhitch permitted after pack_up");
    assert!(live.steer_keydown("w"));
    assert!(live.tick_steer(1500.0, true));
    assert!(!live.hitch_near(), "car steered > 4 m away must not be hitch_near");
    assert!(
        live.fire("hitch", true).is_err(),
        "hitch must fail closed via deontic/proximity check when parked far"
    );
}
