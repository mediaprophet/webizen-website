// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for `runtime::federation` (`hmc-kit` Merkle Range + tamper rejection,
//! `anvil-core` tier/residency/maturity governance, QECP-signed mirror directories +
//! `qualia-qdnf` routing + failover, and consent-gated `:4242` Sanctuary quarantine).

use super::*;
use crate::port_4242_bridge::{BridgeExecutionMode, SanctuaryManifoldState};
use crate::qecp_signatures::{QecpManifestEnvelope, QecpSignatureAlg, QecpSigningKeypair};
use crate::runtime::verified_digest::VerifiedSha256;
use anvil_core::hmc_streaming::{
    AnvilHardwareTier, HmcChunkSliceRequest, HmcStreamingTier, HMC_PAGE_ALIGN_4096,
};
use anvil_core::maturity_gate::{CommonsMaturityTier, MaturityGateClaim, MaturityGateError};
use anvil_core::p64_residency::P64ResidencyPhase;
use hmc_kit::{
    write_tier_b_hmc, HmcStreamInput, STREAM_ID_CREST_MANIFOLD_10D, STREAM_ID_CREST_MATTER_M64,
    STREAM_ID_TOKEN_SEMANTICS_Q42,
};
use ml_dsa::{ExpandedSigningKey, MlDsa65, Seed};
use qualia_qdnf::CbUsriCellTag;

fn deterministic_mldsa65_pair(byte: u8) -> (ExpandedSigningKey<MlDsa65>, ml_dsa::VerifyingKey<MlDsa65>) {
    let seed: Seed = [byte; 32].into();
    let sk = ExpandedSigningKey::<MlDsa65>::from_seed(&seed);
    let vk = sk.verifying_key();
    (sk, vk)
}

#[test]
fn hmc_merkle_range_verifies_4k_slices_rejects_1byte_tamper_and_enforces_anvil_budget() {
    let (sk, vk) = deterministic_mldsa65_pair(0x42);
    let q42_payload = [0x11u8; 256];
    let crest_payload = [0x22u8; 1024];
    let matter_payload = [0x33u8; 4096];
    let streams = [
        HmcStreamInput {
            stream_id: STREAM_ID_TOKEN_SEMANTICS_Q42,
            codec: 0,
            flags: 0,
            stride_bytes: 48,
            payload: &q42_payload,
        },
        HmcStreamInput {
            stream_id: STREAM_ID_CREST_MANIFOLD_10D,
            codec: 0,
            flags: 0,
            stride_bytes: 0,
            payload: &crest_payload,
        },
        HmcStreamInput {
            stream_id: STREAM_ID_CREST_MATTER_M64,
            codec: 0,
            flags: 0,
            stride_bytes: 64,
            payload: &matter_payload,
        },
    ];
    let mut bundle = vec![0u8; 65_536];
    let len = write_tier_b_hmc(&streams, 0x4242, 0, &sk, &vk, &mut bundle).expect("seal HMC1");
    let bundle = &bundle[..len];

    let probe = initial_header_probe_range();
    let probe_end = (probe.end_inclusive as usize + 1).min(bundle.len());
    let header_slice = &bundle[probe.start as usize..probe_end];
    let footer_win = locate_merkle_footer_range(header_slice).expect("footer range");
    let footer_slice = &bundle[footer_win.start as usize..=footer_win.end_inclusive as usize];

    let mut guard = ProgressiveRangeBudgetGuard::for_hardware_tier(
        AnvilHardwareTier::H3,
        P64ResidencyPhase::Live10dSimulation,
    );
    let manifest =
        verify_hmc1_header_and_footer(header_slice, footer_slice, &vk, &guard.budget).expect("verify");
    assert_eq!(manifest.data_chunks.len(), 3);

    // Valid chunk Range passes binary BLAKE3 Merkle inclusion verification.
    let win0 = manifest.chunk_range(0).expect("chunk 0 range");
    assert_eq!(win0.start % HMC_PAGE_ALIGN_4096, 0);
    let chunk0 = &bundle[win0.start as usize..=win0.end_inclusive as usize];
    let receipt0 = verify_ranged_chunk(&manifest, 0, chunk0).expect("chunk 0 verified");
    assert_eq!(receipt0.stream_id, STREAM_ID_TOKEN_SEMANTICS_Q42);
    assert_eq!(receipt0.payload_len, 256);

    // 1-byte tamper in streamed chunk payload MUST fail closed.
    let mut tampered = chunk0.to_vec();
    tampered[17] ^= 0x01;
    let err = verify_ranged_chunk(&manifest, 0, &tampered).expect_err("1-byte tamper must fail");
    assert!(matches!(err, MerkleRangeError::MerkleTamperDetected { .. }));

    // Wrong issuer verifying key MUST fail closed.
    let (_, other_vk) = deterministic_mldsa65_pair(0x99);
    assert_eq!(
        verify_hmc1_header_and_footer(header_slice, footer_slice, &other_vk, &guard.budget),
        Err(MerkleRangeError::SignatureVerificationFailed)
    );

    // Anvil maturity gate rejects M2 attested solely by a probabilistic agent.
    let bad_maturity = MaturityGateClaim {
        tier: CommonsMaturityTier::M2PhysicsAndPhenomenonCoupled,
        attested_solely_by_probabilistic_agent: true,
        uses_legacy_hex_color_fallback: false,
    };
    assert_eq!(
        guard.check_maturity(&bad_maturity),
        Err(MerkleRangeError::MaturityGate(
            MaturityGateError::ProbabilisticAgentOnlyDisallowed {
                tier: CommonsMaturityTier::M2PhysicsAndPhenomenonCoupled
            }
        ))
    );

    // < 15% initial pull enforcement on a 1 MiB bundle with a 32 KiB Tier-2 initial slice.
    let candidates = [
        (
            0usize,
            HmcChunkSliceRequest::new(
                HmcStreamingTier::Tier2MidRangeDetail,
                HMC_PAGE_ALIGN_4096,
                32 * 1024,
            ),
        ),
        (
            1usize,
            HmcChunkSliceRequest::new(
                HmcStreamingTier::Tier0ReferenceMaster,
                16 * HMC_PAGE_ALIGN_4096,
                512 * 1024,
            ),
        ),
    ];
    let plan = guard
        .plan_chunk_ranges(
            1,
            &candidates,
            1_048_576,
            4096,
            18.0,
            1.0,
            2_000,
            false,
            &attested_m2_claim(),
            true,
        )
        .expect("Tier2 initial pull < 15%");
    assert!(plan.initial_pull_ratio() < MAX_INITIAL_PULL_RATIO);
    assert_eq!(plan.admitted_slices.len(), 1);
}

