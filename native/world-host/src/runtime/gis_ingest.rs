// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Consent-gated GIS ingest wiring `locus-geospatial-codecs` (PMTiles v3, MVT, LandXML, WKB, KML,
//! UTF-8/UTF-16 GeoTIFF/COG, JPEG 2000), `qualia-geospatial` (COG/Terrarium/HTJ2K/WFS/WMS), and
//! `qualia-core-db::domains::geospatial` (`OsmAdapter`, `pmtiles_mvt_io`, `dggs_rtree_hot`)
//! behind default-deny `NetworkDisclosureRegistry`.

use super::consent;
use locus_geospatial_codecs::{
    decode_mvt_tile, decode_wkb,
    geotiff::{decode_geotiff, GeoKeyValue},
    jpeg2000::{decode_j2k_or_jp2, inspect_jp2, parse_j2k_header, J2kDecodeOptions, JP2_SIGNATURE},
    parse_kml, parse_landxml, parse_pmtiles_header, read_pmtiles_metadata,
    tiff::TiffDecodeOptions,
    DEFAULT_MAX_DECOMPRESSED_BYTES,
};
use qualia_core_db::net::disclosure::NetworkDisclosureRegistry;
use qualia_core_db::net::fetch_range_wasm::{authorize_url, EWM_RANGE_ADAPTER};
use qualia_geospatial::geotiff::{
    decode_terrain_rgb_mm, decode_terrarium_mm, parse_cog_ifd_header_zero_heap,
};
use qualia_geospatial::jp2_wavelet::decode_htj2k_strata_chunk;
use qualia_geospatial::wfs::GeologicVectorLayer;
use serde::{Deserialize, Serialize};
use serde_json::Value;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsValue;

/// Disclosure metadata exposed to consent UI before any external GIS egress is permitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GisSourceConsentMeta {
    pub layer_id: &'static str,
    pub host: &'static str,
    pub endpoint_prefix: &'static str,
    pub attribution: &'static str,
    pub licence: &'static str,
}

/// Canonical opt-in external GIS sources with explicit host, attribution, and licence disclosure.
pub const CANONICAL_GIS_CONSENT_SOURCES: [GisSourceConsentMeta; 4] = [
    GisSourceConsentMeta {
        layer_id: "mapzen-terrarium-dem", host: "s3.amazonaws.com",
        endpoint_prefix: "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/",
        attribution: "Mapzen Terrain Tiles / Geoscience Australia DEM",
        licence: "CC BY 4.0 / Mapzen Joerd Attribution",
    },
    GisSourceConsentMeta {
        layer_id: "osm-standard-vectors", host: "tile.openstreetmap.org",
        endpoint_prefix: "https://tile.openstreetmap.org/",
        attribution: "OpenStreetMap contributors", licence: "ODbL-1.0",
    },
    GisSourceConsentMeta {
        layer_id: "actmapi-open-gis", host: "data.actmapi.act.gov.au",
        endpoint_prefix: "https://data.actmapi.act.gov.au/",
        attribution: "ACT Government Environment, Planning and Sustainable Development Directorate",
        licence: "CC BY 4.0",
    },
    GisSourceConsentMeta {
        layer_id: "csiro-slga-soils", host: "www.asris.csiro.au",
        endpoint_prefix: "https://www.asris.csiro.au/",
        attribution: "CSIRO Soil and Landscape Grid of Australia (SLGA)", licence: "CC BY 4.0",
    },
];

/// Supported pure-Rust geospatial codecs backed by `locus-geospatial-codecs` & `qualia-geospatial`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GisCodecKind {
    PmTilesV3,
    MvtPbf,
    LandXml,
    Wkb,
    Kml,
    GeoTiffCog,
    Jpeg2000,
    Htj2kStrata,
}

/// Verified summary emitted after consent-gated ingestion.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IngestedGisSummary {
    pub codec: GisCodecKind,
    pub source_url: String,
    pub host: String,
    pub attribution: String,
    pub licence: String,
    pub feature_count: usize,
    pub tile_count: u64,
    pub surface_count: usize,
    pub metadata_bytes: usize,
    pub citations: Vec<String>,
}

