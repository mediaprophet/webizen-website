// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Pure-Rust Cloud Optimized GeoTIFF (COG) header, Classic/BigTIFF IFD chain,
//! GeoKey tag, and tile-offset/byte-count validator for `webizen_gis_bg.wasm`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const MAX_IFD_DEPTH: usize = 32;
const MAX_IFD_ENTRIES: usize = 4096;
const MAX_TILES_PER_IFD: usize = 65_536;

/// Summary of a single TIFF/BigTIFF Image File Directory (IFD) inside a COG.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CogIfdSummary {
    pub ifd_index: usize,
    pub ifd_offset: u64,
    pub image_width: u32,
    pub image_height: u32,
    pub bits_per_sample: u16,
    pub samples_per_pixel: u16,
    pub compression: u16,
    pub tile_width: u32,
    pub tile_height: u32,
    pub tile_count: usize,
    pub min_tile_offset: u64,
    pub max_tile_end: u64,
    pub has_geo_keys: bool,
    pub pixel_scale: Option<[f64; 3]>,
}

/// Verified Cloud Optimized GeoTIFF (COG) inspection result.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CogGeotiffInspection {
    pub byte_length: usize,
    pub byte_order: &'static str,
    pub is_bigtiff: bool,
    pub is_cog_layout: bool,
    pub ifd_count: usize,
    pub ifds: Vec<CogIfdSummary>,
}

#[derive(Clone, Copy)]
struct Endian {
    le: bool,
}

impl Endian {
    fn u16(self, b: &[u8], o: usize) -> Result<u16, String> {
        let s: [u8; 2] = b.get(o..o + 2).and_then(|x| x.try_into().ok()).ok_or("TIFF u16 out of bounds")?;
        Ok(if self.le { u16::from_le_bytes(s) } else { u16::from_be_bytes(s) })
    }
    fn u32(self, b: &[u8], o: usize) -> Result<u32, String> {
        let s: [u8; 4] = b.get(o..o + 4).and_then(|x| x.try_into().ok()).ok_or("TIFF u32 out of bounds")?;
        Ok(if self.le { u32::from_le_bytes(s) } else { u32::from_be_bytes(s) })
    }
    fn u64(self, b: &[u8], o: usize) -> Result<u64, String> {
        let s: [u8; 8] = b.get(o..o + 8).and_then(|x| x.try_into().ok()).ok_or("TIFF u64 out of bounds")?;
        Ok(if self.le { u64::from_le_bytes(s) } else { u64::from_be_bytes(s) })
    }
    fn f64(self, b: &[u8], o: usize) -> Result<f64, String> {
        let s: [u8; 8] = b.get(o..o + 8).and_then(|x| x.try_into().ok()).ok_or("TIFF f64 out of bounds")?;
        Ok(if self.le { f64::from_le_bytes(s) } else { f64::from_be_bytes(s) })
    }
}

fn tiff_type_size(field_type: u16) -> Option<usize> {
    match field_type {
        1 | 2 | 6 | 7 => Some(1),
        3 | 8 => Some(2),
        4 | 9 | 11 => Some(4),
        5 | 10 | 12 | 16 | 17 | 18 => Some(8),
        _ => None,
    }
}

fn read_u64_array(
    raw: &[u8],
    end: Endian,
    field_type: u16,
    count: usize,
    value_field: &[u8],
    inline_cap: usize,
) -> Result<Vec<u64>, String> {
    if count > MAX_TILES_PER_IFD {
        return Err(format!("COG tag array length {count} exceeds cap {MAX_TILES_PER_IFD}"));
    }
    let elem_sz = tiff_type_size(field_type)
        .ok_or_else(|| format!("Unsupported TIFF field type {field_type}"))?;
    let total_bytes = count.checked_mul(elem_sz).ok_or("TIFF array byte length overflow")?;
    let src: &[u8] = if total_bytes <= inline_cap {
        &value_field[..total_bytes]
    } else {
        let off = if inline_cap == 8 {
            usize::try_from(end.u64(value_field, 0)?).map_err(|_| "BigTIFF value offset overflow")?
        } else {
            end.u32(value_field, 0)? as usize
        };
        let stop = off.checked_add(total_bytes).ok_or("TIFF tag payload range overflow")?;
        raw.get(off..stop).ok_or("TIFF tag payload out of file bounds")?
    };

    let mut out = Vec::with_capacity(count);
    for idx in 0..count {
        let pos = idx * elem_sz;
        let val = match field_type {
            1 => u64::from(src[pos]),
            3 => u64::from(end.u16(src, pos)?),
            4 => u64::from(end.u32(src, pos)?),
            16 | 18 => end.u64(src, pos)?,
            _ => return Err(format!("Expected unsigned integer TIFF type, got {field_type}")),
        };
        out.push(val);
    }
    Ok(out)
}

