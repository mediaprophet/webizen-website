// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Host-side QECP (`Ed25519 + ML-DSA-87`) signer & trust-anchor pin emitter for
//! `runtime-identity.q42.yaml`.
//!
//! - Fails closed on CI / release gates (`CI=true`, `WEBIZEN_RELEASE_GATE=1`, or `--gate`)
//!   if `WEBIZEN_QECP_SIGNING_SEED` is unset or empty.
//! - Supports `--print-pins` so `build.sh` can inject synchronized compile-time Rust pins
//!   and `site/pkg/native-world/wasm-chunk-pins.js` BEFORE compiling `world-host`.
//! - Always verifies the emitted envelope against the active trust-anchor pins.

use sha2::{Digest, Sha256};
use std::io::{self, Read};
use webizen_world_host::qecp_signatures::{
    canonical_json_bytes, decode_hex, encode_hex, verify_manifest_envelope,
    verify_pinned_runtime_identity_envelope, QecpSignatureAlg, QecpSigningKeypair,
    ED25519_PK_LEN, QECP_CTX_RUNTIME_IDENTITY,
};

fn env_truthy(name: &str) -> bool {
    std::env::var(name)
        .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
        .unwrap_or(false)
}

fn is_ci_or_release_gate(cli_gate: bool) -> bool {
    cli_gate
        || env_truthy("CI")
        || env_truthy("GITHUB_ACTIONS")
        || env_truthy("WEBIZEN_RELEASE_GATE")
}

fn load_signing_keypair(
    signer_id: &str,
    require_secret_seed: bool,
) -> Result<(QecpSigningKeypair, bool), String> {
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
    if require_secret_seed {
        return Err(
            "WEBIZEN_QECP_SIGNING_SEED is required on CI/release gates (deterministic local-dev key forbidden; fail-closed)"
                .to_string(),
        );
    }
    let kp = QecpSigningKeypair::from_domain_label(QecpSignatureAlg::Ed25519MlDsa87, signer_id)?;
    Ok((kp, false))
}

fn derive_pins(kp: &QecpSigningKeypair) -> Result<(String, String), String> {
    let pk = kp.public_key_bytes();
    if pk.len() <= ED25519_PK_LEN {
        return Err("QECP public key shorter than Ed25519 component".to_string());
    }
    let (ed_pk, ml_pk) = pk.split_at(ED25519_PK_LEN);
    let ed_hex = encode_hex(ed_pk);
    let ml_sha = encode_hex(Sha256::digest(ml_pk).as_slice());
    Ok((ed_hex, ml_sha))
}

fn read_expected_env_pin(primary: &str, alias: &str) -> Result<String, String> {
    std::env::var(primary)
        .ok()
        .or_else(|| std::env::var(alias).ok())
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| {
            format!(
                "Active trust-anchor pin env var '{primary}' is missing or invalid when signing with WEBIZEN_QECP_SIGNING_SEED (fail-closed)"
            )
        })
}

fn verify_active_env_pins(
    envelope: &webizen_world_host::qecp_signatures::QecpManifestEnvelope,
) -> Result<(), String> {
    let expected_ed = read_expected_env_pin(
        "WEBIZEN_TRUSTED_RUNTIME_ED25519_PUBKEY_HEX",
        "WEBIZEN_TRUSTED_RUNTIME_ED25519_PK_HEX",
    )?;
    let expected_ml = read_expected_env_pin(
        "WEBIZEN_TRUSTED_RUNTIME_MLDSA87_PUBKEY_SHA256",
        "WEBIZEN_TRUSTED_RUNTIME_MLDSA87_PK_SHA256",
    )?;
    let pk_bytes = decode_hex(&envelope.public_key_hex)?;
    if pk_bytes.len() <= ED25519_PK_LEN {
        return Err("Invalid combined public key length in signed envelope".to_string());
    }
    let (ed_pk, ml_pk) = pk_bytes.split_at(ED25519_PK_LEN);
    let actual_ed = encode_hex(ed_pk);
    let actual_ml = encode_hex(Sha256::digest(ml_pk).as_slice());
    if actual_ed != expected_ed {
        return Err(format!(
            "Signed Ed25519 pubkey ({actual_ed}) mismatches active trust-anchor pin ({expected_ed})"
        ));
    }
    if actual_ml != expected_ml {
        return Err(format!(
            "Signed ML-DSA-87 pubkey SHA-256 ({actual_ml}) mismatches active trust-anchor pin ({expected_ml})"
        ));
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let print_pins = args.iter().any(|a| a == "--print-pins");
    let cli_gate = args.iter().any(|a| a == "--gate");
    let require_secret_seed = is_ci_or_release_gate(cli_gate);

    let signer_id = std::env::var("WEBIZEN_QECP_SIGNER_ID")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| s.len() >= 4)
        .unwrap_or_else(|| "did:webizen:build:runtime-identity-v1".to_string());

    let (keypair, from_env_seed) = match load_signing_keypair(&signer_id, require_secret_seed) {
        Ok(pair) => pair,
        Err(e) => {
            eprintln!("QECP key custody check failed: {e}");
            std::process::exit(2);
        }
    };

    if print_pins {
        let (ed_hex, ml_sha) = match derive_pins(&keypair) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("QECP pin derivation failed: {e}");
                std::process::exit(1);
            }
        };
        let custody = if from_env_seed {
            "ci-secret-seed"
        } else {
            "local-dev-deterministic"
        };
        let out = serde_json::json!({
            "key_custody_mode": custody,
            "ed25519_pubkey_hex": ed_hex,
            "mldsa87_pubkey_sha256": ml_sha,
        });
        println!("{out}");
        return;
    }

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
    if from_env_seed {
        if let Err(e) = verify_active_env_pins(&envelope) {
            eprintln!("QECP CI trust-anchor pin verification failed: {e}");
            std::process::exit(1);
        }
    } else if let Err(e) = verify_pinned_runtime_identity_envelope(&envelope, &preimage) {
        eprintln!("QECP pinned-key verification failed: {e}");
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
