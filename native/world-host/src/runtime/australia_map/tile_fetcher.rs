// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Global Web Mercator slippy tile LRU fetcher (`z0..z20`, overzoom past `z19`),
//! leak-free closure ownership, parent-quadrant fallback, and WGS84/GDA2020 ellipsoidal
//! graticule (retiring the dark-green Australia polygon offline lock).

use super::canvas_painter::schedule_redraw;
use super::mercator::{lat_to_world_y, lon_to_world_x, project_to_screen};
use super::types::{BaseMapStyle, TileEntry, AUS_MAP, MAX_CACHED_TILES};
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{CanvasRenderingContext2d, HtmlImageElement};

const TRANSIENT_BACKOFF_THRESHOLD: u32 = 3;
const RETRY_COOLDOWN_TICKS: u64 = 60;
const MAX_FETCH_TILE_ZOOM: i32 = 19;

pub(super) fn should_trip_offline_fallback(consecutive_failures: u32) -> bool {
    consecutive_failures >= TRANSIENT_BACKOFF_THRESHOLD
}

pub(super) fn select_lru_eviction_key<'a>(
    entries: impl Iterator<Item = (&'a String, u64)>,
) -> Option<String> {
    entries.min_by_key(|(_, tick)| *tick).map(|(k, _)| k.clone())
}

fn raster_tile_proxy_available() -> bool {
    if !super::super::is_local_dev_host() {
        return true;
    }
    web_sys::window()
        .and_then(|win| js_sys::Reflect::get(&win, &"__webizenEnableLocalTileProxy".into()).ok())
        .is_some_and(|v| v == JsValue::TRUE)
}

