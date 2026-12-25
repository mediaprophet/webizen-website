//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Tier-bounded LRU GPU Residency Manager, incremental add/drop delta solver,
//! and far-ring texture eviction (`WP-09`).

use super::{LodLevel, TierBudget};
use std::collections::{BTreeMap, BTreeSet};

/// One asset currently resident in GPU memory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResidentAsset {
    pub id: String,
    pub lod_level: LodLevel,
    pub bytes: u64,
    pub triangles: u64,
    pub last_used_frame: u64,
    pub pinned: bool,
}

/// One asset requested by the active camera/place window at a target LOD.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesiredAsset {
    pub id: String,
    pub lod_level: LodLevel,
    pub bytes: u64,
    pub triangles: u64,
    pub pinned: bool,
}

/// A resident asset whose LOD level should be swapped in-place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LodTransition {
    pub id: String,
    pub from_lod: LodLevel,
    pub to_lod: LodLevel,
    pub bytes: u64,
    pub triangles: u64,
}

/// Minimal incremental GPU residency transition computed by [`compute_incremental_delta`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResidencyDelta {
    pub to_add: Vec<DesiredAsset>,
    pub to_drop: Vec<String>,
    pub to_upgrade_lod: Vec<LodTransition>,
    pub to_downgrade_lod: Vec<LodTransition>,
    pub projected_bytes: u64,
    pub projected_triangles: u64,
}

impl ResidencyDelta {
    pub fn is_empty(&self) -> bool {
        self.to_add.is_empty()
            && self.to_drop.is_empty()
            && self.to_upgrade_lod.is_empty()
            && self.to_downgrade_lod.is_empty()
    }
}

/// Snapshot of current GPU residency against the active [`TierBudget`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResidencyStats {
    pub tier_id: &'static str,
    pub resident_count: usize,
    pub total_bytes: u64,
    pub total_triangles: u64,
    pub max_bytes: u64,
    pub max_triangles: u64,
}

/// LRU GPU residency ledger bounded by the active [`TierBudget`].
#[derive(Clone, Debug)]
pub struct GpuResidencyLedger {
    pub budget: TierBudget,
    entries: BTreeMap<String, ResidentAsset>,
}

impl GpuResidencyLedger {
    pub fn new(budget: TierBudget) -> Self {
        Self {
            budget,
            entries: BTreeMap::new(),
        }
    }

    pub fn set_budget(&mut self, budget: TierBudget) {
        self.budget = budget;
    }

    pub fn budget(&self) -> TierBudget {
        self.budget
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, id: &str) -> Option<&ResidentAsset> {
        self.entries.get(id)
    }

    pub fn resident_ids(&self) -> Vec<String> {
        self.entries.keys().cloned().collect()
    }

    pub fn total_bytes(&self) -> u64 {
        self.entries.values().map(|a| a.bytes).sum()
    }

    pub fn total_triangles(&self) -> u64 {
        self.entries.values().map(|a| a.triangles).sum()
    }

    pub fn stats(&self) -> ResidencyStats {
        ResidencyStats {
            tier_id: self.budget.tier_id,
            resident_count: self.entries.len(),
            total_bytes: self.total_bytes(),
            total_triangles: self.total_triangles(),
            max_bytes: self.budget.max_bytes,
            max_triangles: self.budget.max_triangles,
        }
    }

    pub fn lod_map(&self) -> BTreeMap<String, LodLevel> {
        self.entries
            .iter()
            .map(|(id, asset)| (id.clone(), asset.lod_level))
            .collect()
    }

    pub fn upsert(&mut self, asset: ResidentAsset) {
        self.entries.insert(asset.id.clone(), asset);
    }

    pub fn touch(&mut self, id: &str, frame: u64) {
        if let Some(entry) = self.entries.get_mut(id) {
            entry.last_used_frame = frame;
        }
    }

    pub fn remove(&mut self, id: &str) -> Option<ResidentAsset> {
        self.entries.remove(id)
    }

