// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for QECP hybrid post-quantum signature signing and verification.

use super::alg::{ML_DSA_65_PK_LEN, ML_DSA_87_PK_LEN, ML_DSA_87_SIG_LEN};
use super::*;
use serde_json::json;
use sha2::{Digest, Sha256};

#[test]
fn qecp_ed25519_ml_dsa_87_roundtrip_and_tamper_rejection() {
    let kp = QecpSigningKeypair::from_domain_label(
        QecpSignatureAlg::Ed25519MlDsa87,
        "did:webizen:steward:cotter-pack-signer",
    )
    .expect("keygen must succeed");
    assert_eq!(kp.public_key_bytes().len(), 32 + ML_DSA_87_PK_LEN);

    let payload = canonical_json_bytes(&json!({
        "schema": "webizen.world-pack/v1",
        "id": "civics-welfare",
        "version": "1.0.0",
    }))
    .unwrap();

    let sig = kp
        .sign_detached(QECP_CTX_WORLD_PACK, &payload)
        .expect("signing must succeed");
    assert_eq!(sig.len(), 64 + ML_DSA_87_SIG_LEN);

    verify_qecp_detached(
        QecpSignatureAlg::Ed25519MlDsa87,
        QECP_CTX_WORLD_PACK,
        &payload,
        kp.public_key_bytes(),
        &sig,
    )
    .expect("dual signature must verify");

    // Flip 1 bit in Ed25519 branch while ML-DSA-87 remains intact -> MUST fail closed.
    let mut bad_ed = sig.clone();
    bad_ed[10] ^= 0x01;
    assert!(verify_qecp_detached(
        QecpSignatureAlg::Ed25519MlDsa87,
        QECP_CTX_WORLD_PACK,
        &payload,
        kp.public_key_bytes(),
        &bad_ed,
    )
    .is_err());

    // Flip 1 bit in ML-DSA-87 branch while Ed25519 remains intact -> MUST fail closed.
    let mut bad_ml = sig.clone();
    bad_ml[ED25519_SIG_LEN + 42] ^= 0x01;
    assert!(verify_qecp_detached(
        QecpSignatureAlg::Ed25519MlDsa87,
        QECP_CTX_WORLD_PACK,
        &payload,
        kp.public_key_bytes(),
        &bad_ml,
    )
    .is_err());

    // Wrong domain separation context -> MUST fail closed.
    assert!(verify_qecp_detached(
        QecpSignatureAlg::Ed25519MlDsa87,
        QECP_CTX_WORLD_CONTRIBUTION,
        &payload,
        kp.public_key_bytes(),
        &sig,
    )
    .is_err());
}

#[test]
fn qecp_ed25519_ml_dsa_65_roundtrip_and_tamper_rejection() {
    let kp = QecpSigningKeypair::from_domain_label(
        QecpSignatureAlg::Ed25519MlDsa65,
        "did:webizen:participant:ada",
    )
    .expect("keygen must succeed");
    assert_eq!(kp.public_key_bytes().len(), 32 + ML_DSA_65_PK_LEN);

    let payload = b"world-contribution-canonical-bytes";
    let envelope = kp
        .sign_manifest_envelope(
            "did:webizen:participant:ada",
            QECP_CTX_WORLD_CONTRIBUTION,
            payload,
        )
        .expect("envelope signing must succeed");
    assert_eq!(envelope.signature_alg, "ed25519+ml-dsa-65");

    let alg = verify_manifest_envelope(&envelope, QECP_CTX_WORLD_CONTRIBUTION, payload)
        .expect("valid ML-DSA-65 hybrid envelope must verify");
    assert_eq!(alg, QecpSignatureAlg::Ed25519MlDsa65);

    // Tampered payload fails closed.
    assert!(verify_manifest_envelope(
        &envelope,
        QECP_CTX_WORLD_CONTRIBUTION,
        b"world-contribution-canonical-bytes-tampered",
    )
    .is_err());

    // Cross-suite mismatch (claiming ed25519+ml-dsa-87 on an ml-dsa-65 signature) fails closed.
    let mut downgraded = envelope.clone();
    downgraded.signature_alg = "ed25519+ml-dsa-87".to_string();
    assert!(
        verify_manifest_envelope(&downgraded, QECP_CTX_WORLD_CONTRIBUTION, payload).is_err()
    );
}

#[test]
fn rejects_classical_only_ed25519_and_duplicate_keygen_seeds() {
    let err = QecpSignatureAlg::parse("ed25519").unwrap_err();
    assert!(err.contains("ed25519+ml-dsa-87"));

    let same_seed = [0x42u8; 32];
    assert!(QecpSigningKeypair::from_seeds(
        QecpSignatureAlg::Ed25519MlDsa87,
        &same_seed,
        &same_seed,
    )
    .is_err());
}

