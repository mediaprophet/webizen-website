// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Two-tier QECP root-trust delegation certificates (`Ed25519 + ML-DSA-87`).
//!
//! Decouples immutable root trust anchors from rotated build/content/mirror leaf signing
//! keys so content, cartridge, and manifest updates never require recompiling WASM or
//! injecting leaf public keys via `option_env!`.

use super::alg::{QecpManifestEnvelope, QecpSignatureAlg, ED25519_PK_LEN};
use super::helpers::{canonical_json_bytes, decode_hex, encode_hex};
use super::keypair::QecpSigningKeypair;
use super::verify::{ct_eq_ascii_hex, verify_manifest_envelope};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::cell::Cell;

thread_local! {
    static MIN_REVOCATION_EPOCH: Cell<u64> = const { Cell::new(1) };
}

/// Returns the current Unix timestamp in seconds (fail-closed if wall clock is invalid).
pub fn current_unix_timestamp_secs() -> Result<i64, String> {
    #[cfg(target_arch = "wasm32")]
    {
        let ms = js_sys::Date::now();
        if !ms.is_finite() || ms <= 0.0 {
            return Err("Browser wall clock unavailable or non-positive (fail-closed)".to_string());
        }
        Ok((ms / 1000.0).floor() as i64)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let dur = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| format!("System clock before UNIX_EPOCH (fail-closed): {e}"))?;
        Ok(dur.as_secs() as i64)
    }
}

/// Rejects `revocation_epoch == 0` or any rollback below the highest epoch observed in this session.
pub fn observe_and_enforce_revocation_epoch(epoch: u64) -> Result<(), String> {
    if epoch == 0 {
        return Err("Delegation cert revocation_epoch must be >= 1 (fail-closed)".to_string());
    }
    MIN_REVOCATION_EPOCH.with(|cell| {
        let floor = cell.get();
        if epoch < floor {
            return Err(format!(
                "Delegation cert revocation_epoch {epoch} rolled back below floor {floor} (fail-closed)"
            ));
        }
        cell.set(epoch);
        Ok(())
    })
}

/// FIPS 204 domain separation context for two-tier QECP delegation certificates.
pub const QECP_CTX_DELEGATION_CERT: &[u8] = b"webizen-qecp-v1:delegation-cert";

/// Canonical schema identifier for `QecpDelegationCert`.
pub const QECP_DELEGATION_CERT_SCHEMA: &str = "webizen.qecp-delegation-cert/v1";

/// Least-privilege certificate scopes.
pub const QECP_SCOPE_RUNTIME_IDENTITY: &str = "runtime-identity";
pub const QECP_SCOPE_MANIFEST_PINS: &str = "manifest-pins";
pub const QECP_SCOPE_MIRROR_DIRECTORY: &str = "mirror-directory";

/// Immutable root trust anchor descriptor (no `option_env!` leaf baking).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QecpRootTrustAnchor {
    pub issuer_did: &'static str,
    pub ed25519_pubkey_hex: &'static str,
    pub mldsa87_pubkey_sha256: &'static str,
}

impl QecpRootTrustAnchor {
    /// Returns `true` only when both root anchor pins are valid non-zero 64-hex digests.
    pub fn is_provisioned(&self) -> bool {
        is_nonzero_sha256_hex(self.ed25519_pubkey_hex)
            && is_nonzero_sha256_hex(self.mldsa87_pubkey_sha256)
            && self.issuer_did.trim().len() >= 4
    }
}

/// Immutable workstation root trust anchor (public key only; private seed stays in
/// local key custody cache outside the repository). Leaf keys rotate via signed
/// `QecpDelegationCert` documents — never `option_env!`.
pub const IMMUTABLE_ROOT_TRUST_ANCHOR: QecpRootTrustAnchor = QecpRootTrustAnchor {
    issuer_did: "did:webizen:root:workstation-trust-anchor-v1",
    ed25519_pubkey_hex: "86b7d0cc91ecb7495221f484fcf96930401e922dcf1b3ad10499006e3d7bff45",
    mldsa87_pubkey_sha256: "c0ee649278e070eada13d0d34311135cc8976c7ee29a01d9a5e8072141f1a0f0",
};

fn is_nonzero_sha256_hex(raw: &str) -> bool {
    let trimmed = raw.trim();
    trimmed.len() == 64
        && trimmed.bytes().all(|b| b.is_ascii_hexdigit())
        && trimmed.bytes().any(|b| b != b'0')
}

