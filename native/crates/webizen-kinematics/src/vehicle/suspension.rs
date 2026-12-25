//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! 4-wheel independent spring-damper suspension and Ackermann steering geometry.

use super::constants::{
    SUSPENSION_C_DAMPER_NSPM, SUSPENSION_K_SPRING_NPM, SUSPENSION_MAX_TRAVEL_M,
    SUSPENSION_REST_LENGTH_M,
};
use super::VehicleRig;

#[derive(Clone, Copy, Debug)]
pub struct SuspensionConfig {
    pub k_spring: f64,
    pub c_damper: f64,
    pub rest_length: f64,
    pub max_travel: f64,
}

impl Default for SuspensionConfig {
    fn default() -> Self {
        Self {
            k_spring: SUSPENSION_K_SPRING_NPM,
            c_damper: SUSPENSION_C_DAMPER_NSPM,
            rest_length: SUSPENSION_REST_LENGTH_M,
            max_travel: SUSPENSION_MAX_TRAVEL_M,
        }
    }
}

/// Per-wheel suspension & visual articulation state (`[FL, FR, RL, RR]`).
#[derive(Clone, Copy, Debug, Default)]
pub struct WheelState {
    pub compression: [f64; 4],
    pub contact_y: [f64; 4],
    pub normal_force_n: [f64; 4],
    pub steer_angle_fl: f64,
    pub steer_angle_fr: f64,
    pub wheel_spin_rad: f64,
}

/// Compute exact Ackermann front-left and front-right wheel steering angles (radians).
/// Positive `center_steer_rad` steers RIGHT (so FR is inner wheel with larger angle).
pub fn ackermann_wheel_angles(
    center_steer_rad: f64,
    wheelbase: f64,
    track_width: f64,
) -> (f64, f64) {
    let delta = center_steer_rad.clamp(-0.80, 0.80);
    if delta.abs() < 1e-5 {
        return (0.0, 0.0);
    }
    let sign = delta.signum();
    let r = wheelbase / delta.abs().tan();
    let half_w = track_width * 0.5;
    let inner = (wheelbase / (r - half_w).max(0.45)).atan();
    let outer = (wheelbase / (r + half_w)).atan();
    if sign > 0.0 {
        // Steering RIGHT: FR is inner, FL is outer
        (outer, inner)
    } else {
        // Steering LEFT: FL is inner, FR is outer
        (-inner, -outer)
    }
}

pub(super) struct SuspensionSample {
    pub avg_ground_y: f64,
    pub total_fz: f64,
    pub pitch_spring_torque: f64,
    pub roll_spring_torque: f64,
    pub slope_rad: f64,
}

impl VehicleRig {
    /// Sample 4 independent wheel contact patches `[FL, FR, RL, RR]` and compute spring/damper forces.
    pub(super) fn step_suspension_and_slope<F>(
        &mut self,
        fx: f64,
        fz: f64,
        rx: f64,
        rz: f64,
        wheelbase: f64,
        track_width: f64,
        height_at: &F,
    ) -> SuspensionSample
    where
        F: Fn(f64, f64) -> f64,
    {
        let half_l = wheelbase * 0.5;
        let half_w = track_width * 0.5;
        let wheel_offsets: [(f64, f64); 4] = [
            (-half_w, half_l),  // FL
            (half_w, half_l),   // FR
            (-half_w, -half_l), // RL
            (half_w, -half_l),  // RR
        ];

        let mut ground_sum = 0.0;
        let mut total_fz = 0.0;
        let mut pitch_spring_torque = 0.0;
        let mut roll_spring_torque = 0.0;

        for (i, &(loc_r, loc_f)) in wheel_offsets.iter().enumerate() {
            let wx = self.x + rx * loc_r + fx * loc_f;
            let wz = self.z + rz * loc_r + fz * loc_f;
            let h_i = height_at(wx, wz);
            self.wheels.contact_y[i] = h_i;
            ground_sum += h_i;

            // Wheel mount height on sprung body:
            // pitch_rad > 0 => nose up; roll_rad > 0 => right side down.
            let mount_y = self.y + loc_f * self.pitch_rad.sin() - loc_r * self.roll_rad.sin();
            let raw_comp = self.suspension.rest_length - (mount_y - h_i);
            let comp = raw_comp.clamp(0.0, self.suspension.max_travel);
            self.wheels.compression[i] = comp;

            // Positive comp_vel when suspension is compressing
            let mount_vy = self.vy + loc_f * self.pitch_rate - loc_r * self.roll_rate;
            let comp_vel = -mount_vy;

            let f_z = if raw_comp > 0.0 {
                (self.suspension.k_spring * comp + self.suspension.c_damper * comp_vel).max(0.0)
            } else {
                0.0
            };
            self.wheels.normal_force_n[i] = f_z;
            total_fz += f_z;

            // Positive f_z on front wheels pushes nose UP (+pitch).
            pitch_spring_torque += f_z * loc_f;
            // Positive f_z on right wheels pushes right side UP (-roll).
            roll_spring_torque -= f_z * loc_r;
        }

        let avg_ground_y = ground_sum * 0.25;
        let front_ground = 0.5 * (self.wheels.contact_y[0] + self.wheels.contact_y[1]);
        let rear_ground = 0.5 * (self.wheels.contact_y[2] + self.wheels.contact_y[3]);
        let slope_rad = ((front_ground - rear_ground) / wheelbase).atan();
        self.slope_deg = slope_rad.to_degrees();

        SuspensionSample {
            avg_ground_y,
            total_fz,
            pitch_spring_torque,
            roll_spring_torque,
            slope_rad,
        }
    }
}
