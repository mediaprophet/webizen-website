// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! GPU CDLOD Quadtree Terrain, dynamic Cotter DEM Mosaic, Curved PMTiles/MVT Vector Overlays,
//! `WmsTileStreamer` 32-layer drape LRU cache, and Planetary Horizon Sky Limb (`SOTA-07`).

use super::geo_vectors::decode_pmtiles_v3_to_curved_overlays;
use qualia_geospatial::wms_streamer::{TileCoordinate, WmsTileStreamer};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt;
use webizen_render::geo_viewport::{
    build_cdlod_unit_patch_mesh, evaluate_cdlod_vertex_world_rel_cpu,
    evaluate_limb_optical_depth_cpu, max_adjacent_dem_seam_delta_m,
    prepare_cdlod_nodes_floating_origin_f64, sample_dem_bilinear_cpu, select_cdlod_quadtree_nodes,
    AtmosphereLimbUniforms, AtmosphereParams, CdlodFrameUniforms, CdlodNodeInstanceGpu,
    CdlodPatchVertex, VectorOverlayVertex, ATMOSPHERE_LIMB_WGSL, CDLOD_TERRAIN_WGSL,
    DEFAULT_CDLOD_PATCH_SUBDIVISIONS, MIN_CDLOD_SKIRT_DROP_M, VECTOR_OVERLAY_WGSL,
    WGS84_MEAN_RADIUS_M,
};

/// Maximum permitted elevation discrepancy across adjacent `1 km x 1 km` DEM tile edges (metres).
pub const MAX_DEM_EDGE_SEAM_DELTA_M: f32 = 0.05;
/// URL of the dynamic Cotter DEM tile catalog.
pub const COTTER_DEM_TILES_CATALOG_URL: &str = "/data/ewm/gis/cotter-dem-tiles.json";

/// Return upstream `webizen_render::geo_viewport` WGSL shader sources for host Etalon pipelines.
pub const fn geo_viewport_wgsl_sources() -> (&'static str, &'static str, &'static str) {
    (CDLOD_TERRAIN_WGSL, VECTOR_OVERLAY_WGSL, ATMOSPHERE_LIMB_WGSL)
}

/// Wrapper giving `qualia_geospatial::WmsTileStreamer` `Clone` + `Debug` for controller state.
pub struct DrapeTileCache(pub WmsTileStreamer);

impl Default for DrapeTileCache {
    fn default() -> Self {
        Self(WmsTileStreamer::default())
    }
}

impl Clone for DrapeTileCache {
    fn clone(&self) -> Self {
        Self(WmsTileStreamer {
            slots: self.0.slots,
            current_frame: self.0.current_frame,
        })
    }
}

impl fmt::Debug for DrapeTileCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let valid = self.0.slots.iter().filter(|s| s.is_valid).count();
        f.debug_struct("DrapeTileCache")
            .field("valid_slots", &valid)
            .field("current_frame", &self.0.current_frame)
            .finish()
    }
}

/// Descriptor for a `1 km x 1 km` (`251 x 251`, `4 m` spacing) DEM tile loaded from JSON catalog.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DemTileSpec {
    pub tile_id: String,
    pub grid_ij: [i32; 2],
    pub origin_enu_m: [f64; 2],
    pub spacing_m: f64,
    pub grid_side: usize,
    pub local_url: String,
    pub external_url: String,
}

/// JSON envelope for `/data/ewm/gis/cotter-dem-tiles.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CotterDemTileCatalog {
    #[serde(default)]
    pub schema: String,
    #[serde(default)]
    pub region_id: String,
    #[serde(default)]
    pub tiles: Vec<DemTileSpec>,
}

/// Parse a typed [`DemTileSpec`] list from `/data/ewm/gis/cotter-dem-tiles.json` bytes.
pub fn parse_dem_tile_catalog_json(raw: &[u8]) -> Result<Vec<DemTileSpec>, String> {
    let catalog: CotterDemTileCatalog =
        serde_json::from_slice(raw).map_err(|e| format!("Invalid DEM tile catalog JSON: {e}"))?;
    if catalog.tiles.is_empty() {
        return Err("DEM tile catalog contains zero tiles".into());
    }
    Ok(catalog.tiles)
}

