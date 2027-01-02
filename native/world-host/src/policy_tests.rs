//! Unit tests for `policy.rs`, live `scene3d.terrain_height` host dispatch, and VibeScript 0.2 `ui_theme()`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use serde_json::json;

#[test]
fn vibe_camera_evaluates_without_shadowing_and_queries_live_terrain_mesh() {
    let realm_src = include_str!("../../../site/realms/public-field-atlas.vibe");
    let mut host = PoetSnapshot::default();
    let cam = json!({
        "yaw": 0.63275,
        "pitch": 0.17555,
        "zoom": 18.8915,
        "target": [-22.0, 5.490921689, 28.0]
    });
    for ev in [
        json!({"kind": "orbit", "dx": 42.0, "dy": -18.0}),
        json!({"kind": "pan", "dx": -65.0, "dy": 50.0}),
        json!({"kind": "zoom", "dx": 0.0, "dy": -120.0}),
    ] {
        let args = [cam.clone(), ev];
        let evaluated = evaluate(&mut host, realm_src, "input_camera", &args).expect("eval");
        assert!(evaluated["yaw"].as_f64().unwrap().is_finite());
        assert!(evaluated["pitch"].as_f64().unwrap().is_finite());
        assert!(evaluated["zoom"].as_f64().unwrap().is_finite());
        assert_eq!(evaluated["target"].as_array().unwrap().len(), 3);
    }

    // Verify scene3d.terrain_height queries the resident .10d mesh when mounted.
    crate::terrain_grid::register_test_terrain_mesh(
        vec![
            [-10.0, 42.0, -10.0],
            [10.0, 42.0, -10.0],
            [10.0, 42.0, 10.0],
            [-10.0, 42.0, 10.0],
        ],
        vec![[0, 1, 2], [0, 2, 3]],
    );
    let q_src = "module live_h;\npure fn h(x: f64, z: f64) -> f64 { return scene3d.terrain_height(x, z, -1.0); }\npure fn n(x: f64, z: f64) -> List { return scene3d.terrain_normal(x, z); }\n";
    let h_in = evaluate(&mut host, q_src, "h", &[json!(0.0), json!(0.0)]).unwrap();
    let h_out = evaluate(&mut host, q_src, "h", &[json!(50.0), json!(50.0)]).unwrap();
    let n_in = evaluate(&mut host, q_src, "n", &[json!(0.0), json!(0.0)]).unwrap();
    crate::terrain_grid::clear_active_terrain_for_test();

    assert!((h_in.as_f64().unwrap() - 42.0).abs() < 1e-4);
    assert!((h_out.as_f64().unwrap() - (-1.0)).abs() < 1e-4);
    assert!((n_in[1].as_f64().unwrap() - 1.0).abs() < 1e-4);
}

#[test]
fn vibescript_ui_theme_evaluates_daylight_sky_svg_across_realm_modules() {
    let mut host = PoetSnapshot::default();
    for (name, src) in [
        (
            "public-field-atlas.vibe",
            include_str!("../../../site/realms/public-field-atlas.vibe"),
        ),
        (
            "cotter-community-grounds.vibe",
            include_str!("../../../site/realms/cotter-community-grounds.vibe"),
        ),
        (
            "field-studio-camp.vibe",
            include_str!("../../../site/realms/field-studio-camp.vibe"),
        ),
        (
            "heliosphere-tour.vibe",
            include_str!("../../../site/realms/heliosphere-tour.vibe"),
        ),
        (
            "history-exhibit-01/field-study.vibe",
            include_str!("../../../site/world/history-exhibit-01/field-study.vibe"),
        ),
        (
            "world/field-study.vibe",
            include_str!("../../../site/world/field-study.vibe"),
        ),
        (
            "world/terrain-proof.vibe",
            include_str!("../../../site/world/terrain-proof.vibe"),
        ),
    ] {
        let theme = evaluate(&mut host, src, "ui_theme", &[])
            .unwrap_or_else(|e| panic!("{name} ui_theme failed: {e}"));
        assert_eq!(theme["kind"], "ui.theme", "{name}");
        assert_eq!(theme["blank_surface"], "daylight-sky", "{name}");
        let svg = theme["tile_svg"].as_str().expect("tile_svg string");
        assert!(svg.starts_with("<svg"), "{name}");
        assert!(svg.contains("#5c94dc"), "{name}");
        assert!(svg.contains("rgba(255,255,255,0.16)"), "{name}");
    }

    let tod_src = include_str!("../../../site/world/time-of-day.vibe");
    let dusk = evaluate(&mut host, tod_src, "atmosphere_preset", &[json!("dusk")])
        .expect("time-of-day dusk");
    assert_eq!(dusk["preset"], "dusk");
    assert_eq!(dusk["auto_headlights"], true);

    let rig_src = include_str!("../../../data/ewm/cartridges/cotter-realism-rig.vibe");
    assert_eq!(evaluate(&mut host, rig_src, "techniques_active", &[]).unwrap(), 36);
    assert_eq!(evaluate(&mut host, rig_src, "aces_filmic_enabled", &[]).unwrap(), true);
}

