// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Pure-Rust unit tests for 8-layer terrain splats, KTX2 SVT descriptors,
//! PROSPECT-D + SGGX `is_foliage` flags, and deterministic biome scatter slope filtering.

use super::*;

#[test]
fn splat_weights_sum_to_one_and_steep_cliffs_select_triplanar_granite() {
    let cases = [
        (0.2, 0.99, 0.95, 0.8, 0.0),    // submerged alluvial silt
        (12.0, 0.96, 0.45, 0.0, 0.0),   // valley tussock meadow
        (140.0, 0.92, 0.72, 0.0, 0.0),  // montane moss humus
        (850.0, 0.90, 0.40, 0.0, 0.0),  // subalpine heath
        (1850.0, 0.72, 0.30, 0.0, 0.2), // alpine scree
        (550.0, 0.35, 0.20, 0.0, 0.0),  // steep granite cliff
    ];
    for (elev, ny, moist, depth, rock) in cases {
        let w = compute_splat_weights_8(elev, ny, moist, depth, rock);
        let sum: f32 = w.iter().copied().sum();
        assert!(
            (sum - 1.0).abs() < 1e-4,
            "weights must sum to 1.0, got {sum} for case ({elev},{ny},{moist},{depth},{rock})"
        );
        assert!(w.iter().all(|v| v.is_finite() && *v >= 0.0));
    }

    let cliff_w = compute_splat_weights_8(550.0, 0.32, 0.35, 0.0, 0.0);
    assert!(
        cliff_w[6] > 0.65,
        "steep cliff must route to triplanar granite layer 6, got {:?}",
        cliff_w
    );

    let svt = default_terrain_svt_pyramid();
    assert!(svt.basis_uastc_ktx2);
    assert!(svt.texel_size_at_distance_m(12.0) <= 0.5);
    assert!(svt.texel_size_at_distance_m(100.0) <= 0.5);

    let (s03, s47) = build_splat_rgba_layers(
        &[10.0, 550.0, 12.0, 1850.0],
        &[[0.0, 0.98, 0.0], [0.92, 0.38, 0.0], [0.0, 0.95, 0.0], [0.4, 0.9, 0.0]],
        &[0.5, 0.3, 0.9, 0.2],
        &[0.0, 0.0, 0.4, 0.0],
        2,
        2,
    )
    .expect("valid 2x2 splat texture array");
    assert_eq!(s03.len(), 16);
    assert_eq!(s47.len(), 16);
}

#[test]
fn prospect_d_sggx_foliage_flags_and_deterministic_biome_scatter() {
    let eucalypt = build_foliage_optical_metadata(FoliagePresetKind::EucalyptCanopy, 0.15);
    assert!(eucalypt.is_foliage);
    assert_eq!(eucalypt.coverage_mode, 1);
    assert_ne!(eucalypt.flags_z_mask & 5, 0);
    assert!(eucalypt.wind_sway_enabled && eucalypt.translucency_enabled);
    assert!(eucalypt.prospect_d_refl_6band.iter().all(|v| v.is_finite() && *v > 0.0 && *v < 1.0));
    assert!(eucalypt.prospect_d_trans_6band.iter().all(|v| v.is_finite() && *v > 0.0 && *v < 1.0));

    let bark = build_foliage_optical_metadata(FoliagePresetKind::WoodyBarkOpaque, 0.0);
    assert!(!bark.is_foliage);
    assert_eq!(bark.coverage_mode, 0);
    assert_eq!(bark.flags_z_mask, 0);

    // 4x4 grid: row 0 steep cliff (must be rejected), row 1 dry flat meadow, row 2 deep water (rejected), row 3 riparian flat.
    let elevations = vec![
        50.0, 50.0, 50.0, 50.0,
        12.0, 12.0, 12.0, 12.0,
        -2.0, -2.0, -2.0, -2.0,
        10.0, 10.0, 10.0, 10.0,
    ];
    let normals = vec![
        [0.95, 0.30, 0.0], [0.95, 0.30, 0.0], [0.95, 0.30, 0.0], [0.95, 0.30, 0.0],
        [0.0, 0.99, 0.0],  [0.0, 0.99, 0.0],  [0.0, 0.99, 0.0],  [0.0, 0.99, 0.0],
        [0.0, 0.99, 0.0],  [0.0, 0.99, 0.0],  [0.0, 0.99, 0.0],  [0.0, 0.99, 0.0],
        [0.0, 0.97, 0.0],  [0.0, 0.97, 0.0],  [0.0, 0.97, 0.0],  [0.0, 0.97, 0.0],
    ];
    let moistures = vec![
        0.5, 0.5, 0.5, 0.5,
        0.4, 0.4, 0.4, 0.4,
        1.0, 1.0, 1.0, 1.0,
        0.72, 0.72, 0.72, 0.72,
    ];
    let depths = vec![
        0.0, 0.0, 0.0, 0.0,
        0.0, 0.0, 0.0, 0.0,
        1.8, 1.8, 1.8, 1.8,
        0.0, 0.0, 0.0, 0.0,
    ];
    let rules = default_groundcover_rules();
    let run_a = scatter_biome_instances(&elevations, &normals, &moistures, &depths, 4, 4, [0.0, 0.0], 4.0, 2026, &rules, 64);
    let run_b = scatter_biome_instances(&elevations, &normals, &moistures, &depths, 4, 4, [0.0, 0.0], 4.0, 2026, &rules, 64);
    assert_eq!(run_a, run_b, "biome scatter must be strictly deterministic");
    assert!(!run_a.is_empty());
    for inst in &run_a {
        assert!(inst.slope_cos_y >= 0.76, "steep cliff cell must be filtered out");
        assert!(inst.position_xyz[1] > 0.0, "deep water cell must be filtered out");
        assert!(inst.is_foliage && inst.optical.is_foliage);
    }
}
