// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for InstanceState64 phenotype derivation, slope-conforming root burial, and culling.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::slope_root::*;
use super::state64::*;
use super::types::*;

#[test]
fn instance_state64_is_exact_64_bytes_repr_c() {
    assert_eq!(std::mem::size_of::<InstanceState64>(), 64);
    assert_eq!(std::mem::align_of::<InstanceState64>(), 8);
}

#[test]
fn derive_placement_from_state64_is_deterministic_and_produces_unit_quaternion() {
    let state =
        InstanceState64::new(0x0123_4567_89ab_cdef, 0.85, 1.15, 1.05, [0.2, 0.1, 0.0, 0.05]);
    let p1 = derive_placement_from_state64([120.5, 4.25, -240.0], &state);
    let p2 = derive_placement_from_state64([120.5, 4.25, -240.0], &state);
    assert_eq!(p1, p2);
    assert_eq!(p1.id, "inst-0123456789abcdef");
    assert_eq!(p1.translation, [120.5, 4.25, -240.0]);

    let q = p1.rotation;
    assert!(q.iter().all(|v| v.is_finite()));
    let norm = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    assert!(
        (norm - 1.0).abs() < 1e-12,
        "expected unit quaternion, got norm={norm}"
    );
    assert!(p1.scale.iter().all(|v| v.is_finite() && *v >= 0.15));
}

#[test]
fn distinct_seeds_yield_unique_individuals_and_ontogenetic_height_scales_monotonically() {
    let sapling = InstanceState64::new(42, 0.05, 1.0, 1.0, [0.0; 4]);
    let mature = InstanceState64::new(42, 1.0, 1.0, 1.0, [0.0; 4]);
    let p_sapling = derive_placement_from_state64([0.0, 0.0, 0.0], &sapling);
    let p_mature = derive_placement_from_state64([0.0, 0.0, 0.0], &mature);

    assert_eq!(p_sapling.rotation, p_mature.rotation);
    assert!(
        p_mature.scale[1] > p_sapling.scale[1] * 1.8,
        "expected mature height ({}) >> sapling height ({})",
        p_mature.scale[1],
        p_sapling.scale[1]
    );

    let mut ids = std::collections::BTreeSet::new();
    let mut rotations = Vec::new();
    for seed in 1u64..=200 {
        let st = InstanceState64::new(seed, 0.6, 1.0, 1.0, [0.15, 0.1, 0.05, 0.0]);
        let p = derive_placement_from_state64([(seed as f32) * 3.0 - 300.0, 0.0, 0.0], &st);
        assert!(ids.insert(p.id.clone()));
        rotations.push(p.rotation);
    }
    assert_eq!(ids.len(), 200);
    assert_ne!(rotations[0], rotations[1]);
    assert_ne!(rotations[1], rotations[2]);
}

#[test]
fn derive_placement_sanitizes_non_finite_inputs() {
    let bad = InstanceState64::new(999, f32::NAN, f32::INFINITY, -5.0, [f32::NAN; 4]);
    let p = derive_placement_from_state64([f32::NAN, 1.0, f32::NEG_INFINITY], &bad);
    assert!(p.translation.iter().all(|v| v.is_finite()));
    assert!(p.rotation.iter().all(|v| v.is_finite()));
    assert!(p.scale.iter().all(|v| v.is_finite() && *v >= 0.15));
}

