// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Pure-Rust unit tests for `world-worker-chunk`: `.10d` `header_crc32c` + `HOLO 0x0306`
//! CRC-32C + mesh + material inspection, `.hmc` (`QBDL`) overlap/duplicate rejection,
//! KTX2 inspection, and fail-closed SHA-256 tamper rejection.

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

fn seal_10d_whole_file_crc(raw: &mut [u8]) {
    raw[52..56].copy_from_slice(&0u32.to_le_bytes());
    let crc = !crc32c_update(
        crc32c_update(crc32c_update(0xFFFF_FFFF, &raw[..52]), &[0u8; 4]),
        &raw[56..],
    );
    raw[52..56].copy_from_slice(&crc.to_le_bytes());
}

fn build_synthetic_10d_with_holo_mesh_materials() -> Vec<u8> {
    // 1. QuantizedMesh payload (40B header + 3 verts*6B + 1 tri*6B = 64B)
    let mut mesh = vec![0u8; 64];
    mesh[0..2].copy_from_slice(&1u16.to_le_bytes()); // FLAG_U16_INDICES
    mesh[4..8].copy_from_slice(&3u32.to_le_bytes());
    mesh[8..12].copy_from_slice(&1u32.to_le_bytes());
    mesh[24..28].copy_from_slice(&1.0f32.to_le_bytes());
    mesh[28..32].copy_from_slice(&2.0f32.to_le_bytes());
    mesh[32..36].copy_from_slice(&3.0f32.to_le_bytes());

    // 2. FieldSidecar payload: 64B HOLO header + 2*64B segments + 1*64B wavefield = 256B
    let mut holo = vec![0u8; 64 + (2 + 1) * 64];
    holo[0..4].copy_from_slice(&MAGIC_HOLO);
    holo[4..6].copy_from_slice(&1u16.to_le_bytes());
    holo[8..10].copy_from_slice(&2u16.to_le_bytes());
    holo[10..12].copy_from_slice(&1u16.to_le_bytes());
    holo[12] = 6;
    holo[13] = 24;
    holo[28..32].copy_from_slice(&5.0f32.to_le_bytes());
    holo[64] = 0x5A; // non-zero segment payload marker
    let payload_crc = crc32c(&holo[64..]);
    holo[56..60].copy_from_slice(&payload_crc.to_le_bytes());
    let hdr_crc = crc32c(&holo[..60]);
    holo[60..64].copy_from_slice(&hdr_crc.to_le_bytes());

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
    mid2[4..6].copy_from_slice(&2u16.to_le_bytes());
    mid2[6..8].copy_from_slice(&112u16.to_le_bytes());
    mid2[8..12].copy_from_slice(&((112 + 48) as u32).to_le_bytes());
    mid2[12..14].copy_from_slice(&1u16.to_le_bytes());
    mid2[14] = 10;
    mid2[112..120].copy_from_slice(&1u64.to_le_bytes());
    mid2[120..122].copy_from_slice(&FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE.to_le_bytes());
    mid2[132..136].copy_from_slice(&8u32.to_le_bytes());
    mid2[140..148].copy_from_slice(&0u64.to_le_bytes());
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
    seal_10d_whole_file_crc(&mut out);
    out
}

fn build_qbdl_from_entries(payload_region: &[u8], entries: &[TestQbdlEntry]) -> Vec<u8> {
    let mut out = vec![0u8; 64];
    out.extend_from_slice(payload_region);
    let idx_off = align_up(out.len(), 64);
    out.resize(idx_off, 0);

    let mut cbor = Vec::new();
    ciborium::into_writer(entries, &mut cbor).expect("encode CBOR index");
    let idx_len = cbor.len() as u64;
    out.extend_from_slice(&cbor);

    let total_len = out.len() as u64;
    out[0..4].copy_from_slice(&MAGIC_QBDL);
    out[4..6].copy_from_slice(&1u16.to_le_bytes());
    out[8..12].copy_from_slice(&(entries.len() as u32).to_le_bytes());
    out[12..20].copy_from_slice(&(idx_off as u64).to_le_bytes());
    out[20..28].copy_from_slice(&idx_len.to_le_bytes());
    out[28..36].copy_from_slice(&total_len.to_le_bytes());
    let crc = crc32c(&out);
    out[36..40].copy_from_slice(&crc.to_le_bytes());
    out
}

fn build_synthetic_qbdl_hmc(entry_bytes: &[u8]) -> Vec<u8> {
    let entries = vec![TestQbdlEntry {
        key: "scene/cotter.10d".into(),
        kind: "10d".into(),
        offset: 64,
        length: entry_bytes.len() as u64,
        sha256: Sha256::digest(entry_bytes).to_vec(),
    }];
    build_qbdl_from_entries(entry_bytes, &entries)
}

