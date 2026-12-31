// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Zero-misrouting `z0..z20` WGS84 global tile/corridor routing & dynamic regional pack selector.
//! Regional packs load dynamically from `/data/ewm/datasets/regional-packs/index.json` (zero
//! compile-time pack table, zero manual YAML scraping, zero silent fallback to Cotter).

use qualia_geospatial::corridor::{CorridorKind, HermiteCorridorSegment, SplineControlPoint};
use qualia_geospatial::geodesic_inverse;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;

/// Canonical Cotter local datum (GDA2020 / WGS84 / AHD).
pub const COTTER_DATUM_LAT: f64 = -35.325045;
pub const COTTER_DATUM_LON: f64 = 148.951647;
pub const COTTER_DATUM_ALT_M: f64 = 480.12;
/// Radius around Cotter anchor covered directly by the Cotter DEM mosaic.
pub const COTTER_LOCAL_MOSAIC_RADIUS_M: f64 = 3_500.0;
/// Maximum geodesic distance (`50 km`) allowed before refusing to substitute a regional pack.
pub const MAX_REGIONAL_PACK_RADIUS_M: f64 = 50_000.0;
/// Web Mercator polar latitude clamp (`EPSG:3857`).
pub const WEB_MERCATOR_MAX_LAT_DEG: f64 = 85.051_128_779_806_6;
/// URL of the dynamic regional packs index JSON.
pub const REGIONAL_PACKS_INDEX_URL: &str = "/data/ewm/datasets/regional-packs/index.json";

/// Multi-scale `z0..z20` Earth-to-Corridor streaming tier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GlobalTileTier {
    /// `z0..=z8`: Cubed-sphere / HEALPix planetary orbital shells.
    GlobalOrbitalZ0Z8,
    /// `z9..=z14`: Regional DEM / OSM PMTiles v3 archives.
    RegionalDemOsmZ9Z14,
    /// `z15..=z20`: Local floating-origin ENU & `HermiteCorridorSegment` surface geometry.
    LocalEnuCorridorZ15Z20,
}

impl GlobalTileTier {
    pub const fn for_zoom(zoom: u8) -> Self {
        match zoom {
            0..=8 => Self::GlobalOrbitalZ0Z8,
            9..=14 => Self::RegionalDemOsmZ9Z14,
            _ => Self::LocalEnuCorridorZ15Z20,
        }
    }
}

/// Cubed-sphere / orbital `z0..=z8` face address paired with its Web Mercator `(z, x, y)` index.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OrbitalCubeTileAddress {
    pub face: u8,
    pub u: f64,
    pub v: f64,
    pub z: u8,
    pub x: u32,
    pub y: u32,
}

/// Canonical named place anchors used solely when resolving explicit place slugs or missing coords.
pub const CANONICAL_GLOBAL_PLACES: [(&str, f64, f64, f64); 7] = [
    ("perth", -31.9505, 115.8605, 15.0),
    ("daintree", -16.1700, 145.4185, 25.0),
    ("canberra", -35.308, 149.124, 577.0),
    ("melbourne", -37.8136, 144.9631, 31.0),
    ("london", 51.5072, -0.1276, 11.0),
    ("tokyo", 35.6762, 139.6503, 40.0),
    ("cotter", COTTER_DATUM_LAT, COTTER_DATUM_LON, COTTER_DATUM_ALT_M),
];

/// Self-contained offline regional pack metadata hydrated from `regional-packs/index.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RegionalPackSpec {
    pub pack_id: String,
    pub title: String,
    pub anchor_lat: f64,
    pub anchor_lon: f64,
    pub anchor_alt_m: f64,
    pub dem_url: String,
    pub pmtiles_url: String,
    pub landxml_url: String,
    pub slga_cbor_url: String,
    pub dem_grid_side: usize,
    pub tile_extent_m: f64,
}

