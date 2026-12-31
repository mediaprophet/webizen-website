// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Curved vector labels (rivers, highways, survey routes) and R-tree collision-resolved
//! secondary labels routed through `webizen_render::geo_viewport::mvt_pmtiles_curved_labels`.

use super::mercator::project_to_screen;
use super::overlays::OverlayDrawParams;
use super::types::AUS_MAP;
use crate::runtime::world_grid::geo_vectors::layout_wgs84_curved_labels_for_viewport;
use crate::runtime::world_grid::open_earth_viewport::open_earth_set_curved_label_counts;
use webizen_render::geo_viewport::mvt_pmtiles_curved_labels::{
    solve_screen_space_label_collisions, CurvedGlyphQuad, LabelCandidate,
};

const UNIFIED_LABEL_BYTE_BUDGET: usize = 384 * 1024;
use web_sys::CanvasRenderingContext2d;

/// Draw a single curved-label glyph quad rotated along the polyline tangent.
fn draw_curved_glyph_quad(
    ctx: &CanvasRenderingContext2d,
    q: &CurvedGlyphQuad,
    font: &str,
    fill_css: &str,
) {
    let Some(ch) = char::from_u32(q.codepoint) else {
        return;
    };
    let mut buf = [0u8; 4];
    let glyph = ch.encode_utf8(&mut buf);
    let angle = q.cos_sin_angle[1].atan2(q.cos_sin_angle[0]) as f64;
    ctx.save();
    let _ = ctx.translate(q.center_px[0] as f64, q.center_px[1] as f64);
    let _ = ctx.rotate(angle);
    ctx.set_font(font);
    ctx.set_text_align("center");
    ctx.set_text_baseline("middle");
    ctx.set_stroke_style_str("rgba(6, 18, 15, 0.92)");
    ctx.set_line_width(3.0);
    let _ = ctx.stroke_text(glyph, 0.0, 0.0);
    ctx.set_fill_style_str(fill_css);
    let _ = ctx.fill_text(glyph, 0.0, 0.0);
    ctx.restore();
}

