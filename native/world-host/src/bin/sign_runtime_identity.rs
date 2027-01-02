// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Host-side QECP (`Ed25519 + ML-DSA-87`) signer & root-delegation cert emitter for
//! `runtime-identity.q42.yaml`.
//!
//! - Fails closed on CI / release gates (`CI=true`, `WEBIZEN_RELEASE_GATE=1`, or `--gate`)
//!   if `WEBIZEN_QECP_SIGNING_SEED` is unset or empty.
//! - On local dev (non-`--gate`), loads or generates a machine-local CSPRNG seed at
//!   `~/.cache/webizen-keys/local-workstation-qecp.seed` plus a local delegation cert
//!   (`key_custody_mode = "root-delegated-qecp-cert"`). Zero deterministic label keys.
//! - Never bakes leaf signing keys via `option_env!`.

mod sign_federation;

use sha2::{Digest, Sha256};
use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use webizen_world_host::qecp_signatures::{
    canonical_json_bytes, decode_hex, encode_hex, verify_delegated_runtime_identity_envelope,
    verify_manifest_envelope, QecpDelegationCert, QecpSignatureAlg, QecpSigningKeypair,
    ED25519_PK_LEN, IMMUTABLE_ROOT_TRUST_ANCHOR, QECP_CTX_RUNTIME_IDENTITY,
    QECP_SCOPE_MANIFEST_PINS, QECP_SCOPE_MIRROR_DIRECTORY, QECP_SCOPE_RUNTIME_IDENTITY,
};

const KEY_CUSTODY_MODE: &str = "root-delegated-qecp-cert";
const ROOT_ISSUER_DID: &str = "did:webizen:root:workstation-trust-anchor-v1";
const LOCAL_ROOT_SEED_FILENAME: &str = "local-root-anchor-qecp.seed";
const LOCAL_SEED_FILENAME: &str = "local-workstation-qecp.seed";
const LOCAL_CERT_FILENAME: &str = "local-workstation-qecp.cert.json";
const LOCAL_CERT_TTL_SECS: i64 = 365 * 24 * 60 * 60;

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

fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn local_key_cache_dir() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .ok_or_else(|| "Neither HOME nor USERPROFILE is set for local QECP key cache".to_string())?;
    Ok(PathBuf::from(home).join(".cache").join("webizen-keys"))
}

fn generate_csprng_seed() -> Result<[u8; 32], String> {
    let mut seed = [0u8; 32];
    rustls::crypto::aws_lc_rs::default_provider()
        .secure_random
        .fill(&mut seed)
        .map_err(|e| format!("OS CSPRNG failed while generating local QECP seed: {e:?}"))?;
    if seed.iter().all(|&b| b == 0) {
        return Err("OS CSPRNG returned all-zero seed (fail-closed)".to_string());
    }
    Ok(seed)
}

