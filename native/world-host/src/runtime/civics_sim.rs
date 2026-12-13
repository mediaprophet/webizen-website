//! Multi-Role Budget, Deontic Authority & Deterministic Decision Engine (`life-chapter-role/v1`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Pure-Rust, deterministic, non-violent decision evaluator and event-sourced replay engine.
//! Keeps Person, Community, and Project ledgers strictly separated and forbids any
//! morality or human-worth score.

#![allow(dead_code)]

use super::activity::{
    CertaintyLevel, ConsequenceDimension, ConsequenceScope, LogicGate, PackRoleRef,
    RolePerspective, WorldPack, WORLD_PACK_SCHEMA,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Canonical schema identifier matching `schemas/open-world/life-chapter-role.schema.json`.
pub const LIFE_CHAPTER_ROLE_SCHEMA: &str = "webizen.life-chapter-role/v1";

/// Enforced private local storage scope — zero cloud telemetry.
pub const LOCAL_PRIVATE_OPFS_SCOPE: &str = "local-private-opfs";

/// Generic semantic rule IRIs emitted on engine-enforced gates.
pub const RULE_SHACL_STRUCTURAL: &str =
    "https://webizen.au/ontology/open-world#ShaclStructuralGate";
pub const RULE_NON_VIOLENT_INVARIANT: &str =
    "https://webizen.au/ontology/open-world#NonViolentPackInvariant";
pub const RULE_DEONTIC_ROLE_AUTHORITY: &str =
    "https://webizen.au/ontology/open-world#DeonticRoleAuthorityGate";
pub const RULE_LINEAR_BUDGET_GUARD: &str =
    "https://webizen.au/ontology/open-world#LinearBudgetNoOverdraftGate";

const BUDGET_EPSILON_AUD: f64 = 1e-6;
const WEEKS_PER_YEAR: f64 = 52.0;

fn default_prefer_not_to_disclose() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShelterStatus {
    UnhousedAdHoc,
    TentCamp,
    VehicleSolo,
    CommunityGroundBay,
    Transitional,
    StableHousing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GroundStatus {
    Proposed,
    PilotApproved,
    FullApproved,
    Deferred,
    Refused,
    Operating,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CommitmentStatus {
    Active,
    Fulfilled,
    Revised,
    Withdrawn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DecisionVerdict {
    Accepted,
    Held,
    Refused,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LifeChapter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub goals: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub constraints: Vec<String>,
    #[serde(default = "default_prefer_not_to_disclose")]
    pub prefer_not_to_disclose: bool,
}

impl Default for LifeChapter {
    fn default() -> Self {
        Self {
            template_id: None,
            goals: Vec::new(),
            constraints: Vec::new(),
            prefer_not_to_disclose: true,
        }
    }
}

/// Strictly personal household financial & shelter ledger (never conflated with Community or Project).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonLedger {
    pub cash_aud: f64,
    pub weekly_income_aud: f64,
    pub weekly_expenses_aud: f64,
    pub shelter_status: ShelterStatus,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<String>,
}

impl PersonLedger {
    pub fn net_weekly_aud(&self) -> f64 {
        self.weekly_income_aud - self.weekly_expenses_aud
    }
}

/// Strictly community-level cooperative treasury, bays, agreements, and paraconsistent dissents.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommunityLedger {
    pub treasury_aud: f64,
    pub available_bays: u64,
    pub occupied_bays: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub active_agreements: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recorded_dissents: Vec<String>,
}

/// Strictly project / civic-authority capital, operating envelope, and waitlist ledger.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectLedger {
    pub council_capex_remaining_aud: f64,
    pub council_annual_opex_aud: f64,
    pub waitlist_households: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground_status: Option<GroundStatus>,
}

/// Three separated financial & capacity scopes — zero morality or human-worth score.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThreeScopeLedgers {
    pub person: PersonLedger,
    pub community: CommunityLedger,
    pub project: ProjectLedger,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Commitment {
    pub id: String,
    pub statement: String,
    pub status: CommitmentStatus,
}

/// Immutable append-only decision event matching `life-chapter-role.schema.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionEventRecord {
    pub seq: u64,
    pub timestamp: String,
    pub pack_id: String,
    pub scenario_id: String,
    pub choice_id: String,
    pub action_iri: String,
    pub verdict: DecisionVerdict,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub logic_gates: Vec<String>,
    pub receipt_summary: String,
}

/// Private local-first role state matching `schemas/open-world/life-chapter-role.schema.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LifeChapterRoleState {
    pub schema: String,
    pub profile_id: String,
    pub storage_scope: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    pub role_id: String,
    pub perspective: RolePerspective,
    pub created_at: String,
    pub revised_at: String,
    pub selected_rig_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub life_chapter: Option<LifeChapter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position_enu_m: Option<[f64; 2]>,
    pub ledgers: ThreeScopeLedgers,
    pub commitments: Vec<Commitment>,
    pub event_log: Vec<DecisionEventRecord>,
}

