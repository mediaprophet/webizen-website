// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for computational world-grid GPU structs, seam math, and 5-ring toroidal clipmap.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::epistemic_grid::EpistemicConfidence;
use super::super::plenum_world::{
    m64_crc32c, PlenumWorld, WorldPos64, M64_CONTAINER_MAGIC, M64_MODE_STRATA_COLUMN,
};
use super::clipmap::*;
use super::gpu_types::*;
use qualia_core_db::domains::geospatial::terrain::M64StrataCell;

#[test]
fn gpu_structs_and_m64_reserved_roundtrip() {
    assert_eq!(core::mem::size_of::<SoilSpectralProfileGpu>(), 64);
    assert_eq!(core::mem::size_of::<TileInstance64>(), 64);
    assert_eq!(core::mem::size_of::<M64StrataCell>(), 64);

    let mut cell = M64StrataCell::default();
    m64_write_hydro_geomech(&mut cell, 2.85, 7.5, -14.0);
    let (wt, rc, pw) = m64_read_hydro_geomech(&cell);
    assert!((wt - 2.85).abs() < 1e-6);
    assert!((rc - 7.5).abs() < 1e-6);
    assert!((pw - (-14.0)).abs() < 1e-6);
}

#[test]
fn antisymmetric_seam_conservation_exact() {
    for grain in [0.05_f32, 0.25, 0.5, 0.78, 0.95] {
        for sharp in [0.15_f32, 0.22, 0.35, 0.65, 0.90] {
            let w_ab: f32 = seam_blend_weight_cpu(0.0, 1, 4, sharp, grain);
            let w_ba: f32 = seam_blend_weight_cpu(0.0, 4, 1, sharp, grain);
            assert!(
                ((1.0_f32 - w_ab) - w_ba).abs() < 1e-5,
                "seam conservation mismatch: w_ab={w_ab}, w_ba={w_ba}"
            );
        }
    }
}

#[test]
fn wgsl_passes_real_prism_parse_and_ir_validation() {
    use qualia_core_db::render::contract::parse_wgsl_bindings;
    use qualia_core_db::semantic_instruments::wgsl_bridge::{
        reference_qinst_capsules, validate_qinst_capsule_wgsl, WgslValidationSummary,
    };

    let validate_with_prism = |wgsl_src: &str, entry_point: &str| -> Result<WgslValidationSummary, String> {
        let mut spec = reference_qinst_capsules()
            .into_iter()
            .next()
            .expect("reference qinst capsule template");
        spec.wesl_source = wgsl_src.to_string();
        spec.entrypoint.wesl_module_path = "package::world_host_shader_audit".into();
        spec.entrypoint.wgsl_entry_point = entry_point.to_string();
        validate_qinst_capsule_wgsl(&spec).map_err(|e| e.to_string())
    };

    let report = validate_with_prism(WORLD_GRID_WGSL_SOURCE, "vs_main")
        .expect("WORLD_GRID_WGSL_SOURCE must parse and pass full prism IR validation");
    assert!(report.prism_validated);
    assert_eq!(report.prism_status, "prism-validated");
    assert_eq!(report.entry_points, vec!["fs_main", "vs_main"]);
    assert_eq!(
        parse_wgsl_bindings(WORLD_GRID_WGSL_SOURCE),
        vec![(0, 0), (0, 1)],
        "expected uniform bindings (0,0) camera and (0,1) spectral_table"
    );

    for (label, shader_src, entry) in [
        ("MESH_WGSL", qualia_core_db::shaders::viewport::MESH_WGSL, "vertex_main"),
        ("MESH_WEBGL2_FAST_WGSL", qualia_core_db::shaders::viewport::MESH_WEBGL2_FAST_WGSL, "vertex_main"),
        ("HOLOGRAPHIC_WGSL", qualia_core_db::shaders::HOLOGRAPHIC_WGSL, "vertex_main"),
        ("WATER_SURFACE_WGSL", qualia_core_db::shaders::viewport::WATER_SURFACE_WGSL, "vertex_main"),
        ("SKY_WGSL", qualia_core_db::shaders::viewport::SKY_WGSL, "vertex_main"),
        ("INDIRECT_CULL_WGSL", qualia_core_db::shaders::viewport::INDIRECT_CULL_WGSL, "main"),
    ] {
        let rep = validate_with_prism(shader_src, entry)
            .unwrap_or_else(|e| panic!("{label} failed prism WGSL validation: {e}"));
        assert!(rep.prism_validated, "{label} must be prism_validated");
    }

    assert!(
        validate_with_prism("@vertex fn broken( -> vec4<f32> {}", "broken").is_err(),
        "prism parser must reject syntax-invalid WGSL"
    );
    assert!(
        validate_with_prism(
            "@vertex fn bad_types() -> @builtin(position) vec4<f32> { let x: f32 = vec2<f32>(1.0, 2.0); return vec4<f32>(x); }",
            "bad_types",
        )
        .is_err(),
        "prism IR validator must reject type-invalid WGSL"
    );
}

#[test]
fn cold_boot_30cm_grid_cell_synthesizes_unit_normals() {
    let cell = synthesize_cold_boot_grid_cell_mesh([0.0, 0.03, 0.01, 0.04]);
    assert_eq!(cell.indices, [0, 2, 1, 1, 2, 3]);
    assert!((cell.positions[1][0] - cell.positions[0][0] - ATOMIC_CELL_SIZE_M).abs() < 1e-6);
    let n = cell.normals[0];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    assert!((len - 1.0).abs() < 1e-5);
    assert!(n[1] > 0.9);
}

