//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Subterranean Rhizosphere X-Ray root probing (`WP-48`) and idle ring synchronization.

use super::super::catalog::{SpeciesCatalogEntry, SpeciesLodAsset};
use super::super::instances::{bury_rhizosphere_placement, Placement};
use super::super::locomotion::{catchment_normal_at, catchment_slope_rad_at};
use super::super::*;
use super::cache::{admit_and_cache_hmc_10d, fetch_candidate_bytes};
use super::catchment_plan::PlannedTick;
use super::catchment_setup::CatchmentRuntimeState;
use super::catchment_snapshot::{is_sha_cached, StreamAssetMeta};
use super::hooks::publish_stream_stats;
use super::selection;
use super::species_lod::{candidate_rhizosphere_urls, species_tint};
use qualia_core_db::container_10d::MAGIC_10D;
use std::collections::{BTreeMap, BTreeSet};

#[allow(clippy::too_many_arguments)]
pub(super) async fn probe_and_queue_rhizosphere(
    state: &Shared,
    rt: &mut CatchmentRuntimeState,
    sp: &SpeciesCatalogEntry,
    dist_m: f32,
    max_fetches: usize,
    uncached_scheduled: &mut usize,
    manual_evict_set: &BTreeSet<String>,
    desired: &mut Vec<selection::DesiredAsset>,
    meta_map: &mut BTreeMap<String, StreamAssetMeta>,
) {
    let rhizo_id = format!("{}-rhizosphere", sp.slug);
    let mut effective_rhizo = sp
        .rhizosphere
        .clone()
        .or_else(|| rt.discovered_rhizo_lods.get(&sp.slug).cloned());

    if effective_rhizo.is_none()
        && dist_m <= 65.0
        && !rt.probed_missing_rhizo_slugs.contains(&sp.slug)
        && *uncached_scheduled < max_fetches
    {
        let mut found_lod = None;
        for logical_rhizo in candidate_rhizosphere_urls(sp) {
            for cand_url in crate::runtime::http_fetch::candidate_fetch_urls(&logical_rhizo) {
                if let Ok(raw_bytes) =
                    fetch_candidate_bytes(&cand_url, 16 * 1024 * 1024, None).await
                {
                    if raw_bytes.len() >= 4 && raw_bytes[..4] == MAGIC_10D {
                        if let Ok((final_sha, attested)) =
                            admit_and_cache_hmc_10d(&rhizo_id, &logical_rhizo, &raw_bytes)
                        {
                            found_lod = Some(SpeciesLodAsset {
                                tier: "rhizosphere".into(),
                                distance_band: "rhizosphere".into(),
                                url: logical_rhizo.clone(),
                                remote_url: cand_url,
                                sha256: final_sha,
                                bytes: attested.len() as u64,
                                triangles: 2_400,
                                vertices: 3_600,
                                aabb: None,
                            });
                            break;
                        }
                    }
                }
            }
            if found_lod.is_some() {
                break;
            }
        }
        if let Some(lod_spec) = found_lod {
            *uncached_scheduled += 1;
            if let Some(all_ps) = rt.species_placements.get(&sp.slug) {
                let rhizo_placements: Vec<Placement> = all_ps
                    .iter()
                    .map(|p| {
                        let n = catchment_normal_at(p.translation[0], p.translation[2]);
                        let slope = catchment_slope_rad_at(p.translation[0], p.translation[2]);
                        bury_rhizosphere_placement(p, n, slope)
                    })
                    .collect();
                if let Ok(mut w) = state.try_borrow_mut() {
                    let rhizo_asset = Asset {
                        id: rhizo_id.clone(),
                        url: lod_spec.url.clone(),
                        colour: species_tint(&sp.kingdom, true),
                        sha256: lod_spec.sha256.clone(),
                        placements: rhizo_placements,
                    };
                    if let Some(ex) = w.scene.assets.iter_mut().find(|a| a.id == rhizo_id) {
                        *ex = rhizo_asset;
                    } else {
                        w.scene.assets.push(rhizo_asset);
                    }
                }
            }
            rt.discovered_rhizo_lods
                .insert(sp.slug.clone(), lod_spec.clone());
            effective_rhizo = Some(lod_spec);
        } else {
            rt.probed_missing_rhizo_slugs.insert(sp.slug.clone());
        }
    }

    if let Some(ref rhizo_lod) = effective_rhizo {
        if !manual_evict_set.contains(&rhizo_id)
            && !rt.failed_lod_shas.contains(&rhizo_lod.sha256)
        {
            let cached = is_sha_cached(&rhizo_lod.sha256, &rt.admitted_receipts);
            if cached || *uncached_scheduled < max_fetches {
                if !cached {
                    *uncached_scheduled += 1;
                }
                desired.push(selection::DesiredAsset {
                    id: rhizo_id.clone(),
                    lod_level: selection::LodLevel::Lod1,
                    bytes: rhizo_lod.bytes,
                    triangles: rhizo_lod.triangles,
                    pinned: false,
                });
                meta_map.insert(
                    rhizo_id,
                    StreamAssetMeta {
                        url: rhizo_lod.url.clone(),
                        sha256: rhizo_lod.sha256.clone(),
                        colour: species_tint(&sp.kingdom, true),
                        triangles: rhizo_lod.triangles,
                    },
                );
            } else {
                rt.deferred_fetch_remaining = true;
            }
        }
    }
}

pub(super) fn sync_idle_ring_partitions(
    state: &Shared,
    rt: &mut CatchmentRuntimeState,
    plan: &PlannedTick,
    cam_target: [f32; 3],
) {
    if !plan.tick_ring_partitions.is_empty() {
        if let Ok(mut w) = state.try_borrow_mut() {
            let resident_set: BTreeSet<String> = rt.ledger.resident_ids().into_iter().collect();
            let mut ring_mutated = false;
            for (slug, (near_ps, far_ps)) in &plan.tick_ring_partitions {
                let far_id = format!("{slug}#lod2");
                if resident_set.contains(slug) && resident_set.contains(&far_id) {
                    if let Some(near_a) = w.scene.assets.iter_mut().find(|a| &a.id == slug) {
                        if near_a.placements != *near_ps {
                            near_a.placements = near_ps.clone();
                            let _ = super::slot_sync::with_slot_tracker_mut(|tracker| {
                                tracker.set_instances(&mut w.portal, slug, near_ps)
                            });
                            ring_mutated = true;
                        }
                    }
                    if let Some(far_a) = w.scene.assets.iter_mut().find(|a| a.id == far_id) {
                        if far_a.placements != *far_ps {
                            far_a.placements = far_ps.clone();
                            let _ = super::slot_sync::with_slot_tracker_mut(|tracker| {
                                tracker.set_instances(&mut w.portal, &far_id, far_ps)
                            });
                            ring_mutated = true;
                        }
                    }
                }
            }
            if ring_mutated {
                super::super::instances::invalidate_fast_pack_cache();
            }
        }
    }
    rt.last_cam = cam_target;
    publish_stream_stats(&rt.stats);
}
