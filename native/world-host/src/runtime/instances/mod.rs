// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Ecological GPU instance phenotype derivation, slope-conforming root burial, and QualiaPortal batching.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(dead_code)]

#[cfg(target_arch = "wasm32")]
mod epoch;
#[cfg(target_arch = "wasm32")]
mod portal_bind;
#[cfg(target_arch = "wasm32")]
mod portal_fast;
mod slope_root;
mod state64;
#[cfg(test)]
mod tests;
mod types;

#[cfg(target_arch = "wasm32")]
pub use epoch::{
    historical_epoch_band, historical_epoch_year, register_placement_epoch,
    set_historical_epoch_band, set_historical_epoch_year,
};
#[cfg(target_arch = "wasm32")]
pub(super) use epoch::{invalidate_fast_pack_cache, set_active_instanced_draw_budget};
#[cfg(target_arch = "wasm32")]
pub(super) use portal_bind::{bind, bind_budgeted_resident, bind_resident};
#[cfg(target_arch = "wasm32")]
pub(super) use portal_fast::bind_resident_culled_fast;
#[allow(unused_imports)]
pub use slope_root::{
    bury_rhizosphere_placement,
    snap_trunk_to_soil,
};
pub use state64::InstanceState64;
#[allow(unused_imports)]
pub use types::{is_stowed_scale, Placement};
