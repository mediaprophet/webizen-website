//! WASM runtime terrain adapter re-exporting platform-neutral `crate::terrain_grid`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
pub(crate) use crate::terrain_grid::{
    live_terrain_normal_at, raycast_live_terrain, register_terrain_height_grid_from_10d,
    sample_active_terrain_height,
};

pub(super) fn live_terrain_or_catchment_ground_at(x: f64, z: f64) -> f64 {
    sample_active_terrain_height(x, z).unwrap_or_else(|| play::live_camera_ground_at(x, z))
}
