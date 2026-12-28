// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Web Mercator slippy tile LRU fetcher, leak-free closure ownership, parent-quadrant
//! fallback, and embedded low-res offline Australian coastline/graticule vector fallback.

use super::canvas_painter::schedule_redraw;
use super::features_data::{AUS_MAINLAND_COAST, STATE_BORDERS, TAS_COAST};
use super::labels::draw_poly_fill_stroke;
use super::mercator::{lat_to_world_y, lon_to_world_x, project_to_screen};
use super::types::{BaseMapStyle, TileEntry, AUS_MAP, MAX_CACHED_TILES};
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{CanvasRenderingContext2d, HtmlImageElement};

const OFFLINE_FAILURE_THRESHOLD: u32 = 3;

pub(super) fn should_trip_offline_fallback(consecutive_failures: u32) -> bool {
    consecutive_failures >= OFFLINE_FAILURE_THRESHOLD
}

pub(super) fn select_lru_eviction_key<'a>(
    entries: impl Iterator<Item = (&'a String, u64)>,
) -> Option<String> {
    entries.min_by_key(|(_, tick)| *tick).map(|(k, _)| k.clone())
}

fn draw_offline_australia_fallback(
    ctx: &CanvasRenderingContext2d,
    center_lat: f64,
    center_lon: f64,
    zoom: f64,
    css_w: f64,
    css_h: f64,
) {
    // Draw subtle 10-degree WGS84 graticule lines for geographic orientation offline.
    ctx.save();
    ctx.set_stroke_style_str("rgba(158, 216, 199, 0.18)");
    ctx.set_line_width(0.8);
    for lon in (100..=165).step_by(10) {
        let (x0, y0) = project_to_screen(-5.0, lon as f64, center_lat, center_lon, zoom, css_w, css_h);
        let (x1, y1) = project_to_screen(-48.0, lon as f64, center_lat, center_lon, zoom, css_w, css_h);
        ctx.begin_path();
        ctx.move_to(x0, y0);
        ctx.line_to(x1, y1);
        ctx.stroke();
    }
    for lat in (-45..=-10).step_by(5) {
        let (x0, y0) = project_to_screen(lat as f64, 100.0, center_lat, center_lon, zoom, css_w, css_h);
        let (x1, y1) = project_to_screen(lat as f64, 165.0, center_lat, center_lon, zoom, css_w, css_h);
        ctx.begin_path();
        ctx.move_to(x0, y0);
        ctx.line_to(x1, y1);
        ctx.stroke();
    }
    ctx.restore();

    draw_poly_fill_stroke(
        ctx,
        AUS_MAINLAND_COAST,
        center_lat,
        center_lon,
        zoom,
        css_w,
        css_h,
        Some("#1f3a2e"),
        Some(("rgba(176, 228, 200, 0.52)", 1.3)),
    );
    draw_poly_fill_stroke(
        ctx,
        TAS_COAST,
        center_lat,
        center_lon,
        zoom,
        css_w,
        css_h,
        Some("#1f3a2e"),
        Some(("rgba(176, 228, 200, 0.52)", 1.3)),
    );
    for border in STATE_BORDERS {
        draw_poly_fill_stroke(
            ctx,
            border,
            center_lat,
            center_lon,
            zoom,
            css_w,
            css_h,
            None,
            Some(("rgba(176, 228, 200, 0.30)", 0.9)),
        );
    }
    ctx.set_font("600 10.5px ui-monospace, SFMono-Regular, Menlo, monospace");
    ctx.set_fill_style_str("rgba(220, 240, 228, 0.80)");
    let _ = ctx.fill_text("Offline vector base map (Australia · WGS84 graticule)", 12.0, 20.0);
}

pub(super) fn draw_slippy_tiles(
    ctx: &CanvasRenderingContext2d,
    style: BaseMapStyle,
    center_lat: f64,
    center_lon: f64,
    zoom: f64,
    css_w: f64,
    css_h: f64,
) {
    let offline = AUS_MAP.with(|m| m.borrow().offline_tiles);
    if offline {
        draw_offline_australia_fallback(ctx, center_lat, center_lon, zoom, css_w, css_h);
        return;
    }

    let z_int = zoom.floor().clamp(3.0, 18.0) as i32;
    let frac_scale = 2.0_f64.powf(zoom - z_int as f64);
    let tile_draw_px = 256.0 * frac_scale;
    let n_tiles = 1_i32 << z_int;

    let cx = lon_to_world_x(center_lon, z_int as f64) * frac_scale;
    let cy = lat_to_world_y(center_lat, z_int as f64) * frac_scale;

    let left_world = cx - css_w * 0.5;
    let top_world = cy - css_h * 0.5;

    let min_tx = (left_world / tile_draw_px).floor() as i32;
    let max_tx = ((left_world + css_w) / tile_draw_px).floor() as i32;
    let min_ty = (top_world / tile_draw_px).floor().max(0.0) as i32;
    let max_ty = (((top_world + css_h) / tile_draw_px).floor() as i32).min(n_tiles - 1);

    let style_slug = style.slug();
    let mut any_tile_drawn = false;

    for ty in min_ty..=max_ty {
        if ty < 0 || ty >= n_tiles {
            continue;
        }
        for tx_raw in min_tx..=max_tx {
            let tx = tx_raw.rem_euclid(n_tiles);
            let dx = (tx_raw as f64 * tile_draw_px - left_world).floor();
            let dy = (ty as f64 * tile_draw_px - top_world).floor();
            let dw = tile_draw_px.ceil() + 0.5;

            let mut drawn = try_draw_or_request_tile(ctx, style_slug, z_int, tx, ty, dx, dy, dw);
            if !drawn {
                for parent_step in [1_i32, 2_i32] {
                    let pz = z_int - parent_step;
                    if pz < 2 {
                        break;
                    }
                    let div = 1 << parent_step;
                    let ptx = tx >> parent_step;
                    let pty = ty >> parent_step;
                    let sub_x = (tx & (div - 1)) as f64 * (256.0 / div as f64);
                    let sub_y = (ty & (div - 1)) as f64 * (256.0 / div as f64);
                    let sub_sz = 256.0 / div as f64;
                    if try_draw_cached_subtile(
                        ctx, style_slug, pz, ptx, pty, sub_x, sub_y, sub_sz, dx, dy, dw,
                    ) {
                        drawn = true;
                        break;
                    }
                }
            }
            if drawn {
                any_tile_drawn = true;
            }
        }
    }

    if !any_tile_drawn {
        draw_offline_australia_fallback(ctx, center_lat, center_lon, zoom, css_w, css_h);
    }
}

