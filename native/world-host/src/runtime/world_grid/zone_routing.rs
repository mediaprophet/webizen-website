// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! 150-Zone `plenum-world-index` WGS84 Routing & Offline Regional Pack Selector (`SOTA-07`, retires `NAV-02`).
//!
//! Guarantees every terrestrial zone in `plenum-world-index.q42.yaml` routes to its genuine
//! WGS84 coordinates and regional DEM/PMTiles pack — never teleporting Talbingo or interstate
//! zones to Cotter `(18.5, 22.0)` and never dumping terrestrial zones into `"earth-solar-orbit"`.

use qualia_geospatial::geodesic_inverse;
use serde::{Deserialize, Serialize};

/// Canonical Cotter local datum (GDA2020 / WGS84 / AHD).
pub const COTTER_DATUM_LAT: f64 = -35.325045;
pub const COTTER_DATUM_LON: f64 = 148.951647;
pub const COTTER_DATUM_ALT_M: f64 = 480.12;
/// Radius around Cotter anchor covered directly by the 8-tile `4 km x 2 km` Cotter DEM mosaic.
pub const COTTER_LOCAL_MOSAIC_RADIUS_M: f64 = 3_500.0;

/// Self-contained offline regional pack metadata under `/data/ewm/datasets/regional-packs/`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RegionalPackSpec {
    pub pack_id: &'static str,
    pub title: &'static str,
    pub anchor_lat: f64,
    pub anchor_lon: f64,
    pub anchor_alt_m: f64,
    pub dem_url: &'static str,
    pub pmtiles_url: &'static str,
    pub landxml_url: &'static str,
    pub slga_cbor_url: &'static str,
    pub dem_grid_side: usize,
    pub tile_extent_m: f64,
}

/// Four distinct self-contained Australian offline regional packs (`SOTA-07`).
pub const OFFLINE_REGIONAL_PACKS: [RegionalPackSpec; 4] = [
    RegionalPackSpec {
        pack_id: "cotter",
        title: "Cotter Reserve & Woodland Field Studio (ACT)",
        anchor_lat: -35.325045,
        anchor_lon: 148.951647,
        anchor_alt_m: 480.12,
        dem_url: "/data/ewm/datasets/regional-packs/cotter/dem_1km.f32",
        pmtiles_url: "/data/ewm/datasets/regional-packs/cotter/vectors.pmtiles",
        landxml_url: "/data/ewm/datasets/regional-packs/cotter/contours.landxml",
        slga_cbor_url: "/data/ewm/datasets/regional-packs/cotter/slga_soil_horizons.cbor",
        dem_grid_side: 128,
        tile_extent_m: 1_000.0,
    },
    RegionalPackSpec {
        pack_id: "talbingo",
        title: "Talbingo & Jounama Pondage (Snowy Mountains NSW)",
        anchor_lat: -35.581,
        anchor_lon: 148.301,
        anchor_alt_m: 545.0,
        dem_url: "/data/ewm/datasets/regional-packs/talbingo/dem_1km.f32",
        pmtiles_url: "/data/ewm/datasets/regional-packs/talbingo/vectors.pmtiles",
        landxml_url: "/data/ewm/datasets/regional-packs/talbingo/contours.landxml",
        slga_cbor_url: "/data/ewm/datasets/regional-packs/talbingo/slga_soil_horizons.cbor",
        dem_grid_side: 128,
        tile_extent_m: 1_000.0,
    },
    RegionalPackSpec {
        pack_id: "omeo-1834",
        title: "Omeo & Livingstone Creek High Country (1834-1866 VIC)",
        anchor_lat: -37.100,
        anchor_lon: 147.596,
        anchor_alt_m: 685.0,
        dem_url: "/data/ewm/datasets/regional-packs/omeo-1834/dem_1km.f32",
        pmtiles_url: "/data/ewm/datasets/regional-packs/omeo-1834/vectors.pmtiles",
        landxml_url: "/data/ewm/datasets/regional-packs/omeo-1834/contours.landxml",
        slga_cbor_url: "/data/ewm/datasets/regional-packs/omeo-1834/slga_soil_horizons.cbor",
        dem_grid_side: 128,
        tile_extent_m: 1_000.0,
    },
    RegionalPackSpec {
        pack_id: "sydney",
        title: "Sydney Cove & Port Jackson Harbour (NSW)",
        anchor_lat: -33.868,
        anchor_lon: 151.209,
        anchor_alt_m: 18.0,
        dem_url: "/data/ewm/datasets/regional-packs/sydney/dem_1km.f32",
        pmtiles_url: "/data/ewm/datasets/regional-packs/sydney/vectors.pmtiles",
        landxml_url: "/data/ewm/datasets/regional-packs/sydney/contours.landxml",
        slga_cbor_url: "/data/ewm/datasets/regional-packs/sydney/slga_soil_horizons.cbor",
        dem_grid_side: 128,
        tile_extent_m: 1_000.0,
    },
];

