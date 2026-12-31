// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unified 2D/3D ellipsoidal Earth viewport controller (`WGS84/GDA2020`).
//!
//! Unifies top-down 2D map navigation (`tilt = 0°`, `z0..z20`, curved vector labels via
//! `webizen_render::geo_viewport::mvt_pmtiles_curved_labels`, place search, bookmarks) and
//! eye-level 3D exploration (`tilt = 90°`) on one continuous WGS84/GDA2020 ellipsoid.

use qualia_geospatial::{geodesic_direct, geodesic_inverse, OcsDatumAnchor};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use webizen_render::geo_viewport::mvt_pmtiles_curved_labels::{
    layout_glyphs_along_centerline, solve_screen_space_label_collisions, CurvedGlyphQuad,
    LabelCandidate, PlacedLabel,
};

pub const ELLIPSOID_WGS84_GDA2020: &str = "WGS84/GDA2020";
pub const OPEN_EARTH_MIN_ZOOM: f64 = 0.0;
pub const OPEN_EARTH_MAX_ZOOM: f64 = 20.0;
pub const OPEN_EARTH_MIN_TILT_DEG: f64 = 0.0;
pub const OPEN_EARTH_MAX_TILT_DEG: f64 = 90.0;
pub const MAX_MERCATOR_LAT_DEG: f64 = 85.051_128_78;
pub const ORBITAL_NADIR_ALT_Z0_M: f64 = 24_000_000.0;
pub const EYE_LEVEL_ALT_M: f64 = 1.75;
const MAX_LABEL_TURN_RAD: f32 = core::f32::consts::PI / 3.0;
const LABEL_LAYOUT_BYTE_BUDGET: usize = 256 * 1024;

/// Named bookmark/place record hydrated dynamically from world indexes or user actions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpenEarthBookmark {
    pub id: String,
    pub title: String,
    pub region: String,
    pub category: String,
    pub lat_deg: f64,
    pub lon_deg: f64,
    pub alt_m: f64,
    pub default_zoom: f64,
    pub default_tilt_deg: f64,
    pub source_url: Option<String>,
}

/// Real-time telemetry returned by `window.__webizenGetOpenEarthTelemetry()`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpenEarthTelemetry {
    pub lat: f64,
    pub lon: f64,
    pub altitude_m: f64,
    pub zoom: f64,
    pub tilt_deg: f64,
    pub bearing_deg: f64,
    pub projection_mode: String,
    pub curved_label_count: usize,
    pub curved_glyph_quad_count: usize,
    pub placed_point_label_count: usize,
    pub ellipsoid: String,
    pub ecef_m: [f64; 3],
    pub base_style: String,
    pub bookmark_count: usize,
    pub revision: u64,
}

#[inline]
pub fn wrap_lon_deg(lon_deg: f64) -> f64 {
    if !lon_deg.is_finite() { 0.0 } else { ((lon_deg + 180.0).rem_euclid(360.0)) - 180.0 }
}

#[inline]
pub fn clamp_lat_deg(lat_deg: f64) -> f64 {
    if !lat_deg.is_finite() { 0.0 } else { lat_deg.clamp(-MAX_MERCATOR_LAT_DEG, MAX_MERCATOR_LAT_DEG) }
}

#[inline]
pub fn lon_to_mercator_x(lon_deg: f64, zoom: f64) -> f64 {
    let scale = 256.0 * 2.0_f64.powf(zoom.clamp(OPEN_EARTH_MIN_ZOOM, OPEN_EARTH_MAX_ZOOM));
    ((lon_deg + 180.0) / 360.0) * scale
}

#[inline]
pub fn lat_to_mercator_y(lat_deg: f64, zoom: f64) -> f64 {
    let rad = clamp_lat_deg(lat_deg).to_radians();
    let scale = 256.0 * 2.0_f64.powf(zoom.clamp(OPEN_EARTH_MIN_ZOOM, OPEN_EARTH_MAX_ZOOM));
    (1.0 - (rad.tan() + 1.0 / rad.cos()).ln() / PI) * 0.5 * scale
}

