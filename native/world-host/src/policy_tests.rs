//! Unit tests for `policy.rs` including VibeScript 0.2 `ui_theme()` Tron grid verification.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;

#[test]
fn fast_realm_camera_contract_matches_vibe_interpreter_and_caches_custom_programs() {
    let realm_src = include_str!("../../../site/realms/public-field-atlas.vibe");
    assert!(is_standard_realm_camera_contract(realm_src));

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
        let fast = evaluate(&mut host, realm_src, "input_camera", &args).expect("fast eval");
        let interp = from_vibe(
            host.eval_fn(
                realm_src,
                "input_camera",
                args.iter().map(into_vibe).collect(),
            )
            .expect("vibe eval"),
        )
        .expect("from_vibe");
        for k in ["yaw", "pitch", "zoom"] {
            let a = fast[k].as_f64().unwrap();
            let b = interp[k].as_f64().unwrap();
            assert!((a - b).abs() < 1e-9, "mismatch on {k}: {a} vs {b}");
        }
        for idx in 0..3 {
            let a = fast["target"][idx].as_f64().unwrap();
            let b = interp["target"][idx].as_f64().unwrap();
            assert!((a - b).abs() < 1e-9, "mismatch on target[{idx}]: {a} vs {b}");
        }
    }

    let fit_args = [cam, json!(0.45)];
    let fast_fit = evaluate(&mut host, realm_src, "fit_view", &fit_args).expect("fast fit");
    let interp_fit = from_vibe(
        host.eval_fn(
            realm_src,
            "fit_view",
            fit_args.iter().map(into_vibe).collect(),
        )
        .expect("vibe fit"),
    )
    .expect("from_vibe fit");
    assert!(
        (fast_fit["zoom"].as_f64().unwrap() - interp_fit["zoom"].as_f64().unwrap()).abs() < 1e-9
    );

    let custom_src = "module custom_test;\npure fn add_pair(a: f64, b: f64) -> f64 { return a + b; }\n";
    let sum1 = evaluate(&mut host, custom_src, "add_pair", &[json!(2.5), json!(3.5)]).unwrap();
    let sum2 = evaluate(&mut host, custom_src, "add_pair", &[json!(10.0), json!(4.25)]).unwrap();
    assert_eq!(sum1.as_f64(), Some(6.0));
    assert_eq!(sum2.as_f64(), Some(14.25));
}

#[test]
fn vibescript_ui_theme_evaluates_tron_grid_svg_across_realm_modules() {
    let mut host = PoetSnapshot::default();
    for (name, src) in [
        (
            "public-field-atlas.vibe",
            include_str!("../../../site/realms/public-field-atlas.vibe"),
        ),
        (
            "history-exhibit-01/field-study.vibe",
            include_str!("../../../site/world/history-exhibit-01/field-study.vibe"),
        ),
        (
            "world/field-study.vibe",
            include_str!("../../../site/world/field-study.vibe"),
        ),
    ] {
        let theme = evaluate(&mut host, src, "ui_theme", &[])
            .unwrap_or_else(|e| panic!("{name} ui_theme failed: {e}"));
        assert_eq!(theme["kind"], "ui.theme", "{name}");
        assert_eq!(theme["blank_surface"], "tron-grid", "{name}");
        let svg = theme["tile_svg"].as_str().expect("tile_svg string");
        assert!(svg.starts_with("<svg"), "{name}");
        assert!(svg.contains("#02060d"), "{name}");
        assert!(svg.contains("rgba(0,229,255,0.24)"), "{name}");
    }
}
