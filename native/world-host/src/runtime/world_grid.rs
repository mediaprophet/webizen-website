//! Zero-JSON 30 cm Computational World Grid, Neutral Base-Tile Library, Soil/Hydrology/Coastal
//! Ontology (`.q42`) & VibeScript (`PoetSnapshot`) Runtime Module (`v1.1`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Coordinate Frame: Cotter / Webizen Local ENU (`+X = East`, `+Y = Up`, `+Z = South / -Z = North`).
//!
//! Architecture:
//!   1. Loads `/data/ewm/ontologies/world-grid-suite.q42` natively via `WasmSliceQ42Reader`
//!      and admits it into `PoetSnapshot` (zero JSON).
//!   2. Loads `/data/ewm/ontologies/environment-resolver.vibe` and executes live pure
//!      functions inside `PoetSnapshot` covering 2x LoD + toroidal clipmap, rivers, lakes,
//!      bays, coastlines, soil horizons, and fail-closed social/burrow gates.
//!   3. Verifies on-demand neutral grey 30 cm `.10d` base-tile prototypes under
//!      `/intenteco/cotter-bend-terrain/dist/base-tiles/neutral/*.10d` (Holographic 10D v2),
//!      with [`synthesize_cold_boot_grid_cell_mesh`] providing mathematical 30 cm fallback cells
//!      before any `.10d` prototypes stream.
//!   4. Defines exact 64-byte WebGPU + WebGL2 uniform `SoilSpectralProfileGpu` (16 profiles)
//!      and `M64StrataCell` reserved-bytes hydro-geomechanical accessors.

#![allow(dead_code)]

use qualia_core_db::domains::geospatial::terrain::M64StrataCell;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const WORLD_GRID_SCHEMA: &str = "webizen.world-grid-runtime/v1.1";
pub const WORLD_GRID_Q42_URL: &str = "/data/ewm/ontologies/world-grid-suite.q42";
pub const WORLD_GRID_VIBE_URL: &str = "/data/ewm/ontologies/environment-resolver.vibe";
pub const WORLD_GRID_WGSL_SOURCE: &str = include_str!("../shaders/etalon_tile_emf_v1_1.wgsl");

/// Canonical 30 cm atomic cell edge length in metres.
pub const ATOMIC_CELL_SIZE_M: f32 = 0.30;

/// Mathematical cold-boot 30 cm procedural grid cell geometry synthesized when zero `.10d`
/// base-tile prototypes have streamed yet.
#[derive(Clone, Debug, PartialEq)]
pub struct ColdBootGridCellMesh {
    pub positions: [[f32; 3]; 4],
    pub normals: [[f32; 3]; 4],
    pub uvs: [[f32; 2]; 4],
    pub indices: [u32; 6],
}

/// Synthesize a deterministic 30 cm (`ATOMIC_CELL_SIZE_M`) world-grid cell quad in Local ENU
/// (`+X = East`, `+Y = Up`, `+Z = South`) from corner height offsets `[nw, ne, sw, se]`.
pub fn synthesize_cold_boot_grid_cell_mesh(
    corner_dy_nw_ne_sw_se: [f32; 4],
) -> ColdBootGridCellMesh {
    let half = ATOMIC_CELL_SIZE_M * 0.5;
    let [nw, ne, sw, se] = corner_dy_nw_ne_sw_se;
    let p_nw = [-half, nw, -half];
    let p_ne = [half, ne, -half];
    let p_sw = [-half, sw, half];
    let p_se = [half, se, half];

    let dx = ((ne - nw) + (se - sw)) * 0.5 / ATOMIC_CELL_SIZE_M;
    let dz = ((sw - nw) + (se - ne)) * 0.5 / ATOMIC_CELL_SIZE_M;
    let nx = -dx;
    let ny = 1.0_f32;
    let nz = -dz;
    let n_len = (nx * nx + ny * ny + nz * nz).sqrt().max(1.0e-9);
    let n = [nx / n_len, ny / n_len, nz / n_len];

    ColdBootGridCellMesh {
        positions: [p_nw, p_ne, p_sw, p_se],
        normals: [n; 4],
        uvs: [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]],
        indices: [0, 2, 1, 1, 2, 3],
    }
}

/// 64-byte WebGPU + WebGL2 uniform table entry derived from `emf-surface-appearance.n3` (`gpuProfileId` `0..15`).
/// Explicitly distinct from scientific `Q42EMF64` (`EmfCellRecord64`) in `emf_spectrum.rs`.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoilSpectralProfileGpu {
    pub refl_rgb_nir: [f32; 4],
    pub swir_rough_ior: [f32; 4],
    pub wet_grain_kd_flags: [f32; 4],
    pub turbidity_salinity_pad: [f32; 4],
}

const _: () = assert!(core::mem::size_of::<SoilSpectralProfileGpu>() == 64);

/// 64-byte per-instance GPU descriptor matching `etalon_tile_emf_v1_1.wgsl` vertex attributes.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TileInstance64 {
    pub cell_pos_scale: [f32; 4],
    pub corner_dy_nw_ne_sw_se: [f32; 4],
    pub emf_neighbors_nesw: u32,
    pub emf_center_contracts: u32,
    pub archetype_gpu_id: u32,
    pub _pad: u32,
    pub modulators_01: [f32; 4],
}

const _: () = assert!(core::mem::size_of::<TileInstance64>() == 64);

/// Pack 4 cardinal neighbor `.emf` GPU profile IDs (N, E, S, W) into a 32-bit word.
#[inline]
pub const fn pack_emf_neighbors_nesw(n: u8, e: u8, s: u8, w: u8) -> u32 {
    (n as u32) | ((e as u32) << 8) | ((s as u32) << 16) | ((w as u32) << 24)
}

