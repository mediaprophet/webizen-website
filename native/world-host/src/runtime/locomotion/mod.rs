// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Playable locomotion, deterministic 600 m catchment terrain physics,
//! catchment-to-orbit flight, and mobile virtual joystick normalization.
//! Generic player only: no per-scene or per-species hardcoding.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

mod core;
mod core_step;
#[cfg(target_arch = "wasm32")]
mod effects;
#[cfg(target_arch = "wasm32")]
mod input;
mod math;
#[cfg(target_arch = "wasm32")]
mod state;
mod terrain;
#[cfg(target_arch = "wasm32")]
mod tick;
mod types;

#[cfg(test)]
mod tests_core;
#[cfg(test)]
mod tests_terrain;

pub use self::core::{set_cartridge_default_spawn, LocomotionCore};
#[cfg(target_arch = "wasm32")]
pub use input::{
    apply_look_input, apply_zoom_input, clear_all_inputs, clear_joystick_input,
    keydown_mods, keyup, set_joystick_input, set_vertical_input, set_walk_goal_world,
    tap_terrain_at,
};
pub use math::fly_speed_mps;
#[cfg(target_arch = "wasm32")]
pub use state::{
    active_walk_zoom, anatomy_xray_active, current_mode, current_regime,
    ensure_walk_mode, place_walker_at, rhizosphere_xray_active,
    set_anatomy_xray, set_mode, set_perspective, set_posture, set_rhizosphere_xray,
    set_walk_pitch_override, third_person_active, toggle_anatomy_xray, toggle_crouch, toggle_perspective,
    toggle_rhizosphere_xray, toggle_sit, trigger_jump, walker_full_state, walker_pose,
    with_core_mut,
};
pub use terrain::{
    catchment_normal_at, catchment_river_x, catchment_slope_rad_at, clear_dem_heightfield,
    cotter_blended_dem_height, cotter_natural_height, register_dem_heightfield_f32,
    register_dem_heightfield_from_f32_bytes, safe_walk_ground_height, sample_active_dem_height,
    sample_contact_plane, shift_active_dem_origin, terrain_datum_at, terrain_height_at,
};
#[cfg(target_arch = "wasm32")]
pub use tick::tick;
pub use types::{
    ExplorerPosture, MovementMode, CATCHMENT_WATER_LEVEL_M, EYE_HEIGHT_M, JOYSTICK_MAX_RADIUS_PX, SIT_EYE_HEIGHT_M,
};
