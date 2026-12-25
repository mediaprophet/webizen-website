//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Core [`TileStreamScheduler`] implementation with distance-priority loading
//! and LRU eviction under hysteresis and tier byte/count caps.

use super::super::super::tile_region::{TileDescriptor, WorldTileIndex};
use super::super::selection::TierBudget;
use super::{tier_max_resident_tiles, tier_tile_byte_budget, ResidentTileEntry, TileStreamPlan};
use std::collections::{BTreeMap, BTreeSet};

/// Hysteresis-guarded LRU tile streaming scheduler bounded by resident tile count
/// and Tier A/B/C byte budgets.
#[derive(Clone, Debug)]
pub struct TileStreamScheduler {
    pub load_radius_m: f64,
    pub evict_radius_m: f64,
    pub max_resident_tiles: usize,
    pub max_bytes: u64,
    pub tier_id: &'static str,
    resident: BTreeMap<String, ResidentTileEntry>,
    in_flight: BTreeSet<String>,
}

impl TileStreamScheduler {
    /// Construct a scheduler with explicit hysteresis radii, tile count ceiling,
    /// and byte budget cap. Requires `evict_radius_m > load_radius_m > 0`.
    pub fn new(
        load_radius_m: f64,
        evict_radius_m: f64,
        max_resident_tiles: usize,
        max_bytes: u64,
    ) -> Result<Self, String> {
        if !load_radius_m.is_finite() || load_radius_m <= 0.0 {
            return Err(format!("load_radius_m ({load_radius_m}) must be finite and > 0"));
        }
        if !evict_radius_m.is_finite() || evict_radius_m <= load_radius_m {
            return Err(format!(
                "evict_radius_m ({evict_radius_m}) must be strictly greater than load_radius_m ({load_radius_m})"
            ));
        }
        if max_resident_tiles == 0 {
            return Err("max_resident_tiles must be >= 1".into());
        }
        if max_bytes == 0 {
            return Err("max_bytes must be > 0".into());
        }
        Ok(Self {
            load_radius_m,
            evict_radius_m,
            max_resident_tiles,
            max_bytes,
            tier_id: "custom",
            resident: BTreeMap::new(),
            in_flight: BTreeSet::new(),
        })
    }

    /// Construct a scheduler from a [`WorldTileIndex`] and device tier (`"tier-a"`,
    /// `"tier-b"`, `"tier-c"`, `"TierA"`, etc.), clamping `max_resident_tiles` and
    /// setting `max_bytes` to the tier's spatial tile budget.
    pub fn for_tier(tier_id: &str, index: &WorldTileIndex) -> Result<Self, String> {
        let budget = TierBudget::for_tier(tier_id);
        let max_tiles = index
            .max_resident_tiles
            .min(tier_max_resident_tiles(budget.tier_id))
            .max(1);
        let max_bytes = tier_tile_byte_budget(budget);
        let mut sched = Self::new(index.load_radius_m, index.evict_radius_m, max_tiles, max_bytes)?;
        sched.tier_id = budget.tier_id;
        Ok(sched)
    }

    /// Update the active device tier caps (for example after adaptive quality downgrade).
    pub fn set_tier(&mut self, tier_id: &str, index: &WorldTileIndex) {
        let budget = TierBudget::for_tier(tier_id);
        self.tier_id = budget.tier_id;
        self.max_resident_tiles = index
            .max_resident_tiles
            .min(tier_max_resident_tiles(budget.tier_id))
            .max(1);
        self.max_bytes = tier_tile_byte_budget(budget);
    }

    /// Record a tile as resident (clearing any in-flight marker for that tile).
    pub fn mark_loaded(&mut self, tile_id: impl Into<String>, bytes: u64, now_tick: u64) {
        let tile_id = tile_id.into();
        self.in_flight.remove(&tile_id);
        self.resident.insert(
            tile_id.clone(),
            ResidentTileEntry {
                tile_id,
                bytes,
                last_used_tick: now_tick,
            },
        );
    }

    /// Remove a tile from the resident ledger after eviction completes.
    pub fn mark_evicted(&mut self, tile_id: &str) -> bool {
        self.in_flight.remove(tile_id);
        self.resident.remove(tile_id).is_some()
    }

    /// Mark a tile as currently fetching so subsequent `plan_step` calls do not
    /// re-queue duplicate fetches before it finishes loading.
    pub fn mark_in_flight(&mut self, tile_id: impl Into<String>) {
        let id = tile_id.into();
        if !self.resident.contains_key(&id) {
            self.in_flight.insert(id);
        }
    }

    /// Clear an in-flight marker (e.g. if a fetch failed or was aborted).
    pub fn clear_in_flight(&mut self, tile_id: &str) {
        self.in_flight.remove(tile_id);
    }

