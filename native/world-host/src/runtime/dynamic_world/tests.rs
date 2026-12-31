// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for DynamicWorld container verification, QECP social contributions, and CDN resolution.

use super::*;
use crate::qecp_signatures::{QecpSignatureAlg, QecpSigningKeypair};
use std::collections::BTreeSet;

fn contributor_keypair(contributor: &str, alg: QecpSignatureAlg) -> QecpSigningKeypair {
    QecpSigningKeypair::from_domain_label(alg, contributor)
        .expect("deterministic QECP keygen must succeed")
}

fn sample_contribution(
    id: &str,
    contributor: &str,
    scope: &str,
    tris: u64,
    competes: Vec<&str>,
) -> WorldContribution {
    sample_contribution_with_alg(
        id,
        contributor,
        scope,
        tris,
        competes,
        QecpSignatureAlg::Ed25519MlDsa87,
    )
}

fn sample_contribution_with_alg(
    id: &str,
    contributor: &str,
    scope: &str,
    tris: u64,
    competes: Vec<&str>,
    alg: QecpSignatureAlg,
) -> WorldContribution {
    let mut c = WorldContribution {
        context: Some(serde_json::json!({
            "@vocab": "https://ns.civics.au/qualiadb/core#",
            "qdb": "https://ns.civics.au/qualiadb/core#",
            "webizen": "https://ns.civics.au/webizen/fiduciary#",
            "hro": "https://ns.civics.au/human-rights-odrl#",
            "dcat": "http://www.w3.org/ns/dcat#"
        })),
        iri: Some(format!("urn:qualia:contribution:{id}")),
        rdf_type: Some(serde_json::json!(["HypermediaAssetManifest", "dcat:Dataset", "webizen:WorldContribution"])),
        schema: WORLD_CONTRIBUTION_SCHEMA.into(),
        id: id.into(),
        version: "1.0.0".into(),
        title: format!("Contribution {id}"),
        summary: Some("Community-authored solar bench".into()),
        non_violent: true,
        contributor: ContributorIdentity {
            identifier: contributor.into(),
            display_name: "Ada".into(),
            role: "participant".into(),
            pod_uri: None,
            public_key_hex: None,
            signature_alg: None,
            signature_hex: None,
        },
        scope: scope.into(),
        stewardship: StewardshipMeta {
            kind: "shared-ground-proposal".into(),
            proposal_status: "proposed".into(),
            host_agreement_iri: None,
            supersedes_id: None,
            competes_with_ids: competes.into_iter().map(String::from).collect(),
        },
        anchor_enu_m: vec![330.0, 55.1],
        anchor_wgs84: None,
        yaw_rad: 0.0,
        footprint_radius_m: 8.0,
        budget_claim: ContributionBudgetClaim {
            total_triangles: tris,
            total_bytes: 512_000,
        },
        artifacts: ContributionArtifacts {
            graph_n3: None,
            graph_q42: ContributionArtifactRef {
                url: "/data/ewm/contributions/sample.q42".into(),
                sha256: "a".repeat(64),
                bytes: 4096,
            },
            logic_vibe: None,
            bundle_hmc: None,
            meshes_10d: vec![],
        },
        provenance: ContributionProvenance {
            licence: "CC BY-NC-ND 4.0".into(),
            created_at: "2026-12-02T00:00:00Z".into(),
            attribution: Some("Ada".into()),
            sources: vec!["local-opfs".into()],
        },
    };
    let kp = contributor_keypair(contributor, alg);
    c.sign_qecp(&kp)
        .expect("QECP dual signing of WorldContribution must succeed");
    c
}