#[test]
fn crc32c_matches_rfc3720_check_value() {
    assert_eq!(crc32c(b"123456789"), 0xE306_9283);
}

#[test]
fn verifies_and_inspects_10d_and_rejects_header_and_holo_crc_tamper() {
    let raw = build_synthetic_10d_with_holo_mesh_materials();
    let digest = sha256_hex(&raw);

    let info = verify_and_inspect_10d_impl(&raw, &digest).expect("valid 10d inspect");
    assert_eq!(info.verified_sha256, digest);
    assert_eq!(info.version, 2);
    assert_eq!(info.section_count, 4);
    assert!(info.has_mid2 && info.has_holo_0306);
    let holo = info.holo_header.expect("HOLO header decoded");
    assert_eq!((holo.holo_segment_count, holo.wavefield_count, holo.max_raymarch_steps), (2, 1, 24));
    let mesh = info.mesh.expect("mesh summary decoded");
    assert_eq!((mesh.vertex_count, mesh.triangle_count), (3, 1));
    assert_eq!(info.materials.expect("material summary").format_tag, "MAT4");

    // 1. Tampered byte against original SHA-256 fails closed
    let mut bad_sha = raw.clone();
    bad_sha[64] ^= 0xFF;
    assert!(verify_and_inspect_10d_impl(&bad_sha, &digest).is_err());

    // 2. Corrupt header_crc32c (even with matching outer SHA-256) fails closed
    let mut bad_hdr_crc = raw.clone();
    bad_hdr_crc[52] ^= 0x01;
    let rehash = sha256_hex(&bad_hdr_crc);
    let err = verify_and_inspect_10d_impl(&bad_hdr_crc, &rehash).unwrap_err();
    assert!(err.contains("header_crc32c"), "unexpected error: {err}");

    // 3. Corrupt HOLO payload_crc32c (re-sealing section & whole-file CRC) fails closed
    let holo_sec = info.sections.iter().find(|s| s.section_type == 8).unwrap();
    let holo_off = holo_sec.byte_offset as usize;
    let holo_len = holo_sec.byte_length as usize;
    let mut bad_holo = raw.clone();
    bad_holo[holo_off + 64] ^= 0x01; // flip segment byte without updating HOLO payload_crc32c
    let sec_crc = crc32c(&bad_holo[holo_off..holo_off + holo_len]);
    bad_holo[64 + 24 + 20..64 + 24 + 24].copy_from_slice(&sec_crc.to_le_bytes());
    seal_10d_whole_file_crc(&mut bad_holo);
    let bad_holo_sha = sha256_hex(&bad_holo);
    let err2 = verify_and_inspect_10d_impl(&bad_holo, &bad_holo_sha).unwrap_err();
    assert!(err2.contains("payload_crc32c"), "unexpected error: {err2}");

    // 4. All-zero or malformed expected SHA-256 fails closed
    assert!(verify_and_inspect_10d_impl(&raw, &"0".repeat(64)).is_err());
    assert!(verify_and_inspect_10d_impl(&raw, "not-a-digest").is_err());
}

#[test]
fn verifies_and_inspects_hmc_qbdl_and_rejects_overlap_and_duplicate_keys() {
    let inner_10d = build_synthetic_10d_with_holo_mesh_materials();
    let hmc = build_synthetic_qbdl_hmc(&inner_10d);
    let digest = sha256_hex(&hmc);

    let info = verify_and_inspect_hmc_impl(&hmc, &digest).expect("valid QBDL HMC inspect");
    assert_eq!(info.format, "QBDL");
    assert_eq!(info.entry_count, 1);
    assert!(info.crc32c_valid && info.all_entries_sha256_valid);

    // 1. Entry overlapping 64-byte header (offset = 0) fails closed
    let mut hdr_overlap_payload = vec![0u8; 64];
    hdr_overlap_payload[0..4].copy_from_slice(&MAGIC_QBDL);
    let bad_off_entries = vec![TestQbdlEntry {
        key: "bad/header-overlap".into(),
        kind: "raw".into(),
        offset: 0,
        length: 64,
        sha256: Sha256::digest(&hdr_overlap_payload).to_vec(),
    }];
    let bad_off_hmc = build_qbdl_from_entries(b"padding", &bad_off_entries);
    let err_hdr = verify_and_inspect_hmc_impl(&bad_off_hmc, &sha256_hex(&bad_off_hmc)).unwrap_err();
    assert!(err_hdr.contains("overlaps 64-byte QBDL header"), "unexpected: {err_hdr}");

    // 2. Duplicate logical keys fail closed
    let payload_128 = vec![0xABu8; 128];
    let dup_entries = vec![
        TestQbdlEntry { key: "dup/a".into(), kind: "raw".into(), offset: 64, length: 64, sha256: Sha256::digest(&payload_128[0..64]).to_vec() },
        TestQbdlEntry { key: "dup/a".into(), kind: "raw".into(), offset: 128, length: 64, sha256: Sha256::digest(&payload_128[64..128]).to_vec() },
    ];
    let dup_hmc = build_qbdl_from_entries(&payload_128, &dup_entries);
    let err_dup = verify_and_inspect_hmc_impl(&dup_hmc, &sha256_hex(&dup_hmc)).unwrap_err();
    assert!(err_dup.contains("duplicate entry key"), "unexpected: {err_dup}");

    // 3. Overlapping byte ranges between distinct keys fail closed
    let ov_entries = vec![
        TestQbdlEntry { key: "a".into(), kind: "raw".into(), offset: 64, length: 128, sha256: Sha256::digest(&payload_128).to_vec() },
        TestQbdlEntry { key: "b".into(), kind: "raw".into(), offset: 128, length: 64, sha256: Sha256::digest(&payload_128[64..128]).to_vec() },
    ];
    let ov_hmc = build_qbdl_from_entries(&payload_128, &ov_entries);
    let err_ov = verify_and_inspect_hmc_impl(&ov_hmc, &sha256_hex(&ov_hmc)).unwrap_err();
    assert!(err_ov.contains("overlapping entry byte ranges"), "unexpected: {err_ov}");
}

