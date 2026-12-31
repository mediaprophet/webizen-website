// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Post-first-paint live GPU streaming loop for active regional terrain and admitted asset rings.

use super::super::*;
use super::catchment_fetch::fetch_and_prepare_batch;
use super::catchment_plan::build_tick_plan;
use super::catchment_rhizo::sync_idle_ring_partitions;
use super::catchment_setup::{
    initialize_catchment_state, prefetch_stage0_terrain, wait_for_first_paint_ready,
};
use super::catchment_snapshot::take_tick_snapshot;
use super::catchment_upload::upload_catchment_batch;
use super::hooks::{
    install_stream_hooks, publish_stream_stats, take_pending_stream_commands, StreamStatsSnapshot,
};
use super::sleep_ms;
use super::worker_bridge::WorkerAssetBridge;

/// Spawn the post-first-paint live GPU streaming loop for the 600 m catchment terrain
/// (`terrain-v2`) and all `intenteco` species (`se-australia-catchment.q42` +
/// `species-catalog.q42`). Respects `TierA`/`TierB`/`TierC` budgets via
/// [`super::selection::GpuResidencyLedger`], resolves assets through Cache API + Tier 1/Tier 2
/// allowlisted mirrors, and reacts to camera motion, place changes, and Rhizosphere X-Ray.
pub(in crate::runtime) fn spawn_catchment_streaming_loop(
    state: Shared,
    tier_id: String,
    tier_budget: super::super::graphics::TierBudget,
) {
    wasm_bindgen_futures::spawn_local(async move {
        install_stream_hooks();
        let worker_pool = Rc::new(WorkerAssetBridge::new());
        let tile_ring = super::super::gis_join::ActiveTileRing::new(9);
        let init_hmc_tel = super::hmc_chunk_streamer::with_hmc_streamer(|s| s.telemetry());
        let stats = StreamStatsSnapshot {
            worker_active: worker_pool.is_active(),
            worker_scope: worker_pool.scope_label(),
            worker_status: worker_pool.status_label().into(),
            worker_transport: worker_pool.transport_label(),
            budget_max_bytes: tier_budget.max_gpu_memory_bytes as u64,
            budget_max_triangles: tier_budget.max_resident_triangles,
            active_tier: tier_id.clone(),
            streaming_phase: "waiting-first-paint".into(),
            last_stream_note: "waiting-first-paint".into(),
            cooked_10d_meshes: init_hmc_tel.cooked_10d_meshes,
            m64_cells: init_hmc_tel.m64_cells,
            ..Default::default()
        };
        publish_stream_stats(&stats);

        while super::super::world_grid::active_region_id().is_empty() {
            sleep_ms(300).await;
        }
        prefetch_stage0_terrain(&worker_pool, &tier_id);
        wait_for_first_paint_ready(&state).await;
        // Load & execute both capability metadata and a real DEM hydrology solver export inside
        // `webizen_gis_bg.wasm`, plus one real HTTP 206 ranged `.hmc` slice via `webizen_worker_bg.wasm`.
        #[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
        {
            wasm_bindgen_futures::spawn_local(async {
                if let Err(err) = super::super::gis_ingest::webizen_gis_probe_capabilities().await {
                    web_sys::console::warn_1(&err);
                }
                let dem = vec![
                    482.0_f32, 481.5, 481.0, 481.5,
                    481.5, 480.2, 479.8, 480.8,
                    481.0, 479.6, 478.9, 480.1,
                    481.4, 480.5, 479.9, 481.0,
                ];
                if let Err(err) = super::super::gis_ingest::webizen_gis_solve_dem_hydrology(dem, 4, 4, 479.5).await {
                    web_sys::console::warn_1(&err);
                }
            });
            let range_pool = worker_pool.clone();
            wasm_bindgen_futures::spawn_local(async move {
                if let Err(err) = range_pool
                    .fetch_ranged_verified(
                        "/intenteco/cotter-bend-river/dist/cotter-bend-river.hmc",
                        0,
                        4095,
                        4096,
                    )
                    .await
                {
                    web_sys::console::warn_1(&err);
                }
            });
        }

        let Some(mut rt) = initialize_catchment_state(
            &state,
            tier_id,
            tier_budget,
            worker_pool,
            tile_ring,
            stats,
        )
        .await
        else {
            return;
        };

        loop {
            sleep_ms(if !rt.initial_uploaded || rt.deferred_fetch_remaining {
                60
            } else {
                240
            })
            .await;
            if super::super::world_grid::active_region_id().is_empty() {
                continue;
            }
            rt.stream_frame = rt.stream_frame.saturating_add(1);
            let (mut force_tick, evict_lru_pending) = take_pending_stream_commands();
            if super::hooks::take_graphics_recovered_rehydrate() {
                rt.hydrated_textures.clear();
                force_tick = true;
            }
            let activity = super::super::proximity_scheduler::current_activity_snapshot();
            let phase_changed = activity.phase == super::super::proximity_scheduler::ActivityPhase::Idle
                && rt.last_activity_phase
                    != Some(super::super::proximity_scheduler::ActivityPhase::Idle);

            if super::super::locomotion::current_regime()
                != super::super::ocs_frames::ScaleRegime::LocalEnu
            {
                rt.paused_for_space = true;
                rt.stats.last_stream_note = "catchment-paused-space".into();
                rt.stats.streaming_phase = "space".into();
                publish_stream_stats(&rt.stats);
                continue;
            }
            if rt.paused_for_space {
                rt.paused_for_space = false;
                force_tick = true;
            }

            let Some(snap) = take_tick_snapshot(
                &state,
                &mut rt,
                force_tick,
                evict_lru_pending,
                phase_changed,
                &activity,
            ) else {
                if state
                    .try_borrow()
                    .map(|w| w.ewm.is_none())
                    .unwrap_or(false)
                {
                    return;
                }
                continue;
            };

            let plan = build_tick_plan(&state, &mut rt, &snap, evict_lru_pending, &activity).await;

            if rt.initial_uploaded
                && snap.has_catchment
                && plan.delta.is_empty()
                && !force_tick
                && plan.manual_evict_set.is_empty()
                && snap.rhizo_active == rt.last_rhizo
                && snap.place_id == rt.last_place
            {
                sync_idle_ring_partitions(&state, &mut rt, &plan, snap.cam_target);
                continue;
            }

            let Some(batch) = fetch_and_prepare_batch(&state, &mut rt, &snap, &plan).await else {
                continue;
            };

            upload_catchment_batch(&state, &mut rt, &snap, plan, batch).await;
        }
    });
}
