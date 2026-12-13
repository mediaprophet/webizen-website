//! Composable Semantic World-Pack (`webizen.world-pack/v1`) Registry & Trigger Engine.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Pure-Rust, zero-hardcoded-story world-pack loader, registry, and spatial/state
//! trigger evaluator. All scenario IDs, station coordinates, roles, and choices are
//! driven strictly by declarative `world-pack/v1` JSON documents.

#![allow(dead_code)]

use crate::qecp_signatures::{
    canonical_json_bytes, verify_manifest_envelope, QecpManifestEnvelope, QecpSignatureAlg,
    QecpSigningKeypair, QECP_CTX_WORLD_PACK,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldPack {
    pub schema: String,
    pub id: String,
    pub version: String,
    pub title: String,
    pub category: PackCategory,
    pub summary: String,
    pub non_violent: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_real_world_advice_notice: Option<String>,
    pub entry_spawn: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recommended_rigs: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roles: Vec<PackRoleRef>,
    pub artifacts: PackArtifacts,
    pub stations: Vec<PackStation>,
    pub scenarios: Vec<PackScenario>,
    pub provenance: PackProvenance,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<QecpManifestEnvelope>,
}

impl WorldPack {
    /// Parse a `webizen.world-pack/v1` JSON document and validate its structural and QECP invariants.
    pub fn from_json(raw: &str) -> Result<Self, String> {
        let pack: Self =
            serde_json::from_str(raw).map_err(|e| format!("Invalid world-pack JSON: {e}"))?;
        pack.validate()?;
        Ok(pack)
    }

    /// Canonical UTF-8 JSON preimage for QECP hybrid signing (`signature` field stripped).
    pub fn canonical_signing_bytes(&self) -> Result<Vec<u8>, String> {
        let mut unsigned = self.clone();
        unsigned.signature = None;
        let val = serde_json::to_value(&unsigned)
            .map_err(|e| format!("Failed serializing WorldPack for QECP signing: {e}"))?;
        canonical_json_bytes(&val)
    }

    /// Dual-sign this `WorldPack` using a real QECP hybrid (`ed25519+ml-dsa-87` or `ed25519+ml-dsa-65`) keypair.
    pub fn sign_qecp(
        &mut self,
        signer_identifier: &str,
        keypair: &QecpSigningKeypair,
    ) -> Result<(), String> {
        let payload = self.canonical_signing_bytes()?;
        let envelope =
            keypair.sign_manifest_envelope(signer_identifier, QECP_CTX_WORLD_PACK, &payload)?;
        self.signature = Some(envelope);
        Ok(())
    }

    /// Verify the attached QECP hybrid (`ed25519+ml-dsa-87` or `ed25519+ml-dsa-65`) signature envelope.
    pub fn verify_qecp_signature(&self) -> Result<QecpSignatureAlg, String> {
        let envelope = self.signature.as_ref().ok_or_else(|| {
            format!(
                "World-pack '{}' carries no QECP hybrid signature envelope",
                self.id
            )
        })?;
        let payload = self.canonical_signing_bytes()?;
        verify_manifest_envelope(envelope, QECP_CTX_WORLD_PACK, &payload)
            .map_err(|e| format!("World-pack '{}' QECP verification failed: {e}", self.id))
    }

    /// Strict validation requiring both structural validity AND a verified QECP hybrid signature.
    pub fn validate_signed(&self) -> Result<QecpSignatureAlg, String> {
        self.validate()?;
        self.verify_qecp_signature()
    }

    /// Structural, non-violent, and QECP signature contract check matching `world-pack.schema.json`.
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != WORLD_PACK_SCHEMA {
            return Err(format!(
                "Unsupported world-pack schema '{}'; expected '{WORLD_PACK_SCHEMA}'",
                self.schema
            ));
        }
        if !self.non_violent {
            return Err(format!(
                "World-pack '{}' violates mandatory non_violent=true invariant",
                self.id
            ));
        }
        if self.id.trim().is_empty() || self.title.trim().is_empty() {
            return Err("World-pack id and title must be non-empty".to_string());
        }
        if self.scenarios.is_empty() {
            return Err(format!(
                "World-pack '{}' must define at least one scenario",
                self.id
            ));
        }
        for scenario in &self.scenarios {
            if !scenario.nodes.iter().any(|n| n.id == scenario.start_node_id) {
                return Err(format!(
                    "Scenario '{}' in pack '{}' references missing start_node_id '{}'",
                    scenario.id, self.id, scenario.start_node_id
                ));
            }
            for node in &scenario.nodes {
                for choice in &node.choices {
                    if choice.action_iri.trim().is_empty() {
                        return Err(format!(
                            "Choice '{}' in scenario '{}' has empty action_iri",
                            choice.id, scenario.id
                        ));
                    }
                    if choice.logic_gates.is_empty() {
                        return Err(format!(
                            "Choice '{}' in scenario '{}' must declare at least one logic gate",
                            choice.id, scenario.id
                        ));
                    }
                    if choice.effects.is_empty() {
                        return Err(format!(
                            "Choice '{}' in scenario '{}' must declare at least one effect",
                            choice.id, scenario.id
                        ));
                    }
                }
            }
        }
        if self.signature.is_some() {
            self.verify_qecp_signature()?;
        }
        Ok(())
    }

    pub fn role(&self, role_id: &str) -> Option<&PackRoleRef> {
        self.roles.iter().find(|r| r.id == role_id)
    }

    pub fn station(&self, station_id: &str) -> Option<&PackStation> {
        self.stations.iter().find(|s| s.id == station_id)
    }

    pub fn scenario(&self, scenario_id: &str) -> Option<&PackScenario> {
        self.scenarios.iter().find(|s| s.id == scenario_id)
    }
}

