//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Critically-damped spring GTA chase camera state, orbit controls, and mode framing goals.

use super::{
    ChaseCameraFrame, ChaseTargetSnapshot, DEFAULT_AUTO_RECENTER_S,
    DEFAULT_MIN_GROUND_CLEARANCE_M, MAX_COCKPIT_HEAD_PITCH_RAD, MAX_COCKPIT_HEAD_YAW_RAD,
};
use crate::vehicle::{forward_xz, right_xz, wrap_angle, CameraSpec, DriveCameraMode, VehicleRig};

/// Critically-damped spring GTA-style chase camera + rigid chassis-parented cockpit/bonnet rig.
#[derive(Clone, Debug)]
pub struct GtaChaseCamera {
    pub spec: CameraSpec,
    pub min_ground_clearance_m: f64,
    pub(super) initialized: bool,
    pub(super) last_mode: Option<DriveCameraMode>,

    // Smoothed camera state & velocities (exterior chase modes)
    pub(super) yaw: f64,
    pub(super) yaw_vel: f64,
    pub(super) pitch: f64,
    pub(super) pitch_vel: f64,
    pub(super) distance: f64,
    pub(super) distance_vel: f64,
    pub(super) target: [f64; 3],
    pub(super) target_vel: [f64; 3],
    pub(super) fov_deg: f64,
    pub(super) fov_vel: f64,
    pub(super) look_ahead_yaw: f64,
    pub(super) look_ahead_vel: f64,

    // Chassis-local bounded G-force head compliance (<= +-3.5 cm in CockpitDriver)
    pub(super) prev_speed_mps: f64,
    pub(super) g_surge_offset_m: f64,
    pub(super) g_surge_vel: f64,
    pub(super) g_sway_offset_m: f64,
    pub(super) g_sway_vel: f64,

    // Manual mouse-orbit / head-look offsets + forward-acceleration auto-recenter timer
    pub(super) orbit_yaw_offset: f64,
    pub(super) orbit_yaw_vel: f64,
    pub(super) orbit_pitch_offset: f64,
    pub(super) orbit_pitch_vel: f64,
    pub(super) idle_since_orbit_s: f64,
}

impl Default for GtaChaseCamera {
    fn default() -> Self {
        Self::from_camera_spec(CameraSpec {
            chase_distance_m: 7.8,
            chase_height_m: 2.5,
            wide_tow_distance_m: 14.0,
            wide_tow_height_m: 4.3,
            fov_min_deg: 54.0,
            fov_max_deg: 68.0,
            auto_recenter_s: DEFAULT_AUTO_RECENTER_S,
        })
    }
}

impl GtaChaseCamera {
    pub fn new() -> Self {
        Self::default()
    }

