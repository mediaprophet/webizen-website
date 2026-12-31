// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Pure-Rust GIS tile, ASPRS LAS/LAZ LiDAR, and DEM hydrology solvers for the
//! lazy-loaded `webizen_gis_bg.wasm` chunk.

use locus_geospatial_codecs::{
    decode_mvt_tile, parse_landxml, parse_las_crs_wkt, parse_las_or_laz_points_checked,
    parse_pmtiles_header, read_pmtiles_tile_by_id, zxy_to_tile_id, Compression, TileType,
    DEFAULT_MAX_DECOMPRESSED_BYTES,
};
use serde::{Deserialize, Serialize};
use terrain_erosion_solvers::{
    d8_flow_directions, fill_lakes, flow_accumulation, priority_flood_fill, LakeConfig,
};

/// Upper cap (`16 MiB`) on a single decompressed PMTiles v3 tile payload in browser memory.
pub const MAX_PMTILES_TILE_BYTES: usize = 16 * 1024 * 1024;
/// Upper cap on LiDAR points decoded in a single browser call.
pub const MAX_LIDAR_POINTS: usize = 2_000_000;
/// Upper cap on DEM heightfield cells solved in a single browser call (`2048 x 2048`).
pub const MAX_DEM_CELLS: usize = 4_194_304;

/// Decoded PMTiles v3 tile response returned across the WASM boundary.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PmTilesDecodeResult {
    pub z: u8,
    pub x: u32,
    pub y: u32,
    pub tile_id: u64,
    pub found: bool,
    pub tile_type: String,
    pub internal_compression: String,
    pub tile_compression: String,
    pub min_zoom: u8,
    pub max_zoom: u8,
    pub addressed_tiles_count: u64,
    pub byte_len: usize,
    pub mvt_layer_count: usize,
    pub mvt_feature_count: usize,
    pub payload_bytes: Vec<u8>,
}

/// Decoded ASPRS LAS 1.1–1.4 / LAZ point cloud response.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LidarDecodeResult {
    pub version_major: u8,
    pub version_minor: u8,
    pub point_format: u8,
    pub is_laz_compressed: bool,
    pub point_count: u64,
    pub decoded_count: usize,
    pub bounds_min: [f64; 3],
    pub bounds_max: [f64; 3],
    pub crs_wkt: Option<String>,
    pub points_xyz: Vec<[f64; 3]>,
    pub classifications: Vec<u8>,
    pub intensities: Vec<u16>,
}

/// Solved DEM hydrology & lacustrine fill response.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DemHydrologyResult {
    pub width: usize,
    pub height: usize,
    pub water_floor_m: f32,
    pub conditioned_heights: Vec<f32>,
    pub flow_directions: Vec<u8>,
    pub flow_accumulation: Vec<f32>,
    pub water_depth: Vec<f32>,
    pub water_surface: Vec<f32>,
    pub shore_mask: Vec<f32>,
    pub max_accumulation: f32,
    pub max_water_depth_m: f32,
    pub submerged_cells: usize,
}

/// Self-reported capability descriptor for `webizen_gis_bg.wasm`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GisChunkCapabilities {
    pub chunk: &'static str,
    pub wasm_name: &'static str,
    pub version: &'static str,
    pub pmtiles_v3: bool,
    pub pmtiles_gzip: bool,
    pub pmtiles_brotli: bool,
    pub pmtiles_zstd: bool,
    pub lidar_las14: bool,
    pub lidar_laz: bool,
    pub cog_geotiff: bool,
    pub geotiff_utf8_utf16_text: bool,
    pub jpeg2000_jp2: bool,
    pub landxml: bool,
    pub dem_hydrology: bool,
    pub max_pmtiles_tile_bytes: usize,
    pub max_lidar_points: usize,
    pub max_dem_cells: usize,
}

/// Verified summary emitted by `decode_landxml_summary_impl`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LandXmlSummaryResult {
    pub alignment_count: usize,
    pub surface_count: usize,
    pub total_vertices: usize,
    pub total_faces: usize,
}

fn compression_label(c: Compression) -> &'static str {
    match c {
        Compression::Unknown => "unknown",
        Compression::None => "none",
        Compression::Gzip => "gzip",
        Compression::Brotli => "brotli",
        Compression::Zstd => "zstd",
    }
}

