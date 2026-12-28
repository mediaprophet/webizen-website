// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Pure-Rust deterministic unit tests for 64 Hz `etalon-sim` physics (`REQ-SIM-01`).

use super::*;
use etalon_sim::{ColliderShape3D, RigidBody3D, SubmersionState, MAX_PATH_WAYPOINTS};
use qualia_core_db::render::pga::motor_translate;

fn build_flat_ground_world(half_span: f32, boxes: &[OrientedBoxCollider]) -> SceneColliderWorld {
    let mut positions = Vec::new();
    let mut triangles = Vec::new();
    append_heightfield_patch(
        -half_span,
        half_span,
        -half_span,
        half_span,
        12,
        12,
        |_x, _z| 0.0,
        &mut positions,
        &mut triangles,
    );
    for b in boxes {
        append_oriented_box_mesh(b, &mut positions, &mut triangles);
    }
    let mut world = SceneColliderWorld::new();
    world.rebuild_static_trimesh(positions, triangles, 1);
    world
}

#[test]
fn fixed_timestep_accumulator_runs_64hz_and_clamps_max_4_substeps_on_tab_switch() {
    let mut world = build_flat_ground_world(20.0, &[]);
    let mut engine = CharacterPhysicsEngine::new([0.0, 0.0, 0.0]);
    let input = CharacterStepInput::default();

    // 10-second browser tab suspension must clamp strictly to MAX_SUBSTEPS_PER_FRAME (4).
    let out = engine.step_frame(10.0, input, &mut world, |_x, _z| -5.0);
    assert_eq!(out.substeps_executed, MAX_SUBSTEPS_PER_FRAME);
    assert_eq!(MAX_SUBSTEPS_PER_FRAME, 4);
    assert!((FIXED_DT_S - 0.015625).abs() < 1e-12);
    assert!(engine.accumulator.accumulator < FIXED_DT_S);
}

#[test]
fn tangential_wall_sliding_preserves_parallel_velocity_against_quad_bvh64() {
    // Wall perpendicular to -Z at z = -1.5 m (runs along X from -8..+8 m, height 4 m).
    let wall = OrientedBoxCollider::from_center_extents_yaw([0.0, 2.0, -2.0], [8.0, 2.0, 0.5], 0.0);
    let mut world = build_flat_ground_world(20.0, &[wall]);
    let mut engine = CharacterPhysicsEngine::new([0.0, 0.0, 0.0]);

    // Walk diagonally into wall (forward -Z + strafe +X).
    let input = CharacterStepInput {
        forward: 0.707,
        strafe_right: 0.707,
        yaw_rad: 0.0,
        sprint: true,
        ..CharacterStepInput::default()
    };
    for _ in 0..90 {
        let _ = engine.step_frame(FIXED_DT_S, input, &mut world, |_x, _z| -5.0);
    }
    let pos = engine.controller.state.position;
    // Blocked from penetrating behind wall face (z = -1.5 + radius 0.36 ~= -1.14),
    // while sliding smoothly along +X tangent.
    assert!(
        pos[2] > -1.25,
        "character penetrated static QuadBvh64 wall: z={}",
        pos[2]
    );
    assert!(
        pos[0] > 1.2,
        "character stuck instead of sliding tangentially along wall: x={}",
        pos[0]
    );
}

#[test]
fn steep_cliff_above_42_degrees_blocks_uphill_ascent() {
    // Ramp pitched at 55 degrees (> 42 deg walkable limit) starting at z = -1.0 going toward -Z.
    let slope_rad = 55.0_f32.to_radians();
    let tan_s = slope_rad.tan();
    let mut positions = Vec::new();
    let mut triangles = Vec::new();
    append_heightfield_patch(
        -12.0,
        12.0,
        -12.0,
        12.0,
        24,
        24,
        |_x, z| {
            if z < -1.0 {
                (-1.0 - z) * tan_s
            } else {
                0.0
            }
        },
        &mut positions,
        &mut triangles,
    );
    let mut world = SceneColliderWorld::new();
    world.rebuild_static_trimesh(positions, triangles, 2);
    let mut engine = CharacterPhysicsEngine::new([0.0, 0.0, 1.0]);

    let input = CharacterStepInput {
        forward: 1.0,
        sprint: true,
        yaw_rad: 0.0,
        ..CharacterStepInput::default()
    };
    for _ in 0..120 {
        let _ = engine.step_frame(FIXED_DT_S, input, &mut world, |_x, _z| -10.0);
    }
    assert!(
        engine.controller.state.position[1] < 0.75,
        "55-degree cliff (>42 deg limit) should block ascent, got y={}",
        engine.controller.state.position[1]
    );
}