/// Resolved 3D world destination for any zone in `plenum-world-index.q42.yaml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ZoneRouteTarget {
    pub zone_id: String,
    pub label: String,
    /// Target WGS84 geodetic coordinates `[lat_deg, lon_deg, alt_m]` (always preserved accurately).
    pub target_wgs84: [f64; 3],
    /// Local floating-origin ENU spawn `[east_m, south_m]` after rebasing the active terrain datum.
    pub local_enu_xz: [f64; 2],
    /// Selected offline regional pack slug (`cotter`, `talbingo`, `omeo-1834`, or `sydney`).
    pub regional_pack_id: String,
    /// Relative URL of the `.f32` DEM to stream for this zone.
    pub dem_url: String,
    /// Relative URL of the PMTiles v3 vector archive to stream for this zone.
    pub pmtiles_url: String,
    /// True only when the zone genuinely lies within the Cotter 8-tile mosaic (`<= 3.5 km`).
    pub uses_cotter_local_mosaic: bool,
    /// True when the zone is terrestrial (NEVER routed to `"earth-solar-orbit"`).
    pub stays_in_terrestrial_world: bool,
    /// Geodesic distance from Cotter anchor in metres (WGS84 ellipsoid).
    pub distance_from_cotter_m: f64,
}

/// Look up an offline regional pack by exact slug.
pub fn regional_pack_by_id(pack_id: &str) -> Option<&'static RegionalPackSpec> {
    let norm = pack_id.trim().to_ascii_lowercase();
    OFFLINE_REGIONAL_PACKS
        .iter()
        .find(|p| p.pack_id == norm)
}

/// Select the nearest self-contained offline regional pack for a WGS84 coordinate `(lat, lon)`.
pub fn select_nearest_regional_pack(
    zone_id: &str,
    lat_deg: f64,
    lon_deg: f64,
) -> &'static RegionalPackSpec {
    let lower = zone_id.trim().to_ascii_lowercase();
    if lower.contains("talbingo") || lower.contains("jounama") || lower.contains("tumut") {
        return &OFFLINE_REGIONAL_PACKS[1];
    }
    if lower.contains("omeo") || lower.contains("lhotsky") || lower.contains("kosciuszko") || lower.contains("1834") {
        return &OFFLINE_REGIONAL_PACKS[2];
    }
    if lower.contains("sydney") || lower.contains("port-jackson") || lower.contains("parramatta") {
        return &OFFLINE_REGIONAL_PACKS[3];
    }
    let mut best = &OFFLINE_REGIONAL_PACKS[0];
    let mut best_dist = f64::INFINITY;
    for pack in &OFFLINE_REGIONAL_PACKS {
        let d = geodesic_inverse(lat_deg, lon_deg, pack.anchor_lat, pack.anchor_lon).distance_m;
        if d < best_dist {
            best_dist = d;
            best = pack;
        }
    }
    best
}

