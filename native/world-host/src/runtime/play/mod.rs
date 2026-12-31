// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Play mode: the visitor shifts from observer to agent.
//!
//! Play is a host stance, not a sequence action (it does not occupy an
//! action slot). Clicking a mesh opens a toolbox of permitted Q42 actions
//! authored `rel:aboutGroup` that group. SPARQL is queried at pick time;
//! QuinIndex `about` is the source of truth when SPARQL returns no rows.
//! Do not mint camp.rs. Do not special-case group ids in this module.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(unused_imports)]

mod ambient_encounters;
mod ambient_propulsion_streams;
mod anatomy_atlas;
mod anatomy_stream;
mod bridge;
mod cabin_hud;
mod camera_sync;
mod celestial_placements;
mod celestial_stream;
mod character_placement;
mod continuum_open_earth_hooks;
mod convertible_craft_placements;
mod craft_flight;
mod dynamic_packs;
mod era_vehicles;
mod ewm_tick;
mod ewm_tick_publish;
mod geometry_obstacles;
mod interaction_camera;
mod keyboard_dispatch;
mod lights_sync;
mod local_asset_streams;
mod orb_and_visit_events;
pub(crate) mod physics;
mod picking;
mod picking_math;
mod place_relocation;
mod play_mode_ui;
mod prelude;
mod space_camp;
mod space_camp_camera;
mod space_camp_terrestrial;
mod space_placements;
mod state;
mod telemetry_bridge;
mod toolbox_dom;
mod vehicle_events;
mod vehicle_placements;
pub(crate) mod vehicles;
mod wildlife_habitat;
mod wildlife_placements;
mod world_events;

#[cfg(test)]
mod tests;

use super::{JsValue, Shared};

pub(crate) use era_vehicles::set_community_grounds_digests;
pub(crate) use vehicle_placements::set_vehicle_origin_offsets;

// --- Public-to-`runtime` exports (exact parity with monolithic `play.rs`) ---
pub(crate) use bridge::{
    current_ocs_frame_id, current_rhizosphere_lens, drive_region_terrain_at,
    find_nearest_catchment_placement, init_ewm_bridge, register_catchment_biosphere,
    resolve_active_ocs_frame, update_ewm_stream_telemetry,
};
pub(crate) use cabin_hud::{
    cabin_hud_live, charted_path_picker_entries, select_charted_path,
};
pub(crate) use camera_sync::drive_position;
pub(crate) use craft_flight::{
    apply_drive_mouse_orbit, apply_drive_wheel_zoom, convertible_craft_hud_telemetry,
    convertible_craft_identity, is_convertible_craft_flying, on_terrestrial_place_selected,
    prepare_orbital_entry_from_place, proximity_interaction_hint,
    toggle_convertible_craft_flight,
};
pub(crate) use ewm_tick::tick_ewm_and_vehicles;
pub(crate) use geometry_obstacles::{install_drive_region, live_ground_at};
pub(crate) use interaction_camera::{follow_camera, interact_nearest, refresh_toolbox};
pub(crate) use picking::{
    consume_pick, navigate_or_inspect_at, open_context_menu_at, pick_at,
};
pub(crate) use picking_math::html_class;
pub(crate) use space_camp::tick_space_camp;
pub(crate) use state::{
    configure_plenum_gpu_backend, plenum_gpu_telemetry_json, plenum_quality_scalar,
    record_plenum_slab_mount, register_plenum_hmc_actor, CabinHudLive, CatchmentPlacementRef,
    EwmStreamTelemetry, ProximityPrompt,
};
pub(crate) use telemetry_bridge::{
    active_camera_obstacles_3d, append_live_water_wakes, is_interior_or_bonnet_vehicle_camera,
    is_vehicle_active, live_camera_ground_at, note_manual_camera_pan, publish_ewm_state,
    step_frame_quality_governor,
};

// --- Cartridge pin/origin hooks (coordinator populates from `webizen_cartridge::CartridgeAssetRegistry`) ---
pub(crate) use anatomy_atlas::{
    cartridge_origin_wgs84, catchment_origin_wgs84, clear_cartridge_pin_map,
    clinical_expected_sha256, set_cartridge_origin_wgs84, set_cartridge_pin_map,
};