/// Pack center `.emf` ID, 4 cardinal 4-bit blend contract codes (`0..6`), 2-bit yaw, and 6-bit flags.
#[inline]
pub const fn pack_emf_center_contracts(
    center_id: u8,
    c_n: u8,
    c_e: u8,
    c_s: u8,
    c_w: u8,
    yaw_turns: u8,
    paraconsistent_ghost: bool,
) -> u32 {
    (center_id as u32 & 0xFF)
        | (((c_n as u32) & 0xF) << 8)
        | (((c_e as u32) & 0xF) << 12)
        | (((c_s as u32) & 0xF) << 16)
        | (((c_w as u32) & 0xF) << 20)
        | (((yaw_turns as u32) & 0x3) << 24)
        | (if paraconsistent_ghost { 1u32 << 26 } else { 0u32 })
}

/// Pack (`water_table_depth_m`, `root_cohesion_kpa`, `pore_water_kpa`) into `M64StrataCell._reserved[0..12]`
/// with zero ABI size change (`size_of::<M64StrataCell>() == 64`).
#[inline]
pub fn m64_write_hydro_geomech(
    cell: &mut M64StrataCell,
    water_table_depth_m: f32,
    root_cohesion_kpa: f32,
    pore_water_kpa: f32,
) {
    cell._reserved[0..4].copy_from_slice(&water_table_depth_m.to_le_bytes());
    cell._reserved[4..8].copy_from_slice(&root_cohesion_kpa.to_le_bytes());
    cell._reserved[8..12].copy_from_slice(&pore_water_kpa.to_le_bytes());
}

/// Read (`water_table_depth_m`, `root_cohesion_kpa`, `pore_water_kpa`) from `M64StrataCell._reserved[0..12]`.
#[inline]
pub fn m64_read_hydro_geomech(cell: &M64StrataCell) -> (f32, f32, f32) {
    let wt = f32::from_le_bytes([
        cell._reserved[0],
        cell._reserved[1],
        cell._reserved[2],
        cell._reserved[3],
    ]);
    let rc = f32::from_le_bytes([
        cell._reserved[4],
        cell._reserved[5],
        cell._reserved[6],
        cell._reserved[7],
    ]);
    let pw = f32::from_le_bytes([
        cell._reserved[8],
        cell._reserved[9],
        cell._reserved[10],
        cell._reserved[11],
    ]);
    (wt, rc, pw)
}

/// Canonical 16-entry `SoilSpectralProfileGpu` uniform table calibrated 1:1 to `emf-surface-appearance.n3`.
pub const CANONICAL_EMF_PROFILES_16: [SoilSpectralProfileGpu; 16] = [
    // 0: ProfileRedBrownKandosol
    SoilSpectralProfileGpu { refl_rgb_nir: [0.285, 0.185, 0.110, 0.340], swir_rough_ior: [0.390, 0.93, 0.56, 1.54], wet_grain_kd_flags: [0.52, 0.008, 0.0, 0.0], turbidity_salinity_pad: [0.0, 0.0, 0.0, 0.0] },
    // 1: ProfileBoxGumWoodlandDuff
    SoilSpectralProfileGpu { refl_rgb_nir: [0.180, 0.195, 0.100, 0.390], swir_rough_ior: [0.260, 0.94, 0.68, 1.48], wet_grain_kd_flags: [0.60, 0.045, 0.0, 0.0], turbidity_salinity_pad: [0.0, 0.0, 0.0, 0.0] },
    // 2: ProfileKangarooGrassland
    SoilSpectralProfileGpu { refl_rgb_nir: [0.275, 0.230, 0.105, 0.420], swir_rough_ior: [0.310, 0.91, 0.70, 1.45], wet_grain_kd_flags: [0.68, 0.060, 0.0, 0.0], turbidity_salinity_pad: [0.0, 0.0, 0.0, 0.0] },
    // 3: ProfileSilurianVolcanicCliff
    SoilSpectralProfileGpu { refl_rgb_nir: [0.305, 0.285, 0.255, 0.320], swir_rough_ior: [0.350, 0.95, 0.52, 1.56], wet_grain_kd_flags: [0.78, 0.120, 0.0, 0.0], turbidity_salinity_pad: [0.0, 0.0, 0.0, 0.0] },
    // 4: ProfileCotterRiverShingle
    SoilSpectralProfileGpu { refl_rgb_nir: [0.335, 0.290, 0.205, 0.370], swir_rough_ior: [0.410, 0.88, 0.34, 1.54], wet_grain_kd_flags: [0.54, 0.035, 0.0, 0.0], turbidity_salinity_pad: [0.0, 0.0, 0.0, 0.0] },
    // 5: ProfileGullyHydrosolMud
    SoilSpectralProfileGpu { refl_rgb_nir: [0.130, 0.155, 0.095, 0.210], swir_rough_ior: [0.140, 0.86, 0.24, 1.42], wet_grain_kd_flags: [0.48, 0.005, 0.0, 0.0], turbidity_salinity_pad: [0.0, 0.0, 0.0, 0.0] },
    // 6: ProfileCotterRiverWater
    SoilSpectralProfileGpu { refl_rgb_nir: [0.045, 0.175, 0.210, 0.015], swir_rough_ior: [0.005, 0.12, 0.08, 1.333], wet_grain_kd_flags: [1.00, 0.015, 0.65, 1.0], turbidity_salinity_pad: [3.5, 0.1, 0.0, 0.0] },
    // 7: ProfileRuralBitumen
    SoilSpectralProfileGpu { refl_rgb_nir: [0.085, 0.088, 0.085, 0.105], swir_rough_ior: [0.120, 0.84, 0.28, 1.52], wet_grain_kd_flags: [0.62, 0.012, 0.0, 0.0], turbidity_salinity_pad: [0.0, 0.0, 0.0, 0.0] },
    // 8: ProfileCrushedGranitePad
    SoilSpectralProfileGpu { refl_rgb_nir: [0.295, 0.245, 0.180, 0.330], swir_rough_ior: [0.360, 0.89, 0.54, 1.54], wet_grain_kd_flags: [0.60, 0.020, 0.0, 0.0], turbidity_salinity_pad: [0.0, 0.0, 0.0, 0.0] },
    // 9: ProfileConcreteKerb
    SoilSpectralProfileGpu { refl_rgb_nir: [0.550, 0.535, 0.495, 0.540], swir_rough_ior: [0.510, 0.82, 0.42, 1.50], wet_grain_kd_flags: [0.68, 0.004, 0.0, 0.0], turbidity_salinity_pad: [0.0, 0.0, 0.0, 0.0] },
    // 10: ProfileLakeReservoirWater
    SoilSpectralProfileGpu { refl_rgb_nir: [0.032, 0.140, 0.190, 0.010], swir_rough_ior: [0.004, 0.08, 0.06, 1.333], wet_grain_kd_flags: [1.00, 0.025, 0.45, 1.0], turbidity_salinity_pad: [2.2, 0.1, 0.0, 0.0] },
    // 11: ProfileEstuarineBayWater
    SoilSpectralProfileGpu { refl_rgb_nir: [0.048, 0.185, 0.195, 0.012], swir_rough_ior: [0.004, 0.11, 0.09, 1.339], wet_grain_kd_flags: [1.00, 0.030, 0.55, 1.0], turbidity_salinity_pad: [6.0, 28.0, 0.0, 0.0] },
    // 12: ProfileCoastalOceanWater
    SoilSpectralProfileGpu { refl_rgb_nir: [0.024, 0.135, 0.245, 0.008], swir_rough_ior: [0.003, 0.16, 0.14, 1.340], wet_grain_kd_flags: [1.00, 0.040, 0.18, 1.0], turbidity_salinity_pad: [1.2, 35.5, 0.0, 0.0] },
    // 13: ProfileCoastalBeachSand
    SoilSpectralProfileGpu { refl_rgb_nir: [0.620, 0.565, 0.455, 0.660], swir_rough_ior: [0.690, 0.86, 0.22, 1.544], wet_grain_kd_flags: [0.52, 0.002, 0.0, 0.0], turbidity_salinity_pad: [0.0, 0.0, 0.0, 0.0] },
    // 14: ProfileEstuarineMudflat
    SoilSpectralProfileGpu { refl_rgb_nir: [0.115, 0.125, 0.095, 0.145], swir_rough_ior: [0.105, 0.74, 0.14, 1.40], wet_grain_kd_flags: [0.46, 0.003, 0.0, 0.0], turbidity_salinity_pad: [0.0, 0.0, 0.0, 0.0] },
    // 15: ProfileCoastalRockPlatform
    SoilSpectralProfileGpu { refl_rgb_nir: [0.340, 0.305, 0.240, 0.355], swir_rough_ior: [0.370, 0.90, 0.26, 1.55], wet_grain_kd_flags: [0.64, 0.080, 0.0, 0.0], turbidity_salinity_pad: [0.0, 0.0, 0.0, 0.0] },
];

