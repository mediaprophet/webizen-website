// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Single-Owner 6-DOF `CameraDirector` (`REQ-SIM-03`, `REQ-RENDER-04`):
//! - Evaluated once per frame with real `dt_s` (never hardcoded `1/60`)
//! - `Hor+` aspect-adaptive FOV (`>= 52°` horizontal on portrait `390x844`)
//! - Reverse-Z `Depth32Float` infinite far-plane metrics (`0.05 m .. 384,400 km+`)
//! - `SE(3)` shortest-arc quaternion SLERP transitions (`350..=650 ms`, `0 ms` reduced-motion)
//! - 5-ray 3D damped spring-arm occlusion without pitch whip
//! - Zero-lag chassis-parented Cockpit/Bonnet (`±115°` head-look) & `0 m` eye-pivot 1st-person (`±88°`).

#![allow(dead_code)]

pub mod modes;
pub mod se3_slerp;
pub mod spring_arm;

#[cfg(test)]
mod tests;

use std::cell::RefCell;

use serde::Serialize;

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
use qualia_core_db::QualiaPortal;

pub use modes::{
    apply_orbit_zoom, compute_yaw_aligned_orbit_pan, evaluate_chassis_parented_vehicle_pose,
    evaluate_first_person_pose, frame_bounding_sphere_specimen, CameraMode, SpecimenFraming,
    COCKPIT_HEAD_LOOK_MAX_PITCH_RAD, COCKPIT_HEAD_LOOK_MAX_YAW_RAD, EYE_HEIGHT_CROUCH_M,
    EYE_HEIGHT_SITTING_M, EYE_HEIGHT_STANDING_M, FIRST_PERSON_MAX_PITCH_RAD, ORBIT_ZOOM_MAX_M,
    ORBIT_ZOOM_MIN_M,
};
pub use se3_slerp::{
    avatar_proximity_fade_alpha, compute_hor_plus_fov_y_deg, compute_horizontal_fov_deg,
    normalize_quat_xyzw, orbit_camera_to_pose_6dof, pose_from_camera_vectors,
    quat_from_forward_up_rh, quat_rotate_vec3, reverse_z_infinite_perspective_rh,
    reverse_z_ndc_depth, shortest_arc_yaw_delta, slerp_quat_shortest_arc, smoothstep_c1,
    wrap_angle_pi_f32, wrap_angle_pi_f64, SampledPose6Dof, Se3TransitionState,
    AVATAR_PROXIMITY_FADE_INNER_M, AVATAR_PROXIMITY_FADE_OUTER_M, DEFAULT_BASE_FOV_Y_DEG,
    DEFAULT_MIN_HORIZ_FOV_DEG, DEFAULT_TRANSITION_DURATION_MS, MAX_TRANSITION_DURATION_MS,
    MIN_TRANSITION_DURATION_MS,
};
pub use spring_arm::{
    SpringArm5RaySolver, SpringArmResult, SPRING_ARM_MIN_DIST_M, SPRING_ARM_RAY_COUNT,
    SPRING_ARM_SURFACE_CUSHION_M, SPRING_ARM_WHISKER_RADIUS_M,
};

/// Live telemetry snapshot published to `window.__webizenCameraTelemetry`.
#[derive(Clone, Debug, Serialize)]
pub struct CameraTelemetrySnapshot {
    pub single_owner: &'static str,
    pub mode: &'static str,
    pub eye: [f32; 3],
    pub quat: [f32; 4],
    pub yaw_rad: f32,
    pub pitch_rad: f32,
    pub zoom_m: f32,
    pub fov_y_deg: f32,
    pub fov_x_deg: f32,
    pub hor_plus_active: bool,
    pub viewport_w: f32,
    pub viewport_h: f32,
    pub near_m: f32,
    pub far_m: f32,
    pub reverse_z_infinite: bool,
    pub transition_active: bool,
    pub transition_duration_ms: f32,
    pub spring_arm_dist_m: f32,
    pub spring_arm_occluded: bool,
    pub spring_arm_hit_rays: u8,
    pub spring_arm_pitch_whip_rad: f32,
    pub cockpit_lag_m: f32,
    pub eye_pivot_offset_m: f32,
    pub orbit_zoom_range_m: [f32; 2],
}

