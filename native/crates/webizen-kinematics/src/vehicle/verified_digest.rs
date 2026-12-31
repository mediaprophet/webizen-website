// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Typed non-zero 64-hex SHA-256 digest and verified asset reference for vehicle descriptors.

use core::fmt;
use serde::{de, Deserialize, Deserializer, Serialize, Serializer};

/// Strongly typed, validated, non-zero 64-character lowercase hexadecimal SHA-256 digest.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct VerifiedSha256(String);

impl VerifiedSha256 {
    /// Parses and validates a 64-hex non-zero SHA-256 string (fail-closed).
    pub fn parse(raw: &str) -> Result<Self, String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err("asset_sha256 must not be empty".to_string());
        }
        if trimmed.len() != 64 {
            return Err(format!(
                "asset_sha256 must be 64 hex chars, got {}",
                trimmed.len()
            ));
        }
        if !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("asset_sha256 contains non-hex characters".to_string());
        }
        if trimmed.bytes().all(|b| b == b'0') {
            return Err("all-zero asset_sha256 is forbidden".to_string());
        }
        Ok(Self(trimmed.to_ascii_lowercase()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for VerifiedSha256 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Serialize for VerifiedSha256 {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for VerifiedSha256 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Self::parse(&s).map_err(de::Error::custom)
    }
}

/// Paired `.10d` asset URL and mandatory non-zero SHA-256 digest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerifiedAssetRef {
    pub url: String,
    pub sha256: VerifiedSha256,
}

impl VerifiedAssetRef {
    pub fn new(url: impl Into<String>, sha256_hex: &str) -> Result<Self, String> {
        let url = url.into();
        if url.trim().is_empty() {
            return Err("asset url must not be empty".to_string());
        }
        let sha256 = VerifiedSha256::parse(sha256_hex)?;
        Ok(Self { url, sha256 })
    }
}