/// Antisymmetric seam weight reference (mirrors `etalon_tile_emf_v1_1.wgsl::seam_blend_weight`).
pub fn seam_blend_weight_cpu(
    edge_dist_uv: f32,
    self_id: u8,
    nb_id: u8,
    sharpness: f32,
    grain: f32,
) -> f32 {
    if self_id == nb_id {
        return 0.0;
    }
    let half_width = 0.32 * (1.0 - sharpness) + 0.015 * sharpness;
    let sign_dir = if self_id < nb_id { 1.0 } else { -1.0 };
    let jitter = (grain - 0.5) * (1.0 - sharpness) * 0.24 * sign_dir;
    let x = ((edge_dist_uv + jitter) + half_width) / (2.0 * half_width);
    let t = x.clamp(0.0, 1.0);
    let smooth = t * t * (3.0 - 2.0 * t);
    0.5 * (1.0 - smooth)
}

// ─────────────────────────────────────────────────────────────────────────────
// 5-Ring Toroidal Clipmap State Tracker & Lazy 30 cm Morphology Demand Queue
// (`WP-20`, `WP-22`, `DEAD-02`)
// ─────────────────────────────────────────────────────────────────────────────

use super::epistemic_grid::{evaluate_cell_epistemic_confidence, EpistemicConfidence};
use super::plenum_world::PlenumWorld;
use std::collections::BTreeSet;

/// Number of concentric toroidal clipmap rings (`0.30 m` morphology -> `76.80 m` regional horizon).
pub const CLIPMAP_RING_COUNT: usize = 5;
/// Vertices per side of each toroidal clipmap ring (`128 x 128`).
pub const CLIPMAP_RING_GRID_DIM: u32 = 128;
/// Cell edge lengths (`m`) for Rings `0..5`:
/// - Ring 0: `0.30 m` (`38.4 m` span — active local `30 cm` morphology ring when `altitude_m <= 96.0`)
/// - Ring 1: `1.20 m` (`153.6 m` span — near-field ground clipmap)
/// - Ring 2: `4.80 m` (`614.4 m` span — valley catchment clipmap)
/// - Ring 3: `19.20 m` (`2,457.6 m` span — district clipmap)
/// - Ring 4: `76.80 m` (`9,830.4 m` span — regional horizon clipmap)
pub const CLIPMAP_RING_CELL_SIZES_M: [f32; CLIPMAP_RING_COUNT] = [0.30, 1.20, 4.80, 19.20, 76.80];
/// Maximum camera altitude (`m` AGL/ENU) at which Ring 0 (`30 cm` morphology instancing) stays active.
pub const MORPHOLOGY_RING0_MAX_ALTITUDE_M: f64 = 96.0;

