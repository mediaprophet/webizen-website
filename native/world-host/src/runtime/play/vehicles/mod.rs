// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unified 6-DOF multi-rig vehicle controller, articulated towing, VibeScript thermal evaluation,
//! Dismount Anywhere persistence, and deterministic test hooks (`REQ-SIM-02`).

#![allow(dead_code)]

pub mod dismount;
pub mod rigs;
pub mod thermal_vibe;
pub mod towing_hitch;

#[cfg(test)]
mod tests;

use std::cell::RefCell;

use etalon_sim::{FixedTimestepAccumulator, LandVehicle6Dof, VehicleInput6Dof};
use qualia_core_db::render::pga::Motor;
use serde::Serialize;
use webizen_kinematics::vehicle::{RigClass, VehicleDescriptor, VehicleInput, VehicleRig};

pub use dismount::{
    compute_safe_dismount_position, get_parked_vehicle_pose, notify_vehicle_exit,
    on_vehicle_exit_pending, peek_vehicle_exit_seq, take_pending_vehicle_exit, ParkedVehiclePose,
    ParkedVehicleRegistry, VehicleExitEvent,
};
pub use rigs::{
    apply_gentle_deflection, build_land_vehicle_6dof, compute_wheel_child_transforms,
    extract_world_pose_ypr, load_canonical_rig_descriptor, step_land_vehicle_64hz,
    WheelChildTransform, VEHICLE_MAX_SUBSTEPS,
};
pub use thermal_vibe::{
    eval_hill_climb_thermal, eval_torque_curve, eval_wildlife_yield, set_live_drive_vibe_source,
    ThermalStepParams, VibeThermalStepResult, VibeTorqueCurveResult, VibeWildlifeYieldResult,
};
pub use towing_hitch::{
    toggle_camp_deploy_state, wrap_angle_pi, ArticulatedTrailerState, CAMP_DEPLOY_SPEED_LIMIT_KMH,
    HITCH_PROXIMITY_MAX_M, JACKKNIFE_WARN_DEG,
};

/// Unified live 6-DOF vehicle controller pairing `etalon_sim::LandVehicle6Dof`,
/// articulated trailer towing, VibeScript thermal load, and hierarchical wheel child transforms.
pub struct LiveVehicleController {
    pub descriptor: VehicleDescriptor,
    pub vehicle: LandVehicle6Dof,
    pub accumulator: FixedTimestepAccumulator,
    pub trailer: ArticulatedTrailerState,
    pub wheels: [WheelChildTransform; 4],
    pub camp_deployed: bool,
    pub coolant_c: f64,
    pub oil_c: f64,
    pub thermal_load: f64,
    pub thermal_warning: bool,
    pub thermal_advisory: String,
    pub power_derate_factor: f64,
    pub wildlife_yield_active: bool,
    pub wildlife_recommended_kmh: f64,
    pub last_torque_nm: f64,
    pub last_power_kw: f64,
    pub last_substeps: usize,
    pub vibe_evaluated_count: u64,
    pub active: bool,
}

impl LiveVehicleController {
    pub fn from_rig_class(
        rig_class: RigClass,
        start_pos: [f64; 3],
        world_yaw_rad: f64,
    ) -> Result<Self, String> {
        let desc = load_canonical_rig_descriptor(rig_class)?;
        Ok(Self::from_descriptor(desc, start_pos, world_yaw_rad))
    }

    pub fn from_descriptor(
        desc: VehicleDescriptor,
        start_pos: [f64; 3],
        world_yaw_rad: f64,
    ) -> Self {
        let vehicle = build_land_vehicle_6dof(&desc, start_pos, world_yaw_rad);
        let wheels = compute_wheel_child_transforms(&vehicle);
        let trailer = ArticulatedTrailerState::from_descriptor(&desc, start_pos, world_yaw_rad);
        let mut accumulator = FixedTimestepAccumulator::new();
        accumulator.max_substeps = VEHICLE_MAX_SUBSTEPS;
        let coolant_c = desc.thermal.normal_coolant_c;
        let oil_c = desc.thermal.normal_oil_c;
        Self {
            descriptor: desc,
            vehicle,
            accumulator,
            trailer,
            wheels,
            camp_deployed: false,
            coolant_c,
            oil_c,
            thermal_load: 0.20,
            thermal_warning: false,
            thermal_advisory: "Normal operating temperature".into(),
            power_derate_factor: 1.0,
            wildlife_yield_active: false,
            wildlife_recommended_kmh: 0.0,
            last_torque_nm: 0.0,
            last_power_kw: 0.0,
            last_substeps: 0,
            vibe_evaluated_count: 0,
            active: false,
        }
    }

