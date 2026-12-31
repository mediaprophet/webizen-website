// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Fail-closed HTTP `206 Partial Content` ranged-slice digest, bounds, and header verifier
//! executed inside `webizen_worker_bg.wasm`.

use serde::Serialize;

use crate::decode::{
    crc32c, verify_sha256_fail_closed, MAGIC_10D, MAGIC_KTX2, MAGIC_QBDL, MAX_10D_SECTIONS,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RangedSliceInspection {
    pub verified_sha256: String,
    pub range_start: u64,
    pub range_end: u64,
    pub total_length: u64,
    pub slice_length: usize,
    pub bounds_valid: bool,
    pub is_head_slice: bool,
    pub detected_format: &'static str,
    pub header_validated: bool,
    pub crc32c: u32,
}

#[inline]
fn r_u16(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}

#[inline]
fn r_u32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

#[inline]
fn r_u64(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes([
        b[o], b[o + 1], b[o + 2], b[o + 3], b[o + 4], b[o + 5], b[o + 6], b[o + 7],
    ])
}

fn validate_head_header(slice: &[u8], total_length: u64) -> Result<(&'static str, bool), String> {
    if slice.len() >= 4 && slice[0..4] == MAGIC_10D {
        if slice.len() < 64 {
            return Ok(("10d", false));
        }
        let version = r_u16(slice, 4);
        if version != 1 && version != 2 {
            return Err(format!("Ranged .10d head slice has unsupported version {version}"));
        }
        if slice[18] != 0 || slice[19] != 0 {
            return Err("Ranged .10d head slice has non-zero pad0".into());
        }
        let table_offset = r_u32(slice, 56) as u64;
        let section_count = r_u32(slice, 60) as usize;
        if (table_offset == 0) != (section_count == 0) || section_count > MAX_10D_SECTIONS {
            return Err(format!(
                "Ranged .10d head slice invalid section table pointer ({table_offset}, {section_count})"
            ));
        }
        if section_count > 0 {
            let table_end = table_offset
                .checked_add((section_count as u64).saturating_mul(24))
                .ok_or_else(|| "Ranged .10d section table overflow".to_string())?;
            if table_offset < 64 || (total_length > 0 && table_end > total_length) {
                return Err("Ranged .10d section table extends beyond total_length".into());
            }
        }
        return Ok(("10d", true));
    }

    if slice.len() >= 4 && slice[0..4] == MAGIC_QBDL {
        if slice.len() < 64 {
            return Ok(("hmc", false));
        }
        let version = r_u16(slice, 4);
        if version != 1 {
            return Err(format!("Ranged .hmc (QBDL) head slice unsupported version {version}"));
        }
        if slice[40..64].iter().any(|&b| b != 0) {
            return Err("Ranged .hmc (QBDL) head slice has non-zero reserved bytes".into());
        }
        let declared_total = r_u64(slice, 28);
        if total_length > 0 && declared_total != total_length {
            return Err(format!(
                "Ranged .hmc (QBDL) total_length mismatch (header {declared_total} != HTTP {total_length})"
            ));
        }
        return Ok(("hmc", true));
    }

    if slice.len() >= 12 && slice[0..12] == MAGIC_KTX2 {
        if slice.len() < 80 {
            return Ok(("ktx2", false));
        }
        let pixel_width = r_u32(slice, 20);
        let face_count = r_u32(slice, 36);
        if pixel_width == 0 || (face_count != 1 && face_count != 6) {
            return Err("Ranged KTX2 head slice has invalid dimensions or faceCount".into());
        }
        return Ok(("ktx2", true));
    }

    if slice.len() >= 4 && &slice[0..3] == b"Q42" {
        let fmt = if slice.len() >= 6 && &slice[3..6] == b"EMF" {
            "emf"
        } else {
            "q42"
        };
        return Ok((fmt, slice.len() >= 8));
    }

    if slice.len() >= 4 && (&slice[0..4] == b"m64\0" || &slice[0..4] == b"e64\0") {
        return Ok(("m64", slice.len() >= 64));
    }

    if slice.len() >= 8 && &slice[0..8] == b"PMTiles\x03" {
        return Ok(("pmtiles", slice.len() >= 127));
    }

    if slice.len() >= 4 && &slice[0..4] == b"LASF" {
        return Ok(("las", slice.len() >= 227));
    }

    if slice.len() >= 4
        && (slice[0..4] == [0x49, 0x49, 0x2A, 0x00]
            || slice[0..4] == [0x4D, 0x4D, 0x00, 0x2A]
            || slice[0..4] == [0x49, 0x49, 0x2B, 0x00]
            || slice[0..4] == [0x4D, 0x4D, 0x00, 0x2B])
    {
        return Ok(("cog", slice.len() >= 8));
    }

    Ok(("binary", false))
}

/// Verify SHA-256 digest, HTTP `206` byte-range bounds, and (when `range_start == 0`) container
/// header invariants for a ranged slice inside `webizen_worker_bg.wasm`.
pub fn verify_and_inspect_ranged_slice_impl(
    slice: &[u8],
    expected_sha256: &str,
    range_start: u64,
    range_end: u64,
    total_length: u64,
) -> Result<RangedSliceInspection, String> {
    if slice.is_empty() {
        return Err("Ranged slice is empty (fail-closed)".into());
    }
    if range_end < range_start {
        return Err(format!(
            "Ranged slice bounds inverted ({range_start}..={range_end})"
        ));
    }
    let expected_len = range_end
        .checked_sub(range_start)
        .and_then(|d| d.checked_add(1))
        .ok_or_else(|| "Ranged slice span overflow".to_string())?;
    let actual_len = slice.len() as u64;
    if actual_len != expected_len {
        return Err(format!(
            "Ranged slice length mismatch (range expects {expected_len} bytes, got {actual_len})"
        ));
    }
    if total_length > 0 && range_end >= total_length {
        return Err(format!(
            "Ranged slice end {range_end} exceeds total_length {total_length}"
        ));
    }

    let verified_sha256 = verify_sha256_fail_closed(slice, expected_sha256)?;
    let is_head_slice = range_start == 0;
    let (detected_format, header_validated) = if is_head_slice {
        validate_head_header(slice, total_length)?
    } else {
        ("ranged-body-slice", false)
    };

    Ok(RangedSliceInspection {
        verified_sha256,
        range_start,
        range_end,
        total_length,
        slice_length: slice.len(),
        bounds_valid: true,
        is_head_slice,
        detected_format,
        header_validated,
        crc32c: crc32c(slice),
    })
}