#[inline]
pub fn mercator_x_to_lon(wx: f64, zoom: f64) -> f64 {
    let scale = 256.0 * 2.0_f64.powf(zoom.clamp(OPEN_EARTH_MIN_ZOOM, OPEN_EARTH_MAX_ZOOM));
    wrap_lon_deg((wx / scale) * 360.0 - 180.0)
}

#[inline]
pub fn mercator_y_to_lat(wy: f64, zoom: f64) -> f64 {
    let scale = 256.0 * 2.0_f64.powf(zoom.clamp(OPEN_EARTH_MIN_ZOOM, OPEN_EARTH_MAX_ZOOM));
    clamp_lat_deg((PI - 2.0 * PI * (wy / scale)).sinh().atan().to_degrees())
}

/// Smooth Hermite coupling between top-down nadir altitude (`tilt = 0°`) and eye-level 3D (`tilt = 90°`).
pub fn couple_zoom_and_tilt_to_altitude_m(zoom: f64, lat_deg: f64, tilt_deg: f64) -> f64 {
    let z = zoom.clamp(OPEN_EARTH_MIN_ZOOM, OPEN_EARTH_MAX_ZOOM);
    let t = (tilt_deg.clamp(OPEN_EARTH_MIN_TILT_DEG, OPEN_EARTH_MAX_TILT_DEG)
        / OPEN_EARTH_MAX_TILT_DEG)
        .clamp(0.0, 1.0);
    let smooth_tilt = t * t * (3.0 - 2.0 * t);
    let lat_cos = clamp_lat_deg(lat_deg).to_radians().cos().abs().max(0.15);
    let nadir = (ORBITAL_NADIR_ALT_Z0_M * lat_cos / 2.0_f64.powf(z))
        .clamp(EYE_LEVEL_ALT_M, 42_000_000.0);
    (nadir * (1.0 - smooth_tilt) + EYE_LEVEL_ALT_M * smooth_tilt).max(EYE_LEVEL_ALT_M)
}

pub fn projection_mode_for_tilt(tilt_deg: f64) -> &'static str {
    let t = tilt_deg.clamp(OPEN_EARTH_MIN_TILT_DEG, OPEN_EARTH_MAX_TILT_DEG);
    if t < 10.0 {
        "topdown_2d_ellipsoidal"
    } else if t >= 75.0 {
        "eye_level_3d_ellipsoidal"
    } else {
        "oblique_3d_ellipsoidal"
    }
}

/// Evaluate exact WGS84/GDA2020 ECEF coordinates (incorporating `AusGeoid2020` undulation).
pub fn wgs84_gda2020_ecef_m(lat_deg: f64, lon_deg: f64, alt_m: f64) -> [f64; 3] {
    let anchor = OcsDatumAnchor::from_gda2020_ahd(
        clamp_lat_deg(lat_deg),
        wrap_lon_deg(lon_deg),
        if alt_m.is_finite() { alt_m } else { 0.0 },
    );
    let ecef = anchor.anchor_ecef_m();
    [ecef.x, ecef.y, ecef.z]
}

/// Unified single-owner 2D/3D ellipsoidal Earth viewport controller.
#[derive(Clone, Debug)]
pub struct OpenEarthViewportController {
    pub lat_deg: f64,
    pub lon_deg: f64,
    pub zoom: f64,
    pub tilt_deg: f64,
    pub bearing_deg: f64,
    pub altitude_m: f64,
    pub ecef_m: [f64; 3],
    pub base_style: String,
    pub search_query: String,
    pub bookmarks: Vec<OpenEarthBookmark>,
    pub curved_label_count: usize,
    pub curved_glyph_quad_count: usize,
    pub placed_point_label_count: usize,
    pub revision: u64,
}

impl Default for OpenEarthViewportController {
    fn default() -> Self {
        let (lat_deg, lon_deg, zoom, tilt_deg) = (-28.4, 136.2, 4.35, 0.0);
        let altitude_m = couple_zoom_and_tilt_to_altitude_m(zoom, lat_deg, tilt_deg);
        let ecef_m = wgs84_gda2020_ecef_m(lat_deg, lon_deg, altitude_m);
        Self {
            lat_deg, lon_deg, zoom, tilt_deg, bearing_deg: 0.0, altitude_m, ecef_m,
            base_style: "osm".to_string(), search_query: String::new(),
            bookmarks: Vec::new(), curved_label_count: 0, curved_glyph_quad_count: 0,
            placed_point_label_count: 0, revision: 1,
        }
    }
}

