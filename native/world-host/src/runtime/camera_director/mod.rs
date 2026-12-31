// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Single-Owner 6-DOF `CameraDirector` (`REQ-SIM-03`, `REQ-RENDER-04`):
//! - Evaluated with real `dt_s` recorded once per frame in `frame_loop.rs` (never `0 ms` / hardcoded `1/60`)
//! - Single 5-ray spring-arm occlusion pass per frame (`resolve_spring_arm_once`) with measured `pitch_whip_rad`
//! - `Hor+` aspect-adaptive FOV (`>= 52°` horizontal on portrait `390x844`)
//! - Truthful Reverse-Z infinite far-plane status queried directly from `QualiaPortal::is_reverse_z_infinite()`
//! - `SE(3)` shortest-arc quaternion SLERP transitions (`350..=650 ms`, `0 ms` reduced-motion)
//! - Zero-lag chassis-parented Cockpit/Bonnet (`±115°` head-look) & `0 m` eye-pivot 1st-person (`±88°`).

pub mod commit;
pub mod modes;
pub mod se3_slerp;
pub mod spring_arm;

#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};

use serde::Serialize;
use webizen_kinematics::camera_boundary::CameraObstacle3d;

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
use qualia_core_db::QualiaPortal;

pub use commit::CameraPoseCommit;
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub use commit::commit_frame_pose_global;
pub use modes::{
    apply_orbit_zoom, compute_yaw_aligned_orbit_pan, evaluate_chassis_parented_vehicle_pose,
    evaluate_first_person_pose, frame_bounding_sphere_specimen, CameraMode, ORBIT_ZOOM_MAX_M,
    ORBIT_ZOOM_MIN_M,
};
pub use modes::{
    EYE_HEIGHT_CROUCH_M, EYE_HEIGHT_SITTING_M, EYE_HEIGHT_STANDING_M,
};
pub use se3_slerp::{
    compute_hor_plus_fov_y_deg, compute_horizontal_fov_deg, orbit_camera_to_pose_6dof,
    pose_from_camera_vectors, wrap_angle_pi_f32, SampledPose6Dof, Se3TransitionState,
    DEFAULT_BASE_FOV_Y_DEG, DEFAULT_MIN_HORIZ_FOV_DEG, DEFAULT_TRANSITION_DURATION_MS,
};
#[cfg(test)]
pub use se3_slerp::{
    quat_rotate_vec3, reverse_z_infinite_perspective_rh, reverse_z_ndc_depth,
    shortest_arc_yaw_delta, slerp_quat_shortest_arc,
};
pub use spring_arm::{SpringArm5RaySolver, SpringArmResult};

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
    pub frame_dt_s: f64,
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
    pub last_spring_pitch_whip_rad: f32,
    pub last_cockpit_lag_m: f32,
    pub last_eye_pivot_offset_m: f32,
    pub portal_reverse_z_active: bool,
    pub last_spring_result: SpringArmResult,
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
            last_far_m: 250_000.0,
            last_spring_occluded: false,
            last_spring_hits: 0,
            last_spring_pitch_whip_rad: 0.0,
            last_cockpit_lag_m: 0.0,
            last_eye_pivot_offset_m: 0.0,
            portal_reverse_z_active: false,
            last_spring_result: SpringArmResult {
                distance_m: 3.4,
                desired_distance_m: 3.4,
                eye: [0.0, 4.0, 12.0],
                occluded: false,
                hit_ray_count: 0,
                pitch_whip_rad: 0.0,
                avatar_fade_alpha: 1.0,
            },
        }
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        self.transition.is_active()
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

    #[allow(clippy::too_many_arguments)]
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
        spring_pitch_whip_rad: f32,
        cockpit_lag_m: f32,
        eye_pivot_offset_m: f32,
        reverse_z_active: bool,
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
        self.last_spring_pitch_whip_rad = spring_pitch_whip_rad;
        self.last_cockpit_lag_m = cockpit_lag_m;
        self.last_eye_pivot_offset_m = eye_pivot_offset_m;
        self.portal_reverse_z_active = reverse_z_active;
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
            reverse_z_infinite: self.portal_reverse_z_active,
            transition_active: self.transition.is_active(),
            transition_duration_ms: self.transition.duration_ms(),
            spring_arm_dist_m: self.spring_arm.current_distance_m,
            spring_arm_occluded: self.last_spring_occluded,
            spring_arm_hit_rays: self.last_spring_hits,
            spring_arm_pitch_whip_rad: self.last_spring_pitch_whip_rad,
            cockpit_lag_m: self.last_cockpit_lag_m,
            eye_pivot_offset_m: self.last_eye_pivot_offset_m,
            frame_dt_s: last_frame_dt_s(),
            orbit_zoom_range_m: [ORBIT_ZOOM_MIN_M, ORBIT_ZOOM_MAX_M],
        }
    }
}

