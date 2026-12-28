// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Post-step resident asset streaming, live `SKL2` palette stepping, continuous 60 Hz ethology
//! + GPU wind uniform sync, vehicle/wildlife instance sync, and throttled EWM state publish.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;
use std::cell::Cell;

thread_local! {
    static LAST_SYNC_STAMP_MS: Cell<f64> = const { Cell::new(0.0) };
}

fn next_real_sync_dt_s(stamp: f64, fallback_dt_s: f64) -> f64 {
    LAST_SYNC_STAMP_MS.with(|cell| {
        let prev = cell.get();
        cell.set(stamp);
        if prev > 0.0 && stamp.is_finite() && stamp > prev {
            ((stamp - prev) / 1000.0).clamp(1.0 / 240.0, 0.25)
        } else if fallback_dt_s.is_finite() && fallback_dt_s > 0.0 {
            fallback_dt_s.clamp(1.0 / 240.0, 0.25)
        } else {
            1.0 / 60.0
        }
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn ewm_tick_sync_and_publish(
    state: &Shared,
    w: &mut World,
    stamp: f64,
    sim_dt_s: f64,
    in_local_enu: bool,
    vehicle_active: bool,
    actively_walking: bool,
    should_animate_wildlife: bool,
    env_instances_moved: bool,
    camp_anim_dirty: bool,
    vehicle_mode_changed: bool,
    should_publish: bool,
    last_asset_count: usize,
    last_upload_parts: usize,
    vehicle_snapshot: &VehicleRig,
) -> Result<(), JsValue> {
    #[cfg(target_arch = "wasm32")]
    super::anatomy_stream::ensure_anatomy_peel_window_hook(state);

    let real_dt_s = next_real_sync_dt_s(stamp, sim_dt_s);

    // Always step live `SKL2` GPU palette and continuous 60 Hz ethology + GPU wind cohorts on
    // every LocalEnu frame (including idle boot), never skipping when `wildlife_homes` is empty.
    if in_local_enu {
        let _ = super::super::rigging::step_skl2_palette(real_dt_s);
        let region = PLAY_BRIDGE.with(|b| b.borrow().drive_region.clone());
        let (visitor_xz, visitor_vel_xz) = if vehicle_active {
            (
                [vehicle_snapshot.x, vehicle_snapshot.z],
                [
                    -vehicle_snapshot.yaw.sin() * vehicle_snapshot.speed_mps,
                    -vehicle_snapshot.yaw.cos() * vehicle_snapshot.speed_mps,
                ],
            )
        } else if current_mode() == MovementMode::WalkExplore {
            let (wp, _, ws, _, _, _, wd) = super::super::locomotion::walker_full_state();
            ([wp[0], wp[2]], [wd[0] * ws, wd[1] * ws])
        } else {
            ([w.camera.target[0] as f64, w.camera.target[2] as f64], [0.0, 0.0])
        };
        let wind_changed = super::super::ethology::step_live_ethology_tick(
            real_dt_s,
            visitor_xz,
            visitor_vel_xz,
            |px, pz| live_ground_at(px, pz, region.as_deref()),
        );
        if wind_changed {
            let center_xz = [w.camera.target[0], w.camera.target[2]];
            super::super::terrain_grid::sync_portal_biome_wind_if_dirty(
                &mut w.portal,
                center_xz,
                super::super::vehicle::CATCHMENT_WATER_LEVEL_M as f32,
            );
        }
        let _ = super::super::ethology::publish_live_ethology_telemetry();
        let _ = super::super::rigging::publish_live_rigging_telemetry(w);
    }

    let parts_len = w
        .upload
        .get("parts")
        .and_then(Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);
    let scene_assets_changed = in_local_enu
        && !w.upload.is_null()
        && (w.scene.assets.len() != last_asset_count || parts_len != last_upload_parts);

    if (in_local_enu
        && (vehicle_active
            || actively_walking
            || should_animate_wildlife
            || env_instances_moved
            || camp_anim_dirty
            || scene_assets_changed))
        || should_publish
    {
        let mut instances_dirty = env_instances_moved;
        if in_local_enu {
            if w.ewm.is_some() && super::super::stream::upload_has_catchment_terrain(&w.upload) {
                request_local_jayco_stream(state, w);
                request_local_explorer_stream(state, w);
                request_local_river_habitat_stream(state, w);
                request_local_ambient_wildlife_stream(state, w);
            }
            let cur_assets_len = w.scene.assets.len();
            let cur_upload_parts = w
                .upload
                .get("parts")
                .and_then(Value::as_array)
                .map(Vec::len)
                .unwrap_or(0);
            let need_asset_sync = !w.upload.is_null()
                && (cur_assets_len != last_asset_count || cur_upload_parts != last_upload_parts);
            if need_asset_sync {
                PLAY_BRIDGE.with(|b| {
                    let mut br = b.borrow_mut();
                    br.last_scene_asset_count = cur_assets_len;
                    br.last_upload_part_count = cur_upload_parts;
                });
            }
            if vehicle_active {
                instances_dirty |= apply_vehicle_scene_placements(w, vehicle_snapshot);
                apply_vehicle_camera_dt(w, vehicle_snapshot, real_dt_s);
            } else if vehicle_mode_changed || camp_anim_dirty || need_asset_sync {
                instances_dirty |= apply_vehicle_scene_placements(w, vehicle_snapshot);
            }
            if should_animate_wildlife {
                let anim_s = PLAY_BRIDGE.with(|b| {
                    let mut br = b.borrow_mut();
                    br.last_wildlife_sync_ms = stamp;
                    br.wildlife_clock_s
                });
                instances_dirty |= apply_wildlife_scene_placements(w, vehicle_snapshot, anim_s);
                instances_dirty |= apply_player_explorer_placement(w, vehicle_snapshot, anim_s);
            } else if actively_walking || vehicle_mode_changed {
                let anim_s = PLAY_BRIDGE.with(|b| b.borrow().wildlife_clock_s);
                instances_dirty |= apply_player_explorer_placement(w, vehicle_snapshot, anim_s);
            }
            if instances_dirty {
                flush_resident_instances(w);
            }
        }
        if should_publish {
            PLAY_BRIDGE.with(|b| {
                b.borrow_mut().last_publish_ms = stamp;
            });
            publish_ewm_state(w);
        }
    }
    Ok(())
}
