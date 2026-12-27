// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Strongly typed non-zero SHA-256 content-addressed digest (`ENF-07`).
#![allow(dead_code)]
use core::fmt::{self, Write as _};
use serde::{de, Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VerifiedSha256([u8; 32]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerifiedDigestError {
    Empty,
    InvalidHexLength(usize),
    InvalidHexByte(usize),
    AllZero,
}

impl fmt::Display for VerifiedDigestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("SHA-256 digest must not be empty"),
            Self::InvalidHexLength(n) => write!(f, "expected 64 hex chars, got {n}"),
            Self::InvalidHexByte(i) => write!(f, "invalid hex character at index {i}"),
            Self::AllZero => f.write_str("all-zero SHA-256 digest is forbidden"),
        }
    }
}
impl core::error::Error for VerifiedDigestError {}

fn decode_nibble(b: u8, idx: usize) -> Result<u8, VerifiedDigestError> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(VerifiedDigestError::InvalidHexByte(idx)),
    }
}

impl VerifiedSha256 {
    pub fn from_bytes(bytes: [u8; 32]) -> Result<Self, VerifiedDigestError> {
        (bytes != [0u8; 32]).then_some(Self(bytes)).ok_or(VerifiedDigestError::AllZero)
    }
    pub fn from_hex(hex: &str) -> Result<Self, VerifiedDigestError> {
        if hex.is_empty() { return Err(VerifiedDigestError::Empty); }
        let raw = hex.as_bytes();
        if raw.len() != 64 { return Err(VerifiedDigestError::InvalidHexLength(raw.len())); }
        let mut out = [0u8; 32];
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = (decode_nibble(raw[i * 2], i * 2)? << 4) | decode_nibble(raw[i * 2 + 1], i * 2 + 1)?;
        }
        Self::from_bytes(out)
    }
    pub fn compute(p: &[u8]) -> Self { Self::from_bytes(Sha256::digest(p).into()).expect("SHA-256 non-zero") }
    pub fn verify_bytes(&self, payload: &[u8]) -> bool { self.0 == <[u8; 32]>::from(Sha256::digest(payload)) }
    pub const fn as_bytes(&self) -> &[u8; 32] { &self.0 }
    pub fn to_hex(&self) -> String {
        let mut s = String::with_capacity(64);
        for b in self.0 { let _ = write!(&mut s, "{b:02x}"); }
        s
    }
}

impl fmt::Display for VerifiedSha256 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(&self.to_hex()) }
}
impl fmt::Debug for VerifiedSha256 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "VerifiedSha256({self})") }
}
impl Serialize for VerifiedSha256 {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> { s.serialize_str(&self.to_hex()) }
}
impl<'de> Deserialize<'de> for VerifiedSha256 {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Self::from_hex(&String::deserialize(d)?).map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_empty_malformed_and_all_zero_digests() {
        assert_eq!(VerifiedSha256::from_hex(""), Err(VerifiedDigestError::Empty));
        assert_eq!(VerifiedSha256::from_hex("abcd"), Err(VerifiedDigestError::InvalidHexLength(4)));
        assert_eq!(VerifiedSha256::from_hex(&"z".repeat(64)), Err(VerifiedDigestError::InvalidHexByte(0)));
        assert_eq!(VerifiedSha256::from_bytes([0u8; 32]), Err(VerifiedDigestError::AllZero));
        assert_eq!(VerifiedSha256::from_hex(&"0".repeat(64)), Err(VerifiedDigestError::AllZero));
        assert!(serde_json::from_str::<VerifiedSha256>("\"\"").is_err());
        assert!(serde_json::from_str::<VerifiedSha256>(&format!("\"{}\"", "0".repeat(64))).is_err());
    }
    #[test]
    fn computes_verifies_and_roundtrips_real_sha256() {
        let d = VerifiedSha256::compute(b"10d\0holographic-v2");
        assert!(d.verify_bytes(b"10d\0holographic-v2") && !d.verify_bytes(b"tampered"));
        assert_eq!(VerifiedSha256::from_hex(&d.to_hex().to_uppercase()), Ok(d));
        assert_eq!(serde_json::from_str::<VerifiedSha256>(&serde_json::to_string(&d).unwrap()).unwrap(), d);
    }
}