#[test]
fn walking_under_bridge_overhang_never_snaps_upward_to_deck() {
    // Bridge deck suspended from y = 2.6..3.0 m spanning x = -6..+6, z = -3..+3 (2.6 m headroom > 1.76 m capsule).
    let bridge = OrientedBoxCollider::from_center_extents_yaw([0.0, 2.8, 0.0], [6.0, 0.2, 3.0], 0.0);
    let mut world = build_flat_ground_world(20.0, &[bridge]);
    let mut engine = CharacterPhysicsEngine::new([0.0, 0.0, 5.0]);

    let input = CharacterStepInput {
        forward: 1.0,
        sprint: true,
        yaw_rad: 0.0,
        ..CharacterStepInput::default()
    };
    let mut detected_overhang = false;
    let mut max_y = 0.0_f32;
    for _ in 0..160 {
        let out = engine.step_frame(FIXED_DT_S, input, &mut world, |_x, _z| -5.0);
        max_y = max_y.max(out.position[1] as f32);
        if out.under_overhang {
            detected_overhang = true;
        }
    }
    assert!(
        detected_overhang,
        "raycast should detect bridge overhang overhead while walking beneath it"
    );
    assert!(
        engine.controller.state.position[2] < -2.0,
        "character should pass cleanly under bridge to z < -2, got z={}",
        engine.controller.state.position[2]
    );
    assert!(
        max_y < 0.25,
        "character must NEVER snap upward onto the 3.0 m bridge deck while walking under it, got max_y={max_y}"
    );
}

#[test]
fn persistent_step_up_climbs_ledge_without_60hz_bounce() {
    // Low 0.22 m step ledge (< 0.36 m step_up_height_m) starting at z = -1.5.
    let step = OrientedBoxCollider::from_center_extents_yaw([0.0, 0.11, -3.5], [5.0, 0.11, 2.0], 0.0);
    let mut world = build_flat_ground_world(20.0, &[step]);
    let mut engine = CharacterPhysicsEngine::new([0.0, 0.0, 0.5]);

    let input = CharacterStepInput {
        forward: 1.0,
        yaw_rad: 0.0,
        ..CharacterStepInput::default()
    };
    let mut ys = Vec::new();
    for _ in 0..140 {
        let out = engine.step_frame(FIXED_DT_S, input, &mut world, |_x, _z| -5.0);
        ys.push(out.position[1] as f32);
    }
    let final_y = *ys.last().unwrap();
    assert!(
        final_y > 0.18 && final_y < 0.28,
        "character should climb cleanly onto 0.22 m step, got final_y={final_y}"
    );
    // Verify no 60 Hz bounce once settled on the step (last 20 ticks steady within 5 mm).
    let tail = &ys[ys.len() - 20..];
    let min_tail = tail.iter().copied().fold(f32::INFINITY, f32::min);
    let max_tail = tail.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    assert!(
        (max_tail - min_tail) < 0.008,
        "step-up must remain persistent with zero bounce: spread={}",
        max_tail - min_tail
    );
}

#[test]
fn river_wading_drag_and_archimedes_buoyancy_submersion_transitions() {
    let mut dry_eng = CharacterPhysicsEngine::new([0.0, 0.0, 0.0]);
    let mut wade_eng = CharacterPhysicsEngine::new([0.0, 0.0, 0.0]);
    let input = CharacterStepInput {
        forward: 1.0,
        yaw_rad: 0.0,
        ..CharacterStepInput::default()
    };
    for _ in 0..32 {
        dry_eng.step_heightfield_with_water(
            FIXED_DT_S,
            input,
            |_x, _z| (0.0, [0.0, 1.0, 0.0]),
            |_x, _z| -2.0,
        );
        wade_eng.step_heightfield_with_water(
            FIXED_DT_S,
            input,
            |_x, _z| (0.0, [0.0, 1.0, 0.0]),
            |_x, _z| 0.48,
        );
    }
    assert_eq!(dry_eng.controller.state.submersion, SubmersionState::Dry);
    assert_eq!(wade_eng.controller.state.submersion, SubmersionState::Wading);
    assert!(
        wade_eng.controller.state.position[2].abs() < dry_eng.controller.state.position[2].abs() * 0.82,
        "wading should apply drag slower than dry walking"
    );

    // Deep water (water_y = 2.0 m over 0.0 m bed): Archimedes buoyancy lifts into Swimming state.
    let mut swim_eng = CharacterPhysicsEngine::new([0.0, 0.0, 0.0]);
    for _ in 0..128 {
        swim_eng.step_heightfield_with_water(
            FIXED_DT_S,
            CharacterStepInput::default(),
            |_x, _z| (0.0, [0.0, 1.0, 0.0]),
            |_x, _z| 2.0,
        );
    }
    assert!(
        matches!(
            swim_eng.controller.state.submersion,
            SubmersionState::Swimming | SubmersionState::Diving
        ),
        "deep water should trigger swimming/buoyancy, got {:?}",
        swim_eng.controller.state.submersion
    );
    assert!(
        swim_eng.controller.state.position[1] > 0.35,
        "buoyancy must lift character off deep riverbed: y={}",
        swim_eng.controller.state.position[1]
    );
}

