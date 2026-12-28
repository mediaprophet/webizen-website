// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! PROSPECT-D + SGGX velvet canopy optical metadata (`SHD-11`) and deterministic
//! slope/moisture/elevation-driven biome groundcover scatter rules.

use biosphere_authoring_forge::{LeafSpectralPigments, eval_prospect_leaf_emf_bands};
use serde::{Deserialize, Serialize};

/// Material flag bit matching `etalon-render/src/shaders/mesh.wgsl:1333`
/// (`(material.coverage.x == 1u) || ((material.flags.z & 5u) != 0u)`).
pub const FOLIAGE_COVERAGE_MASK_MODE: u32 = 1;
pub const FOLIAGE_PROSPECT_D_FLAG_BIT: u32 = 1 << 0;
pub const FOLIAGE_SGGX_VELVET_FLAG_BIT: u32 = 1 << 2;
pub const FOLIAGE_FLAGS_Z_MASK: u32 = FOLIAGE_PROSPECT_D_FLAG_BIT | FOLIAGE_SGGX_VELVET_FLAG_BIT;

/// Botanical preset feeding `biosphere-authoring-forge::eval_prospect_leaf_emf_bands`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FoliagePresetKind {
    EucalyptCanopy,
    RiparianCasuarina,
    TussockGrass,
    TreeFernFrond,
    SubalpineSnowGum,
    RainforestBroadleaf,
    WoodyBarkOpaque,
}

/// Complete `SHD-11` optical metadata emitted for foliage and groundcover instances.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FoliageOpticalMetadata {
    pub is_foliage: bool,
    pub coverage_mode: u32,
    pub flags_z_mask: u32,
    pub wind_sway_enabled: bool,
    pub wind_strength: f32,
    pub translucency_enabled: bool,
    pub translucency_gain: f32,
    pub alpha_cutoff: f32,
    pub prospect_d_refl_6band: [f32; 6],
    pub prospect_d_trans_6band: [f32; 6],
    pub red_edge_nm: f32,
    pub sggx_sigma_roughness: [f32; 3],
}

/// Build PROSPECT-D + SGGX velvet canopy optical flags for a botanical asset preset.
pub fn build_foliage_optical_metadata(
    preset: FoliagePresetKind,
    drought_stress_01: f32,
) -> FoliageOpticalMetadata {
    if matches!(preset, FoliagePresetKind::WoodyBarkOpaque) {
        return FoliageOpticalMetadata {
            is_foliage: false,
            coverage_mode: 0,
            flags_z_mask: 0,
            wind_sway_enabled: false,
            wind_strength: 0.0,
            translucency_enabled: false,
            translucency_gain: 0.0,
            alpha_cutoff: 0.0,
            prospect_d_refl_6band: [0.0; 6],
            prospect_d_trans_6band: [0.0; 6],
            red_edge_nm: 0.0,
            sggx_sigma_roughness: [0.85, 0.85, 0.85],
        };
    }

    let (chl, car, ant, ewt, dm, n_meso, wind, sggx) = match preset {
        FoliagePresetKind::EucalyptCanopy => (46.0, 9.5, 1.2, 0.015, 0.012, 1.9, 0.42, [0.58, 0.66, 0.34]),
        FoliagePresetKind::RiparianCasuarina => (38.0, 8.0, 0.8, 0.012, 0.014, 1.7, 0.56, [0.62, 0.70, 0.38]),
        FoliagePresetKind::TussockGrass => (32.0, 12.0, 1.5, 0.009, 0.008, 1.4, 0.88, [0.46, 0.55, 0.28]),
        FoliagePresetKind::TreeFernFrond => (54.0, 8.2, 0.4, 0.018, 0.006, 1.3, 0.48, [0.42, 0.50, 0.26]),
        FoliagePresetKind::SubalpineSnowGum => (40.0, 10.5, 3.2, 0.016, 0.015, 2.2, 0.35, [0.60, 0.68, 0.36]),
        FoliagePresetKind::RainforestBroadleaf => (62.0, 9.0, 0.6, 0.022, 0.007, 1.5, 0.28, [0.38, 0.44, 0.24]),
        FoliagePresetKind::WoodyBarkOpaque => unreachable!(),
    };
    let mut pigments = LeafSpectralPigments {
        chl_ug_cm2: chl,
        car_ug_cm2: car,
        ant_ug_cm2: ant,
        water_ewt_cm: ewt,
        dry_matter_g_cm2: dm,
        structure_n: n_meso,
        red_edge_nm: 705.0,
        refl_bands: [0.0; 4],
        senescence_rate: 0.0,
    };
    let mut refl = [0.0f32; 6];
    let mut trans = [0.0f32; 6];
    eval_prospect_leaf_emf_bands(
        &mut pigments,
        drought_stress_01.clamp(0.0, 1.0),
        0.0,
        &mut refl,
        &mut trans,
    );
    let trans_gain = ((trans[1] + trans[2] + trans[3]) / 3.0 * 2.2).clamp(0.18, 0.92);

    FoliageOpticalMetadata {
        is_foliage: true,
        coverage_mode: FOLIAGE_COVERAGE_MASK_MODE,
        flags_z_mask: FOLIAGE_FLAGS_Z_MASK,
        wind_sway_enabled: true,
        wind_strength: wind,
        translucency_enabled: true,
        translucency_gain: trans_gain,
        alpha_cutoff: 0.42,
        prospect_d_refl_6band: refl,
        prospect_d_trans_6band: trans,
        red_edge_nm: pigments.red_edge_nm,
        sggx_sigma_roughness: sggx,
    }
}