#[test]
fn vibescript_hud_layout_solves_four_viewports_and_live_source_edits() {
    let src = include_str!("../../../site/world/hud-layout.vibe");
    let mut host = PoetSnapshot::default();
    let patch_val = |batch: &Json, id: &str, prop: &str| -> Option<Json> {
        batch["patches"].as_array()?.iter().find_map(|p| {
            (p["target_id"].as_str() == Some(id) && p["property"].as_str() == Some(prop))
                .then(|| p["value"].clone())
        })
    };
    for (vw, vh, status_h, expect_minimap) in [
        (1440.0, 900.0, 44.0, "block"),
        (1024.0, 768.0, 44.0, "block"),
        (390.0, 844.0, 98.0, "none"),
        (844.0, 390.0, 56.0, "none"),
    ] {
        let ctx = json!({
            "vw": vw, "vh": vh, "safe_bottom": 0.0, "header_h": 46.0,
            "dock_w": 360.0, "dock_h": 62.0, "explorer_w": 220.0, "explorer_h": 34.0,
            "compass_w": 240.0, "compass_h": 30.0, "mode_bar_h": 40.0,
            "status_w": vw - 24.0, "status_h": status_h, "status_visible": true,
            "prompt_w": 220.0, "prompt_h": 52.0, "prompt_open": true,
            "clean_view": false, "diag": false, "drive_mode": false, "active_input": "touch",
            "is_touch": true, "active_movement": false, "flying": false, "embed_mode": false,
            "reduced_motion": false, "historical_realm": false, "history_drawer_open": false,
            "star_taxi_minimized": false,
        });
        let batch = evaluate(&mut host, src, "hud_layout", &[ctx]).expect("hud_layout eval");
        assert_eq!(batch["op"], "ui.patch_batch");
        assert!(batch["patches"].as_array().unwrap().len() >= 20);
        assert_eq!(patch_val(&batch, "native-minimap", "display").unwrap(), expect_minimap);
        if expect_minimap == "block" {
            let dock_top = patch_val(&batch, "native-explore-dock", "top").unwrap().as_f64().unwrap();
            let compass_top = patch_val(&batch, "native-compass-scale", "top").unwrap().as_f64().unwrap();
            assert!(
                compass_top >= dock_top + 62.0 + 7.5,
                "vw={vw} dock_top={dock_top} compass_top={compass_top}"
            );
            assert_eq!(patch_val(&batch, "native-minimap", "left").unwrap(), "auto");
            assert_eq!(patch_val(&batch, "native-minimap", "right").unwrap(), "14px");
        }
        assert_eq!(patch_val(&batch, "native-asset-pill", "display").unwrap(), "none");
        let status_b = patch_val(&batch, "native-world-status", "bottom").unwrap().as_f64().unwrap();
        let prompt_b = patch_val(&batch, "native-context-prompt", "bottom").unwrap().as_f64().unwrap();
        assert!(
            prompt_b >= status_b + status_h + 8.0 - 0.5,
            "vw={vw} status_b={status_b} status_h={status_h} prompt_b={prompt_b}"
        );
    }

    let ctx = json!({
        "vw": 390.0, "vh": 844.0, "safe_bottom": 0.0, "header_h": 46.0,
        "dock_w": 360.0, "dock_h": 62.0, "explorer_w": 220.0, "explorer_h": 34.0,
        "compass_w": 240.0, "compass_h": 30.0, "mode_bar_h": 40.0,
        "status_w": 366.0, "status_h": 60.0, "status_visible": true,
        "prompt_w": 220.0, "prompt_h": 48.0, "prompt_open": true,
        "clean_view": false, "diag": false, "drive_mode": false, "active_input": "touch",
        "is_touch": true, "active_movement": false, "flying": false, "embed_mode": false,
        "reduced_motion": false, "historical_realm": false, "history_drawer_open": false,
        "star_taxi_minimized": false,
    });
    let base = evaluate(&mut host, src, "hud_layout", &[ctx.clone()]).unwrap();
    let tweaked_src = src.replace("let prompt_gap = 8.0;", "let prompt_gap = 24.0;");
    let tweaked = evaluate(&mut host, &tweaked_src, "hud_layout", &[ctx]).unwrap();
    let b0 = patch_val(&base, "native-context-prompt", "bottom").unwrap().as_f64().unwrap();
    let b1 = patch_val(&tweaked, "native-context-prompt", "bottom").unwrap().as_f64().unwrap();
    assert!((b1 - b0 - 16.0).abs() < 1.0, "b0={b0} b1={b1}");
}

