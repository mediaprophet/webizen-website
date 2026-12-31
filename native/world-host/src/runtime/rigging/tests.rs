// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for `runtime::rigging` (`SKL2` GPU skinning palette >= 2,048 joints across WebGPU
//! SSBO & WebGL2 `RGBA32F`, 13/13 Explorer IK on sloped `quad_bvh64`, and vehicle-exit `head` reset).

use super::*;
use etalon_sim::physics3d::xpbd_solver::OwnedStaticTriMeshBvh;
use qualia_core_db::render::skeletal::Motor;
use std::collections::BTreeSet;
use webizen_kinematics::character::{joint, CharacterPoseState};

#[test]
fn skl2_palette_skins_64_actors_over_1792_joints_on_webgpu_and_webgl2_without_cpu_fallback() {
    // 1. WebGPU SSBO backing (unified 4,096 joint capacity, 64 actors x 28 joints = 1,792 active joints)
    let webgpu_plan = Skl2PalettePlan::for_limits(MIN_SKIN_PALETTE_JOINTS, 1 << 24, 4_096)
        .expect("WebGPU SSBO plan");
    assert_eq!(webgpu_plan.backend, Skl2PaletteBackend::WebGpuStorageBuffer);
    assert_eq!(webgpu_plan.joint_capacity, 4_096);

    let mut reg = Skl2GpuPaletteRegistry::new(webgpu_plan);
    for i in 0..64usize {
        let payload = build_canonical_skl2_payload(&format!("mob-roo-{i}"), 28);
        let offset = reg
            .register_actor(format!("roo-{i}"), "macropus-giganteus", payload)
            .expect("register SKL2 actor");
        assert_eq!(offset as usize, i * 28);
    }
    assert_eq!(reg.actor_count(), 64);
    assert_eq!(reg.active_joint_count(), 64 * 28);

    let updated = reg.step_all(1.0 / 60.0);
    assert_eq!(updated, 64 * 28);
    let _ = reg.step_all(0.25);
    let non_identity = reg
        .motors()
        .iter()
        .take(64 * 28)
        .filter(|m| (m.r[0] - 1.0).abs() > 1e-4 || m.d.iter().any(|v| v.abs() > 1e-4))
        .count();
    assert!(
        non_identity >= 64 * 20,
        "expected live non-identity PGA motors across all 64 SKL2 actors, got {non_identity}"
    );
    let tel = reg.telemetry_snapshot();
    assert!(tel.gpu_skinning_active);
    assert!(!tel.cpu_skinning_fallback);
    assert_eq!(tel.active_skl2_actors, 64);
    assert_eq!(tel.active_skl2_joints, 1_792);
    assert_eq!(tel.cpu_uploaded_vertices, 0);

    // 2. WebGL2 RGBA32F 256x32 dual-quat texture backing (4,096 joints capacity, zero CPU fallback!)
    let webgl2_plan =
        Skl2PalettePlan::for_limits(MIN_SKIN_PALETTE_JOINTS, 0, 4_096).expect("WebGL2 RGBA32F plan");
    assert_eq!(webgl2_plan.backend, Skl2PaletteBackend::WebGl2Rgba32fTexture);
    assert_eq!(webgl2_plan.joint_capacity, 4_096);
    assert_eq!((webgl2_plan.tex_width, webgl2_plan.tex_height), (256, 32));

    let texels = reg.pack_webgl2_rgba32f().expect("pack RGBA32F bone palette");
    assert_eq!(texels.len(), (BONE_PALETTE_TEX_WIDTH * BONE_PALETTE_TEX_HEIGHT) as usize);
    // Verify joint 1,791 (last joint of actor 63) round-trips through exact texel indexing.
    let (c0, c1) = bone_palette_texel_coords(1_791, BONE_PALETTE_TEX_WIDTH);
    let r_tex = texels[(c0[1] * BONE_PALETTE_TEX_WIDTH + c0[0]) as usize];
    let d_tex = texels[(c1[1] * BONE_PALETTE_TEX_WIDTH + c1[0]) as usize];
    assert_eq!(r_tex, reg.motors()[1_791].r);
    assert_eq!(d_tex, reg.motors()[1_791].d);

    // 3. Fail-closed refusal on undersized buffers / overflow beyond 4,096 joints
    let undersized = Skl2PalettePlan::for_limits(2_048, 4_096, 2_048);
    assert!(undersized
        .unwrap_err()
        .contains("refusing silent CPU skinning fallback"));
    assert!(Skl2PalettePlan::for_limits(4_097, 1 << 24, 4_096).is_err());
}

