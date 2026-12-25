//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Physical & Architectural Constants
// ---------------------------------------------------------------------------

pub const DEFAULT_EXPLORER_MASS_KG: f64 = 80.0;
pub const DEFAULT_VEHICLE_MASS_KG: f64 = 2_450.0;
pub const DEFAULT_ACTOR_RADIUS_M: f64 = 0.35;
pub const DEFAULT_ACTOR_HEIGHT_M: f64 = 1.75;

pub const DEFAULT_PONTOON_WATERLINE_OFFSET_M: f64 = 0.22;
pub const DEFAULT_PONTOON_PLAYER_SINK_M: f64 = 0.04;
pub const DEFAULT_PONTOON_DECK_SURFACE_OFFSET_M: f64 = 0.50;

pub const DEFAULT_ROOTED_TRUNK_RADIUS_M: f64 = 0.28;
pub const TREE_SWAY_OMEGA_RAD_S: f64 = 3.4;
pub const TREE_SWAY_DAMPING_ZETA: f64 = 0.24;
pub const TREE_BREEZE_AMPLITUDE_RAD: f64 = 0.018;

pub const YIELD_MOORED_MAX_OFFSET_M: f64 = 0.35;

pub const ISO_SKID_BAY_COUNT: u32 = 6;
pub const ISO_SKID_BAY_PITCH_M: f64 = 0.90;

pub const COTTER_RIVER_WATERLINE_Y_M: f64 = 0.24;
pub const WATER_WADE_MIN_DEPTH_M: f64 = 0.15;
pub const WATER_SWIM_MIN_DEPTH_M: f64 = 1.15;

pub const Q42_EMF_MAGIC: [u8; 8] = *b"Q42EMF64";

// ---------------------------------------------------------------------------
// Core Placement, Water, Collision & Mount Enums
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubstrateKind {
    EngineeredPad,
    CompactedGrade,
    SoilFootings,
    SoilRooted,
    SoilBed,
    WaterSurface,
}

