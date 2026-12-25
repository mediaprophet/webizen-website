//! Deterministic SHACL, Deontic Role-Authority, and Linear-Budget decision evaluator.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::activity::{ConsequenceScope, LogicGate, WorldPack, WORLD_PACK_SCHEMA};
use super::effects::{apply_choice_effects, ensure_gate, finalize_blocked_receipt};
use super::ledgers::{
    DecisionEventRecord, DecisionReceipt, DecisionVerdict, LifeChapterRoleState,
    BUDGET_EPSILON_AUD, LOCAL_PRIVATE_OPFS_SCOPE, RULE_DEONTIC_ROLE_AUTHORITY,
    RULE_LINEAR_BUDGET_GUARD, RULE_NON_VIOLENT_INVARIANT, RULE_SHACL_STRUCTURAL,
};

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
    let (primary_rule_iri, why) = apply_choice_effects(state, choice);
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