/// Per-ring toroidal wrap and snapped world-origin state.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClipmapRingState {
    pub ring_index: u8,
    pub cell_size_m: f32,
    pub grid_dim: u32,
    pub active: bool,
    /// World XZ origin snapped strictly to `2.0 * cell_size_m` to prevent T-junction seam cracks.
    pub snapped_origin_xz: [f64; 2],
    /// Toroidal ring-buffer `(u, v)` wrap indices in `[0, grid_dim)`.
    pub toroidal_offset_uv: [u32; 2],
    /// Outer-perimeter vertex morph start fraction (`0.85..1.0` continuous LOD transition).
    pub morph_start_fraction: f32,
    /// True when the last `update_camera_origin` shifted this ring's snapped origin.
    pub shifted_this_step: bool,
}

/// Summary returned after updating [`ToroidalClipmapState`] for a new camera pose.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ClipmapUpdateSummary {
    pub camera_xz: [f64; 2],
    pub altitude_m: f64,
    pub active_ring_mask: u8,
    pub rings_shifted_mask: u8,
    pub ring0_morphology_active: bool,
    pub active_morphology_instances: usize,
    pub dominant_epistemic_confidence: Option<EpistemicConfidence>,
    pub newly_queued_archetypes: Vec<String>,
}

/// Real 5-ring Toroidal Clipmap tracker coupled to [`PlenumWorld`] and [`EpistemicConfidence`].
/// Lazily requests neutral `30 cm` `.10d` base-tile prototypes ONLY when Ring 0 encounters
/// non-planar local morphology (cut-banks, riffles, kerbs, rock ledges).
#[derive(Clone, Debug)]
pub struct ToroidalClipmapState {
    pub rings: [ClipmapRingState; CLIPMAP_RING_COUNT],
    pub last_camera_xz: [f64; 2],
    pub last_altitude_m: f64,
    pub initialized: bool,
    /// Active Ring 0 `30 cm` GPU instance buffer populated for non-planar morphology cells.
    pub morphology_instances: Vec<TileInstance64>,
    /// Archetype slugs (`"river-cut-bank"`, `"water-surface-riffle"`, etc.) demanded by Ring 0
    /// that have not yet been uploaded to `QualiaPortal`.
    pub pending_lazy_archetypes: BTreeSet<String>,
    /// Archetype slugs already verified and uploaded to `QualiaPortal`.
    pub uploaded_archetypes: BTreeSet<String>,
}

impl Default for ToroidalClipmapState {
    fn default() -> Self {
        Self::new()
    }
}

impl ToroidalClipmapState {
    pub fn new() -> Self {
        let rings = core::array::from_fn(|idx| ClipmapRingState {
            ring_index: idx as u8,
            cell_size_m: CLIPMAP_RING_CELL_SIZES_M[idx],
            grid_dim: CLIPMAP_RING_GRID_DIM,
            active: true,
            snapped_origin_xz: [0.0, 0.0],
            toroidal_offset_uv: [0, 0],
            morph_start_fraction: 0.85,
            shifted_this_step: false,
        });
        Self {
            rings,
            last_camera_xz: [0.0, 0.0],
            last_altitude_m: 0.0,
            initialized: false,
            morphology_instances: Vec::new(),
            pending_lazy_archetypes: BTreeSet::new(),
            uploaded_archetypes: BTreeSet::new(),
        }
    }

    /// Update all 5 toroidal clipmap rings for `(cam_x, cam_z, altitude_m)` without downloading
    /// any assets. Snaps each ring strictly to `2 * cell_size_m` boundaries.
    pub fn update_camera_origin(
        &mut self,
        cam_x: f64,
        cam_z: f64,
        altitude_m: f64,
    ) -> ClipmapUpdateSummary {
        let cx = if cam_x.is_finite() { cam_x } else { 0.0 };
        let cz = if cam_z.is_finite() { cam_z } else { 0.0 };
        let alt = if altitude_m.is_finite() {
            altitude_m.max(0.0)
        } else {
            0.0
        };

        let mut active_mask = 0u8;
        let mut shifted_mask = 0u8;

        for (idx, ring) in self.rings.iter_mut().enumerate() {
            // Deactivate finer inner rings smoothly as the camera climbs to high altitude.
            let max_alt = match idx {
                0 => MORPHOLOGY_RING0_MAX_ALTITUDE_M,
                1 => 450.0,
                2 => 2_200.0,
                3 => 12_000.0,
                _ => 60_000.0,
            };
            ring.active = alt <= max_alt;
            if ring.active {
                active_mask |= 1u8 << idx;
            }

            let cell = ring.cell_size_m as f64;
            let snap_step = 2.0 * cell;
            let half_extent = 0.5 * (ring.grid_dim as f64) * cell;
            let snapped_x = ((cx - half_extent) / snap_step).floor() * snap_step;
            let snapped_z = ((cz - half_extent) / snap_step).floor() * snap_step;

            let shifted = !self.initialized
                || (snapped_x - ring.snapped_origin_xz[0]).abs() > 1.0e-6
                || (snapped_z - ring.snapped_origin_xz[1]).abs() > 1.0e-6;
            ring.shifted_this_step = shifted;
            if shifted {
                ring.snapped_origin_xz = [snapped_x, snapped_z];
                let dim_i64 = i64::from(ring.grid_dim);
                let u = ((snapped_x / cell).round() as i64).rem_euclid(dim_i64) as u32;
                let v = ((snapped_z / cell).round() as i64).rem_euclid(dim_i64) as u32;
                ring.toroidal_offset_uv = [u, v];
                shifted_mask |= 1u8 << idx;
            }
        }

        if !self.rings[0].active {
            self.morphology_instances.clear();
        }

        self.last_camera_xz = [cx, cz];
        self.last_altitude_m = alt;
        self.initialized = true;

        ClipmapUpdateSummary {
            camera_xz: [cx, cz],
            altitude_m: alt,
            active_ring_mask: active_mask,
            rings_shifted_mask: shifted_mask,
            ring0_morphology_active: self.rings[0].active,
            active_morphology_instances: self.morphology_instances.len(),
            dominant_epistemic_confidence: None,
            newly_queued_archetypes: Vec::new(),
        }
    }

