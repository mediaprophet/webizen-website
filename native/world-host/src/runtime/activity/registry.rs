//! `WorldPackRegistry` and multi-trigger spatial/state scenario evaluation.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::pack::{distance_enu_m, evaluate_station_gate, ActivityStateUpdate, WorldPack};
use super::types::{PackScenario, PackStation, ScenarioTriggerKind, PARKED_MAX_SPEED_KMH};
use crate::qecp_signatures::QecpSignatureAlg;
use std::collections::BTreeMap;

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

    /// Parse, validate, and register a `WorldPack` from `yaml-ld-q42` text, returning its `id`.
    pub fn register_pack_yaml_ld(&mut self, raw: &str) -> Result<String, String> {
        let pack = WorldPack::from_yaml_ld(raw)?;
        let id = pack.id.clone();
        self.packs.insert(id.clone(), pack);
        Ok(id)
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
                evaluate_station_gate(
                    st,
                    pos_enu,
                    speed_kmh,
                    camp_deployed,
                    scenario.trigger.radius_m,
                )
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
                    let (station_id, distance_m, in_radius, st_title) =
                        match (linked_station, station_gate) {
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
                            toast: st_title
                                .map(|t| format!("Use Binoculars/Scanner (B) at {t}")),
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
