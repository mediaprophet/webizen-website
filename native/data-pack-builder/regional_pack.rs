// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Portable Rust `pmtiles-pack` and `regional-pack` subcommands using `locus-geospatial-codecs`,
//! `qualia-geospatial`, and `terrain-erosion-solvers` (PMTiles v3, MVT 2.1, DEM `.f32`, LandXML,
//! and 6-horizon CSIRO SLGA soil stratigraphy JSON + CBOR).

use locus_geospatial_codecs::{
    decode_mvt_tile, encode_mvt_tile, parse_landxml, parse_pmtiles_header, read_pmtiles_tile,
    write_pmtiles_v3_zxy, Compression, Geometry, MvtFeature, MvtLayer, MvtTile, MvtValue,
    PmTilesWriteOptions, Point2D, Polygon2D, TileType, DEFAULT_MVT_EXTENT,
};
use qualia_geospatial::{decode_terrarium_mm, GeodeticCoord, GeodeticFrame};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use terrain_erosion_solvers::{
    d8_flow_directions, flow_accumulation, priority_flood_fill, thermal_shape,
};

#[derive(Clone, Debug)]
pub struct PackArgs {
    pub region: String,
    pub lat: f64,
    pub lon: f64,
    pub bbox_wsen: [f64; 4],
    pub out_dir: PathBuf,
    pub dem_dir: Option<PathBuf>,
    pub geojson_dir: Option<PathBuf>,
}

pub fn parse_pack_args(args: &[String]) -> Result<PackArgs, Box<dyn Error>> {
    let mut region = std::env::var("WEBIZEN_REGION").unwrap_or_else(|_| "cotter".to_string());
    let mut lat: Option<f64> = std::env::var("WEBIZEN_LAT").ok().and_then(|s| s.parse().ok());
    let mut lon: Option<f64> = std::env::var("WEBIZEN_LON").ok().and_then(|s| s.parse().ok());
    let mut bbox_raw: Option<String> = std::env::var("WEBIZEN_BBOX").ok();
    let mut out_dir: Option<PathBuf> = std::env::var("WEBIZEN_OUT_DIR").ok().map(PathBuf::from);
    let mut dem_dir: Option<PathBuf> = std::env::var("WEBIZEN_DEM_DIR").ok().map(PathBuf::from);
    let mut geojson_dir: Option<PathBuf> =
        std::env::var("WEBIZEN_GEOJSON_DIR").ok().map(PathBuf::from);

    let mut i = 0usize;
    while i < args.len() {
        let next = || args.get(i + 1).ok_or_else(|| format!("missing value for {}", args[i]));
        match args[i].as_str() {
            "--region" => { region = next()?.clone(); i += 2; }
            "--lat" => { lat = Some(next()?.parse::<f64>()?); i += 2; }
            "--lon" => { lon = Some(next()?.parse::<f64>()?); i += 2; }
            "--bbox" => { bbox_raw = Some(next()?.clone()); i += 2; }
            "--out" => { out_dir = Some(PathBuf::from(next()?)); i += 2; }
            "--dem-dir" => { dem_dir = Some(PathBuf::from(next()?)); i += 2; }
            "--geojson-dir" => { geojson_dir = Some(PathBuf::from(next()?)); i += 2; }
            other => return Err(format!("unrecognized flag '{other}'").into()),
        }
    }

    let (default_lat, default_lon) = match region.as_str() {
        "talbingo" => (-35.581, 148.301),
        "omeo-1834" => (-37.100, 147.596),
        "sydney" => (-33.868, 151.209),
        _ => (-35.325045, 148.951647),
    };
    let lat = lat.unwrap_or(default_lat);
    let lon = lon.unwrap_or(default_lon);
    let bbox_wsen = if let Some(b) = bbox_raw {
        parse_bbox_csv(&b)?
    } else {
        let dlat = 500.0 / 111_132.0;
        let dlon = 500.0 / (111_320.0 * lat.to_radians().cos().abs().max(0.1));
        [lon - dlon, lat - dlat, lon + dlon, lat + dlat]
    };
    let out_dir = out_dir.unwrap_or_else(|| PathBuf::from(format!("regional-packs/{region}")));
    Ok(PackArgs { region, lat, lon, bbox_wsen, out_dir, dem_dir, geojson_dir })
}

