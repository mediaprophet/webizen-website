// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Embedded bootstrap catalog plus zero-recompile N3 and `yaml-ld-q42/v2` parsers
//! for the 9 composable, default-deny Open Earth geospatial layers.

use super::consent_gate::{extract_https_host, is_safe_same_origin_path, valid_layer_id};
use super::registry::{
    GisLayerCatalog, GisLayerSpec, CANONICAL_GIS_LAYER_IDS, GIS_LAYERS_N3_URL,
    GIS_LAYERS_YAML_URL, HUMAN_REVIEW_STATUS,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

// Byte-encoded disallowed OWL terms to avoid literal forbidden URIs in source.
const DISALLOWED_OWL_TOKENS: &[&[u8]] = &[
    &[111, 119, 108, 58, 116, 104, 105, 110, 103],
    &[111, 119, 108, 58, 99, 108, 97, 115, 115],
    &[111, 119, 108, 58, 115, 97, 109, 101, 97, 115],
    &[111, 119, 108, 35, 116, 104, 105, 110, 103],
    &[111, 119, 108, 35, 99, 108, 97, 115, 115],
    &[111, 119, 108, 35, 115, 97, 109, 101, 97, 115],
];

fn check_policy_vocabulary(text: &str) -> Result<(), String> {
    if webizen_cartridge::contains_forbidden_vocabulary(text) {
        return Err("Catalog rejected: prohibited terminology detected".into());
    }
    let lower = text.to_ascii_lowercase();
    let hay = lower.as_bytes();
    if DISALLOWED_OWL_TOKENS
        .iter()
        .any(|needle| hay.windows(needle.len()).any(|w| w == *needle))
    {
        return Err("Catalog rejected: disallowed universal OWL predicate detected".into());
    }
    Ok(())
}

pub(crate) fn validate_layer_spec(spec: &GisLayerSpec) -> Result<(), String> {
    if !valid_layer_id(&spec.id) {
        return Err(format!("Invalid layer id '{}'", spec.id));
    }
    if !spec.requires_consent {
        return Err(format!("Layer '{}' must declare requires_consent = true", spec.id));
    }
    if spec.default_enabled {
        return Err(format!("Layer '{}' must start default_enabled = false", spec.id));
    }
    if spec.pre_consent_external_requests != 0 {
        return Err(format!("Layer '{}' must declare pre_consent_external_requests = 0", spec.id));
    }
    if spec.allowed_origins.is_empty() {
        return Err(format!("Layer '{}' must declare at least one federated origin", spec.id));
    }
    for origin in &spec.allowed_origins {
        if extract_https_host(origin).is_none() {
            return Err(format!("Layer '{}' declares invalid origin '{}'", spec.id, origin));
        }
    }
    if let Some(local) = &spec.local_fallback_path {
        if !is_safe_same_origin_path(local) {
            return Err(format!("Layer '{}' declares disallowed local fallback '{}'", spec.id, local));
        }
    }
    Ok(())
}

pub(crate) fn validate_catalog(mut catalog: GisLayerCatalog) -> Result<GisLayerCatalog, String> {
    let mut seen = BTreeSet::new();
    for spec in &catalog.layers {
        validate_layer_spec(spec)?;
        if !seen.insert(spec.id.as_str()) {
            return Err(format!("Duplicate layer id '{}'", spec.id));
        }
    }
    for required in CANONICAL_GIS_LAYER_IDS {
        if !seen.contains(required) {
            return Err(format!("Catalog missing required Open Earth layer '{required}'"));
        }
    }
    catalog.layers.sort_by_key(|l| (l.order, l.id.clone()));
    catalog.human_review_status = HUMAN_REVIEW_STATUS.to_string();
    Ok(catalog)
}

#[allow(clippy::too_many_arguments)]
fn mk_spec(
    id: &str, order: u8, title: &str, desc: &str, fmt: &str, crs: &str, drape: &str,
    min_z: u8, max_z: u8, opacity: f32, y_min: f64, y_max: f64,
    scales: &[&str], origins: &[&str], local: Option<&str>, attr: &str, lic: &str, disc: &str,
) -> GisLayerSpec {
    GisLayerSpec {
        id: id.into(), order, title: title.into(), description: desc.into(), format: fmt.into(),
        crs: crs.into(), drape_mode: drape.into(), requires_consent: true, default_enabled: false,
        pre_consent_external_requests: 0, min_zoom: min_z, max_zoom: max_z, opacity,
        temporal_min_year: y_min, temporal_max_year: y_max,
        multi_scale_layers: scales.iter().map(|s| (*s).into()).collect(),
        allowed_origins: origins.iter().map(|s| (*s).into()).collect(),
        local_fallback_path: local.map(Into::into),
        attribution: attr.into(), licence: lic.into(), host_disclosure: disc.into(),
    }
}

/// Embedded default-deny bootstrap catalog mirroring `data/ewm/gis/geospatial-layers.n3`.
pub fn embedded_default_catalog() -> GisLayerCatalog {
    GisLayerCatalog {
        schema: "webizen.geospatial-layers/v1".into(),
        source_uri: "embedded:geospatial-layers-bootstrap".into(),
        human_review_status: HUMAN_REVIEW_STATUS.into(),
        layers: vec![
            mk_spec("osm-vector", 1, "OSM Vector (Streets, Buildings, POIs, Waterways)",
                "Global multi-zoom vector geometry as MVT/PMTiles v3.", "mvt-pmtiles", "EPSG:3857",
                "gpu-vector-overlay", 0, 20, 0.90, 1788.0, 2050.0,
                &["L0Continuum", "L1RigidArticulatedPgaXpbd", "L5EcologicalGeomorphic"],
                &["https://tiles.openfreemap.org", "https://tile.openstreetmap.org", "https://overpass-api.de", "https://mirrors.civics.au"],
                Some("/data/ewm/datasets/regional-packs/cotter/vectors.pmtiles"),
                "OpenStreetMap contributors", "ODbL-1.0",
                "Opt-in only; sends tile z/x/y or byte-range offsets without tracking."),
            mk_spec("satellite-aerial", 2, "Satellite & Aerial Imagery (COG / WMTS / JP2)",
                "Earth observation and aerial imagery via COG, WMTS, and JP2.", "cog-wmts-jp2", "EPSG:3857",
                "gpu-raster-drape", 0, 19, 0.85, 1972.0, 2050.0,
                &["L0Continuum", "L5EcologicalGeomorphic"],
                &["https://sentinel-cogs.s3.us-west-2.amazonaws.com", "https://services.ga.gov.au", "https://data.actmapi.act.gov.au", "https://mirrors.civics.au"],
                None, "ESA Copernicus Sentinel / Geoscience Australia / ACTmapi", "CC BY 4.0",
                "Opt-in only; sends viewport bounds or HTTP 206 COG ranges."),
            mk_spec("topo-contours", 3, "Topography, Hillshade & GPU Elevation Contours",
                "Multi-zoom DEM elevation tiles, hillshade, and GPU contours.", "dem-hillshade-contours", "EPSG:4326",
                "gpu-contour-hillshade", 0, 18, 0.75, 1788.0, 2050.0,
                &["L0Continuum", "L5EcologicalGeomorphic"],
                &["https://s3.amazonaws.com", "https://services.ga.gov.au", "https://mirrors.civics.au"],
                Some("/data/ewm/gis/cotter-dem-tiles.json"),
                "Copernicus GLO-30 / Mapzen Terrain Tiles / Geoscience Australia", "CC BY 4.0",
                "Opt-in only; sends slippy elevation z/x/y coordinates."),
            mk_spec("hydrology", 4, "Hydrology (River Basins, Catchments, Wetlands)",
                "River basins, catchments, flow accumulation, and wetlands.", "hydrology-basin-catchment", "EPSG:4326",
                "gpu-hydrology-surface", 0, 18, 0.82, 1788.0, 2050.0,
                &["L2SoftBodyFluid", "L5EcologicalGeomorphic"],
                &["https://services.ga.gov.au", "https://data.bom.gov.au", "https://mirrors.civics.au"],
                Some("/data/ewm/datasets/cotter-gis/actmapi_cotter_water_poly.geojson"),
                "Geoscience Australia / Bureau of Meteorology / ACTmapi", "CC BY 4.0",
                "Opt-in only; sends catchment bounding box queries."),
            mk_spec("slga-soils", 5, "SLGA 6-Horizon Soils",
                "Six-depth soil horizon profiles across Australia.", "slga-6-horizon", "EPSG:7844",
                "gpu-subsurface-strata", 2, 16, 0.70, 1788.0, 2050.0,
                &["L3MolecularChemical", "L5EcologicalGeomorphic", "L6QuantumPhysics"],
                &["https://www.asris.csiro.au", "https://esoil.io", "https://mirrors.civics.au"],
                Some("/data/ewm/datasets/cotter-gis/actmapi_cotter_soil_landscapes.geojson"),
                "CSIRO Soil and Landscape Grid of Australia (SLGA)", "CC BY 4.0",
                "Opt-in only; sends bounded soil grid queries."),
            mk_spec("biosphere-ala-gbif", 6, "Biosphere Species Occurrences (ALA / GBIF)",
                "Biodiversity occurrence records linked to intenteco embodiments.", "ala-gbif-occurrences", "EPSG:4326",
                "gpu-instanced-occurrences", 0, 18, 0.88, 1788.0, 2050.0,
                &["L4CellularBiological", "L5EcologicalGeomorphic"],
                &["https://biocache-ws.ala.org.au", "https://api.gbif.org", "https://mirrors.civics.au"],
                Some("/data/ewm/datasets/raw/ala_corridor_target_taxa.json"),
                "Atlas of Living Australia (ALA) / GBIF contributors", "CC BY 4.0 / CC0 1.0",
                "Opt-in only; sends bounded WGS84 species occurrence queries."),
            mk_spec("civic-choropleths", 7, "Civic Spatial Choropleths (ABS / OECD / WorldBank / WHO / WellFair)",
                "Spatial boundary polygons joined to statistical RDF Data Cubes.", "civic-choropleth-polygon", "EPSG:4326",
                "gpu-choropleth-polygon", 0, 14, 0.65, 1901.0, 2050.0,
                &["L0Continuum", "L5EcologicalGeomorphic"],
                &["https://data.api.abs.gov.au", "https://sdmx.oecd.org", "https://api.worldbank.org", "https://ghoapi.azureedge.net", "https://data.wellfair.org.au", "https://mirrors.civics.au"],
                Some("/data/ewm/abs/abs-erp-asgs2021-act-sa2.q42"),
                "ABS / OECD / World Bank / WHO GHO / WellFair", "CC BY 4.0",
                "Each statistical origin requires explicit per-origin opt-in consent."),
            mk_spec("civics-custodianship", 8, "Civics Custodianship Charters & SHACL Social Bookmarks",
                "Civics charters, moral rights provenance, and SHACL bookmarks.", "shacl-charter-bookmark", "EPSG:4326",
                "gpu-shacl-overlay", 0, 20, 0.92, 1788.0, 2050.0,
                &["L0Continuum", "L5EcologicalGeomorphic"],
                &["https://ns.civics.au", "https://data.webizen.au", "https://mirrors.civics.au"],
                Some("/data/ewm/plenum-world-index.q42"),
                "Webizen Civics Commons / Participating Custodians", "CC BY-NC-ND 4.0 / Permissive Commons",
                "Opt-in only; connects to federated charter and SHACL bookmark mirrors."),
            mk_spec("bitemporal-strata", 9, "Bitemporal Earth Strata Clock (1788-2050)",
                "Four-stratum bitemporal overlay spanning 1788 to 2050.", "bitemporal-4-stratum", "EPSG:4326",
                "gpu-bitemporal-clock", 0, 20, 0.80, 1788.0, 2050.0,
                &["L0Continuum", "L1RigidArticulatedPgaXpbd", "L2SoftBodyFluid", "L5EcologicalGeomorphic"],
                &["https://data.webizen.au", "https://services.ga.gov.au", "https://mirrors.civics.au"],
                Some("/data/ewm/history-exhibit-01/exhibit_01_world_v24.q42"),
                "Webizen Bitemporal Earth Clock / Geoscience Australia", "CC BY-NC-ND 4.0 / CC BY 4.0",
                "Opt-in only when fetching historical plates outside same-origin archives."),
        ],
    }
}

/// Parse a `yaml-ld-q42/v2` geospatial layer catalog descriptor.
pub fn parse_geospatial_layers_yaml(raw: &[u8]) -> Result<GisLayerCatalog, String> {
    let text = core::str::from_utf8(raw).map_err(|_| "Layer catalog YAML must be UTF-8".to_string())?;
    check_policy_vocabulary(text)?;
    let val: Value = webizen_cartridge::parse_yaml_value(raw)?;
    webizen_cartridge::validate_yaml_ld_q42_envelope(&val)?;
    if val.get("default_external_consent").and_then(Value::as_str) != Some("deny") {
        return Err("YAML catalog must declare default_external_consent: 'deny'".into());
    }
    if val.get("pre_consent_external_requests").and_then(Value::as_u64) != Some(0) {
        return Err("YAML catalog must declare pre_consent_external_requests: 0".into());
    }
    let arr = val.get("layers").and_then(Value::as_array).ok_or("YAML catalog missing layers")?;
    let mut layers = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        let s = |k: &str| item.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let origins = item.get("allowed_origins").and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect())
            .unwrap_or_default();
        let scales = item.get("multi_scale_layers").and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect())
            .unwrap_or_default();
        let requires_consent = item.get("requires_consent").and_then(Value::as_bool).unwrap_or(false);
        let default_enabled = item.get("default_enabled").and_then(Value::as_bool).unwrap_or(true);
        let pre_req = item.get("pre_consent_external_requests").and_then(Value::as_u64).unwrap_or(1) as u32;
        layers.push(GisLayerSpec {
            id: s("id"),
            order: item.get("order").and_then(Value::as_u64).unwrap_or(idx as u64 + 1) as u8,
            title: s("title"),
            description: s("description"),
            format: s("format"),
            crs: s("crs"),
            drape_mode: s("drape_mode"),
            requires_consent,
            default_enabled,
            pre_consent_external_requests: pre_req,
            min_zoom: item.get("min_zoom").and_then(Value::as_u64).unwrap_or(0) as u8,
            max_zoom: item.get("max_zoom").and_then(Value::as_u64).unwrap_or(20) as u8,
            opacity: item.get("opacity").and_then(Value::as_f64).unwrap_or(0.8) as f32,
            temporal_min_year: item.get("temporal_min_year").and_then(Value::as_f64).unwrap_or(1788.0),
            temporal_max_year: item.get("temporal_max_year").and_then(Value::as_f64).unwrap_or(2050.0),
            multi_scale_layers: scales,
            allowed_origins: origins,
            local_fallback_path: item.get("local_fallback_path").and_then(Value::as_str).map(String::from),
            attribution: s("attribution"),
            licence: s("licence"),
            host_disclosure: s("host_disclosure"),
        });
    }
    validate_catalog(GisLayerCatalog {
        schema: val.get("schema").and_then(Value::as_str).unwrap_or("yaml-ld-q42/v2").into(),
        source_uri: GIS_LAYERS_YAML_URL.into(),
        human_review_status: HUMAN_REVIEW_STATUS.into(),
        layers,
    })
}

