// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Full pure-Rust TIFF/GeoTIFF/COG tile decoding, HTTP `206` range planning,
//! and JPEG 2000 (`.jp2`/`.j2k`/`GeoJP2`/`GMLJP2`) inspection & decoding for `webizen_gis_bg.wasm`.

use locus_geospatial_codecs::{
    geotiff::{decode_geotiff, parse_geotiff_metadata, plan_cog_http_ranges, GeoKeyValue, GeoTransform},
    jpeg2000::{
        decode_j2k_or_jp2, inspect_jp2, parse_j2k_header, J2kDecodeOptions, JP2_SIGNATURE,
    },
    tiff::{parse_tiff, TiffDecodeOptions},
};
use serde::{Deserialize, Serialize};

pub const MAX_RASTER_PIXELS: usize = 4_194_304;
pub const MAX_RASTER_BYTES: usize = 64 * 1024 * 1024;

/// Decoded GeoTIFF/COG raster summary and band-0 `f32` samples.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeoTiffDecodeResult {
    pub width: u32,
    pub height: u32,
    pub samples_per_pixel: u16,
    pub is_cog_layout: bool,
    pub overview_count: usize,
    pub epsg_code: Option<u32>,
    pub nodata: Option<f64>,
    pub gdal_nodata_raw: Option<String>,
    pub geotiff_citations: Vec<String>,
    pub bounds: [f64; 4],
    pub band0_f32: Vec<f32>,
}

/// Planned HTTP `206` Range requests for a remote COG bbox window.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CogHttpRangeItem {
    pub start: u64,
    pub end_inclusive: u64,
    pub header_value: String,
}

/// Inspected JPEG 2000 (`.jp2` / `.j2k` / `GeoJP2` / `GMLJP2`) header metadata.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Jp2InspectionResult {
    pub is_jp2_container: bool,
    pub width: u32,
    pub height: u32,
    pub num_components: u16,
    pub bit_depth: u8,
    pub signed: bool,
    pub decomposition_levels: u8,
    pub has_geojp2: bool,
    pub gmljp2_epsg: Option<u32>,
    pub gmljp2_lower_corner: Option<[f64; 2]>,
    pub gmljp2_upper_corner: Option<[f64; 2]>,
}

/// Decoded JPEG 2000 image (RGBA8 bytes + optional georeferencing metadata).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Jp2DecodeResult {
    pub width: u32,
    pub height: u32,
    pub num_components: usize,
    pub decomposition_levels: u8,
    pub has_geojp2: bool,
    pub gmljp2_epsg: Option<u32>,
    pub rgba8: Vec<u8>,
}

/// Decode a Classic/BigTIFF GeoTIFF/COG IFD into typed band-0 `f32` samples with bounds & CRS.
pub fn decode_geotiff_tile_impl(raw: &[u8], ifd_index: usize) -> Result<GeoTiffDecodeResult, String> {
    let opts = TiffDecodeOptions {
        max_chunk_bytes: MAX_RASTER_BYTES,
        max_image_bytes: MAX_RASTER_BYTES,
    };
    let raster = decode_geotiff(raw, ifd_index, opts).map_err(|e| format!("GeoTIFF decode: {e}"))?;
    let px = (raster.width as usize)
        .checked_mul(raster.height as usize)
        .ok_or("GeoTIFF pixel count overflow")?;
    if px > MAX_RASTER_PIXELS {
        return Err(format!("GeoTIFF pixel count {px} exceeds cap {MAX_RASTER_PIXELS}"));
    }
    let spp = usize::from(raster.samples_per_pixel).max(1);
    let all = raster.samples.to_f32_vec();
    let band0_f32: Vec<f32> = if spp == 1 {
        all
    } else {
        all.iter().step_by(spp).copied().collect()
    };
    let geotiff_citations: Vec<String> = raster
        .metadata
        .geo_keys
        .values()
        .filter_map(|v| match v {
            GeoKeyValue::Text(s) if !s.is_empty() => Some(s.clone()),
            _ => None,
        })
        .collect();
    Ok(GeoTiffDecodeResult {
        width: raster.width,
        height: raster.height,
        samples_per_pixel: raster.samples_per_pixel,
        is_cog_layout: raster.is_cog_layout,
        overview_count: raster.overview_count,
        epsg_code: raster.metadata.epsg_code,
        nodata: raster.metadata.gdal_nodata,
        gdal_nodata_raw: raster.metadata.gdal_nodata_raw.clone(),
        geotiff_citations,
        bounds: raster.bounds(),
        band0_f32,
    })
}