/// Slope, elevation, moisture, and depth placement rule for deterministic biome scatter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BiomeGroundcoverRule {
    pub species_id: &'static str,
    pub foliage_preset: FoliagePresetKind,
    pub min_normal_y: f32,
    pub min_elevation_m: f32,
    pub max_elevation_m: f32,
    pub min_moisture: f32,
    pub max_moisture: f32,
    pub max_water_depth_m: f32,
    pub density_01: f32,
    pub min_scale: f32,
    pub max_scale: f32,
}

/// Placed groundcover / understorey instance with full `SHD-11` botanical metadata.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BiomeScatterInstance {
    pub rule_index: usize,
    pub position_xyz: [f32; 3],
    pub yaw_rad: f32,
    pub scale: f32,
    pub slope_cos_y: f32,
    pub moisture_01: f32,
    pub is_foliage: bool,
    pub optical: FoliageOpticalMetadata,
}

/// Default SE Australian groundcover and understorey scatter rule table.
pub fn default_groundcover_rules() -> Vec<BiomeGroundcoverRule> {
    vec![
        BiomeGroundcoverRule {
            species_id: "themeda-triandra-tussock",
            foliage_preset: FoliagePresetKind::TussockGrass,
            min_normal_y: 0.80,
            min_elevation_m: -5.0,
            max_elevation_m: 1150.0,
            min_moisture: 0.18,
            max_moisture: 0.85,
            max_water_depth_m: 0.02,
            density_01: 0.65,
            min_scale: 0.72,
            max_scale: 1.35,
        },
        BiomeGroundcoverRule {
            species_id: "casuarina-cunninghamiana-understorey",
            foliage_preset: FoliagePresetKind::RiparianCasuarina,
            min_normal_y: 0.82,
            min_elevation_m: -2.0,
            max_elevation_m: 900.0,
            min_moisture: 0.58,
            max_moisture: 1.0,
            max_water_depth_m: 0.18,
            density_01: 0.38,
            min_scale: 0.80,
            max_scale: 1.50,
        },
        BiomeGroundcoverRule {
            species_id: "dicksonia-antarctica-fern",
            foliage_preset: FoliagePresetKind::TreeFernFrond,
            min_normal_y: 0.76,
            min_elevation_m: 5.0,
            max_elevation_m: 1200.0,
            min_moisture: 0.62,
            max_moisture: 1.0,
            max_water_depth_m: 0.04,
            density_01: 0.32,
            min_scale: 0.75,
            max_scale: 1.25,
        },
        BiomeGroundcoverRule {
            species_id: "eucalyptus-pauciflora-shrub",
            foliage_preset: FoliagePresetKind::SubalpineSnowGum,
            min_normal_y: 0.78,
            min_elevation_m: 950.0,
            max_elevation_m: 2050.0,
            min_moisture: 0.28,
            max_moisture: 0.90,
            max_water_depth_m: 0.01,
            density_01: 0.34,
            min_scale: 0.82,
            max_scale: 1.42,
        },
    ]
}

