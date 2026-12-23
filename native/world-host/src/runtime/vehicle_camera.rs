//! GTA-Style Critically-Damped Chase & Touring Rig Camera (`OW-04`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Pure-Rust, deterministic camera controller compatible with `world-host`'s orbit camera
//! convention (`forward_xz(yaw) = [-sin(yaw), -cos(yaw)]`, eye behind target along
//! `[+sin(yaw), +cos(yaw)]`) supporting:
//! - Four modes: `ChaseFollow`, `WideTowChase`, `BonnetHood`, and `CockpitDriver`.
//! - Exact closed-form critically-damped spring tracking (unconditionally stable, zero overshoot).
//! - Speed-reactive vertical FOV (`fov_min_deg..=fov_max_deg`, default `54.0..=68.0` deg).
//! - Smooth turn look-ahead yaw lead proportional to steering angle and longitudinal velocity.
//! - Manual mouse-orbit yaw/pitch look-around with `2.2 s` auto-recenter when accelerating forward.
//! - Terrain height sampling & ground clearance clamping so the camera never clips below ground.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use super::vehicle::{
    forward_xz, right_xz, wrap_angle, CameraSpec, DriveCameraMode, DriveCameraPose, VehicleRig,
};

/// Default minimum vertical clearance above terrain at the exterior chase camera eye (metres).
pub const DEFAULT_MIN_GROUND_CLEARANCE_M: f64 = 0.52;
/// Maximum head-look yaw angle inside CockpitDriver / BonnetHood (`±115 deg` in radians).
pub const MAX_COCKPIT_HEAD_YAW_RAD: f64 = 2.007_128_6;
/// Maximum head-look pitch angle inside CockpitDriver / BonnetHood (`±45 deg` in radians).
pub const MAX_COCKPIT_HEAD_PITCH_RAD: f64 = 0.785_398_2;
/// Maximum bounded G-force head compliance inside CockpitDriver (`±3.5 cm`).
pub const MAX_G_FORCE_COMPLIANCE_M: f64 = 0.035;
/// Smooth `camera_director` blend duration on `C`-key drive camera mode cycle (`ms`, `WP-42`).
pub const MODE_CYCLE_TRANSITION_MS: f64 = 320.0;
/// Smooth `camera_director` blend duration on `F`-key vehicle enter/exit (`ms`, `WP-42`).
pub const VEHICLE_ENTER_EXIT_TRANSITION_MS: f64 = 420.0;
/// Maximum turn look-ahead yaw lead (radians, ~16 degrees).
pub const MAX_LOOK_AHEAD_YAW_RAD: f64 = 0.28;
/// Default auto-recenter delay after manual mouse orbit (seconds).
pub const DEFAULT_AUTO_RECENTER_S: f64 = 2.2;

/// Human-readable HUD label for a `DriveCameraMode` (`"Chase"`, `"Wide Tow"`, `"Bonnet"`, `"Cockpit"`).
#[inline]
pub const fn display_label(mode: DriveCameraMode) -> &'static str {
    mode.display_label()
}

/// Exact analytical critically-damped spring step (`zeta = 1.0`, angular frequency `omega > 0`).
/// Unconditionally stable for any `dt > 0`, smooth C1 convergence, zero overshoot from rest.
#[inline]
pub fn spring_critically_damped(
    current: f64,
    velocity: f64,
    target: f64,
    omega: f64,
    dt: f64,
) -> (f64, f64) {
    if !dt.is_finite() || dt <= 0.0 || !omega.is_finite() || omega <= 0.0 {
        return (current, velocity);
    }
    let x0 = current - target;
    let e = (-omega * dt).exp();
    let c2 = velocity + omega * x0;
    let next_pos = target + (x0 + c2 * dt) * e;
    let next_vel = (velocity - omega * c2 * dt) * e;
    (next_pos, next_vel)
}

/// Critically-damped spring on a wrapped radian angle (`-PI..=PI`).
#[inline]
pub fn spring_critically_damped_angle(
    current: f64,
    velocity: f64,
    target: f64,
    omega: f64,
    dt: f64,
) -> (f64, f64) {
    let diff = wrap_angle(current - target);
    let (next_rel, next_vel) = spring_critically_damped(diff, velocity, 0.0, omega, dt);
    (wrap_angle(target + next_rel), next_vel)
}

