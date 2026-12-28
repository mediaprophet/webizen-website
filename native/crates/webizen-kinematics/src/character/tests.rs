//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Unit tests for playable human explorer `SKL2` skeleton, two-bone IK, camera rig, and assets.

use super::*;

fn dist2(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

fn dist3(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

#[test]
fn skl2_rest_pose_has_28_joints_and_valid_hierarchy() {
    assert_eq!(SKL2_REST_JOINTS.len(), SKL2_JOINT_COUNT);
    assert_eq!(SKL2_JOINT_COUNT, 28);
    let rest = rest_pose_28();
    assert_eq!(rest.len(), 28);
    for (i, spec) in SKL2_REST_JOINTS.iter().enumerate() {
        assert_eq!(spec.index, i);
        if i == 0 {
            assert_eq!(spec.parent_index, -1);
            assert!((spec.rest_world_m[1] - STANDING_HIP_HEIGHT_M).abs() < 1e-4);
        } else {
            assert!(spec.parent_index >= 0 && (spec.parent_index as usize) < i);
        }
        assert_eq!(rest[i].local_pos_m, spec.rest_world_m);
    }
    // Cranial vertex: head joint y (1.59) + 0.15 m == 1.74 m stature.
    assert!((rest[joint::HEAD].local_pos_m[1] + 0.15 - ADULT_STATURE_M).abs() < 1e-4);
    assert!((rest[joint::ANKLE_L].local_pos_m[1] - ANKLE_HEIGHT_M).abs() < 1e-4);
    assert!((rest[joint::ANKLE_R].local_pos_m[1] - ANKLE_HEIGHT_M).abs() < 1e-4);
}

#[test]
fn two_bone_foot_ik_grounds_both_feet_on_20_degree_slope() {
    let slope_rad = 20.0_f32.to_radians();
    // Lateral / stance elevation difference across ~0.55 m on a 20 deg slope (~0.10 m each side).
    let base_y = 4.50_f32;
    let dh = 0.28 * slope_rad.tan();
    let ground_left_y = base_y + dh;
    let ground_right_y = base_y - dh;

    let pose = evaluate_character_pose(
        CharacterPoseState::IdleBreathing,
        ground_left_y,
        ground_right_y,
        slope_rad,
        0.0,
        0.016,
        false,
    );

    assert!(
        (pose.left_foot_world_y_m - ground_left_y).abs() < 0.005,
        "left foot expected {ground_left_y:.4}, got {:.4}",
        pose.left_foot_world_y_m
    );
    assert!(
        (pose.right_foot_world_y_m - ground_right_y).abs() < 0.005,
        "right foot expected {ground_right_y:.4}, got {:.4}",
        pose.right_foot_world_y_m
    );
    // Uphill (left) knee must flex more than downhill (right) knee.
    assert!(
        pose.joints[joint::KNEE_L].rotation_rad[0]
            > pose.joints[joint::KNEE_R].rotation_rad[0],
        "uphill knee should flex more than downhill knee"
    );
    // Verify segment lengths are preserved by the analytic 2-bone IK solver.
    let hip_l = pose.joints[joint::HIP_L].local_pos_m;
    let knee_l = pose.joints[joint::KNEE_L].local_pos_m;
    let ankle_l = pose.joints[joint::ANKLE_L].local_pos_m;
    assert!(
        (dist2([hip_l[2], hip_l[1]], [knee_l[2], knee_l[1]]) - LEG_UPPER_LENGTH_M).abs() < 1e-3
    );
    assert!(
        (dist2([knee_l[2], knee_l[1]], [ankle_l[2], ankle_l[1]]) - LEG_LOWER_LENGTH_M).abs()
            < 1e-3
    );
    // Spine leans into uphill slope.
    assert!(pose.slope_lean_rad > 0.0);
}

#[test]
fn seated_driver_pose_and_steering_wheel_hand_tracking() {
    let straight = evaluate_character_pose(
        CharacterPoseState::SeatedDriver,
        4.5,
        4.5,
        0.0,
        0.0,
        0.016,
        false,
    );
    assert!(
        (straight.joints[joint::HIP_L].rotation_rad[0] - SEATED_DRIVER_HIP_PITCH_DEG.to_radians())
            .abs()
            < 1e-4
    );
    assert!(
        (straight.joints[joint::KNEE_L].rotation_rad[0]
            - SEATED_DRIVER_KNEE_PITCH_DEG.to_radians())
            .abs()
            < 1e-4
    );

    let pelvis = SEATED_DRIVER_PELVIS_OFFSET_M;
    let expected_l = [
        pelvis[0] + STEERING_WHEEL_TARGET_L_M[0],
        pelvis[1] + STEERING_WHEEL_TARGET_L_M[1],
        pelvis[2] + STEERING_WHEEL_TARGET_L_M[2],
    ];
    let expected_r = [
        pelvis[0] + STEERING_WHEEL_TARGET_R_M[0],
        pelvis[1] + STEERING_WHEEL_TARGET_R_M[1],
        pelvis[2] + STEERING_WHEEL_TARGET_R_M[2],
    ];
    assert!(dist3(straight.left_hand_target_local_m, expected_l) < 1e-4);
    assert!(dist3(straight.right_hand_target_local_m, expected_r) < 1e-4);

    // Steering left (+0.6 rad) rotates rim targets symmetrically around wheel center.
    let steered = evaluate_character_pose(
        CharacterPoseState::SeatedDriver,
        4.5,
        4.5,
        0.0,
        0.6,
        0.016,
        false,
    );
    assert!(
        steered.left_hand_target_local_m[1] > straight.left_hand_target_local_m[1],
        "left hand should rise on +0.6 rad steering input"
    );
    assert!(
        steered.right_hand_target_local_m[1] < straight.right_hand_target_local_m[1],
        "right hand should lower on +0.6 rad steering input"
    );
    // Wheel radius from center stays invariant under rotation.
    let wheel_center = [
        pelvis[0] + STEERING_WHEEL_CENTER_REL_PELVIS_M[0],
        pelvis[1] + STEERING_WHEEL_CENTER_REL_PELVIS_M[1],
        pelvis[2] + STEERING_WHEEL_CENTER_REL_PELVIS_M[2],
    ];
    let r0 = dist3(straight.left_hand_target_local_m, wheel_center);
    let r1 = dist3(steered.left_hand_target_local_m, wheel_center);
    assert!((r0 - r1).abs() < 1e-4, "steering rim radius changed: {r0} vs {r1}");
    // Wrist IK tracks the rotated steering target.
    assert!(
        dist3(
            steered.joints[joint::WRIST_L].local_pos_m,
            steered.left_hand_target_local_m
        ) < 0.08
    );
}

#[test]
fn first_and_third_person_camera_clamps_above_terrain() {
    let char_pos = [0.0, 5.0, 0.0];
    let fp = compute_character_camera(
        CameraPerspective::FirstPerson,
        char_pos,
        0.0,
        0.0,
        3.4,
        |_, _| 5.0,
    );
    assert!((fp.eye_pos[1] - (5.0 + EYE_HEIGHT_M)).abs() < 1e-4);
    assert!(!fp.terrain_clamped);

    // Steep hill rising directly behind the character (+z when yaw = 0, fwd = -z).
    let tp_clamped = compute_character_camera(
        CameraPerspective::ThirdPersonChase,
        char_pos,
        0.0,
        -0.35,
        3.4,
        |_x, z| 5.0 + z.max(0.0) * 1.5,
    );
    let terrain_under_cam = 5.0 + tp_clamped.eye_pos[2].max(0.0) * 1.5;
    assert!(tp_clamped.terrain_clamped);
    assert!(
        tp_clamped.eye_pos[1] >= terrain_under_cam + THIRD_PERSON_TERRAIN_CLEARANCE_M - 1e-4,
        "3rd-person camera {} fell below terrain+0.35 ({})",
        tp_clamped.eye_pos[1],
        terrain_under_cam + THIRD_PERSON_TERRAIN_CLEARANCE_M
    );
    // Right-shoulder framing offset (x > 0 when yaw = 0 -> right = [+1, 0, 0]).
    assert!(tp_clamped.target_pos[0] > char_pos[0]);
}

#[test]
fn anatomy_xray_and_device_tier_select_verified_assets() {
    assert_eq!(
        select_character_asset_url(DeviceTier::TierA_DesktopWebGPU, AnatomyXRayMode::Integument),
        HOMO_SAPIENS_LOD0_URL
    );
    assert_eq!(
        select_character_asset_url(
            DeviceTier::TierB_DesktopWebGL2_MobileWebGPU,
            AnatomyXRayMode::Integument
        ),
        HOMO_SAPIENS_LOD1_URL
    );
    assert_eq!(
        select_character_asset_url(DeviceTier::TierC_MobileWebGL2, AnatomyXRayMode::Integument),
        HOMO_SAPIENS_LOD2_URL
    );
    for tier in [
        DeviceTier::TierA_DesktopWebGPU,
        DeviceTier::TierB_DesktopWebGL2_MobileWebGPU,
        DeviceTier::TierC_MobileWebGL2,
    ] {
        let desc = select_character_asset(tier, AnatomyXRayMode::AnatomyXRay);
        assert_eq!(desc.url, HOMO_SAPIENS_ANATOMY_XRAY_URL);
        assert_eq!(desc.triangle_count, 5_088);
        assert_eq!(desc.bytes, 133_184);
        assert_eq!(desc.sha256.len(), 64);
        assert!(desc.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
    }
    for desc in [ASSET_LOD0, ASSET_LOD1, ASSET_LOD2, ASSET_ANATOMY_XRAY] {
        assert_eq!(desc.sha256.len(), 64);
        assert!(desc.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
    }
    assert_eq!(
        ASSET_LOD0.with_cartridge_sha256("cartridge-digest-lod0").sha256,
        "cartridge-digest-lod0"
    );
    let resolved = select_character_asset_with_override(
        DeviceTier::TierA_DesktopWebGPU,
        AnatomyXRayMode::Integument,
        [(HOMO_SAPIENS_LOD0_URL, "cartridge-override-digest")],
    );
    assert_eq!(resolved.url, HOMO_SAPIENS_LOD0_URL);
    assert_eq!(resolved.sha256, "cartridge-override-digest");
    assert_eq!(resolved.triangle_count, 7_432);
    assert_eq!(
        select_character_asset_url_for_tier_id("tier-a", AnatomyXRayMode::Integument),
        HOMO_SAPIENS_LOD0_URL
    );
    assert_eq!(
        select_character_asset_url_for_tier_id("tier-c", AnatomyXRayMode::Integument),
        HOMO_SAPIENS_LOD2_URL
    );
}

#[test]
fn explorer_character_respects_reduced_motion_and_toggles() {
    let mut ch = ExplorerCharacter::new(DeviceTier::TierA_DesktopWebGPU);
    assert_eq!(ch.perspective, CameraPerspective::ThirdPersonChase);
    assert_eq!(ch.toggle_perspective(), CameraPerspective::FirstPerson);
    assert_eq!(ch.toggle_perspective(), CameraPerspective::ThirdPersonChase);

    assert_eq!(ch.anatomy_xray, AnatomyXRayMode::Integument);
    assert_eq!(ch.active_asset_url(), HOMO_SAPIENS_LOD0_URL);
    assert_eq!(ch.toggle_anatomy_xray(), AnatomyXRayMode::AnatomyXRay);
    assert_eq!(ch.active_asset_url(), HOMO_SAPIENS_ANATOMY_XRAY_URL);

    let pose_reduced = ch.update_pose(
        CharacterPoseState::Walking,
        4.5,
        4.5,
        0.0,
        0.0,
        0.05,
        true,
    );
    assert_eq!(pose_reduced.chest_expansion_m, 0.0);
    assert_eq!(pose_reduced.gait_phase_rad, 0.0);
}

#[test]
fn pose_classification_inspect_reach_and_gait_progression() {
    assert_eq!(
        CharacterPoseState::classify(0.0, true, false, false),
        CharacterPoseState::IdleBreathing
    );
    assert_eq!(
        CharacterPoseState::classify(1.8, true, false, false),
        CharacterPoseState::Walking
    );
    assert_eq!(
        CharacterPoseState::classify(4.5, true, false, false),
        CharacterPoseState::Jogging
    );
    assert_eq!(
        CharacterPoseState::classify(7.5, true, false, false),
        CharacterPoseState::Sprinting
    );
    assert_eq!(
        CharacterPoseState::classify(2.0, false, false, false),
        CharacterPoseState::Airborne
    );
    assert_eq!(
        CharacterPoseState::classify(0.0, true, true, false),
        CharacterPoseState::Inspecting
    );
    assert_eq!(
        CharacterPoseState::classify(12.0, true, false, true),
        CharacterPoseState::SeatedDriver
    );

    let inspect = evaluate_character_pose(
        CharacterPoseState::Inspecting,
        4.5,
        4.5,
        0.0,
        0.0,
        0.05,
        false,
    );
    assert!(inspect.joints[joint::WRIST_L].local_pos_m[2] > 0.25);
    assert!(inspect.joints[joint::WRIST_R].local_pos_m[2] > 0.25);

    let mut ch = ExplorerCharacter::new(DeviceTier::TierB_DesktopWebGL2_MobileWebGPU);
    ch.update_pose(CharacterPoseState::Jogging, 4.5, 4.5, 0.0, 0.0, 0.05, false);
    let phase_1 = ch.gait_phase_rad;
    ch.update_pose(CharacterPoseState::Jogging, 4.5, 4.5, 0.0, 0.0, 0.05, false);
    assert!(ch.gait_phase_rad > phase_1);

    // Crouching & Sitting postures lower pelvis while keeping feet grounded via 2-bone IK.
    assert_eq!(
        CharacterPoseState::classify_with_posture(0.5, true, false, false, true, false),
        CharacterPoseState::Crouching
    );
    assert_eq!(
        CharacterPoseState::classify_with_posture(0.0, true, false, false, false, true),
        CharacterPoseState::SittingGround
    );
    let crouch_pose = evaluate_character_pose(
        CharacterPoseState::Crouching,
        4.5,
        4.5,
        0.0,
        0.0,
        0.016,
        false,
    );
    assert!(crouch_pose.pelvis_offset_m[1] < STANDING_HIP_HEIGHT_M - 0.30);

    // Head-proximity zoom cull & smooth 0.85 -> 0.35 m Hermite ramp (WP-43).
    assert!(!avatar_visibility_for_zoom(false, 3.4));
    assert!(!avatar_visibility_for_zoom(true, 0.61));
    assert!(avatar_visibility_for_zoom(true, 0.62));
    assert!(avatar_visibility_for_zoom(true, 3.4));
    assert_eq!(avatar_proximity_ramp_for_zoom(false, 2.0).0, 0.0);
    assert_eq!(avatar_proximity_ramp_for_zoom(true, 0.35).0, 0.0);
    assert_eq!(avatar_proximity_ramp_for_zoom(true, 0.85), (1.0, 0.0));
    let (mid_sc, mid_dy) = avatar_proximity_ramp_for_zoom(true, 0.60);
    assert!(mid_sc > 0.22 && mid_sc < 1.0 && mid_dy < 0.0);

    let seated = evaluate_character_pose(
        CharacterPoseState::SeatedDriver,
        2.0,
        2.0,
        0.0,
        0.35,
        0.016,
        false,
    );
    for (jname, q) in seated_driver_ik_joint_quats(&seated) {
        assert!(!jname.is_empty());
        let norm = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
        assert!((norm - 1.0).abs() < 1e-9);
    }
}
