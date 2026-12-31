// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Wave 4 (`F-06`) host tests verifying `HELIOCENTRIC_TO_GALACTIC_M == 1.0e16 m`,
//! authoritative `OcsGalacticPose64` reconciliation across all 6 regimes, and atomic
//! full-XYZ floating-origin rebasing (`1 cm` surface to `30 kpc`).

use super::colocated::{ocs_cosmic_hierarchy_label, ocs_cosmic_hierarchy_level};
use super::origin::{
    FloatingOrigin, OcsCosmicRegime, OcsGalacticPose64, OcsXyzRebaseTargets, ScaleRegime,
    AU_M, DEFAULT_POSE_CELL_SIZE_M, HELIOCENTRIC_TO_GALACTIC_M, KILOPARSEC_M, PARSEC_M,
};
use super::origin_pose::{
    cosmic_regime_for_pose, rebase_floating_origin_xyz_for_host, reconcile_core_and_space_pose,
};
use vibe::cosmic::cb_usri::HierarchyLevel;

fn identity_mat() -> [[f32; 4]; 4] {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

#[test]
fn heliocentric_to_galactic_threshold_and_six_regime_badges() {
    assert_eq!(HELIOCENTRIC_TO_GALACTIC_M, 1.0e16);
    assert_eq!(
        select_expected_regime(1.0e12),
        OcsCosmicRegime::Heliocentric
    );
    assert_eq!(
        ocs_cosmic_hierarchy_level(OcsCosmicRegime::LocalEnu),
        HierarchyLevel::L6
    );
    assert_eq!(
        ocs_cosmic_hierarchy_level(OcsCosmicRegime::PlanetaryOrbit),
        HierarchyLevel::L5
    );
    assert_eq!(
        ocs_cosmic_hierarchy_level(OcsCosmicRegime::CisLunar),
        HierarchyLevel::L7
    );
    assert_eq!(
        ocs_cosmic_hierarchy_level(OcsCosmicRegime::Heliocentric),
        HierarchyLevel::L7
    );
    assert_eq!(
        ocs_cosmic_hierarchy_level(OcsCosmicRegime::Interstellar),
        HierarchyLevel::L8
    );
    assert_eq!(
        ocs_cosmic_hierarchy_level(OcsCosmicRegime::GalacticMilkyWay),
        HierarchyLevel::L9
    );
    assert_eq!(ocs_cosmic_hierarchy_label(OcsCosmicRegime::Interstellar), "OCS L8");
    assert_eq!(ocs_cosmic_hierarchy_label(OcsCosmicRegime::GalacticMilkyWay), "OCS L9");
}

fn select_expected_regime(dist_m: f64) -> OcsCosmicRegime {
    let cells = (dist_m / DEFAULT_POSE_CELL_SIZE_M).round() as i64;
    let p = OcsGalacticPose64::from_split([cells, 0, 0], [0.0; 3], 0.0);
    cosmic_regime_for_pose(&p)
}

#[test]
fn reconcile_eliminates_core_pos_vs_space_pos_desync_all_six_regimes() {
    let samples = [
        (0.01, ScaleRegime::LocalEnu),
        (400_000.0, ScaleRegime::PlanetaryWgs84),
        (384_400_000.0, ScaleRegime::HeliocentricIcrf),
        (AU_M, ScaleRegime::HeliocentricIcrf),
        (1.34 * PARSEC_M, ScaleRegime::GalacticCosmos),
        (8.178 * KILOPARSEC_M, ScaleRegime::GalacticCosmos),
    ];
    for (dist_m, expected_legacy) in samples {
        let cells = (dist_m / DEFAULT_POSE_CELL_SIZE_M).round() as i64;
        let anchor = OcsGalacticPose64::from_split([cells, 0, 0], [0.0; 3], 0.0);
        let auth = anchor.translate_m([12.345, 4.5, -7.89]);
        let mut origin = FloatingOrigin::for_enu([0.0, 0.0], 512.0);
        origin.anchor_pose = anchor;
        let mut core_pos = [999.0, -999.0, 999.0];
        let mut space_pos_m = [-123.0, 456.0, -789.0];

        let cosmic = reconcile_core_and_space_pose(&mut origin, auth, &mut core_pos, &mut space_pos_m);
        assert_eq!(origin.pose, auth.normalize());
        assert_eq!(origin.cosmic_regime, cosmic);
        assert_eq!(origin.regime, expected_legacy);
        assert!((core_pos[0] - 12.345).abs() < 1.0e-6);
        assert!((core_pos[1] - 4.5).abs() < 1.0e-6);
        assert!((core_pos[2] + 7.89).abs() < 1.0e-6);
        assert_eq!(space_pos_m, origin.pose.to_world_m_approx());
    }
}

#[test]
fn host_atomic_xyz_rebase_keeps_gpu_tiles_instances_and_colliders_sub_mm() {
    let mut origin = FloatingOrigin::for_enu([0.0, 0.0], 512.0);
    let base_cell = (8.178 * KILOPARSEC_M / DEFAULT_POSE_CELL_SIZE_M).round() as i64;
    let base = OcsGalacticPose64::from_split([base_cell, 0, 0], [0.0; 3], 0.0);
    origin.anchor_pose = base;
    origin.pose = base;

    let tile_pose = base.translate_m([50.0, 12_000.0, -30.0]);
    let inst_pose = base.translate_m([50.25, 12_000.5, -29.75]);
    let mut tiles = [tile_pose.relative_to_f32(&origin.anchor_pose)];
    let mut colliders = [tile_pose.relative_to_f32(&origin.anchor_pose)];
    let mut extras = [[0.0_f32; 3]];
    let mut mats = [identity_mat()];
    let ir = inst_pose.relative_to_f32(&origin.anchor_pose);
    mats[0][3][0] = ir[0];
    mats[0][3][1] = ir[1];
    mats[0][3][2] = ir[2];

    let observer = base.translate_m([1_536.0, 12_000.0, -2_048.0]);
    let world_poses = [inst_pose];
    let delta = rebase_floating_origin_xyz_for_host(
        &mut origin,
        &observer,
        OcsXyzRebaseTargets {
            gpu_tile_origins_f32: &mut tiles,
            instance_matrices_f32: &mut mats,
            instance_world_poses: Some(&world_poses),
            physics_collider_origins_f32: &mut colliders,
            extra_positions_f32: &mut extras,
        },
    )
    .expect("must rebase across all three XYZ axes");
    assert_ne!(delta.delta_cell[0], 0);
    assert_ne!(delta.delta_cell[1], 0);
    assert_ne!(delta.delta_cell[2], 0);
    assert_eq!(origin.rebase_count, 1);
    assert_eq!(origin.cosmic_regime, OcsCosmicRegime::GalacticMilkyWay);
    assert_eq!(origin.regime, ScaleRegime::GalacticCosmos);

    let exp_tile = tile_pose.relative_to_f32(&origin.anchor_pose);
    let exp_inst = inst_pose.relative_to_f32(&origin.anchor_pose);
    for axis in 0..3 {
        assert!((tiles[0][axis] - exp_tile[axis]).abs() < 1.0e-3);
        assert!((colliders[0][axis] - exp_tile[axis]).abs() < 1.0e-3);
        assert!((mats[0][3][axis] - exp_inst[axis]).abs() < 1.0e-3);
    }
}