#[derive(Deserialize)] struct RawPacksIndex { #[serde(default)] regions: Vec<RawPackEntry> }
#[derive(Deserialize)] struct RawPackEntry { region_id: String, #[serde(default)] title: String, wgs84_anchor: RawPackAnchor, dem: RawPackDem, pmtiles: RawPackUrlOnly, landxml: RawPackUrlOnly, slga_soil: RawPackSoil }
#[derive(Deserialize)] struct RawPackAnchor { lat: f64, lon: f64, #[serde(default)] alt_m: f64 }
#[derive(Deserialize)] struct RawPackDem { url: String, #[serde(default)] grid_size: [usize; 2], #[serde(default)] mean_elev_ahd_m: f64 }
#[derive(Deserialize)] struct RawPackUrlOnly { url: String }
#[derive(Deserialize)] struct RawPackSoil { cbor_url: String }

thread_local! {
    static LOADED_REGIONAL_PACKS: RefCell<Vec<RegionalPackSpec>> = const { RefCell::new(Vec::new()) };
}

/// Normalize longitude to `[-180.0, 180.0]` wrapping smoothly across the antimeridian.
#[inline]
pub fn wrap_wgs84_lon_deg(lon_deg: f64) -> f64 {
    if !lon_deg.is_finite() {
        return 0.0;
    }
    if lon_deg == 180.0 {
        return 180.0;
    }
    let wrapped = (lon_deg + 180.0).rem_euclid(360.0) - 180.0;
    if wrapped == -180.0 && lon_deg > 0.0 { 180.0 } else { wrapped }
}

/// Clamp latitude to the valid Web Mercator domain `[-85.05112878, 85.05112878]`.
#[inline]
pub fn clamp_wgs84_lat_deg(lat_deg: f64) -> f64 {
    if !lat_deg.is_finite() {
        0.0
    } else {
        lat_deg.clamp(-WEB_MERCATOR_MAX_LAT_DEG, WEB_MERCATOR_MAX_LAT_DEG)
    }
}

/// Convert WGS84 `(lat_deg, lon_deg)` to exact slippy `(z, x, y)` tile coordinates (`0..=20`),
/// delegating to `qualia_core_db::domains::geospatial::gis_io::cog_wcs_wms_wmts::lonlat_to_xyz_tile`.
pub fn wgs84_to_slippy_zxy(lat_deg: f64, lon_deg: f64, zoom: u8) -> [u32; 3] {
    let z = zoom.min(20);
    let lat = clamp_wgs84_lat_deg(lat_deg);
    let lon = wrap_wgs84_lon_deg(lon_deg);
    #[cfg(feature = "qualia-runtime")]
    let (x, y) = qualia_core_db::domains::geospatial::gis_io::cog_wcs_wms_wmts::lonlat_to_xyz_tile(
        lon, lat, z,
    );
    #[cfg(not(feature = "qualia-runtime"))]
    let (x, y) = {
        if z == 0 {
            (0, 0)
        } else {
            let n = (1u64 << z) as f64;
            let tx = ((lon + 180.0) / 360.0 * n).floor().clamp(0.0, n - 1.0);
            let lr = lat.to_radians();
            let ty = ((1.0 - (lr.tan() + 1.0 / lr.cos()).ln() / core::f64::consts::PI) * 0.5 * n)
                .floor()
                .clamp(0.0, n - 1.0);
            (tx as u32, ty as u32)
        }
    };
    [u32::from(z), x, y]
}

/// Return `[west, south, east, north]` WGS84 bounds for a slippy tile `(z, x, y)`.
pub fn slippy_zxy_to_wgs84_bbox(z: u8, x: u32, y: u32) -> [f64; 4] {
    let cz = z.min(20);
    #[cfg(feature = "qualia-runtime")]
    {
        qualia_core_db::domains::geospatial::gis_io::cog_wcs_wms_wmts::xyz_tile_to_lonlat_bbox(cz, x, y)
    }
    #[cfg(not(feature = "qualia-runtime"))]
    {
        let (n, pi) = ((1u64 << cz) as f64, core::f64::consts::PI);
        [
            f64::from(x) / n * 360.0 - 180.0,
            (pi * (1.0 - 2.0 * f64::from(y + 1) / n)).sinh().atan().to_degrees(),
            f64::from(x + 1) / n * 360.0 - 180.0,
            (pi * (1.0 - 2.0 * f64::from(y) / n)).sinh().atan().to_degrees(),
        ]
    }
}

