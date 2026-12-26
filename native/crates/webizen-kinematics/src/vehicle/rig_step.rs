//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Sub-stepped 4-wheel suspension, tyre friction, gearbox, heave/pitch/roll, and trailer integration.

use super::constants::{
    CAMP_DEPLOY_DRIVE_BLOCK_MSG, CATCHMENT_WATER_LEVEL_M, GRAVITY_MPS2, JAYCO_MASS_KG,
    PASSAT_AERO_CDA, PASSAT_CG_HEIGHT_M, PASSAT_COLLISION_RADIUS_M, PASSAT_KERB_MASS_KG,
    STEEP_SLOPE_CLAMP_DEG,
};
use super::corridor::{
    corridor_height_at, corridor_zone_at, default_corridor_obstacles, forward_xz, right_xz,
    smoothstep, surface_type_at, wrap_angle, CircleObstacle,
};
use super::surface::{Gear, SurfaceType};
use super::suspension::ackermann_wheel_angles;
use super::{VehicleInput, VehicleRig};

impl VehicleRig {
    /// Step physics on the default Forest-to-Community-Grounds corridor terrain & obstacles.
    pub fn step_corridor(&mut self, input: VehicleInput, dt_s: f64) {
        let obstacles = default_corridor_obstacles();
        self.step_with_terrain(input, dt_s, corridor_height_at, None, &obstacles);
    }

