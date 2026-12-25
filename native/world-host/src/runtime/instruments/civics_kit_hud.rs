//! Community Grounds Civics Kit HUD: 5-Epoch Time Viewport, BayBus & STEM Factor Inspector,
//! and People-Led Community Noticeboard (WP-D).
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! Licensed under Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).
//!
//! Zero authored JavaScript. Distinguishes `made:CivicsFacility` (people-led civics) from
//! `civics:CivicAsset` (government-owned civic buildings). Never encodes process recipes,
//! municipal jobs/wage sermons, or unquoted site upgrade claims.

#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::fmt::Write as _;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use web_sys::{Element, HtmlInputElement};

pub const INSPECTOR_ROOT_ID: &str = "webizen-civics-inspector";

pub const EVENT_EPOCH_SELECT: &str = "webizen:epoch-select";
pub const EVENT_HMC_CLIP_CYCLE: &str = "webizen:hmc-clip-cycle";
pub const EVENT_COPY_PLACE_URI: &str = "webizen:copy-place-uri";
pub const EVENT_FOCUS_HMC_SLUG: &str = "webizen:focus-hmc-slug";
pub const EVENT_DECISION_PROPOSE: &str = "webizen:decision-propose";

pub const DEFAULT_UNSTREAMED_HMC_SUMMARY: &str =
    "Catalog metadata ready (0 KiB .hmc payload streamed yet)";

pub const ISO_SKID_BAY_COUNT: u8 = 6;
pub const ISO_SKID_BAY_PITCH_M: f64 = 0.90;

pub const PRICE_HONESTY_LABEL: &str =
    "2026 AUD working-assumption (ex-GST) — not a site quote or Place upgrade claim (requires D08 quote & steward consent)";

/// Five-epoch temporal viewport over a real or staged place.
/// Assets stream matching `.10d` / `.m64` / `.q42` layers per selected epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TimeViewport {
    Palaeo,
    Pastoral,
    Recent,
    #[default]
    Present,
    NearFuture,
}

impl TimeViewport {
    pub const ALL: [TimeViewport; 5] = [
        TimeViewport::Palaeo,
        TimeViewport::Pastoral,
        TimeViewport::Recent,
        TimeViewport::Present,
        TimeViewport::NearFuture,
    ];

    pub fn from_slug(slug: &str) -> Option<Self> {
        let trimmed = slug.trim();
        match trimmed {
            "palaeo" => Some(Self::Palaeo),
            "pastoral" => Some(Self::Pastoral),
            "recent" => Some(Self::Recent),
            "present" => Some(Self::Present),
            "nearFuture" | "near-future" => Some(Self::NearFuture),
            _ => match trimmed.to_ascii_lowercase().as_str() {
                "palaeo" => Some(Self::Palaeo),
                "pastoral" => Some(Self::Pastoral),
                "recent" => Some(Self::Recent),
                "present" => Some(Self::Present),
                "nearfuture" | "near-future" | "near_future" => Some(Self::NearFuture),
                _ => None,
            },
        }
    }