/// Authoritative single-owner 6-DOF `CameraDirector` state.
#[derive(Clone, Debug)]
pub struct CameraDirector {
    pub mode: CameraMode,
    pub transition: Se3TransitionState,
    pub spring_arm: SpringArm5RaySolver,
    pub last_eye: [f32; 3],
    pub last_quat: [f32; 4],
    pub last_yaw: f32,
    pub last_pitch: f32,
    pub last_zoom: f32,
    pub last_fov_y_deg: f32,
    pub last_fov_x_deg: f32,
    pub last_viewport: [f32; 2],
    pub last_near_m: f32,
    pub last_far_m: f32,
    pub last_spring_occluded: bool,
    pub last_spring_hits: u8,
    pub last_cockpit_lag_m: f32,
    pub last_eye_pivot_offset_m: f32,
}

impl Default for CameraDirector {
    fn default() -> Self {
        Self::new()
    }
}

impl CameraDirector {
    pub const fn new() -> Self {
        Self {
            mode: CameraMode::ObserveOrbit,
            transition: Se3TransitionState::new(),
            spring_arm: SpringArm5RaySolver::new(),
            last_eye: [0.0, 4.0, 12.0],
            last_quat: [0.0, 0.0, 0.0, 1.0],
            last_yaw: 0.0,
            last_pitch: 0.18,
            last_zoom: 16.0,
            last_fov_y_deg: DEFAULT_BASE_FOV_Y_DEG,
            last_fov_x_deg: 73.74,
            last_viewport: [1280.0, 720.0],
            last_near_m: 0.05,
            last_far_m: 384_400_000.0,
            last_spring_occluded: false,
            last_spring_hits: 0,
            last_cockpit_lag_m: 0.0,
            last_eye_pivot_offset_m: 0.0,
        }
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        self.transition.is_active()
    }

    #[inline]
    pub fn clear(&mut self) {
        self.transition.clear();
    }

    pub fn begin_transition(
        &mut self,
        from_eye: [f32; 3],
        from_quat: [f32; 4],
        from_fov_deg: f32,
        duration_ms: f32,
    ) {
        self.transition
            .begin(from_eye, from_quat, from_fov_deg, duration_ms);
    }

    pub fn evaluate(
        &mut self,
        stamp_ms: f64,
        target_eye: [f32; 3],
        target_quat: [f32; 4],
        target_fov_deg: f32,
        reduced_motion: bool,
    ) -> SampledPose6Dof {
        let sampled = self.transition.evaluate(
            stamp_ms,
            target_eye,
            target_quat,
            target_fov_deg,
            reduced_motion,
        );
        self.last_eye = sampled.eye;
        self.last_quat = sampled.quat;
        self.last_fov_y_deg = sampled.fov_y_deg;
        let aspect = (self.last_viewport[0] / self.last_viewport[1].max(1.0)).max(0.15);
        self.last_fov_x_deg = compute_horizontal_fov_deg(sampled.fov_y_deg, aspect);
        sampled
    }

    pub fn record_frame_telemetry(
        &mut self,
        mode: CameraMode,
        eye: [f32; 3],
        quat: [f32; 4],
        yaw: f32,
        pitch: f32,
        zoom: f32,
        fov_y_deg: f32,
        viewport_w: f32,
        viewport_h: f32,
        near_m: f32,
        far_m: f32,
        spring_occluded: bool,
        spring_hits: u8,
        cockpit_lag_m: f32,
        eye_pivot_offset_m: f32,
    ) {
        self.mode = mode;
        self.last_eye = eye;
        self.last_quat = quat;
        self.last_yaw = wrap_angle_pi_f32(yaw);
        self.last_pitch = pitch;
        self.last_zoom = zoom;
        self.last_viewport = [viewport_w.max(1.0), viewport_h.max(1.0)];
        let aspect = (self.last_viewport[0] / self.last_viewport[1]).max(0.15);
        self.last_fov_y_deg = fov_y_deg;
        self.last_fov_x_deg = compute_horizontal_fov_deg(fov_y_deg, aspect);
        self.last_near_m = near_m;
        self.last_far_m = far_m;
        self.last_spring_occluded = spring_occluded;
        self.last_spring_hits = spring_hits;
        self.last_cockpit_lag_m = cockpit_lag_m;
        self.last_eye_pivot_offset_m = eye_pivot_offset_m;
    }