/// Map WGS84 `(lat_deg, lon_deg)` to its `z0..=z8` cubed-sphere / orbital address.
pub fn wgs84_to_orbital_cube_tile(lat_deg: f64, lon_deg: f64, zoom: u8) -> OrbitalCubeTileAddress {
    let lat = clamp_wgs84_lat_deg(lat_deg);
    let lon = wrap_wgs84_lon_deg(lon_deg);
    let (lr, lo) = (lat.to_radians(), lon.to_radians());
    let (sx, sy, sz) = (lr.cos() * lo.cos(), lr.cos() * lo.sin(), lr.sin());
    let (ax, ay, az) = (sx.abs(), sy.abs(), sz.abs());
    let (face, uc, vc) = if ax >= ay && ax >= az {
        if sx >= 0.0 { (0u8, sy / ax, sz / ax) } else { (2u8, -sy / ax, sz / ax) }
    } else if ay >= ax && ay >= az {
        if sy >= 0.0 { (1u8, -sx / ay, sz / ay) } else { (3u8, sx / ay, sz / ay) }
    } else if sz >= 0.0 { (4u8, sy / az, -sx / az) } else { (5u8, sy / az, sx / az) };
    let z = zoom.min(8);
    let t = wgs84_to_slippy_zxy(lat, lon, z);
    OrbitalCubeTileAddress { face, u: (0.5 * (uc + 1.0)).clamp(0.0, 1.0), v: (0.5 * (vc + 1.0)).clamp(0.0, 1.0), z, x: t[1], y: t[2] }
}

pub fn wgs84_to_a5_dggs_cell(lat_deg: f64, lon_deg: f64, resolution: u8) -> u64 {
    let (lat, lon) = (clamp_wgs84_lat_deg(lat_deg), wrap_wgs84_lon_deg(lon_deg));
    #[cfg(feature = "qualia-runtime")]
    { qualia_core_db::domains::geospatial::geodesy::dggs_rtree_hot::lonlat_to_a5(lon, lat, resolution.min(15)).map(|c| c.raw()).unwrap_or(0) }
    #[cfg(not(feature = "qualia-runtime"))]
    { let _ = (lat, lon, resolution); 0 }
}

/// Build a canonical local ENU `HermiteCorridorSegment` for a `z15..=z20` tile anchor.
pub fn build_local_enu_hermite_corridor(length_m: f64, elev_start_m: f64, elev_end_m: f64, width_m: f64, crown_m: f64) -> HermiteCorridorSegment {
    let len_mm = length_m.max(1.0) * 1000.0;
    HermiteCorridorSegment {
        p0: SplineControlPoint { pos_xy_mm: [0.0, 0.0], elevation_mm: (elev_start_m * 1000.0).round() as i32, tangent_xy: [len_mm, 0.0] },
        p1: SplineControlPoint { pos_xy_mm: [len_mm, 0.0], elevation_mm: (elev_end_m * 1000.0).round() as i32, tangent_xy: [len_mm, 0.0] },
        kind: CorridorKind::Road { width_mm: (width_m.max(0.5) * 1000.0).round() as u32, crown_height_mm: (crown_m * 1000.0).round() as i16 },
    }
}

pub fn resolve_named_place_wgs84(query: &str) -> Option<(&'static str, f64, f64, f64)> {
    let q = query.trim().trim_start_matches('#').to_ascii_lowercase();
    if q.is_empty() { return None; }
    CANONICAL_GLOBAL_PLACES.iter().copied().find(|(slug, _, _, _)| q == *slug || q.contains(slug))
}

