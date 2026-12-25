//! Post-step resident asset streaming, vehicle/wildlife instance sync, and throttled EWM state publish.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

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
                instances_dirty |= apply_vehicle_scene_placements(w, &vehicle_snapshot);
                apply_vehicle_camera_dt(w, &vehicle_snapshot, sim_dt_s);
            } else if vehicle_mode_changed || camp_anim_dirty || need_asset_sync {
                instances_dirty |= apply_vehicle_scene_placements(w, &vehicle_snapshot);
            }
            if should_animate_wildlife {
                let anim_s = PLAY_BRIDGE.with(|b| {
                    let mut br = b.borrow_mut();
                    br.last_wildlife_sync_ms = stamp;
                    br.wildlife_clock_s
                });
                instances_dirty |= apply_wildlife_scene_placements(w, &vehicle_snapshot, anim_s);
                instances_dirty |= apply_player_explorer_placement(w, &vehicle_snapshot, anim_s);
            } else if actively_walking {
                let anim_s = PLAY_BRIDGE.with(|b| b.borrow().wildlife_clock_s);
                instances_dirty |= apply_player_explorer_placement(w, &vehicle_snapshot, anim_s);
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