/// Validated resident `.f32` DEM tile held inside the CDLOD viewport controller.
#[derive(Clone, Debug)]
pub struct DemTileRecord {
    pub tile_id: String,
    pub grid_ij: [i32; 2],
    pub origin_enu_m: [f64; 2],
    pub spacing_m: f64,
    pub grid_side: usize,
    pub heights_m: Vec<f32>,
}

impl DemTileRecord {
    pub fn from_f32_le_bytes(tile_id: impl Into<String>, grid_ij: [i32; 2], origin_enu_m: [f64; 2], spacing_m: f64, grid_side: usize, raw: &[u8]) -> Result<Self, String> {
        let expected = grid_side.checked_mul(grid_side).ok_or_else(|| "DEM grid dimensions overflow".to_string())?;
        if raw.len() != expected * 4 { return Err(format!("DEM tile byte length {} != expected {}", raw.len(), expected * 4)); }
        let heights_m: Vec<f32> = raw.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        if !heights_m.iter().all(|v| v.is_finite()) { return Err("DEM tile contains non-finite elevation samples".into()); }
        Ok(Self { tile_id: tile_id.into(), grid_ij, origin_enu_m, spacing_m, grid_side, heights_m })
    }
}

/// Honest per-frame telemetry emitted by [`GeoViewportCdlodController`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CdlodFrameSummary {
    pub active_region_id: String,
    pub resident_dem_tiles: usize,
    pub cdlod_nodes_selected: usize,
    pub cdlod_mesh_triangles: usize,
    pub cdlod_gpu_uploaded: bool,
    pub active_terrain_pipeline: String,
    pub max_seam_delta_m: f32,
    pub curved_vector_vertices: usize,
    pub curved_vector_indices: usize,
    pub wms_drape_slots_active: usize,
    pub limb_zenith_transmittance: [f32; 3],
    pub limb_camera_altitude_m: f32,
    pub limb_sun_dir: [f32; 3],
}

/// Live `webizen-render::geo_viewport` CDLOD quadtree, curved PMTiles/MVT overlay,
/// `WmsTileStreamer` 32-layer LRU cache, and planetary atmosphere limb controller (`SOTA-07`).
#[derive(Clone, Debug)]
pub struct GeoViewportCdlodController {
    pub active_region_id: String,
    pub active_terrain_pipeline: &'static str,
    pub cdlod_gpu_uploaded: bool,
    pub tiles: BTreeMap<[i32; 2], DemTileRecord>,
    pub drape_cache: DrapeTileCache,
    pub unit_patch_verts: Vec<CdlodPatchVertex>,
    pub unit_patch_indices: Vec<u32>,
    pub last_instances: Vec<CdlodNodeInstanceGpu>,
    pub last_frame_uniforms: CdlodFrameUniforms,
    pub last_limb_uniforms: AtmosphereLimbUniforms,
    pub last_zenith_transmittance: [f32; 3],
    pub curved_vector_vertices: Vec<VectorOverlayVertex>,
    pub curved_vector_indices: Vec<u32>,
    pub max_seam_delta_m: f32,
}

impl Default for GeoViewportCdlodController {
    fn default() -> Self {
        Self::new("cotter")
    }
}

impl GeoViewportCdlodController {
    pub fn new(region_id: impl Into<String>) -> Self {
        let (unit_patch_verts, unit_patch_indices) =
            build_cdlod_unit_patch_mesh(DEFAULT_CDLOD_PATCH_SUBDIVISIONS)
                .unwrap_or_else(|_| (Vec::new(), Vec::new()));
        Self {
            active_region_id: region_id.into(),
            active_terrain_pipeline: "portal_terrain_wgsl",
            cdlod_gpu_uploaded: false,
            tiles: BTreeMap::new(),
            drape_cache: DrapeTileCache::default(),
            unit_patch_verts,
            unit_patch_indices,
            last_instances: Vec::new(),
            last_frame_uniforms: CdlodFrameUniforms::default(),
            last_limb_uniforms: AtmosphereLimbUniforms::default(),
            last_zenith_transmittance: [0.92, 0.88, 0.82],
            curved_vector_vertices: Vec::new(),
            curved_vector_indices: Vec::new(),
            max_seam_delta_m: 0.0,
        }
    }