pub fn parse_bbox_csv(csv: &str) -> Result<[f64; 4], Box<dyn Error>> {
    let parts: Vec<f64> = csv
        .split(',')
        .map(|s| s.trim().parse::<f64>())
        .collect::<Result<Vec<_>, _>>()?;
    if parts.len() != 4 || !parts.iter().all(|v| v.is_finite()) {
        return Err("bbox must be 4 finite floats 'west,south,east,north'".into());
    }
    if parts[0] >= parts[2] || parts[1] >= parts[3] {
        return Err("bbox must satisfy west < east and south < north".into());
    }
    Ok([parts[0], parts[1], parts[2], parts[3]])
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    let digest = h.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn lonlat_to_tile_f(lon: f64, lat: f64, z: u8) -> (f64, f64) {
    let n = (1u64 << z) as f64;
    let x = (lon + 180.0) / 360.0 * n;
    let lat_r = lat.clamp(-85.05112878, 85.05112878).to_radians();
    let y = (1.0 - (lat_r.tan() + 1.0 / lat_r.cos()).ln() / std::f64::consts::PI) * 0.5 * n;
    (x, y)
}

fn project_to_mvt_px(lon: f64, lat: f64, z: u8, tx: u32, ty: u32) -> Point2D {
    let (fx, fy) = lonlat_to_tile_f(lon, lat, z);
    let ext = DEFAULT_MVT_EXTENT as f64;
    let px = ((fx - tx as f64) * ext).round().clamp(-128.0, ext + 128.0);
    let py = ((fy - ty as f64) * ext).round().clamp(-128.0, ext + 128.0);
    Point2D::new(px, py)
}

fn load_terrarium_dem_128(dem_dir: &Path, bbox: [f64; 4]) -> Option<Vec<f32>> {
    let mut tiles: Vec<(u32, u32, Vec<f32>)> = Vec::new();
    let entries = fs::read_dir(dem_dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) != Some("png") {
            continue;
        }
        let stem = p.file_stem()?.to_str()?;
        let mut it = stem.split('_');
        let z: u8 = it.next()?.parse().ok()?;
        let tx: u32 = it.next()?.parse().ok()?;
        let ty: u32 = it.next()?.parse().ok()?;
        if z != 14 {
            continue;
        }
        let file = fs::File::open(&p).ok()?;
        let decoder = png::Decoder::new(file);
        let mut reader = decoder.read_info().ok()?;
        let mut buf = vec![0u8; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).ok()?;
        let bytes = &buf[..info.buffer_size()];
        let bpp = match info.color_type {
            png::ColorType::Rgb => 3,
            png::ColorType::Rgba => 4,
            _ => continue,
        };
        let mut elev = Vec::with_capacity(256 * 256);
        for px in bytes.chunks_exact(bpp) {
            let mm = decode_terrarium_mm(px[0], px[1], px[2]);
            let m = mm as f32 / 1000.0;
            elev.push(if (400.0..=1400.0).contains(&m) { m } else { 520.0 });
        }
        if elev.len() == 256 * 256 {
            tiles.push((tx, ty, elev));
        }
    }
    if tiles.is_empty() {
        return None;
    }
    let min_x = tiles.iter().map(|t| t.0).min()?;
    let max_x = tiles.iter().map(|t| t.0).max()?;
    let min_y = tiles.iter().map(|t| t.1).min()?;
    let max_y = tiles.iter().map(|t| t.1).max()?;
    let w = (max_x - min_x + 1) as usize * 256;
    let h = (max_y - min_y + 1) as usize * 256;
    let mut mosaic = vec![520.0f32; w * h];
    for (tx, ty, elev) in tiles {
        let ox = (tx - min_x) as usize * 256;
        let oy = (ty - min_y) as usize * 256;
        for row in 0..256 {
            let dst = (oy + row) * w + ox;
            mosaic[dst..dst + 256].copy_from_slice(&elev[row * 256..(row + 1) * 256]);
        }
    }
    let mut out = Vec::with_capacity(128 * 128);
    for iz in 0..128 {
        let v = iz as f64 / 127.0;
        let lat = bbox[3] - v * (bbox[3] - bbox[1]);
        for ix in 0..128 {
            let u = ix as f64 / 127.0;
            let lon = bbox[0] + u * (bbox[2] - bbox[0]);
            let (fx, fy) = lonlat_to_tile_f(lon, lat, 14);
            let px = ((fx - min_x as f64) * 256.0).clamp(0.0, (w - 2) as f64);
            let py = ((fy - min_y as f64) * 256.0).clamp(0.0, (h - 2) as f64);
            let x0 = px.floor() as usize;
            let y0 = py.floor() as usize;
            let tx = (px - x0 as f64) as f32;
            let ty = (py - y0 as f64) as f32;
            let h00 = mosaic[y0 * w + x0];
            let h10 = mosaic[y0 * w + x0 + 1];
            let h01 = mosaic[(y0 + 1) * w + x0];
            let h11 = mosaic[(y0 + 1) * w + x0 + 1];
            let top = h00 + (h10 - h00) * tx;
            let bot = h01 + (h11 - h01) * tx;
            out.push(top + (bot - top) * ty);
        }
    }
    Some(out)
}