#[test]
fn signed_mirror_directory_qdnf_routing_and_automatic_secondary_failover() {
    let kp = QecpSigningKeypair::from_domain_label(
        QecpSignatureAlg::Ed25519MlDsa65,
        "webizen-federation-directory-test",
    )
    .expect("qecp keypair");
    let catalog_sha = VerifiedSha256::compute(b"webizen-signed-mirror-catalog-q42");
    let payload = MirrorDirectoryPayload {
        schema: "webizen.federation-mirrors/v1".into(),
        directory_id: "au-se-public-mirrors".into(),
        issued_at_unix: 1_798_360_000,
        catalog_q42_sha256: catalog_sha,
        mirrors: vec![
            MirrorDirectoryEntry {
                mirror_id: "au-se-federated-edge".into(),
                base_url: "https://assets.webizen.au".into(),
                namespaces: vec!["/intenteco/".into(), "/poiesis/".into()],
                priority: 10,
                bioregion_code: SE_AUSTRALIA_BIOREGION_CODE,
                healpix_order: 4,
                healpix_pixel: 100,
                supports_http_206_range: true,
                corp_cross_origin: true,
                coep_compatible: true,
            },
            MirrorDirectoryEntry {
                mirror_id: "au-commons-secondary".into(),
                base_url: "/mirror/secondary".into(),
                namespaces: vec!["/intenteco/".into(), "/poiesis/".into()],
                priority: 20,
                bioregion_code: SE_AUSTRALIA_BIOREGION_CODE,
                healpix_order: 4,
                healpix_pixel: 101,
                supports_http_206_range: true,
                corp_cross_origin: true,
                coep_compatible: true,
            },
        ],
    };
    let signed = SignedMirrorDirectory::sign(payload, "did:q42:steward:webizen-au", &kp)
        .expect("sign mirror dir");
    assert_eq!(signed.verify(), Ok(QecpSignatureAlg::Ed25519MlDsa65));

    // Tampered mirror directory MUST fail QECP verification.
    let mut tampered = signed.clone();
    tampered.payload.mirrors[0].base_url = "https://evil.example".into();
    assert!(tampered.verify().is_err());

    // Locality ordering picks primary first; marking primary degraded automatically promotes secondary.
    let visitor = CbUsriCellTag::try_derive_bioregion(SE_AUSTRALIA_BIOREGION_CODE, 4, 100).unwrap();
    let mut health = MirrorHealthTracker::new();
    let urls0 = signed
        .resolve_failover_urls(
            "qualia://intenteco/cotter-bend-river/dist/cotter-bend-river.hmc",
            visitor,
            &health,
        )
        .expect("resolve primary");
    assert_eq!(urls0[0].mirror_id, "au-se-federated-edge");

    health.mark_degraded("au-se-federated-edge");
    let urls1 = signed
        .resolve_failover_urls(
            "qualia://intenteco/cotter-bend-river/dist/cotter-bend-river.hmc",
            visitor,
            &health,
        )
        .expect("failover secondary");
    assert_eq!(urls1[0].mirror_id, "au-commons-secondary");
    assert_eq!(health.failover_count(), 1);

    // QDNF URI & DID routing checks (`REQ-CORE-06`).
    let did_route = route_federated_identifier("did:q42:bioregion.au:cotter").expect("did:q42");
    assert_eq!(did_route.realm, "q42");
    assert!(did_route.requires_pqc_session);
    assert!(!did_route.isolated_outbound_worker);

    let legacy_https = route_federated_identifier("https://legacy.example/doc").expect("https");
    assert!(legacy_https.isolated_outbound_worker);
    assert!(route_federated_identifier("http://insecure.example/x").is_err());
}

