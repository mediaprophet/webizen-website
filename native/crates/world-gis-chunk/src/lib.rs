// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Lazy-loaded Webizen GIS WASM chunk (`webizen_gis_bg.wasm`).
//!
//! Compiles `locus-geospatial-codecs` with full `pmtiles-brotli`, `pmtiles-zstd`, and
//! `lidar-laz` codecs, Cloud Optimized GeoTIFF (COG) IFD/tile-offset validation, and
//! `terrain-erosion-solvers` hydrology without inflating the `webizen_world_bg.wasm` core.

#![forbid(unsafe_code)]

pub mod cog;
pub mod decode;
pub mod raster_codecs;

#[cfg(test)]
mod tests;

pub use cog::{inspect_cog_geotiff_impl, CogGeotiffInspection, CogIfdSummary};
pub use decode::{
    chunk_capabilities_info, decode_landxml_summary_impl, decode_lidar_points_impl,
    decode_pmtiles_tile_impl, solve_dem_hydrology_impl, DemHydrologyResult, GisChunkCapabilities,
    LandXmlSummaryResult, LidarDecodeResult, PmTilesDecodeResult, MAX_DEM_CELLS,
    MAX_LIDAR_POINTS, MAX_PMTILES_TILE_BYTES,
};
pub use raster_codecs::{
    decode_geotiff_tile_impl, decode_jpeg2000_impl, inspect_jpeg2000_impl,
    inspect_tiff_text_tag_utf8_utf16, plan_cog_ranges_impl, CogHttpRangeItem, GeoTiffDecodeResult,
    Jp2DecodeResult, Jp2InspectionResult, MAX_RASTER_BYTES, MAX_RASTER_PIXELS,
};

#[cfg(target_arch = "wasm32")]
mod wasm_api {
    use super::{cog, decode};
    use serde::Serialize;
    use wasm_bindgen::prelude::*;

    fn to_js_value<T: Serialize>(value: &T) -> Result<JsValue, JsValue> {
        let json = serde_json::to_string(value)
            .map_err(|e| JsValue::from_str(&format!("GIS chunk serialization error: {e}")))?;
        js_sys::JSON::parse(&json)
    }

    /// Decode a PMTiles v3 tile at `(z, x, y)` using full Gzip, Brotli, and Zstd support.
    #[wasm_bindgen]
    pub fn decode_pmtiles_tile(
        pmtiles_bytes: &[u8],
        z: u8,
        x: u32,
        y: u32,
    ) -> Result<JsValue, JsValue> {
        let res = decode::decode_pmtiles_tile_impl(pmtiles_bytes, z, x, y)
            .map_err(|e| JsValue::from_str(&e))?;
        to_js_value(&res)
    }

    /// Decode ASPRS LAS 1.1–1.4 or LASzip LAZ point cloud bytes with fail-closed bounds.
    #[wasm_bindgen]
    pub fn decode_lidar_points(raw: &[u8]) -> Result<JsValue, JsValue> {
        let res = decode::decode_lidar_points_impl(raw).map_err(|e| JsValue::from_str(&e))?;
        to_js_value(&res)
    }

    /// Inspect a Cloud Optimized GeoTIFF (COG) header, IFD chain, GeoKeys, and tile offsets.
    #[wasm_bindgen]
    pub fn inspect_cog_geotiff(raw: &[u8]) -> Result<JsValue, JsValue> {
        let res = cog::inspect_cog_geotiff_impl(raw).map_err(|e| JsValue::from_str(&e))?;
        to_js_value(&res)
    }

    /// Decode a Classic/BigTIFF GeoTIFF/COG IFD into band-0 `f32` samples with bounds & EPSG CRS.
    #[wasm_bindgen]
    pub fn decode_geotiff_tile(raw: &[u8], ifd_index: usize) -> Result<JsValue, JsValue> {
        let res = super::raster_codecs::decode_geotiff_tile_impl(raw, ifd_index)
            .map_err(|e| JsValue::from_str(&e))?;
        to_js_value(&res)
    }

    /// Plan coalesced HTTP `206` byte ranges for a CRS bounding box on a COG header buffer.
    #[wasm_bindgen]
    pub fn plan_cog_ranges(
        header_bytes: &[u8],
        ifd_index: usize,
        min_x: f64,
        min_y: f64,
        max_x: f64,
        max_y: f64,
        coalesce_gap_bytes: u64,
    ) -> Result<JsValue, JsValue> {
        let res = super::raster_codecs::plan_cog_ranges_impl(
            header_bytes,
            ifd_index,
            [min_x, min_y, max_x, max_y],
            coalesce_gap_bytes,
        )
        .map_err(|e| JsValue::from_str(&e))?;
        to_js_value(&res)
    }

    /// Inspect a JPEG 2000 (`.jp2`/`GeoJP2`/`GMLJP2`/`.j2k`) header.
    #[wasm_bindgen]
    pub fn inspect_jpeg2000(raw: &[u8]) -> Result<JsValue, JsValue> {
        let res = super::raster_codecs::inspect_jpeg2000_impl(raw)
            .map_err(|e| JsValue::from_str(&e))?;
        to_js_value(&res)
    }

    /// Decode a JPEG 2000 (`.jp2`/`.j2k`) image into RGBA8 with optional progressive resolution cap.
    #[wasm_bindgen]
    pub fn decode_jpeg2000(raw: &[u8], max_res_level: Option<u8>) -> Result<JsValue, JsValue> {
        let res = super::raster_codecs::decode_jpeg2000_impl(raw, max_res_level)
            .map_err(|e| JsValue::from_str(&e))?;
        to_js_value(&res)
    }

    /// Solve DEM priority-flood conditioning, D8 flow accumulation, and lacustrine lake fill.
    #[wasm_bindgen]
    pub fn solve_dem_hydrology(
        heights_f32: &[f32],
        width: usize,
        height: usize,
        water_floor_m: f32,
    ) -> Result<JsValue, JsValue> {
        let res = decode::solve_dem_hydrology_impl(heights_f32, width, height, water_floor_m)
            .map_err(|e| JsValue::from_str(&e))?;
        to_js_value(&res)
    }

    /// Parse and summarize a UTF-8 LandXML alignment/TIN surface payload.
    #[wasm_bindgen]
    pub fn decode_landxml_summary(xml_bytes: &[u8]) -> Result<JsValue, JsValue> {
        let res = decode::decode_landxml_summary_impl(xml_bytes)
            .map_err(|e| JsValue::from_str(&e))?;
        to_js_value(&res)
    }

    /// Return static capability metadata for `webizen_gis_bg.wasm`.
    #[wasm_bindgen]
    pub fn chunk_capabilities() -> JsValue {
        to_js_value(&decode::chunk_capabilities_info()).unwrap_or(JsValue::NULL)
    }
}

#[cfg(target_arch = "wasm32")]
pub use wasm_api::{
    chunk_capabilities, decode_geotiff_tile, decode_jpeg2000, decode_landxml_summary,
    decode_lidar_points, decode_pmtiles_tile, inspect_cog_geotiff, inspect_jpeg2000,
    plan_cog_ranges, solve_dem_hydrology,
};