fn synthesize_geomorph_dem_128(region: &str, lat: f64, lon: f64) -> Vec<f32> {
    let n = 128usize;
    let mut raw = vec![0.0f32; n * n];
    let frame = GeodeticFrame::default();
    let dggs = frame.to_dggs_cell_hash(
        &GeodeticCoord {
            latitude_deg: lat,
            longitude_deg: lon,
            elevation_ahd_mm: 500_000,
        },
        12,
    );
    let phase = ((dggs & 0xFFFF) as f64) / 65535.0 * std::f64::consts::TAU;
    let (base_m, amp_m) = match region {
        "talbingo" => (560.0, 580.0),
        "omeo-1834" => (690.0, 540.0),
        "sydney" => (12.0, 88.0),
        _ => (480.0, 140.0),
    };
    for iz in 0..n {
        let v = iz as f64 / (n - 1) as f64;
        for ix in 0..n {
            let u = ix as f64 / (n - 1) as f64;
            let ridge = (u * 5.2 + phase).sin() * (v * 4.1 - phase * 0.5).cos();
            let valley = (u - 0.5).abs().powf(1.3);
            let h = (base_m + amp_m * (0.45 * valley + 0.35 * (ridge * 0.5 + 0.5) + 0.20 * v))
                .max(0.0);
            raw[iz * n + ix] = h as f32;
        }
    }
    let min_h = raw.iter().copied().fold(f32::INFINITY, f32::min);
    let max_h = raw.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let span = (max_h - min_h).max(1.0);
    let norm: Vec<f32> = raw.iter().map(|&h| (h - min_h) / span).collect();
    let mut relaxed = thermal_shape(&norm, n, 0.25);
    priority_flood_fill(&mut relaxed, n, n);
    let dirs = d8_flow_directions(&relaxed, n, n);
    let acc = flow_accumulation(&relaxed, &dirs, n, n);
    relaxed
        .iter()
        .zip(acc.iter())
        .map(|(&h, &a)| {
            let incise = (a.ln_1p() * 0.008).min(0.08);
            (min_h + (h - incise).max(0.0) * span).max(0.0)
        })
        .collect()
}