/// Vehicle kinematic snapshot consumed by `GtaChaseCamera::step_snapshot`.
#[derive(Clone, Copy, Debug)]
pub struct ChaseTargetSnapshot {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub pitch_rad: f64,
    pub roll_rad: f64,
    pub speed_mps: f64,
    pub top_speed_kmh: f64,
    pub steer_rad: f64,
    pub throttle: f64,
    pub mode: DriveCameraMode,
    pub trailer_attached: bool,
    pub trailer_x: f64,
    pub trailer_z: f64,
}

impl ChaseTargetSnapshot {
    pub fn from_rig(rig: &VehicleRig, throttle: f64) -> Self {
        Self {
            x: rig.x,
            y: rig.y,
            z: rig.z,
            yaw: rig.yaw,
            pitch_rad: rig.pitch_rad,
            roll_rad: rig.roll_rad,
            speed_mps: rig.speed_mps,
            top_speed_kmh: rig.descriptor.tow_vehicle.top_speed_kmh,
            steer_rad: rig.steer_rad,
            throttle,
            mode: rig.camera_mode,
            trailer_attached: rig.trailer_present && rig.trailer.hitch_attached,
            trailer_x: rig.trailer.x,
            trailer_z: rig.trailer.z,
        }
    }
}

/// Transform a chassis-local offset `(local_right, local_up, local_fwd)` into world ENU metres,
/// rotating by instantaneous chassis `yaw`, `pitch_rad` (positive nose-up), and `roll_rad`
/// (positive right-side-down).
#[inline]
pub fn chassis_local_to_world(
    snap: &ChaseTargetSnapshot,
    local_right: f64,
    local_up: f64,
    local_fwd: f64,
) -> [f64; 3] {
    let (fx, fz) = forward_xz(snap.yaw);
    let (rx, rz) = right_xz(snap.yaw);
    let (sr, cr) = snap.roll_rad.sin_cos();
    let (sp, cp) = snap.pitch_rad.sin_cos();
    let x1 = local_right * cr + local_up * sr;
    let y1 = local_up * cr - local_right * sr;
    let fwd2 = local_fwd * cp - y1 * sp;
    let up2 = local_fwd * sp + y1 * cp;
    [
        snap.x + fx * fwd2 + rx * x1,
        snap.y + up2,
        snap.z + fz * fwd2 + rz * x1,
    ]
}

/// Resolved per-frame camera pose, FOV, optional 6-DOF pose, world eye position, and diagnostics.
#[derive(Clone, Copy, Debug)]
pub struct ChaseCameraFrame {
    pub pose: DriveCameraPose,
    pub fov_deg: f32,
    pub pose_6dof: Option<([f32; 3], [f32; 4])>,
    pub eye_position: [f64; 3],
    pub look_ahead_yaw_rad: f64,
    pub orbit_yaw_offset_rad: f64,
    pub orbit_pitch_offset_rad: f64,
    pub ground_clamped: bool,
}

/// Critically-damped spring GTA-style chase camera + rigid chassis-parented cockpit/bonnet rig.
#[derive(Clone, Debug)]
pub struct GtaChaseCamera {
    pub spec: CameraSpec,
    pub min_ground_clearance_m: f64,
    initialized: bool,
    last_mode: Option<DriveCameraMode>,

    // Smoothed camera state & velocities (exterior chase modes)
    yaw: f64,
    yaw_vel: f64,
    pitch: f64,
    pitch_vel: f64,
    distance: f64,
    distance_vel: f64,
    target: [f64; 3],
    target_vel: [f64; 3],
    fov_deg: f64,
    fov_vel: f64,
    look_ahead_yaw: f64,
    look_ahead_vel: f64,

    // Chassis-local bounded G-force head compliance (<= +-3.5 cm in CockpitDriver)
    prev_speed_mps: f64,
    g_surge_offset_m: f64,
    g_surge_vel: f64,
    g_sway_offset_m: f64,
    g_sway_vel: f64,

    // Manual mouse-orbit / head-look offsets + forward-acceleration auto-recenter timer
    orbit_yaw_offset: f64,
    orbit_yaw_vel: f64,
    orbit_pitch_offset: f64,
    orbit_pitch_vel: f64,
    idle_since_orbit_s: f64,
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