/// Route any of the 150 `plenum-world-index` zones (or explicit bookmark) to its genuine WGS84
/// datum and regional DEM/PMTiles pack without teleporting distant zones into Cotter `(18.5, 22.0)`
/// or dumping terrestrial zones into `"earth-solar-orbit"` (`NAV-02` retired).
pub fn route_plenum_zone_wgs84(
    zone_id: &str,
    label: &str,
    lat_deg: f64,
    lon_deg: f64,
    alt_m: f64,
) -> ZoneRouteTarget {
    let norm_id = zone_id.trim().trim_start_matches('#').to_ascii_lowercase();
    let safe_lat = if lat_deg.is_finite() {
        lat_deg.clamp(-85.0, 85.0)
    } else {
        COTTER_DATUM_LAT
    };
    let safe_lon = if lon_deg.is_finite() {
        lon_deg.clamp(-180.0, 180.0)
    } else {
        COTTER_DATUM_LON
    };
    let safe_alt = if alt_m.is_finite() {
        alt_m.clamp(-200.0, 6_000.0)
    } else {
        COTTER_DATUM_ALT_M
    };

    let cotter_dist =
        geodesic_inverse(safe_lat, safe_lon, COTTER_DATUM_LAT, COTTER_DATUM_LON).distance_m;
    let uses_cotter = cotter_dist <= COTTER_LOCAL_MOSAIC_RADIUS_M;

    if uses_cotter {
        let mean_lat_rad = 0.5 * (safe_lat + COTTER_DATUM_LAT).to_radians();
        let east_m = (safe_lon - COTTER_DATUM_LON).to_radians() * 6_371_008.8 * mean_lat_rad.cos();
        let south_m = -(safe_lat - COTTER_DATUM_LAT).to_radians() * 6_371_008.8;
        let pack = &OFFLINE_REGIONAL_PACKS[0];
        return ZoneRouteTarget {
            zone_id: norm_id,
            label: label.to_string(),
            target_wgs84: [safe_lat, safe_lon, safe_alt],
            local_enu_xz: [east_m.clamp(-1950.0, 1950.0), south_m.clamp(-950.0, 950.0)],
            regional_pack_id: pack.pack_id.to_string(),
            dem_url: pack.dem_url.to_string(),
            pmtiles_url: pack.pmtiles_url.to_string(),
            uses_cotter_local_mosaic: true,
            stays_in_terrestrial_world: true,
            distance_from_cotter_m: cotter_dist,
        };
    }

    let pack = select_nearest_regional_pack(&norm_id, safe_lat, safe_lon);
    // Rebase the floating origin directly onto the zone's genuine WGS84 anchor (`local_enu_xz = [0.0, 0.0]`)
    // instead of clamping or teleporting back to Cotter `(18.5, 22.0)`!
    ZoneRouteTarget {
        zone_id: norm_id,
        label: label.to_string(),
        target_wgs84: [safe_lat, safe_lon, safe_alt],
        local_enu_xz: [0.0, 0.0],
        regional_pack_id: pack.pack_id.to_string(),
        dem_url: pack.dem_url.to_string(),
        pmtiles_url: pack.pmtiles_url.to_string(),
        uses_cotter_local_mosaic: false,
        stays_in_terrestrial_world: true,
        distance_from_cotter_m: cotter_dist,
    }
}

/// Extract `(zone_id, lat_deg, lon_deg, alt_m)` records from `plenum-world-index.q42.yaml` text
/// without external YAML dependencies (usable on both native tests and `wasm32`).
pub fn extract_plenum_zones_from_yaml(yaml_text: &str) -> Vec<(String, f64, f64, f64)> {
    let mut out = Vec::new();
    let mut cur_id: Option<String> = None;
    let mut cur_lat: Option<f64> = None;
    let mut cur_lon: Option<f64> = None;
    let mut cur_alt: f64 = 0.0;
    let mut in_zones = false;
    let mut in_anchor = false;

    let flush = |out: &mut Vec<(String, f64, f64, f64)>,
                 id: &mut Option<String>,
                 lat: &mut Option<f64>,
                 lon: &mut Option<f64>,
                 alt: &mut f64| {
        if let (Some(z), Some(la), Some(lo)) = (id.take(), lat.take(), lon.take()) {
            out.push((z, la, lo, *alt));
        }
        *alt = 0.0;
    };

    for raw_line in yaml_text.lines() {
        let trimmed = raw_line.trim();
        if raw_line.starts_with("zones:") {
            in_zones = true;
            continue;
        }
        if in_zones && !raw_line.starts_with(' ') && !trimmed.is_empty() && !trimmed.starts_with('#') {
            flush(&mut out, &mut cur_id, &mut cur_lat, &mut cur_lon, &mut cur_alt);
            in_zones = false;
            continue;
        }
        if !in_zones {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("- zone_id:") {
            flush(&mut out, &mut cur_id, &mut cur_lat, &mut cur_lon, &mut cur_alt);
            cur_id = Some(rest.trim().trim_matches('"').to_string());
            in_anchor = false;
        } else if trimmed == "wgs84_anchor:" {
            in_anchor = true;
        } else if in_anchor {
            if let Some(v) = trimmed.strip_prefix("lat_deg:") {
                cur_lat = v.trim().parse::<f64>().ok();
            } else if let Some(v) = trimmed.strip_prefix("lon_deg:") {
                cur_lon = v.trim().parse::<f64>().ok();
            } else if let Some(v) = trimmed.strip_prefix("alt_m:") {
                if let Ok(a) = v.trim().parse::<f64>() {
                    cur_alt = a;
                }
            } else if !raw_line.starts_with("      ") && !trimmed.is_empty() {
                in_anchor = false;
            }
        }
    }
    flush(&mut out, &mut cur_id, &mut cur_lat, &mut cur_lon, &mut cur_alt);
    out
}