/// Lay out & render curved street/river/track labels and one unified R-tree collision-resolved
/// pass covering zone, custodial Country, and biome labels, updating live label telemetry.
pub(super) fn draw_secondary_labels(
    ctx: &CanvasRenderingContext2d,
    p: &OverlayDrawParams<'_>,
    zone_candidates: Vec<LabelCandidate>,
    zone_label_meta: Vec<(u32, String, bool)>,
    mut next_id: u32,
) {
    let mut poly_owned: Vec<(String, Vec<(f64, f64)>, [u8; 4], f32, &'static str, &'static str)> =
        Vec::new();
    let mut all_candidates: Vec<LabelCandidate> = zone_candidates;
    let mut pt_meta: Vec<(u32, String, &'static str, &'static str)> = zone_label_meta
        .into_iter()
        .map(|(id, txt, is_sel)| {
            let font = if is_sel {
                "700 11.5px system-ui, sans-serif"
            } else {
                "600 10.5px system-ui, sans-serif"
            };
            (id, txt, font, "#ffffff")
        })
        .collect();

    AUS_MAP.with(|m| {
        let st = m.borrow();
        if p.layer_history && p.zoom >= 5.6 {
            for track in &st.vector_data.history_1834_tracks {
                if track.points.len() >= 2 {
                    poly_owned.push((
                        track.name.clone(),
                        track.points.clone(),
                        [255, 214, 168, 255],
                        10.5,
                        "700 10.5px Georgia, serif",
                        "#ffd6a8",
                    ));
                }
            }
        }
        if p.layer_hydro && p.zoom >= 5.0 {
            for river in &st.vector_data.river_polylines {
                if river.points.len() >= 2 {
                    poly_owned.push((
                        river.name.clone(),
                        river.points.clone(),
                        [156, 228, 255, 255],
                        10.0,
                        "600 10px system-ui, sans-serif",
                        "#9ce4ff",
                    ));
                }
            }
        }
        if p.layer_corridors && p.zoom >= 5.4 {
            for road in &st.vector_data.highway_corridors {
                if road.points.len() >= 2 {
                    poly_owned.push((
                        road.name.clone(),
                        road.points.clone(),
                        [243, 212, 255, 255],
                        9.5,
                        "700 9.5px system-ui, sans-serif",
                        "#f3d4ff",
                    ));
                }
            }
        }
        if p.layer_civics && p.zoom >= 4.2 {
            for item in &st.vector_data.custodial_country_labels {
                let (sx, sy) = project_to_screen(
                    item.lat, item.lon, p.center_lat, p.center_lon, p.zoom, p.css_w, p.css_h,
                );
                if p.selected_id.is_some() && sx < 510.0 && sy > p.css_h - 210.0 {
                    continue;
                }
                let half_w = (item.label.chars().count() as f32 * 4.2 + 8.0).max(32.0);
                all_candidates.push(LabelCandidate {
                    id: next_id,
                    text: item.label.clone(),
                    anchor_px: [sx as f32, sy as f32],
                    bbox_half_px: [half_w, 10.5],
                    priority: 7.5,
                    allow_8_way_offset: true,
                });
                pt_meta.push((next_id, item.label.clone(), "italic 700 11px Georgia, serif", "#ffe9a6"));
                next_id += 1;
            }
        }
        if p.layer_biomes && p.zoom >= 5.0 && p.zoom <= 12.5 {
            for b in &st.biomes {
                let (sx, sy) = project_to_screen(
                    b.wgs84_anchor.lat_deg,
                    b.wgs84_anchor.lon_deg,
                    p.center_lat,
                    p.center_lon,
                    p.zoom,
                    p.css_w,
                    p.css_h,
                );
                if p.selected_id.is_some() && sx < 510.0 && sy > p.css_h - 210.0 {
                    continue;
                }
                let half_w = (b.name.chars().count() as f32 * 3.9 + 8.0).max(28.0);
                all_candidates.push(LabelCandidate {
                    id: next_id,
                    text: b.name.clone(),
                    anchor_px: [sx as f32, (sy - 14.0) as f32],
                    bbox_half_px: [half_w, 9.5],
                    priority: 6.5,
                    allow_8_way_offset: true,
                });
                pt_meta.push((next_id, b.name.clone(), "600 10.5px system-ui, sans-serif", "#d8ffe2"));
                next_id += 1;
            }
        }
    });

    let poly_refs: Vec<(&str, &[(f64, f64)], [u8; 4], f32)> = poly_owned
        .iter()
        .map(|(n, pts, rgba, h, _, _)| (n.as_str(), pts.as_slice(), *rgba, *h))
        .collect();
    let (curved_groups, _) = layout_wgs84_curved_labels_for_viewport(
        &poly_refs,
        &[],
        [p.css_w as f32, p.css_h as f32],
        |la, lo| {
            let (sx, sy) = project_to_screen(
                la, lo, p.center_lat, p.center_lon, p.zoom, p.css_w, p.css_h,
            );
            [sx as f32, sy as f32]
        },
    );
    let placed_pts = solve_screen_space_label_collisions(
        &all_candidates,
        [p.css_w as f32, p.css_h as f32],
        6.0,
        UNIFIED_LABEL_BYTE_BUDGET,
    )
    .unwrap_or_default();

    let placed_boxes: Vec<([f32; 2], [f32; 2])> = placed_pts
        .iter()
        .filter_map(|pl| {
            all_candidates
                .iter()
                .find(|c| c.id == pl.id)
                .map(|c| (pl.final_center_px, c.bbox_half_px))
        })
        .collect();
    let mut drawn_quad_centers: Vec<[f32; 2]> = Vec::new();
    let mut accepted_groups = 0usize;
    let mut total_quads = 0usize;
    for (quads, rgba) in curved_groups.iter() {
        let mut blocked_hits = 0usize;
        let mut overlaps_prev = false;
        for q in quads {
            let [qx, qy] = q.center_px;
            let in_card =
                p.selected_id.is_some() && qx < 515.0 && qy > p.css_h as f32 - 215.0;
            let in_pt = placed_boxes.iter().any(|(center, half)| {
                (qx - center[0]).abs() <= half[0] + 7.0 && (qy - center[1]).abs() <= half[1] + 6.0
            });
            if in_card || in_pt {
                blocked_hits += 1;
            }
            if drawn_quad_centers
                .iter()
                .any(|c| (qx - c[0]).abs() < 11.0 && (qy - c[1]).abs() < 11.0)
            {
                overlaps_prev = true;
            }
        }
        if blocked_hits >= 2 || overlaps_prev {
            continue;
        }
        let (font, fill_css) = poly_owned
            .iter()
            .find(|(_, _, c, _, _, _)| c == rgba)
            .map(|(_, _, _, _, f, s)| (*f, *s))
            .unwrap_or(("600 10px system-ui, sans-serif", "#f0f4f8"));
        for q in quads {
            draw_curved_glyph_quad(ctx, q, font, fill_css);
            drawn_quad_centers.push(q.center_px);
        }
        accepted_groups += 1;
        total_quads += quads.len();
    }

    for placed in &placed_pts {
        if let Some((_, text_str, font, fill_css)) =
            pt_meta.iter().find(|(id, _, _, _)| *id == placed.id)
        {
            draw_halo_label(
                ctx,
                text_str,
                placed.final_center_px[0] as f64,
                placed.final_center_px[1] as f64,
                font,
                fill_css,
            );
        }
    }

    open_earth_set_curved_label_counts(accepted_groups, total_quads, placed_pts.len());
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_poly_fill_stroke(
    ctx: &CanvasRenderingContext2d,
    pts: &[(f64, f64)],
    center_lat: f64,
    center_lon: f64,
    zoom: f64,
    w: f64,
    h: f64,
    fill: Option<&str>,
    stroke: Option<(&str, f64)>,
) {
    if pts.len() < 2 {
        return;
    }
    ctx.begin_path();
    for (i, (lat, lon)) in pts.iter().enumerate() {
        let (sx, sy) = project_to_screen(*lat, *lon, center_lat, center_lon, zoom, w, h);
        if i == 0 {
            ctx.move_to(sx, sy);
        } else {
            ctx.line_to(sx, sy);
        }
    }
    if let Some(f) = fill {
        ctx.close_path();
        ctx.set_fill_style_str(f);
        ctx.fill();
    }
    if let Some((sc, lw)) = stroke {
        ctx.set_stroke_style_str(sc);
        ctx.set_line_width(lw);
        ctx.stroke();
    }
}

pub(super) fn draw_halo_label(
    ctx: &CanvasRenderingContext2d,
    text_str: &str,
    x: f64,
    y: f64,
    font: &str,
    fill: &str,
) {
    ctx.set_font(font);
    ctx.set_text_align("center");
    ctx.set_stroke_style_str("rgba(6, 18, 15, 0.92)");
    ctx.set_line_width(3.2);
    let _ = ctx.stroke_text(text_str, x, y);
    ctx.set_fill_style_str(fill);
    let _ = ctx.fill_text(text_str, x, y);
}