#[test]
fn navmesh_funnel_string_pulling_and_xpbd_body_settle_on_quad_bvh64() {
    let mut world = build_flat_ground_world(16.0, &[]);
    let mut nav = WorldNavMeshController::new();
    let poly_count = nav
        .rebuild_from_collider_world(&world, true)
        .expect("navmesh build succeeds");
    assert!(poly_count >= 100, "expected >= 100 walkable polygons, got {poly_count}");

    let start = [-10.0_f32, 0.0, -10.0];
    let goal = [10.0_f32, 0.0, 10.0];
    let corridor = nav.navmesh_3d.find_corridor_3d(start, goal);
    assert!(corridor.len() >= 10, "expected multi-polygon corridor, got {}", corridor.len());
    let mut raw_chain = Vec::with_capacity(corridor.len() + 2);
    raw_chain.push(start);
    for &poly_idx in &corridor {
        raw_chain.push(nav.navmesh_3d.polygons[poly_idx as usize].center);
    }
    raw_chain.push(goal);
    let raw_corridor_len = polyline_length_3d(&raw_chain);

    let (wp_count, path_len) = {
        let wps = nav.plan_path_3d(start, goal);
        assert!(wps.len() >= 2);
        (wps.len(), polyline_length_3d(wps))
    };
    let straight_dist = ((20.0_f32).powi(2) + (20.0_f32).powi(2)).sqrt();
    assert!(
        path_len < straight_dist * 1.03 && path_len < raw_corridor_len * 0.96,
        "Simple Stupid Funnel must tighten triangulated corridor: straight={straight_dist:.3} m, funnel={path_len:.3} m ({wp_count} wps), raw_centroids={raw_corridor_len:.3} m"
    );

    // Also test ZeroHeapNavMesh fixed-capacity funnel query.
    let mut out2d = [[0.0_f32; 2]; MAX_PATH_WAYPOINTS];
    let n2d = nav.plan_sector_path_2d([-8.0, -8.0], [8.0, 8.0], &mut out2d);
    assert!(n2d >= 2);

    // Dynamic XPBD sphere dropped from y = 2.0 m settles cleanly onto QuadBvh64 static floor.
    let sphere = RigidBody3D::new_dynamic(
        motor_translate([0.0, 2.0, 0.0]),
        5.0,
        ColliderShape3D::Sphere { radius: 0.4 },
    );
    world.push_dynamic_body(sphere).expect("push dynamic body");
    for _ in 0..128 {
        world.step_xpbd_substep(FIXED_DT_S as f32);
    }
    let settled_y = world.dynamic_bodies[0].pose.translation()[1];
    assert!(
        settled_y > 0.30 && settled_y < 0.55,
        "XPBD dynamic sphere should settle at radius 0.4 m on QuadBvh64 floor, got y={settled_y}"
    );
}

#[test]
fn static_bvh_accessor_dynamic_bvh_depenetration_and_idle_xpbd_stepping() {
    let mut live = LivePhysicsWorld::default();
    live.rebuild_from_boxes_and_terrain([0.0, 0.0], 16.0, &[], |_x, _z| 0.0, 42);
    assert!(live.colliders.static_view().is_some());
    let steps = live.step_world_physics_idle(1.0 / 32.0);
    assert_eq!(steps, 2);
    assert!(live.telemetry_snapshot().total_substeps >= 2);

    // Capsule placed overlapping a vehicle cuboid in `dynamic_bvh` must depenetrate horizontally.
    let hull = (
        ColliderShape3D::Cuboid {
            half_extents: [1.0, 0.9, 2.2],
        },
        [0.0_f32, 0.9, 0.0],
        [1.0_f32, 0.0, 0.0, 0.0],
    );
    let (resolved, _vel, hits, _stepped) =
        live.resolve_body_slide_3d([0.95, 0.0, 0.0], [-1.0, 0.0], 0.36, 1.76, 0.0, &[hull]);
    assert!(hits >= 1, "dynamic_bvh cuboid overlap must register hit");
    assert!(
        resolved[0] > 1.25,
        "dynamic_bvh depenetration must push capsule outside cuboid x=1.0+0.36, got x={}",
        resolved[0]
    );
}