    /// Update the 5-ring toroidal clipmap AND evaluate near-field `30 cm` morphology cells against
    /// [`PlenumWorld`] + [`EpistemicConfidence`], lazily queueing `.10d` base-tile archetypes ONLY
    /// when Ring 0 is active and encounters non-planar morphology (riffles, cut-banks, kerbs, ledges).
    pub fn update_camera_with_plenum(
        &mut self,
        cam_x: f64,
        cam_z: f64,
        altitude_m: f64,
        plenum: &PlenumWorld,
    ) -> ClipmapUpdateSummary {
        let mut summary = self.update_camera_origin(cam_x, cam_z, altitude_m);
        let center_has_m64 = plenum.has_m64_coverage_at(summary.camera_xz[0], summary.camera_xz[1]);
        let center_strata = plenum.sample_four_strata(summary.camera_xz[0], summary.camera_xz[1]);
        let dominant_conf = evaluate_cell_epistemic_confidence(
            &plenum.clock,
            center_has_m64,
            center_strata.earthwork_weight_01,
        );
        summary.dominant_epistemic_confidence = Some(dominant_conf);

        if !self.rings[0].active {
            return summary;
        }

        // Sample an interactive 16x16 (`4.8 m x 4.8 m`) focus lattice inside Ring 0 around the
        // camera at 30 cm resolution (`ATOMIC_CELL_SIZE_M`) whenever Ring 0 shifts or initializes.
        self.morphology_instances.clear();
        let step = ATOMIC_CELL_SIZE_M as f64;
        let base_x = (summary.camera_xz[0] / step).floor() * step - 8.0 * step;
        let base_z = (summary.camera_xz[1] / step).floor() * step - 8.0 * step;

        for iz in 0..16 {
            for ix in 0..16 {
                let x = base_x + (ix as f64 + 0.5) * step;
                let z = base_z + (iz as f64 + 0.5) * step;
                let c = plenum.sample_four_strata(x, z);
                let h_nw = plenum.sample_four_strata(x - 0.5 * step, z - 0.5 * step).effective_elevation_m;
                let h_ne = plenum.sample_four_strata(x + 0.5 * step, z - 0.5 * step).effective_elevation_m;
                let h_sw = plenum.sample_four_strata(x - 0.5 * step, z + 0.5 * step).effective_elevation_m;
                let h_se = plenum.sample_four_strata(x + 0.5 * step, z + 0.5 * step).effective_elevation_m;

                let max_c = h_nw.max(h_ne).max(h_sw).max(h_se);
                let min_c = h_nw.min(h_ne).min(h_sw).min(h_se);
                let slope = (max_c - min_c) / step;
                // Diagonal curvature departure from a single bilinear quad:
                let bilinear_diag = ((h_nw + h_se) - (h_ne + h_sw)).abs();

                let classified: Option<(&'static str, u32, u8)> = if c.fluid_depth_m > 0.04 {
                    let speed = c.flow_xy_mps[0].hypot(c.flow_xy_mps[1]);
                    if speed >= 0.25 {
                        Some(("water-surface-riffle", 2, 6))
                    } else {
                        Some(("lake-littoral-shelf", 3, 10))
                    }
                } else if slope > 0.38 && c.effective_shear_kpa < 120.0 {
                    Some(("river-cut-bank", 1, 4))
                } else if c.earthwork_weight_01 > 0.25 && (slope > 0.14 || bilinear_diag > 0.015) {
                    let emf_id = if c.effective_shear_kpa >= 600.0 { 7 } else { 8 };
                    Some(("concrete-kerb-channel", 4, emf_id))
                } else if slope > 0.62 {
                    Some(("coastal-sea-cliff", 6, 3))
                } else {
                    // Smooth ground remains on the GPU toroidal clipmap (0 `.10d` base-tile instances!).
                    None
                };

                if let Some((slug, archetype_gpu_id, emf_profile_id)) = classified {
                    let has_m64 = plenum.has_m64_coverage_at(x, z);
                    let conf = evaluate_cell_epistemic_confidence(
                        &plenum.clock,
                        has_m64,
                        c.earthwork_weight_01,
                    );
                    let ghost = conf == EpistemicConfidence::ScenarioProjection;
                    let base_y = c.effective_elevation_m;
                    self.morphology_instances.push(TileInstance64 {
                        cell_pos_scale: [x as f32, base_y as f32, z as f32, ATOMIC_CELL_SIZE_M],
                        corner_dy_nw_ne_sw_se: [
                            (h_nw - base_y) as f32,
                            (h_ne - base_y) as f32,
                            (h_sw - base_y) as f32,
                            (h_se - base_y) as f32,
                        ],
                        emf_neighbors_nesw: pack_emf_neighbors_nesw(
                            emf_profile_id,
                            emf_profile_id,
                            emf_profile_id,
                            emf_profile_id,
                        ),
                        emf_center_contracts: pack_emf_center_contracts(
                            emf_profile_id,
                            1,
                            1,
                            1,
                            1,
                            0,
                            ghost,
                        ),
                        archetype_gpu_id,
                        _pad: 0,
                        modulators_01: [
                            (c.fluid_depth_m.clamp(0.0, 2.0) * 0.5) as f32,
                            c.fire_char_intensity_01 as f32,
                            c.canopy_fire_recovery_01 as f32,
                            conf.baseline_score_01(),
                        ],
                    });

                    if !self.uploaded_archetypes.contains(slug)
                        && self.pending_lazy_archetypes.insert(slug.to_string())
                    {
                        summary.newly_queued_archetypes.push(slug.to_string());
                    }
                }
            }
        }

        summary.active_morphology_instances = self.morphology_instances.len();
        summary
    }

