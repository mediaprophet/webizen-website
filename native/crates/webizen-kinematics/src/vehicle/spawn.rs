//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Vehicle rig spawning and waypoint teleportation.

use super::constants::{
    CAMPSITE_SPAWN_X, CAMPSITE_SPAWN_YAW_RAD, CAMPSITE_SPAWN_Z, GRAVITY_MPS2, JAYCO_DRAWBAR_LEN_M,
    JAYCO_WHEEL_RADIUS_M,
};
use super::corridor::{corridor_zone_at, forward_xz, surface_type_at, wrap_angle};
use super::descriptor::VehicleDescriptor;
use super::drivetrain::ThermalState;
use super::surface::{DriveCameraMode, Gear};
use super::suspension::{SuspensionConfig, WheelState};
use super::trailer_hitch::JaycoTrailer;
use super::VehicleRig;

impl VehicleRig {
    /// Spawn the gold VW Passat B7 Wagon at the Forest Campsite (`x = -22.0, z = 28.0`)
    /// facing east along the corridor on an explicit DEM/terrain sampler `ground_at`,
    /// with the 1980s Jayco Wind-Up Camper positioned directly behind the rear hitch ball.
    pub fn spawn_campsite_with_ground<F>(ground_at: F) -> Self
    where
        F: Fn(f64, f64) -> f64,
    {
        Self::spawn_at(
            CAMPSITE_SPAWN_X,
            CAMPSITE_SPAWN_Z,
            CAMPSITE_SPAWN_YAW_RAD,
            ground_at,
        )
    }

    /// Spawn at the Forest Campsite on a flat `0.0 m` reference datum when no DEM sampler is supplied.
    pub fn spawn_campsite() -> Self {
        Self::spawn_campsite_with_ground(|_, _| 0.0)
    }

    /// Spawn at an arbitrary `(x, z, yaw)` resting in static suspension equilibrium on `height_at`.
    pub fn spawn_at<F>(x: f64, z: f64, yaw: f64, height_at: F) -> Self
    where
        F: Fn(f64, f64) -> f64,
    {
        let desc = VehicleDescriptor::default_passat_b7_jayco();
        let susp = SuspensionConfig::default();
        let static_sag = (desc.tow_vehicle.kerb_mass_kg * GRAVITY_MPS2 * 0.25 / susp.k_spring)
            .clamp(0.0, susp.max_travel);
        let ride_height = susp.rest_length - static_sag;
        let ground_y = height_at(x, z);

        let hitch_z = desc.tow_vehicle.effective_hitch_offset_z_m();
        let drawbar_len = desc
            .trailer
            .as_ref()
            .map(|t| t.axle_offset_m)
            .unwrap_or(JAYCO_DRAWBAR_LEN_M);
        let (fx, fz) = forward_xz(yaw);
        let hx = x + fx * hitch_z;
        let hz = z + fz * hitch_z;
        let tx = hx - fx * drawbar_len;
        let tz = hz - fz * drawbar_len;
        let ty = height_at(tx, tz) + JAYCO_WHEEL_RADIUS_M;

        let surface = surface_type_at(x, z, ground_y);
        let zone = corridor_zone_at(x, z);
        let thermal = ThermalState::from_spec(&desc.thermal);
        let trailer_present = desc.trailer.is_some();

        let mut rig = Self {
            active: false,
            x,
            y: ground_y + ride_height,
            z,
            vx: 0.0,
            vy: 0.0,
            vz: 0.0,
            yaw: wrap_angle(yaw),
            yaw_rate: 0.0,
            pitch_rad: 0.0,
            pitch_rate: 0.0,
            roll_rad: 0.0,
            roll_rate: 0.0,
            steer_rad: 0.0,
            speed_mps: 0.0,
            gear: Gear::Park,
            surface,
            traction: surface.friction_mu(),
            slope_deg: 0.0,
            suspension: susp,
            wheels: WheelState {
                compression: [static_sag; 4],
                contact_y: [ground_y; 4],
                normal_force_n: [desc.tow_vehicle.kerb_mass_kg * GRAVITY_MPS2 * 0.25; 4],
                steer_angle_fl: 0.0,
                steer_angle_fr: 0.0,
                wheel_spin_rad: 0.0,
            },
            trailer: JaycoTrailer {
                x: tx,
                y: ty,
                z: tz,
                yaw: wrap_angle(yaw),
                yaw_rate: 0.0,
                pitch_rad: 0.0,
                roll_rad: 0.0,
                hitch_angle_rad: 0.0,
                speed_mps: 0.0,
                wheel_spin_rad: 0.0,
                hitch_attached: false,
            },
            camera_mode: DriveCameraMode::ChaseFollow,
            headlights_on: false,
            brake_lights_on: false,
            reverse_lights_on: false,
            corridor_zone: zone,
            last_collision: None,
            descriptor: desc,
            trailer_present,
            thermal,
            camp_deployed: false,
            last_drive_block_reason: None,
            horn_active: false,
            battery_pct: 88.0,
            water_pct: 85.0,
            active_tile_id: None,
            floating_origin_enu: [0.0, 0.0],
        };
        rig.update_trailer_terrain(&height_at);
        rig
    }

    /// Reposition the vehicle (and attached trailer) to a named waypoint / tour stop.
    pub fn teleport_to<F>(&mut self, x: f64, z: f64, yaw: f64, height_at: F)
    where
        F: Fn(f64, f64) -> f64,
    {
        let was_active = self.active;
        let was_hitched = self.trailer_present && self.trailer.hitch_attached;
        let cam_mode = self.camera_mode;
        let lights = self.headlights_on;
        let desc = self.descriptor.clone();
        let battery_pct = self.battery_pct;
        let water_pct = self.water_pct;
        let active_tile_id = self.active_tile_id.clone();
        let floating_origin_enu = self.floating_origin_enu;

        *self = Self::spawn_at(x, z, yaw, &height_at);
        self.apply_descriptor(&desc);
        self.active = was_active;
        self.camera_mode = cam_mode;
        self.headlights_on = lights;
        self.battery_pct = battery_pct;
        self.water_pct = water_pct;
        self.active_tile_id = active_tile_id;
        self.floating_origin_enu = floating_origin_enu;
        self.camp_deployed = false;
        self.last_drive_block_reason = None;
        if self.trailer_present {
            self.trailer.hitch_attached = was_hitched;
            if was_hitched {
                self.attach_trailer_now();
            }
            self.update_trailer_terrain(&height_at);
        }
    }
}
