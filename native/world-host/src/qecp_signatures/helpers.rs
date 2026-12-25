//! Canonical JSON serialization, domain-separated digests, and hex codecs for QECP.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// Deterministically serialize a `serde_json::Value` with lexicographically sorted keys at all depths.
pub fn canonical_json_bytes(value: &Value) -> Result<Vec<u8>, String> {
    let sorted = sort_json_value(value);
    serde_json::to_vec(&sorted).map_err(|e| format!("Canonical JSON serialization failed: {e}"))
}

fn sort_json_value(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let sorted: BTreeMap<&String, Value> =
                map.iter().map(|(k, v)| (k, sort_json_value(v))).collect();
            let mut out = Map::with_capacity(sorted.len());
            for (k, v) in sorted {
                out.insert(k.clone(), v);
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(sort_json_value).collect()),
        other => other.clone(),
    }
}

pub(super) fn validate_context(ctx: &[u8]) -> Result<(), String> {
    if ctx.is_empty() || ctx.len() > 255 {
        return Err(format!(
            "FIPS 204 context length {} must be within 1..=255 bytes",
            ctx.len()
        ));
    }
    Ok(())
}

pub(super) fn build_domain_digest(ctx: &[u8], payload: &[u8]) -> [u8; 64] {
    let mut header_hasher = Sha256::new();
    header_hasher.update(b"QECP-DOMAIN-V1\0");
    header_hasher.update([ctx.len() as u8]);
    header_hasher.update(ctx);
    let ctx_digest: [u8; 32] = header_hasher.finalize().into();

    let mut body_hasher = Sha256::new();
    body_hasher.update(b"QECP-PAYLOAD-SHA256-V1\0");
    body_hasher.update(ctx_digest);
    body_hasher.update((payload.len() as u64).to_le_bytes());
    body_hasher.update(payload);
    let payload_digest: [u8; 32] = body_hasher.finalize().into();

    let mut out = [0u8; 64];
    out[..32].copy_from_slice(&ctx_digest);
    out[32..].copy_from_slice(&payload_digest);
    out
}

pub(super) fn build_ed25519_preimage(ctx: &[u8], digest_message: &[u8; 64]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(18 + ctx.len() + digest_message.len());
    buf.extend_from_slice(b"QECP-ED25519-V1\0");
    buf.push(ctx.len() as u8);
    buf.extend_from_slice(ctx);
    buf.extend_from_slice(digest_message);
    buf
}

pub fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn decode_hex(hex: &str) -> Result<Vec<u8>, String> {
    let trimmed = hex.trim();
    if trimmed.is_empty() {
        return Err("empty hex string".to_string());
    }
    if trimmed.len() % 2 != 0 {
        return Err(format!("odd hex length {}", trimmed.len()));
    }
    let mut out = Vec::with_capacity(trimmed.len() / 2);
    let bytes = trimmed.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let hi = hex_nibble(bytes[i]).ok_or_else(|| format!("invalid hex byte at index {i}"))?;
        let lo =
            hex_nibble(bytes[i + 1]).ok_or_else(|| format!("invalid hex byte at index {}", i + 1))?;
        out.push((hi << 4) | lo);
        i += 2;
    }
    Ok(out)
}

const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
