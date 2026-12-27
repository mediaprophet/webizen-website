//! Unit tests for QECP hybrid post-quantum signature signing and verification.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::alg::{ML_DSA_65_PK_LEN, ML_DSA_87_PK_LEN, ML_DSA_87_SIG_LEN};
use super::*;
use serde_json::json;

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
