// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Live splatted terrain upload (`TERRAIN_WGSL` / WebGL2 parity), `WATER_SURFACE_WGSL`
//! regional water, GPU biome scatter slots, curved PMTiles v3 overlays, and
//! `window.__webizenRegionState` / `window.__webizenTileDiagnostics` publication (`SOTA-07`/`08`).

use super::geo_cdlod::{
    active_cdlod_telemetry, set_active_terrain_pipeline, switch_active_region_dem, ACTIVE_GEO_CDLOD,
};
use super::regional_mesh::{
    build_biome_scatter_slot_mesh, build_regional_water_surface_geometry,
    build_regional_water_webgl2_translucent_slot, build_splatted_terrain_bundle,
    compute_elevation_profile, measure_dem_quadrant_seam_delta_m, measure_regional_ground_gap_m,
    overlay_verts_to_slot_mesh, regional_water_optics_profile, sample_grid_bilinear,
    select_regional_overlook_camera, solve_dem_hydrology_from_grid, wgs84_to_z14_tile_xy,
    ElevationProfile,
};
use super::zone_routing::{
    regional_pack_by_id, ZoneRouteTarget, COTTER_DATUM_LAT, COTTER_DATUM_LON,
};
use crate::runtime::terrain_splats::{
    build_procedural_8layer_terrain_textures, to_portal_terrain_material_config,
    MAX_TERRAIN_SPLAT_LAYERS,
};
use crate::runtime::water::{apply_dem_water_optics_to_portal, evaluate_water_optical_envelope};
use crate::runtime::{Shared, World};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::sync::Arc;

pub const REGIONAL_PMTILES_SLOT_ID: &str = "regional-pmtiles-vectors";
pub const REGIONAL_SCATTER_SLOT_ID: &str = "regional-biome-scatter";
const REGIONAL_WATER_WEBGL2_SLOT_ID: &str = "regional-water-webgl2-blend";

thread_local! {
    static ACTIVE_REGION_ID: RefCell<String> = RefCell::new("cotter".to_string());
    static ACTIVE_REGION_ANCHOR: RefCell<(f64, f64)> = const { RefCell::new((COTTER_DATUM_LAT, COTTER_DATUM_LON)) };
}

pub(crate) fn is_cotter_region_active() -> bool {
    ACTIVE_REGION_ID.with(|r| r.borrow().as_str() == "cotter")
}

pub(crate) fn active_region_id() -> String {
    ACTIVE_REGION_ID.with(|r| r.borrow().clone())
}

pub(crate) fn set_active_region_early(region_id: &str, lat_deg: f64, lon_deg: f64) {
    ACTIVE_REGION_ID.with(|r| *r.borrow_mut() = region_id.to_string());
    ACTIVE_REGION_ANCHOR.with(|a| *a.borrow_mut() = (lat_deg, lon_deg));
}

pub(crate) fn active_region_lat_lon() -> (f64, f64) {
    ACTIVE_REGION_ANCHOR.with(|a| *a.borrow())
}

pub(crate) fn parse_region_query_params() -> Option<(String, Option<f64>, Option<f64>)> {
    let search = web_sys::window()?.location().search().ok()?;
    let (mut region, mut lat, mut lon) = (None, None, None);
    for pair in search.trim_start_matches('?').split('&') {
        if let Some(v) = pair.strip_prefix("region=").filter(|s| !s.is_empty()) {
            region = Some(v.to_ascii_lowercase());
        } else if let Some(v) = pair.strip_prefix("lat=") {
            lat = v.parse::<f64>().ok().filter(|n| n.is_finite());
        } else if let Some(v) = pair.strip_prefix("lon=") {
            lon = v.parse::<f64>().ok().filter(|n| n.is_finite());
        }
    }
    region.map(|r| (r, lat, lon))
}

fn is_ground_rooted_asset(id: &str, url: &str) -> bool {
    let id_l = id.to_ascii_lowercase();
    for skip in [
        "terrain", "water", "roads", "rhizosphere", "orbital", "star", "homo-sapiens", "anas",
        "gymnorhina", "macropus", "tent", "solar", "awning", "passat", "jayco", "volvo", "rover",
        "subaru",
    ] {
        if id_l.contains(skip) { return false; }
    }
    url.starts_with("/intenteco/") || id_l.contains("grounds-kit") || id_l.contains("building")
}