    /// Allocate or touch a 2D texture-array slice inside `qualia_geospatial::WmsTileStreamer`.
    pub fn register_drape_tile_slot(&mut self, zoom: u8, x: u32, y: u32) -> u32 {
        self.drape_cache.0.allocate_slot(&TileCoordinate { zoom, x, y })
    }

    /// Record whether host renderer actually uploaded CDLOD node instances to the GPU pipeline.
    pub fn set_cdlod_gpu_uploaded(&mut self, uploaded: bool) {
        self.cdlod_gpu_uploaded = uploaded;
    }

    /// Mount a `.f32` DEM tile and fail-closed verify adjacent tile edge seams `< 0.05 m`.
    pub fn mount_dem_tile(&mut self, tile: DemTileRecord) -> Result<f32, String> {
        let [gx, gz] = tile.grid_ij;
        let mut worst = 0.0_f32;
        for (neighbor_ij, is_ew, new_is_second) in [
            ([gx - 1, gz], true, true), ([gx + 1, gz], true, false),
            ([gx, gz - 1], false, true), ([gx, gz + 1], false, false),
        ] {
            if let Some(nb) = self.tiles.get(&neighbor_ij) {
                if nb.grid_side == tile.grid_side {
                    let (a, b) = if new_is_second {
                        (nb.heights_m.as_slice(), tile.heights_m.as_slice())
                    } else {
                        (tile.heights_m.as_slice(), nb.heights_m.as_slice())
                    };
                    if let Some(delta) = max_adjacent_dem_seam_delta_m(a, b, tile.grid_side, is_ew) {
                        if delta >= MAX_DEM_EDGE_SEAM_DELTA_M {
                            return Err(format!(
                                "DEM seam delta {delta:.4} m between '{}' and '{}' exceeds 0.05 m cap",
                                tile.tile_id, nb.tile_id
                            ));
                        }
                        worst = worst.max(delta);
                    }
                }
            }
        }
        self.max_seam_delta_m = self.max_seam_delta_m.max(worst);
        self.tiles.insert(tile.grid_ij, tile);
        Ok(worst)
    }

    fn stitch_tiles_composite(&self) -> Option<(Vec<f32>, usize, usize, [f64; 2], [f64; 2], f64)> {
        let first = self.tiles.values().next()?;
        let (side, spacing) = (first.grid_side, first.spacing_m);
        let min_gx = self.tiles.keys().map(|k| k[0]).min()?;
        let max_gx = self.tiles.keys().map(|k| k[0]).max()?;
        let min_gz = self.tiles.keys().map(|k| k[1]).min()?;
        let max_gz = self.tiles.keys().map(|k| k[1]).max()?;
        let step = side - 1;
        let nx = (max_gx - min_gx + 1) as usize * step + 1;
        let nz = (max_gz - min_gz + 1) as usize * step + 1;
        let mut composite = vec![0.0_f32; nx * nz];
        for (&[gx, gz], tile) in &self.tiles {
            if tile.grid_side != side {
                continue;
            }
            let (ox, oz) = ((gx - min_gx) as usize * step, (gz - min_gz) as usize * step);
            for iz in 0..side {
                let dst = (oz + iz) * nx + ox;
                composite[dst..dst + side].copy_from_slice(&tile.heights_m[iz * side..iz * side + side]);
            }
        }
        let min_x = min_gx as f64 * (step as f64 * spacing);
        let min_z = min_gz as f64 * (step as f64 * spacing);
        Some((composite, nx, nz, [min_x, min_z], [min_x + (nx - 1) as f64 * spacing, min_z + (nz - 1) as f64 * spacing], spacing))
    }

