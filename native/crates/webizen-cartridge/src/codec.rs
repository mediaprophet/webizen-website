//! Native `yaml-ld-q42/v2` and W3C CBOR-LD (`0xD9 0x05 0x01`) codecs for Webizen cartridges.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

use crate::manifest::{CartridgeIndex, CartridgeManifest};
use crate::verify::{
    contains_forbidden_vocabulary, detect_container_kind, validate_index, validate_manifest,
    ContainerKind, MAGIC_CBORLD,
};

/// Parse and validate a `yaml-ld-q42/v2` cartridge manifest string.
pub fn parse_manifest_yaml_ld(yaml_str: &str) -> Result<CartridgeManifest, String> {
    if contains_forbidden_vocabulary(yaml_str) {
        return Err("YAML-LD cartridge rejected: contains disallowed vocabulary term".into());
    }
    let manifest: CartridgeManifest = serde_yaml::from_str(yaml_str)
        .map_err(|e| format!("Failed to parse yaml-ld-q42 cartridge manifest: {e}"))?;
    validate_manifest(&manifest)?;
    Ok(manifest)
}

/// Encode a validated cartridge manifest as canonical `%YAML 1.2` `yaml-ld-q42/v2` text.
pub fn encode_manifest_yaml_ld(manifest: &CartridgeManifest) -> Result<String, String> {
    validate_manifest(manifest)?;
    let body = serde_yaml::to_string(manifest)
        .map_err(|e| format!("Failed to encode yaml-ld-q42 cartridge manifest: {e}"))?;
    let trimmed = body.trim_start();
    if trimmed.starts_with("%YAML") {
        Ok(body)
    } else if trimmed.starts_with("---") {
        Ok(format!("%YAML 1.2\n{body}"))
    } else {
        Ok(format!("%YAML 1.2\n---\n{body}"))
    }
}

/// Encode a validated cartridge manifest as deterministic W3C CBOR-LD (`0xD9 0x05 0x01`).
pub fn encode_manifest_cborld(manifest: &CartridgeManifest) -> Result<Vec<u8>, String> {
    validate_manifest(manifest)?;
    let mut out = Vec::with_capacity(512);
    out.extend_from_slice(MAGIC_CBORLD);
    ciborium::into_writer(manifest, &mut out)
        .map_err(|e| format!("Failed to encode CBOR-LD cartridge manifest: {e}"))?;
    Ok(out)
}

/// Decode and validate a W3C CBOR-LD (`0xD9 0x05 0x01` or `0xD9 0x05 0x00`) cartridge manifest.
pub fn parse_manifest_cborld(bytes: &[u8]) -> Result<CartridgeManifest, String> {
    if bytes.len() < 4 || bytes[0] != 0xD9 || bytes[1] != 0x05 || (bytes[2] != 0x01 && bytes[2] != 0x00) {
        return Err("Invalid W3C CBOR-LD header (expected 0xD9 0x05 0x01/0x00)".into());
    }
    let manifest: CartridgeManifest = ciborium::from_reader(&bytes[3..])
        .map_err(|e| format!("Failed to decode CBOR-LD cartridge manifest: {e}"))?;
    validate_manifest(&manifest)?;
    Ok(manifest)
}

/// Auto-detect and parse a cartridge manifest from CBOR-LD, `yaml-ld-q42/v2`, or legacy JSON.
pub fn parse_manifest_bytes(bytes: &[u8]) -> Result<CartridgeManifest, String> {
    match detect_container_kind(bytes)? {
        ContainerKind::CborLd => parse_manifest_cborld(bytes),
        ContainerKind::YamlLdQ42 => {
            let text = core::str::from_utf8(bytes)
                .map_err(|_| "Non-UTF-8 yaml-ld-q42 cartridge payload".to_string())?;
            parse_manifest_yaml_ld(text)
        }
        ContainerKind::CartridgeManifestJson => {
            let text = core::str::from_utf8(bytes)
                .map_err(|_| "Non-UTF-8 legacy JSON cartridge payload".to_string())?;
            let manifest: CartridgeManifest = serde_json::from_str(text)
                .map_err(|e| format!("Failed to parse legacy JSON cartridge manifest: {e}"))?;
            validate_manifest(&manifest)?;
            Ok(manifest)
        }
        other => Err(format!(
            "Container kind '{}' is not a cartridge manifest",
            other.as_str()
        )),
    }
}

/// Auto-detect and parse a cartridge index from CBOR-LD, `yaml-ld-q42/v2`, or legacy JSON.
pub fn parse_index_bytes(bytes: &[u8]) -> Result<CartridgeIndex, String> {
    if bytes.len() >= 4 && bytes[0] == 0xD9 && bytes[1] == 0x05 && (bytes[2] == 0x01 || bytes[2] == 0x00) {
        let index: CartridgeIndex = ciborium::from_reader(&bytes[3..])
            .map_err(|e| format!("Failed to decode CBOR-LD cartridge index: {e}"))?;
        validate_index(&index)?;
        return Ok(index);
    }
    let text = core::str::from_utf8(bytes)
        .map_err(|_| "Non-UTF-8 cartridge index payload".to_string())?;
    let trimmed = text.trim_start();
    if contains_forbidden_vocabulary(trimmed) {
        return Err("Cartridge index rejected: contains disallowed vocabulary term".into());
    }
    let index: CartridgeIndex = if trimmed.starts_with('{') {
        serde_json::from_str(trimmed)
            .map_err(|e| format!("Failed to parse legacy JSON cartridge index: {e}"))?
    } else {
        serde_yaml::from_str(trimmed)
            .map_err(|e| format!("Failed to parse yaml-ld-q42 cartridge index: {e}"))?
    };
    validate_index(&index)?;
    Ok(index)
}

/// Deserialize a typed value from UTF-8 `yaml-ld-q42` (or YAML 1.2) bytes.
pub fn parse_yaml_value<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    let text = core::str::from_utf8(bytes)
        .map_err(|_| "Non-UTF-8 yaml-ld-q42 payload".to_string())?;
    serde_yaml::from_str(text)
        .map_err(|e| format!("Failed to parse yaml-ld-q42 payload: {e}"))
}

/// Serialize a typed value as canonical `%YAML 1.2` `yaml-ld-q42` text.
pub fn encode_yaml_value<T: serde::Serialize>(value: &T) -> Result<String, String> {
    let body = serde_yaml::to_string(value)
        .map_err(|e| format!("Failed to encode yaml-ld-q42 payload: {e}"))?;
    let trimmed = body.trim_start();
    if trimmed.starts_with("%YAML") {
        Ok(body)
    } else if trimmed.starts_with("---") {
        Ok(format!("%YAML 1.2\n{body}"))
    } else {
        Ok(format!("%YAML 1.2\n---\n{body}"))
    }
}
