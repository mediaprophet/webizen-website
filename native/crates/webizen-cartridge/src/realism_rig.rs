//! Zero-prompt 36-technique realism rig & 11-guild multi-kingdom biosphere metadata
//! for `webizen.cartridge/v1` cartridges (parity with Webizen AI Synth `v0.0.41.35`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

use serde::{Deserialize, Serialize};

/// Canonical 11-guild multi-kingdom biosphere classification matching Synth `v0.0.41.35`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CartridgeBiosphereGuild {
    #[default]
    AustralianSclerophyll,
    BroadleafDeciduous,
    ConiferNeedle,
    PalmMonocot,
    FernFrond,
    GraminoidGrassSedge,
    FungiSporocarpMycelium,
    LichenSymbiosis,
    BryophyteMossLiverwort,
    AquaticMacrophyteKelp,
    SucculentCam,
}

impl CartridgeBiosphereGuild {
    pub fn from_hint(kingdom: &str, guild: Option<&str>, slug: &str) -> Self {
        if let Some(raw) = guild.map(|s| s.trim().to_ascii_lowercase()) {
            match raw.as_str() {
                "australian_sclerophyll" | "sclerophyll" | "eucalyptus" => {
                    return Self::AustralianSclerophyll;
                }
                "broadleaf_deciduous" | "broadleaf" => return Self::BroadleafDeciduous,
                "conifer_needle" | "conifer" => return Self::ConiferNeedle,
                "palm_monocot" | "palm" => return Self::PalmMonocot,
                "fern_frond" | "fern" => return Self::FernFrond,
                "graminoid_grass_sedge" | "graminoid" | "grass" => {
                    return Self::GraminoidGrassSedge;
                }
                "fungi_sporocarp_mycelium" | "fungi" | "funga" | "mycelium" => {
                    return Self::FungiSporocarpMycelium;
                }
                "lichen_symbiosis" | "lichen" => return Self::LichenSymbiosis,
                "bryophyte_moss_liverwort" | "bryophyte" | "moss" => {
                    return Self::BryophyteMossLiverwort;
                }
                "aquatic_macrophyte_kelp" | "kelp" | "aquatic_macrophyte" => {
                    return Self::AquaticMacrophyteKelp;
                }
                "succulent_cam" | "succulent" => return Self::SucculentCam,
                _ => {}
            }
        }
        let k = kingdom.trim().to_ascii_lowercase();
        let s = slug.trim().to_ascii_lowercase();
        if k == "fungi" || k == "funga" || k.contains("fung") || s.starts_with("omphalotus-") || s.starts_with("mycena-") || s.starts_with("amanita-") || s.starts_with("cortinarius-") || s.starts_with("armillaria-") {
            Self::FungiSporocarpMycelium
        } else if k == "lichen" || s.contains("lichen") || s.starts_with("xanthoparmelia-") {
            Self::LichenSymbiosis
        } else if k == "bryophyte" || s.contains("sphagnum") || s.contains("moss") {
            Self::BryophyteMossLiverwort
        } else if k == "chromista" || k == "kelp" || s.contains("macrocystis") || s.contains("ecklonia") {
            Self::AquaticMacrophyteKelp
        } else if s.contains("fern") || s.starts_with("dicksonia-") || s.starts_with("cyathea-") {
            Self::FernFrond
        } else if s.contains("themeda") || s.contains("poa-") || s.contains("lomandra") {
            Self::GraminoidGrassSedge
        } else if s.contains("livistona") || s.contains("archontophoenix") {
            Self::PalmMonocot
        } else if s.contains("acacia") || s.contains("eucalyptus") || s.contains("corymbia") || s.contains("casuarina") || s.contains("banksia") || s.contains("melaleuca") {
            Self::AustralianSclerophyll
        } else if s.contains("pinus") || s.contains("wollemia") || s.contains("callitris") {
            Self::ConiferNeedle
        } else if s.contains("carpobrotus") || s.contains("succulent") {
            Self::SucculentCam
        } else {
            Self::BroadleafDeciduous
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AustralianSclerophyll => "australian_sclerophyll",
            Self::BroadleafDeciduous => "broadleaf_deciduous",
            Self::ConiferNeedle => "conifer_needle",
            Self::PalmMonocot => "palm_monocot",
            Self::FernFrond => "fern_frond",
            Self::GraminoidGrassSedge => "graminoid_grass_sedge",
            Self::FungiSporocarpMycelium => "fungi_sporocarp_mycelium",
            Self::LichenSymbiosis => "lichen_symbiosis",
            Self::BryophyteMossLiverwort => "bryophyte_moss_liverwort",
            Self::AquaticMacrophyteKelp => "aquatic_macrophyte_kelp",
            Self::SucculentCam => "succulent_cam",
        }
    }

    pub const fn default_wave_matter_preset(self) -> &'static str {
        match self {
            Self::FungiSporocarpMycelium => "fungal_chitin_sporocarp",
            Self::LichenSymbiosis | Self::BryophyteMossLiverwort => "lichen_bryophyte_thallus",
            Self::AquaticMacrophyteKelp => "aquatic_kelp_macrophyte",
            Self::SucculentCam => "succulent_hydrenchyma",
            _ => "foliage_leaf",
        }
    }

    pub const fn has_chlorophyll(self) -> bool {
        !matches!(self, Self::FungiSporocarpMycelium)
    }
}

/// Optional `realism_rig.json` parameters embedded in a cartridge or dropped live onto the deck.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CartridgeRealismRig {
    #[serde(default = "default_rig_schema")]
    pub schema: String,
    #[serde(default)]
    pub techniques_active: u32,
    #[serde(default)]
    pub aces_filmic: bool,
    #[serde(default)]
    pub exposure_ev: f32,
    #[serde(default)]
    pub soft_directional_shadows: bool,
    #[serde(default)]
    pub volumetric_fog_density: f32,
    #[serde(default)]
    pub emissive_bloom_strength: f32,
    #[serde(default)]
    pub water_caustics: bool,
    #[serde(default)]
    pub planar_reflection: bool,
    #[serde(default)]
    pub two_sided_foliage_cutout: bool,
    #[serde(default)]
    pub spherical_cluster_normals: bool,
    #[serde(default)]
    pub wind_vertex_animation: bool,
    #[serde(default)]
    pub txvr_mip_hints: bool,
}

fn default_rig_schema() -> String {
    "synth.realism-rig/v1".to_string()
}

impl Default for CartridgeRealismRig {
    fn default() -> Self {
        Self {
            schema: default_rig_schema(),
            techniques_active: 36,
            aces_filmic: true,
            exposure_ev: 0.0,
            soft_directional_shadows: true,
            volumetric_fog_density: 0.0004,
            emissive_bloom_strength: 0.12,
            water_caustics: true,
            planar_reflection: true,
            two_sided_foliage_cutout: true,
            spherical_cluster_normals: true,
            wind_vertex_animation: true,
            txvr_mip_hints: true,
        }
    }
}

/// Strict bioluminescent fungal token check matching Synth `v0.0.41.35` (`BIOLUM_TOKENS`).
pub fn is_known_bioluminescent_fungus(slug_or_name: &str) -> bool {
    let lower = slug_or_name.trim().to_ascii_lowercase();
    const TOKENS: &[&str] = &[
        "omphalotus",
        "panellus",
        "bioluminescent",
        "luciferin",
        "chlorophos",
    ];
    TOKENS.iter().any(|t| lower.contains(t))
}