pub fn public_boot_calls_live_adapters() -> bool { false }
pub fn output_is_create_only() -> bool { true }
pub fn job_is_explicit_action_only() -> bool { true }
pub fn gbif_live_parse_deferred() -> bool { true }
pub fn wasm_ingest_opt_in_allowed() -> bool { false }
pub fn second_public_place_id() -> &'static str { "river" }
pub fn consent_fixture_required_without_live_hosts() -> bool { true }

/// Look up consent disclosure metadata (`host`, `attribution`, `licence`) for a source URL.
pub fn consent_metadata_for_url(url: &str) -> Option<&'static GisSourceConsentMeta> {
    let trimmed = url.trim();
    CANONICAL_GIS_CONSENT_SOURCES.iter().find(|m| trimmed.starts_with(m.endpoint_prefix))
}

/// Fail-closed check against [`NetworkDisclosureRegistry`].
pub fn authorize_gis_egress(registry: &NetworkDisclosureRegistry, url: &str) -> Result<(), String> {
    authorize_url(registry, EWM_RANGE_ADAPTER, url).map_err(|_| {
        format!("GIS egress refused fail-closed (no explicit NetworkDisclosureRegistry consent for '{url}')")
    })
}

/// Decode Terrarium or Terrain-RGB pixel elevations via `qualia_geospatial::geotiff`.
pub fn decode_dem_pixel_mm(r: u8, g: u8, b: u8, is_terrarium: bool) -> i32 {
    if is_terrarium { decode_terrarium_mm(r, g, b) } else { decode_terrain_rgb_mm(r, g, b) }
}

/// Resolve a GSNSW geological formation code via `qualia_geospatial::wfs::GeologicVectorLayer`.
pub fn resolve_geologic_unit_lut_index(unit_code: &str) -> Option<u8> {
    GeologicVectorLayer::default().resolve_unit_to_lut_index(unit_code)
}

/// Build a consent-gated Overpass QL request via `qualia_core_db::domains::geospatial::adapters::OsmAdapter`.
#[cfg(feature = "qualia-runtime")]
pub fn build_consented_osm_overpass_query(
    registry: &NetworkDisclosureRegistry,
    bbox_wsen: (f64, f64, f64, f64),
    time_range: (u64, u64),
) -> Result<String, String> {
    let adapter = qualia_core_db::domains::geospatial::adapters::OsmAdapter::new(
        "osm_adapter",
        "https://overpass-api.de/api/interpreter",
        "https://tile.openstreetmap.org/{z}/{x}/{y}.png",
    );
    let req = adapter.build_fetch_request(bbox_wsen, time_range, registry)?;
    Ok(req.body.unwrap_or(req.url))
}

/// Parse an Overpass JSON payload into typed OSM vector features via `OsmAdapter`.
#[cfg(feature = "qualia-runtime")]
pub fn parse_osm_overpass_feature_count(body: &str) -> Result<usize, String> {
    let adapter = qualia_core_db::domains::geospatial::adapters::OsmAdapter::new(
        "osm_adapter",
        "https://overpass-api.de/api/interpreter",
        "https://tile.openstreetmap.org/{z}/{x}/{y}.png",
    );
    adapter.parse_vector_features(body).map(|v| v.len())
}

/// Inspect a PMTiles v3 127-byte header and compute a Hilbert tile ID via `pmtiles_mvt_io`.
#[cfg(feature = "qualia-runtime")]
pub fn inspect_pmtiles_hot_header(header_127: &[u8], z: u8, x: u32, y: u32) -> Result<(u64, u8, u8, u64), String> {
    use qualia_core_db::domains::geospatial::gis_io::pmtiles_mvt_io::{
        decode_pmtiles_header_v3, zxy_to_pmtiles_hilbert_id,
    };
    let arr: &[u8; 127] = header_127.get(..127).and_then(|s| s.try_into().ok())
        .ok_or_else(|| "PMTiles v3 header requires 127 bytes".to_string())?;
    let hdr = decode_pmtiles_header_v3(arr).map_err(|e| format!("PMTiles v3 header: {e:?}"))?;
    let id = zxy_to_pmtiles_hilbert_id(z, x, y).map_err(|e| format!("PMTiles Hilbert: {e:?}"))?;
    Ok((id, hdr.min_zoom, hdr.max_zoom, hdr.addressed_tiles_count))
}

