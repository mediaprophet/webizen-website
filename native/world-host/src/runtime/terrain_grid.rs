// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! WASM runtime terrain adapter re-exporting platform-neutral `crate::terrain_grid`
//! and uploading live `ethology::current_biome_wind_uniform()` to `QualiaPortal` (`MAJOR #6`).

use super::*;
pub(crate) use crate::terrain_grid::{
    clear_active_terrain, live_terrain_normal_at, raycast_live_terrain,
    register_terrain_height_grid_from_10d, sample_active_terrain_height,
};
use std::cell::RefCell;

struct CachedGrassPatch {
    samples: Vec<[f32; 4]>,
    dim: (u32, u32),
    min_xz: [f32; 2],
    max_xz: [f32; 2],
    cfg: qualia_core_db::render::gpu::GrassScatterConfig,
}

thread_local! {
    static CACHED_GRASS_PATCH: RefCell<Option<CachedGrassPatch>> = const { RefCell::new(None) };
}

pub(super) fn live_terrain_or_catchment_ground_at(x: f64, z: f64) -> f64 {
    sample_active_terrain_height(x, z).unwrap_or_else(|| play::live_camera_ground_at(x, z))
}

/// Zero-alloc axis-aligned rounded-rectangle signed distance in XZ (negative inside).
#[inline]
fn rounded_rect_sdf_xz(x: f32, z: f32, min_x: f32, max_x: f32, min_z: f32, max_z: f32, r: f32) -> f32 {
    let cx = 0.5 * (min_x + max_x);
    let cz = 0.5 * (min_z + max_z);
    let hx = (0.5 * (max_x - min_x) - r).max(0.0);
    let hz = (0.5 * (max_z - min_z) - r).max(0.0);
    let dx = (x - cx).abs() - hx;
    let dz = (z - cz).abs() - hz;
    dx.max(0.0).hypot(dz.max(0.0)) + dx.max(dz).min(0.0) - r
}

/// Zero-alloc spatial exclusion mask suppressing grass blades inside vehicle/camper/solar/clearing
/// pads and around the active driving rig so no blades clip through tires, skirts, or panels.
#[inline]
pub(crate) fn is_camp_grass_excluded_xz(
    x: f32,
    z: f32,
    active_rig_xz: Option<[f32; 2]>,
    cotter_active: bool,
) -> bool {
    // Active Passat B7 / trailer rig footprint at any yaw (1.84m x 4.76m + skirt/door clearance).
    if let Some([rx, rz]) = active_rig_xz {
        if rx.is_finite() && rz.is_finite() && (x - rx).hypot(z - rz) <= 3.3 {
            return true;
        }
    }
    if !cotter_active {
        return false;
    }
    // Parked Passat B7 default pad around (-22.0, 28.0), kept east of river edge (x >= -24.5).
    if rounded_rect_sdf_xz(x, z, -24.5, -18.6, 24.6, 31.4, 1.4) <= 0.0 {
        return true;
    }
    // Jayco 1980s vintage camper & extended awning pad around (-14.6, 27.6).
    if rounded_rect_sdf_xz(x, z, -18.0, -11.4, 24.0, 31.2, 1.5) <= 0.0 {
        return true;
    }
    // Connecting campsite gravel clearing / walkway between Passat and Jayco.
    if rounded_rect_sdf_xz(x, z, -23.6, -12.6, 25.4, 30.8, 1.2) <= 0.0 {
        return true;
    }
    // Portable solar panel array anchors at (-22.5, 33.1), (-19.8, 33.1), (-17.4, 32.7).
    if rounded_rect_sdf_xz(x, z, -24.0, -15.8, 31.2, 34.7, 1.1) <= 0.0 {
        return true;
    }
    false
}

