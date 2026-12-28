// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Hierarchical World-to-Cosmos OCS Frame Tree & Camera-Relative Floating Origin,
//! plus OCS co-located infosphere (Noosphere) on Physical Earth. Public place IRIs only.
//! Does not invent RealmClass cyber.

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
    ausgeoid2020_undulation_m, cotter_datum_anchor, ecef_to_enu, ecef_to_heliocentric_icrf_m,
    enu_to_ecef, galactic_to_heliocentric_icrf_m, geodesic_direct, geodesic_intermediate,
    geodesic_inverse, geodetic_to_ecef_m, heliocentric_icrf_to_ecef_m,
    heliocentric_icrf_to_galactic_m, icrf_to_galactic_matrix, rebase_to_camera_f32,
    select_regime_for_altitude_m, select_regime_with_hysteresis, FloatingOrigin, OcsDatumAnchor,
    OcsFloatingOrigin64, OcsGalacticPose64, OcsRebaseDelta64, OcsScaleRegime, RebaseDelta,
    ScaleRegime, WorldPos64, COTTER_DATUM_ELEV_AHD_M, COTTER_DATUM_ID, COTTER_DATUM_LAT_DEG,
    COTTER_DATUM_LON_DEG, COTTER_DATUM_SRID_EPSG, COTTER_DATUM_VERTICAL_EPSG,
    COTTER_DATUM_WGS84_EPSG, DEFAULT_ENU_REBASE_THRESHOLD_M, ENU_ANCHOR_SNAP_M,
    HYSTERESIS_BAND_FRACTION, LOCAL_TO_PLANETARY_M, PLANETARY_TO_HELIOCENTRIC_M,
};
pub use tree::{OcsFrameNode, OcsFrameTree};
