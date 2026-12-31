// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Curved Earth-surface PMTiles v3 / MVT 2.1 vector overlay mesh builder and
//! curve-following SDF label layout via `locus-geospatial-codecs` + `webizen-render::geo_viewport`.

use locus_geospatial_codecs::{
    decode_mvt_tile, parse_pmtiles_header, read_pmtiles_tile, Geometry, MvtFeature,
};
use webizen_render::geo_viewport::{
    build_curved_building_extrusion_mesh, build_curved_polyline_overlay_mesh,
    layout_glyphs_along_centerline, mvt_tile_point_to_wgs84,
    pack_curved_glyph_quads_to_sdf_instances, pack_rgba8_u32,
    project_wgs84_to_floating_enu_f32, solve_screen_space_label_collisions, CurvedGlyphQuad,
    GeoLabelError, LabelCandidate, PlacedLabel, SdfGlyphInstanceGpu, StrokeJoinCapStyle,
    VectorFeatureKind, VectorOverlayVertex,
};

const MAX_CURVED_TURN_RAD: f32 = core::f32::consts::PI / 3.0;
const CURVED_LABEL_BYTE_BUDGET: usize = 256 * 1024;
const ROAD_LABEL_RGBA: [u8; 4] = [243, 212, 255, 255];
const WATER_LABEL_RGBA: [u8; 4] = [156, 228, 255, 255];
const LABEL_HALO_RGBA: [u8; 4] = [6, 18, 15, 235];

/// Combined PMTiles v3 / MVT 2.1 curved vector geometry and curved SDF label bundle.
#[derive(Clone, Debug, Default)]
pub struct CurvedOverlayBundle {
    pub vertices: Vec<VectorOverlayVertex>,
    pub indices: Vec<u32>,
    pub feature_count: usize,
    pub curved_label_quads: Vec<CurvedGlyphQuad>,
    pub sdf_glyph_instances: Vec<SdfGlyphInstanceGpu>,
    pub curved_label_count: usize,
    pub placed_point_labels: Vec<PlacedLabel>,
}

/// Extract the best human-readable feature name from an MVT 2.1 feature's properties/tags.
pub fn extract_mvt_feature_label(feat: &MvtFeature) -> Option<String> {
    for key in ["name", "name:en", "label", "ref"] {
        if let Some((_, val)) = feat.properties.iter().find(|(k, _)| k == key) {
            let s = val.to_display_string();
            if !s.trim().is_empty() {
                return Some(s.trim().to_string());
            }
        }
        if let Some((_, val)) = feat.tags.iter().find(|(k, _)| k == key) {
            if !val.trim().is_empty() {
                return Some(val.trim().to_string());
            }
        }
    }
    None
}

/// Lay out glyphs along a smooth polyline span using
/// `webizen_render::geo_viewport::layout_glyphs_along_centerline`.
///
/// If a full river or road polyline contains a hairpin turn exceeding `max_turn_angle_rad`,
/// scans contiguous sub-spans to place curved glyphs along the smoothest fitting segment
/// instead of emitting a flat uncurved box.
pub fn layout_curved_polyline_label(
    polyline_px: &[[f32; 2]],
    text: &str,
    glyph_advance_px: f32,
    glyph_height_px: f32,
    color_rgba8: u32,
    max_turn_angle_rad: f32,
    byte_budget: usize,
) -> Vec<CurvedGlyphQuad> {
    let trimmed = text.trim();
    if trimmed.is_empty() || polyline_px.len() < 2 {
        return Vec::new();
    }
    let reversed: Option<Vec<[f32; 2]>> =
        if polyline_px.last().unwrap()[0] < polyline_px.first().unwrap()[0] {
            Some(polyline_px.iter().rev().copied().collect())
        } else {
            None
        };
    let polyline_px = reversed.as_deref().unwrap_or(polyline_px);
    if let Ok(quads) = layout_glyphs_along_centerline(
        polyline_px,
        trimmed,
        glyph_advance_px,
        glyph_height_px,
        max_turn_angle_rad,
        color_rgba8,
        byte_budget,
    ) {
        return quads;
    }
    // Slide over contiguous sub-spans so hairpin bends elsewhere never force flat boxes.
    let needed_len = (trimmed.chars().count() as f32) * glyph_advance_px;
    let mut best: Option<(f32, Vec<CurvedGlyphQuad>)> = None;
    for start in 0..(polyline_px.len() - 1) {
        let mut accum = 0.0_f32;
        for end in (start + 1)..polyline_px.len() {
            let dx = polyline_px[end][0] - polyline_px[end - 1][0];
            let dy = polyline_px[end][1] - polyline_px[end - 1][1];
            accum += dx.hypot(dy);
            if accum < needed_len {
                continue;
            }
            match layout_glyphs_along_centerline(
                &polyline_px[start..=end],
                trimmed,
                glyph_advance_px,
                glyph_height_px,
                max_turn_angle_rad,
                color_rgba8,
                byte_budget,
            ) {
                Ok(quads) => {
                    let mid_dist = ((start + end) as f32 * 0.5
                        - (polyline_px.len() as f32 * 0.5))
                        .abs();
                    if best.as_ref().map(|(d, _)| mid_dist < *d).unwrap_or(true) {
                        best = Some((mid_dist, quads));
                    }
                    break;
                }
                Err(GeoLabelError::MaxCurvatureExceeded { .. }) => break,
                Err(_) => break,
            }
        }
    }
    best.map(|(_, q)| q).unwrap_or_default()
}

