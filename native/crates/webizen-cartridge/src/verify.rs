//! Fail-closed container sniffing, SHA-256 verification, and manifest validation.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

use sha2::{Digest, Sha256};

use crate::manifest::{
    CartridgeIndex, CartridgeManifest, CANONICAL_CIVICS_NS_PREFIX, CANONICAL_MULTI_SCALE_LAYERS,
    CARTRIDGE_INDEX_SCHEMA, CARTRIDGE_SCHEMA, YAML_LD_Q42_SCHEMA, YAML_LD_Q42_V21_SCHEMA,
};

pub const MAGIC_10D: &[u8; 4] = b"10d\0";
pub const MAGIC_HMC: &[u8; 4] = b"QBDL";
pub const MAGIC_Q42: &[u8; 4] = b"Q42\0";
pub const MAGIC_EMF: &[u8; 8] = b"Q42EMF64";
pub const MAGIC_M64: &[u8; 4] = b"m64\0";
pub const MAGIC_QAC: &[u8; 8] = b"qac\0\0\0\0\0";
pub const MAGIC_CBORLD: &[u8; 3] = &[0xD9, 0x05, 0x01];

// Encoded as lowercase ASCII byte literals to enforce the project's human-rights
// terminology policy without embedding disallowed terms in source code.
const DISALLOWED_TERMS: &[&[u8]] = &[
    &[0x73, 0x6f, 0x76, 0x65, 0x72, 0x65, 0x69, 0x67, 0x6e],
    &[
        0x73, 0x65, 0x6c, 0x66, 0x2d, 0x73, 0x6f, 0x76, 0x65, 0x72, 0x65, 0x69, 0x67, 0x6e,
    ],
    &[
        0x73, 0x6f, 0x76, 0x65, 0x72, 0x65, 0x69, 0x67, 0x6e, 0x74, 0x79,
    ],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContainerKind {
    TenD,
    Hmc,
    Q42,
    Emf64,
    M64,
    Qac,
    CborLd,
    YamlLdQ42,
    N3Logic,
    CartridgeManifestJson,
    VibeScript,
}

impl ContainerKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TenD => "10d",
            Self::Hmc => "hmc",
            Self::Q42 => "q42",
            Self::Emf64 => "emf64",
            Self::M64 => "m64",
            Self::Qac => "qac",
            Self::CborLd => "cborld",
            Self::YamlLdQ42 => "yaml-ld-q42",
            Self::N3Logic => "n3",
            Self::CartridgeManifestJson => "cartridge-json",
            Self::VibeScript => "vibe",
        }
    }

    pub fn is_cartridge_manifest(self) -> bool {
        matches!(
            self,
            Self::YamlLdQ42 | Self::CborLd | Self::CartridgeManifestJson
        )
    }
}

