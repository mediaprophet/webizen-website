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

#![allow(dead_code)]

use super::vehicle::{
    forward_xz, right_xz, wrap_angle, CameraSpec, DriveCameraMode, DriveCameraPose, VehicleRig,
};

/// Default minimum vertical clearance above terrain at the camera eye (metres).
pub const DEFAULT_MIN_GROUND_CLEARANCE_M: f64 = 0.70;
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

/// Resolved per-frame camera pose, FOV, world eye position, and diagnostic channels.
#[derive(Clone, Copy, Debug)]
pub struct ChaseCameraFrame {
    pub pose: DriveCameraPose,
    pub fov_deg: f32,
    pub eye_position: [f64; 3],
    pub look_ahead_yaw_rad: f64,
    pub orbit_yaw_offset_rad: f64,
    pub orbit_pitch_offset_rad: f64,
    pub ground_clamped: bool,
}

/// Critically-damped spring GTA-style chase camera for solo cars and long towing rigs.
#[derive(Clone, Debug)]
pub struct GtaChaseCamera {
    pub spec: CameraSpec,
    pub min_ground_clearance_m: f64,
    initialized: bool,

    // Smoothed camera state & velocities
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

    // Manual mouse-orbit offsets + forward-acceleration auto-recenter timer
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
        self.reset_orbit();
        self.initialized = true;
    }

    /// Apply manual mouse-orbit look-around delta (radians). Resets the auto-recenter timer.
    pub fn apply_mouse_orbit(&mut self, delta_yaw_rad: f64, delta_pitch_rad: f64) {
        if delta_yaw_rad.is_finite() {
            self.orbit_yaw_offset = wrap_angle(self.orbit_yaw_offset + delta_yaw_rad);
            self.orbit_yaw_vel = 0.0;
        }
        if delta_pitch_rad.is_finite() {
            self.orbit_pitch_offset = (self.orbit_pitch_offset + delta_pitch_rad).clamp(-0.30, 0.65);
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
        self.apply_camera_spec(rig.descriptor.camera);
        let snap = ChaseTargetSnapshot::from_rig(rig, throttle);
        self.step_snapshot(snap, dt_s, height_at)
    }

    /// Advance critically-damped chase camera springs, speed FOV, turn look-ahead,
    /// forward auto-recenter, and terrain clearance clamping by `dt_s` seconds.
    pub fn step_snapshot<F>(
        &mut self,
        snap: ChaseTargetSnapshot,
        dt_s: f64,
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

        // 4. Compute mode-specific target, yaw, pitch, and framing distance.
        let (goal_target, goal_yaw, goal_pitch, goal_dist) =
            self.goal_for_snapshot(&snap, goal_look_ahead);

        let jump_dist_sq = (goal_target[0] - self.target[0]).powi(2)
            + (goal_target[1] - self.target[1]).powi(2)
            + (goal_target[2] - self.target[2]).powi(2);
        if !self.initialized || dt == 0.0 || jump_dist_sq > 25.0 * 25.0 {
            self.target = goal_target;
            self.target_vel = [0.0; 3];
            self.yaw = goal_yaw;
            self.yaw_vel = 0.0;
            self.pitch = goal_pitch;
            self.pitch_vel = 0.0;
            self.distance = goal_dist;
            self.distance_vel = 0.0;
            self.fov_deg = goal_fov.clamp(self.spec.fov_min_deg, self.spec.fov_max_deg);
            self.fov_vel = 0.0;
            self.look_ahead_yaw = goal_look_ahead;
            self.look_ahead_vel = 0.0;
            self.initialized = true;
        } else {
            // Stiff tracking for Bonnet/Cockpit, supple GTA chase springs for external views.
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
            self.distance = d.max(0.20);
            self.distance_vel = dv;

            let (f, fv) = spring_critically_damped(self.fov_deg, self.fov_vel, goal_fov, 4.5, dt);
            self.fov_deg = f.clamp(self.spec.fov_min_deg, self.spec.fov_max_deg);
            self.fov_vel = fv;
        }

        // 5. Combine base spring angles with user orbit offsets (for external views).
        let final_yaw = if is_chase_mode {
            wrap_angle(self.yaw + self.orbit_yaw_offset)
        } else {
            self.yaw
        };
        let mut final_pitch = if is_chase_mode {
            (self.pitch + self.orbit_pitch_offset).clamp(0.05, 1.15)
        } else {
            self.pitch.clamp(-0.40, 0.55)
        };
        let final_dist = self.distance.max(0.20);

        // 6. Compute world eye position matching world-host orbit convention & clamp sightline + eye above terrain.
        let clamped = crate::camera_boundary::clamp_orbit_camera_above_ground(
            self.target,
            final_yaw,
            final_pitch,
            final_dist,
            self.min_ground_clearance_m,
            &height_at,
        );
        self.target = clamped.target;
        final_pitch = clamped.pitch;
        let final_dist = clamped.distance.max(0.20);
        let eye = clamped.eye;
        let ground_clamped = clamped.clamped;

        ChaseCameraFrame {
            pose: DriveCameraPose {
                yaw: final_yaw as f32,
                pitch: final_pitch as f32,
                zoom: final_dist as f32,
                target: [
                    self.target[0] as f32,
                    self.target[1] as f32,
                    self.target[2] as f32,
                ],
            },
            fov_deg: self.fov_deg as f32,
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

        // P4-10: Bonnet camera eye sits forward on the front hood (+1.9 m along +X) ahead of roof cargo pod
        let mut cam_bonnet = GtaChaseCamera::new();
        let bonnet = cam_bonnet.step_snapshot(sample_snapshot(DriveCameraMode::BonnetHood), 1.0 / 60.0, |_, _| 2.0);
        assert!(
            bonnet.eye_position[0] >= 1.85,
            "Bonnet eye X ({:.2}) must be forward on front hood ahead of windshield/roof pod",
            bonnet.eye_position[0]
        );
    }
}