/// Lay out curved street/river/track labels and R-tree collision-resolved place labels
/// for any projected viewport via `webizen_render::geo_viewport`.
pub fn layout_wgs84_curved_labels_for_viewport(
    polylines: &[(&str, &[(f64, f64)], [u8; 4], f32)],
    points: &[LabelCandidate],
    viewport_wh_px: [f32; 2],
    project_fn: impl Fn(f64, f64) -> [f32; 2],
) -> (Vec<(Vec<CurvedGlyphQuad>, [u8; 4])>, Vec<PlacedLabel>) {
    let mut curved_groups = Vec::new();
    for &(label, wgs_pts, rgba, height_px) in polylines {
        if label.trim().is_empty() || wgs_pts.len() < 2 {
            continue;
        }
        let projected: Vec<[f32; 2]> = wgs_pts.iter().map(|&(la, lo)| project_fn(la, lo)).collect();
        let advance = (height_px * 0.68).max(4.5);
        let quads = layout_curved_polyline_label(
            &projected,
            label,
            advance,
            height_px,
            pack_rgba8_u32(rgba),
            MAX_CURVED_TURN_RAD,
            CURVED_LABEL_BYTE_BUDGET,
        );
        if !quads.is_empty() {
            curved_groups.push((quads, rgba));
        }
    }
    let placed = solve_screen_space_label_collisions(
        points,
        viewport_wh_px,
        4.0,
        CURVED_LABEL_BYTE_BUDGET,
    )
    .unwrap_or_default();
    (curved_groups, placed)
}