    /// Advance chase camera springs or rigid chassis-parented cockpit/bonnet pose with 3D obstacles.
    pub fn step_snapshot_with_obstacles<F>(
        &mut self,
        snap: ChaseTargetSnapshot,
        dt_s: f64,
        obstacles: &[crate::camera_boundary::CameraObstacle3d],
        height_at: F,
    ) -> ChaseCameraFrame
    where
        F: Fn(f64, f64) -> f64,
    {
        let dt = if dt_s.is_finite() && dt_s > 0.0 {
            dt_s.clamp(0.0, 0.1)
        } else {
            0.0
        };

        // 1. Turn look-ahead yaw lead proportional to steering & forward velocity.
        // In world-host convention, positive steer_rad turns RIGHT (negative yaw delta),
        // so looking slightly into the turn shifts camera yaw by `-steer_rad * factor`.
        let speed_abs = snap.speed_mps.abs();
        let speed_factor = ((snap.speed_mps - 1.2) / 16.0).clamp(0.0, 1.0);
        let is_chase_mode = matches!(
            snap.mode,
            DriveCameraMode::ChaseFollow | DriveCameraMode::WideTowChase
        );
        let goal_look_ahead = if is_chase_mode {
            (-snap.steer_rad * 0.48 * speed_factor)
                .clamp(-MAX_LOOK_AHEAD_YAW_RAD, MAX_LOOK_AHEAD_YAW_RAD)
        } else {
            0.0
        };

        // 2. Auto-recenter manual mouse orbit after `auto_recenter_s` (2.2s) of forward acceleration.
        let accelerating_forward =
            (snap.throttle > 0.05 && snap.speed_mps > 0.8) || snap.speed_mps > 2.5;
        let has_orbit = self.orbit_yaw_offset.abs() > 1e-4 || self.orbit_pitch_offset.abs() > 1e-4;
        if has_orbit && accelerating_forward {
            self.idle_since_orbit_s += dt;
        } else if !has_orbit {
            self.idle_since_orbit_s = 0.0;
        }
        if has_orbit && self.idle_since_orbit_s >= self.spec.auto_recenter_s && dt > 0.0 {
            let (ny, nyv) = spring_critically_damped_angle(
                self.orbit_yaw_offset,
                self.orbit_yaw_vel,
                0.0,
                4.2,
                dt,
            );
            let (np, npv) = spring_critically_damped(
                self.orbit_pitch_offset,
                self.orbit_pitch_vel,
                0.0,
                4.2,
                dt,
            );
            self.orbit_yaw_offset = ny;
            self.orbit_yaw_vel = nyv;
            self.orbit_pitch_offset = np;
            self.orbit_pitch_vel = npv;
        }

        // 3. Speed-reactive FOV (`fov_min_deg..=fov_max_deg`).
        let speed_kmh = speed_abs * 3.6;
        let top_kmh = snap.top_speed_kmh.clamp(45.0, 145.0);
        let t_speed = (speed_kmh / top_kmh).clamp(0.0, 1.0);
        let smooth_speed = t_speed * t_speed * (3.0 - 2.0 * t_speed);
        let goal_fov = self.spec.fov_min_deg
            + (self.spec.fov_max_deg - self.spec.fov_min_deg) * smooth_speed;

        let mode_changed = self.last_mode != Some(snap.mode);
        self.last_mode = Some(snap.mode);

        // Smooth speed-reactive FOV across all modes (`fov_min_deg..=fov_max_deg`).
        if !self.initialized || dt == 0.0 {
            self.fov_deg = goal_fov.clamp(self.spec.fov_min_deg, self.spec.fov_max_deg);
            self.fov_vel = 0.0;
            self.prev_speed_mps = snap.speed_mps;
        } else {
            let (f, fv) = spring_critically_damped(self.fov_deg, self.fov_vel, goal_fov, 4.5, dt);
            self.fov_deg = f.clamp(self.spec.fov_min_deg, self.spec.fov_max_deg);
            self.fov_vel = fv;
        }

        // Rigid Chassis-Parented Path for `CockpitDriver` & `BonnetHood` (`CAM-08`):
        // Zero world-space trailing spring lag at 100+ km/h, <= +-3.5 cm local G-force head compliance,
        // chassis pitch & roll coupling, and full +-115 deg yaw / +-45 deg pitch head-look!
        if !is_chase_mode {
            let (accel_long, accel_lat) = if !self.initialized || mode_changed || dt <= 1e-4 {
                self.g_surge_offset_m = 0.0;
                self.g_surge_vel = 0.0;
                self.g_sway_offset_m = 0.0;
                self.g_sway_vel = 0.0;
                (0.0, 0.0)
            } else {
                let a_long = ((snap.speed_mps - self.prev_speed_mps) / dt).clamp(-14.0, 14.0);
                let a_lat =
                    (snap.speed_mps * snap.speed_mps * snap.steer_rad.tan() / 2.71).clamp(-12.0, 12.0);
                (a_long, a_lat)
            };
            self.prev_speed_mps = snap.speed_mps;

            let (goal_surge, goal_sway) = if snap.mode == DriveCameraMode::CockpitDriver {
                (
                    (-accel_long * 0.0028).clamp(-MAX_G_FORCE_COMPLIANCE_M, MAX_G_FORCE_COMPLIANCE_M),
                    (-accel_lat * 0.0025).clamp(-MAX_G_FORCE_COMPLIANCE_M, MAX_G_FORCE_COMPLIANCE_M),
                )
            } else {
                (0.0, 0.0)
            };
            if dt > 0.0 {
                let (sg, sgv) = spring_critically_damped(
                    self.g_surge_offset_m,
                    self.g_surge_vel,
                    goal_surge,
                    18.0,
                    dt,
                );
                let (sw, swv) = spring_critically_damped(
                    self.g_sway_offset_m,
                    self.g_sway_vel,
                    goal_sway,
                    18.0,
                    dt,
                );
                self.g_surge_offset_m =
                    sg.clamp(-MAX_G_FORCE_COMPLIANCE_M, MAX_G_FORCE_COMPLIANCE_M);
                self.g_surge_vel = sgv;
                self.g_sway_offset_m =
                    sw.clamp(-MAX_G_FORCE_COMPLIANCE_M, MAX_G_FORCE_COMPLIANCE_M);
                self.g_sway_vel = swv;
            }

            let mut mount_eye = match snap.mode {
                DriveCameraMode::CockpitDriver => chassis_local_to_world(
                    &snap,
                    0.38 + self.g_sway_offset_m,
                    1.18,
                    0.12 + self.g_surge_offset_m,
                ),
                DriveCameraMode::BonnetHood => chassis_local_to_world(&snap, 0.0, 1.08, 2.15),
                _ => unreachable!(),
            };

            let safety_floor = crate::camera_boundary::FIRST_PERSON_SAFETY_CLEARANCE_M;
            let g_eye = height_at(mount_eye[0], mount_eye[2]);
            let ground_clamped = g_eye.is_finite() && mount_eye[1] < g_eye + safety_floor;
            if ground_clamped {
                mount_eye[1] = g_eye + safety_floor;
            }

            let head_yaw = self
                .orbit_yaw_offset
                .clamp(-MAX_COCKPIT_HEAD_YAW_RAD, MAX_COCKPIT_HEAD_YAW_RAD);
            let head_pitch = self
                .orbit_pitch_offset
                .clamp(-MAX_COCKPIT_HEAD_PITCH_RAD, MAX_COCKPIT_HEAD_PITCH_RAD);
            let final_yaw = wrap_angle(snap.yaw + head_yaw);
            let base_pitch = match snap.mode {
                DriveCameraMode::CockpitDriver => (0.03 - snap.pitch_rad * 0.90).clamp(-0.55, 0.55),
                DriveCameraMode::BonnetHood => (0.02 - snap.pitch_rad * 0.80).clamp(-0.55, 0.55),
                _ => 0.0,
            };
            let final_pitch =
                (base_pitch + head_pitch).clamp(-MAX_COCKPIT_HEAD_PITCH_RAD, MAX_COCKPIT_HEAD_PITCH_RAD);
            let final_roll = match snap.mode {
                DriveCameraMode::CockpitDriver => (snap.roll_rad * 0.85).clamp(-0.45, 0.45),
                DriveCameraMode::BonnetHood => (snap.roll_rad * 0.65).clamp(-0.35, 0.35),
                _ => 0.0,
            };

            // Place backward-compatible orbit target 0.06 m ahead of `mount_eye` so `orbit_eye_xyz`
            // equals `mount_eye` identically under any head-look yaw/pitch rotation!
            let micro_zoom = 0.06_f64;
            let horiz = micro_zoom * final_pitch.cos();
            let forward_target = [
                mount_eye[0] - horiz * final_yaw.sin(),
                mount_eye[1] - micro_zoom * final_pitch.sin(),
                mount_eye[2] - horiz * final_yaw.cos(),
            ];
            self.target = forward_target;
            self.target_vel = [0.0; 3];
            self.yaw = snap.yaw;
            self.yaw_vel = 0.0;
            self.pitch = base_pitch;
            self.pitch_vel = 0.0;
            self.distance = micro_zoom;
            self.distance_vel = 0.0;
            self.look_ahead_yaw = 0.0;
            self.look_ahead_vel = 0.0;
            self.initialized = true;

            let quat = crate::camera_boundary::pose_6dof_quat_from_yaw_pitch_roll(
                final_yaw as f32,
                final_pitch as f32,
                final_roll as f32,
            );

            return ChaseCameraFrame {
                pose: DriveCameraPose {
                    yaw: final_yaw as f32,
                    pitch: final_pitch as f32,
                    zoom: micro_zoom as f32,
                    target: [
                        forward_target[0] as f32,
                        forward_target[1] as f32,
                        forward_target[2] as f32,
                    ],
                },
                fov_deg: self.fov_deg as f32,
                pose_6dof: Some(([
                    mount_eye[0] as f32,
                    mount_eye[1] as f32,
                    mount_eye[2] as f32,
                ], quat)),
                eye_position: mount_eye,
                look_ahead_yaw_rad: 0.0,
                orbit_yaw_offset_rad: head_yaw,
                orbit_pitch_offset_rad: head_pitch,
                ground_clamped,
            };
        }

        // 4. Exterior Chase modes (`ChaseFollow`, `WideTowChase`): supple critically-damped GTA springs.
        self.prev_speed_mps = snap.speed_mps;
        let (goal_target, goal_yaw, goal_pitch, goal_dist) =
            self.goal_for_snapshot(&snap, goal_look_ahead);

        let jump_dist_sq = (goal_target[0] - self.target[0]).powi(2)
            + (goal_target[1] - self.target[1]).powi(2)
            + (goal_target[2] - self.target[2]).powi(2);
        if !self.initialized || mode_changed || dt == 0.0 || jump_dist_sq > 25.0 * 25.0 {
            self.target = goal_target;
            self.target_vel = [0.0; 3];
            self.yaw = goal_yaw;
            self.yaw_vel = 0.0;
            self.pitch = goal_pitch;
            self.pitch_vel = 0.0;
            self.distance = goal_dist;
            self.distance_vel = 0.0;
            self.look_ahead_yaw = goal_look_ahead;
            self.look_ahead_vel = 0.0;
            self.initialized = true;
        } else {
            let (omega_pos, omega_yaw, omega_dist) = match snap.mode {
                DriveCameraMode::ChaseFollow => (10.5, 6.2, 5.0),
                DriveCameraMode::WideTowChase => (9.0, 5.2, 4.5),
                DriveCameraMode::BonnetHood | DriveCameraMode::CockpitDriver => (28.0, 22.0, 24.0),
            };

            for i in 0..3 {
                let (p, v) = spring_critically_damped(
                    self.target[i],
                    self.target_vel[i],
                    goal_target[i],
                    omega_pos,
                    dt,
                );
                self.target[i] = p;
                self.target_vel[i] = v;
            }
            let (la, lav) = spring_critically_damped(
                self.look_ahead_yaw,
                self.look_ahead_vel,
                goal_look_ahead,
                5.5,
                dt,
            );
            self.look_ahead_yaw = la;
            self.look_ahead_vel = lav;

            let (y, yv) =
                spring_critically_damped_angle(self.yaw, self.yaw_vel, goal_yaw, omega_yaw, dt);
            self.yaw = y;
            self.yaw_vel = yv;

            let (p, pv) = spring_critically_damped(self.pitch, self.pitch_vel, goal_pitch, 6.8, dt);
            self.pitch = p;
            self.pitch_vel = pv;

            let (d, dv) =
                spring_critically_damped(self.distance, self.distance_vel, goal_dist, omega_dist, dt);
            self.distance = d.max(0.35);
            self.distance_vel = dv;
        }

        // 5. Combine base spring angles with user orbit offsets.
        let final_yaw = wrap_angle(self.yaw + self.orbit_yaw_offset);
        let mut final_pitch = (self.pitch + self.orbit_pitch_offset).clamp(-0.35, 1.15);
        let final_dist = self.distance.max(0.35);

        // 6. 3D spring-arm terrain & obstacle occlusion (pulls distance in rather than whipping pitch!).
        let clamped = crate::camera_boundary::resolve_spring_arm_occlusion(
            self.target,
            final_yaw,
            final_pitch,
            final_dist,
            self.min_ground_clearance_m,
            obstacles,
            &height_at,
        );
        self.target = clamped.target;
        final_pitch = clamped.pitch;
        let resolved_dist = clamped.distance.max(0.35);
        let eye = clamped.eye;
        let ground_clamped = clamped.clamped;

        ChaseCameraFrame {
            pose: DriveCameraPose {
                yaw: final_yaw as f32,
                pitch: final_pitch as f32,
                zoom: resolved_dist as f32,
                target: [
                    self.target[0] as f32,
                    self.target[1] as f32,
                    self.target[2] as f32,
                ],
            },
            fov_deg: self.fov_deg as f32,
            pose_6dof: None,
            eye_position: eye,
            look_ahead_yaw_rad: self.look_ahead_yaw,
            orbit_yaw_offset_rad: self.orbit_yaw_offset,
            orbit_pitch_offset_rad: self.orbit_pitch_offset,
            ground_clamped,
        }
    }