    /// Switches active rig descriptor while preserving current world position & heading.
    pub fn select_descriptor(&mut self, desc: VehicleDescriptor) {
        let (pos, yaw, _, _) = extract_world_pose_ypr(&self.vehicle);
        let was_active = self.active;
        *self = Self::from_descriptor(desc, pos, yaw);
        self.active = was_active;
    }

    /// Steps 64 Hz `LandVehicle6Dof`, evaluates `drive-simulation.vibe` torque/thermal/yield,
    /// updates articulated trailer, and computes hierarchical wheel child transforms.
    pub fn step_frame<G>(
        &mut self,
        raw_dt_s: f64,
        input: VehicleInput,
        ambient_c: f64,
        nearest_wildlife_dist_m: Option<f64>,
        ground_surface_at: G,
    ) -> usize
    where
        G: Fn(f64, f64) -> (f64, [f32; 3]),
    {
        if !raw_dt_s.is_finite() || raw_dt_s <= 0.0 {
            return 0;
        }
        let speed_mps = self.vehicle.forward_speed() as f64;
        let speed_kmh = speed_mps * 3.6;

        // Wildlife yield advisory via `drive-simulation.vibe`.
        let mut eff_throttle = if self.camp_deployed {
            0.0
        } else {
            input.throttle
        };
        let mut eff_brake = input.brake;
        if let Some(dist_m) = nearest_wildlife_dist_m {
            if let Ok(wy) = eval_wildlife_yield(dist_m, speed_mps.max(0.0), speed_kmh) {
                self.wildlife_yield_active = wy.yield_active;
                self.wildlife_recommended_kmh = wy.recommended_speed_kmh;
                if wy.yield_active && speed_kmh > wy.recommended_speed_kmh {
                    eff_throttle *= (1.0 - 0.85 * wy.urgency).clamp(0.0, 1.0);
                    eff_brake = eff_brake.max(0.45 * wy.urgency);
                }
            }
        } else {
            self.wildlife_yield_active = false;
        }

        // Torque curve via `drive-simulation.vibe`.
        let signed_throttle = if eff_brake > 0.05 && speed_mps <= 0.25 && eff_throttle < 0.05 {
            -eff_brake
        } else {
            eff_throttle * self.power_derate_factor
        };
        if let Ok(tc) = eval_torque_curve(
            self.descriptor.rig_class.as_str(),
            self.vehicle.engine_rpm as f64,
            signed_throttle,
            self.vehicle.current_gear,
        ) {
            self.last_torque_nm = tc.torque_nm;
            self.last_power_kw = tc.power_kw;
            self.vehicle.config.powertrain.peak_torque_nm =
                (tc.gross_torque_nm * self.power_derate_factor).clamp(160.0, 900.0) as f32;
            self.vibe_evaluated_count = self.vibe_evaluated_count.saturating_add(1);
        }

        let sim_in = VehicleInput6Dof {
            throttle: signed_throttle as f32,
            steer: input.steer.clamp(-1.0, 1.0) as f32,
            brake: if signed_throttle < 0.0 {
                0.0
            } else {
                eff_brake.clamp(0.0, 1.0) as f32
            },
            handbrake: if input.handbrake || self.camp_deployed || !self.active {
                1.0
            } else {
                0.0
            },
            target_gear: None,
        };

        let substeps = step_land_vehicle_64hz(
            &mut self.vehicle,
            &mut self.accumulator,
            raw_dt_s,
            sim_in,
            &ground_surface_at,
        );
        self.last_substeps = substeps;
        self.wheels = compute_wheel_child_transforms(&self.vehicle);

        let (pos, yaw, pitch, _) = extract_world_pose_ypr(&self.vehicle);
        let post_speed_mps = self.vehicle.forward_speed() as f64;

        // Articulated trailer step & jackknife guard.
        let step_dt = (substeps as f64) * etalon_sim::FIXED_DELTA_SECONDS;
        if step_dt > 0.0 {
            self.trailer.step_hitched(
                step_dt,
                pos,
                yaw,
                post_speed_mps,
                self.descriptor.tow_vehicle.effective_hitch_offset_z_m(),
                self.descriptor.trailer.as_ref(),
                |x, z| ground_surface_at(x, z).0,
            );
        }

        // Hill-climb coolant & oil thermal integration via `drive-simulation.vibe`.
        let grade_pct = (pitch.tan() * 100.0).clamp(-30.0, 30.0);
        let tow_mass_kg = if self.trailer.present && self.trailer.hitched {
            self.trailer.atm_kg
        } else {
            0.0
        };
        if let Ok(th) = eval_hill_climb_thermal(ThermalStepParams {
            coolant_c: self.coolant_c,
            oil_c: self.oil_c,
            grade_pct,
            throttle: signed_throttle.abs(),
            speed_kmh: post_speed_mps.abs() * 3.6,
            tow_mass_kg,
            grade_load_factor: self.descriptor.thermal.grade_load_factor,
            ambient_c,
            dt_s: raw_dt_s.clamp(0.0, 0.25),
            normal_coolant_c: self.descriptor.thermal.normal_coolant_c,
            warn_coolant_c: self.descriptor.thermal.warn_coolant_c,
            normal_oil_c: self.descriptor.thermal.normal_oil_c,
            warn_oil_c: self.descriptor.thermal.warn_oil_c,
        }) {
            self.coolant_c = th.coolant_c;
            self.oil_c = th.oil_c;
            self.thermal_load = th.thermal_load;
            self.thermal_warning = th.thermal_warning;
            self.power_derate_factor = th.power_derate_factor;
            self.thermal_advisory = th.advisory;
        }
        substeps
    }

