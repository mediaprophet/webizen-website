// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

use wasm_bindgen::JsValue;

use super::super::character::CharacterPose;
use super::super::ocs_frames::ScaleRegime;
use super::effects::{
    apply_explorer_ik_joint_deltas, sync_locomotion_receipt, update_riparian_water_wakes,
};
use super::math::apply_portrait_observe_offset;
use super::state::{current_mode, ENGINE};
use super::terrain::active_walk_bounds_and_height;
use super::types::{
    wrap_yaw_pi, ExplorerPosture, MovementMode, CLIP_FADE_S, CROUCH_EYE_HEIGHT_M, EYE_HEIGHT_M,
    FIRST_PERSON_WALK_ZOOM, SHOULDER_FOLLOW_TAU_S, SIT_EYE_HEIGHT_M,
};

/// Apply held locomotion (Observe steer or WalkExplore / FlyGlide kinematics) and clip forwarding.
pub fn tick(w: &mut super::super::World, dt_ms: f32) -> Result<(), JsValue> {
    let reduced = w.reduced;
    let mode = current_mode();
    let needs_portrait_check = ENGINE.with(|e| {
        let mut core = e.borrow_mut();
        if core.portrait_framing_applied {
            false
        } else {
            core.portrait_framing_applied = true;
            true
        }
    });
    if needs_portrait_check
        && mode == MovementMode::ObserveOrbit
        && !w.play_mode
        && w.last_input == 0.0
    {
        let (vw, vh) = super::super::camera_director::canvas_viewport_dims(&w.canvas);
        let (new_yaw, new_target) =
            apply_portrait_observe_offset(w.goal.yaw, w.goal.target, vw as f64, vh as f64);
        if new_yaw != w.goal.yaw || new_target != w.goal.target {
            w.goal.yaw = new_yaw;
            w.goal.target = new_target;
            w.camera.yaw = w.goal.yaw;
            w.camera.target = w.goal.target;
            super::super::set_camera(w)?;
        }
    }
    if matches!(mode, MovementMode::WalkExplore | MovementMode::FlyGlide) {
        let dt_s = (dt_ms as f64 / 1000.0).clamp(0.0, 0.25);
        let obstacles_3d = super::super::play::active_camera_obstacles_3d();
        let mut pose_6dof_override: Option<([f32; 3], [f32; 4])> = None;
        let mut ik_pose_snapshot: Option<(CharacterPose, f64)> = None;
        let mut cam_occluded = false;
        let mut cam_hit_rays = 0u8;
        ENGINE.with(|e| {
            let mut core = e.borrow_mut();
            if (w.goal.target[0] - core.last_camera_target[0]).abs()
                + (w.goal.target[1] - core.last_camera_target[1]).abs()
                + (w.goal.target[2] - core.last_camera_target[2]).abs()
                > 0.35
            {
                let (_, min_x, max_x, min_z, max_z) = active_walk_bounds_and_height(
                    w.goal.target[0] as f64,
                    w.goal.target[2] as f64,
                );
                let x = (w.goal.target[0] as f64).clamp(min_x, max_x);
                let z = (w.goal.target[2] as f64).clamp(min_z, max_z);
                let (ground, _, _, _, _) = active_walk_bounds_and_height(x, z);
                core.pos[0] = x;
                core.pos[2] = z;
                core.pos[1] = if core.mode == MovementMode::FlyGlide {
                    (w.goal.target[1] as f64).max(ground + 4.0)
                } else {
                    ground
                };
                let eye_offset = match core.posture {
                    ExplorerPosture::Standing => EYE_HEIGHT_M,
                    ExplorerPosture::Crouching => CROUCH_EYE_HEIGHT_M,
                    ExplorerPosture::Sitting => SIT_EYE_HEIGHT_M,
                };
                core.eye_y = if core.mode == MovementMode::FlyGlide {
                    core.pos[1]
                } else {
                    ground + eye_offset
                };
                core.yaw = wrap_yaw_pi(w.goal.yaw);
                let lim = core.pitch_limit();
                core.pitch = w.goal.pitch.clamp(-lim, lim);
                core.walk_goal = None;
                core.smoothed_cam_target = core.desired_walk_target_f64();
            }
            core.step(dt_s, reduced);
            if core.mode == MovementMode::WalkExplore {
                ik_pose_snapshot = Some((core.character.last_pose.clone(), core.last_slope_deg));
            }

            if core.mode == MovementMode::WalkExplore && !core.third_person {
                // True 0.0 m eye-pivot 1st-person pose (`1.65 m / 1.05 m / 0.85 m`, full `±88°` pitch).
                let bob_y = if reduced {
                    0.0
                } else {
                    (core.character.last_pose.chest_expansion_m * 0.45) as f64
                };
                let mut eye_y = core.eye_y + bob_y;
                if core.regime == ScaleRegime::LocalEnu && !core.rhizosphere_xray {
                    let g = active_walk_bounds_and_height(core.pos[0], core.pos[2]).0;
                    let floor_y = g + crate::camera_boundary::FIRST_PERSON_SAFETY_CLEARANCE_M;
                    if eye_y < floor_y {
                        eye_y = floor_y;
                    }
                }
                let eye_h = eye_y - core.pos[1];
                let (eye, quat, _) = super::super::camera_director::evaluate_first_person_pose(
                    core.pos, eye_h, core.yaw, core.pitch,
                );
                pose_6dof_override = Some((eye, quat));

                let micro = FIRST_PERSON_WALK_ZOOM as f64;
                let horiz = micro * (core.pitch as f64).cos();
                let fwd_target = [
                    (core.pos[0] - horiz * (core.yaw as f64).sin()) as f32,
                    (eye_y - micro * (core.pitch as f64).sin()) as f32,
                    (core.pos[2] - horiz * (core.yaw as f64).cos()) as f32,
                ];
                core.smoothed_cam_target = [core.pos[0], eye_y, core.pos[2]];
                w.camera.yaw = core.yaw;
                w.camera.pitch = core.pitch;
                w.camera.zoom = FIRST_PERSON_WALK_ZOOM;
                w.camera.target = fwd_target;
                w.goal = w.camera.clone();
                core.last_camera_target = w.camera.target;
            } else {
                // 3rd-person over-shoulder walk or FlyGlide with 5-ray damped spring arm (no pitch whip).
                let desired_t = core.desired_walk_target_f64();
                let jump_sq = (desired_t[0] - core.smoothed_cam_target[0]).powi(2)
                    + (desired_t[1] - core.smoothed_cam_target[1]).powi(2)
                    + (desired_t[2] - core.smoothed_cam_target[2]).powi(2);
                if reduced || dt_s <= 0.0 || jump_sq > 64.0 || core.mode == MovementMode::FlyGlide {
                    core.smoothed_cam_target = desired_t;
                } else {
                    let alpha = 1.0 - (-dt_s / SHOULDER_FOLLOW_TAU_S).exp();
                    for i in 0..3 {
                        core.smoothed_cam_target[i] +=
                            (desired_t[i] - core.smoothed_cam_target[i]) * alpha;
                    }
                }
                let cam_yaw = core.yaw;
                let cam_pitch = core.pitch;
                let mut cam_zoom = core.active_zoom();
                let cam_target = [
                    core.smoothed_cam_target[0] as f32,
                    core.smoothed_cam_target[1] as f32,
                    core.smoothed_cam_target[2] as f32,
                ];
                if core.regime == ScaleRegime::LocalEnu && !core.rhizosphere_xray && cam_zoom > 0.35
                {
                    let arm = super::super::camera_director::with_director_mut(|d| {
                        d.spring_arm.resolve(
                            cam_target,
                            cam_yaw,
                            cam_pitch,
                            cam_zoom,
                            crate::camera_boundary::DEFAULT_CAMERA_GROUND_CLEARANCE_M as f32,
                            (dt_s as f32).clamp(0.001, 0.05),
                            reduced,
                            &obstacles_3d,
                            |orig, ray_dir, max_t| {
                                let bvh_hit = super::super::play::physics::raycast_world_bvh(
                                    orig, ray_dir, max_t,
                                )
                                .map(|(_, toi, _)| toi);
                                let obb_hit = super::super::hmc_physics::raycast_camera_obb_distance(
                                    [orig[0] as f64, orig[1] as f64, orig[2] as f64],
                                    [ray_dir[0] as f64, ray_dir[1] as f64, ray_dir[2] as f64],
                                    max_t as f64,
                                )
                                .map(|d| d as f32);
                                match (bvh_hit, obb_hit) {
                                    (Some(a), Some(b)) => Some(a.min(b)),
                                    (Some(a), None) => Some(a),
                                    (None, Some(b)) => Some(b),
                                    (None, None) => None,
                                }
                            },
                            |gx, gz| active_walk_bounds_and_height(gx, gz).0,
                        )
                    });
                    cam_zoom = arm.distance_m;
                    cam_occluded = arm.occluded;
                    cam_hit_rays = arm.hit_ray_count;
                }
                w.camera.yaw = cam_yaw;
                w.camera.pitch = cam_pitch;
                w.camera.zoom = cam_zoom;
                w.camera.target = cam_target;
                w.goal = w.camera.clone();
                core.last_camera_target = w.camera.target;
            }
        });
        if let Some((ref ik_pose, slope_deg)) = ik_pose_snapshot {
            apply_explorer_ik_joint_deltas(&mut w.portal, ik_pose, slope_deg);
        }
        let (vw, vh) = super::super::camera_director::canvas_viewport_dims(&w.canvas);
        let (fov_y, _) = super::super::camera_director::resolve_hor_plus_fov(vw, vh, 45.0);
        w.portal.set_camera_fov(fov_y);
        let stamp_ms = w.last_frame.max(super::super::now());
        if let Some((eye, quat)) = pose_6dof_override {
            super::super::camera_director::with_director_mut(|d| {
                d.record_frame_telemetry(
                    super::super::camera_director::CameraMode::FirstPersonWalk,
                    eye,
                    quat,
                    w.camera.yaw,
                    w.camera.pitch,
                    0.0,
                    fov_y,
                    vw,
                    vh,
                    0.04,
                    250_000.0,
                    false,
                    0,
                    0.0,
                    0.0,
                );
            });
            if super::super::camera_director::is_transition_active() {
                super::super::camera_director::apply_pose_with_transition(
                    &mut w.portal,
                    stamp_ms,
                    eye,
                    quat,
                    fov_y,
                    0.04,
                    reduced,
                );
            } else {
                w.portal.set_camera_pose_6dof(
                    eye[0], eye[1], eye[2], quat[0], quat[1], quat[2], quat[3], fov_y, 0.04,
                );
                super::super::camera_director::publish_camera_telemetry();
            }
        } else if super::super::camera_director::is_transition_active() {
            super::super::clamp_camera_to_ground_in_local_enu(&mut w.camera);
            let c = &w.camera;
            let (target_eye, target_quat) =
                super::super::camera_director::orbit_camera_to_pose_6dof(
                    c.target, c.yaw, c.pitch, c.zoom,
                );
            let near_m = if c.zoom <= 0.35 { 0.04 } else { 0.05 };
            super::super::camera_director::with_director_mut(|d| {
                d.record_frame_telemetry(
                    super::super::camera_director::CameraMode::ThirdPersonShoulder,
                    target_eye,
                    target_quat,
                    c.yaw,
                    c.pitch,
                    c.zoom,
                    fov_y,
                    vw,
                    vh,
                    near_m,
                    250_000.0,
                    cam_occluded,
                    cam_hit_rays,
                    0.0,
                    c.zoom,
                );
            });
            super::super::camera_director::apply_pose_with_transition(
                &mut w.portal,
                stamp_ms,
                target_eye,
                target_quat,
                fov_y,
                near_m,
                reduced,
            );
            if !super::super::camera_director::is_transition_active() {
                super::super::set_camera(w)?;
            }
        } else {
            super::super::set_camera(w)?;
        }
        sync_locomotion_receipt(w);
    }

    let mut clips = [(0u64, 0u64); 8];
    let play = w.play_mode;
    let n = match w.macros.as_mut() {
        Some(live) => {
            if mode == MovementMode::ObserveOrbit && !super::super::play::is_vehicle_active() {
                let _ = live.tick_steer_mode(dt_ms, reduced, play);
            }
            live.take_pending_clips(&mut clips)
        }
        None => 0,
    };
    if reduced {
        return Ok(());
    }
    for &(joint, clip) in clips[..n].iter() {
        if clip == 0 {
            continue;
        }
        let _ = w.portal.select_scene_animation_clip(joint, clip, CLIP_FADE_S);
    }
    update_riparian_water_wakes(w)?;
    Ok(())
}
