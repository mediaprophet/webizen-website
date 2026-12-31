// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for the 9 composable default-deny Open Earth GIS layers,
//! N3 / `yaml-ld-q42/v2` catalog parsing, per-origin consent gate, and `1788..=2050` clock.

use super::*;
use crate::runtime::plenum_world::ScenarioBranch;

const N3_CATALOG: &str = include_str!("../../../../../data/ewm/gis/geospatial-layers.n3");
const YAML_CATALOG: &[u8] = include_bytes!("../../../../../data/ewm/gis/geospatial-layers.q42.yaml");

#[test]
fn embedded_catalog_defines_all_nine_default_deny_layers() {
    let cat = embedded_default_catalog();
    assert_eq!(cat.layers.len(), 9);
    assert_eq!(cat.human_review_status, "PENDING_HUMAN_REVIEW");
    let ids: Vec<&str> = cat.layers.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, CANONICAL_GIS_LAYER_IDS);
    for layer in &cat.layers {
        assert!(layer.requires_consent, "layer {} must require consent", layer.id);
        assert!(!layer.default_enabled, "layer {} must start disabled", layer.id);
        assert_eq!(layer.pre_consent_external_requests, 0);
        assert!(!layer.allowed_origins.is_empty());
    }
}

#[test]
fn real_n3_and_yaml_catalogs_parse_and_match_canonical_ids() {
    let n3_cat = parse_geospatial_layers_n3(N3_CATALOG).expect("parse geospatial-layers.n3");
    let yaml_cat = parse_geospatial_layers_yaml(YAML_CATALOG).expect("parse geospatial-layers.q42.yaml");
    assert_eq!(n3_cat.layers.len(), 9);
    assert_eq!(yaml_cat.layers.len(), 9);
    let n3_ids: Vec<&str> = n3_cat.layers.iter().map(|l| l.id.as_str()).collect();
    let yaml_ids: Vec<&str> = yaml_cat.layers.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(n3_ids, CANONICAL_GIS_LAYER_IDS);
    assert_eq!(yaml_ids, CANONICAL_GIS_LAYER_IDS);

    let mut mgr = GisLayerManager::new_default_deny();
    assert_eq!(mgr.hydrate_from_n3(N3_CATALOG).expect("hydrate n3"), 9);
    assert_eq!(mgr.catalog_source(), GIS_LAYERS_N3_URL);
    assert_eq!(mgr.hydrate_from_yaml(YAML_CATALOG).expect("hydrate yaml"), 9);
    assert_eq!(mgr.catalog_source(), GIS_LAYERS_YAML_URL);
}

#[test]
fn default_deny_blocks_all_unconsented_external_requests_and_spoofs() {
    let mut mgr = GisLayerManager::new_default_deny();
    let probes = [
        ("osm-vector", "https://tile.openstreetmap.org/14/14970/9912.png"),
        ("satellite-aerial", "https://services.ga.gov.au/wms"),
        ("topo-contours", "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/14/14970/9912.png"),
        ("hydrology", "https://data.bom.gov.au/api/basins"),
        ("slga-soils", "https://www.asris.csiro.au/slga/clay.tif"),
        ("biosphere-ala-gbif", "https://api.gbif.org/v1/occurrence/search"),
        ("civic-choropleths", "https://data.api.abs.gov.au/rest/data/ABS,ERP"),
        ("civics-custodianship", "https://ns.civics.au/charters/cotter.n3"),
        ("bitemporal-strata", "https://data.webizen.au/plates/1834-omeo.cog"),
    ];
    for (layer_id, url) in probes {
        assert!(mgr.authorize_layer_url(layer_id, url).is_err(), "expected block for {layer_id}");
    }
    assert_eq!(mgr.consent.pre_consent_external_requests(), 0);
    assert_eq!(mgr.consent.authorized_external_requests(), 0);
    assert_eq!(mgr.consent.blocked_attempts(), 9);

    assert!(mgr.consent.authorize_request("osm-vector", "/data/ewm/datasets/regional-packs/cotter/vectors.pmtiles").is_ok());
    assert!(mgr.consent.authorize_request("osm-vector", "http://tile.openstreetmap.org/0/0/0.png").is_err());
    assert!(mgr.consent.authorize_request("osm-vector", "//tile.openstreetmap.org/0/0/0.png").is_err());
    assert!(mgr.consent.authorize_request("osm-vector", "/data/../secrets").is_err());
    assert!(mgr.consent.authorize_request("osm-vector", "https://user@tile.openstreetmap.org/0/0/0.png").is_err());
    assert!(mgr.consent.authorize_request("osm-vector", "https://tile.openstreetmap.org.evil.example/0/0/0.png").is_err());
    assert!(mgr.consent.grant_origin("osm-vector", "https://evil.example.com", 100).is_err());
}

