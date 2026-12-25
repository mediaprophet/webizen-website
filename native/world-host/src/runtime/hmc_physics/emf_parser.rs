//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::types::Q42_EMF_MAGIC;
use super::water_field::{EmfWaterBrickSample, ZoneWaterField};

pub(super) fn crc32c_castagnoli(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0x82F6_3B78 & mask);
        }
    }
    !crc
}

#[inline]
fn read_u16le(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

#[inline]
fn read_u32le(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

#[inline]
fn read_u64le(b: &[u8], off: usize) -> u64 {
    u64::from_le_bytes([
        b[off],
        b[off + 1],
        b[off + 2],
        b[off + 3],
        b[off + 4],
        b[off + 5],
        b[off + 6],
        b[off + 7],
    ])
}

#[inline]
fn read_f32le(b: &[u8], off: usize) -> f32 {
    f32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

#[inline]
fn read_f64le(b: &[u8], off: usize) -> f64 {
    f64::from_le_bytes([
        b[off],
        b[off + 1],
        b[off + 2],
        b[off + 3],
        b[off + 4],
        b[off + 5],
        b[off + 6],
        b[off + 7],
    ])
}

impl ZoneWaterField {
    /// Parse `water-and-grade.emf` (`Q42EMF64` v4 header + float bricks) and retain
    /// analytical Cotter River + `natural-pool` / `reed-bed-wetland` basin evaluation.
    pub fn from_emf_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 128 || bytes[..8] != Q42_EMF_MAGIC {
            return Err("Invalid Q42EMF64 magic or header shorter than 128 bytes".into());
        }
        let version = read_u16le(bytes, 8);
        let header_bytes = read_u16le(bytes, 10);
        let flags = read_u32le(bytes, 12);
        let file_bytes = read_u64le(bytes, 16);
        let directory_offset = read_u64le(bytes, 24);
        let brick_count = read_u32le(bytes, 32);
        let dir_entry_bytes = read_u16le(bytes, 36);
        let dir_schema_version = read_u16le(bytes, 38);
        let metadata_offset = read_u64le(bytes, 40);
        let metadata_len = read_u64le(bytes, 48);
        let stored_crc = read_u32le(bytes, 124);

        if version != 4
            || header_bytes != 128
            || (flags & !1) != 0
            || directory_offset != 128
            || dir_entry_bytes != 128
            || dir_schema_version != 1
            || brick_count == 0
            || brick_count > 4096
        {
            return Err(format!(
                "Unsupported Q42EMF64 v4 header fields (version={version}, hdr={header_bytes}, bricks={brick_count})"
            ));
        }

        if file_bytes > bytes.len() as u64 {
            return Err("Q42EMF64 file_bytes exceeds buffer length".into());
        }
        let dir_bytes = u64::from(brick_count)
            .checked_mul(128)
            .ok_or_else(|| "Q42EMF64 directory overflow".to_string())?;
        let expected_meta_start = 128u64
            .checked_add(dir_bytes)
            .ok_or_else(|| "Q42EMF64 metadata offset overflow".to_string())?;
        if metadata_offset != expected_meta_start
            || metadata_offset
                .checked_add(metadata_len)
                .ok_or_else(|| "Q42EMF64 metadata end overflow".to_string())?
                > file_bytes
        {
            return Err("Q42EMF64 metadata bounds invalid".into());
        }

        if stored_crc != 0 {
            let mut hdr_copy = [0u8; 128];
            hdr_copy.copy_from_slice(&bytes[..128]);
            hdr_copy[124..128].fill(0);
            let computed = crc32c_castagnoli(&hdr_copy);
            if computed != stored_crc {
                return Err(format!(
                    "Q42EMF64 header CRC-32C mismatch (stored {stored_crc:#010x}, computed {computed:#010x})"
                ));
            }
        }

        let mut samples = Vec::new();
        for idx in 0..(brick_count as usize) {
            let off = 128 + idx * 128;
            let row = &bytes[off..off + 128];
            let row_crc = read_u32le(row, 124);
            if row_crc != 0 {
                let mut row_copy = [0u8; 128];
                row_copy.copy_from_slice(row);
                row_copy[124..128].fill(0);
                let computed = crc32c_castagnoli(&row_copy);
                if computed != row_crc {
                    return Err(format!("Q42EMF64 directory entry {idx} CRC-32C mismatch"));
                }
            }
            let payload_offset = read_u64le(row, 40) as usize;
            let stored_bytes = read_u64le(row, 48) as usize;
            let record_count = read_u64le(row, 64) as usize;
            let stride = read_u32le(row, 72) as usize;
            let codec = read_u16le(row, 76);
            if codec != 0 || stride == 0 || record_count == 0 {
                continue;
            }
            let Some(payload_end) = payload_offset.checked_add(stored_bytes) else {
                continue;
            };
            if payload_end > bytes.len() || record_count.saturating_mul(stride) > stored_bytes {
                continue;
            }
            let payload = &bytes[payload_offset..payload_end];
            // Decode uncompressed float bricks (`stride == 24`: 6xf32, `stride == 48`: 6xf64, `stride == 16`: 4xf32).
            for rec_i in 0..record_count.min(16_384) {
                let r = &payload[rec_i * stride..(rec_i + 1) * stride];
                if stride == 24 {
                    let x = read_f32le(r, 0) as f64;
                    let z = read_f32le(r, 4) as f64;
                    let waterline_y = read_f32le(r, 8) as f64;
                    let grade_y = read_f32le(r, 12) as f64;
                    let fx = read_f32le(r, 16) as f64;
                    let fz = read_f32le(r, 20) as f64;
                    if [x, z, waterline_y, grade_y, fx, fz]
                        .iter()
                        .all(|v| v.is_finite())
                    {
                        samples.push(EmfWaterBrickSample {
                            x,
                            z,
                            waterline_y,
                            grade_y,
                            flow_xz: [fx, fz],
                            cell_radius_m: 3.0,
                        });
                    }
                } else if stride == 48 {
                    let x = read_f64le(r, 0);
                    let z = read_f64le(r, 8);
                    let waterline_y = read_f64le(r, 16);
                    let grade_y = read_f64le(r, 24);
                    let fx = read_f64le(r, 32);
                    let fz = read_f64le(r, 40);
                    if [x, z, waterline_y, grade_y, fx, fz]
                        .iter()
                        .all(|v| v.is_finite())
                    {
                        samples.push(EmfWaterBrickSample {
                            x,
                            z,
                            waterline_y,
                            grade_y,
                            flow_xz: [fx, fz],
                            cell_radius_m: 3.0,
                        });
                    }
                }
            }
        }

        Ok(Self {
            emf_verified: true,
            emf_version: version,
            emf_brick_count: brick_count,
            emf_samples: samples,
            basins: Vec::new(),
        })
    }
}