// --- Internal-to-`play` cross-submodule imports ---
use ambient_encounters::apply_ambient_encounters;
use ambient_propulsion_streams::{
    request_local_ambient_wildlife_stream, request_local_propulsion_kit_stream,
};
use anatomy_atlas::{
    clean_anatomy_organ_slug, humancentrichealth_asset_spec, humancentrichealth_asset_specs,
    is_explorer_tim_subject, sanitize_anatomy_organ, CATCHMENT_ORIGIN_ALT_M,
    CATCHMENT_ORIGIN_LAT_DEG, CATCHMENT_ORIGIN_LON_DEG, EXPLORER_TIM_SUBJECT_ID,
    EXPLORER_TIM_SUBJECT_LABEL, HUMANCENTRICHEALTH_RAW_BASE,
};
#[cfg(test)]
use anatomy_atlas::{humancentrichealth_expected_sha256, verify_and_pin_clinical_10d_bytes};
use anatomy_stream::{apply_subject_aware_anatomy, request_humancentrichealth_anatomy_stream};
use bridge::{ensure_parked_trailer_clearance, is_thruster_plume_asset_id};
use cabin_hud::{load_charted_paths, load_space_datasets};
use camera_sync::{
    apply_vehicle_camera, apply_vehicle_camera_dt, detail_bool, detail_f64, detail_str,
    event_detail, is_editable_target, match_drive_pedal_key, safe_toggle_pointer_lock,
    set_drive_pedal_flag, set_vehicle_active,
};
#[cfg(target_arch = "wasm32")]
use celestial_placements::celestial_has_id;
use celestial_placements::{apply_celestial_scene_placements, upsert_single_placement};
use celestial_stream::{
    request_celestial_stream, request_local_pilot_stream, request_local_plume_stream,
};
use character_placement::{
    apply_player_explorer_placement, flush_resident_instances, sync_vehicle_scene_placements,
    wrap_angle_pi,
};
use convertible_craft_placements::apply_convertible_craft_and_propulsion_placements;
use craft_flight::{
    combined_vehicle_input, publish_vehicle_state, publish_vehicle_state_with_policy,
    toggle_warp_drive,
};
#[cfg(target_arch = "wasm32")]
use craft_flight::spawn_craft_propulsion_vibe_loader;
use dynamic_packs::install_dynamic_pack_listeners;
use era_vehicles::{
    compute_safe_visit_landing, is_community_grounds_place, request_community_grounds_stream,
    resolve_era_vehicle_spec, resolve_place_coords, EraVehicleSpec,
};
use ewm_tick_publish::ewm_tick_sync_and_publish;
use geometry_obstacles::{
    avoid_vehicle_xz, baked_mesh_placement_3d, clamp_outside_camp_obstacles,
    parse_weather_regime, slide_outside_dynamic_obstacles, sync_dynamic_obstacles_from_scene,
    quat_mul, quat_rotate, quat_yaw_pitch_roll, sample_footprint_plane,
    weather_regime_sky_params,
};
use keyboard_dispatch::install_keyboard_listeners;
use lights_sync::{start_ewm_state_loop, sync_dynamic_scene_lights};
use local_asset_streams::{
    request_local_explorer_stream, request_local_jayco_stream, request_local_river_habitat_stream,
    resolve_explorer_tim_pose,
};
use orb_and_visit_events::{install_orb_and_visit_listeners, install_vehicle_controls};
use picking::{
    classify_picked_asset_kind, display_label_for_picked_asset, epistemic_badge_for_asset,
};
use picking_math::{better_hit, consider_point, nearest_asset, screen_from_world, uploaded_ids};
use place_relocation::{relocate_to_place, request_era_vehicle_stream};
use play_mode_ui::{
    enter_play, install_escape, install_toggle, install_toolbox, leave_play, toggle_play,
};
use space_camp::SpaceCampTickCtx;
use space_camp_camera::apply_space_camp_scene_and_camera;
use space_camp_terrestrial::tick_space_camp_local_enu;
use space_placements::{
    apply_booster_plume_placement, apply_eva_pilot_placement, apply_space_taxi_placement,
    space_taxi_flight_rotation,
};
use state::{
    LivePlayBridge, PlayerExplorerState, PlenumRuntimeState, VehicleKeyState,
    EMPTY_COPY, LAST_SCENE_LIGHTS_SIG, OBSERVE_STATUS, PICK_SLOP_FRAC, PICK_SLOP_MAX,
    PICK_SLOP_MIN, PLAY_BRIDGE, PLAY_PITCH_FLOOR, PLAY_STATUS, PLAY_ZOOM,
};
use toolbox_dom::{
    close_toolbox, fill_toolbox, instrument_species_for_asset, placement_for_semantic,
    render_toolbox, show_empty_toolbox, species_for_asset,
};
use vehicle_events::install_vehicle_event_listeners;
use vehicle_placements::apply_vehicle_scene_placements;
use wildlife_habitat::{
    classify_fauna_habitat, default_fauna_root_joint, enforce_cotter_habitat_xz, FaunaHabitatKind,
};
use wildlife_placements::apply_wildlife_scene_placements;
use world_events::install_world_config_listeners;

pub(super) fn install(state: &Shared) -> Result<(), JsValue> {
    install_toggle(state)?;
    install_toolbox(state)?;
    install_escape(state)?;
    install_vehicle_controls(state)?;
    start_ewm_state_loop(state)?;
    load_charted_paths(state);
    load_space_datasets(state);
    #[cfg(target_arch = "wasm32")]
    super::explorer_ui::spawn_mount(state.clone());
    Ok(())
}