/// Parse regional pack specifications from `/data/ewm/datasets/regional-packs/index.json` bytes.
pub fn parse_regional_packs_index_json(raw: &[u8]) -> Result<Vec<RegionalPackSpec>, String> {
    let idx: RawPacksIndex = serde_json::from_slice(raw).map_err(|e| format!("Invalid regional-packs index.json: {e}"))?;
    let packs: Vec<RegionalPackSpec> = idx.regions.into_iter().map(|r| RegionalPackSpec {
        pack_id: r.region_id, title: r.title, anchor_lat: r.wgs84_anchor.lat, anchor_lon: r.wgs84_anchor.lon,
        anchor_alt_m: if r.wgs84_anchor.alt_m != 0.0 { r.wgs84_anchor.alt_m } else { r.dem.mean_elev_ahd_m },
        dem_url: r.dem.url, pmtiles_url: r.pmtiles.url, landxml_url: r.landxml.url, slga_cbor_url: r.slga_soil.cbor_url,
        dem_grid_side: r.dem.grid_size[0].max(16), tile_extent_m: 1_000.0,
    }).collect();
    if packs.is_empty() { return Err("regional-packs index.json contains zero regions".into()); }
    Ok(packs)
}

/// Hydrate the thread-local regional pack registry from `index.json` bytes.
pub fn load_regional_packs_from_index_json(raw: &[u8]) -> Result<usize, String> {
    let packs = parse_regional_packs_index_json(raw)?;
    let n = packs.len();
    LOADED_REGIONAL_PACKS.with(|c| *c.borrow_mut() = packs);
    Ok(n)
}

/// Resolved 3D world destination spanning `z0..z8` orbital -> `z9..z14` regional -> `z15..z20` ENU.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ZoneRouteTarget {
    pub zone_id: String,
    pub label: String,
    pub target_wgs84: [f64; 3],
    pub local_enu_xz: [f64; 2],
    pub regional_pack_id: String,
    pub dem_url: String,
    pub pmtiles_url: String,
    pub uses_cotter_local_mosaic: bool,
    pub stays_in_terrestrial_world: bool,
    pub distance_from_cotter_m: f64,
    pub exact_regional_pack_match: bool,
    pub pack_distance_m: Option<f64>,
    pub tile_tier: GlobalTileTier,
    pub wgs84_tile_zxy: [u32; 3],
    pub wgs84_tile_z0_z8: [u32; 3],
    pub wgs84_tile_z9_z14: [u32; 3],
    pub wgs84_tile_z15_z20: [u32; 3],
    pub orbital_cube_tile: OrbitalCubeTileAddress,
    pub dggs_a5_cell: u64,
}

/// Look up a loaded regional pack by exact slug.
pub fn regional_pack_by_id(pack_id: &str) -> Option<RegionalPackSpec> {
    let norm = pack_id.trim().to_ascii_lowercase();
    LOADED_REGIONAL_PACKS.with(|c| c.borrow().iter().find(|p| p.pack_id == norm).cloned())
}

/// Select a loaded regional pack strictly within `MAX_REGIONAL_PACK_RADIUS_M` (`50 km`).
/// Never substitutes a distant pack (e.g. Perth -> Omeo or Daintree -> Sydney).
pub fn select_nearest_regional_pack(zone_id: &str, lat_deg: f64, lon_deg: f64) -> Option<RegionalPackSpec> {
    let (safe_lat, safe_lon) = (clamp_wgs84_lat_deg(lat_deg), wrap_wgs84_lon_deg(lon_deg));
    LOADED_REGIONAL_PACKS.with(|c| {
        let packs = c.borrow();
        if packs.is_empty() { return None; }
        let lower = zone_id.trim().to_ascii_lowercase();
        let preferred = if lower.contains("talbingo") || lower.contains("jounama") || lower.contains("tumut") { Some("talbingo") }
            else if lower.contains("omeo") || lower.contains("lhotsky") || lower.contains("kosciuszko") || lower.contains("1834") { Some("omeo-1834") }
            else if lower.contains("sydney") || lower.contains("port-jackson") || lower.contains("parramatta") { Some("sydney") }
            else if lower.contains("cotter") || lower.contains("canberra") { Some("cotter") }
            else { None };
        if let Some(id) = preferred {
            if let Some(found) = packs.iter().find(|p| p.pack_id == id) {
                if geodesic_inverse(safe_lat, safe_lon, found.anchor_lat, found.anchor_lon).distance_m <= MAX_REGIONAL_PACK_RADIUS_M {
                    return Some(found.clone());
                }
            }
        }
        packs.iter()
            .map(|p| (p, geodesic_inverse(safe_lat, safe_lon, p.anchor_lat, p.anchor_lon).distance_m))
            .filter(|(_, d)| *d <= MAX_REGIONAL_PACK_RADIUS_M)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(p, _)| p.clone())
    })
}