    /// Apply a computed [`ResidencyDelta`] to the ledger after GPU upload/eviction succeeds.
    pub fn apply_delta(&mut self, delta: &ResidencyDelta, current_frame: u64) {
        for id in &delta.to_drop {
            self.entries.remove(id);
        }
        for swap in delta
            .to_upgrade_lod
            .iter()
            .chain(delta.to_downgrade_lod.iter())
        {
            if let Some(entry) = self.entries.get_mut(&swap.id) {
                entry.lod_level = swap.to_lod;
                entry.bytes = swap.bytes;
                entry.triangles = swap.triangles;
                entry.last_used_frame = current_frame;
            }
        }
        for added in &delta.to_add {
            self.entries.insert(
                added.id.clone(),
                ResidentAsset {
                    id: added.id.clone(),
                    lod_level: added.lod_level,
                    bytes: added.bytes,
                    triangles: added.triangles,
                    last_used_frame: current_frame,
                    pinned: added.pinned,
                },
            );
        }
    }
}

/// Compute the minimal incremental add/drop/LOD-swap delta between the current
/// [`GpuResidencyLedger`] and `desired_window`, evicting least-recently-used
/// non-pinned assets whenever the active [`TierBudget`] would be exceeded.
pub fn compute_incremental_delta(
    ledger: &GpuResidencyLedger,
    desired_window: &[DesiredAsset],
    current_frame: u64,
) -> ResidencyDelta {
    let mut desired_order: Vec<&DesiredAsset> = Vec::with_capacity(desired_window.len());
    let mut desired_map: BTreeMap<&str, &DesiredAsset> = BTreeMap::new();
    for item in desired_window {
        if desired_map.insert(item.id.as_str(), item).is_none() {
            desired_order.push(item);
        }
    }

    let mut projected: BTreeMap<String, ResidentAsset> = ledger.entries.clone();
    let mut to_add: Vec<DesiredAsset> = Vec::new();
    let mut to_upgrade_lod: Vec<LodTransition> = Vec::new();
    let mut to_downgrade_lod: Vec<LodTransition> = Vec::new();

    for desired in &desired_order {
        if let Some(existing) = projected.get_mut(&desired.id) {
            existing.last_used_frame = current_frame;
            existing.pinned = desired.pinned;
            if desired.lod_level.is_higher_detail_than(existing.lod_level) {
                to_upgrade_lod.push(LodTransition {
                    id: desired.id.clone(),
                    from_lod: existing.lod_level,
                    to_lod: desired.lod_level,
                    bytes: desired.bytes,
                    triangles: desired.triangles,
                });
                existing.lod_level = desired.lod_level;
                existing.bytes = desired.bytes;
                existing.triangles = desired.triangles;
            } else if desired.lod_level.is_lower_detail_than(existing.lod_level) {
                to_downgrade_lod.push(LodTransition {
                    id: desired.id.clone(),
                    from_lod: existing.lod_level,
                    to_lod: desired.lod_level,
                    bytes: desired.bytes,
                    triangles: desired.triangles,
                });
                existing.lod_level = desired.lod_level;
                existing.bytes = desired.bytes;
                existing.triangles = desired.triangles;
            } else {
                existing.bytes = desired.bytes;
                existing.triangles = desired.triangles;
            }
        } else {
            projected.insert(
                desired.id.clone(),
                ResidentAsset {
                    id: desired.id.clone(),
                    lod_level: desired.lod_level,
                    bytes: desired.bytes,
                    triangles: desired.triangles,
                    last_used_frame: current_frame,
                    pinned: desired.pinned,
                },
            );
            to_add.push((*desired).clone());
        }
    }

    let mut projected_bytes: u64 = projected.values().map(|a| a.bytes).sum();
    let mut projected_triangles: u64 = projected.values().map(|a| a.triangles).sum();
    let max_bytes = ledger.budget.max_bytes;
    let max_triangles = ledger.budget.max_triangles;

    let mut to_drop: Vec<String> = Vec::new();

    if projected_bytes > max_bytes || projected_triangles > max_triangles {
        let mut lru_candidates: Vec<(u64, String)> = projected
            .values()
            .filter(|a| !a.pinned && !desired_map.contains_key(a.id.as_str()))
            .map(|a| (a.last_used_frame, a.id.clone()))
            .collect();
        lru_candidates.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

        for (_, id) in lru_candidates {
            if projected_bytes <= max_bytes && projected_triangles <= max_triangles {
                break;
            }
            if let Some(removed) = projected.remove(&id) {
                projected_bytes = projected_bytes.saturating_sub(removed.bytes);
                projected_triangles = projected_triangles.saturating_sub(removed.triangles);
                to_drop.push(id);
            }
        }
    }

    if projected_bytes > max_bytes || projected_triangles > max_triangles {
        let mut idx = to_add.len();
        while idx > 0 && (projected_bytes > max_bytes || projected_triangles > max_triangles) {
            idx -= 1;
            if to_add[idx].pinned {
                continue;
            }
            let cancelled = to_add.remove(idx);
            if let Some(removed) = projected.remove(&cancelled.id) {
                projected_bytes = projected_bytes.saturating_sub(removed.bytes);
                projected_triangles = projected_triangles.saturating_sub(removed.triangles);
            }
        }
    }

    if projected_bytes > max_bytes || projected_triangles > max_triangles {
        let mut idx = to_upgrade_lod.len();
        while idx > 0 && (projected_bytes > max_bytes || projected_triangles > max_triangles) {
            idx -= 1;
            let id = to_upgrade_lod[idx].id.clone();
            let Some(prev) = ledger.entries.get(&id) else {
                continue;
            };
            let is_pinned = projected.get(&id).map(|a| a.pinned).unwrap_or(false);
            if is_pinned {
                continue;
            }
            to_upgrade_lod.remove(idx);
            if let Some(entry) = projected.get_mut(&id) {
                projected_bytes = projected_bytes.saturating_sub(entry.bytes) + prev.bytes;
                projected_triangles =
                    projected_triangles.saturating_sub(entry.triangles) + prev.triangles;
                entry.lod_level = prev.lod_level;
                entry.bytes = prev.bytes;
                entry.triangles = prev.triangles;
            }
        }
    }

    ResidencyDelta {
        to_add,
        to_drop,
        to_upgrade_lod,
        to_downgrade_lod,
        projected_bytes,
        projected_triangles,
    }
}