/// Verify that `envelope` was signed directly by `root` using `ed25519+ml-dsa-87` under `ctx`.
pub fn verify_root_pinned_envelope(
    root: &QecpRootTrustAnchor,
    envelope: &QecpManifestEnvelope,
    ctx: &[u8],
    payload: &[u8],
) -> Result<QecpSignatureAlg, String> {
    if !root.is_provisioned() {
        return Err(
            "QECP root trust anchor is unprovisioned; complete offline root ceremony and commit immutable anchor constants (fail-closed)"
                .to_string(),
        );
    }
    let alg = QecpSignatureAlg::parse(&envelope.signature_alg)?;
    if alg != QecpSignatureAlg::Ed25519MlDsa87 {
        return Err(format!(
            "Refused root signature_alg '{}': hybrid 'ed25519+ml-dsa-87' required",
            envelope.signature_alg
        ));
    }
    if envelope.signer_identifier.trim() != root.issuer_did.trim() {
        return Err(format!(
            "Refused root signer '{}': expected '{}'",
            envelope.signer_identifier, root.issuer_did
        ));
    }
    let pk_bytes = decode_hex(&envelope.public_key_hex)
        .map_err(|e| format!("Invalid QECP root public_key_hex: {e}"))?;
    if pk_bytes.len() != alg.combined_pk_len() {
        return Err(format!(
            "Invalid root public key length: got {}, expected {}",
            pk_bytes.len(),
            alg.combined_pk_len()
        ));
    }
    let (ed_pk, ml_pk) = pk_bytes.split_at(ED25519_PK_LEN);
    let ed_pk_hex = encode_hex(ed_pk);
    if !ct_eq_ascii_hex(&ed_pk_hex, root.ed25519_pubkey_hex) {
        return Err(
            "Refused untrusted QECP root Ed25519 public key (anchor mismatch; fail-closed)"
                .to_string(),
        );
    }
    let ml_pk_sha = encode_hex(Sha256::digest(ml_pk).as_slice());
    if !ct_eq_ascii_hex(&ml_pk_sha, root.mldsa87_pubkey_sha256) {
        return Err(
            "Refused untrusted QECP root ML-DSA-87 public key (anchor mismatch; fail-closed)"
                .to_string(),
        );
    }
    verify_manifest_envelope(envelope, ctx, payload)
}

/// Two-tier delegation certificate binding a rotated leaf QECP public key to an immutable
/// root trust anchor with explicit scopes, validity window, and revocation epoch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QecpDelegationCert {
    pub schema: String,
    pub cert_id: String,
    pub issuer_did: String,
    pub subject_did: String,
    pub delegated_alg: String,
    pub delegated_public_key_hex: String,
    pub allowed_scopes: Vec<String>,
    pub not_before_unix: i64,
    pub expires_at_unix: i64,
    pub revocation_epoch: u64,
    pub root_signature: QecpManifestEnvelope,
}

impl QecpDelegationCert {
    /// Issue a new delegation certificate signed by `root_kp` (`Ed25519MlDsa87`).
    #[allow(clippy::too_many_arguments)]
    pub fn issue(
        cert_id: &str,
        issuer_did: &str,
        subject_did: &str,
        delegated_alg: QecpSignatureAlg,
        delegated_public_key_hex: &str,
        allowed_scopes: Vec<String>,
        not_before_unix: i64,
        expires_at_unix: i64,
        revocation_epoch: u64,
        root_kp: &QecpSigningKeypair,
    ) -> Result<Self, String> {
        if root_kp.alg() != QecpSignatureAlg::Ed25519MlDsa87 {
            return Err("Root delegation issuer must use ed25519+ml-dsa-87".to_string());
        }
        let mut cert = Self {
            schema: QECP_DELEGATION_CERT_SCHEMA.to_string(),
            cert_id: cert_id.trim().to_string(),
            issuer_did: issuer_did.trim().to_string(),
            subject_did: subject_did.trim().to_string(),
            delegated_alg: delegated_alg.as_str().to_string(),
            delegated_public_key_hex: delegated_public_key_hex.trim().to_ascii_lowercase(),
            allowed_scopes,
            not_before_unix,
            expires_at_unix,
            revocation_epoch,
            root_signature: QecpManifestEnvelope {
                signer_identifier: String::new(),
                signature_alg: String::new(),
                public_key_hex: String::new(),
                signature_hex: String::new(),
            },
        };
        cert.validate_structure()?;
        let payload = cert.canonical_payload_bytes()?;
        cert.root_signature = root_kp.sign_manifest_envelope(
            &cert.issuer_did,
            QECP_CTX_DELEGATION_CERT,
            &payload,
        )?;
        Ok(cert)
    }

    /// Canonical JSON bytes of all certificate fields excluding `root_signature`.
    pub fn canonical_payload_bytes(&self) -> Result<Vec<u8>, String> {
        let mut val = serde_json::to_value(self)
            .map_err(|e| format!("Failed serializing QecpDelegationCert: {e}"))?;
        if let Some(obj) = val.as_object_mut() {
            obj.remove("root_signature");
        }
        canonical_json_bytes(&val)
    }