fn write_secret_file(path: &PathBuf, bytes: &[u8]) -> Result<(), String> {
    fs::write(path, bytes).map_err(|e| format!("Failed writing {}: {e}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = fs::Permissions::from_mode(0o600);
        fs::set_permissions(path, perms)
            .map_err(|e| format!("Failed setting 0600 permissions on {}: {e}", path.display()))?;
    }
    Ok(())
}

fn load_or_create_seed_file(dir: &PathBuf, filename: &str, force_new: bool) -> Result<Vec<u8>, String> {
    fs::create_dir_all(dir)
        .map_err(|e| format!("Failed creating {}: {e}", dir.display()))?;
    let seed_path = dir.join(filename);
    if !force_new && seed_path.is_file() {
        let raw = fs::read(&seed_path)
            .map_err(|e| format!("Failed reading {}: {e}", seed_path.display()))?;
        let text = String::from_utf8(raw)
            .map_err(|_| format!("Local QECP seed file {} is not valid UTF-8 hex", seed_path.display()))?;
        let trimmed = text.trim();
        let bytes = if trimmed.len() >= 64
            && trimmed.len() % 2 == 0
            && trimmed.bytes().all(|b| b.is_ascii_hexdigit())
        {
            decode_hex(trimmed)?
        } else {
            trimmed.as_bytes().to_vec()
        };
        if bytes.len() < 32 {
            return Err(format!(
                "Local QECP seed file {} is shorter than 32 bytes",
                seed_path.display()
            ));
        }
        return Ok(bytes);
    }
    let seed = generate_csprng_seed()?;
    let hex = encode_hex(&seed);
    write_secret_file(&seed_path, format!("{hex}\n").as_bytes())?;
    Ok(seed.to_vec())
}

fn load_or_create_local_seed() -> Result<(Vec<u8>, PathBuf), String> {
    let dir = local_key_cache_dir()?;
    let bytes = load_or_create_seed_file(&dir, LOCAL_SEED_FILENAME, false)?;
    Ok((bytes, dir))
}

fn load_or_create_local_root_kp(dir: &PathBuf) -> Result<QecpSigningKeypair, String> {
    let seed = load_or_create_seed_file(dir, LOCAL_ROOT_SEED_FILENAME, false)?;
    QecpSigningKeypair::from_master_seed(QecpSignatureAlg::Ed25519MlDsa87, &seed)
}

fn load_or_create_local_cert(
    dir: &PathBuf,
    root_kp: &QecpSigningKeypair,
    leaf_kp: &QecpSigningKeypair,
    signer_did: &str,
    force_rotate: bool,
) -> Result<QecpDelegationCert, String> {
    let cert_path = dir.join(LOCAL_CERT_FILENAME);
    let mut prev_epoch = 1u64;
    if cert_path.is_file() {
        let raw = fs::read_to_string(&cert_path)
            .map_err(|e| format!("Failed reading {}: {e}", cert_path.display()))?;
        if let Ok(cert) = serde_json::from_str::<QecpDelegationCert>(&raw) {
            prev_epoch = cert.revocation_epoch;
            if !force_rotate
                && cert.issuer_did == ROOT_ISSUER_DID
                && cert.delegated_public_key_hex.eq_ignore_ascii_case(&leaf_kp.public_key_hex())
                && cert.root_signature.public_key_hex.eq_ignore_ascii_case(&root_kp.public_key_hex())
            {
                return Ok(cert);
            }
        }
    }
    let now = now_unix_secs();
    let pk_fp = encode_hex(&Sha256::digest(leaf_kp.public_key_bytes()).as_slice()[..8]);
    let epoch = if force_rotate { prev_epoch.saturating_add(1).max(2) } else { prev_epoch };
    let cert = QecpDelegationCert::issue(
        &format!("local-workstation-{pk_fp}-e{epoch}"),
        ROOT_ISSUER_DID,
        signer_did,
        leaf_kp.alg(),
        &leaf_kp.public_key_hex(),
        vec![
            QECP_SCOPE_RUNTIME_IDENTITY.to_string(),
            QECP_SCOPE_MANIFEST_PINS.to_string(),
            QECP_SCOPE_MIRROR_DIRECTORY.to_string(),
        ],
        now.saturating_sub(60),
        now.saturating_add(LOCAL_CERT_TTL_SECS),
        epoch,
        root_kp,
    )?;
    let encoded = serde_json::to_string_pretty(&cert)
        .map_err(|e| format!("Failed serializing local delegation cert: {e}"))?;
    fs::write(&cert_path, format!("{encoded}\n"))
        .map_err(|e| format!("Failed writing {}: {e}", cert_path.display()))?;
    Ok(cert)
}

fn load_external_delegation_cert() -> Result<Option<QecpDelegationCert>, String> {
    let Ok(path_str) = std::env::var("WEBIZEN_QECP_DELEGATION_CERT") else {
        return Ok(None);
    };
    let trimmed = path_str.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let raw = fs::read_to_string(trimmed)
        .map_err(|e| format!("Failed reading WEBIZEN_QECP_DELEGATION_CERT '{trimmed}': {e}"))?;
    let cert: QecpDelegationCert = serde_json::from_str(&raw)
        .map_err(|e| format!("Invalid JSON in WEBIZEN_QECP_DELEGATION_CERT '{trimmed}': {e}"))?;
    Ok(Some(cert))
}

fn load_signing_material(
    require_secret_seed: bool,
) -> Result<(QecpSigningKeypair, String, Option<QecpDelegationCert>, bool), String> {
    let external_cert = load_external_delegation_cert()?;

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
            let signer_id = std::env::var("WEBIZEN_QECP_SIGNER_ID")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| s.len() >= 4)
                .unwrap_or_else(|| "did:webizen:release:delegated-signer".to_string());
            return Ok((kp, signer_id, external_cert, true));
        }
    }

    if require_secret_seed {
        return Err(
            "WEBIZEN_QECP_SIGNING_SEED is required on CI/release gates (fail-closed)".to_string(),
        );
    }

    let (seed_bytes, cache_dir) = load_or_create_local_seed()?;
    let root_kp = load_or_create_local_root_kp(&cache_dir)?;
    let kp = QecpSigningKeypair::from_master_seed(QecpSignatureAlg::Ed25519MlDsa87, &seed_bytes)?;
    let pk_fp = encode_hex(&Sha256::digest(kp.public_key_bytes()).as_slice()[..8]);
    let signer_id = std::env::var("WEBIZEN_QECP_SIGNER_ID")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| s.len() >= 4)
        .unwrap_or_else(|| format!("did:webizen:local-workstation:{pk_fp}"));
    let cert = match external_cert {
        Some(c) => Some(c),
        None => Some(load_or_create_local_cert(&cache_dir, &root_kp, &kp, &signer_id, false)?),
    };
    Ok((kp, signer_id, cert, false))
}

