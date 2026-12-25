//! Separated Three-Scope Ledgers, Role State & Decision Receipt types (`life-chapter-role/v1`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::activity::{ConsequenceDimension, PackRoleRef, RolePerspective};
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

pub(super) const BUDGET_EPSILON_AUD: f64 = 1e-6;
pub(super) const WEEKS_PER_YEAR: f64 = 52.0;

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
