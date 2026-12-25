//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::character::CharacterPoseState;
use super::super::ocs_frames::select_regime_with_hysteresis;
#[cfg(not(test))]
use super::super::ocs_frames::ScaleRegime;
use super::core::LocomotionCore;
use super::math::fly_speed_mps;
use super::terrain::{active_walk_bounds_and_height, creek_wade_factor, slope_speed_factor};
use super::types::{
    wrap_yaw_pi, ExplorerPosture, MovementMode, CROUCH_EYE_HEIGHT_M, CROUCH_SPEED_MULT,
    EYE_HEIGHT_M, GRAVITY_MPS2, KEY_LOOK_RAD_PER_S, SIT_EYE_HEIGHT_M, WALK_BASE_MPS,
    WALK_SPRINT_MPS,
};

impl LocomotionCore {
    pub fn keydown(&mut self, key: &str, shift: bool, ctrl: bool) -> bool {
        if shift {
            self.keys_sprint = true;
            if self.posture != ExplorerPosture::Standing {
                self.posture = ExplorerPosture::Standing;
            }
        }
        if ctrl && self.mode == MovementMode::FlyGlide {
            self.keys_down = true;
        }
        if matches!(key, "v" | "V" | "KeyV") && self.mode != MovementMode::ObserveOrbit {
            self.toggle_perspective();
            return true;
        }
        if matches!(self.mode, MovementMode::ObserveOrbit | MovementMode::DriveVehicle) {
            return false;
        }
        match key {
            "w" | "W" | "KeyW" => {
                self.keys_forward = true;
                self.walk_goal = None;
                if self.posture == ExplorerPosture::Sitting {
                    self.posture = ExplorerPosture::Standing;
                }
                true
            }
            "s" | "S" | "KeyS" => {
                self.keys_back = true;
                self.walk_goal = None;
                if self.posture == ExplorerPosture::Sitting {
                    self.posture = ExplorerPosture::Standing;
                }
                true
            }
            "a" | "A" | "KeyA" => {
                self.keys_left = true;
                self.walk_goal = None;
                if self.posture == ExplorerPosture::Sitting {
                    self.posture = ExplorerPosture::Standing;
                }
                true
            }
            "d" | "D" | "KeyD" => {
                self.keys_right = true;
                self.walk_goal = None;
                if self.posture == ExplorerPosture::Sitting {
                    self.posture = ExplorerPosture::Standing;
                }
                true
            }
            " " | "Space" | "Spacebar" => {
                self.keys_up = true;
                if self.mode == MovementMode::WalkExplore {
                    self.trigger_hop();
                }
                true
            }
            "q" | "Q" | "KeyQ" => {
                if self.mode == MovementMode::FlyGlide {
                    self.keys_down = true;
                    true
                } else {
                    false
                }
            }
            "c" | "C" | "KeyC" => {
                if self.mode == MovementMode::FlyGlide {
                    self.keys_down = true;
                    true
                } else if self.mode == MovementMode::WalkExplore {
                    self.toggle_crouch();
                    true
                } else {
                    false
                }
            }
            "Control" | "ControlLeft" | "ControlRight" => {
                if self.mode == MovementMode::FlyGlide {
                    self.keys_down = true;
                    true
                } else if self.mode == MovementMode::WalkExplore {
                    self.toggle_crouch();
                    true
                } else {
                    false
                }
            }
            "x" | "X" | "KeyX" => {
                if self.mode == MovementMode::WalkExplore {
                    self.toggle_sit();
                    true
                } else {
                    false
                }
            }
            "Shift" | "ShiftLeft" | "ShiftRight" => {
                self.keys_sprint = true;
                if self.posture != ExplorerPosture::Standing {
                    self.posture = ExplorerPosture::Standing;
                }
                true
            }
            "j" | "J" | "KeyJ" | "ArrowLeft" => {
                self.look_left = true;
                true
            }
            "l" | "L" | "KeyL" | "ArrowRight" => {
                self.look_right = true;
                true
            }
            "i" | "I" | "KeyI" | "ArrowUp" => {
                self.look_up = true;
                true
            }
            "k" | "K" | "KeyK" | "ArrowDown" => {
                self.look_down = true;
                true
            }
            _ => false,
        }
    }

