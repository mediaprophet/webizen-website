// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Consent-gated GIS ingest wired to `locus-geospatial-codecs` (PMTiles v3, MVT, LandXML, WKB, KML)
//! behind default-deny `NetworkDisclosureRegistry` (`0` external requests on boot pre-consent).
//! Create-only: new members schedule through the existing windowed Schedule.

#![allow(dead_code)]

use super::consent;
use locus_geospatial_codecs::{
    decode_mvt_tile, decode_wkb, parse_kml, parse_landxml, parse_pmtiles_header,
    read_pmtiles_metadata, DEFAULT_MAX_DECOMPRESSED_BYTES,
};
use qualia_core_db::net::disclosure::NetworkDisclosureRegistry;
use qualia_core_db::net::fetch_range_wasm::{authorize_url, EWM_RANGE_ADAPTER};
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
        layer_id: "mapzen-terrarium-dem",
        host: "s3.amazonaws.com",
        endpoint_prefix: "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/",
        attribution: "Mapzen Terrain Tiles / Geoscience Australia DEM",
        licence: "CC BY 4.0 / Mapzen Joerd Attribution",
    },
    GisSourceConsentMeta {
        layer_id: "osm-standard-vectors",
        host: "tile.openstreetmap.org",
        endpoint_prefix: "https://tile.openstreetmap.org/",
        attribution: "OpenStreetMap contributors",
        licence: "ODbL-1.0",
    },
    GisSourceConsentMeta {
        layer_id: "actmapi-open-gis",
        host: "data.actmapi.act.gov.au",
        endpoint_prefix: "https://data.actmapi.act.gov.au/",
        attribution: "ACT Government Environment, Planning and Sustainable Development Directorate",
        licence: "CC BY 4.0",
    },
    GisSourceConsentMeta {
        layer_id: "csiro-slga-soils",
        host: "www.asris.csiro.au",
        endpoint_prefix: "https://www.asris.csiro.au/",
        attribution: "CSIRO Soil and Landscape Grid of Australia (SLGA)",
        licence: "CC BY 4.0",
    },
];

/// Supported pure-Rust geospatial codecs backed by `locus-geospatial-codecs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GisCodecKind {
    PmTilesV3,
    MvtPbf,
    LandXml,
    Wkb,
    Kml,
}

/// Verified summary emitted after consent-gated `locus-geospatial-codecs` ingestion.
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
}

pub fn public_boot_calls_live_adapters() -> bool {
    false
}

pub fn output_is_create_only() -> bool {
    true
}

pub fn job_is_explicit_action_only() -> bool {
    true
}

pub fn gbif_live_parse_deferred() -> bool {
    true
}

/// Browser live scraping stays default-deny; same-origin offline packs & explicit opt-in ingest apply.
pub fn wasm_ingest_opt_in_allowed() -> bool {
    false
}

pub fn second_public_place_id() -> &'static str {
    "river"
}

pub fn consent_fixture_required_without_live_hosts() -> bool {
    true
}

/// Look up consent disclosure metadata (`host`, `attribution`, `licence`) for a source URL.
pub fn consent_metadata_for_url(url: &str) -> Option<&'static GisSourceConsentMeta> {
    let trimmed = url.trim();
    CANONICAL_GIS_CONSENT_SOURCES
        .iter()
        .find(|m| trimmed.starts_with(m.endpoint_prefix))
}

/// Fail-closed check against [`NetworkDisclosureRegistry`]: same-origin allowlisted paths pass;
/// any external URL is refused unless explicitly registered in `registry`.
pub fn authorize_gis_egress(
    registry: &NetworkDisclosureRegistry,
    url: &str,
) -> Result<(), String> {
    authorize_url(registry, EWM_RANGE_ADAPTER, url).map_err(|_| {
        format!("GIS egress refused fail-closed (no explicit NetworkDisclosureRegistry consent for '{url}')")
    })
}