#[inline]
fn splitmix64_next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[inline]
fn rand01(state: &mut u64) -> f32 {
    (splitmix64_next(state) >> 40) as f32 / ((1u32 << 24) as f32)
}

/// Deterministically scatter botanical groundcover and understorey instances across a DEM patch.
#[allow(clippy::too_many_arguments)]
pub fn scatter_biome_instances(
    elevations_m: &[f32],
    normals: &[[f32; 3]],
    moistures_01: &[f32],
    water_depths_m: &[f32],
    width: usize,
    height: usize,
    min_xz: [f64; 2],
    cell_size_m: f64,
    seed: u64,
    rules: &[BiomeGroundcoverRule],
    max_instances: usize,
) -> Vec<BiomeScatterInstance> {
    let total = match width.checked_mul(height) {
        Some(t) => t,
        None => return Vec::new(),
    };
    if elevations_m.len() != total
        || normals.len() != total
        || moistures_01.len() != total
        || water_depths_m.len() != total
        || rules.is_empty()
        || max_instances == 0
    {
        return Vec::new();
    }

    let optical_cache: Vec<FoliageOpticalMetadata> = rules
        .iter()
        .map(|r| build_foliage_optical_metadata(r.foliage_preset, 0.12))
        .collect();

    let mut out = Vec::new();
    for iz in 0..height {
        for ix in 0..width {
            if out.len() >= max_instances {
                return out;
            }
            let idx = iz * width + ix;
            let elev = elevations_m[idx];
            let ny = normals[idx][1];
            let moist = moistures_01[idx];
            let depth = water_depths_m[idx];
            if !elev.is_finite() || !ny.is_finite() || !moist.is_finite() || !depth.is_finite() {
                continue;
            }

            let mut rng = seed
                ^ ((ix as u64).wrapping_mul(0x517C_C1B7_2722_0A95))
                ^ ((iz as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
            for (r_idx, rule) in rules.iter().enumerate() {
                if ny < rule.min_normal_y
                    || elev < rule.min_elevation_m
                    || elev > rule.max_elevation_m
                    || moist < rule.min_moisture
                    || moist > rule.max_moisture
                    || depth > rule.max_water_depth_m
                {
                    continue;
                }
                let roll = rand01(&mut rng);
                if roll > rule.density_01.clamp(0.0, 1.0) {
                    continue;
                }
                let jx = (rand01(&mut rng) - 0.5) * cell_size_m as f32 * 0.78;
                let jz = (rand01(&mut rng) - 0.5) * cell_size_m as f32 * 0.78;
                let yaw = rand01(&mut rng) * core::f32::consts::TAU;
                let s_t = rand01(&mut rng);
                let scale = rule.min_scale + (rule.max_scale - rule.min_scale) * s_t;
                let wx = (min_xz[0] + ix as f64 * cell_size_m) as f32 + jx;
                let wz = (min_xz[1] + iz as f64 * cell_size_m) as f32 + jz;
                let optical = optical_cache[r_idx];
                out.push(BiomeScatterInstance {
                    rule_index: r_idx,
                    position_xyz: [wx, elev, wz],
                    yaw_rad: yaw,
                    scale,
                    slope_cos_y: ny,
                    moisture_01: moist,
                    is_foliage: optical.is_foliage,
                    optical,
                });
                break; // One dominant groundcover placement per cell.
            }
        }
    }
    out
}