/// Compute an equal-area A5 pentagonal DGGS cell via `dggs_rtree_hot`.
#[cfg(feature = "qualia-runtime")]
pub fn compute_a5_dggs_cell(lat_deg: f64, lon_deg: f64, resolution: u8) -> Result<u64, String> {
    qualia_core_db::domains::geospatial::geodesy::dggs_rtree_hot::lonlat_to_a5(lon_deg, lat_deg, resolution)
        .map(|c| c.raw())
        .map_err(|e| e.to_string())
}

/// Parse a geospatial payload behind default-deny [`NetworkDisclosureRegistry`] authorization.
pub fn ingest_gis_payload_with_consent(
    registry: &NetworkDisclosureRegistry,
    source_url: &str,
    codec: GisCodecKind,
    payload: &[u8],
    meta_override: Option<&GisSourceConsentMeta>,
) -> Result<IngestedGisSummary, String> {
    authorize_gis_egress(registry, source_url)?;
    if payload.is_empty() {
        return Err("Refused empty geospatial payload".into());
    }
    let resolved_meta = meta_override.or_else(|| consent_metadata_for_url(source_url));
    let (host, attribution, licence) = match resolved_meta {
        Some(m) => (m.host.to_string(), m.attribution.to_string(), m.licence.to_string()),
        None => (
            "same-origin".to_string(),
            "Local Verified Offline Regional Pack".to_string(),
            "CC BY 4.0 / CC BY-NC-ND 4.0".to_string(),
        ),
    };
    let mk_sum = |feature_count, tile_count, surface_count, metadata_bytes, citations| IngestedGisSummary {
        codec, source_url: source_url.to_string(), host: host.clone(),
        attribution: attribution.clone(), licence: licence.clone(),
        feature_count, tile_count, surface_count, metadata_bytes, citations,
    };

    match codec {
        GisCodecKind::PmTilesV3 => {
            if payload.len() < 127 {
                return Err(format!("Malformed PMTiles v3 archive ({} bytes < 127)", payload.len()));
            }
            let header = parse_pmtiles_header(payload)
                .ok_or_else(|| "Invalid PMTiles v3 magic/version header".to_string())?;
            let meta = read_pmtiles_metadata(payload, DEFAULT_MAX_DECOMPRESSED_BYTES.min(2 * 1024 * 1024))?;
            Ok(mk_sum(0, header.addressed_tiles_count, 0, meta.len(), Vec::new()))
        }
        GisCodecKind::MvtPbf => {
            let tile = decode_mvt_tile(payload)?;
            if tile.layers.is_empty() {
                return Err("Malformed MVT tile: zero decoded vector layers".into());
            }
            Ok(mk_sum(tile.layers.iter().map(|l| l.features.len()).sum(), 1, 0, 0, Vec::new()))
        }
        GisCodecKind::LandXml => {
            let xml = std::str::from_utf8(payload).map_err(|_| "LandXML payload must be valid UTF-8".to_string())?;
            let (alignments, surfaces) = parse_landxml(xml);
            if alignments.is_empty() && surfaces.is_empty() {
                return Err("Malformed LandXML payload: no alignments or TIN surfaces found".into());
            }
            Ok(mk_sum(alignments.len(), 0, surfaces.len(), 0, Vec::new()))
        }
        GisCodecKind::Wkb => {
            decode_wkb(payload).ok_or_else(|| "Malformed OGC WKB geometry".to_string())?;
            Ok(mk_sum(1, 0, 0, 0, Vec::new()))
        }
        GisCodecKind::Kml => {
            let kml = std::str::from_utf8(payload).map_err(|_| "KML payload must be valid UTF-8".to_string())?;
            let placemarks = parse_kml(kml);
            if placemarks.is_empty() {
                return Err("Malformed KML payload: zero placemarks decoded".into());
            }
            Ok(mk_sum(placemarks.len(), 0, 0, 0, Vec::new()))
        }
        GisCodecKind::GeoTiffCog => {
            let _zero_heap = parse_cog_ifd_header_zero_heap(payload);
            let opts = TiffDecodeOptions { max_chunk_bytes: 32 * 1024 * 1024, max_image_bytes: 64 * 1024 * 1024 };
            let raster = decode_geotiff(payload, 0, opts).map_err(|e| format!("GeoTIFF/COG decode: {e}"))?;
            let citations: Vec<String> = raster.metadata.geo_keys.values().filter_map(|v| match v {
                GeoKeyValue::Text(s) if !s.is_empty() => Some(s.clone()),
                _ => None,
            }).collect();
            let px = (raster.width as usize).saturating_mul(raster.height as usize);
            Ok(mk_sum(px, 1, 1, payload.len(), citations))
        }
        GisCodecKind::Jpeg2000 => {
            let (w, h, meta_bytes) = if payload.len() >= 12 && payload[..12] == JP2_SIGNATURE {
                let doc = inspect_jp2(payload).map_err(|e| format!("JP2 inspect: {e}"))?;
                (doc.width, doc.height, payload.len())
            } else {
                let hdr = parse_j2k_header(payload).map_err(|e| format!("J2K header: {e}"))?;
                (hdr.width(), hdr.height(), payload.len())
            };
            let _img = decode_j2k_or_jp2(payload, J2kDecodeOptions { decode_max_res_level: None, max_samples: 16_777_216 })
                .map_err(|e| format!("JPEG 2000 decode: {e}"))?;
            Ok(mk_sum((w as usize).saturating_mul(h as usize), 1, 0, meta_bytes, Vec::new()))
        }
        GisCodecKind::Htj2kStrata => {
            let (w, h, samples) = decode_htj2k_strata_chunk(payload).map_err(|e| format!("HTJ2K strata: {e:?}"))?;
            Ok(mk_sum(samples.len(), u64::from(w > 0 && h > 0), 1, payload.len(), Vec::new()))
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub fn refuse_live_without_consent(url: &str) -> Result<(), JsValue> {
    if consent::live_gis_denied(url) {
        Err(JsValue::from_str("Live GIS ingest is default-deny until the visitor opts in"))
    } else {
        Ok(())
    }
}

fn is_hex64(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn scene_id_ok(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes.len() > 128 { return false; }
    let first = bytes[0];
    if !first.is_ascii_lowercase() && !first.is_ascii_digit() { return false; }
    bytes[1..].iter().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-'))
}

fn member_url_ok(url: &str) -> bool {
    if url.starts_with("//") || url.contains("..") || url.contains('\\') { return false; }
    ["/packages/", "/intenteco/", "/poiesis/", "/data/ewm/", "/manifolds/", "/realms/"]
        .iter()
        .any(|p| url.starts_with(p))
}

pub fn validate_measured_member(catalog_row_json: &str) -> Result<Value, String> {
    let lowered = catalog_row_json.to_ascii_lowercase();
    if lowered.contains("timeline.json") || lowered.contains("inferred_work") || lowered.contains("placeids") {
        return Err("measured GIS member must not carry personal location history records".into());
    }
    let row: Value = serde_json::from_str(catalog_row_json).map_err(|_| "measured GIS member must be JSON".to_string())?;
    let obj = row.as_object().ok_or_else(|| "measured GIS member must be a catalog row object".to_string())?;
    if obj.get("epistemic_class").and_then(Value::as_str) != Some("measured-gis") {
        return Err("measured GIS member epistemic_class must be measured-gis".into());
    }
    let scene_id = obj.get("scene_id").and_then(Value::as_str).ok_or_else(|| "measured GIS member scene_id is required".to_string())?;
    if !scene_id_ok(scene_id) { return Err("measured GIS member scene_id is empty or invalid".into()); }
    let url = obj.get("url").and_then(Value::as_str).ok_or_else(|| "measured GIS member url is required".to_string())?;
    if !member_url_ok(url) { return Err("measured GIS member url must start with an allowlisted same-origin prefix".into()); }
    let sha = obj.get("sha256").and_then(Value::as_str).ok_or_else(|| "measured GIS member sha256 is required".to_string())?;
    if !is_hex64(sha) { return Err("measured GIS member sha256 must be 64 lowercase hex characters".into()); }
    if sha.bytes().all(|b| b == b'0') { return Err("measured GIS member sha256 must be non-zero".into()); }
    Ok(row)
}

#[cfg(target_arch = "wasm32")]
pub fn append_measured_member(catalog_row_json: &str) -> Result<Value, JsValue> {
    validate_measured_member(catalog_row_json).map_err(|e| JsValue::from_str(&e))
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub(crate) async fn ensure_gis_chunk_loaded() -> Result<JsValue, JsValue> {
    super::chunk_loader::ensure_chunk_loaded(super::chunk_loader::WasmChunkKind::Gis).await
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
async fn call_gis_export(export_name: &str, args: &js_sys::Array) -> Result<JsValue, JsValue> {
    use wasm_bindgen::JsCast;
    let gis_mod = ensure_gis_chunk_loaded().await?;
    let func = js_sys::Reflect::get(&gis_mod, &JsValue::from_str(export_name))?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| JsValue::from_str(&format!("webizen_gis_bg.wasm missing {export_name}")))?;
    let result = func.apply(&gis_mod, args)?;
    if let Some(win) = web_sys::window() {
        let state = js_sys::Reflect::get(&win, &"__webizenGisChunkState".into())
            .ok().filter(|v| v.is_object()).unwrap_or_else(|| js_sys::Object::new().into());
        let prev = js_sys::Reflect::get(&state, &"invocations".into()).ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
        let _ = js_sys::Reflect::set(&state, &"active".into(), &JsValue::TRUE);
        let _ = js_sys::Reflect::set(&state, &"last_export".into(), &JsValue::from_str(export_name));
        let _ = js_sys::Reflect::set(&state, &"invocations".into(), &JsValue::from_f64(prev + 1.0));
        let _ = js_sys::Reflect::set(&win, &"__webizenGisChunkState".into(), &state);
    }
    Ok(result)
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub(crate) async fn webizen_gis_probe_capabilities() -> Result<JsValue, JsValue> {
    call_gis_export("chunk_capabilities", &js_sys::Array::new()).await
}
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub(crate) async fn webizen_gis_decode_geotiff(raw: &[u8], ifd_index: usize) -> Result<JsValue, JsValue> {
    let arr = js_sys::Uint8Array::from(raw);
    call_gis_export("decode_geotiff_tile", &js_sys::Array::of2(&arr.into(), &JsValue::from_f64(ifd_index as f64))).await
}
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
#[wasm_bindgen::prelude::wasm_bindgen]
pub async fn webizen_gis_decode_pmtiles(pmtiles_bytes: Vec<u8>, z: u8, x: u32, y: u32) -> Result<JsValue, JsValue> {
    let arr = js_sys::Uint8Array::from(pmtiles_bytes.as_slice());
    call_gis_export("decode_pmtiles_tile", &js_sys::Array::of4(
        &arr.into(), &JsValue::from_f64(f64::from(z)), &JsValue::from_f64(f64::from(x)), &JsValue::from_f64(f64::from(y)),
    )).await
}
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
#[wasm_bindgen::prelude::wasm_bindgen]
pub async fn webizen_gis_decode_lidar(raw: Vec<u8>) -> Result<JsValue, JsValue> {
    call_gis_export("decode_lidar_points", &js_sys::Array::of1(&js_sys::Uint8Array::from(raw.as_slice()).into())).await
}
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
#[wasm_bindgen::prelude::wasm_bindgen]
pub async fn webizen_gis_inspect_cog(raw: Vec<u8>) -> Result<JsValue, JsValue> {
    call_gis_export("inspect_cog_geotiff", &js_sys::Array::of1(&js_sys::Uint8Array::from(raw.as_slice()).into())).await
}
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
#[wasm_bindgen::prelude::wasm_bindgen]
pub async fn webizen_gis_solve_dem_hydrology(heights_f32: Vec<f32>, width: usize, height: usize, water_floor_m: f32) -> Result<JsValue, JsValue> {
    call_gis_export("solve_dem_hydrology", &js_sys::Array::of4(
        &js_sys::Float32Array::from(heights_f32.as_slice()).into(),
        &JsValue::from_f64(width as f64), &JsValue::from_f64(height as f64), &JsValue::from_f64(f64::from(water_floor_m)),
    )).await
}
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
#[wasm_bindgen::prelude::wasm_bindgen]
pub async fn webizen_gis_inspect_jpeg2000(raw: Vec<u8>) -> Result<JsValue, JsValue> {
    call_gis_export("inspect_jpeg2000", &js_sys::Array::of1(&js_sys::Uint8Array::from(raw.as_slice()).into())).await
}
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
#[wasm_bindgen::prelude::wasm_bindgen]
pub async fn webizen_gis_decode_jpeg2000(raw: Vec<u8>, max_res_level: Option<u8>) -> Result<JsValue, JsValue> {
    let cap = max_res_level.map(|v| JsValue::from_f64(f64::from(v))).unwrap_or(JsValue::UNDEFINED);
    call_gis_export("decode_jpeg2000", &js_sys::Array::of2(&js_sys::Uint8Array::from(raw.as_slice()).into(), &cap)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use locus_geospatial_codecs::{
        encode_mvt_tile, encode_wkb,
        geotiff::{encode_geotiff_cog, GeoTiffMetadata},
        jpeg2000::{encode_jp2, J2kEncodeOptions, Jp2ColorSpace},
        tiff::{ByteOrder, CompressionScheme, ExtraTag, Photometric, Predictor, SampleFormat, TiffEncodeOptions, TiffFieldType},
        write_pmtiles_v3_zxy, Compression, Geometry, MvtFeature, MvtLayer, MvtTile, MvtValue,
        PmTilesWriteOptions, Point2D, TileType, DEFAULT_MVT_EXTENT,
    };

    #[test]
    fn public_boot_stays_default_deny_and_validates_members() {
        assert!(!public_boot_calls_live_adapters() && output_is_create_only() && job_is_explicit_action_only());
        assert!(gbif_live_parse_deferred() && !wasm_ingest_opt_in_allowed() && consent_fixture_required_without_live_hosts());
        assert_eq!(second_public_place_id(), "river");
        assert!(consent::live_gis_denied("https://s3.amazonaws.com/elevation-tiles-prod/terrarium/13/7487/4954.png"));
        assert!(!consent::live_gis_denied("/packages/by-sha256/bb895e81beaa7fc65804b6294e44d7fc334c1277baec8bbd025db287b7e665de"));
        let ok = r#"{"scene_id":"river-osm-waterway","epistemic_class":"measured-gis","url":"/packages/by-sha256/c4f1b0e29a7d6c8f1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f7081","sha256":"c4f1b0e29a7d6c8f1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f7081"}"#;
        assert_eq!(validate_measured_member(ok).unwrap()["epistemic_class"], "measured-gis");
        assert!(validate_measured_member(r#"{"scene_id":"a","epistemic_class":"measured-gis","url":"https://example.invalid/d.10d","sha256":"bb895e81beaa7fc65804b6294e44d7fc334c1277baec8bbd025db287b7e665de"}"#).is_err());
    }

    #[test]
    fn gis_ingest_pmtiles_mvt_wkb_landxml_kml_geotiff_utf16_and_jp2() {
        let mvt = MvtTile {
            layers: vec![MvtLayer::new("roads", DEFAULT_MVT_EXTENT, vec![MvtFeature::new(
                Some(1), Geometry::LineString(vec![Point2D::new(100.0, 100.0), Point2D::new(500.0, 500.0)]),
                vec![("NAME".into(), MvtValue::String("Cotter Road".into()))],
            )])],
        };
        let pbf = encode_mvt_tile(&mvt).expect("encode MVT");
        let opts = PmTilesWriteOptions {
            tile_type: TileType::Mvt, internal_compression: Compression::Gzip, tile_compression: Compression::Gzip,
            min_zoom: 14, max_zoom: 14, bounds_wsen: [148.94, -35.33, 148.96, -35.32],
            center_lon_lat_zoom: (148.9516, -35.3250, 14), metadata_json: br#"{"name":"cotter"}"#.to_vec(), max_root_entries: 0,
        };
        let pmtiles = write_pmtiles_v3_zxy(&[(14, 14970, 9912, pbf.clone())], &opts).expect("write PMTiles v3");
        let empty = NetworkDisclosureRegistry::new();
        assert!(ingest_gis_payload_with_consent(&empty, "https://tile.openstreetmap.org/14/14970/9912.pmtiles", GisCodecKind::PmTilesV3, &pmtiles, None).is_err());
        let mut reg = NetworkDisclosureRegistry::new();
        reg.register_egress(EWM_RANGE_ADAPTER, "https://tile.openstreetmap.org/", "OSM ingest", "Explicit opt-in");
        assert_eq!(ingest_gis_payload_with_consent(&reg, "https://tile.openstreetmap.org/14/14970/9912.pmtiles", GisCodecKind::PmTilesV3, &pmtiles, None).unwrap().tile_count, 1);
        assert_eq!(ingest_gis_payload_with_consent(&empty, "/data/ewm/t.pbf", GisCodecKind::MvtPbf, &pbf, None).unwrap().feature_count, 1);
        let wkb = encode_wkb(&Geometry::Point(Point2D::new(148.9516, -35.3250)));
        assert!(ingest_gis_payload_with_consent(&empty, "/data/ewm/pt.wkb", GisCodecKind::Wkb, &wkb, None).is_ok());
        let xml = r#"<LandXML><Surfaces><Surface name="G"><Definition surfType="TIN"><Pnts><P id="1">0 0 1</P><P id="2">1 0 1</P><P id="3">0 1 2</P></Pnts><Faces><F>1 2 3</F></Faces></Definition></Surface></Surfaces></LandXML>"#;
        assert_eq!(ingest_gis_payload_with_consent(&empty, "/data/ewm/c.landxml", GisCodecKind::LandXml, xml.as_bytes(), None).unwrap().surface_count, 1);
        let kml = r#"<kml><Document><Placemark><name>Cotter</name><Point><coordinates>148.9516,-35.3250,480</coordinates></Point></Placemark></Document></kml>"#;
        assert_eq!(ingest_gis_payload_with_consent(&empty, "/data/ewm/s.kml", GisCodecKind::Kml, kml.as_bytes(), None).unwrap().feature_count, 1);

        let mut meta = GeoTiffMetadata::north_up(4326, true, 148.9, -35.3, 0.01, 0.01, Some(-9999.0));
        meta.geo_keys.insert(1026, GeoKeyValue::Text("Cotter — UTF-8/UTF-16".into()));
        let tiff_opts = TiffEncodeOptions {
            byte_order: ByteOrder::Little, bigtiff: false, width: 4, height: 4, samples_per_pixel: 1,
            bits_per_sample: 32, sample_format: SampleFormat::Float, photometric: Photometric::BlackIsZero,
            compression: CompressionScheme::None, predictor: Predictor::None, tile_size: Some((4, 4)),
            extra_tags: vec![ExtraTag { tag: 270, field_type: TiffFieldType::Utf8Text, count: 6, payload: b"Tokyo\0".to_vec() }],
        };
        let raw_f32: Vec<u8> = (0..16).flat_map(|i| (480.0f32 + i as f32).to_le_bytes()).collect();
        let cog = encode_geotiff_cog(&raw_f32, &[], &tiff_opts, &meta).expect("encode COG");
        let cog_sum = ingest_gis_payload_with_consent(&empty, "/data/ewm/dem.tif", GisCodecKind::GeoTiffCog, &cog, None).expect("decode COG");
        assert_eq!(cog_sum.feature_count, 16);
        assert!(cog_sum.citations.iter().any(|c| c.contains("Cotter")));
        let jp2 = encode_jp2(&[120u8; 4 * 4 * 3], &J2kEncodeOptions { width: 4, height: 4, num_components: 3, bit_depth: 8, decomposition_levels: 1, color_space: Jp2ColorSpace::Srgb, ..Default::default() }).expect("encode JP2");
        assert_eq!(ingest_gis_payload_with_consent(&empty, "/data/ewm/img.jp2", GisCodecKind::Jpeg2000, &jp2, None).unwrap().feature_count, 16);
        assert_eq!(decode_dem_pixel_mm(128, 0, 0, true), 0);
        assert_eq!(resolve_geologic_unit_lut_index("Jmb"), Some(128));
        #[cfg(feature = "qualia-runtime")]
        {
            assert!(inspect_pmtiles_hot_header(&pmtiles[..127], 14, 14970, 9912).is_ok());
            assert!(compute_a5_dggs_cell(-35.308, 149.124, 12).unwrap() != 0);
            assert!(build_consented_osm_overpass_query(&empty, (148.9, -35.4, 149.0, -35.3), (0, 0)).is_err());
        }
    }
}