    /// Stitch all mounted DEM tiles into a contiguous heightfield and register into `locomotion`.
    pub fn register_composite_into_locomotion(&self) -> Result<(usize, usize), &'static str> {
        let (mut composite, nx, nz, [min_x, min_z], [max_x, max_z], spacing) =
            self.stitch_tiles_composite().ok_or("no DEM tiles mounted")?;
        if self.active_region_id == "cotter" && min_x <= 0.0 && max_x >= 0.0 && min_z <= 0.0 && max_z >= 0.0 {
            let ix = (((0.0 - min_x) / (max_x - min_x)).clamp(0.0, 1.0) * (nx - 1) as f64).round() as usize;
            let iz = (((0.0 - min_z) / (max_z - min_z)).clamp(0.0, 1.0) * (nz - 1) as f64).round() as usize;
            let dem_origin_y = composite[iz.min(nz - 1) * nx + ix.min(nx - 1)];
            let target_origin_y = crate::runtime::sample_active_terrain_height(0.0, 0.0)
                .unwrap_or_else(|| super::super::locomotion::cotter_natural_height(0.0, 0.0)) as f32;
            let shift = target_origin_y - dem_origin_y;
            for iz_i in 0..nz {
                let z = min_z + iz_i as f64 * spacing;
                for ix_i in 0..nx {
                    let x = min_x + ix_i as f64 * spacing;
                    let idx = iz_i * nx + ix_i;
                    let shifted = if shift.is_finite() { composite[idx] + shift } else { composite[idx] };
                    composite[idx] = super::super::locomotion::cotter_blended_dem_height(x, z, shifted, false);
                }
            }
        } else {
            let min_h = composite.iter().copied().filter(|v| v.is_finite()).fold(f32::INFINITY, f32::min);
            if min_h.is_finite() {
                for h in &mut composite { *h -= min_h; }
            }
        }
        super::super::locomotion::register_dem_heightfield_f32(min_x, max_x, min_z, max_z, nx, nz, composite)?;
        Ok((nx, nz))
    }

    /// Evaluate CDLOD quadtree leaves (`select_cdlod_quadtree_nodes` + floating-origin
    /// `prepare_cdlod_nodes_floating_origin_f64`), advance `WmsTileStreamer` LRU clock, and
    /// evaluate planetary horizon limb uniforms for this frame.
    pub fn update_frame(
        &mut self,
        cam_enu_f64: [f64; 3],
        camera_altitude_m: f64,
        sun_dir: [f32; 3],
    ) -> CdlodFrameSummary {
        self.drape_cache.0.advance_frame();
        let (root_min, root_size) = if !self.tiles.is_empty() {
            let (mut min_x, mut min_z) = (f64::INFINITY, f64::INFINITY);
            let (mut max_x, mut max_z) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
            for t in self.tiles.values() {
                let span = (t.grid_side.saturating_sub(1) as f64) * t.spacing_m;
                min_x = min_x.min(t.origin_enu_m[0]);
                min_z = min_z.min(t.origin_enu_m[1]);
                max_x = max_x.max(t.origin_enu_m[0] + span);
                max_z = max_z.max(t.origin_enu_m[1] + span);
            }
            ([min_x as f32, min_z as f32], (max_x - min_x).max(max_z - min_z).max(100.0) as f32)
        } else {
            ([-2_000.0_f32, -1_000.0_f32], 4_000.0_f32)
        };
        let cam_local = [
            (cam_enu_f64[0] - root_min[0] as f64) as f32,
            (cam_enu_f64[2] - root_min[1] as f64) as f32,
            camera_altitude_m.max(1.5) as f32,
        ];
        let specs = select_cdlod_quadtree_nodes(
            [0.0, 0.0], root_size, 5, cam_local, 1080.0, 60.0_f32.to_radians(), 12.0, 512 * 1024,
        )
        .unwrap_or_default();

        self.last_instances = prepare_cdlod_nodes_floating_origin_f64(
            &specs, [root_min[0] as f64, root_min[1] as f64], root_size as f64,
            cam_enu_f64, MIN_CDLOD_SKIRT_DROP_M, 4.0,
        );
        let mut frame_u = CdlodFrameUniforms::default();
        frame_u.camera_rel_pos_and_planet_r = [0.0, camera_altitude_m.max(0.5) as f32, 0.0, WGS84_MEAN_RADIUS_M as f32];
        frame_u.sun_dir_and_intensity = [sun_dir[0], sun_dir[1], sun_dir[2], 1.35];
        self.last_frame_uniforms = frame_u;

        let atmo = AtmosphereParams {
            planet_radius_m: WGS84_MEAN_RADIUS_M as f32, atmosphere_top_m: 100_000.0,
            rayleigh_scale_h_m: 8_000.0, mie_scale_h_m: 1_200.0,
            beta_rayleigh: [5.802e-6, 13.558e-6, 33.100e-6], mie_g: 0.76,
            beta_mie: [21.0e-6, 21.0e-6, 21.0e-6], sun_intensity: 20.0,
            sun_dir, ozone_peak_h_m: 25_000.0,
        };
        self.last_limb_uniforms = AtmosphereLimbUniforms::from_atmosphere_params(
            &atmo, camera_altitude_m.max(0.0),
            [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
            16, 6,
        );
        let (_tau, zenith_trans) =
            evaluate_limb_optical_depth_cpu(&self.last_limb_uniforms, [0.0, 1.0, 0.0], 120_000.0);
        self.last_zenith_transmittance = zenith_trans;
        let nodes_selected = self.last_instances.len();
        let wms_drape_slots_active = self.drape_cache.0.slots.iter().filter(|s| s.is_valid).count();

        CdlodFrameSummary {
            active_region_id: self.active_region_id.clone(), resident_dem_tiles: self.tiles.len(),
            cdlod_nodes_selected: nodes_selected, cdlod_mesh_triangles: nodes_selected.saturating_mul(self.unit_patch_indices.len() / 3),
            cdlod_gpu_uploaded: self.cdlod_gpu_uploaded, active_terrain_pipeline: self.active_terrain_pipeline.to_string(),
            max_seam_delta_m: self.max_seam_delta_m, curved_vector_vertices: self.curved_vector_vertices.len(),
            curved_vector_indices: self.curved_vector_indices.len(), wms_drape_slots_active,
            limb_zenith_transmittance: zenith_trans,
            limb_camera_altitude_m: self.last_limb_uniforms.cam_from_center_and_alt_m[3], limb_sun_dir: sun_dir,
        }
    }

    /// Return the live `webizen_render::geo_viewport` CDLOD quadtree node instances.
    pub(crate) fn last_selected_cdlod_nodes(&self) -> &[CdlodNodeInstanceGpu] {
        &self.last_instances
    }

    /// Return the live planetary horizon limb uniforms evaluated for the latest camera altitude.
    pub(crate) fn last_limb_uniforms(&self) -> &AtmosphereLimbUniforms {
        &self.last_limb_uniforms
    }

    /// Record which concrete terrain render pipeline is active (`"portal_terrain_wgsl"` or `"webgl2_splat"`).
    pub(crate) fn set_active_terrain_pipeline(&mut self, pipeline: &'static str) {
        self.active_terrain_pipeline = pipeline;
    }

    /// Resample mounted DEM tiles driven by the live `select_cdlod_quadtree_nodes` selection.
    pub(crate) fn build_cdlod_quadtree_heightfield_grid(
        &self,
        out_side: usize,
    ) -> Option<(Vec<f32>, usize, usize, [f64; 2], [f64; 2], usize)> {
        let (comp, nx, nz, min_xz, max_xz, _) = self.stitch_tiles_composite()?;
        let dst = out_side.clamp(17, 129);
        let mut resampled = Vec::with_capacity(dst * dst);
        for iz in 0..dst {
            let v = iz as f32 / (dst - 1) as f32;
            for ix in 0..dst {
                let u = ix as f32 / (dst - 1) as f32;
                resampled.push(sample_dem_bilinear_cpu(&comp, nx as u32, nz as u32, [u, v]));
            }
        }
        Some((resampled, dst, dst, min_xz, max_xz, self.last_instances.len()))
    }

    /// Decode a PMTiles v3 archive MVT tile via `locus-geospatial-codecs` and project features
    /// onto the curved WGS84 surface via `webizen-render::geo_viewport`.
    #[allow(clippy::too_many_arguments)]
    pub fn mount_pmtiles_v3_tile(&mut self, pmtiles_bytes: &[u8], z: u8, tx: u32, ty: u32, datum_lat: f64, datum_lon: f64, datum_alt_m: f64, floating_origin_enu: [f64; 3]) -> Result<usize, String> {
        let _ = self.register_drape_tile_slot(z, tx, ty);
        let (verts, idxs, feature_count) = decode_pmtiles_v3_to_curved_overlays(pmtiles_bytes, z, tx, ty, datum_lat, datum_lon, datum_alt_m, floating_origin_enu)?;
        self.curved_vector_vertices = verts;
        self.curved_vector_indices = idxs;
        Ok(feature_count)
    }

    /// Evaluate a single unit-patch CDLOD vertex against a mounted tile for seam/ground verification.
    pub fn evaluate_first_vertex_cpu(&self, tile_ij: [i32; 2]) -> Option<([f32; 3], f32)> {
        let tile = self.tiles.get(&tile_ij)?;
        let vert = self.unit_patch_verts.first()?;
        let inst = self.last_instances.first()?;
        Some(evaluate_cdlod_vertex_world_rel_cpu(
            vert, inst, &self.last_frame_uniforms, &tile.heights_m, tile.grid_side as u32, tile.grid_side as u32,
        ))
    }
}