/// Payload matching `webizen:activity-state` in `schemas/open-world/bridge-events.md`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActivityStateUpdate {
    pub pack_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_scenario: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objective: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distance_m: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub station_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toast: Option<String>,
}

impl ActivityStateUpdate {
    pub fn to_event_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or_else(|_| json!({ "pack_id": self.pack_id }))
    }
}

/// Pure spatial & camp-deploy readiness result for a single `PackStation`.
#[derive(Debug, Clone, PartialEq)]
pub struct StationGateStatus {
    pub station_id: String,
    pub distance_m: f64,
    pub in_radius: bool,
    pub parked_ok: bool,
    pub camp_deploy_ok: bool,
    pub ready: bool,
    pub gate_toast: Option<String>,
}

/// Evaluate proximity, parking (`< 1 km/h`), and camp-deployment gates for a station.
pub fn evaluate_station_gate(
    station: &PackStation,
    pos_enu: [f64; 2],
    speed_kmh: f64,
    camp_deployed: bool,
    override_radius_m: Option<f64>,
) -> StationGateStatus {
    let distance_m = distance_enu_m(pos_enu, station.position_enu_m);
    let effective_radius = override_radius_m.unwrap_or(station.radius_m);
    let in_radius = distance_m <= effective_radius;
    let is_parked = speed_kmh.abs() < PARKED_MAX_SPEED_KMH;
    let parked_ok = !station.requires_parked || is_parked;
    let camp_deploy_ok = !station.requires_camp_deploy || camp_deployed;
    let ready = in_radius && parked_ok && camp_deploy_ok;

    let gate_toast = if !in_radius {
        None
    } else if !parked_ok {
        Some(format!(
            "Stop below 1 km/h at {} to activate",
            station.title
        ))
    } else if !camp_deploy_ok {
        Some(format!(
            "Deploy camp (K) at {} to activate",
            station.title
        ))
    } else {
        None
    };

    StationGateStatus {
        station_id: station.id.clone(),
        distance_m,
        in_radius,
        parked_ok,
        camp_deploy_ok,
        ready,
        gate_toast,
    }
}

fn distance_enu_m(a: [f64; 2], b: [f64; 2]) -> f64 {
    let dx = a[0] - b[0];
    let dz = a[1] - b[1];
    (dx * dx + dz * dz).sqrt()
}

/// Registry of loaded `WorldPack`s with active pack selection and trigger evaluation.
#[derive(Debug, Clone, Default)]
pub struct WorldPackRegistry {
    packs: BTreeMap<String, WorldPack>,
    active_pack_id: Option<String>,
    active_role_id: Option<String>,
}

