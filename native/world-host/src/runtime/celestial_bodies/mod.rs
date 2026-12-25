//! Celestial GPU instances and floating-origin rebase (SPACE-10, NAV-04 Option A).
//!
//! When `ScaleRegime != LocalEnu`, instance Earth (+ atmosphere), and at
//! HeliocentricIcrf also Moon, Sun, and the Starman exhibit, at
//! `rebase_to_camera_f32(composed origin)` scaled by `OcsFrameNode.radius_m`.
//! LocalEnu emits nothing so the 500 m ENU rebase is unchanged.
//!
//! Integrator: `mod celestial_bodies;` in `runtime.rs`. Celestial `.10d` are
//! Enhancement files under `/intenteco/celestial-*` and `/poiesis/starman-roadster-exhibit/`
//! that Range in when `ScaleRegime` leaves `LocalEnu`.
//! On cold boot before `.10d` streams arrive, [`synthesize_cold_boot_globe_mesh`] provides
//! mathematical WGS84/ICRF ellipsoid/sphere geometry directly from geodetic parameters.
//! Do not fetch `.10d` globes at woodland boot. Do not compile `.10d` bytes into wasm.
//! `play.rs` calls [`instance_celestial_bodies`] each frame after they admit.
//! Do not teleport `earth-solar-orbit` to 420 m.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(dead_code)]

mod catalog;
mod instancing;
mod placement;

#[cfg(test)]
mod tests_catalog;
#[cfg(test)]
mod tests_instancing;

pub use catalog::{
    bodies_for_regime, is_celestial_mesh_id, is_celestial_or_space_enhancement_url, CELESTIAL_ASSETS, FRAME_EARTH,
    MESH_EARTH_ATMOSPHERE,
};
pub use instancing::{
    body_world_pos, chase_space_camera_world, composed_origin_world,
    enforce_body_exclusion, instance_celestial_bodies, nearest_body_surface_distance_m,
};
pub use placement::{
    horizon_gpu_placement_with_spin, recommended_camera_near_far_m, EARTH_SOLAR_ORBIT_ALTITUDE_M,
};
