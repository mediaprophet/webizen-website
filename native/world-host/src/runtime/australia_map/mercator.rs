// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Projection adapters delegating to the unified WGS84/GDA2020 `open_earth_viewport`.

use crate::runtime::world_grid::open_earth_viewport::{
    lat_to_mercator_y, lon_to_mercator_x, OpenEarthViewportController, OPEN_EARTH_VIEWPORT,
};

pub(super) fn lon_to_world_x(lon_deg: f64, zoom: f64) -> f64 {
    lon_to_mercator_x(lon_deg, zoom)
}

pub(super) fn lat_to_world_y(lat_deg: f64, zoom: f64) -> f64 {
    lat_to_mercator_y(lat_deg, zoom)
}

pub(super) fn project_to_screen(
    lat: f64,
    lon: f64,
    _center_lat: f64,
    _center_lon: f64,
    _zoom: f64,
    w: f64,
    h: f64,
) -> (f64, f64) {
    OPEN_EARTH_VIEWPORT.with(|vp| vp.borrow().project_wgs84_to_screen(lat, lon, w, h))
}

pub(super) fn screen_to_lat_lon(
    sx: f64,
    sy: f64,
    _center_lat: f64,
    _center_lon: f64,
    _zoom: f64,
    w: f64,
    h: f64,
) -> (f64, f64) {
    OPEN_EARTH_VIEWPORT.with(|vp| vp.borrow().screen_to_wgs84(sx, sy, w, h))
}

/// Resolve the live 3D explorer pose on the WGS84/GDA2020 ellipsoid using the real
/// active region anchor (`active_region_lat_lon()`) rather than hardcoded Cotter/Omeo.
pub(super) fn live_explorer_wgs84() -> (f64, f64, f64) {
    let (base_lat, base_lon) = crate::runtime::world_grid::active_region_lat_lon();
    let (pos, yaw, _, _) = super::super::locomotion::walker_pose();
    let (lat, lon) =
        OpenEarthViewportController::enu_offset_to_wgs84(base_lat, base_lon, pos[0], pos[2]);
    (lat, lon, yaw as f64)
}
