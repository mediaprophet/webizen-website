// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Typed errors emitted by [`crate::ConstructRuntimeCore`] and its sub-engines.

use core::fmt;

/// Typed fail-closed error surface for platform-free Construct runtime operations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoreError {
    InvalidDigest { label: String, detail: String },
    DigestMismatch { label: String, expected: String, actual: String },
    Cartridge(String),
    Q42Admission(String),
    HmcHeaderInvalid(String),
    HmcTocInvalid(String),
    HmcEntryMissing { hmc_id: String, entry_key: String },
    HmcEntryDigestMismatch { hmc_id: String, entry_key: String },
    HmcBudgetExceeded { hmc_id: String, actual: usize, max: usize },
    HoloMissingSection,
    HoloAmbiguousSection,
    HoloRaymarchBudgetExceeded { requested: u32, max: u32 },
    HoloInvalidBounds,
    HoloContainer(String),
    HoloPayload(String),
    VibeCompile(String),
    Vbc1Decode(String),
    VibeExec(String),
    VibeNotFound(String),
    SimInvalidDelta(String),
    Civics(String),
    Journal(String),
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDigest { label, detail } => write!(f, "invalid SHA-256 for {label}: {detail}"),
            Self::DigestMismatch { label, expected, actual } => {
                write!(f, "SHA-256 mismatch for {label}: expected {expected}, got {actual}")
            }
            Self::Cartridge(msg) => write!(f, "cartridge error: {msg}"),
            Self::Q42Admission(msg) => write!(f, "q42 admission error: {msg}"),
            Self::HmcHeaderInvalid(msg) => write!(f, "hmc header invalid: {msg}"),
            Self::HmcTocInvalid(msg) => write!(f, "hmc TOC invalid: {msg}"),
            Self::HmcEntryMissing { hmc_id, entry_key } => {
                write!(f, "hmc '{hmc_id}' missing entry '{entry_key}'")
            }
            Self::HmcEntryDigestMismatch { hmc_id, entry_key } => {
                write!(f, "hmc '{hmc_id}' entry '{entry_key}' SHA-256 mismatch")
            }
            Self::HmcBudgetExceeded { hmc_id, actual, max } => {
                write!(f, "hmc '{hmc_id}' entry bytes {actual} exceed budget {max}")
            }
            Self::HoloMissingSection => f.write_str("missing HOLO (0x0306) section in .10d container"),
            Self::HoloAmbiguousSection => f.write_str("multiple HOLO (0x0306) sections in .10d container"),
            Self::HoloRaymarchBudgetExceeded { requested, max } => {
                write!(f, "raymarch steps {requested} exceed HOLO cap {max}")
            }
            Self::HoloInvalidBounds => f.write_str("HOLO proxy AABB bounds must be finite and ordered"),
            Self::HoloContainer(msg) => write!(f, "10d container error: {msg}"),
            Self::HoloPayload(msg) => write!(f, "HOLO payload error: {msg}"),
            Self::VibeCompile(msg) => write!(f, "vibe compile error: {msg}"),
            Self::Vbc1Decode(msg) => write!(f, "VBC1 decode error: {msg}"),
            Self::VibeExec(msg) => write!(f, "vibe execution error: {msg}"),
            Self::VibeNotFound(key) => write!(f, "vibe controller '{key}' not mounted"),
            Self::SimInvalidDelta(msg) => write!(f, "invalid simulation delta: {msg}"),
            Self::Civics(msg) => write!(f, "civics sim hook error: {msg}"),
            Self::Journal(msg) => write!(f, "q42j journal hook error: {msg}"),
        }
    }
}

impl std::error::Error for CoreError {}