    pub fn keyup(&mut self, key: &str) -> bool {
        let mut used = false;
        match key {
            "w" | "W" | "KeyW" => {
                self.keys_forward = false;
                used = true;
            }
            "s" | "S" | "KeyS" => {
                self.keys_back = false;
                used = true;
            }
            "a" | "A" | "KeyA" => {
                self.keys_left = false;
                used = true;
            }
            "d" | "D" | "KeyD" => {
                self.keys_right = false;
                used = true;
            }
            " " | "Space" | "Spacebar" => {
                self.keys_up = false;
                used = true;
            }
            "q" | "Q" | "KeyQ" => {
                self.keys_down = false;
                used = self.mode == MovementMode::FlyGlide;
            }
            "c" | "C" | "KeyC" | "Control" | "ControlLeft" | "ControlRight" => {
                self.keys_down = false;
                used = matches!(self.mode, MovementMode::FlyGlide | MovementMode::WalkExplore);
            }
            "Shift" | "ShiftLeft" | "ShiftRight" => {
                self.keys_sprint = false;
                used = true;
            }
            "j" | "J" | "KeyJ" | "ArrowLeft" => {
                self.look_left = false;
                used = true;
            }
            "l" | "L" | "KeyL" | "ArrowRight" => {
                self.look_right = false;
                used = true;
            }
            "i" | "I" | "KeyI" | "ArrowUp" => {
                self.look_up = false;
                used = true;
            }
            "k" | "K" | "KeyK" | "ArrowDown" => {
                self.look_down = false;
                used = true;
            }
            _ => {}
        }
        used && !matches!(self.mode, MovementMode::ObserveOrbit | MovementMode::DriveVehicle)
    }

    pub fn step(&mut self, dt_s: f64, reduced: bool) {
        let dt = if dt_s.is_finite() {
            dt_s.clamp(0.0, 0.05)
        } else {
            return;
        };
        if dt <= 0.0
            || matches!(self.mode, MovementMode::ObserveOrbit | MovementMode::DriveVehicle)
        {
            return;
        }
        let yaw_dt =
            if self.look_right { 1.0 } else { 0.0 } - if self.look_left { 1.0 } else { 0.0 };
        let pitch_dt =
            if self.look_down { 1.0 } else { 0.0 } - if self.look_up { 1.0 } else { 0.0 };
        if yaw_dt != 0.0 || pitch_dt != 0.0 {
            let lim = self.pitch_limit();
            self.yaw = wrap_yaw_pi(self.yaw - (yaw_dt as f32) * KEY_LOOK_RAD_PER_S * (dt as f32));
            self.pitch = (self.pitch + (pitch_dt as f32) * KEY_LOOK_RAD_PER_S * (dt as f32))
                .clamp(-lim, lim);
        }

        match self.mode {
            MovementMode::WalkExplore => self.step_walk(dt, reduced),
            MovementMode::FlyGlide => self.step_fly(dt),
            MovementMode::ObserveOrbit | MovementMode::DriveVehicle => {}
        }
        self.regime = select_regime_with_hysteresis(self.regime, self.altitude_m());
    }

    fn planar_input(&mut self) -> (f64, f64) {
        let key_fwd =
            if self.keys_forward { 1.0 } else { 0.0 } - if self.keys_back { 1.0 } else { 0.0 };
        let key_strafe =
            if self.keys_right { 1.0 } else { 0.0 } - if self.keys_left { 1.0 } else { 0.0 };
        let mut strafe = key_strafe + self.joystick[0];
        let mut fwd = key_fwd + self.joystick[1];
        let manual = strafe.abs() > 1e-4 || fwd.abs() > 1e-4;
        if manual {
            self.walk_goal = None;
        }
        let mag = (strafe * strafe + fwd * fwd).sqrt();
        if mag > 1.0 {
            strafe /= mag;
            fwd /= mag;
        }
        (strafe, fwd)
    }