/// Non-tautological ground-gap measurement comparing resident ground-rooted placements directly
/// against the raw mounted `.10d`/`.f32` surface grid (plus 5x5 locomotion conformity).
fn measure_scene_ground_gap_m(w: &World) -> f64 {
    let mut worst = 0.0f64;
    for asset in &w.scene.assets {
        if !is_ground_rooted_asset(&asset.id, &asset.url) { continue; }
        for p in &asset.placements {
            let (x, z) = (p.translation[0], p.translation[2]);
            let Some(surface_y) = crate::runtime::sample_active_terrain_height(x, z)
                .or_else(|| crate::runtime::locomotion::sample_active_dem_height(x, z))
            else { continue; };
            let gap = (p.translation[1] - surface_y).abs();
            if gap.is_finite() { worst = worst.max(gap); }
        }
    }
    for iz in -2..=2 {
        for ix in -2..=2 {
            let (x, z) = (ix as f64 * 120.0, iz as f64 * 120.0);
            let h_loc = crate::runtime::locomotion::terrain_height_at(x, z);
            if let Some(h_ref) = crate::runtime::sample_active_terrain_height(x, z)
                .or_else(|| crate::runtime::locomotion::sample_active_dem_height(x, z))
            {
                let gap = (h_loc - h_ref).abs();
                if gap.is_finite() { worst = worst.max(gap); }
            }
        }
    }
    (worst * 10_000.0).round() / 10_000.0
}

pub(crate) fn refresh_cotter_ground_gap(w: &mut World) {
    let gap = measure_scene_ground_gap_m(w);
    w.receipt["ground_gap_max_m"] = json!(gap);
    if let Some(obj) = w.receipt["tile_diagnostics"].as_object_mut() {
        obj.insert("max_ground_gap_m".to_string(), json!(gap));
        let snapshot = Value::Object(obj.clone());
        publish_js_global("__webizenTileDiagnostics", &snapshot);
    }
}

fn publish_js_global(name: &str, payload: &Value) {
    if let (Some(win), Ok(js_val)) = (web_sys::window(), js_sys::JSON::parse(&payload.to_string())) {
        let _ = js_sys::Reflect::set(&win, &name.into(), &js_val);
    }
}