impl LifeChapterRoleState {
    /// Initialise a fresh private local role state directly from a declarative `PackRoleRef`.
    pub fn from_pack_role(profile_id: &str, role: &PackRoleRef, created_at: &str) -> Self {
        let init = role.initial_ledger.clone().unwrap_or_default();
        let shelter_status = match role.perspective {
            RolePerspective::PersonRebuilding => ShelterStatus::VehicleSolo,
            RolePerspective::Visitor | RolePerspective::Researcher => ShelterStatus::VehicleSolo,
            RolePerspective::CouncilOfficer | RolePerspective::CommunitySteward => {
                ShelterStatus::StableHousing
            }
        };
        let available_bays = init.available_ground_bays.unwrap_or(0);
        let capex = init.council_capex_budget_aud.unwrap_or(0.0);
        let ground_status = if available_bays > 0 {
            Some(GroundStatus::Operating)
        } else if capex > 0.0 {
            Some(GroundStatus::Proposed)
        } else {
            None
        };

        Self {
            schema: LIFE_CHAPTER_ROLE_SCHEMA.to_string(),
            profile_id: profile_id.to_string(),
            storage_scope: LOCAL_PRIVATE_OPFS_SCOPE.to_string(),
            display_name: None,
            role_id: role.id.clone(),
            perspective: role.perspective,
            created_at: created_at.to_string(),
            revised_at: created_at.to_string(),
            selected_rig_id: role
                .default_rig_id
                .clone()
                .unwrap_or_else(|| "passat-b7-solo".to_string()),
            life_chapter: Some(LifeChapter::default()),
            position_enu_m: None,
            ledgers: ThreeScopeLedgers {
                person: PersonLedger {
                    cash_aud: init.person_cash_aud.unwrap_or(0.0),
                    weekly_income_aud: init.person_weekly_income_aud.unwrap_or(0.0),
                    weekly_expenses_aud: 0.0,
                    shelter_status,
                    skills: Vec::new(),
                },
                community: CommunityLedger {
                    treasury_aud: init.community_treasury_aud.unwrap_or(0.0),
                    available_bays,
                    occupied_bays: 0,
                    active_agreements: Vec::new(),
                    recorded_dissents: Vec::new(),
                },
                project: ProjectLedger {
                    council_capex_remaining_aud: capex,
                    council_annual_opex_aud: init.council_annual_opex_aud.unwrap_or(0.0),
                    waitlist_households: init.housing_waitlist_households.unwrap_or(0),
                    ground_status,
                },
            },
            commitments: Vec::new(),
            event_log: Vec::new(),
        }
    }

    /// Validate structural & privacy invariants on this role state.
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != LIFE_CHAPTER_ROLE_SCHEMA {
            return Err(format!(
                "Unsupported role state schema '{}'; expected '{LIFE_CHAPTER_ROLE_SCHEMA}'",
                self.schema
            ));
        }
        if self.storage_scope != LOCAL_PRIVATE_OPFS_SCOPE {
            return Err(format!(
                "Invalid storage_scope '{}'; must be '{LOCAL_PRIVATE_OPFS_SCOPE}'",
                self.storage_scope
            ));
        }
        if self.profile_id.trim().len() < 3 {
            return Err("profile_id must be at least 3 characters".to_string());
        }
        if self.role_id.trim().is_empty() {
            return Err("role_id must be non-empty".to_string());
        }
        Ok(())
    }
}

/// Structured decision receipt serializing directly to `webizen:decision-receipt`
/// in `schemas/open-world/bridge-events.md`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DecisionReceipt {
    pub seq: u64,
    pub pack_id: String,
    pub scenario_id: String,
    pub choice_id: String,
    pub action_iri: String,
    pub verdict: DecisionVerdict,
    pub logic_gates: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_iri: Option<String>,
    pub why: String,
    pub effects: Vec<ConsequenceDimension>,
    pub ledgers: ThreeScopeLedgers,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_node_id: Option<String>,
}

impl DecisionReceipt {
    /// Convert directly to JSON matching `webizen:decision-receipt` bridge contract.
    pub fn to_event_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or_else(|_| {
            json!({
                "seq": self.seq,
                "pack_id": self.pack_id,
                "scenario_id": self.scenario_id,
                "choice_id": self.choice_id,
                "verdict": self.verdict,
                "logic_gates": self.logic_gates,
                "why": self.why,
            })
        })
    }
}

