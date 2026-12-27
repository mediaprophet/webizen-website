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
        assert_eq!(theme["blank_surface"], "daylight-sky", "{name}");
        let svg = theme["tile_svg"].as_str().expect("tile_svg string");
        assert!(svg.starts_with("<svg"), "{name}");
        assert!(svg.contains("#5c94dc"), "{name}");
        assert!(svg.contains("rgba(255,255,255,0.16)"), "{name}");
    }
}
