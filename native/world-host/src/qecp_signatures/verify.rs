// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Strict fail-closed QECP dual signature verification (`Ed25519` AND `ML-DSA-87`/`65`)
//! with immutable root trust anchor and two-tier delegation certificate verification.

use super::alg::{
    QecpManifestEnvelope, QecpSignatureAlg, ED25519_PK_LEN, ED25519_SIG_LEN,
    QECP_CTX_RUNTIME_IDENTITY,
};
use super::cert::{
    verify_root_pinned_envelope, QecpDelegationCert, IMMUTABLE_ROOT_TRUST_ANCHOR,
    QECP_SCOPE_RUNTIME_IDENTITY,
};
use super::helpers::{build_domain_digest, build_ed25519_preimage, decode_hex, validate_context};
use ed25519_dalek::{Signature as Ed25519Signature, VerifyingKey};
use ml_dsa::{
    EncodedSignature, EncodedVerifyingKey, MlDsa65, MlDsa87, Signature as MlDsaSignature,
    VerifyingKey as MlDsaVerifyingKey,
};

/// Immutable root trust anchor Ed25519 public key (32 bytes hex).
/// Leaf keys are rotated exclusively via signed `QecpDelegationCert` documents — never `option_env!`.
pub const TRUSTED_RUNTIME_IDENTITY_ED25519_PUBKEY_HEX: &str =
    IMMUTABLE_ROOT_TRUST_ANCHOR.ed25519_pubkey_hex;

/// Immutable root trust anchor SHA-256 digest (hex) of the 2592-byte ML-DSA-87 public key.
pub const TRUSTED_RUNTIME_IDENTITY_MLDSA87_PUBKEY_SHA256: &str =
    IMMUTABLE_ROOT_TRUST_ANCHOR.mldsa87_pubkey_sha256;

pub(super) fn ct_eq_ascii_hex(a: &str, b: &str) -> bool {
    let ab = a.trim().as_bytes();
    let bb = b.trim().as_bytes();
    if ab.len() != bb.len() || ab.is_empty() {
        return false;
    }
    ab.iter()
        .zip(bb.iter())
        .fold(0u8, |acc, (&x, &y)| {
            acc | (x.to_ascii_lowercase() ^ y.to_ascii_lowercase())
        })
        == 0
}

/// Strictly verify BOTH the Ed25519 signature AND the ML-DSA-87 / ML-DSA-65 signature
/// over `payload` under domain separation context `ctx`.
pub fn verify_qecp_detached(
    alg: QecpSignatureAlg,
    ctx: &[u8],
    payload: &[u8],
    combined_public_key: &[u8],
    combined_signature: &[u8],
) -> Result<(), String> {
    validate_context(ctx)?;

    let expected_pk_len = alg.combined_pk_len();
    if combined_public_key.len() != expected_pk_len {
        return Err(format!(
            "Invalid {} public key length: got {} bytes, expected {}",
            alg.as_str(),
            combined_public_key.len(),
            expected_pk_len
        ));
    }
    let expected_sig_len = alg.combined_sig_len();
    if combined_signature.len() != expected_sig_len {
        return Err(format!(
            "Invalid {} signature length: got {} bytes, expected {}",
            alg.as_str(),
            combined_signature.len(),
            expected_sig_len
        ));
    }

    let (ed_pk_slice, ml_pk_slice) = combined_public_key.split_at(ED25519_PK_LEN);
    let (ed_sig_slice, ml_sig_slice) = combined_signature.split_at(ED25519_SIG_LEN);

    if ed_pk_slice.iter().all(|&b| b == 0) || ml_pk_slice.iter().all(|&b| b == 0) {
        return Err("Refused degenerate all-zero QECP public key component".to_string());
    }

    let digest_message = build_domain_digest(ctx, payload);

    // 1. Strict Ed25519 verification (`verify_strict` rejects weak keys and malleable S).
    let ed_pk_arr: [u8; ED25519_PK_LEN] = ed_pk_slice
        .try_into()
        .map_err(|_| "Invalid Ed25519 public key slice".to_string())?;
    let ed_vk = VerifyingKey::from_bytes(&ed_pk_arr)
        .map_err(|_| "Invalid Ed25519 public key encoding".to_string())?;
    if ed_vk.is_weak() {
        return Err("Refused weak small-order Ed25519 public key".to_string());
    }
    let ed_sig_arr: [u8; ED25519_SIG_LEN] = ed_sig_slice
        .try_into()
        .map_err(|_| "Invalid Ed25519 signature slice".to_string())?;
    let ed_sig = Ed25519Signature::from_bytes(&ed_sig_arr);
    let ed_preimage = build_ed25519_preimage(ctx, &digest_message);
    ed_vk
        .verify_strict(&ed_preimage, &ed_sig)
        .map_err(|_| "QECP Ed25519 component verification failed".to_string())?;

    // 2. Strict FIPS 204 ML-DSA-87 / ML-DSA-65 lattice verification with domain context `ctx`.
    match alg {
        QecpSignatureAlg::Ed25519MlDsa87 => {
            let pk_enc = EncodedVerifyingKey::<MlDsa87>::try_from(ml_pk_slice)
                .map_err(|_| "Invalid ML-DSA-87 public key slice".to_string())?;
            let sig_enc = EncodedSignature::<MlDsa87>::try_from(ml_sig_slice)
                .map_err(|_| "Invalid ML-DSA-87 signature slice".to_string())?;
            let ml_pk = MlDsaVerifyingKey::<MlDsa87>::decode(&pk_enc);
            let ml_sig = MlDsaSignature::<MlDsa87>::decode(&sig_enc)
                .ok_or_else(|| "Invalid ML-DSA-87 signature encoding".to_string())?;
            if !ml_pk.verify_with_context(&digest_message, ctx, &ml_sig) {
                return Err("QECP ML-DSA-87 component verification failed".to_string());
            }
        }
        QecpSignatureAlg::Ed25519MlDsa65 => {
            let pk_enc = EncodedVerifyingKey::<MlDsa65>::try_from(ml_pk_slice)
                .map_err(|_| "Invalid ML-DSA-65 public key slice".to_string())?;
            let sig_enc = EncodedSignature::<MlDsa65>::try_from(ml_sig_slice)
                .map_err(|_| "Invalid ML-DSA-65 signature slice".to_string())?;
            let ml_pk = MlDsaVerifyingKey::<MlDsa65>::decode(&pk_enc);
            let ml_sig = MlDsaSignature::<MlDsa65>::decode(&sig_enc)
                .ok_or_else(|| "Invalid ML-DSA-65 signature encoding".to_string())?;
            if !ml_pk.verify_with_context(&digest_message, ctx, &ml_sig) {
                return Err("QECP ML-DSA-65 component verification failed".to_string());
            }
        }
    }

    Ok(())
}