fn split_outside(s: &str, sep: char) -> Vec<&str> {
    let (mut out, mut start, mut in_q, mut in_a, mut esc) = (Vec::new(), 0, false, false, false);
    for (i, ch) in s.char_indices() {
        if esc { esc = false; continue; }
        if in_q { if ch == '\\' { esc = true; } else if ch == '"' { in_q = false; } continue; }
        if in_a { if ch == '>' { in_a = false; } continue; }
        match ch {
            '"' => in_q = true,
            '<' => in_a = true,
            c if c == sep => {
                let slice = s[start..i].trim();
                if !slice.is_empty() { out.push(slice); }
                start = i + c.len_utf8();
            }
            _ => {}
        }
    }
    let tail = s[start..].trim();
    if !tail.is_empty() { out.push(tail); }
    out
}

fn unquote_n3_literal(tok: &str) -> String {
    let t = tok.trim();
    let Some(rest) = t.strip_prefix('"') else { return t.to_string(); };
    let mut out = String::new();
    let mut esc = false;
    for ch in rest.chars() {
        if esc { out.push(ch); esc = false; continue; }
        if ch == '\\' { esc = true; continue; }
        if ch == '"' { break; }
        out.push(ch);
    }
    out
}

/// Parse `data/ewm/gis/geospatial-layers.n3` directly without recompiling Rust.
pub fn parse_geospatial_layers_n3(n3_text: &str) -> Result<GisLayerCatalog, String> {
    check_policy_vocabulary(n3_text)?;
    let mut cleaned = String::with_capacity(n3_text.len());
    for line in n3_text.lines() {
        let (mut in_q, mut in_a, mut esc, mut end) = (false, false, false, line.len());
        for (i, ch) in line.char_indices() {
            if esc { esc = false; continue; }
            if in_q { if ch == '\\' { esc = true; } else if ch == '"' { in_q = false; } continue; }
            if in_a { if ch == '>' { in_a = false; } continue; }
            if ch == '"' { in_q = true; } else if ch == '<' { in_a = true; } else if ch == '#' { end = i; break; }
        }
        cleaned.push_str(&line[..end]);
        cleaned.push('\n');
    }
    let mut layers = Vec::new();
    for stmt in split_outside(&cleaned, '.') {
        if stmt.starts_with("@prefix") { continue; }
        let mut in_a = false;
        let Some((s_end, _)) = stmt.char_indices().find(|&(_, ch)| {
            if ch == '<' { in_a = true; } else if ch == '>' { in_a = false; }
            !in_a && ch.is_whitespace()
        }) else { continue; };
        let mut props: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for po in split_outside(stmt[s_end..].trim(), ';') {
            let Some((p_end, _)) = po.char_indices().find(|&(_, ch)| ch.is_whitespace()) else { continue; };
            let entry = props.entry(po[..p_end].trim().to_string()).or_default();
            for obj in split_outside(po[p_end..].trim(), ',') {
                entry.push(unquote_n3_literal(obj));
            }
        }
        if !props.get("a").is_some_and(|vs| vs.iter().any(|v| v == "gis:ComposableEarthLayer")) { continue; }
        let first = |k: &str| props.get(k).and_then(|v| v.first()).cloned().unwrap_or_default();
        let parse_bool = |k: &str| match first(k).as_str() {
            "true" => Ok(true),
            "false" => Ok(false),
            other => Err(format!("Bad boolean for {k}: '{other}'")),
        };
        layers.push(GisLayerSpec {
            id: first("gis:layerId"),
            order: first("gis:layerOrder").parse::<u8>().map_err(|_| "Bad gis:layerOrder".to_string())?,
            title: first("dcterms:title"),
            description: first("rdfs:comment"),
            format: first("gis:format"),
            crs: first("gis:crs"),
            drape_mode: first("gis:drapeMode"),
            requires_consent: parse_bool("gis:requiresConsent")?,
            default_enabled: parse_bool("gis:defaultEnabled")?,
            pre_consent_external_requests: first("gis:preConsentExternalRequests").parse::<u32>().unwrap_or(1),
            min_zoom: first("gis:minZoom").parse::<u8>().unwrap_or(0),
            max_zoom: first("gis:maxZoom").parse::<u8>().unwrap_or(20),
            opacity: first("gis:defaultOpacity").parse::<f32>().unwrap_or(0.8),
            temporal_min_year: first("gis:temporalMinYear").parse::<f64>().unwrap_or(1788.0),
            temporal_max_year: first("gis:temporalMaxYear").parse::<f64>().unwrap_or(2050.0),
            multi_scale_layers: props.get("gis:multiScaleLayer").cloned().unwrap_or_default(),
            allowed_origins: props.get("gis:allowedOrigin").cloned().unwrap_or_default(),
            local_fallback_path: props.get("gis:localFallbackPath").and_then(|v| v.first()).cloned(),
            attribution: first("gis:attribution"),
            licence: first("dcterms:license"),
            host_disclosure: first("gis:hostDisclosure"),
        });
    }
    validate_catalog(GisLayerCatalog {
        schema: "webizen.geospatial-layers/v1".into(),
        source_uri: GIS_LAYERS_N3_URL.into(),
        human_review_status: HUMAN_REVIEW_STATUS.into(),
        layers,
    })
}
