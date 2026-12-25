//! Rhizosphere & Mycelium X-Ray Lens controller (`RhizosphereLensState`) and
//! multi-kingdom `.emf` bio-electric / symbiosis / hydration readout formatter.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::entry::{clean_species_display_name, SpeciesCatalogEntry};
use super::guilds::{is_non_fauna_kingdom, resolve_biosphere_guild, BiosphereGuild};
#[cfg(target_arch = "wasm32")]
use crate::runtime::instances::InstanceState64;
#[cfg(not(target_arch = "wasm32"))]
use super::entry::InstanceState64;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RhizosphereLensState {
    pub active: bool,
    pub ground_opacity: f32,
    pub show_emf_overlay: bool,
}

impl Default for RhizosphereLensState {
    fn default() -> Self {
        Self {
            active: false,
            ground_opacity: 1.0,
            show_emf_overlay: false,
        }
    }
}

impl RhizosphereLensState {
    pub fn toggle(&mut self) -> &Self {
        self.set_active(!self.active, None);
        self
    }

    pub fn set_active(&mut self, active: bool, custom_opacity: Option<f32>) {
        self.active = active;
        if active {
            let op = custom_opacity.unwrap_or(0.28);
            self.ground_opacity = if op.is_finite() {
                op.clamp(0.08, 0.85)
            } else {
                0.28
            };
            self.show_emf_overlay = true;
        } else {
            self.ground_opacity = 1.0;
            self.show_emf_overlay = false;
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RhizosphereLayerPlan {
    pub active_tiers: Vec<&'static str>,
    pub terrain_cutaway: bool,
    pub ground_opacity: f32,
    pub aboveground_url: Option<String>,
    pub rhizosphere_url: Option<String>,
    pub field_emf_url: Option<String>,
}

/// Compute the active `.10d` layers (`rhizosphere` + `aboveground_lod1`) and terrain
/// cutaway opacity for a species under the current [`RhizosphereLensState`].
pub fn compute_rhizosphere_layers(
    lens: &RhizosphereLensState,
    entry: &SpeciesCatalogEntry,
) -> RhizosphereLayerPlan {
    let is_sessile = is_non_fauna_kingdom(&entry.kingdom);
    if lens.active {
        let opacity = if lens.ground_opacity.is_finite() {
            lens.ground_opacity.clamp(0.08, 0.85)
        } else {
            0.28
        };
        if is_sessile {
            RhizosphereLayerPlan {
                active_tiers: vec!["rhizosphere", "aboveground_lod1"],
                terrain_cutaway: true,
                ground_opacity: opacity,
                aboveground_url: entry.aboveground_lod1_url.clone(),
                rhizosphere_url: entry.rhizosphere_url.clone(),
                field_emf_url: if lens.show_emf_overlay {
                    Some(entry.field_emf_url.clone())
                } else {
                    None
                },
            }
        } else {
            RhizosphereLayerPlan {
                active_tiers: vec!["lod0", "lod1", "lod2"],
                terrain_cutaway: true,
                ground_opacity: opacity,
                aboveground_url: entry.lod0_url.clone(),
                rhizosphere_url: None,
                field_emf_url: if lens.show_emf_overlay {
                    Some(entry.field_emf_url.clone())
                } else {
                    None
                },
            }
        }
    } else {
        RhizosphereLayerPlan {
            active_tiers: vec!["lod0", "lod1", "lod2"],
            terrain_cutaway: false,
            ground_opacity: 1.0,
            aboveground_url: entry.lod0_url.clone(),
            rhizosphere_url: None,
            field_emf_url: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RhizosphereEmfReadout {
    pub is_flora: bool,
    pub mycorrhizal_type: String,
    pub carrier_band_hz: String,
    pub dominant_hz: f32,
    pub action_potential_mv: f32,
    pub hydraulic_lift_l_per_day: f32,
    pub glomalin_exudate_mg_c_per_g_day: f32,
    pub phosphorus_flux_umol_per_m2_hr: f32,
    pub nitrogen_flux_umol_per_m2_hr: f32,
    pub summary_text: String,
}

/// Format the `.emf` bio-electric / chemical exudate signaling readout (`0.1-50 Hz`
/// mycelial action potentials, hydraulic lift, glomalin/C/P/N exudate fluxes) for
/// flora, fungi, lichen, bryophyte, and kelp taxa from Q42 traits and `InstanceState64`.
pub fn format_rhizosphere_emf_readout(
    entry: &SpeciesCatalogEntry,
    lens: &RhizosphereLensState,
    state64: &InstanceState64,
) -> RhizosphereEmfReadout {
    let is_sessile = is_non_fauna_kingdom(&entry.kingdom);
    let vigor = if state64.site_vigor.is_finite() {
        state64.site_vigor.clamp(0.25, 2.0)
    } else {
        1.0
    };
    let age = if state64.ontogenetic_age_norm.is_finite() {
        state64.ontogenetic_age_norm.clamp(0.05, 1.0)
    } else {
        0.7
    };
    let moisture_stress = if state64.environmental_stress[1].is_finite() {
        state64.environmental_stress[1].clamp(0.0, 1.0)
    } else {
        0.1
    };
    let soil_stress = if state64.environmental_stress[2].is_finite() {
        state64.environmental_stress[2].clamp(0.0, 1.0)
    } else {
        0.1
    };

    if !is_sessile {
        return RhizosphereEmfReadout {
            is_flora: false,
            mycorrhizal_type: "N/A (fauna organism)".into(),
            carrier_band_hz: "0.1-50 Hz ambient EM".into(),
            dominant_hz: 0.0,
            action_potential_mv: 0.0,
            hydraulic_lift_l_per_day: 0.0,
            glomalin_exudate_mg_c_per_g_day: 0.0,
            phosphorus_flux_umol_per_m2_hr: 0.0,
            nitrogen_flux_umol_per_m2_hr: 0.0,
            summary_text: format!(
                "{} is fauna; switch to a flora/fungi/lichen/bryophyte/kelp taxon to inspect subterranean .10d and .emf fluxes.",
                clean_species_display_name(&entry.vernacular_name)
            ),
        };
    }

    let guild = resolve_biosphere_guild(entry);
    let myco = if !entry.mycorrhizal_type.is_empty() {
        entry.mycorrhizal_type.clone()
    } else {
        match guild {
            BiosphereGuild::FungiSporocarpMycelium => {
                "Common Mycorrhizal Network (CMN) Hartig-net hyphae & glomalin".into()
            }
            BiosphereGuild::LichenSymbiosis => {
                "Dual mycobiont + photobiont symbiosis (foliicolous/saxicolous)".into()
            }
            BiosphereGuild::BryophyteMossLiverwort => {
                "Poikilohydric cushion hydration matrix & endophytic association".into()
            }
            BiosphereGuild::AquaticMacrophyteKelp => {
                "Submerged holdfast & water caustics optical coupling".into()
            }
            _ => "Mycorrhizal / rhizosphere waveguide".to_string(),
        }
    };
    let dominant_hz = (0.4 + 14.2 * vigor * (1.0 - 0.35 * soil_stress)).clamp(0.1, 50.0);
    let action_potential_mv = (14.0 + 28.0 * vigor * (1.0 - 0.25 * moisture_stress)).clamp(5.0, 65.0);
    let hydraulic_lift_l_per_day =
        (6.0 + 54.0 * age * vigor * (0.4 + 0.6 * (1.0 - moisture_stress))).max(0.5);
    let glomalin_exudate_mg_c_per_g_day = (1.2 + 4.8 * vigor * (1.0 - 0.3 * soil_stress)).max(0.1);
    let phosphorus_flux_umol_per_m2_hr = (0.8 + 3.4 * vigor * (0.6 + 0.4 * soil_stress)).max(0.1);
    let nitrogen_flux_umol_per_m2_hr = (1.5 + 6.2 * vigor * (1.0 - 0.2 * moisture_stress)).max(0.1);
    let state_label = if lens.active {
        "X-Ray active (rhizosphere + aboveground_lod1)"
    } else {
        "X-Ray standby (surface LODs)"
    };
    let summary_text = match guild {
        BiosphereGuild::FungiSporocarpMycelium => format!(
            "{state_label} | Zero-chlorophyll chitin sporocarp (chl = 0) | {myco} | 0.1-50 Hz CMN action potentials (peak {dominant_hz:.1} Hz, {action_potential_mv:.1} mV) | Glomalin {glomalin_exudate_mg_c_per_g_day:.2} mg/g/d, P {phosphorus_flux_umol_per_m2_hr:.2} umol/m2/h, N {nitrogen_flux_umol_per_m2_hr:.2} umol/m2/h"
        ),
        BiosphereGuild::LichenSymbiosis => format!(
            "{state_label} | Dual mycobiont + photobiont symbiosis | {myco} | Thallus hydration & 0.1-50 Hz bio-potential (peak {dominant_hz:.1} Hz, {action_potential_mv:.1} mV)"
        ),
        BiosphereGuild::BryophyteMossLiverwort => format!(
            "{state_label} | Poikilohydric cushion hydration ({:.0}% saturation) | {myco} | Hydraulic retention {hydraulic_lift_l_per_day:.1} L/day",
            (1.0 - moisture_stress) * 100.0
        ),
        BiosphereGuild::AquaticMacrophyteKelp => format!(
            "{state_label} | Water caustics optical coupling & buoyant surge | {myco} | Dissolved N {nitrogen_flux_umol_per_m2_hr:.2} umol/m2/h, P {phosphorus_flux_umol_per_m2_hr:.2} umol/m2/h"
        ),
        _ => format!(
            "{state_label} | {myco} | 0.1-50 Hz mycelial action potentials (peak {dominant_hz:.1} Hz, {action_potential_mv:.1} mV) | Hydraulic lift {hydraulic_lift_l_per_day:.1} L/day | Exudates: glomalin/C {glomalin_exudate_mg_c_per_g_day:.2} mg/g/d, P {phosphorus_flux_umol_per_m2_hr:.2} umol/m2/h, N {nitrogen_flux_umol_per_m2_hr:.2} umol/m2/h"
        ),
    };

    RhizosphereEmfReadout {
        is_flora: true,
        mycorrhizal_type: myco,
        carrier_band_hz: "0.1-50 Hz".into(),
        dominant_hz,
        action_potential_mv,
        hydraulic_lift_l_per_day,
        glomalin_exudate_mg_c_per_g_day,
        phosphorus_flux_umol_per_m2_hr,
        nitrogen_flux_umol_per_m2_hr,
        summary_text,
    }
}
