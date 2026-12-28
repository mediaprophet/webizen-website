// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Community Grounds Civics Kit HUD: 5-Epoch Time Viewport, BayBus & STEM Factor Inspector,
//! and People-Led Community Noticeboard (WP-D).
//!
//! Zero authored JavaScript. Distinguishes `made:CivicsFacility` (people-led civics) from
//! `civics:CivicAsset` (government-owned civic buildings). Never encodes process recipes,
//! municipal jobs/wage sermons, or unquoted site upgrade claims.

#![allow(dead_code)]

#[cfg(target_arch = "wasm32")]
mod dom;
mod epochs;
mod presets;
mod renderer;
mod state;

#[cfg(test)]
mod tests;

pub const INSPECTOR_ROOT_ID: &str = "webizen-civics-inspector";

pub const EVENT_EPOCH_SELECT: &str = "webizen:epoch-select";
pub const EVENT_HMC_CLIP_CYCLE: &str = "webizen:hmc-clip-cycle";
pub const EVENT_COPY_PLACE_URI: &str = "webizen:copy-place-uri";
pub const EVENT_FOCUS_HMC_SLUG: &str = "webizen:focus-hmc-slug";
pub const EVENT_DECISION_PROPOSE: &str = "webizen:decision-propose";

pub const DEFAULT_UNSTREAMED_HMC_SUMMARY: &str =
    "Catalog metadata ready (0 KiB .hmc payload streamed yet)";

pub const ISO_SKID_BAY_COUNT: u8 = 6;
pub const ISO_SKID_BAY_PITCH_M: f64 = 0.90;

pub const PRICE_HONESTY_LABEL: &str =
    "2026 AUD working-assumption (ex-GST) — not a site quote or Place upgrade claim (requires D08 quote & steward consent)";

pub use epochs::TimeViewport;
pub use presets::CivicsArtefactCard;
pub use state::{
    build_embed_iframe_html, build_place_uri, current_epoch, hmc_range_summary_from_federation,
    open_default_kit_inspector, open_inspector, open_noticeboard, parse_query_param, set_epoch,
    set_epoch_silent, trigger_copy_place_uri_and_embed,
};