    fn validate_structure(&self) -> Result<QecpSignatureAlg, String> {
        if self.schema != QECP_DELEGATION_CERT_SCHEMA {
            return Err(format!(
                "Unsupported QECP delegation cert schema '{}'",
                self.schema
            ));
        }
        if self.cert_id.trim().is_empty() {
            return Err("QECP delegation cert missing cert_id".to_string());
        }
        if self.issuer_did.trim().len() < 4 || self.subject_did.trim().len() < 4 {
            return Err("QECP delegation cert requires valid issuer_did and subject_did".to_string());
        }
        if self.allowed_scopes.is_empty()
            || self.allowed_scopes.iter().any(|s| s.trim().is_empty())
        {
            return Err("QECP delegation cert requires non-empty allowed_scopes".to_string());
        }
        if self.expires_at_unix <= self.not_before_unix {
            return Err(format!(
                "QECP delegation cert invalid validity window ({}..={})",
                self.not_before_unix, self.expires_at_unix
            ));
        }
        let alg = QecpSignatureAlg::parse(&self.delegated_alg)?;
        let pk_bytes = decode_hex(&self.delegated_public_key_hex)
            .map_err(|e| format!("Invalid delegated_public_key_hex: {e}"))?;
        if pk_bytes.len() != alg.combined_pk_len() {
            return Err(format!(
                "Invalid delegated public key length: got {}, expected {}",
                pk_bytes.len(),
                alg.combined_pk_len()
            ));
        }
        let (ed_pk, ml_pk) = pk_bytes.split_at(ED25519_PK_LEN);
        if ed_pk.iter().all(|&b| b == 0) || ml_pk.iter().all(|&b| b == 0) {
            return Err("Refused all-zero delegated public key component".to_string());
        }
        Ok(alg)
    }

    /// Verify certificate chain integrity, root anchor match, scope, and optional timestamp.
    pub fn verify_against_root(
        &self,
        root: &QecpRootTrustAnchor,
        required_scope: &str,
        now_unix: Option<i64>,
    ) -> Result<QecpSignatureAlg, String> {
        let alg = self.validate_structure()?;
        if self.issuer_did.trim() != root.issuer_did.trim() {
            return Err(format!(
                "Delegation cert issuer_did '{}' does not match root '{}'",
                self.issuer_did, root.issuer_did
            ));
        }
        if !self.allowed_scopes.iter().any(|s| s == required_scope) {
            return Err(format!(
                "Delegation cert '{}' does not grant required scope '{required_scope}'",
                self.cert_id
            ));
        }
        if let Some(now) = now_unix {
            if now < self.not_before_unix {
                return Err(format!(
                    "Delegation cert '{}' not yet valid (now={now} < not_before={})",
                    self.cert_id, self.not_before_unix
                ));
            }
            if now > self.expires_at_unix {
                return Err(format!(
                    "Delegation cert '{}' expired (now={now} > expires_at={})",
                    self.cert_id, self.expires_at_unix
                ));
            }
        }
        let payload = self.canonical_payload_bytes()?;
        verify_root_pinned_envelope(root, &self.root_signature, QECP_CTX_DELEGATION_CERT, &payload)?;
        if now_unix.is_some() {
            observe_and_enforce_revocation_epoch(self.revocation_epoch)?;
        }
        Ok(alg)
    }

    /// Verify both this delegation certificate (against `root`) AND the leaf `envelope`
    /// signed by the delegated key over `payload` under domain context `ctx`.
    pub fn verify_delegated_envelope(
        &self,
        root: &QecpRootTrustAnchor,
        envelope: &QecpManifestEnvelope,
        required_scope: &str,
        ctx: &[u8],
        payload: &[u8],
        now_unix: Option<i64>,
    ) -> Result<QecpSignatureAlg, String> {
        let expected_alg = self.verify_against_root(root, required_scope, now_unix)?;
        let env_alg = QecpSignatureAlg::parse(&envelope.signature_alg)?;
        if env_alg != expected_alg {
            return Err(format!(
                "Delegated envelope alg '{}' mismatches certificate alg '{}'",
                envelope.signature_alg, self.delegated_alg
            ));
        }
        if envelope.signer_identifier.trim() != self.subject_did.trim() {
            return Err(format!(
                "Delegated envelope signer '{}' mismatches certificate subject '{}'",
                envelope.signer_identifier, self.subject_did
            ));
        }
        if !ct_eq_ascii_hex(&envelope.public_key_hex, &self.delegated_public_key_hex) {
            return Err(
                "Delegated envelope public key mismatches certified leaf key (fail-closed)"
                    .to_string(),
            );
        }
        verify_manifest_envelope(envelope, ctx, payload)
    }

    /// Convenience wrapper validating against [`IMMUTABLE_ROOT_TRUST_ANCHOR`].
    pub fn verify_delegated_envelope_default(
        &self,
        envelope: &QecpManifestEnvelope,
        required_scope: &str,
        ctx: &[u8],
        payload: &[u8],
        now_unix: Option<i64>,
    ) -> Result<QecpSignatureAlg, String> {
        self.verify_delegated_envelope(
            &IMMUTABLE_ROOT_TRUST_ANCHOR,
            envelope,
            required_scope,
            ctx,
            payload,
            now_unix,
        )
    }
}