/// Compute texture SHA-256 hex digests bound to `evicted_asset_ids` that are no longer
/// referenced by any asset in `retained_asset_ids`.
pub fn unreferenced_evicted_textures(
    evicted_asset_ids: &[String],
    retained_asset_ids: &BTreeSet<String>,
    textures_by_asset: &BTreeMap<String, Vec<String>>,
) -> Vec<String> {
    if evicted_asset_ids.is_empty() {
        return Vec::new();
    }
    let mut active_textures: BTreeSet<&str> = BTreeSet::new();
    for kept_id in retained_asset_ids {
        if let Some(shas) = textures_by_asset.get(kept_id) {
            for sha in shas {
                active_textures.insert(sha.as_str());
            }
        }
    }
    let mut to_evict: BTreeSet<String> = BTreeSet::new();
    for ev_id in evicted_asset_ids {
        if retained_asset_ids.contains(ev_id) {
            continue;
        }
        if let Some(shas) = textures_by_asset.get(ev_id) {
            for sha in shas {
                if !sha.is_empty() && !active_textures.contains(sha.as_str()) {
                    to_evict.insert(sha.clone());
                }
            }
        }
    }
    to_evict.into_iter().collect()
}

/// Evict unreferenced far-ring textures from `QualiaPortal` GPU residency (`WP-09`).
#[cfg(target_arch = "wasm32")]
pub fn evict_unloaded_textures(
    portal: &mut qualia_core_db::QualiaPortal,
    evicted_texture_shas: &[String],
) -> usize {
    let mut evicted = 0usize;
    for sha in evicted_texture_shas {
        if portal.evict_texture(sha) {
            evicted += 1;
        }
    }
    evicted
}

/// Evict GPU textures exclusively owned by `evicted_asset_ids`, pruning their entries
/// from `textures_by_asset` and returning the evicted SHA-256 hex digests (`WP-09`).
#[cfg(target_arch = "wasm32")]
pub fn evict_far_ring_asset_textures(
    portal: &mut qualia_core_db::QualiaPortal,
    evicted_asset_ids: &[String],
    retained_asset_ids: &BTreeSet<String>,
    textures_by_asset: &mut BTreeMap<String, Vec<String>>,
) -> Vec<String> {
    let candidate_shas =
        unreferenced_evicted_textures(evicted_asset_ids, retained_asset_ids, textures_by_asset);
    let mut evicted_shas = Vec::with_capacity(candidate_shas.len());
    for sha in candidate_shas {
        if portal.evict_texture(&sha) {
            evicted_shas.push(sha);
        } else {
            evicted_shas.push(sha);
        }
    }
    for ev_id in evicted_asset_ids {
        if !retained_asset_ids.contains(ev_id) {
            textures_by_asset.remove(ev_id);
        }
    }
    evicted_shas
}