    fn goal_for_snapshot(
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

/// World-space eye position matching `world-host/src/policy.rs` (`Camera::place`).
#[inline]
pub fn orbit_eye_position(target: [f64; 3], yaw: f64, pitch: f64, distance: f64) -> [f64; 3] {
    let horiz = distance * pitch.cos();
    [
        target[0] + horiz * yaw.sin(),
        target[1] + distance * pitch.sin(),
        target[2] + horiz * yaw.cos(),
    ]
}

// ---------------------------------------------------------------------------
// Pure-Rust Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::{FRAC_PI_2, PI};

    fn sample_snapshot(mode: DriveCameraMode) -> ChaseTargetSnapshot {
        ChaseTargetSnapshot {
            x: 0.0,
            y: 2.3,
            z: 0.0,
            yaw: -FRAC_PI_2,
            pitch_rad: 0.0,
            roll_rad: 0.0,
            speed_mps: 0.0,
            top_speed_kmh: 120.0,
            steer_rad: 0.0,
            throttle: 0.0,
            mode,
            trailer_attached: false,
            trailer_x: -5.3,
            trailer_z: 0.0,
        }
    }

    #[test]
    fn critically_damped_spring_converges_without_overshoot() {
        let mut x = 0.0;
        let mut v = 0.0;
        let target = 10.0;
        for _ in 0..180 {
            let (nx, nv) = spring_critically_damped(x, v, target, 8.0, 1.0 / 60.0);
            assert!(
                nx <= target + 1e-9,
                "critically damped spring from rest must not overshoot target: {nx:.6}"
            );
            x = nx;
            v = nv;
        }
        assert!(
            (x - target).abs() < 1e-4,
            "spring should converge to target within 1e-4, got {x:.6}"
        );

        // Angle wrap convergence across the +-PI seam
        let mut ang = PI - 0.12;
        let mut ang_v = 0.0;
        let target_ang = -PI + 0.10;
        for _ in 0..180 {
            let (na, nav) = spring_critically_damped_angle(ang, ang_v, target_ang, 7.0, 1.0 / 60.0);
            ang = na;
            ang_v = nav;
        }
        assert!(
            wrap_angle(ang - target_ang).abs() < 1e-3,
            "angle spring should cross +-PI seam cleanly, residual={:.5}",
            wrap_angle(ang - target_ang)
        );
    }

    #[test]
    fn speed_reactive_fov_scales_and_clamps_within_bounds() {
        let mut cam = GtaChaseCamera::new();
        let mut snap = sample_snapshot(DriveCameraMode::ChaseFollow);

        // Stationary -> fov_min_deg (54.0)
        let f_idle = cam.step_snapshot(snap, 1.0 / 60.0, |_, _| 2.0);
        assert!((f_idle.fov_deg - 54.0).abs() < 0.05);

        // Cruise at 75 km/h -> strictly between min and max
        snap.speed_mps = 75.0 / 3.6;
        let mut f_mid = f_idle;
        for _ in 0..180 {
            f_mid = cam.step_snapshot(snap, 1.0 / 60.0, |_, _| 2.0);
            assert!(
                f_mid.fov_deg >= 54.0 - 1e-4 && f_mid.fov_deg <= 68.0 + 1e-4,
                "FOV out of bounds: {:.2}",
                f_mid.fov_deg
            );
        }
        assert!(
            f_mid.fov_deg > 58.0 && f_mid.fov_deg < 67.5,
            "mid-speed FOV should breathe smoothly between 54 and 68, got {:.2}",
            f_mid.fov_deg
        );

        // Overspeed (180 km/h) -> strictly clamped at fov_max_deg (68.0)
        snap.speed_mps = 50.0;
        let mut f_fast = f_mid;
        for _ in 0..240 {
            f_fast = cam.step_snapshot(snap, 1.0 / 60.0, |_, _| 2.0);
        }
        assert!(
            (f_fast.fov_deg - 68.0).abs() < 0.05,
            "high-speed FOV should clamp at 68.0 deg, got {:.2}",
            f_fast.fov_deg
        );
    }

    #[test]
    fn wide_tow_chase_frames_further_than_chase_follow_and_turn_look_ahead_leads() {
        let mut cam_chase = GtaChaseCamera::new();
        let mut cam_wide = GtaChaseCamera::new();

        let mut s_chase = sample_snapshot(DriveCameraMode::ChaseFollow);
        s_chase.trailer_attached = true;
        s_chase.speed_mps = 15.0;
        s_chase.steer_rad = 0.35; // turning right -> negative yaw lead

        let mut s_wide = s_chase;
        s_wide.mode = DriveCameraMode::WideTowChase;

        let mut f_chase = cam_chase.step_snapshot(s_chase, 1.0 / 60.0, |_, _| 2.0);
        let mut f_wide = cam_wide.step_snapshot(s_wide, 1.0 / 60.0, |_, _| 2.0);
        for _ in 0..120 {
            f_chase = cam_chase.step_snapshot(s_chase, 1.0 / 60.0, |_, _| 2.0);
            f_wide = cam_wide.step_snapshot(s_wide, 1.0 / 60.0, |_, _| 2.0);
        }

        assert!(
            f_wide.pose.zoom > f_chase.pose.zoom + 2.0,
            "WideTowChase zoom ({:.2}) must exceed ChaseFollow ({:.2})",
            f_wide.pose.zoom,
            f_chase.pose.zoom
        );
        assert!(
            f_chase.look_ahead_yaw_rad < -0.05,
            "right steering at speed should induce smooth negative yaw lead, got {:.4}",
            f_chase.look_ahead_yaw_rad
        );
        // WideTowChase target should shift rearward toward trailer_x (-5.3)
        assert!(
            f_wide.pose.target[0] < f_chase.pose.target[0] - 1.0,
            "WideTowChase target X ({:.2}) should frame rearward toward trailer vs ChaseFollow ({:.2})",
            f_wide.pose.target[0],
            f_chase.pose.target[0]
        );
    }

    #[test]
    fn mouse_orbit_holds_then_auto_recenters_after_2_2s_forward_acceleration() {
        let mut cam = GtaChaseCamera::new();
        let mut snap = sample_snapshot(DriveCameraMode::ChaseFollow);
        cam.step_snapshot(snap, 1.0 / 60.0, |_, _| 2.0);

        cam.apply_mouse_orbit(0.85, 0.22);
        let (oy0, op0) = cam.orbit_offsets();
        assert!((oy0 - 0.85).abs() < 1e-6 && (op0 - 0.22).abs() < 1e-6);

        // Accelerate forward for 1.5s (< 2.2s): orbit offset must still hold
        snap.throttle = 0.8;
        snap.speed_mps = 12.0;
        for _ in 0..90 {
            cam.step_snapshot(snap, 1.0 / 60.0, |_, _| 2.0);
        }
        let (oy_mid, _) = cam.orbit_offsets();
        assert!(
            (oy_mid - 0.85).abs() < 1e-4,
            "orbit offset should hold before 2.2s delay, got {oy_mid:.4}"
        );

        // Continue accelerating forward for 3.0s more (total 4.5s > 2.2s): orbit must recenter
        for _ in 0..180 {
            cam.step_snapshot(snap, 1.0 / 60.0, |_, _| 2.0);
        }
        let (oy_end, op_end) = cam.orbit_offsets();
        assert!(
            oy_end.abs() < 0.02 && op_end.abs() < 0.02,
            "orbit offset should auto-recenter after 2.2s forward drive, got ({oy_end:.4}, {op_end:.4})"
        );
    }

    #[test]
    fn terrain_ground_clearance_clamp_prevents_underground_clipping() {
        let mut cam = GtaChaseCamera::new();
        let snap = sample_snapshot(DriveCameraMode::ChaseFollow);
        // Steep bank rising sharply behind the vehicle (to the west, x < 0)
        let steep_bank_behind = |x: f64, _z: f64| {
            if x < -2.0 {
                2.0 + (-2.0 - x) * 1.15
            } else {
                2.0
            }
        };

        let frame = cam.step_snapshot(snap, 1.0 / 60.0, steep_bank_behind);
        let ground_at_eye = steep_bank_behind(frame.eye_position[0], frame.eye_position[2]);
        assert!(
            frame.ground_clamped,
            "steep bank behind vehicle should activate ground clearance clamp"
        );
        assert!(
            frame.eye_position[1] >= ground_at_eye + cam.min_ground_clearance_m - 1e-4,
            "camera eye Y ({:.2}) must stay >= terrain ({:.2}) + clearance ({:.2})",
            frame.eye_position[1],
            ground_at_eye,
            cam.min_ground_clearance_m
        );
    }

    #[test]
    fn display_labels_and_improved_chase_wide_tow_and_bonnet_framing() {
        // P4-07: Human-readable display_label()
        assert_eq!(display_label(DriveCameraMode::ChaseFollow), "Chase");
        assert_eq!(display_label(DriveCameraMode::WideTowChase), "Wide Tow");
        assert_eq!(display_label(DriveCameraMode::BonnetHood), "Bonnet");
        assert_eq!(display_label(DriveCameraMode::CockpitDriver), "Cockpit");
        assert_eq!(GtaChaseCamera::display_label(DriveCameraMode::WideTowChase), "Wide Tow");

        // P4-08: Chase camera pulled back +1.2 m (9.0 m solo) with lower pitch
        let mut cam = GtaChaseCamera::new();
        let chase = cam.step_snapshot(sample_snapshot(DriveCameraMode::ChaseFollow), 1.0 / 60.0, |_, _| 2.0);
        assert!(chase.pose.zoom >= 8.95, "Chase zoom should be ~9.0 m, got {:.2}", chase.pose.zoom);
        assert!(chase.pose.pitch < 0.28, "Chase pitch should be lower (~0.24 rad), got {:.3}", chase.pose.pitch);

        // P4-09: WideTowChase raised & pulled back behind hitched trailer
        let mut cam_wide = GtaChaseCamera::new();
        let mut s_wide = sample_snapshot(DriveCameraMode::WideTowChase);
        s_wide.trailer_attached = true;
        let wide = cam_wide.step_snapshot(s_wide, 1.0 / 60.0, |_, _| 2.0);
        assert!(wide.pose.zoom >= 17.0, "WideTowChase hitched zoom should be >= 17 m, got {:.2}", wide.pose.zoom);
        assert!(wide.eye_position[1] >= s_wide.y + 6.5, "WideTowChase eye should sit high above trailer, got {:.2}", wide.eye_position[1]);

        // P4-10: Bonnet camera eye sits forward on the front hood (+2.15 m along +X) ahead of roof cargo pod
        let mut cam_bonnet = GtaChaseCamera::new();
        let bonnet = cam_bonnet.step_snapshot(sample_snapshot(DriveCameraMode::BonnetHood), 1.0 / 60.0, |_, _| 2.0);
        assert!(
            bonnet.eye_position[0] >= 1.85,
            "Bonnet eye X ({:.2}) must be forward on front hood ahead of windshield/roof pod",
            bonnet.eye_position[0]
        );
    }

    #[test]
    fn cockpit_driver_has_zero_high_speed_drift_and_supports_115_deg_head_look() {
        let mut cam = GtaChaseCamera::new();
        let mut snap = sample_snapshot(DriveCameraMode::CockpitDriver);
        // Steady 100 km/h (27.78 m/s) along +X (yaw = -PI/2 -> fx = +1, rx = (0, +1))
        snap.speed_mps = 100.0 / 3.6;
        let dt = 1.0 / 60.0;
        let mut frame = cam.step_snapshot(snap, dt, |_, _| 2.0);
        for _ in 0..180 {
            snap.x += snap.speed_mps * dt;
            frame = cam.step_snapshot(snap, dt, |_, _| 2.0);
        }
        // Expected driver seat eye at steady cruise: snap.x + 0.12 m fwd, snap.y + 1.18 m up, snap.z + 0.38 m right
        assert!(
            (frame.eye_position[0] - (snap.x + 0.12)).abs() < 1e-4,
            "Cockpit eye X ({:.4}) drifted from driver seat ({:.4}) at 100 km/h!",
            frame.eye_position[0],
            snap.x + 0.12
        );
        assert!((frame.eye_position[1] - (snap.y + 1.18)).abs() < 1e-4);
        assert!((frame.eye_position[2] - (snap.z + 0.38)).abs() < 1e-4);
        assert!(frame.pose_6dof.is_some());

        // Head-look at intersection (+95 deg yaw, -25 deg pitch) rotates view without swinging eye pivot!
        let seat_eye_before = frame.eye_position;
        cam.apply_mouse_orbit(1.65, -0.42);
        let looked = cam.step_snapshot(snap, dt, |_, _| 2.0);
        assert!((looked.eye_position[0] - seat_eye_before[0]).abs() < 1e-5);
        assert!((looked.eye_position[2] - seat_eye_before[2]).abs() < 1e-5);
        assert!((wrap_angle(looked.pose.yaw as f64 - snap.yaw) - 1.65).abs() < 1e-3);
        assert!(looked.pose.pitch < -0.35);
    }
}