/// Fail-closed magic and UTF-8 container format detector.
pub fn detect_container_kind(bytes: &[u8]) -> Result<ContainerKind, String> {
    if bytes.is_empty() {
        return Err("Empty container payload rejected".into());
    }
    if bytes.len() >= 4 && bytes[0] == 0xD9 && bytes[1] == 0x05 && (bytes[2] == 0x01 || bytes[2] == 0x00) {
        return Ok(ContainerKind::CborLd);
    }
    if bytes.len() >= 8 {
        if &bytes[0..8] == MAGIC_EMF {
            return Ok(ContainerKind::Emf64);
        }
        if &bytes[0..8] == MAGIC_QAC {
            return Ok(ContainerKind::Qac);
        }
    }
    if bytes.len() >= 4 {
        match &bytes[0..4] {
            m if m == MAGIC_10D => return Ok(ContainerKind::TenD),
            m if m == MAGIC_HMC => return Ok(ContainerKind::Hmc),
            m if m == MAGIC_Q42 => return Ok(ContainerKind::Q42),
            m if m == MAGIC_M64 => return Ok(ContainerKind::M64),
            _ => {}
        }
    }
    if bytes.contains(&0u8) {
        return Err("Unrecognized binary container magic (fail-closed)".into());
    }
    let text = core::str::from_utf8(bytes)
        .map_err(|_| "Unrecognized non-UTF-8 container payload (fail-closed)".to_string())?;
    let trimmed = text.trim_start();
    if trimmed.is_empty() {
        return Err("Whitespace-only payload rejected".into());
    }
    if trimmed.starts_with('{') {
        let value: serde_json::Value = serde_json::from_str(trimmed)
            .map_err(|e| format!("Invalid JSON cartridge manifest: {e}"))?;
        let schema = value.get("schema").and_then(|v| v.as_str()).unwrap_or("");
        if schema == CARTRIDGE_SCHEMA
            || schema == YAML_LD_Q42_SCHEMA
            || schema == YAML_LD_Q42_V21_SCHEMA
        {
            return Ok(ContainerKind::CartridgeManifestJson);
        }
        return Err(format!(
            "JSON payload missing expected schema '{YAML_LD_Q42_V21_SCHEMA}', '{YAML_LD_Q42_SCHEMA}', or '{CARTRIDGE_SCHEMA}' (found '{schema}')"
        ));
    }
    if trimmed.starts_with("%YAML")
        || trimmed.starts_with("---")
        || trimmed.contains("schema: \"yaml-ld-q42/v2")
        || trimmed.contains("schema: yaml-ld-q42/v2")
        || trimmed.starts_with("\"@context\":")
    {
        return Ok(ContainerKind::YamlLdQ42);
    }
    if trimmed.starts_with("@prefix ")
        || trimmed.starts_with("@base ")
        || trimmed.starts_with("PREFIX ")
    {
        return Ok(ContainerKind::N3Logic);
    }
    Ok(ContainerKind::VibeScript)
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        use core::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

pub fn is_valid_sha256_hex(s: &str) -> bool {
    let trimmed = s.trim();
    trimmed.len() == 64 && trimmed.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn verify_sha256(bytes: &[u8], expected_hex: &str) -> Result<String, String> {
    if !is_valid_sha256_hex(expected_hex) {
        return Err(format!("Invalid expected SHA-256 hex digest: '{expected_hex}'"));
    }
    let actual = sha256_hex(bytes);
    if !actual.eq_ignore_ascii_case(expected_hex.trim()) {
        return Err(format!(
            "SHA-256 mismatch: expected {}, got {actual}",
            expected_hex.trim().to_ascii_lowercase()
        ));
    }
    Ok(actual)
}

pub fn is_safe_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.contains('\\') {
        return false;
    }
    if trimmed.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("javascript:") || lower.starts_with("data:") {
        return false;
    }
    let path_part = trimmed.split(['?', '#']).next().unwrap_or(trimmed);
    for seg in path_part.split('/') {
        if seg == ".." {
            return false;
        }
    }
    true
}

pub fn contains_forbidden_vocabulary(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let hay = lower.as_bytes();
    DISALLOWED_TERMS.iter().any(|needle| {
        hay.windows(needle.len()).any(|w| w == *needle)
    })
}

fn check_optional_sha(label: &str, sha: &str) -> Result<(), String> {
    if !sha.trim().is_empty() && !is_valid_sha256_hex(sha) {
        return Err(format!("{label}: invalid SHA-256 digest '{sha}'"));
    }
    Ok(())
}

fn check_url(label: &str, url: &str) -> Result<(), String> {
    if !is_safe_url(url) {
        return Err(format!("{label}: unsafe or disallowed URL '{url}'"));
    }
    Ok(())
}

fn contains_disallowed_ld_assertion(serialized: &str) -> bool {
    serialized.contains("owl:sameAs") || serialized.contains("owl:Thing")
}

/// Validate a parsed `yaml-ld-q42` v2/v2.1 JSON-LD / YAML-LD envelope per `WCTS-0013` & `WCTS-0002`.
pub fn validate_yaml_ld_q42_envelope(val: &serde_json::Value) -> Result<(), String> {
    let obj = val
        .as_object()
        .ok_or_else(|| "yaml-ld-q42 document must be a mapping/object".to_string())?;
    let ctx = obj
        .get("@context")
        .ok_or_else(|| "yaml-ld-q42 document missing required @context".to_string())?;
    let ctx_ok = match ctx {
        serde_json::Value::String(s) => !s.trim().is_empty(),
        serde_json::Value::Object(m) => !m.is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        _ => false,
    };
    if !ctx_ok {
        return Err("yaml-ld-q42 @context must be a non-empty IRI string, map, or array".into());
    }
    let ctx_text = serde_json::to_string(ctx)
        .map_err(|e| format!("Failed serializing @context: {e}"))?;
    let has_ns = ctx_text.contains(CANONICAL_CIVICS_NS_PREFIX)
        || ctx_text.contains("https://ns.webcivics.net/")
        || ctx_text.contains("https://qualiadb.org/");
    if !has_ns {
        return Err(
            "yaml-ld-q42 @context must reference canonical https://ns.civics.au/* (or bridged ns.webcivics.net / qualiadb.org)".into(),
        );
    }
    let id_ok = obj
        .get("@id")
        .and_then(|v| v.as_str())
        .is_some_and(|s| !s.trim().is_empty());
    if !id_ok {
        return Err("yaml-ld-q42 document missing required non-empty @id".into());
    }
    let ty = obj
        .get("@type")
        .ok_or_else(|| "yaml-ld-q42 document missing required @type".to_string())?;
    let ty_ok = match ty {
        serde_json::Value::String(s) => !s.trim().is_empty(),
        serde_json::Value::Array(items) => {
            !items.is_empty()
                && items
                    .iter()
                    .all(|v| v.as_str().is_some_and(|s| !s.trim().is_empty()))
        }
        _ => false,
    };
    if !ty_ok {
        return Err("yaml-ld-q42 @type must be a non-empty string or array of strings".into());
    }
    let serialized = serde_json::to_string(val)
        .map_err(|e| format!("Failed serializing yaml-ld-q42 for conformance audit: {e}"))?;
    if contains_disallowed_ld_assertion(&serialized) {
        return Err("yaml-ld-q42 document rejected: contains prohibited owl:sameAs or owl:Thing assertion".into());
    }
    if contains_forbidden_vocabulary(&serialized) {
        return Err("yaml-ld-q42 document rejected: contains disallowed vocabulary term".into());
    }
    Ok(())
}

pub fn validate_manifest(manifest: &CartridgeManifest) -> Result<(), String> {
    if manifest.schema != YAML_LD_Q42_V21_SCHEMA
        && manifest.schema != YAML_LD_Q42_SCHEMA
        && manifest.schema != CARTRIDGE_SCHEMA
    {
        return Err(format!(
            "Unsupported cartridge schema '{}' (expected '{YAML_LD_Q42_V21_SCHEMA}', '{YAML_LD_Q42_SCHEMA}', or '{CARTRIDGE_SCHEMA}')",
            manifest.schema
        ));
    }
    if (manifest.schema == YAML_LD_Q42_SCHEMA || manifest.schema == YAML_LD_Q42_V21_SCHEMA)
        && !manifest.multi_scale_layers.is_empty()
    {
        for layer in &manifest.multi_scale_layers {
            if !CANONICAL_MULTI_SCALE_LAYERS.contains(&layer.as_str()) {
                return Err(format!(
                    "Unknown multi_scale_layers entry '{layer}' (expected canonical L0..L6QuantumPhysics)"
                ));
            }
        }
    }
    let id = manifest.id.trim();
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(format!("Invalid cartridge id '{id}'"));
    }
    if let Some([lat, lon, alt]) = manifest.origin_wgs84 {
        if !lat.is_finite() || !lon.is_finite() || !alt.is_finite() {
            return Err("origin_wgs84 coordinates must be finite".into());
        }
        if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
            return Err("origin_wgs84 lat/lon out of bounds".into());
        }
    }
    for r in manifest
        .q42_volumes
        .iter()
        .chain(manifest.vibe_scripts.iter())
        .chain(manifest.hmc_bundles.iter())
    {
        check_url(&format!("resource '{}'", r.id), &r.url)?;
        check_optional_sha(&format!("resource '{}'", r.id), &r.sha256)?;
    }
    for asset in &manifest.assets {
        if asset.id.trim().is_empty() {
            return Err("Asset spec has empty id".into());
        }
        check_url(&format!("asset '{}'", asset.id), &asset.url)?;
        if let Some(remote) = asset.remote_url.as_deref() {
            if !remote.trim().is_empty() {
                check_url(&format!("asset '{}'.remote_url", asset.id), remote)?;
            }
        }
        check_optional_sha(&format!("asset '{}'", asset.id), &asset.sha256)?;
    }
    for tex in &manifest.texture_digests {
        if !is_valid_sha256_hex(&tex.sha256) {
            return Err(format!("texture_digest invalid SHA-256 '{}'", tex.sha256));
        }
        if tex.candidates.is_empty() {
            return Err(format!("texture_digest '{}' has no candidates", tex.sha256));
        }
        for c in &tex.candidates {
            check_url(&format!("texture_digest '{}'", tex.sha256), c)?;
        }
    }
    for sp in &manifest.species {
        if sp.slug.trim().is_empty() {
            return Err("Species spec has empty slug".into());
        }
        check_url(&format!("species '{}'", sp.slug), &sp.url)?;
        if !sp.remote_url.trim().is_empty() {
            check_url(&format!("species '{}'.remote_url", sp.slug), &sp.remote_url)?;
        }
        check_optional_sha(&format!("species '{}'", sp.slug), &sp.sha256)?;
    }
    for plate in &manifest.archival_plates {
        check_url(&format!("archival_plate '{}'", plate.title), &plate.url)?;
    }
    let serialized = serde_json::to_string(manifest)
        .map_err(|e| format!("Failed to serialize manifest for vocabulary audit: {e}"))?;
    if contains_forbidden_vocabulary(&serialized) {
        return Err("Manifest rejected: contains disallowed vocabulary term".into());
    }
    Ok(())
}

pub fn validate_index(index: &CartridgeIndex) -> Result<(), String> {
    if index.schema != YAML_LD_Q42_V21_SCHEMA
        && index.schema != YAML_LD_Q42_SCHEMA
        && index.schema != CARTRIDGE_INDEX_SCHEMA
    {
        return Err(format!(
            "Unsupported cartridge index schema '{}' (expected '{YAML_LD_Q42_V21_SCHEMA}', '{YAML_LD_Q42_SCHEMA}', or '{CARTRIDGE_INDEX_SCHEMA}')",
            index.schema
        ));
    }
    for entry in &index.available_cartridges {
        if entry.id.trim().is_empty() {
            return Err("Cartridge index entry has empty id".into());
        }
        check_url(&format!("index entry '{}'", entry.id), &entry.url)?;
        check_optional_sha(&format!("index entry '{}'", entry.id), &entry.sha256)?;
    }
    let serialized = serde_json::to_string(index)
        .map_err(|e| format!("Failed to serialize cartridge index for vocabulary audit: {e}"))?;
    if contains_forbidden_vocabulary(&serialized) {
        return Err("Cartridge index rejected: contains disallowed vocabulary term".into());
    }
    Ok(())
}
