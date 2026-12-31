// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Single-owner frame pose commit path for `CameraDirector`.
//! Centralizes Reverse-Z query, frustum near/far/FOV setup, `SE(3)` SLERP transition
//! evaluation, portal pose submission, and `window.__webizenCameraTelemetry` publication.

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
use qualia_core_db::QualiaPortal;
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
use wasm_bindgen::JsValue;

use super::modes::CameraMode;
use super::se3_slerp::SampledPose6Dof;
use super::CameraDirector;
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
use super::with_director_mut;

/// Complete per-frame camera submission request consumed exclusively by `CameraDirector`.
#[derive(Clone, Copy, Debug)]
pub struct CameraPoseCommit {
    pub mode: CameraMode,
    pub eye: [f32; 3],
    pub quat: [f32; 4],
    pub orbit_target: Option<[f32; 3]>,
    pub force_6dof: bool,
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub fov_y_deg: f32,
    pub viewport_w: f32,
    pub viewport_h: f32,
    pub near_m: f32,
    pub far_m: f32,
    pub occluded: bool,
    pub hit_rays: u8,
    pub pitch_whip_rad: f32,
    pub cockpit_lag_m: f32,
    pub eye_pivot_offset_m: f32,
}

impl CameraDirector {
    /// Pure-Rust frame-pose evaluation & telemetry recording (usable without a live GPU portal).
    pub fn prepare_frame_commit(
        &mut self,
        stamp_ms: f64,
        commit: &CameraPoseCommit,
        reverse_z_infinite: bool,
        reduced_motion: bool,
    ) -> SampledPose6Dof {
        self.record_frame_telemetry(
            commit.mode,
            commit.eye,
            commit.quat,
            commit.yaw,
            commit.pitch,
            commit.zoom,
            commit.fov_y_deg,
            commit.viewport_w,
            commit.viewport_h,
            commit.near_m,
            commit.far_m,
            commit.occluded,
            commit.hit_rays,
            commit.pitch_whip_rad,
            commit.cockpit_lag_m,
            commit.eye_pivot_offset_m,
            reverse_z_infinite,
        );
        self.evaluate(
            stamp_ms,
            commit.eye,
            commit.quat,
            commit.fov_y_deg,
            reduced_motion,
        )
    }

    /// Sole authoritative writer of the `QualiaPortal` camera pose, frustum planes, and FOV per frame.
    /// Coordinator `frame_loop.rs` and camera subsystems route all pose commits through this method.
    #[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
    pub fn commit_frame_pose(
        &mut self,
        portal: &mut QualiaPortal,
        stamp_ms: f64,
        commit: CameraPoseCommit,
        reduced_motion: bool,
    ) -> Result<(), JsValue> {
        let rev_z = portal.is_reverse_z_infinite();
        let was_transitioning = self.is_active();
        portal.set_camera_fov(commit.fov_y_deg);
        portal.set_camera_near_plane(commit.near_m);
        portal.set_camera_far_plane(commit.far_m);

        let sampled = self.prepare_frame_commit(stamp_ms, &commit, rev_z, reduced_motion);

        let res = if !commit.force_6dof && (!was_transitioning || !self.is_active()) {
            if let Some(target) = commit.orbit_target {
                portal.set_camera_target(
                    commit.yaw,
                    commit.pitch,
                    commit.zoom,
                    target[0],
                    target[1],
                    target[2],
                )
            } else {
                portal.set_camera_pose_6dof(
                    sampled.eye[0],
                    sampled.eye[1],
                    sampled.eye[2],
                    sampled.quat[0],
                    sampled.quat[1],
                    sampled.quat[2],
                    sampled.quat[3],
                    sampled.fov_y_deg,
                    commit.near_m,
                );
                Ok(())
            }
        } else {
            portal.set_camera_pose_6dof(
                sampled.eye[0],
                sampled.eye[1],
                sampled.eye[2],
                sampled.quat[0],
                sampled.quat[1],
                sampled.quat[2],
                sampled.quat[3],
                sampled.fov_y_deg,
                commit.near_m,
            );
            Ok(())
        };

        res
    }
}

/// Thread-local convenience wrapper delegating straight to [`CameraDirector::commit_frame_pose`].
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub fn commit_frame_pose_global(
    portal: &mut QualiaPortal,
    stamp_ms: f64,
    commit: CameraPoseCommit,
    reduced_motion: bool,
) -> Result<(), JsValue> {
    let res = with_director_mut(|d| d.commit_frame_pose(portal, stamp_ms, commit, reduced_motion));
    super::publish_camera_telemetry();
    res
}