/// Adaptive global WGS84/GDA2020 ellipsoidal graticule (replaces the retired green polygon lock).
fn draw_global_wgs84_graticule(
    ctx: &CanvasRenderingContext2d,
    center_lat: f64,
    center_lon: f64,
    zoom: f64,
    css_w: f64,
    css_h: f64,
    show_status: bool,
    proxy_available: bool,
) {
    let step_deg: f64 = if zoom < 2.2 {
        30.0
    } else if zoom < 4.0 {
        15.0
    } else if zoom < 5.8 {
        10.0
    } else if zoom < 7.2 {
        5.0
    } else if zoom < 8.8 {
        2.0
    } else if zoom < 10.5 {
        1.0
    } else if zoom < 12.2 {
        0.5
    } else if zoom < 13.8 {
        0.1
    } else if zoom < 15.2 {
        0.05
    } else if zoom < 16.8 {
        0.01
    } else {
        0.005
    };
    let lat_span = (180.0 / 2.0_f64.powf(zoom)) * (css_h / 256.0).max(1.0) * 1.1;
    let lon_span = (360.0 / 2.0_f64.powf(zoom)) * (css_w / 256.0).max(1.0) * 0.7;
    let min_lat = ((center_lat - lat_span) / step_deg).floor() * step_deg;
    let max_lat = ((center_lat + lat_span) / step_deg).ceil() * step_deg;
    let min_lon = ((center_lon - lon_span) / step_deg).floor() * step_deg;
    let max_lon = ((center_lon + lon_span) / step_deg).ceil() * step_deg;
    let min_lat = min_lat.clamp(-80.0, 80.0);
    let max_lat = max_lat.clamp(-80.0, 80.0);
    let min_lon = min_lon.clamp(-180.0, 180.0);
    let max_lon = max_lon.clamp(-180.0, 180.0);
    let decimals = if step_deg >= 1.0 {
        0
    } else if step_deg >= 0.1 {
        1
    } else if step_deg >= 0.01 {
        2
    } else {
        3
    };

    ctx.save();
    ctx.set_stroke_style_str("rgba(130, 198, 224, 0.22)");
    ctx.set_line_width(0.85);
    ctx.set_font("600 9.5px ui-monospace, SFMono-Regular, Menlo, monospace");
    ctx.set_fill_style_str("rgba(168, 214, 232, 0.65)");
    let mut lon = min_lon;
    while lon <= max_lon + step_deg * 0.25 {
        let (x0, y0) = project_to_screen(80.0, lon, center_lat, center_lon, zoom, css_w, css_h);
        let (x1, y1) = project_to_screen(-80.0, lon, center_lat, center_lon, zoom, css_w, css_h);
        if x0 >= -4.0 && x0 <= css_w + 4.0 {
            ctx.begin_path();
            ctx.move_to(x0, y0.max(-4.0));
            ctx.line_to(x1, y1.min(css_h + 4.0));
            ctx.stroke();
            if x0 >= 32.0 && x0 <= css_w - 36.0 {
                let _ = ctx.fill_text(&format!("{lon:.prec$}°", prec = decimals), x0 + 3.0, css_h - 10.0);
            }
        }
        lon += step_deg;
    }
    let mut lat = min_lat;
    while lat <= max_lat + step_deg * 0.25 {
        let (x0, y0) = project_to_screen(lat, -180.0, center_lat, center_lon, zoom, css_w, css_h);
        let (x1, y1) = project_to_screen(lat, 180.0, center_lat, center_lon, zoom, css_w, css_h);
        if y0 >= -4.0 && y0 <= css_h + 4.0 {
            ctx.begin_path();
            ctx.move_to(x0.max(-4.0), y0);
            ctx.line_to(x1.min(css_w + 4.0), y1);
            ctx.stroke();
            if y0 >= 34.0 && y0 <= css_h - 24.0 {
                let _ = ctx.fill_text(&format!("{lat:.prec$}°", prec = decimals), 8.0, y0 - 3.0);
            }
        }
        lat += step_deg;
    }
    ctx.restore();
    if show_status {
        ctx.set_font("600 10.5px ui-monospace, SFMono-Regular, Menlo, monospace");
        ctx.set_fill_style_str("rgba(210, 232, 244, 0.78)");
        let caption = if proxy_available {
            format!("WGS84/GDA2020 Ellipsoidal Viewport · z{zoom:.1} (awaiting raster tiles)")
        } else {
            format!("WGS84/GDA2020 Ellipsoidal Vector Viewport · z{zoom:.1} (zero-egress vector & graticule layer)")
        };
        let _ = ctx.fill_text(&caption, 12.0, 20.0);
    }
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
    let in_backoff = AUS_MAP.with(|m| {
        let st = m.borrow();
        st.tick < st.offline_retry_after_tick
    });

    let z_fetch = zoom.floor().clamp(0.0, MAX_FETCH_TILE_ZOOM as f64) as i32;
    let frac_scale = 2.0_f64.powf(zoom - z_fetch as f64);
    let tile_draw_px = 256.0 * frac_scale;
    let n_tiles = 1_i32 << z_fetch;

    let cx = lon_to_world_x(center_lon, z_fetch as f64) * frac_scale;
    let cy = lat_to_world_y(center_lat, z_fetch as f64) * frac_scale;
    let left_world = cx - css_w * 0.5;
    let top_world = cy - css_h * 0.5;

    let min_tx = (left_world / tile_draw_px).floor() as i32;
    let max_tx = ((left_world + css_w) / tile_draw_px).floor() as i32;
    let min_ty = (top_world / tile_draw_px).floor().max(0.0) as i32;
    let max_ty = (((top_world + css_h) / tile_draw_px).floor() as i32).min(n_tiles - 1);

    let style_slug = style.slug();
    let proxy_available = raster_tile_proxy_available();
    let allow_fetch = !in_backoff && proxy_available;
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

            let mut drawn =
                try_draw_or_request_tile(ctx, style_slug, z_fetch, tx, ty, dx, dy, dw, allow_fetch);
            if !drawn {
                for parent_step in [1_i32, 2_i32, 3_i32] {
                    let pz = z_fetch - parent_step;
                    if pz < 0 {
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

    draw_global_wgs84_graticule(ctx, center_lat, center_lon, zoom, css_w, css_h, !any_tile_drawn, proxy_available);
}

#[allow(clippy::too_many_arguments)]
fn try_draw_or_request_tile(
    ctx: &CanvasRenderingContext2d,
    style_slug: &str,
    z: i32,
    tx: i32,
    ty: i32,
    dx: f64,
    dy: f64,
    dw: f64,
    allow_fetch: bool,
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

    if !allow_fetch {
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
            st.offline_retry_after_tick = 0;
            if let Some(ent) = st.tiles.get_mut(&key_load) {
                ent.ready = true;
                ent.failed = false;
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
        let backed_off = AUS_MAP.with(|m| {
            let mut st = m.borrow_mut();
            st.tile_failures = st.tile_failures.saturating_add(1);
            let tripped = should_trip_offline_fallback(st.tile_failures);
            if tripped {
                st.offline_retry_after_tick = st.tick.saturating_add(RETRY_COOLDOWN_TICKS);
                st.tile_failures = 0;
            }
            if let Some(ent) = st.tiles.get_mut(&key_err) {
                ent.failed = true;
                ent.img.set_onload(None);
                ent.img.set_onerror(None);
                let _ = ent.onload.take();
                let _ = ent.onerror.take();
            }
            tripped
        });
        if backed_off {
            schedule_redraw();
        }
    });
    img.set_onerror(Some(onerror.as_ref().unchecked_ref()));
    img.set_src(&tile_url);

    AUS_MAP.with(|m| {
        let mut st = m.borrow_mut();
        let now = st.tick;
        if st.tiles.len() >= MAX_CACHED_TILES {
            if let Some(oldest_k) =
                select_lru_eviction_key(st.tiles.iter().map(|(k, v)| (k, v.last_used)))
            {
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
    fn backoff_and_lru_selection_are_deterministic() {
        assert!(!should_trip_offline_fallback(0));
        assert!(!should_trip_offline_fallback(2));
        assert!(should_trip_offline_fallback(3));

        let k1 = "osm/4/1/1".to_string();
        let k2 = "osm/4/1/2".to_string();
        let k3 = "osm/4/2/1".to_string();
        let items = vec![(&k1, 40), (&k2, 12), (&k3, 25)];
        assert_eq!(
            select_lru_eviction_key(items.into_iter()).as_deref(),
            Some("osm/4/1/2")
        );
    }
}
