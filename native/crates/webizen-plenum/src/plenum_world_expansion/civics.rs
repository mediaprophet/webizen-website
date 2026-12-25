//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! `civics.au` Counterfactual Zone manifest (`civics-au-zone-manifest.json`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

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
