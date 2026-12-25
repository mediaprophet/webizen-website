//! Fail-closed `.m64` (`m64\0` v1/v2/v3) `Mode 0x02` terrain, hydrology & soil-shear decoder.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::m64_types::{
    le_f32, le_f64, le_i16, le_i32, le_u16, le_u32, le_u64, m64_crc32c,
    m64_header_crc_covering_flags, DecodedM64StrataGrid, M64CellHydrology,
    DEFAULT_NATURAL_REGOLITH_SHEAR_KPA, E64_CONTAINER_MAGIC, M64_BLAKE3_TRAILER_BYTES,
    M64_CODEC_BLAKE3_TRAILER, M64_CODEC_LEGACY_PREFIX, M64_CODEC_RAW, M64_CONTAINER_MAGIC,
    M64_FLAG_LOCAL_METRIC_LRM3_BIT, M64_GRM3_MAGIC, M64_LRM3_MAGIC, M64_MAX_CHUNKS,
    M64_MAX_DECODE_BYTES, M64_MAX_RECORDS, M64_MODE_STRATA_COLUMN,
};

#[derive(Clone, Copy)]
struct ParsedM64ChunkRow {
    byte_offset: usize,
    record_count: usize,
    mode: u8,
}

/// Decode an `m64\0` (`v1` `64 B`, `v2` `64 B` / `192 B` `LRM3`, or `v3` `192 B` `GRM3`) binary
/// container into calibrated terrain elevations (`m`), hydrology (`fluid_depth_m`, `flow_xy_mps`),
/// and Mohr-Coulomb soil shear (`bulk_shear_strength_kpa`).
pub fn decode_m64_height_and_hydrology(raw: &[u8]) -> Result<DecodedM64StrataGrid, String> {
    decode_m64_height_and_hydrology_with_dims(raw, None)
}

