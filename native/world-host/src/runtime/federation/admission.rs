// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Fail-closed QECP root-delegated admission for signed `manifest-pins.q42.yaml` and
//! `mirror-directory.q42.yaml` federation documents (zero baked leaf keys or static pin tables).

use super::mirror_directory::{
    MirrorDirectoryPayload, SignedMirrorDirectory, QECP_CTX_MIRROR_DIRECTORY,
};
use crate::qecp_signatures::{
    canonical_json_bytes, QecpDelegationCert, QecpManifestEnvelope, QecpRootTrustAnchor,
    IMMUTABLE_ROOT_TRUST_ANCHOR, QECP_SCOPE_MANIFEST_PINS, QECP_SCOPE_MIRROR_DIRECTORY,
};
use crate::runtime::verified_digest::VerifiedSha256;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// FIPS 204 domain separation context for signed manifest pin catalogs.
pub const QECP_CTX_MANIFEST_PINS: &[u8] = b"webizen-qecp-v1:manifest-pins";

/// Canonical schema identifier for `manifest-pins.q42.yaml`.
pub const MANIFEST_PINS_SCHEMA: &str = "webizen.manifest-pins/v1";

/// Single verified asset digest pin inside `manifest-pins.q42.yaml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestPinEntry {
    pub asset_id: String,
    pub canonical_url: String,
    pub sha256: VerifiedSha256,
}

/// Unsigned payload body of `manifest-pins.q42.yaml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestPinsPayload {
    pub schema: String,
    pub pins_id: String,
    pub issued_at_unix: i64,
    pub catalog_q42_sha256: VerifiedSha256,
    pub pin_count: usize,
    pub pins: Vec<ManifestPinEntry>,
}

/// Signed `manifest-pins.q42.yaml` envelope carrying a two-tier delegation certificate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedManifestPinsDocument {
    pub payload: ManifestPinsPayload,
    pub qecp_delegation_cert: QecpDelegationCert,
    pub qecp_signature: QecpManifestEnvelope,
}

fn parse_signed_yaml_parts(
    yaml_bytes: &[u8],
    label: &str,
) -> Result<(Value, QecpDelegationCert, QecpManifestEnvelope), String> {
    let doc: Value = webizen_cartridge::parse_yaml_value(yaml_bytes)
        .map_err(|e| format!("Failed parsing {label} YAML-LD: {e}"))?;
    let payload_val = doc
        .get("payload")
        .filter(|v| v.is_object())
        .cloned()
        .ok_or_else(|| format!("{label} missing required payload object (fail-closed)"))?;
    let cert_val = doc
        .get("qecp_delegation_cert")
        .filter(|v| !v.is_null())
        .cloned()
        .ok_or_else(|| format!("{label} missing qecp_delegation_cert (fail-closed)"))?;
    let sig_val = doc
        .get("qecp_signature")
        .filter(|v| !v.is_null())
        .cloned()
        .ok_or_else(|| format!("{label} missing qecp_signature (fail-closed)"))?;
    let cert: QecpDelegationCert = serde_json::from_value(cert_val)
        .map_err(|e| format!("Invalid {label} qecp_delegation_cert: {e}"))?;
    let sig: QecpManifestEnvelope = serde_json::from_value(sig_val)
        .map_err(|e| format!("Invalid {label} qecp_signature: {e}"))?;
    Ok((payload_val, cert, sig))
}

