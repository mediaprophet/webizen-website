//! Native Rust/WASM Multi-Scale Spatio-Temporal Navigator, GIS-Aligned Archival Map Projection,
//! and Sealed Q42 Story & Epistemic Provenance Drawer.
//! Streams directly from `stories_registry_v2.q42`, `australian_history_core_v1.q42`,
//! and `georef_plates_v1.q42`. Zero authored JavaScript. Zero ad-hoc JSON.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

mod data;
mod drawer;
mod fallback_exhibits;
mod navigator;
mod story_loader;

pub(super) use navigator::install_spatio_temporal_navigator;
#[allow(unused_imports)]
pub(super) use story_loader::install_story_drawer_async;