thread_local! {
    static DIRECTOR: RefCell<CameraDirector> = const { RefCell::new(CameraDirector::new()) };
    static FRAME_DT_S: Cell<f64> = const { Cell::new(1.0 / 64.0) };
    static FRAME_STAMP_MS: Cell<f64> = const { Cell::new(0.0) };
    static SPRING_ARM_SOLVED_STAMP_MS: Cell<f64> = const { Cell::new(-1.0) };
}

/// Called ONCE at the start of every animation frame (before `w.last_frame = stamp`) so all
/// camera & vehicle subsystems share the true frame `dt_s` and single-pass spring-arm guard.
pub fn begin_frame(dt_s: f64, stamp_ms: f64) {
    let clamped = if dt_s.is_finite() && dt_s > 0.0 {
        dt_s.clamp(0.001, 0.1)
    } else {
        1.0 / 64.0
    };
    FRAME_DT_S.with(|c| c.set(clamped));
    FRAME_STAMP_MS.with(|c| c.set(stamp_ms));
}

#[inline]
pub fn last_frame_dt_s() -> f64 {
    FRAME_DT_S.with(Cell::get)
}

pub fn set_portal_reverse_z_active(active: bool) {
    DIRECTOR.with(|d| d.borrow_mut().portal_reverse_z_active = active);
}

/// Evaluates the 5-ray damped spring-arm occlusion solver AT MOST ONCE per frame stamp (`MAJOR #3`).
#[allow(clippy::too_many_arguments)]
pub fn resolve_spring_arm_once<B, G>(
    target: [f32; 3],
    yaw: f32,
    pitch: f32,
    desired_distance_m: f32,
    ground_clearance_m: f32,
    reduced_motion: bool,
    obstacles: &[CameraObstacle3d],
    bvh_raycast: B,
    terrain_height_at: G,
) -> SpringArmResult
where
    B: Fn([f32; 3], [f32; 3], f32) -> Option<f32>,
    G: Fn(f64, f64) -> f64,
{
    let stamp = FRAME_STAMP_MS.with(Cell::get);
    let already = SPRING_ARM_SOLVED_STAMP_MS.with(|c| stamp > 0.0 && (c.get() - stamp).abs() < 1e-6);
    if already {
        return DIRECTOR.with(|d| d.borrow().last_spring_result);
    }
    let dt_s = last_frame_dt_s() as f32;
    let res = DIRECTOR.with(|d| {
        let mut dir = d.borrow_mut();
        let res = dir.spring_arm.resolve(
            target,
            yaw,
            pitch,
            desired_distance_m,
            ground_clearance_m,
            dt_s,
            reduced_motion,
            obstacles,
            bvh_raycast,
            terrain_height_at,
        );
        dir.last_spring_result = res;
        dir.last_spring_occluded = res.occluded;
        dir.last_spring_hits = res.hit_ray_count;
        dir.last_spring_pitch_whip_rad = res.pitch_whip_rad;
        res
    });
    if stamp > 0.0 {
        SPRING_ARM_SOLVED_STAMP_MS.with(|c| c.set(stamp));
    }
    res
}

