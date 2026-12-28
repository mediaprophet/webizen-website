// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Host-side QECP (`Ed25519 + ML-DSA-87`) signer for `runtime-identity.q42.yaml`.

use std::io::{self, Read};
use webizen_world_host::qecp_signatures::{
    canonical_json_bytes, verify_manifest_envelope, QecpSignatureAlg, QecpSigningKeypair,
    QECP_CTX_RUNTIME_IDENTITY,
};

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
    let keypair = match QecpSigningKeypair::from_domain_label(
        QecpSignatureAlg::Ed25519MlDsa87,
        &signer_id,
    ) {
        Ok(kp) => kp,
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
    match serde_json::to_string(&envelope) {
        Ok(out) => println!("{out}"),
        Err(e) => {
            eprintln!("failed to serialize QECP envelope: {e}");
            std::process::exit(1);
        }
    }
}
