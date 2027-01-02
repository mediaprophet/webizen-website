// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! QECP hybrid signing keypair (`Ed25519 + ML-DSA-87` / `ML-DSA-65`).

use super::alg::{QecpManifestEnvelope, QecpSignatureAlg, ED25519_PK_LEN, ED25519_SIG_LEN};
use super::helpers::{build_domain_digest, build_ed25519_preimage, encode_hex, validate_context};
use ed25519_dalek::{Signer as _, SigningKey};
use ml_dsa::{ExpandedSigningKey, MlDsa65, MlDsa87, B32, Seed};
use sha2::{Digest, Sha256};

enum MlDsaPrivateKey {
    Dsa87(Box<ExpandedSigningKey<MlDsa87>>),
    Dsa65(Box<ExpandedSigningKey<MlDsa65>>),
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
        let seed: Seed = (*ml_dsa_seed).into();

        let (ml_dsa_sk, ml_pk_bytes) = match alg {
            QecpSignatureAlg::Ed25519MlDsa87 => {
                let sk = ExpandedSigningKey::<MlDsa87>::from_seed(&seed);
                let pk_bytes = sk.verifying_key().encode().to_vec();
                (MlDsaPrivateKey::Dsa87(Box::new(sk)), pk_bytes)
            }
            QecpSignatureAlg::Ed25519MlDsa65 => {
                let sk = ExpandedSigningKey::<MlDsa65>::from_seed(&seed);
                let pk_bytes = sk.verifying_key().encode().to_vec();
                (MlDsaPrivateKey::Dsa65(Box::new(sk)), pk_bytes)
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

    /// Derive an independent dual-seed QECP hybrid keypair from a high-entropy private seed (`>= 32` bytes).
    pub fn from_master_seed(alg: QecpSignatureAlg, master_seed: &[u8]) -> Result<Self, String> {
        if master_seed.len() < 32 {
            return Err("QECP master signing seed must be at least 32 bytes".to_string());
        }
        if master_seed.iter().all(|&b| b == 0) {
            return Err("QECP master signing seed must not be all-zero".to_string());
        }
        let mut ed_hasher = Sha256::new();
        ed_hasher.update(b"QECP-KEYGEN-SEED-ED25519-V1\0");
        ed_hasher.update(alg.as_str().as_bytes());
        ed_hasher.update(b"\0");
        ed_hasher.update(master_seed);
        let ed_seed: [u8; 32] = ed_hasher.finalize().into();

        let mut ml_hasher = Sha256::new();
        ml_hasher.update(b"QECP-KEYGEN-SEED-MLDSA-V1\0");
        ml_hasher.update(alg.as_str().as_bytes());
        ml_hasher.update(b"\0");
        ml_hasher.update(master_seed);
        let ml_seed: [u8; 32] = ml_hasher.finalize().into();

        Self::from_seeds(alg, &ed_seed, &ml_seed)
    }

    /// Deterministically derive an independent dual-seed QECP hybrid keypair from a domain-scoped label.
    ///
    /// Restricted exclusively to internal tests and browser self-test probes (`wasm_hooks.rs`) —
    /// never use for real key custody.
    pub(crate) fn from_domain_label(alg: QecpSignatureAlg, label: &str) -> Result<Self, String> {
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
        let ctx_len = [ctx.len() as u8];
        let mp: [&[u8]; 4] = [&[0x00], &ctx_len, ctx, &digest_message];
        let rnd_arr: B32 = (*rnd).into();

        let ml_sig_bytes = match &self.ml_dsa_sk {
            MlDsaPrivateKey::Dsa87(sk) => sk.sign_internal(&mp, &rnd_arr).encode().to_vec(),
            MlDsaPrivateKey::Dsa65(sk) => sk.sign_internal(&mp, &rnd_arr).encode().to_vec(),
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