/// Single-owner near/far plane selection honoring 0.04 m cockpit/1st-person near, altitude scaling,
/// and 1.0e9 m orbital/lunar far without post-hoc clobbering (`MAJOR #3`).
#[cfg(not(target_arch = "wasm32"))]
fn recommended_near_for_altitude_m(altitude_m: f64) -> f32 {
    let log_lerp = |a: f64, b: f64, u: f64| {
        let t = u.clamp(0.0, 1.0);
        let s = t * t * (3.0 - 2.0 * t);
        (a.ln() * (1.0 - s) + b.ln() * s).exp() as f32
    };
    if !altitude_m.is_finite() || altitude_m <= 1_500.0 {
        0.05
    } else if altitude_m < 10_000.0 {
        log_lerp(0.05, 0.10, (altitude_m - 1_500.0) / 8_500.0)
    } else if altitude_m < 400_000.0 {
        log_lerp(
            0.10,
            0.18,
            (altitude_m.ln() - 10_000.0_f64.ln()) / (400_000.0_f64.ln() - 10_000.0_f64.ln()),
        )
    } else if altitude_m < 384_400_000.0 {
        log_lerp(
            0.18,
            0.25,
            (altitude_m.ln() - 400_000.0_f64.ln()) / (384_400_000.0_f64.ln() - 400_000.0_f64.ln()),
        )
    } else {
        0.25
    }
}

#[cfg(target_arch = "wasm32")]
#[inline]
fn recommended_near_for_altitude_m(altitude_m: f64) -> f32 {
    crate::runtime::celestial_bodies::recommended_camera_near_m(altitude_m)
}

pub fn recommended_near_far_m(mode: CameraMode, altitude_m: f64, zoom_m: f32) -> (f32, f32) {
    #[cfg(target_arch = "wasm32")]
    let non_local = crate::runtime::locomotion::current_regime()
        != crate::runtime::ocs_frames::ScaleRegime::LocalEnu;
    #[cfg(not(target_arch = "wasm32"))]
    let non_local = false;
    match mode {
        CameraMode::FirstPersonWalk
        | CameraMode::VehicleCockpitDriver
        | CameraMode::VehicleBonnetHood => (0.04, if non_local { f32::INFINITY } else { 250_000.0 }),
        CameraMode::Flight6Dof => (recommended_near_for_altitude_m(altitude_m), f32::INFINITY),
        _ => {
            let eff_dist = (altitude_m.max(zoom_m as f64)).max(0.0);
            if eff_dist > 8_000.0 || non_local {
                (recommended_near_for_altitude_m(eff_dist), f32::INFINITY)
            } else {
                (if zoom_m <= 0.35 { 0.04 } else { 0.05 }, 250_000.0)
            }
        }
    }
}

pub fn with_director_mut<R>(f: impl FnOnce(&mut CameraDirector) -> R) -> R {
    DIRECTOR.with(|d| f(&mut d.borrow_mut()))
}

pub fn with_director<R>(f: impl FnOnce(&CameraDirector) -> R) -> R {
    DIRECTOR.with(|d| f(&d.borrow()))
}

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

pub fn is_transition_active() -> bool {
    DIRECTOR.with(|d| d.borrow().is_active())
}

pub fn resolve_hor_plus_fov(viewport_w: f32, viewport_h: f32, base_fov_y_deg: f32) -> (f32, f32) {
    let fov_y =
        compute_hor_plus_fov_y_deg(base_fov_y_deg, DEFAULT_MIN_HORIZ_FOV_DEG, viewport_w, viewport_h);
    let aspect = (viewport_w.max(1.0) / viewport_h.max(1.0)).max(0.15);
    let fov_x = compute_horizontal_fov_deg(fov_y, aspect);
    (fov_y, fov_x)
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub fn capture_portal_pose(portal: &QualiaPortal) -> Option<([f32; 3], [f32; 4])> {
    let pose_9 = portal.camera_pose_vectors();
    pose_from_camera_vectors(&pose_9)
}

/// Evaluates the active `SE(3)` transition and submits the resulting 6-DOF pose to `QualiaPortal`,
/// reading truthful `portal.is_reverse_z_infinite()` before publishing telemetry.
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
    let rev_z = portal.is_reverse_z_infinite();
    let sampled = DIRECTOR.with(|d| {
        let mut dir = d.borrow_mut();
        dir.portal_reverse_z_active = rev_z;
        dir.evaluate(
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