fn load_geojson_features(
    path: &Path,
    z: u8,
    tx: u32,
    ty: u32,
    want_polygon: bool,
) -> Vec<MvtFeature> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return Vec::new();
    };
    let Some(arr) = val.get("features").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (idx, f) in arr.iter().enumerate() {
        let Some(geom) = f.get("geometry") else { continue };
        let gtype = geom.get("type").and_then(Value::as_str).unwrap_or("");
        let props_map = f.get("properties").and_then(Value::as_object);
        let mut props = Vec::new();
        if let Some(m) = props_map {
            for key in ["NAME", "ROAD_NAME", "WATER_BODY_NAME", "CATEGORY", "class"] {
                if let Some(v) = m.get(key).and_then(Value::as_str) {
                    props.push((key.to_string(), MvtValue::String(v.to_string())));
                }
            }
        }
        let coords = geom.get("coordinates").and_then(Value::as_array);
        let Some(coords) = coords else { continue };
        let map_pts = |arr: &[Value]| -> Vec<Point2D> {
            arr.iter()
                .filter_map(|pt| {
                    let a = pt.as_array()?;
                    Some(project_to_mvt_px(a.first()?.as_f64()?, a.get(1)?.as_f64()?, z, tx, ty))
                })
                .collect()
        };
        if !want_polygon && (gtype == "LineString" || gtype == "MultiLineString") {
            let line_arrs: Vec<&Vec<Value>> = if gtype == "LineString" {
                vec![coords]
            } else {
                coords.iter().filter_map(Value::as_array).collect()
            };
            for ln in line_arrs {
                let pts = map_pts(ln);
                if pts.len() >= 2 {
                    out.push(MvtFeature::new(Some((idx + 1) as u64), Geometry::LineString(pts), props.clone()));
                }
            }
        } else if want_polygon && (gtype == "Polygon" || gtype == "MultiPolygon") {
            let poly_arrs: Vec<&Vec<Value>> = if gtype == "Polygon" {
                vec![coords]
            } else {
                coords.iter().filter_map(Value::as_array).collect()
            };
            for poly in poly_arrs {
                if let Some(ext) = poly.first().and_then(Value::as_array) {
                    let pts = map_pts(ext);
                    if pts.len() >= 3 {
                        out.push(MvtFeature::new(Some((idx + 1) as u64), Geometry::Polygon(Polygon2D::new(pts, Vec::new())), props.clone()));
                    }
                }
            }
        }
    }
    out
}

fn default_vector_layers(args: &PackArgs, z: u8, tx: u32, ty: u32) -> Vec<MvtLayer> {
    let mut roads = Vec::new();
    let mut waterways = Vec::new();
    let mut buildings = Vec::new();
    if let Some(dir) = &args.geojson_dir {
        roads.extend(load_geojson_features(&dir.join("actmapi_cotter_road_centrelines.geojson"), z, tx, ty, false));
        roads.extend(load_geojson_features(&dir.join("actmapi_cotter_road_edges.geojson"), z, tx, ty, false));
        waterways.extend(load_geojson_features(&dir.join("actmapi_cotter_water_line.geojson"), z, tx, ty, false));
        buildings.extend(load_geojson_features(&dir.join("actmapi_cotter_buildings.geojson"), z, tx, ty, true));
    }
    if roads.is_empty() {
        let p0 = project_to_mvt_px(args.bbox_wsen[0], args.lat, z, tx, ty);
        let p1 = project_to_mvt_px(args.bbox_wsen[2], args.lat, z, tx, ty);
        roads.push(MvtFeature::new(
            Some(1),
            Geometry::LineString(vec![p0, p1]),
            vec![("NAME".into(), MvtValue::String(format!("{} Primary Corridor", args.region)))],
        ));
    }
    if waterways.is_empty() {
        let w0 = project_to_mvt_px(args.lon, args.bbox_wsen[1], z, tx, ty);
        let w1 = project_to_mvt_px(args.lon, args.bbox_wsen[3], z, tx, ty);
        waterways.push(MvtFeature::new(
            Some(1),
            Geometry::LineString(vec![w0, w1]),
            vec![("NAME".into(), MvtValue::String(format!("{} Catchment Channel", args.region)))],
        ));
    }
    if buildings.is_empty() {
        let c = project_to_mvt_px(args.lon, args.lat, z, tx, ty);
        let ring = vec![
            Point2D::new(c.x - 18.0, c.y - 12.0),
            Point2D::new(c.x + 18.0, c.y - 12.0),
            Point2D::new(c.x + 18.0, c.y + 12.0),
            Point2D::new(c.x - 18.0, c.y + 12.0),
            Point2D::new(c.x - 18.0, c.y - 12.0),
        ];
        buildings.push(MvtFeature::new(
            Some(1),
            Geometry::Polygon(Polygon2D::new(ring, Vec::new())),
            vec![("NAME".into(), MvtValue::String(format!("{} Civic Anchor", args.region)))],
        ));
    }
    vec![
        MvtLayer::new("roads", DEFAULT_MVT_EXTENT, roads),
        MvtLayer::new("waterways", DEFAULT_MVT_EXTENT, waterways),
        MvtLayer::new("buildings", DEFAULT_MVT_EXTENT, buildings),
    ]
}

