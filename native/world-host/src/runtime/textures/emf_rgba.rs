// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Pure-Rust `Q42EMF64` electromagnetic field to RGBA8 PNG decoding pipeline.
//!
//! Converts scientific multi-band EMF containers (`Q42EMF64`) into verified RGBA8
//! textures ready for `QualiaPortal::load_texture_encoded`, using CIE 1931 / 6-band
//! spectral mapping and zero extra crate dependencies.

use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicU64, Ordering};

pub(crate) const EMF_MAGIC: &[u8; 8] = b"Q42EMF64";
pub(crate) const EMF_MIME: &str = "application/vnd.qualia.emf";

static EMF_RGBA_CONVERSIONS: AtomicU64 = AtomicU64::new(0);

/// Returns total number of successful `Q42EMF64` → RGBA8 conversions performed in this session.
pub(crate) fn emf_rgba_conversions_count() -> u64 {
    EMF_RGBA_CONVERSIONS.load(Ordering::Relaxed)
}

/// Decoded RGBA8 pixel plane and lossless PNG encoding derived from a `Q42EMF64` container.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EmfRgbaTexture {
    pub width: u32,
    pub height: u32,
    pub rgba8: Vec<u8>,
    pub encoded_png: Vec<u8>,
    pub png_digest: [u8; 32],
    pub source_emf_digest: [u8; 32],
}

#[inline]
fn linear_to_srgb_u8(x: f32) -> u8 {
    let c = x.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[inline]
fn linear_to_unorm_u8(x: f32) -> u8 {
    (x.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320u32 & mask);
        }
    }
    !crc
}

fn adler32(bytes: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65_521;
    let mut s1: u32 = 1;
    let mut s2: u32 = 0;
    for &b in bytes {
        s1 = (s1 + b as u32) % MOD_ADLER;
        s2 = (s2 + s1) % MOD_ADLER;
    }
    (s2 << 16) | s1
}

fn push_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let crc = crc32_ieee(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// Encode tightly packed `width * height * 4` RGBA8 bytes as a valid lossless PNG
/// using uncompressed zlib stored blocks (zero external encoder dependencies).
pub(crate) fn encode_rgba8_png_uncompressed(width: u32, height: u32, rgba8: &[u8]) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 {
        return Err("PNG dimensions must be non-zero".into());
    }
    let row_bytes = (width as usize)
        .checked_mul(4)
        .ok_or_else(|| "PNG row byte overflow".to_string())?;
    let expected = row_bytes
        .checked_mul(height as usize)
        .ok_or_else(|| "PNG buffer byte overflow".to_string())?;
    if rgba8.len() != expected {
        return Err(format!("PNG RGBA8 buffer mismatch: expected {expected}, got {}", rgba8.len()));
    }

    let raw_len = height as usize * (1 + row_bytes);
    let mut raw = Vec::with_capacity(raw_len);
    for y in 0..height as usize {
        raw.push(0); // filter type 0 (None)
        let off = y * row_bytes;
        raw.extend_from_slice(&rgba8[off..off + row_bytes]);
    }

    let mut zlib = Vec::with_capacity(2 + raw.len() + (raw.len() / 65_535 + 1) * 5 + 4);
    zlib.extend_from_slice(&[0x78, 0x01]); // zlib header: CM=8, CINFO=7, FCHECK valid
    let mut pos = 0usize;
    while pos < raw.len() {
        let remain = raw.len() - pos;
        let block_len = remain.min(65_535);
        let is_final = if pos + block_len == raw.len() { 1u8 } else { 0u8 };
        zlib.push(is_final);
        let len_u16 = block_len as u16;
        zlib.extend_from_slice(&len_u16.to_le_bytes());
        zlib.extend_from_slice(&(!len_u16).to_le_bytes());
        zlib.extend_from_slice(&raw[pos..pos + block_len]);
        pos += block_len;
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = Vec::with_capacity(8 + 25 + 12 + zlib.len() + 12);
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8; // bit depth
    ihdr[9] = 6; // color type RGBA
    ihdr[10] = 0; // compression deflate
    ihdr[11] = 0; // filter adaptive
    ihdr[12] = 0; // interlace none
    push_png_chunk(&mut png, b"IHDR", &ihdr);
    push_png_chunk(&mut png, b"IDAT", &zlib);
    push_png_chunk(&mut png, b"IEND", &[]);
    Ok(png)
}

/// Decode a `Q42EMF64` scientific electromagnetic field container into RGBA8 and lossless PNG.
///
/// For colour roles (`role == 0 || role == 3`), outputs sRGB-encoded RGBA8; for data roles
/// (`role == 1 || role == 2`), preserves linear values.
#[cfg(feature = "qualia-runtime")]
pub(crate) fn decode_emf_to_rgba(emf_bytes: &[u8], role: u8) -> Result<EmfRgbaTexture, String> {
    if emf_bytes.len() < 10 || &emf_bytes[..8] != EMF_MAGIC {
        return Err("EMF texture missing Q42EMF64 magic header (fail-closed)".into());
    }
    let version = u16::from_le_bytes([emf_bytes[8], emf_bytes[9]]);
    let loaded = if version >= 4 {
        qualia_core_db::render::portal_load_emf::decode_emf_scientific(emf_bytes)?
    } else {
        qualia_core_db::render::portal_emf_state::decode_emf64_display(emf_bytes)?
    };
    let [nx, ny, nz, _nt] = loaded.dimensions();
    let width = nx.max(1);
    let height = ny.max(1);
    let depth = nz.max(1);
    let plane_len = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| "EMF plane dimension overflow".to_string())?;
    let optical = loaded.optical_cells();
    let slice_z = depth / 2;
    let slice_base = (slice_z as usize).saturating_mul(plane_len);

    // Find peak irradiance across the selected slice (or fallback to 1.0 if unlit).
    let mut peak_i = 0.0_f64;
    for idx in 0..plane_len {
        let cell_idx = slice_base + idx;
        if let Some(cell) = optical.get(cell_idx) {
            if cell.valid && cell.stokes_i.is_finite() && cell.stokes_i > peak_i {
                peak_i = cell.stokes_i;
            }
        }
    }
    let inv_peak = if peak_i > 1.0e-12 { 1.0 / peak_i } else { 1.0 };
    let is_srgb_role = matches!(role, 0 | 3);
    let mut rgba8 = vec![0u8; plane_len * 4];
    for idx in 0..plane_len {
        let cell = optical.get(slice_base + idx);
        let Some(c) = cell.filter(|c| c.valid) else {
            continue;
        };
        let rgb = qualia_core_db::render::gpu::full_spectrum_sigma_to_linear_rgb(
            c.spectral_sigma as f32,
        );
        let intensity = if peak_i > 1.0e-12 {
            (c.stokes_i * inv_peak).clamp(0.0, 1.0) as f32
        } else {
            1.0
        };
        let (r_lin, g_lin, b_lin) = (rgb[0] * intensity, rgb[1] * intensity, rgb[2] * intensity);
        let alpha = (c.coherence.clamp(0.0, 1.0) * 255.0).round() as u8;
        let out = idx * 4;
        if is_srgb_role {
            rgba8[out] = linear_to_srgb_u8(r_lin);
            rgba8[out + 1] = linear_to_srgb_u8(g_lin);
            rgba8[out + 2] = linear_to_srgb_u8(b_lin);
        } else {
            rgba8[out] = linear_to_unorm_u8(r_lin);
            rgba8[out + 1] = linear_to_unorm_u8(g_lin);
            rgba8[out + 2] = linear_to_unorm_u8(b_lin);
        }
        rgba8[out + 3] = alpha;
    }

    let encoded_png = encode_rgba8_png_uncompressed(width, height, &rgba8)?;
    let png_digest: [u8; 32] = Sha256::digest(&encoded_png).into();
    let source_emf_digest: [u8; 32] = Sha256::digest(emf_bytes).into();
    EMF_RGBA_CONVERSIONS.fetch_add(1, Ordering::Relaxed);
    Ok(EmfRgbaTexture {
        width,
        height,
        rgba8,
        encoded_png,
        png_digest,
        source_emf_digest,
    })
}

