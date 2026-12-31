// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Vector GIS overlays, R-tree collision-resolved zone labels, and WGS84/GDA2020 explorer beacon.

use super::features::{feature_matches_filters, marker_color};
use super::labels::{draw_poly_fill_stroke, draw_secondary_labels};
use super::mercator::{live_explorer_wgs84, project_to_screen};
use super::types::{MapFeature, AUS_MAP};
use std::f64::consts::PI;
use web_sys::CanvasRenderingContext2d;
use webizen_render::geo_viewport::mvt_pmtiles_curved_labels::LabelCandidate;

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
    let mut zone_candidates: Vec<LabelCandidate> = Vec::new();
    let mut zone_label_meta: Vec<(u32, String, bool)> = Vec::new();
    let mut next_lbl_id = 1u32;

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
                ctx.set_fill_style_str("rgba(46, 178, 96, 0.12)");
                ctx.fill();
                ctx.set_stroke_style_str("rgba(72, 208, 120, 0.50)");
                ctx.set_line_width(1.25);
                ctx.stroke();
            }
        });
    }

    if p.layer_hydro {
        AUS_MAP.with(|m| {
            let st = m.borrow();
            for river in &st.vector_data.river_polylines {
                draw_poly_fill_stroke(
                    ctx,
                    &river.points,
                    p.center_lat,
                    p.center_lon,
                    p.zoom,
                    p.css_w,
                    p.css_h,
                    None,
                    Some((
                        "rgba(18, 128, 214, 0.86)",
                        if river.name == "Cotter River" { 2.8 } else { 2.1 },
                    )),
                );
            }
        });
    }

    if p.layer_corridors {
        AUS_MAP.with(|m| {
            let st = m.borrow();
            for road in &st.vector_data.highway_corridors {
                draw_poly_fill_stroke(
                    ctx,
                    &road.points,
                    p.center_lat,
                    p.center_lon,
                    p.zoom,
                    p.css_w,
                    p.css_h,
                    None,
                    Some(("rgba(198, 92, 232, 0.78)", 2.0)),
                );
            }
        });
    }

    if p.layer_history {
        let _ = ctx.set_line_dash(&js_sys::Array::of2(&6.0.into(), &4.0.into()));
        AUS_MAP.with(|m| {
            let st = m.borrow();
            for track in &st.vector_data.history_1834_tracks {
                draw_poly_fill_stroke(
                    ctx,
                    &track.points,
                    p.center_lat,
                    p.center_lon,
                    p.zoom,
                    p.css_w,
                    p.css_h,
                    None,
                    Some(("#e8712a", 2.6)),
                );
            }
        });
        let _ = ctx.set_line_dash(&js_sys::Array::new());
    }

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
                            maxlat, minlon, p.center_lat, p.center_lon, p.zoom, p.css_w, p.css_h,
                        );
                        let (x2, y2) = project_to_screen(
                            minlat, maxlon, p.center_lat, p.center_lon, p.zoom, p.css_w, p.css_h,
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
                    f.lat, f.lon, p.center_lat, p.center_lon, p.zoom, p.css_w, p.css_h,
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
                    || (f.priority >= 96 && p.zoom >= 3.2)
                    || (f.priority >= 82 && p.zoom >= 6.0)
                    || p.zoom >= 9.5;
                if show_lbl {
                    let short = if f.title.chars().count() > 30 && !is_sel && !is_hov {
                        let s: String = f.title.chars().take(28).collect();
                        format!("{s}…")
                    } else {
                        f.title.clone()
                    };
                    let half_w = (short.chars().count() as f32 * 3.9 + 8.0).max(28.0);
                    let in_sel_card =
                        !is_sel && p.selected_id.is_some() && sx < 510.0 && sy > p.css_h - 210.0;
                    if !in_sel_card {
                        zone_candidates.push(LabelCandidate {
                            id: next_lbl_id,
                            text: short.clone(),
                            anchor_px: [sx as f32, (sy - r - 4.0) as f32],
                            bbox_half_px: [half_w, 10.5],
                            priority: if is_sel {
                                1000.0
                            } else if is_hov {
                                950.0
                            } else {
                                f.priority as f32
                            },
                            allow_8_way_offset: true,
                        });
                        zone_label_meta.push((next_lbl_id, short, is_sel));
                        next_lbl_id += 1;
                    }
                }
            }
        });
    }

    draw_secondary_labels(ctx, p, zone_candidates, zone_label_meta, next_lbl_id);

    // Live 3D Explorer Beacon (real WGS84/GDA2020 ellipsoidal coordinate).
    let (exp_lat, exp_lon, exp_yaw) = live_explorer_wgs84();
    let (ex, ey) = project_to_screen(
        exp_lat, exp_lon, p.center_lat, p.center_lon, p.zoom, p.css_w, p.css_h,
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