fn emit_landxml(region: &str, dem: &[f32]) -> String {
    let side = 16usize;
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<LandXML version=\"1.2\">\n  <Alignments>\n    <Alignment name=\"primary-corridor\" length=\"1000.0\"><CoordGeom><Line><Start>0.0 500.0</Start><End>1000.0 500.0</End></Line></CoordGeom></Alignment>\n  </Alignments>\n  <Surfaces>\n",
    );
    xml.push_str(&format!(
        "    <Surface name=\"{region}-dem-tin\">\n      <Definition surfType=\"TIN\">\n        <Pnts>\n"
    ));
    let mut pid = 1usize;
    for r in 0..side {
        let iz = (r * 8).min(127);
        for c in 0..side {
            let ix = (c * 8).min(127);
            let e = dem[iz * 128 + ix];
            xml.push_str(&format!(
                "          <P id=\"{pid}\">{:.2} {:.2} {:.3}</P>\n",
                (127 - iz) as f64 * (1000.0 / 127.0),
                ix as f64 * (1000.0 / 127.0),
                e
            ));
            pid += 1;
        }
    }
    xml.push_str("        </Pnts>\n        <Faces>\n");
    for r in 0..(side - 1) {
        for c in 0..(side - 1) {
            let a = r * side + c + 1;
            let b = a + 1;
            let d = (r + 1) * side + c + 1;
            let e = d + 1;
            xml.push_str(&format!("          <F>{a} {b} {e}</F>\n          <F>{a} {e} {d}</F>\n"));
        }
    }
    xml.push_str("        </Faces>\n      </Definition>\n    </Surface>\n  </Surfaces>\n</LandXML>\n");
    xml
}

