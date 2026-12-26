//! Unit tests for `LocalFieldJournal` and multi-role isolation.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use crate::runtime::activity::WorldPack;
use crate::runtime::civics_sim::{
    evaluate_decision, LifeChapterRoleState, LOCAL_PRIVATE_OPFS_SCOPE,
};
use super::*;
use serde_json::json;

fn load_civics_pack() -> WorldPack {
    let pack_file = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/ewm/packs/civics-welfare/pack.q42.yaml");
    let raw = std::fs::read_to_string(&pack_file)
        .expect("failed reading real civics-welfare/pack.q42.yaml");
    WorldPack::from_yaml_ld(&raw).expect("failed parsing real civics-welfare/pack.q42.yaml")
}

#[test]
fn discovery_and_species_recording_deduplicates_and_ignores_blank_entries() {
    let mut journal = LocalFieldJournal::new();
    assert_eq!(journal.storage_scope, LOCAL_PRIVATE_OPFS_SCOPE);

    assert!(journal.record_place("community-grounds"));
    assert!(!journal.record_place("community-grounds"));
    assert!(!journal.record_place("   "));
    assert!(journal.record_place("cotter-bend-campground"));

    assert!(journal.record_species("did:q42:taxon:eucalyptus-camaldulensis"));
    assert!(!journal.record_species("did:q42:taxon:eucalyptus-camaldulensis"));
    assert!(journal.record_species("did:q42:taxon:ornithorhynchus-anatinus"));

    assert!(journal.record_completed_scenario("walkabout-first-week"));
    assert!(!journal.record_completed_scenario("walkabout-first-week"));

    assert_eq!(journal.discovered_places.len(), 2);
    assert_eq!(journal.scanned_species.len(), 2);
    assert_eq!(journal.completed_scenarios.len(), 1);
}

#[test]
fn multi_role_states_remain_strictly_isolated_inside_journal() {
    let pack = load_civics_pack();
    let mut journal = LocalFieldJournal::new();

    let person_role = pack.role("person-rebuilding").unwrap();
    let officer_role = pack.role("council-officer").unwrap();

    let mut person_state = LifeChapterRoleState::from_pack_role(
        "local-person",
        person_role,
        "2026-12-02T09:00:00Z",
    );
    let mut officer_state = LifeChapterRoleState::from_pack_role(
        "local-officer",
        officer_role,
        "2026-12-02T09:00:00Z",
    );

    evaluate_decision(
        &mut person_state,
        &pack,
        "walkabout-first-week",
        "choose-rig",
        "rig-passat-jayco",
        "2026-12-02T09:05:00Z",
    );
    evaluate_decision(
        &mut officer_state,
        &pack,
        "council-ground-determination",
        "grant-determination",
        "approve-full-hub",
        "2026-12-02T09:10:00Z",
    );

    journal
        .upsert_role_state("civics-welfare:person-rebuilding", person_state)
        .unwrap();
    journal
        .upsert_role_state("civics-welfare:council-officer", officer_state)
        .unwrap();

    let p = journal
        .role_state("civics-welfare:person-rebuilding")
        .unwrap();
    let o = journal
        .role_state("civics-welfare:council-officer")
        .unwrap();

    assert_eq!(p.ledgers.person.cash_aud, 950.0);
    assert_eq!(p.ledgers.project.council_capex_remaining_aud, 1_850_000.0);
    assert_eq!(o.ledgers.person.cash_aud, 6400.0);
    assert_eq!(o.ledgers.project.council_capex_remaining_aud, 400_000.0);
    assert_eq!(journal.total_event_count(), 2);
}

#[test]
fn json_pretty_round_trip_preserves_full_journal_and_role_ledgers() {
    let pack = load_civics_pack();
    let mut journal = LocalFieldJournal::new();
    journal.record_place("woodland-camp");
    journal.record_species("did:q42:taxon:vombatus-ursinus");
    journal.record_completed_scenario("walkabout-first-week");

    let mut role_state = LifeChapterRoleState::from_pack_role(
        "local-steward",
        pack.role("community-steward").unwrap(),
        "2026-12-02T10:00:00Z",
    );
    evaluate_decision(
        &mut role_state,
        &pack,
        "steward-microgrid-repair",
        "microgrid-contract",
        "renegotiate-scope",
        "2026-12-02T10:05:00Z",
    );
    journal
        .upsert_role_state("civics-welfare:community-steward", role_state)
        .unwrap();

    let serialized = journal.to_yaml_ld_pretty().unwrap();
    assert!(serialized.starts_with("%YAML 1.2"));
    assert!(serialized.contains("'@context'") || serialized.contains("@context"));
    let restored = LocalFieldJournal::from_yaml_ld(&serialized).unwrap();
    assert_eq!(restored, journal);
}

#[test]
fn enforces_local_private_opfs_storage_scope_and_rejects_cloud_scope() {
    let mut journal = LocalFieldJournal::new();
    journal.storage_scope = "cloud-sync".to_string();
    assert!(journal.to_yaml_ld_pretty().is_err());

    let cloud_yaml = webizen_cartridge::encode_yaml_value(&journal).unwrap();
    let err = LocalFieldJournal::from_yaml_ld(&cloud_yaml).unwrap_err();
    assert!(err.contains(LOCAL_PRIVATE_OPFS_SCOPE));

    let mut no_ctx = LocalFieldJournal::new();
    no_ctx.context = None;
    assert!(no_ctx.to_yaml_ld_pretty().is_err());
    let no_ctx_yaml = webizen_cartridge::encode_yaml_value(&no_ctx).unwrap();
    assert!(LocalFieldJournal::from_yaml_ld(&no_ctx_yaml).is_err());

    let pack = load_civics_pack();
    let mut bad_role = LifeChapterRoleState::from_pack_role(
        "local-person",
        pack.role("person-rebuilding").unwrap(),
        "2026-12-02T10:00:00Z",
    );
    bad_role.storage_scope = "remote-telemetry".to_string();
    let mut clean_journal = LocalFieldJournal::new();
    assert!(clean_journal
        .upsert_role_state("bad-role", bad_role)
        .is_err());
}

#[test]
fn export_summary_event_matches_webizen_journal_update_bridge_contract() {
    let pack = load_civics_pack();
    let mut journal = LocalFieldJournal::new();
    journal.record_place("stromlo-gateway");
    journal.record_place("community-grounds");
    journal.record_species("did:q42:taxon:eucalyptus-melliodora");
    journal.record_completed_scenario("council-ground-determination");

    let mut officer = LifeChapterRoleState::from_pack_role(
        "local-officer",
        pack.role("council-officer").unwrap(),
        "2026-12-02T11:00:00Z",
    );
    evaluate_decision(
        &mut officer,
        &pack,
        "council-ground-determination",
        "review-evidence",
        "admit-separated-series",
        "2026-12-02T11:02:00Z",
    );
    journal
        .upsert_role_state("civics-welfare:council-officer", officer)
        .unwrap();

    let payload = journal.export_summary_event_json();
    assert_eq!(
        payload["discovered_places"],
        json!(["community-grounds", "stromlo-gateway"])
    );
    assert_eq!(
        payload["scanned_species"],
        json!(["did:q42:taxon:eucalyptus-melliodora"])
    );
    assert_eq!(
        payload["completed_scenarios"],
        json!(["council-ground-determination"])
    );
    assert_eq!(payload["event_count"], 1);
    // Must NOT expose private personal cash or role_states inside the summary event.
    assert!(payload.get("role_states").is_none());
    assert!(payload.get("ledgers").is_none());
}
