//! Multi-tile open-world spatial registry (`webizen.world-tile-index/v1`).
//!
//! Generalizes the single-grid `drive_region.rs` heightfield into a deterministic,
//! chunked multi-tile terrain, road-surface, and scenery registry with SHA-256
//! integrity verification and exact C0 seam continuity across adjacent tiles.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(dead_code)]

mod loaded_tile;
#[cfg(target_arch = "wasm32")]
mod loader_wasm;
mod registry;
#[cfg(test)]
mod tests_index;
#[cfg(test)]
mod tests_surface;
mod types;
mod validation;

pub use types::{
    TileDescriptor,
    WorldTileIndex,
};