thread_local! {
    pub(super) static ACTIVE_GEO_CDLOD: RefCell<GeoViewportCdlodController> =
        RefCell::new(GeoViewportCdlodController::default());
}

pub fn update_active_geo_cdlod(
    cam_enu_f64: [f64; 3],
    camera_altitude_m: f64,
    sun_dir: [f32; 3],
) -> CdlodFrameSummary {
    ACTIVE_GEO_CDLOD.with(|cell| cell.borrow_mut().update_frame(cam_enu_f64, camera_altitude_m, sun_dir))
}

pub(crate) fn set_active_terrain_pipeline(pipeline: &'static str) {
    ACTIVE_GEO_CDLOD.with(|cell| cell.borrow_mut().set_active_terrain_pipeline(pipeline));
}

pub(crate) fn active_cdlod_telemetry() -> (usize, usize, &'static str, [f32; 3]) {
    ACTIVE_GEO_CDLOD.with(|cell| {
        let c = cell.borrow();
        let nodes = c.last_instances.len();
        let tris = nodes.saturating_mul(c.unit_patch_indices.len() / 3);
        (nodes, tris, c.active_terrain_pipeline, c.last_zenith_transmittance)
    })
}

pub(crate) fn last_active_sun_dir() -> [f32; 3] {
    ACTIVE_GEO_CDLOD.with(|cell| {
        let s = cell.borrow().last_limb_uniforms.sun_dir_and_intensity;
        let len = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt();
        if len.is_finite() && len > 1e-4 { [s[0] / len, s[1] / len, s[2] / len] } else { [0.35, 0.86, 0.37] }
    })
}

