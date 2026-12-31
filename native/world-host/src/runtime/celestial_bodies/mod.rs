// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! True-scale planetary CDLOD (`R = 6,371,010 m`), Rayleigh/Mie atmosphere limb,
//! Reverse-Z Infinite `Depth32Float` frustum, and 14+ Solar System body instancing.
//!
//! When `ScaleRegime != LocalEnu`, instance Earth (+ `MESH_EARTH_ATMOSPHERE`), and at
//! `HeliocentricIcrf` / `GalacticCosmos` all 14 Solar System bodies (`Sun`, `Mercury`,
//! `Venus`, `Earth`, `Moon`, `Mars`, `Phobos`, `Deimos`, `Ceres`, `Jupiter`, `Saturn`,
//! `Uranus`, `Neptune`, `Pluto`) + Starman exhibit at true camera-relative `f64 -> f32`
//! metric coordinates and true physical radii (no fake `[24, 175] km` shell squash).

mod catalog;
mod cdlod;
mod ephemeris;
mod instancing;
mod placement;

#[cfg(test)]
mod tests_catalog;
#[cfg(test)]
mod tests_instancing;

pub use catalog::{
    bodies_for_regime, is_celestial_mesh_id, is_celestial_or_space_enhancement_url,
    CELESTIAL_ASSETS, FRAME_EARTH, MESH_EARTH_ATMOSPHERE,
};
pub use cdlod::{
    compute_earth_limb_geometry, earth_atmosphere_limb_params,
    evaluate_atmosphere_limb_transmittance_rgb, reverse_z_depth_at_distance,
    reverse_z_infinite_perspective, select_cdlod_level, select_visible_cdlod_patches,
    synthesize_cubed_sphere_globe_mesh, synthesize_cubed_sphere_patch_mesh, AtmosphereLimbParams,
    CdlodPatchKey, ColdBootGlobeMesh, CubeFace, EarthLimbGeometry, ATMOSPHERE_TOP_RADIUS_M,
};
pub use ephemeris::{epoch_tdb_to_jd, propagate_body_icrf_m, SolarSystemBody, EARTH_MEAN_RADIUS_M, J2000_JD};
pub use instancing::{
    body_world_pos, chase_space_camera_world, composed_origin_world, enforce_body_exclusion,
    instance_celestial_bodies, instance_celestial_bodies_at_jd, nearest_body_surface_distance_m,
};
pub use placement::{
    horizon_gpu_placement_with_spin, recommended_camera_near_far_m, recommended_camera_near_m,
    EARTH_SOLAR_ORBIT_ALTITUDE_M,
};