#[test]
fn explorer_ik_binds_13_of_13_joints_with_quad_bvh64_foot_raycasts_and_pelvis_drop_on_slope() {
    // Construct a real 20-degree sloped ground quad mesh indexed by `etalon-sim::OwnedStaticTriMeshBvh`.
    let slope_tan = 20.0_f32.to_radians().tan();
    let positions = vec![
        [-4.0, -4.0 * slope_tan, -4.0],
        [4.0, 4.0 * slope_tan, -4.0],
        [4.0, 4.0 * slope_tan, 4.0],
        [-4.0, -4.0 * slope_tan, 4.0],
    ];
    let triangles = vec![[0, 2, 1], [0, 3, 2]];
    let bvh = OwnedStaticTriMeshBvh::from_mesh(&positions, &triangles, 0.05);
    let view = bvh.as_view();

    // Facing +Z (yaw = 0): right foot is at -X (lower), left foot is at +X (higher).
    let contacts = raycast_feet_on_bvh([0.0, 0.0, 0.0], 0.0, Some(&view), |_, _| (0.0, [0.0, 1.0, 0.0]));
    assert!(contacts.used_quad_bvh64, "foot raycasts must hit real quad_bvh64 trimesh");
    assert!(
        (contacts.left.heel_y_m - contacts.right.heel_y_m).abs() > 0.06,
        "20 deg lateral slope must produce distinct left/right foot elevations: {contacts:?}"
    );

    let sol = solve_explorer_13_joint_ik(
        CharacterPoseState::Walking,
        contacts,
        1.0 / 60.0,
        false,
        0.5,
        0.2,
        1.0,
    );
    assert_eq!(sol.joints.len(), 13);
    assert!(sol.used_quad_bvh64);
    assert!(
        sol.pelvis_drop_m < -0.01,
        "pelvis_root must drop on 20 deg slope to prevent leg over-extension, got {}",
        sol.pelvis_drop_m
    );

    let names: BTreeSet<&str> = sol.joints.iter().map(|j| j.joint_name).collect();
    for expected in [
        "pelvis_root",
        "spine_lumbar",
        "spine_thoracic",
        "ribcage_sternum",
        "head",
        "hip_l",
        "knee_l",
        "ankle_l",
        "toe_l",
        "hip_r",
        "knee_r",
        "ankle_r",
        "toe_r",
    ] {
        assert!(names.contains(expected), "missing canonical Explorer IK joint {expected}");
    }
    let pelvis = sol
        .joints
        .iter()
        .find(|j| j.joint_index == joint::PELVIS_ROOT)
        .expect("pelvis_root");
    assert!(pelvis.translation_m[1] < -0.01);
}

#[test]
fn vehicle_exit_resets_all_overridden_joints_including_head_and_pelvis_before_locomotion_blend() {
    let mut ctrl = ExplorerIkController::default();

    // 1. Enter vehicle and steer sharply right -> seated driver `head` turns into the corner!
    let seated = ctrl.step_seated_driver(4.5, 0.04, 0.72, 1.0 / 60.0, false);
    assert!(ctrl.seated_active);
    assert!(!ctrl.head_reset_clean);
    assert!(
        ctrl.last_head_euler_rad[1].abs() > 0.08,
        "expected non-zero seated driver head yaw while steering, got {:?}",
        ctrl.last_head_euler_rad
    );
    assert!(seated.iter().any(|j| j.joint_name == "head"));
    assert!(seated.iter().any(|j| j.joint_name == "shoulder_l"));
    assert!(seated.iter().any(|j| j.joint_name == "pelvis_root"));

    // 2. Exit vehicle -> ALL overridden joints (including `head`, `pelvis_root`, spine, arms, legs)
    // must immediately receive `Motor::identity()`!
    let resets = ctrl.on_vehicle_exit();
    assert!(!ctrl.seated_active);
    assert!(ctrl.head_reset_clean);
    assert_eq!(ctrl.last_head_euler_rad, [0.0, 0.0, 0.0]);
    assert_eq!(ctrl.vehicle_exit_resets, 1);

    let reset_map: std::collections::BTreeMap<&str, Motor> = resets.into_iter().collect();
    for must_reset in [
        "pelvis_root",
        "spine_lumbar",
        "spine_thoracic",
        "spine_cervical",
        "neck",
        "head",
        "ribcage_sternum",
        "shoulder_l",
        "elbow_l",
        "shoulder_r",
        "elbow_r",
        "hip_l",
        "knee_l",
        "ankle_l",
        "toe_l",
        "hip_r",
        "knee_r",
        "ankle_r",
        "toe_r",
    ] {
        let m = reset_map
            .get(must_reset)
            .unwrap_or_else(|| panic!("vehicle exit failed to reset joint {must_reset}"));
        assert_eq!(*m, Motor::identity(), "joint {must_reset} must reset to identity");
    }

    // 3. First on-foot tick starts smoothly from clean rest pose (no lingering steering head yaw!).
    let flat = FootContactPair {
        left: FootGroundContact {
            heel_y_m: 4.5,
            toe_y_m: 4.5,
            normal: [0.0, 1.0, 0.0],
            foot_pitch_rad: 0.0,
            toe_roll_rad: 0.0,
        },
        right: FootGroundContact {
            heel_y_m: 4.5,
            toe_y_m: 4.5,
            normal: [0.0, 1.0, 0.0],
            foot_pitch_rad: 0.0,
            toe_roll_rad: 0.0,
        },
        slope_rad: 0.0,
        used_quad_bvh64: false,
    };
    let post = ctrl.step_on_foot(CharacterPoseState::IdleBreathing, flat, 1.0 / 60.0, false);
    let head_after = post
        .joints
        .iter()
        .find(|j| j.joint_index == joint::HEAD)
        .expect("head joint");
    assert!(
        head_after.euler_rad[1].abs() < 1e-6,
        "head yaw must remain cleanly zeroed on vehicle exit, got {:?}",
        head_after.euler_rad
    );
}