#[test]
fn five_ring_toroidal_clipmap_snaps_on_2x_cell_boundaries_and_lazily_queues_morphology() {
    let mut clip = ToroidalClipmapState::new();
    // 1. Cold boot over flat ground: 5 rings active, ZERO `.10d` base tiles queued!
    let mut plenum = PlenumWorld::new(WorldPos64::new(0.0, 0.0, 0.0));
    let boot_sum = clip.update_camera_with_plenum(10.0, 10.0, 1.8, &plenum);
    assert_eq!(boot_sum.active_ring_mask, 0b1_1111);
    assert!(boot_sum.ring0_morphology_active);
    assert_eq!(boot_sum.active_morphology_instances, 0);
    assert!(boot_sum.newly_queued_archetypes.is_empty());
    assert!(clip.pending_lazy_archetypes.is_empty());

    // Verify every ring origin is snapped strictly to `2 * cell_size_m`.
    for ring in &clip.rings {
        let snap = 2.0 * (ring.cell_size_m as f64);
        let rem_x = (ring.snapped_origin_xz[0] / snap).fract().abs();
        let rem_z = (ring.snapped_origin_xz[1] / snap).fract().abs();
        assert!(rem_x < 1e-6 || (1.0 - rem_x) < 1e-6);
        assert!(rem_z < 1e-6 || (1.0 - rem_z) < 1e-6);
    }

    // 2. Ascending above 96 m deactivates Ring 0 (`30 cm` morphology) automatically.
    let high_sum = clip.update_camera_origin(10.0, 10.0, 180.0);
    assert!(!high_sum.ring0_morphology_active);
    assert_eq!(high_sum.active_ring_mask & 1, 0);
    assert_ne!(high_sum.active_ring_mask & 0b1_1110, 0);

    // 3. Mount a 16x16 `.m64` river riffle & cut-bank grid and descend to 2.0 m:
    // Ring 0 detects flowing riffle water and lazily queues `"water-surface-riffle"`!
    let total = 64 + 64 + 256 * 64;
    let mut raw = vec![0u8; total];
    raw[0..4].copy_from_slice(&M64_CONTAINER_MAGIC);
    raw[4..8].copy_from_slice(&2u32.to_le_bytes());
    raw[8..16].copy_from_slice(&64u64.to_le_bytes());
    raw[16..24].copy_from_slice(&(total as u64).to_le_bytes());
    raw[24..28].copy_from_slice(&(-35.3240_f32).to_le_bytes());
    raw[28..32].copy_from_slice(&148.9480_f32.to_le_bytes());
    raw[32..36].copy_from_slice(&0.0_f32.to_le_bytes());
    raw[36..40].copy_from_slice(&1.0_f32.to_le_bytes());
    raw[40..48].copy_from_slice(&64u64.to_le_bytes());
    raw[48..56].copy_from_slice(&1u64.to_le_bytes());
    let mut hdr_in = Vec::with_capacity(60);
    hdr_in.extend_from_slice(&raw[0..56]);
    hdr_in.extend_from_slice(&raw[60..64]);
    let h_crc = m64_crc32c(&hdr_in);
    raw[56..60].copy_from_slice(&h_crc.to_le_bytes());
    {
        let row = &mut raw[64..128];
        row[24..32].copy_from_slice(&128u64.to_le_bytes());
        row[32..36].copy_from_slice(&((256 * 64) as u32).to_le_bytes());
        row[36..40].copy_from_slice(&256u32.to_le_bytes());
        row[40..44].copy_from_slice(&7844u32.to_le_bytes());
        row[46] = M64_MODE_STRATA_COLUMN;
        let r_crc = m64_crc32c(&row[..60]);
        row[60..64].copy_from_slice(&r_crc.to_le_bytes());
    }
    for i in 0..256 {
        let rec = &mut raw[128 + i * 64..128 + (i + 1) * 64];
        rec[0..4].copy_from_slice(&500i32.to_le_bytes());
        rec[6..8].copy_from_slice(&450u16.to_le_bytes()); // 0.45 m riffle depth
        rec[8..10].copy_from_slice(&520i16.to_le_bytes()); // 0.52 m/s riffle flow
        rec[52..54].copy_from_slice(&35u16.to_le_bytes());
        let c_crc = m64_crc32c(&rec[..60]);
        rec[60..64].copy_from_slice(&c_crc.to_le_bytes());
    }
    plenum
        .mount_m64_bytes("riffle-patch", [-20.0, -20.0], [20.0, 20.0], &raw)
        .unwrap();

    let near_sum = clip.update_camera_with_plenum(0.0, 0.0, 2.0, &plenum);
    assert_eq!(
        near_sum.dominant_epistemic_confidence,
        Some(EpistemicConfidence::SurveyedLidar)
    );
    assert!(near_sum.active_morphology_instances > 0);
    assert!(near_sum
        .newly_queued_archetypes
        .contains(&"water-surface-riffle".to_string()));
    let riffle_poses = clip.instance_poses_for_slug("water-surface-riffle");
    assert!(!riffle_poses.is_empty(), "TileInstance64 produces non-empty Placement poses");
    assert!((riffle_poses[0].3[0] - 1.0).abs() < 1e-6);
}