impl WorldPackRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Validate and register a `WorldPack`.
    pub fn register_pack(&mut self, pack: WorldPack) -> Result<(), String> {
        pack.validate()?;
        self.packs.insert(pack.id.clone(), pack);
        Ok(())
    }

    /// Validate structural invariants + mandatory QECP hybrid (`ed25519+ml-dsa-87` / `ed25519+ml-dsa-65`)
    /// dual signature and register a `WorldPack`.
    pub fn register_signed_pack(&mut self, pack: WorldPack) -> Result<QecpSignatureAlg, String> {
        let alg = pack.validate_signed()?;
        self.packs.insert(pack.id.clone(), pack);
        Ok(alg)
    }

    /// Parse, validate, and register a `WorldPack` from raw JSON, returning its `id`.
    pub fn register_pack_json(&mut self, raw: &str) -> Result<String, String> {
        let pack = WorldPack::from_json(raw)?;
        let id = pack.id.clone();
        self.packs.insert(id.clone(), pack);
        Ok(id)
    }

    /// Switch the active world pack cleanly by `pack_id`, clearing any role filter that
    /// does not belong to the newly selected pack.
    pub fn select_pack(&mut self, pack_id: &str) -> Result<&WorldPack, String> {
        if !self.packs.contains_key(pack_id) {
            return Err(format!("World-pack '{pack_id}' is not registered"));
        }
        self.active_pack_id = Some(pack_id.to_string());
        if let Some(role_id) = self.active_role_id.as_deref() {
            let role_exists = self
                .packs
                .get(pack_id)
                .map(|p| p.roles.iter().any(|r| r.id == role_id))
                .unwrap_or(false);
            if !role_exists {
                self.active_role_id = None;
            }
        }
        Ok(self.packs.get(pack_id).expect("verified key"))
    }

    pub fn active_pack_id(&self) -> Option<&str> {
        self.active_pack_id.as_deref()
    }

    pub fn active_pack(&self) -> Option<&WorldPack> {
        self.active_pack_id
            .as_deref()
            .and_then(|id| self.packs.get(id))
    }

    pub fn pack(&self, pack_id: &str) -> Option<&WorldPack> {
        self.packs.get(pack_id)
    }

    pub fn pack_ids(&self) -> Vec<&str> {
        self.packs.keys().map(String::as_str).collect()
    }

    pub fn len(&self) -> usize {
        self.packs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.packs.is_empty()
    }

    /// Optionally scope trigger evaluation to a single role within the active pack.
    pub fn set_active_role(&mut self, role_id: Option<String>) {
        self.active_role_id = role_id;
    }

    pub fn active_role_id(&self) -> Option<&str> {
        self.active_role_id.as_deref()
    }

    /// Evaluate all spatial, vehicle, camp-deploy, hitch, and scanner triggers for the
    /// currently active `WorldPack`. Returns deterministic `ActivityStateUpdate` entries
    /// ready for `webizen:activity-state` dispatch.
    pub fn evaluate_triggers(
        &self,
        pos_enu: [f64; 2],
        speed_kmh: f64,
        camp_deployed: bool,
        hitched: bool,
        scanned_taxon: Option<&str>,
    ) -> Vec<ActivityStateUpdate> {
        let Some(pack) = self.active_pack() else {
            return Vec::new();
        };

        let scanned = scanned_taxon.map(str::trim).filter(|s| !s.is_empty());
        let mut updates = Vec::new();

        for scenario in &pack.scenarios {
            if let Some(active_role) = self.active_role_id.as_deref() {
                if !scenario.applicable_roles.is_empty()
                    && !scenario.applicable_roles.iter().any(|r| r == active_role)
                {
                    continue;
                }
            }

            let linked_station = resolve_scenario_station(pack, scenario, pos_enu);
            let station_gate = linked_station.map(|st| {
                evaluate_station_gate(st, pos_enu, speed_kmh, camp_deployed, scenario.trigger.radius_m)
            });

            match scenario.trigger.kind {
                ScenarioTriggerKind::Immediate => {
                    let (station_id, distance_m, toast) = match (&linked_station, &station_gate) {
                        (Some(st), Some(gate)) => (
                            Some(st.id.clone()),
                            Some(gate.distance_m),
                            gate.gate_toast.clone(),
                        ),
                        _ => (scenario.trigger.station_id.clone(), None, None),
                    };
                    updates.push(ActivityStateUpdate {
                        pack_id: pack.id.clone(),
                        active_scenario: Some(scenario.id.clone()),
                        objective: Some(scenario.title.clone()),
                        distance_m,
                        station_id,
                        toast,
                    });
                }
                ScenarioTriggerKind::StationProximity | ScenarioTriggerKind::RouteComplete => {
                    if let (Some(st), Some(gate)) = (linked_station, station_gate) {
                        if gate.in_radius {
                            if gate.ready {
                                updates.push(ActivityStateUpdate {
                                    pack_id: pack.id.clone(),
                                    active_scenario: Some(scenario.id.clone()),
                                    objective: Some(scenario.title.clone()),
                                    distance_m: Some(gate.distance_m),
                                    station_id: Some(st.id.clone()),
                                    toast: Some(format!("Arrived at {}", st.title)),
                                });
                            } else {
                                updates.push(ActivityStateUpdate {
                                    pack_id: pack.id.clone(),
                                    active_scenario: None,
                                    objective: Some(scenario.title.clone()),
                                    distance_m: Some(gate.distance_m),
                                    station_id: Some(st.id.clone()),
                                    toast: gate.gate_toast,
                                });
                            }
                        }
                    }
                }
                ScenarioTriggerKind::ParkAndDeploy => {
                    let is_parked = speed_kmh.abs() < PARKED_MAX_SPEED_KMH;
                    match (linked_station, station_gate) {
                        (Some(st), Some(gate)) if gate.in_radius => {
                            if is_parked && camp_deployed {
                                updates.push(ActivityStateUpdate {
                                    pack_id: pack.id.clone(),
                                    active_scenario: Some(scenario.id.clone()),
                                    objective: Some(scenario.title.clone()),
                                    distance_m: Some(gate.distance_m),
                                    station_id: Some(st.id.clone()),
                                    toast: Some(format!("Camp deployed at {}", st.title)),
                                });
                            } else {
                                let msg = if !is_parked {
                                    format!("Stop below 1 km/h at {} to deploy camp", st.title)
                                } else {
                                    format!("Deploy camp (K) at {} to activate", st.title)
                                };
                                updates.push(ActivityStateUpdate {
                                    pack_id: pack.id.clone(),
                                    active_scenario: None,
                                    objective: Some(scenario.title.clone()),
                                    distance_m: Some(gate.distance_m),
                                    station_id: Some(st.id.clone()),
                                    toast: Some(msg),
                                });
                            }
                        }
                        (None, None) if is_parked && camp_deployed => {
                            updates.push(ActivityStateUpdate {
                                pack_id: pack.id.clone(),
                                active_scenario: Some(scenario.id.clone()),
                                objective: Some(scenario.title.clone()),
                                distance_m: None,
                                station_id: None,
                                toast: Some("Camp deployed".to_string()),
                            });
                        }
                        _ => {}
                    }
                }
                ScenarioTriggerKind::HitchState => {
                    if let (Some(st), Some(gate)) = (linked_station, station_gate) {
                        if gate.in_radius {
                            if gate.ready {
                                updates.push(ActivityStateUpdate {
                                    pack_id: pack.id.clone(),
                                    active_scenario: Some(scenario.id.clone()),
                                    objective: Some(scenario.title.clone()),
                                    distance_m: Some(gate.distance_m),
                                    station_id: Some(st.id.clone()),
                                    toast: Some(format!("Ready at {}", st.title)),
                                });
                            } else {
                                updates.push(ActivityStateUpdate {
                                    pack_id: pack.id.clone(),
                                    active_scenario: None,
                                    objective: Some(scenario.title.clone()),
                                    distance_m: Some(gate.distance_m),
                                    station_id: Some(st.id.clone()),
                                    toast: gate.gate_toast,
                                });
                            }
                        } else if hitched {
                            updates.push(ActivityStateUpdate {
                                pack_id: pack.id.clone(),
                                active_scenario: Some(scenario.id.clone()),
                                objective: Some(scenario.title.clone()),
                                distance_m: Some(gate.distance_m),
                                station_id: Some(st.id.clone()),
                                toast: Some(format!("En route to {}", st.title)),
                            });
                        }
                    } else if hitched {
                        updates.push(ActivityStateUpdate {
                            pack_id: pack.id.clone(),
                            active_scenario: Some(scenario.id.clone()),
                            objective: Some(scenario.title.clone()),
                            distance_m: None,
                            station_id: None,
                            toast: None,
                        });
                    }
                }
                ScenarioTriggerKind::ScannerTarget => {
                    let (station_id, distance_m, in_radius, st_title) = match (linked_station, station_gate) {
                        (Some(st), Some(gate)) => (
                            Some(st.id.clone()),
                            Some(gate.distance_m),
                            gate.in_radius,
                            Some(st.title.as_str()),
                        ),
                        _ => (scenario.trigger.station_id.clone(), None, false, None),
                    };

                    if let Some(taxon) = scanned {
                        updates.push(ActivityStateUpdate {
                            pack_id: pack.id.clone(),
                            active_scenario: Some(scenario.id.clone()),
                            objective: Some(scenario.title.clone()),
                            distance_m,
                            station_id,
                            toast: Some(format!("Scanned {taxon}")),
                        });
                    } else if in_radius {
                        updates.push(ActivityStateUpdate {
                            pack_id: pack.id.clone(),
                            active_scenario: None,
                            objective: Some(scenario.title.clone()),
                            distance_m,
                            station_id,
                            toast: st_title.map(|t| format!("Use Binoculars/Scanner (B) at {t}")),
                        });
                    }
                }
            }
        }

        updates.sort_by(|a, b| {
            let da = a.distance_m.unwrap_or(f64::INFINITY);
            let db = b.distance_m.unwrap_or(f64::INFINITY);
            da.total_cmp(&db)
                .then_with(|| a.active_scenario.cmp(&b.active_scenario))
                .then_with(|| a.station_id.cmp(&b.station_id))
        });

        updates
    }
}