impl OpenEarthViewportController {
    /// Fly to any WGS84/GDA2020 coordinate with continuous zoom (`z0..z20`) and tilt (`0°..90°`).
    pub fn fly_to(&mut self, lat: f64, lon: f64, zoom: f64, tilt_deg: f64) -> OpenEarthTelemetry {
        if lat.is_finite() { self.lat_deg = clamp_lat_deg(lat); }
        if lon.is_finite() { self.lon_deg = wrap_lon_deg(lon); }
        if zoom.is_finite() { self.zoom = zoom.clamp(OPEN_EARTH_MIN_ZOOM, OPEN_EARTH_MAX_ZOOM); }
        if tilt_deg.is_finite() {
            self.tilt_deg = tilt_deg.clamp(OPEN_EARTH_MIN_TILT_DEG, OPEN_EARTH_MAX_TILT_DEG);
        }
        self.recompute_kinematics();
        self.telemetry()
    }

    pub fn set_tilt_deg(&mut self, tilt_deg: f64) -> OpenEarthTelemetry {
        self.fly_to(self.lat_deg, self.lon_deg, self.zoom, tilt_deg)
    }

    pub fn pan_by_screen_delta(&mut self, dx_px: f64, dy_px: f64) {
        if !dx_px.is_finite() || !dy_px.is_finite() { return; }
        let wx = lon_to_mercator_x(self.lon_deg, self.zoom) - dx_px;
        let wy = lat_to_mercator_y(self.lat_deg, self.zoom) - dy_px;
        self.lon_deg = mercator_x_to_lon(wx, self.zoom);
        self.lat_deg = mercator_y_to_lat(wy, self.zoom);
        self.recompute_kinematics();
    }

    pub fn zoom_around_cursor(&mut self, sx: f64, sy: f64, vw: f64, vh: f64, delta_zoom: f64) {
        if !delta_zoom.is_finite() || delta_zoom.abs() < 1e-5 { return; }
        let new_z = (self.zoom + delta_zoom).clamp(OPEN_EARTH_MIN_ZOOM, OPEN_EARTH_MAX_ZOOM);
        let (anchor_lat, anchor_lon) = self.screen_to_wgs84(sx, sy, vw, vh);
        let cx_new = lon_to_mercator_x(anchor_lon, new_z) - (sx - vw * 0.5);
        let cy_new = lat_to_mercator_y(anchor_lat, new_z) - (sy - vh * 0.5);
        self.zoom = new_z;
        self.lon_deg = mercator_x_to_lon(cx_new, new_z);
        self.lat_deg = mercator_y_to_lat(cy_new, new_z);
        self.recompute_kinematics();
    }

    pub fn project_wgs84_to_screen(&self, lat: f64, lon: f64, vw: f64, vh: f64) -> (f64, f64) {
        let dx = lon_to_mercator_x(lon, self.zoom) - lon_to_mercator_x(self.lon_deg, self.zoom);
        let dy = lat_to_mercator_y(lat, self.zoom) - lat_to_mercator_y(self.lat_deg, self.zoom);
        let tilt_cos = self.tilt_deg.to_radians().cos().clamp(0.28, 1.0);
        (vw * 0.5 + dx, vh * 0.5 + dy * tilt_cos)
    }

    pub fn screen_to_wgs84(&self, sx: f64, sy: f64, vw: f64, vh: f64) -> (f64, f64) {
        let tilt_cos = self.tilt_deg.to_radians().cos().clamp(0.28, 1.0);
        let wx = lon_to_mercator_x(self.lon_deg, self.zoom) + (sx - vw * 0.5);
        let wy = lat_to_mercator_y(self.lat_deg, self.zoom) + (sy - vh * 0.5) / tilt_cos;
        (mercator_y_to_lat(wy, self.zoom), mercator_x_to_lon(wx, self.zoom))
    }