/// Pure deterministic decision evaluator applying SHACL structural, Deontic role-authority,
/// and Linear-Budget affordability gates before updating strictly separated ledgers and
/// appending an immutable `DecisionEventRecord`.
pub fn evaluate_decision(
    state: &mut LifeChapterRoleState,
    pack: &WorldPack,
    scenario_id: &str,
    node_id: &str,
    choice_id: &str,
    timestamp_iso: &str,
) -> DecisionReceipt {
    let seq = state.event_log.last().map_or(1, |e| e.seq + 1);

    // -----------------------------------------------------------------------
    // 1. SHACL-style structural & non-violent contract gates
    // -----------------------------------------------------------------------
    if !pack.non_violent {
        return finalize_blocked_receipt(
            state,
            seq,
            timestamp_iso,
            &pack.id,
            scenario_id,
            choice_id,
            "",
            DecisionVerdict::Refused,
            vec!["shacl".to_string(), "deontic".to_string()],
            Some(RULE_NON_VIOLENT_INVARIANT.to_string()),
            format!(
                "Refused: world-pack '{}' violates mandatory non_violent=true invariant.",
                pack.id
            ),
        );
    }

    if pack.schema != WORLD_PACK_SCHEMA {
        return finalize_blocked_receipt(
            state,
            seq,
            timestamp_iso,
            &pack.id,
            scenario_id,
            choice_id,
            "",
            DecisionVerdict::Refused,
            vec!["shacl".to_string()],
            Some(RULE_SHACL_STRUCTURAL.to_string()),
            format!(
                "Refused by SHACL structural gate: unsupported pack schema '{}'.",
                pack.schema
            ),
        );
    }

    if state.storage_scope != LOCAL_PRIVATE_OPFS_SCOPE {
        return finalize_blocked_receipt(
            state,
            seq,
            timestamp_iso,
            &pack.id,
            scenario_id,
            choice_id,
            "",
            DecisionVerdict::Refused,
            vec!["shacl".to_string()],
            Some(RULE_SHACL_STRUCTURAL.to_string()),
            format!(
                "Refused by privacy gate: storage_scope must be '{LOCAL_PRIVATE_OPFS_SCOPE}'."
            ),
        );
    }

    let Some(scenario) = pack.scenario(scenario_id) else {
        return finalize_blocked_receipt(
            state,
            seq,
            timestamp_iso,
            &pack.id,
            scenario_id,
            choice_id,
            "",
            DecisionVerdict::Refused,
            vec!["shacl".to_string()],
            Some(RULE_SHACL_STRUCTURAL.to_string()),
            format!(
                "Refused by SHACL structural gate: scenario '{scenario_id}' does not exist in pack '{}'.",
                pack.id
            ),
        );
    };

    let Some(node) = scenario.nodes.iter().find(|n| n.id == node_id) else {
        return finalize_blocked_receipt(
            state,
            seq,
            timestamp_iso,
            &pack.id,
            scenario_id,
            choice_id,
            "",
            DecisionVerdict::Refused,
            vec!["shacl".to_string()],
            Some(RULE_SHACL_STRUCTURAL.to_string()),
            format!(
                "Refused by SHACL structural gate: node '{node_id}' does not exist in scenario '{scenario_id}'."
            ),
        );
    };

    let Some(choice) = node.choices.iter().find(|c| c.id == choice_id) else {
        return finalize_blocked_receipt(
            state,
            seq,
            timestamp_iso,
            &pack.id,
            scenario_id,
            choice_id,
            "",
            DecisionVerdict::Refused,
            vec!["shacl".to_string()],
            Some(RULE_SHACL_STRUCTURAL.to_string()),
            format!(
                "Refused by SHACL structural gate: choice '{choice_id}' does not exist on node '{node_id}'."
            ),
        );
    };

    let gate_names: Vec<String> = choice
        .logic_gates
        .iter()
        .map(|g| g.as_str().to_string())
        .collect();

    if choice.action_iri.trim().is_empty()
        || choice.logic_gates.is_empty()
        || choice.effects.is_empty()
    {
        return finalize_blocked_receipt(
            state,
            seq,
            timestamp_iso,
            &pack.id,
            scenario_id,
            choice_id,
            &choice.action_iri,
            DecisionVerdict::Refused,
            ensure_gate(gate_names, LogicGate::Shacl),
            Some(RULE_SHACL_STRUCTURAL.to_string()),
            format!(
                "Refused by SHACL structural gate: choice '{choice_id}' is missing action_iri, logic_gates, or declared effects."
            ),
        );
    }

    // -----------------------------------------------------------------------
    // 2. Deontic role-authority gate
    // -----------------------------------------------------------------------
    let permitted_roles: &[String] = if !choice.requires_role.is_empty() {
        &choice.requires_role
    } else {
        &scenario.applicable_roles
    };

    if !permitted_roles.is_empty()
        && !permitted_roles
            .iter()
            .any(|r| r == &state.role_id || r == state.perspective.as_str())
    {
        let why = format!(
            "Refused by Deontic role-authority gate: active role '{}' ({}) is not authorised to execute '{}' ({}); permitted roles: [{}].",
            state.role_id,
            state.perspective.as_str(),
            choice.label,
            choice.action_iri,
            permitted_roles.join(", ")
        );
        return finalize_blocked_receipt(
            state,
            seq,
            timestamp_iso,
            &pack.id,
            scenario_id,
            choice_id,
            &choice.action_iri,
            DecisionVerdict::Refused,
            ensure_gate(gate_names, LogicGate::Deontic),
            Some(RULE_DEONTIC_ROLE_AUTHORITY.to_string()),
            why,
        );
    }

    // -----------------------------------------------------------------------
    // 3. Linear-budget & capacity affordability gates (prevent silent overdraft)
    // -----------------------------------------------------------------------
    if let Some(min_cash) = choice.min_cash_aud {
        if state.ledgers.person.cash_aud + BUDGET_EPSILON_AUD < min_cash {
            let shortfall = min_cash - state.ledgers.person.cash_aud;
            let why = format!(
                "Held by Linear-Budget gate: requires ${min_cash:.2} AUD personal cash, available ${:.2} AUD (shortfall ${shortfall:.2} AUD).",
                state.ledgers.person.cash_aud
            );
            return finalize_blocked_receipt(
                state,
                seq,
                timestamp_iso,
                &pack.id,
                scenario_id,
                choice_id,
                &choice.action_iri,
                DecisionVerdict::Held,
                ensure_gate(gate_names, LogicGate::LinearBudget),
                Some(RULE_LINEAR_BUDGET_GUARD.to_string()),
                why,
            );
        }
    }

    let mut person_delta_aud = 0.0_f64;
    let mut community_delta_aud = 0.0_f64;
    let mut project_delta_aud = 0.0_f64;
    let mut community_delta_bays = 0_i64;

    for effect in &choice.effects {
        match effect.scope {
            ConsequenceScope::Person => {
                person_delta_aud += effect.delta_aud.unwrap_or(0.0);
            }
            ConsequenceScope::Community => {
                community_delta_aud += effect.delta_aud.unwrap_or(0.0);
                community_delta_bays += effect.delta_bays.unwrap_or(0);
            }
            ConsequenceScope::Project => {
                project_delta_aud += effect.delta_aud.unwrap_or(0.0);
            }
            ConsequenceScope::Ecology | ConsequenceScope::Delayed => {}
        }
    }

    if person_delta_aud < 0.0
        && state.ledgers.person.cash_aud + person_delta_aud < -BUDGET_EPSILON_AUD
    {
        let needed = -person_delta_aud;
        let shortfall = needed - state.ledgers.person.cash_aud;
        let why = format!(
            "Held by Linear-Budget gate: Person ledger debit of ${needed:.2} AUD exceeds available cash ${:.2} AUD (shortfall ${shortfall:.2} AUD).",
            state.ledgers.person.cash_aud
        );
        return finalize_blocked_receipt(
            state,
            seq,
            timestamp_iso,
            &pack.id,
            scenario_id,
            choice_id,
            &choice.action_iri,
            DecisionVerdict::Held,
            ensure_gate(gate_names, LogicGate::LinearBudget),
            Some(RULE_LINEAR_BUDGET_GUARD.to_string()),
            why,
        );
    }

    if community_delta_aud < 0.0
        && state.ledgers.community.treasury_aud + community_delta_aud < -BUDGET_EPSILON_AUD
    {
        let needed = -community_delta_aud;
        let shortfall = needed - state.ledgers.community.treasury_aud;
        let why = format!(
            "Held by Linear-Budget gate: Community treasury disbursement of ${needed:.2} AUD exceeds available treasury ${:.2} AUD (shortfall ${shortfall:.2} AUD).",
            state.ledgers.community.treasury_aud
        );
        return finalize_blocked_receipt(
            state,
            seq,
            timestamp_iso,
            &pack.id,
            scenario_id,
            choice_id,
            &choice.action_iri,
            DecisionVerdict::Held,
            ensure_gate(gate_names, LogicGate::LinearBudget),
            Some(RULE_LINEAR_BUDGET_GUARD.to_string()),
            why,
        );
    }

    if project_delta_aud < 0.0
        && state.ledgers.project.council_capex_remaining_aud + project_delta_aud
            < -BUDGET_EPSILON_AUD
    {
        let needed = -project_delta_aud;
        let shortfall = needed - state.ledgers.project.council_capex_remaining_aud;
        let why = format!(
            "Held by Linear-Budget gate: Project capex commitment of ${needed:.2} AUD exceeds remaining council capex ${:.2} AUD (shortfall ${shortfall:.2} AUD).",
            state.ledgers.project.council_capex_remaining_aud
        );
        return finalize_blocked_receipt(
            state,
            seq,
            timestamp_iso,
            &pack.id,
            scenario_id,
            choice_id,
            &choice.action_iri,
            DecisionVerdict::Held,
            ensure_gate(gate_names, LogicGate::LinearBudget),
            Some(RULE_LINEAR_BUDGET_GUARD.to_string()),
            why,
        );
    }

    if community_delta_bays < 0
        && (state.ledgers.community.available_bays as i64) + community_delta_bays < 0
    {
        let requested = (-community_delta_bays) as u64;
        let why = format!(
            "Held by Linear-Budget capacity gate: requires {requested} available community bay(s), available {}.",
            state.ledgers.community.available_bays
        );
        return finalize_blocked_receipt(
            state,
            seq,
            timestamp_iso,
            &pack.id,
            scenario_id,
            choice_id,
            &choice.action_iri,
            DecisionVerdict::Held,
            ensure_gate(gate_names, LogicGate::LinearBudget),
            Some(RULE_LINEAR_BUDGET_GUARD.to_string()),
            why,
        );
    }

    // -----------------------------------------------------------------------
    // 4. Apply declared effects strictly to their declared ledger scopes
    // -----------------------------------------------------------------------
    let mut primary_rule_iri: Option<String> = None;
    let mut summary_parts: Vec<String> = Vec::with_capacity(choice.effects.len());

    for effect in &choice.effects {
        if primary_rule_iri.is_none() {
            primary_rule_iri = effect.rule_iri.clone();
        }
        summary_parts.push(effect.summary.clone());

        match effect.scope {
            ConsequenceScope::Person => {
                if let Some(d_aud) = effect.delta_aud {
                    state.ledgers.person.cash_aud += d_aud;
                }
                if let Some(d_wk) = effect.delta_weekly_aud {
                    if d_wk < 0.0 {
                        state.ledgers.person.weekly_expenses_aud += -d_wk;
                    } else if d_wk > 0.0 {
                        // Cost-saving capital investments (negative/zero upfront cash delta)
                        // reduce recurring weekly expenses first; positive earnings increase income.
                        if effect.delta_aud.unwrap_or(0.0) <= 0.0
                            && state.ledgers.person.weekly_expenses_aud > 0.0
                        {
                            let reduction = d_wk.min(state.ledgers.person.weekly_expenses_aud);
                            state.ledgers.person.weekly_expenses_aud -= reduction;
                            let remainder = d_wk - reduction;
                            if remainder > 0.0 {
                                state.ledgers.person.weekly_income_aud += remainder;
                            }
                        } else {
                            state.ledgers.person.weekly_income_aud += d_wk;
                        }
                    }
                }
            }
            ConsequenceScope::Community => {
                if let Some(d_aud) = effect.delta_aud {
                    state.ledgers.community.treasury_aud += d_aud;
                }
                if let Some(d_bays) = effect.delta_bays {
                    if d_bays < 0 {
                        let taken = (-d_bays) as u64;
                        state.ledgers.community.available_bays =
                            state.ledgers.community.available_bays.saturating_sub(taken);
                        state.ledgers.community.occupied_bays =
                            state.ledgers.community.occupied_bays.saturating_add(taken);
                        if state.perspective == RolePerspective::PersonRebuilding {
                            state.ledgers.person.shelter_status = ShelterStatus::CommunityGroundBay;
                        }
                    } else if d_bays > 0 {
                        state.ledgers.community.available_bays = state
                            .ledgers
                            .community
                            .available_bays
                            .saturating_add(d_bays as u64);
                    }
                }
                if effect.certainty == CertaintyLevel::Disputed {
                    push_unique(&mut state.ledgers.community.recorded_dissents, &effect.summary);
                } else if effect.certainty == CertaintyLevel::Known {
                    if let Some(rule) = effect.rule_iri.as_deref() {
                        push_unique(&mut state.ledgers.community.active_agreements, rule);
                    }
                }
            }
            ConsequenceScope::Project => {
                if let Some(d_aud) = effect.delta_aud {
                    state.ledgers.project.council_capex_remaining_aud += d_aud;
                }
                if let Some(d_wk) = effect.delta_weekly_aud {
                    state.ledgers.project.council_annual_opex_aud += d_wk * WEEKS_PER_YEAR;
                }
                if let Some(d_wait) = effect.delta_waitlist {
                    state.ledgers.project.waitlist_households =
                        apply_signed_u64(state.ledgers.project.waitlist_households, d_wait);
                }
                if let Some(d_bays) = effect.delta_bays {
                    if d_bays > 0 && effect.delta_aud.unwrap_or(0.0) < 0.0 {
                        state.ledgers.project.ground_status = Some(if d_bays >= 18 {
                            GroundStatus::FullApproved
                        } else {
                            GroundStatus::PilotApproved
                        });
                    } else if d_bays == 0
                        && effect.delta_aud == Some(0.0)
                        && matches!(
                            state.ledgers.project.ground_status,
                            None | Some(GroundStatus::Proposed)
                        )
                    {
                        state.ledgers.project.ground_status = Some(GroundStatus::Deferred);
                    }
                }
            }
            ConsequenceScope::Delayed => {
                if let Some(d_wk) = effect.delta_weekly_aud {
                    state.ledgers.project.council_annual_opex_aud += d_wk * WEEKS_PER_YEAR;
                }
                if let Some(d_wait) = effect.delta_waitlist {
                    state.ledgers.project.waitlist_households =
                        apply_signed_u64(state.ledgers.project.waitlist_households, d_wait);
                }
                if effect.certainty == CertaintyLevel::Disputed {
                    push_unique(&mut state.ledgers.community.recorded_dissents, &effect.summary);
                }
            }
            ConsequenceScope::Ecology => {
                // Ecological consequences are recorded verbatim in the receipt & event log
                // without altering financial ledgers.
            }
        }
    }

    let why = summary_parts.join(" ");
    state.revised_at = timestamp_iso.to_string();
    state.event_log.push(DecisionEventRecord {
        seq,
        timestamp: timestamp_iso.to_string(),
        pack_id: pack.id.clone(),
        scenario_id: scenario_id.to_string(),
        choice_id: choice_id.to_string(),
        action_iri: choice.action_iri.clone(),
        verdict: DecisionVerdict::Accepted,
        logic_gates: gate_names.clone(),
        receipt_summary: why.clone(),
    });

    DecisionReceipt {
        seq,
        pack_id: pack.id.clone(),
        scenario_id: scenario_id.to_string(),
        choice_id: choice_id.to_string(),
        action_iri: choice.action_iri.clone(),
        verdict: DecisionVerdict::Accepted,
        logic_gates: gate_names,
        rule_iri: primary_rule_iri,
        why,
        effects: choice.effects.clone(),
        ledgers: state.ledgers.clone(),
        next_node_id: choice.next_node_id.clone(),
    }
}

