// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Pure-Rust unit tests for `world-worker-chunk`: `.10d` `HOLO 0x0306` + mesh + material
//! inspection, `.hmc` (`QBDL`) validation, KTX2 inspection, and fail-closed SHA-256 tamper rejection.

use super::decode::*;
use serde::Serialize;
use sha2::{Digest, Sha256};

#[derive(Serialize)]
struct TestQbdlEntry {
    key: String,
    kind: String,
    offset: u64,
    length: u64,
    sha256: Vec<u8>,
}

fn align_up(n: usize, align: usize) -> usize {
    (n + align - 1) & !(align - 1)
}

fn build_synthetic_10d_with_holo_mesh_materials() -> Vec<u8> {
    // 1. QuantizedMesh payload (40B header + 3 verts*6B + 1 tri*6B = 64B)
    let mut mesh = vec![0u8; 64];
    mesh[0..2].copy_from_slice(&1u16.to_le_bytes()); // FLAG_U16_INDICES
    mesh[4..8].copy_from_slice(&3u32.to_le_bytes()); // 3 vertices
    mesh[8..12].copy_from_slice(&1u32.to_le_bytes()); // 1 triangle
    mesh[24..28].copy_from_slice(&1.0f32.to_le_bytes()); // max.x = 1.0
    mesh[28..32].copy_from_slice(&2.0f32.to_le_bytes()); // max.y = 2.0
    mesh[32..36].copy_from_slice(&3.0f32.to_le_bytes()); // max.z = 3.0

    // 2. FieldSidecar payload containing 64-byte HOLO header
    let mut holo = vec![0u8; 64];
    holo[0..4].copy_from_slice(&MAGIC_HOLO);
    holo[4..6].copy_from_slice(&1u16.to_le_bytes()); // version 1
    holo[8..10].copy_from_slice(&2u16.to_le_bytes()); // holo_segment_count
    holo[10..12].copy_from_slice(&1u16.to_le_bytes()); // wavefield_count
    holo[12] = 6; // max_harmonic_order
    holo[13] = 24; // max_raymarch_steps <= 32
    holo[28..32].copy_from_slice(&5.0f32.to_le_bytes()); // proxy_aabb_max.x

    // 3. Materials payload (24-byte MAT4 header)
    let mut mats = vec![0u8; 24];
    mats[0..4].copy_from_slice(b"MAT4");
    mats[4..6].copy_from_slice(&4u16.to_le_bytes());
    mats[8..12].copy_from_slice(&1u32.to_le_bytes());
    mats[12..16].copy_from_slice(&1u32.to_le_bytes());
    mats[16..20].copy_from_slice(&464u32.to_le_bytes());

    // 4. MID2 payload (112B header + 1 * 48B TypedFieldRecord pointing to HOLO 0x0306 in section 8)
    let mut mid2 = vec![0u8; 112 + 48];
    mid2[0..4].copy_from_slice(&MAGIC_MID2);
    mid2[4..6].copy_from_slice(&2u16.to_le_bytes()); // version 2
    mid2[6..8].copy_from_slice(&112u16.to_le_bytes());
    mid2[8..12].copy_from_slice(&((112 + 48) as u32).to_le_bytes());
    mid2[12..14].copy_from_slice(&1u16.to_le_bytes()); // 1 field
    mid2[14] = 10;
    mid2[112..120].copy_from_slice(&1u64.to_le_bytes()); // field_id
    mid2[120..122].copy_from_slice(&FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE.to_le_bytes());
    mid2[132..136].copy_from_slice(&8u32.to_le_bytes()); // FieldSidecar section_id = 8
    mid2[140..148].copy_from_slice(&0u64.to_le_bytes()); // payload_offset = 0
    mid2[148..156].copy_from_slice(&(holo.len() as u64).to_le_bytes());

    let sections: [(u8, &[u8]); 4] = [(1, &mesh), (8, &holo), (13, &mats), (15, &mid2)];
    let table_offset = 64usize;
    let mut out = vec![0u8; table_offset + sections.len() * 24];
    out[0..4].copy_from_slice(&MAGIC_10D);
    out[4..6].copy_from_slice(&2u16.to_le_bytes());
    out[6..8].copy_from_slice(&1u16.to_le_bytes());
    out[56..60].copy_from_slice(&(table_offset as u32).to_le_bytes());
    out[60..64].copy_from_slice(&(sections.len() as u32).to_le_bytes());

    for (idx, (sec_type, payload)) in sections.iter().enumerate() {
        let aligned_off = align_up(out.len(), 64);
        out.resize(aligned_off, 0);
        out.extend_from_slice(payload);
        let pos = table_offset + idx * 24;
        out[pos] = *sec_type;
        out[pos + 1] = 3; // Page (64B) alignment
        out[pos + 4..pos + 8].copy_from_slice(&(aligned_off as u32).to_le_bytes());
        out[pos + 8..pos + 12].copy_from_slice(&(payload.len() as u32).to_le_bytes());
        out[pos + 20..pos + 24].copy_from_slice(&crc32c(payload).to_le_bytes());
    }
    out
}