    /// Advance 4-wheel suspension, tyre friction, gearbox, obstacle deflection, thermal state,
    /// and articulated trailer dynamics by `dt_s` seconds.
    pub fn step_with_terrain<F>(
        &mut self,
        input: VehicleInput,
        dt_s: f64,
        height_at: F,
        surface_override: Option<SurfaceType>,
        obstacles: &[CircleObstacle],
    ) where
        F: Fn(f64, f64) -> f64,
    {
        if !dt_s.is_finite() || dt_s <= 0.0 {
            return;
        }
        let total_dt = dt_s.clamp(0.0, 0.05);
        let substeps = ((total_dt / (1.0 / 120.0)).ceil() as usize).clamp(1, 8);
        let dt = total_dt / (substeps as f64);

        let raw_throttle = if input.throttle.is_finite() {
            input.throttle.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let raw_brake = if input.brake.is_finite() {
            input.brake.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let steer_cmd = if input.steer.is_finite() {
            input.steer.clamp(-1.0, 1.0)
        } else {
            0.0
        };

        // Soft camp-deploy drive lock: politely advise packing camp (K) before driving.
        let (throttle, brake, handbrake) = if self.camp_deployed {
            if raw_throttle > 0.02 || (raw_brake > 0.08 && self.speed_mps.abs() < 0.35) {
                self.last_drive_block_reason = Some(CAMP_DEPLOY_DRIVE_BLOCK_MSG);
            }
            (0.0, raw_brake, true)
        } else {
            self.last_drive_block_reason = None;
            (raw_throttle, raw_brake, input.handbrake)
        };

        self.last_collision = None;

        for _ in 0..substeps {
            self.step_substep(
                throttle,
                brake,
                steer_cmd,
                handbrake,
                dt,
                &height_at,
                surface_override,
                obstacles,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_substep<F>(
        &mut self,
        throttle: f64,
        brake: f64,
        steer_cmd: f64,
        handbrake: bool,
        dt: f64,
        height_at: &F,
        surface_override: Option<SurfaceType>,
        obstacles: &[CircleObstacle],
    ) where
        F: Fn(f64, f64) -> f64,
    {
        let (fx, fz) = forward_xz(self.yaw);
        let (rx, rz) = right_xz(self.yaw);

        let wheelbase = self.descriptor.tow_vehicle.wheelbase_m;
        let track_width = self.descriptor.tow_vehicle.effective_track_width_m();
        let kerb_mass = self.descriptor.tow_vehicle.kerb_mass_kg;
        let wheel_radius = self.descriptor.tow_vehicle.wheel_radius_m;
        let max_steer_rad = self.descriptor.tow_vehicle.effective_max_steer_rad();
        let mass_scale = (kerb_mass / PASSAT_KERB_MASS_KG).clamp(0.6, 3.5);

        // 1. Sample 4 independent wheel contact patches [FL, FR, RL, RR]
        let susp = self.step_suspension_and_slope(
            fx,
            fz,
            rx,
            rz,
            wheelbase,
            track_width,
            height_at,
        );
        let avg_ground_y = susp.avg_ground_y;
        let total_fz = susp.total_fz;
        let pitch_spring_torque = susp.pitch_spring_torque;
        let roll_spring_torque = susp.roll_spring_torque;
        let slope_rad = susp.slope_rad;

        // 2. Determine surface grip & corridor zone
        self.surface = surface_override.unwrap_or_else(|| {
            if self.y <= CATCHMENT_WATER_LEVEL_M {
                SurfaceType::Water
            } else {
                surface_type_at(self.x, self.z, avg_ground_y)
            }
        });
        self.corridor_zone = corridor_zone_at(self.x, self.z);
        let base_mu = self.surface.friction_mu();
        let mu = (base_mu
            * self
                .descriptor
                .tow_vehicle
                .drivetrain
                .loose_surface_grip_scale(self.surface))
        .clamp(0.25, 0.95);
        let c_rr = self.surface.rolling_resistance();

        // 3. Decompose planar velocity into vehicle longitudinal & lateral components
        let mut v_long = self.vx * fx + self.vz * fz;
        let mut v_lat = self.vx * rx + self.vz * rz;

        // 4. Speed-sensitive steering smoothing + Ackermann front wheel angles
        let high_speed = (v_long.abs() - 6.0).max(0.0);
        let speed_damp = 1.0 / (1.0 + 0.0085 * high_speed * high_speed);
        let target_steer = steer_cmd * max_steer_rad * speed_damp;
        let steer_rate_limit = 5.2;
        let max_delta = steer_rate_limit * dt;
        self.steer_rad += (target_steer - self.steer_rad).clamp(-max_delta, max_delta);
        let (fl_ang, fr_ang) = ackermann_wheel_angles(self.steer_rad, wheelbase, track_width);
        self.wheels.steer_angle_fl = fl_ang;
        self.wheels.steer_angle_fr = fr_ang;

        // 5. Automatic gearbox selection (`P / R / N / D1..D6`)
        let speed_kmh = v_long.abs() * 3.6;
        let reversing_cmd =
            brake > 0.08 && throttle < 0.05 && v_long <= 0.35 && !handbrake && !self.camp_deployed;
        self.gear = if self.camp_deployed || (!self.active && v_long.abs() < 0.25) {
            Gear::Park
        } else if handbrake && v_long.abs() < 0.25 && throttle < 0.05 {
            Gear::Park
        } else if v_long < -0.15 || reversing_cmd {
            Gear::Reverse
        } else if v_long.abs() < 0.08 && throttle < 0.02 && brake < 0.02 {
            Gear::Neutral
        } else if speed_kmh < 22.0 {
            Gear::D1
        } else if speed_kmh < 42.0 {
            Gear::D2
        } else if speed_kmh < 66.0 {
            Gear::D3
        } else if speed_kmh < 92.0 {
            Gear::D4
        } else if speed_kmh < 125.0 {
            Gear::D5
        } else {
            Gear::D6
        };

        self.reverse_lights_on = self.gear == Gear::Reverse;
        self.brake_lights_on = (brake > 0.05 && !reversing_cmd) || handbrake;

        // 6. Longitudinal forces: engine, tow-scaled braking, gravity slope, rolling resistance, aero, water drag
        let trailer_mass = if self.trailer_present && self.trailer.hitch_attached {
            self.descriptor
                .trailer
                .as_ref()
                .map(|t| t.atm_kg)
                .unwrap_or(JAYCO_MASS_KG)
        } else {
            0.0
        };
        let total_mass = kerb_mass + trailer_mass;

        let uphill_slope = if throttle > 0.0 {
            self.slope_deg.max(0.0)
        } else if reversing_cmd {
            (-self.slope_deg).max(0.0)
        } else {
            self.slope_deg.abs()
        };
        let slope_traction_factor = if uphill_slope > STEEP_SLOPE_CLAMP_DEG {
            (1.0 - (uphill_slope - STEEP_SLOPE_CLAMP_DEG) / 4.0).clamp(0.0, 0.25)
        } else {
            1.0
        };

        let accel_scale = (self.descriptor.tow_vehicle.accel_mps2 / 3.4) * mass_scale;
        let effective_drive_mass = kerb_mass + trailer_mass * 0.15;
        let max_traction_force =
            mu * effective_drive_mass * GRAVITY_MPS2 * 0.92 * slope_traction_factor;
        let governor_mps = ((self.descriptor.tow_vehicle.top_speed_kmh / 3.6) * 1.12).max(12.0);
        let drive_force = if throttle > 0.0 && !handbrake && self.gear != Gear::Reverse {
            let gear_ratio = self.gear.ratio().max(0.58);
            let raw_drive =
                throttle * (4_900.0 * accel_scale * gear_ratio).min(8_600.0 * accel_scale);
            let speed_fade = (1.0 - (v_long / governor_mps).clamp(0.0, 1.0)).max(0.0);
            (raw_drive * (0.45 + 0.55 * speed_fade)).min(max_traction_force)
        } else if reversing_cmd {
            let rev_fade = (1.0 - ((-v_long) / 8.5).clamp(0.0, 1.0)).max(0.0);
            -(brake * 4_400.0 * mass_scale * rev_fade).min(max_traction_force)
        } else {
            0.0
        };

        let mut brake_force = 0.0;
        if brake > 0.0 && !reversing_cmd {
            let surface_brake_scale = (0.78 + 0.28 * mu).clamp(0.75, 1.05);
            let base_brake_decel =
                (self.descriptor.tow_vehicle.brake_mps2 * 1.35).max(10.0) * surface_brake_scale;
            let tow_brake_efficiency = if trailer_mass > 0.0 {
                kerb_mass / (kerb_mass + trailer_mass * 0.65)
            } else {
                1.0
            };
            brake_force += brake * total_mass * base_brake_decel * tow_brake_efficiency;
        }
        if handbrake {
            let handbrake_decel = (11.5 * (0.85 + 0.20 * mu)).max(10.5);
            brake_force += total_mass * handbrake_decel;
        }
        if !self.active || self.gear == Gear::Park {
            brake_force += total_mass * 14.0;
        }

        let frontal_scale = (self.descriptor.tow_vehicle.width_m * self.descriptor.tow_vehicle.height_m
            / (1.82 * 1.52))
            .clamp(0.8, 2.6);
        let trailer_aero_cda = if trailer_mass > 0.0 {
            self.descriptor
                .trailer
                .as_ref()
                .map(|t| (t.width_m * t.height_m * 0.22).clamp(0.3, 2.2))
                .unwrap_or(0.45)
        } else {
            0.0
        };
        let effective_cda = PASSAT_AERO_CDA * frontal_scale + trailer_aero_cda;

        let f_grav = -total_mass * GRAVITY_MPS2 * slope_rad.sin();
        let f_aero = -0.5 * 1.225 * effective_cda * v_long * v_long.abs();
        let f_water_drag = if self.surface == SurfaceType::Water {
            let submergence = (CATCHMENT_WATER_LEVEL_M - (self.y - 0.35)).clamp(0.20, 1.0);
            -0.5 * 220.0 * submergence * frontal_scale * v_long * v_long.abs()
                - 160.0 * submergence * v_long
        } else {
            0.0
        };
        let f_roll = if v_long.abs() > 0.02 {
            -c_rr * total_mass * GRAVITY_MPS2 * v_long.signum()
        } else {
            0.0
        };

        let braking_hold_active =
            handbrake || !self.active || self.gear == Gear::Park || (brake > 0.05 && !reversing_cmd);
        let static_hold_capacity = if braking_hold_active {
            brake_force + (mu * 0.85 + c_rr) * total_mass * GRAVITY_MPS2
        } else {
            brake_force + c_rr * total_mass * GRAVITY_MPS2
        };

        let mut f_long = drive_force + f_grav + f_aero + f_water_drag + f_roll;
        let hold_speed_thresh = if braking_hold_active { 0.12 } else { 0.02 };
        if v_long.abs() <= hold_speed_thresh
            && (drive_force + f_grav).abs() <= static_hold_capacity
        {
            v_long = 0.0;
            f_long = 0.0;
            if braking_hold_active {
                v_lat = 0.0;
            }
            if !self.active {
                self.yaw_rate = 0.0;
                self.gear = Gear::Park;
            }
        } else if v_long.abs() > 0.02 {
            let max_stop = (v_long.abs() * total_mass) / dt + (drive_force + f_grav).abs();
            f_long -= brake_force.min(max_stop) * v_long.signum();
        }

        let prev_v_long = v_long;
        let a_long = f_long / total_mass;
        v_long += a_long * dt;
        if braking_hold_active
            && drive_force.abs() < 50.0
            && (v_long.abs() < 0.05 || (prev_v_long * v_long < 0.0 && brake_force >= f_grav.abs()))
        {
            v_long = 0.0;
        }

        // 7. Lateral slip-angle tyre friction + bicycle/Ackermann yaw dynamics
        let low_speed_yaw_boost = 1.0 + 0.35 * (1.0 - smoothstep(2.0, 10.0, v_long.abs()));
        let desired_yaw_rate = if v_long.abs() > 0.05 {
            -(v_long / wheelbase) * self.steer_rad.tan() * low_speed_yaw_boost
        } else {
            0.0
        };
        let max_yaw_rate = if v_long.abs() > 1.0 {
            (mu * GRAVITY_MPS2 * 0.95) / v_long.abs()
        } else {
            3.5
        };
        let clamped_yaw_rate = desired_yaw_rate.clamp(-max_yaw_rate, max_yaw_rate);
        let yaw_response = ((mu * 14.0).max(8.0) * dt).clamp(0.0, 1.0);
        self.yaw_rate += (clamped_yaw_rate - self.yaw_rate) * yaw_response;
        self.yaw = wrap_angle(self.yaw + self.yaw_rate * dt);

        let slip_angle = v_lat.atan2(v_long.abs().max(1.2));
        let pacejka_lat = -mu * total_mass * GRAVITY_MPS2 * (1.35 * (6.0 * slip_angle).atan()).sin();
        let water_lat_drag = if self.surface == SurfaceType::Water {
            -260.0 * v_lat
        } else {
            0.0
        };
        let a_lat_tyre = (pacejka_lat + water_lat_drag) / total_mass;
        let next_v_lat = v_lat + a_lat_tyre * dt;
        v_lat = if v_lat * next_v_lat < 0.0 {
            0.0
        } else {
            next_v_lat
        };
        if v_long.abs() < 0.1 && v_lat.abs() < 0.1 {
            v_lat = 0.0;
        }

        let a_lat_centripetal = -v_long * self.yaw_rate;
        let slip_penalty = (slip_angle.abs() * 0.85).clamp(0.0, 0.55);
        self.traction = (mu * slope_traction_factor * (1.0 - slip_penalty)).clamp(0.0, 1.0);

        let (nfx, nfz) = forward_xz(self.yaw);
        let (nrx, nrz) = right_xz(self.yaw);
        self.vx = nfx * v_long + nrx * v_lat;
        self.vz = nfz * v_long + nrz * v_lat;
        self.speed_mps = v_long;

        self.x += self.vx * dt;
        self.z += self.vz * dt;
        self.wheels.wheel_spin_rad += (v_long * dt) / wheel_radius;

        // 8. Iterative 4-pass collide-and-slide deflection (trees, structures, acute corners)
        if !obstacles.is_empty() {
            let collision_radius =
                (self.descriptor.tow_vehicle.width_m * 0.632).max(PASSAT_COLLISION_RADIUS_M);
            let mut near_cols: Vec<crate::collision_slide::SlideCollider> = Vec::new();
            let mut nearest_label: Option<&'static str> = None;
            let mut nearest_pen = 0.0_f64;
            for obs in obstacles {
                let dx = self.x - obs.x;
                let dz = self.z - obs.z;
                let min_dist = collision_radius + obs.radius;
                let cull_d = min_dist + 1.0;
                let dist_sq = dx * dx + dz * dz;
                if dist_sq < cull_d * cull_d {
                    near_cols.push(crate::collision_slide::SlideCollider::cylinder(
                        obs.x,
                        self.y - 2.0,
                        obs.z,
                        obs.radius,
                        8.0,
                    ));
                    if dist_sq < min_dist * min_dist {
                        let pen = min_dist - dist_sq.sqrt();
                        if pen > nearest_pen {
                            nearest_pen = pen;
                            nearest_label = Some(obs.label);
                        }
                    }
                }
            }
            if !near_cols.is_empty() {
                let res = crate::collision_slide::resolve_collide_and_slide(
                    self.x,
                    self.y,
                    self.z,
                    self.vx,
                    self.vz,
                    collision_radius,
                    self.descriptor.tow_vehicle.height_m.max(1.2),
                    0.0,
                    crate::collision_slide::DEFAULT_SLIDE_FRICTION,
                    &near_cols,
                );
                if res.hit_count > 0 {
                    self.x = res.x;
                    self.z = res.z;
                    self.vx = res.vx;
                    self.vz = res.vz;
                    let (fx, fz) = forward_xz(self.yaw);
                    self.speed_mps = self.vx * fx + self.vz * fz;
                    self.yaw_rate *= 0.85;
                    if let Some(lbl) = nearest_label {
                        self.last_collision = Some(lbl);
                    }
                }
            }
        }

        // 9. Integrate sprung body heave, pitch (nose dive/squat), and roll
        let a_y = (total_fz - kerb_mass * GRAVITY_MPS2) / kerb_mass;
        self.vy += a_y * dt;
        self.y += self.vy * dt;

        let min_chassis_y = avg_ground_y + (self.suspension.rest_length - self.suspension.max_travel);
        if self.y < min_chassis_y {
            self.y = min_chassis_y;
            if self.vy < 0.0 {
                self.vy = 0.0;
            }
        }

        let i_pitch = 2_850.0 * mass_scale;
        let i_roll = 1_250.0 * mass_scale;
        let pitch_load_transfer = kerb_mass * a_long * PASSAT_CG_HEIGHT_M;
        let roll_load_transfer = -kerb_mass * a_lat_centripetal * PASSAT_CG_HEIGHT_M;

        let alpha_pitch =
            (pitch_spring_torque + pitch_load_transfer - (2_400.0 * mass_scale) * self.pitch_rate)
                / i_pitch;
        let alpha_roll =
            (roll_spring_torque + roll_load_transfer - (1_600.0 * mass_scale) * self.roll_rate)
                / i_roll;

        self.pitch_rate += alpha_pitch * dt;
        self.roll_rate += alpha_roll * dt;
        self.pitch_rad = (self.pitch_rad + self.pitch_rate * dt).clamp(-0.62, 0.62);
        self.roll_rad = (self.roll_rad + self.roll_rate * dt).clamp(-0.55, 0.55);

        // 10. Climb & tow-load thermal telemetry step
        let grade_percent = slope_rad.tan() * 100.0;
        self.step_thermal(dt, grade_percent, throttle, self.thermal.ambient_c);

        // 11. Articulated trailer dynamics (when rig carries a trailer)
        if self.trailer_present {
            self.step_trailer(self.speed_mps, dt, height_at);
        }
    }
}