/// Parse `alg_str`, `public_key_hex`, and `signature_hex` and verify both QECP branches over `payload`.
pub fn verify_qecp_detached_hex(
    alg_str: &str,
    ctx: &[u8],
    payload: &[u8],
    public_key_hex: &str,
    signature_hex: &str,
) -> Result<QecpSignatureAlg, String> {
    let alg = QecpSignatureAlg::parse(alg_str)?;
    let pk_bytes = decode_hex(public_key_hex)
        .map_err(|e| format!("Invalid QECP public_key_hex: {e}"))?;
    let sig_bytes = decode_hex(signature_hex)
        .map_err(|e| format!("Invalid QECP signature_hex: {e}"))?;
    verify_qecp_detached(alg, ctx, payload, &pk_bytes, &sig_bytes)?;
    Ok(alg)
}

/// Verify a `QecpManifestEnvelope` against `payload` under domain context `ctx`.
pub fn verify_manifest_envelope(
    envelope: &QecpManifestEnvelope,
    ctx: &[u8],
    payload: &[u8],
) -> Result<QecpSignatureAlg, String> {
    if envelope.signer_identifier.trim().len() < 4 {
        return Err("Refused QECP envelope: signer_identifier is missing or too short".to_string());
    }
    verify_qecp_detached_hex(
        &envelope.signature_alg,
        ctx,
        payload,
        &envelope.public_key_hex,
        &envelope.signature_hex,
    )
}

/// Verify a `runtime-identity.q42.yaml` `QecpManifestEnvelope` directly against the immutable
/// root trust anchor (fail-closed if unprovisioned or mismatched).
pub fn verify_pinned_runtime_identity_envelope(
    envelope: &QecpManifestEnvelope,
    payload: &[u8],
) -> Result<QecpSignatureAlg, String> {
    verify_root_pinned_envelope(
        &IMMUTABLE_ROOT_TRUST_ANCHOR,
        envelope,
        QECP_CTX_RUNTIME_IDENTITY,
        payload,
    )
}

/// Verify a `runtime-identity.q42.yaml` `QecpManifestEnvelope` signed by a rotated leaf key
/// carrying a two-tier `QecpDelegationCert` rooted at `IMMUTABLE_ROOT_TRUST_ANCHOR`.
pub fn verify_delegated_runtime_identity_envelope(
    envelope: &QecpManifestEnvelope,
    cert: &QecpDelegationCert,
    payload: &[u8],
    now_unix: Option<i64>,
) -> Result<QecpSignatureAlg, String> {
    cert.verify_delegated_envelope_default(
        envelope,
        QECP_SCOPE_RUNTIME_IDENTITY,
        QECP_CTX_RUNTIME_IDENTITY,
        payload,
        now_unix,
    )
}
