//! Live diegetic OCS Star Taxi cabin HUD (SPACE-08).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Four additive panels (regime, USRI, path, Grok). Visible only while boarded
//! on `did:q42:design:ocs_star_taxi`. Live strings; not the produce PNG.
//! Does not write native HUD bar ids (`native-compass-*`, `native-veh-*`).
//! Grok is local (no network). Integrator overlays from `ui.rs` when
//! `boarded_craft` is set; HUD no-ops until then.

#![allow(dead_code)]

#[cfg(target_arch = "wasm32")]
mod dom;
mod model;

#[cfg(test)]
mod tests;

/// Playable cabin DID. Starman exhibit is not this craft.
pub const PLAYABLE_CRAFT_DID: &str = "did:q42:design:ocs_star_taxi";
/// Scene slug / boarding receipt value from SPACE-07.
pub const PLAYABLE_CRAFT_SLUG: &str = "ocs-star-taxi";

pub const HUD_ROOT_ID: &str = "star-taxi-hud";
pub const PANEL_REGIME_ID: &str = "star-taxi-hud-regime";
pub const PANEL_USRI_ID: &str = "star-taxi-hud-usri";
pub const PANEL_PATH_ID: &str = "star-taxi-hud-path";
pub const PANEL_COPILOT_ID: &str = "star-taxi-hud-copilot";
pub const MINIMIZE_BUTTON_ID: &str = "star-taxi-hud-minimize";
pub const SWX_DETAILS_ID: &str = "star-taxi-hud-swx";
pub const SWX_MODE_BADGE_ID: &str = "star-taxi-swx-mode";
pub const SWX_SOLAR_WIND_ID: &str = "star-taxi-swx-l1";
pub const SWX_GEOMAG_ID: &str = "star-taxi-swx-geomag";
pub const SWX_TOGGLE_BUTTON_ID: &str = "star-taxi-swx-toggle";
pub const STARS_TOGGLE_BUTTON_ID: &str = "star-taxi-stars-toggle";

pub const PANEL_IDS: [&str; 4] = [
    PANEL_REGIME_ID,
    PANEL_USRI_ID,
    PANEL_PATH_ID,
    PANEL_COPILOT_ID,
];

#[cfg(target_arch = "wasm32")]
pub use dom::{install, overlay_when_boarded};
pub use model::{
    ingest_copilot_line,
    set_minimized, CabinHudInput,
};
