//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Era Fleet Descriptors (`era-fleet-descriptors.json`) and Buddy Companion Profile (`buddy-companion-profile.json`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::CotterAssetRef;

// ---------------------------------------------------------------------------
// 2. Era Fleet Descriptors (`data/ewm/plenum/era-fleet-descriptors.json`)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct VehicleDimensionsAndMass {
    pub length_m: f64,
    pub width_m: f64,
    pub height_m: f64,
    pub wheelbase_m: f64,
    pub track_width_m: f64,
    pub ground_clearance_m: f64,
    pub tyre_radius_m: f64,
    pub mass_kg: f64,
    #[serde(default)]
    pub ground_contact: String,
    #[serde(default)]
    pub height_roof_up_m: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AckermannSteeringSpec {
    #[serde(default)]
    pub geometry: String,
    pub max_outer_wheel_deg: f64,
    pub max_inner_wheel_deg: f64,
    pub max_outer_wheel_rad: f64,
    pub max_inner_wheel_rad: f64,
    pub min_turning_radius_m: f64,
    pub kerb_to_kerb_diameter_m: f64,
    pub steering_wheel_lock_to_lock_turns: f64,
    pub high_speed_steer_clamp_deg_at_100kmh: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DrivableDynamicsSpec {
    pub max_speed_kmh: f64,
    pub power_kw: f64,
    pub suspension_travel_m: f64,
    pub interact_radius_m: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TowHitchSpec {
    pub equipped: bool,
    #[serde(default)]
    pub braked_capacity_kg: u32,
    #[serde(default)]
    pub unbraked_capacity_kg: u32,
    #[serde(default)]
    pub ball_download_kg: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct VehicleSocketSpec {
    pub supported: bool,
    #[serde(default)]
    pub local_position_m: Option<[f64; 3]>,
    #[serde(default)]
    pub facing: Option<String>,
    #[serde(default)]
    pub seat_role: Option<String>,
    #[serde(default)]
    pub companion_pose: Option<String>,
    #[serde(default)]
    pub requires_tailgate_for_boarding: Option<bool>,
    #[serde(default)]
    pub braked_capacity_kg: Option<u32>,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EraVehicleDescriptor {
    pub slug: String,
    pub era_order: u32,
    pub title: String,
    pub make: String,
    pub model: String,
    pub era_year: u16,
    #[serde(default)]
    pub body_style: String,
    #[serde(default)]
    pub paint: String,
    #[serde(default)]
    pub market: String,
    #[serde(default)]
    pub drive_hand: String,
    #[serde(default)]
    pub drivetrain: String,
    #[serde(default)]
    pub non_violent: bool,
    pub asset: CotterAssetRef,
    pub dimensions_and_mass: VehicleDimensionsAndMass,
    pub ackermann_steering: AckermannSteeringSpec,
    pub drivable_dynamics: DrivableDynamicsSpec,
    pub tow_hitch: TowHitchSpec,
    #[serde(default)]
    pub sockets: BTreeMap<String, VehicleSocketSpec>,
    #[serde(default)]
    pub coachbuilder: Option<String>,
    #[serde(default)]
    pub generation: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EraFleetRegistry {
    #[serde(default)]
    pub schema: String,
    #[serde(default)]
    pub collection_schema: String,
    #[serde(default)]
    pub generated_at: String,
    #[serde(default)]
    pub copyright: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub fleet_count: usize,
    #[serde(default)]
    pub default_companion_did: String,
    #[serde(default)]
    pub default_driver_socket: String,
    #[serde(default)]
    pub behaviour_ruleset_n3: String,
    #[serde(default)]
    pub vehicles: Vec<EraVehicleDescriptor>,
}

impl EraFleetRegistry {
    pub fn from_json_str(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    pub fn find_vehicle(&self, slug: &str) -> Option<&EraVehicleDescriptor> {
        self.vehicles.iter().find(|vehicle| vehicle.slug == slug)
    }
}

// ---------------------------------------------------------------------------
// 3. Buddy Companion Profile (`data/ewm/plenum/buddy-companion-profile.json`)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BuddyProxemics {
    #[serde(default)]
    pub gaze_origin_socket: String,
    #[serde(default)]
    pub gaze_max_yaw_deg: f64,
    #[serde(default)]
    pub gaze_max_pitch_deg: f64,
    pub gaze_engage_radius_m: f64,
    pub eye_lock_radius_m: f64,
    pub greet_radius_m: f64,
    pub play_radius_m: f64,
    pub heel_follow_min_m: f64,
    pub heel_follow_max_m: f64,
    pub camp_perimeter_trot_radius_m: f64,
    pub vehicle_board_prompt_radius_m: f64,
    #[serde(default)]
    pub camp_settle_idle_timeout_s: f64,
    #[serde(default)]
    pub activity_window: String,
    #[serde(default)]
    pub home_anchor: String,
    #[serde(default)]
    pub behaviour_ruleset_n3: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BuddySelfSocket {
    pub id: String,
    #[serde(default)]
    pub iri: String,
    #[serde(default)]
    pub local_position_m: [f64; 3],
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BuddyVehicleMountSocket {
    pub socket_id: String,
    #[serde(default)]
    pub nla_pose: String,
    #[serde(default)]
    pub skl1_clip: String,
    #[serde(default)]
    pub morph_cue: String,
    #[serde(default)]
    pub compatible_vehicles: Vec<String>,
    #[serde(default)]
    pub priority_for: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BuddyRidingSockets {
    #[serde(default)]
    pub self_sockets: Vec<BuddySelfSocket>,
    #[serde(default)]
    pub vehicle_mount_sockets: Vec<BuddyVehicleMountSocket>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BuddyCompanionProfile {
    #[serde(default)]
    pub schema: String,
    #[serde(default)]
    pub copyright: String,
    #[serde(default)]
    pub license: String,
    #[serde(rename = "companion_did")]
    pub did: String,
    pub slug: String,
    #[serde(default)]
    pub taxon_iri: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub scientific_name: String,
    #[serde(default)]
    pub vernacular_name: String,
    #[serde(default)]
    pub domestication_status: String,
    #[serde(default)]
    pub non_violent: bool,
    pub asset: CotterAssetRef,
    pub gaze_and_proxemics: BuddyProxemics,
    pub riding_sockets: BuddyRidingSockets,
    #[serde(default)]
    pub triggers: Vec<String>,
}

impl BuddyCompanionProfile {
    pub fn from_json_str(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    pub fn cotter_10d_url(&self) -> &str {
        &self.asset.cotter_10d_url
    }

    pub fn asset_sha256(&self) -> &str {
        &self.asset.sha256
    }

    /// Selects Buddy's priority mount socket for a given vehicle slug, falling back to any
    /// compatible socket if no explicit priority socket is declared.
    pub fn mount_socket_for_vehicle(&self, vehicle_slug: &str) -> Option<&BuddyVehicleMountSocket> {
        self.riding_sockets
            .vehicle_mount_sockets
            .iter()
            .find(|s| s.priority_for.iter().any(|v| v == vehicle_slug))
            .or_else(|| {
                self.riding_sockets
                    .vehicle_mount_sockets
                    .iter()
                    .find(|s| s.compatible_vehicles.iter().any(|v| v == vehicle_slug))
            })
    }
}
