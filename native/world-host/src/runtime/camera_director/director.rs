//! Stateful `SE(3)` camera transition director and `QualiaPortal` pose application.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::math::{
    normalize_quat_xyzw, slerp_quat_shortest_arc, smoothstep_c1, SampledPose6Dof,
};
#[cfg(feature = "qualia-runtime")]
use super::math::pose_from_camera_vectors;
use std::cell::RefCell;

#[cfg(feature = "qualia-runtime")]
use qualia_core_db::QualiaPortal;

#[derive(Clone, Copy, Debug)]
struct ActiveTransition {
    from_eye: [f32; 3],
    from_quat: [f32; 4],
    from_fov_deg: f32,
    duration_ms: f32,
    start_stamp_ms: Option<f64>,
}

/// Stateful `SE(3)` camera transition director.
#[derive(Clone, Debug, Default)]
pub struct CameraDirector {
    active: Option<ActiveTransition>,
}

impl CameraDirector {
    pub const fn new() -> Self {
        Self { active: None }
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    #[inline]
    pub fn clear(&mut self) {
        self.active = None;
    }

    pub fn begin_transition(
        &mut self,
        from_eye: [f32; 3],
        from_quat: [f32; 4],
        from_fov_deg: f32,
        duration_ms: f32,
    ) {
        if from_eye.iter().any(|v| !v.is_finite()) || !duration_ms.is_finite() || duration_ms <= 0.0
        {
            self.active = None;
            return;
        }
        let safe_fov = if from_fov_deg.is_finite() {
            from_fov_deg.clamp(10.0, 120.0)
        } else {
            45.0
        };
        self.active = Some(ActiveTransition {
            from_eye,
            from_quat: normalize_quat_xyzw(from_quat),
            from_fov_deg: safe_fov,
            duration_ms: duration_ms.clamp(16.0, 5_000.0),
            start_stamp_ms: None,
        });
    }

    pub fn evaluate(
        &mut self,
        stamp_ms: f64,
        target_eye: [f32; 3],
        target_quat: [f32; 4],
        target_fov_deg: f32,
        reduced_motion: bool,
    ) -> SampledPose6Dof {
        let tgt_quat = normalize_quat_xyzw(target_quat);
        let tgt_fov = if target_fov_deg.is_finite() {
            target_fov_deg.clamp(10.0, 120.0)
        } else {
            45.0
        };

        if reduced_motion {
            self.active = None;
            return SampledPose6Dof {
                eye: target_eye,
                quat: tgt_quat,
                fov_y_deg: tgt_fov,
                progress_u: 1.0,
                active: false,
            };
        }

        let Some(mut tr) = self.active else {
            return SampledPose6Dof {
                eye: target_eye,
                quat: tgt_quat,
                fov_y_deg: tgt_fov,
                progress_u: 1.0,
                active: false,
            };
        };

        let start_ms = match tr.start_stamp_ms {
            Some(s) => s,
            None => {
                let s = if stamp_ms.is_finite() { stamp_ms } else { 0.0 };
                tr.start_stamp_ms = Some(s);
                self.active = Some(tr);
                s
            }
        };

        let elapsed_ms = if stamp_ms.is_finite() {
            (stamp_ms - start_ms).max(0.0)
        } else {
            tr.duration_ms as f64
        };
        let u = (elapsed_ms / (tr.duration_ms as f64)).clamp(0.0, 1.0) as f32;
        if u >= 1.0 {
            self.active = None;
            return SampledPose6Dof {
                eye: target_eye,
                quat: tgt_quat,
                fov_y_deg: tgt_fov,
                progress_u: 1.0,
                active: false,
            };
        }

        let s = smoothstep_c1(u);
        let eye = [
            tr.from_eye[0] + (target_eye[0] - tr.from_eye[0]) * s,
            tr.from_eye[1] + (target_eye[1] - tr.from_eye[1]) * s,
            tr.from_eye[2] + (target_eye[2] - tr.from_eye[2]) * s,
        ];
        let quat = slerp_quat_shortest_arc(tr.from_quat, tgt_quat, s);
        let fov_y_deg = tr.from_fov_deg + (tgt_fov - tr.from_fov_deg) * s;

        SampledPose6Dof {
            eye,
            quat,
            fov_y_deg,
            progress_u: u,
            active: true,
        }
    }
}

thread_local! {
    static DIRECTOR: RefCell<CameraDirector> = const { RefCell::new(CameraDirector::new()) };
}

/// Starts a smooth `SE(3)` SLERP transition on the runtime singleton director (`380 ms` default).
pub fn begin_mode_transition(
    from_eye: [f32; 3],
    from_quat: [f32; 4],
    from_fov_deg: f32,
    duration_ms: f32,
) {
    DIRECTOR.with(|d| {
        d.borrow_mut()
            .begin_transition(from_eye, from_quat, from_fov_deg, duration_ms);
    });
}

/// Returns `true` when an `SE(3)` mode or perspective transition is currently in progress.
pub fn is_transition_active() -> bool {
    DIRECTOR.with(|d| d.borrow().is_active())
}

/// Clears any active transition on the runtime singleton director.
#[allow(dead_code)]
pub fn clear_mode_transition() {
    DIRECTOR.with(|d| d.borrow_mut().clear());
}

/// Captures `(eye_xyz, quat_xyzw)` from `portal.camera_pose_vectors()`.
#[cfg(feature = "qualia-runtime")]
pub fn capture_portal_pose(portal: &QualiaPortal) -> Option<([f32; 3], [f32; 4])> {
    let pose_9 = portal.camera_pose_vectors();
    pose_from_camera_vectors(&pose_9)
}

/// Evaluates the active `SE(3)` transition (or instant pose when `reduced_motion == true` / idle)
/// and drives `portal.set_camera_pose_6dof(...)` smoothly without single-frame hard-cuts.
#[cfg(feature = "qualia-runtime")]
pub fn apply_pose_with_transition(
    portal: &mut QualiaPortal,
    stamp_ms: f64,
    target_eye: [f32; 3],
    target_quat: [f32; 4],
    target_fov_deg: f32,
    near_m: f32,
    reduced_motion: bool,
) {
    let sampled = DIRECTOR.with(|d| {
        d.borrow_mut().evaluate(
            stamp_ms,
            target_eye,
            target_quat,
            target_fov_deg,
            reduced_motion,
        )
    });
    portal.set_camera_pose_6dof(
        sampled.eye[0],
        sampled.eye[1],
        sampled.eye[2],
        sampled.quat[0],
        sampled.quat[1],
        sampled.quat[2],
        sampled.quat[3],
        sampled.fov_y_deg,
        near_m,
    );
}
