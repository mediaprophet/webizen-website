// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Host-side QECP (`Ed25519 + ML-DSA-87`) signer for `runtime-identity.q42.yaml`.
//!
//! Reads a private signing seed from `WEBIZEN_QECP_SIGNING_SEED` when set (for release CI
//! key custody); falls back to the deterministic local/dev build key ONLY when unset, and
//! self-verifies against pinned runtime-identity trust anchors.

use std::io::{self, Read};
use webizen_world_host::qecp_signatures::{
    canonical_json_bytes, decode_hex, verify_manifest_envelope,
    verify_pinned_runtime_identity_envelope, QecpSignatureAlg, QecpSigningKeypair,
    QECP_CTX_RUNTIME_IDENTITY,
};

fn load_signing_keypair(signer_id: &str) -> Result<(QecpSigningKeypair, bool), String> {
    if let Ok(raw_seed) = std::env::var("WEBIZEN_QECP_SIGNING_SEED") {
        let trimmed = raw_seed.trim();
        if !trimmed.is_empty() {
            let seed_bytes = if trimmed.len() >= 64
                && trimmed.len() % 2 == 0
                && trimmed.bytes().all(|b| b.is_ascii_hexdigit())
            {
                decode_hex(trimmed)?
            } else {
                trimmed.as_bytes().to_vec()
            };
            let kp = QecpSigningKeypair::from_master_seed(
                QecpSignatureAlg::Ed25519MlDsa87,
                &seed_bytes,
            )?;
            return Ok((kp, true));
        }
    }
    let kp = QecpSigningKeypair::from_domain_label(QecpSignatureAlg::Ed25519MlDsa87, signer_id)?;
    Ok((kp, false))
}

fn main() {
    let mut raw = String::new();
    if let Err(e) = io::stdin().read_to_string(&mut raw) {
        eprintln!("failed to read runtime identity JSON from stdin: {e}");
        std::process::exit(1);
    }
    let mut identity: serde_json::Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("invalid runtime identity JSON: {e}");
            std::process::exit(1);
        }
    };
    if let Some(obj) = identity.as_object_mut() {
        obj.remove("qecp_signature");
        obj.remove("@context");
        obj.remove("@id");
        obj.remove("@type");
    }
    let preimage = match canonical_json_bytes(&identity) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("failed to canonicalize runtime identity: {e}");
            std::process::exit(1);
        }
    };
    let signer_id = std::env::var("WEBIZEN_QECP_SIGNER_ID")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| s.len() >= 4)
        .unwrap_or_else(|| "did:webizen:build:runtime-identity-v1".to_string());
    let (keypair, from_env_seed) = match load_signing_keypair(&signer_id) {
        Ok(pair) => pair,
        Err(e) => {
            eprintln!("QECP key derivation failed: {e}");
            std::process::exit(1);
        }
    };
    let envelope = match keypair.sign_manifest_envelope(
        &signer_id,
        QECP_CTX_RUNTIME_IDENTITY,
        &preimage,
    ) {
        Ok(env) => env,
        Err(e) => {
            eprintln!("QECP signing failed: {e}");
            std::process::exit(1);
        }
    };
    if let Err(e) = verify_manifest_envelope(&envelope, QECP_CTX_RUNTIME_IDENTITY, &preimage) {
        eprintln!("QECP self-verification failed: {e}");
        std::process::exit(1);
    }
    if !from_env_seed {
        if let Err(e) = verify_pinned_runtime_identity_envelope(&envelope, &preimage) {
            eprintln!("QECP pinned-key verification failed: {e}");
            std::process::exit(1);
        }
    }
    match serde_json::to_string(&envelope) {
        Ok(out) => println!("{out}"),
        Err(e) => {
            eprintln!("failed to serialize QECP envelope: {e}");
            std::process::exit(1);
        }
    }
}
