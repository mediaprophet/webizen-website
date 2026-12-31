// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Multi-rig 6-DOF `etalon_sim::LandVehicle6Dof` controller covering all 5 `vehicle-descriptor/v1`
//! classes (`solo-car`, `campervan`, `car-camper-trailer`, `4wd-caravan`, `4wd-rooftop-tent`) with
//! hierarchical per-wheel child transforms (`spin_rad`, `steer_rad`, `suspension_travel_m`).

use etalon_sim::{
    DriveLayout, FixedTimestepAccumulator, LandVehicle6Dof, PowertrainConfig, SuspensionCastMode,
    VehicleConfig6Dof, VehicleInput6Dof, WheelMount6Dof, WheelSide, FIXED_DELTA_SECONDS,
};
use qualia_core_db::render::pga::Motor;
use serde::Serialize;
use webizen_kinematics::vehicle::{Drivetrain, RigClass, VehicleDescriptor};

use super::towing_hitch::wrap_angle_pi;
use std::cell::RefCell;
use std::collections::BTreeMap;

thread_local! {
    /// Runtime-registered canonical `webizen.vehicle-descriptor/v1` YAML-LD payloads
    /// (zero compile-time `include_str!` bakes).
    static CANONICAL_RIG_YAMLS: RefCell<BTreeMap<String, String>> =
        const { RefCell::new(BTreeMap::new()) };
}

/// Registers a runtime-loaded `webizen.vehicle-descriptor/v1` `.q42.yaml` payload for `rig_class`.
pub fn register_canonical_rig_yaml(rig_class: RigClass, yaml: String) {
    if !yaml.trim().is_empty() {
        CANONICAL_RIG_YAMLS.with(|m| {
            m.borrow_mut().insert(rig_class.as_str().to_string(), yaml);
        });
    }
}

fn canonical_rig_rel_path(rig_class: RigClass) -> &'static str {
    match rig_class {
        RigClass::SoloCar => "data/ewm/vehicles/passat-b7-solo.q42.yaml",
        RigClass::CarCamperTrailer => "data/ewm/vehicles/passat-b7-jayco.q42.yaml",
        RigClass::Campervan => "data/ewm/vehicles/campervan-hiace.q42.yaml",
        RigClass::FourWdCaravan => "data/ewm/vehicles/4wd-caravan.q42.yaml",
        RigClass::FourWdRooftopTent => "data/ewm/vehicles/4wd-rooftop-tent.q42.yaml",
    }
}

/// Maximum 64 Hz physics substeps per frame for vehicles (clamped against tab-switch stalls).
pub const VEHICLE_MAX_SUBSTEPS: usize = 4;

/// Per-wheel hierarchical child transform computed every frame from `LandVehicle6Dof::wheel_states`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct WheelChildTransform {
    pub joint_name: &'static str,
    pub local_offset_m: [f32; 3],
    pub world_pos: [f64; 3],
    pub world_quat_xyzw: [f64; 4],
    pub spin_rad: f32,
    pub steer_rad: f32,
    pub suspension_travel_m: f32,
    pub in_contact: bool,
    pub normal_force_n: f32,
}

const WHEEL_JOINT_NAMES: [&str; 4] = ["wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr"];

/// Loads and validates one of the 5 canonical `vehicle-descriptor/v1` `.q42.yaml` rigs
/// from runtime registrations (or filesystem on native targets when unregistered).
pub fn load_canonical_rig_descriptor(rig_class: RigClass) -> Result<VehicleDescriptor, String> {
    if let Some(raw) = CANONICAL_RIG_YAMLS.with(|m| m.borrow().get(rig_class.as_str()).cloned()) {
        let val: serde_json::Value = webizen_cartridge::parse_yaml_value(raw.as_bytes())?;
        return VehicleDescriptor::from_semantic_value(val);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let rel = canonical_rig_rel_path(rig_class);
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join(rel);
        if let Ok(raw) = std::fs::read_to_string(&path) {
            let val: serde_json::Value = webizen_cartridge::parse_yaml_value(raw.as_bytes())?;
            return VehicleDescriptor::from_semantic_value(val);
        }
    }
    if rig_class == RigClass::CarCamperTrailer {
        return Ok(VehicleDescriptor::default_passat_b7_jayco());
    }
    Err(format!(
        "canonical rig descriptor '{}' not loaded ({})",
        rig_class.as_str(),
        canonical_rig_rel_path(rig_class)
    ))
}