/// Deterministically replay an ordered `DecisionEventRecord` log from an initial role state
/// against a `WorldPack`, verifying sequence monotonicity, pack identity, and verdict parity.
pub fn replay_event_log(
    initial_state: &LifeChapterRoleState,
    pack: &WorldPack,
    events: &[DecisionEventRecord],
) -> Result<LifeChapterRoleState, String> {
    initial_state.validate()?;
    let mut state = initial_state.clone();
    state.event_log.clear();

    for (idx, event) in events.iter().enumerate() {
        let expected_seq = (idx as u64) + 1;
        if event.seq != expected_seq {
            return Err(format!(
                "Replay sequence mismatch at index {idx}: expected seq {expected_seq}, got {}",
                event.seq
            ));
        }
        if event.pack_id != pack.id {
            return Err(format!(
                "Replay pack mismatch at seq {}: event pack '{}' != provided pack '{}'",
                event.seq, event.pack_id, pack.id
            ));
        }

        let node_id = resolve_node_id_for_event(pack, event).unwrap_or("");
        let receipt = evaluate_decision(
            &mut state,
            pack,
            &event.scenario_id,
            node_id,
            &event.choice_id,
            &event.timestamp,
        );

        if receipt.verdict != event.verdict {
            return Err(format!(
                "Replay verdict divergence at seq {} ({}/{}): expected {:?}, replayed {:?}",
                event.seq, event.scenario_id, event.choice_id, event.verdict, receipt.verdict
            ));
        }
    }

    Ok(state)
}

