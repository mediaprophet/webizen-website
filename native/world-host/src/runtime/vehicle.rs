//! Drivable Multi-Rig Peaceful Touring & Living Vehicle Physics.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Pure-Rust, deterministic, non-violent vehicle & articulated-trailer simulation supporting:
//! - Solo passenger cars (`solo-car`), car + camper-trailer (`car-camper-trailer`),
//!   self-contained campervans (`campervan`), 4WD + heavy caravan (`4wd-caravan`), and
//!   4WD + roof-top tent (`4wd-rooftop-tent`) driven from declarative `VehicleDescriptor` JSON.
//! - 4-wheel independent spring-damper suspension (`FL`, `FR`, `RL`, `RR`) sampling terrain
//!   `height_at(x, z)` independently for realistic heave, pitch (nose dive/squat), and roll.
//! - Slip-angle tyre friction across 5 ecological/road `SurfaceType` grip profiles,
//!   tow-load braking & climb thermal telemetry, Ackermann steering with speed-sensitive damping,
//!   6-speed automatic gearbox (`P / R / N / D1..D6`), steep-slope (`>28°`) traction loss clamp,
//!   and gentle non-violent obstacle deflection (`soft_deflect`) + upright recovery (`R`).
//! - Articulated camper-trailer / caravan ball-hitch coupling with reverse-steering articulation,
//!   jackknife warning (`|angle| > 55°`) & clamp, 2-wheel terrain-conforming pitch/roll,
//!   polite horn (`G`), and parked Camp Deploy / Pack (`K`).

#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::f64::consts::{FRAC_PI_2, PI};

// ---------------------------------------------------------------------------
// Multi-Rig & Open-World Contract Constants
// ---------------------------------------------------------------------------
pub const VEHICLE_DESCRIPTOR_SCHEMA: &str = "webizen.vehicle-descriptor/v1";
pub const JACKKNIFE_WARNING_DEG: f64 = 55.0;
pub const CAMP_DEPLOY_MAX_SPEED_KMH: f64 = 1.0;
pub const CAMP_DEPLOY_DRIVE_BLOCK_MSG: &str = "Pack up camp (K) before driving";

// ---------------------------------------------------------------------------
// VW Passat B7 Wagon Physical Constants
// ---------------------------------------------------------------------------
pub const PASSAT_WHEELBASE_M: f64 = 2.712;
pub const PASSAT_TRACK_WIDTH_M: f64 = 1.552;
pub const PASSAT_KERB_MASS_KG: f64 = 1_560.0;
pub const PASSAT_WHEEL_RADIUS_M: f64 = 0.318;
pub const PASSAT_MAX_STEER_RAD: f64 = 0.56;
pub const PASSAT_HITCH_OFFSET_Z_M: f64 = -2.35;
pub const PASSAT_COLLISION_RADIUS_M: f64 = 1.15;
pub const PASSAT_CG_HEIGHT_M: f64 = 0.54;
pub const PASSAT_AERO_CDA: f64 = 0.694; // Cd 0.31 * frontal area 2.24 m^2

// 4-Wheel Spring-Damper Suspension Defaults
pub const SUSPENSION_K_SPRING_NPM: f64 = 24_000.0;
pub const SUSPENSION_C_DAMPER_NSPM: f64 = 3_400.0;
pub const SUSPENSION_REST_LENGTH_M: f64 = 0.42;
pub const SUSPENSION_MAX_TRAVEL_M: f64 = 0.28;

// ---------------------------------------------------------------------------
// 1980s Jayco Wind-Up Camper Trailer Physical Constants
// ---------------------------------------------------------------------------
pub const JAYCO_DRAWBAR_LEN_M: f64 = 2.95;
pub const JAYCO_TRACK_WIDTH_M: f64 = 1.85;
pub const JAYCO_MASS_KG: f64 = 980.0;
pub const JAYCO_WHEEL_RADIUS_M: f64 = 0.295;
pub const JAYCO_MAX_JACKKNIFE_DEG: f64 = 72.0;
pub const JAYCO_HITCH_PROXIMITY_M: f64 = 8.0;

// Environment & Slope Constants
pub const GRAVITY_MPS2: f64 = 9.81;
pub const STEEP_SLOPE_CLAMP_DEG: f64 = 28.0;
pub const CATCHMENT_WATER_LEVEL_M: f64 = 0.88;

// Campsite Spawn (Gold VW Passat B7 facing east toward Road Corridor & Community Grounds)
pub const CAMPSITE_SPAWN_X: f64 = -22.0;
pub const CAMPSITE_SPAWN_Z: f64 = 28.0;
pub const CAMPSITE_SPAWN_YAW_RAD: f64 = -FRAC_PI_2; // forward_xz = [+1, 0] (+X east)

// ---------------------------------------------------------------------------
// Surface Grip, Gearbox, Camera & Corridor Zone Enums
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceType {
    BitumenRoad,
    GravelTrack,
    GrassClearing,
    AlluvialSilt,
    CreekBank,
    Water,
}

impl SurfaceType {
    /// Peak tyre-surface friction coefficient (mu).
    pub const fn friction_mu(self) -> f64 {
        match self {
            SurfaceType::BitumenRoad => 0.95,
            SurfaceType::GravelTrack => 0.72,
            SurfaceType::GrassClearing => 0.65,
            SurfaceType::AlluvialSilt => 0.52,
            SurfaceType::CreekBank => 0.40,
            SurfaceType::Water => 0.32,
        }
    }

    /// Rolling resistance coefficient (`C_rr`).
    pub const fn rolling_resistance(self) -> f64 {
        match self {
            SurfaceType::BitumenRoad => 0.014,
            SurfaceType::GravelTrack => 0.024,
            SurfaceType::GrassClearing => 0.032,
            SurfaceType::AlluvialSilt => 0.058,
            SurfaceType::CreekBank => 0.085,
            SurfaceType::Water => 0.180,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            SurfaceType::BitumenRoad => "BitumenRoad",
            SurfaceType::GravelTrack => "GravelTrack",
            SurfaceType::GrassClearing => "GrassClearing",
            SurfaceType::AlluvialSilt => "AlluvialSilt",
            SurfaceType::CreekBank => "CreekBank",
            SurfaceType::Water => "Water",
        }
    }