fn derive_pins(kp: &QecpSigningKeypair) -> Result<(String, String), String> {
    let pk = kp.public_key_bytes();
    if pk.len() <= ED25519_PK_LEN {
        return Err("QECP public key shorter than Ed25519 component".to_string());
    }
    let (ed_pk, ml_pk) = pk.split_at(ED25519_PK_LEN);
    Ok((encode_hex(ed_pk), encode_hex(Sha256::digest(ml_pk).as_slice())))
}

fn run_local_ceremony_cmd(init_root: bool, sign_fed: bool, rotate_leaf: bool) -> Result<(), String> {
    let dir = local_key_cache_dir()?;
    let root_kp = load_or_create_local_root_kp(&dir)?;
    let (root_ed_hex, root_ml_sha) = derive_pins(&root_kp)?;
    if init_root {
        let out = serde_json::json!({
            "issuer_did": ROOT_ISSUER_DID,
            "ed25519_pubkey_hex": root_ed_hex,
            "mldsa87_pubkey_sha256": root_ml_sha,
        });
        println!("{out}");
        return Ok(());
    }
    let leaf_seed = load_or_create_seed_file(&dir, LOCAL_SEED_FILENAME, rotate_leaf)?;
    let leaf_kp = QecpSigningKeypair::from_master_seed(QecpSignatureAlg::Ed25519MlDsa87, &leaf_seed)?;
    let pk_fp = encode_hex(&Sha256::digest(leaf_kp.public_key_bytes()).as_slice()[..8]);
    let signer_did = format!("did:webizen:local-workstation:{pk_fp}");
    let cert = load_or_create_local_cert(&dir, &root_kp, &leaf_kp, &signer_did, rotate_leaf)?;
    let root_anchor = sign_federation::anchor_from_root_kp(&root_kp, ROOT_ISSUER_DID);
    let now = now_unix_secs();
    if sign_fed || rotate_leaf {
        sign_federation::sign_all_federation_docs(&leaf_kp, &signer_did, &cert, &root_anchor, now)?;
    }
    let resigned_id = if rotate_leaf {
        sign_federation::resign_runtime_identity_if_present(&leaf_kp, &signer_did, &cert, &root_anchor, now)?
    } else {
        None
    };
    let (leaf_ed_hex, leaf_ml_sha) = derive_pins(&leaf_kp)?;
    let out = serde_json::json!({
        "issuer_did": ROOT_ISSUER_DID,
        "signer_did": signer_did,
        "revocation_epoch": cert.revocation_epoch,
        "leaf_ed25519_pubkey_hex": leaf_ed_hex,
        "leaf_mldsa87_pubkey_sha256": leaf_ml_sha,
        "root_anchor_provisioned": IMMUTABLE_ROOT_TRUST_ANCHOR.is_provisioned(),
        "resigned_runtime_identity": resigned_id,
        "federation_signed": true,
    });
    println!("{out}");
    Ok(())
}