/// Builds a tuned `etalon_sim::LandVehicle6Dof` from a declarative `VehicleDescriptor`.
pub fn build_land_vehicle_6dof(
    desc: &VehicleDescriptor,
    start_pos: [f64; 3],
    world_yaw_rad: f64,
) -> LandVehicle6Dof {
    let tow = &desc.tow_vehicle;
    let mass = tow.kerb_mass_kg.clamp(850.0, 5500.0) as f32;
    let half_wb = (tow.wheelbase_m * 0.5).clamp(0.9, 2.2) as f32;
    let half_tw = (tow.effective_track_width_m() * 0.5).clamp(0.65, 1.25) as f32;
    let wheel_r = tow.wheel_radius_m.clamp(0.24, 0.52) as f32;

    let drive_layout = match tow.drivetrain {
        Drivetrain::Fwd => DriveLayout::FrontWheelDrive,
        Drivetrain::Rwd => DriveLayout::RearWheelDrive,
        Drivetrain::Awd | Drivetrain::FourWd => DriveLayout::AllWheelDrive,
    };
    let (drive_front, drive_rear) = match drive_layout {
        DriveLayout::FrontWheelDrive => (1.0_f32, 0.0_f32),
        DriveLayout::RearWheelDrive => (0.0_f32, 1.0_f32),
        DriveLayout::AllWheelDrive | DriveLayout::TrackedSkidSteer => (0.5_f32, 0.5_f32),
    };

    // Tune spring/damper for ~1.4 Hz natural ride frequency and ~0.35 critical damping ratio.
    let corner_mass = mass * 0.25;
    let k_spring = (corner_mass * (2.0 * std::f32::consts::PI * 1.45).powi(2)).clamp(16_000.0, 68_000.0);
    let c_damper = (2.0 * 0.42 * (k_spring * corner_mass).sqrt()).clamp(1_800.0, 7_500.0);
    let rest_len = (wheel_r + 0.14).clamp(0.38, 0.62);
    let max_travel = 0.28_f32;

    let peak_torque_nm = match desc.rig_class {
        RigClass::SoloCar => 340.0,
        RigClass::CarCamperTrailer => 360.0,
        RigClass::Campervan => 400.0,
        RigClass::FourWdCaravan => 540.0,
        RigClass::FourWdRooftopTent => 480.0,
    };

    let powertrain = PowertrainConfig {
        idle_rpm: 820.0,
        peak_rpm: 2400.0,
        redline_rpm: 5200.0,
        peak_torque_nm,
        gear_ratios: [-3.5, 0.0, 3.8, 2.35, 1.58, 1.14, 0.88, 0.72],
        gear_count: 8,
        final_drive_ratio: 3.75,
        drivetrain_efficiency: 0.90,
        lsd_locking_bias: if matches!(tow.drivetrain, Drivetrain::FourWd | Drivetrain::Awd) {
            0.55
        } else {
            0.25
        },
        brake_torque_nm: (mass * 3.1).clamp(3200.0, 9500.0),
        handbrake_torque_nm: (mass * 2.4).clamp(2400.0, 7500.0),
    };

    let cfg = VehicleConfig6Dof {
        mass,
        inertia_diag: [
            mass * (half_wb * half_wb + 0.55),
            mass * (half_wb * half_wb + half_tw * half_tw),
            mass * (half_tw * half_tw + 0.45),
        ],
        max_steering_angle: tow.effective_max_steer_rad() as f32,
        steering_rate_rad_s: 2.8,
        drive_layout,
        powertrain,
        anti_roll_stiffness: [k_spring * 0.30; 4],
        drag_coeff_area: match desc.rig_class {
            RigClass::Campervan | RigClass::FourWdCaravan => 1.35,
            RigClass::FourWdRooftopTent => 1.15,
            _ => 0.82,
        },
        wheel_inertia: 1.5,
        track_turn_authority: 1.0,
        gravity_m_s2: 9.81,
    };

    let base_mount = WheelMount6Dof {
        local_anchor: [0.0, 0.0, 0.0],
        radius: wheel_r,
        width: 0.24,
        rest_length: rest_len,
        max_travel,
        spring_stiffness: k_spring,
        damping_coeff: c_damper,
        peak_friction: 1.08,
        longitudinal_stiffness: 12.0,
        lateral_stiffness: 10.5,
        steer_ratio: 0.0,
        drive_ratio: 0.0,
        brake_ratio: 1.0,
        side: WheelSide::Center,
        axle_group: 0,
        cast_mode: SuspensionCastMode::Ray,
    };

    // In `LandVehicle6Dof`, +Z is forward and +X is right.
    let mounts = [
        WheelMount6Dof {
            local_anchor: [-half_tw, 0.0, half_wb],
            steer_ratio: 1.0,
            drive_ratio: drive_front,
            side: WheelSide::Left,
            axle_group: 0,
            ..base_mount
        },
        WheelMount6Dof {
            local_anchor: [half_tw, 0.0, half_wb],
            steer_ratio: 1.0,
            drive_ratio: drive_front,
            side: WheelSide::Right,
            axle_group: 0,
            ..base_mount
        },
        WheelMount6Dof {
            local_anchor: [-half_tw, 0.0, -half_wb],
            steer_ratio: 0.0,
            drive_ratio: drive_rear,
            side: WheelSide::Left,
            axle_group: 1,
            ..base_mount
        },
        WheelMount6Dof {
            local_anchor: [half_tw, 0.0, -half_wb],
            steer_ratio: 0.0,
            drive_ratio: drive_rear,
            side: WheelSide::Right,
            axle_group: 1,
            ..base_mount
        },
    ];

    let spawn_y = (start_pos[1] as f32) + rest_len * 0.72;
    let mut veh = LandVehicle6Dof::from_wheels(
        cfg,
        &mounts,
        [start_pos[0] as f32, spawn_y, start_pos[2] as f32],
    );
    // Align `LandVehicle6Dof` (+Z forward) with world-host heading (-sin(yaw), -cos(yaw)).
    let etalon_yaw = (world_yaw_rad + std::f64::consts::PI) as f32;
    let (sy, cy) = (0.5 * etalon_yaw).sin_cos();
    veh.pose = Motor::from_quat_translation(
        [cy, 0.0, sy, 0.0],
        [start_pos[0] as f32, spawn_y, start_pos[2] as f32],
    )
    .unwrap_or(veh.pose);
    veh
}

