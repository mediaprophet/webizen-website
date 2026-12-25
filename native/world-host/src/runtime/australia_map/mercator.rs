//! Web Mercator projection helpers and live 3D explorer WGS84 coordinate mapping.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::types::{COTTER_ANCHOR_LAT, COTTER_ANCHOR_LON, MAX_LAT_MERCATOR};
use std::f64::consts::PI;

pub(super) fn lon_to_world_x(lon_deg: f64, zoom: f64) -> f64 {
    let scale = 256.0 * 2.0_f64.powf(zoom);
    ((lon_deg + 180.0) / 360.0) * scale
}

pub(super) fn lat_to_world_y(lat_deg: f64, zoom: f64) -> f64 {
    let clamped = lat_deg.clamp(-MAX_LAT_MERCATOR, MAX_LAT_MERCATOR);
    let rad = clamped.to_radians();
    let scale = 256.0 * 2.0_f64.powf(zoom);
    (1.0 - (rad.tan() + 1.0 / rad.cos()).ln() / PI) * 0.5 * scale
}

pub(super) fn world_x_to_lon(wx: f64, zoom: f64) -> f64 {
    let scale = 256.0 * 2.0_f64.powf(zoom);
    (wx / scale) * 360.0 - 180.0
}

pub(super) fn world_y_to_lat(wy: f64, zoom: f64) -> f64 {
    let scale = 256.0 * 2.0_f64.powf(zoom);
    let n = PI - 2.0 * PI * (wy / scale);
    n.sinh().atan().to_degrees()
}

pub(super) fn project_to_screen(
    lat: f64,
    lon: f64,
    center_lat: f64,
    center_lon: f64,
    zoom: f64,
    w: f64,
    h: f64,
) -> (f64, f64) {
    let cx = lon_to_world_x(center_lon, zoom);
    let cy = lat_to_world_y(center_lat, zoom);
    let px = lon_to_world_x(lon, zoom);
    let py = lat_to_world_y(lat, zoom);
    (w * 0.5 + (px - cx), h * 0.5 + (py - cy))
}

pub(super) fn screen_to_lat_lon(
    sx: f64,
    sy: f64,
    center_lat: f64,
    center_lon: f64,
    zoom: f64,
    w: f64,
    h: f64,
) -> (f64, f64) {
    let cx = lon_to_world_x(center_lon, zoom);
    let cy = lat_to_world_y(center_lat, zoom);
    let wx = cx + (sx - w * 0.5);
    let wy = cy + (sy - h * 0.5);
    (
        world_y_to_lat(wy, zoom).clamp(-84.5, 84.5),
        ((world_x_to_lon(wx, zoom) + 540.0) % 360.0) - 180.0,
    )
}

pub(super) fn live_explorer_wgs84() -> (f64, f64, f64) {
    let is_hist = super::super::doc()
        .get_element_by_id("native-world")
        .and_then(|c| c.get_attribute("data-default-epoch"))
        .map(|s| s.contains("1834"))
        .unwrap_or(false);
    let base_lat = if is_hist { -36.9820 } else { COTTER_ANCHOR_LAT };
    let base_lon = if is_hist { 147.6120 } else { COTTER_ANCHOR_LON };
    let (pos, yaw, _, _) = super::super::locomotion::walker_pose();
    let dlat = -pos[2] / 111_132.0;
    let dlon = pos[0] / (111_320.0 * base_lat.to_radians().cos().max(0.2));
    (base_lat + dlat, base_lon + dlon, yaw as f64)
}