fn resolve_node_id_for_event<'a>(
    pack: &'a WorldPack,
    event: &DecisionEventRecord,
) -> Option<&'a str> {
    let scenario = pack.scenario(&event.scenario_id)?;
    if !event.action_iri.is_empty() {
        if let Some(node) = scenario.nodes.iter().find(|n| {
            n.choices
                .iter()
                .any(|c| c.id == event.choice_id && c.action_iri == event.action_iri)
        }) {
            return Some(node.id.as_str());
        }
    }
    scenario
        .nodes
        .iter()
        .find(|n| n.choices.iter().any(|c| c.id == event.choice_id))
        .map(|n| n.id.as_str())
}

#[allow(clippy::too_many_arguments)]
fn finalize_blocked_receipt(
    state: &mut LifeChapterRoleState,
    seq: u64,
    timestamp_iso: &str,
    pack_id: &str,
    scenario_id: &str,
    choice_id: &str,
    action_iri: &str,
    verdict: DecisionVerdict,
    logic_gates: Vec<String>,
    rule_iri: Option<String>,
    why: String,
) -> DecisionReceipt {
    state.revised_at = timestamp_iso.to_string();
    state.event_log.push(DecisionEventRecord {
        seq,
        timestamp: timestamp_iso.to_string(),
        pack_id: pack_id.to_string(),
        scenario_id: scenario_id.to_string(),
        choice_id: choice_id.to_string(),
        action_iri: action_iri.to_string(),
        verdict,
        logic_gates: logic_gates.clone(),
        receipt_summary: why.clone(),
    });

    DecisionReceipt {
        seq,
        pack_id: pack_id.to_string(),
        scenario_id: scenario_id.to_string(),
        choice_id: choice_id.to_string(),
        action_iri: action_iri.to_string(),
        verdict,
        logic_gates,
        rule_iri,
        why,
        effects: Vec::new(),
        ledgers: state.ledgers.clone(),
        next_node_id: None,
    }
}

