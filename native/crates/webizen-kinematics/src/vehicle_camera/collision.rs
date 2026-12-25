//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Per-frame chase/cockpit camera stepping with 3D spring-arm obstacle and terrain collision.

use super::{
    chassis_local_to_world, spring_critically_damped, spring_critically_damped_angle,
    ChaseCameraFrame, ChaseTargetSnapshot, GtaChaseCamera, MAX_COCKPIT_HEAD_PITCH_RAD,
    MAX_COCKPIT_HEAD_YAW_RAD, MAX_G_FORCE_COMPLIANCE_M, MAX_LOOK_AHEAD_YAW_RAD,
};
use crate::vehicle::{wrap_angle, DriveCameraMode, DriveCameraPose};

impl GtaChaseCamera {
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
}