fn try_draw_or_request_tile(
    ctx: &CanvasRenderingContext2d,
    style_slug: &str,
    z: i32,
    tx: i32,
    ty: i32,
    dx: f64,
    dy: f64,
    dw: f64,
) -> bool {
    let key = format!("{style_slug}/{z}/{tx}/{ty}");
    let existing = AUS_MAP.with(|m| {
        let mut st = m.borrow_mut();
        let now = st.tick;
        if let Some(ent) = st.tiles.get_mut(&key) {
            ent.last_used = now;
            return Some((ent.img.clone(), ent.ready, ent.failed));
        }
        None
    });

    if let Some((img, ready, failed)) = existing {
        if ready && !failed && img.complete() && img.natural_width() > 0 {
            let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(&img, dx, dy, dw, dw);
            return true;
        }
        return false;
    }

    if AUS_MAP.with(|m| m.borrow().offline_tiles) {
        return false;
    }

    let Ok(img) = HtmlImageElement::new() else {
        return false;
    };
    let tile_url =
        super::super::resolve_fetch_url(&format!("/tiles/{style_slug}/{z}/{tx}/{ty}.png"));

    let key_load = key.clone();
    let onload = Closure::<dyn FnMut()>::new(move || {
        AUS_MAP.with(|m| {
            let mut st = m.borrow_mut();
            st.tile_failures = 0;
            if let Some(ent) = st.tiles.get_mut(&key_load) {
                ent.ready = true;
                ent.failed = false;
                // Release load/error callbacks once settled so image retains no closure.
                ent.img.set_onload(None);
                ent.img.set_onerror(None);
                let _ = ent.onload.take();
                let _ = ent.onerror.take();
            }
        });
        schedule_redraw();
    });
    img.set_onload(Some(onload.as_ref().unchecked_ref()));

    let key_err = key.clone();
    let onerror = Closure::<dyn FnMut()>::new(move || {
        let tripped = AUS_MAP.with(|m| {
            let mut st = m.borrow_mut();
            st.tile_failures = st.tile_failures.saturating_add(1);
            let now_offline = should_trip_offline_fallback(st.tile_failures);
            if now_offline {
                st.offline_tiles = true;
            }
            if let Some(ent) = st.tiles.get_mut(&key_err) {
                ent.failed = true;
                ent.img.set_onload(None);
                ent.img.set_onerror(None);
                let _ = ent.onload.take();
                let _ = ent.onerror.take();
            }
            now_offline
        });
        if tripped {
            schedule_redraw();
        }
    });
    img.set_onerror(Some(onerror.as_ref().unchecked_ref()));

    img.set_src(&tile_url);

    AUS_MAP.with(|m| {
        let mut st = m.borrow_mut();
        let now = st.tick;
        if st.tiles.len() >= MAX_CACHED_TILES {
            if let Some(oldest_k) = select_lru_eviction_key(
                st.tiles.iter().map(|(k, v)| (k, v.last_used)),
            ) {
                // Dropping TileEntry clears img handlers and drops both Closures cleanly.
                st.tiles.remove(&oldest_k);
            }
        }
        st.tiles.insert(
            key,
            TileEntry {
                img,
                onload: Some(onload),
                onerror: Some(onerror),
                ready: false,
                failed: false,
                last_used: now,
            },
        );
    });
    false
}

#[allow(clippy::too_many_arguments)]
fn try_draw_cached_subtile(
    ctx: &CanvasRenderingContext2d,
    style_slug: &str,
    z: i32,
    tx: i32,
    ty: i32,
    sx: f64,
    sy: f64,
    ssz: f64,
    dx: f64,
    dy: f64,
    dw: f64,
) -> bool {
    let key = format!("{style_slug}/{z}/{tx}/{ty}");
    let hit = AUS_MAP.with(|m| {
        m.borrow()
            .tiles
            .get(&key)
            .filter(|e| e.ready && !e.failed)
            .map(|e| e.img.clone())
    });
    if let Some(img) = hit {
        if img.complete() && img.natural_width() > 0 {
            let _ = ctx
                .draw_image_with_html_image_element_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
                    &img, sx, sy, ssz, ssz, dx, dy, dw, dw,
                );
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_circuit_breaker_and_lru_selection_are_deterministic() {
        assert!(!should_trip_offline_fallback(0));
        assert!(!should_trip_offline_fallback(2));
        assert!(should_trip_offline_fallback(3));
        assert!(should_trip_offline_fallback(99));

        let k1 = "osm/4/1/1".to_string();
        let k2 = "osm/4/1/2".to_string();
        let k3 = "osm/4/2/1".to_string();
        let items = vec![(&k1, 40), (&k2, 12), (&k3, 25)];
        assert_eq!(select_lru_eviction_key(items.into_iter()).as_deref(), Some("osm/4/1/2"));
    }
}
