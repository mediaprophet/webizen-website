// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unified viewport overlay painter (no green-polygon lock), curved-label HUD telemetry, and hit-testing.

use super::features::feature_matches_filters;
use super::labels::draw_poly_fill_stroke;
use super::mercator::project_to_screen;
use super::overlays::{draw_gis_overlays, OverlayDrawParams};
use super::tile_fetcher::draw_slippy_tiles;
use super::types::{BaseMapStyle, AUS_MAP};
use crate::runtime::world_grid::open_earth_viewport::open_earth_telemetry;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

pub(super) fn schedule_redraw() {
    redraw_canvas();
}

pub(super) fn redraw_canvas() {
    let d = super::super::doc();
    let Some(canvas_el) = d
        .get_element_by_id("native-aus-map-canvas")
        .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
    else {
        return;
    };
    let is_open = AUS_MAP.with(|m| m.borrow().open);
    if !is_open {
        return;
    }

    let rect = canvas_el.get_bounding_client_rect();
    let css_w = rect.width().max(320.0);
    let css_h = rect.height().max(260.0);
    let dpr = web_sys::window()
        .map(|w| w.device_pixel_ratio().clamp(1.0, 2.0))
        .unwrap_or(1.0);
    let px_w = (css_w * dpr).round() as u32;
    let px_h = (css_h * dpr).round() as u32;
    if canvas_el.width() != px_w || canvas_el.height() != px_h {
        canvas_el.set_width(px_w);
        canvas_el.set_height(px_h);
    }

    let Ok(Some(ctx_obj)) = canvas_el.get_context("2d") else {
        return;
    };
    let Ok(ctx) = ctx_obj.dyn_into::<CanvasRenderingContext2d>() else {
        return;
    };
    let _ = ctx.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);

    // Deep ellipsoidal space-ocean backdrop (zero hardcoded green Australia polygon fill).
    ctx.set_fill_style_str("#091926");
    ctx.fill_rect(0.0, 0.0, css_w, css_h);

    let vp = open_earth_telemetry();
    let (
        base_style,
        layer_zones,
        layer_hydro,
        layer_corridors,
        layer_biomes,
        layer_history,
        layer_civics,
        era_filter,
        search_lower,
        hovered_id,
        selected_id,
    ) = AUS_MAP.with(|m| {
        let mut st = m.borrow_mut();
        st.tick = st.tick.wrapping_add(1);
        (
            st.base_style,
            st.layer_zones,
            st.layer_hydro,
            st.layer_corridors,
            st.layer_biomes,
            st.layer_history,
            st.layer_civics,
            st.era_filter.clone(),
            st.search_query.trim().to_ascii_lowercase(),
            st.hovered_id.clone(),
            st.selected_id.clone(),
        )
    });

    // Global Web Mercator slippy raster tiles (`z0..z20`) + adaptive WGS84/GDA2020 graticule.
    draw_slippy_tiles(&ctx, base_style, vp.lat, vp.lon, vp.zoom, css_w, css_h);

    // Vector coastlines and state borders drawn across all zoom levels (subtle hairline strokes, zero green fill).
    AUS_MAP.with(|m| {
        let st = m.borrow();
        if !st.vector_data.aus_mainland_coast.is_empty() {
            draw_poly_fill_stroke(
                &ctx,
                &st.vector_data.aus_mainland_coast,
                vp.lat,
                vp.lon,
                vp.zoom,
                css_w,
                css_h,
                None,
                Some(("rgba(128, 208, 212, 0.62)", 1.35)),
            );
        }
        if !st.vector_data.tas_coast.is_empty() {
            draw_poly_fill_stroke(
                &ctx,
                &st.vector_data.tas_coast,
                vp.lat,
                vp.lon,
                vp.zoom,
                css_w,
                css_h,
                None,
                Some(("rgba(128, 208, 212, 0.62)", 1.35)),
            );
        }
        for border in &st.vector_data.state_borders {
            draw_poly_fill_stroke(
                &ctx,
                border,
                vp.lat,
                vp.lon,
                vp.zoom,
                css_w,
                css_h,
                None,
                Some(("rgba(142, 198, 218, 0.34)", 0.95)),
            );
        }
    });

    draw_gis_overlays(
        &ctx,
        &OverlayDrawParams {
            center_lat: vp.lat,
            center_lon: vp.lon,
            zoom: vp.zoom,
            css_w,
            css_h,
            layer_zones,
            layer_hydro,
            layer_corridors,
            layer_biomes,
            layer_history,
            layer_civics,
            era_filter: &era_filter,
            search_lower: &search_lower,
            hovered_id: hovered_id.as_deref(),
            selected_id: selected_id.as_deref(),
        },
    );

    let updated = open_earth_telemetry();
    update_bottom_telemetry(updated.lat, updated.lon, updated.zoom, base_style);
}

pub(super) fn update_bottom_telemetry(
    center_lat: f64,
    center_lon: f64,
    zoom: f64,
    style: BaseMapStyle,
) {
    let vp = open_earth_telemetry();
    let (clat, clon) = AUS_MAP.with(|m| {
        let st = m.borrow();
        (
            st.cursor_lat.unwrap_or(center_lat),
            st.cursor_lon.unwrap_or(center_lon),
        )
    });
    super::super::ui::set_text_if_present(
        "native-aus-map-coords",
        &format!(
            "{} {:.4}°, {:.4}° · z{:.1} · tilt {:.0}° · alt {:.0} m · {} · {} curved labels",
            vp.ellipsoid,
            clat,
            clon,
            zoom,
            vp.tilt_deg,
            vp.altitude_m,
            vp.projection_mode,
            vp.curved_label_count
        ),
    );
    let meters_per_px = (156_543.03392 * center_lat.to_radians().cos().abs().max(0.15))
        / 2.0_f64.powf(zoom);
    let bar_m = meters_per_px * 96.0;
    let scale_lbl = if bar_m >= 1000.0 {
        format!("{:.0} km", (bar_m / 1000.0).max(1.0))
    } else {
        format!("{:.0} m", (bar_m / 10.0).round().max(1.0) * 10.0)
    };
    super::super::ui::set_text_if_present("native-aus-map-scale", &scale_lbl);
    super::super::ui::set_text_if_present("native-aus-map-attrib", style.attribution());
}

pub(super) fn hit_test_feature(sx: f64, sy: f64, css_w: f64, css_h: f64) -> Option<String> {
    let vp = open_earth_telemetry();
    AUS_MAP.with(|m| {
        let st = m.borrow();
        let q = st.search_query.trim().to_ascii_lowercase();
        let mut best: Option<(String, f64)> = None;
        for f in &st.features {
            let visible = if f.category == "history_1834" {
                st.layer_history
            } else {
                st.layer_zones
            };
            if !visible || !feature_matches_filters(f, &st.era_filter, &q) {
                continue;
            }
            let (fx, fy) = project_to_screen(f.lat, f.lon, vp.lat, vp.lon, vp.zoom, css_w, css_h);
            let d = (fx - sx).hypot(fy - sy);
            if d <= 14.0 && best.as_ref().map(|b| d < b.1).unwrap_or(true) {
                best = Some((f.id.clone(), d));
            }
        }
        best.map(|(id, _)| id)
    })
}