/// Extracts world-host `(pos_xyz, yaw_rad, pitch_rad, roll_rad)` from `LandVehicle6Dof::pose`.
pub fn extract_world_pose_ypr(veh: &LandVehicle6Dof) -> ([f64; 3], f64, f64, f64) {
    let p = veh.position();
    let fwd = veh.pose.transform_vector([0.0, 0.0, 1.0]);
    let right = veh.pose.transform_vector([1.0, 0.0, 0.0]);
    let up = veh.pose.transform_vector([0.0, 1.0, 0.0]);
    // World-host forward = (-sin(yaw), -cos(yaw)) => yaw = atan2(-fwd.x, -fwd.z).
    let yaw = wrap_angle_pi((-fwd[0] as f64).atan2(-fwd[2] as f64));
    let pitch = (fwd[1] as f64).clamp(-0.98, 0.98).asin().clamp(-0.55, 0.55);
    let roll = (-(right[1] as f64)).atan2((up[1] as f64).max(0.1)).clamp(-0.45, 0.45);
    ([p[0] as f64, p[1] as f64, p[2] as f64], yaw, pitch, roll)
}

#[inline]
fn quat_mul_xyzw(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

/// Computes exact hierarchical child transforms for all 4 articulated wheels (`FL`, `FR`, `RL`, `RR`).
pub fn compute_wheel_child_transforms(veh: &LandVehicle6Dof) -> [WheelChildTransform; 4] {
    let (q_wxyz, _) = veh.pose.to_quat_translation();
    let chassis_q_xyzw = [
        q_wxyz[1] as f64,
        q_wxyz[2] as f64,
        q_wxyz[3] as f64,
        q_wxyz[0] as f64,
    ];
    let mut out = [WheelChildTransform {
        joint_name: "wheel_fl",
        local_offset_m: [0.0; 3],
        world_pos: [0.0; 3],
        world_quat_xyzw: [0.0, 0.0, 0.0, 1.0],
        spin_rad: 0.0,
        steer_rad: 0.0,
        suspension_travel_m: 0.0,
        in_contact: false,
        normal_force_n: 0.0,
    }; 4];

    for i in 0..4 {
        let mount = veh.wheels[i];
        let st = veh.wheel_states[i];
        let drop = (mount.rest_length - st.compression_m).clamp(0.0, mount.rest_length);
        let local_offset = [
            mount.local_anchor[0],
            mount.local_anchor[1] - drop,
            mount.local_anchor[2],
        ];
        let world_p = veh.pose.transform_point(local_offset);
        let (sy, cy) = (0.5 * (st.steer_angle_rad as f64)).sin_cos();
        let (sx, cx) = (0.5 * (st.spin_angle_rad as f64)).sin_cos();
        let q_steer = [0.0, sy, 0.0, cy];
        let q_spin = [sx, 0.0, 0.0, cx];
        let q_local = quat_mul_xyzw(q_steer, q_spin);
        let q_world = quat_mul_xyzw(chassis_q_xyzw, q_local);
        out[i] = WheelChildTransform {
            joint_name: WHEEL_JOINT_NAMES[i],
            local_offset_m: local_offset,
            world_pos: [world_p[0] as f64, world_p[1] as f64, world_p[2] as f64],
            world_quat_xyzw: q_world,
            spin_rad: st.spin_angle_rad,
            steer_rad: st.steer_angle_rad,
            suspension_travel_m: st.compression_m,
            in_contact: st.in_contact,
            normal_force_n: st.normal_force_n,
        };
    }
    out
}

/// Steps `LandVehicle6Dof` on a clamped 64 Hz fixed-timestep accumulator (`<= 4` substeps/frame)
/// probing terrain + static `QuadBvh64` geometry for suspension contact.
pub fn step_land_vehicle_64hz<G>(
    veh: &mut LandVehicle6Dof,
    accum: &mut FixedTimestepAccumulator,
    raw_dt_s: f64,
    input: VehicleInput6Dof,
    ground_surface_at: G,
) -> usize
where
    G: Fn(f64, f64) -> (f64, [f32; 3]),
{
    accum.max_substeps = VEHICLE_MAX_SUBSTEPS;
    let substeps = accum.advance(raw_dt_s.max(0.0));
    let dt_f32 = FIXED_DELTA_SECONDS as f32;
    for _ in 0..substeps {
        veh.step_with_probe(
            input,
            dt_f32,
            |origin, dir, _radius, max_dist, _mode| {
                let (gy, normal) = ground_surface_at(origin[0] as f64, origin[2] as f64);
                let dy = origin[1] - (gy as f32);
                let down_y = (-dir[1]).max(0.25);
                let toi = dy / down_y;
                if toi >= 0.0 && toi <= max_dist {
                    Some((toi, [origin[0], gy as f32, origin[2]], normal))
                } else if dy < 0.0 {
                    Some((0.0, [origin[0], gy as f32, origin[2]], normal))
                } else {
                    None
                }
            },
        );
    }
    substeps
}

/// Applies gentle, non-violent deflection when approaching solid obstacles or wildlife.
pub fn apply_gentle_deflection(veh: &mut LandVehicle6Dof, away_xz: [f32; 2], strength: f32) {
    let s = strength.clamp(0.0, 1.0);
    if s <= 1e-4 {
        return;
    }
    let len = (away_xz[0] * away_xz[0] + away_xz[1] * away_xz[1]).sqrt();
    if len < 1e-5 {
        return;
    }
    let nx = away_xz[0] / len;
    let nz = away_xz[1] / len;
    let vn = veh.linear_velocity[0] * nx + veh.linear_velocity[2] * nz;
    if vn < 0.0 {
        // Cancel inward impact component gently and retain tangential glide (non-violent).
        veh.linear_velocity[0] -= nx * vn * (1.0 + 0.15 * s);
        veh.linear_velocity[2] -= nz * vn * (1.0 + 0.15 * s);
    }
    let nudge = 0.65 * s;
    veh.linear_velocity[0] += nx * nudge;
    veh.linear_velocity[2] += nz * nudge;
}

/// Copies the stepped 64 Hz `LandVehicle6Dof`, `WheelChildTransform`, `ArticulatedTrailerState`,
/// and `drive-simulation.vibe` thermal telemetry onto `VehicleRig`.
#[allow(clippy::too_many_arguments)]
pub fn sync_vehicle_state_to_legacy_rig(
    veh: &LandVehicle6Dof,
    wheels: &[WheelChildTransform; 4],
    trailer: &super::towing_hitch::ArticulatedTrailerState,
    active: bool,
    coolant_c: f64,
    oil_c: f64,
    thermal_load: f64,
    thermal_warning: bool,
    rig: &mut webizen_kinematics::vehicle::VehicleRig,
    input: webizen_kinematics::vehicle::VehicleInput,
) {
    use webizen_kinematics::vehicle::Gear;
    let (pos, yaw, pitch, roll) = extract_world_pose_ypr(veh);
    let spd = veh.forward_speed() as f64;
    rig.x = pos[0];
    rig.y = pos[1];
    rig.z = pos[2];
    rig.vx = veh.linear_velocity[0] as f64;
    rig.vy = veh.linear_velocity[1] as f64;
    rig.vz = veh.linear_velocity[2] as f64;
    rig.yaw = yaw;
    rig.yaw_rate = veh.angular_velocity[1] as f64;
    rig.pitch_rad = pitch;
    rig.roll_rad = roll;
    rig.steer_rad = veh.steering_angle as f64;
    rig.speed_mps = spd;
    rig.brake_lights_on = input.brake > 0.08 || input.handbrake;
    rig.reverse_lights_on = spd < -0.15;
    rig.gear = if !active || (input.handbrake && spd.abs() < 0.1) {
        Gear::Park
    } else if spd < -0.15 {
        Gear::Reverse
    } else if spd.abs() < 0.08 && input.throttle < 0.02 {
        Gear::Neutral
    } else {
        match veh.current_gear {
            0 => Gear::Reverse,
            1 => Gear::Neutral,
            2 => Gear::D1,
            3 => Gear::D2,
            4 => Gear::D3,
            5 => Gear::D4,
            6 => Gear::D5,
            _ => Gear::D6,
        }
    };
    for i in 0..4 {
        rig.wheels.compression[i] = wheels[i].suspension_travel_m as f64;
        rig.wheels.normal_force_n[i] = wheels[i].normal_force_n as f64;
        rig.wheels.contact_y[i] = wheels[i].world_pos[1];
    }
    rig.wheels.steer_angle_fl = wheels[0].steer_rad as f64;
    rig.wheels.steer_angle_fr = wheels[1].steer_rad as f64;
    rig.wheels.wheel_spin_rad = wheels[0].spin_rad as f64;
    rig.trailer.x = trailer.x;
    rig.trailer.y = trailer.y;
    rig.trailer.z = trailer.z;
    rig.trailer.yaw = trailer.yaw_rad;
    rig.trailer.pitch_rad = trailer.pitch_rad;
    rig.trailer.roll_rad = trailer.roll_rad;
    rig.trailer.hitch_angle_rad = trailer.articulation_angle_rad;
    rig.trailer.speed_mps = trailer.speed_mps;
    rig.trailer.wheel_spin_rad = trailer.wheel_spin_rad;
    rig.trailer.hitch_attached = trailer.hitched;
    rig.thermal.coolant_temp_c = coolant_c;
    rig.thermal.oil_temp_c = oil_c;
    rig.thermal.thermal_load = thermal_load;
    rig.thermal.thermal_warning = thermal_warning;
}
