//! Web Mercator slippy tile LRU fetcher, cache, and parent-quadrant fallback renderer.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::canvas_painter::schedule_redraw;
use super::mercator::{lat_to_world_y, lon_to_world_x};
use super::types::{BaseMapStyle, TileEntry, AUS_MAP, MAX_CACHED_TILES};
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{CanvasRenderingContext2d, HtmlImageElement};

pub(super) fn draw_slippy_tiles(
    ctx: &CanvasRenderingContext2d,
    style: BaseMapStyle,
    center_lat: f64,
    center_lon: f64,
    zoom: f64,
    css_w: f64,
    css_h: f64,
) {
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

    for ty in min_ty..=max_ty {
        if ty < 0 || ty >= n_tiles {
            continue;
        }
        for tx_raw in min_tx..=max_tx {
            let tx = tx_raw.rem_euclid(n_tiles);
            let dx = (tx_raw as f64 * tile_draw_px - left_world).floor();
            let dy = (ty as f64 * tile_draw_px - top_world).floor();
            let dw = tile_draw_px.ceil() + 0.5;

            let drawn = try_draw_or_request_tile(ctx, style_slug, z_int, tx, ty, dx, dy, dw);
            if !drawn {
                // Fallback to cached parent tile quadrant so pan/zoom never flashes blank squares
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
                        break;
                    }
                }
            }
        }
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

    let Ok(img) = HtmlImageElement::new() else {
        return false;
    };
    let tile_url =
        super::super::resolve_fetch_url(&format!("/tiles/{style_slug}/{z}/{tx}/{ty}.png"));
    let key_load = key.clone();
    let onload = Closure::<dyn FnMut()>::new(move || {
        AUS_MAP.with(|m| {
            if let Some(ent) = m.borrow_mut().tiles.get_mut(&key_load) {
                ent.ready = true;
            }
        });
        schedule_redraw();
    });
    img.set_onload(Some(onload.as_ref().unchecked_ref()));
    onload.forget();

    let key_err = key.clone();
    let onerr = Closure::<dyn FnMut()>::new(move || {
        AUS_MAP.with(|m| {
            if let Some(ent) = m.borrow_mut().tiles.get_mut(&key_err) {
                ent.failed = true;
            }
        });
    });
    img.set_onerror(Some(onerr.as_ref().unchecked_ref()));
    onerr.forget();

    img.set_src(&tile_url);

    AUS_MAP.with(|m| {
        let mut st = m.borrow_mut();
        let now = st.tick;
        if st.tiles.len() >= MAX_CACHED_TILES {
            if let Some(oldest_k) = st
                .tiles
                .iter()
                .min_by_key(|(_, v)| v.last_used)
                .map(|(k, _)| k.clone())
            {
                st.tiles.remove(&oldest_k);
            }
        }
        st.tiles.insert(
            key,
            TileEntry {
                img,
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