fn read_pixel_scale(raw: &[u8], end: Endian, field_type: u16, count: usize, value_field: &[u8], inline_cap: usize) -> Result<Option<[f64; 3]>, String> {
    if field_type != 12 || count < 3 {
        return Ok(None);
    }
    let off = if inline_cap == 8 {
        usize::try_from(end.u64(value_field, 0)?).map_err(|_| "BigTIFF scale offset overflow")?
    } else {
        end.u32(value_field, 0)? as usize
    };
    let stop = off.checked_add(24).ok_or("ModelPixelScaleTag range overflow")?;
    if stop > raw.len() {
        return Err("ModelPixelScaleTag payload out of bounds".into());
    }
    Ok(Some([end.f64(raw, off)?, end.f64(raw, off + 8)?, end.f64(raw, off + 16)?]))
}

/// Parse and validate a Classic TIFF (`42`) or BigTIFF (`43`) Cloud Optimized GeoTIFF (COG),
/// verifying IFD chains, tile dimensions, and tile offset/byte-count bounds fail-closed.
pub fn inspect_cog_geotiff_impl(raw: &[u8]) -> Result<CogGeotiffInspection, String> {
    if raw.len() < 8 {
        return Err(format!("Truncated GeoTIFF header ({} < 8 bytes)", raw.len()));
    }
    let (end, byte_order) = match &raw[0..2] {
        b"II" => (Endian { le: true }, "little-endian"),
        b"MM" => (Endian { le: false }, "big-endian"),
        _ => return Err("Invalid TIFF byte-order mark (expected 'II' or 'MM')".into()),
    };
    let magic = end.u16(raw, 2)?;
    let (is_bigtiff, mut next_ifd) = match magic {
        42 => (false, u64::from(end.u32(raw, 4)?)),
        43 => {
            if raw.len() < 16 {
                return Err("Truncated BigTIFF header (< 16 bytes)".into());
            }
            if end.u16(raw, 4)? != 8 || end.u16(raw, 6)? != 0 {
                return Err("Invalid BigTIFF offset size or reserved field".into());
            }
            (true, end.u64(raw, 8)?)
        }
        _ => return Err(format!("Unsupported TIFF version magic {magic} (expected 42 or 43)")),
    };
    if next_ifd == 0 {
        return Err("GeoTIFF contains zero Image File Directories (IFDs)".into());
    }

    let mut seen_ifds = BTreeSet::new();
    let mut ifds = Vec::new();
    let mut max_ifd_end = 0u64;
    let mut global_min_tile_off = u64::MAX;

    while next_ifd != 0 {
        if ifds.len() >= MAX_IFD_DEPTH {
            return Err(format!("GeoTIFF IFD chain exceeds cap {MAX_IFD_DEPTH}"));
        }
        if !seen_ifds.insert(next_ifd) {
            return Err("GeoTIFF IFD chain contains a cycle (fail-closed)".into());
        }
        let ifd_off = usize::try_from(next_ifd).map_err(|_| "IFD offset overflow")?;
        let (entry_count, entries_start, entry_size, inline_cap) = if is_bigtiff {
            let cnt = usize::try_from(end.u64(raw, ifd_off)?).map_err(|_| "BigTIFF IFD count overflow")?;
            (cnt, ifd_off.checked_add(8).ok_or("IFD start overflow")?, 20usize, 8usize)
        } else {
            (usize::from(end.u16(raw, ifd_off)?), ifd_off.checked_add(2).ok_or("IFD start overflow")?, 12usize, 4usize)
        };
        if entry_count == 0 || entry_count > MAX_IFD_ENTRIES {
            return Err(format!("Invalid TIFF IFD entry count {entry_count}"));
        }
        let next_ptr_off = entries_start
            .checked_add(entry_count.checked_mul(entry_size).ok_or("IFD size overflow")?)
            .ok_or("IFD end overflow")?;
        let next_ptr_len = if is_bigtiff { 8usize } else { 4usize };
        let ifd_end = next_ptr_off.checked_add(next_ptr_len).ok_or("IFD next-ptr overflow")?;
        if ifd_end > raw.len() {
            return Err("GeoTIFF IFD table extends out of file bounds".into());
        }
        max_ifd_end = max_ifd_end.max(ifd_end as u64);

        let (mut width, mut height, mut bps, mut spp, mut comp) = (0u32, 0u32, 0u16, 1u16, 1u16);
        let (mut tile_w, mut tile_h, mut has_geo_keys, mut pixel_scale) = (0u32, 0u32, false, None);
        let (mut tile_offsets, mut tile_counts) = (Vec::new(), Vec::new());

        let read_first = |ft: u16, cnt: usize, vs: &[u8]| -> Result<u64, String> {
            read_u64_array(raw, end, ft, cnt, vs, inline_cap)?
                .first()
                .copied()
                .ok_or_else(|| "empty TIFF IFD tag array".to_string())
        };

        for idx in 0..entry_count {
            let pos = entries_start + idx * entry_size;
            let tag = end.u16(raw, pos)?;
            let field_type = end.u16(raw, pos + 2)?;
            let (count, val_slice) = if is_bigtiff {
                (usize::try_from(end.u64(raw, pos + 4)?).map_err(|_| "BigTIFF count overflow")?, &raw[pos + 12..pos + 20])
            } else {
                (end.u32(raw, pos + 4)? as usize, &raw[pos + 8..pos + 12])
            };
            match tag {
                256 => width = read_first(field_type, count, val_slice)? as u32,
                257 => height = read_first(field_type, count, val_slice)? as u32,
                258 => bps = read_first(field_type, count, val_slice)? as u16,
                259 => comp = read_first(field_type, count, val_slice)? as u16,
                277 => spp = read_first(field_type, count, val_slice)? as u16,
                322 => tile_w = read_first(field_type, count, val_slice)? as u32,
                323 => tile_h = read_first(field_type, count, val_slice)? as u32,
                324 => tile_offsets = read_u64_array(raw, end, field_type, count, val_slice, inline_cap)?,
                325 => tile_counts = read_u64_array(raw, end, field_type, count, val_slice, inline_cap)?,
                33550 => pixel_scale = read_pixel_scale(raw, end, field_type, count, val_slice, inline_cap)?,
                34735 => has_geo_keys = count >= 4,
                _ => {}
            }
        }
        if width == 0 || height == 0 {
            return Err(format!("GeoTIFF IFD {} missing non-zero ImageWidth/ImageLength", ifds.len()));
        }
        if tile_w == 0 || tile_h == 0 || tile_offsets.is_empty() || tile_offsets.len() != tile_counts.len() {
            return Err(format!("GeoTIFF IFD {} is not validly tiled for COG", ifds.len()));
        }
        let mut min_tile = u64::MAX;
        let mut max_tile = 0u64;
        for (&t_off, &t_len) in tile_offsets.iter().zip(tile_counts.iter()) {
            let t_end = t_off.checked_add(t_len).ok_or("COG tile byte range overflow")?;
            if t_end > raw.len() as u64 {
                return Err(format!("COG tile range {t_off}..{t_end} extends past EOF ({})", raw.len()));
            }
            min_tile = min_tile.min(t_off);
            max_tile = max_tile.max(t_end);
        }
        global_min_tile_off = global_min_tile_off.min(min_tile);
        ifds.push(CogIfdSummary {
            ifd_index: ifds.len(), ifd_offset: next_ifd, image_width: width, image_height: height,
            bits_per_sample: bps, samples_per_pixel: spp, compression: comp,
            tile_width: tile_w, tile_height: tile_h, tile_count: tile_offsets.len(),
            min_tile_offset: min_tile, max_tile_end: max_tile, has_geo_keys, pixel_scale,
        });
        next_ifd = if is_bigtiff { end.u64(raw, next_ptr_off)? } else { u64::from(end.u32(raw, next_ptr_off)?) };
    }

    let is_cog_layout = !ifds.is_empty() && max_ifd_end <= global_min_tile_off;
    Ok(CogGeotiffInspection {
        byte_length: raw.len(),
        byte_order,
        is_bigtiff,
        is_cog_layout,
        ifd_count: ifds.len(),
        ifds,
    })
}