    /// Solve WGS84/GDA2020 coordinate of a local ENU offset (`+X East, +Z South`).
    pub fn enu_offset_to_wgs84(anchor_lat: f64, anchor_lon: f64, east_m: f64, south_m: f64) -> (f64, f64) {
        let north_m = -south_m;
        let dist_m = east_m.hypot(north_m);
        if !dist_m.is_finite() || dist_m < 1e-6 {
            return (clamp_lat_deg(anchor_lat), wrap_lon_deg(anchor_lon));
        }
        let bearing = east_m.atan2(north_m).to_degrees().rem_euclid(360.0);
        let r = geodesic_direct(anchor_lat, anchor_lon, bearing, dist_m);
        (clamp_lat_deg(r.lat_deg), wrap_lon_deg(r.lon_deg))
    }

    pub fn geodesic_distance_m(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
        geodesic_inverse(lat1, lon1, lat2, lon2).distance_m
    }

    pub fn upsert_bookmarks(&mut self, incoming: Vec<OpenEarthBookmark>) {
        for bm in incoming {
            if let Some(existing) = self.bookmarks.iter_mut().find(|b| b.id == bm.id) {
                *existing = bm;
            } else {
                self.bookmarks.push(bm);
            }
        }
        self.revision = self.revision.saturating_add(1);
    }

    pub fn search_bookmarks(&self, query: &str, limit: usize) -> Vec<&OpenEarthBookmark> {
        let q = query.trim().to_ascii_lowercase();
        let mut hits: Vec<&OpenEarthBookmark> = self
            .bookmarks
            .iter()
            .filter(|b| {
                q.is_empty()
                    || b.title.to_ascii_lowercase().contains(&q)
                    || b.id.to_ascii_lowercase().contains(&q)
                    || b.region.to_ascii_lowercase().contains(&q)
                    || b.category.to_ascii_lowercase().contains(&q)
            })
            .collect();
        hits.truncate(limit);
        hits
    }

    /// Place curved vector labels and R-tree collision-resolved point labels via
    /// `webizen_render::geo_viewport::mvt_pmtiles_curved_labels`.
    pub fn layout_viewport_labels(
        &mut self,
        polylines: &[(&str, &[(f64, f64)], u32, f32)],
        points: &[LabelCandidate],
        viewport_wh: [f32; 2],
    ) -> (Vec<CurvedGlyphQuad>, Vec<PlacedLabel>) {
        let mut all_quads = Vec::new();
        let mut curved_count = 0usize;
        let (vw, vh) = (viewport_wh[0] as f64, viewport_wh[1] as f64);
        for &(text, wgs_pts, rgba_u32, glyph_px) in polylines {
            if text.trim().is_empty() || wgs_pts.len() < 2 { continue; }
            let pts: Vec<[f32; 2]> = wgs_pts
                .iter()
                .map(|&(la, lo)| {
                    let (sx, sy) = self.project_wgs84_to_screen(la, lo, vw, vh);
                    [sx as f32, sy as f32]
                })
                .collect();
            let advance = (glyph_px * 0.68).max(4.5);
            if let Ok(quads) = layout_glyphs_along_centerline(
                &pts, text, advance, glyph_px, MAX_LABEL_TURN_RAD, rgba_u32, LABEL_LAYOUT_BYTE_BUDGET,
            ) {
                if !quads.is_empty() {
                    curved_count += 1;
                    all_quads.extend(quads);
                }
            }
        }
        let placed = solve_screen_space_label_collisions(
            points, viewport_wh, 4.0, LABEL_LAYOUT_BYTE_BUDGET,
        )
        .unwrap_or_default();
        self.curved_label_count = curved_count;
        self.curved_glyph_quad_count = all_quads.len();
        self.placed_point_label_count = placed.len();
        (all_quads, placed)
    }

