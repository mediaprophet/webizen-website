// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Strict fail-closed QECP dual signature verification (`Ed25519` AND `ML-DSA-87`/`65`)
//! with pinned runtime-identity trust anchors.

use super::alg::{
    QecpManifestEnvelope, QecpSignatureAlg, ED25519_PK_LEN, ED25519_SIG_LEN,
    QECP_CTX_RUNTIME_IDENTITY,
};
use super::helpers::{
    build_domain_digest, build_ed25519_preimage, decode_hex, encode_hex, validate_context,
};
use ed25519_dalek::{Signature as Ed25519Signature, VerifyingKey};
use ml_dsa::{
    EncodedSignature, EncodedVerifyingKey, MlDsa65, MlDsa87, Signature as MlDsaSignature,
    VerifyingKey as MlDsaVerifyingKey,
};
use sha2::{Digest, Sha256};

const DEFAULT_RUNTIME_IDENTITY_ED25519_PUBKEY_HEX: &str =
    "4f9f1d808526bc440f694e3272855b4511e8ebf405c717ed143c8c810bffe483";
const DEFAULT_RUNTIME_IDENTITY_MLDSA87_PUBKEY_SHA256: &str =
    "16ff4bac27d77bd1d12bb4653d41473dd0b0c091cfb005506556358259cdc334";

/// Pinned Ed25519 public key (32 bytes hex) trusted to sign `runtime-identity.q42.yaml`.
/// Release CI builds using `WEBIZEN_QECP_SIGNING_SEED` inject the synchronized pin at
/// compile time via `WEBIZEN_TRUSTED_RUNTIME_ED25519_PUBKEY_HEX` (or `*_PK_HEX`).
pub const TRUSTED_RUNTIME_IDENTITY_ED25519_PUBKEY_HEX: &str =
    match option_env!("WEBIZEN_TRUSTED_RUNTIME_ED25519_PUBKEY_HEX") {
        Some(v) => v,
        None => match option_env!("WEBIZEN_TRUSTED_RUNTIME_ED25519_PK_HEX") {
            Some(v) => v,
            None => DEFAULT_RUNTIME_IDENTITY_ED25519_PUBKEY_HEX,
        },
    };

/// Pinned SHA-256 digest (hex) of the 2592-byte ML-DSA-87 public key trusted for `runtime-identity.q42.yaml`.
/// Release CI builds using `WEBIZEN_QECP_SIGNING_SEED` inject the synchronized pin at
/// compile time via `WEBIZEN_TRUSTED_RUNTIME_MLDSA87_PUBKEY_SHA256` (or `*_PK_SHA256`).
pub const TRUSTED_RUNTIME_IDENTITY_MLDSA87_PUBKEY_SHA256: &str =
    match option_env!("WEBIZEN_TRUSTED_RUNTIME_MLDSA87_PUBKEY_SHA256") {
        Some(v) => v,
        None => match option_env!("WEBIZEN_TRUSTED_RUNTIME_MLDSA87_PK_SHA256") {
            Some(v) => v,
            None => DEFAULT_RUNTIME_IDENTITY_MLDSA87_PUBKEY_SHA256,
        },
    };

fn ct_eq_ascii_hex(a: &str, b: &str) -> bool {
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

/// Verify a `runtime-identity.q42.yaml` `QecpManifestEnvelope` against BOTH the pinned
/// `TRUSTED_RUNTIME_IDENTITY_ED25519_PUBKEY_HEX` and `TRUSTED_RUNTIME_IDENTITY_MLDSA87_PUBKEY_SHA256`
/// trust anchors, rejecting arbitrary attacker-self-signed public keys fail-closed.
pub fn verify_pinned_runtime_identity_envelope(
    envelope: &QecpManifestEnvelope,
    payload: &[u8],
) -> Result<QecpSignatureAlg, String> {
    let alg = QecpSignatureAlg::parse(&envelope.signature_alg)?;
    if alg != QecpSignatureAlg::Ed25519MlDsa87 {
        return Err(format!(
            "Refused runtime-identity signature_alg '{}': pinned hybrid 'ed25519+ml-dsa-87' required",
            envelope.signature_alg
        ));
    }
    let pk_bytes = decode_hex(&envelope.public_key_hex)
        .map_err(|e| format!("Invalid QECP public_key_hex: {e}"))?;
    if pk_bytes.len() != alg.combined_pk_len() {
        return Err(format!(
            "Invalid runtime-identity public key length: got {}, expected {}",
            pk_bytes.len(),
            alg.combined_pk_len()
        ));
    }
    let (ed_pk, ml_pk) = pk_bytes.split_at(ED25519_PK_LEN);
    let ed_pk_hex = encode_hex(ed_pk);
    if !ct_eq_ascii_hex(&ed_pk_hex, TRUSTED_RUNTIME_IDENTITY_ED25519_PUBKEY_HEX) {
        return Err(
            "Refused untrusted QECP runtime-identity Ed25519 public key (pin mismatch; fail-closed)"
                .to_string(),
        );
    }
    let ml_pk_sha = encode_hex(Sha256::digest(ml_pk).as_slice());
    if !ct_eq_ascii_hex(&ml_pk_sha, TRUSTED_RUNTIME_IDENTITY_MLDSA87_PUBKEY_SHA256) {
        return Err(
            "Refused untrusted QECP runtime-identity ML-DSA-87 public key (pin mismatch; fail-closed)"
                .to_string(),
        );
    }
    verify_manifest_envelope(envelope, QECP_CTX_RUNTIME_IDENTITY, payload)
}
