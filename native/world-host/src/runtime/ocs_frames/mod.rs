// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Hierarchical World-to-Cosmos OCS Frame Tree & Camera-Relative Floating Origin,
//! plus OCS co-located infosphere (Noosphere) on Physical Earth. Public place IRIs only.
//! Does not invent RealmClass cyber.

mod colocated;
mod compass;
mod origin;
mod origin_pose;
mod tree;
mod tree_q42;

#[cfg(test)]
mod tests_compass;
#[cfg(test)]
mod tests_core;
#[cfg(test)]
mod tests_w4_pose;

pub use colocated::{
    colocated_stack, infosphere_layer, ocs_cosmic_hierarchy_label, ocs_cosmic_hierarchy_level,
};
pub use compass::{
    camera_icrf_unit_vec, camera_scene_forward_unit_vec, format_cosmic_compass,
    icrf_vec_to_scene_vec, ra_dec_deg_to_icrf_unit,
};
pub use origin::{
    ausgeoid2020_undulation_m, cotter_datum_anchor, ecef_to_enu, ecef_to_heliocentric_icrf_m,
    enu_to_ecef, galactic_to_heliocentric_icrf_m, geodesic_direct, geodesic_intermediate,
    geodesic_inverse, geodetic_to_ecef_m, heliocentric_icrf_to_ecef_m,
    heliocentric_icrf_to_galactic_m, icrf_to_galactic_matrix, rebase_floating_origin_xyz,
    rebase_to_camera_f32, select_regime_for_altitude_m, select_regime_with_hysteresis,
    split_f64_to_cell_residual, FloatingOrigin, OcsCosmicRegime, OcsDatumAnchor,
    OcsFloatingOrigin64, OcsGalacticPose64, OcsRebaseDelta64, OcsScaleRegime, OcsXyzRebaseDelta,
    OcsXyzRebaseTargets, RebaseDelta, ScaleRegime, WorldPos64, AU_M, CISLUNAR_TO_HELIOCENTRIC_M,
    COTTER_DATUM_ELEV_AHD_M, COTTER_DATUM_ID, COTTER_DATUM_LAT_DEG, COTTER_DATUM_LON_DEG,
    COTTER_DATUM_SRID_EPSG, COTTER_DATUM_VERTICAL_EPSG, COTTER_DATUM_WGS84_EPSG,
    DEFAULT_ENU_REBASE_THRESHOLD_M, DEFAULT_POSE_CELL_SIZE_M, ENU_ANCHOR_SNAP_M,
    HELIOCENTRIC_TO_GALACTIC_M, HYSTERESIS_BAND_FRACTION, INTERSTELLAR_TO_GALACTIC_M,
    KILOPARSEC_M, LIGHT_YEAR_M, LOCAL_TO_PLANETARY_M, OCS_CISLUNAR_TO_HELIOCENTRIC_ALT_M,
    OCS_HELIOCENTRIC_TO_GALACTIC_ALT_M, OCS_HELIOCENTRIC_TO_INTERSTELLAR_ALT_M,
    OCS_INTERSTELLAR_TO_GALACTIC_ALT_M, PARSEC_M, PLANETARY_TO_HELIOCENTRIC_M,
};
pub use origin_pose::{
    cosmic_regime_for_pose, node_galactic_pose, pose_to_render_f32,
    rebase_floating_origin_xyz_for_host, reconcile_core_and_space_pose,
    update_floating_origin_from_pose,
};
pub use tree::{OcsFrameNode, OcsFrameTree};
