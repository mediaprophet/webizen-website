//! Webizen Plenum Wave 1 World-Expansion Runtime Manifest Loaders & Queries.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0 (Permissive Commons;
//! UDHR Article 27(2) / ICESCR Article 15(1)(c)).
//!
//! Typed `serde` / `serde_json` loaders and spatial/epoch/audio/civics query
//! surfaces for the five Wave 1 published world-expansion manifests:
//! - `data/ewm/plenum-world-index.json` (`UnifiedWorldIndex`, `SpatialZoneEntry`)
//! - `data/ewm/plenum/era-fleet-descriptors.json` (`EraFleetRegistry`, `EraVehicleDescriptor`)
//! - `data/ewm/plenum/buddy-companion-profile.json` (`BuddyCompanionProfile`)
//! - `data/ewm/plenum/audio-cues.json` (`AudioCueRegistry`)
//! - `data/ewm/plenum/civics-au-zone-manifest.json` (`CivicsCounterfactualZone`)

#![allow(dead_code)]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// WGS84 mean Earth radius in kilometres (IUGG).
pub const EARTH_MEAN_RADIUS_KM: f64 = 6_371.0088;

/// Maximum permitted peak level under the Webizen `AcousticSPLCap` policy (dBFS).
pub const ACOUSTIC_SPL_CAP_MAX_DBFS: f64 = -6.0;

/// Great-circle distance in kilometres between two WGS84 points using the Haversine formula.
pub fn haversine_km(lat1_deg: f64, lon1_deg: f64, lat2_deg: f64, lon2_deg: f64) -> f64 {
    let d_lat = (lat2_deg - lat1_deg).to_radians();
    let d_lon = (lon2_deg - lon1_deg).to_radians();
    let lat1 = lat1_deg.to_radians();
    let lat2 = lat2_deg.to_radians();
    let sin_dlat = (d_lat * 0.5).sin();
    let sin_dlon = (d_lon * 0.5).sin();
    let a = sin_dlat * sin_dlat + lat1.cos() * lat2.cos() * sin_dlon * sin_dlon;
    let c = 2.0 * a.clamp(0.0, 1.0).sqrt().asin();
    EARTH_MEAN_RADIUS_KM * c
}