/// Decode an `m64\0` binary container with an optional expected `[nx, nz]` tile dimension check.
pub fn decode_m64_height_and_hydrology_with_dims(
    raw: &[u8],
    expected_dims: Option<[usize; 2]>,
) -> Result<DecodedM64StrataGrid, String> {
    if raw.len() < 64 {
        return Err(format!(
            "M64 container truncated: {} bytes < 64-byte header minimum",
            raw.len()
        ));
    }
    if raw.len() > M64_MAX_DECODE_BYTES {
        return Err(format!(
            "M64 container size {} exceeds {} byte decode cap",
            raw.len(),
            M64_MAX_DECODE_BYTES
        ));
    }

    let magic = &raw[0..4];
    if magic != M64_CONTAINER_MAGIC && magic != E64_CONTAINER_MAGIC {
        return Err("Invalid M64 container magic (expected 'm64\\0' or 'e64\\0')".into());
    }

    let version = le_u32(raw, 0x04);
    if !matches!(version, 1 | 2 | 3) {
        return Err(format!("Unsupported M64 container version {version}"));
    }

    let header_size_u64 = le_u64(raw, 0x08);
    let valid_header_size = match version {
        1 => header_size_u64 == 64,
        2 => header_size_u64 == 64 || header_size_u64 == 192,
        3 => header_size_u64 == 192,
        _ => false,
    };
    if !valid_header_size {
        return Err(format!(
            "Invalid M64 v{version} header_size {header_size_u64} (expected 64 or 192)"
        ));
    }
    let header_bytes = header_size_u64 as usize;
    if raw.len() < header_bytes {
        return Err("M64 container shorter than declared header_size".into());
    }

    let total_file_size = le_u64(raw, 0x10);
    if total_file_size != raw.len() as u64 {
        return Err(format!(
            "M64 total_file_size mismatch: header declares {total_file_size}, buffer has {}",
            raw.len()
        ));
    }

    let origin_lat = le_f32(raw, 0x18) as f64;
    let origin_lon = le_f32(raw, 0x1C) as f64;
    if !origin_lat.is_finite()
        || !origin_lon.is_finite()
        || !(-90.0..=90.0).contains(&origin_lat)
        || !(-180.0..=180.0).contains(&origin_lon)
    {
        return Err("M64 header spatial_origin out of valid WGS84 bounds".into());
    }

    let elevation_datum_m = le_f32(raw, 0x20) as f64;
    let vertical_scale = le_f32(raw, 0x24) as f64;
    if !elevation_datum_m.is_finite() || !vertical_scale.is_finite() || vertical_scale <= 0.0 {
        return Err("M64 header elevation_datum contains invalid or non-positive scale".into());
    }

    let chunk_table_offset_u64 = le_u64(raw, 0x28);
    let chunk_count_u64 = le_u64(raw, 0x30);
    let stored_hdr_crc = le_u32(raw, 0x38);
    let container_flags = le_u32(raw, 0x3C);

    let crc_cov = m64_header_crc_covering_flags(&raw[0..64]);
    let crc_leg = m64_crc32c(&raw[0..56]);
    if stored_hdr_crc != crc_cov && stored_hdr_crc != crc_leg {
        return Err(format!(
            "M64 header CRC-32C mismatch (stored {stored_hdr_crc:#010x}, computed {crc_cov:#010x})"
        ));
    }

    if chunk_count_u64 == 0 || chunk_count_u64 > M64_MAX_CHUNKS as u64 {
        return Err(format!(
            "M64 chunk_count {chunk_count_u64} out of [1, {M64_MAX_CHUNKS}]"
        ));
    }
    let chunk_count = chunk_count_u64 as usize;
    let chunk_table_offset =
        usize::try_from(chunk_table_offset_u64).map_err(|_| "M64 chunk_table_offset overflow")?;
    if chunk_table_offset % 64 != 0 {
        return Err("M64 chunk_table_offset is not 64-byte aligned".into());
    }

    let mut grm3_dims: Option<([usize; 2], f64, [f64; 2], Option<i32>)> = None;
    let mut scene_local_y_offset_m = 0.0_f64;
    let mut metadata_end = header_bytes;

    let has_lrm3_flag = (container_flags & M64_FLAG_LOCAL_METRIC_LRM3_BIT) != 0;
    if version == 3 || (header_bytes == 192 && raw.len() >= 192 && raw[64..68] == M64_GRM3_MAGIC) {
        if raw.len() < 192 {
            return Err("M64 v3 container truncated before 192-byte GRM3 header".into());
        }
        let grm = &raw[64..192];
        if grm[0..4] != M64_GRM3_MAGIC {
            return Err("M64 v3 extension block missing 'GRM3' magic".into());
        }
        if le_u16(grm, 4) != 1 || le_u16(grm, 6) != 128 {
            return Err("Unsupported M64 GRM3 schema version or block length".into());
        }
        let grm_crc_stored = le_u32(grm, 124);
        let grm_crc_calc = m64_crc32c(&grm[..124]);
        if grm_crc_stored != grm_crc_calc {
            return Err(format!(
                "M64 GRM3 CRC-32C mismatch (stored {grm_crc_stored:#010x}, computed {grm_crc_calc:#010x})"
            ));
        }
        let width = usize::try_from(le_u64(grm, 8)).map_err(|_| "M64 GRM3 width overflow")?;
        let height = usize::try_from(le_u64(grm, 16)).map_err(|_| "M64 GRM3 height overflow")?;
        let grm_lat = le_f64(grm, 24);
        let grm_lon = le_f64(grm, 32);
        let cell_size_mm = le_u32(grm, 44);
        if width == 0 || height == 0 || cell_size_mm == 0 {
            return Err("M64 GRM3 dimensions and cell_size_mm must be positive".into());
        }
        if !grm_lat.is_finite()
            || !grm_lon.is_finite()
            || !(-90.0..=90.0).contains(&grm_lat)
            || !(-180.0..=180.0).contains(&grm_lon)
        {
            return Err("M64 GRM3 origin coordinates out of WGS84 bounds".into());
        }
        let has_nodata = grm[62];
        if has_nodata > 1 {
            return Err("M64 GRM3 invalid nodata flag".into());
        }
        let nodata_mm = if has_nodata == 1 {
            Some(le_i32(grm, 64))
        } else {
            None
        };
        grm3_dims = Some((
            [width, height],
            (cell_size_mm as f64) * 1.0e-3,
            [grm_lat, grm_lon],
            nodata_mm,
        ));
        metadata_end = 192;
    } else if has_lrm3_flag
        || (header_bytes == 192 && raw.len() >= 192 && raw[64..68] == M64_LRM3_MAGIC)
    {
        let lrm_start = if header_bytes == 192 { 64 } else { header_bytes };
        let lrm_end = lrm_start + 128;
        if raw.len() < lrm_end {
            return Err("M64 LRM3 extension block truncated".into());
        }
        let lrm = &raw[lrm_start..lrm_end];
        if lrm[0..4] != M64_LRM3_MAGIC || le_u16(lrm, 4) != 1 {
            return Err("Invalid M64 LRM3 magic or version".into());
        }
        let lrm_crc_stored = le_u32(lrm, 124);
        let lrm_crc_calc = m64_crc32c(&lrm[..124]);
        if lrm_crc_stored != lrm_crc_calc {
            return Err("M64 LRM3 header CRC-32C mismatch".into());
        }
        let y_off = le_f64(lrm, 24);
        if !y_off.is_finite() {
            return Err("M64 LRM3 origin_offset_m[1] is non-finite".into());
        }
        scene_local_y_offset_m = y_off;
        metadata_end = lrm_end;
    }

    let dir_bytes = chunk_count
        .checked_mul(64)
        .ok_or_else(|| "M64 directory byte size overflow".to_string())?;
    let dir_end = chunk_table_offset
        .checked_add(dir_bytes)
        .ok_or_else(|| "M64 directory end overflow".to_string())?;
    if chunk_table_offset < metadata_end || dir_end > raw.len() {
        return Err("M64 chunk directory bounds overlap header or exceed file size".into());
    }

    let mut chunks = Vec::with_capacity(chunk_count);
    let mut intervals: Vec<(usize, usize)> = Vec::with_capacity(chunk_count);
    let mut total_strata_records = 0usize;

    for idx in 0..chunk_count {
        let off = chunk_table_offset + idx * 64;
        let row = &raw[off..off + 64];
        let row_crc_stored = le_u32(row, 60);
        let row_crc_calc = m64_crc32c(&row[..60]);
        if row_crc_stored != row_crc_calc {
            return Err(format!(
                "M64 directory entry {idx} CRC-32C mismatch (stored {row_crc_stored:#010x}, computed {row_crc_calc:#010x})"
            ));
        }

        let byte_offset =
            usize::try_from(le_u64(row, 24)).map_err(|_| "M64 chunk byte_offset overflow")?;
        let byte_length = le_u32(row, 32) as usize;
        let record_count = le_u32(row, 36) as usize;
        let mode = row[46];
        let codec = row[47];

        if record_count == 0 {
            return Err(format!("M64 chunk {idx} has zero record_count"));
        }
        if byte_offset % 64 != 0 || byte_offset < metadata_end {
            return Err(format!(
                "M64 chunk {idx} byte_offset misaligned or overlaps header"
            ));
        }
        let trailer_bytes = match codec {
            M64_CODEC_RAW | M64_CODEC_LEGACY_PREFIX => 0usize,
            M64_CODEC_BLAKE3_TRAILER => M64_BLAKE3_TRAILER_BYTES,
            other => {
                return Err(format!(
                    "Unsupported M64 chunk {idx} compression codec {other}"
                ))
            }
        };
        let expected_len = record_count
            .checked_mul(64)
            .and_then(|n| n.checked_add(trailer_bytes))
            .ok_or_else(|| "M64 chunk payload size overflow".to_string())?;
        if byte_length != expected_len {
            return Err(format!(
                "M64 chunk {idx} byte_length {byte_length} != expected {expected_len}"
            ));
        }
        let payload_end = byte_offset
            .checked_add(byte_length)
            .ok_or_else(|| "M64 chunk payload end overflow".to_string())?;
        if payload_end > raw.len() || (byte_offset < dir_end && payload_end > chunk_table_offset) {
            return Err(format!(
                "M64 chunk {idx} payload overlaps directory or exceeds file length"
            ));
        }

        intervals.push((byte_offset, payload_end));
        if mode == M64_MODE_STRATA_COLUMN {
            total_strata_records = total_strata_records
                .checked_add(record_count)
                .ok_or_else(|| "M64 strata record count overflow".to_string())?;
            if total_strata_records > M64_MAX_RECORDS {
                return Err("M64 strata record count exceeds safety limit".into());
            }
        }
        chunks.push(ParsedM64ChunkRow {
            byte_offset,
            record_count,
            mode,
        });
    }

    intervals.sort_unstable_by_key(|&(s, _)| s);
    if intervals.windows(2).any(|w| w[0].1 > w[1].0) {
        return Err("M64 chunk payloads overlap".into());
    }

    let strata_chunks: Vec<ParsedM64ChunkRow> = chunks
        .into_iter()
        .filter(|c| c.mode == M64_MODE_STRATA_COLUMN)
        .collect();
    if strata_chunks.is_empty() {
        return Err(
            "M64 container contains no Mode 0x02 (M64StrataColumnRecord) terrain chunks".into(),
        );
    }

    let (grid_size, cell_spacing_m, resolved_origin, nodata_mm) =
        if let Some((dims, spacing, orig, nodata)) = grm3_dims {
            if let Some(exp) = expected_dims {
                if exp != dims {
                    return Err(format!(
                        "M64 GRM3 grid_size {dims:?} does not match expected tile grid_size {exp:?}"
                    ));
                }
            }
            (dims, spacing, orig, nodata)
        } else if let Some([exp_nx, exp_nz]) = expected_dims {
            let needed = exp_nx
                .checked_mul(exp_nz)
                .ok_or_else(|| "Expected grid dimensions overflow".to_string())?;
            if needed == 0 || needed != total_strata_records {
                return Err(format!(
                    "M64 Mode 0x02 record count {total_strata_records} != expected {exp_nx}x{exp_nz} ({needed})"
                ));
            }
            ([exp_nx, exp_nz], 1.0, [origin_lat, origin_lon], None)
        } else {
            let side = (total_strata_records as f64).sqrt().round() as usize;
            if side == 0 || side * side != total_strata_records {
                return Err(format!(
                    "M64 v{version} record count {total_strata_records} is non-square without GRM3 or descriptor dimensions"
                ));
            }
            ([side, side], 1.0, [origin_lat, origin_lon], None)
        };

    let [nx, nz] = grid_size;
    let out_count = nx
        .checked_mul(nz)
        .ok_or_else(|| "M64 output grid overflow".to_string())?;
    let mut raw_heights_m = Vec::with_capacity(out_count);
    let mut cells = Vec::with_capacity(out_count);

    let decode_one_record = |rec: &[u8]| -> Result<(f64, M64CellHydrology), String> {
        let rec_crc_stored = le_u32(rec, 60);
        let rec_crc_calc = m64_crc32c(&rec[..60]);
        if rec_crc_stored != rec_crc_calc {
            return Err(format!(
                "M64 Mode 0x02 record CRC-32C mismatch (stored {rec_crc_stored:#010x}, computed {rec_crc_calc:#010x})"
            ));
        }
        let elev_mm = le_i32(rec, 0);
        let effective_mm = if nodata_mm == Some(elev_mm) {
            (elevation_datum_m * 1000.0).round() as i32
        } else {
            elev_mm
        };
        let water_table_mm = le_u16(rec, 4);
        let fluid_depth_mm = le_u16(rec, 6);
        let vx_mm_s = le_i16(rec, 8);
        let vz_mm_s = le_i16(rec, 10);
        let top_lut = rec[28];
        let top_moist = rec[34];
        let raw_shear_kpa = le_u16(rec, 52);

        let elev_m = (effective_mm as f64) * 1.0e-3 * vertical_scale + scene_local_y_offset_m;
        let shear_kpa = if raw_shear_kpa == 0 {
            DEFAULT_NATURAL_REGOLITH_SHEAR_KPA
        } else {
            raw_shear_kpa as f32
        };

        Ok((
            elev_m,
            M64CellHydrology {
                fluid_depth_m: (fluid_depth_mm as f32) * 1.0e-3,
                flow_xy_mps: [(vx_mm_s as f32) * 1.0e-3, (vz_mm_s as f32) * 1.0e-3],
                bulk_shear_strength_kpa: shear_kpa,
                water_table_depth_m: (water_table_mm as f32) * 1.0e-3,
                top_layer_lut_index: top_lut,
                top_layer_moisture_u8: top_moist,
            },
        ))
    };

    if grm3_dims.is_some() {
        let chunks_x = nx.div_ceil(64);
        let chunks_y = nz.div_ceil(64);
        if strata_chunks.len() != chunks_x * chunks_y
            || strata_chunks.iter().any(|c| c.record_count != 4096)
        {
            return Err("M64 v3 GRM3 chunk table does not match 64x64 chunk grid".into());
        }
        for sc in &strata_chunks {
            for r_i in 0..sc.record_count {
                let rec = &raw[sc.byte_offset + r_i * 64..sc.byte_offset + (r_i + 1) * 64];
                if le_u32(rec, 60) != m64_crc32c(&rec[..60]) {
                    return Err("M64 v3 padded record CRC-32C mismatch".into());
                }
            }
        }
        for iz in 0..nz {
            for ix in 0..nx {
                let chunk_idx = (iz / 64) * chunks_x + (ix / 64);
                let rec_idx = (iz % 64) * 64 + (ix % 64);
                let sc = strata_chunks[chunk_idx];
                let rec_off = sc.byte_offset + rec_idx * 64;
                let (elev_m, hydro) = decode_one_record(&raw[rec_off..rec_off + 64])?;
                raw_heights_m.push(elev_m);
                cells.push(hydro);
            }
        }
    } else {
        for sc in &strata_chunks {
            for r_i in 0..sc.record_count {
                let rec_off = sc.byte_offset + r_i * 64;
                let (elev_m, hydro) = decode_one_record(&raw[rec_off..rec_off + 64])?;
                raw_heights_m.push(elev_m);
                cells.push(hydro);
            }
        }
    }

    let mut min_elev = f64::INFINITY;
    let mut max_elev = f64::NEG_INFINITY;
    for &h in &raw_heights_m {
        if !h.is_finite() {
            return Err("M64 decoded non-finite surface elevation".into());
        }
        min_elev = min_elev.min(h);
        max_elev = max_elev.max(h);
    }

    let (legacy_subterranean_datum_rebased, applied_datum_rebase_m) =
        if max_elev < -100.0 && min_elev > -1_000.0 {
            let rebase = if elevation_datum_m <= -100.0 {
                -elevation_datum_m
            } else {
                300.0
            };
            (true, rebase)
        } else {
            (false, 0.0)
        };

    let mut heights_m = Vec::with_capacity(raw_heights_m.len());
    for h in raw_heights_m {
        let calibrated = h + applied_datum_rebase_m;
        if !(-500.0..=9_000.0).contains(&calibrated) {
            return Err(format!(
                "M64 calibrated elevation {calibrated:.2} m outside terrestrial bounds [-500, 9000]"
            ));
        }
        heights_m.push(calibrated as f32);
    }

    Ok(DecodedM64StrataGrid {
        version,
        header_bytes,
        grid_size,
        cell_spacing_m,
        spatial_origin_lat_lon: resolved_origin,
        elevation_datum_m,
        vertical_scale,
        scene_local_y_offset_m,
        legacy_subterranean_datum_rebased,
        applied_datum_rebase_m,
        heights_m,
        cells,
    })
}
