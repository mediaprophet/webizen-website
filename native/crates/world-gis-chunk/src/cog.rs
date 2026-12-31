// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Pure-Rust Cloud Optimized GeoTIFF (COG) header, Classic/BigTIFF IFD chain,
//! GeoKey tag, and tile-offset/byte-count validator backed by `locus-geospatial-codecs`.

use locus_geospatial_codecs::{
    geotiff::{parse_geotiff_metadata, GeoKeyValue},
    tiff::{parse_tiff, tags, ByteOrder},
};
use serde::{Deserialize, Serialize};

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
    pub epsg_code: Option<u32>,
    pub geo_text_citations: Vec<String>,
    pub has_utf16_text_tag: bool,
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

/// Parse and validate a Classic TIFF (`42`) or BigTIFF (`43`) Cloud Optimized GeoTIFF (COG)
/// using `locus-geospatial-codecs`, verifying IFD chains, cycles, GeoKeys, and tile bounds.
pub fn inspect_cog_geotiff_impl(raw: &[u8]) -> Result<CogGeotiffInspection, String> {
    let doc = parse_tiff(raw).map_err(|e| {
        let msg = e.to_string();
        if msg.contains("has empty count") {
            format!("empty TIFF IFD tag array: {msg}")
        } else {
            msg
        }
    })?;

    let mut ifds = Vec::with_capacity(doc.ifds.len());
    for ifd in &doc.ifds {
        if !ifd.is_tiled || ifd.data_offsets.is_empty() || ifd.data_offsets.len() != ifd.data_byte_counts.len() {
            return Err(format!("GeoTIFF IFD {} is not validly tiled for COG", ifd.index));
        }
        let mut min_tile = u64::MAX;
        let mut max_tile = 0u64;
        for (&t_off, &t_len) in ifd.data_offsets.iter().zip(ifd.data_byte_counts.iter()) {
            let t_end = t_off.checked_add(t_len).ok_or("COG tile byte range overflow")?;
            if t_end > raw.len() as u64 {
                return Err(format!(
                    "COG tile range {t_off}..{t_end} extends past EOF ({})",
                    raw.len()
                ));
            }
            min_tile = min_tile.min(t_off);
            max_tile = max_tile.max(t_end);
        }
        let meta = parse_geotiff_metadata(ifd, raw).ok();
        let has_geo_keys = ifd
            .entry(tags::GEO_KEY_DIRECTORY)
            .is_some_and(|e| e.count >= 4);
        let has_utf16_text_tag = [tags::GEO_TEXT_PARAMS, 270u16].iter().any(|tag| {
            ifd.entry(*tag).is_some_and(|e| {
                e.raw_slice(raw)
                    .is_ok_and(|s| s.starts_with(&[0xFF, 0xFE]) || s.starts_with(&[0xFE, 0xFF]))
            })
        });
        let (epsg_code, geo_text_citations, pixel_scale) = match meta {
            Some(m) => {
                let citations = m
                    .geo_keys
                    .values()
                    .filter_map(|v| match v {
                        GeoKeyValue::Text(s) if !s.is_empty() => Some(s.clone()),
                        _ => None,
                    })
                    .collect();
                (m.epsg_code, citations, m.pixel_scale)
            }
            None => (None, Vec::new(), None),
        };
        ifds.push(CogIfdSummary {
            ifd_index: ifd.index,
            ifd_offset: ifd.offset,
            image_width: ifd.width,
            image_height: ifd.height,
            bits_per_sample: ifd.bits_per_sample.first().copied().unwrap_or(8),
            samples_per_pixel: ifd.samples_per_pixel,
            compression: ifd.compression.to_tag(),
            tile_width: ifd.chunk_width,
            tile_height: ifd.chunk_height,
            tile_count: ifd.data_offsets.len(),
            min_tile_offset: min_tile,
            max_tile_end: max_tile,
            has_geo_keys,
            epsg_code,
            geo_text_citations,
            has_utf16_text_tag,
            pixel_scale,
        });
    }

    let byte_order = match doc.header.byte_order {
        ByteOrder::Little => "little-endian",
        ByteOrder::Big => "big-endian",
    };
    Ok(CogGeotiffInspection {
        byte_length: raw.len(),
        byte_order,
        is_bigtiff: doc.header.is_bigtiff,
        is_cog_layout: doc.is_cog_layout(),
        ifd_count: ifds.len(),
        ifds,
    })
}