#[test]
fn humanoid_skl2_rest_pose_uses_anatomical_offsets_and_identity_skin_at_rest() {
    use qualia_core_db::container_10d::skeletal_section::{
        KinematicSolverRegime, SkeletalSectionPayload, Skl2JointDescriptorV2,
        SwingTwistConeLimits, SKL2_NONE_INDEX,
    };
    use qualia_core_db::q_hash;
    use webizen_kinematics::character::SKL2_REST_JOINTS;

    let limits = SwingTwistConeLimits::symmetric(0.55, 0.30);
    let joints: Vec<_> = SKL2_REST_JOINTS
        .iter()
        .map(|spec| {
            let parent = if spec.parent_index < 0 {
                SKL2_NONE_INDEX
            } else {
                spec.parent_index as u16
            };
            Skl2JointDescriptorV2::new(
                q_hash(spec.name),
                parent,
                limits,
                KinematicSolverRegime::ArticulatedRigidBodyDca,
                260.0,
                0.34,
                spec.bone_length_m,
                1.2,
                0,
                1,
                240,
            )
        })
        .collect();
    let payload = SkeletalSectionPayload::new(joints);
    let mut reg = Skl2GpuPaletteRegistry::default();
    let offset = reg
        .register_actor("player-explorer-male", "homo-sapiens", payload)
        .expect("register humanoid SKL2");
    let rest = reg
        .actor_rest_world("player-explorer-male")
        .expect("rest_world present");

    let pelvis_y = rest[joint::PELVIS_ROOT].transform_point([0.0, 0.0, 0.0])[1];
    let head_y = rest[joint::HEAD].transform_point([0.0, 0.0, 0.0])[1];
    let toe_l_y = rest[joint::TOE_L].transform_point([0.0, 0.0, 0.0])[1];
    let toe_r_y = rest[joint::TOE_R].transform_point([0.0, 0.0, 0.0])[1];
    assert!(
        (pelvis_y - 0.92).abs() < 0.02,
        "expected pelvis_root near 0.92 m, got {pelvis_y}"
    );
    assert!(
        (1.50..=1.85).contains(&head_y),
        "expected anatomical head height in 1.50..=1.85 m (no vertical stretch), got {head_y}"
    );
    assert!(
        toe_l_y.abs() < 0.06 && toe_r_y.abs() < 0.06,
        "expected toes near ground y=0.0, got L={toe_l_y} R={toe_r_y}"
    );

    // Stepping dt_s = 0.0 (exact rest pose) must emit identity skinning motors with zero Y stretch.
    let updated = reg.step_all(0.0);
    assert_eq!(updated, SKL2_REST_JOINTS.len());
    for i in 0..SKL2_REST_JOINTS.len() {
        let m = reg.motors()[usize::from(offset) + i];
        assert!(
            (m.r[0] - 1.0).abs() < 1e-4 && m.d.iter().all(|v| v.abs() < 1e-4),
            "joint {i} must stay identity at rest, got r={:?} d={:?}",
            m.r,
            m.d
        );
    }
}

