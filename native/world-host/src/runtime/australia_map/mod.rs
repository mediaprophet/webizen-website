//! Interactive OpenStreetMap & Multi-Layer Australian GIS Slippy Map (`#native-atlas-drawer`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0 (Permissive Commons;
//! UDHR Article 27(2) / ICESCR Article 15(1)(c)).

mod canvas_painter;
mod controls;
mod features;
mod features_data;
mod inspector_dom;
mod interactions;
mod labels;
mod mercator;
mod overlays;
mod tile_fetcher;
mod types;

pub(super) use controls::{install_atlas_drawer, on_atlas_open};