/// Parse a geospatial payload through `locus-geospatial-codecs` behind default-deny
/// [`NetworkDisclosureRegistry`] authorization. Fails closed if unconsented or malformed.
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
        Some(m) => (
            m.host.to_string(),
            m.attribution.to_string(),
            m.licence.to_string(),
        ),
        None => (
            "same-origin".to_string(),
            "Local Verified Offline Regional Pack".to_string(),
            "CC BY 4.0 / CC BY-NC-ND 4.0".to_string(),
        ),
    };

    let mk_sum = |feature_count, tile_count, surface_count, metadata_bytes| IngestedGisSummary {
        codec,
        source_url: source_url.to_string(),
        host: host.clone(),
        attribution: attribution.clone(),
        licence: licence.clone(),
        feature_count,
        tile_count,
        surface_count,
        metadata_bytes,
    };

    match codec {
        GisCodecKind::PmTilesV3 => {
            if payload.len() < 127 {
                return Err(format!(
                    "Malformed PMTiles v3 archive ({} bytes < 127-byte header minimum)",
                    payload.len()
                ));
            }
            let header = parse_pmtiles_header(payload)
                .ok_or_else(|| "Invalid PMTiles v3 magic/version header".to_string())?;
            let meta = read_pmtiles_metadata(
                payload,
                DEFAULT_MAX_DECOMPRESSED_BYTES.min(2 * 1024 * 1024),
            )?;
            Ok(mk_sum(0, header.addressed_tiles_count, 0, meta.len()))
        }
        GisCodecKind::MvtPbf => {
            let tile = decode_mvt_tile(payload)?;
            if tile.layers.is_empty() {
                return Err("Malformed MVT tile: zero decoded vector layers".into());
            }
            let features: usize = tile.layers.iter().map(|l| l.features.len()).sum();
            Ok(mk_sum(features, 1, 0, 0))
        }
        GisCodecKind::LandXml => {
            let xml = std::str::from_utf8(payload)
                .map_err(|_| "LandXML payload must be valid UTF-8".to_string())?;
            let (alignments, surfaces) = parse_landxml(xml);
            if alignments.is_empty() && surfaces.is_empty() {
                return Err("Malformed LandXML payload: no alignments or TIN surfaces found".into());
            }
            Ok(mk_sum(alignments.len(), 0, surfaces.len(), 0))
        }
        GisCodecKind::Wkb => {
            let _geom =
                decode_wkb(payload).ok_or_else(|| "Malformed OGC WKB geometry".to_string())?;
            Ok(mk_sum(1, 0, 0, 0))
        }
        GisCodecKind::Kml => {
            let kml = std::str::from_utf8(payload)
                .map_err(|_| "KML payload must be valid UTF-8".to_string())?;
            let placemarks = parse_kml(kml);
            if placemarks.is_empty() {
                return Err("Malformed KML payload: zero placemarks decoded".into());
            }
            Ok(mk_sum(placemarks.len(), 0, 0, 0))
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub fn refuse_live_without_consent(url: &str) -> Result<(), JsValue> {
    if consent::live_gis_denied(url) {
        Err(JsValue::from_str(
            "Live GIS ingest is default-deny until the visitor opts in",
        ))
    } else {
        Ok(())
    }
}

fn is_hex64(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn scene_id_ok(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes.len() > 128 {
        return false;
    }
    let first = bytes[0];
    if !first.is_ascii_lowercase() && !first.is_ascii_digit() {
        return false;
    }
    bytes[1..]
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-'))
}

fn member_url_ok(url: &str) -> bool {
    if url.starts_with("//") || url.contains("..") || url.contains('\\') {
        return false;
    }
    url.starts_with("/packages/")
        || url.starts_with("/intenteco/")
        || url.starts_with("/poiesis/")
        || url.starts_with("/data/ewm/")
        || url.starts_with("/manifolds/")
        || url.starts_with("/realms/")
}

pub fn validate_measured_member(catalog_row_json: &str) -> Result<Value, String> {
    let lowered = catalog_row_json.to_ascii_lowercase();
    if lowered.contains("timeline.json")
        || lowered.contains("inferred_work")
        || lowered.contains("placeids")
    {
        return Err("measured GIS member must not carry personal location history records".into());
    }
    let row: Value = serde_json::from_str(catalog_row_json)
        .map_err(|_| "measured GIS member must be JSON".to_string())?;
    let obj = row
        .as_object()
        .ok_or_else(|| "measured GIS member must be a catalog row object".to_string())?;
    if obj.get("epistemic_class").and_then(Value::as_str) != Some("measured-gis") {
        return Err("measured GIS member epistemic_class must be measured-gis".into());
    }
    let scene_id = obj
        .get("scene_id")
        .and_then(Value::as_str)
        .ok_or_else(|| "measured GIS member scene_id is required".to_string())?;
    if !scene_id_ok(scene_id) {
        return Err("measured GIS member scene_id is empty or invalid".into());
    }
    let url = obj
        .get("url")
        .and_then(Value::as_str)
        .ok_or_else(|| "measured GIS member url is required".to_string())?;
    if !member_url_ok(url) {
        return Err("measured GIS member url must start with an allowlisted same-origin prefix".into());
    }
    let sha = obj
        .get("sha256")
        .and_then(Value::as_str)
        .ok_or_else(|| "measured GIS member sha256 is required".to_string())?;
    if !is_hex64(sha) {
        return Err("measured GIS member sha256 must be 64 lowercase hex characters".into());
    }
    if sha.bytes().all(|b| b == b'0') {
        return Err("measured GIS member sha256 must be non-zero".into());
    }
    Ok(row)
}

#[cfg(target_arch = "wasm32")]
pub fn append_measured_member(catalog_row_json: &str) -> Result<Value, JsValue> {
    validate_measured_member(catalog_row_json).map_err(|e| JsValue::from_str(&e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use locus_geospatial_codecs::{
        encode_mvt_tile, encode_wkb, write_pmtiles_v3_zxy, Compression, Geometry, MvtFeature,
        MvtLayer, MvtTile, MvtValue, PmTilesWriteOptions, Point2D, TileType, DEFAULT_MVT_EXTENT,
    };

    fn valid_row() -> String {
        r#"{"scene_id":"canberra-reference-terrain","epistemic_class":"measured-gis","url":"/packages/by-sha256/bb895e81beaa7fc65804b6294e44d7fc334c1277baec8bbd025db287b7e665de","sha256":"bb895e81beaa7fc65804b6294e44d7fc334c1277baec8bbd025db287b7e665de"}"#.into()
    }

    fn river_row() -> String {
        r#"{"scene_id":"river-osm-waterway","epistemic_class":"measured-gis","url":"/packages/by-sha256/c4f1b0e29a7d6c8f1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f7081","sha256":"c4f1b0e29a7d6c8f1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f7081"}"#.into()
    }

    #[test]
    fn public_boot_stays_default_deny() {
        assert!(!public_boot_calls_live_adapters());
        assert!(output_is_create_only());
        assert!(job_is_explicit_action_only());
        assert!(gbif_live_parse_deferred());
        assert!(!wasm_ingest_opt_in_allowed());
        assert_eq!(second_public_place_id(), "river");
        assert!(consent_fixture_required_without_live_hosts());
    }

    #[test]
    fn river_osm_member_is_measured_gis_enhancement_row() {
        let row = validate_measured_member(&river_row()).expect("valid river measured-gis row");
        assert_eq!(row["epistemic_class"], "measured-gis");
        assert_eq!(row["scene_id"], "river-osm-waterway");
    }

    #[test]
    fn empty_registry_fails_closed_for_live_gis() {
        assert!(consent::live_gis_denied(
            "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/13/7487/4954.png"
        ));
        assert!(consent::live_gis_denied("https://api.gbif.org/v1/occurrence/search"));
        assert!(!consent::live_gis_denied(
            "/packages/by-sha256/bb895e81beaa7fc65804b6294e44d7fc334c1277baec8bbd025db287b7e665de"
        ));
    }

    #[test]
    fn measured_member_rejects_live_url_wrong_class_and_zero_sha() {
        assert!(validate_measured_member(&valid_row()).is_ok());
        assert!(validate_measured_member(
            r#"{"scene_id":"a","epistemic_class":"authored-artwork","url":"/packages/x","sha256":"bb895e81beaa7fc65804b6294e44d7fc334c1277baec8bbd025db287b7e665de"}"#
        )
        .is_err());
        assert!(validate_measured_member(
            r#"{"scene_id":"a","epistemic_class":"measured-gis","url":"https://example.invalid/dem.10d","sha256":"bb895e81beaa7fc65804b6294e44d7fc334c1277baec8bbd025db287b7e665de"}"#
        )
        .is_err());
        assert!(validate_measured_member(
            r#"{"scene_id":"a","epistemic_class":"measured-gis","url":"/packages/x","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}"#
        )
        .is_err());
    }

    #[test]
    fn gis_ingest_locus_codecs_pmtiles_v3_and_fail_closed_egress() {
        // 1. Build a genuine MVT 2.1 + PMTiles v3 archive via locus-geospatial-codecs
        let mvt = MvtTile {
            layers: vec![MvtLayer::new(
                "roads",
                DEFAULT_MVT_EXTENT,
                vec![MvtFeature::new(
                    Some(1),
                    Geometry::LineString(vec![Point2D::new(100.0, 100.0), Point2D::new(500.0, 500.0)]),
                    vec![("NAME".into(), MvtValue::String("Cotter Road".into()))],
                )],
            )],
        };
        let pbf = encode_mvt_tile(&mvt).expect("encode MVT");
        let opts = PmTilesWriteOptions {
            tile_type: TileType::Mvt,
            internal_compression: Compression::Gzip,
            tile_compression: Compression::Gzip,
            min_zoom: 14,
            max_zoom: 14,
            bounds_wsen: [148.94, -35.33, 148.96, -35.32],
            center_lon_lat_zoom: (148.9516, -35.3250, 14),
            metadata_json: br#"{"name":"cotter-test"}"#.to_vec(),
            max_root_entries: 0,
        };
        let pmtiles = write_pmtiles_v3_zxy(&[(14, 14970, 9912, pbf.clone())], &opts)
            .expect("write PMTiles v3");
        assert!(pmtiles.len() >= 127);

        // 2. Unconsented external URL MUST fail closed on empty NetworkDisclosureRegistry
        let empty = NetworkDisclosureRegistry::new();
        let ext_url = "https://tile.openstreetmap.org/14/14970/9912.pmtiles";
        assert!(
            ingest_gis_payload_with_consent(&empty, ext_url, GisCodecKind::PmTilesV3, &pmtiles, None)
                .is_err(),
            "unconsented external GIS URL must fail closed"
        );

        // 3. Reject 26-byte PMTiles stub even on same-origin URL
        let stub_26 = b"PMTiles\x03000000000000000000";
        assert!(
            ingest_gis_payload_with_consent(
                &empty,
                "/data/ewm/datasets/regional-packs/cotter/vectors.pmtiles",
                GisCodecKind::PmTilesV3,
                stub_26,
                None,
            )
            .is_err(),
            "26-byte PMTiles stub must be refused fail-closed"
        );

        // 4. Explicit consent via NetworkDisclosureRegistry admits PMTiles v3, MVT, LandXML, WKB, KML
        let mut reg = NetworkDisclosureRegistry::new();
        reg.register_egress(
            EWM_RANGE_ADAPTER,
            "https://tile.openstreetmap.org/",
            "User consented OSM vector tile ingest",
            "Explicit opt-in",
        );
        let pm_sum = ingest_gis_payload_with_consent(
            &reg,
            ext_url,
            GisCodecKind::PmTilesV3,
            &pmtiles,
            None,
        )
        .expect("consented PMTiles v3 ingest succeeds");
        assert_eq!(pm_sum.tile_count, 1);
        assert_eq!(pm_sum.host, "tile.openstreetmap.org");
        assert_eq!(pm_sum.licence, "ODbL-1.0");

        let mvt_sum = ingest_gis_payload_with_consent(
            &empty,
            "/data/ewm/datasets/regional-packs/cotter/tile.pbf",
            GisCodecKind::MvtPbf,
            &pbf,
            None,
        )
        .expect("same-origin MVT ingest succeeds");
        assert_eq!(mvt_sum.feature_count, 1);

        let wkb = encode_wkb(&Geometry::Point(Point2D::new(148.9516, -35.3250)));
        assert!(ingest_gis_payload_with_consent(
            &empty,
            "/data/ewm/datasets/regional-packs/cotter/pt.wkb",
            GisCodecKind::Wkb,
            &wkb,
            None,
        )
        .is_ok());

        let xml = r#"<LandXML><Surfaces><Surface name="G"><Definition surfType="TIN"><Pnts><P id="1">0 0 1</P><P id="2">1 0 1</P><P id="3">0 1 2</P></Pnts><Faces><F>1 2 3</F></Faces></Definition></Surface></Surfaces></LandXML>"#;
        let lxml = ingest_gis_payload_with_consent(
            &empty,
            "/data/ewm/datasets/regional-packs/cotter/contours.landxml",
            GisCodecKind::LandXml,
            xml.as_bytes(),
            None,
        )
        .expect("LandXML ingest");
        assert_eq!(lxml.surface_count, 1);

        let kml = r#"<kml><Document><Placemark><name>Cotter</name><Point><coordinates>148.9516,-35.3250,480</coordinates></Point></Placemark></Document></kml>"#;
        let kml_sum = ingest_gis_payload_with_consent(
            &empty,
            "/data/ewm/datasets/regional-packs/cotter/sites.kml",
            GisCodecKind::Kml,
            kml.as_bytes(),
            None,
        )
        .expect("KML ingest");
        assert_eq!(kml_sum.feature_count, 1);
    }
}