#[test]
fn vibescript_hud_stylesheet_compiles_tokens_rules_and_reduced_motion() {
    let src = include_str!("../../../site/world/hud-style.vibe");
    let mut host = PoetSnapshot::default();
    let normal_ctx = json!({
        "vw": 1440.0, "vh": 900.0, "active_input": "mouse", "is_touch": false,
        "reduced_motion": false, "clean_view": false, "embed_mode": false,
        "diag": false, "historical_realm": false,
    });
    let normal = evaluate(&mut host, src, "hud_stylesheet", &[normal_ctx]).expect("hud_stylesheet normal");
    assert_eq!(normal["kind"], "ui.stylesheet");
    assert!(normal["rule_count"].as_u64().unwrap() >= 25);
    let css = normal["css_text"].as_str().unwrap();
    assert!(css.contains(":root{--vibe-"));
    assert!(css.contains("@keyframes stClockSpinSec"));
    assert!(!css.contains("#native-asset-drawer .ad-head"));

    let diag_rm_ctx = json!({
        "vw": 390.0, "vh": 844.0, "active_input": "touch", "is_touch": true,
        "reduced_motion": true, "clean_view": false, "embed_mode": false,
        "diag": true, "historical_realm": true,
    });
    let diag_rm = evaluate(&mut host, src, "hud_stylesheet", &[diag_rm_ctx]).expect("hud_stylesheet diag/rm");
    let css_rm = diag_rm["css_text"].as_str().unwrap();
    assert!(css_rm.contains("#native-asset-drawer .ad-head"));
    assert!(!css_rm.contains("@keyframes"));
    assert!(css_rm.contains("transition:none !important"));
    assert!(css_rm.contains("grid-template-columns:1fr;"));
}