/// Samples a `64x64` patch from the active `.10d` terrain mesh and configures
/// GPU-driven Bézier grass scatter (`biome_grass.wgsl`) with live `BiomeWindUniformGpu`,
/// excluding water banks, steep cliffs, campsite clearing, vehicles, camper, and solar array.
pub(in crate::runtime) fn sync_portal_biome_grass_from_active_terrain(
    portal: &mut QualiaPortal,
    center_xz: [f32; 2],
    water_level_y: f32,
) {
    if super::locomotion::current_regime() != super::ocs_frames::ScaleRegime::LocalEnu {
        portal.clear_biome_grass();
        return;
    }
    const DIM: u32 = 64;
    const HALF_SPAN: f32 = 34.0;
    let min_xz = [center_xz[0] - HALF_SPAN, center_xz[1] - HALF_SPAN];
    let max_xz = [center_xz[0] + HALF_SPAN, center_xz[1] + HALF_SPAN];
    let denom = (DIM - 1) as f32;
    let cotter_active = super::world_grid::regional_render::is_cotter_region_active();
    let rig_xz = super::play::drive_position();
    let active_rig_xz = (rig_xz[0].is_finite() && rig_xz[1].is_finite())
        .then_some([rig_xz[0] as f32, rig_xz[1] as f32]);
    let mut samples = Vec::with_capacity((DIM * DIM) as usize);
    let mut hits = 0usize;
    for iz in 0..DIM {
        let z = min_xz[1] + (max_xz[1] - min_xz[1]) * (iz as f32 / denom);
        for ix in 0..DIM {
            let x = min_xz[0] + (max_xz[0] - min_xz[0]) * (ix as f32 / denom);
            if is_camp_grass_excluded_xz(x, z, active_rig_xz, cotter_active) {
                // Force both height and normal rejection gates in biome_grass_scatter_indirect.
                samples.push([water_level_y - 2.0, 0.0, -1.0, 0.0]);
                continue;
            }
            if let Some((h, norm)) =
                crate::terrain_grid::sample_active_terrain_surface(x as f64, z as f64)
            {
                hits += 1;
                samples.push([h as f32, norm[0], norm[1], norm[2]]);
            } else {
                samples.push([water_level_y - 1.0, 0.0, 1.0, 0.0]);
            }
        }
    }
    if hits < 16 {
        return;
    }
    // Natural Australian river-valley tussock profile: tighter clumps, finer arching blades,
    // staying cleanly inside the 65,536 GPU blade instance budget.
    let cfg = qualia_core_db::render::gpu::GrassScatterConfig {
        water_level_y,
        water_margin_y: 0.22,
        min_normal_y: 0.80,
        cell_size_m: 0.64,
        min_height_m: 0.10,
        max_height_m: 0.36,
        density_threshold: 0.58,
        max_blades_per_cell: 8.0,
        min_half_width_m: 0.008,
        max_half_width_m: 0.017,
        min_lean: 0.28,
        max_lean: 0.68,
        root_sink_m: 0.020,
    };
    let wind = super::ethology::current_biome_wind_uniform();
    if portal
        .set_biome_grass_scatter(&samples, (DIM, DIM), min_xz, max_xz, cfg, wind)
        .is_ok()
    {
        super::ethology::mark_gpu_wind_uniform_uploaded();
    }
    CACHED_GRASS_PATCH.with(|c| {
        *c.borrow_mut() = Some(CachedGrassPatch {
            samples,
            dim: (DIM, DIM),
            min_xz,
            max_xz,
            cfg,
        });
    });
}

/// Flush the live `BiomeWindUniformGpu` from `ethology::wind_cohorts` to `QualiaPortal`
/// using the cached grass patch (or sampling active terrain on first call).
pub(in crate::runtime) fn sync_portal_biome_wind_if_dirty(
    portal: &mut QualiaPortal,
    center_xz: [f32; 2],
    water_level_y: f32,
) {
    if super::locomotion::rhizosphere_xray_active() {
        return;
    }
    let wind = super::ethology::current_biome_wind_uniform();
    let uploaded = CACHED_GRASS_PATCH.with(|c| {
        if let Some(ref patch) = *c.borrow() {
            portal
                .set_biome_grass_scatter(
                    &patch.samples,
                    patch.dim,
                    patch.min_xz,
                    patch.max_xz,
                    patch.cfg,
                    wind,
                )
                .is_ok()
        } else {
            false
        }
    });
    if uploaded {
        super::ethology::mark_gpu_wind_uniform_uploaded();
    } else {
        sync_portal_biome_grass_from_active_terrain(portal, center_xz, water_level_y);
    }
}

#[cfg(test)]
mod tests {
    use super::is_camp_grass_excluded_xz;

    #[test]
    fn excludes_cotter_camp_vehicles_solar_and_clearing_only_inside_footprints() {
        assert!(is_camp_grass_excluded_xz(-22.0, 28.0, None, true)); // Passat B7
        assert!(is_camp_grass_excluded_xz(-14.6, 27.6, None, true)); // Jayco camper
        assert!(is_camp_grass_excluded_xz(-18.3, 28.0, None, true)); // Clearing walkway
        assert!(is_camp_grass_excluded_xz(-22.5, 33.1, None, true)); // Solar panel A
        assert!(is_camp_grass_excluded_xz(-19.8, 33.1, None, true)); // Solar panel B
        assert!(is_camp_grass_excluded_xz(-17.4, 32.7, None, true)); // Solar panel C
        // Natural river-valley banks / meadow outside camp stay vegetated.
        assert!(!is_camp_grass_excluded_xz(-28.0, 28.0, None, true));
        assert!(!is_camp_grass_excluded_xz(-4.0, 27.6, None, true));
        assert!(!is_camp_grass_excluded_xz(-18.0, 16.0, None, true));
        assert!(!is_camp_grass_excluded_xz(-18.0, 42.0, None, true));
        // Non-Cotter regions ignore static Cotter camp coordinates.
        assert!(!is_camp_grass_excluded_xz(-22.0, 28.0, None, false));
    }

    #[test]
    fn excludes_active_driving_rig_footprint_in_any_region() {
        assert!(is_camp_grass_excluded_xz(10.0, 5.0, Some([10.0, 5.0]), false));
        assert!(is_camp_grass_excluded_xz(12.5, 5.0, Some([10.0, 5.0]), false));
        assert!(!is_camp_grass_excluded_xz(14.5, 5.0, Some([10.0, 5.0]), false));
    }
}
