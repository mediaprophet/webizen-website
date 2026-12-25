//! Hierarchical World-to-Cosmos OCS Frame Tree & Camera-Relative Floating Origin,
//! plus OCS co-located infosphere (Noosphere) on Physical Earth. Public place IRIs only.
//! Does not invent RealmClass cyber.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(dead_code)]

mod colocated;
mod compass;
mod origin;
mod tree;
mod tree_q42;

#[cfg(test)]
mod tests_compass;
#[cfg(test)]
mod tests_core;

pub use colocated::{
    colocated_stack, infosphere_layer,
};
pub use compass::{
    camera_scene_forward_unit_vec, format_cosmic_compass, icrf_vec_to_scene_vec, ra_dec_deg_to_icrf_unit,
};
pub use origin::{
    enu_to_ecef, rebase_to_camera_f32,
    select_regime_for_altitude_m, select_regime_with_hysteresis, FloatingOrigin, RebaseDelta,
    ScaleRegime, WorldPos64, DEFAULT_ENU_REBASE_THRESHOLD_M, HYSTERESIS_BAND_FRACTION, LOCAL_TO_PLANETARY_M,
    PLANETARY_TO_HELIOCENTRIC_M,
};
pub use tree::{OcsFrameNode, OcsFrameTree};