// ---------------------------------------------------------------------------
// 1. Unified Plenum World Index (`data/ewm/plenum-world-index.json`)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Wgs84Anchor {
    pub lat_deg: f64,
    pub lon_deg: f64,
    #[serde(default)]
    pub alt_m: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HistoricalEpochClock {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub navigator_slug: String,
    #[serde(default)]
    pub navigator_uri: String,
    #[serde(default)]
    pub eras: Vec<String>,
    #[serde(default)]
    pub valid_from_year: i32,
    #[serde(default)]
    pub valid_to_year: i32,
    #[serde(default)]
    pub tick: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WorldIndexSummary {
    #[serde(default)]
    pub total_zones: usize,
    #[serde(default)]
    pub pre_existing_zones: usize,
    #[serde(default)]
    pub expansion_zones: usize,
    #[serde(default)]
    pub removed_bogus_zones: Vec<String>,
    #[serde(default)]
    pub total_assets: usize,
    #[serde(default)]
    pub skl1_rigged_neural_models: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpatialZoneEntry {
    pub zone_id: String,
    #[serde(default)]
    pub zone_uri: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub relative_dir: String,
    #[serde(default)]
    pub zone_category: String,
    #[serde(default)]
    pub region_group: String,
    #[serde(default)]
    pub expansion_packet: Option<String>,
    #[serde(default)]
    pub wave: Option<u32>,
    #[serde(default)]
    pub domain: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub wgs84_anchor: Wgs84Anchor,
    #[serde(default)]
    pub priority_layer: i32,
    #[serde(default)]
    pub stream_radius_m: f64,
    #[serde(default)]
    pub edge_skirt_m: f64,
    #[serde(default)]
    pub hmc_bundles: Vec<String>,
    #[serde(default)]
    pub q42_volumes: Vec<String>,
    #[serde(default)]
    pub legacy_scene_json_present: bool,
    #[serde(default)]
    pub osm_surveyed: bool,
    #[serde(default)]
    pub epoch_tags: Vec<String>,
    #[serde(default)]
    pub publishable_as_is: bool,
    #[serde(default)]
    pub human_review_status: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UnifiedWorldIndex {
    #[serde(default)]
    pub schema: String,
    #[serde(default)]
    pub generated_at_utc: String,
    #[serde(default)]
    pub copyright: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub governance: String,
    #[serde(default)]
    pub enforcement_mode: String,
    #[serde(default)]
    pub human_review_status: String,
    #[serde(default)]
    pub historical_epoch_clock: Option<HistoricalEpochClock>,
    #[serde(default)]
    pub summary: WorldIndexSummary,
    #[serde(default)]
    pub zones: Vec<SpatialZoneEntry>,
}

impl UnifiedWorldIndex {
    pub fn from_json_str(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// Returns all zones within `radius_km` of `(lat_deg, lon_deg)` using Haversine distance,
    /// sorted by ascending distance from the query point.
    pub fn zones_within_radius_km(
        &self,
        lat_deg: f64,
        lon_deg: f64,
        radius_km: f64,
    ) -> Vec<&SpatialZoneEntry> {
        if radius_km < 0.0 || !radius_km.is_finite() {
            return Vec::new();
        }
        let mut hits: Vec<(&SpatialZoneEntry, f64)> = self
            .zones
            .iter()
            .filter_map(|zone| {
                let d_km = haversine_km(
                    lat_deg,
                    lon_deg,
                    zone.wgs84_anchor.lat_deg,
                    zone.wgs84_anchor.lon_deg,
                );
                if d_km <= radius_km {
                    Some((zone, d_km))
                } else {
                    None
                }
            })
            .collect();
        hits.sort_by(|a, b| a.1.total_cmp(&b.1));
        hits.into_iter().map(|(zone, _)| zone).collect()
    }

    /// Returns all zones tagged for `epoch_id` (e.g. `"Pre-2013"`, `"2013-2026"`, `"2027+"`).
    pub fn zones_for_epoch(&self, epoch_id: &str) -> Vec<&SpatialZoneEntry> {
        self.zones
            .iter()
            .filter(|zone| zone.epoch_tags.iter().any(|tag| tag == epoch_id))
            .collect()
    }

    pub fn find_zone(&self, zone_id: &str) -> Option<&SpatialZoneEntry> {
        self.zones.iter().find(|zone| zone.zone_id == zone_id)
    }
}

// ---------------------------------------------------------------------------
// Shared Cotter `.10d` Holographic Asset Reference
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CotterPlacement {
    pub id: String,
    #[serde(default)]
    pub translation: [f64; 3],
    #[serde(default)]
    pub rotation: [f64; 4],
    #[serde(default)]
    pub scale: [f64; 3],
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CotterAssetRef {
    #[serde(default)]
    pub scene_asset_id: String,
    pub cotter_10d_url: String,
    #[serde(default)]
    pub world_expansion_10d_url: String,
    pub sha256: String,
    #[serde(default)]
    pub bytes: u64,
    #[serde(default)]
    pub vertices: u64,
    #[serde(default)]
    pub container_format: String,
    #[serde(default)]
    pub holo_section: String,
    #[serde(default)]
    pub cotter_placements: Vec<CotterPlacement>,
}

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

// ---------------------------------------------------------------------------
// 4. Spatial Audio Cue Registry (`data/ewm/plenum/audio-cues.json`)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AcousticPolicy {
    pub acoustic_spl_cap_dbfs: f64,
    pub narrator_duck_db: f64,
    #[serde(default)]
    pub sample_rate_hz: u32,
    #[serde(default)]
    pub channels: u16,
    #[serde(default)]
    pub bit_depth: u16,
    #[serde(default)]
    pub format: String,
    #[serde(default)]
    pub max_cue_bytes: usize,
    #[serde(default)]
    pub synthesis_provenance: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AudioCueEntry {
    pub id: String,
    pub filename: String,
    pub url: String,
    pub sha256: String,
    #[serde(default)]
    pub bytes: usize,
    #[serde(default)]
    pub duration_s: f64,
    #[serde(default)]
    pub sample_rate_hz: u32,
    #[serde(default)]
    pub channels: u16,
    #[serde(default)]
    pub bit_depth: u16,
    #[serde(rename = "loop", default)]
    pub loop_playback: bool,
    pub peak_dbfs: f64,
    #[serde(default)]
    pub rms_dbfs: f64,
    pub acoustic_spl_cap_dbfs: f64,
    pub narrator_duck_db: f64,
    pub attenuation_radius_m: f64,
    #[serde(default)]
    pub ref_distance_m: f64,
    #[serde(default)]
    pub rolloff_model: String,
    #[serde(default)]
    pub common_name: String,
    #[serde(default)]
    pub species_or_vehicle_slugs: Vec<String>,
    #[serde(default)]
    pub skl1_clip_triggers: Vec<String>,
    #[serde(default)]
    pub activity_window: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedAudioCue<'a> {
    pub cue_id: &'a str,
    pub url: &'a str,
    pub attenuation_radius_m: f64,
    pub acoustic_spl_cap_dbfs: f64,
    pub peak_dbfs: f64,
    pub narrator_duck_db: f64,
    pub loop_playback: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AudioCueRegistry {
    #[serde(default)]
    pub schema: String,
    #[serde(default)]
    pub generated_at: String,
    #[serde(default)]
    pub copyright: String,
    #[serde(default)]
    pub license: String,
    pub acoustic_policy: AcousticPolicy,
    #[serde(default)]
    pub cue_count: usize,
    #[serde(default)]
    pub cues: Vec<AudioCueEntry>,
}

impl AudioCueRegistry {
    pub fn from_json_str(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// Resolves the matching spatial audio cue for a species/vehicle `slug` and `skl1_clip`
    /// trigger, returning its audio URL, attenuation radius, and `AcousticSPLCap` dBFS.
    pub fn resolve_cue(&self, slug: &str, skl1_clip: &str) -> Option<ResolvedAudioCue<'_>> {
        self.cues
            .iter()
            .find(|cue| {
                cue.species_or_vehicle_slugs.iter().any(|s| s == slug)
                    && cue.skl1_clip_triggers.iter().any(|clip| clip == skl1_clip)
            })
            .map(|cue| ResolvedAudioCue {
                cue_id: &cue.id,
                url: &cue.url,
                attenuation_radius_m: cue.attenuation_radius_m,
                acoustic_spl_cap_dbfs: cue.acoustic_spl_cap_dbfs,
                peak_dbfs: cue.peak_dbfs,
                narrator_duck_db: cue.narrator_duck_db,
                loop_playback: cue.loop_playback,
            })
    }

    /// Returns `true` when every cue's peak level and declared `AcousticSPLCap` are at or below
    /// `max_dbfs` (default `-6.0` dBFS).
    pub fn all_within_spl_cap(&self, max_dbfs: f64) -> bool {
        self.acoustic_policy.acoustic_spl_cap_dbfs <= max_dbfs
            && self
                .cues
                .iter()
                .all(|cue| cue.peak_dbfs <= max_dbfs && cue.acoustic_spl_cap_dbfs <= max_dbfs)
    }

    /// Returns `true` when every cue references a canonical `.qac` container URL (zero `.wav` paths).
    pub fn all_canonical_qac_urls(&self) -> bool {
        !self.cues.is_empty()
            && self.cues.iter().all(|cue| {
                cue.filename.ends_with(".qac")
                    && cue.url.ends_with(".qac")
                    && !cue.url.ends_with(".wav")
                    && (cue.url.starts_with("https://raw.githubusercontent.com/intenteco/")
                        || cue.url.starts_with("https://raw.githubusercontent.com/qualia-poiesis/")
                        || cue.url.starts_with("/intenteco/")
                        || cue.url.starts_with("/poiesis/"))
            })
    }
}

// ---------------------------------------------------------------------------
// 5. civics.au Counterfactual Zone (`data/ewm/plenum/civics-au-zone-manifest.json`)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CivicsFiscalInvariant {
    pub id: String,
    pub currency: String,
    pub total_allocation_amount: u64,
    pub cycle_years: u32,
    pub annualised_budget: u64,
    #[serde(default)]
    pub rule: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CivicsSubsystemDetail {
    pub enabled: bool,
    #[serde(default)]
    pub iri: String,
    #[serde(default)]
    pub nominal_voltage_dc: Option<i32>,
    #[serde(default)]
    pub safety_class: Option<String>,
    #[serde(default)]
    pub thermal_storage_celsius: Option<f64>,
    #[serde(default)]
    pub legionella_control_threshold_celsius: Option<f64>,
    #[serde(default)]
    pub standard: Option<String>,
    #[serde(default)]
    pub bay_count: Option<u32>,
    #[serde(default)]
    pub services: Vec<String>,
    #[serde(default)]
    pub kit_assets: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CivicsSubsystemSpec {
    Flag(bool),
    Detailed(CivicsSubsystemDetail),
}

impl CivicsSubsystemSpec {
    pub fn is_enabled(&self) -> bool {
        match self {
            Self::Flag(enabled) => *enabled,
            Self::Detailed(detail) => detail.enabled,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CivicsBranchComparison {
    pub id: String,
    pub branch_code: String,
    pub label: String,
    pub governance_actor_kind: String,
    pub administrative_overhead_ratio: f64,
    pub direct_material_commons_ratio: f64,
    pub durable_physical_asset_retention_ratio: f64,
    pub median_unresolved_need_days: u32,
    pub satisfies_material_dignity_floor: bool,
    #[serde(default)]
    pub subsystems: BTreeMap<String, CivicsSubsystemSpec>,
    #[serde(default)]
    pub summary: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CustodianshipCharterProfile {
    pub id: String,
    pub profile_code: String,
    pub name: String,
    pub custodian_kind: String,
    pub asset_lock: bool,
    pub revert_trigger_enabled: bool,
    #[serde(default)]
    pub governance_model: Option<String>,
    #[serde(default)]
    pub revert_target_charter: Option<String>,
    #[serde(default)]
    pub revert_trigger_condition: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UnHumanRightsInstrument {
    pub code: String,
    pub iri: String,
    pub full_title: String,
    #[serde(default)]
    pub relevant_articles: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CivicsCounterfactualZone {
    #[serde(default)]
    pub schema_version: String,
    pub zone_id: String,
    pub title: String,
    #[serde(default)]
    pub copyright: String,
    pub fiscal_invariant: CivicsFiscalInvariant,
    #[serde(default)]
    pub branches: Vec<CivicsBranchComparison>,
    #[serde(default)]
    pub custodianship_charters: Vec<CustodianshipCharterProfile>,
    #[serde(default)]
    pub un_human_rights_instruments: Vec<UnHumanRightsInstrument>,
}

impl CivicsCounterfactualZone {
    pub fn from_json_str(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    pub fn branch_by_code(&self, branch_code: &str) -> Option<&CivicsBranchComparison> {
        self.branches.iter().find(|b| b.branch_code == branch_code)
    }

    pub fn charter_by_code(&self, profile_code: &str) -> Option<&CustodianshipCharterProfile> {
        self.custodianship_charters
            .iter()
            .find(|c| c.profile_code == profile_code)
    }
}

// ---------------------------------------------------------------------------
// Unit tests against the live Wave 1 published JSON manifests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::{Path, PathBuf};

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
    }

    fn read_manifest(relative_path: &str) -> String {
        let path = repo_root().join(relative_path);
        fs::read_to_string(&path)
            .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()))
    }

    #[test]
    fn loads_unified_world_index_150_zones_and_queries() {
        let raw = read_manifest("data/ewm/plenum-world-index.json");
        let index = UnifiedWorldIndex::from_json_str(&raw).expect("parse plenum-world-index.json");

        assert_eq!(index.zones.len(), 150, "expected 150 spatial zones");
        assert_eq!(index.summary.total_zones, 150);
        assert!(
            index.zones.iter().all(|z| z.zone_id != "__pycache__"),
            "__pycache__ must not appear as a spatial zone"
        );

        // Haversine proximity query around Cotter / Canberra (-35.3247, 148.9438).
        let near_cotter = index.zones_within_radius_km(-35.3247, 148.9438, 30.0);
        assert!(
            !near_cotter.is_empty(),
            "expected zones within 30 km of Cotter anchor"
        );
        let far_south = index.zones_within_radius_km(-89.5, 0.0, 10.0);
        assert!(far_south.is_empty(), "expected no zones at South Pole");

        // Epoch queries across all three HistoricalEpochClock eras.
        for epoch in ["Pre-2013", "2013-2026", "2027+"] {
            let matching = index.zones_for_epoch(epoch);
            assert!(
                !matching.is_empty(),
                "expected zones tagged for epoch {epoch}"
            );
        }
    }

    #[test]
    fn loads_era_fleet_registry_4_vehicles() {
        let raw = read_manifest("data/ewm/plenum/era-fleet-descriptors.json");
        let fleet =
            EraFleetRegistry::from_json_str(&raw).expect("parse era-fleet-descriptors.json");

        assert_eq!(fleet.vehicles.len(), 4, "expected 4 era vehicles");
        assert_eq!(fleet.fleet_count, 4);
        for slug in [
            "peugeot-306-cabriolet-red",
            "subaru-liberty-wagon-1996-white",
            "volvo-xc70-2006-grey",
            "audi-a4-avant-2009-silver",
        ] {
            let vehicle = fleet
                .find_vehicle(slug)
                .unwrap_or_else(|| panic!("missing vehicle {slug}"));
            assert!(vehicle.asset.cotter_10d_url.ends_with(".10d"));
            assert_eq!(vehicle.asset.sha256.len(), 64);
        }
        assert!(fleet.find_vehicle("nonexistent-vehicle").is_none());
    }

    #[test]
    fn loads_buddy_companion_profile_and_sockets() {
        let raw = read_manifest("data/ewm/plenum/buddy-companion-profile.json");
        let buddy =
            BuddyCompanionProfile::from_json_str(&raw).expect("parse buddy-companion-profile.json");

        assert_eq!(buddy.did, "did:q42:companion:buddy");
        assert_eq!(buddy.slug, "canis-lupus-familiaris-border-collie");
        assert!(buddy.cotter_10d_url().ends_with(".10d"));
        assert_eq!(buddy.asset_sha256().len(), 64);

        assert_eq!(buddy.gaze_and_proxemics.greet_radius_m, 12.0);
        assert_eq!(buddy.gaze_and_proxemics.play_radius_m, 6.0);
        assert!(buddy.gaze_and_proxemics.heel_follow_min_m < buddy.gaze_and_proxemics.heel_follow_max_m);

        assert_eq!(buddy.riding_sockets.self_sockets.len(), 3);
        assert_eq!(buddy.riding_sockets.vehicle_mount_sockets.len(), 2);
        assert_eq!(
            buddy
                .mount_socket_for_vehicle("peugeot-306-cabriolet-red")
                .map(|s| s.socket_id.as_str()),
            Some("socket_passenger_buddy")
        );
        assert_eq!(
            buddy
                .mount_socket_for_vehicle("volvo-xc70-2006-grey")
                .map(|s| s.socket_id.as_str()),
            Some("socket_wagon_dog_bay")
        );
    }

    #[test]
    fn loads_audio_cue_registry_8_cues_within_spl_cap() {
        let raw = read_manifest("data/ewm/plenum/audio-cues.json");
        let registry = AudioCueRegistry::from_json_str(&raw).expect("parse audio-cues.json");

        assert_eq!(registry.cues.len(), 8, "expected 8 spatial audio cues");
        assert_eq!(registry.cue_count, 8);
        assert!(
            registry.all_within_spl_cap(ACOUSTIC_SPL_CAP_MAX_DBFS),
            "every audio cue must be <= -6.0 dBFS"
        );
        for cue in &registry.cues {
            assert!(
                cue.peak_dbfs <= ACOUSTIC_SPL_CAP_MAX_DBFS,
                "cue {} peak_dbfs {} exceeds -6.0 dBFS",
                cue.id,
                cue.peak_dbfs
            );
            assert!(
                cue.acoustic_spl_cap_dbfs <= ACOUSTIC_SPL_CAP_MAX_DBFS,
                "cue {} cap {} exceeds -6.0 dBFS",
                cue.id,
                cue.acoustic_spl_cap_dbfs
            );
        }

        assert!(
            registry.all_canonical_qac_urls(),
            "every audio cue must point to a canonical .qac URL with zero .wav paths"
        );

        let magpie = registry
            .resolve_cue("gymnorhina-tibicen", "active")
            .expect("resolve magpie active cue");
        assert_eq!(magpie.cue_id, "magpie-carol");
        assert!(magpie.url.ends_with("/gymnorhina-tibicen-call.qac"));
        assert!(magpie.url.starts_with("https://raw.githubusercontent.com/intenteco/gymnorhina-tibicen/"));
        assert_eq!(magpie.attenuation_radius_m, 45.0);
        assert_eq!(magpie.acoustic_spl_cap_dbfs, -6.0);

        let kookaburra = registry
            .resolve_cue("dacelo-novaeguineae", "active")
            .expect("resolve kookaburra active cue");
        assert!(kookaburra.url.ends_with("/dacelo-novaeguineae-call.qac"));

        let vehicle_idle = registry
            .resolve_cue("peugeot-306-cabriolet-red", "idle")
            .expect("resolve era vehicle idle cue");
        assert_eq!(vehicle_idle.cue_id, "era-car-idle");
        assert!(vehicle_idle.url.ends_with("/peugeot-306-cabriolet-red-idle.qac"));
        assert!(vehicle_idle.loop_playback);
    }

    #[test]
    fn loads_civics_counterfactual_zone_2_branches_4_charters() {
        let raw = read_manifest("data/ewm/plenum/civics-au-zone-manifest.json");
        let zone = CivicsCounterfactualZone::from_json_str(&raw)
            .expect("parse civics-au-zone-manifest.json");

        assert_eq!(zone.branches.len(), 2, "expected 2 civics branches");
        assert_eq!(
            zone.custodianship_charters.len(),
            4,
            "expected 4 custodianship charters"
        );
        assert_eq!(zone.fiscal_invariant.total_allocation_amount, 2_400_000);

        let branch_a = zone
            .branch_by_code("BRANCH-A-ADMIN-LOOP")
            .expect("Branch A present");
        let branch_b = zone
            .branch_by_code("BRANCH-B-COMMUNITY-GROUNDS-AERMP")
            .expect("Branch B present");
        assert!(!branch_a.satisfies_material_dignity_floor);
        assert!(branch_b.satisfies_material_dignity_floor);
        assert!(branch_b.direct_material_commons_ratio > branch_a.direct_material_commons_ratio);
        assert!(branch_b.subsystems.values().all(CivicsSubsystemSpec::is_enabled));

        let conditional = zone
            .charter_by_code("CHARTER-03-CONDITIONAL-CIVIC-HANDOVER")
            .expect("Charter 03 present");
        assert!(conditional.revert_trigger_enabled);
        assert_eq!(
            conditional.revert_target_charter.as_deref(),
            Some("charter:CommunityLandTrust")
        );
    }
}