    /// Dismounts anywhere (`E`/`F`), freezing the vehicle at its exact 3D parked pose and emitting
    /// the `VehicleExitEvent` hook so `w4-sota10` resets all 13 Explorer IK joints + `head`.
    pub fn dismount_anywhere<G>(&mut self, min_dry_y: f64, ground_at: G) -> VehicleExitEvent
    where
        G: Fn(f64, f64) -> f64,
    {
        self.active = false;
        self.vehicle.linear_velocity = [0.0; 3];
        self.vehicle.angular_velocity = [0.0; 3];
        let (pos, yaw, pitch, roll) = extract_world_pose_ypr(&self.vehicle);
        let (exit_pos, exit_yaw) = compute_safe_dismount_position(pos, yaw, min_dry_y, ground_at);
        let pose = ParkedVehiclePose {
            rig_id: self.descriptor.id.clone(),
            rig_class: self.descriptor.rig_class.as_str().to_string(),
            x: pos[0],
            y: pos[1],
            z: pos[2],
            yaw_rad: yaw,
            pitch_rad: pitch,
            roll_rad: roll,
            steer_rad: self.vehicle.steering_angle as f64,
            wheel_spin_rad: [
                self.wheels[0].spin_rad,
                self.wheels[1].spin_rad,
                self.wheels[2].spin_rad,
                self.wheels[3].spin_rad,
            ],
            trailer_present: self.trailer.present,
            trailer_hitched: self.trailer.hitched,
            trailer_pose: self.trailer.present.then_some([
                self.trailer.x,
                self.trailer.y,
                self.trailer.z,
                self.trailer.yaw_rad,
                self.trailer.pitch_rad,
                self.trailer.roll_rad,
            ]),
            camp_deployed: self.camp_deployed,
            parked_on_road: true,
        };
        notify_vehicle_exit(pose, exit_pos, exit_yaw)
    }

    /// Synchronizes controller pose from a legacy `VehicleRig` (when external teleport/spawn ran).
    pub fn sync_from_legacy_rig(&mut self, rig: &VehicleRig) {
        if self.descriptor.id != rig.descriptor.id {
            self.select_descriptor(rig.descriptor.clone());
        }
        self.active = rig.active;
        self.camp_deployed = rig.camp_deployed;
        let etalon_yaw = (rig.yaw + std::f64::consts::PI) as f32;
        let (sy, cy) = (0.5 * etalon_yaw).sin_cos();
        let pos = [rig.x as f32, rig.y as f32, rig.z as f32];
        self.vehicle.pose =
            Motor::from_quat_translation([cy, 0.0, sy, 0.0], pos).unwrap_or(self.vehicle.pose);
        self.vehicle.steering_angle = rig.steer_rad as f32;
        self.vehicle.linear_velocity = [rig.vx as f32, rig.vy as f32, rig.vz as f32];
        for i in 0..4 {
            self.vehicle.wheel_states[i].spin_angle_rad = rig.wheels.wheel_spin_rad as f32;
            self.vehicle.wheel_states[i].compression_m = rig.wheels.compression[i] as f32;
            self.vehicle.wheel_states[i].steer_angle_rad = match i {
                0 => rig.wheels.steer_angle_fl as f32,
                1 => rig.wheels.steer_angle_fr as f32,
                _ => 0.0,
            };
        }
        self.wheels = compute_wheel_child_transforms(&self.vehicle);
        self.trailer.present = rig.trailer_present;
        self.trailer.hitched = rig.trailer.hitch_attached;
        self.trailer.x = rig.trailer.x;
        self.trailer.y = rig.trailer.y;
        self.trailer.z = rig.trailer.z;
        self.trailer.yaw_rad = rig.trailer.yaw;
        self.trailer.pitch_rad = rig.trailer.pitch_rad;
        self.trailer.roll_rad = rig.trailer.roll_rad;
        self.trailer.articulation_angle_rad = rig.trailer.hitch_angle_rad;
        self.trailer.articulation_deg = rig.trailer.hitch_angle_rad.to_degrees();
        self.trailer.wheel_spin_rad = rig.trailer.wheel_spin_rad;
        self.trailer.rear_mirror_occluded = rig.trailer_present
            && rig.trailer.hitch_attached
            && rig
                .descriptor
                .trailer
                .as_ref()
                .is_some_and(|t| t.occludes_rear_mirror);
        self.coolant_c = rig.thermal.coolant_temp_c;
        self.oil_c = rig.thermal.oil_temp_c;
        self.thermal_load = rig.thermal.thermal_load;
        self.thermal_warning = rig.thermal.thermal_warning;
    }

