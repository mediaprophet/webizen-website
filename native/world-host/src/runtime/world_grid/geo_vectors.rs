// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Curved Earth-surface PMTiles v3 / MVT 2.1 vector overlay mesh builder via
//! `locus-geospatial-codecs` + `webizen-render::geo_viewport` (`SOTA-07`).

use locus_geospatial_codecs::{decode_mvt_tile, parse_pmtiles_header, read_pmtiles_tile, Geometry};
use webizen_render::geo_viewport::{
    build_curved_building_extrusion_mesh, build_curved_polyline_overlay_mesh,
    mvt_tile_point_to_wgs84, project_wgs84_to_floating_enu_f32, StrokeJoinCapStyle,
    VectorFeatureKind, VectorOverlayVertex,
};

/// Decode a PMTiles v3 archive MVT tile via `locus-geospatial-codecs` and build curved
/// floating-origin ENU meshes for roads, waterways, and 2.5D extruded buildings.
#[allow(clippy::too_many_arguments)]
pub fn decode_pmtiles_v3_to_curved_overlays(
    pmtiles_bytes: &[u8],
    z: u8,
    tx: u32,
    ty: u32,
    datum_lat: f64,
    datum_lon: f64,
    datum_alt_m: f64,
    floating_origin_enu: [f64; 3],
) -> Result<(Vec<VectorOverlayVertex>, Vec<u32>, usize), String> {
    let _hdr = parse_pmtiles_header(pmtiles_bytes)
        .ok_or_else(|| "Invalid PMTiles v3 header (< 127 B or wrong magic)".to_string())?;
    let pbf = read_pmtiles_tile(pmtiles_bytes, z, tx, ty)?
        .ok_or_else(|| format!("PMTiles v3 tile ({z}/{tx}/{ty}) not present in archive"))?;
    let mvt = decode_mvt_tile(&pbf)?;

    let mut vertices: Vec<VectorOverlayVertex> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut feature_count = 0usize;

    for layer in &mvt.layers {
        let ext = layer.extent.max(1);
        let is_water = layer.name.contains("water");
        let is_bldg = layer.name.contains("building");
        for feat in &layer.features {
            let Some(geom) = &feat.geometry else { continue };
            match geom {
                Geometry::LineString(pts) if pts.len() >= 2 => {
                    let line_enu: Vec<[f32; 3]> = pts
                        .iter()
                        .map(|p| {
                            let (la, lo) = mvt_tile_point_to_wgs84(z, tx, ty, ext, p.x, p.y);
                            project_wgs84_to_floating_enu_f32(
                                la,
                                lo,
                                datum_alt_m,
                                datum_lat,
                                datum_lon,
                                datum_alt_m,
                                floating_origin_enu,
                                true,
                            )
                        })
                        .collect();
                    let (kind, hw, fill, casing) = if is_water {
                        (VectorFeatureKind::Waterway, 4.5, [48, 128, 178, 235], [24, 72, 108, 255])
                    } else {
                        (VectorFeatureKind::Road, 3.7, [72, 74, 78, 255], [164, 158, 146, 255])
                    };
                    if let Ok((verts, idxs)) = build_curved_polyline_overlay_mesh(
                        &line_enu,
                        hw,
                        StrokeJoinCapStyle::MiterCapped { miter_limit: 2.0 },
                        kind,
                        0.18,
                        fill,
                        casing,
                        512 * 1024,
                    ) {
                        let base = vertices.len() as u32;
                        vertices.extend(verts);
                        indices.extend(idxs.into_iter().map(|i| base + i));
                        feature_count += 1;
                    }
                }
                Geometry::Polygon(poly) if is_bldg && poly.exterior.len() >= 3 => {
                    let ring_xz: Vec<[f32; 2]> = poly
                        .exterior
                        .iter()
                        .map(|p| {
                            let (la, lo) = mvt_tile_point_to_wgs84(z, tx, ty, ext, p.x, p.y);
                            let rel = project_wgs84_to_floating_enu_f32(
                                la,
                                lo,
                                datum_alt_m,
                                datum_lat,
                                datum_lon,
                                datum_alt_m,
                                floating_origin_enu,
                                true,
                            );
                            [rel[0], rel[2]]
                        })
                        .collect();
                    if let Ok((verts, idxs)) = build_curved_building_extrusion_mesh(
                        &ring_xz,
                        0.0,
                        5.2,
                        0.12,
                        [184, 172, 154, 255],
                        [138, 130, 118, 255],
                        256 * 1024,
                    ) {
                        let base = vertices.len() as u32;
                        vertices.extend(verts);
                        indices.extend(idxs.into_iter().map(|i| base + i));
                        feature_count += 1;
                    }
                }
                _ => {}
            }
        }
    }
    Ok((vertices, indices, feature_count))
}
