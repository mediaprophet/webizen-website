// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Interactive OpenStreetMap & Multi-Layer Australian GIS Slippy Map (`#native-atlas-drawer`).

mod canvas_painter;
mod controls;
mod features;
mod inspector_dom;
mod interactions;
mod labels;
mod mercator;
mod overlays;
mod tile_fetcher;
mod types;

pub(super) use controls::{install_atlas_drawer, on_atlas_open};
