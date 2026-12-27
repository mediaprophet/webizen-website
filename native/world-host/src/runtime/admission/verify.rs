// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Container format magic checks, SHA-256 verification, QECP admission, and `.10d` provenance gate.

#[cfg(all(not(test), feature = "qualia-runtime"))]
use super::super::*;
#[cfg(any(test, not(target_arch = "wasm32")))]
use super::url::is_valid_sha256_hex;
#[cfg(any(test, not(target_arch = "wasm32")))]
use crate::qecp_signatures::{
    verify_qecp_detached_hex, QecpSignatureAlg, QecpSigningKeypair, QECP_CTX_ASSET_ADMISSION,
};

pub const MAGIC_10D_BYTES: [u8; 4] = *b"10d\0";
pub const MAGIC_Q42_PREFIX: [u8; 3] = *b"Q42";
pub const MAGIC_EMF_BYTES: [u8; 8] = *b"Q42EMF64";
pub const MAGIC_M64_BYTES: [u8; 4] = *b"m64\0";
pub const MAGIC_E64_BYTES: [u8; 4] = *b"e64\0";
pub const MAGIC_QAC_BYTES: [u8; 8] = *b"qac\0\0\0\0\0";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssetFormat {
    TenD,
    Q42,
    Emf,
    M64,
    Qac,
}

pub fn format_from_path(url_or_path: &str) -> Option<AssetFormat> {
    let clean = url_or_path
        .split('?')
        .next()
        .unwrap_or(url_or_path)
        .split('#')
        .next()
        .unwrap_or(url_or_path);
    let lower = clean.to_ascii_lowercase();
    if lower.ends_with(".10d") {
        Some(AssetFormat::TenD)
    } else if lower.ends_with(".q42") {
        Some(AssetFormat::Q42)
    } else if lower.ends_with(".emf") {
        Some(AssetFormat::Emf)
    } else if lower.ends_with(".m64") {
        Some(AssetFormat::M64)
    } else if lower.ends_with(".qac") {
        Some(AssetFormat::Qac)
    } else {
        None
    }
}

pub fn check_magic(format: AssetFormat, bytes: &[u8]) -> Result<(), String> {
    match format {
        AssetFormat::TenD => {
            if bytes.len() >= 4 && bytes[..4] == MAGIC_10D_BYTES {
                Ok(())
            } else {
                Err("Magic check failed: expected .10d (10d\\0)".into())
            }
        }
        AssetFormat::Q42 => {
            if bytes.len() >= 8 && bytes[..3] == MAGIC_Q42_PREFIX {
                Ok(())
            } else {
                Err("Magic check failed: expected .q42 (Q42)".into())
            }
        }
        AssetFormat::Emf => {
            if bytes.len() >= 8 && bytes[..8] == MAGIC_EMF_BYTES {
                Ok(())
            } else {
                Err("Magic check failed: expected .emf (Q42EMF64)".into())
            }
        }
        AssetFormat::M64 => {
            if bytes.len() >= 4
                && (bytes[..4] == MAGIC_M64_BYTES || bytes[..4] == MAGIC_E64_BYTES)
            {
                Ok(())
            } else {
                Err("Magic check failed: expected .m64 (m64\\0 or e64\\0)".into())
            }
        }
        AssetFormat::Qac => {
            if bytes.len() >= 8 && bytes[..8] == MAGIC_QAC_BYTES {
                Ok(())
            } else {
                Err("Magic check failed: expected .qac (qac\\0\\0\\0\\0\\0)".into())
            }
        }
    }
}

#[cfg(all(not(test), not(target_arch = "wasm32")))]
pub fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[cfg(test)]
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, delta) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(delta);
        }
    }
    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

/// Mandatory SHA-256 verification and binary container magic check before admitting any
/// `.10d`, `.q42`, `.emf`, `.m64`, or `.qac` payload to the portal or host graph.
#[cfg(any(test, not(target_arch = "wasm32")))]
pub fn verify_sha256_and_magic(
    id: &str,
    url_or_path: &str,
    bytes: &[u8],
    expected_sha256: &str,
) -> Result<AssetFormat, String> {
    if !is_valid_sha256_hex(expected_sha256) {
        return Err(format!("Asset {id}: invalid expected SHA-256 digest"));
    }
    let actual = sha256_hex(bytes);
    if !actual.eq_ignore_ascii_case(expected_sha256) {
        return Err(format!(
            "Asset {id}: SHA-256 digest mismatch (expected {expected_sha256}, got {actual})"
        ));
    }
    let format = format_from_path(url_or_path).ok_or_else(|| {
        format!("Asset {id}: unsupported container extension for {url_or_path}")
    })?;
    check_magic(format, bytes).map_err(|e| format!("Asset {id}: {e}"))?;
    Ok(format)
}

