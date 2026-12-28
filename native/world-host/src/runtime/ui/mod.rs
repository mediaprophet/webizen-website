//! World-host native HUD, drawers, controls, telemetry, and DOM bridge.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

mod anatomy_drawer;
mod cartridge_deck_ui;
mod compass;
mod controls;
mod dash_phone;
mod diagnostics_drawer;
mod download;
mod drawers;
mod events_sky;
mod explore_hud;
mod field_guide_drawer;
mod help_hud;
mod hud_listeners;
mod hud_styles;
mod hud_sync;
mod minimap;
mod mode_bar;
mod radial_orb;
mod reference;
mod star_taxi_overlay;
mod state;
mod stats_drawer;
#[cfg(test)]
mod tests;
mod touch_controls;
mod tour_controls;
mod vehicle_hud;
mod vehicle_hud_sync;
mod vibe_hud;

use super::*;

pub(super) use controls::{install_controls, set_purpose};
pub(super) use drawers::{close_atlas_drawer_public, install_panel_toggle, navigate_world_zone};
pub(crate) use events_sky::{
    apply_atmosphere_spec, emit_custom_event, refresh_streaming_status_pill,
};
pub(super) use events_sky::{apply_time_of_day, apply_time_of_day_utc, parse_utc_query_param};
pub(super) use mode_bar::sync_mode_ui;
pub(super) use state::{
    button, is_clean_view, set_text_if_present, toggle_clean_view,
};
pub(crate) use vibe_hud::request_vibe_hud_refresh;