pub fn resolve_zone_route_for_name(query: &str, alt_override: Option<f64>) -> Option<ZoneRouteTarget> {
    let (slug, lat, lon, default_alt) = resolve_named_place_wgs84(query)?;
    Some(route_plenum_zone_wgs84(slug, query.trim(), lat, lon, alt_override.unwrap_or(default_alt)))
}

pub fn route_plenum_zone_wgs84(zone_id: &str, label: &str, lat_deg: f64, lon_deg: f64, alt_m: f64) -> ZoneRouteTarget {
    let norm_id = zone_id.trim().trim_start_matches('#').to_ascii_lowercase();
    let named = (!lat_deg.is_finite() || !lon_deg.is_finite())
        .then(|| resolve_named_place_wgs84(&norm_id).or_else(|| resolve_named_place_wgs84(label)))
        .flatten();
    let safe_lat = if lat_deg.is_finite() { clamp_wgs84_lat_deg(lat_deg) } else { named.map(|n| n.1).unwrap_or(0.0) };
    let safe_lon = if lon_deg.is_finite() { wrap_wgs84_lon_deg(lon_deg) } else { named.map(|n| n.2).unwrap_or(0.0) };
    let safe_alt = if alt_m.is_finite() { alt_m.clamp(-500.0, 9_000.0) } else { named.map(|n| n.3).unwrap_or(0.0) };

    let t_z0_z8 = wgs84_to_slippy_zxy(safe_lat, safe_lon, 6);
    let t_z9_z14 = wgs84_to_slippy_zxy(safe_lat, safe_lon, 14);
    let t_z15_z20 = wgs84_to_slippy_zxy(safe_lat, safe_lon, 16);
    let orbital_cube_tile = wgs84_to_orbital_cube_tile(safe_lat, safe_lon, 6);
    let dggs_a5_cell = wgs84_to_a5_dggs_cell(safe_lat, safe_lon, 12);
    let cotter_dist = geodesic_inverse(safe_lat, safe_lon, COTTER_DATUM_LAT, COTTER_DATUM_LON).distance_m;
    let uses_cotter = cotter_dist <= COTTER_LOCAL_MOSAIC_RADIUS_M;

    if uses_cotter {
        let mean_lat_rad = 0.5 * (safe_lat + COTTER_DATUM_LAT).to_radians();
        let east_m = (safe_lon - COTTER_DATUM_LON).to_radians() * 6_371_008.8 * mean_lat_rad.cos();
        let south_m = -(safe_lat - COTTER_DATUM_LAT).to_radians() * 6_371_008.8;
        let pack = regional_pack_by_id("cotter");
        return ZoneRouteTarget {
            zone_id: norm_id, label: label.to_string(),
            target_wgs84: [safe_lat, safe_lon, safe_alt],
            local_enu_xz: [east_m.clamp(-1950.0, 1950.0), south_m.clamp(-950.0, 950.0)],
            regional_pack_id: pack.as_ref().map(|p| p.pack_id.clone()).unwrap_or_else(|| "cotter".into()),
            dem_url: pack.as_ref().map(|p| p.dem_url.clone()).unwrap_or_default(),
            pmtiles_url: pack.as_ref().map(|p| p.pmtiles_url.clone()).unwrap_or_default(),
            uses_cotter_local_mosaic: true, stays_in_terrestrial_world: true,
            distance_from_cotter_m: cotter_dist, exact_regional_pack_match: true,
            pack_distance_m: Some(cotter_dist), tile_tier: GlobalTileTier::LocalEnuCorridorZ15Z20,
            wgs84_tile_zxy: t_z15_z20, wgs84_tile_z0_z8: t_z0_z8,
            wgs84_tile_z9_z14: t_z9_z14, wgs84_tile_z15_z20: t_z15_z20,
            orbital_cube_tile, dggs_a5_cell,
        };
    }

    if let Some(pack) = select_nearest_regional_pack(&norm_id, safe_lat, safe_lon) {
        let pdist = geodesic_inverse(safe_lat, safe_lon, pack.anchor_lat, pack.anchor_lon).distance_m;
        return ZoneRouteTarget {
            zone_id: norm_id, label: label.to_string(),
            target_wgs84: [safe_lat, safe_lon, safe_alt], local_enu_xz: [0.0, 0.0],
            regional_pack_id: pack.pack_id, dem_url: pack.dem_url, pmtiles_url: pack.pmtiles_url,
            uses_cotter_local_mosaic: false, stays_in_terrestrial_world: true,
            distance_from_cotter_m: cotter_dist, exact_regional_pack_match: true,
            pack_distance_m: Some(pdist), tile_tier: GlobalTileTier::RegionalDemOsmZ9Z14,
            wgs84_tile_zxy: t_z9_z14, wgs84_tile_z0_z8: t_z0_z8,
            wgs84_tile_z9_z14: t_z9_z14, wgs84_tile_z15_z20: t_z15_z20,
            orbital_cube_tile, dggs_a5_cell,
        };
    }

    let [z, x, y] = t_z9_z14;
    ZoneRouteTarget {
        zone_id: norm_id, label: label.to_string(),
        target_wgs84: [safe_lat, safe_lon, safe_alt], local_enu_xz: [0.0, 0.0],
        regional_pack_id: format!("wgs84-z{z}-{x}-{y}"),
        dem_url: format!("/tiles/terrarium/{z}/{x}/{y}.png"),
        pmtiles_url: format!("/tiles/osm/{z}/{x}/{y}.pbf"),
        uses_cotter_local_mosaic: false, stays_in_terrestrial_world: true,
        distance_from_cotter_m: cotter_dist, exact_regional_pack_match: false,
        pack_distance_m: None, tile_tier: GlobalTileTier::RegionalDemOsmZ9Z14,
        wgs84_tile_zxy: t_z9_z14, wgs84_tile_z0_z8: t_z0_z8,
        wgs84_tile_z9_z14: t_z9_z14, wgs84_tile_z15_z20: t_z15_z20,
        orbital_cube_tile, dggs_a5_cell,
    }
}