fn tile_type_label(t: TileType) -> &'static str {
    match t {
        TileType::Unknown => "unknown",
        TileType::Mvt => "mvt",
        TileType::Png => "png",
        TileType::Jpeg => "jpeg",
        TileType::Webp => "webp",
        TileType::Avif => "avif",
    }
}

/// Decode a PMTiles v3 tile at `(z, x, y)` using full Gzip/Brotli/Zstd codecs.
/// Fails closed on corrupt MVT protobuf payloads.
pub fn decode_pmtiles_tile_impl(
    pmtiles_bytes: &[u8],
    z: u8,
    x: u32,
    y: u32,
) -> Result<PmTilesDecodeResult, String> {
    if pmtiles_bytes.len() < 127 {
        return Err(format!(
            "Malformed PMTiles v3 archive ({} bytes < 127-byte header minimum)",
            pmtiles_bytes.len()
        ));
    }
    let header = parse_pmtiles_header(pmtiles_bytes)
        .ok_or_else(|| "Invalid PMTiles v3 magic or version header".to_string())?;
    if z > 31 {
        return Err(format!("PMTiles zoom level {z} exceeds maximum 31"));
    }
    let tile_id = zxy_to_tile_id(z, x, y);
    let cap = DEFAULT_MAX_DECOMPRESSED_BYTES.min(MAX_PMTILES_TILE_BYTES);
    let tile_opt = read_pmtiles_tile_by_id(pmtiles_bytes, tile_id, cap)?;

    let (found, payload_bytes, mvt_layer_count, mvt_feature_count) = match tile_opt {
        Some(bytes) => {
            let (layers, features) = if header.tile_type == TileType::Mvt && !bytes.is_empty() {
                let mvt = decode_mvt_tile(&bytes).map_err(|e| {
                    format!("Corrupt MVT protobuf payload in PMTiles tile ({z}/{x}/{y}): {e}")
                })?;
                let feat_count: usize =
                    mvt.layers.iter().map(|layer| layer.features.len()).sum();
                (mvt.layers.len(), feat_count)
            } else {
                (0, 0)
            };
            (true, bytes, layers, features)
        }
        None => (false, Vec::new(), 0, 0),
    };

    Ok(PmTilesDecodeResult {
        z,
        x,
        y,
        tile_id,
        found,
        tile_type: tile_type_label(header.tile_type).to_string(),
        internal_compression: compression_label(header.internal_compression).to_string(),
        tile_compression: compression_label(header.tile_compression).to_string(),
        min_zoom: header.min_zoom,
        max_zoom: header.max_zoom,
        addressed_tiles_count: header.addressed_tiles_count,
        byte_len: payload_bytes.len(),
        mvt_layer_count,
        mvt_feature_count,
        payload_bytes,
    })
}

/// Decode ASPRS LAS 1.1–1.4 or LASzip LAZ point cloud bytes with fail-closed bounds.
pub fn decode_lidar_points_impl(raw: &[u8]) -> Result<LidarDecodeResult, String> {
    if raw.len() < 227 {
        return Err(format!(
            "Malformed LAS/LAZ payload ({} bytes < 227-byte public header minimum)",
            raw.len()
        ));
    }
    let (header, points) = parse_las_or_laz_points_checked(raw, MAX_LIDAR_POINTS)?;
    let crs_wkt = parse_las_crs_wkt(raw);

    let mut points_xyz = Vec::with_capacity(points.len());
    let mut classifications = Vec::with_capacity(points.len());
    let mut intensities = Vec::with_capacity(points.len());
    for pt in &points {
        points_xyz.push([pt.position.x, pt.position.y, pt.position.z]);
        classifications.push(pt.classification);
        intensities.push(pt.intensity);
    }

    Ok(LidarDecodeResult {
        version_major: header.version_major,
        version_minor: header.version_minor,
        point_format: header.base_point_format(),
        is_laz_compressed: header.is_laz_compressed,
        point_count: header.point_count,
        decoded_count: points.len(),
        bounds_min: [header.min_x, header.min_y, header.min_z],
        bounds_max: [header.max_x, header.max_y, header.max_z],
        crs_wkt,
        points_xyz,
        classifications,
        intensities,
    })
}

