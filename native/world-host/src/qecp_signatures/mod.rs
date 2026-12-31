// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! QECP Hybrid Post-Quantum Signature Signing & Strict Dual Verification
//! (`ed25519+ml-dsa-87` and `ed25519+ml-dsa-65`).
//!
//! Enforces strict post-quantum hybrid verification across Webizen World Packs,
//! Social-Graph World Contributions, and dynamic container admission:
//! - **Classical branch**: `Ed25519` (`ed25519-dalek` strict non-malleable `verify_strict`).
//! - **Lattice branch**: FIPS 204 `ML-DSA-87` or `ML-DSA-65` (`ml-dsa` with domain context).
//! - **Fail-closed AND gate**: Both signatures must verify independently over the canonical
//!   domain-separated SHA-256 preimage; classical-only `"ed25519"` is rejected.

mod alg;
mod cert;
mod helpers;
mod keypair;
mod verify;

#[cfg(test)]
mod tests;

pub use alg::{
    QecpManifestEnvelope, QecpSignatureAlg, ED25519_PK_LEN, ED25519_SIG_LEN,
    QECP_CTX_ASSET_ADMISSION, QECP_CTX_RUNTIME_IDENTITY, QECP_CTX_WORLD_CONTRIBUTION,
    QECP_CTX_WORLD_PACK,
};
pub use cert::{
    current_unix_timestamp_secs, observe_and_enforce_revocation_epoch,
    verify_root_pinned_envelope, QecpDelegationCert, QecpRootTrustAnchor,
    IMMUTABLE_ROOT_TRUST_ANCHOR, QECP_CTX_DELEGATION_CERT, QECP_DELEGATION_CERT_SCHEMA,
    QECP_SCOPE_MANIFEST_PINS, QECP_SCOPE_MIRROR_DIRECTORY, QECP_SCOPE_RUNTIME_IDENTITY,
};
pub use helpers::{canonical_json_bytes, decode_hex, encode_hex};
pub use keypair::QecpSigningKeypair;
pub use verify::{
    verify_delegated_runtime_identity_envelope, verify_manifest_envelope,
    verify_pinned_runtime_identity_envelope, verify_qecp_detached, verify_qecp_detached_hex,
    TRUSTED_RUNTIME_IDENTITY_ED25519_PUBKEY_HEX, TRUSTED_RUNTIME_IDENTITY_MLDSA87_PUBKEY_SHA256,
};
