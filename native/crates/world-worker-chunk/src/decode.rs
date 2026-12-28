// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Pure-Rust worker-offload decoders & fail-closed SHA-256 verifiers for
//! `.10d` (`HOLO 0x0306` / `MID2` / `QuantizedMesh` / `Materials`), `.hmc` (`QBDL`),
//! and KTX2 v2.0 textures.

use core::fmt::Write as _;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const MAGIC_10D: [u8; 4] = *b"10d\0";
pub const MAGIC_QBDL: [u8; 4] = *b"QBDL";
pub const MAGIC_MID2: [u8; 4] = *b"MID2";
pub const MAGIC_HOLO: [u8; 4] = *b"HOLO";
pub const MAGIC_KTX2: [u8; 12] = *b"\xABKTX 20\xBB\r\n\x1A\n";
pub const FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE: u16 = 0x0306;
pub const MAX_10D_SECTIONS: usize = 1024;
pub const MAX_HMC_INDEX_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_KTX2_LEVELS: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SectionSummary {
    pub section_type: u8, pub section_name: &'static str, pub byte_offset: u32,
    pub byte_length: u32, pub element_count: u32, pub crc32c_valid: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HoloPhaseSummary {
    pub version: u16, pub holo_segment_count: u16, pub wavefield_count: u16,
    pub max_harmonic_order: u8, pub max_raymarch_steps: u8,
    pub proxy_aabb_min: [f32; 3], pub proxy_aabb_max: [f32; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MeshSummary {
    pub vertex_count: u32, pub triangle_count: u32, pub u16_indices: bool,
    pub bounds_min: [f32; 3], pub bounds_max: [f32; 3],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaterialSummary {
    pub format_tag: String, pub version: u16, pub material_count: u32,
    pub submesh_range_count: u32, pub record_size: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TenDInspection {
    pub verified_sha256: String, pub byte_length: usize, pub version: u16, pub flags: u16,
    pub section_count: usize, pub sections: Vec<SectionSummary>, pub has_mid2: bool,
    pub has_holo_0306: bool, pub mid2_field_kinds: Vec<u16>,
    pub holo_header: Option<HoloPhaseSummary>, pub mesh: Option<MeshSummary>,
    pub materials: Option<MaterialSummary>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HmcEntrySummary {
    pub key: String, pub kind: String, pub offset: u64, pub length: u64, pub sha256_hex: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HmcInspection {
    pub verified_sha256: String, pub format: &'static str, pub version: u16, pub flags: u16,
    pub total_length: u64, pub entry_count: u32, pub crc32c_valid: bool,
    pub all_entries_sha256_valid: bool, pub entries: Vec<HmcEntrySummary>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ktx2LevelSummary {
    pub level_index: usize, pub byte_offset: u64, pub byte_length: u64,
    pub uncompressed_byte_length: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Ktx2Inspection {
    pub byte_length: usize, pub vk_format: u32, pub type_size: u32,
    pub pixel_width: u32, pub pixel_height: u32, pub pixel_depth: u32,
    pub layer_count: u32, pub face_count: u32, pub level_count: u32,
    pub supercompression_scheme: u32, pub supercompression_name: &'static str,
    pub dfd_byte_length: u32, pub kvd_byte_length: u32, pub sgd_byte_length: u64,
    pub levels: Vec<Ktx2LevelSummary>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WorkerChunkInfo {
    pub chunk: &'static str, pub wasm_name: &'static str, pub version: &'static str,
    pub supports_worker_global_scope: bool, pub supports_main_thread_fallback: bool,
    pub formats: &'static [&'static str],
}

#[derive(Deserialize)]
struct RawQbdlEntry { key: String, kind: String, offset: u64, length: u64, sha256: Vec<u8> }

#[inline] fn r_u16(b: &[u8], o: usize) -> u16 { u16::from_le_bytes([b[o], b[o + 1]]) }
#[inline] fn r_u32(b: &[u8], o: usize) -> u32 { u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }
#[inline] fn r_u64(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3], b[o + 4], b[o + 5], b[o + 6], b[o + 7]])
}
#[inline] fn r_f32_3(b: &[u8], o: usize) -> [f32; 3] {
    [
        f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]),
        f32::from_le_bytes([b[o + 4], b[o + 5], b[o + 6], b[o + 7]]),
        f32::from_le_bytes([b[o + 8], b[o + 9], b[o + 10], b[o + 11]]),
    ]
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes { let _ = write!(&mut s, "{b:02x}"); }
    s
}

/// Compute lowercase hex SHA-256 digest of `raw`.
pub fn sha256_hex(raw: &[u8]) -> String { hex_encode(Sha256::digest(raw).as_slice()) }

/// Fail-closed SHA-256 verification rejecting empty, malformed, all-zero, or mismatched digests.
pub fn verify_sha256_fail_closed(raw: &[u8], expected_sha256: &str) -> Result<String, String> {
    let expected = expected_sha256.trim().to_ascii_lowercase();
    if expected.len() != 64 || !expected.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return Err("Expected SHA-256 digest must be 64 hexadecimal characters (fail-closed)".into());
    }
    if expected.bytes().all(|b| b == b'0') {
        return Err("All-zero SHA-256 digest is forbidden (fail-closed)".into());
    }
    let actual = sha256_hex(raw);
    let diff = expected.as_bytes().iter().zip(actual.as_bytes()).fold(0u8, |acc, (a, b)| acc | (a ^ b));
    if diff != 0 {
        return Err(format!("SHA-256 digest mismatch (expected {expected}, got {actual})"));
    }
    Ok(actual)
}

/// Castagnoli CRC-32C incremental update (`0x82F63B78`, matching `qualia-core-db`).
pub fn crc32c_update(mut crc: u32, data: &[u8]) -> u32 {
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 { crc = (crc >> 1) ^ (0x82F6_3B78 & 0u32.wrapping_sub(crc & 1)); }
    }
    crc
}

/// One-shot Castagnoli CRC-32C checksum.
pub fn crc32c(data: &[u8]) -> u32 { !crc32c_update(0xFFFF_FFFF, data) }

fn section_type_name(tag: u8) -> &'static str {
    match tag {
        1 => "QuantizedMesh", 2 => "Tensor10DNodes", 3 => "Reconstruction",
        7 => "ProvenanceSidecar", 8 => "FieldSidecar", 9 => "CorrespondenceMap",
        10 => "Topology", 11 => "SpatialIndex", 12 => "SurfaceReading",
        13 => "Materials", 14 => "TextureCoordinates", 15 => "ManifoldIdentityV2",
        16 => "SkeletalAnimation", 17 => "EntityOntology", 18 => "ProceduralSynthesis",
        19 => "ImpostorAtlas", 20 => "HierarchicalSurfels", 21 => "HyperspectralCube",
        22 => "VoxelLattice", 23 => "ClusterDag", 24 => "SignedDistanceBrick",
        _ => "Unknown",
    }
}

fn parse_mesh_summary(sec: &[u8]) -> Result<MeshSummary, String> {
    if sec.len() < 40 { return Err("10d QuantizedMesh section truncated (< 40 bytes)".into()); }
    let flags = r_u16(sec, 0);
    if r_u16(sec, 2) != 0 || r_u32(sec, 36) != 0 {
        return Err("10d QuantizedMesh reserved fields must be zero".into());
    }
    let (vertex_count, triangle_count) = (r_u32(sec, 4), r_u32(sec, 8));
    let u16_indices = (flags & 0x0001) != 0;
    let idx_stride = if u16_indices { 6usize } else { 12usize };
    let need = 40usize
        .checked_add((vertex_count as usize).saturating_mul(6))
        .and_then(|n| n.checked_add((triangle_count as usize).saturating_mul(idx_stride)))
        .ok_or_else(|| "10d QuantizedMesh payload length overflow".to_string())?;
    if sec.len() < need {
        return Err(format!("10d QuantizedMesh payload truncated ({} < {need} bytes)", sec.len()));
    }
    Ok(MeshSummary {
        vertex_count, triangle_count, u16_indices,
        bounds_min: r_f32_3(sec, 12), bounds_max: r_f32_3(sec, 24),
    })
}

fn parse_material_summary(sec: &[u8]) -> Result<MaterialSummary, String> {
    if sec.len() < 24 { return Err("10d Materials section truncated (< 24 bytes)".into()); }
    let tag = &sec[0..4];
    if !matches!(tag, b"MAT1" | b"MAT2" | b"MAT3" | b"MAT4" | b"MAT5") {
        return Err("10d Materials section has invalid magic tag".into());
    }
    Ok(MaterialSummary {
        format_tag: String::from_utf8_lossy(tag).into_owned(),
        version: r_u16(sec, 4), material_count: r_u32(sec, 8),
        submesh_range_count: r_u32(sec, 12), record_size: r_u32(sec, 16),
    })
}

fn parse_holo_header(slice: &[u8]) -> Result<HoloPhaseSummary, String> {
    if slice.len() < 64 || slice[0..4] != MAGIC_HOLO {
        return Err("10d HOLO 0x0306 payload missing valid 64-byte HOLO header".into());
    }
    let stored_payload_crc = r_u32(slice, 56);
    let stored_header_crc = r_u32(slice, 60);
    let actual_header_crc = crc32c(&slice[..60]);
    if actual_header_crc != stored_header_crc {
        return Err(format!(
            "10d HOLO 0x0306 header_crc32c mismatch (expected {stored_header_crc:#010x}, got {actual_header_crc:#010x})"
        ));
    }
    let max_raymarch_steps = slice[13];
    if max_raymarch_steps == 0 || max_raymarch_steps > 32 {
        return Err(format!("10d HOLO 0x0306 max_raymarch_steps {max_raymarch_steps} out of 1..=32"));
    }
    let holo_segment_count = r_u16(slice, 8);
    let wavefield_count = r_u16(slice, 10);
    let expected_len = 64usize
        .checked_add((usize::from(holo_segment_count) + usize::from(wavefield_count)) * 64)
        .ok_or_else(|| "10d HOLO 0x0306 payload length overflow".to_string())?;
    if slice.len() < expected_len {
        return Err(format!(
            "10d HOLO 0x0306 payload truncated ({} < {expected_len} bytes)",
            slice.len()
        ));
    }
    let actual_payload_crc = crc32c(&slice[64..expected_len]);
    if actual_payload_crc != stored_payload_crc {
        return Err(format!(
            "10d HOLO 0x0306 payload_crc32c mismatch (expected {stored_payload_crc:#010x}, got {actual_payload_crc:#010x})"
        ));
    }
    Ok(HoloPhaseSummary {
        version: r_u16(slice, 4), holo_segment_count, wavefield_count,
        max_harmonic_order: slice[12], max_raymarch_steps,
        proxy_aabb_min: r_f32_3(slice, 16), proxy_aabb_max: r_f32_3(slice, 28),
    })
}

/// Fail-closed SHA-256 verification and structural `.10d` header/section inspection.
pub fn verify_and_inspect_10d_impl(raw: &[u8], expected_sha256: &str) -> Result<TenDInspection, String> {
    let verified_sha256 = verify_sha256_fail_closed(raw, expected_sha256)?;
    if raw.len() < 64 || raw[0..4] != MAGIC_10D {
        return Err("Invalid .10d container header (expected 64+ bytes and magic '10d\\0')".into());
    }
    let version = r_u16(raw, 4);
    if version != 1 && version != 2 { return Err(format!("Unsupported .10d version {version}")); }
    if raw[18] != 0 || raw[19] != 0 { return Err("Invalid .10d header: non-zero pad0".into()); }
    let stored_hdr_crc = r_u32(raw, 52);
    let actual_hdr_crc = !crc32c_update(
        crc32c_update(crc32c_update(0xFFFF_FFFF, &raw[..52]), &[0u8; 4]),
        &raw[56..],
    );
    if actual_hdr_crc != stored_hdr_crc {
        return Err(format!(
            ".10d whole-file header_crc32c mismatch (expected {stored_hdr_crc:#010x}, got {actual_hdr_crc:#010x})"
        ));
    }
    let flags = r_u16(raw, 6);
    let (table_offset, section_count) = (r_u32(raw, 56) as usize, r_u32(raw, 60) as usize);
    if (table_offset == 0) != (section_count == 0) || section_count > MAX_10D_SECTIONS {
        return Err(format!("Invalid .10d section table pointer ({table_offset}, {section_count})"));
    }
    let table_end = section_count.checked_mul(24).and_then(|n| table_offset.checked_add(n))
        .ok_or_else(|| "10d section table overflow".to_string())?;
    if section_count > 0 && (table_offset < 64 || table_end > raw.len()) {
        return Err("10d section table extends out of file bounds".into());
    }

    let mut sections = Vec::with_capacity(section_count);
    let mut section_slices: Vec<(u8, &[u8])> = Vec::with_capacity(section_count);
    let (mut mesh, mut materials, mut mid2_slice) = (None, None, None);

    for i in 0..section_count {
        let pos = table_offset + i * 24;
        let (sec_type, align_tier) = (raw[pos], raw[pos + 1]);
        if r_u16(raw, pos + 2) != 0 { return Err(format!("10d section {i} non-zero reserved16")); }
        let align = match align_tier {
            0 => 1usize, 1 => 4, 2 => 16, 3 => 64,
            _ => return Err(format!("10d section {i} invalid alignment tier {align_tier}")),
        };
        let (off, len) = (r_u32(raw, pos + 4) as usize, r_u32(raw, pos + 8) as usize);
        let (elem_count, expected_crc) = (r_u32(raw, pos + 16), r_u32(raw, pos + 20));
        if off % align != 0 { return Err(format!("10d section {i} offset {off} misaligned")); }
        let end = off.checked_add(len).ok_or_else(|| format!("10d section {i} overflow"))?;
        let slice = raw.get(off..end).ok_or_else(|| format!("10d section {i} out of bounds"))?;
        if crc32c(slice) != expected_crc {
            return Err(format!("10d section {i} (type {sec_type}) CRC-32C mismatch"));
        }
        match sec_type {
            1 => mesh = Some(parse_mesh_summary(slice)?),
            13 => materials = Some(parse_material_summary(slice)?),
            15 => mid2_slice = Some(slice),
            _ => {}
        }
        section_slices.push((sec_type, slice));
        sections.push(SectionSummary {
            section_type: sec_type, section_name: section_type_name(sec_type),
            byte_offset: off as u32, byte_length: len as u32,
            element_count: elem_count, crc32c_valid: true,
        });
    }

    let (mut has_mid2, mut has_holo_0306, mut mid2_field_kinds, mut holo_header) =
        (false, false, Vec::new(), None);
    if let Some(mid2) = mid2_slice {
        if mid2.len() < 112 || mid2[0..4] != MAGIC_MID2 || r_u16(mid2, 4) != 2 {
            return Err("10d MID2 section has invalid header or version".into());
        }
        has_mid2 = true;
        let field_count = r_u16(mid2, 12) as usize;
        if mid2.len() < 112 + field_count * 48 { return Err("10d MID2 table truncated".into()); }
        for idx in 0..field_count {
            let rec = &mid2[112 + idx * 48..112 + (idx + 1) * 48];
            let kind = r_u16(rec, 8);
            mid2_field_kinds.push(kind);
            if kind == FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE {
                has_holo_0306 = true;
                let target_sec = r_u32(rec, 20) as u8;
                let p_off = usize::try_from(r_u64(rec, 28)).map_err(|_| "10d HOLO offset overflow")?;
                let p_len = usize::try_from(r_u64(rec, 36)).map_err(|_| "10d HOLO length overflow")?;
                let (_, sec_bytes) = section_slices.iter().find(|(ty, _)| *ty == target_sec)
                    .ok_or_else(|| format!("10d HOLO 0x0306 missing target section {target_sec}"))?;
                let p_end = p_off.checked_add(p_len).ok_or_else(|| "10d HOLO range overflow")?;
                let holo_slice = sec_bytes.get(p_off..p_end)
                    .ok_or_else(|| "10d HOLO 0x0306 range out of target section bounds")?;
                holo_header = Some(parse_holo_header(holo_slice)?);
            }
        }
    }

    Ok(TenDInspection {
        verified_sha256, byte_length: raw.len(), version, flags, section_count, sections,
        has_mid2, has_holo_0306, mid2_field_kinds, holo_header, mesh, materials,
    })
}

/// Fail-closed SHA-256 verification and `.hmc` (`QBDL`) manifest/entry validation.
pub fn verify_and_inspect_hmc_impl(raw: &[u8], expected_sha256: &str) -> Result<HmcInspection, String> {
    let verified_sha256 = verify_sha256_fail_closed(raw, expected_sha256)?;
    if raw.len() < 64 || raw[0..4] != MAGIC_QBDL {
        return Err("Invalid .hmc header (expected 64+ bytes and magic 'QBDL')".into());
    }
    let version = r_u16(raw, 4);
    if version != 1 { return Err(format!("Unsupported .hmc (QBDL) version {version}")); }
    if raw[40..64].iter().any(|&b| b != 0) {
        return Err("Invalid .hmc (QBDL) header: non-zero reserved bytes".into());
    }
    let (flags, entry_count) = (r_u16(raw, 6), r_u32(raw, 8));
    let (index_offset, index_length, total_length) = (r_u64(raw, 12), r_u64(raw, 20), r_u64(raw, 28));
    let stored_crc = r_u32(raw, 36);
    if total_length as usize != raw.len() {
        return Err(format!(".hmc length mismatch: header {total_length}, got {}", raw.len()));
    }
    let crc = crc32c_update(crc32c_update(crc32c_update(0xFFFF_FFFF, &raw[..36]), &[0u8; 4]), &raw[40..]);
    if !crc != stored_crc {
        return Err(format!(".hmc CRC-32C mismatch (expected {stored_crc:#010x}, got {:#010x})", !crc));
    }
    let idx_off = usize::try_from(index_offset).map_err(|_| ".hmc index_offset overflow")?;
    let idx_len = usize::try_from(index_length).map_err(|_| ".hmc index_length overflow")?;
    if idx_off < 64 || idx_len > MAX_HMC_INDEX_BYTES {
        return Err(".hmc index offset/length invalid".into());
    }
    let idx_end = idx_off.checked_add(idx_len).ok_or_else(|| ".hmc index range overflow")?;
    let idx_slice = raw.get(idx_off..idx_end).ok_or_else(|| ".hmc CBOR index out of bounds")?;
    let raw_entries: Vec<RawQbdlEntry> = ciborium::from_reader(idx_slice)
        .map_err(|e| format!(".hmc CBOR directory decode failed: {e}"))?;
    if raw_entries.len() != entry_count as usize {
        return Err(format!(".hmc entry count mismatch: header {entry_count}, got {}", raw_entries.len()));
    }
    let align: u64 = if (flags & 0x0001) != 0 { 4096 } else { 64 };
    let mut entries = Vec::with_capacity(raw_entries.len());
    let mut seen_keys = std::collections::BTreeSet::new();
    let mut spans: Vec<(usize, usize)> = Vec::with_capacity(raw_entries.len());
    for entry in raw_entries {
        if entry.key.is_empty() { return Err(".hmc entry has empty logical key".into()); }
        if !seen_keys.insert(entry.key.clone()) {
            return Err(format!(".hmc duplicate entry key '{}' (fail-closed)", entry.key));
        }
        if entry.offset % align != 0 { return Err(format!(".hmc entry '{}' misaligned", entry.key)); }
        let e_off = usize::try_from(entry.offset).map_err(|_| ".hmc entry offset overflow")?;
        if e_off < 64 {
            return Err(format!(".hmc entry '{}' overlaps 64-byte QBDL header (offset {e_off})", entry.key));
        }
        let e_len = usize::try_from(entry.length).map_err(|_| ".hmc entry length overflow")?;
        let e_end = e_off.checked_add(e_len).ok_or_else(|| ".hmc entry end overflow")?;
        if e_end > idx_off { return Err(format!(".hmc entry '{}' past index_offset", entry.key)); }
        if entry.sha256.len() != 32 || Sha256::digest(&raw[e_off..e_end]).as_slice() != entry.sha256.as_slice() {
            return Err(format!(".hmc entry '{}' SHA-256 verification failed", entry.key));
        }
        spans.push((e_off, e_end));
        entries.push(HmcEntrySummary {
            key: entry.key, kind: entry.kind, offset: entry.offset,
            length: entry.length, sha256_hex: hex_encode(&entry.sha256),
        });
    }
    spans.sort_unstable_by_key(|&(start, _)| start);
    for pair in spans.windows(2) {
        if pair[0].1 > pair[1].0 {
            return Err(format!(
                ".hmc overlapping entry byte ranges ({}..{} overlaps {}..{})",
                pair[0].0, pair[0].1, pair[1].0, pair[1].1
            ));
        }
    }
    Ok(HmcInspection {
        verified_sha256, format: "QBDL", version, flags, total_length, entry_count,
        crc32c_valid: true, all_entries_sha256_valid: true, entries,
    })
}

/// Inspect a Khronos KTX 2.0 header, supercompression scheme, and mip level index.
pub fn inspect_ktx2_impl(raw: &[u8]) -> Result<Ktx2Inspection, String> {
    if raw.len() < 80 || raw[0..12] != MAGIC_KTX2 {
        return Err("Invalid KTX2 container (expected 80+ bytes and KTX 20 identifier)".into());
    }
    let (vk_format, type_size) = (r_u32(raw, 12), r_u32(raw, 16));
    let (pixel_width, pixel_height, pixel_depth) = (r_u32(raw, 20), r_u32(raw, 24), r_u32(raw, 28));
    let (layer_count, face_count, level_count) = (r_u32(raw, 32), r_u32(raw, 36), r_u32(raw, 40));
    let supercompression_scheme = r_u32(raw, 44);
    if pixel_width == 0 { return Err("Invalid KTX2 header: pixelWidth must be > 0".into()); }
    if face_count != 1 && face_count != 6 {
        return Err(format!("Invalid KTX2 faceCount {face_count} (expected 1 or 6)"));
    }
    let supercompression_name = match supercompression_scheme {
        0 => "none", 1 => "basis-lz", 2 => "zstandard", 3 => "zlib",
        _ => return Err(format!("Unsupported KTX2 supercompressionScheme {supercompression_scheme}")),
    };
    let (dfd_off, dfd_len) = (r_u32(raw, 48) as usize, r_u32(raw, 52) as usize);
    let (kvd_off, kvd_len) = (r_u32(raw, 56) as usize, r_u32(raw, 60) as usize);
    let sgd_off = usize::try_from(r_u64(raw, 64)).map_err(|_| "KTX2 sgd offset overflow")?;
    let sgd_len = usize::try_from(r_u64(raw, 72)).map_err(|_| "KTX2 sgd length overflow")?;
    for (label, off, len) in [("DFD", dfd_off, dfd_len), ("KVD", kvd_off, kvd_len), ("SGD", sgd_off, sgd_len)] {
        if len > 0 && off.checked_add(len).is_none_or(|end| end > raw.len()) {
            return Err(format!("KTX2 {label} range ({off}..+{len}) out of bounds"));
        }
    }
    let num_levels = (level_count as usize).max(1);
    if num_levels > MAX_KTX2_LEVELS || 80 + num_levels * 24 > raw.len() {
        return Err("KTX2 level index table invalid or truncated".into());
    }
    let mut levels = Vec::with_capacity(num_levels);
    for idx in 0..num_levels {
        let pos = 80 + idx * 24;
        let (byte_offset, byte_length, uncompressed_byte_length) =
            (r_u64(raw, pos), r_u64(raw, pos + 8), r_u64(raw, pos + 16));
        let off = usize::try_from(byte_offset).map_err(|_| "KTX2 level offset overflow")?;
        let len = usize::try_from(byte_length).map_err(|_| "KTX2 level length overflow")?;
        if off.checked_add(len).is_none_or(|end| end > raw.len()) {
            return Err(format!("KTX2 level {idx} range out of bounds"));
        }
        levels.push(Ktx2LevelSummary { level_index: idx, byte_offset, byte_length, uncompressed_byte_length });
    }
    Ok(Ktx2Inspection {
        byte_length: raw.len(), vk_format, type_size, pixel_width, pixel_height, pixel_depth,
        layer_count, face_count, level_count, supercompression_scheme, supercompression_name,
        dfd_byte_length: dfd_len as u32, kvd_byte_length: kvd_len as u32,
        sgd_byte_length: sgd_len as u64, levels,
    })
}

/// Static descriptor for `webizen_worker_bg.wasm`.
pub const fn worker_chunk_info_data() -> WorkerChunkInfo {
    WorkerChunkInfo {
        chunk: "worker", wasm_name: "webizen_worker_bg.wasm", version: env!("CARGO_PKG_VERSION"),
        supports_worker_global_scope: true, supports_main_thread_fallback: true,
        formats: &["10d-v2-holo-0306", "hmc-qbdl-cbor", "ktx2-v2"],
    }
}