    /// Clean human-readable label for a drive camera mode (`"Chase"`, `"Wide Tow"`, `"Bonnet"`, `"Cockpit"`).
    #[inline]
    pub const fn display_label(mode: DriveCameraMode) -> &'static str {
        mode.display_label()
    }

    pub fn from_camera_spec(spec: CameraSpec) -> Self {
        let fov_min = spec.fov_min_deg.clamp(40.0, 75.0);
        let fov_max = spec.fov_max_deg.max(fov_min).clamp(45.0, 85.0);
        let clean_spec = CameraSpec {
            chase_distance_m: spec.chase_distance_m.clamp(3.5, 16.0),
            chase_height_m: spec.chase_height_m.clamp(1.2, 7.0),
            wide_tow_distance_m: spec
                .wide_tow_distance_m
                .max(spec.chase_distance_m + 2.0)
                .clamp(6.5, 24.0),
            wide_tow_height_m: spec
                .wide_tow_height_m
                .max(spec.chase_height_m + 0.5)
                .clamp(2.0, 10.0),
            fov_min_deg: fov_min,
            fov_max_deg: fov_max,
            auto_recenter_s: spec.auto_recenter_s.clamp(0.5, 6.0),
        };
        Self {
            spec: clean_spec,
            min_ground_clearance_m: DEFAULT_MIN_GROUND_CLEARANCE_M,
            initialized: false,
            last_mode: None,
            yaw: 0.0,
            yaw_vel: 0.0,
            pitch: 0.28,
            pitch_vel: 0.0,
            distance: clean_spec.chase_distance_m,
            distance_vel: 0.0,
            target: [0.0; 3],
            target_vel: [0.0; 3],
            fov_deg: clean_spec.fov_min_deg,
            fov_vel: 0.0,
            look_ahead_yaw: 0.0,
            look_ahead_vel: 0.0,
            prev_speed_mps: 0.0,
            g_surge_offset_m: 0.0,
            g_surge_vel: 0.0,
            g_sway_offset_m: 0.0,
            g_sway_vel: 0.0,
            orbit_yaw_offset: 0.0,
            orbit_yaw_vel: 0.0,
            orbit_pitch_offset: 0.0,
            orbit_pitch_vel: 0.0,
            idle_since_orbit_s: 0.0,
        }
    }

    /// Update chase/wide-tow framing distances & FOV range when switching rigs.
    pub fn apply_camera_spec(&mut self, spec: CameraSpec) {
        let updated = Self::from_camera_spec(spec);
        self.spec = updated.spec;
        self.fov_deg = self
            .fov_deg
            .clamp(self.spec.fov_min_deg, self.spec.fov_max_deg);
    }

    /// Immediately snap spring state onto `rig` (useful on vehicle enter or fast-travel).
    pub fn snap_to_rig(&mut self, rig: &VehicleRig) {
        self.apply_camera_spec(rig.descriptor.camera);
        let snap = ChaseTargetSnapshot::from_rig(rig, 0.0);
        let (goal_target, goal_yaw, goal_pitch, goal_dist) = self.goal_for_snapshot(&snap, 0.0);
        self.target = goal_target;
        self.target_vel = [0.0; 3];
        self.yaw = goal_yaw;
        self.yaw_vel = 0.0;
        self.pitch = goal_pitch;
        self.pitch_vel = 0.0;
        self.distance = goal_dist;
        self.distance_vel = 0.0;
        self.fov_deg = self.spec.fov_min_deg;
        self.fov_vel = 0.0;
        self.look_ahead_yaw = 0.0;
        self.look_ahead_vel = 0.0;
        self.prev_speed_mps = snap.speed_mps;
        self.g_surge_offset_m = 0.0;
        self.g_surge_vel = 0.0;
        self.g_sway_offset_m = 0.0;
        self.g_sway_vel = 0.0;
        self.last_mode = Some(snap.mode);
        self.reset_orbit();
        self.initialized = true;
    }

    /// Snap internal chase/cockpit rig state for a `C`-key camera mode cycle while returning
    /// the newly active `DriveCameraMode` for `camera_director` SLERP transition (`WP-42`).
    pub fn prepare_mode_cycle(&mut self, rig: &VehicleRig) -> DriveCameraMode {
        self.snap_to_rig(rig);
        rig.camera_mode
    }

    /// Apply manual mouse-orbit / cockpit head-look delta (radians). Resets auto-recenter timer.
    pub fn apply_mouse_orbit(&mut self, delta_yaw_rad: f64, delta_pitch_rad: f64) {
        let is_interior = matches!(
            self.last_mode,
            Some(DriveCameraMode::CockpitDriver | DriveCameraMode::BonnetHood)
        );
        if delta_yaw_rad.is_finite() {
            let next_yaw = wrap_angle(self.orbit_yaw_offset + delta_yaw_rad);
            self.orbit_yaw_offset = if is_interior {
                next_yaw.clamp(-MAX_COCKPIT_HEAD_YAW_RAD, MAX_COCKPIT_HEAD_YAW_RAD)
            } else {
                next_yaw
            };
            self.orbit_yaw_vel = 0.0;
        }
        if delta_pitch_rad.is_finite() {
            let (p_min, p_max) = if is_interior {
                (-MAX_COCKPIT_HEAD_PITCH_RAD, MAX_COCKPIT_HEAD_PITCH_RAD)
            } else {
                (-0.45, 0.75)
            };
            self.orbit_pitch_offset = (self.orbit_pitch_offset + delta_pitch_rad).clamp(p_min, p_max);
            self.orbit_pitch_vel = 0.0;
        }
        self.idle_since_orbit_s = 0.0;
    }

    pub fn reset_orbit(&mut self) {
        self.orbit_yaw_offset = 0.0;
        self.orbit_yaw_vel = 0.0;
        self.orbit_pitch_offset = 0.0;
        self.orbit_pitch_vel = 0.0;
        self.idle_since_orbit_s = 0.0;
    }

    pub fn orbit_offsets(&self) -> (f64, f64) {
        (self.orbit_yaw_offset, self.orbit_pitch_offset)
    }

    /// Convenience step reading directly from a live `VehicleRig`.
    pub fn step_for_rig<F>(
        &mut self,
        rig: &VehicleRig,
        throttle: f64,
        dt_s: f64,
        height_at: F,
    ) -> ChaseCameraFrame
    where
        F: Fn(f64, f64) -> f64,
    {
        self.step_for_rig_with_obstacles(rig, throttle, dt_s, &[], height_at)
    }

    /// Step reading directly from a live `VehicleRig` with 3D spring-arm obstacle occlusion.
    pub fn step_for_rig_with_obstacles<F>(
        &mut self,
        rig: &VehicleRig,
        throttle: f64,
        dt_s: f64,
        obstacles: &[crate::camera_boundary::CameraObstacle3d],
        height_at: F,
    ) -> ChaseCameraFrame
    where
        F: Fn(f64, f64) -> f64,
    {
        self.apply_camera_spec(rig.descriptor.camera);
        let snap = ChaseTargetSnapshot::from_rig(rig, throttle);
        self.step_snapshot_with_obstacles(snap, dt_s, obstacles, height_at)
    }

    /// Advance chase camera springs or rigid chassis-parented cockpit/bonnet pose by `dt_s` seconds.
    pub fn step_snapshot<F>(
        &mut self,
        snap: ChaseTargetSnapshot,
        dt_s: f64,
        height_at: F,
    ) -> ChaseCameraFrame
    where
        F: Fn(f64, f64) -> f64,
    {
        self.step_snapshot_with_obstacles(snap, dt_s, &[], height_at)
    }

    pub(super) fn goal_for_snapshot(
        &self,
        snap: &ChaseTargetSnapshot,
        look_ahead_yaw: f64,
    ) -> ([f64; 3], f64, f64, f64) {
        let (fx, fz) = forward_xz(snap.yaw);
        let (rx, rz) = right_xz(snap.yaw);
        match snap.mode {
            DriveCameraMode::ChaseFollow => {
                // Pull camera back +1.2 m and slightly lower pitch so rear bumper & wheels aren't cropped.
                let speed_pull = (snap.speed_mps.abs() / 35.0).clamp(0.0, 1.0) * 1.15;
                let chase_dist = self.spec.chase_distance_m + 1.2;
                let base_dist = if snap.trailer_attached {
                    (chase_dist + 2.4).min(self.spec.wide_tow_distance_m + 0.5)
                } else {
                    chase_dist
                };
                let dist = (base_dist + speed_pull).max(5.2);
                let base_pitch = ((self.spec.chase_height_m * 0.88) / dist)
                    .atan()
                    .clamp(0.12, 0.50);
                let pitch = (base_pitch - snap.pitch_rad * 0.30).clamp(0.08, 0.60);
                let target = [snap.x + fx * 0.85, snap.y + 1.15, snap.z + fz * 0.85];
                (target, wrap_angle(snap.yaw + look_ahead_yaw), pitch, dist)
            }
            DriveCameraMode::WideTowChase => {
                // Raise & pull back cleanly behind hitched trailer so trailer never blocks lower half of screen.
                let speed_pull = (snap.speed_mps.abs() / 35.0).clamp(0.0, 1.0) * 1.35;
                let tow_pullback = if snap.trailer_attached { 3.2 } else { 1.8 };
                let dist = (self.spec.wide_tow_distance_m + tow_pullback + speed_pull)
                    .max(self.spec.chase_distance_m + 4.5);
                let effective_height =
                    self.spec.wide_tow_height_m + if snap.trailer_attached { 2.4 } else { 1.2 };
                let base_pitch = (effective_height / dist).atan().clamp(0.26, 0.65);
                let pitch = (base_pitch - snap.pitch_rad * 0.22).clamp(0.20, 0.68);
                let (tx, tz) = if snap.trailer_attached {
                    (
                        snap.x * 0.62 + snap.trailer_x * 0.38,
                        snap.z * 0.62 + snap.trailer_z * 0.38,
                    )
                } else {
                    (snap.x, snap.z)
                };
                let target = [tx, snap.y + 1.75, tz];
                (target, wrap_angle(snap.yaw + look_ahead_yaw * 0.85), pitch, dist)
            }
            DriveCameraMode::BonnetHood => {
                // Place camera forward on the front hood ahead of windshield & roof cargo pod.
                let target = [snap.x + fx * 2.15, snap.y + 1.08, snap.z + fz * 2.15];
                let pitch = (0.03 - snap.pitch_rad * 0.85).clamp(-0.35, 0.45);
                (target, wrap_angle(snap.yaw), pitch, 0.25)
            }
            DriveCameraMode::CockpitDriver => {
                // Right-hand drive Australian driver seat offset (+0.38 m right)
                let target = [
                    snap.x + fx * 0.15 + rx * 0.38,
                    snap.y + 1.22,
                    snap.z + fz * 0.15 + rz * 0.38,
                ];
                let pitch = (0.04 - snap.pitch_rad * 0.90).clamp(-0.35, 0.45);
                (target, wrap_angle(snap.yaw), pitch, 0.25)
            }
        }
    }
}