/// Decode a PMTiles v3 archive MVT tile via `locus-geospatial-codecs` and build curved
/// floating-origin ENU meshes plus curved SDF glyph labels and collision-resolved place labels.
#[allow(clippy::too_many_arguments)]
pub fn decode_pmtiles_v3_to_curved_overlays_and_labels(
    pmtiles_bytes: &[u8],
    z: u8,
    tx: u32,
    ty: u32,
    datum_lat: f64,
    datum_lon: f64,
    datum_alt_m: f64,
    floating_origin_enu: [f64; 3],
) -> Result<CurvedOverlayBundle, String> {
    let _hdr = parse_pmtiles_header(pmtiles_bytes)
        .ok_or_else(|| "Invalid PMTiles v3 header (< 127 B or wrong magic)".to_string())?;
    let pbf = read_pmtiles_tile(pmtiles_bytes, z, tx, ty)?
        .ok_or_else(|| format!("PMTiles v3 tile ({z}/{tx}/{ty}) not present in archive"))?;
    let mvt = decode_mvt_tile(&pbf)?;

    let mut bundle = CurvedOverlayBundle::default();
    let mut point_candidates: Vec<LabelCandidate> = Vec::new();
    let mut next_label_id = 1u32;

    for layer in &mvt.layers {
        let ext = layer.extent.max(1);
        let is_water = layer.name.contains("water");
        let is_bldg = layer.name.contains("building");
        for feat in &layer.features {
            let Some(geom) = &feat.geometry else { continue };
            let feat_label = extract_mvt_feature_label(feat);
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
                    let (kind, hw, fill, casing, label_rgba) = if is_water {
                        (
                            VectorFeatureKind::Waterway,
                            4.5,
                            [48, 128, 178, 235],
                            [24, 72, 108, 255],
                            WATER_LABEL_RGBA,
                        )
                    } else {
                        (
                            VectorFeatureKind::Road,
                            3.7,
                            [72, 74, 78, 255],
                            [164, 158, 146, 255],
                            ROAD_LABEL_RGBA,
                        )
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
                        let base = bundle.vertices.len() as u32;
                        bundle.vertices.extend(verts);
                        bundle.indices.extend(idxs.into_iter().map(|i| base + i));
                        bundle.feature_count += 1;
                    }
                    if let Some(name) = feat_label {
                        let line_xz: Vec<[f32; 2]> =
                            line_enu.iter().map(|p| [p[0], p[2]]).collect();
                        let quads = layout_curved_polyline_label(
                            &line_xz,
                            &name,
                            4.2,
                            6.5,
                            pack_rgba8_u32(label_rgba),
                            MAX_CURVED_TURN_RAD,
                            CURVED_LABEL_BYTE_BUDGET,
                        );
                        if !quads.is_empty() {
                            bundle.curved_label_count += 1;
                            bundle.curved_label_quads.extend(quads);
                        }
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
                        let base = bundle.vertices.len() as u32;
                        bundle.vertices.extend(verts);
                        bundle.indices.extend(idxs.into_iter().map(|i| base + i));
                        bundle.feature_count += 1;
                    }
                    if let Some(name) = feat_label {
                        let inv = 1.0 / ring_xz.len() as f32;
                        let cx = ring_xz.iter().map(|p| p[0]).sum::<f32>() * inv;
                        let cz = ring_xz.iter().map(|p| p[1]).sum::<f32>() * inv;
                        let half_w = (name.chars().count() as f32 * 3.4).max(16.0);
                        point_candidates.push(LabelCandidate {
                            id: next_label_id,
                            text: name,
                            anchor_px: [cx + 512.0, cz + 512.0],
                            bbox_half_px: [half_w, 7.0],
                            priority: 6.0,
                            allow_8_way_offset: true,
                        });
                        next_label_id += 1;
                    }
                }
                Geometry::Point(pt) => {
                    if let Some(name) = feat_label {
                        let (la, lo) = mvt_tile_point_to_wgs84(z, tx, ty, ext, pt.x, pt.y);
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
                        let half_w = (name.chars().count() as f32 * 3.6).max(18.0);
                        point_candidates.push(LabelCandidate {
                            id: next_label_id,
                            text: name,
                            anchor_px: [rel[0] + 512.0, rel[2] + 512.0],
                            bbox_half_px: [half_w, 8.0],
                            priority: 9.0,
                            allow_8_way_offset: true,
                        });
                        next_label_id += 1;
                    }
                }
                _ => {}
            }
        }
    }

    if !bundle.curved_label_quads.is_empty() {
        bundle.sdf_glyph_instances =
            pack_curved_glyph_quads_to_sdf_instances(&bundle.curved_label_quads, LABEL_HALO_RGBA);
    }
    if !point_candidates.is_empty() {
        bundle.placed_point_labels = solve_screen_space_label_collisions(
            &point_candidates,
            [1024.0, 1024.0],
            4.0,
            CURVED_LABEL_BYTE_BUDGET,
        )
        .unwrap_or_default();
    }
    Ok(bundle)
}

/// Compatibility entry point returning `(vertices, indices, feature_count)` for `geo_cdlod.rs`.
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
    let bundle = decode_pmtiles_v3_to_curved_overlays_and_labels(
        pmtiles_bytes,
        z,
        tx,
        ty,
        datum_lat,
        datum_lon,
        datum_alt_m,
        floating_origin_enu,
    )?;
    Ok((bundle.vertices, bundle.indices, bundle.feature_count))
}
