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

/// Samples a `64x64` patch from the active `.10d` terrain mesh and configures
/// GPU-driven Bézier grass scatter (`biome_grass.wgsl`) with live `BiomeWindUniformGpu`.
pub(in crate::runtime) fn sync_portal_biome_grass_from_active_terrain(
    portal: &mut QualiaPortal,
    center_xz: [f32; 2],
    water_level_y: f32,
) {
    const DIM: u32 = 64;
    const HALF_SPAN: f32 = 34.0;
    let min_xz = [center_xz[0] - HALF_SPAN, center_xz[1] - HALF_SPAN];
    let max_xz = [center_xz[0] + HALF_SPAN, center_xz[1] + HALF_SPAN];
    let denom = (DIM - 1) as f32;
    let mut samples = Vec::with_capacity((DIM * DIM) as usize);
    let mut hits = 0usize;
    for iz in 0..DIM {
        let z = min_xz[1] + (max_xz[1] - min_xz[1]) * (iz as f32 / denom);
        for ix in 0..DIM {
            let x = min_xz[0] + (max_xz[0] - min_xz[0]) * (ix as f32 / denom);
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
    let cfg = qualia_core_db::render::gpu::GrassScatterConfig {
        water_level_y,
        water_margin_y: 0.18,
        min_normal_y: 0.78,
        cell_size_m: 0.72,
        min_height_m: 0.16,
        max_height_m: 0.42,
        density_threshold: 0.28,
        max_blades_per_cell: 5.0,
        min_half_width_m: 0.015,
        max_half_width_m: 0.026,
        min_lean: 0.24,
        max_lean: 0.56,
        root_sink_m: 0.015,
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