    fn step_walk(&mut self, dt: f64, reduced: bool) {
        let (strafe, fwd) = self.planar_input();
        let (dir_x, dir_z) = if strafe.abs() > 1e-4 || fwd.abs() > 1e-4 {
            let sin_y = (self.yaw as f64).sin();
            let cos_y = (self.yaw as f64).cos();
            // Camera forward XZ = [-sin(yaw), -cos(yaw)], right XZ = [cos(yaw), -sin(yaw)].
            let dx = cos_y * strafe - sin_y * fwd;
            let dz = -sin_y * strafe - cos_y * fwd;
            (dx, dz)
        } else if let Some([gx, gz]) = self.walk_goal {
            let rx = gx - self.pos[0];
            let rz = gz - self.pos[2];
            let dist = (rx * rx + rz * rz).sqrt();
            if dist <= 0.65 {
                self.walk_goal = None;
                (0.0, 0.0)
            } else {
                self.yaw = (-rx).atan2(-rz) as f32;
                (rx / dist, rz / dist)
            }
        } else {
            (0.0, 0.0)
        };

        let (dir_x, dir_z) = if self.posture == ExplorerPosture::Sitting {
            (0.0, 0.0)
        } else {
            (dir_x, dir_z)
        };
        if dir_x * dir_x + dir_z * dir_z > 1e-4 {
            self.last_move_dir = [dir_x, dir_z];
        }

        let speed = match self.posture {
            ExplorerPosture::Sitting => 0.0,
            ExplorerPosture::Crouching => WALK_BASE_MPS * CROUCH_SPEED_MULT,
            ExplorerPosture::Standing => {
                if self.keys_sprint {
                    WALK_SPRINT_MPS
                } else {
                    WALK_BASE_MPS
                }
            }
        };
        let (h0, min_x, max_x, min_z, max_z) =
            active_walk_bounds_and_height(self.pos[0], self.pos[2]);
        let probe_x = (self.pos[0] + dir_x * speed * dt).clamp(min_x, max_x);
        let probe_z = (self.pos[2] + dir_z * speed * dt).clamp(min_z, max_z);
        let (h1, _, _, _, _) = active_walk_bounds_and_height(probe_x, probe_z);
        let horiz = (probe_x - self.pos[0]).hypot(probe_z - self.pos[2]);
        let slope_deg = if horiz > 1e-4 {
            ((h1 - h0).abs() / horiz).atan().to_degrees()
        } else {
            0.0
        };
        self.last_slope_deg = slope_deg;
        // Apply creek wade slowdown only on the low woodland catchment (y < 4 m), not on GIS tablelands (y > 20 m)
        let wade = if h0 < 4.0 { creek_wade_factor(h0) } else { 1.0 };
        let factor = slope_speed_factor(slope_deg) * wade;

        let prev_x = self.pos[0];
        let prev_z = self.pos[2];
        let cand_x = (self.pos[0] + dir_x * speed * factor * dt).clamp(min_x, max_x);
        let cand_z = (self.pos[2] + dir_z * speed * factor * dt).clamp(min_z, max_z);
        #[cfg(not(test))]
        let ([next_x, next_z], supported_deck_y) = if self.regime == ScaleRegime::LocalEnu {
            super::super::hmc_physics::resolve_walker_obb_and_deck([cand_x, cand_z], 0.35, h0)
        } else {
            ([cand_x, cand_z], None)
        };
        #[cfg(test)]
        let ([next_x, next_z], supported_deck_y): ([f64; 2], Option<f64>) =
            ([cand_x, cand_z], None);
        self.pos[0] = next_x.clamp(min_x, max_x);
        self.pos[2] = next_z.clamp(min_z, max_z);
        self.last_speed_mps = if dt > 1e-5 {
            (self.pos[0] - prev_x).hypot(self.pos[2] - prev_z) / dt
        } else {
            0.0
        };

        let (raw_ground_y, _, _, _, _) = active_walk_bounds_and_height(self.pos[0], self.pos[2]);
        let ground_y = if let Some(deck_y) = supported_deck_y {
            raw_ground_y.max(deck_y)
        } else {
            raw_ground_y
        };
        if !self.grounded {
            self.vel_y -= GRAVITY_MPS2 * dt;
            self.pos[1] += self.vel_y * dt;
            if self.pos[1] <= ground_y {
                self.pos[1] = ground_y;
                self.vel_y = 0.0;
                self.grounded = true;
            }
        } else {
            self.pos[1] = ground_y;
        }

        let eye_offset = match self.posture {
            ExplorerPosture::Standing => EYE_HEIGHT_M,
            ExplorerPosture::Crouching => CROUCH_EYE_HEIGHT_M,
            ExplorerPosture::Sitting => SIT_EYE_HEIGHT_M,
        };
        let target_eye = self.pos[1] + eye_offset;
        if reduced || (target_eye - self.eye_y).abs() > 25.0 {
            self.eye_y = target_eye;
        } else {
            let damp = 1.0 - (-dt * 14.0).exp();
            self.eye_y += (target_eye - self.eye_y) * damp;
        }

        // Evaluate deterministic 28-joint `SKL2` pose & 2-bone terrain foot IK (`character.rs`).
        let right_x = (self.yaw as f64).cos();
        let right_z = -(self.yaw as f64).sin();
        let (mut gl, ..) = active_walk_bounds_and_height(
            self.pos[0] - right_x * 0.10,
            self.pos[2] - right_z * 0.10,
        );
        let (mut gr, ..) = active_walk_bounds_and_height(
            self.pos[0] + right_x * 0.10,
            self.pos[2] + right_z * 0.10,
        );
        if let Some(deck_y) = supported_deck_y {
            gl = gl.max(deck_y);
            gr = gr.max(deck_y);
        }
        let pose_state = CharacterPoseState::classify_with_posture(
            self.last_speed_mps as f32,
            self.grounded,
            false,
            false,
            self.posture == ExplorerPosture::Crouching,
            self.posture == ExplorerPosture::Sitting,
        );
        self.character.pos = [
            self.pos[0] as f32,
            self.pos[1] as f32,
            self.pos[2] as f32,
        ];
        self.character.yaw = self.yaw;
        self.character.pitch = self.pitch;
        self.character.speed_mps = self.last_speed_mps as f32;
        self.character.grounded = self.grounded;
        self.character.chase_distance_m = self.walk_zoom;
        let _ = self.character.update_pose(
            pose_state,
            gl as f32,
            gr as f32,
            (self.last_slope_deg as f32).to_radians(),
            0.0,
            dt as f32,
            reduced,
        );
    }