fn build_synthetic_qbdl_hmc(entry_bytes: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; 64];
    let payload_off = 64u64;
    out.extend_from_slice(entry_bytes);
    let idx_off = align_up(out.len(), 64);
    out.resize(idx_off, 0);

    let entries = vec![TestQbdlEntry {
        key: "scene/cotter.10d".into(),
        kind: "10d".into(),
        offset: payload_off,
        length: entry_bytes.len() as u64,
        sha256: Sha256::digest(entry_bytes).to_vec(),
    }];
    let mut cbor = Vec::new();
    ciborium::into_writer(&entries, &mut cbor).expect("encode CBOR index");
    let idx_len = cbor.len() as u64;
    out.extend_from_slice(&cbor);

    let total_len = out.len() as u64;
    out[0..4].copy_from_slice(&MAGIC_QBDL);
    out[4..6].copy_from_slice(&1u16.to_le_bytes());
    out[8..12].copy_from_slice(&1u32.to_le_bytes());
    out[12..20].copy_from_slice(&(idx_off as u64).to_le_bytes());
    out[20..28].copy_from_slice(&idx_len.to_le_bytes());
    out[28..36].copy_from_slice(&total_len.to_le_bytes());
    let crc = crc32c(&out);
    out[36..40].copy_from_slice(&crc.to_le_bytes());
    out
}

#[test]
fn crc32c_matches_rfc3720_check_value() {
    assert_eq!(crc32c(b"123456789"), 0xE306_9283);
}

#[test]
fn verifies_and_inspects_10d_and_rejects_tampered_sha256() {
    let raw = build_synthetic_10d_with_holo_mesh_materials();
    let digest = sha256_hex(&raw);

    let info = verify_and_inspect_10d_impl(&raw, &digest).expect("valid 10d inspect");
    assert_eq!(info.verified_sha256, digest);
    assert_eq!(info.version, 2);
    assert_eq!(info.section_count, 4);
    assert!(info.has_mid2);
    assert!(info.has_holo_0306);
    let holo = info.holo_header.expect("HOLO header decoded");
    assert_eq!(holo.holo_segment_count, 2);
    assert_eq!(holo.wavefield_count, 1);
    assert_eq!(holo.max_raymarch_steps, 24);
    let mesh = info.mesh.expect("mesh summary decoded");
    assert_eq!(mesh.vertex_count, 3);
    assert_eq!(mesh.triangle_count, 1);
    let mats = info.materials.expect("material summary decoded");
    assert_eq!(mats.format_tag, "MAT4");
    assert_eq!(mats.material_count, 1);

    // Tampered byte MUST fail closed against original digest
    let mut tampered = raw.clone();
    tampered[64] ^= 0xFF;
    assert!(verify_and_inspect_10d_impl(&tampered, &digest).is_err());

    // All-zero or malformed expected SHA-256 MUST fail closed
    assert!(verify_and_inspect_10d_impl(&raw, &"0".repeat(64)).is_err());
    assert!(verify_and_inspect_10d_impl(&raw, "not-a-digest").is_err());
}

#[test]
fn verifies_and_inspects_hmc_qbdl_and_rejects_tamper() {
    let inner_10d = build_synthetic_10d_with_holo_mesh_materials();
    let hmc = build_synthetic_qbdl_hmc(&inner_10d);
    let digest = sha256_hex(&hmc);

    let info = verify_and_inspect_hmc_impl(&hmc, &digest).expect("valid QBDL HMC inspect");
    assert_eq!(info.format, "QBDL");
    assert_eq!(info.entry_count, 1);
    assert!(info.crc32c_valid);
    assert!(info.all_entries_sha256_valid);
    assert_eq!(info.entries[0].key, "scene/cotter.10d");

    // Tampered payload byte MUST fail closed even if caller re-hashes outer file (CRC & entry SHA fail)
    let mut tampered = hmc.clone();
    tampered[64] ^= 0x01;
    assert!(verify_and_inspect_hmc_impl(&tampered, &digest).is_err());
    let rehashed = sha256_hex(&tampered);
    assert!(verify_and_inspect_hmc_impl(&tampered, &rehashed).is_err());
}

#[test]
fn inspects_ktx2_header_supercompression_and_levels() {
    // 80B header + 2 * 24B level index + 32B level data = 160B
    let mut raw = vec![0u8; 160];
    raw[0..12].copy_from_slice(&MAGIC_KTX2);
    raw[12..16].copy_from_slice(&141u32.to_le_bytes()); // VK_FORMAT_BC7_SRGB_BLOCK
    raw[16..20].copy_from_slice(&1u32.to_le_bytes());
    raw[20..24].copy_from_slice(&512u32.to_le_bytes()); // width
    raw[24..28].copy_from_slice(&512u32.to_le_bytes()); // height
    raw[36..40].copy_from_slice(&1u32.to_le_bytes()); // face_count = 1
    raw[40..44].copy_from_slice(&2u32.to_le_bytes()); // level_count = 2
    raw[44..48].copy_from_slice(&2u32.to_le_bytes()); // Zstandard supercompression
    // Level 0: offset 128, len 16
    raw[80..88].copy_from_slice(&128u64.to_le_bytes());
    raw[88..96].copy_from_slice(&16u64.to_le_bytes());
    raw[96..104].copy_from_slice(&64u64.to_le_bytes());
    // Level 1: offset 144, len 16
    raw[104..112].copy_from_slice(&144u64.to_le_bytes());
    raw[112..120].copy_from_slice(&16u64.to_le_bytes());
    raw[120..128].copy_from_slice(&32u64.to_le_bytes());

    let info = inspect_ktx2_impl(&raw).expect("valid KTX2 inspect");
    assert_eq!(info.pixel_width, 512);
    assert_eq!(info.pixel_height, 512);
    assert_eq!(info.supercompression_scheme, 2);
    assert_eq!(info.supercompression_name, "zstandard");
    assert_eq!(info.levels.len(), 2);

    // Reject bad magic
    assert!(inspect_ktx2_impl(b"not-a-ktx2-file").is_err());
}