/// Verify a QECP root-delegated `manifest-pins.q42.yaml` document against `root` and
/// atomically register all verified `(asset_id, canonical_url) -> VerifiedSha256` pins.
pub fn admit_signed_manifest_pins_bytes(
    yaml_bytes: &[u8],
    root: &QecpRootTrustAnchor,
    now_unix: Option<i64>,
) -> Result<usize, String> {
    let (payload_val, cert, sig) = parse_signed_yaml_parts(yaml_bytes, "manifest-pins.q42.yaml")?;
    let payload: ManifestPinsPayload = serde_json::from_value(payload_val)
        .map_err(|e| format!("Invalid manifest-pins payload: {e}"))?;
    if payload.schema != MANIFEST_PINS_SCHEMA {
        return Err(format!(
            "Unsupported manifest-pins schema '{}'",
            payload.schema
        ));
    }
    if payload.pins_id.trim().is_empty() || payload.pins.is_empty() {
        return Err("manifest-pins payload must contain non-empty pins_id and pins".to_string());
    }
    if payload.pin_count != payload.pins.len() {
        return Err(format!(
            "manifest-pins pin_count ({}) does not match pins.len() ({})",
            payload.pin_count,
            payload.pins.len()
        ));
    }
    let pins_json = serde_json::to_value(&payload.pins)
        .map_err(|e| format!("Failed serializing manifest pins array: {e}"))?;
    let pins_canonical = canonical_json_bytes(&pins_json)?;
    if !payload.catalog_q42_sha256.verify_bytes(&pins_canonical) {
        return Err("manifest-pins catalog_q42_sha256 mismatch (fail-closed)".to_string());
    }

    let payload_json = serde_json::to_value(&payload)
        .map_err(|e| format!("Failed serializing manifest-pins payload: {e}"))?;
    let preimage = canonical_json_bytes(&payload_json)?;
    cert.verify_delegated_envelope(
        root,
        &sig,
        QECP_SCOPE_MANIFEST_PINS,
        QECP_CTX_MANIFEST_PINS,
        &preimage,
        now_unix,
    )?;

    for entry in &payload.pins {
        if entry.asset_id.trim().is_empty() || entry.canonical_url.trim().is_empty() {
            return Err("manifest-pins entry has empty asset_id or canonical_url".to_string());
        }
    }
    for entry in &payload.pins {
        super::register_runtime_manifest_digest(&entry.asset_id, entry.sha256);
        super::register_runtime_manifest_digest(&entry.canonical_url, entry.sha256);
    }
    Ok(payload.pins.len())
}

/// Admit `manifest-pins.q42.yaml` verified against [`IMMUTABLE_ROOT_TRUST_ANCHOR`].
pub fn admit_signed_manifest_pins(
    yaml_bytes: &[u8],
    now_unix: Option<i64>,
) -> Result<usize, String> {
    admit_signed_manifest_pins_bytes(yaml_bytes, &IMMUTABLE_ROOT_TRUST_ANCHOR, now_unix)
}

/// Verify a QECP root-delegated `mirror-directory.q42.yaml` document against `root` and
/// install it as the active process-local [`SignedMirrorDirectory`].
pub fn admit_signed_directory_bytes(
    yaml_bytes: &[u8],
    root: &QecpRootTrustAnchor,
    now_unix: Option<i64>,
) -> Result<SignedMirrorDirectory, String> {
    let (payload_val, cert, sig) =
        parse_signed_yaml_parts(yaml_bytes, "mirror-directory.q42.yaml")?;
    let payload: MirrorDirectoryPayload = serde_json::from_value(payload_val)
        .map_err(|e| format!("Invalid mirror-directory payload: {e}"))?;
    let mirrors_json = serde_json::to_value(&payload.mirrors)
        .map_err(|e| format!("Failed serializing mirror-directory mirrors array: {e}"))?;
    let mirrors_canonical = canonical_json_bytes(&mirrors_json)?;
    if !payload.catalog_q42_sha256.verify_bytes(&mirrors_canonical) {
        return Err("mirror-directory catalog_q42_sha256 mismatch (fail-closed)".to_string());
    }
    let payload_json = serde_json::to_value(&payload)
        .map_err(|e| format!("Failed serializing mirror-directory payload: {e}"))?;
    let preimage = canonical_json_bytes(&payload_json)?;
    cert.verify_delegated_envelope(
        root,
        &sig,
        QECP_SCOPE_MIRROR_DIRECTORY,
        QECP_CTX_MIRROR_DIRECTORY,
        &preimage,
        now_unix,
    )?;
    let dir = SignedMirrorDirectory {
        payload,
        qecp_signature: sig,
    };
    super::install_signed_mirror_directory(dir.clone())?;
    Ok(dir)
}

/// Admit `mirror-directory.q42.yaml` verified against [`IMMUTABLE_ROOT_TRUST_ANCHOR`].
pub fn admit_signed_directory(
    yaml_bytes: &[u8],
    now_unix: Option<i64>,
) -> Result<SignedMirrorDirectory, String> {
    admit_signed_directory_bytes(yaml_bytes, &IMMUTABLE_ROOT_TRUST_ANCHOR, now_unix)
}
