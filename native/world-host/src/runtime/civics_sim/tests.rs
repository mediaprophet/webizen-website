//! Unit tests for separated three-scope ledgers, deontic gates, and deterministic replay.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::activity::WorldPack;
use super::*;

fn load_civics_pack() -> WorldPack {
    let pack_file = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/ewm/packs/civics-welfare/pack.q42.yaml");
    let raw = std::fs::read_to_string(&pack_file)
        .expect("failed reading real civics-welfare/pack.q42.yaml");
    WorldPack::from_yaml_ld(&raw).expect("failed parsing real civics-welfare/pack.q42.yaml")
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
