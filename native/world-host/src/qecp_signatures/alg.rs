//! QECP signature algorithm suite descriptors and manifest envelope types.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

/// FIPS 204 domain separation context for `webizen.world-pack/v1` manifests.
pub const QECP_CTX_WORLD_PACK: &[u8] = b"webizen-qecp-v1:world-pack";

/// FIPS 204 domain separation context for `webizen.world-contribution/v1` fragments.
pub const QECP_CTX_WORLD_CONTRIBUTION: &[u8] = b"webizen-qecp-v1:world-contribution";

/// FIPS 204 domain separation context for binary container payload admission.
pub const QECP_CTX_ASSET_ADMISSION: &[u8] = b"webizen-qecp-v1:asset-admission";

/// FIPS 204 domain separation context for runtime build identity verification.
pub const QECP_CTX_RUNTIME_IDENTITY: &[u8] = b"webizen-qecp-v1:runtime-identity";

pub const ED25519_PK_LEN: usize = 32;
pub const ED25519_SIG_LEN: usize = 64;
pub const ML_DSA_65_PK_LEN: usize = 1952;
pub const ML_DSA_65_SIG_LEN: usize = 3309;
pub const ML_DSA_87_PK_LEN: usize = 2592;
pub const ML_DSA_87_SIG_LEN: usize = 4627;

/// Supported QECP hybrid post-quantum signature suites.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum QecpSignatureAlg {
    #[serde(rename = "ed25519+ml-dsa-87", alias = "qecp-ed25519-mldsa87")]
    Ed25519MlDsa87,
    #[serde(rename = "ed25519+ml-dsa-65", alias = "qecp-ed25519-mldsa65")]
    Ed25519MlDsa65,
}

impl QecpSignatureAlg {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Ed25519MlDsa87 => "ed25519+ml-dsa-87",
            Self::Ed25519MlDsa65 => "ed25519+ml-dsa-65",
        }
    }

    /// Parse a QECP algorithm identifier, rejecting classical-only `"ed25519"` and unknown suites.
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim() {
            "ed25519+ml-dsa-87" | "qecp-ed25519-mldsa87" => Ok(Self::Ed25519MlDsa87),
            "ed25519+ml-dsa-65" | "qecp-ed25519-mldsa65" => Ok(Self::Ed25519MlDsa65),
            "ed25519" => Err(
                "Refused classical-only signature_alg 'ed25519': QECP hybrid 'ed25519+ml-dsa-87' or 'ed25519+ml-dsa-65' is required"
                    .to_string(),
            ),
            other => Err(format!(
                "Unsupported QECP signature_alg '{other}': expected 'ed25519+ml-dsa-87' or 'ed25519+ml-dsa-65'"
            )),
        }
    }

    pub const fn ml_dsa_pk_len(&self) -> usize {
        match self {
            Self::Ed25519MlDsa87 => ML_DSA_87_PK_LEN,
            Self::Ed25519MlDsa65 => ML_DSA_65_PK_LEN,
        }
    }

    pub const fn ml_dsa_sig_len(&self) -> usize {
        match self {
            Self::Ed25519MlDsa87 => ML_DSA_87_SIG_LEN,
            Self::Ed25519MlDsa65 => ML_DSA_65_SIG_LEN,
        }
    }

    pub const fn combined_pk_len(&self) -> usize {
        ED25519_PK_LEN + self.ml_dsa_pk_len()
    }

    pub const fn combined_sig_len(&self) -> usize {
        ED25519_SIG_LEN + self.ml_dsa_sig_len()
    }
}

/// Detached QECP hybrid manifest signature envelope embedded in `WorldPack` or runtime manifests.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QecpManifestEnvelope {
    pub signer_identifier: String,
    pub signature_alg: String,
    pub public_key_hex: String,
    pub signature_hex: String,
}
