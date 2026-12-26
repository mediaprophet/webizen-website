//! Unit tests for `WorldPack` validation, QECP signing, and trigger evaluation.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::qecp_signatures::{QecpSignatureAlg, QecpSigningKeypair};
use std::path::PathBuf;

fn pack_path(slug: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/ewm/packs")
        .join(slug)
        .join("pack.q42.yaml")
}

fn load_real_pack(slug: &str) -> WorldPack {
    let raw = std::fs::read_to_string(pack_path(slug))
        .unwrap_or_else(|e| panic!("failed reading {slug}/pack.q42.yaml: {e}"));
    WorldPack::from_yaml_ld(&raw)
        .unwrap_or_else(|e| panic!("failed deserializing/validating {slug}/pack.q42.yaml: {e}"))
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

        let yaml_serialized = webizen_cartridge::encode_yaml_value(&pack).unwrap();
        let yaml_reparsed = WorldPack::from_yaml_ld(&yaml_serialized).unwrap();
        assert_eq!(yaml_reparsed.validate_signed().unwrap(), alg);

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

#[test]
fn all_migrated_q42_yaml_manifests_compile_via_qualiadb_yaml_ld_q42_auto() {
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let samples = [
        "data/ewm/packs/civics-welfare/pack.q42.yaml",
        "data/ewm/vehicles/passat-b7-jayco.q42.yaml",
        "data/ewm/plenum-world-index.q42.yaml",
        "data/ewm/cartridges/cotter-field-study.cartridge.q42.yaml",
        "data/publications/aaa-production/validation.q42.yaml",
    ];
    for rel in samples {
        let bytes = std::fs::read(repo_root.join(rel))
            .unwrap_or_else(|e| panic!("failed reading {rel}: {e}"));
        let val: serde_json::Value = webizen_cartridge::parse_yaml_value(&bytes)
            .unwrap_or_else(|e| panic!("failed parsing {rel}: {e}"));
        webizen_cartridge::validate_yaml_ld_q42_envelope(&val)
            .unwrap_or_else(|e| panic!("WCTS-0013 envelope invalid for {rel}: {e}"));
        let (quins, _lex, _shape) =
            qualia_core_db::q42::yaml_ld_q42::compile_yaml_ld_q42_auto(&bytes, 42, 1)
                .unwrap_or_else(|e| panic!("compile_yaml_ld_q42_auto failed for {rel}: {e}"));
        assert!(!quins.is_empty(), "{rel} emitted zero NQuins");
        assert!(
            quins.iter().all(|q| q.verify_ecc_parity()),
            "{rel} emitted NQuin failing 5-field ECC parity"
        );
    }
}
