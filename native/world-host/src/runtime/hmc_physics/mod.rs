// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Self-Contained `.hmc` / `.q42` Physics, Water Buoyancy, Collision, ISO-Skid BayBus & Actuation Engine (`WP-C`).
//! Licensed under Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).
//!
//! Pure-Rust deterministic simulation for Community Grounds / Poiesis made-world artefacts
//! and `eco-intent` flora:
//! - Dual CURIE + full-IRI `QuinIndex` extraction (`made:*` / `<urn:qualia:made:*>`, `design:*`, `qudt:*`, `q42:*`, `civics:*`).
//! - Closed-world STEM validation (`evaluate_stem_compliance`) replicating `rules.n3` / `shapes.shacl.ttl`.
//! - `ZoneWaterField`: `Q42EMF64` v4 header/brick parsing with analytical Cotter River + `natural-pool` / `reed-bed-wetland` fallback,
//!   live `Afloat` pontoon buoyancy (`waterline_y + 0.22 + wave_heave_m + load_sink_m`), walkable pontoon deck,
//!   and `PlayerWaterState` (`Dry` / `Wading` / `Swimming`).
//! - Collision & impact resolution (`StaticStop` rotated OBB + slide, `RootedSway` trunk cylinder + damped `ω = 3.4 rad/s` + ambient breeze,
//!   `YieldThenStop` moored horizontal displacement <= `0.35 m` + contact bob, `Breakable` impulse threshold fracture & epoch reset).
//! - ISO-Skid 6-bay (`0.90 m` pitch) rack seating and `BayBus` net `thermal_export_kw` solver.
//! - Safe `zone.vibe` (`crate::policy::evaluate`) and module-less `actuation.vibe` evaluation.

mod actuation;
mod emf_parser;
mod geometry;
mod live_placements;
mod live_runtime;
mod live_seed;
mod rdf_parse;
mod rdf_spec;
mod skid_rack;
mod stem_compliance;
mod types;
mod water_field;
mod world;
mod world_dynamics;

#[cfg(test)]
mod tests_vibe_live;
#[cfg(test)]
mod tests_world;

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub(crate) use live_placements::apply_physics_placements_to_assets;
pub use live_runtime::{
    evaluate_live_zone_policy, ingest_live_water_emf, raycast_camera_obb_distance,
    register_live_hmc_collider, remove_live_hmc_collider, reset_live_epoch_fractures,
    resolve_walker_obb_and_deck, step_pontoon_and_sway,
};
pub use rdf_spec::extract_all_artefact_specs;
pub use types::{
    ArtefactPhysicsSpec, CollisionResponse, MountKind, SubstrateKind,
    WaterRelation,
};
pub use water_field::{
    sample_active_dem_hydrology, set_active_dem_hydrology, WaterHydrologySample,
};
