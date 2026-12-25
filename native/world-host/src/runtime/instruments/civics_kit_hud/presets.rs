//! `CivicsArtefactCard` model, STEM rule evaluator, and representative kit presets.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::DEFAULT_UNSTREAMED_HMC_SUMMARY;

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
        matches!(self.slug.as_str(), "noticeboard" | "community-noticeboard")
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