fn ensure_gate(mut gates: Vec<String>, gate: LogicGate) -> Vec<String> {
    let name = gate.as_str();
    if !gates.iter().any(|g| g == name) {
        gates.push(name.to_string());
    }
    gates
}

fn push_unique(list: &mut Vec<String>, value: &str) {
    if !list.iter().any(|item| item == value) {
        list.push(value.to_string());
    }
}

fn apply_signed_u64(base: u64, delta: i64) -> u64 {
    if delta >= 0 {
        base.saturating_add(delta as u64)
    } else {
        base.saturating_sub(delta.unsigned_abs())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load_civics_pack() -> WorldPack {
        let pack_file = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/ewm/packs/civics-welfare/pack.json");
        let raw = std::fs::read_to_string(&pack_file)
            .expect("failed reading real civics-welfare/pack.json");
        WorldPack::from_json(&raw).expect("failed parsing real civics-welfare/pack.json")
    }

    fn init_role(pack: &WorldPack, role_id: &str) -> LifeChapterRoleState {
        let role = pack
            .role(role_id)
            .unwrap_or_else(|| panic!("missing role {role_id}"));
        LifeChapterRoleState::from_pack_role(
            &format!("local-{role_id}"),
            role,
            "2026-12-02T09:00:00Z",
        )
    }

    #[test]
    fn person_rebuilding_full_walkabout_updates_only_declared_scopes() {
        let pack = load_civics_pack();
        let mut state = init_role(&pack, "person-rebuilding");

        // Starting snapshot from real pack.json
        assert_eq!(state.ledgers.person.cash_aud, 1200.0);
        assert_eq!(state.ledgers.person.weekly_income_aud, 600.0);
        assert_eq!(state.ledgers.community.treasury_aud, 45_000.0);
        assert_eq!(state.ledgers.community.available_bays, 12);
        assert_eq!(state.ledgers.project.council_capex_remaining_aud, 1_850_000.0);

        // Step 1: Choose Passat + Jayco (-$250 cash, -$125/wk)
        let r1 = evaluate_decision(
            &mut state,
            &pack,
            "walkabout-first-week",
            "choose-rig",
            "rig-passat-jayco",
            "2026-12-02T09:05:00Z",
        );
        assert_eq!(r1.verdict, DecisionVerdict::Accepted);
        assert_eq!(r1.next_node_id.as_deref(), Some("choose-shelter-bay"));
        assert_eq!(state.ledgers.person.cash_aud, 950.0);
        assert_eq!(state.ledgers.person.weekly_expenses_aud, 125.0);
        assert_eq!(state.ledgers.community.treasury_aud, 45_000.0);
        assert_eq!(state.ledgers.project.council_capex_remaining_aud, 1_850_000.0);

        // Step 2: Community Ground Powered Bay (-$105 person, +$105 community, -1 bay)
        let r2 = evaluate_decision(
            &mut state,
            &pack,
            "walkabout-first-week",
            "choose-shelter-bay",
            "bay-community-ground",
            "2026-12-02T09:10:00Z",
        );
        assert_eq!(r2.verdict, DecisionVerdict::Accepted);
        assert_eq!(state.ledgers.person.cash_aud, 845.0);
        assert_eq!(state.ledgers.person.weekly_expenses_aud, 230.0);
        assert_eq!(
            state.ledgers.person.shelter_status,
            ShelterStatus::CommunityGroundBay
        );
        assert_eq!(state.ledgers.community.treasury_aud, 45_105.0);
        assert_eq!(state.ledgers.community.available_bays, 11);
        assert_eq!(state.ledgers.community.occupied_bays, 1);

        // Step 3: Fit portable solar (-$260 cash, +$20/wk expense saving)
        let r3 = evaluate_decision(
            &mut state,
            &pack,
            "walkabout-first-week",
            "energy-connectivity",
            "invest-portable-solar",
            "2026-12-02T09:15:00Z",
        );
        assert_eq!(r3.verdict, DecisionVerdict::Accepted);
        assert_eq!(state.ledgers.person.cash_aud, 585.0);
        assert_eq!(state.ledgers.person.weekly_expenses_aud, 210.0);

        // Step 4: Paid local repair shift (+$280 person, +$140/wk income, -$280 community)
        let r4 = evaluate_decision(
            &mut state,
            &pack,
            "walkabout-first-week",
            "contribution-or-paid",
            "paid-local-repair-shift",
            "2026-12-02T09:20:00Z",
        );
        assert_eq!(r4.verdict, DecisionVerdict::Accepted);
        assert_eq!(r4.next_node_id, None);
        assert_eq!(state.ledgers.person.cash_aud, 865.0);
        assert_eq!(state.ledgers.person.weekly_income_aud, 740.0);
        assert_eq!(state.ledgers.community.treasury_aud, 44_825.0);
        assert_eq!(state.ledgers.project.council_capex_remaining_aud, 1_850_000.0);
        assert_eq!(state.event_log.len(), 4);
    }

    #[test]
    fn council_officer_approve_full_hub_updates_project_and_community_without_double_counting_bays()
    {
        let pack = load_civics_pack();
        let mut state = init_role(&pack, "council-officer");

        let r1 = evaluate_decision(
            &mut state,
            &pack,
            "council-ground-determination",
            "review-evidence",
            "admit-separated-series",
            "2026-12-02T10:00:00Z",
        );
        assert_eq!(r1.verdict, DecisionVerdict::Accepted);

        let r2 = evaluate_decision(
            &mut state,
            &pack,
            "council-ground-determination",
            "grant-determination",
            "approve-full-hub",
            "2026-12-02T10:05:00Z",
        );
        assert_eq!(r2.verdict, DecisionVerdict::Accepted);
        assert_eq!(state.ledgers.project.council_capex_remaining_aud, 400_000.0);
        assert_eq!(state.ledgers.project.waitlist_households, 282);
        assert_eq!(
            state.ledgers.project.ground_status,
            Some(GroundStatus::FullApproved)
        );
        // Exactly 24 bays commissioned (NOT double-counted to 48).
        assert_eq!(state.ledgers.community.available_bays, 24);
        // Council Officer personal cash ledger remains untouched!
        assert_eq!(state.ledgers.person.cash_aud, 6400.0);
    }

    #[test]
    fn council_officer_refuse_defer_preserves_capex_and_applies_delayed_crisis_cost_shift() {
        let pack = load_civics_pack();
        let mut state = init_role(&pack, "council-officer");

        let _ = evaluate_decision(
            &mut state,
            &pack,
            "council-ground-determination",
            "review-evidence",
            "admit-separated-series",
            "2026-12-02T10:00:00Z",
        );

        let r2 = evaluate_decision(
            &mut state,
            &pack,
            "council-ground-determination",
            "grant-determination",
            "refuse-defer",
            "2026-12-02T10:05:00Z",
        );
        assert_eq!(r2.verdict, DecisionVerdict::Accepted);
        assert_eq!(
            state.ledgers.project.council_capex_remaining_aud,
            1_850_000.0
        );
        assert_eq!(state.ledgers.community.available_bays, 0);
        assert_eq!(state.ledgers.project.waitlist_households, 338);
        assert_eq!(
            state.ledgers.project.ground_status,
            Some(GroundStatus::Deferred)
        );
        // Crisis motel cost shift: -$3,173/wk * 52 = -$164,996/yr against $240,000 envelope.
        assert!((state.ledgers.project.council_annual_opex_aud - 75_004.0).abs() < 1e-6);
    }

    #[test]
    fn deontic_role_gate_refuses_person_rebuilding_executing_council_capex_approval() {
        let pack = load_civics_pack();
        let mut state = init_role(&pack, "person-rebuilding");
        let before = state.ledgers.clone();

        let receipt = evaluate_decision(
            &mut state,
            &pack,
            "council-ground-determination",
            "grant-determination",
            "approve-full-hub",
            "2026-12-02T11:00:00Z",
        );

        assert_eq!(receipt.verdict, DecisionVerdict::Refused);
        assert_eq!(
            receipt.rule_iri.as_deref(),
            Some(RULE_DEONTIC_ROLE_AUTHORITY)
        );
        assert!(receipt.logic_gates.iter().any(|g| g == "deontic"));
        assert!(receipt.why.contains("Deontic role-authority gate"));
        assert!(receipt.why.contains("council-officer"));
        assert_eq!(state.ledgers, before);
        assert_eq!(state.event_log.len(), 1);
        assert_eq!(state.event_log[0].verdict, DecisionVerdict::Refused);
    }

    #[test]
    fn linear_budget_gate_holds_overdraft_for_person_cash_and_council_capex() {
        let pack = load_civics_pack();

        // Case A: Person Rebuilding with only $100 cash cannot book $315 commercial park.
        let mut person = init_role(&pack, "person-rebuilding");
        person.ledgers.person.cash_aud = 100.0;
        let receipt_p = evaluate_decision(
            &mut person,
            &pack,
            "walkabout-first-week",
            "choose-shelter-bay",
            "bay-commercial-park",
            "2026-12-02T11:10:00Z",
        );
        assert_eq!(receipt_p.verdict, DecisionVerdict::Held);
        assert_eq!(
            receipt_p.rule_iri.as_deref(),
            Some(RULE_LINEAR_BUDGET_GUARD)
        );
        assert!(receipt_p.why.contains("shortfall $215.00 AUD"));
        assert_eq!(person.ledgers.person.cash_aud, 100.0);

        // Case B: Council Officer with $400k capex remaining cannot approve a second $1.45M hub.
        let mut officer = init_role(&pack, "council-officer");
        officer.ledgers.project.council_capex_remaining_aud = 400_000.0;
        let receipt_c = evaluate_decision(
            &mut officer,
            &pack,
            "council-ground-determination",
            "grant-determination",
            "approve-full-hub",
            "2026-12-02T11:15:00Z",
        );
        assert_eq!(receipt_c.verdict, DecisionVerdict::Held);
        assert_eq!(
            receipt_c.rule_iri.as_deref(),
            Some(RULE_LINEAR_BUDGET_GUARD)
        );
        assert!(receipt_c.why.contains("shortfall $1050000.00 AUD"));
        assert_eq!(officer.ledgers.project.council_capex_remaining_aud, 400_000.0);
    }

    #[test]
    fn shacl_structural_gate_refuses_missing_nodes_and_non_violent_violations() {
        let mut pack = load_civics_pack();
        let mut state = init_role(&pack, "person-rebuilding");

        let missing = evaluate_decision(
            &mut state,
            &pack,
            "walkabout-first-week",
            "missing-node",
            "rig-passat-solo",
            "2026-12-02T11:20:00Z",
        );
        assert_eq!(missing.verdict, DecisionVerdict::Refused);
        assert_eq!(missing.rule_iri.as_deref(), Some(RULE_SHACL_STRUCTURAL));

        pack.non_violent = false;
        let non_violent_fail = evaluate_decision(
            &mut state,
            &pack,
            "walkabout-first-week",
            "choose-rig",
            "rig-passat-solo",
            "2026-12-02T11:21:00Z",
        );
        assert_eq!(non_violent_fail.verdict, DecisionVerdict::Refused);
        assert_eq!(
            non_violent_fail.rule_iri.as_deref(),
            Some(RULE_NON_VIOLENT_INVARIANT)
        );
    }

    #[test]
    fn community_steward_paraconsistent_dissent_is_recorded_without_erasure() {
        let pack = load_civics_pack();
        let mut steward = init_role(&pack, "community-steward");

        let r1 = evaluate_decision(
            &mut steward,
            &pack,
            "steward-microgrid-repair",
            "audit-prior-record",
            "bypass-consultation",
            "2026-12-02T12:00:00Z",
        );
        assert_eq!(r1.verdict, DecisionVerdict::Accepted);
        assert_eq!(steward.ledgers.community.recorded_dissents.len(), 1);

        let r2 = evaluate_decision(
            &mut steward,
            &pack,
            "steward-microgrid-repair",
            "microgrid-contract",
            "claim-solo-credit",
            "2026-12-02T12:05:00Z",
        );
        assert_eq!(r2.verdict, DecisionVerdict::Accepted);
        assert_eq!(steward.ledgers.community.treasury_aud, 43_200.0);
        assert_eq!(steward.ledgers.community.recorded_dissents.len(), 2);

        let r3 = evaluate_decision(
            &mut steward,
            &pack,
            "steward-microgrid-repair",
            "dispute-restitution",
            "enact-restitution",
            "2026-12-02T12:10:00Z",
        );
        assert_eq!(r3.verdict, DecisionVerdict::Accepted);
        assert_eq!(steward.ledgers.community.treasury_aud, 41_000.0);
        assert_eq!(steward.ledgers.community.available_bays, 13);
        // Prior paraconsistent dissents remain visible (never erased).
        assert_eq!(steward.ledgers.community.recorded_dissents.len(), 2);
    }

    #[test]
    fn replay_event_log_reproduces_exact_final_state_deterministically() {
        let pack = load_civics_pack();
        let initial = init_role(&pack, "person-rebuilding");
        let mut live = initial.clone();

        // Mix accepted choices, a Deontic refusal, and another accepted choice.
        evaluate_decision(
            &mut live,
            &pack,
            "walkabout-first-week",
            "choose-rig",
            "rig-passat-jayco",
            "2026-12-02T13:00:00Z",
        );
        evaluate_decision(
            &mut live,
            &pack,
            "council-ground-determination",
            "grant-determination",
            "approve-full-hub",
            "2026-12-02T13:01:00Z",
        );
        evaluate_decision(
            &mut live,
            &pack,
            "walkabout-first-week",
            "choose-shelter-bay",
            "bay-community-ground",
            "2026-12-02T13:02:00Z",
        );
        evaluate_decision(
            &mut live,
            &pack,
            "walkabout-first-week",
            "energy-connectivity",
            "keep-cash-buffer",
            "2026-12-02T13:03:00Z",
        );

        let replayed = replay_event_log(&initial, &pack, &live.event_log)
            .expect("deterministic replay should succeed");
        assert_eq!(replayed, live);
    }

    #[test]
    fn decision_receipt_matches_bridge_contract_and_forbids_morality_score() {
        let pack = load_civics_pack();
        let mut state = init_role(&pack, "council-officer");

        let receipt = evaluate_decision(
            &mut state,
            &pack,
            "council-ground-determination",
            "grant-determination",
            "stage-pilot-10",
            "2026-12-02T14:00:00Z",
        );
        let payload = receipt.to_event_json();

        assert_eq!(payload["seq"], 1);
        assert_eq!(payload["pack_id"], "civics-welfare");
        assert_eq!(payload["scenario_id"], "council-ground-determination");
        assert_eq!(payload["choice_id"], "stage-pilot-10");
        assert_eq!(payload["verdict"], "accepted");
        assert!(payload["logic_gates"].is_array());
        assert!(payload["why"].is_string());
        assert!(payload["effects"].is_array());
        assert!(payload["ledgers"]["person"].is_object());
        assert!(payload["ledgers"]["community"].is_object());
        assert!(payload["ledgers"]["project"].is_object());

        let serialized_state = serde_json::to_string(&state).unwrap();
        assert!(!serialized_state.contains("morality"));
        assert!(!serialized_state.contains("human_worth"));
    }
}
