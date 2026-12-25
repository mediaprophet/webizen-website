//! Vector GIS overlays, zone markers, and live 3D explorer beacon rendering.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::features::{feature_matches_filters, marker_color};
use super::features_data::{HIGHWAY_CORRIDORS, HISTORY_1834_TRACKS, RIVER_POLYLINES};
use super::labels::{claim_label, draw_halo_label, draw_poly_fill_stroke, draw_secondary_labels};
use super::mercator::{live_explorer_wgs84, project_to_screen};
use super::types::{MapFeature, AUS_MAP};
use std::f64::consts::PI;
use web_sys::CanvasRenderingContext2d;

pub(super) struct OverlayDrawParams<'a> {
    pub center_lat: f64,
    pub center_lon: f64,
    pub zoom: f64,
    pub css_w: f64,
    pub css_h: f64,
    pub layer_zones: bool,
    pub layer_hydro: bool,
    pub layer_corridors: bool,
    pub layer_biomes: bool,
    pub layer_history: bool,
    pub layer_civics: bool,
    pub era_filter: &'a str,
    pub search_lower: &'a str,
    pub hovered_id: Option<&'a str>,
    pub selected_id: Option<&'a str>,
}

pub(super) fn draw_gis_overlays(ctx: &CanvasRenderingContext2d, p: &OverlayDrawParams<'_>) {
    let mut occupied_labels: Vec<(f64, f64)> = Vec::new();

    // 4. Layer: 7 Natural Bioregions (geometry first; labels decluttered at zoom >= 5.2)
    if p.layer_biomes {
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
                let radius_px = (18.0 * 2.0_f64.powf((p.zoom - 4.5) * 0.45)).clamp(16.0, 110.0);
                if sx < -radius_px
                    || sy < -radius_px
                    || sx > p.css_w + radius_px
                    || sy > p.css_h + radius_px
                {
                    continue;
                }
                ctx.begin_path();
                let _ = ctx.arc(sx, sy, radius_px, 0.0, PI * 2.0);
                ctx.set_fill_style_str("rgba(46, 178, 96, 0.14)");
                ctx.fill();
                ctx.set_stroke_style_str("rgba(72, 208, 120, 0.55)");
                ctx.set_line_width(1.3);
                ctx.stroke();
            }
        });
    }

    // 5. Layer: Catchments & Rivers
    if p.layer_hydro {
        for (name, pts) in RIVER_POLYLINES {
            draw_poly_fill_stroke(
                ctx,
                pts,
                p.center_lat,
                p.center_lon,
                p.zoom,
                p.css_w,
                p.css_h,
                None,
                Some((
                    "rgba(18, 128, 214, 0.86)",
                    if *name == "Cotter River" { 2.8 } else { 2.1 },
                )),
            );
        }
    }

    // 6. Layer: Highway Corridors
    if p.layer_corridors {
        for (name, pts) in HIGHWAY_CORRIDORS {
            let _ = name;
            draw_poly_fill_stroke(
                ctx,
                pts,
                p.center_lat,
                p.center_lon,
                p.zoom,
                p.css_w,
                p.css_h,
                None,
                Some(("rgba(198, 92, 232, 0.78)", 2.0)),
            );
        }
    }

    // 7. Layer: 1834–1866 Historical Survey Routes
    if p.layer_history {
        let _ = ctx.set_line_dash(&js_sys::Array::of2(&6.0.into(), &4.0.into()));
        for (_name, pts) in HISTORY_1834_TRACKS {
            draw_poly_fill_stroke(
                ctx,
                pts,
                p.center_lat,
                p.center_lon,
                p.zoom,
                p.css_w,
                p.css_h,
                None,
                Some(("#e8712a", 2.6)),
            );
        }
        let _ = ctx.set_line_dash(&js_sys::Array::new());
    }

    // 8. Layer: 150 Webizen Spatial Zones & Surveyed OSM Bounds (drawn & claimed first!)
    if p.layer_zones || p.layer_history {
        AUS_MAP.with(|m| {
            let st = m.borrow();
            let mut sorted: Vec<&MapFeature> = st
                .features
                .iter()
                .filter(|f| {
                    if f.category == "history_1834" {
                        p.layer_history
                    } else {
                        p.layer_zones
                    }
                })
                .filter(|f| feature_matches_filters(f, p.era_filter, p.search_lower))
                .collect();
            sorted.sort_by(|a, b| b.priority.cmp(&a.priority));

            if p.zoom >= 11.2 {
                for f in &sorted {
                    if let Some((minlat, minlon, maxlat, maxlon)) = f.bounds {
                        let (x1, y1) = project_to_screen(
                            maxlat,
                            minlon,
                            p.center_lat,
                            p.center_lon,
                            p.zoom,
                            p.css_w,
                            p.css_h,
                        );
                        let (x2, y2) = project_to_screen(
                            minlat,
                            maxlon,
                            p.center_lat,
                            p.center_lon,
                            p.zoom,
                            p.css_w,
                            p.css_h,
                        );
                        let bw = (x2 - x1).abs().max(6.0);
                        let bh = (y2 - y1).abs().max(6.0);
                        if x2 >= 0.0 && y2 >= 0.0 && x1 <= p.css_w && y1 <= p.css_h {
                            ctx.set_fill_style_str("rgba(45, 206, 152, 0.16)");
                            ctx.fill_rect(x1.min(x2), y1.min(y2), bw, bh);
                            ctx.set_stroke_style_str("rgba(22, 168, 122, 0.88)");
                            ctx.set_line_width(1.6);
                            ctx.stroke_rect(x1.min(x2), y1.min(y2), bw, bh);
                        }
                    }
                }
            }

            for f in &sorted {
                let (sx, sy) = project_to_screen(
                    f.lat,
                    f.lon,
                    p.center_lat,
                    p.center_lon,
                    p.zoom,
                    p.css_w,
                    p.css_h,
                );
                if sx < -20.0 || sy < -20.0 || sx > p.css_w + 20.0 || sy > p.css_h + 20.0 {
                    continue;
                }
                let is_sel = p.selected_id == Some(f.id.as_str());
                let is_hov = p.hovered_id == Some(f.id.as_str());
                let (fill_c, ring_c) = marker_color(&f.category);
                let r = if is_sel {
                    8.0
                } else if is_hov {
                    7.0
                } else if f.priority >= 90 {
                    6.0
                } else {
                    4.6
                };

                if is_sel || is_hov {
                    ctx.begin_path();
                    let _ = ctx.arc(sx, sy, r + 4.5, 0.0, PI * 2.0);
                    ctx.set_fill_style_str("rgba(255, 224, 130, 0.34)");
                    ctx.fill();
                }

                ctx.begin_path();
                let _ = ctx.arc(sx, sy, r, 0.0, PI * 2.0);
                ctx.set_fill_style_str(fill_c);
                ctx.fill();
                ctx.set_stroke_style_str(if is_sel { "#ffffff" } else { ring_c });
                ctx.set_line_width(if is_sel { 2.2 } else { 1.4 });
                ctx.stroke();

                let show_lbl = is_sel
                    || is_hov
                    || (f.priority >= 96 && p.zoom >= 4.2)
                    || (f.priority >= 82 && p.zoom >= 6.5)
                    || p.zoom >= 9.8;
                if show_lbl {
                    let ly = sy - r - 6.0;
                    let can_draw = claim_label(
                        &mut occupied_labels,
                        p.css_w,
                        p.css_h,
                        sx,
                        ly,
                        148.0,
                        22.0,
                        is_sel || is_hov,
                    );
                    if can_draw {
                        let short = if f.title.chars().count() > 30 && !is_sel && !is_hov {
                            let s: String = f.title.chars().take(28).collect();
                            format!("{s}…")
                        } else {
                            f.title.clone()
                        };
                        draw_halo_label(
                            ctx,
                            &short,
                            sx,
                            ly,
                            if is_sel {
                                "700 11.5px system-ui, sans-serif"
                            } else {
                                "600 10.5px system-ui, sans-serif"
                            },
                            "#ffffff",
                        );
                    }
                }
            }
        });
    }

    draw_secondary_labels(ctx, p, &mut occupied_labels);

    // 10. Live 3D Explorer Beacon
    let (exp_lat, exp_lon, exp_yaw) = live_explorer_wgs84();
    let (ex, ey) = project_to_screen(
        exp_lat,
        exp_lon,
        p.center_lat,
        p.center_lon,
        p.zoom,
        p.css_w,
        p.css_h,
    );
    if ex >= -24.0 && ey >= -24.0 && ex <= p.css_w + 24.0 && ey <= p.css_h + 24.0 {
        let _ = ctx.save();
        let _ = ctx.translate(ex, ey);
        let _ = ctx.rotate(-exp_yaw);
        ctx.begin_path();
        ctx.move_to(0.0, -10.5);
        ctx.line_to(6.5, 6.5);
        ctx.line_to(0.0, 3.0);
        ctx.line_to(-6.5, 6.5);
        ctx.close_path();
        ctx.set_fill_style_str("#39f3ff");
        ctx.fill();
        ctx.set_stroke_style_str("#041920");
        ctx.set_line_width(1.6);
        ctx.stroke();
        let _ = ctx.restore();
    }
}
