// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Native Rust/WASM Multi-Scale Spatio-Temporal Navigator, GIS-Aligned Archival Map Projection,
//! and Sealed Q42 Story & Epistemic Provenance Drawer.
//! Streams directly from `stories_registry_v2.q42`, `australian_history_core_v1.q42`,
//! and `georef_plates_v1.q42`. Zero authored JavaScript. Zero ad-hoc JSON.

mod data;
mod drawer;
mod navigator;
mod story_loader;

pub(super) use navigator::install_spatio_temporal_navigator;