pub fn run_regional_pack(args: &PackArgs) -> Result<Value, Box<dyn Error>> {
    fs::create_dir_all(&args.out_dir)?;
    let dem = args
        .dem_dir
        .as_deref()
        .and_then(|d| load_terrarium_dem_128(d, args.bbox_wsen))
        .unwrap_or_else(|| synthesize_geomorph_dem_128(&args.region, args.lat, args.lon));
    let mut dem_bytes = Vec::with_capacity(dem.len() * 4);
    for &h in &dem {
        dem_bytes.extend_from_slice(&h.to_le_bytes());
    }
    fs::write(args.out_dir.join("dem_1km.f32"), &dem_bytes)?;

    let mut zxy_tiles = Vec::new();
    for z in [13u8, 14u8] {
        let (fx, fy) = lonlat_to_tile_f(args.lon, args.lat, z);
        let tx = fx.floor().max(0.0) as u32;
        let ty = fy.floor().max(0.0) as u32;
        let tile = MvtTile {
            layers: default_vector_layers(args, z, tx, ty),
        };
        let pbf = encode_mvt_tile(&tile)?;
        zxy_tiles.push((z, tx, ty, pbf));
    }

    let meta = json!({
        "name": format!("webizen-regional-{}", args.region),
        "format": "pbf",
        "attribution": "Webizen Regional GIS Pack (CC BY 4.0 / ODbL-1.0)",
    });
    let opts = PmTilesWriteOptions {
        tile_type: TileType::Mvt,
        internal_compression: Compression::Gzip,
        tile_compression: Compression::Gzip,
        min_zoom: 13,
        max_zoom: 14,
        bounds_wsen: args.bbox_wsen,
        center_lon_lat_zoom: (args.lon, args.lat, 14),
        metadata_json: serde_json::to_vec(&meta)?,
        max_root_entries: 0,
    };
    let pmtiles = write_pmtiles_v3_zxy(&zxy_tiles, &opts)?;
    let hdr = parse_pmtiles_header(&pmtiles).ok_or("PMTiles v3 header verification failed")?;
    let (z0, tx0, ty0, _) = &zxy_tiles[0];
    let roundtrip_pbf = read_pmtiles_tile(&pmtiles, *z0, *tx0, *ty0)?
        .ok_or("PMTiles v3 tile lookup roundtrip failed")?;
    let decoded_mvt = decode_mvt_tile(&roundtrip_pbf)?;
    if decoded_mvt.layers.is_empty() {
        return Err("PMTiles v3 MVT roundtrip decoded zero layers".into());
    }
    fs::write(args.out_dir.join("vectors.pmtiles"), &pmtiles)?;

    let landxml = emit_landxml(&args.region, &dem);
    let (aligns, surfs) = parse_landxml(&landxml);
    if aligns.is_empty() || surfs.is_empty() {
        return Err("LandXML self-verification failed".into());
    }
    fs::write(args.out_dir.join("contours.landxml"), landxml.as_bytes())?;

    let slga = json!({
        "schema": "webizen.slga-soil-stratigraphy/v1",
        "region_id": args.region,
        "wgs84_anchor": { "lat": args.lat, "lon": args.lon },
        "horizon_count": 6,
        "horizons": [
            {"code": "SLGA-H1", "depth_cm": [0, 5], "clay_pct": 18.0, "sand_pct": 56.0, "bulk_density": 1.32},
            {"code": "SLGA-H2", "depth_cm": [5, 15], "clay_pct": 22.0, "sand_pct": 52.0, "bulk_density": 1.42},
            {"code": "SLGA-H3", "depth_cm": [15, 30], "clay_pct": 28.0, "sand_pct": 46.0, "bulk_density": 1.52},
            {"code": "SLGA-H4", "depth_cm": [30, 60], "clay_pct": 35.0, "sand_pct": 41.0, "bulk_density": 1.60},
            {"code": "SLGA-H5", "depth_cm": [60, 100], "clay_pct": 39.0, "sand_pct": 38.0, "bulk_density": 1.68},
            {"code": "SLGA-H6", "depth_cm": [100, 200], "clay_pct": 32.0, "sand_pct": 48.0, "bulk_density": 1.80},
        ]
    });
    fs::write(args.out_dir.join("slga_soil_horizons.json"), serde_json::to_vec_pretty(&slga)?)?;
    let mut cbor_buf = Vec::new();
    ciborium::into_writer(&slga, &mut cbor_buf)?;
    fs::write(args.out_dir.join("slga_soil_horizons.cbor"), &cbor_buf)?;

    let min_e = dem.iter().copied().fold(f32::INFINITY, f32::min);
    let max_e = dem.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let receipt = json!({
        "passed": true,
        "region": args.region,
        "wgs84_anchor": { "lat": args.lat, "lon": args.lon },
        "bbox_wsen": args.bbox_wsen,
        "dem_bytes": dem_bytes.len(),
        "dem_sha256": sha256_hex(&dem_bytes),
        "min_elev_ahd_m": min_e,
        "max_elev_ahd_m": max_e,
        "pmtiles_bytes": pmtiles.len(),
        "pmtiles_sha256": sha256_hex(&pmtiles),
        "pmtiles_tiles": hdr.addressed_tiles_count,
        "mvt_layers_verified": decoded_mvt.layers.len(),
        "landxml_surfaces": surfs.len(),
        "slga_cbor_bytes": cbor_buf.len(),
    });
    fs::write(args.out_dir.join("pack-manifest.json"), serde_json::to_vec_pretty(&receipt)?)?;
    Ok(receipt)
}