/// Decode a TIFF/GeoTIFF IFD0 text tag (e.g. `270` `ImageDescription` or `34737`
/// `GEO_TEXT_PARAMS`) using UTF-8 or UTF-16 (LE/BE BOM or `Short` code units).
pub fn inspect_tiff_text_tag_utf8_utf16(raw: &[u8], tag: u16) -> Result<Option<String>, String> {
    let doc = parse_tiff(raw).map_err(|e| format!("TIFF parse: {e}"))?;
    let Some(ifd) = doc.ifds.first() else { return Ok(None); };
    let Some(entry) = ifd.entry(tag) else { return Ok(None); };
    entry
        .read_text(raw)
        .map(Some)
        .map_err(|e| format!("TIFF text tag {tag}: {e}"))
}

/// Plan coalesced HTTP `206` byte ranges for a CRS bounding box against a COG header buffer.
pub fn plan_cog_ranges_impl(
    header_bytes: &[u8],
    ifd_index: usize,
    bbox: [f64; 4],
    coalesce_gap_bytes: u64,
) -> Result<Vec<CogHttpRangeItem>, String> {
    let doc = parse_tiff(header_bytes).map_err(|e| format!("COG parse: {e}"))?;
    let ifd = doc.ifds.get(ifd_index).ok_or("COG IFD index out of bounds")?;
    let meta = parse_geotiff_metadata(&doc.ifds[0], header_bytes)
        .map_err(|e| format!("COG GeoKeys: {e}"))?;
    let mut gt = GeoTransform::from_metadata(&meta).map_err(|e| format!("COG transform: {e}"))?;
    if ifd_index > 0 {
        gt = gt.scaled(
            f64::from(doc.ifds[0].width) / f64::from(ifd.width),
            f64::from(doc.ifds[0].height) / f64::from(ifd.height),
        );
    }
    let plan = plan_cog_http_ranges(ifd, &gt, bbox, coalesce_gap_bytes, MAX_RASTER_BYTES as u64)
        .map_err(|e| format!("COG range plan: {e}"))?;
    Ok(plan
        .coalesced_ranges
        .into_iter()
        .map(|r| CogHttpRangeItem {
            start: r.start,
            end_inclusive: r.end_inclusive,
            header_value: r.http_header_value(),
        })
        .collect())
}

/// Inspect a `.jp2` container (`GeoJP2`/`GMLJP2`) or raw `.j2k` codestream header.
pub fn inspect_jpeg2000_impl(raw: &[u8]) -> Result<Jp2InspectionResult, String> {
    if raw.len() >= 12 && raw[..12] == JP2_SIGNATURE {
        let doc = inspect_jp2(raw).map_err(|e| format!("JP2 inspect: {e}"))?;
        let decomp = doc
            .codestream
            .and_then(|cs| parse_j2k_header(cs).ok())
            .map(|h| h.decomposition_levels)
            .unwrap_or(0);
        let (gml_epsg, gml_lo, gml_hi) = match doc.gmljp2 {
            Some(g) => (g.epsg_code, g.lower_corner, g.upper_corner),
            None => (None, None, None),
        };
        Ok(Jp2InspectionResult {
            is_jp2_container: true,
            width: doc.width,
            height: doc.height,
            num_components: doc.num_components,
            bit_depth: doc.bit_depth,
            signed: doc.signed,
            decomposition_levels: decomp,
            has_geojp2: doc.geojp2_geotiff.is_some(),
            gmljp2_epsg: gml_epsg,
            gmljp2_lower_corner: gml_lo,
            gmljp2_upper_corner: gml_hi,
        })
    } else {
        let hdr = parse_j2k_header(raw).map_err(|e| format!("J2K header: {e}"))?;
        let c0 = hdr.components.first().ok_or("J2K has zero components")?;
        Ok(Jp2InspectionResult {
            is_jp2_container: false,
            width: hdr.width(),
            height: hdr.height(),
            num_components: hdr.components.len() as u16,
            bit_depth: c0.bit_depth,
            signed: c0.signed,
            decomposition_levels: hdr.decomposition_levels,
            has_geojp2: false,
            gmljp2_epsg: None,
            gmljp2_lower_corner: None,
            gmljp2_upper_corner: None,
        })
    }
}

/// Decode a `.jp2` or `.j2k` image into RGBA8 with optional progressive resolution cap.
pub fn decode_jpeg2000_impl(
    raw: &[u8],
    max_res_level: Option<u8>,
) -> Result<Jp2DecodeResult, String> {
    let img = decode_j2k_or_jp2(
        raw,
        J2kDecodeOptions {
            decode_max_res_level: max_res_level,
            max_samples: MAX_RASTER_PIXELS * 16,
        },
    )
    .map_err(|e| format!("JPEG 2000 decode: {e}"))?;
    let rgba8 = img.to_rgba8().map_err(|e| format!("JPEG 2000 RGBA8: {e}"))?;
    Ok(Jp2DecodeResult {
        width: img.width,
        height: img.height,
        num_components: img.components.len(),
        decomposition_levels: img.decomposition_levels,
        has_geojp2: img.geojp2_geotiff.is_some(),
        gmljp2_epsg: img.gmljp2.and_then(|g| g.epsg_code),
        rgba8,
    })
}