#[test]
fn two_tier_delegation_cert_verifies_chain_and_rejects_untrusted_or_invalid() {
    let payload = canonical_json_bytes(&json!({
        "schema": "webizen.native-runtime-identity/v1",
        "wasm": { "bytes": 1024, "sha256": "1".repeat(64) }
    }))
    .unwrap();

    // Explicit unprovisioned sentinel MUST fail closed; active root anchor is provisioned.
    let unprovisioned = QecpRootTrustAnchor {
        issuer_did: "did:webizen:root:unprovisioned",
        ed25519_pubkey_hex: "0000000000000000000000000000000000000000000000000000000000000000",
        mldsa87_pubkey_sha256: "0000000000000000000000000000000000000000000000000000000000000000",
    };
    assert!(!unprovisioned.is_provisioned());
    assert!(IMMUTABLE_ROOT_TRUST_ANCHOR.is_provisioned());

    let root_kp = QecpSigningKeypair::from_master_seed(
        QecpSignatureAlg::Ed25519MlDsa87,
        b"test-offline-root-anchor-seed-0001-do-not-reuse-in-production",
    )
    .expect("root keypair");
    let (root_ed, root_ml) = root_kp.public_key_bytes().split_at(ED25519_PK_LEN);
    let root_ed_hex: &'static str = Box::leak(encode_hex(root_ed).into_boxed_str());
    let root_ml_sha: &'static str = Box::leak(encode_hex(Sha256::digest(root_ml).as_slice()).into_boxed_str());
    let root_anchor = QecpRootTrustAnchor {
        issuer_did: "did:webizen:root:test-anchor-v1",
        ed25519_pubkey_hex: root_ed_hex,
        mldsa87_pubkey_sha256: root_ml_sha,
    };
    assert!(root_anchor.is_provisioned());

    let leaf_kp = QecpSigningKeypair::from_master_seed(
        QecpSignatureAlg::Ed25519MlDsa87,
        b"test-rotated-leaf-signer-seed-0002-do-not-reuse-in-production",
    )
    .expect("leaf keypair");

    let cert = QecpDelegationCert::issue(
        "cert-runtime-0001",
        root_anchor.issuer_did,
        "did:webizen:build:leaf-01",
        QecpSignatureAlg::Ed25519MlDsa87,
        &leaf_kp.public_key_hex(),
        vec![QECP_SCOPE_RUNTIME_IDENTITY.to_string()],
        1_700_000_000,
        1_800_000_000,
        1,
        &root_kp,
    )
    .expect("issue delegation cert");

    let leaf_env = leaf_kp
        .sign_manifest_envelope(
            "did:webizen:build:leaf-01",
            QECP_CTX_RUNTIME_IDENTITY,
            &payload,
        )
        .expect("leaf sign");

    // Valid 2-tier chain verifies cleanly.
    assert_eq!(
        cert.verify_delegated_envelope(
            &root_anchor,
            &leaf_env,
            QECP_SCOPE_RUNTIME_IDENTITY,
            QECP_CTX_RUNTIME_IDENTITY,
            &payload,
            Some(1_750_000_000),
        )
        .unwrap(),
        QecpSignatureAlg::Ed25519MlDsa87
    );

    // Wrong scope rejected.
    assert!(cert
        .verify_delegated_envelope(
            &root_anchor,
            &leaf_env,
            QECP_SCOPE_MANIFEST_PINS,
            QECP_CTX_RUNTIME_IDENTITY,
            &payload,
            Some(1_750_000_000),
        )
        .is_err());

    // Expired cert & not-yet-valid cert rejected.
    assert!(cert
        .verify_against_root(&root_anchor, QECP_SCOPE_RUNTIME_IDENTITY, Some(1_800_000_001))
        .is_err());
    assert!(cert
        .verify_against_root(&root_anchor, QECP_SCOPE_RUNTIME_IDENTITY, Some(1_699_999_999))
        .is_err());

    // Tampered cert field rejected.
    let mut tampered = cert.clone();
    tampered.revocation_epoch = 2;
    assert!(tampered
        .verify_against_root(&root_anchor, QECP_SCOPE_RUNTIME_IDENTITY, Some(1_750_000_000))
        .is_err());

    // Attacker-signed cert rejected.
    let attacker = QecpSigningKeypair::from_master_seed(
        QecpSignatureAlg::Ed25519MlDsa87,
        b"test-attacker-forged-root-seed-0003-do-not-reuse-in-production",
    )
    .expect("attacker keypair");
    let forged_cert = QecpDelegationCert::issue(
        "cert-forged",
        root_anchor.issuer_did,
        "did:webizen:build:leaf-01",
        QecpSignatureAlg::Ed25519MlDsa87,
        &leaf_kp.public_key_hex(),
        vec![QECP_SCOPE_RUNTIME_IDENTITY.to_string()],
        1_700_000_000,
        1_800_000_000,
        1,
        &attacker,
    )
    .expect("forged cert");
    assert!(forged_cert
        .verify_delegated_envelope(
            &root_anchor,
            &leaf_env,
            QECP_SCOPE_RUNTIME_IDENTITY,
            QECP_CTX_RUNTIME_IDENTITY,
            &payload,
            Some(1_750_000_000),
        )
        .is_err());

    // Direct pinned verification fails closed against unprovisioned default root anchor.
    assert!(verify_pinned_runtime_identity_envelope(&leaf_env, &payload).is_err());
    assert!(verify_delegated_runtime_identity_envelope(
        &leaf_env,
        &cert,
        &payload,
        Some(1_750_000_000)
    )
    .is_err());
}