    /// Synchronously apply a [`TileStreamPlan`] against the scheduler's resident ledger
    /// using declared byte estimates from `index`.
    pub fn apply_plan(&mut self, plan: &TileStreamPlan, index: &WorldTileIndex, now_tick: u64) {
        for id in &plan.to_evict {
            self.mark_evicted(id);
        }
        for id in &plan.to_load {
            let bytes = index
                .descriptor(id)
                .map(TileDescriptor::estimated_bytes)
                .unwrap_or(0);
            self.mark_loaded(id.clone(), bytes, now_tick);
        }
    }

    pub fn resident_count(&self) -> usize {
        self.resident.len()
    }

    pub fn resident_bytes(&self) -> u64 {
        self.resident.values().map(|e| e.bytes).sum()
    }

    pub fn is_resident(&self, tile_id: &str) -> bool {
        self.resident.contains_key(tile_id)
    }

    pub fn is_in_flight(&self, tile_id: &str) -> bool {
        self.in_flight.contains(tile_id)
    }

    pub fn resident_ids(&self) -> Vec<&str> {
        self.resident.keys().map(String::as_str).collect()
    }

    pub fn resident_entry(&self, tile_id: &str) -> Option<&ResidentTileEntry> {
        self.resident.get(tile_id)
    }

    /// Compute the next incremental [`TileStreamPlan`] for position `pos_enu = [x, z]`
    /// at logical frame/time `now_tick` against `index`.
    ///
    /// - Touches `last_used_tick = now_tick` for resident tiles within `load_radius_m`
    ///   and for the active tile containing `pos_enu`.
    /// - Evicts non-active resident tiles strictly outside `evict_radius_m` in LRU order.
    /// - Loads missing tiles within `load_radius_m` (plus the active tile) in ascending
    ///   distance order, performing LRU eviction of hysteresis-band or farther tiles when
    ///   needed to stay within `max_resident_tiles` and `max_bytes`.
    /// - Never evicts the tile currently containing `pos_enu`.
    pub fn plan_step(
        &mut self,
        pos_enu: [f64; 2],
        now_tick: u64,
        index: &WorldTileIndex,
    ) -> TileStreamPlan {
        if !pos_enu[0].is_finite() || !pos_enu[1].is_finite() {
            return TileStreamPlan::default();
        }
        let [px, pz] = pos_enu;
        let active_tile_id = index.tile_id_at(px, pz);

        let mut dist_by_id: BTreeMap<&str, f64> = BTreeMap::new();
        for tile in &index.tiles {
            dist_by_id.insert(
                tile.tile_id.as_str(),
                tile.centre_distance_to_point_m(px, pz),
            );
        }

        for (id, entry) in &mut self.resident {
            let is_active = active_tile_id == Some(id.as_str());
            let in_load_zone = dist_by_id
                .get(id.as_str())
                .copied()
                .map_or(false, |d| d <= self.load_radius_m);
            if is_active || in_load_zone {
                entry.last_used_tick = now_tick;
            }
        }

        let mut projected: BTreeMap<String, ResidentTileEntry> = self.resident.clone();
        let mut to_evict: Vec<String> = Vec::new();
        let mut to_load: Vec<String> = Vec::new();

        let mut far_evictions: Vec<(u64, f64, String)> = projected
            .values()
            .filter_map(|entry| {
                if active_tile_id == Some(entry.tile_id.as_str()) {
                    return None;
                }
                let dist = dist_by_id
                    .get(entry.tile_id.as_str())
                    .copied()
                    .unwrap_or(f64::INFINITY);
                if dist > self.evict_radius_m {
                    Some((entry.last_used_tick, dist, entry.tile_id.clone()))
                } else {
                    None
                }
            })
            .collect();
        far_evictions.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| b.1.total_cmp(&a.1))
                .then_with(|| a.2.cmp(&b.2))
        });
        for (_, _, id) in far_evictions {
            if projected.remove(&id).is_some() {
                to_evict.push(id);
            }
        }

        let in_flight_count = self
            .in_flight
            .iter()
            .filter(|id| !projected.contains_key(id.as_str()))
            .count();
        let in_flight_bytes: u64 = self
            .in_flight
            .iter()
            .filter(|id| !projected.contains_key(id.as_str()))
            .filter_map(|id| index.descriptor(id).map(TileDescriptor::estimated_bytes))
            .sum();

        let mut projected_count = projected.len() + in_flight_count;
        let mut projected_bytes: u64 = projected
            .values()
            .map(|e| e.bytes)
            .sum::<u64>()
            .saturating_add(in_flight_bytes);

        if projected_count > self.max_resident_tiles || projected_bytes > self.max_bytes {
            let mut pressure_pool: Vec<(bool, u64, f64, String)> = projected
                .values()
                .filter(|entry| active_tile_id != Some(entry.tile_id.as_str()))
                .map(|entry| {
                    let dist = dist_by_id
                        .get(entry.tile_id.as_str())
                        .copied()
                        .unwrap_or(f64::INFINITY);
                    let in_load = dist <= self.load_radius_m;
                    (in_load, entry.last_used_tick, dist, entry.tile_id.clone())
                })
                .collect();
            pressure_pool.sort_by(|a, b| {
                a.0.cmp(&b.0)
                    .then_with(|| a.1.cmp(&b.1))
                    .then_with(|| b.2.total_cmp(&a.2))
                    .then_with(|| a.3.cmp(&b.3))
            });
            for (_, _, _, id) in pressure_pool {
                if projected_count <= self.max_resident_tiles && projected_bytes <= self.max_bytes {
                    break;
                }
                if let Some(removed) = projected.remove(&id) {
                    projected_count = projected_count.saturating_sub(1);
                    projected_bytes = projected_bytes.saturating_sub(removed.bytes);
                    to_evict.push(id);
                }
            }
        }

        let mut load_candidates: Vec<(bool, f64, &TileDescriptor)> = index
            .tiles
            .iter()
            .filter(|tile| {
                !projected.contains_key(&tile.tile_id) && !self.in_flight.contains(&tile.tile_id)
            })
            .filter_map(|tile| {
                let is_active = active_tile_id == Some(tile.tile_id.as_str());
                let dist = dist_by_id
                    .get(tile.tile_id.as_str())
                    .copied()
                    .unwrap_or(f64::INFINITY);
                if is_active || dist <= self.load_radius_m {
                    Some((is_active, dist, tile))
                } else {
                    None
                }
            })
            .collect();
        load_candidates.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.total_cmp(&b.1))
                .then_with(|| a.2.tile_id.cmp(&b.2.tile_id))
        });

        for (is_active, cand_dist, tile) in load_candidates {
            let cand_bytes = tile.estimated_bytes();
            if cand_bytes > self.max_bytes {
                continue;
            }

            if projected_count + 1 <= self.max_resident_tiles
                && projected_bytes.saturating_add(cand_bytes) <= self.max_bytes
            {
                projected_count += 1;
                projected_bytes = projected_bytes.saturating_add(cand_bytes);
                to_load.push(tile.tile_id.clone());
                continue;
            }

            let mut reclaim_pool: Vec<(bool, u64, f64, String, u64)> = projected
                .values()
                .filter(|entry| active_tile_id != Some(entry.tile_id.as_str()))
                .filter_map(|entry| {
                    let dist = dist_by_id
                        .get(entry.tile_id.as_str())
                        .copied()
                        .unwrap_or(f64::INFINITY);
                    let in_load = dist <= self.load_radius_m;
                    if !in_load || is_active || dist > cand_dist + 1e-6 {
                        Some((
                            in_load,
                            entry.last_used_tick,
                            dist,
                            entry.tile_id.clone(),
                            entry.bytes,
                        ))
                    } else {
                        None
                    }
                })
                .collect();
            reclaim_pool.sort_by(|a, b| {
                a.0.cmp(&b.0)
                    .then_with(|| a.1.cmp(&b.1))
                    .then_with(|| b.2.total_cmp(&a.2))
                    .then_with(|| a.3.cmp(&b.3))
            });

            let mut sim_count = projected_count;
            let mut sim_bytes = projected_bytes;
            let mut chosen_evictions: Vec<String> = Vec::new();
            for (_, _, _, id, bytes) in reclaim_pool {
                if sim_count + 1 <= self.max_resident_tiles
                    && sim_bytes.saturating_add(cand_bytes) <= self.max_bytes
                {
                    break;
                }
                sim_count = sim_count.saturating_sub(1);
                sim_bytes = sim_bytes.saturating_sub(bytes);
                chosen_evictions.push(id);
            }

            if sim_count + 1 <= self.max_resident_tiles
                && sim_bytes.saturating_add(cand_bytes) <= self.max_bytes
            {
                for id in chosen_evictions {
                    if let Some(removed) = projected.remove(&id) {
                        projected_count = projected_count.saturating_sub(1);
                        projected_bytes = projected_bytes.saturating_sub(removed.bytes);
                        to_evict.push(id);
                    }
                }
                projected_count += 1;
                projected_bytes = projected_bytes.saturating_add(cand_bytes);
                to_load.push(tile.tile_id.clone());
            }
        }

        TileStreamPlan { to_load, to_evict }
    }
}