fn sync_regional_hud_chrome(region_id: &str) {
    let title = match region_id {
        "talbingo" => "TALBINGO · SNOWY",
        "omeo-1834" => "OMEO 1834 · ALPS",
        "sydney" => "SYDNEY · HARBOUR",
        _ => "COTTER CAMP",
    };
    crate::runtime::text("native-minimap-title", title);
    if region_id != "cotter" {
        if let Some(d) = web_sys::window().and_then(|w| w.document()) {
            for id in ["native-tour-stop-campsite-clearing", "native-tour-stop-community-grounds", "native-tour-stop-platypus-creek"] {
                if let Some(el) = d.get_element_by_id(id) { let _ = el.set_attribute("aria-pressed", "false"); }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn publish_region_state_and_diagnostics(
    w: &mut World, region_id: &str, lat_deg: f64, lon_deg: f64, pack_sha256: &str,
    profile: ElevationProfile, max_seam_delta_m: f32, max_ground_gap_m: f64,
    resident_tiles: usize, scatter_count: usize, water_wet_frac: f32, pmtiles_verts: usize,
    svt_target_near_texel_m: f32, water_pipeline: &str, resident: bool,
) {
    ACTIVE_REGION_ID.with(|r| *r.borrow_mut() = region_id.to_string());
    ACTIVE_REGION_ANCHOR.with(|a| *a.borrow_mut() = (lat_deg, lon_deg));
    let is_webgpu = w.receipt["backend"].as_str() == Some("webgpu") || w.receipt["renderer"].as_str() == Some("webgpu");
    set_active_terrain_pipeline(if is_webgpu { "portal_terrain_wgsl" } else { "webgl2_splat" });
    let (cdlod_nodes, cdlod_tris, terrain_pipeline, _) = active_cdlod_telemetry();

    let elev_json = json!({
        "min_m": profile.min_m, "max_m": profile.max_m, "mean_m": profile.mean_m, "std_m": profile.std_m,
    });
    let region_state = json!({
        "id": region_id, "region_id": region_id, "resident": resident,
        "lat_deg": lat_deg, "lon_deg": lon_deg,
        "pack_sha256": pack_sha256, "tile_sha256": pack_sha256,
        "elevation_profile": elev_json, "splat_layers": MAX_TERRAIN_SPLAT_LAYERS,
        "svt_near_texel_m": svt_target_near_texel_m, "svt_target_near_texel_m": svt_target_near_texel_m,
        "scatter_instances": scatter_count, "water_wet_fraction": water_wet_frac,
        "water_pipeline": water_pipeline, "pmtiles_vector_vertices": pmtiles_verts,
        "cdlod_nodes_selected": cdlod_nodes, "cdlod_mesh_triangles": cdlod_tris,
        "terrain_pipeline": terrain_pipeline,
    });
    let tile_diag = json!({
        "region_id": region_id, "resident_tiles": resident_tiles,
        "max_seam_delta_m": max_seam_delta_m, "max_ground_gap_m": max_ground_gap_m,
        "elevation_profile": elev_json, "sha256": pack_sha256,
        "splat_layers": MAX_TERRAIN_SPLAT_LAYERS,
        "svt_near_texel_m": svt_target_near_texel_m, "svt_target_near_texel_m": svt_target_near_texel_m,
        "cdlod_nodes_selected": cdlod_nodes, "terrain_pipeline": terrain_pipeline,
    });
    w.receipt["region"] = region_state.clone();
    w.receipt["tile_diagnostics"] = tile_diag.clone();
    w.receipt["pack_sha256"] = json!(pack_sha256);
    w.receipt["elevation_profile"] = elev_json;
    w.receipt["tile_seam_max_m"] = json!(max_seam_delta_m);
    w.receipt["ground_gap_max_m"] = json!(max_ground_gap_m);
    publish_js_global("__webizenRegionState", &region_state);
    publish_js_global("__webizenTileDiagnostics", &tile_diag);
    sync_regional_hud_chrome(region_id);
}

pub(crate) fn reground_cotter_world_and_caches(
    w: &mut World,
    species_placements: Option<&mut std::collections::BTreeMap<String, Vec<crate::runtime::instances::Placement>>>,
    ring_partitions: Option<&mut std::collections::BTreeMap<String, (Vec<crate::runtime::instances::Placement>, Vec<crate::runtime::instances::Placement>)>>,
) {
    ACTIVE_GEO_CDLOD.with(|cell| { let _ = cell.borrow().register_composite_into_locomotion(); });
    let ground_at = |x: f64, z: f64| {
        crate::runtime::sample_active_terrain_height(x, z)
            .or_else(|| crate::runtime::locomotion::sample_active_dem_height(x, z))
            .unwrap_or_else(|| crate::runtime::locomotion::terrain_height_at(x, z))
    };
    if let Some(sp_map) = species_placements {
        for list in sp_map.values_mut() {
            for p in list.iter_mut() { p.translation[1] = ground_at(p.translation[0], p.translation[2]); }
        }
    }
    if let Some(rp_map) = ring_partitions {
        for (near_ps, far_ps) in rp_map.values_mut() {
            for p in near_ps.iter_mut().chain(far_ps.iter_mut()) { p.translation[1] = ground_at(p.translation[0], p.translation[2]); }
        }
    }
    for asset in &mut w.scene.assets {
        if !is_ground_rooted_asset(&asset.id, &asset.url) { continue; }
        let id_l = asset.id.to_ascii_lowercase();
        let sink_m = if id_l.contains("boulder") || id_l.contains("cobble") || id_l.contains("ironstone") || id_l.contains("rock") {
            0.26
        } else {
            0.0
        };
        for p in &mut asset.placements { p.translation[1] = ground_at(p.translation[0], p.translation[2]) - sink_m; }
    }
}

fn extract_cotter_composite() -> Option<(Vec<f32>, usize, usize, [f64; 2], [f64; 2], f32, ElevationProfile)> {
    let (comp, nx, nz, min_xz, max_xz, origin_y) = ACTIVE_GEO_CDLOD.with(|cell| {
        let ctrl = cell.borrow();
        let first = ctrl.tiles.values().next()?;
        let (side, spacing, step) = (first.grid_side, first.spacing_m, first.grid_side - 1);
        let (min_gx, max_gx) = (ctrl.tiles.keys().map(|k| k[0]).min()?, ctrl.tiles.keys().map(|k| k[0]).max()?);
        let (min_gz, max_gz) = (ctrl.tiles.keys().map(|k| k[1]).min()?, ctrl.tiles.keys().map(|k| k[1]).max()?);
        let (nx, nz) = ((max_gx - min_gx + 1) as usize * step + 1, (max_gz - min_gz + 1) as usize * step + 1);
        let mut comp = vec![0.0f32; nx * nz];
        for (&[gx, gz], t) in &ctrl.tiles {
            if t.grid_side != side { continue; }
            let (ox, oz) = ((gx - min_gx) as usize * step, (gz - min_gz) as usize * step);
            for iz in 0..side {
                comp[(oz + iz) * nx + ox..(oz + iz) * nx + ox + side].copy_from_slice(&t.heights_m[iz * side..iz * side + side]);
            }
        }
        let (min_x, min_z) = (min_gx as f64 * (step as f64 * spacing), min_gz as f64 * (step as f64 * spacing));
        let (max_x, max_z) = (min_x + (nx - 1) as f64 * spacing, min_z + (nz - 1) as f64 * spacing);
        let origin_y = sample_grid_bilinear(&comp, nx, nz, ((-min_x) / (max_x - min_x)) as f32, ((-min_z) / (max_z - min_z)) as f32);
        Some((comp, nx, nz, [min_x, min_z], [max_x, max_z], origin_y))
    })?;
    let profile = compute_elevation_profile(&comp);
    Some((comp, nx, nz, min_xz, max_xz, origin_y, profile))
}

pub(crate) fn remount_cotter_outer_splatted_on_world(w: &mut World) -> Option<ElevationProfile> {
    let (comp, nx, nz, min_xz, max_xz, origin_y, profile) = extract_cotter_composite()?;
    let target_y = crate::runtime::sample_active_terrain_height(0.0, 0.0)
        .unwrap_or_else(|| crate::runtime::locomotion::cotter_natural_height(0.0, 0.0)) as f32;
    let base_offset_y = origin_y - target_y;
    let span = (max_xz[0] - min_xz[0]).max(max_xz[1] - min_xz[1]);
    let hyd = solve_dem_hydrology_from_grid(&comp, nx, nz, min_xz, span, 1.45, base_offset_y);
    let bundle = build_splatted_terrain_bundle(&comp, nx, nz, min_xz, max_xz, 161, base_offset_y, true, hyd.as_ref()).ok()?;
    let _ = w.portal.upload_splatted_terrain(
        &bundle.mesh, &to_portal_terrain_material_config(0.24), &build_procedural_8layer_terrain_textures(128),
        &bundle.splat_8ch, bundle.splat_dim,
    );
    Some(profile)
}

/// Mount the outer 8-tile Cotter `4 km x 2 km` DEM as a real 8-layer `TERRAIN_WGSL` mesh,
/// re-ground resident GPU slots, solve real Cotter DEM hydrology, and stream Cotter PMTiles v3.
pub(crate) fn mount_cotter_outer_splatted_terrain(
    state: &Shared, cotter_tiles_loaded: usize, max_seam_m: f32, composite_sha256: String,
) {
    let Some((comp, nx, nz, min_xz, max_xz, origin_y, profile)) = extract_cotter_composite() else { return; };
    let target_y = crate::runtime::sample_active_terrain_height(0.0, 0.0)
        .unwrap_or_else(|| crate::runtime::locomotion::cotter_natural_height(0.0, 0.0)) as f32;
    let base_offset_y = origin_y - target_y;
    let span = (max_xz[0] - min_xz[0]).max(max_xz[1] - min_xz[1]);
    let cotter_hyd = solve_dem_hydrology_from_grid(&comp, nx, nz, min_xz, span, 1.45, base_offset_y);
    let cotter_wet_frac = cotter_hyd.as_ref().map(|g| g.wet_cell_fraction()).unwrap_or(0.0);
    if let Some(ref g) = cotter_hyd {
        crate::runtime::hmc_physics::set_active_dem_hydrology(Some(Arc::new(g.clone())));
    }
    let Ok(bundle) = build_splatted_terrain_bundle(&comp, nx, nz, min_xz, max_xz, 161, base_offset_y, true, cotter_hyd.as_ref()) else { return; };
    let outer_scatter = build_biome_scatter_slot_mesh(&bundle.scattered, 70.0);

    if let Ok(mut w) = state.try_borrow_mut() {
        crate::runtime::plenum_world::set_live_plenum_epoch("2026");
        reground_cotter_world_and_caches(&mut w, None, None);
        let (scene_snap, upload_snap, overlay_snap, cam_target) = (w.scene.clone(), w.upload.clone(), w.macros.clone(), w.camera.target);
        let w = &mut *w;
        // Re-bind resident GPU slots and sync slot_sync transforms so Cotter placements genuinely move.
        let _ = crate::runtime::instances::bind_budgeted_resident(
            &mut w.portal, &scene_snap, &upload_snap, overlay_snap.as_ref(), cam_target, 3_000_000,
        );
        crate::runtime::stream::slot_sync::with_slot_tracker_mut(|tracker| {
            for asset in &scene_snap.assets {
                if is_ground_rooted_asset(&asset.id, &asset.url) && tracker.get(&asset.id).is_some() {
                    let _ = tracker.set_instances(&mut w.portal, &asset.id, &asset.placements);
                }
            }
        });
        w.portal.remove_asset_slot(REGIONAL_WATER_WEBGL2_SLOT_ID);
        let gpu_scatter_count = if let Some((sm, cnt)) = outer_scatter {
            let _ = w.portal.add_mesh_slot(REGIONAL_SCATTER_SLOT_ID, sm);
            cnt
        } else {
            w.portal.remove_asset_slot(REGIONAL_SCATTER_SLOT_ID);
            0
        };
        let _ = w.portal.upload_splatted_terrain(
            &bundle.mesh, &to_portal_terrain_material_config(0.24),
            &build_procedural_8layer_terrain_textures(128), &bundle.splat_8ch, bundle.splat_dim,
        );
        let gap = measure_scene_ground_gap_m(w);
        let existing_pmtiles = ACTIVE_GEO_CDLOD.with(|c| c.borrow().curved_vector_vertices.len());
        publish_region_state_and_diagnostics(
            w, "cotter", COTTER_DATUM_LAT, COTTER_DATUM_LON, &composite_sha256,
            profile, max_seam_m, gap, cotter_tiles_loaded, gpu_scatter_count,
            cotter_wet_frac, existing_pmtiles, bundle.svt_target_near_texel_m,
            "water_surface_wgsl", true,
        );
    }

    // Async decode Cotter PMTiles v3 vectors so Cotter never reports hardcoded 0 vector vertices.
    if let Some(pack) = regional_pack_by_id("cotter") {
        let s_clone = state.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let Ok(pm_bytes) = crate::runtime::bytes(pack.pmtiles_url, 4 * 1024 * 1024).await else { return; };
            let (z, tx, ty) = wgs84_to_z14_tile_xy(pack.anchor_lat, pack.anchor_lon);
            let verts = ACTIVE_GEO_CDLOD.with(|cell| {
                let mut ctrl = cell.borrow_mut();
                let _ = ctrl.mount_pmtiles_v3_tile(&pm_bytes, z, tx, ty, pack.anchor_lat, pack.anchor_lon, pack.anchor_alt_m, [0.0; 3]);
                ctrl.curved_vector_vertices.len()
            });
            if is_cotter_region_active() {
                if let Ok(mut w) = s_clone.try_borrow_mut() {
                    if let Some(obj) = w.receipt["region"].as_object_mut() {
                        obj.insert("pmtiles_vector_vertices".to_string(), json!(verts));
                        publish_js_global("__webizenRegionState", &Value::Object(obj.clone()));
                    }
                }
            }
        });
    }
}

/// Fetch, solve hydrology, upload 8-layer splatted terrain + `WATER_SURFACE_WGSL` water +
/// GPU biome scatter + curved PMTiles v3 vectors, and publish verified diagnostics for regional packs.
pub(crate) async fn apply_regional_pack_to_world(state: &Shared, route: ZoneRouteTarget) {
    let Some(pack) = regional_pack_by_id(&route.regional_pack_id) else { return; };
    let expected_bytes = pack.dem_grid_side * pack.dem_grid_side * 4;
    let Ok(raw_dem) = crate::runtime::bytes(pack.dem_url, expected_bytes).await else { return; };
    if raw_dem.len() != expected_bytes { return; }
    let pack_sha256 = crate::runtime::hash(&raw_dem);
    let heights: Vec<f32> = raw_dem.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    let profile = compute_elevation_profile(&heights);
    let _ = switch_active_region_dem(pack.pack_id, &raw_dem, pack.dem_grid_side, pack.tile_extent_m);

    // Align ACTIVE_DEM_GRID strictly with the centered [-half, +half] regional mesh coordinate frame.
    let half = pack.tile_extent_m * 0.5;
    let rel_heights: Vec<f32> = heights.iter().map(|&h| h - profile.min_m).collect();
    let _ = crate::runtime::locomotion::register_dem_heightfield_f32(
        -half, half, -half, half, pack.dem_grid_side, pack.dem_grid_side, rel_heights,
    );
    let seam_delta_m = measure_dem_quadrant_seam_delta_m(&heights, pack.dem_grid_side, pack.tile_extent_m, profile.min_m);

    let (mut pmtiles_verts, mut overlay_mesh) = (0usize, None);
    if let Ok(pmtiles_bytes) = crate::runtime::bytes(pack.pmtiles_url, 4 * 1024 * 1024).await {
        let (z, tx, ty) = wgs84_to_z14_tile_xy(pack.anchor_lat, pack.anchor_lon);
        let _ = ACTIVE_GEO_CDLOD.with(|cell| {
            cell.borrow_mut().mount_pmtiles_v3_tile(&pmtiles_bytes, z, tx, ty, pack.anchor_lat, pack.anchor_lon, pack.anchor_alt_m, [0.0; 3])
        });
        overlay_mesh = ACTIVE_GEO_CDLOD.with(|cell| {
            let ctrl = cell.borrow();
            pmtiles_verts = ctrl.curved_vector_vertices.len();
            overlay_verts_to_slot_mesh(&ctrl.curved_vector_vertices, &ctrl.curved_vector_indices, &heights, pack.dem_grid_side, pack.tile_extent_m, profile.min_m)
        });
    }

    let water_level_ahd = match pack.pack_id {
        "sydney" => 2.5,
        "talbingo" => profile.min_m + (profile.max_m - profile.min_m) * 0.22,
        _ => profile.min_m + (profile.max_m - profile.min_m) * 0.14,
    };
    let hyd_grid = solve_dem_hydrology_from_grid(&heights, pack.dem_grid_side, pack.dem_grid_side, [-half, -half], pack.tile_extent_m, water_level_ahd, 0.0);
    let wet_frac = hyd_grid.as_ref().map(|g| g.wet_cell_fraction()).unwrap_or(0.0);
    if let Some(ref g) = hyd_grid {
        crate::runtime::hmc_physics::set_active_dem_hydrology(Some(Arc::new(g.clone())));
    }
    let Ok(bundle) = build_splatted_terrain_bundle(
        &heights, pack.dem_grid_side, pack.dem_grid_side, [-half, -half], [half, half],
        129, profile.min_m, false, hyd_grid.as_ref(),
    ) else { return; };
    let water_level_rel = (water_level_ahd - profile.min_m).max(0.0);
    let water_geom = hyd_grid.as_ref().and_then(|g| build_regional_water_surface_geometry(g, profile.min_m));
    let scatter_slot = build_biome_scatter_slot_mesh(&bundle.scattered, 0.0);

    if let Ok(mut w) = state.try_borrow_mut() {
        crate::runtime::plenum_world::set_live_plenum_epoch(if pack.pack_id == "omeo-1834" { "1834" } else { "2026" });
        crate::runtime::clear_active_terrain();
        let ground_gap_m = measure_regional_ground_gap_m(&bundle.scattered, pack.tile_extent_m);
        let mut old_ids: Vec<String> = w.scene.assets.iter().map(|a| a.id.clone()).collect();
        old_ids.extend(crate::runtime::stream::slot_sync::with_slot_tracker_mut(|t| t.drain_all_slot_ids()));
        for known in ["habitat-terrain", "cotter-terrain-lod0", "cotter-terrain-lod1", "cotter-water", "cotter-bend-roads"] {
            old_ids.push(known.to_string());
        }
        old_ids.sort();
        old_ids.dedup();
        for id in old_ids { w.portal.remove_asset_slot(&id); }
        w.scene.assets.clear();
        w.resident_js_assets = None;
        let w = &mut *w;
        let _ = crate::runtime::instances::bind(&mut w.portal, &w.scene, &json!({}), None);
        w.portal.clear_biome_grass();
        let _ = w.portal.upload_splatted_terrain(
            &bundle.mesh, &to_portal_terrain_material_config(water_level_rel),
            &build_procedural_8layer_terrain_textures(128), &bundle.splat_8ch, bundle.splat_dim,
        );
        if let Some(ov) = overlay_mesh { let _ = w.portal.add_mesh_slot(REGIONAL_PMTILES_SLOT_ID, ov); }
        else { w.portal.remove_asset_slot(REGIONAL_PMTILES_SLOT_ID); }

        let gpu_scatter_count = if let Some((sm, cnt)) = scatter_slot {
            let _ = w.portal.add_mesh_slot(REGIONAL_SCATTER_SLOT_ID, sm);
            cnt
        } else {
            w.portal.remove_asset_slot(REGIONAL_SCATTER_SLOT_ID);
            0
        };
        if wet_frac < 0.92 {
            let grass_cfg = qualia_core_db::render::gpu::GrassScatterConfig {
                water_level_y: water_level_rel, water_margin_y: 0.35, min_normal_y: 0.80,
                cell_size_m: 1.8, min_height_m: 0.14, max_height_m: 0.40, density_threshold: 0.46,
                max_blades_per_cell: 6.0, min_half_width_m: 0.011, max_half_width_m: 0.022,
                min_lean: 0.25, max_lean: 0.60, root_sink_m: 0.020,
            };
            let live_wind = crate::runtime::ethology::current_biome_wind_uniform();
            if w.portal
                .set_biome_grass_scatter(
                    &bundle.grass_samples,
                    bundle.grass_dim,
                    [-half as f32, -half as f32],
                    [half as f32, half as f32],
                    grass_cfg,
                    live_wind,
                )
                .is_ok()
            {
                crate::runtime::ethology::mark_gpu_wind_uniform_uploaded();
            }
        }

        // Real WATER_SURFACE_WGSL geometry on WebGPU; translucent OpacityMode::Blend fallback on WebGL2.
        let mut water_pipeline = "none";
        if let (Some(g), Some((wpos, widx, mean_depth, mean_speed))) = (hyd_grid.as_ref(), water_geom) {
            let env = evaluate_water_optical_envelope(regional_water_optics_profile(pack.pack_id), mean_depth, 0.85, mean_speed);
            let regime = if pack.pack_id == "sydney" { "ocean" } else if mean_speed > 1.35 { "rapids" } else { "river" };
            let _ = apply_dem_water_optics_to_portal(&mut w.portal, &env, regime, g.dominant_flow_angle_rad(), 2);
            if w.portal.set_water_geometry(&wpos, &widx).unwrap_or(false) {
                w.portal.remove_asset_slot(REGIONAL_WATER_WEBGL2_SLOT_ID);
                water_pipeline = "water_surface_wgsl";
            } else if let Some(gl_slot) = build_regional_water_webgl2_translucent_slot(g, profile.min_m, &env) {
                let _ = w.portal.add_mesh_slot(REGIONAL_WATER_WEBGL2_SLOT_ID, gl_slot);
                water_pipeline = "webgl2_blend_translucent";
            }
        } else {
            let _ = w.portal.set_water_geometry(&[], &[]);
            w.portal.remove_asset_slot(REGIONAL_WATER_WEBGL2_SLOT_ID);
        }

        crate::runtime::locomotion::with_core_mut(|c| { c.mode = crate::runtime::locomotion::MovementMode::ObserveOrbit; });
        let (target, yaw, pitch, zoom) = select_regional_overlook_camera(pack.pack_id, &heights, pack.dem_grid_side, pack.tile_extent_m, profile.min_m);
        (w.camera.target, w.camera.yaw, w.camera.pitch, w.camera.zoom) = (target, yaw, pitch, zoom);
        w.goal = w.camera.clone();
        let _ = crate::runtime::set_camera(w);
        publish_region_state_and_diagnostics(
            w, pack.pack_id, pack.anchor_lat, pack.anchor_lon, &pack_sha256,
            profile, seam_delta_m, ground_gap_m, 1, gpu_scatter_count, wet_frac, pmtiles_verts,
            bundle.svt_target_near_texel_m, water_pipeline, true,
        );
        crate::runtime::text(
            "native-world-status",
            &format!("{} (WGS84 {:.4}°, {:.4}° · DEM {:.1}–{:.1} m AHD)", pack.title, pack.anchor_lat, pack.anchor_lon, profile.min_m, profile.max_m),
        );
    }
}