    pub fn telemetry_snapshot(&self) -> CameraTelemetrySnapshot {
        let aspect = (self.last_viewport[0] / self.last_viewport[1].max(1.0)).max(0.15);
        CameraTelemetrySnapshot {
            single_owner: "CameraDirector",
            mode: self.mode.as_str(),
            eye: self.last_eye,
            quat: self.last_quat,
            yaw_rad: self.last_yaw,
            pitch_rad: self.last_pitch,
            zoom_m: self.last_zoom,
            fov_y_deg: self.last_fov_y_deg,
            fov_x_deg: self.last_fov_x_deg,
            hor_plus_active: aspect < 1.0,
            viewport_w: self.last_viewport[0],
            viewport_h: self.last_viewport[1],
            near_m: self.last_near_m,
            far_m: self.last_far_m,
            reverse_z_infinite: true,
            transition_active: self.transition.is_active(),
            transition_duration_ms: self.transition.duration_ms(),
            spring_arm_dist_m: self.spring_arm.current_distance_m,
            spring_arm_occluded: self.last_spring_occluded,
            spring_arm_hit_rays: self.last_spring_hits,
            spring_arm_pitch_whip_rad: 0.0,
            cockpit_lag_m: self.last_cockpit_lag_m,
            eye_pivot_offset_m: self.last_eye_pivot_offset_m,
            orbit_zoom_range_m: [ORBIT_ZOOM_MIN_M, ORBIT_ZOOM_MAX_M],
        }
    }
}

thread_local! {
    static DIRECTOR: RefCell<CameraDirector> = const { RefCell::new(CameraDirector::new()) };
}

pub fn with_director_mut<R>(f: impl FnOnce(&mut CameraDirector) -> R) -> R {
    DIRECTOR.with(|d| f(&mut d.borrow_mut()))
}

pub fn with_director<R>(f: impl FnOnce(&CameraDirector) -> R) -> R {
    DIRECTOR.with(|d| f(&d.borrow()))
}

/// Starts a smooth `SE(3)` shortest-arc SLERP transition on the runtime singleton director.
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
pub fn clear_mode_transition() {
    DIRECTOR.with(|d| d.borrow_mut().clear());
}

/// Computes `Hor+` vertical FOV (`>= 52°` horizontal on portrait viewports) from viewport size.
pub fn resolve_hor_plus_fov(viewport_w: f32, viewport_h: f32, base_fov_y_deg: f32) -> (f32, f32) {
    let fov_y =
        compute_hor_plus_fov_y_deg(base_fov_y_deg, DEFAULT_MIN_HORIZ_FOV_DEG, viewport_w, viewport_h);
    let aspect = (viewport_w.max(1.0) / viewport_h.max(1.0)).max(0.15);
    let fov_x = compute_horizontal_fov_deg(fov_y, aspect);
    (fov_y, fov_x)
}

/// Captures `(eye_xyz, quat_xyzw)` from `portal.camera_pose_vectors()`.
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub fn capture_portal_pose(portal: &QualiaPortal) -> Option<([f32; 3], [f32; 4])> {
    let pose_9 = portal.camera_pose_vectors();
    pose_from_camera_vectors(&pose_9)
}

/// Evaluates the active `SE(3)` transition and submits the resulting 6-DOF pose to `QualiaPortal`.
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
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
    #[cfg(target_arch = "wasm32")]
    publish_camera_telemetry();
}

#[cfg(target_arch = "wasm32")]
pub fn canvas_viewport_dims(canvas: &web_sys::HtmlCanvasElement) -> (f32, f32) {
    let rect = canvas.get_bounding_client_rect();
    let w = if rect.width() > 1.0 {
        rect.width() as f32
    } else {
        (canvas.width().max(1)) as f32
    };
    let h = if rect.height() > 1.0 {
        rect.height() as f32
    } else {
        (canvas.height().max(1)) as f32
    };
    (w, h)
}

#[cfg(target_arch = "wasm32")]
pub fn publish_camera_telemetry() {
    let snap = with_director(CameraDirector::telemetry_snapshot);
    let Ok(json_str) = serde_json::to_string(&snap) else {
        return;
    };
    if let Some(win) = web_sys::window() {
        if let Ok(parsed) = js_sys::JSON::parse(&json_str) {
            let _ = js_sys::Reflect::set(&win, &"__webizenCameraTelemetry".into(), &parsed);
        }
    }
}
