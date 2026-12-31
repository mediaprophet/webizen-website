// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Helper routines for `--sign-federation` and `--rotate-leaf` in `sign_runtime_identity`.
//! Signs `manifest-pins.q42.yaml` and `mirror-directory.q42.yaml` with a rotated leaf key
//! certified by the workstation root anchor, preserving `PENDING_HUMAN_REVIEW`.

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use webizen_world_host::qecp_signatures::{
    canonical_json_bytes, encode_hex, verify_delegated_runtime_identity_envelope,
    QecpDelegationCert, QecpRootTrustAnchor, QecpSigningKeypair, ED25519_PK_LEN,
    IMMUTABLE_ROOT_TRUST_ANCHOR, QECP_CTX_RUNTIME_IDENTITY,
};

const QECP_CTX_MANIFEST_PINS: &[u8] = b"webizen-qecp-v1:manifest-pins";
const QECP_CTX_MIRROR_DIRECTORY: &[u8] = b"webizen-qecp-v1:mirror-directory";

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

pub fn anchor_from_root_kp(root_kp: &QecpSigningKeypair, issuer_did: &'static str) -> QecpRootTrustAnchor {
    let (ed_pk, ml_pk) = root_kp.public_key_bytes().split_at(ED25519_PK_LEN);
    let ed_hex: &'static str = Box::leak(encode_hex(ed_pk).into_boxed_str());
    let ml_sha: &'static str = Box::leak(encode_hex(Sha256::digest(ml_pk).as_slice()).into_boxed_str());
    QecpRootTrustAnchor {
        issuer_did,
        ed25519_pubkey_hex: ed_hex,
        mldsa87_pubkey_sha256: ml_sha,
    }
}

pub fn to_yaml(v: &Value, indent: usize) -> String {
    let pad = "  ".repeat(indent);
    match v {
        Value::Object(map) => {
            if map.is_empty() {
                return "{}".to_string();
            }
            let mut lines = Vec::with_capacity(map.len());
            for (k, val) in map {
                let needs_quote = k.is_empty()
                    || k.chars().any(|c| "@:#- \t\n\"'[]{},&*!|>%@`".contains(c));
                let ks = if needs_quote {
                    serde_json::to_string(k).unwrap_or_else(|_| format!("\"{k}\""))
                } else {
                    k.clone()
                };
                match val {
                    Value::Object(m) if !m.is_empty() => {
                        lines.push(format!("{pad}{ks}:"));
                        lines.push(to_yaml(val, indent + 1));
                    }
                    Value::Array(a) if !a.is_empty() => {
                        lines.push(format!("{pad}{ks}:"));
                        lines.push(to_yaml(val, indent + 1));
                    }
                    _ => lines.push(format!("{pad}{ks}: {}", to_yaml(val, 0))),
                }
            }
            lines.join("\n")
        }
        Value::Array(arr) => {
            if arr.is_empty() {
                return "[]".to_string();
            }
            let mut lines = Vec::with_capacity(arr.len());
            for item in arr {
                if let Value::Object(m) = item {
                    if !m.is_empty() {
                        let sub = to_yaml(item, indent + 1);
                        let mut it = sub.lines();
                        if let Some(first) = it.next() {
                            lines.push(format!("{pad}- {}", first.trim_start()));
                        }
                        for rest in it {
                            lines.push(rest.to_string());
                        }
                        continue;
                    }
                }
                lines.push(format!("{pad}- {}", to_yaml(item, 0)));
            }
            lines.join("\n")
        }
        Value::Bool(b) => if *b { "true" } else { "false" }.to_string(),
        Value::Null => "null".to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => serde_json::to_string(s).unwrap_or_else(|_| format!("\"{s}\"")),
    }
}

fn sign_yaml_federation_doc(
    path: &Path,
    array_key: &str,
    scope: &str,
    ctx: &[u8],
    leaf_kp: &QecpSigningKeypair,
    signer_did: &str,
    cert: &QecpDelegationCert,
    root_anchor: &QecpRootTrustAnchor,
    now_unix: i64,
) -> Result<(), String> {
    let raw = fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let mut doc: Value = webizen_cartridge::parse_yaml_value(&raw)
        .map_err(|e| format!("parse {}: {e}", path.display()))?;
    let payload_obj = doc
        .get_mut("payload")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| format!("{} missing payload object", path.display()))?;
    let arr_val = payload_obj
        .get(array_key)
        .filter(|v| v.is_array())
        .cloned()
        .ok_or_else(|| format!("{} payload missing {array_key} array", path.display()))?;
    let arr_canon = canonical_json_bytes(&arr_val)?;
    let arr_sha = encode_hex(Sha256::digest(&arr_canon).as_slice());
    payload_obj.insert("catalog_q42_sha256".to_string(), json!(arr_sha));
    if array_key == "pins" {
        let len = arr_val.as_array().map(Vec::len).unwrap_or(0);
        payload_obj.insert("pin_count".to_string(), json!(len));
    }
    let payload_canon = canonical_json_bytes(&Value::Object(payload_obj.clone()))?;
    let envelope = leaf_kp.sign_manifest_envelope(signer_did, ctx, &payload_canon)?;
    cert.verify_delegated_envelope(root_anchor, &envelope, scope, ctx, &payload_canon, Some(now_unix))?;

    let root_obj = doc
        .as_object_mut()
        .ok_or_else(|| format!("{} root is not a mapping", path.display()))?;
    root_obj.insert("signing_status".to_string(), json!("QECP_DELEGATED_SIGNED"));
    root_obj.insert("human_review_status".to_string(), json!("PENDING_HUMAN_REVIEW"));
    root_obj.insert(
        "qecp_delegation_cert".to_string(),
        serde_json::to_value(cert).map_err(|e| format!("cert JSON: {e}"))?,
    );
    root_obj.insert(
        "qecp_signature".to_string(),
        serde_json::to_value(&envelope).map_err(|e| format!("sig JSON: {e}"))?,
    );
    let rendered = format!("%YAML 1.2\n---\n{}\n", to_yaml(&doc, 0));
    fs::write(path, rendered.as_bytes()).map_err(|e| format!("write {}: {e}", path.display()))?;
    Ok(())
}

