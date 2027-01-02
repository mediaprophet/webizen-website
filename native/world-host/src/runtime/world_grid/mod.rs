// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Zero-JSON 30 cm Computational World Grid, GPU CDLOD Terrain (`webizen-render::geo_viewport`),
//! dynamically loaded Cotter DEM Mosaic, Multi-Region Offline Packs & 150-Zone WGS84 Routing (`SOTA-07`).
//!
//! Coordinate Frame: Local ENU (`+X = East`, `+Y = Up`, `+Z = South / -Z = North`).
//! - Rings 1–4 are driven by the GPU CDLOD quadtree (`geo_cdlod.rs`), retiring CPU-only clipmap rings.
//! - Ring 0 retains interactive `30 cm` local micro-morphology (calibrated spectral profiles, zero grey stubs).

mod clipmap;
pub mod geo_cdlod;
pub mod geo_vectors;
pub(crate) mod gpu_types;
pub mod open_earth_viewport;
pub mod resolver_probes;
#[cfg(target_arch = "wasm32")]
mod cotter_reground;
#[cfg(target_arch = "wasm32")]
mod regional_mesh;
#[cfg(target_arch = "wasm32")]
pub(crate) mod regional_render;
#[cfg(target_arch = "wasm32")]
mod wasm_stream;
pub mod zone_routing;

#[cfg(test)]
mod tests;

#[cfg(target_arch = "wasm32")]
pub(crate) use regional_render::{
    active_region_id, active_region_lat_lon, is_cotter_region_active, parse_region_query_params,
    set_active_region_early,
};
#[cfg(target_arch = "wasm32")]
pub(crate) use wasm_stream::boot_world_grid_runtime;
#[cfg(target_arch = "wasm32")]
pub(crate) use wasm_stream::stream_regional_pack_for_zone;
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub(crate) use wasm_stream::tick_world_grid_with_live_plenum_in_world;