    fn step_fly(&mut self, dt: f64) {
        let (strafe, fwd) = self.planar_input();
        let sin_y = (self.yaw as f64).sin();
        let cos_y = (self.yaw as f64).cos();
        let dir_x = cos_y * strafe - sin_y * fwd;
        let dir_z = -sin_y * strafe - cos_y * fwd;
        let key_vert =
            if self.keys_up { 1.0 } else { 0.0 } - if self.keys_down { 1.0 } else { 0.0 };
        let pitch_glide = -(self.pitch as f64).sin() * fwd * 0.65;
        let mut dir_y = key_vert + pitch_glide;

        let len3 = (dir_x * dir_x + dir_y * dir_y + dir_z * dir_z).sqrt();
        let (vx, vy, vz) = if len3 > 1.0 {
            (dir_x / len3, dir_y / len3, dir_z / len3)
        } else {
            (dir_x, dir_y, dir_z)
        };
        let _ = &mut dir_y;

        let ground = self.ground_y();
        let alt = (self.pos[1] - ground).max(0.0);
        let speed = fly_speed_mps(alt, self.keys_sprint);

        self.pos[0] += vx * speed * dt;
        self.pos[1] += vy * speed * dt;
        self.pos[2] += vz * speed * dt;

        let next_ground = self.ground_y();
        if self.pos[1] < next_ground + EYE_HEIGHT_M {
            self.pos[1] = next_ground + EYE_HEIGHT_M;
        }
        self.eye_y = self.pos[1];
        self.last_speed_mps = (vx * vx + vy * vy + vz * vz).sqrt() * speed;
        self.last_slope_deg = 0.0;
    }
}