#[test]
fn sanctuary_peer_enforces_default_deny_quarantine_paraconsistency_and_privacy_filter() {
    let mut fed = SanctuaryPeerFederation::new();
    // Default-deny before natural-person consent.
    assert!(fed.consented_peer_sync_url().is_err());
    assert!(fed.consented_solid_bridge_url().is_err());
    fed.grant_peer_sync_consent();
    assert!(fed.consented_peer_sync_url().unwrap().contains("127.0.0.1:4242"));

    let kp = QecpSigningKeypair::from_domain_label(
        QecpSignatureAlg::Ed25519MlDsa65,
        "webizen-peer-steward-test",
    )
    .expect("peer keypair");
    let mk_claim = |id: &str, manifold: &str, summary: &str| -> FederatedPeerClaim {
        let mut c = FederatedPeerClaim {
            claim_id: id.into(),
            subject_iri: "qualia://spatial/webizen/cotter-corridor/river-pontoon".into(),
            manifold_iri: manifold.into(),
            q42_url: "/data/ewm/civics-grounds/place.q42".into(),
            payload_sha256: VerifiedSha256::compute(summary.as_bytes()),
            author_did: "did:qi:natural_person_steward".into(),
            assertion_summary: summary.into(),
            created_unix: 1_798_360_000,
            ingested_unix: 1_798_360_010,
            maturity_tier_tag: "M2".into(),
            attested_solely_by_probabilistic_agent: false,
            uses_legacy_hex_color_fallback: false,
            qecp_signature: QecpManifestEnvelope {
                signer_identifier: String::new(),
                signature_alg: String::new(),
                public_key_hex: String::new(),
                signature_hex: String::new(),
            },
        };
        c.qecp_signature = kp
            .sign_manifest_envelope(
                &c.author_did,
                QECP_CTX_PEER_CLAIM,
                &c.canonical_signing_bytes(),
            )
            .expect("sign claim");
        c
    };

    let c1 = mk_claim(
        "claim-a",
        "sanctuary://peer/claim-a",
        "Timber deck maintenance scheduled for spring",
    );
    let c2 = mk_claim(
        "claim-b",
        "sanctuary://peer/claim-b",
        "Pontoon closed for riparian flood-gauge calibration",
    );
    assert_eq!(
        fed.collect_peer_claim(c1).unwrap(),
        SanctuaryManifoldState::CollectedQuarantined
    );
    // collect != activate: activation MUST fail before policy verification.
    assert!(fed.activate_consented_claim("sanctuary://peer/claim-a").is_err());
    assert!(!fed.is_claim_activated("sanctuary://peer/claim-a"));

    fed.verify_quarantined_claim("sanctuary://peer/claim-a").unwrap();
    let b1 = fed.activate_consented_claim("sanctuary://peer/claim-a").unwrap();
    assert!(!b1.conflict_detected);

    // Competing claim on the same subject is retained side-by-side (paraconsistent, zero LWW overwrite).
    fed.collect_peer_claim(c2).unwrap();
    fed.verify_quarantined_claim("sanctuary://peer/claim-b").unwrap();
    let b2 = fed.activate_consented_claim("sanctuary://peer/claim-b").unwrap();
    assert!(b2.conflict_detected);
    assert_eq!(b2.active_claim_ids.len(), 2);
    assert_eq!(fed.paraconsistent_conflict_count(), 1);

    // REQ-DECENT-03 privacy filter blocks private location export tokens.
    let leaky = mk_claim(
        "claim-leak",
        "sanctuary://peer/claim-leak",
        concat!("imported from ", "Time", "line.json"),
    );
    assert!(fed.collect_peer_claim(leaky).is_err());

    let status = fed.status_json(BridgeExecutionMode::StandaloneWasmFallback);
    assert_eq!(status["collect_implies_activate"], false);
    assert_eq!(status["paraconsistent_conflicts"], 1);
    assert_eq!(status["rejected_privacy_leaks"], 1);

    // Live telemetry, honest QBDL vs HMC1 verification, federated URL routing, and signed admission.
    reset_federation_telemetry_for_test();
    assert!(active_signed_mirror_directory().is_none());
    assert!(resolve_in_repo_manifest_digest("vintage-windup-camper-1980s", "").is_none());
    assert!(resolve_in_repo_manifest_digest("unsealed-unknown-asset", "/poiesis/x.10d").is_none());

    // Real QECP 2-tier root-delegated admission tests for manifest-pins and mirror-directory.
    use crate::qecp_signatures::{
        encode_hex, QecpDelegationCert, QecpRootTrustAnchor, ED25519_PK_LEN,
        QECP_SCOPE_MANIFEST_PINS, QECP_SCOPE_MIRROR_DIRECTORY,
    };
    use sha2::{Digest, Sha256};

    let root_kp = QecpSigningKeypair::from_master_seed(
        QecpSignatureAlg::Ed25519MlDsa87,
        b"test-fed-root-anchor-seed-0001-do-not-reuse-in-production",
    )
    .expect("root kp");
    let (r_ed, r_ml) = root_kp.public_key_bytes().split_at(ED25519_PK_LEN);
    let r_ed_hex: &'static str = Box::leak(encode_hex(r_ed).into_boxed_str());
    let r_ml_sha: &'static str = Box::leak(encode_hex(Sha256::digest(r_ml).as_slice()).into_boxed_str());
    let root_anchor = QecpRootTrustAnchor {
        issuer_did: "did:webizen:root:test-fed-v1",
        ed25519_pubkey_hex: r_ed_hex,
        mldsa87_pubkey_sha256: r_ml_sha,
    };
    let leaf_kp = QecpSigningKeypair::from_master_seed(
        QecpSignatureAlg::Ed25519MlDsa87,
        b"test-fed-leaf-signer-seed-0002-do-not-reuse-in-production",
    )
    .expect("leaf kp");
    let cert = QecpDelegationCert::issue(
        "cert-fed-01",
        root_anchor.issuer_did,
        "did:webizen:steward:test-fed-leaf",
        QecpSignatureAlg::Ed25519MlDsa87,
        &leaf_kp.public_key_hex(),
        vec![
            QECP_SCOPE_MANIFEST_PINS.to_string(),
            QECP_SCOPE_MIRROR_DIRECTORY.to_string(),
        ],
        1_700_000_000,
        1_900_000_000,
        1,
        &root_kp,
    )
    .expect("cert");
    let pin_entry = ManifestPinEntry {
        asset_id: "vintage-windup-camper-1980s".into(),
        canonical_url: "/poiesis/vintage-windup-camper-1980s/dist/variants/vintage-windup-camper-1980s-36903009079c.10d".into(),
        sha256: VerifiedSha256::from_hex("3c75c6ec5aae0a1adc61a843551492cbedff21c6855b8a6b4a3000900fb670a7").unwrap(),
    };
    let pins_vec = vec![pin_entry];
    let pins_canon = crate::qecp_signatures::canonical_json_bytes(&serde_json::to_value(&pins_vec).unwrap()).unwrap();
    let pins_payload = ManifestPinsPayload {
        schema: MANIFEST_PINS_SCHEMA.into(),
        pins_id: "test-pins".into(),
        issued_at_unix: 1_798_360_000,
        catalog_q42_sha256: VerifiedSha256::compute(&pins_canon),
        pin_count: 1,
        pins: pins_vec,
    };
    let pins_sig = leaf_kp
        .sign_manifest_envelope(
            "did:webizen:steward:test-fed-leaf",
            QECP_CTX_MANIFEST_PINS,
            &crate::qecp_signatures::canonical_json_bytes(&serde_json::to_value(&pins_payload).unwrap()).unwrap(),
        )
        .unwrap();
    let pins_doc = serde_json::json!({
        "payload": pins_payload,
        "qecp_delegation_cert": cert,
        "qecp_signature": pins_sig,
    });
    let pins_bytes = serde_json::to_vec(&pins_doc).unwrap();
    assert_eq!(admit_signed_manifest_pins_bytes(&pins_bytes, &root_anchor, Some(1_798_360_000)).unwrap(), 1);
    assert!(resolve_in_repo_manifest_digest("vintage-windup-camper-1980s", "").is_some());
    assert!(admit_signed_manifest_pins_bytes(br#"{"payload":{}}"#, &root_anchor, Some(1_798_360_000)).is_err());

    let mirrors_vec = vec![MirrorDirectoryEntry {
            mirror_id: "au-se-federated-edge".into(),
            base_url: "https://assets.webizen.au".into(),
            namespaces: vec!["/intenteco/".into(), "/poiesis/".into()],
            priority: 20,
            bioregion_code: SE_AUSTRALIA_BIOREGION_CODE,
            healpix_order: 4,
            healpix_pixel: 101,
            supports_http_206_range: true,
            corp_cross_origin: true,
            coep_compatible: true,
        }];
    let mirrors_canon = crate::qecp_signatures::canonical_json_bytes(&serde_json::to_value(&mirrors_vec).unwrap()).unwrap();
    let dir_payload = MirrorDirectoryPayload {
        schema: "webizen.federation-mirrors/v1".into(),
        directory_id: "test-fed-dir".into(),
        issued_at_unix: 1_798_360_000,
        catalog_q42_sha256: VerifiedSha256::compute(&mirrors_canon),
        mirrors: mirrors_vec,
    };
    let dir_sig = leaf_kp
        .sign_manifest_envelope(
            "did:webizen:steward:test-fed-leaf",
            QECP_CTX_MIRROR_DIRECTORY,
            &crate::qecp_signatures::canonical_json_bytes(&serde_json::to_value(&dir_payload).unwrap()).unwrap(),
        )
        .unwrap();
    let dir_doc = serde_json::json!({
        "payload": dir_payload,
        "qecp_delegation_cert": cert,
        "qecp_signature": dir_sig,
    });
    assert!(admit_signed_directory_bytes(&serde_json::to_vec(&dir_doc).unwrap(), &root_anchor, Some(1_798_360_000)).is_ok());
    assert!(active_signed_mirror_directory().is_some());

    let fed_url = resolve_federated_asset_url("qualia://intenteco/cotter-bend-river/dist/cotter-bend-river.hmc");
    assert_eq!(fed_url, "/intenteco/cotter-bend-river/dist/cotter-bend-river.hmc");
    assert!(!fed_url.contains("raw.githubusercontent.com"));

    // QBDL bundle MUST record merkle_verified == false honestly (never faked true).
    let qbdl_ok = verify_hmc_bundle_bytes_live("qbdl-probe", b"QBDL\x01\x00\x01\x00", 4096, 100_000, "same-origin", None).unwrap();
    assert!(!qbdl_ok);
    assert_eq!(federation_telemetry_snapshot().merkle_verified_bundles, 0);

    // Real HMC1 ML-DSA-65 Merkle bundle records merkle_verified == true.
    let (sk, vk) = deterministic_mldsa65_pair(0x55);
    let q42_data = [0x44u8; 96];
    let hmc_streams = [HmcStreamInput {
        stream_id: STREAM_ID_TOKEN_SEMANTICS_Q42,
        codec: 0,
        flags: 0,
        stride_bytes: 48,
        payload: &q42_data,
    }];
    let mut hmc_buf = vec![0u8; 16_384];
    let hmc_len = write_tier_b_hmc(&hmc_streams, 12, 0, &sk, &vk, &mut hmc_buf).unwrap();
    let hmc_ok = verify_hmc_bundle_bytes_live(
        "hmc1-verified",
        &hmc_buf[..hmc_len],
        hmc_len as u64,
        hmc_len as u64,
        "au-se-federated-edge",
        Some(&vk),
    )
    .unwrap();
    assert!(hmc_ok);
    assert_eq!(federation_telemetry_snapshot().merkle_verified_bundles, 1);
    assert_eq!(
        live_hmc_counters_for_slug("hmc1-verified"),
        Some((hmc_len as u64, hmc_len as u64))
    );
}
