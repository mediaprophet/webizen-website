// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! DEM-conformed hydrology routing, shoreline masks, flow velocity vectors,
//! and CASE-2 / `.emf` complex-permittivity water optics (`SOTA-08`).

pub mod optics;
pub mod routing;

#[cfg(test)]
mod tests;

pub use optics::{
    WaterOpticalEnvelope, WaterOpticsProfile, evaluate_water_optical_envelope,
    water_complex_permittivity_6band,
};
pub use routing::{DemHydrologyConfig, DemHydrologyGrid, HydrologyCellSample};

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub use optics::apply_dem_water_optics_to_portal;
