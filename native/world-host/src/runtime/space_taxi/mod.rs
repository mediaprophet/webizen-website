// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Board and alight the OCS Star Taxi (SPACE-07).
//!
//! Parked Enhancement prop `ocs-star-taxi` (`did:q42:design:ocs_star_taxi`) becomes a
//! FlyGlide cabin. Not a road-vehicle rig. Generic player only.
//!
//! Integrator (`play.rs` / `input.rs`): `mod space_taxi`; KeyE near taxi on foot boards;
//! KeyF or KeyE while boarded alights at last LocalEnu pose. Do not extend road-vehicle bounds.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

mod session;
mod world_bridge;

#[cfg(test)]
mod tests;

#[allow(unused_imports)]
pub use session::{
    cabin_camera, cabin_eye, planar_distance, taxi_park_y, AlightReceipt, BoardReceipt,
    CabinCamera, SpaceTaxiSession, TaxiAction, TaxiKey, BOARD_RADIUS_M, BOOSTER_PLUME_SLUG,
    BOOSTER_PLUME_URL, CAMPSITE_SPAWN_X, CAMPSITE_SPAWN_Z, CHASE_PITCH, CHASE_ZOOM,
    COCKPIT_FIRST_PERSON_ZOOM, EVA_PILOT_SLUG, EVA_PILOT_URL, PLAYABLE_CRAFT_DID, PLAYABLE_SLUG,
    TAXI_PARK_X, TAXI_PARK_Z,
};
#[allow(unused_imports)]
pub use world_bridge::{
    apply_receipt_value, boarded_craft, booster_plume_scale, camera_parented_to_cabin,
    current_warp_speed_label, current_warp_speed_mps, ensure_boarded_chase, handle_key_core,
    is_boarded, near_visitor, note_core_pose, reset_session, set_warp_throttle, try_alight_core,
    try_board_core, walk_avatar_hidden, with_session,
};
#[cfg(target_arch = "wasm32")]
pub use world_bridge::{handle_world_key, note_world_pose, try_alight_world, try_board_world};