    pub fn telemetry(&self) -> OpenEarthTelemetry {
        OpenEarthTelemetry {
            lat: self.lat_deg, lon: self.lon_deg, altitude_m: self.altitude_m,
            zoom: self.zoom, tilt_deg: self.tilt_deg, bearing_deg: self.bearing_deg,
            projection_mode: projection_mode_for_tilt(self.tilt_deg).to_string(),
            curved_label_count: self.curved_label_count,
            curved_glyph_quad_count: self.curved_glyph_quad_count,
            placed_point_label_count: self.placed_point_label_count,
            ellipsoid: ELLIPSOID_WGS84_GDA2020.to_string(),
            ecef_m: self.ecef_m, base_style: self.base_style.clone(),
            bookmark_count: self.bookmarks.len(), revision: self.revision,
        }
    }

    fn recompute_kinematics(&mut self) {
        self.altitude_m = couple_zoom_and_tilt_to_altitude_m(self.zoom, self.lat_deg, self.tilt_deg);
        self.ecef_m = wgs84_gda2020_ecef_m(self.lat_deg, self.lon_deg, self.altitude_m);
        self.revision = self.revision.saturating_add(1);
    }
}

thread_local! {
    pub(crate) static OPEN_EARTH_VIEWPORT: RefCell<OpenEarthViewportController> =
        RefCell::new(OpenEarthViewportController::default());
    static OPEN_EARTH_REDRAW_HOOK: Cell<Option<fn()>> = const { Cell::new(None) };
    static OPEN_EARTH_HOOKS_INSTALLED: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn open_earth_set_redraw_hook(cb: fn()) {
    OPEN_EARTH_REDRAW_HOOK.with(|slot| slot.set(Some(cb)));
}

pub(crate) fn open_earth_telemetry() -> OpenEarthTelemetry {
    OPEN_EARTH_VIEWPORT.with(|cell| cell.borrow().telemetry())
}

pub(crate) fn open_earth_set_base_style(slug: &str) {
    OPEN_EARTH_VIEWPORT.with(|cell| {
        let mut vp = cell.borrow_mut();
        vp.base_style = slug.to_string();
        vp.revision = vp.revision.saturating_add(1);
    });
}

pub(crate) fn open_earth_set_search_query(query: &str) {
    OPEN_EARTH_VIEWPORT.with(|cell| cell.borrow_mut().search_query = query.to_string());
}

pub(crate) fn open_earth_register_bookmarks(items: Vec<OpenEarthBookmark>) {
    OPEN_EARTH_VIEWPORT.with(|cell| cell.borrow_mut().upsert_bookmarks(items));
}

pub(crate) fn open_earth_set_curved_label_counts(curved: usize, quads: usize, points: usize) {
    OPEN_EARTH_VIEWPORT.with(|cell| {
        let mut vp = cell.borrow_mut();
        vp.curved_label_count = curved;
        vp.curved_glyph_quad_count = quads;
        vp.placed_point_label_count = points;
    });
}

pub(crate) fn open_earth_fly_to(lat: f64, lon: f64, zoom: f64, tilt_deg: f64) -> OpenEarthTelemetry {
    let tel = OPEN_EARTH_VIEWPORT.with(|cell| cell.borrow_mut().fly_to(lat, lon, zoom, tilt_deg));
    if let Some(cb) = OPEN_EARTH_REDRAW_HOOK.with(|slot| slot.get()) { cb(); }
    #[cfg(target_arch = "wasm32")]
    if let Ok(detail) = serde_json::to_value(&tel) {
        crate::runtime::ui::emit_custom_event("webizen:open-earth-fly-to", &detail);
    }
    tel
}

/// Install `window.__webizenOpenEarthFlyTo(lat, lon, zoom, tiltDeg)` and
/// `window.__webizenGetOpenEarthTelemetry()` idempotently on `wasm32`.
#[cfg(target_arch = "wasm32")]
pub(crate) fn install_open_earth_window_hooks() {
    use wasm_bindgen::{prelude::*, JsCast};
    if OPEN_EARTH_HOOKS_INSTALLED.with(|f| f.replace(true)) { return; }
    let Some(win) = web_sys::window() else {
        OPEN_EARTH_HOOKS_INSTALLED.with(|f| f.set(false));
        return;
    };
    let fly_cb = Closure::<dyn FnMut(f64, f64, JsValue, JsValue) -> JsValue>::new(
        move |lat: f64, lon: f64, zoom_js: JsValue, tilt_js: JsValue| {
            let cur = open_earth_telemetry();
            let zoom = zoom_js.as_f64().filter(|v| v.is_finite()).unwrap_or(cur.zoom);
            let tilt = tilt_js.as_f64().filter(|v| v.is_finite()).unwrap_or(cur.tilt_deg);
            let tel = open_earth_fly_to(lat, lon, zoom, tilt);
            serde_json::to_string(&tel).ok().and_then(|s| js_sys::JSON::parse(&s).ok()).unwrap_or(JsValue::NULL)
        },
    );
    let _ = js_sys::Reflect::set(&win, &"__webizenOpenEarthFlyTo".into(), fly_cb.as_ref());
    fly_cb.forget();
    let tel_cb = Closure::<dyn FnMut() -> JsValue>::new(move || {
        let tel = open_earth_telemetry();
        serde_json::to_string(&tel).ok().and_then(|s| js_sys::JSON::parse(&s).ok()).unwrap_or(JsValue::NULL)
    });
    let _ = js_sys::Reflect::set(&win, &"__webizenGetOpenEarthTelemetry".into(), tel_cb.as_ref());
    tel_cb.forget();
    let _ = win.unchecked_ref::<js_sys::Object>();
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn install_open_earth_window_hooks() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continuous_zoom_and_tilt_couple_globally_on_wgs84() {
        let mut vp = OpenEarthViewportController::default();
        let tokyo = vp.fly_to(35.6762, 139.6503, 14.0, 0.0);
        assert_eq!(tokyo.projection_mode, "topdown_2d_ellipsoidal");
        assert_eq!(tokyo.ellipsoid, ELLIPSOID_WGS84_GDA2020);
        assert!((tokyo.lat - 35.6762).abs() < 1e-6 && (tokyo.lon - 139.6503).abs() < 1e-6);
        let r = (tokyo.ecef_m[0].powi(2) + tokyo.ecef_m[1].powi(2) + tokyo.ecef_m[2].powi(2)).sqrt();
        assert!(r > 6_356_000.0 && r < 6_385_000.0);
        let eye = vp.fly_to(51.5074, -0.1278, 19.5, 90.0);
        assert_eq!(eye.projection_mode, "eye_level_3d_ellipsoidal");
        assert!((eye.altitude_m - EYE_LEVEL_ALT_M).abs() < 1e-3);
        assert!(couple_zoom_and_tilt_to_altitude_m(0.0, 0.0, 0.0) > 20_000_000.0);
        assert!(couple_zoom_and_tilt_to_altitude_m(20.0, 0.0, 0.0) < 40.0);
    }

    #[test]
    fn curved_labels_and_bookmarks_flow_through_webizen_render() {
        let mut vp = OpenEarthViewportController::default();
        vp.fly_to(-35.325, 148.951, 13.0, 0.0);
        vp.upsert_bookmarks(vec![OpenEarthBookmark {
            id: "perth".into(), title: "Perth Swan River".into(), region: "WA".into(),
            category: "city".into(), lat_deg: -31.952, lon_deg: 115.86, alt_m: 12.0,
            default_zoom: 12.0, default_tilt_deg: 0.0, source_url: None,
        }]);
        assert_eq!(vp.search_bookmarks("swan", 10).len(), 1);
        let river = [(-35.34, 148.90), (-35.33, 148.93), (-35.325, 148.96), (-35.318, 148.99)];
        let (quads, placed) = vp.layout_viewport_labels(
            &[("Cotter River", &river, 0xFFE49CFF, 11.0)],
            &[LabelCandidate {
                id: 1, text: "Cotter".into(), anchor_px: [640.0, 360.0],
                bbox_half_px: [24.0, 8.0], priority: 10.0, allow_8_way_offset: true,
            }],
            [1280.0, 720.0],
        );
        assert!(!quads.is_empty() && placed.len() == 1 && vp.telemetry().curved_label_count == 1);
    }
}
