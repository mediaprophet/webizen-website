//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Drivetrain controls, thermal telemetry, camp deploy, non-violent deflection, and recovery.

use super::constants::{
    CAMP_DEPLOY_MAX_SPEED_KMH, GRAVITY_MPS2, JAYCO_WHEEL_RADIUS_M, PASSAT_KERB_MASS_KG,
    SUSPENSION_C_DAMPER_NSPM, SUSPENSION_K_SPRING_NPM,
};
use super::corridor::forward_xz;
use super::descriptor::{ThermalSpec, VehicleDescriptor};
use super::surface::{DriveCameraMode, Gear};
use super::VehicleRig;
use serde::{Deserialize, Serialize};

/// Live engine coolant & oil thermal telemetry for hill-climb and tow-load awareness.
/// Strictly informational and non-violent (advises easing off / cooling down; never explodes).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThermalState {
    pub coolant_temp_c: f64,
    pub oil_temp_c: f64,
    pub thermal_warning: bool,
    pub ambient_c: f64,
    pub grade_percent: f64,
    pub thermal_load: f64,
}

impl ThermalState {
    pub fn from_spec(spec: &ThermalSpec) -> Self {
        Self {
            coolant_temp_c: spec.normal_coolant_c,
            oil_temp_c: spec.normal_oil_c,
            thermal_warning: false,
            ambient_c: 24.0,
            grade_percent: 0.0,
            thermal_load: 0.25,
        }
    }
}

impl VehicleRig {
    /// Apply a declarative `VehicleDescriptor` (solo car, camper-trailer, campervan,
    /// 4WD + caravan, or 4WD + roof-top tent) to this live rig while preserving position/heading.
    pub fn apply_descriptor(&mut self, desc: &VehicleDescriptor) {
        self.descriptor = desc.clone();
        self.trailer_present = desc.trailer.is_some();
        self.camp_deployed = false;
        self.last_drive_block_reason = None;
        self.thermal = ThermalState::from_spec(&desc.thermal);

        // Scale spring & damper rates with kerb mass so heavier 4WDs / campervans maintain
        // consistent static sag and smooth natural suspension frequency.
        let mass_ratio = (desc.tow_vehicle.kerb_mass_kg / PASSAT_KERB_MASS_KG).clamp(0.6, 3.5);
        self.suspension.k_spring = SUSPENSION_K_SPRING_NPM * mass_ratio;
        self.suspension.c_damper = SUSPENSION_C_DAMPER_NSPM * mass_ratio.sqrt();

        let static_sag = (desc.tow_vehicle.kerb_mass_kg * GRAVITY_MPS2 * 0.25
            / self.suspension.k_spring)
            .clamp(0.0, self.suspension.max_travel);
        self.wheels.compression = [static_sag; 4];
        self.wheels.normal_force_n = [desc.tow_vehicle.kerb_mass_kg * GRAVITY_MPS2 * 0.25; 4];

        if let Some(tr) = &desc.trailer {
            let (hx, hz) = self.hitch_ball_world_xz();
            let (fx, fz) = forward_xz(self.yaw);
            self.trailer.yaw = self.yaw;
            self.trailer.yaw_rate = 0.0;
            self.trailer.hitch_angle_rad = 0.0;
            self.trailer.x = hx - fx * tr.axle_offset_m;
            self.trailer.z = hz - fz * tr.axle_offset_m;
            self.trailer.speed_mps = self.speed_mps;
            self.trailer.hitch_attached = tr.hitchable_default;
        } else {
            self.trailer.hitch_attached = false;
            self.trailer.hitch_angle_rad = 0.0;
            self.trailer.yaw_rate = 0.0;
            self.trailer.speed_mps = 0.0;
        }
    }

    pub fn enter(&mut self) {
        self.active = true;
        if self.gear == Gear::Park && self.speed_mps.abs() < 0.05 && !self.camp_deployed {
            self.gear = Gear::Neutral;
        }
    }

    pub fn exit(&mut self) {
        self.active = false;
        self.brake_lights_on = false;
        self.reverse_lights_on = false;
        self.horn_active = false;
        self.vx = 0.0;
        self.vz = 0.0;
        self.speed_mps = 0.0;
        self.yaw_rate = 0.0;
        self.trailer.speed_mps = 0.0;
        self.trailer.yaw_rate = 0.0;
        self.gear = Gear::Park;
    }

