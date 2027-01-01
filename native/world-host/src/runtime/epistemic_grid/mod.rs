// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! OCS Epistemic 10D Grid, Parent Socket Mount & Ecological Proximity Placement Engine.
//!
//! Architectural invariant:
//! - Reality (surveyed terrain, LiDAR/DEM, empirical camp/infrastructure) forms the immutable
//!   `Empirical` base-coat anchored to real WGS84 coordinates (`OcsGridAnchor`).
//! - Bitemporal ecological estimates (`ModelEstimate`), community proposals (`Hypothesis`),
//!   structured civics.au branches (`Counterfactual`), and creative realms (`Fictional`)
//!   layer non-destructively over the exact same OCS coordinates.
//! - Zero external JS dependencies: compiles cleanly on both `wasm32-unknown-unknown` and
//!   native `cargo test --lib`.

mod classification;
mod proximity;
mod semantics;
mod spatial;

#[cfg(test)]
mod tests;

#[allow(unused_imports)]
pub use classification::{
    evaluate_cell_epistemic_confidence, evaluate_plenum_cell_provenance, resolve_asset_epistemic,
    CellEpistemicProvenance, EpistemicClass, EpistemicConfidence,
};
#[allow(unused_imports)]
pub use proximity::{generate_tree_proximity_halo, slope_grounded_y};
#[allow(unused_imports)]
pub use semantics::{
    active_epistemic_policy, epistemic_placement_telemetry_json, is_excluded_by_semantics,
    is_placement_epistemically_visible, parse_scenario_branch_token, placement_semantics,
    register_exclusion_zone, register_placement_semantics, resolve_wgs84_to_local_enu,
    set_epistemic_policy, EpistemicVisibilityPolicy, PlacementSemanticRecord,
};
#[allow(unused_imports)]
pub use spatial::{
    ExclusionGrid, ExclusionMask, ExclusionZone, OcsGridAnchor, ParentSocketMount,
    SocketMountResult,
};