impl SubstrateKind {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "engineered_pad" | "engineered-pad" => Some(Self::EngineeredPad),
            "compacted_grade" | "compacted-grade" => Some(Self::CompactedGrade),
            "soil_footings" | "soil-footings" => Some(Self::SoilFootings),
            "soil_rooted" | "soil-rooted" => Some(Self::SoilRooted),
            "soil_bed" | "soil-bed" => Some(Self::SoilBed),
            "water_surface" | "water-surface" => Some(Self::WaterSurface),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::EngineeredPad => "engineered_pad",
            Self::CompactedGrade => "compacted_grade",
            Self::SoilFootings => "soil_footings",
            Self::SoilRooted => "soil_rooted",
            Self::SoilBed => "soil_bed",
            Self::WaterSurface => "water_surface",
        }
    }

    pub const fn placement_rule(self) -> &'static str {
        match self {
            Self::EngineeredPad => "sit_slab_on_grade",
            Self::CompactedGrade => "sit_skid_on_grade",
            Self::SoilFootings => "footings_into_grade",
            Self::SoilRooted => "roots_below_grade_crown_above",
            Self::SoilBed => "bed_on_grade",
            Self::WaterSurface => "float_on_waterline",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaterRelation {
    AboveGrade,
    Afloat,
}

impl WaterRelation {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "above_grade" | "above-grade" => Some(Self::AboveGrade),
            "afloat" => Some(Self::Afloat),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AboveGrade => "above_grade",
            Self::Afloat => "afloat",
        }
    }

    pub const fn buoyancy_rule(self) -> &'static str {
        match self {
            Self::AboveGrade => "none",
            Self::Afloat => "displace",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CollisionResponse {
    StaticStop,
    Breakable,
    RootedSway,
    YieldThenStop,
}

impl CollisionResponse {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "static_stop" | "static-stop" => Some(Self::StaticStop),
            "breakable" => Some(Self::Breakable),
            "rooted_sway" | "rooted-sway" => Some(Self::RootedSway),
            "yield_then_stop" | "yield-then-stop" => Some(Self::YieldThenStop),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::StaticStop => "static_stop",
            Self::Breakable => "breakable",
            Self::RootedSway => "rooted_sway",
            Self::YieldThenStop => "yield_then_stop",
        }
    }

    pub const fn on_impact_rule(self) -> &'static str {
        match self {
            Self::StaticStop => "stop_actor",
            Self::Breakable => "fracture_if_impulse_exceeds_breakImpulseN",
            Self::RootedSway => "sway_then_stop",
            Self::YieldThenStop => "push_then_stop",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MountKind {
    Fixed,
    IsoSkid,
    SkidBay,
}

impl MountKind {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "fixed" => Some(Self::Fixed),
            "iso_skid" | "iso-skid" => Some(Self::IsoSkid),
            "skid_bay" | "skid-bay" => Some(Self::SkidBay),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fixed => "fixed",
            Self::IsoSkid => "iso_skid",
            Self::SkidBay => "skid_bay",
        }
    }

    pub const fn placement_rule(self) -> &'static str {
        match self {
            Self::Fixed => "fixed_in_place",
            Self::IsoSkid => "sit_skid_on_grade_lift_out",
            Self::SkidBay => "seat_in_iso_skid_bay",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CostEstimateSpec {
    pub subject: String,
    pub numeric_value: Option<f64>,
    pub unit: Option<String>,
    pub price_year: Option<i64>,
    pub price_status: Option<String>,
    pub price_basis: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArtefactPhysicsSpec {
    pub subject: String,
    pub slug: String,
    pub label: String,
    pub is_darwinian_taxon: bool,
    pub length_m: Option<f64>,
    pub width_m: Option<f64>,
    pub height_m: Option<f64>,
    pub curb_mass_kg: Option<f64>,
    pub substrate: Option<SubstrateKind>,
    pub water_relation: Option<WaterRelation>,
    pub collision_response: Option<CollisionResponse>,
    pub break_impulse_n: Option<f64>,
    pub mount: Option<MountKind>,
    pub skid_role: Option<String>,
    pub bay_count: Option<u32>,
    pub bay_span: Option<u32>,
    pub bay_pitch_m: Option<f64>,
    pub fits_form_factor: Option<String>,
    pub thermal_export_kw: Option<f64>,
    pub pathway: Option<String>,
    pub product: Option<String>,
    pub feedstock: Option<String>,
    pub taxon_label: Option<String>,
    pub soil_role: Option<String>,
    pub annual_energy_kwh: Option<f64>,
    pub has_component_count: usize,
    pub ports: Vec<String>,
    pub cost_estimates: Vec<CostEstimateSpec>,
    pub animation_clips: Vec<String>,
    pub has_place_binding: bool,
    pub raw_stem_violations: Vec<String>,
    pub trunk_radius_m: f64,
    pub waterline_offset_m: f64,
    pub deck_surface_offset_m: f64,
}

impl Default for ArtefactPhysicsSpec {
    fn default() -> Self {
        Self {
            subject: String::new(),
            slug: String::new(),
            label: String::new(),
            is_darwinian_taxon: false,
            length_m: None,
            width_m: None,
            height_m: None,
            curb_mass_kg: None,
            substrate: None,
            water_relation: None,
            collision_response: None,
            break_impulse_n: None,
            mount: None,
            skid_role: None,
            bay_count: None,
            bay_span: None,
            bay_pitch_m: None,
            fits_form_factor: None,
            thermal_export_kw: None,
            pathway: None,
            product: None,
            feedstock: None,
            taxon_label: None,
            soil_role: None,
            annual_energy_kwh: None,
            has_component_count: 0,
            ports: Vec::new(),
            cost_estimates: Vec::new(),
            animation_clips: Vec::new(),
            has_place_binding: false,
            raw_stem_violations: Vec::new(),
            trunk_radius_m: DEFAULT_ROOTED_TRUNK_RADIUS_M,
            waterline_offset_m: DEFAULT_PONTOON_WATERLINE_OFFSET_M,
            deck_surface_offset_m: DEFAULT_PONTOON_DECK_SURFACE_OFFSET_M,
        }
    }
}
