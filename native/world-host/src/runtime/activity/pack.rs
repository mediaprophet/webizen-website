//! `WorldPack` validation, QECP hybrid signing, and station readiness gate evaluation.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::types::{
    PackArtifacts, PackCategory, PackProvenance, PackRoleRef, PackScenario, PackStation,
    PARKED_MAX_SPEED_KMH, WORLD_PACK_SCHEMA,
};
use crate::qecp_signatures::{
    canonical_json_bytes, verify_manifest_envelope, QecpManifestEnvelope, QecpSignatureAlg,
    QecpSigningKeypair, QECP_CTX_WORLD_PACK,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldPack {
    #[serde(rename = "@context", default, skip_serializing_if = "Option::is_none")]
    pub context: Option<Value>,
    #[serde(rename = "@id", default, skip_serializing_if = "Option::is_none")]
    pub iri: Option<String>,
    #[serde(rename = "@type", default, skip_serializing_if = "Option::is_none")]
    pub rdf_type: Option<Value>,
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
    /// Parse a namespaced `yaml-ld-q42` `pack.q42.yaml` document and validate WCTS-0013 invariants.
    pub fn from_yaml_ld(raw: &str) -> Result<Self, String> {
        let env: Value = webizen_cartridge::parse_yaml_value(raw.as_bytes())
            .map_err(|e| format!("Invalid world-pack yaml-ld-q42: {e}"))?;
        webizen_cartridge::validate_yaml_ld_q42_envelope(&env)?;
        let pack: Self = serde_json::from_value(env)
            .map_err(|e| format!("Invalid world-pack yaml-ld-q42 schema: {e}"))?;
        pack.validate()?;
        Ok(pack)
    }

    /// Parse a `webizen.world-pack/v1` JSON document and validate its structural and QECP invariants.
    pub fn from_json(raw: &str) -> Result<Self, String> {
        let pack: Self =
            serde_json::from_str(raw).map_err(|e| format!("Invalid world-pack JSON: {e}"))?;
        pack.validate()?;
        Ok(pack)
    }

    /// Canonical UTF-8 JSON preimage for QECP hybrid signing (semantic envelope & `signature` stripped).
    pub fn canonical_signing_bytes(&self) -> Result<Vec<u8>, String> {
        let mut unsigned = self.clone();
        unsigned.context = None;
        unsigned.iri = None;
        unsigned.rdf_type = None;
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

pub(super) fn distance_enu_m(a: [f64; 2], b: [f64; 2]) -> f64 {
    let dx = a[0] - b[0];
    let dz = a[1] - b[1];
    (dx * dx + dz * dz).sqrt()
}
