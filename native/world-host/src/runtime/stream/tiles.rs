//! Hysteresis-guarded, Tier-aware LRU spatial tile streaming scheduler.
//!
//! Computes deterministic `(to_load, to_evict)` tile residency plans from the
//! current ENU position and a validated [`WorldTileIndex`], preventing boundary
//! thrashing via `(load_radius_m < evict_radius_m)` hysteresis while enforcing
//! `max_resident_tiles`, Tier A/B/C byte budgets, and unconditional protection
//! of the tile currently containing the player/vehicle.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(dead_code)]

use super::selection::TierBudget;
use super::super::tile_region::{TileDescriptor, WorldTileIndex};
use std::collections::{BTreeMap, BTreeSet};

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

        // Precompute distance from pos_enu to every tile centre in the index.
        let mut dist_by_id: BTreeMap<&str, f64> = BTreeMap::new();
        for tile in &index.tiles {
            dist_by_id.insert(
                tile.tile_id.as_str(),
                tile.centre_distance_to_point_m(px, pz),
            );
        }

        // 1. Refresh LRU timestamps for the active tile and all resident tiles within load_radius_m.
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

        // Work on a projected snapshot of resident entries while building the plan.
        let mut projected: BTreeMap<String, ResidentTileEntry> = self.resident.clone();
        let mut to_evict: Vec<String> = Vec::new();
        let mut to_load: Vec<String> = Vec::new();

        // 2. Evict all non-active resident tiles strictly beyond evict_radius_m (or absent from index)
        //    ordered least-recently-used first, tie-broken by farthest distance descending, then id.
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

        // Account for in-flight fetches in projected count & bytes so we never over-commit.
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

        // 3. Enforce existing resident count / byte caps (e.g. after a live Tier downgrade),
        //    evicting hysteresis-band tiles first in LRU order, then farthest non-active tiles.
        if projected_count > self.max_resident_tiles || projected_bytes > self.max_bytes {
            let mut pressure_pool: Vec<(bool, u64, f64, String)> = projected
                .values()
                .filter(|entry| active_tile_id != Some(entry.tile_id.as_str()))
                .map(|entry| {
                    let dist = dist_by_id
                        .get(entry.tile_id.as_str())
                        .copied()
                        .unwrap_or(f64::INFINITY);
                    // false = outside load_radius (hysteresis band, evict first)
                    // true  = inside load_radius (evict only if hysteresis band exhausted)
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

        // 4. Build distance-prioritized load queue for missing tiles within load_radius_m
        //    plus the active tile containing pos_enu.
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
        // Active tile strictly first, then nearest centre distance ascending, then tile_id.
        load_candidates.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.total_cmp(&b.1))
                .then_with(|| a.2.tile_id.cmp(&b.2.tile_id))
        });

        // 5. Admit candidates in priority order; if a candidate needs space, evict eligible
        //    non-active tiles (hysteresis-band LRU first, then strictly farther tiles).
        for (is_active, cand_dist, tile) in load_candidates {
            let cand_bytes = tile.estimated_bytes();
            if cand_bytes > self.max_bytes {
                // Single tile alone exceeds tier byte cap; cannot admit without violating budget.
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

            // Simulate evicting eligible non-active tiles to make room for this candidate.
            let mut reclaim_pool: Vec<(bool, u64, f64, String, u64)> = projected
                .values()
                .filter(|entry| active_tile_id != Some(entry.tile_id.as_str()))
                .filter_map(|entry| {
                    let dist = dist_by_id
                        .get(entry.tile_id.as_str())
                        .copied()
                        .unwrap_or(f64::INFINITY);
                    let in_load = dist <= self.load_radius_m;
                    // Always allow evicting hysteresis-band tiles (dist > load_radius_m).
                    // Only evict an in-load tile if we are loading the active tile OR
                    // this resident tile is strictly farther than the candidate.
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

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::super::tile_region::{
        AnchorWgs84, HeightfieldEncoding, TileHeightfield, TileMeshRef, TileSpawn,
        WORLD_TILE_INDEX_SCHEMA,
    };

    const MIB: u64 = 1024 * 1024;
    const SAMPLE_SHA: &str =
        "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789";

    fn make_tile(gx: i32, gz: i32, mesh_bytes: u64) -> TileDescriptor {
        let tile_id = format!("tile_{}_{}", gx.unsigned_abs(), gz.unsigned_abs());
        let tile_id = if gx < 0 || gz < 0 {
            format!(
                "tile_{}{}_{}{}",
                if gx < 0 { "w" } else { "e" },
                gx.unsigned_abs(),
                if gz < 0 { "s" } else { "n" },
                gz.unsigned_abs()
            )
        } else {
            tile_id
        };
        let grid_size = [101, 101];
        let hf_bytes = (grid_size[0] * grid_size[1] * 4) as u64;
        TileDescriptor {
            tile_id: tile_id.clone(),
            grid: [gx, gz],
            label: None,
            origin_enu_m: [gx as f64 * 1000.0, gz as f64 * 1000.0],
            spacing_m: 10.0,
            grid_size,
            bounds_wgs84: None,
            heightfield: TileHeightfield {
                url: format!("/data/open-world/{tile_id}.f32"),
                sha256: SAMPLE_SHA.into(),
                bytes: hf_bytes,
                encoding: HeightfieldEncoding::F32le,
                min_elev_m: Some(500.0),
                max_elev_m: Some(650.0),
            },
            terrain_mesh_10d: if mesh_bytes > 0 {
                Some(TileMeshRef {
                    url: format!("/intenteco/cotter-bend-terrain/dist/world-tiles/{tile_id}.10d"),
                    sha256: SAMPLE_SHA.into(),
                    bytes: mesh_bytes,
                })
            } else {
                None
            },
            road_mesh_10d: None,
            roads: Vec::new(),
            scenery: Vec::new(),
            neighbors: None,
        }
    }

    fn make_grid_index(cols: i32, rows: i32, mesh_bytes: u64) -> WorldTileIndex {
        let mut tiles = Vec::new();
        for gz in 0..rows {
            for gx in 0..cols {
                tiles.push(make_tile(gx, gz, mesh_bytes));
            }
        }
        WorldTileIndex {
            schema: WORLD_TILE_INDEX_SCHEMA.into(),
            version: "1.0.0".into(),
            title: Some("Open World Grid".into()),
            anchor_wgs84: AnchorWgs84 {
                lat: -35.29,
                lon: 149.07,
                alt_m: 541.0,
                label: None,
            },
            tile_size_m: 1000.0,
            load_radius_m: 1600.0,
            evict_radius_m: 2400.0,
            max_resident_tiles: 9,
            default_spawn: "start-bay".into(),
            spawns: vec![TileSpawn {
                id: "start-bay".into(),
                label: "Start Bay".into(),
                position_enu_m: [500.0, 500.0],
                heading_enu: [1.0, 0.0],
                default_mode: "drive".into(),
                default_rig_id: None,
                is_camp_bay: true,
                max_rig_length_m: None,
            }],
            tiles,
            provenance: None,
        }
    }

    #[test]
    fn hysteresis_prevents_boundary_thrashing_on_oscillation() {
        // Two tiles along X: tile_0_0 centre (500, 500), tile_1_0 centre (1500, 500).
        // load_radius = 1100 m, evict_radius = 1500 m.
        let index = make_grid_index(2, 1, 2 * MIB);
        let mut sched = TileStreamScheduler::new(1100.0, 1500.0, 4, 64 * MIB).unwrap();

        // Start at x = 450 (distance to tile_1_0 centre = 1050 m <= 1100 m): both load.
        let p1 = sched.plan_step([450.0, 500.0], 1, &index);
        assert_eq!(p1.to_load, vec!["tile_0_0".to_string(), "tile_1_0".to_string()]);
        assert!(p1.to_evict.is_empty());
        sched.apply_plan(&p1, &index, 1);

        // Oscillate 50 times back and forth across the 1100 m load boundary (x = 300..450,
        // distances to tile_1_0 = 1200 m..1050 m, always < 1500 m evict radius).
        for step in 2..=52 {
            let x = if step % 2 == 0 { 250.0 } else { 450.0 };
            let plan = sched.plan_step([x, 500.0], step, &index);
            assert!(
                plan.is_empty(),
                "step {step} at x={x} thrashed: {plan:?}"
            );
        }

        // Move past evict_radius (x = -50 -> distance to tile_1_0 centre = 1550 m > 1500 m).
        let p_evict = sched.plan_step([-50.0, 500.0], 60, &index);
        assert_eq!(p_evict.to_evict, vec!["tile_1_0".to_string()]);
        assert!(p_evict.to_load.is_empty());
        sched.apply_plan(&p_evict, &index, 60);

        // Step slightly back inside evict_radius (x = 150 -> distance 1350 m > 1100 m load_radius):
        // must remain evicted (no reload thrash).
        let p_stay_evicted = sched.plan_step([150.0, 500.0], 61, &index);
        assert!(p_stay_evicted.is_empty());
    }

    #[test]
    fn loads_in_distance_priority_order_with_active_tile_first() {
        // 5x1 corridor: centres at x = 500, 1500, 2500, 3500, 4500.
        let index = make_grid_index(5, 1, 2 * MIB);
        let mut sched = TileStreamScheduler::new(1600.0, 2400.0, 9, 128 * MIB).unwrap();

        // Position at x = 1800 (inside tile_1_0):
        // Distances to centres:
        // - tile_1_0 (active): 300 m
        // - tile_2_0: 700 m
        // - tile_0_0: 1300 m
        // - tile_3_0: 1700 m (> 1600 m -> excluded)
        let plan = sched.plan_step([1800.0, 500.0], 1, &index);
        assert_eq!(
            plan.to_load,
            vec![
                "tile_1_0".to_string(),
                "tile_2_0".to_string(),
                "tile_0_0".to_string(),
            ]
        );
        assert!(plan.to_evict.is_empty());
    }

    #[test]
    fn evicts_outside_evict_radius_in_lru_order() {
        // 6x1 corridor: tiles 0..6 along X.
        let index = make_grid_index(6, 1, 2 * MIB);
        let mut sched = TileStreamScheduler::new(1200.0, 1800.0, 9, 128 * MIB).unwrap();

        // Pre-populate tiles with staggered LRU timestamps.
        sched.mark_loaded("tile_0_0", 2 * MIB, 15);
        sched.mark_loaded("tile_1_0", 2 * MIB, 5);  // oldest LRU
        sched.mark_loaded("tile_2_0", 2 * MIB, 25); // newest among far tiles
        sched.mark_loaded("tile_5_0", 2 * MIB, 30);

        // Stand in tile_5_0 at (5500, 500): tiles 0, 1, 2 are all > 1800 m away.
        // Eviction order MUST be LRU: tile_1_0 (tick 5), tile_0_0 (tick 15), tile_2_0 (tick 25).
        let plan = sched.plan_step([5500.0, 500.0], 40, &index);
        assert_eq!(
            plan.to_evict,
            vec![
                "tile_1_0".to_string(),
                "tile_0_0".to_string(),
                "tile_2_0".to_string(),
            ]
        );
    }

    #[test]
    fn never_evicts_active_tile_containing_player_position() {
        let index = make_grid_index(3, 1, 4 * MIB);
        // Tight scheduler: max_resident_tiles = 1, tiny evict_radius smaller than half-diagonal!
        let mut sched = TileStreamScheduler::new(100.0, 200.0, 1, 8 * MIB).unwrap();

        // tile_0_0 has the oldest timestamp (tick 1), and pos (50, 50) is inside tile_0_0
        // at distance ~636 m from tile_0_0's centre (500, 500), well beyond evict_radius = 200 m!
        sched.mark_loaded("tile_0_0", 4 * MIB, 1);
        sched.mark_loaded("tile_1_0", 4 * MIB, 100);

        let plan = sched.plan_step([50.0, 50.0], 101, &index);
        assert!(
            !plan.to_evict.contains(&"tile_0_0".to_string()),
            "active tile must never be evicted: {plan:?}"
        );
        assert_eq!(plan.to_evict, vec!["tile_1_0".to_string()]);
        // Active tile timestamp is refreshed to now_tick.
        assert_eq!(sched.resident_entry("tile_0_0").unwrap().last_used_tick, 101);
    }

    #[test]
    fn tier_a_b_c_budget_caps_enforce_bytes_and_resident_counts() {
        // Each tile has ~16 MiB (15.5 MiB mesh + ~40 KiB heightfield).
        let index = make_grid_index(3, 3, 15 * MIB);

        // Tier C: max_bytes = 48 MiB, max_resident_tiles = 4.
        // 3 tiles = ~45.1 MiB fits; 4th tile would push > 60 MiB (> 48 MiB), so cap is 3!
        let mut sched_c = TileStreamScheduler::for_tier("tier-c", &index).unwrap();
        assert_eq!(sched_c.max_bytes, 48 * MIB);
        assert_eq!(sched_c.max_resident_tiles, 4);
        let plan_c = sched_c.plan_step([1500.0, 1500.0], 1, &index);
        assert_eq!(plan_c.to_load.len(), 3);
        assert_eq!(plan_c.to_load[0], "tile_1_1");
        sched_c.apply_plan(&plan_c, &index, 1);
        assert!(sched_c.resident_bytes() <= sched_c.max_bytes);
        assert!(sched_c.resident_count() <= sched_c.max_resident_tiles);

        // Tier B: max_bytes = 96 MiB, max_resident_tiles = 9 -> fits 6 tiles (~90.2 MiB <= 96 MiB).
        let mut sched_b = TileStreamScheduler::for_tier("TierB", &index).unwrap();
        assert_eq!(sched_b.max_bytes, 96 * MIB);
        let plan_b = sched_b.plan_step([1500.0, 1500.0], 1, &index);
        assert_eq!(plan_b.to_load.len(), 6);
        sched_b.apply_plan(&plan_b, &index, 1);
        assert!(sched_b.resident_bytes() <= sched_b.max_bytes);

        // Tier A: max_bytes = 192 MiB -> admits all 9 tiles in the 3x3 ring (~135.3 MiB <= 192 MiB).
        let mut sched_a = TileStreamScheduler::for_tier("TierA", &index).unwrap();
        assert_eq!(sched_a.max_bytes, 192 * MIB);
        let plan_a = sched_a.plan_step([1500.0, 1500.0], 1, &index);
        assert_eq!(plan_a.to_load.len(), 9);
        sched_a.apply_plan(&plan_a, &index, 1);
        assert!(sched_a.resident_bytes() <= sched_a.max_bytes);

        // Live downgrade from Tier A -> Tier C evicts excess tiles while keeping active tile_1_1.
        sched_a.set_tier("tier-c", &index);
        let downgrade = sched_a.plan_step([1500.0, 1500.0], 2, &index);
        assert_eq!(downgrade.to_evict.len(), 6);
        assert!(!downgrade.to_evict.contains(&"tile_1_1".to_string()));
        sched_a.apply_plan(&downgrade, &index, 2);
        assert!(sched_a.resident_bytes() <= 48 * MIB);
        assert!(sched_a.is_resident("tile_1_1"));
    }

    #[test]
    fn constructor_validation_and_in_flight_deduplication() {
        // Invalid hysteresis: evict_radius_m <= load_radius_m must error.
        assert!(TileStreamScheduler::new(1600.0, 1600.0, 9, 64 * MIB).is_err());
        assert!(TileStreamScheduler::new(1600.0, 1200.0, 9, 64 * MIB).is_err());
        assert!(TileStreamScheduler::new(0.0, 1000.0, 9, 64 * MIB).is_err());
        assert!(TileStreamScheduler::new(1000.0, 1500.0, 0, 64 * MIB).is_err());
        assert!(TileStreamScheduler::new(1000.0, 1500.0, 4, 0).is_err());

        let index = make_grid_index(3, 1, 2 * MIB);
        let mut sched = TileStreamScheduler::new(1600.0, 2400.0, 2, 64 * MIB).unwrap();

        let p1 = sched.plan_step([500.0, 500.0], 1, &index);
        assert_eq!(p1.to_load, vec!["tile_0_0".to_string(), "tile_1_0".to_string()]);
        // Mark both in-flight (async fetch pending); next frame must NOT re-queue them.
        for id in &p1.to_load {
            sched.mark_in_flight(id.clone());
        }
        let p2 = sched.plan_step([500.0, 500.0], 2, &index);
        assert!(p2.is_empty());

        // Completing a load clears in-flight and populates resident.
        sched.mark_loaded("tile_0_0", 2 * MIB, 3);
        assert!(sched.is_resident("tile_0_0"));
        assert!(!sched.is_in_flight("tile_0_0"));
    }

    #[test]
    fn continuous_6km_corridor_drive_maintains_sliding_window_and_caps() {
        let index = make_grid_index(6, 1, 6 * MIB);
        let mut sched = TileStreamScheduler::new(1200.0, 2000.0, 3, 24 * MIB).unwrap();

        for step in 0..=60 {
            let x = step as f64 * 95.0 + 50.0; // 50 m -> 5750 m across 6 tiles
            let pos = [x, 500.0];
            let active = index.tile_id_at(pos[0], pos[1]).expect("inside corridor");
            let plan = sched.plan_step(pos, step as u64 + 1, &index);
            assert!(
                !plan.to_evict.contains(&active.to_string()),
                "step {step}: active tile {active} evicted"
            );
            sched.apply_plan(&plan, &index, step as u64 + 1);
            assert!(
                sched.is_resident(active),
                "step {step}: active tile {active} not resident"
            );
            assert!(sched.resident_count() <= 3);
            assert!(sched.resident_bytes() <= 24 * MIB);
        }
    }
}