#[test]
fn rig_workshop_vibe_evaluates_full_17_op_assembly_and_runtime_registry() {
    use crate::pack_host::dynamic_world::{DynamicWorldHost, LoadedVibeReceipt};
    use crate::pack_host::play_vehicles::workshop_vibe::{
        eval_workshop_drive, eval_workshop_initial, eval_workshop_step, is_workshop_vibe_loaded,
        set_live_workshop_vibe_source, RIG_WORKSHOP_MODULE_ID, RIG_WORKSHOP_VIBE_URL,
    };

    let src = include_str!("../../../site/world/rig-workshop.vibe");
    set_live_workshop_vibe_source(src.to_string());
    assert!(is_workshop_vibe_loaded());

    let mut dw = DynamicWorldHost::new();
    let probe = eval_workshop_initial(0.0).expect("workshop_initial(0.0)");
    dw.register_vibe_module(
        RIG_WORKSHOP_MODULE_ID,
        src.to_string(),
        LoadedVibeReceipt {
            owner_id: RIG_WORKSHOP_MODULE_ID.to_string(),
            url: RIG_WORKSHOP_VIBE_URL.to_string(),
            sha256: crate::pack_host::verified_digest::VerifiedSha256::compute(src.as_bytes())
                .to_hex(),
            bytes: src.len(),
            probe_fn: Some("workshop_initial".into()),
            probe_ok: true,
            probe_result: Some(probe.clone()),
        },
    );
    assert!(dw.vibe_sources.contains_key(RIG_WORKSHOP_MODULE_ID));

    // Fail-closed gate before opening bonnet or isolating power:
    let bad = eval_workshop_step(&probe, "drain").expect("eval drain");
    assert_eq!(bad["ok"], false);
    let wrong_op = eval_workshop_step(&probe, "unknown-op").expect("eval unknown");
    assert_eq!(wrong_op["ok"], false);

    // Complete cooling + protected solar assembly sequence on compact rig (0.0):
    let mut state = probe;
    for cmd in [
        "open",
        "isolate",
        "measure",
        "drain",
        "remove-hose",
        "remove-radiator",
        "install-compact",
        "install-hose",
        "fill",
        "controller",
        "fuse",
        "panel",
        "reconnect",
        "close",
        "test-cooling",
        "test-electrical",
    ] {
        let step = eval_workshop_step(&state, cmd)
            .unwrap_or_else(|e| panic!("workshop_step('{cmd}') failed: {e}"));
        assert_eq!(step["ok"], true, "cmd={cmd} rejected: {step}");
        state = step["state"].clone();
    }

    let drive = eval_workshop_drive(&state).expect("workshop_drive");
    assert!(drive.rig_roadworthy);
    assert!((drive.cooling_efficiency - 1.0).abs() < 1e-6);
    assert!(drive.solar_ready);
}

#[test]
fn statistics_sphere_vibe_enforces_honesty_policy_and_plural_claims() {
    let src = include_str!("../../../site/world/statistics-sphere.vibe");
    let mut host = PoetSnapshot::default();

    let hdr_ok = evaluate(
        &mut host,
        src,
        "verify_q42_header",
        &[json!(81.0), json!(52.0), json!(50.0), json!(4.0), json!(9910.0)],
    )
    .expect("verify_q42_header");
    assert_eq!(hdr_ok["verified"], true);

    // ContemporaryView in 2024 must halt fail-closed because ASGS_2021 publishedYear = 2025 > 2024:
    let contemp_2024 = evaluate(
        &mut host,
        src,
        "evaluate_standpoint",
        &[json!(2024.0), json!("ContemporaryView"), json!("compare")],
    )
    .expect("ContemporaryView 2024");
    assert_eq!(contemp_2024["outcome"], "si:FailClosedMissingInputs");
    assert_eq!(contemp_2024["halted_fail_closed"], true);
    assert_eq!(contemp_2024["present_day_substituted"], false);

    // RetrospectiveView in 2024 evaluates plural rival models A and B:
    let retro_2024 = evaluate(
        &mut host,
        src,
        "evaluate_standpoint",
        &[json!(2024.0), json!("RetrospectiveView"), json!("compare")],
    )
    .expect("RetrospectiveView 2024");
    assert_eq!(retro_2024["outcome"], "si:Evaluated");
    assert_eq!(retro_2024["edition"], "ASGS_2021");
    assert_eq!(retro_2024["observed_persons"], 4547.0);
    assert_eq!(retro_2024["plural_claims_coexisting"], true);
    assert!((retro_2024["model_a_index"].as_f64().unwrap() - 4547.0 * 0.025).abs() < 1e-6);
    assert!((retro_2024["model_b_index"].as_f64().unwrap() - 4547.0 * 0.032).abs() < 1e-6);

    // Regional demographic gate in 2018 selects ASGS_2016 and triggers >= 4,000 threshold:
    let gate_2018 = evaluate(
        &mut host,
        src,
        "evaluate_standpoint",
        &[json!(2018.0), json!("RetrospectiveView"), json!("gate")],
    )
    .expect("RetrospectiveView 2018 gate");
    assert_eq!(gate_2018["edition"], "ASGS_2016");
    assert_eq!(gate_2018["observed_persons"], 4912.0);
    assert_eq!(gate_2018["threshold_triggered"], true);
}

