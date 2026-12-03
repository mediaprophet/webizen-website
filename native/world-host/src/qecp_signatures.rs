//! QECP Hybrid Post-Quantum Signature Signing & Strict Dual Verification
//! (`ed25519+ml-dsa-87` and `ed25519+ml-dsa-65`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Enforces strict post-quantum hybrid verification across Webizen World Packs,
//! Social-Graph World Contributions, and dynamic container admission:
//! - **Classical branch**: `Ed25519` (`ed25519-dalek` strict non-malleable `verify_strict`).
//! - **Lattice branch**: FIPS 204 `ML-DSA-87` or `ML-DSA-65` (`fips204` with domain context).
//! - **Fail-closed AND gate**: Both signatures must verify independently over the canonical
//!   domain-separated SHA-256 preimage; classical-only `"ed25519"` is rejected.

use ed25519_dalek::{Signature as Ed25519Signature, Signer as _, SigningKey, VerifyingKey};
use fips204::{
    ml_dsa_65, ml_dsa_87,
    traits::{KeyGen, SerDes, Signer as _, Verifier as _},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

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
            Self::Ed25519MlDsa87 => ml_dsa_87::PK_LEN,
            Self::Ed25519MlDsa65 => ml_dsa_65::PK_LEN,
        }
    }

    pub const fn ml_dsa_sig_len(&self) -> usize {
        match self {
            Self::Ed25519MlDsa87 => ml_dsa_87::SIG_LEN,
            Self::Ed25519MlDsa65 => ml_dsa_65::SIG_LEN,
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

enum MlDsaPrivateKey {
    Dsa87(Box<ml_dsa_87::PrivateKey>),
    Dsa65(Box<ml_dsa_65::PrivateKey>),
}

/// Real QECP hybrid (`Ed25519 + ML-DSA-87` or `Ed25519 + ML-DSA-65`) signing keypair.
pub struct QecpSigningKeypair {
    alg: QecpSignatureAlg,
    ed25519_sk: SigningKey,
    ml_dsa_sk: MlDsaPrivateKey,
    combined_pk: Vec<u8>,
}

impl QecpSigningKeypair {
    /// Construct a QECP hybrid keypair from two independent 32-byte seeds (`ed25519_seed != ml_dsa_seed`).
    pub fn from_seeds(
        alg: QecpSignatureAlg,
        ed25519_seed: &[u8; 32],
        ml_dsa_seed: &[u8; 32],
    ) -> Result<Self, String> {
        if ed25519_seed == ml_dsa_seed {
            return Err(
                "QECP hybrid keygen requires independent seeds for Ed25519 and ML-DSA".to_string(),
            );
        }
        let ed25519_sk = SigningKey::from_bytes(ed25519_seed);
        let ed_pk = ed25519_sk.verifying_key().to_bytes();

        let (ml_dsa_sk, ml_pk_bytes) = match alg {
            QecpSignatureAlg::Ed25519MlDsa87 => {
                let (pk, sk) = ml_dsa_87::KG::keygen_from_seed(ml_dsa_seed);
                (
                    MlDsaPrivateKey::Dsa87(Box::new(sk)),
                    pk.into_bytes().to_vec(),
                )
            }
            QecpSignatureAlg::Ed25519MlDsa65 => {
                let (pk, sk) = ml_dsa_65::KG::keygen_from_seed(ml_dsa_seed);
                (
                    MlDsaPrivateKey::Dsa65(Box::new(sk)),
                    pk.into_bytes().to_vec(),
                )
            }
        };

        let mut combined_pk = Vec::with_capacity(ED25519_PK_LEN + ml_pk_bytes.len());
        combined_pk.extend_from_slice(&ed_pk);
        combined_pk.extend_from_slice(&ml_pk_bytes);

        Ok(Self {
            alg,
            ed25519_sk,
            ml_dsa_sk,
            combined_pk,
        })
    }

    /// Deterministically derive an independent dual-seed QECP hybrid keypair from a domain-scoped label.
    pub fn from_domain_label(alg: QecpSignatureAlg, label: &str) -> Result<Self, String> {
        if label.trim().is_empty() {
            return Err("QECP key derivation label must be non-empty".to_string());
        }
        let mut ed_hasher = Sha256::new();
        ed_hasher.update(b"QECP-KEYGEN-ED25519-V1\0");
        ed_hasher.update(alg.as_str().as_bytes());
        ed_hasher.update(b"\0");
        ed_hasher.update(label.as_bytes());
        let ed_seed: [u8; 32] = ed_hasher.finalize().into();

        let mut ml_hasher = Sha256::new();
        ml_hasher.update(b"QECP-KEYGEN-MLDSA-V1\0");
        ml_hasher.update(alg.as_str().as_bytes());
        ml_hasher.update(b"\0");
        ml_hasher.update(label.as_bytes());
        let ml_seed: [u8; 32] = ml_hasher.finalize().into();

        Self::from_seeds(alg, &ed_seed, &ml_seed)
    }

    pub const fn alg(&self) -> QecpSignatureAlg {
        self.alg
    }

    pub fn public_key_bytes(&self) -> &[u8] {
        &self.combined_pk
    }

    pub fn public_key_hex(&self) -> String {
        encode_hex(&self.combined_pk)
    }

    /// Sign `payload` under domain context `ctx` (`<= 255` bytes) using deterministic FIPS 204
    /// (`rnd = 0^32`) and Ed25519, returning combined `ed25519_sig || ml_dsa_sig` bytes.
    pub fn sign_detached(&self, ctx: &[u8], payload: &[u8]) -> Result<Vec<u8>, String> {
        self.sign_detached_with_rnd(ctx, payload, &[0u8; 32])
    }

    /// Sign `payload` under domain context `ctx` with explicit 32-byte ML-DSA hedging randomness `rnd`.
    pub fn sign_detached_with_rnd(
        &self,
        ctx: &[u8],
        payload: &[u8],
        rnd: &[u8; 32],
    ) -> Result<Vec<u8>, String> {
        validate_context(ctx)?;
        let digest_message = build_domain_digest(ctx, payload);
        let ed_preimage = build_ed25519_preimage(ctx, &digest_message);
        let ed_sig = self.ed25519_sk.sign(&ed_preimage).to_bytes();

        let ml_sig_bytes = match &self.ml_dsa_sk {
            MlDsaPrivateKey::Dsa87(sk) => sk
                .try_sign_with_seed(rnd, &digest_message, ctx)
                .map_err(|e| format!("ML-DSA-87 signing failed: {e}"))?
                .to_vec(),
            MlDsaPrivateKey::Dsa65(sk) => sk
                .try_sign_with_seed(rnd, &digest_message, ctx)
                .map_err(|e| format!("ML-DSA-65 signing failed: {e}"))?
                .to_vec(),
        };

        let mut combined = Vec::with_capacity(ED25519_SIG_LEN + ml_sig_bytes.len());
        combined.extend_from_slice(&ed_sig);
        combined.extend_from_slice(&ml_sig_bytes);
        Ok(combined)
    }

    /// Sign `payload` under `ctx` and return lowercase hex `ed25519_sig || ml_dsa_sig`.
    pub fn sign_detached_hex(&self, ctx: &[u8], payload: &[u8]) -> Result<String, String> {
        let sig = self.sign_detached(ctx, payload)?;
        Ok(encode_hex(&sig))
    }

    /// Produce a complete `QecpManifestEnvelope` for `signer_identifier` over `payload`.
    pub fn sign_manifest_envelope(
        &self,
        signer_identifier: &str,
        ctx: &[u8],
        payload: &[u8],
    ) -> Result<QecpManifestEnvelope, String> {
        if signer_identifier.trim().len() < 4 {
            return Err("QECP signer_identifier must be at least 4 characters".to_string());
        }
        let signature_hex = self.sign_detached_hex(ctx, payload)?;
        Ok(QecpManifestEnvelope {
            signer_identifier: signer_identifier.trim().to_string(),
            signature_alg: self.alg.as_str().to_string(),
            public_key_hex: self.public_key_hex(),
            signature_hex,
        })
    }
}

/// Strictly verify BOTH the Ed25519 signature AND the ML-DSA-87 / ML-DSA-65 signature
/// over `payload` under domain separation context `ctx`.
pub fn verify_qecp_detached(
    alg: QecpSignatureAlg,
    ctx: &[u8],
    payload: &[u8],
    combined_public_key: &[u8],
    combined_signature: &[u8],
) -> Result<(), String> {
    validate_context(ctx)?;

    let expected_pk_len = alg.combined_pk_len();
    if combined_public_key.len() != expected_pk_len {
        return Err(format!(
            "Invalid {} public key length: got {} bytes, expected {}",
            alg.as_str(),
            combined_public_key.len(),
            expected_pk_len
        ));
    }
    let expected_sig_len = alg.combined_sig_len();
    if combined_signature.len() != expected_sig_len {
        return Err(format!(
            "Invalid {} signature length: got {} bytes, expected {}",
            alg.as_str(),
            combined_signature.len(),
            expected_sig_len
        ));
    }

    let (ed_pk_slice, ml_pk_slice) = combined_public_key.split_at(ED25519_PK_LEN);
    let (ed_sig_slice, ml_sig_slice) = combined_signature.split_at(ED25519_SIG_LEN);

    if ed_pk_slice.iter().all(|&b| b == 0) || ml_pk_slice.iter().all(|&b| b == 0) {
        return Err("Refused degenerate all-zero QECP public key component".to_string());
    }

    let digest_message = build_domain_digest(ctx, payload);

    // 1. Strict Ed25519 verification (`verify_strict` rejects weak keys and malleable S).
    let ed_pk_arr: [u8; ED25519_PK_LEN] = ed_pk_slice
        .try_into()
        .map_err(|_| "Invalid Ed25519 public key slice".to_string())?;
    let ed_vk = VerifyingKey::from_bytes(&ed_pk_arr)
        .map_err(|_| "Invalid Ed25519 public key encoding".to_string())?;
    if ed_vk.is_weak() {
        return Err("Refused weak small-order Ed25519 public key".to_string());
    }
    let ed_sig_arr: [u8; ED25519_SIG_LEN] = ed_sig_slice
        .try_into()
        .map_err(|_| "Invalid Ed25519 signature slice".to_string())?;
    let ed_sig = Ed25519Signature::from_bytes(&ed_sig_arr);
    let ed_preimage = build_ed25519_preimage(ctx, &digest_message);
    ed_vk
        .verify_strict(&ed_preimage, &ed_sig)
        .map_err(|_| "QECP Ed25519 component verification failed".to_string())?;

    // 2. Strict FIPS 204 ML-DSA-87 / ML-DSA-65 lattice verification with domain context `ctx`.
    match alg {
        QecpSignatureAlg::Ed25519MlDsa87 => {
            let ml_pk_arr: [u8; ml_dsa_87::PK_LEN] = ml_pk_slice
                .try_into()
                .map_err(|_| "Invalid ML-DSA-87 public key slice".to_string())?;
            let ml_sig_arr: [u8; ml_dsa_87::SIG_LEN] = ml_sig_slice
                .try_into()
                .map_err(|_| "Invalid ML-DSA-87 signature slice".to_string())?;
            let ml_pk = ml_dsa_87::PublicKey::try_from_bytes(ml_pk_arr)
                .map_err(|e| format!("Invalid ML-DSA-87 public key encoding: {e}"))?;
            if !ml_pk.verify(&digest_message, &ml_sig_arr, ctx) {
                return Err("QECP ML-DSA-87 component verification failed".to_string());
            }
        }
        QecpSignatureAlg::Ed25519MlDsa65 => {
            let ml_pk_arr: [u8; ml_dsa_65::PK_LEN] = ml_pk_slice
                .try_into()
                .map_err(|_| "Invalid ML-DSA-65 public key slice".to_string())?;
            let ml_sig_arr: [u8; ml_dsa_65::SIG_LEN] = ml_sig_slice
                .try_into()
                .map_err(|_| "Invalid ML-DSA-65 signature slice".to_string())?;
            let ml_pk = ml_dsa_65::PublicKey::try_from_bytes(ml_pk_arr)
                .map_err(|e| format!("Invalid ML-DSA-65 public key encoding: {e}"))?;
            if !ml_pk.verify(&digest_message, &ml_sig_arr, ctx) {
                return Err("QECP ML-DSA-65 component verification failed".to_string());
            }
        }
    }

    Ok(())
}

/// Parse `alg_str`, `public_key_hex`, and `signature_hex` and verify both QECP branches over `payload`.
pub fn verify_qecp_detached_hex(
    alg_str: &str,
    ctx: &[u8],
    payload: &[u8],
    public_key_hex: &str,
    signature_hex: &str,
) -> Result<QecpSignatureAlg, String> {
    let alg = QecpSignatureAlg::parse(alg_str)?;
    let pk_bytes = decode_hex(public_key_hex)
        .map_err(|e| format!("Invalid QECP public_key_hex: {e}"))?;
    let sig_bytes = decode_hex(signature_hex)
        .map_err(|e| format!("Invalid QECP signature_hex: {e}"))?;
    verify_qecp_detached(alg, ctx, payload, &pk_bytes, &sig_bytes)?;
    Ok(alg)
}

/// Verify a `QecpManifestEnvelope` against `payload` under domain context `ctx`.
pub fn verify_manifest_envelope(
    envelope: &QecpManifestEnvelope,
    ctx: &[u8],
    payload: &[u8],
) -> Result<QecpSignatureAlg, String> {
    if envelope.signer_identifier.trim().len() < 4 {
        return Err("Refused QECP envelope: signer_identifier is missing or too short".to_string());
    }
    verify_qecp_detached_hex(
        &envelope.signature_alg,
        ctx,
        payload,
        &envelope.public_key_hex,
        &envelope.signature_hex,
    )
}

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

fn validate_context(ctx: &[u8]) -> Result<(), String> {
    if ctx.is_empty() || ctx.len() > 255 {
        return Err(format!(
            "FIPS 204 context length {} must be within 1..=255 bytes",
            ctx.len()
        ));
    }
    Ok(())
}

fn build_domain_digest(ctx: &[u8], payload: &[u8]) -> [u8; 64] {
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

fn build_ed25519_preimage(ctx: &[u8], digest_message: &[u8; 64]) -> Vec<u8> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn qecp_ed25519_ml_dsa_87_roundtrip_and_tamper_rejection() {
        let kp = QecpSigningKeypair::from_domain_label(
            QecpSignatureAlg::Ed25519MlDsa87,
            "did:webizen:steward:cotter-pack-signer",
        )
        .expect("keygen must succeed");
        assert_eq!(kp.public_key_bytes().len(), 32 + ml_dsa_87::PK_LEN);

        let payload = canonical_json_bytes(&json!({
            "schema": "webizen.world-pack/v1",
            "id": "civics-welfare",
            "version": "1.0.0",
        }))
        .unwrap();

        let sig = kp
            .sign_detached(QECP_CTX_WORLD_PACK, &payload)
            .expect("signing must succeed");
        assert_eq!(sig.len(), 64 + ml_dsa_87::SIG_LEN);

        verify_qecp_detached(
            QecpSignatureAlg::Ed25519MlDsa87,
            QECP_CTX_WORLD_PACK,
            &payload,
            kp.public_key_bytes(),
            &sig,
        )
        .expect("dual signature must verify");

        // Flip 1 bit in Ed25519 branch while ML-DSA-87 remains intact -> MUST fail closed.
        let mut bad_ed = sig.clone();
        bad_ed[10] ^= 0x01;
        assert!(verify_qecp_detached(
            QecpSignatureAlg::Ed25519MlDsa87,
            QECP_CTX_WORLD_PACK,
            &payload,
            kp.public_key_bytes(),
            &bad_ed,
        )
        .is_err());

        // Flip 1 bit in ML-DSA-87 branch while Ed25519 remains intact -> MUST fail closed.
        let mut bad_ml = sig.clone();
        bad_ml[ED25519_SIG_LEN + 42] ^= 0x01;
        assert!(verify_qecp_detached(
            QecpSignatureAlg::Ed25519MlDsa87,
            QECP_CTX_WORLD_PACK,
            &payload,
            kp.public_key_bytes(),
            &bad_ml,
        )
        .is_err());

        // Wrong domain separation context -> MUST fail closed.
        assert!(verify_qecp_detached(
            QecpSignatureAlg::Ed25519MlDsa87,
            QECP_CTX_WORLD_CONTRIBUTION,
            &payload,
            kp.public_key_bytes(),
            &sig,
        )
        .is_err());
    }

    #[test]
    fn qecp_ed25519_ml_dsa_65_roundtrip_and_tamper_rejection() {
        let kp = QecpSigningKeypair::from_domain_label(
            QecpSignatureAlg::Ed25519MlDsa65,
            "did:webizen:participant:ada",
        )
        .expect("keygen must succeed");
        assert_eq!(kp.public_key_bytes().len(), 32 + ml_dsa_65::PK_LEN);

        let payload = b"world-contribution-canonical-bytes";
        let envelope = kp
            .sign_manifest_envelope(
                "did:webizen:participant:ada",
                QECP_CTX_WORLD_CONTRIBUTION,
                payload,
            )
            .expect("envelope signing must succeed");
        assert_eq!(envelope.signature_alg, "ed25519+ml-dsa-65");

        let alg = verify_manifest_envelope(&envelope, QECP_CTX_WORLD_CONTRIBUTION, payload)
            .expect("valid ML-DSA-65 hybrid envelope must verify");
        assert_eq!(alg, QecpSignatureAlg::Ed25519MlDsa65);

        // Tampered payload fails closed.
        assert!(verify_manifest_envelope(
            &envelope,
            QECP_CTX_WORLD_CONTRIBUTION,
            b"world-contribution-canonical-bytes-tampered",
        )
        .is_err());

        // Cross-suite mismatch (claiming ed25519+ml-dsa-87 on an ml-dsa-65 signature) fails closed.
        let mut downgraded = envelope.clone();
        downgraded.signature_alg = "ed25519+ml-dsa-87".to_string();
        assert!(
            verify_manifest_envelope(&downgraded, QECP_CTX_WORLD_CONTRIBUTION, payload).is_err()
        );
    }

    #[test]
    fn rejects_classical_only_ed25519_and_duplicate_keygen_seeds() {
        let err = QecpSignatureAlg::parse("ed25519").unwrap_err();
        assert!(err.contains("ed25519+ml-dsa-87"));

        let same_seed = [0x42u8; 32];
        assert!(QecpSigningKeypair::from_seeds(
            QecpSignatureAlg::Ed25519MlDsa87,
            &same_seed,
            &same_seed,
        )
        .is_err());
    }
}
