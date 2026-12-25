//! Deterministic event-sourced replay over `DecisionEventRecord` logs.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::activity::WorldPack;
use super::engine::evaluate_decision;
use super::ledgers::{DecisionEventRecord, LifeChapterRoleState};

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