/// Resolve the most relevant station for a scenario: if the scenario's trigger names a
/// `station_id` directly and no closer station declares `station.scenario_id == Some(scenario.id)`
/// (for multi-station surveys), use the direct trigger station; for multi-station scenarios,
/// pick the closest matching station.
fn resolve_scenario_station<'a>(
    pack: &'a WorldPack,
    scenario: &PackScenario,
    pos_enu: [f64; 2],
) -> Option<&'a PackStation> {
    if scenario.trigger.kind == ScenarioTriggerKind::ScannerTarget {
        let closest_linked = pack
            .stations
            .iter()
            .filter(|st| {
                st.scenario_id.as_deref() == Some(scenario.id.as_str())
                    || scenario.trigger.station_id.as_deref() == Some(st.id.as_str())
            })
            .min_by(|a, b| {
                distance_enu_m(pos_enu, a.position_enu_m)
                    .total_cmp(&distance_enu_m(pos_enu, b.position_enu_m))
            });
        if closest_linked.is_some() {
            return closest_linked;
        }
    }

    if let Some(sid) = scenario.trigger.station_id.as_deref() {
        if let Some(st) = pack.station(sid) {
            return Some(st);
        }
    }

    pack.stations
        .iter()
        .filter(|st| st.scenario_id.as_deref() == Some(scenario.id.as_str()))
        .min_by(|a, b| {
            distance_enu_m(pos_enu, a.position_enu_m)
                .total_cmp(&distance_enu_m(pos_enu, b.position_enu_m))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn pack_path(slug: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/ewm/packs")
            .join(slug)
            .join("pack.json")
    }

    fn load_real_pack(slug: &str) -> WorldPack {
        let raw = std::fs::read_to_string(pack_path(slug))
            .unwrap_or_else(|e| panic!("failed reading {slug}/pack.json: {e}"));
        WorldPack::from_json(&raw)
            .unwrap_or_else(|e| panic!("failed deserializing/validating {slug}/pack.json: {e}"))
    }

    #[test]
    fn deserializes_all_three_real_world_packs() {
        let civics = load_real_pack("civics-welfare");
        assert_eq!(civics.schema, WORLD_PACK_SCHEMA);
        assert_eq!(civics.category, PackCategory::CivicsWelfare);
        assert!(civics.non_violent);
        assert_eq!(civics.roles.len(), 3);
        assert_eq!(civics.stations.len(), 5);
        assert_eq!(civics.scenarios.len(), 3);

        let showcase = load_real_pack("qualiadb-showcase");
        assert_eq!(showcase.category, PackCategory::QualiadbShowcase);
        assert!(showcase.non_violent);
        assert_eq!(showcase.stations.len(), 4);
        assert_eq!(showcase.scenarios.len(), 4);

        let ecopunk = load_real_pack("ecopunk-biosphere");
        assert_eq!(ecopunk.category, PackCategory::EcopunkBiosphere);
        assert!(ecopunk.non_violent);
        assert_eq!(ecopunk.stations.len(), 8);
        assert_eq!(ecopunk.scenarios.len(), 3);
    }

    #[test]
    fn registry_switches_packs_cleanly_and_resets_mismatched_role() {
        let mut reg = WorldPackRegistry::new();
        reg.register_pack(load_real_pack("civics-welfare")).unwrap();
        reg.register_pack(load_real_pack("qualiadb-showcase")).unwrap();
        reg.register_pack(load_real_pack("ecopunk-biosphere")).unwrap();
        assert_eq!(reg.len(), 3);

        reg.select_pack("civics-welfare").unwrap();
        assert_eq!(reg.active_pack_id(), Some("civics-welfare"));
        reg.set_active_role(Some("council-officer".to_string()));
        assert_eq!(reg.active_role_id(), Some("council-officer"));

        reg.select_pack("qualiadb-showcase").unwrap();
        assert_eq!(reg.active_pack_id(), Some("qualiadb-showcase"));
        assert_eq!(reg.active_role_id(), None);

        assert!(reg.select_pack("non-existent-pack").is_err());
    }

    #[test]
    fn station_proximity_and_parked_gating_on_qualiadb_showcase() {
        let mut reg = WorldPackRegistry::new();
        reg.register_pack(load_real_pack("qualiadb-showcase")).unwrap();
        reg.select_pack("qualiadb-showcase").unwrap();

        // Far from every station -> no triggers fire.
        let far = reg.evaluate_triggers([900.0, 900.0], 0.0, false, false, None);
        assert!(far.is_empty());

        // Inside station-sparql-kiosk [0, 0] radius 18m -> activates showcase-sparql-kiosk.
        let at_sparql = reg.evaluate_triggers([5.0, 0.0], 0.0, false, false, None);
        assert_eq!(at_sparql.len(), 1);
        assert_eq!(
            at_sparql[0].active_scenario.as_deref(),
            Some("showcase-sparql-kiosk")
        );
        assert_eq!(
            at_sparql[0].station_id.as_deref(),
            Some("station-sparql-kiosk")
        );

        // Inside station-solar-twin [1524.2293, 461.829] which requires_parked=true:
        // moving at 22 km/h must gate activation with a toast instead of activating.
        let moving = reg.evaluate_triggers([1524.0, 462.0], 22.0, false, false, None);
        assert_eq!(moving.len(), 1);
        assert_eq!(moving[0].active_scenario, None);
        assert!(moving[0].toast.as_deref().unwrap_or("").contains("1 km/h"));

        // Parked (< 1 km/h) -> activates cleanly.
        let parked = reg.evaluate_triggers([1524.0, 462.0], 0.2, false, false, None);
        assert_eq!(parked.len(), 1);
        assert_eq!(
            parked[0].active_scenario.as_deref(),
            Some("showcase-solar-twin")
        );
    }

    #[test]
    fn camp_deploy_gate_blocks_until_camp_deployed_at_bay() {
        let mut reg = WorldPackRegistry::new();
        reg.register_pack(load_real_pack("ecopunk-biosphere")).unwrap();
        reg.select_pack("ecopunk-biosphere").unwrap();

        // At station-cotter-camp-bay [-185.9644, -77.4098] (requires_parked & requires_camp_deploy):
        // Parked but NOT deployed -> gated with deploy toast, active_scenario is None for relocation.
        let undeployed = reg.evaluate_triggers([-186.0, -77.4], 0.0, false, false, None);
        let camp_entry = undeployed
            .iter()
            .find(|u| u.station_id.as_deref() == Some("station-cotter-camp-bay"))
            .expect("expected camp bay update");
        assert_eq!(camp_entry.active_scenario, None);
        assert!(camp_entry
            .toast
            .as_deref()
            .unwrap_or("")
            .contains("Deploy camp (K)"));

        // Now camp_deployed = true -> activates cotter-camp-relocation!
        let deployed = reg.evaluate_triggers([-186.0, -77.4], 0.0, true, false, None);
        let ready_entry = deployed
            .iter()
            .find(|u| u.station_id.as_deref() == Some("station-cotter-camp-bay"))
            .expect("expected camp bay ready update");
        assert_eq!(
            ready_entry.active_scenario.as_deref(),
            Some("cotter-camp-relocation")
        );
    }

    #[test]
    fn scanner_target_trigger_activates_with_nearest_survey_station() {
        let mut reg = WorldPackRegistry::new();
        reg.register_pack(load_real_pack("ecopunk-biosphere")).unwrap();
        reg.select_pack("ecopunk-biosphere").unwrap();

        let updates = reg.evaluate_triggers(
            [1920.0, 380.0],
            0.0,
            false,
            false,
            Some("did:q42:taxon:acacia-pycnantha"),
        );
        let survey = updates
            .iter()
            .find(|u| u.active_scenario.as_deref() == Some("catchment-field-survey"))
            .expect("expected catchment-field-survey trigger");
        assert_eq!(
            survey.station_id.as_deref(),
            Some("station-survey-stromlo-ridge")
        );
        assert!(survey.distance_m.unwrap() < 0.01);
        assert!(survey
            .toast
            .as_deref()
            .unwrap_or("")
            .contains("acacia-pycnantha"));
    }

    #[test]
    fn rejects_non_violent_false_and_serializes_activity_state_bridge_payload() {
        let mut pack = load_real_pack("qualiadb-showcase");
        pack.non_violent = false;
        let err = pack.validate().unwrap_err();
        assert!(err.contains("non_violent=true"));

        let update = ActivityStateUpdate {
            pack_id: "qualiadb-showcase".to_string(),
            active_scenario: Some("showcase-sparql-kiosk".to_string()),
            objective: Some("Station 1".to_string()),
            distance_m: Some(4.5),
            station_id: Some("station-sparql-kiosk".to_string()),
            toast: Some("Arrived".to_string()),
        };
        let v = update.to_event_json();
        assert_eq!(v["pack_id"], "qualiadb-showcase");
        assert_eq!(v["active_scenario"], "showcase-sparql-kiosk");
        assert_eq!(v["objective"], "Station 1");
        assert_eq!(v["distance_m"], 4.5);
        assert_eq!(v["station_id"], "station-sparql-kiosk");
        assert_eq!(v["toast"], "Arrived");
    }

    #[test]
    fn world_pack_qecp_hybrid_signing_and_verification_enforces_both_suites() {
        for alg in [
            QecpSignatureAlg::Ed25519MlDsa87,
            QecpSignatureAlg::Ed25519MlDsa65,
        ] {
            let mut pack = load_real_pack("civics-welfare");
            assert!(pack.validate_signed().is_err());

            let kp =
                QecpSigningKeypair::from_domain_label(alg, "did:webizen:steward:pack-authority")
                    .unwrap();
            pack.sign_qecp("did:webizen:steward:pack-authority", &kp)
                .unwrap();

            let serialized = serde_json::to_string(&pack).unwrap();
            let reparsed = WorldPack::from_json(&serialized).unwrap();
            assert_eq!(reparsed.validate_signed().unwrap(), alg);

            let mut reg = WorldPackRegistry::new();
            assert_eq!(reg.register_signed_pack(reparsed.clone()).unwrap(), alg);

            // Tampering with pack title after signing must fail WorldPack::validate() and from_json().
            let mut tampered = reparsed.clone();
            tampered.title.push_str(" (tampered)");
            assert!(tampered.validate().is_err());

            // Downgrading signature_alg to classical-only "ed25519" must fail closed.
            let mut classical = reparsed;
            classical.signature.as_mut().unwrap().signature_alg = "ed25519".to_string();
            assert!(classical.validate().is_err());
        }
    }
}