#[test]
fn world_vibe_host_handles_poiesis_and_eco_intent_actuation_capabilities_and_all_canonical_vibes_parse() {
    let mut host = PoetSnapshot::default();
    let act_src = r#"
module actuation_cap_probe;
requires [capability("capability.invoke")];

effect fn invoke_cap(cap_id: String, u: f64) -> Record {
    return capability.invoke(cap_id, {
        entity_iri: "https://ns.civics.au/entities/probe",
        u: u,
        v: 0.5,
        elevation_min_m: 100.0,
        elevation_max_m: 200.0
    });
}
"#;
    for cap_id in [
        "civics.commons.utility_state",
        "poiesis.camper.evaluate_winch_deploy",
        "biosphere.fauna.step_kinematics",
        "flora.wind_canopy_step",
        "fauna.macropod_gait_step",
        "geomorphic.sample_dem_and_soil",
        "hydrology.shallow_water_step",
        "cosmos.ephemeris_rotation",
        "spaceweather.field_state",
        "mycology.spore_hyphal_step",
        "humanoid.bipedal_gait_step",
    ] {
        let res = evaluate(&mut host, act_src, "invoke_cap", &[json!(cap_id), json!(0.4)])
            .unwrap_or_else(|e| panic!("capability {cap_id} failed in WorldVibeHost: {e}"));
        assert_eq!(res["acknowledged"], true, "{cap_id}");
        assert_eq!(res["ok"], true, "{cap_id}");
        assert_eq!(res["capability_id"], cap_id);
        assert_eq!(res["non_violent"], true, "{cap_id}");
    }

    // Verify all 29 canonical .vibe files in webizen-website (28 baseline + statistics-sphere.vibe) parse cleanly:
    let repo_root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let canonical_vibes = [
        "site/world/ambient-encounters.vibe",
        "site/world/craft-propulsion.vibe",
        "site/world/drive-simulation.vibe",
        "site/world/explorer-character.vibe",
        "site/world/field-study.vibe",
        "site/world/hud-layout.vibe",
        "site/world/hud-style.vibe",
        "site/world/rig-workshop.vibe",
        "site/world/statistics-sphere.vibe",
        "site/world/terrain-proof.vibe",
        "site/world/time-of-day.vibe",
        "site/world/history-exhibit-01/field-study.vibe",
        "site/realms/cotter-community-grounds.vibe",
        "site/realms/field-studio-camp.vibe",
        "site/realms/heliosphere-tour.vibe",
        "site/realms/public-field-atlas.vibe",
        "recipes/living-catchment.vibe",
        "data/publications/aaa-production/catchment.vibe",
        "data/publications/aaa-production/lettering.vibe",
        "data/publications/aaa-production/surface.vibe",
        "data/publications/aaa-production/tone.vibe",
        "data/publications/aaa/terrain-model-v2/reference-terrain-model.vibe",
        "data/ewm/packs/qualiadb-showcase/qualiadb-showcase.vibe",
        "data/ewm/packs/ecopunk-biosphere/ecopunk-biosphere.vibe",
        "data/ewm/packs/civics-welfare/civics-welfare.vibe",
        "data/ewm/ontologies/environment-resolver.vibe",
        "data/ewm/fields/light-field.vibe",
        "data/ewm/civics-grounds/zone.vibe",
        "data/ewm/cartridges/cotter-realism-rig.vibe",
    ];
    assert_eq!(canonical_vibes.len(), 29);
    for rel in canonical_vibes {
        let p = repo_root.join(rel);
        let src = std::fs::read_to_string(&p)
            .unwrap_or_else(|e| panic!("missing canonical .vibe {rel}: {e}"));
        load_cached_program(&src)
            .unwrap_or_else(|e| panic!("canonical .vibe {rel} failed to parse/typecheck: {e}"));
    }
}