#[test]
fn slope_conforming_root_burial_keeps_root_top_below_ground_on_25_deg_slope() {
    let slope_deg = 25.0_f64;
    let slope_rad = slope_deg.to_radians();
    let normal = [slope_rad.sin() as f32, slope_rad.cos() as f32, 0.0_f32];
    let ground_pos = [42.0_f32, 488.5_f32, -15.0_f32];
    let root_radius_m = 3.2_f32;

    let root = compute_slope_conforming_root_transform(
        ground_pos,
        normal,
        root_radius_m,
        slope_rad as f32,
    );

    let rotated_up = rotate_vec_by_quat(root.root_rotation, [0.0, 1.0, 0.0]);
    for i in 0..3 {
        assert!(
            (rotated_up[i] - root.terrain_normal[i]).abs() < 1e-9,
            "rotated up[{i}] = {}, expected normal[{i}] = {}",
            rotated_up[i],
            root.terrain_normal[i]
        );
    }

    let steep_margin = slope_rad.tan().min(1.8) * (root_radius_m as f64) * 0.35;
    let expected_sink = slope_rad.sin() * (root_radius_m as f64) + steep_margin + DEFAULT_ROOT_SOIL_COVER_M;
    assert!((root.sink_depth_m - expected_sink).abs() < 1e-6);

    let [nx, ny, nz] = root.terrain_normal;
    for step in 0..32 {
        let theta = (step as f64) * std::f64::consts::TAU / 32.0;
        let local_pt = [
            (root_radius_m as f64) * theta.cos(),
            0.0,
            (root_radius_m as f64) * theta.sin(),
        ];
        let offset = rotate_vec_by_quat(root.root_rotation, local_pt);
        let root_top_y = root.root_translation[1] + offset[1];
        let local_ground_y = (ground_pos[1] as f64) - (nx * offset[0] + nz * offset[2]) / ny;
        assert!(
            root_top_y <= local_ground_y - DEFAULT_ROOT_SOIL_COVER_M + 1e-6,
            "step {step}: root_top_y ({root_top_y}) poked above sloped ground_y ({local_ground_y})"
        );
        assert!(
            root_top_y <= (ground_pos[1] as f64) - DEFAULT_ROOT_SOIL_COVER_M + 1e-6,
            "step {step}: root_top_y ({root_top_y}) exceeded stem base ground_y ({})",
            ground_pos[1]
        );
    }

    let trunk_state = InstanceState64::new(0xBEEF, 0.9, 1.1, 1.0, [0.0; 4]);
    let trunk = derive_placement_from_state64(ground_pos, &trunk_state);
    let trunk_up = rotate_vec_by_quat(trunk.rotation, [0.0, 1.0, 0.0]);
    assert!(
        trunk_up[1] > 0.99,
        "above-ground trunk must stay nearly vertical (geotropic), got up.y={}",
        trunk_up[1]
    );
}

#[test]
fn bury_rhizosphere_keeps_plate_under_slope_and_trunk_vertical() {
    let slope_rad = 25.0_f64.to_radians();
    let normal = [slope_rad.sin() as f32, slope_rad.cos() as f32, 0.0_f32];
    let trunk = Placement {
        id: "eucalyptus-blakelyi-42".into(),
        translation: [12.0, 8.5, -4.0],
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [1.1, 1.2, 1.0],
    };
    let snapped = snap_trunk_to_soil(&trunk, 8.5);
    assert!((snapped.translation[1] - 8.5).abs() < 1e-12);
    let trunk_up = rotate_vec_by_quat(snapped.rotation, [0.0, 1.0, 0.0]);
    assert!(trunk_up[1] > 0.99, "trunk stays geotropic");

    let root = bury_rhizosphere_placement(&snapped, normal, slope_rad as f32);
    assert!(root.id.ends_with("-rhizo"));
    assert!(
        root.translation[1] < snapped.translation[1] - 0.05,
        "root plate must sink below stem base"
    );
    let radius = root_plate_radius_m(snapped.scale) as f64;
    let [nx, ny, nz] = compute_slope_conforming_root_transform(
        [
            snapped.translation[0] as f32,
            snapped.translation[1] as f32,
            snapped.translation[2] as f32,
        ],
        normal,
        radius as f32,
        slope_rad as f32,
    )
    .terrain_normal;
    for step in 0..16 {
        let theta = (step as f64) * std::f64::consts::TAU / 16.0;
        let local_pt = [radius * theta.cos(), 0.0, radius * theta.sin()];
        let offset = rotate_vec_by_quat(root.rotation, local_pt);
        let root_top_y = root.translation[1] + offset[1];
        let local_ground_y = snapped.translation[1] - (nx * offset[0] + nz * offset[2]) / ny;
        assert!(
            root_top_y <= local_ground_y - DEFAULT_ROOT_SOIL_COVER_M + 1e-5,
            "root rim poked above soil at step {step}"
        );
    }
}

#[test]
fn stowed_scale_culls_point_zero_one_meshes_while_keeping_valid_instances() {
    assert!(is_stowed_scale([0.0, 0.0, 0.0]));
    assert!(is_stowed_scale([0.001, 0.001, 0.001]));
    assert!(is_stowed_scale([0.01, 0.01, 0.01]));
    assert!(is_stowed_scale([-0.01, 1.0, 1.0]));
    assert!(!is_stowed_scale([0.15, 0.15, 0.15]));
    assert!(!is_stowed_scale([1.0, 1.0, 1.0]));
}

#[test]
fn upload_index_cache_key_detects_part_and_span_changes() {
    let k0 = upload_index_cache_key(12, 48_000, 96_000);
    assert_eq!(k0, upload_index_cache_key(12, 48_000, 96_000));
    assert_ne!(k0, upload_index_cache_key(13, 48_000, 96_000));
    assert_ne!(k0, upload_index_cache_key(12, 48_300, 96_000));
    assert_ne!(k0, upload_index_cache_key(12, 48_000, 99_000));
}