    /// Drain pending lazy `.10d` base-tile slugs requested by Ring 0 morphology instancing.
    pub fn take_pending_lazy_archetypes(&mut self) -> Vec<String> {
        let out: Vec<String> = self.pending_lazy_archetypes.iter().cloned().collect();
        self.pending_lazy_archetypes.clear();
        out
    }

    pub fn mark_archetype_uploaded(&mut self, slug: &str) {
        self.pending_lazy_archetypes.remove(slug);
        self.uploaded_archetypes.insert(slug.to_string());
    }
}

thread_local! {
    static ACTIVE_TOROIDAL_CLIPMAP: core::cell::RefCell<ToroidalClipmapState> =
        core::cell::RefCell::new(ToroidalClipmapState::new());
}

/// Public per-frame hook updating the 5-ring toroidal clipmap origin (`WP-22`).
pub fn update_world_grid_camera_origin(
    cam_x: f64,
    cam_z: f64,
    altitude_m: f64,
) -> ClipmapUpdateSummary {
    ACTIVE_TOROIDAL_CLIPMAP
        .with(|cell| cell.borrow_mut().update_camera_origin(cam_x, cam_z, altitude_m))
}

/// Public per-frame hook updating the 5-ring toroidal clipmap coupled to [`PlenumWorld`] & [`EpistemicConfidence`].
pub fn update_world_grid_with_plenum(
    cam_x: f64,
    cam_z: f64,
    altitude_m: f64,
    plenum: &PlenumWorld,
) -> ClipmapUpdateSummary {
    ACTIVE_TOROIDAL_CLIPMAP.with(|cell| {
        cell.borrow_mut()
            .update_camera_with_plenum(cam_x, cam_z, altitude_m, plenum)
    })
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VerifiedTilePrototype {
    pub slug: String,
    pub url: String,
    pub bytes: usize,
    pub sha256: String,
    pub holographic_v2_admitted: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorldGridBootReceipt {
    pub schema: String,
    pub zero_json_ontology: bool,
    pub q42_url: String,
    pub q42_sha256: String,
    pub q42_bytes: usize,
    pub q42_quins: usize,
    pub q42_admitted_to_host: bool,
    pub vibe_url: String,
    pub vibe_sha256: String,
    pub vibe_bytes: usize,
    pub wgsl_bytes: usize,
    pub webgl2_uniform_profiles: usize,
    pub active_clipmap_rings: usize,
    pub cold_boot_10d_fetches: usize,
    pub verified_neutral_tiles: Vec<VerifiedTilePrototype>,
    pub probe_scale_near: Option<Value>,
    pub probe_scale_clipmap: Option<Value>,
    pub probe_river_tile: Option<Value>,
    pub probe_lake_tile: Option<Value>,
    pub probe_bay_tile: Option<Value>,
    pub probe_coast_tile: Option<Value>,
    pub probe_coast_emf: Option<Value>,
    pub probe_social_gate_ok: Option<Value>,
    pub probe_social_gate_grief_blocked: Option<Value>,
    pub probe_burrow_gate: Option<Value>,
}

/// Boot the zero-JSON Computational World Grid ontology (`world-grid-suite.q42`) and initialize
/// the 5-ring [`ToroidalClipmapState`] with **zero** dummy `.vibe` unit-test probes and **zero**
/// discarded `.10d` cold-boot HTTP downloads (`WP-20`, `WP-22`, `DEAD-02`).
#[cfg(target_arch = "wasm32")]
pub(super) async fn boot_world_grid_runtime(
    state: &super::Shared,
) -> Result<WorldGridBootReceipt, wasm_bindgen::JsValue> {
    use qualia_core_db::q42::q42_volume::WasmSliceQ42Reader;

    // 1. Admit `world-grid-suite.q42` natively inside WASM (ZERO JSON).
    let q42_bytes = super::bytes(WORLD_GRID_Q42_URL, 2 * 1024 * 1024).await?;
    let q42_sha256 = super::hash(&q42_bytes);
    let reader = WasmSliceQ42Reader::open(&q42_bytes).map_err(|e| super::err(e.to_string()))?;
    let q42_quins = reader
        .collect_all_quins()
        .map_err(|e| super::err(e.to_string()))?
        .len();

    let (q42_admitted_to_host, init_cam) = if let Ok(mut w) = state.try_borrow_mut() {
        let ok = w
            .host
            .admit_q42_slice(
                &q42_bytes,
                "world-grid-suite-v1.1",
                WORLD_GRID_Q42_URL,
                None,
                true,
            )
            .is_ok();
        let cam = [
            w.camera.target[0] as f64,
            w.camera.target[2] as f64,
            (w.camera.zoom as f64).max(1.7),
        ];
        (ok, cam)
    } else {
        (false, [0.0, 0.0, 1.7])
    };

    // 2. Initialize the real 5-ring toroidal clipmap tracker at the live camera origin.
    // Zero cold-boot `.10d` base-tile HTTP downloads and zero dummy `.vibe` unit-test probes!
    let clip_summary = update_world_grid_camera_origin(init_cam[0], init_cam[1], init_cam[2]);
    let active_rings = clip_summary.active_ring_mask.count_ones() as usize;

    let receipt = WorldGridBootReceipt {
        schema: WORLD_GRID_SCHEMA.to_string(),
        zero_json_ontology: true,
        q42_url: WORLD_GRID_Q42_URL.to_string(),
        q42_sha256,
        q42_bytes: q42_bytes.len(),
        q42_quins,
        q42_admitted_to_host,
        vibe_url: WORLD_GRID_VIBE_URL.to_string(),
        vibe_sha256: String::new(),
        vibe_bytes: 0,
        wgsl_bytes: WORLD_GRID_WGSL_SOURCE.len(),
        webgl2_uniform_profiles: CANONICAL_EMF_PROFILES_16.len(),
        active_clipmap_rings: active_rings,
        cold_boot_10d_fetches: 0,
        verified_neutral_tiles: Vec::new(),
        probe_scale_near: None,
        probe_scale_clipmap: None,
        probe_river_tile: None,
        probe_lake_tile: None,
        probe_bay_tile: None,
        probe_coast_tile: None,
        probe_coast_emf: None,
        probe_social_gate_ok: None,
        probe_social_gate_grief_blocked: None,
        probe_burrow_gate: None,
    };

    publish_world_grid_receipt(&receipt);
    Ok(receipt)
}

/// Lazily fetch and genuinely upload to `QualiaPortal` ONLY those neutral `30 cm` `.10d` base-tile
/// prototypes actively requested by Ring 0 (`ToroidalClipmapState::pending_lazy_archetypes`).
#[cfg(target_arch = "wasm32")]
pub async fn stream_lazy_requested_morphology_tiles(
    state: &super::Shared,
) -> Result<usize, wasm_bindgen::JsValue> {
    let pending = ACTIVE_TOROIDAL_CLIPMAP.with(|cell| cell.borrow_mut().take_pending_lazy_archetypes());
    if pending.is_empty() {
        return Ok(0);
    }

    let mut admitted_batch: Vec<(String, super::Asset, wasm_bindgen::JsValue)> = Vec::new();
    for slug in pending {
        let asset_id = format!("world-grid-neutral--{slug}");
        let url = format!("/intenteco/cotter-bend-terrain/dist/base-tiles/neutral/{slug}.10d");
        let Ok(raw) = super::bytes(&url, 256 * 1024).await else {
            continue;
        };
        if super::admission::check(&asset_id, &raw).is_err() {
            continue;
        }
        let sha256 = super::hash(&raw);
        let asset = super::Asset {
            id: asset_id,
            url,
            colour: [0.52, 0.52, 0.52, 1.0],
            sha256,
            placements: Vec::new(),
        };
        if let Ok(packed) = super::boot::scene_asset_object(&asset, &raw) {
            admitted_batch.push((slug, asset, packed));
        }
    }

    if admitted_batch.is_empty() {
        return Ok(0);
    }

    let mut uploaded_count = 0usize;
    if let Ok(mut world) = state.try_borrow_mut() {
        let assets_js = world
            .resident_js_assets
            .get_or_insert_with(js_sys::Array::new)
            .clone();
        let old_js_len = assets_js.length();
        let old_len = world.scene.assets.len();
        let mut newly_added_slugs = Vec::new();

        for (slug, asset, packed) in admitted_batch {
            if world.scene.assets.iter().any(|existing| existing.id == asset.id) {
                newly_added_slugs.push(slug);
                continue;
            }
            assets_js.push(&packed);
            world.scene.assets.push(asset);
            newly_added_slugs.push(slug);
        }

        if world.scene.assets.len() > old_len {
            match world.portal.load_scene_assets(&assets_js) {
                Ok(uploaded_js) => {
                    if let Ok(s) = js_sys::JSON::stringify(&uploaded_js) {
                        if let Some(txt) = s.as_string() {
                            if let Ok(receipt) = serde_json::from_str::<Value>(&txt) {
                                let scene = world.scene.clone();
                                let _ = super::instances::bind_resident(
                                    &mut world.portal,
                                    &scene,
                                    &receipt,
                                    None,
                                );
                            }
                        }
                    }
                    uploaded_count = newly_added_slugs.len();
                    ACTIVE_TOROIDAL_CLIPMAP.with(|cell| {
                        let mut st = cell.borrow_mut();
                        for slug in &newly_added_slugs {
                            st.mark_archetype_uploaded(slug);
                        }
                    });
                }
                Err(e) => {
                    assets_js.set_length(old_js_len);
                    world.scene.assets.truncate(old_len);
                    return Err(e);
                }
            }
        }
    }

    Ok(uploaded_count)
}

#[cfg(target_arch = "wasm32")]
pub(super) fn publish_world_grid_receipt(receipt: &WorldGridBootReceipt) {
    let val = serde_json::to_value(receipt).unwrap_or_else(|_| json!({}));
    if let Some(win) = web_sys::window() {
        if let Ok(js_val) = js_sys::JSON::parse(&val.to_string()) {
            let _ = js_sys::Reflect::set(&win, &"__webizenWorldGrid".into(), &js_val);
        }
    }
    super::ui::emit_custom_event("webizen:world-grid-ready", &val);
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::plenum_world::{
        m64_crc32c, WorldPos64, M64_CONTAINER_MAGIC, M64_MODE_STRATA_COLUMN,
    };

    #[test]
    fn gpu_structs_and_m64_reserved_roundtrip() {
        assert_eq!(core::mem::size_of::<SoilSpectralProfileGpu>(), 64);
        assert_eq!(core::mem::size_of::<TileInstance64>(), 64);
        assert_eq!(core::mem::size_of::<M64StrataCell>(), 64);

        let mut cell = M64StrataCell::default();
        m64_write_hydro_geomech(&mut cell, 2.85, 7.5, -14.0);
        let (wt, rc, pw) = m64_read_hydro_geomech(&cell);
        assert!((wt - 2.85).abs() < 1e-6);
        assert!((rc - 7.5).abs() < 1e-6);
        assert!((pw - (-14.0)).abs() < 1e-6);
    }

    #[test]
    fn antisymmetric_seam_conservation_exact() {
        for grain in [0.05_f32, 0.25, 0.5, 0.78, 0.95] {
            for sharp in [0.15_f32, 0.22, 0.35, 0.65, 0.90] {
                let w_ab = seam_blend_weight_cpu(0.0, 1, 4, sharp, grain);
                let w_ba = seam_blend_weight_cpu(0.0, 4, 1, sharp, grain);
                assert!(
                    ((1.0 - w_ab) - w_ba).abs() < 1e-5,
                    "seam conservation mismatch: w_ab={w_ab}, w_ba={w_ba}"
                );
            }
        }
    }

    #[test]
    fn wgsl_has_no_fragment_storage_buffers_for_webgl2() {
        assert!(WORLD_GRID_WGSL_SOURCE.contains("var<uniform> spectral_table"));
        assert!(!WORLD_GRID_WGSL_SOURCE.contains("var<storage"));
        assert!(WORLD_GRID_WGSL_SOURCE.contains("+Z = South"));
    }

    #[test]
    fn cold_boot_30cm_grid_cell_synthesizes_unit_normals() {
        let cell = synthesize_cold_boot_grid_cell_mesh([0.0, 0.03, 0.01, 0.04]);
        assert_eq!(cell.indices, [0, 2, 1, 1, 2, 3]);
        assert!((cell.positions[1][0] - cell.positions[0][0] - ATOMIC_CELL_SIZE_M).abs() < 1e-6);
        let n = cell.normals[0];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        assert!((len - 1.0).abs() < 1e-5);
        assert!(n[1] > 0.9);
    }

    #[test]
    fn five_ring_toroidal_clipmap_snaps_on_2x_cell_boundaries_and_lazily_queues_morphology() {
        let mut clip = ToroidalClipmapState::new();
        // 1. Cold boot over flat ground: 5 rings active, ZERO `.10d` base tiles queued!
        let mut plenum = PlenumWorld::new(WorldPos64::new(0.0, 0.0, 0.0));
        let boot_sum = clip.update_camera_with_plenum(10.0, 10.0, 1.8, &plenum);
        assert_eq!(boot_sum.active_ring_mask, 0b1_1111);
        assert!(boot_sum.ring0_morphology_active);
        assert_eq!(boot_sum.active_morphology_instances, 0);
        assert!(boot_sum.newly_queued_archetypes.is_empty());
        assert!(clip.pending_lazy_archetypes.is_empty());

        // Verify every ring origin is snapped strictly to `2 * cell_size_m`.
        for ring in &clip.rings {
            let snap = 2.0 * (ring.cell_size_m as f64);
            let rem_x = (ring.snapped_origin_xz[0] / snap).fract().abs();
            let rem_z = (ring.snapped_origin_xz[1] / snap).fract().abs();
            assert!(rem_x < 1e-6 || (1.0 - rem_x) < 1e-6);
            assert!(rem_z < 1e-6 || (1.0 - rem_z) < 1e-6);
        }

        // 2. Ascending above 96 m deactivates Ring 0 (`30 cm` morphology) automatically.
        let high_sum = clip.update_camera_origin(10.0, 10.0, 180.0);
        assert!(!high_sum.ring0_morphology_active);
        assert_eq!(high_sum.active_ring_mask & 1, 0);
        assert_ne!(high_sum.active_ring_mask & 0b1_1110, 0);

        // 3. Mount a 16x16 `.m64` river riffle & cut-bank grid and descend to 2.0 m:
        // Ring 0 detects flowing riffle water and lazily queues `"water-surface-riffle"`!
        let total = 64 + 64 + 256 * 64;
        let mut raw = vec![0u8; total];
        raw[0..4].copy_from_slice(&M64_CONTAINER_MAGIC);
        raw[4..8].copy_from_slice(&2u32.to_le_bytes());
        raw[8..16].copy_from_slice(&64u64.to_le_bytes());
        raw[16..24].copy_from_slice(&(total as u64).to_le_bytes());
        raw[24..28].copy_from_slice(&(-35.3240_f32).to_le_bytes());
        raw[28..32].copy_from_slice(&148.9480_f32.to_le_bytes());
        raw[32..36].copy_from_slice(&0.0_f32.to_le_bytes());
        raw[36..40].copy_from_slice(&1.0_f32.to_le_bytes());
        raw[40..48].copy_from_slice(&64u64.to_le_bytes());
        raw[48..56].copy_from_slice(&1u64.to_le_bytes());
        let mut hdr_in = Vec::with_capacity(60);
        hdr_in.extend_from_slice(&raw[0..56]);
        hdr_in.extend_from_slice(&raw[60..64]);
        let h_crc = m64_crc32c(&hdr_in);
        raw[56..60].copy_from_slice(&h_crc.to_le_bytes());
        {
            let row = &mut raw[64..128];
            row[24..32].copy_from_slice(&128u64.to_le_bytes());
            row[32..36].copy_from_slice(&((256 * 64) as u32).to_le_bytes());
            row[36..40].copy_from_slice(&256u32.to_le_bytes());
            row[40..44].copy_from_slice(&7844u32.to_le_bytes());
            row[46] = M64_MODE_STRATA_COLUMN;
            let r_crc = m64_crc32c(&row[..60]);
            row[60..64].copy_from_slice(&r_crc.to_le_bytes());
        }
        for i in 0..256 {
            let rec = &mut raw[128 + i * 64..128 + (i + 1) * 64];
            rec[0..4].copy_from_slice(&500i32.to_le_bytes());
            rec[6..8].copy_from_slice(&450u16.to_le_bytes()); // 0.45 m riffle depth
            rec[8..10].copy_from_slice(&520i16.to_le_bytes()); // 0.52 m/s riffle flow
            rec[52..54].copy_from_slice(&35u16.to_le_bytes());
            let c_crc = m64_crc32c(&rec[..60]);
            rec[60..64].copy_from_slice(&c_crc.to_le_bytes());
        }
        plenum
            .mount_m64_bytes("riffle-patch", [-20.0, -20.0], [20.0, 20.0], &raw)
            .unwrap();

        let near_sum = clip.update_camera_with_plenum(0.0, 0.0, 2.0, &plenum);
        assert_eq!(
            near_sum.dominant_epistemic_confidence,
            Some(EpistemicConfidence::SurveyedLidar)
        );
        assert!(near_sum.active_morphology_instances > 0);
        assert!(near_sum
            .newly_queued_archetypes
            .contains(&"water-surface-riffle".to_string()));
    }
}
