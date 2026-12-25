//! Board and alight the OCS Star Taxi (SPACE-07).
//!
//! Parked Enhancement prop `ocs-star-taxi` (`did:q42:design:ocs_star_taxi`) becomes a
//! FlyGlide cabin. Not a road-vehicle rig. Generic player only.
//!
//! Integrator (`play.rs` / `input.rs`): `mod space_taxi`; KeyE near taxi on foot boards;
//! KeyF or KeyE while boarded alights at last LocalEnu pose. Do not extend road-vehicle bounds.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(dead_code)]

mod session;
mod world_bridge;

#[cfg(test)]
mod tests;

pub use session::{
    taxi_park_y, BOOSTER_PLUME_SLUG, BOOSTER_PLUME_URL, CHASE_PITCH, CHASE_ZOOM,
    COCKPIT_FIRST_PERSON_ZOOM, EVA_PILOT_SLUG, EVA_PILOT_URL,
    PLAYABLE_SLUG, TAXI_PARK_X, TAXI_PARK_Z,
};
pub use world_bridge::{
    boarded_craft, booster_plume_scale,
    ensure_boarded_chase, handle_world_key, is_boarded, near_visitor, note_world_pose, try_alight_world, try_board_world, walk_avatar_hidden, with_session,
};