/// Condition a 2D DEM heightfield with priority-flood fill, D8 flow routing,
/// upstream flow accumulation, and hydrostatic lacustrine water-table fill.
pub fn solve_dem_hydrology_impl(
    heights_f32: &[f32],
    width: usize,
    height: usize,
    water_floor_m: f32,
) -> Result<DemHydrologyResult, String> {
    if width < 3 || height < 3 {
        return Err(format!(
            "DEM dimensions ({width}x{height}) must be at least 3x3 for hydrology routing"
        ));
    }
    let expected = width
        .checked_mul(height)
        .ok_or_else(|| "DEM grid dimensions overflow usize".to_string())?;
    if expected != heights_f32.len() {
        return Err(format!(
            "DEM buffer length mismatch: expected {expected} ({width}x{height}), got {}",
            heights_f32.len()
        ));
    }
    if expected > MAX_DEM_CELLS {
        return Err(format!(
            "DEM grid cell count {expected} exceeds maximum cap {MAX_DEM_CELLS}"
        ));
    }
    if !water_floor_m.is_finite() {
        return Err("DEM water_floor_m must be finite".into());
    }
    if let Some((idx, _)) = heights_f32
        .iter()
        .enumerate()
        .find(|(_, value)| !value.is_finite())
    {
        return Err(format!("DEM elevation at index {idx} is non-finite"));
    }

    let mut conditioned = heights_f32.to_vec();
    priority_flood_fill(&mut conditioned, width, height);
    let flow_directions = d8_flow_directions(&conditioned, width, height);
    let flow_acc = flow_accumulation(&conditioned, &flow_directions, width, height);

    let lake_cfg = LakeConfig {
        water_floor: water_floor_m,
        ..Default::default()
    };
    let water = fill_lakes(&conditioned, width, height, &lake_cfg);

    let max_accumulation = flow_acc.iter().copied().fold(0.0f32, f32::max);
    let mut max_water_depth_m = 0.0f32;
    let mut submerged_cells = 0usize;
    for &depth in &water.depth {
        if depth > 0.0 {
            submerged_cells += 1;
            if depth > max_water_depth_m {
                max_water_depth_m = depth;
            }
        }
    }

    Ok(DemHydrologyResult {
        width,
        height,
        water_floor_m,
        conditioned_heights: conditioned,
        flow_directions,
        flow_accumulation: flow_acc,
        water_depth: water.depth,
        water_surface: water.surface,
        shore_mask: water.shore,
        max_accumulation,
        max_water_depth_m,
        submerged_cells,
    })
}

/// Decode a UTF-8 LandXML civil alignment and TIN surface document via `locus-geospatial-codecs`.
pub fn decode_landxml_summary_impl(xml_bytes: &[u8]) -> Result<LandXmlSummaryResult, String> {
    let xml = std::str::from_utf8(xml_bytes)
        .map_err(|_| "LandXML payload must be valid UTF-8".to_string())?;
    let (alignments, surfaces) = parse_landxml(xml);
    if alignments.is_empty() && surfaces.is_empty() {
        return Err("Malformed LandXML payload: zero alignments or TIN surfaces".into());
    }
    Ok(LandXmlSummaryResult {
        alignment_count: alignments.len(),
        surface_count: surfaces.len(),
        total_vertices: surfaces.iter().map(|s| s.vertices.len()).sum(),
        total_faces: surfaces.iter().map(|s| s.faces.len()).sum(),
    })
}

/// Return static capability metadata for `webizen_gis_bg.wasm`.
pub const fn chunk_capabilities_info() -> GisChunkCapabilities {
    GisChunkCapabilities {
        chunk: "gis",
        wasm_name: "webizen_gis_bg.wasm",
        version: env!("CARGO_PKG_VERSION"),
        pmtiles_v3: true,
        pmtiles_gzip: true,
        pmtiles_brotli: true,
        pmtiles_zstd: true,
        lidar_las14: true,
        lidar_laz: true,
        cog_geotiff: true,
        geotiff_utf8_utf16_text: true,
        jpeg2000_jp2: true,
        landxml: true,
        dem_hydrology: true,
        max_pmtiles_tile_bytes: MAX_PMTILES_TILE_BYTES,
        max_lidar_points: MAX_LIDAR_POINTS,
        max_dem_cells: MAX_DEM_CELLS,
    }
}