pub fn sign_all_federation_docs(
    leaf_kp: &QecpSigningKeypair,
    signer_did: &str,
    cert: &QecpDelegationCert,
    root_anchor: &QecpRootTrustAnchor,
    now_unix: i64,
) -> Result<(), String> {
    let fed_dir = repo_root().join("data").join("ewm").join("federation");
    let pins_path = fed_dir.join("manifest-pins.q42.yaml");
    let mirror_path = fed_dir.join("mirror-directory.q42.yaml");
    sign_yaml_federation_doc(
        &pins_path,
        "pins",
        "manifest-pins",
        QECP_CTX_MANIFEST_PINS,
        leaf_kp,
        signer_did,
        cert,
        root_anchor,
        now_unix,
    )?;
    sign_yaml_federation_doc(
        &mirror_path,
        "mirrors",
        "mirror-directory",
        QECP_CTX_MIRROR_DIRECTORY,
        leaf_kp,
        signer_did,
        cert,
        root_anchor,
        now_unix,
    )?;
    Ok(())
}

pub fn resign_runtime_identity_if_present(
    leaf_kp: &QecpSigningKeypair,
    signer_did: &str,
    cert: &QecpDelegationCert,
    root_anchor: &QecpRootTrustAnchor,
    now_unix: i64,
) -> Result<Option<String>, String> {
    let id_path = repo_root()
        .join("site")
        .join("pkg")
        .join("native-world")
        .join("runtime-identity.q42.yaml");
    if !id_path.is_file() {
        return Ok(None);
    }
    let raw = fs::read(&id_path).map_err(|e| format!("read {}: {e}", id_path.display()))?;
    let mut doc: Value = webizen_cartridge::parse_yaml_value(&raw)
        .map_err(|e| format!("parse {}: {e}", id_path.display()))?;
    if let Some(obj) = doc.as_object_mut() {
        obj.insert("key_custody_mode".to_string(), json!("root-delegated-qecp-cert"));
    }
    let mut unsigned = doc.clone();
    if let Some(obj) = unsigned.as_object_mut() {
        for key in ["qecp_signature", "qecp_delegation_cert", "@context", "@id", "@type"] {
            obj.remove(key);
        }
    }
    let preimage = canonical_json_bytes(&unsigned)?;
    let envelope = leaf_kp.sign_manifest_envelope(signer_did, QECP_CTX_RUNTIME_IDENTITY, &preimage)?;
    if IMMUTABLE_ROOT_TRUST_ANCHOR.is_provisioned() {
        verify_delegated_runtime_identity_envelope(&envelope, cert, &preimage, Some(now_unix))?;
    } else {
        cert.verify_delegated_envelope(
            root_anchor,
            &envelope,
            "runtime-identity",
            QECP_CTX_RUNTIME_IDENTITY,
            &preimage,
            Some(now_unix),
        )?;
    }
    if let Some(obj) = doc.as_object_mut() {
        obj.insert(
            "qecp_delegation_cert".to_string(),
            serde_json::to_value(cert).map_err(|e| format!("cert JSON: {e}"))?,
        );
        obj.insert(
            "qecp_signature".to_string(),
            serde_json::to_value(&envelope).map_err(|e| format!("sig JSON: {e}"))?,
        );
    }
    let rendered = format!("%YAML 1.2\n---\n{}\n", to_yaml(&doc, 0));
    fs::write(&id_path, rendered.as_bytes())
        .map_err(|e| format!("write {}: {e}", id_path.display()))?;
    let site_copy = repo_root()
        .join("_site")
        .join("pkg")
        .join("native-world")
        .join("runtime-identity.q42.yaml");
    if site_copy.parent().is_some_and(Path::is_dir) {
        fs::write(&site_copy, rendered.as_bytes())
            .map_err(|e| format!("write {}: {e}", site_copy.display()))?;
    }
    Ok(Some(id_path.display().to_string()))
}
