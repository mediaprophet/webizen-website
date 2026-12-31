// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Water geometry admission and hydrology/optics configuration for `QualiaPortal`.

use super::stream::CATCHMENT_WATER_ID;
use super::water::{
    DemHydrologyConfig, DemHydrologyGrid, WaterOpticsProfile, apply_dem_water_optics_to_portal,
    evaluate_water_optical_envelope,
};
use super::*;
use qualia_core_db::render::portal::slot_residency::SlotPayload;

thread_local! {
    static CATCHMENT_WATER_ROUTED_SHA: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Returns true for the catchment river `.10d` asset slot routed into `WATER_SURFACE_WGSL`.
#[inline]
pub(super) fn is_catchment_water_slot_id(slot_id: &str) -> bool {
    slot_id == CATCHMENT_WATER_ID
        || slot_id == "catchment-600m-water.10d"
        || slot_id.ends_with("/catchment-600m-water.10d")
}

fn suppress_catchment_water_mesh_slot(w: &mut World) {
    super::stream::slot_sync::with_slot_tracker_mut(|tracker| {
        let _ = tracker.remove_slot(&mut w.portal, CATCHMENT_WATER_ID);
    });
    let _ = w.portal.remove_asset_slot(CATCHMENT_WATER_ID);
    for asset in &mut w.scene.assets {
        if is_catchment_water_slot_id(&asset.id) {
            asset.placements.clear();
        }
    }
}

/// Decode `catchment-600m-water.10d` via `SlotPayload::decode`, install into `w.scene.water`
/// (preserving existing hydrology metadata), and route through `WATER_SURFACE_WGSL`.
/// Returns `Ok(true)` when `WATER_SURFACE_WGSL` accepted the mesh and opaque slot upload must be suppressed.
pub(super) fn route_catchment_water_10d(
    w: &mut World,
    bytes: &[u8],
    sha256: &str,
    rgba: [f32; 4],
    lod_level: u8,
) -> Result<bool, JsValue> {
    let sha_norm = sha256.trim().to_ascii_lowercase();
    let already_routed = !w.water_hidden_for_space
        && w.scene.water.is_some()
        && CATCHMENT_WATER_ROUTED_SHA.with(|c| c.borrow().as_deref() == Some(sha_norm.as_str()));
    if already_routed {
        suppress_catchment_water_mesh_slot(w);
        return Ok(true);
    }

    let mesh = SlotPayload::Encoded10d {
        bytes: bytes.to_vec(),
        rgba,
        lod_level,
    }
    .decode()
    .map_err(|e| err(format!("catchment water 10d decode failed: {e}")))?;

    let mut positions = Vec::with_capacity(mesh.positions.len().saturating_mul(3));
    for p in mesh.positions {
        positions.push(p[0]);
        positions.push(p[1]);
        positions.push(p[2]);
    }
    let hydrology = w.scene.water.as_ref().and_then(|old| old.hydrology.clone());
    let water = Water {
        positions,
        indices: mesh.indices,
        hydrology,
    };
    w.scene.water = Some(water.clone());

    if w.water_hidden_for_space {
        CATCHMENT_WATER_ROUTED_SHA.with(|c| *c.borrow_mut() = None);
        suppress_catchment_water_mesh_slot(w);
        return Ok(true);
    }

    let settings = w.receipt["presentation_settings"].clone();
    let admitted = apply_scene_water(&mut w.portal, &water, &settings)?;
    if admitted {
        CATCHMENT_WATER_ROUTED_SHA.with(|c| *c.borrow_mut() = Some(sha_norm));
        suppress_catchment_water_mesh_slot(w);
    } else {
        CATCHMENT_WATER_ROUTED_SHA.with(|c| *c.borrow_mut() = None);
    }
    Ok(admitted)
}

/// Compute the XZ bounding box of a water mesh position buffer (`[x, y, z, ...]`).
fn water_mesh_bounds_xz(positions: &[f32]) -> Option<([f64; 2], [f64; 2], f32)> {
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_z = f64::INFINITY;
    let mut max_z = f64::NEG_INFINITY;
    let mut sum_y = 0.0f64;
    let mut count = 0usize;
    for chunk in positions.chunks_exact(3) {
        let (x, y, z) = (chunk[0] as f64, chunk[1] as f64, chunk[2] as f64);
        if x.is_finite() && y.is_finite() && z.is_finite() {
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_z = min_z.min(z);
            max_z = max_z.max(z);
            sum_y += y;
            count += 1;
        }
    }
    if count == 0 || !min_x.is_finite() {
        return None;
    }
    Some(([min_x, min_z], [max_x, max_z], (sum_y / count as f64) as f32))
}

/// Solve DEM-conformed hydrology over the active heightfield across the water mesh span.
pub(super) fn solve_scene_dem_hydrology(water: &Water) -> Option<(DemHydrologyGrid, f32, f32)> {
    let (min_xz, max_xz, mean_y) = water_mesh_bounds_xz(&water.positions)?;
    let span_x = (max_xz[0] - min_xz[0]).abs().max(24.0);
    let span_z = (max_xz[1] - min_xz[1]).abs().max(24.0);
    let dim = 33usize;
    let cell_size_m = (span_x.max(span_z) / (dim - 1) as f64).clamp(1.0, 24.0);
    let cfg = DemHydrologyConfig {
        water_floor_m: mean_y,
        ..DemHydrologyConfig::default()
    };
    let grid = DemHydrologyGrid::from_active_terrain(min_xz, dim, dim, cell_size_m, cfg).ok()?;
    let mut depth_sum = 0.0f32;
    let mut speed_sum = 0.0f32;
    let mut wet_n = 0usize;
    for i in 0..grid.depth_m.len() {
        let d = grid.depth_m[i];
        if d > 0.01 {
            depth_sum += d;
            speed_sum += grid.flow_velocity_xz[i][0].hypot(grid.flow_velocity_xz[i][1]);
            wet_n += 1;
        }
    }
    let mean_depth = if wet_n > 0 { depth_sum / wet_n as f32 } else { 0.85 };
    let mean_speed = if wet_n > 0 { speed_sum / wet_n as f32 } else { 0.42 };
    super::hmc_physics::set_active_dem_hydrology(Some(std::sync::Arc::new(grid.clone())));
    let _wet_fraction = grid.wet_cell_fraction();
    Some((grid, mean_depth, mean_speed))
}

pub(super) fn apply_scene_water(
    portal: &mut QualiaPortal,
    water: &Water,
    settings: &Value,
) -> Result<bool, JsValue> {
    #[cfg(target_arch = "wasm32")]
    if super::locomotion::current_regime() != super::ocs_frames::ScaleRegime::LocalEnu {
        let _ = portal.set_water_wakes_packed(&[]);
        let _ = portal.set_water_geometry(&[], &[]);
        return Ok(false);
    }
    if let Some(ref hyd) = water.hydrology {
        let safe_alpha = hyd.colour_rgba[3].clamp(0.32, 0.84);
        portal.set_water_regime_named(&hyd.regime, hyd.flow_angle_rad)?;
        portal.set_water_profile(&hyd.profile)?;
        portal.set_water_surface(
            hyd.colour_rgba[0],
            hyd.colour_rgba[1],
            hyd.colour_rgba[2],
            safe_alpha,
            hyd.wave_amplitude.max(0.032),
            hyd.wave_frequency.max(1.65),
            hyd.quality_tier.max(2),
        );
        portal.set_water_emf_band(
            hyd.emf_band_id,
            hyd.stokes_polarizer_gain,
            hyd.stokes_analyzer_angle_rad,
        )?;
        portal.set_water_weather(
            hyd.weather[0],
            hyd.weather[1],
            hyd.weather[2],
            hyd.weather[3],
        )?;
        portal.set_water_cascade(hyd.cascade[0], hyd.cascade[1], hyd.cascade[2])?;
        if !hyd.optics_emf_raw.is_empty() {
            portal.set_water_emf_envelope(&hyd.optics_emf_raw)?;
        }
        if !hyd.obstacles_packed.is_empty() {
            portal.set_water_obstacles_packed(&hyd.obstacles_packed)?;
        }
    }
    let mut water_positions = water.positions.clone();
    // Guard against legacy full-catchment terrain slabs packed inside water bundles (Y=22..45 m).
    if water_positions.len() >= 3 {
        let mut ys: Vec<f32> = water_positions.chunks_exact(3).map(|c| c[1]).filter(|y| y.is_finite()).collect();
        if !ys.is_empty() {
            ys.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let med_y = ys[ys.len() / 2];
            if med_y > 8.0 {
                // Clamp elevated slab out of the hills to the Cotter river datum (`0.24 m`).
                let target_datum = 0.24_f32;
                let max_span = (ys[ys.len() - 1] - ys[0]).max(0.0);
                if max_span > 6.0 {
                    // Reject the mis-authored mountain slab completely instead of flooding hills.
                    return Ok(false);
                }
                let shift = target_datum - med_y;
                for c in water_positions.chunks_exact_mut(3) {
                    c[1] += shift;
                }
            }
        }
    }
    let admitted = portal.set_water_geometry(&water_positions, &water.indices)?;
    if admitted {
        let dem_solved = solve_scene_dem_hydrology(water);
        if water.hydrology.is_none() {
            let cfg = &settings["water"];
            let quality = cfg["quality"].as_u64().unwrap_or(2).max(2) as u32;
            let profile = WaterOpticsProfile::eucalyptus_blackwater();
            let (flow_angle, mean_depth, mean_speed) = match dem_solved {
                Some((grid, depth, speed)) => (grid.dominant_flow_angle_rad(), depth, speed),
                None => (1.111, 1.15, 0.42),
            };
            let env = evaluate_water_optical_envelope(
                profile,
                mean_depth,
                profile.shore_blend_width_m.atan().clamp(0.4, 1.2),
                mean_speed,
            );
            let regime = if mean_speed > 1.35 {
                "rapids"
            } else if mean_speed > 0.65 {
                "running_water"
            } else {
                "river"
            };
            apply_dem_water_optics_to_portal(portal, &env, regime, flow_angle, quality)?;
        }
    }
    Ok(admitted)
}

pub(super) fn set_space_water_hidden(w: &mut World, hide: bool) -> Result<(), JsValue> {
    let mut changed = false;
    if hide {
        if !w.water_hidden_for_space {
            w.portal.clear_biome_grass();
            w.portal.clear_splatted_terrain();
            super::world_grid::regional_render::clear_regional_direct_slots(&mut w.portal);
            w.portal.set_water_wakes_packed(&[])?;
            w.portal.set_water_geometry(&[], &[])?;
            CATCHMENT_WATER_ROUTED_SHA.with(|c| *c.borrow_mut() = None);
            suppress_catchment_water_mesh_slot(w);
            w.water_hidden_for_space = true;
            changed = true;
        }
    } else if w.water_hidden_for_space {
        if let Some(water) = w.scene.water.clone() {
            let settings = w.receipt["presentation_settings"].clone();
            if apply_scene_water(&mut w.portal, &water, &settings)? {
                suppress_catchment_water_mesh_slot(w);
            }
        }
        w.water_hidden_for_space = false;
        if super::world_grid::is_cotter_region_active() {
            let _ = super::world_grid::regional_render::remount_cotter_outer_splatted_on_world(w);
        } else {
            let active_id = super::world_grid::active_region_id();
            let (lat, lon) = super::world_grid::active_region_lat_lon();
            super::ui::emit_custom_event(
                "webizen:navigate-zone",
                &json!({ "zone_id": active_id, "lat": lat, "lon": lon, "source": "space-return" }),
            );
        }
        super::terrain_grid::sync_portal_biome_grass_from_active_terrain(
            &mut w.portal,
            [w.camera.target[0] as f32, w.camera.target[2] as f32],
            0.94,
        );
        changed = true;
    }
    if changed {
        let cam_xz = [w.camera.target[0] as f64, w.camera.target[2] as f64];
        let _ = super::instances::bind_resident_culled_fast(&mut w.portal, &w.scene, &w.upload, w.macros.as_ref(), cam_xz);
    }
    Ok(())
}
