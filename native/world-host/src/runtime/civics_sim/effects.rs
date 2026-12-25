//! Ledger effect application and blocked-receipt builder for `civics_sim`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::activity::{
    CertaintyLevel, ConsequenceScope, LogicGate, RolePerspective, ScenarioChoice,
};
use super::ledgers::{
    DecisionEventRecord, DecisionReceipt, DecisionVerdict, GroundStatus, LifeChapterRoleState,
    ShelterStatus, WEEKS_PER_YEAR,
};

pub(super) fn apply_choice_effects(
    state: &mut LifeChapterRoleState,
    choice: &ScenarioChoice,
) -> (Option<String>, String) {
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

    (primary_rule_iri, summary_parts.join(" "))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn finalize_blocked_receipt(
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

pub(super) fn ensure_gate(mut gates: Vec<String>, gate: LogicGate) -> Vec<String> {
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