    pub fn telemetry_snapshot(&self) -> VehiclePhysicsTelemetry {
        VehiclePhysicsTelemetry {
            engine: "etalon-sim-land-vehicle-6dof",
            rig_id: self.descriptor.id.clone(),
            rig_class: self.descriptor.rig_class.as_str(),
            active: self.active,
            fixed_hz: 64.0,
            last_substeps: self.last_substeps,
            speed_kmh: (self.vehicle.forward_speed() as f64) * 3.6,
            steer_rad: self.vehicle.steering_angle,
            engine_rpm: self.vehicle.engine_rpm,
            gear: self.vehicle.current_gear,
            torque_nm: self.last_torque_nm,
            power_kw: self.last_power_kw,
            coolant_c: self.coolant_c,
            oil_c: self.oil_c,
            thermal_load: self.thermal_load,
            thermal_warning: self.thermal_warning,
            power_derate_factor: self.power_derate_factor,
            drive_simulation_vibe_evaluated: self.vibe_evaluated_count > 0,
            wheels: self.wheels,
            trailer: self.trailer.clone(),
            camp_deployed: self.camp_deployed,
            wildlife_yield_active: self.wildlife_yield_active,
            vehicle_exit_seq: peek_vehicle_exit_seq(),
        }
    }
}

/// JSON-serializable telemetry snapshot published to `window.__webizenVehiclePhysics`.
#[derive(Clone, Debug, Serialize)]
pub struct VehiclePhysicsTelemetry {
    pub engine: &'static str,
    pub rig_id: String,
    pub rig_class: &'static str,
    pub active: bool,
    pub fixed_hz: f64,
    pub last_substeps: usize,
    pub speed_kmh: f64,
    pub steer_rad: f32,
    pub engine_rpm: f32,
    pub gear: usize,
    pub torque_nm: f64,
    pub power_kw: f64,
    pub coolant_c: f64,
    pub oil_c: f64,
    pub thermal_load: f64,
    pub thermal_warning: bool,
    pub power_derate_factor: f64,
    pub drive_simulation_vibe_evaluated: bool,
    pub wheels: [WheelChildTransform; 4],
    pub trailer: ArticulatedTrailerState,
    pub camp_deployed: bool,
    pub wildlife_yield_active: bool,
    pub vehicle_exit_seq: u64,
}

thread_local! {
    static VEHICLE_CTRL: RefCell<LiveVehicleController> = RefCell::new(
        LiveVehicleController::from_rig_class(RigClass::CarCamperTrailer, [-22.0, 4.5, 28.0], 0.0)
            .unwrap_or_else(|_| LiveVehicleController::from_descriptor(
                VehicleDescriptor::default_passat_b7_jayco(),
                [-22.0, 4.5, 28.0],
                0.0,
            ))
    );
}

pub fn with_vehicle_ctrl_mut<R>(f: impl FnOnce(&mut LiveVehicleController) -> R) -> R {
    VEHICLE_CTRL.with(|c| f(&mut c.borrow_mut()))
}

pub fn with_vehicle_ctrl<R>(f: impl FnOnce(&LiveVehicleController) -> R) -> R {
    VEHICLE_CTRL.with(|c| f(&c.borrow()))
}

pub fn sync_controller_from_rig(rig: &VehicleRig) {
    with_vehicle_ctrl_mut(|ctrl| ctrl.sync_from_legacy_rig(rig));
}

#[cfg(target_arch = "wasm32")]
pub fn publish_vehicle_physics_telemetry() {
    let snap = with_vehicle_ctrl(LiveVehicleController::telemetry_snapshot);
    let Ok(json_str) = serde_json::to_string(&snap) else {
        return;
    };
    if let Some(win) = web_sys::window() {
        if let Ok(parsed) = js_sys::JSON::parse(&json_str) {
            let _ = js_sys::Reflect::set(&win, &"__webizenVehiclePhysics".into(), &parsed);
        }
    }
}