#[test]
fn verify_container_magic_and_sha256_gates() {
    let mut ten_d = b"10d\0payload".to_vec();
    let sha = sha256_hex(&ten_d);
    assert!(verify_container_bytes(DynamicContainerKind::TenD, &ten_d, &sha, 1024).is_ok());
    assert!(verify_container_bytes(DynamicContainerKind::HmcQbdl, &ten_d, &sha, 1024).is_err());

    let hmc = b"QBDL\x01\x00\x00\x00".to_vec();
    assert!(
        verify_container_bytes(DynamicContainerKind::HmcQbdl, &hmc, &sha256_hex(&hmc), 1024)
            .is_ok()
    );

    let q42 = b"Q42V\x04\x00\x00\x00".to_vec();
    assert!(
        verify_container_bytes(DynamicContainerKind::Q42Volume, &q42, &sha256_hex(&q42), 1024)
            .is_ok()
    );

    let vibe = b"module demo; pure fn hello() -> i64 { return 42; }";
    assert!(verify_container_bytes(
        DynamicContainerKind::VibeScript,
        vibe,
        &sha256_hex(vibe),
        1024
    )
    .is_ok());

    ten_d[4] ^= 0xff;
    assert!(verify_container_bytes(DynamicContainerKind::TenD, &ten_d, &sha, 1024).is_err());
}

#[test]
fn social_registry_enforces_default_deny_quotas_and_paraconsistent_proposals() {
    let mut reg = SocialContributionRegistry::new();

    let peer_a = sample_contribution("contrib-bench-a", "did:webizen:ada", "peer-shared", 12_000, vec![]);
    assert!(reg.mount(peer_a.clone()).is_err());

    reg.grant_consent("did:webizen:ada");
    assert!(reg.mount(peer_a).is_ok());
    assert_eq!(reg.total_triangles(), 12_000);

    reg.grant_consent("did:webizen:mira");
    let peer_b = sample_contribution(
        "contrib-bench-b",
        "did:webizen:mira",
        "community-ground",
        18_000,
        vec!["contrib-bench-a"],
    );
    assert!(reg.mount(peer_b).is_ok());
    assert_eq!(reg.total_triangles(), 30_000);
    assert_eq!(
        reg.paraconsistent_pairs(),
        vec![["contrib-bench-a".to_string(), "contrib-bench-b".to_string()]]
    );

    let huge = sample_contribution("contrib-huge", "did:webizen:mira", "peer-shared", 60_000, vec![]);
    assert!(reg.mount(huge).is_err());

    let removed = reg.revoke_consent("did:webizen:ada");
    assert_eq!(removed, vec!["contrib-bench-a".to_string()]);
    assert_eq!(reg.total_triangles(), 18_000);
    assert!(reg.paraconsistent_pairs().is_empty());
}

#[test]
fn host_agreed_installation_requires_deontic_agreement_iri() {
    let kp = contributor_keypair("did:webizen:steward", QecpSignatureAlg::Ed25519MlDsa87);
    let mut c =
        sample_contribution("contrib-bay-7", "did:webizen:steward", "community-ground", 5_000, vec![]);
    c.stewardship.kind = "host-agreed-installation".into();
    c.stewardship.host_agreement_iri = None;
    c.sign_qecp(&kp).unwrap();
    assert!(c.validate().is_err());

    c.stewardship.host_agreement_iri = Some("https://civics.au/agreements/cotter-bay-7".into());
    assert!(c.validate().is_err());

    c.sign_qecp(&kp).unwrap();
    assert!(c.validate().is_ok());
}

#[test]
fn qecp_hybrid_world_contribution_verifies_mldsa87_and_mldsa65_and_rejects_ed25519_only() {
    let mut reg = SocialContributionRegistry::new();
    reg.grant_consent("did:webizen:ada87");
    reg.grant_consent("did:webizen:mira65");

    let c87 = sample_contribution_with_alg(
        "contrib-qecp-87",
        "did:webizen:ada87",
        "peer-shared",
        4_000,
        vec![],
        QecpSignatureAlg::Ed25519MlDsa87,
    );
    assert_eq!(
        c87.contributor.signature_alg.as_deref(),
        Some("ed25519+ml-dsa-87")
    );
    let json87 = serde_json::to_string(&c87).unwrap();
    let parsed87 = WorldContribution::from_json(&json87).unwrap();
    assert!(reg.mount(parsed87).is_ok());

    let c65 = sample_contribution_with_alg(
        "contrib-qecp-65",
        "did:webizen:mira65",
        "community-ground",
        6_000,
        vec![],
        QecpSignatureAlg::Ed25519MlDsa65,
    );
    assert_eq!(
        c65.contributor.signature_alg.as_deref(),
        Some("ed25519+ml-dsa-65")
    );
    let json65 = serde_json::to_string(&c65).unwrap();
    let parsed65 = WorldContribution::from_json(&json65).unwrap();
    assert!(reg.mount(parsed65).is_ok());

    let mut classical = c87.clone();
    classical.contributor.signature_alg = Some("ed25519".into());
    assert!(classical.validate().is_err());

    let mut unsigned = c87.clone();
    unsigned.contributor.signature_hex = None;
    assert!(unsigned.validate().is_err());

    let attacker_kp =
        contributor_keypair("did:webizen:attacker", QecpSignatureAlg::Ed25519MlDsa87);
    let mut forged = sample_contribution(
        "contrib-forged",
        "did:webizen:ada87",
        "peer-shared",
        2_000,
        vec![],
    );
    forged.sign_qecp(&attacker_kp).unwrap();
    assert!(forged.validate().is_ok());
    assert!(reg.mount(forged).is_err());
}