pub fn mount_active_dem_tile(tile: DemTileRecord) -> Result<f32, String> {
    ACTIVE_GEO_CDLOD.with(|cell| {
        let mut ctrl = cell.borrow_mut();
        let seam = ctrl.mount_dem_tile(tile)?;
        let _ = ctrl.register_composite_into_locomotion();
        Ok(seam)
    })
}

pub fn switch_active_region_dem(
    region_id: &str,
    dem_f32_bytes: &[u8],
    grid_side: usize,
    extent_m: f64,
) -> Result<(usize, usize), String> {
    let spacing = extent_m / (grid_side.saturating_sub(1).max(1) as f64);
    let half = extent_m * 0.5;
    let tile = DemTileRecord::from_f32_le_bytes(
        format!("regional-{region_id}"), [0, 0], [-half, -half], spacing, grid_side, dem_f32_bytes,
    )?;
    ACTIVE_GEO_CDLOD.with(|cell| {
        let mut ctrl = cell.borrow_mut();
        ctrl.active_region_id = region_id.to_string();
        ctrl.tiles.clear();
        ctrl.max_seam_delta_m = 0.0;
        ctrl.mount_dem_tile(tile)?;
        ctrl.register_composite_into_locomotion().map_err(|e| e.to_string())
    })
}
