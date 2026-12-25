//! World-pack schema data types, roles, stations, scenarios, and choices.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

/// Canonical schema identifier required by `schemas/open-world/world-pack.schema.json`.
pub const WORLD_PACK_SCHEMA: &str = "webizen.world-pack/v1";

/// Maximum speed (km/h) considered parked for station/camp activation gates (`< 1 km/h`).
pub const PARKED_MAX_SPEED_KMH: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PackCategory {
    CivicsWelfare,
    QualiadbShowcase,
    EcopunkBiosphere,
    FreeRoam,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RolePerspective {
    PersonRebuilding,
    CouncilOfficer,
    CommunitySteward,
    Researcher,
    Visitor,
}

impl RolePerspective {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::PersonRebuilding => "person-rebuilding",
            Self::CouncilOfficer => "council-officer",
            Self::CommunitySteward => "community-steward",
            Self::Researcher => "researcher",
            Self::Visitor => "visitor",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StationKind {
    CommunityGroundBay,
    CouncilChambers,
    WorkshopRepair,
    QualiadbSparql,
    QualiadbShacl,
    QualiadbDigitalTwin,
    #[serde(rename = "qualiadb-10d-inspector")]
    Qualiadb10dInspector,
    EcopunkSurvey,
    Campsite,
    Landmark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ConsequenceScope {
    Person,
    Community,
    Project,
    Ecology,
    Delayed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CertaintyLevel {
    Known,
    Likely,
    Disputed,
    Uncertain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LogicGate {
    Shacl,
    Deontic,
    N3,
    LinearBudget,
    Epistemic,
    Paraconsistent,
}

impl LogicGate {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Shacl => "shacl",
            Self::Deontic => "deontic",
            Self::N3 => "n3",
            Self::LinearBudget => "linear-budget",
            Self::Epistemic => "epistemic",
            Self::Paraconsistent => "paraconsistent",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ScenarioMode {
    CivicsDecision,
    HousingPathway,
    CampRelocation,
    FieldSurvey,
    EcoDrive,
    QualiadbDemo,
    WorkshopRepair,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ScenarioTriggerKind {
    Immediate,
    StationProximity,
    ParkAndDeploy,
    HitchState,
    ScannerTarget,
    RouteComplete,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArtifactRef {
    pub url: String,
    pub sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PackArtifacts {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ontology_n3: Option<ArtifactRef>,
    pub ontology_q42: ArtifactRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logic_vibe: Option<ArtifactRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shacl_shapes_n3: Option<ArtifactRef>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RoleInitialLedger {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_weekly_income_aud: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_cash_aud: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub community_treasury_aud: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub council_capex_budget_aud: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub council_annual_opex_aud: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub housing_waitlist_households: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub available_ground_bays: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PackRoleRef {
    pub id: String,
    pub label: String,
    pub perspective: RolePerspective,
    pub starting_summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_rig_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_ledger: Option<RoleInitialLedger>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PackStation {
    pub id: String,
    pub title: String,
    pub kind: StationKind,
    pub position_enu_m: [f64; 2],
    pub radius_m: f64,
    #[serde(default)]
    pub requires_camp_deploy: bool,
    #[serde(default)]
    pub requires_parked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_rig_length_m: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nightly_fee_aud: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenario_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConsequenceDimension {
    pub scope: ConsequenceScope,
    pub certainty: CertaintyLevel,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta_aud: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta_weekly_aud: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta_bays: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta_waitlist: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_iri: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScenarioChoice {
    pub id: String,
    pub label: String,
    pub action_iri: String,
    pub logic_gates: Vec<LogicGate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires_role: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_cash_aud: Option<f64>,
    pub effects: Vec<ConsequenceDimension>,
    #[serde(default)]
    pub next_node_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScenarioNode {
    pub id: String,
    pub prompt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completion_text: Option<String>,
    pub choices: Vec<ScenarioChoice>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScenarioTrigger {
    pub kind: ScenarioTriggerKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub station_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius_m: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PackScenario {
    pub id: String,
    pub title: String,
    pub mode: ScenarioMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub applicable_roles: Vec<String>,
    pub trigger: ScenarioTrigger,
    pub start_node_id: String,
    pub nodes: Vec<ScenarioNode>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PackProvenance {
    pub licence: String,
    pub sources: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}
