//! Zero-JSON 30 cm Computational World Grid, Neutral Base-Tile Library, Soil/Hydrology/Coastal
//! Ontology (`.q42`) & VibeScript (`PoetSnapshot`) Runtime Module (`v1.1`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Coordinate Frame: Cotter / Webizen Local ENU (`+X = East`, `+Y = Up`, `+Z = South / -Z = North`).
//!
//! Architecture:
//!   1. Loads `/data/ewm/ontologies/world-grid-suite.q42` natively via `WasmSliceQ42Reader`
//!      and admits it into `PoetSnapshot` (zero JSON).
//!   2. Loads `/data/ewm/ontologies/environment-resolver.vibe` and executes live pure
//!      functions inside `PoetSnapshot` covering 2x LoD + toroidal clipmap, rivers, lakes,
//!      bays, coastlines, soil horizons, and fail-closed social/burrow gates.
//!   3. Verifies on-demand neutral grey 30 cm `.10d` base-tile prototypes under
//!      `/intenteco/cotter-bend-terrain/dist/base-tiles/neutral/*.10d` (Holographic 10D v2),
//!      with [`synthesize_cold_boot_grid_cell_mesh`] providing mathematical 30 cm fallback cells
//!      before any `.10d` prototypes stream.
//!   4. Defines exact 64-byte WebGPU + WebGL2 uniform `SoilSpectralProfileGpu` (16 profiles)
//!      and `M64StrataCell` reserved-bytes hydro-geomechanical accessors.

#![allow(dead_code)]

mod clipmap;
mod gpu_types;
#[cfg(target_arch = "wasm32")]
mod wasm_stream;

#[cfg(test)]
mod tests;

#[cfg(target_arch = "wasm32")]
pub(crate) use wasm_stream::boot_world_grid_runtime;
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub(crate) use wasm_stream::tick_world_grid_with_live_plenum_in_world;