#[test]
fn paraconsistent_lens_and_permissive_commons_invariants_hold() {
    let mut lens = ParaconsistentStewardLens {
        trusted_steward_dids: BTreeSet::from(["did:webizen:steward-a".to_string()]),
        include_civic_proposals: false,
        include_people_led_civics: true,
        retain_competing_branches: true,
    };
    assert!(lens.admits_overlay("did:webizen:untrusted", "civic", true));
    assert!(lens.admits_overlay("did:webizen:steward-a", "personal", false));
    assert!(lens.admits_overlay("did:webizen:group", "people-led-civics", false));
    assert!(!lens.admits_overlay("did:webizen:agency", "civic-authority", false));
    lens.include_civic_proposals = true;
    assert!(lens.admits_overlay("did:webizen:agency", "civic-authority", false));

    let civics_use =
        PermissiveCommonsContractSummary::for_context(CommonsUsageContext::PeopleLedCivicsNoCharge);
    assert_eq!(civics_use.requirement_id, "REQ-CIVICS-001");
    assert!(!civics_use.draws_down_commercial_obligation_pool);
    assert!(!civics_use.no_charge_is_payment_or_discharge);

    let commercial_use = PermissiveCommonsContractSummary::for_context(
        CommonsUsageContext::QualifyingCommercialObligationPaydown,
    );
    assert!(commercial_use.draws_down_commercial_obligation_pool);
    assert!(!commercial_use.no_charge_is_payment_or_discharge);
}

#[test]
fn dynamic_asset_candidates_prioritize_cdn_override_and_signed_mirrors_without_github_rewrites() {
    let mirror_yaml = std::fs::read(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/ewm/federation/mirror-directory.q42.yaml"),
    )
    .expect("read mirror-directory.q42.yaml");
    crate::runtime::federation::admit_signed_directory(&mirror_yaml, None)
        .expect("signed mirror-directory.q42.yaml must admit against root anchor");

    let poiesis_path = "/poiesis/station-wagon-field-car/dist/station-wagon-field-car.hmc";
    let with_cdn = expand_dynamic_asset_candidates(
        poiesis_path,
        Some("https://assets.webizen.au/"),
        false,
    );
    assert_eq!(
        with_cdn,
        vec![
            "https://assets.webizen.au/poiesis/station-wagon-field-car/dist/station-wagon-field-car.hmc",
            "/poiesis/station-wagon-field-car/dist/station-wagon-field-car.hmc",
        ]
    );
    assert!(with_cdn.iter().all(|u| !u.contains("raw.githubusercontent.com")));

    let intenteco_path = "/intenteco/acacia-pycnantha/dist/acacia-pycnantha.hmc";
    let without_cdn = expand_dynamic_asset_candidates(intenteco_path, None, false);
    assert_eq!(without_cdn[0], intenteco_path);
    assert!(without_cdn.iter().any(|u| u == "https://assets.webizen.au/intenteco/acacia-pycnantha/dist/acacia-pycnantha.hmc"));
    assert!(without_cdn.iter().all(|u| !u.contains("raw.githubusercontent.com")));

    let local_only = expand_dynamic_asset_candidates(intenteco_path, None, true);
    assert_eq!(local_only, vec![intenteco_path.to_string()]);
    assert!(normalize_dynamic_cdn_origin(Some("http://assets.webizen.au")).is_none());
    assert!(normalize_dynamic_cdn_origin(Some("https://assets.webizen.au/../bad")).is_none());
}