fn main() {
    let handle = std::thread::Builder::new()
        .name("qecp-sign".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(run_main)
        .expect("failed to spawn qecp-sign thread");
    if let Err(payload) = handle.join() {
        std::panic::resume_unwind(payload);
    }
}

fn run_main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let init_root = args.iter().any(|a| a == "--init-workstation-root");
    let sign_fed = args.iter().any(|a| a == "--sign-federation");
    let rotate_leaf = args.iter().any(|a| a == "--rotate-leaf");
    if init_root || sign_fed || rotate_leaf {
        if let Err(e) = run_local_ceremony_cmd(init_root, sign_fed, rotate_leaf) {
            eprintln!("QECP workstation ceremony failed: {e}");
            std::process::exit(2);
        }
        return;
    }
    let print_pins = args.iter().any(|a| a == "--print-pins");
    let cli_gate = args.iter().any(|a| a == "--gate");
    let require_secret_seed = is_ci_or_release_gate(cli_gate);

    let (keypair, signer_id, cert_opt, from_env_seed) =
        match load_signing_material(require_secret_seed) {
            Ok(mat) => mat,
            Err(e) => {
                eprintln!("QECP key custody check failed: {e}");
                std::process::exit(2);
            }
        };

    if print_pins {
        let (leaf_ed_hex, leaf_ml_sha) = match derive_pins(&keypair) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("QECP pin derivation failed: {e}");
                std::process::exit(1);
            }
        };
        let out = serde_json::json!({
            "key_custody_mode": KEY_CUSTODY_MODE,
            "root_issuer_did": IMMUTABLE_ROOT_TRUST_ANCHOR.issuer_did,
            "root_ed25519_pubkey_hex": IMMUTABLE_ROOT_TRUST_ANCHOR.ed25519_pubkey_hex,
            "root_mldsa87_pubkey_sha256": IMMUTABLE_ROOT_TRUST_ANCHOR.mldsa87_pubkey_sha256,
            "root_anchor_provisioned": IMMUTABLE_ROOT_TRUST_ANCHOR.is_provisioned(),
            "ed25519_pubkey_hex": leaf_ed_hex,
            "mldsa87_pubkey_sha256": leaf_ml_sha,
            "signer_identifier": signer_id,
            "env_seed": from_env_seed,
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
        obj.remove("qecp_delegation_cert");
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
    if from_env_seed && IMMUTABLE_ROOT_TRUST_ANCHOR.is_provisioned() {
        let Some(ref cert) = cert_opt else {
            eprintln!("WEBIZEN_QECP_DELEGATION_CERT is required when immutable root anchor is provisioned (fail-closed)");
            std::process::exit(2);
        };
        if let Err(e) = verify_delegated_runtime_identity_envelope(
            &envelope,
            cert,
            &preimage,
            Some(now_unix_secs()),
        ) {
            eprintln!("QECP root-delegation verification failed: {e}");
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