#[cfg(not(feature = "qualia-runtime"))]
pub(crate) fn decode_emf_to_rgba(_emf_bytes: &[u8], _role: u8) -> Result<EmfRgbaTexture, String> {
    Err("EMF decoding requires qualia-runtime feature".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_mime_recognizes_q42emf64_magic() {
        assert_eq!(EMF_MAGIC, b"Q42EMF64");
        assert_eq!(EMF_MIME, "application/vnd.qualia.emf");
        assert!(b"Q42EMF64\x04\x00\x80\x00\x00\x00\x00\x00".starts_with(EMF_MAGIC));
    }

    #[test]
    fn encode_rgba8_png_emits_valid_signature_and_dimensions() {
        let rgba = [255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 128];
        let png = encode_rgba8_png_uncompressed(2, 2, &rgba).expect("encode 2x2 png");
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(u32::from_be_bytes([png[16], png[17], png[18], png[19]]), 2);
        assert_eq!(u32::from_be_bytes([png[20], png[21], png[22], png[23]]), 2);
        assert!(png.ends_with(b"IEND\xae\x42\x60\x82"));
    }

    #[test]
    fn decode_emf_rejects_truncated_and_bad_magic_fail_closed() {
        assert!(decode_emf_to_rgba(b"BADMAGIC1234", 0).is_err());
        assert!(decode_emf_to_rgba(b"Q42EMF64\x04\x00", 0).is_err());
    }

    #[cfg(feature = "qualia-runtime")]
    #[test]
    fn decode_live_acacia_dealbata_emf_if_present() {
        let p = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../eco-intent/acacia-dealbata/dist/acacia-dealbata-field.emf");
        if !p.is_file() {
            return;
        }
        let raw = std::fs::read(&p).expect("read acacia-dealbata-field.emf");
        let before = emf_rgba_conversions_count();
        let tex = decode_emf_to_rgba(&raw, 0).expect("decode acacia EMF -> RGBA8");
        assert!(tex.width > 0 && tex.height > 0);
        assert_eq!(tex.rgba8.len(), (tex.width * tex.height * 4) as usize);
        assert!(tex.encoded_png.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(emf_rgba_conversions_count() > before);
    }
}