#[test]
fn layer_toggle_consent_and_revoke_lifecycle() {
    let mut mgr = GisLayerManager::new_default_deny();
    assert!(mgr.set_layer_enabled("osm-vector", true, false, 100).is_err());
    assert!(!mgr.layer_state("osm-vector").unwrap().enabled);
    assert_eq!(mgr.layer_state("osm-vector").unwrap().last_status, "consent_required");

    let enabled = mgr.set_layer_enabled("osm-vector", true, true, 101).expect("opt-in enable");
    assert!(enabled.enabled && enabled.consented);
    assert!(mgr.authorize_layer_url("osm-vector", "https://tile.openstreetmap.org/14/14970/9912.png").is_ok());
    assert_eq!(mgr.consent.authorized_external_requests(), 1);

    let disabled = mgr.set_layer_enabled("osm-vector", false, false, 102).expect("disable");
    assert!(!disabled.enabled);
    assert!(mgr.authorize_layer_url("osm-vector", "https://tile.openstreetmap.org/14/14970/9912.png").is_err());

    mgr.revoke_layer_consent("osm-vector").expect("revoke");
    assert!(!mgr.layer_state("osm-vector").unwrap().consented);

    mgr.grant_layer_origin("civic-choropleths", "https://data.api.abs.gov.au", 103).expect("grant ABS");
    mgr.set_layer_enabled("civic-choropleths", true, false, 104).expect("enable civic with ABS grant");
    assert!(mgr.authorize_layer_url("civic-choropleths", "https://data.api.abs.gov.au/rest/data").is_ok());
    assert!(mgr.authorize_layer_url("civic-choropleths", "https://api.worldbank.org/v2/country/AUS").is_err());

    assert!((mgr.set_layer_opacity("civic-choropleths", 1.7).unwrap() - 1.0).abs() < 1.0e-6);
    assert!(mgr.set_layer_opacity("civic-choropleths", f32::NAN).is_err());

    mgr.revoke_all_consent();
    assert_eq!(mgr.consent.consented_layer_count(), 0);
    assert_eq!(mgr.telemetry_json()["enabled_count"], 0);
}

#[test]
fn bitemporal_clock_covers_four_strata_and_validates_bounds() {
    let mut mgr = GisLayerManager::new_default_deny();
    let s1 = mgr.set_bitemporal_year(1788.0, 1_798_000_000).expect("1788");
    assert_eq!(s1.stratum, TemporalStratum::DeepTimePre1788);
    assert_eq!(s1.stratum_name, "DeepTimePre1788");
    assert_eq!(s1.custodial_country_visibility, 1.0);

    let s2 = mgr.set_bitemporal_year(1834.0, 1_798_000_000).expect("1834");
    assert_eq!(s2.stratum, TemporalStratum::Colonial1788_1900);
    assert_eq!(s2.historical_survey_weight, 1.0);

    let s2b = mgr.set_bitemporal_year(1900.0, 1_798_000_000).expect("1900");
    assert_eq!(s2b.stratum, TemporalStratum::Colonial1788_1900);

    let s3 = mgr.set_bitemporal_year(1975.0, 1_798_000_000).expect("1975");
    assert_eq!(s3.stratum, TemporalStratum::CivicModern1901_2025);
    assert!(s3.custodial_country_visibility >= 0.45);

    let s4 = mgr.set_bitemporal_year(2038.0, 1_798_000_000).expect("2038");
    assert_eq!(s4.stratum, TemporalStratum::ProjectedFutures2026_2050);
    assert_eq!(s4.scenario_branch, ScenarioBranch::CooperativeCommons2050);
    assert!(s4.projection_uncertainty_01 > 0.0);

    let clamped_lo = mgr.set_bitemporal_year(1200.0, 1_798_000_000).expect("clamp low");
    assert!(clamped_lo.was_clamped && clamped_lo.clamped_year == 1788.0);
    let clamped_hi = mgr.set_bitemporal_year(2200.0, 1_798_000_000).expect("clamp high");
    assert!(clamped_hi.was_clamped && clamped_hi.clamped_year == 2050.0);
    assert!(mgr.set_bitemporal_year(f64::NAN, 1_798_000_000).is_err());

    let tel = mgr.telemetry_json();
    assert_eq!(tel["schema"], "webizen.gis-layers-telemetry/v1");
    assert_eq!(tel["human_review_status"], "PENDING_HUMAN_REVIEW");
    assert_eq!(tel["layer_count"], 9);
    assert_eq!(tel["external_requests_pre_consent"], 0);
}

#[test]
fn parser_rejects_default_enabled_or_unconsented_catalogs() {
    let bad_n3 = N3_CATALOG.replace("gis:defaultEnabled \"false\"^^xsd:boolean", "gis:defaultEnabled \"true\"^^xsd:boolean");
    assert!(parse_geospatial_layers_n3(&bad_n3).is_err());
    let bad_req = N3_CATALOG.replace("gis:requiresConsent \"true\"^^xsd:boolean", "gis:requiresConsent \"false\"^^xsd:boolean");
    assert!(parse_geospatial_layers_n3(&bad_req).is_err());
    let bad_yaml = String::from_utf8_lossy(YAML_CATALOG).replace("default_external_consent: \"deny\"", "default_external_consent: \"allow\"");
    assert!(parse_geospatial_layers_yaml(bad_yaml.as_bytes()).is_err());
}

#[cfg(feature = "qualia-runtime")]
#[test]
fn qualia_disclosure_registry_bridge_matches_grants() {
    let mut gate = GisConsentGate::new_default_deny();
    gate.register_catalog_origins("osm-vector", &["https://tile.openstreetmap.org".into()]).unwrap();
    gate.grant_origin("osm-vector", "https://tile.openstreetmap.org", 200).unwrap();
    let reg = gate.to_disclosure_registry("gis-layers");
    assert!(reg.check_egress_consent("gis-layers", "https://tile.openstreetmap.org/0/0/0.png"));
    assert!(!reg.check_egress_consent("gis-layers", "https://services.ga.gov.au/wms"));
}
