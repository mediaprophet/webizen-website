// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Named public places from the EWM catalog Q42, continuous 3x3 multi-tile
//! geospatial grid, and NSW/EcoPunk corridor dataset-driven placement generator.
//! Display frame is Y-up; tiles are (floor(x/100), floor(z/100)). Not XOR tile ids.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#[cfg(not(target_arch = "wasm32"))]
#[path = "../instances/mod.rs"]
mod instances;
#[cfg(not(target_arch = "wasm32"))]
pub use instances::InstanceState64;

mod corridor;
mod query;
mod tile_ring;

#[cfg(test)]
mod tests;

pub use corridor::{
    build_tile_road_corridor_segment, conform_corridor_strata_column, sample_corridor_world_point,
};
pub use query::{
    camera_pose, entry_overlaps, overlapping_entries, tile_xz, DEFAULT_RADIUS_M, MAX_WINDOW,
};
pub use tile_ring::{ActiveTileRing, TileCoord, TileRingDelta};
