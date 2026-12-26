//! Cartridge manifest and index data model (`webizen.cartridge/v1`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

use serde::{Deserialize, Serialize};

pub const CARTRIDGE_SCHEMA: &str = "webizen.cartridge/v1";
pub const CARTRIDGE_INDEX_SCHEMA: &str = "webizen.cartridge-index/v1";
pub const YAML_LD_Q42_SCHEMA: &str = "yaml-ld-q42/v2";
pub const YAML_LD_Q42_V21_SCHEMA: &str = "yaml-ld-q42/v2.1";
pub const YAML_LD_Q42_MEDIA_TYPE: &str = "application/yaml-ld-q42";
pub const CANONICAL_CIVICS_NS_PREFIX: &str = "https://ns.civics.au/";
pub const CANONICAL_MULTI_SCALE_LAYERS: [&str; 7] = [
    "L0Continuum",
    "L1RigidArticulatedPgaXpbd",
    "L2SoftBodyFluid",
    "L3MolecularChemical",
    "L4CellularBiological",
    "L5EcologicalGeomorphic",
    "L6QuantumPhysics",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CartridgeKind {
    RealmWorld,
    TerrainCatchment,
    SpeciesPack,
    CharacterAvatar,
    ClinicalAnatomy,
    CelestialPack,
    HistoryExhibit,
    VehicleRig,
    HmcBundle,
    UserOverlay,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CartridgeResourceRef {
    pub id: String,
    pub url: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub bytes: u64,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub optional: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CartridgeAssetSpec {
    pub id: String,
    pub url: String,
    #[serde(default)]
    pub remote_url: Option<String>,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub bytes: u64,
    #[serde(default)]
    pub triangles: u64,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub organ_slug: Option<String>,
    #[serde(default)]
    pub frame_id: Option<String>,
    #[serde(default)]
    pub mesh_id: Option<String>,
    #[serde(default)]
    pub design_did: Option<String>,
    #[serde(default)]
    pub usri: Option<String>,
    #[serde(default)]
    pub authored_radius: Option<f64>,
    #[serde(default)]
    pub scale_from_node_radius: Option<bool>,
    #[serde(default)]
    pub bilateral_pair: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextureDigestEntry {
    pub sha256: String,
    #[serde(default)]
    pub role: u8,
    pub candidates: Vec<String>,
    #[serde(default)]
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CartridgeSpeciesSpec {
    pub taxon_iri: String,
    pub slug: String,
    pub scientific_name: String,
    pub vernacular_name: String,
    pub kingdom: String,
    #[serde(default)]
    pub ecological_zone: String,
    #[serde(default)]
    pub catchment_zone: String,
    #[serde(default)]
    pub locomotion_class: String,
    #[serde(default)]
    pub custodial_country: String,
    #[serde(default)]
    pub mycorrhizal_type: String,
    #[serde(default)]
    pub rhizosphere_signaling: String,
    #[serde(default)]
    pub natural_sway_freq_hz: f32,
    pub url: String,
    #[serde(default)]
    pub remote_url: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub taxon_q42_url: String,
    #[serde(default)]
    pub field_emf_url: String,
    #[serde(default)]
    pub substrate_m64_url: Option<String>,
    #[serde(default)]
    pub call_qac_url: Option<String>,
    #[serde(default)]
    pub call_qac_remote_url: Option<String>,
    #[serde(default)]
    pub call_name: String,
    #[serde(default)]
    pub call_fundamental_hz: f32,
    #[serde(default)]
    pub aboveground_lod1_url: Option<String>,
    #[serde(default)]
    pub rhizosphere_url: Option<String>,
    #[serde(default)]
    pub lod0_url: Option<String>,
    #[serde(default)]
    pub intenteco_repo_url: String,
    #[serde(default)]
    pub hmc_package_url: String,
    #[serde(default)]
    pub biosphere_guild: Option<String>,
    #[serde(default)]
    pub bioluminescent: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CartridgeTemporalPin {
    pub date_label: String,
    pub title: String,
    pub year_start: i64,
    pub year_end: i64,
    pub target_xyz: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub summary: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CartridgeArchivalPlate {
    pub title: String,
    pub url: String,
    pub source: String,
    pub gis_bounds: String,
    pub year: i64,
    pub target_xyz: [f32; 3],
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CartridgeManifest {
    #[serde(default, rename = "@context", skip_serializing_if = "Option::is_none")]
    pub ld_context: Option<serde_json::Value>,
    #[serde(default, rename = "@id", skip_serializing_if = "Option::is_none")]
    pub ld_id: Option<String>,
    #[serde(default, rename = "@type", skip_serializing_if = "Option::is_none")]
    pub ld_type: Option<serde_json::Value>,
    pub schema: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license_policy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maturity_tier: Option<String>,
    pub id: String,
    pub title: String,
    pub version: String,
    pub kind: CartridgeKind,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub multi_scale_layers: Vec<String>,
    #[serde(default)]
    pub origin_wgs84: Option<[f64; 3]>,
    #[serde(default)]
    pub q42_volumes: Vec<CartridgeResourceRef>,
    #[serde(default)]
    pub vibe_scripts: Vec<CartridgeResourceRef>,
    #[serde(default)]
    pub hmc_bundles: Vec<CartridgeResourceRef>,
    #[serde(default)]
    pub assets: Vec<CartridgeAssetSpec>,
    #[serde(default)]
    pub texture_digests: Vec<TextureDigestEntry>,
    #[serde(default)]
    pub species: Vec<CartridgeSpeciesSpec>,
    #[serde(default)]
    pub temporal_events: Vec<CartridgeTemporalPin>,
    #[serde(default)]
    pub archival_plates: Vec<CartridgeArchivalPlate>,
    #[serde(default)]
    pub realism_rig: Option<crate::realism_rig::CartridgeRealismRig>,
    #[serde(default)]
    pub qecp_signature: Option<serde_json::Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CartridgeIndexEntry {
    pub id: String,
    pub title: String,
    pub kind: CartridgeKind,
    pub url: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub default_boot: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CartridgeIndex {
    #[serde(default, rename = "@context", skip_serializing_if = "Option::is_none")]
    pub ld_context: Option<serde_json::Value>,
    #[serde(default, rename = "@id", skip_serializing_if = "Option::is_none")]
    pub ld_id: Option<String>,
    #[serde(default, rename = "@type", skip_serializing_if = "Option::is_none")]
    pub ld_type: Option<serde_json::Value>,
    pub schema: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license_policy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maturity_tier: Option<String>,
    #[serde(default)]
    pub boot_cartridges: Vec<String>,
    #[serde(default)]
    pub available_cartridges: Vec<CartridgeIndexEntry>,
}
