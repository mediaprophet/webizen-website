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

/// Boot the zero-JSON 30 cm Computational World Grid + Neutral `.10d` Base-Tile Library +
/// `.emf` Spectral Surface Resolver directly from `.q42`, `.vibe`, and `.10d` assets!
#[cfg(target_arch = "wasm32")]
pub(super) async fn boot_world_grid_runtime(
    state: &super::Shared,
) -> Result<WorldGridBootReceipt, wasm_bindgen::JsValue> {
    use qualia_core_db::q42::q42_volume::WasmSliceQ42Reader;

    // 1. Fetch & decode `world-grid-suite.q42` natively inside WASM (ZERO JSON).
    let q42_bytes = super::bytes(WORLD_GRID_Q42_URL, 2 * 1024 * 1024).await?;
    let q42_sha256 = super::hash(&q42_bytes);
    let reader = WasmSliceQ42Reader::open(&q42_bytes).map_err(|e| super::err(e.to_string()))?;
    let q42_quins = reader
        .collect_all_quins()
        .map_err(|e| super::err(e.to_string()))?
        .len();
    let q42_admitted_to_host = if let Ok(mut w) = state.try_borrow_mut() {
        w.host
            .admit_q42_slice(&q42_bytes, "world-grid-suite-v1.1", WORLD_GRID_Q42_URL, None, true)
            .is_ok()
    } else {
        false
    };

    // 2. Fetch `environment-resolver.vibe` and execute live probes inside `PoetSnapshot`.
    let vibe_bytes = super::bytes(WORLD_GRID_VIBE_URL, 256 * 1024).await?;
    let vibe_sha256 = super::hash(&vibe_bytes);
    let vibe_src = String::from_utf8(vibe_bytes).map_err(super::err)?;

    let (
        probe_scale_near,
        probe_scale_clipmap,
        probe_river_tile,
        probe_lake_tile,
        probe_bay_tile,
        probe_coast_tile,
        probe_coast_emf,
        probe_social_gate_ok,
        probe_social_gate_grief_blocked,
        probe_burrow_gate,
    ) = if let Ok(mut w) = state.try_borrow_mut() {
        let p_near = crate::policy::evaluate(&mut w.host, &vibe_src, "resolve_scale_level", &[json!(12.0)]).ok();
        let p_clip = crate::policy::evaluate(&mut w.host, &vibe_src, "resolve_scale_level", &[json!(140.0)]).ok();
        let p_river = crate::policy::evaluate(
            &mut w.host,
            &vibe_src,
            "resolve_neutral_tile_archetype",
            &[json!(4.5), json!(0.0), json!(0.45), json!("river"), json!(false), json!(false), json!(0.0), json!(false)],
        ).ok();
        let p_lake = crate::policy::evaluate(
            &mut w.host,
            &vibe_src,
            "resolve_neutral_tile_archetype",
            &[json!(5.0), json!(0.0), json!(0.08), json!("lake"), json!(false), json!(false), json!(0.0), json!(false)],
        ).ok();
        let p_bay = crate::policy::evaluate(
            &mut w.host,
            &vibe_src,
            "resolve_neutral_tile_archetype",
            &[json!(1.5), json!(0.0), json!(0.05), json!("bay"), json!(false), json!(false), json!(0.0), json!(false)],
        ).ok();
        let p_coast = crate::policy::evaluate(
            &mut w.host,
            &vibe_src,
            "resolve_neutral_tile_archetype",
            &[json!(6.0), json!(0.0), json!(0.05), json!("coastline"), json!(false), json!(false), json!(0.0), json!(false)],
        ).ok();
        let p_coast_emf = crate::policy::evaluate(
            &mut w.host,
            &vibe_src,
            "resolve_emf_surface",
            &[json!("OrderArenosol"), json!("coastline"), json!(0.0), json!(0.0), json!(0.55), json!(0.10), json!(false)],
        ).ok();
        let p_soc_ok = crate::policy::evaluate(
            &mut w.host,
            &vibe_src,
            "validate_social_patch_gate",
            &[json!(64.0), json!(32.0), json!(true), json!(true), json!(true)],
        ).ok();
        let p_soc_block = crate::policy::evaluate(
            &mut w.host,
            &vibe_src,
            "validate_social_patch_gate",
            &[json!(64.0), json!(130.0), json!(true), json!(true), json!(true)],
        ).ok();
        let p_burrow = crate::policy::evaluate(
            &mut w.host,
            &vibe_src,
            "validate_burrow_flood_gate",
            &[json!(460.4), json!(457.5), json!(14.0)],
        ).ok();
        (p_near, p_clip, p_river, p_lake, p_bay, p_coast, p_coast_emf, p_soc_ok, p_soc_block, p_burrow)
    } else {
        (None, None, None, None, None, None, None, None, None, None)
    };

    // 3. Verify representative neutral grey 30 cm `.10d` prototypes (land, river, lake, bay, coastline, biogenic).
    let sample_slugs = [
        "flat-level",
        "river-cut-bank",
        "water-surface-riffle",
        "lake-littoral-shelf",
        "bay-mudflat",
        "coastal-beach-swash",
        "coastal-sea-cliff",
        "biogenic-aperture",
    ];
    let mut verified_neutral_tiles = Vec::with_capacity(sample_slugs.len());
    if super::instances::historical_epoch_year().is_none() {
        for slug in sample_slugs {
            let url = format!("/intenteco/cotter-bend-terrain/dist/base-tiles/neutral/{slug}.10d");
            if let Ok(raw) = super::bytes(&url, 256 * 1024).await {
                let sha256 = super::hash(&raw);
                let admitted = super::admission::check(slug, &raw).is_ok();
                verified_neutral_tiles.push(VerifiedTilePrototype {
                    slug: slug.to_string(),
                    url,
                    bytes: raw.len(),
                    sha256,
                    holographic_v2_admitted: admitted,
                });
            }
        }
    }

    let receipt = WorldGridBootReceipt {
        schema: WORLD_GRID_SCHEMA.to_string(),
        zero_json_ontology: true,
        q42_url: WORLD_GRID_Q42_URL.to_string(),
        q42_sha256,
        q42_bytes: q42_bytes.len(),
        q42_quins,
        q42_admitted_to_host,
        vibe_url: WORLD_GRID_VIBE_URL.to_string(),
        vibe_sha256,
        vibe_bytes: vibe_src.len(),
        wgsl_bytes: WORLD_GRID_WGSL_SOURCE.len(),
        webgl2_uniform_profiles: CANONICAL_EMF_PROFILES_16.len(),
        verified_neutral_tiles,
        probe_scale_near,
        probe_scale_clipmap,
        probe_river_tile,
        probe_lake_tile,
        probe_bay_tile,
        probe_coast_tile,
        probe_coast_emf,
        probe_social_gate_ok,
        probe_social_gate_grief_blocked,
        probe_burrow_gate,
    };

    publish_world_grid_receipt(&receipt);
    Ok(receipt)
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
                // On the shared seam (edge_dist_uv = 0.0), tile A's weight toward B
                // plus tile B's weight toward A equals 1.0 exactly!
                assert!(((1.0 - w_ab) - w_ba).abs() < 1e-5, "seam conservation mismatch: w_ab={w_ab}, w_ba={w_ba}");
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
}
