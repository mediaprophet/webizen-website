//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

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
        let rect = w.canvas.get_bounding_client_rect();
        let vw = if rect.width() > 0.0 {
            rect.width()
        } else {
            w.canvas.width() as f64
        };
        let vh = if rect.height() > 0.0 {
            rect.height()
        } else {
            w.canvas.height() as f64
        };
        let (new_yaw, new_target) =
            apply_portrait_observe_offset(w.goal.yaw, w.goal.target, vw, vh);
        if new_yaw != w.goal.yaw || new_target != w.goal.target {
            w.goal.yaw = new_yaw;
            w.goal.target = new_target;
            w.camera.yaw = w.goal.yaw;
            w.camera.target = w.goal.target;
            super::super::set_camera(w)?;
        }
    }
    if matches!(mode, MovementMode::WalkExplore | MovementMode::FlyGlide) {
        let dt_s = (dt_ms as f64 / 1000.0).clamp(0.0, 0.05);
        let obstacles_3d = super::super::play::active_camera_obstacles_3d();
        let mut pose_6dof_override: Option<([f32; 3], [f32; 4])> = None;
        let mut ik_pose_snapshot: Option<(CharacterPose, f64)> = None;
        ENGINE.with(|e| {
            let mut core = e.borrow_mut();
            // If an external place selection moved w.goal.target, adopt it cleanly.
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
                // 1st-Person Head Rig (`CAM-01`, `CAM-02`, `CAM-07`):
                // True zero-offset eye pivot at `[pos.x, eye_y, pos.z]` (`1.65 m` standing,
                // `1.05 m` crouching, `0.85 m` sitting) with full `+-1.48 rad` pitch and only
                // a `0.12 m` safety floor (never forced to `2.0 m`!).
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
                let eye = [core.pos[0] as f32, eye_y as f32, core.pos[2] as f32];
                let quat = crate::camera_boundary::pose_6dof_quat_from_yaw_pitch_roll(
                    core.yaw, core.pitch, 0.0,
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
                // 3rd-Person Over-Shoulder Walk (`+0.36 m` right, `-0.10 m` vertical, `tau = 55 ms`)
                // or `FlyGlide` camera with 3D spring-arm distance pull-in (`CAM-06`, `CAM-07`).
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
                let mut cam_yaw = core.yaw;
                let mut cam_pitch = core.pitch;
                let mut cam_zoom = core.active_zoom();
                let mut cam_target = [
                    core.smoothed_cam_target[0] as f32,
                    core.smoothed_cam_target[1] as f32,
                    core.smoothed_cam_target[2] as f32,
                ];
                if core.regime == ScaleRegime::LocalEnu && !core.rhizosphere_xray {
                    let clearance = if cam_zoom <= 0.35 {
                        crate::camera_boundary::FIRST_PERSON_SAFETY_CLEARANCE_M
                    } else {
                        crate::camera_boundary::DEFAULT_CAMERA_GROUND_CLEARANCE_M
                    };
                    let clamped = crate::camera_boundary::resolve_spring_arm_occlusion(
                        core.smoothed_cam_target,
                        cam_yaw as f64,
                        cam_pitch as f64,
                        cam_zoom as f64,
                        clearance,
                        &obstacles_3d,
                        |gx, gz| active_walk_bounds_and_height(gx, gz).0,
                    );
                    if clamped.clamped {
                        cam_pitch = clamped.pitch as f32;
                        cam_zoom = clamped.distance as f32;
                        cam_target = [
                            clamped.target[0] as f32,
                            clamped.target[1] as f32,
                            clamped.target[2] as f32,
                        ];
                    }
                    if cam_zoom > 0.45 {
                        let t64 = [
                            cam_target[0] as f64,
                            cam_target[1] as f64,
                            cam_target[2] as f64,
                        ];
                        let eye64 = crate::camera_boundary::orbit_eye_xyz(
                            t64,
                            cam_yaw as f64,
                            cam_pitch as f64,
                            cam_zoom as f64,
                        );
                        let dx = eye64[0] - t64[0];
                        let dy = eye64[1] - t64[1];
                        let dz = eye64[2] - t64[2];
                        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                        if dist > 1e-4 {
                            let boom_dir = [dx / dist, dy / dist, dz / dist];
                            if let Some(hit_d) = super::super::hmc_physics::raycast_camera_obb_distance(
                                t64, boom_dir, dist,
                            ) {
                                cam_zoom = cam_zoom.min((hit_d - 0.18).max(0.45) as f32);
                            }
                        }
                    }
                    let _ = &mut cam_yaw;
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
        w.portal.set_camera_fov(45.0);
        let stamp_ms = w.last_frame.max(super::super::now());
        if let Some((eye, quat)) = pose_6dof_override {
            if super::super::camera_director::is_transition_active() {
                super::super::camera_director::apply_pose_with_transition(
                    &mut w.portal,
                    stamp_ms,
                    eye,
                    quat,
                    45.0,
                    0.04,
                    reduced,
                );
            } else {
                w.portal.set_camera_pose_6dof(
                    eye[0], eye[1], eye[2], quat[0], quat[1], quat[2], quat[3], 45.0, 0.04,
                );
            }
        } else if super::super::camera_director::is_transition_active() {
            super::super::clamp_camera_to_ground_in_local_enu(&mut w.camera);
            let c = &w.camera;
            let (target_eye, target_quat) =
                super::super::camera_director::orbit_camera_to_pose_6dof(
                    c.target, c.yaw, c.pitch, c.zoom,
                );
            let near_m = if c.zoom <= 0.35 { 0.04 } else { 0.05 };
            super::super::camera_director::apply_pose_with_transition(
                &mut w.portal,
                stamp_ms,
                target_eye,
                target_quat,
                45.0,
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
