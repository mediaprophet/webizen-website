// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Per-tick species LOD ranking, catchment road scheduling, multi-ring partitioning, and incremental residency planning.

use super::super::catalog::SpeciesCatalogEntry;
use super::super::instances::Placement;
use super::super::*;
use super::catchment_rhizo::probe_and_queue_rhizosphere;
use super::catchment_setup::CatchmentRuntimeState;
use super::catchment_snapshot::{
    is_sha_cached, schedule_base_and_space_camp, species_in_active_ring_or_range, StreamAssetMeta,
    TickSnapshot,
};
use super::selection;
use super::species_lod::{
    min_distance_to_placements, partition_species_distance_rings, select_catchment_roads_for_spec,
    select_catchment_terrain_for_tier, select_species_effective_lod, select_species_lod_asset,
    select_species_lod_asset_excluding, species_tint, species_visual_rank_bonus_m,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct PlannedTick {
    pub delta: selection::ResidencyDelta,
    pub next_ledger: selection::GpuResidencyLedger,
    pub admitted_ids: BTreeSet<String>,
    pub ordered_ids: Vec<String>,
    pub meta_map: BTreeMap<String, StreamAssetMeta>,
    pub tick_ring_partitions: BTreeMap<String, (Vec<Placement>, Vec<Placement>)>,
    pub manual_evict_set: BTreeSet<String>,
    pub terrain_lod_label: &'static str,
    pub eviction_reason: String,
    pub added_count: usize,
    pub evicted_ids: Vec<String>,
}

pub(super) async fn build_tick_plan(
    state: &Shared,
    rt: &mut CatchmentRuntimeState,
    snap: &TickSnapshot,
    evict_lru_pending: usize,
    activity: &super::super::proximity_scheduler::ProximityActivitySnapshot,
) -> PlannedTick {
    rt.stats.tick_count = rt.stats.tick_count.saturating_add(1);

    let mut manual_evict_set: BTreeSet<String> = BTreeSet::new();
    if evict_lru_pending > 0 {
        let mut lru_candidates: Vec<(u64, String)> = rt
            .ledger
            .resident_ids()
            .into_iter()
            .filter_map(|id| {
                rt.ledger.get(&id).and_then(|entry| {
                    if !entry.pinned {
                        Some((entry.last_used_frame, id))
                    } else {
                        None
                    }
                })
            })
            .collect();
        lru_candidates.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        for (_, evict_id) in lru_candidates.into_iter().take(evict_lru_pending) {
            manual_evict_set.insert(evict_id);
        }
    }

    let (terrain_id, terrain_lod_label, terrain_url, terrain_sha, terrain_bytes, terrain_tris) =
        select_catchment_terrain_for_tier(&rt.tier_id, &rt.terrain_spec);
    let ground_opacity = if snap.rhizo_active { 0.42_f32 } else { 1.0_f32 };

    let mut desired: Vec<selection::DesiredAsset> = Vec::new();
    let mut meta_map: BTreeMap<String, StreamAssetMeta> = BTreeMap::new();
    let mut tick_ring_partitions: BTreeMap<String, (Vec<Placement>, Vec<Placement>)> =
        BTreeMap::new();

    desired.push(selection::DesiredAsset {
        id: terrain_id.to_string(),
        lod_level: if terrain_lod_label == "lod1" {
            selection::LodLevel::Lod1
        } else {
            selection::LodLevel::Lod0
        },
        bytes: terrain_bytes,
        triangles: terrain_tris,
        pinned: true,
    });
    meta_map.insert(
        terrain_id.to_string(),
        StreamAssetMeta {
            url: terrain_url.to_string(),
            sha256: terrain_sha.to_string(),
            colour: [1.0, 1.0, 1.0, ground_opacity],
            triangles: terrain_tris,
        },
    );

    if let Some((roads_id, roads_url, roads_sha, roads_bytes, roads_tris)) =
        select_catchment_roads_for_spec(&rt.terrain_spec)
    {
        desired.push(selection::DesiredAsset {
            id: roads_id.to_string(),
            lod_level: selection::LodLevel::Lod0,
            bytes: roads_bytes,
            triangles: roads_tris,
            pinned: true,
        });
        meta_map.insert(
            roads_id.to_string(),
            StreamAssetMeta {
                url: roads_url.to_string(),
                sha256: roads_sha.to_string(),
                colour: [0.30, 0.31, 0.33, 1.0],
                triangles: roads_tris,
            },
        );
    }

    rt.deferred_fetch_remaining = false;
    let optional_exhibits =
        schedule_base_and_space_camp(rt, snap, &mut desired, &mut meta_map);

    let current_lods = rt.ledger.lod_map();
    let has_placements = !rt.species_placements.is_empty();
    let active_tiles = rt.tile_ring.active_tiles();
    let is_low_tier = !rt.tier_id.eq_ignore_ascii_case("tier-a");
    let (tier_horizon_cap_m, max_species_cap, tier_opt_cap): (f32, usize, usize) =
        if rt.is_software_fallback {
            (78.0, 7, 4)
        } else if rt.is_webgl2_or_mobile {
            (180.0, 22, 16)
        } else if is_low_tier {
            (260.0, 32, 24)
        } else {
            (340.0, usize::MAX, usize::MAX)
        };
    let horizon_m =
        super::super::proximity_scheduler::species_horizon_m(&activity.policy, activity.phase)
            .min(tier_horizon_cap_m);
    let max_fetches = if !snap.has_catchment {
        if rt.is_software_fallback { 0 } else { 4 }
    } else if rt.is_software_fallback || is_low_tier {
        6
    } else if !rt.initial_uploaded {
        8
    } else {
        super::super::proximity_scheduler::max_fetches_per_tick(&activity.policy, activity.phase)
    };
    let opt_cap =
        super::super::proximity_scheduler::optional_exhibit_cap(&activity.policy, activity.phase)
            .min(tier_opt_cap);
    let mut uncached_scheduled: usize = 0;

    let mut ranked_species: Vec<(f32, f32, &SpeciesCatalogEntry)> = snap
        .catalog_species
        .iter()
        .filter(|sp| {
            if manual_evict_set.contains(&sp.slug) {
                return false;
            }
            if !has_placements {
                return true;
            }
            rt.species_placements
                .get(&sp.slug)
                .map(|ps| {
                    !ps.is_empty()
                        && species_in_active_ring_or_range(
                            snap.cam_target,
                            ps,
                            active_tiles,
                            horizon_m,
                        )
                })
                .unwrap_or(false)
        })
        .map(|sp| {
            let dist = rt
                .species_placements
                .get(&sp.slug)
                .map(|ps| min_distance_to_placements(snap.cam_target, ps))
                .unwrap_or(120.0);
            let rank_score = dist - species_visual_rank_bonus_m(sp);
            (rank_score, dist, sp)
        })
        .collect();
    ranked_species.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.2.slug.cmp(&b.2.slug)));

    let fast_vehicle_motion = activity.phase
        == super::super::proximity_scheduler::ActivityPhase::Moving
        && activity.speed_mps > 6.9;
    let cold_species_cap = if rt.is_software_fallback { 0 } else { 4 };
    let mut scheduled_species_count: usize = 0;
    for (_rank_score, dist_m, sp) in ranked_species {
        if !snap.has_catchment && scheduled_species_count >= cold_species_cap {
            rt.deferred_fetch_remaining = true;
            break;
        }
        if dist_m > horizon_m || scheduled_species_count >= max_species_cap {
            continue;
        }
        let prev_lod = current_lods.get(&sp.slug).copied();
        let mut target_lod = if rt.is_software_fallback {
            selection::LodLevel::Lod2
        } else {
            select_species_effective_lod(sp, dist_m, prev_lod, &rt.tier_id, snap.rhizo_active)
        };
        if fast_vehicle_motion && target_lod == selection::LodLevel::Lod0 {
            target_lod = selection::LodLevel::Lod1;
        }
        let mut chosen = if rt.failed_lod_shas.is_empty() {
            select_species_lod_asset(sp, target_lod, snap.rhizo_active)
        } else {
            select_species_lod_asset_excluding(
                sp,
                target_lod,
                snap.rhizo_active,
                &rt.failed_lod_shas,
            )
            .or_else(|| select_species_lod_asset(sp, target_lod, snap.rhizo_active))
        };
        if let Some(ref lod_asset) = chosen {
            if !is_sha_cached(&lod_asset.sha256, &rt.admitted_receipts) {
                if uncached_scheduled >= max_fetches {
                    rt.deferred_fetch_remaining = true;
                    chosen = prev_lod
                        .and_then(|pl| {
                            select_species_lod_asset_excluding(
                                sp,
                                pl,
                                snap.rhizo_active,
                                &rt.failed_lod_shas,
                            )
                        })
                        .filter(|fb| is_sha_cached(&fb.sha256, &rt.admitted_receipts));
                    if let Some(pl) = prev_lod {
                        if chosen.is_some() {
                            target_lod = pl;
                        }
                    }
                } else {
                    uncached_scheduled += 1;
                }
            }
        }
        let mut primary_sha_opt: Option<String> = None;
        if let Some(lod_asset) = chosen {
            scheduled_species_count += 1;
            primary_sha_opt = Some(lod_asset.sha256.clone());
            desired.push(selection::DesiredAsset {
                id: sp.slug.clone(),
                lod_level: target_lod,
                bytes: lod_asset.bytes,
                triangles: lod_asset.triangles,
                pinned: scheduled_species_count <= 4,
            });
            meta_map.insert(
                sp.slug.clone(),
                StreamAssetMeta {
                    url: lod_asset.url,
                    sha256: lod_asset.sha256,
                    colour: species_tint(&sp.kingdom, false),
                    triangles: lod_asset.triangles,
                },
            );
        }

        if target_lod != selection::LodLevel::Lod2
            && sp.kingdom.eq_ignore_ascii_case("flora")
            && primary_sha_opt.is_some()
        {
            if let Some(all_ps) = rt.species_placements.get(&sp.slug) {
                let (near_ps, far_ps) =
                    partition_species_distance_rings(snap.cam_target, all_ps, &rt.tier_id);
                if !near_ps.is_empty() && !far_ps.is_empty() {
                    let far_id = format!("{}#lod2", sp.slug);
                    if !manual_evict_set.contains(&far_id) {
                        let far_cand = if rt.failed_lod_shas.is_empty() {
                            select_species_lod_asset(sp, selection::LodLevel::Lod2, false)
                        } else {
                            select_species_lod_asset_excluding(
                                sp,
                                selection::LodLevel::Lod2,
                                false,
                                &rt.failed_lod_shas,
                            )
                        };
                        if let Some(far_lod) = far_cand
                            .filter(|fl| primary_sha_opt.as_deref() != Some(fl.sha256.as_str()))
                        {
                            let cached_far = is_sha_cached(&far_lod.sha256, &rt.admitted_receipts);
                            if cached_far || uncached_scheduled < max_fetches {
                                if !cached_far {
                                    uncached_scheduled += 1;
                                }
                                tick_ring_partitions.insert(sp.slug.clone(), (near_ps, far_ps));
                                desired.push(selection::DesiredAsset {
                                    id: far_id.clone(),
                                    lod_level: selection::LodLevel::Lod2,
                                    bytes: far_lod.bytes,
                                    triangles: far_lod.triangles,
                                    pinned: false,
                                });
                                meta_map.insert(
                                    far_id,
                                    StreamAssetMeta {
                                        url: far_lod.url,
                                        sha256: far_lod.sha256,
                                        colour: species_tint(&sp.kingdom, false),
                                        triangles: far_lod.triangles,
                                    },
                                );
                            } else {
                                rt.deferred_fetch_remaining = true;
                            }
                        }
                    }
                }
            }
        }

        if snap.rhizo_active && sp.kingdom.eq_ignore_ascii_case("flora") && dist_m <= 85.0 {
            probe_and_queue_rhizosphere(
                state,
                rt,
                sp,
                dist_m,
                max_fetches,
                &mut uncached_scheduled,
                &manual_evict_set,
                &mut desired,
                &mut meta_map,
            )
            .await;
        }
    }

    let mut scheduled_opt = 0usize;
    for opt in optional_exhibits {
        let is_rig_or_camp = opt.id.starts_with("car-passat-b7--")
            || opt.id.starts_with("camper-jayco--")
            || opt.id.starts_with("jayco-")
            || opt.id.starts_with("poiesis-community-")
            || opt.id.starts_with("poiesis-timber-storage-")
            || opt.id.starts_with("cotter-bbq-")
            || opt.id.starts_with("cotter-commons-")
            || opt.id.starts_with("field-studio-operator-desk")
            || opt.id.starts_with("field-studio-operator-laptop")
            || opt.id.starts_with("field-studio-operator-awning");
        let bypass_fetch_cap = snap.has_catchment
            && is_rig_or_camp
            && !rt.is_software_fallback;
        let already_res = rt.ledger.get(&opt.id).is_some();
        if !bypass_fetch_cap && !already_res && scheduled_opt >= opt_cap {
            continue;
        }
        let is_cached = meta_map
            .get(&opt.id)
            .map(|m| is_sha_cached(&m.sha256, &rt.admitted_receipts))
            .unwrap_or(true);
        if !bypass_fetch_cap && !is_cached && uncached_scheduled >= max_fetches {
            rt.deferred_fetch_remaining = true;
            continue;
        }
        if !is_cached {
            uncached_scheduled += 1;
        }
        if !bypass_fetch_cap {
            scheduled_opt += 1;
        }
        desired.push(opt);
    }

    rt.last_activity_phase = Some(activity.phase);
    let mut delta = selection::compute_incremental_delta(&rt.ledger, &desired, rt.stream_frame);
    let desired_id_set: BTreeSet<&str> = desired.iter().map(|d| d.id.as_str()).collect();
    for res_id in rt.ledger.resident_ids() {
        if let Some(entry) = rt.ledger.get(&res_id) {
            if !entry.pinned
                && !desired_id_set.contains(res_id.as_str())
                && !delta.to_drop.contains(&res_id)
            {
                delta.to_drop.push(res_id);
            }
        }
    }

    let eviction_reason = if delta.to_drop.is_empty() {
        String::new()
    } else if !manual_evict_set.is_empty() {
        format!("manual-lru-evict:{}", delta.to_drop.join(","))
    } else if !snap.ring_delta.departing.is_empty() {
        format!("tile-ring-departure:{}", delta.to_drop.join(","))
    } else {
        format!("budget-lru-evict:{}", delta.to_drop.join(","))
    };
    let added_count = delta.to_add.len();
    let evicted_ids = delta.to_drop.clone();

    let mut next_ledger = rt.ledger.clone();
    next_ledger.apply_delta(&delta, rt.stream_frame);
    let admitted_ids: BTreeSet<String> = next_ledger.resident_ids().into_iter().collect();
    let ordered_ids: Vec<String> = desired
        .iter()
        .filter(|d| admitted_ids.contains(&d.id))
        .map(|d| d.id.clone())
        .collect();

    PlannedTick {
        delta,
        next_ledger,
        admitted_ids,
        ordered_ids,
        meta_map,
        tick_ring_partitions,
        manual_evict_set,
        terrain_lod_label,
        eviction_reason,
        added_count,
        evicted_ids,
    }
}
