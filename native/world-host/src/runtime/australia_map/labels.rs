//! Decluttered secondary GIS labels, polyline fill/stroke, and halo text rendering.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::features_data::{
    CUSTODIAL_COUNTRY_LABELS, HIGHWAY_CORRIDORS, HISTORY_1834_TRACKS, RIVER_POLYLINES,
};
use super::mercator::project_to_screen;
use super::overlays::OverlayDrawParams;
use super::types::AUS_MAP;
use web_sys::CanvasRenderingContext2d;

pub(super) fn claim_label(
    occ: &mut Vec<(f64, f64)>,
    css_w: f64,
    css_h: f64,
    lx: f64,
    ly: f64,
    min_dx: f64,
    min_dy: f64,
    force: bool,
) -> bool {
    if !force {
        if lx < 36.0 || ly < 18.0 || lx > css_w - 36.0 || ly > css_h - 32.0 {
            return false;
        }
        if occ
            .iter()
            .any(|(ox, oy)| (ox - lx).abs() < min_dx && (oy - ly).abs() < min_dy)
        {
            return false;
        }
    }
    occ.push((lx, ly));
    true
}

pub(super) fn draw_secondary_labels(
    ctx: &CanvasRenderingContext2d,
    p: &OverlayDrawParams<'_>,
    occupied_labels: &mut Vec<(f64, f64)>,
) {
    // 9. Decluttered Secondary Overlay Labels (Custodial Country, Bioregions, Rivers, Highways, History)
    if p.layer_civics && p.zoom >= 4.8 {
        for (label, lat, lon) in CUSTODIAL_COUNTRY_LABELS {
            let (sx, sy) = project_to_screen(
                *lat,
                *lon,
                p.center_lat,
                p.center_lon,
                p.zoom,
                p.css_w,
                p.css_h,
            );
            if claim_label(occupied_labels, p.css_w, p.css_h, sx, sy, 152.0, 22.0, false) {
                draw_halo_label(
                    ctx,
                    label,
                    sx,
                    sy,
                    "italic 700 11px Georgia, serif",
                    "#ffe9a6",
                );
            }
        }
    }
    if p.layer_biomes && p.zoom >= 5.2 && p.zoom <= 11.5 {
        AUS_MAP.with(|m| {
            let st = m.borrow();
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
                let ly = sy - 14.0;
                if claim_label(occupied_labels, p.css_w, p.css_h, sx, ly, 160.0, 22.0, false) {
                    draw_halo_label(
                        ctx,
                        &b.name,
                        sx,
                        ly,
                        "600 10.5px system-ui, sans-serif",
                        "#d8ffe2",
                    );
                }
            }
        });
    }
    if p.layer_history && p.zoom >= 6.4 {
        for (name, pts) in HISTORY_1834_TRACKS {
            let mid = pts[pts.len() / 2];
            let (mx, my) = project_to_screen(
                mid.0,
                mid.1,
                p.center_lat,
                p.center_lon,
                p.zoom,
                p.css_w,
                p.css_h,
            );
            if claim_label(
                occupied_labels,
                p.css_w,
                p.css_h,
                mx,
                my - 8.0,
                150.0,
                20.0,
                false,
            ) {
                draw_halo_label(
                    ctx,
                    name,
                    mx,
                    my - 8.0,
                    "700 10.5px Georgia, serif",
                    "#ffd6a8",
                );
            }
        }
    }
    if p.layer_hydro && p.zoom >= 5.8 {
        for (name, pts) in RIVER_POLYLINES {
            let mid = pts[pts.len() / 2];
            let (mx, my) = project_to_screen(
                mid.0,
                mid.1,
                p.center_lat,
                p.center_lon,
                p.zoom,
                p.css_w,
                p.css_h,
            );
            if claim_label(
                occupied_labels,
                p.css_w,
                p.css_h,
                mx,
                my - 6.0,
                136.0,
                20.0,
                false,
            ) {
                draw_halo_label(
                    ctx,
                    name,
                    mx,
                    my - 6.0,
                    "600 10px system-ui, sans-serif",
                    "#9ce4ff",
                );
            }
        }
    }
    if p.layer_corridors && p.zoom >= 6.5 {
        for (name, pts) in HIGHWAY_CORRIDORS {
            let mid = pts[pts.len() / 2];
            let (mx, my) = project_to_screen(
                mid.0,
                mid.1,
                p.center_lat,
                p.center_lon,
                p.zoom,
                p.css_w,
                p.css_h,
            );
            if claim_label(
                occupied_labels,
                p.css_w,
                p.css_h,
                mx,
                my + 11.0,
                140.0,
                20.0,
                false,
            ) {
                draw_halo_label(
                    ctx,
                    name,
                    mx,
                    my + 11.0,
                    "700 9.5px system-ui, sans-serif",
                    "#f3d4ff",
                );
            }
        }
    }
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