    pub fn toggle_active(&mut self) -> bool {
        if self.active {
            self.exit();
        } else {
            self.enter();
        }
        self.active
    }

    pub fn toggle_headlights(&mut self) -> bool {
        self.headlights_on = !self.headlights_on;
        self.headlights_on
    }

    pub fn cycle_camera_mode(&mut self) -> DriveCameraMode {
        self.camera_mode = self.camera_mode.next();
        self.camera_mode
    }

    /// Toggle polite horn (`G` key).
    pub fn set_horn(&mut self, active: bool) -> bool {
        self.horn_active = active;
        self.horn_active
    }

    /// Deploy or pack camp (`K` key). Only permits deployment when rig supports camp deploy
    /// and vehicle speed is `< 1.0 km/h`. When deployed, driving throttle is softly blocked
    /// with `"Pack up camp (K) before driving"`.
    pub fn toggle_camp_deploy(&mut self) -> Result<bool, &'static str> {
        self.set_camp_deployed(!self.camp_deployed)
    }

    /// Explicitly set camp deployed state (`webizen:camp-deploy-toggle`).
    pub fn set_camp_deployed(&mut self, deploy: bool) -> Result<bool, &'static str> {
        if !deploy {
            self.camp_deployed = false;
            self.last_drive_block_reason = None;
            return Ok(false);
        }
        if !self.descriptor.living_fitout.supports_camp_deploy {
            return Err("This rig has no deployable camp fit-out");
        }
        let speed_kmh = (self.speed_mps * 3.6).abs();
        if speed_kmh >= CAMP_DEPLOY_MAX_SPEED_KMH {
            return Err("Stop completely (< 1 km/h) before deploying camp");
        }
        self.vx = 0.0;
        self.vz = 0.0;
        self.speed_mps = 0.0;
        self.yaw_rate = 0.0;
        self.gear = Gear::Park;
        self.camp_deployed = true;
        self.last_drive_block_reason = None;
        Ok(true)
    }

    /// Step coolant and oil temperatures scaled by climb grade, towed mass, surface roughness,
    /// throttle demand, and ambient air temperature. Strictly informational (non-violent).
    pub fn step_thermal(&mut self, dt: f64, grade_percent: f64, throttle: f64, ambient_c: f64) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let dt_clamped = dt.clamp(0.0, 2.0);
        let ambient = if ambient_c.is_finite() {
            ambient_c.clamp(-10.0, 55.0)
        } else {
            24.0
        };
        let grade = if grade_percent.is_finite() {
            grade_percent.clamp(-30.0, 30.0)
        } else {
            0.0
        };
        let thr = if throttle.is_finite() {
            throttle.clamp(0.0, 1.0)
        } else {
            0.0
        };

        let kerb_mass = self.descriptor.tow_vehicle.kerb_mass_kg.max(700.0);
        let towed_mass = if self.trailer_present && self.trailer.hitch_attached {
            self.descriptor
                .trailer
                .as_ref()
                .map(|t| t.atm_kg)
                .unwrap_or(0.0)
        } else {
            0.0
        };
        let tow_ratio = towed_mass / kerb_mass;
        let spec = self.descriptor.thermal;

        let climb_load =
            grade.max(0.0) * 0.14 * spec.grade_load_factor * (1.0 + tow_ratio * 0.95) * (0.25 + 0.75 * thr);
        let tow_drag_load = tow_ratio * 0.42 * thr;
        let roughness_load = self.surface.thermal_roughness() * (0.2 + 0.8 * thr);
        let load = (0.18 + thr * 0.48 + climb_load + tow_drag_load + roughness_load).clamp(0.10, 2.8);

        // Radiator airflow increases with forward speed; slow steep climbs get minimal airflow.
        let airflow = (self.speed_mps.abs() * 0.42).min(10.0);
        let ambient_delta = (ambient - 24.0) * 0.45;

        let excess_load = (load - 0.35).max(0.0);
        let target_coolant = (spec.normal_coolant_c + ambient_delta + excess_load * 20.0 - airflow * 0.55)
            .clamp(ambient.max(20.0), 130.0);
        let target_oil = (spec.normal_oil_c + ambient_delta + excess_load * 29.0 - airflow * 0.75)
            .clamp(ambient.max(20.0), 150.0);

        let coolant_alpha = 1.0 - (-dt_clamped * 0.055).exp();
        let oil_alpha = 1.0 - (-dt_clamped * 0.038).exp();

        self.thermal.ambient_c = ambient;
        self.thermal.grade_percent = grade;
        self.thermal.thermal_load = load;
        self.thermal.coolant_temp_c += (target_coolant - self.thermal.coolant_temp_c) * coolant_alpha;
        self.thermal.oil_temp_c += (target_oil - self.thermal.oil_temp_c) * oil_alpha;
        self.thermal.thermal_warning = self.thermal.coolant_temp_c >= spec.warn_coolant_c
            || self.thermal.oil_temp_c >= spec.warn_oil_c;
    }

    /// Gentle non-violent obstacle deflection & speed damping (zero crash damage).
    /// Pushes chassis cleanly out of penetration along `obstacle_normal_xz` and smoothly
    /// glides tangential velocity without violent rebound.
    pub fn soft_deflect(&mut self, obstacle_normal_xz: [f64; 2], penetration_m: f64) {
        let len = (obstacle_normal_xz[0] * obstacle_normal_xz[0]
            + obstacle_normal_xz[1] * obstacle_normal_xz[1])
            .sqrt();
        if !len.is_finite() || len <= 1e-6 {
            return;
        }
        let nx = obstacle_normal_xz[0] / len;
        let nz = obstacle_normal_xz[1] / len;
        let push = if penetration_m.is_finite() {
            penetration_m.max(0.0)
        } else {
            0.0
        };

        self.x += nx * push;
        self.z += nz * push;

        let vn = self.vx * nx + self.vz * nz;
        if vn < 0.0 {
            // Decompose into inward normal + tangential glide, gently damping slide speed.
            let tx = self.vx - vn * nx;
            let tz = self.vz - vn * nz;
            let bounce_cushion = -vn * 0.08;
            let glide_damp = 0.82;
            self.vx = tx * glide_damp + nx * bounce_cushion;
            self.vz = tz * glide_damp + nz * bounce_cushion;

            let (fx, fz) = forward_xz(self.yaw);
            self.speed_mps = self.vx * fx + self.vz * fz;
            self.yaw_rate *= 0.65;
        }
    }

    /// Gentle upright / unstuck recovery (`R` key): levels pitch & roll, settles chassis at
    /// static ride height above `ground_y`, zeros velocity, and straightens an attached trailer.
    pub fn recover_upright(&mut self, ground_y: f64) {
        let ground = if ground_y.is_finite() { ground_y } else { 0.0 };
        let kerb_mass = self.descriptor.tow_vehicle.kerb_mass_kg;
        let static_sag = (kerb_mass * GRAVITY_MPS2 * 0.25 / self.suspension.k_spring)
            .clamp(0.0, self.suspension.max_travel);
        let ride_height = self.suspension.rest_length - static_sag;

        self.y = ground + ride_height;
        self.vx = 0.0;
        self.vy = 0.0;
        self.vz = 0.0;
        self.speed_mps = 0.0;
        self.yaw_rate = 0.0;
        self.pitch_rad = 0.0;
        self.pitch_rate = 0.0;
        self.roll_rad = 0.0;
        self.roll_rate = 0.0;
        self.steer_rad = 0.0;
        self.wheels.compression = [static_sag; 4];
        self.wheels.contact_y = [ground; 4];
        self.wheels.normal_force_n = [kerb_mass * GRAVITY_MPS2 * 0.25; 4];
        self.wheels.steer_angle_fl = 0.0;
        self.wheels.steer_angle_fr = 0.0;
        self.last_collision = None;
        if self.gear != Gear::Park {
            self.gear = if self.active { Gear::Neutral } else { Gear::Park };
        }

        if self.trailer_present && self.trailer.hitch_attached {
            let (hx, hz) = self.hitch_ball_world_xz();
            let (fx, fz) = forward_xz(self.yaw);
            let drawbar = self.active_drawbar_len_m();
            self.trailer.yaw = self.yaw;
            self.trailer.yaw_rate = 0.0;
            self.trailer.hitch_angle_rad = 0.0;
            self.trailer.pitch_rad = 0.0;
            self.trailer.roll_rad = 0.0;
            self.trailer.speed_mps = 0.0;
            self.trailer.x = hx - fx * drawbar;
            self.trailer.z = hz - fz * drawbar;
            self.trailer.y = ground + JAYCO_WHEEL_RADIUS_M;
        }
    }
}