    /// Lowercase surface identifier matching `window.__webizenVehicleState` (`bridge-events.md`).
    pub const fn bridge_str(self) -> &'static str {
        match self {
            SurfaceType::BitumenRoad => "bitumen",
            SurfaceType::GravelTrack => "gravel",
            SurfaceType::GrassClearing => "grass",
            SurfaceType::AlluvialSilt => "silt",
            SurfaceType::CreekBank => "creek_bank",
            SurfaceType::Water => "water",
        }
    }

    /// Surface rolling roughness factor used for climb/tow thermal load modelling.
    pub const fn thermal_roughness(self) -> f64 {
        match self {
            SurfaceType::BitumenRoad => 0.04,
            SurfaceType::GravelTrack => 0.18,
            SurfaceType::GrassClearing => 0.24,
            SurfaceType::AlluvialSilt => 0.34,
            SurfaceType::CreekBank => 0.42,
            SurfaceType::Water => 0.38,
        }
    }

    /// Derive driving surface from live `PlenumWorld` 4-stratum geomechanics (`WP-41`):
    /// - `effective_shear_kpa >= 700.0` -> `BitumenRoad` (sealed bitumen / bridge deck)
    /// - `fluid_depth_m > 0.08` -> `Water` (shallow river ford)
    /// - `effective_shear_kpa >= 180.0` -> `GravelTrack` (compacted gravel road / terrace pad)
    /// - otherwise -> `GrassClearing` (woodland track / grass clearing).
    #[inline]
    pub fn from_plenum_geomechanics(effective_shear_kpa: f32, fluid_depth_m: f64) -> Self {
        if effective_shear_kpa.is_finite() && effective_shear_kpa >= 700.0 {
            Self::BitumenRoad
        } else if fluid_depth_m.is_finite() && fluid_depth_m > 0.08 {
            Self::Water
        } else if effective_shear_kpa.is_finite() && effective_shear_kpa >= 180.0 {
            Self::GravelTrack
        } else {
            Self::GrassClearing
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gear {
    Park,
    Reverse,
    Neutral,
    D1,
    D2,
    D3,
    D4,
    D5,
    D6,
}

impl Gear {
    pub const fn as_str(self) -> &'static str {
        match self {
            Gear::Park => "P",
            Gear::Reverse => "R",
            Gear::Neutral => "N",
            Gear::D1 => "D1",
            Gear::D2 => "D2",
            Gear::D3 => "D3",
            Gear::D4 => "D4",
            Gear::D5 => "D5",
            Gear::D6 => "D6",
        }
    }

    /// Approximate VW 6-speed DSG gear ratio.
    pub const fn ratio(self) -> f64 {
        match self {
            Gear::Park | Gear::Neutral => 0.0,
            Gear::Reverse => 3.15,
            Gear::D1 => 3.46,
            Gear::D2 => 2.05,
            Gear::D3 => 1.30,
            Gear::D4 => 0.90,
            Gear::D5 => 0.71,
            Gear::D6 => 0.58,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DriveCameraMode {
    ChaseFollow,
    WideTowChase,
    BonnetHood,
    CockpitDriver,
}

impl DriveCameraMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            DriveCameraMode::ChaseFollow => "ChaseFollow",
            DriveCameraMode::WideTowChase => "WideTowChase",
            DriveCameraMode::BonnetHood => "BonnetHood",
            DriveCameraMode::CockpitDriver => "CockpitDriver",
        }
    }

    /// Clean human-readable HUD label for drive camera mode.
    pub const fn display_label(self) -> &'static str {
        match self {
            DriveCameraMode::ChaseFollow => "Chase",
            DriveCameraMode::WideTowChase => "Wide Tow",
            DriveCameraMode::BonnetHood => "Bonnet",
            DriveCameraMode::CockpitDriver => "Cockpit",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            DriveCameraMode::ChaseFollow => DriveCameraMode::WideTowChase,
            DriveCameraMode::WideTowChase => DriveCameraMode::BonnetHood,
            DriveCameraMode::BonnetHood => DriveCameraMode::CockpitDriver,
            DriveCameraMode::CockpitDriver => DriveCameraMode::ChaseFollow,
        }
    }

    /// Parse UI / bridge camera mode string (`webizen:drive-camera-toggle`).
    pub fn parse_lossy(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "chase" | "chasefollow" | "chase-follow" => Some(DriveCameraMode::ChaseFollow),
            "wide" | "widetow" | "wide tow" | "widetowchase" | "wide-tow" | "wide-tow-chase" => {
                Some(DriveCameraMode::WideTowChase)
            }
            "bonnet" | "hood" | "bonnethood" | "bonnet-hood" => Some(DriveCameraMode::BonnetHood),
            "cockpit" | "driver" | "cockpitdriver" | "cockpit-driver" => {
                Some(DriveCameraMode::CockpitDriver)
            }
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Declarative Multi-Rig Descriptor Schema (`vehicle-descriptor.schema.json`)
// ---------------------------------------------------------------------------

fn default_true() -> bool {
    true
}

fn default_auto_recenter_s() -> f64 {
    2.2
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RigClass {
    SoloCar,
    CarCamperTrailer,
    Campervan,
    #[serde(rename = "4wd-caravan")]
    FourWdCaravan,
    #[serde(rename = "4wd-rooftop-tent")]
    FourWdRooftopTent,
}

impl RigClass {
    pub const fn as_str(self) -> &'static str {
        match self {
            RigClass::SoloCar => "solo-car",
            RigClass::CarCamperTrailer => "car-camper-trailer",
            RigClass::Campervan => "campervan",
            RigClass::FourWdCaravan => "4wd-caravan",
            RigClass::FourWdRooftopTent => "4wd-rooftop-tent",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Drivetrain {
    Fwd,
    Rwd,
    Awd,
    #[serde(rename = "4wd")]
    FourWd,
}

impl Drivetrain {
    /// Modest off-bitumen traction multiplier for AWD/4WD rigs (strictly capped by physics).
    pub const fn loose_surface_grip_scale(self, surface: SurfaceType) -> f64 {
        match (self, surface) {
            (Drivetrain::FourWd, SurfaceType::GravelTrack) => 1.12,
            (Drivetrain::FourWd, SurfaceType::GrassClearing) => 1.15,
            (Drivetrain::FourWd, SurfaceType::AlluvialSilt) => 1.22,
            (Drivetrain::FourWd, SurfaceType::CreekBank) => 1.25,
            (Drivetrain::Awd, SurfaceType::GravelTrack) => 1.08,
            (Drivetrain::Awd, SurfaceType::GrassClearing) => 1.10,
            (Drivetrain::Awd, SurfaceType::AlluvialSilt) => 1.12,
            (Drivetrain::Awd, SurfaceType::CreekBank) => 1.14,
            _ => 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TrailerKind {
    CamperTrailer,
    CaravanSingleAxle,
    CaravanTandem,
    UtilityTrailer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DeployFeature {
    PopTop,
    Awning,
    StabiliserLegs,
    PortableSolar,
    StarlinkDish,
    Annex,
    RooftopTent,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TowVehicleSpec {
    #[serde(default)]
    pub asset_10d_url: Option<String>,
    #[serde(default)]
    pub asset_sha256: Option<String>,
    pub length_m: f64,
    pub width_m: f64,
    pub height_m: f64,
    pub wheelbase_m: f64,
    pub wheel_radius_m: f64,
    pub kerb_mass_kg: f64,
    pub gvm_kg: f64,
    pub gcm_kg: f64,
    pub max_braked_tow_kg: f64,
    pub max_towball_kg: f64,
    pub top_speed_kmh: f64,
    pub accel_mps2: f64,
    pub brake_mps2: f64,
    pub max_steer_deg: f64,
    pub drivetrain: Drivetrain,
    #[serde(default)]
    pub hitch_offset_z_m: Option<f64>,
}

impl TowVehicleSpec {
    pub fn effective_hitch_offset_z_m(&self) -> f64 {
        self.hitch_offset_z_m
            .unwrap_or_else(|| -(self.length_m * 0.49))
    }

    pub fn effective_track_width_m(&self) -> f64 {
        (self.width_m - 0.268).clamp(1.30, 2.25)
    }

    pub fn effective_max_steer_rad(&self) -> f64 {
        self.max_steer_deg.to_radians().clamp(0.30, 0.80)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrailerSpec {
    pub id: String,
    pub title: String,
    pub kind: TrailerKind,
    #[serde(default)]
    pub asset_10d_url: Option<String>,
    #[serde(default)]
    pub asset_sha256: Option<String>,
    pub length_m: f64,
    pub width_m: f64,
    pub height_m: f64,
    pub axle_offset_m: f64,
    pub atm_kg: f64,
    pub towball_kg: f64,
    pub max_articulation_deg: f64,
    pub occludes_rear_mirror: bool,
    #[serde(default = "default_true")]
    pub hitchable_default: bool,
}

impl TrailerSpec {
    pub fn effective_track_width_m(&self) -> f64 {
        (self.width_m - 0.23).clamp(1.20, 2.35)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraSpec {
    pub chase_distance_m: f64,
    pub chase_height_m: f64,
    pub wide_tow_distance_m: f64,
    pub wide_tow_height_m: f64,
    pub fov_min_deg: f64,
    pub fov_max_deg: f64,
    #[serde(default = "default_auto_recenter_s")]
    pub auto_recenter_s: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThermalSpec {
    pub normal_coolant_c: f64,
    pub warn_coolant_c: f64,
    pub normal_oil_c: f64,
    pub warn_oil_c: f64,
    pub grade_load_factor: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LivingFitoutSpec {
    pub berths: u8,
    pub supports_camp_deploy: bool,
    #[serde(default)]
    pub deploy_features: Vec<DeployFeature>,
    pub solar_watts: f64,
    pub battery_kwh: f64,
    pub water_litres: f64,
    pub self_contained: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EconomicsAudSpec {
    pub purchase_estimate_aud: f64,
    pub fitout_estimate_aud: f64,
    pub weekly_fuel_maint_aud: f64,
    #[serde(default)]
    pub fuel_l_per_100km_solo: Option<f64>,
    #[serde(default)]
    pub fuel_l_per_100km_towing: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VehicleDescriptor {
    pub schema: String,
    pub id: String,
    pub title: String,
    pub rig_class: RigClass,
    #[serde(default)]
    pub description: Option<String>,
    pub tow_vehicle: TowVehicleSpec,
    #[serde(default)]
    pub trailer: Option<TrailerSpec>,
    pub camera: CameraSpec,
    pub thermal: ThermalSpec,
    pub living_fitout: LivingFitoutSpec,
    pub economics_aud: EconomicsAudSpec,
}

impl VehicleDescriptor {
    /// Parse and validate a `webizen.vehicle-descriptor/v1` JSON document.
    pub fn parse_json(raw: &str) -> Result<Self, String> {
        let desc: Self =
            serde_json::from_str(raw).map_err(|e| format!("Invalid vehicle descriptor JSON: {e}"))?;
        desc.validate()?;
        Ok(desc)
    }

    /// Structural and physical sanity checks mirroring `vehicle-descriptor.schema.json`.
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != VEHICLE_DESCRIPTOR_SCHEMA {
            return Err(format!(
                "Unsupported vehicle descriptor schema '{}', expected '{}'",
                self.schema, VEHICLE_DESCRIPTOR_SCHEMA
            ));
        }
        if self.id.len() < 2 || self.id.len() > 49 {
            return Err(format!("Invalid vehicle id length: '{}'", self.id));
        }
        if !self
            .id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            || self.id.starts_with('-')
        {
            return Err(format!("Invalid vehicle id characters: '{}'", self.id));
        }
        if self.title.trim().is_empty() {
            return Err("Vehicle title must not be empty".into());
        }
        if !(2.5..=10.0).contains(&self.tow_vehicle.length_m)
            || !(1.8..=6.0).contains(&self.tow_vehicle.wheelbase_m)
            || !(700.0..=5500.0).contains(&self.tow_vehicle.kerb_mass_kg)
            || !(40.0..=140.0).contains(&self.tow_vehicle.top_speed_kmh)
            || !(0.8..=6.0).contains(&self.tow_vehicle.accel_mps2)
            || !(2.5..=14.0).contains(&self.tow_vehicle.brake_mps2)
        {
            return Err(format!("Tow vehicle physical parameters out of bounds for '{}'", self.id));
        }
        if self.camera.fov_max_deg < self.camera.fov_min_deg {
            return Err("camera.fov_max_deg must be >= camera.fov_min_deg".into());
        }
        if self.camera.wide_tow_distance_m < self.camera.chase_distance_m {
            return Err("camera.wide_tow_distance_m must be >= camera.chase_distance_m".into());
        }
        if self.thermal.warn_coolant_c <= self.thermal.normal_coolant_c
            || self.thermal.warn_oil_c <= self.thermal.normal_oil_c
        {
            return Err("thermal warning thresholds must exceed normal operating temps".into());
        }
        if let Some(tr) = &self.trailer {
            if !(1.2..=6.5).contains(&tr.axle_offset_m)
                || !(350.0..=3800.0).contains(&tr.atm_kg)
                || !(45.0..=82.0).contains(&tr.max_articulation_deg)
            {
                return Err(format!("Trailer physical parameters out of bounds for '{}'", tr.id));
            }
        }
        Ok(())
    }

    /// Built-in default descriptor for the gold VW Passat B7 + 1980s Jayco Swan camper-trailer.
    pub fn default_passat_b7_jayco() -> Self {
        Self {
            schema: VEHICLE_DESCRIPTOR_SCHEMA.to_string(),
            id: "passat-b7-jayco".to_string(),
            title: "VW Passat B7 + 1980s Jayco Swan Camper-Trailer".to_string(),
            rig_class: RigClass::CarCamperTrailer,
            description: Some(
                "Gold VW Passat B7 Wagon paired with an articulated 1980s Jayco Swan wind-up camper-trailer."
                    .to_string(),
            ),
            tow_vehicle: TowVehicleSpec {
                asset_10d_url: None,
                asset_sha256: None,
                length_m: 4.77,
                width_m: 1.82,
                height_m: 1.52,
                wheelbase_m: PASSAT_WHEELBASE_M,
                wheel_radius_m: PASSAT_WHEEL_RADIUS_M,
                kerb_mass_kg: PASSAT_KERB_MASS_KG,
                gvm_kg: 2150.0,
                gcm_kg: 3950.0,
                max_braked_tow_kg: 1800.0,
                max_towball_kg: 90.0,
                top_speed_kmh: 135.0,
                accel_mps2: 3.4,
                brake_mps2: 8.5,
                max_steer_deg: PASSAT_MAX_STEER_RAD.to_degrees(),
                drivetrain: Drivetrain::Fwd,
                hitch_offset_z_m: Some(PASSAT_HITCH_OFFSET_Z_M),
            },
            trailer: Some(TrailerSpec {
                id: "jayco-swan-1986".to_string(),
                title: "1980s Jayco Swan Wind-Up Camper".to_string(),
                kind: TrailerKind::CamperTrailer,
                asset_10d_url: None,
                asset_sha256: None,
                length_m: 4.35,
                width_m: 2.08,
                height_m: 1.62,
                axle_offset_m: JAYCO_DRAWBAR_LEN_M,
                atm_kg: JAYCO_MASS_KG,
                towball_kg: 82.0,
                max_articulation_deg: JAYCO_MAX_JACKKNIFE_DEG,
                occludes_rear_mirror: false,
                hitchable_default: true,
            }),
            camera: CameraSpec {
                chase_distance_m: 7.8,
                chase_height_m: 2.6,
                wide_tow_distance_m: 13.8,
                wide_tow_height_m: 4.2,
                fov_min_deg: 54.0,
                fov_max_deg: 67.0,
                auto_recenter_s: 2.2,
            },
            thermal: ThermalSpec {
                normal_coolant_c: 89.0,
                warn_coolant_c: 104.0,
                normal_oil_c: 94.0,
                warn_oil_c: 126.0,
                grade_load_factor: 1.05,
            },
            living_fitout: LivingFitoutSpec {
                berths: 4,
                supports_camp_deploy: true,
                deploy_features: vec![
                    DeployFeature::PopTop,
                    DeployFeature::Awning,
                    DeployFeature::StabiliserLegs,
                    DeployFeature::PortableSolar,
                    DeployFeature::StarlinkDish,
                    DeployFeature::Annex,
                ],
                solar_watts: 360.0,
                battery_kwh: 2.56,
                water_litres: 82.0,
                self_contained: false,
            },
            economics_aud: EconomicsAudSpec {
                purchase_estimate_aud: 19500.0,
                fitout_estimate_aud: 4200.0,
                weekly_fuel_maint_aud: 185.0,
                fuel_l_per_100km_solo: Some(6.2),
                fuel_l_per_100km_towing: Some(9.8),
            },
        }
    }
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CorridorZone {
    ForestCampsite,
    RoadCorridor,
    TownOutskirtsCommunityGrounds,
}

impl CorridorZone {
    pub const fn as_str(self) -> &'static str {
        match self {
            CorridorZone::ForestCampsite => "ForestCampsite",
            CorridorZone::RoadCorridor => "RoadCorridor",
            CorridorZone::TownOutskirtsCommunityGrounds => "TownOutskirtsCommunityGrounds",
        }
    }
}

// ---------------------------------------------------------------------------
// Input, Config, Obstacle, Wheel, Trailer & Telemetry Structs
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default)]
pub struct VehicleInput {
    /// Accelerator pedal `[0.0, 1.0]`.
    pub throttle: f64,
    /// Brake / reverse pedal `[0.0, 1.0]`.
    pub brake: f64,
    /// Steering input `[-1.0, +1.0]` (`-1.0` = left, `+1.0` = right).
    pub steer: f64,
    /// Parking / handbrake (`Space`).
    pub handbrake: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct CircleObstacle {
    pub x: f64,
    pub z: f64,
    pub radius: f64,
    pub label: &'static str,
}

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

/// 1980s Jayco Wind-Up Camper Trailer kinematic & terrain-conforming state.
#[derive(Clone, Copy, Debug)]
pub struct JaycoTrailer {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub yaw_rate: f64,
    pub pitch_rad: f64,
    pub roll_rad: f64,
    /// Signed articulation angle `wrap(trailer.yaw - car.yaw)` clamped to `±72°`.
    pub hitch_angle_rad: f64,
    pub speed_mps: f64,
    pub wheel_spin_rad: f64,
    pub hitch_attached: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct DriveCameraPose {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub target: [f32; 3],
}

#[derive(Clone, Debug)]
pub struct VehicleTelemetry {
    pub active: bool,
    pub speed_kmh: f64,
    pub gear: &'static str,
    pub pitch_deg: f64,
    pub roll_deg: f64,
    pub steer_deg: f64,
    pub surface: &'static str,
    pub traction: f64,
    pub hitch_attached: bool,
    pub trailer_yaw_deg: f64,
    pub headlights: bool,
    pub brake_lights: bool,
    pub reverse_lights: bool,
    pub camera_mode: &'static str,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub corridor_zone: &'static str,
}

// ---------------------------------------------------------------------------
// Deterministic Corridor Geometry, Terrain & Obstacles
// ---------------------------------------------------------------------------

#[inline]
fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
pub fn wrap_angle(mut a: f64) -> f64 {
    while a > PI {
        a -= 2.0 * PI;
    }
    while a < -PI {
        a += 2.0 * PI;
    }
    a
}

/// Forward XZ unit vector matching `world-host` orbit camera convention (`[-sin(yaw), -cos(yaw)]`).
#[inline]
pub fn forward_xz(yaw: f64) -> (f64, f64) {
    (-yaw.sin(), -yaw.cos())
}

/// Right XZ unit vector matching `world-host` orbit camera convention (`[cos(yaw), -sin(yaw)]`).
#[inline]
pub fn right_xz(yaw: f64) -> (f64, f64) {
    (yaw.cos(), -yaw.sin())
}

/// Canonical Community Grounds terrace & gravel oval anchor matching `plenum_world.rs` (`WP-41`).
pub const CG_TERRACE_ANCHOR_XZ: [f64; 2] = [52.0, 148.0];

/// Paddy's River Road centreline `x(z)` from `(38.0, -260.0)` to `(52.0, 260.0)` matching `plenum_world.rs`.
#[inline]
pub fn paddys_river_road_x(z: f64) -> f64 {
    let t = ((z + 260.0) / 520.0).clamp(0.0, 1.0);
    38.0 + (52.0 - 38.0) * t
}

/// Smooth road/track centreline `z(x)` connecting Forest Campsite `(-22, 28)` ->
/// Paddy's River Road junction `(40, 72)` -> Community Grounds & Cotter Road `(52, 148)`.
pub fn corridor_road_centreline_z(x: f64) -> f64 {
    if x < 38.0 {
        let t = smoothstep(-22.0, 38.0, x);
        28.0 + (72.0 - 28.0) * t
    } else if x <= 52.0 {
        let t = smoothstep(38.0, 52.0, x);
        72.0 + (CG_TERRACE_ANCHOR_XZ[1] - 72.0) * t
    } else {
        CG_TERRACE_ANCHOR_XZ[1]
    }
}

/// Classify corridor zone along the Forest Campsite `(-22, 28)` -> Paddy's/Cotter Road Corridor ->
/// Community Grounds `CG_TERRACE_ANCHOR (52.0, 148.0)` transect (`WP-41`).
pub fn corridor_zone_at(x: f64, z: f64) -> CorridorZone {
    let d_cg = ((x - CG_TERRACE_ANCHOR_XZ[0]).powi(2) + (z - CG_TERRACE_ANCHOR_XZ[1]).powi(2)).sqrt();
    if d_cg <= 38.0 {
        CorridorZone::TownOutskirtsCommunityGrounds
    } else if (z - CG_TERRACE_ANCHOR_XZ[1]).abs() <= 14.0
        || ((x - paddys_river_road_x(z)).abs() <= 14.0 && z >= 40.0)
        || x >= 32.0
    {
        CorridorZone::RoadCorridor
    } else {
        CorridorZone::ForestCampsite
    }
}

/// Deterministic river centreline `x(z)` matching `locomotion::catchment_river_x`.
pub fn corridor_river_x(z: f64) -> f64 {
    let oz = smoothstep(65.0, 125.0, z.abs());
    (z * 0.044).sin() * 10.0
        + (z * 0.095).sin() * 3.0
        + oz * ((z * 0.0175).sin() * 26.0 + (z * 0.0085 + 0.7).sin() * 14.0)
}

/// Deterministic corridor heightfield covering Forest Campsite `(-22, 28)` through
/// Paddy's River / Cotter Road into Community Grounds `(52.0, 148.0)`.
pub fn corridor_height_at(x: f64, z: f64) -> f64 {
    let rx = corridor_river_x(z);
    let d_river = (x - rx).abs();
    // Bridge deck over Cotter River at z ≈ 148 stays level without dipping into the channel.
    let bridge_clear = smoothstep(12.0, 22.0, (z - CG_TERRACE_ANCHOR_XZ[1]).abs());
    let creek_dip = -(-((d_river / 7.0).powi(2))).exp() * 1.45 * bridge_clear;
    let natural = 2.6
        + 0.45 * (x * 0.025 + z * 0.02).sin()
        + 0.22 * (x * 0.065 - z * 0.04).cos()
        + 0.08 * (x * 0.14 + z * 0.11).sin()
        + creek_dip * (1.0 - smoothstep(26.0, 42.0, x));

    // Flatten campsite clearing around (-22, 28).
    let d_camp = ((x + 22.0).powi(2) + (z - 28.0).powi(2)).sqrt();
    let camp_blend = smoothstep(8.0, 18.0, d_camp);
    let camp_level = 2.85;
    let h_camp = camp_level + (natural - camp_level) * camp_blend;

    // Grade Paddy's River Road (x ≈ 38..52) and Cotter Road (z ≈ 148) smoothly to ~2.25 m.
    let d_cotter_rd = (z - CG_TERRACE_ANCHOR_XZ[1]).abs();
    let d_paddys_rd = (x - paddys_river_road_x(z)).abs();
    let d_access = (z - corridor_road_centreline_z(x)).abs();
    let d_road = d_cotter_rd.min(d_paddys_rd).min(d_access);
    let road_grade = 2.85 - 0.60 * smoothstep(28.0, 148.0, z.max(28.0));
    let road_mask = 1.0 - smoothstep(4.5, 11.0, d_road);

    // Flatten Community Grounds terrace & oval around CG_TERRACE_ANCHOR (52.0, 148.0).
    let d_oval =
        ((x - CG_TERRACE_ANCHOR_XZ[0]).powi(2) + (z - CG_TERRACE_ANCHOR_XZ[1]).powi(2)).sqrt();
    let oval_mask = 1.0 - smoothstep(24.0, 34.0, d_oval);

    let h_road = h_camp + (road_grade - h_camp) * road_mask;
    h_road + (2.25 - h_road) * oval_mask
}

/// Classify driving surface type at `(x, z)` given ground elevation `ground_y` (`WP-41`).
pub fn surface_type_at(x: f64, z: f64, ground_y: f64) -> SurfaceType {
    let d_cg =
        ((x - CG_TERRACE_ANCHOR_XZ[0]).powi(2) + (z - CG_TERRACE_ANCHOR_XZ[1]).powi(2)).sqrt();

    // Community Grounds gravel oval loop & terrace pad around CG_TERRACE_ANCHOR (52.0, 148.0)
    if d_cg <= 8.5 || (15.5..=28.5).contains(&d_cg) {
        return SurfaceType::GravelTrack;
    }

    // Sealed Cotter Road corridor (z ≈ 148, half_width 4.5 m + shoulder)
    if (-280.0..=280.0).contains(&x) && (z - CG_TERRACE_ANCHOR_XZ[1]).abs() <= 5.2 {
        return SurfaceType::BitumenRoad;
    }

    // Sealed Paddy's River Road corridor (x ≈ 38..52, half_width 4.0 m + shoulder)
    if (-260.0..=260.0).contains(&z) && (x - paddys_river_road_x(z)).abs() <= 4.8 {
        return SurfaceType::BitumenRoad;
    }

    // Inner lawn ring of Community Grounds oval
    if d_cg < 15.5 {
        return SurfaceType::GrassClearing;
    }

    // Forest bush access track from campsite (-22, 28) to Paddy's River Road (38, 72)
    if (-18.0..=44.0).contains(&x) && (z - corridor_road_centreline_z(x)).abs() <= 4.5 {
        return SurfaceType::GravelTrack;
    }

    // Campsite clearing grass (-22, 28) and Cotter Camp terrace pad (28, 18)
    let d_camp = ((x + 22.0).powi(2) + (z - 28.0).powi(2)).sqrt();
    if d_camp <= 16.0 {
        return SurfaceType::GrassClearing;
    }
    if (x - 28.0).abs() <= 12.0 && (z - 18.0).abs() <= 16.0 {
        return SurfaceType::GravelTrack;
    }

    // Creek bank & alluvial silt near the catchment river channel (outside Cotter Bridge deck)
    let d_river = (x - corridor_river_x(z)).abs();
    if x < 34.0 && (z - CG_TERRACE_ANCHOR_XZ[1]).abs() > 8.5 {
        if ground_y <= 0.65 || d_river <= 6.5 {
            return SurfaceType::CreekBank;
        }
        if ground_y <= 1.75 || d_river <= 14.0 {
            return SurfaceType::AlluvialSilt;
        }
    }

    SurfaceType::GrassClearing
}

/// Default circular obstacles along the Forest Campsite, Paddy's/Cotter Road verges,
/// and Community Grounds `(52.0, 148.0)` perimeter (kept clear of carriageways and pads).
pub fn default_corridor_obstacles() -> Vec<CircleObstacle> {
    vec![
        // Campsite geodesic dome & firepit boulder
        CircleObstacle { x: -24.0, z: 37.5, radius: 3.4, label: "campsite-dome" },
        CircleObstacle { x: -15.5, z: 34.0, radius: 1.4, label: "campsite-firepit" },
        // Old-growth Eucalyptus viminalis trunks flanking the forest clearing & access track
        CircleObstacle { x: -32.0, z: 20.0, radius: 1.2, label: "tree-eucalyptus-1" },
        CircleObstacle { x: -10.0, z: 18.0, radius: 1.1, label: "tree-eucalyptus-2" },
        CircleObstacle { x: 18.0, z: 24.0, radius: 1.2, label: "tree-eucalyptus-3" },
        CircleObstacle { x: 24.0, z: 58.0, radius: 1.1, label: "tree-eucalyptus-4" },
        CircleObstacle { x: 60.0, z: 82.0, radius: 1.2, label: "tree-eucalyptus-5" },
        // Paddy's River & Cotter Road verge gums (clear of x ≈ 38..52 and z ≈ 148 carriageways)
        CircleObstacle { x: 30.0, z: 108.0, radius: 1.2, label: "tree-corridor-west" },
        CircleObstacle { x: -18.0, z: 136.0, radius: 1.2, label: "tree-corridor-cotter-s" },
        CircleObstacle { x: 18.0, z: 160.0, radius: 1.1, label: "tree-corridor-cotter-n" },
        // Community Grounds (52.0, 148.0) shelter pavilion & perimeter posts (outside oval loop & roads)
        CircleObstacle { x: 32.0, z: 168.0, radius: 3.2, label: "community-shelter-pad" },
        CircleObstacle { x: 52.0, z: 180.0, radius: 1.8, label: "community-fence-north" },
        CircleObstacle { x: 68.0, z: 118.0, radius: 1.8, label: "community-fence-south" },
        CircleObstacle { x: 83.0, z: 162.0, radius: 2.0, label: "community-fence-east" },
        // Riparian creek weathered Canberra granite boulder outcrops (clear of creek ford at z ≈ 18..28)
        CircleObstacle { x: -11.4, z: -48.0, radius: 1.8, label: "river-granite-boulder-n2" },
        CircleObstacle { x: -10.8, z: -26.0, radius: 1.6, label: "river-granite-boulder-n1" },
        CircleObstacle { x: -4.8, z: -8.5, radius: 1.5, label: "river-granite-boulder-mid" },
        CircleObstacle { x: 8.6, z: 46.0, radius: 1.7, label: "river-granite-boulder-s1" },
        CircleObstacle { x: -1.4, z: 74.0, radius: 1.8, label: "river-granite-boulder-s2" },
        CircleObstacle { x: -12.6, z: 98.0, radius: 1.9, label: "river-granite-boulder-s3" },
    ]
}

// ---------------------------------------------------------------------------
// Ackermann Steering & VehicleRig Implementation
// ---------------------------------------------------------------------------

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

/// Complete multi-rig touring/living vehicle + optional articulated trailer physics rig.
#[derive(Clone, Debug)]
pub struct VehicleRig {
    pub active: bool,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    pub yaw: f64,
    pub yaw_rate: f64,
    pub pitch_rad: f64,
    pub pitch_rate: f64,
    pub roll_rad: f64,
    pub roll_rate: f64,
    pub steer_rad: f64,
    /// Signed longitudinal velocity along vehicle forward axis (m/s).
    pub speed_mps: f64,
    pub gear: Gear,
    pub surface: SurfaceType,
    /// Current effective tyre traction `[0.0, 1.0]`.
    pub traction: f64,
    /// Uphill terrain pitch angle in degrees (`>0` = climbing uphill).
    pub slope_deg: f64,
    pub suspension: SuspensionConfig,
    pub wheels: WheelState,
    pub trailer: JaycoTrailer,
    pub camera_mode: DriveCameraMode,
    pub headlights_on: bool,
    pub brake_lights_on: bool,
    pub reverse_lights_on: bool,
    pub corridor_zone: CorridorZone,
    pub last_collision: Option<&'static str>,
    /// Active declarative rig specification (`vehicle-descriptor.schema.json`).
    pub descriptor: VehicleDescriptor,
    /// Whether this rig includes a hitchable trailer/caravan.
    pub trailer_present: bool,
    /// Live engine coolant & oil thermal telemetry.
    pub thermal: ThermalState,
    /// Camp deployed state (`K` key — awning, pop-top, stabilisers, portable solar).
    pub camp_deployed: bool,
    /// Friendly non-violent status message when throttle is softly blocked (e.g. camp deployed).
    pub last_drive_block_reason: Option<&'static str>,
    /// Polite horn active state (`G` key).
    pub horn_active: bool,
    /// House / starter battery charge percentage `[0.0, 100.0]`.
    pub battery_pct: f64,
    /// Fresh water tank percentage `[0.0, 100.0]`.
    pub water_pct: f64,
    /// Currently occupied open-world tile ID (for `telemetry_snapshot`).
    pub active_tile_id: Option<String>,
    /// Current ENU floating origin `[east_m, north_m]` (for `telemetry_snapshot`).
    pub floating_origin_enu: [f64; 2],
}

impl VehicleRig {
    /// Spawn the gold VW Passat B7 Wagon at the Forest Campsite (`x = -22.0, z = 28.0`)
    /// facing east along the corridor, with the 1980s Jayco Wind-Up Camper positioned
    /// directly behind the rear hitch ball ready to hitch and drive.
    pub fn spawn_campsite() -> Self {
        // Visual camp soil is the spatial field catchment (~4.49 m), not the
        // 2.85 m corridor pad. Wheels use the same datum as walkers and the taxi.
        Self::spawn_at(
            CAMPSITE_SPAWN_X,
            CAMPSITE_SPAWN_Z,
            CAMPSITE_SPAWN_YAW_RAD,
            super::locomotion::catchment_height_at,
        )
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

    #[inline]
    fn active_drawbar_len_m(&self) -> f64 {
        self.descriptor
            .trailer
            .as_ref()
            .map(|t| t.axle_offset_m)
            .unwrap_or(JAYCO_DRAWBAR_LEN_M)
    }

    #[inline]
    fn active_trailer_track_width_m(&self) -> f64 {
        self.descriptor
            .trailer
            .as_ref()
            .map(|t| t.effective_track_width_m())
            .unwrap_or(JAYCO_TRACK_WIDTH_M)
    }

    #[inline]
    fn active_max_jackknife_deg(&self) -> f64 {
        self.descriptor
            .trailer
            .as_ref()
            .map(|t| t.max_articulation_deg)
            .unwrap_or(JAYCO_MAX_JACKKNIFE_DEG)
    }

    /// Rear bumper ball-hitch world position `(hx, hz)`.
    pub fn hitch_ball_world_xz(&self) -> (f64, f64) {
        let (fx, fz) = forward_xz(self.yaw);
        let hitch_z = self.descriptor.tow_vehicle.effective_hitch_offset_z_m();
        (self.x + fx * hitch_z, self.z + fz * hitch_z)
    }

    /// Distance in metres between the rear hitch ball and the trailer drawbar tongue tip.
    pub fn hitch_distance_m(&self) -> f64 {
        let (hx, hz) = self.hitch_ball_world_xz();
        let (tfx, tfz) = forward_xz(self.trailer.yaw);
        let drawbar = self.active_drawbar_len_m();
        let tongue_x = self.trailer.x + tfx * drawbar;
        let tongue_z = self.trailer.z + tfz * drawbar;
        ((hx - tongue_x).powi(2) + (hz - tongue_z).powi(2)).sqrt()
    }

    /// Toggle camper-trailer / caravan hitch attachment. Attaches cleanly if the rig has a
    /// trailer and the tongue is within `JAYCO_HITCH_PROXIMITY_M` (8 m) of the rear ball hitch.
    pub fn toggle_hitch(&mut self) -> bool {
        if !self.trailer_present {
            self.trailer.hitch_attached = false;
            return false;
        }
        if self.trailer.hitch_attached {
            self.trailer.hitch_attached = false;
            self.trailer.yaw_rate = 0.0;
            false
        } else if self.hitch_distance_m() <= JAYCO_HITCH_PROXIMITY_M {
            self.attach_trailer_now();
            true
        } else {
            false
        }
    }

    /// Explicitly attach or detach the trailer (snapping tongue onto ball if attaching).
    pub fn set_hitch_attached(&mut self, attached: bool) -> bool {
        if !self.trailer_present {
            self.trailer.hitch_attached = false;
            return false;
        }
        if attached {
            // Require the wind-up camper to be packed down before hitching to the Passat tow-ball.
            if self.camp_deployed {
                self.camp_deployed = false;
                self.last_drive_block_reason =
                    Some("Packing Jayco camper (retracting beds, winding roof down) before hitching.");
                self.trailer.hitch_attached = false;
                return false;
            }
            self.attach_trailer_now();
        } else {
            self.trailer.hitch_attached = false;
            self.trailer.yaw_rate = 0.0;
        }
        self.trailer.hitch_attached
    }

    fn attach_trailer_now(&mut self) {
        if !self.trailer_present {
            self.trailer.hitch_attached = false;
            return;
        }
        let (hx, hz) = self.hitch_ball_world_xz();
        let max_rad = self.active_max_jackknife_deg().to_radians();
        let rel = wrap_angle(self.trailer.yaw - self.yaw).clamp(-max_rad, max_rad);
        self.trailer.yaw = wrap_angle(self.yaw + rel);
        self.trailer.hitch_angle_rad = rel;
        let (tfx, tfz) = forward_xz(self.trailer.yaw);
        let drawbar = self.active_drawbar_len_m();
        self.trailer.x = hx - tfx * drawbar;
        self.trailer.z = hz - tfz * drawbar;
        self.trailer.hitch_attached = true;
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

    /// Signed trailer hitch articulation angle in degrees and jackknife warning (`|deg| > 55.0`).
    pub fn articulation_status(&self) -> (f64, bool) {
        if !self.trailer_present || !self.trailer.hitch_attached {
            return (0.0, false);
        }
        let deg = self.trailer.hitch_angle_rad.to_degrees();
        (deg, deg.abs() > JACKKNIFE_WARNING_DEG)
    }

    /// Whether the towed trailer currently occludes the interior rear-view mirror.
    pub fn rear_mirror_occluded(&self) -> bool {
        self.trailer_present
            && self.trailer.hitch_attached
            && self
                .descriptor
                .trailer
                .as_ref()
                .map(|t| t.occludes_rear_mirror)
                .unwrap_or(false)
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

    /// Produce the exact `window.__webizenVehicleState` JSON payload specified in
    /// `schemas/open-world/bridge-events.md` while preserving legacy telemetry keys.
    pub fn telemetry_snapshot(
        &self,
        active_tile_id: Option<&str>,
        floating_origin_enu: [f64; 2],
    ) -> Value {
        let (articulation_deg, jackknife_warning) = self.articulation_status();
        let hitched = self.trailer_present && self.trailer.hitch_attached;
        let tile = active_tile_id.or(self.active_tile_id.as_deref());
        let (trailer_x, trailer_z, trailer_heading_rad) = if self.trailer_present {
            (
                Some(self.trailer.x),
                Some(self.trailer.z),
                Some(self.trailer.yaw),
            )
        } else {
            (None, None, None)
        };
        let solar_watts = if self.camp_deployed || self.descriptor.living_fitout.self_contained {
            self.descriptor.living_fitout.solar_watts
        } else {
            // Fixed roof solar charges on the move; portable-only arrays charge once deployed.
            let portable_only = self
                .descriptor
                .living_fitout
                .deploy_features
                .contains(&DeployFeature::PortableSolar)
                && !self.descriptor.living_fitout.self_contained;
            if portable_only {
                0.0
            } else {
                self.descriptor.living_fitout.solar_watts
            }
        };

        let mut map = serde_json::Map::with_capacity(44);
        // Canonical OW-00 / OW-04 bridge-events.md contract
        map.insert("x".into(), json!(self.x));
        map.insert("z".into(), json!(self.z));
        map.insert("y".into(), json!(self.y));
        map.insert("heading_rad".into(), json!(self.yaw));
        map.insert("speed_kmh".into(), json!(self.speed_mps * 3.6));
        map.insert("gear".into(), json!(self.gear.as_str()));
        map.insert("surface".into(), json!(self.surface.bridge_str()));
        map.insert("driving".into(), json!(self.active));
        map.insert("hitched".into(), json!(hitched));
        map.insert("headlights".into(), json!(self.headlights_on));
        map.insert("camera_mode".into(), json!(self.camera_mode.display_label()));
        map.insert("camera_mode_id".into(), json!(self.camera_mode.as_str()));
        map.insert("rig_id".into(), json!(self.descriptor.id));
        map.insert("rig_class".into(), json!(self.descriptor.rig_class.as_str()));
        map.insert("trailer_present".into(), json!(self.trailer_present));
        map.insert("trailer_x".into(), json!(trailer_x));
        map.insert("trailer_z".into(), json!(trailer_z));
        map.insert("trailer_heading_rad".into(), json!(trailer_heading_rad));
        map.insert("articulation_deg".into(), json!(articulation_deg));
        map.insert("jackknife_warning".into(), json!(jackknife_warning));
        map.insert("rear_mirror_occluded".into(), json!(self.rear_mirror_occluded()));
        map.insert("grade_percent".into(), json!(self.thermal.grade_percent));
        map.insert("coolant_temp_c".into(), json!(self.thermal.coolant_temp_c));
        map.insert("oil_temp_c".into(), json!(self.thermal.oil_temp_c));
        map.insert("thermal_warning".into(), json!(self.thermal.thermal_warning));
        map.insert("camp_deployed".into(), json!(self.camp_deployed));
        map.insert("solar_watts".into(), json!(solar_watts));
        map.insert("battery_pct".into(), json!(self.battery_pct));
        map.insert("water_pct".into(), json!(self.water_pct));
        map.insert("active_tile_id".into(), json!(tile));
        map.insert("floating_origin_enu".into(), json!(floating_origin_enu));

        // Backward-compatible legacy keys preserved for existing play.rs / UI callers
        map.insert("active".into(), json!(self.active));
        map.insert("hitch_attached".into(), json!(hitched));
        map.insert("yaw_rad".into(), json!(self.yaw));
        map.insert("pitch_deg".into(), json!(self.pitch_rad.to_degrees()));
        map.insert("roll_deg".into(), json!(self.roll_rad.to_degrees()));
        map.insert("steer_deg".into(), json!(self.steer_rad.to_degrees()));
        map.insert("traction".into(), json!(self.traction));
        map.insert("trailer_yaw_deg".into(), json!(self.trailer.yaw.to_degrees()));
        map.insert("brake_lights".into(), json!(self.brake_lights_on));
        map.insert("reverse_lights".into(), json!(self.reverse_lights_on));
        map.insert("corridor_zone".into(), json!(self.corridor_zone.as_str()));
        map.insert("horn_active".into(), json!(self.horn_active));
        map.insert("drive_blocked_reason".into(), json!(self.last_drive_block_reason));

        Value::Object(map)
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
        // Preserve full steering lock at camp/low speeds (<= 6 m/s) while damping smoothly at highway speeds.
        let high_speed = (v_long.abs() - 6.0).max(0.0);
        let speed_damp = 1.0 / (1.0 + 0.0085 * high_speed * high_speed);
        let target_steer = steer_cmd * max_steer_rad * speed_damp;
        let steer_rate_limit = 5.2; // rad/s rack response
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

        // Steep uphill slope traction clamp (>28 deg causes severe tyre slip / stall)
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

        // Engine torque curve scaled by descriptor acceleration & kerb mass (+ modest towball downforce)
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

        // Service brake + handbrake + Park pawl opposing longitudinal motion (>= 10 m/s^2 decel)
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
            // Firm parking pawl / hill-hold when unoccupied or in Park so vehicle never rolls away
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
            // Static hill-hold friction keeps vehicle completely stationary on steep slopes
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
        // Turning right (steer_rad > 0) with v_long > 0 rotates yaw negatively in [-sin, -cos] frame.
        // Low-speed yaw authority boost gives crisp ~2.5-3s 90-deg turns at camp speeds while
        // fading smoothly to 1.0 at highway speeds.
        let low_speed_yaw_boost = 1.0 + 0.35 * (1.0 - smoothstep(2.0, 10.0, v_long.abs()));
        let desired_yaw_rate = if v_long.abs() > 0.05 {
            -(v_long / wheelbase) * self.steer_rad.tan() * low_speed_yaw_boost
        } else {
            0.0
        };
        // Limit yaw rate by surface lateral friction mu * g / |v|
        let max_yaw_rate = if v_long.abs() > 1.0 {
            (mu * GRAVITY_MPS2 * 0.95) / v_long.abs()
        } else {
            3.5
        };
        let clamped_yaw_rate = desired_yaw_rate.clamp(-max_yaw_rate, max_yaw_rate);
        let yaw_response = ((mu * 14.0).max(8.0) * dt).clamp(0.0, 1.0);
        self.yaw_rate += (clamped_yaw_rate - self.yaw_rate) * yaw_response;
        self.yaw = wrap_angle(self.yaw + self.yaw_rate * dt);

        // Slip-angle lateral restoring force (Pacejka-style saturation + water lateral damping)
        let slip_angle = v_lat.atan2(v_long.abs().max(1.2));
        let pacejka_lat = -mu * total_mass * GRAVITY_MPS2 * (1.35 * (6.0 * slip_angle).atan()).sin();
        let water_lat_drag = if self.surface == SurfaceType::Water {
            -260.0 * v_lat
        } else {
            0.0
        };
        let a_lat_tyre = (pacejka_lat + water_lat_drag) / total_mass;
        let next_v_lat = v_lat + a_lat_tyre * dt;
        // Prevent sign overshoot on stiff low-speed damping
        v_lat = if v_lat * next_v_lat < 0.0 {
            0.0
        } else {
            next_v_lat
        };
        if v_long.abs() < 0.1 && v_lat.abs() < 0.1 {
            v_lat = 0.0;
        }

        // Centripetal lateral acceleration for body roll (positive right turn => body leans left)
        let a_lat_centripetal = -v_long * self.yaw_rate;

        // Effective traction readout `[0.0, 1.0]`
        let slip_penalty = (slip_angle.abs() * 0.85).clamp(0.0, 0.55);
        self.traction = (mu * slope_traction_factor * (1.0 - slip_penalty)).clamp(0.0, 1.0);

        // Reconstruct world-space planar velocity & integrate position
        let (nfx, nfz) = forward_xz(self.yaw);
        let (nrx, nrz) = right_xz(self.yaw);
        self.vx = nfx * v_long + nrx * v_lat;
        self.vz = nfz * v_long + nrz * v_lat;
        self.speed_mps = v_long;

        self.x += self.vx * dt;
        self.z += self.vz * dt;
        self.wheels.wheel_spin_rad += (v_long * dt) / wheel_radius;

        // 8. Gentle non-violent circular obstacle deflection (trees, campsite dome, perimeter)
        let collision_radius = (self.descriptor.tow_vehicle.width_m * 0.632).max(PASSAT_COLLISION_RADIUS_M);
        for obs in obstacles {
            let dx = self.x - obs.x;
            let dz = self.z - obs.z;
            let min_dist = collision_radius + obs.radius;
            let dist_sq = dx * dx + dz * dz;
            if dist_sq < min_dist * min_dist {
                let dist = dist_sq.sqrt();
                let (nx, nz) = if dist > 1e-6 {
                    (dx / dist, dz / dist)
                } else {
                    (1.0, 0.0)
                };
                let penetration = (min_dist - dist).max(0.0);
                self.soft_deflect([nx, nz], penetration);
                self.last_collision = Some(obs.label);
            }
        }

        // 9. Integrate sprung body heave, pitch (nose dive/squat), and roll (cornering + uneven track)
        let a_y = (total_fz - kerb_mass * GRAVITY_MPS2) / kerb_mass;
        self.vy += a_y * dt;
        self.y += self.vy * dt;

        // Hard bump-stop floor so chassis never penetrates terrain
        let min_chassis_y = avg_ground_y + (self.suspension.rest_length - self.suspension.max_travel);
        if self.y < min_chassis_y {
            self.y = min_chassis_y;
            if self.vy < 0.0 {
                self.vy = 0.0;
            }
        }

        // Rotational inertias & load-transfer torques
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

    fn step_trailer<F>(&mut self, car_v_long: f64, dt: f64, height_at: &F)
    where
        F: Fn(f64, f64) -> f64,
    {
        let drawbar = self.active_drawbar_len_m();
        let max_jackknife_deg = self.active_max_jackknife_deg();
        let hitch_arm = self.descriptor.tow_vehicle.effective_hitch_offset_z_m().abs();

        if self.trailer.hitch_attached {
            let rel_angle = wrap_angle(self.yaw - self.trailer.yaw);
            // Kinematic + dynamic articulated trailer yaw rate:
            // Works seamlessly in forward AND reverse (reverse-steering articulation).
            let trailer_yaw_rate = (car_v_long / drawbar) * rel_angle.sin()
                - (hitch_arm / drawbar) * self.yaw_rate * rel_angle.cos();

            self.trailer.yaw_rate = trailer_yaw_rate;
            let raw_yaw = wrap_angle(self.trailer.yaw + trailer_yaw_rate * dt);

            // Enforce strict jackknife angle clamp relative to tow vehicle heading
            let max_jackknife_rad = max_jackknife_deg.to_radians();
            let clamped_rel =
                wrap_angle(raw_yaw - self.yaw).clamp(-max_jackknife_rad, max_jackknife_rad);
            self.trailer.hitch_angle_rad = clamped_rel;
            self.trailer.yaw = wrap_angle(self.yaw + clamped_rel);

            let (hx, hz) = self.hitch_ball_world_xz();
            let (tfx, tfz) = forward_xz(self.trailer.yaw);
            self.trailer.x = hx - tfx * drawbar;
            self.trailer.z = hz - tfz * drawbar;
            self.trailer.speed_mps = car_v_long * clamped_rel.cos();
            self.trailer.wheel_spin_rad += (self.trailer.speed_mps * dt) / JAYCO_WHEEL_RADIUS_M;
        } else {
            // Decoupled: gently brake to a parked stop where unhitched
            let decel = 6.5 * dt;
            if self.trailer.speed_mps.abs() <= decel {
                self.trailer.speed_mps = 0.0;
            } else {
                self.trailer.speed_mps -= self.trailer.speed_mps.signum() * decel;
                let (tfx, tfz) = forward_xz(self.trailer.yaw);
                self.trailer.x += tfx * self.trailer.speed_mps * dt;
                self.trailer.z += tfz * self.trailer.speed_mps * dt;
                self.trailer.wheel_spin_rad += (self.trailer.speed_mps * dt) / JAYCO_WHEEL_RADIUS_M;
            }
            self.trailer.yaw_rate = 0.0;
            self.trailer.hitch_angle_rad = wrap_angle(self.trailer.yaw - self.yaw);
        }

        self.update_trailer_terrain(height_at);
    }

    /// Sample 2-wheel trailer terrain height + hitch tongue height for realistic roll & pitch.
    fn update_trailer_terrain<F>(&mut self, height_at: &F)
    where
        F: Fn(f64, f64) -> f64,
    {
        let (tfx, tfz) = forward_xz(self.trailer.yaw);
        let (trx, trz) = right_xz(self.trailer.yaw);
        let track_w = self.active_trailer_track_width_m();
        let half_tw = track_w * 0.5;
        let drawbar = self.active_drawbar_len_m();

        let h_left = height_at(self.trailer.x - trx * half_tw, self.trailer.z - trz * half_tw);
        let h_right = height_at(self.trailer.x + trx * half_tw, self.trailer.z + trz * half_tw);
        let axle_y = 0.5 * (h_left + h_right);
        self.trailer.y = axle_y + JAYCO_WHEEL_RADIUS_M;

        // Trailer roll > 0 when right wheel is lower than left wheel
        self.trailer.roll_rad = ((h_left - h_right) / track_w).atan().clamp(-0.55, 0.55);

        let tongue_y = if self.trailer.hitch_attached {
            self.y - 0.08
        } else {
            height_at(
                self.trailer.x + tfx * drawbar,
                self.trailer.z + tfz * drawbar,
            ) + 0.34
        };
        self.trailer.pitch_rad = ((tongue_y - self.trailer.y) / drawbar)
            .atan()
            .clamp(-0.55, 0.55);
    }

    /// Compute orbit-compatible camera pose for `ChaseFollow`, `WideTowChase`, `BonnetHood`, or
    /// `CockpitDriver`.
    pub fn compute_drive_camera(&self) -> DriveCameraPose {
        let (fx, fz) = forward_xz(self.yaw);
        let (rx, rz) = right_xz(self.yaw);
        let cam = &self.descriptor.camera;
        let hitched = self.trailer_present && self.trailer.hitch_attached;
        match self.camera_mode {
            DriveCameraMode::ChaseFollow => {
                let base_dist = cam.chase_distance_m + 1.2;
                let zoom = if hitched {
                    (base_dist + 2.4).max(11.4)
                } else {
                    base_dist
                };
                let base_pitch = ((cam.chase_height_m * 0.88) / zoom.max(4.0))
                    .atan()
                    .clamp(0.12, 0.50);
                DriveCameraPose {
                    yaw: self.yaw as f32,
                    pitch: (base_pitch - self.pitch_rad * 0.30).clamp(0.08, 0.60) as f32,
                    zoom: zoom as f32,
                    target: [
                        (self.x + fx * 0.6) as f32,
                        (self.y + 1.15) as f32,
                        (self.z + fz * 0.6) as f32,
                    ],
                }
            }
            DriveCameraMode::WideTowChase => {
                // Raise and pull back cleanly behind hitched trailer so trailer never blocks lower half
                let (tx, tz) = if hitched {
                    (self.x * 0.62 + self.trailer.x * 0.38, self.z * 0.62 + self.trailer.z * 0.38)
                } else {
                    (self.x, self.z)
                };
                let zoom = (cam.wide_tow_distance_m + if hitched { 3.2 } else { 1.8 })
                    .max(cam.chase_distance_m + 4.0);
                let height = cam.wide_tow_height_m + if hitched { 2.4 } else { 1.2 };
                let pitch = (height / zoom.max(4.0)).atan().clamp(0.26, 0.65);
                DriveCameraPose {
                    yaw: self.yaw as f32,
                    pitch: (pitch - self.pitch_rad * 0.22).clamp(0.20, 0.68) as f32,
                    zoom: zoom as f32,
                    target: [tx as f32, (self.y + 1.75) as f32, tz as f32],
                }
            }
            DriveCameraMode::BonnetHood => DriveCameraPose {
                yaw: self.yaw as f32,
                pitch: (0.03 - self.pitch_rad * 0.85).clamp(-0.35, 0.45) as f32,
                zoom: 0.25,
                // Forward on the front hood ahead of the windshield and roof cargo pod
                target: [
                    (self.x + fx * 2.15) as f32,
                    (self.y + 1.08) as f32,
                    (self.z + fz * 2.15) as f32,
                ],
            },
            DriveCameraMode::CockpitDriver => DriveCameraPose {
                yaw: self.yaw as f32,
                pitch: (0.04 - self.pitch_rad * 0.90).clamp(-0.35, 0.45) as f32,
                zoom: 0.25,
                // Right-hand drive Australian driver seat offset (+0.38 m right)
                target: [
                    (self.x + fx * 0.15 + rx * 0.38) as f32,
                    (self.y + 1.22) as f32,
                    (self.z + fz * 0.15 + rz * 0.38) as f32,
                ],
            },
        }
    }

    /// Export frame-rate vehicle telemetry snapshot for `window.__webizenVehicleState`.
    pub fn telemetry(&self) -> VehicleTelemetry {
        VehicleTelemetry {
            active: self.active,
            speed_kmh: self.speed_mps * 3.6,
            gear: self.gear.as_str(),
            pitch_deg: self.pitch_rad.to_degrees(),
            roll_deg: self.roll_rad.to_degrees(),
            steer_deg: self.steer_rad.to_degrees(),
            surface: self.surface.as_str(),
            traction: self.traction,
            hitch_attached: self.trailer.hitch_attached,
            trailer_yaw_deg: self.trailer.yaw.to_degrees(),
            headlights: self.headlights_on,
            brake_lights: self.brake_lights_on,
            reverse_lights: self.reverse_lights_on,
            camera_mode: self.camera_mode.display_label(),
            x: self.x,
            y: self.y,
            z: self.z,
            corridor_zone: self.corridor_zone.as_str(),
        }
    }
}

// ---------------------------------------------------------------------------
// Comprehensive Unit Tests (standalone `rustc --edition 2021 --test vehicle.rs`)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suspension_equilibrium_and_sloped_pitch_roll() {
        // 1. Flat ground static equilibrium
        let mut rig = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 2.0);
        rig.enter();
        for _ in 0..120 {
            rig.step_with_terrain(
                VehicleInput { handbrake: true, ..Default::default() },
                1.0 / 60.0,
                |_, _| 2.0,
                Some(SurfaceType::BitumenRoad),
                &[],
            );
        }
        let expected_sag = PASSAT_KERB_MASS_KG * GRAVITY_MPS2 * 0.25 / SUSPENSION_K_SPRING_NPM;
        for c in rig.wheels.compression {
            assert!(
                (c - expected_sag).abs() < 0.015,
                "wheel compression {c:.4} should settle near static sag {expected_sag:.4}"
            );
        }
        assert!(rig.pitch_rad.abs() < 0.02, "flat pitch should be near 0");
        assert!(rig.roll_rad.abs() < 0.02, "flat roll should be near 0");

        // 2. Sloped terrain (10 deg uphill along +X and 7 deg right-side drop along +Z)
        let slope_fn = |x: f64, z: f64| 2.0 + x * 10.0_f64.to_radians().tan() - z * 7.0_f64.to_radians().tan();
        let mut sloped = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, slope_fn);
        sloped.enter();
        for _ in 0..180 {
            sloped.step_with_terrain(
                VehicleInput { handbrake: true, ..Default::default() },
                1.0 / 60.0,
                slope_fn,
                Some(SurfaceType::GravelTrack),
                &[],
            );
        }
        assert!(
            sloped.pitch_rad.to_degrees() > 6.0,
            "uphill terrain should produce positive nose-up pitch, got {:.2} deg",
            sloped.pitch_rad.to_degrees()
        );
        assert!(
            sloped.roll_rad.to_degrees() > 3.5,
            "right-side-down terrain should produce positive roll, got {:.2} deg",
            sloped.roll_rad.to_degrees()
        );
    }

    #[test]
    fn acceleration_gear_shifts_ackermann_steering_and_braking_distance() {
        let mut rig = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 0.0);
        rig.enter();
        let mut saw_d1 = false;
        let mut saw_d2 = false;
        let mut saw_d3 = false;

        // Accelerate full throttle for 6 seconds on flat bitumen
        for _ in 0..360 {
            rig.step_with_terrain(
                VehicleInput { throttle: 1.0, ..Default::default() },
                1.0 / 60.0,
                |_, _| 0.0,
                Some(SurfaceType::BitumenRoad),
                &[],
            );
            match rig.gear {
                Gear::D1 => saw_d1 = true,
                Gear::D2 => saw_d2 = true,
                Gear::D3 => saw_d3 = true,
                _ => {}
            }
        }
        assert!(saw_d1 && saw_d2 && saw_d3, "expected automatic shifts D1 -> D2 -> D3");
        let speed_before_brake = rig.speed_mps;
        assert!(speed_before_brake > 18.0, "expected >18 m/s after 6s throttle, got {speed_before_brake:.2}");

        // Hard braking: measure braking distance and verify nose-dive pitch (< 0)
        let x_start_brake = rig.x;
        let mut min_pitch_deg = 0.0_f64;
        for _ in 0..240 {
            rig.step_with_terrain(
                VehicleInput { brake: 1.0, ..Default::default() },
                1.0 / 60.0,
                |_, _| 0.0,
                Some(SurfaceType::BitumenRoad),
                &[],
            );
            min_pitch_deg = min_pitch_deg.min(rig.pitch_rad.to_degrees());
            if rig.speed_mps <= 0.05 {
                break;
            }
        }
        let brake_dist = rig.x - x_start_brake;
        assert!(
            brake_dist > 8.0 && brake_dist < 60.0,
            "realistic bitumen braking distance expected in (8..60) m, got {brake_dist:.2} m"
        );
        assert!(
            min_pitch_deg < -0.5,
            "hard braking should induce nose-dive pitch < -0.5 deg, got {min_pitch_deg:.2} deg"
        );

        // Ackermann geometry: right turn => inner wheel (FR) turns sharper than outer wheel (FL)
        let (fl, fr) = ackermann_wheel_angles(0.42, PASSAT_WHEELBASE_M, PASSAT_TRACK_WIDTH_M);
        assert!(fr > fl && fl > 0.0, "right turn Ackermann requires FR ({fr:.4}) > FL ({fl:.4}) > 0");
        let (fl_l, fr_l) = ackermann_wheel_angles(-0.42, PASSAT_WHEELBASE_M, PASSAT_TRACK_WIDTH_M);
        assert!(fl_l < fr_l && fr_l < 0.0, "left turn Ackermann requires |FL| > |FR|");
    }

    #[test]
    fn surface_friction_differences_and_steep_slope_stall() {
        let run_surface = |surf: SurfaceType| -> f64 {
            let mut rig = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 0.0);
            rig.enter();
            for _ in 0..180 {
                rig.step_with_terrain(
                    VehicleInput { throttle: 1.0, ..Default::default() },
                    1.0 / 60.0,
                    |_, _| 0.0,
                    Some(surf),
                    &[],
                );
            }
            rig.speed_mps
        };
        let v_bitumen = run_surface(SurfaceType::BitumenRoad);
        let v_gravel = run_surface(SurfaceType::GravelTrack);
        let v_silt = run_surface(SurfaceType::AlluvialSilt);
        assert!(
            v_bitumen > v_gravel && v_gravel > v_silt,
            "expected Bitumen ({v_bitumen:.2}) > Gravel ({v_gravel:.2}) > AlluvialSilt ({v_silt:.2})"
        );

        // Steep >28 deg slope (35 deg ramp) must lose traction and stall
        let steep_ramp = |x: f64, _z: f64| x * 35.0_f64.to_radians().tan();
        let mut climber = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, steep_ramp);
        climber.enter();
        for _ in 0..180 {
            climber.step_with_terrain(
                VehicleInput { throttle: 1.0, ..Default::default() },
                1.0 / 60.0,
                steep_ramp,
                Some(SurfaceType::GravelTrack),
                &[],
            );
        }
        assert!(
            climber.slope_deg > STEEP_SLOPE_CLAMP_DEG,
            "slope_deg should exceed 28 deg, got {:.2}",
            climber.slope_deg
        );
        assert!(
            climber.speed_mps <= 0.1,
            "vehicle must stall/slip on 35 deg ramp, got speed {:.2} m/s",
            climber.speed_mps
        );
        assert!(
            climber.traction < 0.15,
            "traction must collapse on >28 deg slope, got {:.3}",
            climber.traction
        );
    }

    #[test]
    fn articulated_jayco_trailer_towing_jackknife_clamp_and_unhitch() {
        let mut rig = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 0.0);
        rig.enter();
        assert!(!rig.trailer.hitch_attached, "spawns ready to hitch");
        assert!(rig.toggle_hitch(), "should hitch cleanly when aligned behind Passat");
        assert!(rig.trailer.hitch_attached);

        let initial_tx = rig.trailer.x;
        // Tow forward while turning right
        for _ in 0..240 {
            rig.step_with_terrain(
                VehicleInput { throttle: 0.45, steer: 0.65, ..Default::default() },
                1.0 / 60.0,
                |_, _| 0.0,
                Some(SurfaceType::BitumenRoad),
                &[],
            );
            assert!(
                rig.trailer.hitch_angle_rad.to_degrees().abs() <= JAYCO_MAX_JACKKNIFE_DEG + 1e-6,
                "hitch angle exceeded 72 deg jackknife clamp: {:.2}",
                rig.trailer.hitch_angle_rad.to_degrees()
            );
        }
        assert!(
            (rig.trailer.x - initial_tx).abs() > 4.0,
            "hitched Jayco trailer should follow Passat"
        );
        assert!(
            (rig.trailer.yaw - (-FRAC_PI_2)).abs() > 0.15,
            "trailer yaw should articulate along turn"
        );

        // Aggressive reverse full-lock steering to stress jackknife clamp
        for _ in 0..360 {
            rig.step_with_terrain(
                VehicleInput { brake: 0.7, steer: 1.0, ..Default::default() },
                1.0 / 60.0,
                |_, _| 0.0,
                Some(SurfaceType::BitumenRoad),
                &[],
            );
            assert!(
                rig.trailer.hitch_angle_rad.to_degrees().abs() <= JAYCO_MAX_JACKKNIFE_DEG + 1e-6,
                "reverse articulation exceeded 72 deg jackknife clamp: {:.2}",
                rig.trailer.hitch_angle_rad.to_degrees()
            );
        }

        // Unhitch and drive away — trailer must remain parked!
        assert!(!rig.toggle_hitch(), "toggle_hitch should detach camper");
        let parked_tx = rig.trailer.x;
        let parked_tz = rig.trailer.z;
        for _ in 0..180 {
            rig.step_with_terrain(
                VehicleInput { throttle: 0.6, ..Default::default() },
                1.0 / 60.0,
                |_, _| 0.0,
                Some(SurfaceType::BitumenRoad),
                &[],
            );
        }
        let trailer_drift = ((rig.trailer.x - parked_tx).powi(2) + (rig.trailer.z - parked_tz).powi(2)).sqrt();
        assert!(
            trailer_drift < 1.5,
            "unhitched trailer must stay parked, drifted {trailer_drift:.2} m"
        );
        assert!(
            rig.hitch_distance_m() > 5.0,
            "Passat should have driven away from unhitched camper"
        );
    }

    #[test]
    fn tree_and_campsite_obstacle_collision_clamping() {
        let obstacles = [CircleObstacle {
            x: 10.0,
            z: 0.0,
            radius: 2.0,
            label: "test-eucalyptus-trunk",
        }];
        let mut rig = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 0.0);
        rig.enter();
        let mut collided = false;
        for _ in 0..240 {
            rig.step_with_terrain(
                VehicleInput { throttle: 0.8, ..Default::default() },
                1.0 / 60.0,
                |_, _| 0.0,
                Some(SurfaceType::GravelTrack),
                &obstacles,
            );
            let dist = ((rig.x - 10.0).powi(2) + rig.z.powi(2)).sqrt();
            assert!(
                dist >= PASSAT_COLLISION_RADIUS_M + 2.0 - 1e-4,
                "vehicle penetrated obstacle: dist={dist:.4}"
            );
            if rig.last_collision == Some("test-eucalyptus-trunk") {
                collided = true;
            }
        }
        assert!(collided, "expected collision response with tree trunk obstacle");
    }

    #[test]
    fn campsite_wheels_sit_on_catchment_soil_not_corridor_pad() {
        let rig = VehicleRig::spawn_campsite();
        let gy = super::locomotion::catchment_height_at(CAMPSITE_SPAWN_X, CAMPSITE_SPAWN_Z);
        let corridor = corridor_height_at(CAMPSITE_SPAWN_X, CAMPSITE_SPAWN_Z);
        assert!(
            (gy - 4.4909216892549235).abs() < 1e-6,
            "catchment camp soil {gy}"
        );
        assert!(
            (corridor - gy).abs() > 1.0,
            "corridor pad {corridor} must not be the camp soil datum"
        );
        for cy in rig.wheels.contact_y {
            assert!(
                (cy - gy).abs() < 1e-6,
                "wheel contact {cy} must match catchment soil {gy}"
            );
        }
        assert!(
            rig.y > gy,
            "chassis {rig_y} must sit above soil {gy}",
            rig_y = rig.y
        );
        let trailer_soil = super::locomotion::catchment_height_at(rig.trailer.x, rig.trailer.z);
        assert!(
            rig.trailer.y >= trailer_soil + JAYCO_WHEEL_RADIUS_M - 0.02,
            "Jayco axle {} must sit on soil {} + wheel radius",
            rig.trailer.y,
            trailer_soil
        );
    }

    #[test]
    fn full_corridor_drive_forest_campsite_to_community_grounds_zero_nan() {
        let mut rig = VehicleRig::spawn_campsite();
        rig.enter();
        assert!(rig.toggle_hitch(), "hitch Jayco camper at campsite");
        assert_eq!(rig.corridor_zone, CorridorZone::ForestCampsite);

        let obstacles = default_corridor_obstacles();
        let mut saw_forest = false;
        let mut saw_road = false;
        let mut saw_community = false;

        // Waypoint-guided drive from Forest Campsite (-22, 28) -> Paddy's River Road (41, 72) ->
        // Community Grounds CG_TERRACE_ANCHOR (52.0, 148.0)
        let waypoints: [[f64; 2]; 3] = [[12.0, 48.0], [42.0, 82.0], CG_TERRACE_ANCHOR_XZ];
        let mut wp_idx = 0usize;
        for _ in 0..2400 {
            let [wx, wz] = waypoints[wp_idx];
            let dx = wx - rig.x;
            let dz = wz - rig.z;
            if dx.hypot(dz) < 12.0 && wp_idx + 1 < waypoints.len() {
                wp_idx += 1;
            }
            let desired_yaw = (-dx).atan2(-dz);
            let yaw_err = wrap_angle(desired_yaw - rig.yaw);
            let steer = (-yaw_err * 1.4).clamp(-1.0, 1.0);
            let throttle = if rig.speed_mps < 11.0 { 0.65 } else { 0.15 };

            rig.step_with_terrain(
                VehicleInput { throttle, steer, ..Default::default() },
                1.0 / 60.0,
                corridor_height_at,
                None,
                &obstacles,
            );

            // Assert zero NaN / Inf across all state channels
            assert!(rig.x.is_finite() && rig.y.is_finite() && rig.z.is_finite());
            assert!(rig.vx.is_finite() && rig.vy.is_finite() && rig.vz.is_finite());
            assert!(rig.pitch_rad.is_finite() && rig.roll_rad.is_finite() && rig.yaw.is_finite());
            assert!(rig.trailer.x.is_finite() && rig.trailer.y.is_finite() && rig.trailer.z.is_finite());
            assert!(rig.trailer.pitch_rad.is_finite() && rig.trailer.roll_rad.is_finite());

            match rig.corridor_zone {
                CorridorZone::ForestCampsite => saw_forest = true,
                CorridorZone::RoadCorridor => saw_road = true,
                CorridorZone::TownOutskirtsCommunityGrounds => saw_community = true,
            }
            if (rig.x - CG_TERRACE_ANCHOR_XZ[0]).hypot(rig.z - CG_TERRACE_ANCHOR_XZ[1]) <= 18.0 {
                break;
            }
        }

        assert!(saw_forest, "trajectory must start in ForestCampsite");
        assert!(saw_road, "trajectory must traverse Paddy's/Cotter RoadCorridor");
        assert!(
            saw_community,
            "trajectory must reach TownOutskirtsCommunityGrounds at (52, 148), ended at ({:.1}, {:.1})",
            rig.x,
            rig.z
        );
    }

    #[test]
    fn drive_camera_modes_lights_and_tour_stop_teleport() {
        let mut rig = VehicleRig::spawn_campsite();
        assert_eq!(rig.camera_mode, DriveCameraMode::ChaseFollow);
        assert_eq!(rig.cycle_camera_mode(), DriveCameraMode::WideTowChase);
        assert_eq!(rig.cycle_camera_mode(), DriveCameraMode::BonnetHood);
        assert_eq!(rig.cycle_camera_mode(), DriveCameraMode::CockpitDriver);
        assert_eq!(rig.cycle_camera_mode(), DriveCameraMode::ChaseFollow);
        assert_eq!(
            DriveCameraMode::parse_lossy("WideTowChase"),
            Some(DriveCameraMode::WideTowChase)
        );

        assert!(!rig.headlights_on);
        assert!(rig.toggle_headlights());
        assert!(rig.headlights_on);

        rig.enter();
        assert!(rig.toggle_hitch());
        let chase = rig.compute_drive_camera();
        assert!(chase.zoom >= 10.0, "hitched chase camera should zoom out to frame trailer");
        rig.camera_mode = DriveCameraMode::WideTowChase;
        let wide = rig.compute_drive_camera();
        assert!(
            wide.zoom > chase.zoom,
            "WideTowChase ({:.2}) should pull further back than ChaseFollow ({:.2})",
            wide.zoom,
            chase.zoom
        );
        rig.camera_mode = DriveCameraMode::ChaseFollow;

        // Teleport to Community Grounds CG_TERRACE_ANCHOR (52.0, 148.0)
        rig.teleport_to(
            CG_TERRACE_ANCHOR_XZ[0],
            CG_TERRACE_ANCHOR_XZ[1],
            -FRAC_PI_2,
            corridor_height_at,
        );
        let t = rig.telemetry();
        assert!(t.active);
        assert!(t.hitch_attached);
        assert_eq!(t.corridor_zone, "TownOutskirtsCommunityGrounds");
        assert_eq!(
            surface_type_at(CG_TERRACE_ANCHOR_XZ[0], CG_TERRACE_ANCHOR_XZ[1], 2.25),
            SurfaceType::GravelTrack
        );
        assert_eq!(surface_type_at(-20.0, 148.0, 2.25), SurfaceType::BitumenRoad);
        assert_eq!(
            SurfaceType::from_plenum_geomechanics(950.0, 0.0),
            SurfaceType::BitumenRoad
        );
        assert_eq!(
            SurfaceType::from_plenum_geomechanics(210.0, 0.0),
            SurfaceType::GravelTrack
        );
        assert_eq!(
            SurfaceType::from_plenum_geomechanics(120.0, 0.25),
            SurfaceType::Water
        );
        assert!(t.headlights);
        assert!(t.x.is_finite() && t.y.is_finite() && t.z.is_finite());
    }

    #[test]
    fn enter_from_rest_shifts_to_d1_and_accelerates_above_10_kmh() {
        let mut rig = VehicleRig::spawn_campsite();
        assert_eq!(rig.gear, Gear::Park);
        rig.enter();
        assert!(rig.active);
        assert_eq!(rig.gear, Gear::Neutral);

        // Hold full throttle (KeyW) for 1.0s (60 frames)
        for _ in 0..60 {
            rig.step_corridor(
                VehicleInput {
                    throttle: 1.0,
                    steer: 0.25,
                    ..Default::default()
                },
                1.0 / 60.0,
            );
        }
        let t = rig.telemetry();
        assert_eq!(t.gear, "D1", "expected shift from Neutral to D1, got {}", t.gear);
        assert!(
            t.speed_kmh > 10.0,
            "expected speed_kmh > 10.0 after 1.0s throttle, got {:.2}",
            t.speed_kmh
        );
        assert!(
            t.x > CAMPSITE_SPAWN_X + 1.0,
            "expected Passat to move east from campsite, x={:.2}",
            t.x
        );
        assert!(
            t.steer_deg.abs() > 2.0,
            "expected steering angle to respond, got {:.2} deg",
            t.steer_deg
        );

        // From rest, holding brake engages Reverse
        let mut rev = VehicleRig::spawn_campsite();
        rev.enter();
        for _ in 0..30 {
            rev.step_corridor(VehicleInput { brake: 1.0, ..Default::default() }, 1.0 / 60.0);
        }
        assert_eq!(rev.gear, Gear::Reverse, "brake from rest must engage Reverse");
        assert!(rev.speed_mps < -0.5, "expected negative reverse velocity, got {:.2}", rev.speed_mps);
    }

    #[test]
    fn parse_all_five_declarative_vehicle_descriptors_and_apply() {
        let fixtures: [(&str, &str, RigClass, bool, bool); 5] = [
            (
                include_str!("../../../../data/ewm/vehicles/passat-b7-solo.json"),
                "passat-b7-solo",
                RigClass::SoloCar,
                false,
                false,
            ),
            (
                include_str!("../../../../data/ewm/vehicles/passat-b7-jayco.json"),
                "passat-b7-jayco",
                RigClass::CarCamperTrailer,
                true,
                false,
            ),
            (
                include_str!("../../../../data/ewm/vehicles/campervan-hiace.json"),
                "campervan-hiace",
                RigClass::Campervan,
                false,
                false,
            ),
            (
                include_str!("../../../../data/ewm/vehicles/4wd-caravan.json"),
                "4wd-caravan",
                RigClass::FourWdCaravan,
                true,
                true,
            ),
            (
                include_str!("../../../../data/ewm/vehicles/4wd-rooftop-tent.json"),
                "4wd-rooftop-tent",
                RigClass::FourWdRooftopTent,
                false,
                false,
            ),
        ];

        for (raw, expected_id, expected_class, expect_trailer, expect_occluded) in fixtures {
            let desc = VehicleDescriptor::parse_json(raw)
                .unwrap_or_else(|e| panic!("failed to parse {expected_id}: {e}"));
            assert_eq!(desc.id, expected_id);
            assert_eq!(desc.rig_class, expected_class);
            assert_eq!(desc.trailer.is_some(), expect_trailer);

            let mut rig = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 2.0);
            rig.apply_descriptor(&desc);
            assert_eq!(rig.descriptor.id, expected_id);
            assert_eq!(rig.trailer_present, expect_trailer);
            assert_eq!(rig.rear_mirror_occluded(), expect_occluded);

            if !expect_trailer {
                assert!(
                    !rig.toggle_hitch(),
                    "solo/non-trailer rig {expected_id} must not attach a trailer"
                );
            }
        }

        // Reject mismatched schema version
        let bad = r#"{"schema":"wrong/v0","id":"bad"}"#;
        assert!(VehicleDescriptor::parse_json(bad).is_err());
    }

    #[test]
    fn solo_vs_towed_braking_distance_and_climb_thermal_scaling() {
        let solo_desc = VehicleDescriptor::parse_json(include_str!(
            "../../../../data/ewm/vehicles/passat-b7-solo.json"
        ))
        .unwrap();
        let caravan_desc = VehicleDescriptor::parse_json(include_str!(
            "../../../../data/ewm/vehicles/4wd-caravan.json"
        ))
        .unwrap();

        let measure_stop_from_18mps = |desc: &VehicleDescriptor| -> f64 {
            let mut rig = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 0.0);
            rig.apply_descriptor(desc);
            rig.enter();
            rig.vx = 18.0;
            rig.speed_mps = 18.0;
            let start_x = rig.x;
            for _ in 0..480 {
                rig.step_with_terrain(
                    VehicleInput { brake: 1.0, ..Default::default() },
                    1.0 / 60.0,
                    |_, _| 0.0,
                    Some(SurfaceType::BitumenRoad),
                    &[],
                );
                if rig.speed_mps <= 0.05 {
                    break;
                }
            }
            rig.x - start_x
        };

        let d_solo = measure_stop_from_18mps(&solo_desc);
        let d_caravan = measure_stop_from_18mps(&caravan_desc);
        assert!(
            d_caravan > d_solo * 1.45,
            "heavy 4WD+caravan braking ({d_caravan:.1} m) must exceed solo car ({d_solo:.1} m)"
        );

        // Thermal climb scaling: heavy 4WD+caravan climbing 10% grade in 34C heats faster & hotter
        let mut solo_rig = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 0.0);
        solo_rig.apply_descriptor(&solo_desc);
        solo_rig.speed_mps = 8.0;

        let mut tow_rig = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 0.0);
        tow_rig.apply_descriptor(&caravan_desc);
        tow_rig.speed_mps = 8.0;

        for _ in 0..90 {
            solo_rig.step_thermal(0.5, 10.0, 0.95, 34.0);
            tow_rig.step_thermal(0.5, 10.0, 0.95, 34.0);
        }
        assert!(
            tow_rig.thermal.coolant_temp_c > solo_rig.thermal.coolant_temp_c + 4.0,
            "heavy tow climb coolant ({:.1}C) should exceed solo ({:.1}C)",
            tow_rig.thermal.coolant_temp_c,
            solo_rig.thermal.coolant_temp_c
        );
        assert!(
            tow_rig.thermal.oil_temp_c > solo_rig.thermal.oil_temp_c + 6.0,
            "heavy tow climb oil ({:.1}C) should exceed solo ({:.1}C)",
            tow_rig.thermal.oil_temp_c,
            solo_rig.thermal.oil_temp_c
        );
        assert!(
            tow_rig.thermal.thermal_warning,
            "sustained heavy 10% climb in 34C should trigger thermal_warning"
        );
    }

    #[test]
    fn jackknife_warning_threshold_at_55_degrees() {
        let mut rig = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 0.0);
        assert!(rig.toggle_hitch());

        rig.trailer.hitch_angle_rad = 42.0_f64.to_radians();
        let (deg_ok, warn_ok) = rig.articulation_status();
        assert!((deg_ok - 42.0).abs() < 1e-6);
        assert!(!warn_ok, "42 deg articulation should not warn");

        rig.trailer.hitch_angle_rad = 55.0_f64.to_radians();
        let (_, warn_edge) = rig.articulation_status();
        assert!(!warn_edge, "exact 55.0 deg must not trigger > 55 deg warning");

        rig.trailer.hitch_angle_rad = -58.5_f64.to_radians();
        let (deg_warn, warn_hi) = rig.articulation_status();
        assert!((deg_warn + 58.5).abs() < 1e-6);
        assert!(warn_hi, "|angle| > 55 deg must trigger jackknife_warning");

        // Unhitched trailer produces (0.0, false)
        rig.set_hitch_attached(false);
        assert_eq!(rig.articulation_status(), (0.0, false));
    }

    #[test]
    fn camp_deploy_speed_guard_and_drive_throttle_lock() {
        // Solo car without camp fit-out refuses deploy politely
        let solo_desc = VehicleDescriptor::parse_json(include_str!(
            "../../../../data/ewm/vehicles/passat-b7-solo.json"
        ))
        .unwrap();
        let mut solo = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 0.0);
        solo.apply_descriptor(&solo_desc);
        assert!(solo.toggle_camp_deploy().is_err());

        // Passat + Jayco camper supports camp deploy only when speed < 1.0 km/h
        let mut rig = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 0.0);
        rig.enter();
        rig.speed_mps = 3.0; // 10.8 km/h
        assert!(
            rig.toggle_camp_deploy().is_err(),
            "must refuse camp deploy while moving >= 1 km/h"
        );

        rig.speed_mps = 0.0;
        rig.vx = 0.0;
        rig.vz = 0.0;
        assert_eq!(rig.toggle_camp_deploy(), Ok(true));
        assert!(rig.camp_deployed);
        assert_eq!(rig.gear, Gear::Park);

        // Pressing throttle while camp is deployed must stay parked and set friendly message
        let parked_x = rig.x;
        for _ in 0..30 {
            rig.step_with_terrain(
                VehicleInput { throttle: 1.0, ..Default::default() },
                1.0 / 60.0,
                |_, _| 0.0,
                Some(SurfaceType::GrassClearing),
                &[],
            );
        }
        assert!((rig.x - parked_x).abs() < 1e-4, "rig must stay parked while camp deployed");
        assert_eq!(rig.last_drive_block_reason, Some(CAMP_DEPLOY_DRIVE_BLOCK_MSG));

        // Pack camp (K) and verify driving resumes cleanly
        assert_eq!(rig.toggle_camp_deploy(), Ok(false));
        assert!(!rig.camp_deployed);
        for _ in 0..60 {
            rig.step_with_terrain(
                VehicleInput { throttle: 0.9, ..Default::default() },
                1.0 / 60.0,
                |_, _| 0.0,
                Some(SurfaceType::BitumenRoad),
                &[],
            );
        }
        assert!(rig.x > parked_x + 1.0, "rig should drive cleanly after packing camp");
        assert_eq!(rig.last_drive_block_reason, None);
    }

    #[test]
    fn soft_deflect_and_upright_recovery_and_bridge_telemetry_contract() {
        let mut rig = VehicleRig::spawn_at(10.0, 5.0, -FRAC_PI_2, |_, _| 2.0);
        rig.enter();
        assert!(rig.toggle_hitch());
        rig.vx = 10.0;
        rig.vz = 2.0;
        rig.speed_mps = 10.0;

        // Soft deflection pushing west (-X) by 0.4 m
        rig.soft_deflect([-1.0, 0.0], 0.4);
        assert!((rig.x - 9.6).abs() < 1e-6, "position must clear penetration cleanly");
        assert!(rig.vx <= 0.0, "inward velocity into obstacle must be arrested gently");
        assert!(rig.vx.abs() < 2.0, "deflection must be gentle (no violent rebound)");
        assert!(rig.vz.abs() < 2.0, "tangential slide should gently damp");

        // Perturb pitch, roll, height, and trailer angle, then run upright recovery (R)
        rig.pitch_rad = 0.55;
        rig.roll_rad = -0.48;
        rig.y = 6.5;
        rig.trailer.hitch_angle_rad = 1.1;
        rig.trailer.pitch_rad = 0.4;
        rig.trailer.roll_rad = -0.4;
        rig.recover_upright(3.0);

        assert!(rig.pitch_rad.abs() < 1e-9 && rig.roll_rad.abs() < 1e-9);
        assert!(rig.speed_mps.abs() < 1e-9);
        assert!(rig.y > 3.0 && rig.y < 3.5);
        assert!(rig.trailer.hitch_angle_rad.abs() < 1e-9);
        assert!(rig.trailer.pitch_rad.abs() < 1e-9 && rig.trailer.roll_rad.abs() < 1e-9);

        // Polite horn (G)
        assert!(rig.set_horn(true));
        assert!(rig.horn_active);

        // Verify exact window.__webizenVehicleState bridge contract keys
        let snap = rig.telemetry_snapshot(Some("tile-0-0"), [12.5, -4.0]);
        let required_keys = [
            "x",
            "z",
            "y",
            "heading_rad",
            "speed_kmh",
            "gear",
            "surface",
            "driving",
            "hitched",
            "headlights",
            "camera_mode",
            "rig_id",
            "rig_class",
            "trailer_present",
            "trailer_x",
            "trailer_z",
            "trailer_heading_rad",
            "articulation_deg",
            "jackknife_warning",
            "rear_mirror_occluded",
            "grade_percent",
            "coolant_temp_c",
            "oil_temp_c",
            "thermal_warning",
            "camp_deployed",
            "solar_watts",
            "battery_pct",
            "water_pct",
            "active_tile_id",
            "floating_origin_enu",
        ];
        for key in required_keys {
            assert!(
                snap.get(key).is_some(),
                "telemetry_snapshot missing required bridge contract key '{key}'"
            );
        }
        assert_eq!(snap["rig_id"], "passat-b7-jayco");
        assert_eq!(snap["rig_class"], "car-camper-trailer");
        assert_eq!(snap["active_tile_id"], "tile-0-0");
        assert!(matches!(
            snap["surface"].as_str(),
            Some("bitumen" | "gravel" | "grass" | "silt" | "creek_bank" | "water")
        ));
        rig.surface = SurfaceType::BitumenRoad;
        assert_eq!(
            rig.telemetry_snapshot(Some("tile-0-0"), [0.0, 0.0])["surface"],
            "bitumen"
        );
    }

    #[test]
    fn responsive_accel_camp_turn_hill_hold_exit_park_and_water_medium() {
        // P4-02: Responsive 0-50 km/h on grass while towing Jayco trailer (~5-6s)
        let mut tow = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 2.0);
        tow.enter();
        assert!(tow.toggle_hitch());
        for _ in 0..360 {
            tow.step_with_terrain(
                VehicleInput { throttle: 1.0, ..Default::default() },
                1.0 / 60.0,
                |_, _| 2.0,
                Some(SurfaceType::GrassClearing),
                &[],
            );
        }
        let speed_kmh = tow.speed_mps * 3.6;
        assert!(
            speed_kmh >= 45.0,
            "towing on grass should reach ~50 km/h in 6s, got {speed_kmh:.1} km/h"
        );

        // P4-03: Camp-speed 90-degree turn completes in ~2.5-3s
        let mut turner = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 2.0);
        turner.enter();
        turner.vx = 3.0;
        turner.speed_mps = 3.0;
        let mut total_turn_rad = 0.0;
        for _ in 0..180 {
            turner.step_with_terrain(
                VehicleInput { throttle: 0.18, steer: 1.0, ..Default::default() },
                1.0 / 60.0,
                |_, _| 2.0,
                Some(SurfaceType::GrassClearing),
                &[],
            );
            total_turn_rad += turner.yaw_rate.abs() * (1.0 / 60.0);
        }
        let turned_deg = total_turn_rad.to_degrees();
        assert!(
            turned_deg >= 75.0,
            "camp-speed full-lock turn over 3s should turn >= 75 deg, got {turned_deg:.1} deg"
        );

        // P4-04 & P0-10: Steep slope brake/handbrake + exiting Drive mode zeroes speed & holds Park
        let steep_downhill = |x: f64, _z: f64| 10.0 - x * 22.0_f64.to_radians().tan();
        let mut parked = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, steep_downhill);
        parked.enter();
        parked.vx = 6.0;
        parked.speed_mps = 6.0;
        parked.exit();
        assert_eq!(parked.gear, Gear::Park);
        assert!(parked.speed_mps.abs() < 1e-9);
        let exit_x = parked.x;
        for _ in 0..120 {
            parked.step_with_terrain(
                VehicleInput::default(),
                1.0 / 60.0,
                steep_downhill,
                Some(SurfaceType::GrassClearing),
                &[],
            );
        }
        assert!(
            (parked.x - exit_x).abs() < 0.05 && parked.speed_mps.abs() < 0.02,
            "exited car on 22 deg slope must never roll away (dx={:.3}, v={:.3})",
            parked.x - exit_x,
            parked.speed_mps
        );

        // P4-17: Water medium detection (y <= 0.88 m) and hydrodynamic water drag
        let mut wader = VehicleRig::spawn_at(0.0, 0.0, -FRAC_PI_2, |_, _| 0.45);
        wader.enter();
        wader.vx = 10.0;
        wader.speed_mps = 10.0;
        for _ in 0..60 {
            wader.step_with_terrain(
                VehicleInput::default(),
                1.0 / 60.0,
                |_, _| 0.45,
                None,
                &[],
            );
        }
        assert_eq!(wader.surface, SurfaceType::Water);
        assert_eq!(wader.telemetry().surface, "Water");
        assert!(
            wader.speed_mps < 6.0,
            "hydrodynamic water drag should decelerate wading vehicle, got {:.2} m/s",
            wader.speed_mps
        );

        // P4-07: Human-readable display_label()
        assert_eq!(DriveCameraMode::ChaseFollow.display_label(), "Chase");
        assert_eq!(DriveCameraMode::WideTowChase.display_label(), "Wide Tow");
        assert_eq!(DriveCameraMode::BonnetHood.display_label(), "Bonnet");
        assert_eq!(DriveCameraMode::CockpitDriver.display_label(), "Cockpit");
    }
}