/// Extract `(zone_id, lat_deg, lon_deg, alt_m)` records from `plenum-world-index.q42.yaml`.
pub fn parse_plenum_zones_yaml(yaml_text: &str) -> Result<Vec<(String, f64, f64, f64)>, String> {
    let val: serde_json::Value = webizen_cartridge::parse_yaml_value(yaml_text.as_bytes())?;
    let zones = val
        .get("zones")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "plenum-world-index missing zones array".to_string())?;
    let mut out = Vec::with_capacity(zones.len());
    for z in zones {
        let Some(id) = z.get("zone_id").and_then(|v| v.as_str()) else { continue };
        let Some(anchor) = z.get("wgs84_anchor") else { continue };
        let Some(lat) = anchor.get("lat_deg").and_then(|v| v.as_f64()) else { continue };
        let Some(lon) = anchor.get("lon_deg").and_then(|v| v.as_f64()) else { continue };
        let alt = anchor.get("alt_m").and_then(|v| v.as_f64()).unwrap_or(0.0);
        out.push((id.to_string(), lat, lon, alt));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_six_cities_resolve_without_cotter_misrouting() {
        let cases = [("Perth", -31.9505, 115.8605), ("Daintree", -16.1700, 145.4185), ("Canberra", -35.308, 149.124), ("Melbourne", -37.8136, 144.9631), ("London", 51.5072, -0.1276), ("Tokyo", 35.6762, 139.6503)];
        for (name, exp_lat, exp_lon) in cases {
            let r = resolve_zone_route_for_name(name, None).expect("named city must resolve");
            assert!((r.target_wgs84[0] - exp_lat).abs() < 1e-6, "{name} lat mismatch");
            assert!((r.target_wgs84[1] - exp_lon).abs() < 1e-6, "{name} lon mismatch");
            assert!(!r.uses_cotter_local_mosaic, "{name} must not collapse into Cotter mosaic");
            assert_eq!(GlobalTileTier::for_zoom(r.wgs84_tile_z0_z8[0] as u8), GlobalTileTier::GlobalOrbitalZ0Z8);
            assert_eq!(GlobalTileTier::for_zoom(r.wgs84_tile_z9_z14[0] as u8), GlobalTileTier::RegionalDemOsmZ9Z14);
            assert_eq!(GlobalTileTier::for_zoom(r.wgs84_tile_z15_z20[0] as u8), GlobalTileTier::LocalEnuCorridorZ15Z20);
            let max_idx = 1u32 << r.wgs84_tile_zxy[0];
            assert!(r.wgs84_tile_zxy[1] < max_idx && r.wgs84_tile_zxy[2] < max_idx);
            if name != "Canberra" {
                assert!(r.regional_pack_id.starts_with("wgs84-z14-"), "{name} unexpected pack {}", r.regional_pack_id);
                assert!(!r.exact_regional_pack_match);
            }
        }
        let unknown = route_plenum_zone_wgs84("unknown-island", "Unknown", f64::NAN, f64::NAN, f64::NAN);
        assert!(!unknown.uses_cotter_local_mosaic);
        assert_eq!(unknown.target_wgs84, [0.0, 0.0, 0.0]);
        assert!(unknown.regional_pack_id.starts_with("wgs84-z14-"));
    }

    #[test]
    fn antimeridian_polar_clamps_and_z0_to_z20_tile_bounds() {
        assert!((wrap_wgs84_lon_deg(185.0) - (-175.0)).abs() < 1e-9);
        assert!((wrap_wgs84_lon_deg(-185.0) - 175.0).abs() < 1e-9);
        let north = wgs84_to_slippy_zxy(90.0, 180.0, 14);
        let south = wgs84_to_slippy_zxy(-90.0, -180.0, 14);
        assert_eq!(north, [14, (1 << 14) - 1, 0]);
        assert_eq!(south, [14, 0, (1 << 14) - 1]);
        assert_eq!(wgs84_to_slippy_zxy(10.0, 20.0, 0), [0, 0, 0]);
        let bbox = slippy_zxy_to_wgs84_bbox(14, 14970, 9912);
        assert!(bbox[0] < 148.96 && bbox[2] > 148.94 && bbox[1] < -35.32 && bbox[3] > -35.34);
        let east_hi = wgs84_to_slippy_zxy(0.0, 185.0, 12);
        let west_eq = wgs84_to_slippy_zxy(0.0, -175.0, 12);
        assert_eq!(east_hi, west_eq);
        let z20 = wgs84_to_slippy_zxy(35.6762, 139.6503, 20);
        assert!(z20[1] < (1 << 20) && z20[2] < (1 << 20));
    }

    #[test]
    fn hermite_corridor_segment_evaluates_centerline_and_crown() {
        let seg = build_local_enu_hermite_corridor(20.0, 500.0, 510.0, 8.0, 0.2);
        let (mid_xy, mid_elev) = seg.sample_centerline(0.5);
        assert!((mid_xy[0] - 10_000.0).abs() < 1e-6 && mid_xy[1].abs() < 1e-6);
        assert!((mid_elev - 505_000.0).abs() < 1e-3);
        let (dist, t) = seg.distance_to_point(10_000.0, 0.0);
        assert!(dist < 1e-3 && (t - 0.5).abs() < 1e-3);
    }
}