    pub const fn as_slug(&self) -> &'static str {
        match self {
            Self::Palaeo => "palaeo",
            Self::Pastoral => "pastoral",
            Self::Recent => "recent",
            Self::Present => "present",
            Self::NearFuture => "nearFuture",
        }
    }

    pub const fn short_label(&self) -> &'static str {
        match self {
            Self::Palaeo => "~10 kya Country",
            Self::Pastoral => "~1926 Pastoral",
            Self::Recent => "~2016 Recent",
            Self::Present => "2026 Present",
            Self::NearFuture => "~2031 Civics Kit",
        }
    }

    pub const fn bar_chip_label(&self) -> &'static str {
        match self {
            Self::Palaeo => "Epoch: ~10kya",
            Self::Pastoral => "Epoch: ~1926",
            Self::Recent => "Epoch: ~2016",
            Self::Present => "Epoch: 2026",
            Self::NearFuture => "Epoch: ~2031 Kit",
        }
    }

    pub const fn embed_pill_label(&self) -> &'static str {
        match self {
            Self::Palaeo => "~10kya",
            Self::Pastoral => "1926",
            Self::Recent => "2016",
            Self::Present => "2026",
            Self::NearFuture => "~2031",
        }
    }

    pub const fn epistemic_note(&self) -> &'static str {
        match self {
            Self::Palaeo => "~10,000 years ago: Country, watercourse, grassland, no colonial structures. Biosphere and terrain, not this made-world kit.",
            Self::Pastoral => "~1926 pastoral commons: timber rails, unsealed oval, windpump, timber pavilion. No PV, no microgrid.",
            Self::Recent => "~2016 regional showground: sheds, toilets, diesel or grid spur, sports lighting, limited ablutions.",
            Self::Present => "2026 as-found place plus already-built instances. Hypothetical kit upgrades are not claimed until a civics:Place record admits them.",
            Self::NearFuture => "~2031 hypothetical Civics Kit upgrades on the same real place (hot showers, laundry, PV, community battery, microgrid, kitchen, databox, powered bays) — pending D08 quote & steward consent.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum InspectorTab {
    #[default]
    Artefact,
    Noticeboard,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoticeboardEntry {
    pub id: String,
    pub category: String,
    pub title: String,
    pub schedule: String,
    pub detail: String,
    pub facility_slug: String,
}

pub fn default_noticeboard_entries() -> Vec<NoticeboardEntry> {
    vec![
        NoticeboardEntry {
            id: "meal-roster".into(),
            category: "Shared Kitchen".into(),
            title: "Shared Kitchen Meal Roster".into(),
            schedule: "Daily 18:00 · Community Kitchen Block".into(),
            detail: "Evening community cook-up on the solar-supported kitchen block. Neighbours & travellers share prep, wash-up, and garden surplus drop-off.".into(),
            facility_slug: "community-kitchen-block".into(),
        },
        NoticeboardEntry {
            id: "showers-laundry".into(),
            category: "Dignity Bays".into(),
            title: "Solar Shower & Laundry Bays Open".into(),
            schedule: "06:00–21:00 · Ablution & Laundry Blocks".into(),
            detail: "Hot showers and shared washers supplied by rooftop PV + LiFePO4 battery bank; greywater routes into the reed-bed wetland loop.".into(),
            facility_slug: "community-ablution-block".into(),
        },
        NoticeboardEntry {
            id: "tool-roll-lend".into(),
            category: "Commons Workshop".into(),
            title: "Workshop Tool-Roll Lend".into(),
            schedule: "08:00–17:30 · Commons Rig Workshop".into(),
            detail: "Sign-out board for the Solar & Workshop Tool Roll, torque wrenches, tyre inflator, and 12V/48V Anderson continuity checks.".into(),
            facility_slug: "community-noticeboard".into(),
        },
        NoticeboardEntry {
            id: "reed-orchard-bee".into(),
            category: "Ecosystem Loop".into(),
            title: "Reed-Bed & Orchard Working Bee".into(),
            schedule: "Saturday 08:30 · Wetland & Orchard".into(),
            detail: "Check drip lines along the orchard fruit trees, clear wetland intake screens, and top-dress beds with vermicast from the worm farm.".into(),
            facility_slug: "reed-bed-wetland".into(),
        },
        NoticeboardEntry {
            id: "project-connect".into(),
            category: "Community Mesh".into(),
            title: "Project Connect Mesh Node Status".into(),
            schedule: "Online · Off-Grid PV + Radio Mast".into(),
            detail: "Local-first mesh uplink and edge databox active on independent PV + battery; serves offline field guides and noticeboard sync without surveillance tracking.".into(),
            facility_slug: "project-connect-node".into(),
        },
    ]
}

/// Display model populated when a visitor inspects any `poiesis` kit `.hmc`,
/// `eco-intent` tree `.hmc`, or opens the `noticeboard`.
#[derive(Clone, Debug, PartialEq)]
pub struct CivicsArtefactCard {
    pub slug: String,
    pub title: String,
    pub did: String,
    pub entity_class: String,
    pub pathway: String,
    pub substrate: String,
    pub water_relation: String,
    pub collision_response: String,
    pub dimensions_m: [f64; 3],
    pub curb_mass_kg: f64,
    pub mount: String,
    pub bay_info: Option<String>,
    pub thermal_export_kw: Option<f64>,
    pub capex_aud: Option<f64>,
    pub opex_aud_yr: Option<f64>,
    pub annual_energy_kwh: Option<f64>,
    pub animation_clips: Vec<String>,
    pub active_clip: String,
    pub stem_factors: Vec<String>,
    pub stem_violations: Vec<String>,
    pub hmc_range_summary: String,
}

impl CivicsArtefactCard {
    pub fn is_noticeboard(&self) -> bool {
        matches!(
            self.slug.as_str(),
            "noticeboard" | "community-noticeboard"
        )
    }

    /// Cycle to the next animation clip in `animation_clips` and return the new active clip.
    pub fn cycle_clip(&mut self) -> Option<&str> {
        if self.animation_clips.is_empty() {
            return None;
        }
        let next_idx = self
            .animation_clips
            .iter()
            .position(|c| c == &self.active_clip)
            .map(|idx| (idx + 1) % self.animation_clips.len())
            .unwrap_or(0);
        self.active_clip = self.animation_clips[next_idx].clone();
        Some(self.active_clip.as_str())
    }

    /// Evaluates N3Logic-aligned STEM factors and constraint violations from `rules.n3`.
    pub fn evaluate_stem_rules(&mut self) {
        let mut factors = std::mem::take(&mut self.stem_factors);
        let mut violations = std::mem::take(&mut self.stem_violations);

        let mut push_factor = |f: &str| {
            if !factors.iter().any(|existing| existing == f) {
                factors.push(f.to_string());
            }
        };
        let mut push_violation = |v: &str| {
            if !violations.iter().any(|existing| existing == v) {
                violations.push(v.to_string());
            }
        };

        if !self.substrate.is_empty()
            && !self.water_relation.is_empty()
            && !self.collision_response.is_empty()
        {
            push_factor("kit:factorPlacementDeclared");
        }
        if self.curb_mass_kg > 0.0 {
            push_factor("kit:factorMassEnergyDeclared");
        }
        if self.capex_aud.is_some() || self.opex_aud_yr.is_some() {
            push_factor("kit:factorPriceQudt");
        }
        if self.thermal_export_kw.is_some() {
            push_factor("kit:factorThermalBus");
        }
        if self.mount == "iso_skid"
            || self.mount == "skid_bay"
            || self.pathway == "iso_skid_rack"
            || self.bay_info.is_some()
        {
            push_factor("kit:factorBayFit");
        }
        if self.substrate == "water_surface" || self.water_relation == "afloat" {
            push_factor("kit:factorAfloatOnWater");
        }

        match self.pathway.as_str() {
            "syn_diesel" => push_factor("kit:factorSynDieselCompleteness"),
            "crop_materials" => push_factor("kit:factorCropMaterialsOfftake"),
            "fertility" => push_factor("kit:factorFertilityLoop"),
            "water_cycle" => push_factor("kit:factorWaterCycle"),
            _ => {}
        }

        if self.substrate == "water_surface" && self.water_relation != "afloat" {
            push_violation("afloat_required_on_water_surface");
        }
        if self.water_relation == "afloat" && self.substrate != "water_surface" {
            push_violation("water_surface_required_when_afloat");
        }
        if self.mount == "skid_bay" {
            if let Some(info) = &self.bay_info {
                let low = info.to_ascii_lowercase();
                if low.contains("3-bay") || low.contains("span 3") || low.contains("span: 3") {
                    push_violation("bay_span_exceeds_two");
                }
            }
        }

        self.stem_factors = factors;
        self.stem_violations = violations;
    }

    pub fn noticeboard() -> Self {
        let mut card = Self {
            slug: "noticeboard".into(),
            title: "Community Grounds Noticeboard".into(),
            did: "did:q42:design:community-noticeboard".into(),
            entity_class: "made:CivicsFacility".into(),
            pathway: "dignity_grounds".into(),
            substrate: "soil_footings".into(),
            water_relation: "above_grade".into(),
            collision_response: "static_stop".into(),
            dimensions_m: [1.60, 0.35, 2.15],
            curb_mass_kg: 85.0,
            mount: "fixed".into(),
            bay_info: None,
            thermal_export_kw: None,
            capex_aud: Some(4_200.0),
            opex_aud_yr: Some(180.0),
            annual_energy_kwh: Some(40.0),
            animation_clips: vec!["card_flutter".into(), "kiosk_refresh".into()],
            active_clip: "card_flutter".into(),
            stem_factors: Vec::new(),
            stem_violations: Vec::new(),
            hmc_range_summary: DEFAULT_UNSTREAMED_HMC_SUMMARY.into(),
        };
        card.evaluate_stem_rules();
        card
    }

    /// Representative kit presets grounded in `poiesis/_civics_asset_logic.py`.
    pub fn preset(slug: &str) -> Option<Self> {
        let clean = slug.trim();
        let mut card = match clean {
            "noticeboard" | "community-noticeboard" => return Some(Self::noticeboard()),
            "ablution" | "community-ablution-block" => Self {
                slug: "community-ablution-block".into(),
                title: "Community Ablution & Hot Shower Block".into(),
                did: "did:q42:design:community-ablution-block".into(),
                entity_class: "made:CivicsFacility".into(),
                pathway: "dignity_grounds".into(),
                substrate: "engineered_pad".into(),
                water_relation: "above_grade".into(),
                collision_response: "static_stop".into(),
                dimensions_m: [6.06, 2.44, 2.59],
                curb_mass_kg: 18_500.0,
                mount: "fixed".into(),
                bay_info: None,
                thermal_export_kw: None,
                capex_aud: Some(185_000.0),
                opex_aud_yr: Some(9_200.0),
                annual_energy_kwh: Some(4_800.0),
                animation_clips: vec![
                    "solar_thermal_loop".into(),
                    "accessible_door_swing".into(),
                    "hot_water_draw".into(),
                ],
                active_clip: "solar_thermal_loop".into(),
                stem_factors: Vec::new(),
                stem_violations: Vec::new(),
                hmc_range_summary: DEFAULT_UNSTREAMED_HMC_SUMMARY.into(),
            },
            "laundry" | "community-laundry-block" => Self {
                slug: "community-laundry-block".into(),
                title: "Community Solar Laundry Block".into(),
                did: "did:q42:design:community-laundry-block".into(),
                entity_class: "made:CivicsFacility".into(),
                pathway: "dignity_grounds".into(),
                substrate: "engineered_pad".into(),
                water_relation: "above_grade".into(),
                collision_response: "static_stop".into(),
                dimensions_m: [4.20, 2.40, 2.55],
                curb_mass_kg: 6_200.0,
                mount: "fixed".into(),
                bay_info: None,
                thermal_export_kw: None,
                capex_aud: Some(98_000.0),
                opex_aud_yr: Some(5_400.0),
                annual_energy_kwh: Some(7_200.0),
                animation_clips: vec!["washer_cycle".into(), "solar_roof_generation".into()],
                active_clip: "washer_cycle".into(),
                stem_factors: Vec::new(),
                stem_violations: Vec::new(),
                hmc_range_summary: DEFAULT_UNSTREAMED_HMC_SUMMARY.into(),
            },
            "kitchen" | "community-kitchen-block" => Self {
                slug: "community-kitchen-block".into(),
                title: "Shared Community Kitchen Block".into(),
                did: "did:q42:design:community-kitchen-block".into(),
                entity_class: "made:CivicsFacility".into(),
                pathway: "dignity_grounds".into(),
                substrate: "engineered_pad".into(),
                water_relation: "above_grade".into(),
                collision_response: "static_stop".into(),
                dimensions_m: [6.06, 2.44, 2.59],
                curb_mass_kg: 9_800.0,
                mount: "fixed".into(),
                bay_info: None,
                thermal_export_kw: None,
                capex_aud: Some(142_000.0),
                opex_aud_yr: Some(7_800.0),
                annual_energy_kwh: Some(6_100.0),
                animation_clips: vec!["range_hood_draw".into(), "servery_hatch".into()],
                active_clip: "range_hood_draw".into(),
                stem_factors: Vec::new(),
                stem_violations: Vec::new(),
                hmc_range_summary: DEFAULT_UNSTREAMED_HMC_SUMMARY.into(),
            },
            "powered-site-bay" | "community-powered-site-bay" => Self {
                slug: "community-powered-site-bay".into(),
                title: "Powered Site Bay & Bollard".into(),
                did: "did:q42:design:community-powered-site-bay".into(),
                entity_class: "made:CivicsFacility".into(),
                pathway: "dignity_grounds".into(),
                substrate: "engineered_pad".into(),
                water_relation: "above_grade".into(),
                collision_response: "static_stop".into(),
                dimensions_m: [8.00, 4.00, 1.35],
                curb_mass_kg: 4_100.0,
                mount: "fixed".into(),
                bay_info: None,
                thermal_export_kw: None,
                capex_aud: Some(8_900.0),
                opex_aud_yr: Some(420.0),
                annual_energy_kwh: Some(1_800.0),
                animation_clips: vec!["bollard_energize".into(), "greywater_dump".into()],
                active_clip: "bollard_energize".into(),
                stem_factors: Vec::new(),
                stem_violations: Vec::new(),
                hmc_range_summary: DEFAULT_UNSTREAMED_HMC_SUMMARY.into(),
            },
            "skid-iso-20-plant" => Self {
                slug: "skid-iso-20-plant".into(),
                title: "ISO 20ft Skid Rack — Composed Utilities Plant".into(),
                did: "did:q42:design:skid-iso-20-plant".into(),
                entity_class: "made:ComposedPlant".into(),
                pathway: "iso_skid_rack".into(),
                substrate: "compacted_grade".into(),
                water_relation: "above_grade".into(),
                collision_response: "static_stop".into(),
                dimensions_m: [6.06, 2.44, 2.59],
                curb_mass_kg: 6_840.0,
                mount: "iso_skid".into(),
                bay_info: Some(
                    "6 bays (0.90 m pitch) · Compute 0–1, Battery 2–3, Power-Heat 4, Wash 5 · BayBus + End-Wall Thermal/DC/AC/Water".into(),
                ),
                thermal_export_kw: Some(3.6),
                capex_aud: Some(148_500.0),
                opex_aud_yr: Some(6_120.0),
                annual_energy_kwh: Some(15_900.0),
                animation_clips: vec![
                    "twistlock_seat".into(),
                    "bus_live".into(),
                    "heat_recovery_loop".into(),
                ],
                active_clip: "bus_live".into(),
                stem_factors: Vec::new(),
                stem_violations: Vec::new(),
                hmc_range_summary: DEFAULT_UNSTREAMED_HMC_SUMMARY.into(),
            },
            "skid-mod-compute" => Self {
                slug: "skid-mod-compute".into(),
                title: "Skid Bay Module — Edge Compute & Heat Recovery".into(),
                did: "did:q42:design:skid-mod-compute".into(),
                entity_class: "made:SkidBayModule".into(),
                pathway: "iso_skid_rack".into(),
                substrate: "compacted_grade".into(),
                water_relation: "above_grade".into(),
                collision_response: "static_stop".into(),
                dimensions_m: [1.80, 2.20, 2.10],
                curb_mass_kg: 620.0,
                mount: "skid_bay".into(),
                bay_info: Some("2-bay module (fits iso_skid_20, 0.90 m pitch) · BayBus + ThermalBus".into()),
                thermal_export_kw: Some(12.0),
                capex_aud: Some(48_000.0),
                opex_aud_yr: Some(3_600.0),
                annual_energy_kwh: Some(14_000.0),
                animation_clips: vec!["rack_fans".into(), "heat_recovery_loop".into()],
                active_clip: "rack_fans".into(),
                stem_factors: Vec::new(),
                stem_violations: Vec::new(),
                hmc_range_summary: DEFAULT_UNSTREAMED_HMC_SUMMARY.into(),
            },
            "skid-iso-20-synfuel" => Self {
                slug: "skid-iso-20-synfuel".into(),
                title: "ISO 20ft Skid Rack — Composed Syn-Diesel Train".into(),
                did: "did:q42:design:skid-iso-20-synfuel".into(),
                entity_class: "made:ComposedPlant".into(),
                pathway: "syn_diesel".into(),
                substrate: "compacted_grade".into(),
                water_relation: "above_grade".into(),
                collision_response: "static_stop".into(),
                dimensions_m: [6.06, 2.44, 2.59],
                curb_mass_kg: 9_080.0,
                mount: "iso_skid".into(),
                bay_info: Some(
                    "6 bays (0.90 m pitch) · Sand Battery 0–1, Ceramic-H2 2–3, Hydrotreat 4–5 · Blend oil coupled from neighbour skid".into(),
                ),
                thermal_export_kw: Some(-22.0),
                capex_aud: Some(228_000.0),
                opex_aud_yr: Some(9_200.0),
                annual_energy_kwh: Some(7_280.0),
                animation_clips: vec![
                    "thermal_store_charge".into(),
                    "furnace_glow".into(),
                    "diesel_out".into(),
                    "h2_flow".into(),
                ],
                active_clip: "thermal_store_charge".into(),
                stem_factors: Vec::new(),
                stem_violations: Vec::new(),
                hmc_range_summary: DEFAULT_UNSTREAMED_HMC_SUMMARY.into(),
            },
            "skid-iso-20-materials" => Self {
                slug: "skid-iso-20-materials".into(),
                title: "ISO 20ft Skid Rack — Crop Materials Train".into(),
                did: "did:q42:design:skid-iso-20-materials".into(),
                entity_class: "made:ComposedPlant".into(),
                pathway: "crop_materials".into(),
                substrate: "compacted_grade".into(),
                water_relation: "above_grade".into(),
                collision_response: "static_stop".into(),
                dimensions_m: [6.06, 2.44, 2.59],
                curb_mass_kg: 6_400.0,
                mount: "iso_skid".into(),
                bay_info: Some(
                    "6 bays (0.90 m pitch) · Biochar 0–1, Brick Press 2–3, Filament 4–5 · BayBus + ThermalBus".into(),
                ),
                thermal_export_kw: Some(7.0),
                capex_aud: Some(134_000.0),
                opex_aud_yr: Some(4_800.0),
                annual_energy_kwh: Some(3_900.0),
                animation_clips: vec!["biochar_feed".into(), "brick_press".into(), "filament_spool".into()],
                active_clip: "biochar_feed".into(),
                stem_factors: Vec::new(),
                stem_violations: Vec::new(),
                hmc_range_summary: DEFAULT_UNSTREAMED_HMC_SUMMARY.into(),
            },
            "project-connect-node" => Self {
                slug: "project-connect-node".into(),
                title: "Project Connect Off-Grid Mesh Node".into(),
                did: "did:q42:design:project-connect-node".into(),
                entity_class: "made:EnergyAsset".into(),
                pathway: "dignity_grounds".into(),
                substrate: "engineered_pad".into(),
                water_relation: "above_grade".into(),
                collision_response: "static_stop".into(),
                dimensions_m: [1.80, 1.40, 4.60],
                curb_mass_kg: 540.0,
                mount: "fixed".into(),
                bay_info: None,
                thermal_export_kw: None,
                capex_aud: Some(38_500.0),
                opex_aud_yr: Some(980.0),
                annual_energy_kwh: Some(-2_100.0),
                animation_clips: vec!["pv_charge".into(), "radio_beacon".into(), "island_power".into()],
                active_clip: "radio_beacon".into(),
                stem_factors: Vec::new(),
                stem_violations: Vec::new(),
                hmc_range_summary: DEFAULT_UNSTREAMED_HMC_SUMMARY.into(),
            },
            "river-pontoon" => Self {
                slug: "river-pontoon".into(),
                title: "River Landing Pontoon".into(),
                did: "did:q42:design:river-pontoon".into(),
                entity_class: "made:CivicsFacility".into(),
                pathway: "water_cycle".into(),
                substrate: "water_surface".into(),
                water_relation: "afloat".into(),
                collision_response: "yield_then_stop".into(),
                dimensions_m: [4.50, 2.20, 0.55],
                curb_mass_kg: 480.0,
                mount: "fixed".into(),
                bay_info: None,
                thermal_export_kw: None,
                capex_aud: Some(9_200.0),
                opex_aud_yr: Some(240.0),
                annual_energy_kwh: Some(0.0),
                animation_clips: vec!["bob_wave".into(), "mooring_creak".into()],
                active_clip: "bob_wave".into(),
                stem_factors: Vec::new(),
                stem_violations: Vec::new(),
                hmc_range_summary: DEFAULT_UNSTREAMED_HMC_SUMMARY.into(),
            },
            "reed-bed-wetland" => Self {
                slug: "reed-bed-wetland".into(),
                title: "Greywater Reed-Bed Biofiltration Wetland".into(),
                did: "did:q42:design:reed-bed-wetland".into(),
                entity_class: "made:ReedBedWetland".into(),
                pathway: "water_cycle".into(),
                substrate: "soil_bed".into(),
                water_relation: "above_grade".into(),
                collision_response: "static_stop".into(),
                dimensions_m: [10.0, 5.0, 0.90],
                curb_mass_kg: 2_400.0,
                mount: "fixed".into(),
                bay_info: None,
                thermal_export_kw: None,
                capex_aud: Some(14_500.0),
                opex_aud_yr: Some(420.0),
                annual_energy_kwh: Some(110.0),
                animation_clips: vec!["reed_sway".into(), "biofilter_flow".into()],
                active_clip: "reed_sway".into(),
                stem_factors: Vec::new(),
                stem_violations: Vec::new(),
                hmc_range_summary: DEFAULT_UNSTREAMED_HMC_SUMMARY.into(),
            },
            "orchard-fruit-tree" => Self {
                slug: "orchard-fruit-tree".into(),
                title: "Commons Orchard Fruit Tree".into(),
                did: "did:q42:design:orchard-fruit-tree".into(),
                entity_class: "made:CivicsFacility".into(),
                pathway: "fertility".into(),
                substrate: "soil_rooted".into(),
                water_relation: "above_grade".into(),
                collision_response: "rooted_sway".into(),
                dimensions_m: [2.80, 2.80, 3.60],
                curb_mass_kg: 180.0,
                mount: "fixed".into(),
                bay_info: None,
                thermal_export_kw: None,
                capex_aud: Some(95.0),
                opex_aud_yr: Some(18.0),
                annual_energy_kwh: Some(0.0),
                animation_clips: vec!["crown_wind".into(), "fruit_ripen".into(), "root_anchor".into()],
                active_clip: "crown_wind".into(),
                stem_factors: Vec::new(),
                stem_violations: Vec::new(),
                hmc_range_summary: DEFAULT_UNSTREAMED_HMC_SUMMARY.into(),
            },
            _ => return None,
        };
        card.evaluate_stem_rules();
        Some(card)
    }
}

/// Format an honest `.hmc` HTTP byte-range summary from actual streamed byte counters.
pub fn format_hmc_stream_summary(transferred_bytes: u64, total_bundle_bytes: u64) -> String {
    if transferred_bytes == 0 {
        DEFAULT_UNSTREAMED_HMC_SUMMARY.into()
    } else if total_bundle_bytes > 0 {
        format!(
            "Streamed {:.1} KiB of {:.2} MiB .hmc via HTTP 206",
            transferred_bytes as f64 / 1024.0,
            total_bundle_bytes as f64 / (1024.0 * 1024.0),
        )
    } else {
        format!("Streamed {:.1} KiB .hmc payload", transferred_bytes as f64 / 1024.0)
    }
}

/// Read actual dynamic `.hmc` byte counters from `world.receipt["hmc_zone_loader"]`
/// (returning `"Catalog metadata ready (0 KiB .hmc payload streamed yet)"` until bytes stream).
#[cfg(any(target_arch = "wasm32", feature = "qualia-runtime"))]
pub fn hmc_range_summary_from_world_receipt(receipt: &serde_json::Value, slug: &str) -> String {
    let loader = &receipt["hmc_zone_loader"];
    if loader.is_object() {
        let pkg_node = loader
            .get("packages")
            .and_then(|p| p.get(slug))
            .or_else(|| loader.get("by_slug").and_then(|p| p.get(slug)));
        if let Some(pkg) = pkg_node {
            let tx = pkg
                .get("transferred_bytes")
                .or_else(|| pkg.get("streamed_bytes"))
                .or_else(|| pkg.get("bytes"))
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let total = pkg
                .get("total_bundle_bytes")
                .or_else(|| pkg.get("total_bytes"))
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            if tx > 0 {
                return format_hmc_stream_summary(tx, total);
            }
        }
        let tx = loader
            .get("transferred_bytes")
            .or_else(|| loader.get("streamed_bytes"))
            .or_else(|| loader.get("bytes_transferred"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let total = loader
            .get("total_bundle_bytes")
            .or_else(|| loader.get("total_bytes"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        if tx > 0 {
            return format_hmc_stream_summary(tx, total);
        }
    }
    DEFAULT_UNSTREAMED_HMC_SUMMARY.into()
}

thread_local! {
    static CURRENT_EPOCH: Cell<TimeViewport> = const { Cell::new(TimeViewport::Present) };
    static INSPECTOR_OPEN: Cell<bool> = const { Cell::new(false) };
    static INSPECTOR_TAB: Cell<InspectorTab> = const { Cell::new(InspectorTab::Artefact) };
    static ACTIVE_CARD: RefCell<Option<CivicsArtefactCard>> = const { RefCell::new(None) };
    static LAST_PLACE_COPY: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
    static LAST_DECISION_SUMMARY: RefCell<Option<String>> = const { RefCell::new(None) };
    static DECISION_LISTENER_WIRED: Cell<bool> = const { Cell::new(false) };
}

pub fn current_epoch() -> TimeViewport {
    CURRENT_EPOCH.with(Cell::get)
}

pub fn set_epoch(epoch: TimeViewport) {
    CURRENT_EPOCH.with(|c| c.set(epoch));
    #[cfg(target_arch = "wasm32")]
    {
        let detail = serde_json::json!({ "epoch": epoch.as_slug() });
        emit_custom_event_json(EVENT_EPOCH_SELECT, &detail.to_string());
        sync_inspector_dom();
    }
}

/// Set epoch without dispatching a `CustomEvent` (used during initial URL hydration or listener sync).
pub fn set_epoch_silent(epoch: TimeViewport) {
    CURRENT_EPOCH.with(|c| c.set(epoch));
}

pub fn is_inspector_open() -> bool {
    INSPECTOR_OPEN.with(Cell::get)
}

pub fn current_card() -> Option<CivicsArtefactCard> {
    ACTIVE_CARD.with(|c| c.borrow().clone())
}

pub fn current_inspector_tab() -> InspectorTab {
    INSPECTOR_TAB.with(Cell::get)
}

pub fn set_inspector_tab(tab: InspectorTab) {
    INSPECTOR_TAB.with(|t| t.set(tab));
    #[cfg(target_arch = "wasm32")]
    sync_inspector_dom();
}

pub fn open_inspector(mut card: CivicsArtefactCard) {
    card.evaluate_stem_rules();
    let default_tab = if card.is_noticeboard() {
        InspectorTab::Noticeboard
    } else {
        InspectorTab::Artefact
    };
    ACTIVE_CARD.with(|c| *c.borrow_mut() = Some(card));
    INSPECTOR_TAB.with(|t| t.set(default_tab));
    INSPECTOR_OPEN.with(|o| o.set(true));
    #[cfg(target_arch = "wasm32")]
    sync_inspector_dom();
}

pub fn open_noticeboard() {
    open_inspector(CivicsArtefactCard::noticeboard());
}

pub fn open_default_kit_inspector() {
    let card = CivicsArtefactCard::preset("skid-iso-20-plant")
        .unwrap_or_else(CivicsArtefactCard::noticeboard);
    open_inspector(card);
}

pub fn close_inspector() {
    INSPECTOR_OPEN.with(|o| o.set(false));
    #[cfg(target_arch = "wasm32")]
    sync_inspector_dom();
}

pub fn cycle_active_card_clip() -> Option<(String, String)> {
    let res = ACTIVE_CARD.with(|c| {
        let mut guard = c.borrow_mut();
        let card = guard.as_mut()?;
        let next_clip = card.cycle_clip()?.to_string();
        Some((card.slug.clone(), next_clip))
    });
    #[cfg(target_arch = "wasm32")]
    if let Some((ref slug, ref clip)) = res {
        let detail = serde_json::json!({ "slug": slug, "clip": clip });
        emit_custom_event_json(EVENT_HMC_CLIP_CYCLE, &detail.to_string());
        sync_inspector_dom();
    }
    res
}

/// Pure query-parameter parser (avoids requiring `web_sys::UrlSearchParams` feature).
pub fn parse_query_param(search: &str, key: &str) -> Option<String> {
    let stripped = search.strip_prefix('?').unwrap_or(search);
    for pair in stripped.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = match pair.split_once('=') {
            Some((k, v)) => (k, v),
            None => (pair, ""),
        };
        if k == key {
            return Some(v.to_string());
        }
    }
    None
}

/// Canonical `qualia://spatial/webizen/...` semantic Place URI for RDF graphs.
pub fn build_place_uri(manifold: &str, zone: &str, epoch: TimeViewport) -> String {
    let m = sanitize_path_segment(manifold, "m1");
    let z = sanitize_path_segment(zone, "community-grounds");
    format!("qualia://spatial/webizen/{m}/{z}?epoch={}", epoch.as_slug())
}

/// Standard browser-accessible HTTP/HTTPS Place URL (`<origin>/p/<region>/<zone>/?epoch=<epoch>`).
pub fn build_place_http_url(
    origin: &str,
    manifold: &str,
    zone: &str,
    epoch: TimeViewport,
) -> String {
    let base = origin.trim().trim_end_matches('/');
    let base = if base.is_empty() {
        "https://webizen.au"
    } else {
        base
    };
    let raw_m = sanitize_path_segment(manifold, "cotter-corridor");
    let region = match raw_m.as_str() {
        "m1" => "cotter-corridor",
        "m2" => "field-studio",
        "m3" => "heliosphere",
        other => other,
    };
    let z = sanitize_path_segment(zone, "community-grounds");
    format!("{base}/p/{region}/{z}/?epoch={}", epoch.as_slug())
}

/// Standard `dev.civics.au` credentialless iframe embed snippet.
pub fn build_embed_iframe_html(
    origin: &str,
    manifold: &str,
    zone: &str,
    epoch: TimeViewport,
) -> String {
    let base = origin.trim().trim_end_matches('/');
    let base = if base.is_empty() {
        "https://webizen.au"
    } else {
        base
    };
    let m = sanitize_path_segment(manifold, "m1");
    let z = sanitize_path_segment(zone, "community-grounds");
    format!(
        r#"<iframe src="{}/p/{}/{}/?epoch={}&embed=1" credentialless width="100%" height="560" style="border:0;border-radius:12px" allow="fullscreen"></iframe>"#,
        esc_html(base),
        esc_html(&m),
        esc_html(&z),
        epoch.as_slug(),
    )
}

fn sanitize_path_segment(raw: &str, fallback: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect::<String>()
        .to_ascii_lowercase();
    if cleaned.is_empty() {
        fallback.to_string()
    } else {
        cleaned
    }
}

pub fn format_thermal_bus_kw(kw: f64) -> String {
    if !kw.is_finite() {
        return "0.0 kW (BayBus thermal unknown)".into();
    }
    if kw > 0.05 {
        format!("+{kw:.1} kW export waste heat (BayBus / ThermalBus)")
    } else if kw < -0.05 {
        format!("{kw:.1} kW import heat (BayBus / ThermalBus)")
    } else {
        "0.0 kW thermal neutral (BayBus / ThermalBus)".into()
    }
}

/// Net thermal balance across a set of modules coupled via `BayBus` / end-wall `ThermalBus`.
pub fn bay_bus_net_thermal_kw(cards: &[CivicsArtefactCard]) -> f64 {
    cards
        .iter()
        .filter_map(|c| c.thermal_export_kw)
        .filter(|kw| kw.is_finite())
        .sum()
}

pub fn validate_bay_span(bay_span: u8) -> Result<(), &'static str> {
    if bay_span == 0 {
        Err("bay_span_below_one")
    } else if bay_span > 2 {
        Err("bay_span_exceeds_two")
    } else {
        Ok(())
    }
}

pub fn esc_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Copy Place HTTP link & embed snippet (on wasm32, invokes `navigator.clipboard.writeText` when available
/// and emits `webizen:copy-place-uri`). Always returns `(http_url, iframe_html)`.
pub fn trigger_copy_place_uri_and_embed(
    origin: &str,
    manifold: &str,
    zone: &str,
    epoch: TimeViewport,
    slug: Option<&str>,
) -> (String, String) {
    let http_url = build_place_http_url(origin, manifold, zone, epoch);
    let semantic_uri = build_place_uri(manifold, zone, epoch);
    let iframe = build_embed_iframe_html(origin, manifold, zone, epoch);
    LAST_PLACE_COPY.with(|cell| {
        *cell.borrow_mut() = Some((http_url.clone(), iframe.clone()));
    });

    #[cfg(target_arch = "wasm32")]
    {
        let combined = format!("{http_url}\n{iframe}");
        try_clipboard_write(&combined);
        let detail = serde_json::json!({
            "http_url": http_url,
            "uri": semantic_uri,
            "embed": iframe,
            "manifold": manifold,
            "zone": zone,
            "epoch": epoch.as_slug(),
            "slug": slug.unwrap_or(""),
        });
        emit_custom_event_json(EVENT_COPY_PLACE_URI, &detail.to_string());
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (slug, semantic_uri);

    (http_url, iframe)
}

pub fn last_copied_place_pair() -> Option<(String, String)> {
    LAST_PLACE_COPY.with(|c| c.borrow().clone())
}

/// Pure HTML renderer for `#webizen-civics-inspector`.
pub fn render_inspector_html(
    card: &CivicsArtefactCard,
    epoch: TimeViewport,
    tab: InspectorTab,
    copied_embed: Option<&(String, String)>,
) -> String {
    let show_noticeboard = tab == InspectorTab::Noticeboard || card.is_noticeboard();
    let class_badge_bg = if card.entity_class.contains("CivicAsset") {
        "rgba(182, 130, 56, 0.28)"
    } else {
        "rgba(74, 154, 102, 0.34)"
    };
    let class_note = if card.entity_class.contains("CivicAsset") {
        "Government-owned civic asset (`civics:CivicAsset`) — distinct from people-led civics."
    } else {
        "People-led civics infrastructure (`made:CivicsFacility` / made-world kit)."
    };

    let mut out = String::with_capacity(2048);
    let _ = write!(
        out,
        concat!(
            r#"<div style="display:flex;justify-content:space-between;align-items:flex-start;gap:8px;margin-bottom:8px;">"#,
            r#"<div><div style="font-size:11px;text-transform:uppercase;letter-spacing:0.06em;color:#a9bdb0;">Civics Kit Inspector</div>"#,
            r#"<h3 style="margin:2px 0 0 0;font-size:14px;line-height:1.25;color:#f4f7f2;">{}</h3></div>"#,
            r#"<button type="button" data-civics-act="close" style="border:1px solid rgba(255,255,255,0.22);background:transparent;color:#f4f7f2;border-radius:7px;padding:3px 8px;font-size:11px;cursor:pointer;">Close</button>"#,
            r#"</div>"#,
            r#"<div style="display:flex;gap:6px;margin-bottom:8px;">"#,
            r#"<button type="button" data-civics-tab="artefact" aria-selected="{}" style="flex:1;border:1px solid rgba(255,255,255,0.18);background:{};color:#f4f7f2;border-radius:7px;padding:5px 8px;font-size:11.5px;font-weight:600;cursor:pointer;">Artefact &amp; STEM</button>"#,
            r#"<button type="button" data-civics-tab="noticeboard" aria-selected="{}" style="flex:1;border:1px solid rgba(255,255,255,0.18);background:{};color:#f4f7f2;border-radius:7px;padding:5px 8px;font-size:11.5px;font-weight:600;cursor:pointer;">Noticeboard</button>"#,
            r#"</div>"#,
            r#"<div style="display:flex;flex-wrap:wrap;gap:5px;align-items:center;margin-bottom:8px;font-size:11px;">"#,
            r#"<span style="padding:2px 7px;border-radius:999px;background:{};border:1px solid rgba(154,232,179,0.45);font-weight:600;">{}</span>"#,
            r#"<span style="padding:2px 7px;border-radius:999px;background:rgba(255,255,255,0.08);border:1px solid rgba(255,255,255,0.16);">{}</span>"#,
            r#"<span style="color:#a9bdb0;">{}</span>"#,
            r#"</div>"#,
        ),
        esc_html(&card.title),
        if !show_noticeboard { "true" } else { "false" },
        if !show_noticeboard {
            "rgba(74, 154, 102, 0.42)"
        } else {
            "rgba(255, 255, 255, 0.06)"
        },
        if show_noticeboard { "true" } else { "false" },
        if show_noticeboard {
            "rgba(74, 154, 102, 0.42)"
        } else {
            "rgba(255, 255, 255, 0.06)"
        },
        class_badge_bg,
        esc_html(&card.entity_class),
        esc_html(epoch.short_label()),
        esc_html(&card.pathway),
    );

    let _ = write!(
        out,
        r#"<p style="margin:0 0 8px 0;font-size:11px;line-height:1.35;color:#b4c8ba;">{} {}</p>"#,
        esc_html(class_note),
        esc_html(epoch.epistemic_note()),
    );

    if show_noticeboard {
        let notices = default_noticeboard_entries();
        out.push_str(
            r#"<div style="display:flex;flex-direction:column;gap:6px;margin-bottom:8px;">"#,
        );
        for item in &notices {
            let _ = write!(
                out,
                concat!(
                    r#"<div style="border:1px solid rgba(255,255,255,0.14);background:rgba(255,255,255,0.04);border-radius:8px;padding:7px 9px;">"#,
                    r#"<div style="display:flex;justify-content:space-between;gap:6px;font-size:10.5px;color:#9edfb3;font-weight:600;"><span>{}</span><span>{}</span></div>"#,
                    r#"<div style="font-size:12.5px;font-weight:700;color:#f4f7f2;margin:2px 0;">{}</div>"#,
                    r#"<div style="font-size:11px;line-height:1.38;color:#c6d7cb;">{}</div>"#,
                    r#"</div>"#
                ),
                esc_html(&item.category),
                esc_html(&item.schedule),
                esc_html(&item.title),
                esc_html(&item.detail),
            );
        }
        out.push_str("</div>");
    } else {
        let _ = write!(
            out,
            concat!(
                r#"<div style="border:1px solid rgba(255,255,255,0.14);background:rgba(255,255,255,0.04);border-radius:8px;padding:8px 9px;margin-bottom:8px;font-size:11.5px;line-height:1.45;">"#,
                r#"<div><strong>Slug:</strong> <code>{}</code></div>"#,
                r#"<div><strong>DID:</strong> <code style="word-break:break-all;">{}</code></div>"#,
                r#"<div><strong>Placement:</strong> {} · <strong>Water:</strong> {} · <strong>Collision:</strong> {}</div>"#,
                r#"<div><strong>Dimensions:</strong> {:.2} × {:.2} × {:.2} m · <strong>Mass:</strong> {:.0} kg · <strong>Mount:</strong> {}</div>"#,
                r#"</div>"#,
            ),
            esc_html(&card.slug),
            esc_html(&card.did),
            esc_html(&card.substrate),
            esc_html(&card.water_relation),
            esc_html(&card.collision_response),
            card.dimensions_m[0],
            card.dimensions_m[1],
            card.dimensions_m[2],
            card.curb_mass_kg,
            esc_html(&card.mount),
        );

        if card.bay_info.is_some()
            || card.thermal_export_kw.is_some()
            || card.mount == "iso_skid"
            || card.mount == "skid_bay"
        {
            out.push_str(r#"<div style="border:1px solid rgba(154,232,179,0.28);background:rgba(45,108,66,0.18);border-radius:8px;padding:7px 9px;margin-bottom:8px;font-size:11.5px;line-height:1.4;">"#);
            let _ = write!(
                out,
                r#"<div><strong>BayBus Rack:</strong> {} bays @ {:.2} m pitch</div>"#,
                ISO_SKID_BAY_COUNT, ISO_SKID_BAY_PITCH_M
            );
            if let Some(ref info) = card.bay_info {
                let _ = write!(out, r#"<div>{}</div>"#, esc_html(info));
            }
            if let Some(kw) = card.thermal_export_kw {
                let _ = write!(
                    out,
                    r#"<div><strong>ThermalBus:</strong> {}</div>"#,
                    esc_html(&format_thermal_bus_kw(kw))
                );
            }
            out.push_str("</div>");
        }

        if card.capex_aud.is_some()
            || card.opex_aud_yr.is_some()
            || card.annual_energy_kwh.is_some()
        {
            out.push_str(r#"<div style="border:1px solid rgba(255,255,255,0.14);background:rgba(255,255,255,0.04);border-radius:8px;padding:7px 9px;margin-bottom:8px;font-size:11.5px;line-height:1.4;">"#);
            if let Some(capex) = card.capex_aud {
                let _ = write!(out, r#"<div><strong>Capex:</strong> AUD ${:.0}</div>"#, capex);
            }
            if let Some(opex) = card.opex_aud_yr {
                let _ = write!(out, r#"<div><strong>Opex:</strong> AUD ${:.0} / yr</div>"#, opex);
            }
            if let Some(kwh) = card.annual_energy_kwh {
                let note = if kwh < 0.0 { " (net generation)" } else { "" };
                let _ = write!(
                    out,
                    r#"<div><strong>Annual Energy:</strong> {:.0} kWh/yr{}</div>"#,
                    kwh, note
                );
            }
            let _ = write!(
                out,
                r#"<div style="margin-top:3px;font-size:10.5px;color:#d6c79c;">{}</div>"#,
                esc_html(PRICE_HONESTY_LABEL)
            );
            out.push_str("</div>");
        }

        if !card.stem_factors.is_empty() || !card.stem_violations.is_empty() {
            out.push_str(r#"<div style="margin-bottom:8px;font-size:11px;">"#);
            if !card.stem_factors.is_empty() {
                let _ = write!(
                    out,
                    r#"<div class="civics-stem-ok" style="color:#a9bdb0;margin-bottom:3px;"><strong>STEM Factors:</strong> <code>{}</code></div>"#,
                    esc_html(&card.stem_factors.join(", "))
                );
            }
            if !card.stem_violations.is_empty() {
                let _ = write!(
                    out,
                    r#"<div class="civics-stem-warn" style="color:#ffb4a2;background:rgba(160,40,30,0.28);border:1px solid rgba(255,140,120,0.45);border-radius:6px;padding:4px 7px;"><strong>STEM Violations:</strong> <code>{}</code></div>"#,
                    esc_html(&card.stem_violations.join(", "))
                );
            }
            out.push_str("</div>");
        }

        let _ = write!(
            out,
            r#"<div style="font-size:11px;color:#b4c8ba;margin-bottom:8px;"><strong>Active Clip:</strong> <code>{}</code> ({} clips) · {}</div>"#,
            esc_html(if card.active_clip.is_empty() {
                "none"
            } else {
                &card.active_clip
            }),
            card.animation_clips.len(),
            esc_html(&card.hmc_range_summary),
        );
    }

    out.push_str(r#"<div class="civics-uri-row" style="display:flex;flex-wrap:wrap;gap:6px;">"#);
    if !show_noticeboard && !card.animation_clips.is_empty() {
        out.push_str(r#"<button type="button" data-civics-act="cycle-clip" style="flex:1;min-width:130px;border:1px solid rgba(255,255,255,0.22);background:rgba(255,255,255,0.08);color:#f4f7f2;border-radius:8px;padding:6px 9px;font-size:11.5px;font-weight:600;cursor:pointer;">Cycle Animation Clip</button>"#);
    }
    out.push_str(r#"<button type="button" data-civics-act="evaluate-proposal" style="flex:1;min-width:165px;border:1px solid rgba(243,210,133,0.55);background:rgba(210,168,102,0.22);color:#fff6dc;border-radius:8px;padding:6px 9px;font-size:11.5px;font-weight:600;cursor:pointer;">Evaluate Cooperative Proposal</button>"#);
    out.push_str(r#"<button type="button" data-civics-act="copy-place-uri" style="flex:1;min-width:140px;border:1px solid rgba(154,232,179,0.55);background:rgba(74,154,102,0.34);color:#ffffff;border-radius:8px;padding:6px 9px;font-size:11.5px;font-weight:600;cursor:pointer;">Copy Place Link / Embed</button>"#);
    out.push_str("</div>");

    if let Some(summary) = LAST_DECISION_SUMMARY.with(|s| s.borrow().clone()) {
        let _ = write!(
            out,
            r#"<div class="civics-decision-receipt" style="margin-top:8px;padding:7px 9px;border-radius:8px;border:1px solid rgba(154,232,179,0.38);background:rgba(22,58,42,0.45);font-size:11px;line-height:1.4;color:#dff6e7;"><strong>Cooperative Decision Receipt:</strong> {}</div>"#,
            esc_html(&summary),
        );
    }

    if let Some((uri, iframe)) = copied_embed {
        let _ = write!(
            out,
            concat!(
                r#"<div style="margin-top:8px;display:flex;flex-direction:column;gap:4px;font-size:10.5px;color:#a9bdb0;">"#,
                r#"<label>Place HTTP Link</label><input type="text" readonly value="{}" style="width:100%;box-sizing:border-box;border:1px solid rgba(255,255,255,0.18);background:rgba(8,13,11,0.9);color:#f4f7f2;border-radius:6px;padding:4px 6px;font-size:10.5px;">"#,
                r#"<label>dev.civics.au Embed</label><input type="text" readonly value="{}" style="width:100%;box-sizing:border-box;border:1px solid rgba(255,255,255,0.18);background:rgba(8,13,11,0.9);color:#f4f7f2;border-radius:6px;padding:4px 6px;font-size:10.5px;">"#,
                r#"</div>"#
            ),
            esc_html(uri),
            esc_html(iframe),
        );
    }

    out
}

#[cfg(target_arch = "wasm32")]
pub fn emit_custom_event_json(name: &str, detail_json: &str) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(doc) = window.document() else {
        return;
    };
    let Ok(detail_js) = js_sys::JSON::parse(detail_json) else {
        return;
    };
    let Ok(ctor_val) = js_sys::Reflect::get(&window, &"CustomEvent".into()) else {
        return;
    };
    let Ok(ctor) = ctor_val.dyn_into::<js_sys::Function>() else {
        return;
    };
    let init = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&init, &"detail".into(), &detail_js);
    let _ = js_sys::Reflect::set(&init, &"bubbles".into(), &JsValue::TRUE);
    let _ = js_sys::Reflect::set(&init, &"composed".into(), &JsValue::TRUE);
    let args = js_sys::Array::of2(&JsValue::from_str(name), &init);
    if let Ok(ev_val) = js_sys::Reflect::construct(&ctor, &args) {
        if let Ok(ev) = ev_val.dyn_into::<web_sys::Event>() {
            let _ = doc.dispatch_event(&ev);
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn try_clipboard_write(text: &str) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(nav) = js_sys::Reflect::get(&window, &"navigator".into()) else {
        return;
    };
    let Ok(clip) = js_sys::Reflect::get(&nav, &"clipboard".into()) else {
        return;
    };
    if clip.is_undefined() || clip.is_null() {
        return;
    }
    let Ok(write_fn_val) = js_sys::Reflect::get(&clip, &"writeText".into()) else {
        return;
    };
    if let Ok(write_fn) = write_fn_val.dyn_into::<js_sys::Function>() {
        let _ = write_fn.call1(&clip, &JsValue::from_str(text));
    }
}

#[cfg(target_arch = "wasm32")]
fn resolve_live_hmc_range_summary(slug: &str) -> String {
    if let Some(window) = web_sys::window() {
        if let Ok(world_js) = js_sys::Reflect::get(&window, &"__webizenNativeWorld".into()) {
            if !world_js.is_undefined() && !world_js.is_null() {
                if let Ok(json_str) = js_sys::JSON::stringify(&world_js) {
                    if let Some(s) = json_str.as_string() {
                        if let Ok(receipt) = serde_json::from_str::<serde_json::Value>(&s) {
                            let from_receipt = hmc_range_summary_from_world_receipt(&receipt, slug);
                            if from_receipt != DEFAULT_UNSTREAMED_HMC_SUMMARY {
                                return from_receipt;
                            }
                        }
                    }
                }
            }
        }
    }
    let kit_url = format!("/poiesis/{slug}/dist/{slug}.hmc");
    if let Some(pkg) = crate::runtime::hmc_zone_loader::cached_hmc_package(&kit_url) {
        if pkg.transferred_bytes > 0 {
            return format_hmc_stream_summary(pkg.transferred_bytes as u64, pkg.total_bundle_bytes);
        }
    }
    if let Some(zone_pkg) = crate::runtime::hmc_zone_loader::cached_hmc_package(
        "/poiesis/community-grounds-kit/dist/zones/community-grounds.hmc",
    ) {
        if zone_pkg.transferred_bytes > 0 {
            return format_hmc_stream_summary(
                zone_pkg.transferred_bytes as u64,
                zone_pkg.total_bundle_bytes,
            );
        }
    }
    DEFAULT_UNSTREAMED_HMC_SUMMARY.into()
}

#[cfg(target_arch = "wasm32")]
fn ensure_decision_receipt_listener() {
    let already = DECISION_LISTENER_WIRED.with(|w| {
        if w.get() {
            true
        } else {
            w.set(true);
            false
        }
    });
    if already {
        return;
    }
    let Some(win) = web_sys::window() else {
        return;
    };
    let cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
        let Ok(detail) = js_sys::Reflect::get(&e, &"detail".into()) else {
            return;
        };
        if detail.is_undefined() || detail.is_null() {
            return;
        }
        if let Ok(raw) = js_sys::JSON::stringify(&detail) {
            if let Some(s) = raw.as_string() {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&s) {
                    let verdict = v["verdict"].as_str().unwrap_or("Evaluated");
                    let why = v["why"].as_str().unwrap_or("Cooperative decision evaluated.");
                    let gates = v["logic_gates"]
                        .as_array()
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|x| x.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        })
                        .unwrap_or_default();
                    let summary = if gates.is_empty() {
                        format!("{verdict} — {why}")
                    } else {
                        format!("{verdict} [{gates}] — {why}")
                    };
                    LAST_DECISION_SUMMARY.with(|cell| {
                        *cell.borrow_mut() = Some(summary);
                    });
                    sync_inspector_dom();
                }
            }
        }
    });
    let _ = win.add_event_listener_with_callback("webizen:decision-receipt", cb.as_ref().unchecked_ref());
    cb.forget();
}

#[cfg(target_arch = "wasm32")]
pub fn sync_inspector_dom() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(doc) = window.document() else {
        return;
    };
    ensure_decision_receipt_listener();

    let open = is_inspector_open();
    let card_opt = current_card();

    if !open || card_opt.is_none() {
        if let Some(el) = doc.get_element_by_id(INSPECTOR_ROOT_ID) {
            let _ = el.set_attribute("hidden", "");
        }
        return;
    }

    let mut card = card_opt.expect("checked is_some");
    card.hmc_range_summary = resolve_live_hmc_range_summary(&card.slug);

    let root: Element = if let Some(existing) = doc.get_element_by_id(INSPECTOR_ROOT_ID) {
        existing
    } else {
        let Ok(el) = doc.create_element("aside") else {
            return;
        };
        el.set_id(INSPECTOR_ROOT_ID);
        let _ = el.set_attribute("aria-label", "Community Grounds Civics Kit Inspector");
        let Some(body) = doc.body() else {
            return;
        };
        if body.append_child(&el).is_err() {
            return;
        }
        wire_inspector_events(&el);
        el
    };

    let _ = root.remove_attribute("hidden");
    let _ = root.set_attribute(
        "style",
        "position: fixed; left: max(12px, 4%); bottom: 72px; z-index: 11; max-width: min(24rem, calc(100vw - 24px)); max-height: max(220px, calc(100dvh - 180px)); overflow-y: auto; background: rgba(13, 20, 17, 0.94); color: #f3f7f2; border: 1px solid rgba(164, 219, 173, 0.36); border-radius: 12px; padding: 12px 13px; box-shadow: 0 14px 36px rgba(0,0,0,0.48); backdrop-filter: blur(10px); font-family: system-ui, -apple-system, Segoe UI, Roboto, sans-serif;",
    );

    let epoch = current_epoch();
    let tab = current_inspector_tab();
    let copied = last_copied_place_pair();
    root.set_inner_html(&render_inspector_html(&card, epoch, tab, copied.as_ref()));
}

#[cfg(target_arch = "wasm32")]
fn wire_inspector_events(root: &Element) {
    let cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
        let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        if let Ok(Some(inp)) = target.closest("input[readonly]") {
            if let Ok(hi) = inp.dyn_into::<HtmlInputElement>() {
                hi.select();
            }
            return;
        }
        let Ok(Some(btn)) = target.closest("button") else {
            return;
        };
        if let Some(tab) = btn.get_attribute("data-civics-tab") {
            let next = if tab == "noticeboard" {
                InspectorTab::Noticeboard
            } else {
                InspectorTab::Artefact
            };
            set_inspector_tab(next);
            return;
        }
        if let Some(act) = btn.get_attribute("data-civics-act") {
            match act.as_str() {
                "close" => close_inspector(),
                "cycle-clip" => {
                    let _ = cycle_active_card_clip();
                }
                "evaluate-proposal" => {
                    LAST_DECISION_SUMMARY.with(|cell| {
                        *cell.borrow_mut() = Some(
                            "Evaluating cooperative microgrid proposal via SHACL, Deontic & N3 gates…"
                                .into(),
                        );
                    });
                    sync_inspector_dom();
                    let role_payload = serde_json::json!({
                        "pack_id": "civics-welfare",
                        "role_id": "community-steward",
                    });
                    emit_custom_event_json("webizen:role-select", &role_payload.to_string());
                    let slug = current_card().map(|c| c.slug).unwrap_or_default();
                    let proposal = serde_json::json!({
                        "pack_id": "civics-welfare",
                        "scenario_id": "steward-microgrid-repair",
                        "node_id": "audit-prior-record",
                        "choice_id": "consult-and-record-history",
                        "facility_slug": slug,
                    });
                    emit_custom_event_json(EVENT_DECISION_PROPOSE, &proposal.to_string());
                }
                "copy-place-uri" => {
                    let origin = web_sys::window()
                        .and_then(|w| w.location().origin().ok())
                        .unwrap_or_else(|| "https://webizen.au".into());
                    let slug = current_card().map(|c| c.slug);
                    let zone = slug.as_deref().unwrap_or("community-grounds");
                    let _ = trigger_copy_place_uri_and_embed(
                        &origin,
                        "cotter-corridor",
                        zone,
                        current_epoch(),
                        slug.as_deref(),
                    );
                    sync_inspector_dom();
                }
                _ => {}
            }
        }
    });
    let _ = root.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
    cb.forget();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_viewport_slugs_labels_and_epistemic_notes() {
        assert_eq!(TimeViewport::from_slug("palaeo"), Some(TimeViewport::Palaeo));
        assert_eq!(TimeViewport::from_slug("pastoral"), Some(TimeViewport::Pastoral));
        assert_eq!(TimeViewport::from_slug("recent"), Some(TimeViewport::Recent));
        assert_eq!(TimeViewport::from_slug("present"), Some(TimeViewport::Present));
        assert_eq!(
            TimeViewport::from_slug("nearFuture"),
            Some(TimeViewport::NearFuture)
        );
        assert_eq!(
            TimeViewport::from_slug("near-future"),
            Some(TimeViewport::NearFuture)
        );
        assert_eq!(TimeViewport::from_slug("unknown-epoch"), None);

        assert_eq!(TimeViewport::Palaeo.as_slug(), "palaeo");
        assert_eq!(TimeViewport::Pastoral.as_slug(), "pastoral");
        assert_eq!(TimeViewport::Recent.as_slug(), "recent");
        assert_eq!(TimeViewport::Present.as_slug(), "present");
        assert_eq!(TimeViewport::NearFuture.as_slug(), "nearFuture");

        assert_eq!(TimeViewport::Palaeo.short_label(), "~10 kya Country");
        assert_eq!(TimeViewport::Pastoral.short_label(), "~1926 Pastoral");
        assert_eq!(TimeViewport::Recent.short_label(), "~2016 Recent");
        assert_eq!(TimeViewport::Present.short_label(), "2026 Present");
        assert_eq!(TimeViewport::NearFuture.short_label(), "~2031 Civics Kit");

        for vp in TimeViewport::ALL {
            assert!(!vp.epistemic_note().is_empty());
        }

        set_epoch(TimeViewport::NearFuture);
        assert_eq!(current_epoch(), TimeViewport::NearFuture);
        set_epoch(TimeViewport::Present);
        assert_eq!(current_epoch(), TimeViewport::Present);
    }

    #[test]
    fn stem_rules_flag_water_surface_and_bay_span_violations() {
        let mut pontoon = CivicsArtefactCard::preset("river-pontoon").expect("pontoon preset");
        assert!(pontoon.stem_violations.is_empty());
        assert!(pontoon
            .stem_factors
            .iter()
            .any(|f| f == "kit:factorAfloatOnWater"));

        pontoon.water_relation = "above_grade".into();
        pontoon.evaluate_stem_rules();
        assert!(pontoon
            .stem_violations
            .iter()
            .any(|v| v == "afloat_required_on_water_surface"));

        let mut compute = CivicsArtefactCard::preset("skid-mod-compute").expect("compute preset");
        assert!(compute.stem_violations.is_empty());
        compute.bay_info = Some("3-bay module oversize".into());
        compute.evaluate_stem_rules();
        assert!(compute
            .stem_violations
            .iter()
            .any(|v| v == "bay_span_exceeds_two"));

        assert_eq!(validate_bay_span(1), Ok(()));
        assert_eq!(validate_bay_span(2), Ok(()));
        assert_eq!(validate_bay_span(3), Err("bay_span_exceeds_two"));
    }

    #[test]
    fn bay_bus_thermal_net_and_clip_cycling_work() {
        let compute = CivicsArtefactCard::preset("skid-mod-compute").unwrap();
        let plant = CivicsArtefactCard::preset("skid-iso-20-plant").unwrap();
        let synfuel = CivicsArtefactCard::preset("skid-iso-20-synfuel").unwrap();
        let net = bay_bus_net_thermal_kw(&[compute.clone(), synfuel]);
        assert!((net - (-10.0)).abs() < 1e-6);
        assert!(format_thermal_bus_kw(12.0).contains("export waste heat"));
        assert!(format_thermal_bus_kw(-22.0).contains("import heat"));
        assert!(plant.bay_info.as_deref().unwrap_or("").contains("0.90 m"));

        let mut card = compute;
        assert_eq!(card.active_clip, "rack_fans");
        assert_eq!(card.cycle_clip(), Some("heat_recovery_loop"));
        assert_eq!(card.cycle_clip(), Some("rack_fans"));
    }

    #[test]
    fn noticeboard_and_price_honesty_render_cleanly() {
        let board = CivicsArtefactCard::noticeboard();
        assert!(board.is_noticeboard());
        let html = render_inspector_html(&board, TimeViewport::NearFuture, InspectorTab::Noticeboard, None);
        assert!(html.contains("Shared Kitchen Meal Roster"));
        assert!(html.contains("Solar Shower &amp; Laundry Bays Open"));
        assert!(html.contains("Workshop Tool-Roll Lend"));
        assert!(html.contains("Reed-Bed &amp; Orchard Working Bee"));
        assert!(html.contains("Project Connect Mesh Node Status"));

        let ablution = CivicsArtefactCard::preset("ablution").unwrap();
        let artefact_html =
            render_inspector_html(&ablution, TimeViewport::Present, InspectorTab::Artefact, None);
        assert!(artefact_html.contains(&esc_html(PRICE_HONESTY_LABEL)));
        assert!(artefact_html.contains("made:CivicsFacility"));
        assert!(artefact_html.contains(DEFAULT_UNSTREAMED_HMC_SUMMARY));
        assert!(artefact_html.contains("Evaluate Cooperative Proposal"));
        assert!(artefact_html.contains("data-civics-act=\"evaluate-proposal\""));
        assert_eq!(format_hmc_stream_summary(0, 39_531_315), DEFAULT_UNSTREAMED_HMC_SUMMARY);
        assert!(format_hmc_stream_summary(145_408, 39_531_315).contains("142.0 KiB"));
        assert!(format_hmc_stream_summary(145_408, 39_531_315).contains("HTTP 206"));

        #[cfg(any(target_arch = "wasm32", feature = "qualia-runtime"))]
        {
            let empty_receipt = serde_json::json!({});
            assert_eq!(
                hmc_range_summary_from_world_receipt(&empty_receipt, "community-ablution-block"),
                DEFAULT_UNSTREAMED_HMC_SUMMARY
            );
            let live_receipt = serde_json::json!({
                "hmc_zone_loader": {
                    "packages": {
                        "community-ablution-block": {
                            "transferred_bytes": 145_408,
                            "total_bundle_bytes": 39_531_315
                        }
                    }
                }
            });
            let live_summary =
                hmc_range_summary_from_world_receipt(&live_receipt, "community-ablution-block");
            assert!(live_summary.contains("142.0 KiB"));
            assert!(live_summary.contains("HTTP 206"));
        }
    }

    #[test]
    fn place_uri_embed_builder_and_query_parser() {
        assert_eq!(parse_query_param("?embed=1&epoch=nearFuture", "embed").as_deref(), Some("1"));
        assert_eq!(
            parse_query_param("?embed=1&epoch=nearFuture", "epoch").as_deref(),
            Some("nearFuture")
        );
        assert_eq!(parse_query_param("?embed=10", "embed").as_deref(), Some("10"));

        let uri = build_place_uri("M1", "community-grounds", TimeViewport::NearFuture);
        assert_eq!(
            uri,
            "qualia://spatial/webizen/m1/community-grounds?epoch=nearFuture"
        );
        let http_url = build_place_http_url(
            "https://webizen.au/",
            "cotter-corridor",
            "community-grounds",
            TimeViewport::NearFuture,
        );
        assert_eq!(
            http_url,
            "https://webizen.au/p/cotter-corridor/community-grounds/?epoch=nearFuture"
        );
        let local_http_url = build_place_http_url(
            "http://localhost:8787",
            "cotter-corridor",
            "community-grounds",
            TimeViewport::Present,
        );
        assert_eq!(
            local_http_url,
            "http://localhost:8787/p/cotter-corridor/community-grounds/?epoch=present"
        );
        let iframe = build_embed_iframe_html(
            "https://webizen.au/",
            "M1",
            "community-grounds",
            TimeViewport::NearFuture,
        );
        assert!(iframe.contains("https://webizen.au/p/m1/community-grounds/?epoch=nearFuture&embed=1"));
        assert!(iframe.contains("credentialless"));
        assert!(iframe.contains(r#"allow="fullscreen""#));
    }

    #[test]
    fn policy_no_banned_tokens_or_wage_sermons_in_civics_kit_hud() {
        let banned_vocab = [
            concat!("tes", "la"),
            concat!("space", "x"),
            concat!("el", "on"),
            concat!("sover", "eign"),
            concat!("wages", "remainnecessary"),
        ];
        let mut corpus = String::new();
        corpus.push_str(PRICE_HONESTY_LABEL);
        for vp in TimeViewport::ALL {
            corpus.push(' ');
            corpus.push_str(vp.short_label());
            corpus.push(' ');
            corpus.push_str(vp.epistemic_note());
        }
        for n in default_noticeboard_entries() {
            corpus.push(' ');
            corpus.push_str(&n.title);
            corpus.push(' ');
            corpus.push_str(&n.detail);
        }
        for slug in [
            "noticeboard",
            "ablution",
            "laundry",
            "kitchen",
            "powered-site-bay",
            "skid-iso-20-plant",
            "skid-mod-compute",
            "skid-iso-20-synfuel",
            "skid-iso-20-materials",
            "project-connect-node",
            "river-pontoon",
            "reed-bed-wetland",
            "orchard-fruit-tree",
        ] {
            let card = CivicsArtefactCard::preset(slug).unwrap();
            corpus.push_str(&render_inspector_html(
                &card,
                TimeViewport::NearFuture,
                InspectorTab::Artefact,
                None,
            ));
        }
        let low = corpus.to_ascii_lowercase();
        for needle in banned_vocab {
            assert!(!low.contains(needle), "banned token {needle} found");
        }
    }
}
