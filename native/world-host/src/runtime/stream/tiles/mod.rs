//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Hysteresis-guarded, Tier-aware LRU spatial tile streaming scheduler.
//!
//! Computes deterministic `(to_load, to_evict)` tile residency plans from the
//! current ENU position and a validated [`WorldTileIndex`], preventing boundary
//! thrashing via `(load_radius_m < evict_radius_m)` hysteresis while enforcing
//! `max_resident_tiles`, Tier A/B/C byte budgets, and unconditional protection
//! of the tile currently containing the player/vehicle.

#![allow(dead_code)]

mod scheduler;
#[cfg(test)]
mod tests;


use super::selection::TierBudget;

/// One tile currently tracked as resident by [`TileStreamScheduler`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResidentTileEntry {
    pub tile_id: String,
    pub bytes: u64,
    pub last_used_tick: u64,
}

/// Incremental tile streaming plan emitted by [`TileStreamScheduler::plan_step`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TileStreamPlan {
    /// Tile IDs to fetch/load, ordered by distance priority (active tile first).
    pub to_load: Vec<String>,
    /// Resident tile IDs to evict, ordered least-recently-used first.
    pub to_evict: Vec<String>,
}

impl TileStreamPlan {
    pub fn is_empty(&self) -> bool {
        self.to_load.is_empty() && self.to_evict.is_empty()
    }
}

/// Compute the tile-streaming byte budget allocated from a [`TierBudget`].
/// Reserves half of the tier GPU/resident budget for spatial terrain/road tiles:
/// - Tier A (384 MiB total): 192 MiB tiles
/// - Tier B (192 MiB total):  96 MiB tiles
/// - Tier C ( 96 MiB total):  48 MiB tiles
pub const fn tier_tile_byte_budget(budget: TierBudget) -> u64 {
    budget.max_bytes / 2
}

/// Maximum resident tile count ceiling for a device tier.
pub fn tier_max_resident_tiles(tier_id: &str) -> usize {
    match TierBudget::for_tier(tier_id).tier_id {
        "tier-a" => 16,
        "tier-b" => 9,
        _ => 4,
    }
}