/// Canonical QECP signing preimage binding asset `id`, `url_or_path`, container `AssetFormat`, and SHA-256 digest.
#[cfg(any(test, not(target_arch = "wasm32")))]
pub fn build_asset_qecp_payload(id: &str, url_or_path: &str, sha256_lower: &str) -> Vec<u8> {
    format!("QECP-ASSET-V1\0{id}\0{url_or_path}\0{sha256_lower}").into_bytes()
}

/// Sign verified container bytes (`10d`, `q42`, `emf`, `m64`, `qac`) with a QECP hybrid keypair
/// (`ed25519+ml-dsa-87` or `ed25519+ml-dsa-65`), returning `(sha256_hex, signature_hex)`.
#[cfg(any(test, not(target_arch = "wasm32")))]
pub fn sign_qecp_asset_admission(
    id: &str,
    url_or_path: &str,
    bytes: &[u8],
    keypair: &QecpSigningKeypair,
) -> Result<(String, String), String> {
    let digest = sha256_hex(bytes);
    let _ = verify_sha256_and_magic(id, url_or_path, bytes, &digest)?;
    let preimage = build_asset_qecp_payload(id, url_or_path, &digest);
    let sig_hex = keypair.sign_detached_hex(QECP_CTX_ASSET_ADMISSION, &preimage)?;
    Ok((digest, sig_hex))
}

/// Mandatory SHA-256 + container magic + strict QECP hybrid (`ed25519+ml-dsa-87` or `ed25519+ml-dsa-65`)
/// dual-signature verification gate for asset/pack payload admission.
#[cfg(any(test, not(target_arch = "wasm32")))]
pub fn verify_qecp_asset_admission(
    id: &str,
    url_or_path: &str,
    bytes: &[u8],
    expected_sha256: &str,
    signature_alg: &str,
    public_key_hex: &str,
    signature_hex: &str,
) -> Result<(AssetFormat, QecpSignatureAlg), String> {
    let format = verify_sha256_and_magic(id, url_or_path, bytes, expected_sha256)?;
    let preimage = build_asset_qecp_payload(id, url_or_path, &expected_sha256.to_ascii_lowercase());
    let alg = verify_qecp_detached_hex(
        signature_alg,
        QECP_CTX_ASSET_ADMISSION,
        &preimage,
        public_key_hex,
        signature_hex,
    )
    .map_err(|e| format!("Asset {id} QECP admission refused: {e}"))?;
    Ok((format, alg))
}

#[cfg(all(not(test), not(target_arch = "wasm32"), feature = "qualia-runtime"))]
/// Full admission gate: verifies SHA-256 + binary magic for `.10d`, `.q42`, `.emf`, `.m64`, `.qac`,
/// and runs the native `.10d` header/CRC32C/provenance gate for `.10d` payloads.
pub(crate) fn admit_verified_bytes(
    id: &str,
    url_or_path: &str,
    bytes: &[u8],
    expected_sha256: &str,
) -> Result<AssetFormat, JsValue> {
    let format = verify_sha256_and_magic(id, url_or_path, bytes, expected_sha256).map_err(err)?;
    if format == AssetFormat::TenD {
        check(id, bytes)?;
    }
    Ok(format)
}

#[cfg(all(not(test), feature = "qualia-runtime"))]
/// Diagnose the existing native admission gate; never alter its flags or payload.
pub(crate) fn check(id: &str, bytes: &[u8]) -> Result<(), JsValue> {
    use qualia_core_db::container_10d as codec;
    let header =
        codec::Container10dHeader::parse(bytes).map_err(|e| err(format!("Asset {id}: {e}")))?;
    codec::integrity::check_whole_file_crc32c(bytes)
        .map_err(|e| err(format!("Asset {id}: {e}")))?;
    let sections =
        codec::parse_section_table(bytes, &header).map_err(|e| err(format!("Asset {id}: {e}")))?;
    if header.flags & codec::FLAG_DEFAULT_DISPOSITION_REFUSE == 0 {
        return Ok(());
    }
    let descriptor = sections
        .iter()
        .find(|d| d.typ() == Some(codec::SectionType::ProvenanceSidecar))
        .ok_or_else(|| {
            err(format!(
                "Asset {id} requires embedded source provenance for native scene admission"
            ))
        })?;
    let begin = descriptor.byte_offset as usize;
    let end = begin
        .checked_add(descriptor.byte_length as usize)
        .filter(|end| *end <= bytes.len())
        .ok_or(err("Invalid provenance section bounds"))?;
    let provenance = codec::decode_provenance_section(&bytes[begin..end])
        .map_err(|e| err(format!("Asset {id} provenance: {e}")))?;
    codec::validate_provenance(&provenance)
        .map_err(|e| err(format!("Asset {id} provenance: {e}")))?;
    Ok(())
}
