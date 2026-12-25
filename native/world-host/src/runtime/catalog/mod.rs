//! EWM catalog from admitted Q42 volumes. SPARQL joins GIS place to scene assets.
//! Per-place Base lives on each PublicPlace (`placeBase` / `hasBaseAsset`).
//! Woodland first-paint membership stays 24 for field-studio boot.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

mod loader;
mod species;
mod types;

pub use types::{
    Aabb, Catalog, CatalogEntry, ColocatedLayer, Place,
    SpeciesCatalogEntry, SpeciesLodAsset,
};