#[cfg(test)]
fn build_test_capsule_rig_mesh() -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let positions = vec![
        [0.0, 0.0, 0.0], [0.18, 0.35, 0.0], [-0.18, 0.35, 0.0], [0.0, 0.35, 0.18],
        [0.0, 0.90, 0.0], [0.22, 1.15, 0.0], [-0.22, 1.15, 0.0], [0.0, 1.52, 0.05],
    ];
    let triangles = vec![
        [0, 1, 3], [0, 3, 2], [1, 4, 3], [2, 3, 4], [4, 5, 7], [4, 7, 6],
    ];
    (positions, triangles)
}

#[test]
fn register_actor_with_mesh_preserves_bone_lengths_and_identity_at_rest() {
    let (positions, triangles) = build_test_capsule_rig_mesh();
    let payload = build_canonical_skl2_payload("fauna-capsule-rig", 12);
    let mut reg = Skl2GpuPaletteRegistry::default();
    let offset = reg
        .register_actor_with_mesh("test-fauna-0", "macropus-giganteus", payload.clone(), &positions, &triangles)
        .expect("register fauna actor with mesh");
    assert_eq!(reg.step_all(0.0), 12);
    for i in 0..12 {
        let m = reg.motors()[usize::from(offset) + i];
        assert!((m.r[0] - 1.0).abs() < 1e-4 && m.d.iter().all(|v| v.abs() < 1e-4));
    }
    let rest = reg.actor_rest_world("test-fauna-0").expect("rest world").to_vec();
    let _ = reg.step_all(0.016);
    let _ = reg.step_all(0.016);
    let mut moved_joints = 0usize;
    let to_motor = |g: qualia_core_db::render::skeletal::GpuSkinMotor32| Motor {
        r_w: f64::from(g.r[0]), r_x: f64::from(g.r[1]), r_y: f64::from(g.r[2]), r_z: f64::from(g.r[3]),
        d_w: f64::from(g.d[0]), d_x: f64::from(g.d[1]), d_y: f64::from(g.d[2]), d_z: f64::from(g.d[3]),
    };
    // Rigid rotation about true 3D rest pivot keeps bone-length stretch <= 1.02x (exact 1.000x).
    for (i, j) in payload.joints.iter().enumerate() {
        let mc = reg.motors()[usize::from(offset) + i];
        if (mc.r[0] - 1.0).abs() > 1e-4 || mc.d.iter().any(|v| v.abs() > 1e-4) {
            moved_joints += 1;
        }
        if j.parent_index != qualia_core_db::container_10d::skeletal_section::SKL2_NONE_INDEX
            && usize::from(j.parent_index) < i
        {
            let pi = usize::from(j.parent_index);
            let p0 = rest[pi].transform_point([0.0, 0.0, 0.0]);
            let c0 = rest[i].transform_point([0.0, 0.0, 0.0]);
            let rest_len = ((c0[0] - p0[0]).powi(2) + (c0[1] - p0[1]).powi(2) + (c0[2] - p0[2]).powi(2)).sqrt();
            assert!(rest_len > 0.04, "non-degenerate rest bone length expected for joint {i}");
            let mp = reg.motors()[usize::from(offset) + pi];
            let p1 = to_motor(mp).transform_point(p0);
            let c1 = to_motor(mc).transform_point(c0);
            let anim_len = ((c1[0] - p1[0]).powi(2) + (c1[1] - p1[1]).powi(2) + (c1[2] - p1[2]).powi(2)).sqrt();
            let stretch = (anim_len / rest_len).max(rest_len / anim_len);
            assert!(
                stretch <= 1.02,
                "joint {i} bone-length stretch {stretch:.4} exceeded 1.02x (rest={rest_len:.4}, anim={anim_len:.4})"
            );
        }
    }
    assert!(moved_joints >= 8, "expected animated joints after stepping, got {moved_joints}");
    assert_eq!(reg.telemetry_snapshot().palette_joint_capacity, 4_096);
    assert!(reg.telemetry_snapshot().gpu_skinning_active);
    assert!(!reg.telemetry_snapshot().cpu_skinning_fallback);
    assert_eq!(reg.telemetry_snapshot().cpu_uploaded_vertices, 0);
}