#[test]
fn inspects_ktx2_header_supercompression_and_levels() {
    let mut raw = vec![0u8; 160];
    raw[0..12].copy_from_slice(&MAGIC_KTX2);
    raw[12..16].copy_from_slice(&141u32.to_le_bytes());
    raw[16..20].copy_from_slice(&1u32.to_le_bytes());
    raw[20..24].copy_from_slice(&512u32.to_le_bytes());
    raw[24..28].copy_from_slice(&512u32.to_le_bytes());
    raw[36..40].copy_from_slice(&1u32.to_le_bytes());
    raw[40..44].copy_from_slice(&2u32.to_le_bytes());
    raw[44..48].copy_from_slice(&2u32.to_le_bytes());
    raw[80..88].copy_from_slice(&128u64.to_le_bytes());
    raw[88..96].copy_from_slice(&16u64.to_le_bytes());
    raw[96..104].copy_from_slice(&64u64.to_le_bytes());
    raw[104..112].copy_from_slice(&144u64.to_le_bytes());
    raw[112..120].copy_from_slice(&16u64.to_le_bytes());
    raw[120..128].copy_from_slice(&32u64.to_le_bytes());

    let info = inspect_ktx2_impl(&raw).expect("valid KTX2 inspect");
    assert_eq!((info.pixel_width, info.pixel_height, info.supercompression_name), (512, 512, "zstandard"));
    assert_eq!(info.levels.len(), 2);
    assert!(inspect_ktx2_impl(b"not-a-ktx2-file").is_err());
}

#[test]
fn verifies_and_inspects_http206_ranged_slices_and_rejects_bad_bounds_or_headers() {
    use super::ranged::verify_and_inspect_ranged_slice_impl;

    let full_10d = build_synthetic_10d_with_holo_mesh_materials();
    let total = full_10d.len() as u64;

    // 1. Valid 64-byte head slice of a .10d container
    let head = &full_10d[..64];
    let head_sha = sha256_hex(head);
    let head_res = verify_and_inspect_ranged_slice_impl(head, &head_sha, 0, 63, total)
        .expect("valid head slice");
    assert!(head_res.bounds_valid && head_res.is_head_slice && head_res.header_validated);
    assert_eq!(head_res.detected_format, "10d");
    assert_eq!(head_res.crc32c, crc32c(head));

    // 2. Valid interior body slice
    let body = &full_10d[64..128];
    let body_sha = sha256_hex(body);
    let body_res = verify_and_inspect_ranged_slice_impl(body, &body_sha, 64, 127, total)
        .expect("valid body slice");
    assert!(body_res.bounds_valid && !body_res.is_head_slice && !body_res.header_validated);
    assert_eq!(body_res.detected_format, "ranged-body-slice");

    // 3. Rejects inverted range, length mismatch, OOB total_length, and corrupt header
    assert!(verify_and_inspect_ranged_slice_impl(head, &head_sha, 64, 10, total).is_err());
    assert!(verify_and_inspect_ranged_slice_impl(head, &head_sha, 0, 62, total).is_err());
    assert!(verify_and_inspect_ranged_slice_impl(head, &head_sha, 0, 63, 32).is_err());
    assert!(verify_and_inspect_ranged_slice_impl(head, &"0".repeat(64), 0, 63, total).is_err());

    let mut bad_head = head.to_vec();
    bad_head[18] = 1; // non-zero pad0
    let bad_sha = sha256_hex(&bad_head);
    assert!(verify_and_inspect_ranged_slice_impl(&bad_head, &bad_sha, 0, 63, total).is_err());
}
