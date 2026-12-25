//! Native Rust/WASM Explorer Character Creator, Active Focus Switch (`Character` <-> `Car`),
//! Community Grounds Establishment Tracker, and Bush Time-of-Day Controller.
//!
//! All domain rules, defaults, options, milestones, and time-of-day ecology notes are authored
//! in VibeScript (`/world/explorer-character.vibe`) and evaluated natively via `PoetSnapshot`
//! (`crate::policy::evaluate`). Zero authored JavaScript.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![cfg(target_arch = "wasm32")]

mod actions;
mod bar_render;
mod drawer_render;
mod events;
mod mount;
mod state;

#[allow(unused_imports)]
pub(super) use bar_render::{
    close_drawer, is_drawer_open, navigate_to_manifold, refresh_manifolds,
    sync_clean_view, sync_focus_state, sync_time_preset,
};
pub(super) use mount::spawn_mount;
#[allow(unused_imports)]
pub(super) use state::{
    current_manifold_id, is_embed_mode, sync_atmospheric_transition_veil,
};
