// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! 64-byte GPU uniform/instance layouts, cold-boot 30 cm grid synthesis, and `M64StrataCell` helpers.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::domains::geospatial::terrain::M64StrataCell;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const WORLD_GRID_SCHEMA: &str = "webizen.world-grid-runtime/v1.1";
pub const WORLD_GRID_Q42_URL: &str = "/data/ewm/ontologies/world-grid-suite.q42";
pub const WORLD_GRID_VIBE_URL: &str = "/data/ewm/ontologies/environment-resolver.vibe";
pub const WORLD_GRID_WGSL_SOURCE: &str = include_str!("../../shaders/etalon_tile_emf_v1_1.wgsl");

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
    1.0 - smooth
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
