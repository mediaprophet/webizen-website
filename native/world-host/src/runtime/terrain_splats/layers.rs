// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! 8-layer terrain splat weight synthesis matching `etalon-render/src/shaders/terrain.wgsl`
//! (`s03` RGBA layer 0 + `s47` RGBA layer 1) and KTX2 SVT detail pyramid descriptors.

use serde::{Deserialize, Serialize};

pub const MAX_TERRAIN_SPLAT_LAYERS: usize = 8;

/// Layer indices bound to `@group(2) @binding(4) terrain_splat_array` in `terrain.wgsl`.
#[repr(usize)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerrainLayerSlot {
    AlluvialSilt = 0,
    RiverCobbleGravel = 1,
    TemperateGrass = 2,
    SclerophyllLitter = 3,
    MontaneMossHumus = 4,
    SubalpineHeath = 5,
    GraniteCliffTriplanar = 6,
    AlpineScreeTalus = 7,
}

/// GPU-ready layer descriptor mirroring `TerrainLayerParams` in `terrain.wgsl`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TerrainLayerDesc {
    pub slot: usize,
    pub id: &'static str,
    /// `[uv_scale, height_contrast, height_bias, triplanar_strength]`.
    pub scale_and_height: [f32; 4],
    /// `[tint_r, tint_g, tint_b, roughness_scale]`.
    pub tint_and_roughness: [f32; 4],
}

/// One level of a KTX2 UASTC Sparse Virtual Texture (SVT) terrain detail pyramid.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TerrainSvtMipLevel {
    pub mip: u32,
    pub texel_size_m: f32,
    pub page_world_span_m: f32,
    pub min_distance_m: f32,
    pub max_distance_m: f32,
}

/// KTX2 SVT terrain detail pyramid descriptor guaranteeing `<= 0.5 m/texel` near-camera crispness.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TerrainSvtPyramidDesc {
    pub page_size_px: u32,
    pub page_border_px: u32,
    pub basis_uastc_ktx2: bool,
    pub max_near_texel_size_m: f32,
    pub levels: Vec<TerrainSvtMipLevel>,
}

impl TerrainSvtPyramidDesc {
    /// Return the selected SVT mip level for a camera-to-surface distance in metres.
    pub fn level_for_distance(&self, distance_m: f32) -> Option<TerrainSvtMipLevel> {
        let d = if distance_m.is_finite() { distance_m.max(0.0) } else { 0.0 };
        self.levels
            .iter()
            .copied()
            .find(|lvl| d >= lvl.min_distance_m && d < lvl.max_distance_m)
            .or_else(|| self.levels.last().copied())
    }

    /// Texel density in metres/texel at the given viewing distance.
    pub fn texel_size_at_distance_m(&self, distance_m: f32) -> f32 {
        self.level_for_distance(distance_m)
            .map(|l| l.texel_size_m)
            .unwrap_or(self.max_near_texel_size_m)
    }
}

/// Canonical KTX2 SVT pyramid (`0.125 m/texel` mip 0 -> `0.25` -> `0.50` -> macro mips).
pub fn default_terrain_svt_pyramid() -> TerrainSvtPyramidDesc {
    let page_px = 128u32;
    let sizes = [0.125f32, 0.25, 0.50, 1.0, 2.0, 4.0];
    let dist_edges = [0.0f32, 48.0, 140.0, 320.0, 750.0, 1800.0, 8000.0];
    let mut levels = Vec::with_capacity(sizes.len());
    for (i, &tex_m) in sizes.iter().enumerate() {
        levels.push(TerrainSvtMipLevel {
            mip: i as u32,
            texel_size_m: tex_m,
            page_world_span_m: tex_m * page_px as f32,
            min_distance_m: dist_edges[i],
            max_distance_m: dist_edges[i + 1],
        });
    }
    TerrainSvtPyramidDesc {
        page_size_px: page_px,
        page_border_px: 4,
        basis_uastc_ktx2: true,
        max_near_texel_size_m: sizes[0],
        levels,
    }
}

/// Canonical 8 SE Australian / continental terrain material layers bound to `terrain.wgsl`.
pub fn default_terrain_layer_descs() -> [TerrainLayerDesc; MAX_TERRAIN_SPLAT_LAYERS] {
    [
        TerrainLayerDesc {
            slot: 0,
            id: "alluvial-silt",
            scale_and_height: [0.50, 0.95, -0.04, 0.0],
            tint_and_roughness: [0.46, 0.42, 0.34, 0.86],
        },
        TerrainLayerDesc {
            slot: 1,
            id: "river-cobble-gravel",
            scale_and_height: [0.75, 1.30, 0.06, 0.25],
            tint_and_roughness: [0.56, 0.54, 0.50, 0.88],
        },
        TerrainLayerDesc {
            slot: 2,
            id: "temperate-tussock-grass",
            scale_and_height: [0.42, 1.05, 0.02, 0.0],
            tint_and_roughness: [0.45, 0.54, 0.29, 0.92],
        },
        TerrainLayerDesc {
            slot: 3,
            id: "sclerophyll-litter-loam",
            scale_and_height: [0.55, 1.15, 0.0, 0.0],
            tint_and_roughness: [0.50, 0.41, 0.30, 0.94],
        },
        TerrainLayerDesc {
            slot: 4,
            id: "montane-moss-humus",
            scale_and_height: [0.48, 1.10, 0.03, 0.10],
            tint_and_roughness: [0.30, 0.42, 0.25, 0.88],
        },
        TerrainLayerDesc {
            slot: 5,
            id: "subalpine-heath-grit",
            scale_and_height: [0.52, 1.20, 0.04, 0.15],
            tint_and_roughness: [0.48, 0.49, 0.37, 0.93],
        },
        TerrainLayerDesc {
            slot: 6,
            id: "granite-cliff-triplanar",
            scale_and_height: [0.38, 1.45, 0.08, 1.0],
            tint_and_roughness: [0.54, 0.52, 0.49, 0.84],
        },
        TerrainLayerDesc {
            slot: 7,
            id: "alpine-scree-talus",
            scale_and_height: [0.60, 1.35, 0.05, 0.65],
            tint_and_roughness: [0.66, 0.67, 0.70, 0.82],
        },
    ]
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1e-5)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Compute normalized 8-layer triplanar/slope/elevation/moisture terrain splat weights.
///
/// Always returns finite non-negative weights summing to `1.0` (`±1e-6`).
pub fn compute_splat_weights_8(
    elevation_m: f32,
    slope_cos_y: f32,
    moisture_01: f32,
    water_depth_m: f32,
    rock_exposure_01: f32,
) -> [f32; MAX_TERRAIN_SPLAT_LAYERS] {
    let elev = if elevation_m.is_finite() { elevation_m } else { 0.0 };
    let up_y = if slope_cos_y.is_finite() { slope_cos_y.clamp(0.0, 1.0) } else { 1.0 };
    let moist = if moisture_01.is_finite() { moisture_01.clamp(0.0, 1.0) } else { 0.4 };
    let depth = if water_depth_m.is_finite() { water_depth_m.max(0.0) } else { 0.0 };
    let rock_exp = if rock_exposure_01.is_finite() { rock_exposure_01.clamp(0.0, 1.0) } else { 0.0 };

    // Steep slope triggers triplanar granite cliff layer (slot 6), matching terrain.wgsl cliff_mask.
    let cliff_mask = (1.0 - smoothstep(0.58, 0.84, up_y)).max(rock_exp * 0.75).clamp(0.0, 1.0);
    let flat_land = 1.0 - cliff_mask;

    // Elevation bands work across both local Cotter datum (~0..60 m) and true AHD (~0..2200 m).
    let alpine_band = smoothstep(1050.0, 1700.0, elev);
    let subalpine_band = (smoothstep(680.0, 1180.0, elev) * (1.0 - alpine_band * 0.65)).clamp(0.0, 1.0);
    let montane_band = (smoothstep(25.0, 260.0, elev) * (1.0 - subalpine_band * 0.5 - alpine_band)).clamp(0.0, 1.0);
    let low_band = (1.0 - alpine_band - subalpine_band * 0.7).clamp(0.0, 1.0);

    let wet_edge = if depth > 0.01 {
        1.0
    } else {
        smoothstep(0.55, 0.92, moist)
    };
    let cobble_band = (smoothstep(0.35, 0.78, moist) * (1.0 - smoothstep(0.88, 0.99, up_y) * 0.45))
        .clamp(0.0, 1.0);

    let mut w = [0.0f32; MAX_TERRAIN_SPLAT_LAYERS];
    // 0: Alluvial silt (wet bed & saturated bank)
    w[0] = (flat_land * low_band * wet_edge * (0.65 + 0.35 * (depth > 0.01) as u8 as f32)).max(0.0);
    // 1: River cobble / granite gravel bar
    w[1] = (flat_land * low_band * cobble_band * (1.0 - wet_edge * 0.45) * 0.78).max(0.0);
    // 2: Temperate tussock grass / meadow
    w[2] = (flat_land * low_band * (1.0 - wet_edge * 0.7) * smoothstep(0.22, 0.62, moist) * 0.92).max(0.0);
    // 3: Dry sclerophyll leaf litter & loam
    w[3] = (flat_land * low_band * (1.0 - wet_edge * 0.85) * (1.0 - smoothstep(0.25, 0.68, moist)) * 0.85).max(0.0);
    // 4: Montane tall-forest moss & humus
    w[4] = (flat_land * (montane_band * (0.35 + 0.65 * moist) + subalpine_band * moist * 0.30)).max(0.0);
    // 5: Subalpine heath & grit
    w[5] = (flat_land * subalpine_band * (0.55 + 0.45 * (1.0 - moist))).max(0.0);
    // 6: Stratified granite cliff (triplanar)
    w[6] = (cliff_mask * (1.0 - alpine_band * 0.35) + rock_exp * 0.12).max(0.0);
    // 7: Alpine scree & talus
    w[7] = (alpine_band * (0.45 + 0.55 * cliff_mask) + subalpine_band * cliff_mask * 0.25).max(0.0);

    let sum: f32 = w.iter().copied().sum();
    if sum <= 1e-6 || !sum.is_finite() {
        return [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    }
    let inv = 1.0 / sum;
    for slot in &mut w {
        *slot = (*slot * inv).max(0.0);
    }
    w
}

/// Encode two RGBA8 splat texture array layers (`s03` = layers 0..4, `s47` = layers 4..8)
/// directly matching `terrain.wgsl` `@group(2) @binding(4) terrain_splat_array`.
pub fn build_splat_rgba_layers(
    elevations_m: &[f32],
    normals: &[[f32; 3]],
    moistures_01: &[f32],
    water_depths_m: &[f32],
    width: usize,
    height: usize,
) -> Result<(Vec<u8>, Vec<u8>), &'static str> {
    let total = width
        .checked_mul(height)
        .ok_or("splat texture dimensions overflow")?;
    if elevations_m.len() != total
        || normals.len() != total
        || moistures_01.len() != total
        || water_depths_m.len() != total
    {
        return Err("splat input buffers must match width * height");
    }
    let mut layer0_s03 = Vec::with_capacity(total * 4);
    let mut layer1_s47 = Vec::with_capacity(total * 4);
    for idx in 0..total {
        let ny = normals[idx][1].clamp(0.0, 1.0);
        let weights = compute_splat_weights_8(
            elevations_m[idx],
            ny,
            moistures_01[idx],
            water_depths_m[idx],
            0.0,
        );
        for c in 0..4 {
            layer0_s03.push((weights[c] * 255.0).round().clamp(0.0, 255.0) as u8);
        }
        for c in 4..8 {
            layer1_s47.push((weights[c] * 255.0).round().clamp(0.0, 255.0) as u8);
        }
    }
    Ok((layer0_s03, layer1_s47))
}

/// Build a `TerrainMaterialConfig` matching the 8 SE Australian terrain layers for `TERRAIN_WGSL`.
#[cfg(feature = "qualia-runtime")]
pub fn to_portal_terrain_material_config(
    water_level_y: f32,
) -> qualia_core_db::render::gpu::TerrainMaterialConfig {
    use qualia_core_db::render::gpu::{
        TerrainLayerParamsGpu, TerrainMaterialConfig, MAX_TERRAIN_LAYERS,
    };
    let descs = default_terrain_layer_descs();
    let mut layers = [TerrainLayerParamsGpu::default(); MAX_TERRAIN_LAYERS];
    for (i, d) in descs.iter().enumerate() {
        layers[i] = TerrainLayerParamsGpu {
            scale_and_height: d.scale_and_height,
            tint_and_roughness: d.tint_and_roughness,
        };
    }
    TerrainMaterialConfig {
        layer_count: MAX_TERRAIN_SPLAT_LAYERS,
        height_blend_depth: 0.16,
        cliff_slope_start_deg: 32.0,
        cliff_slope_end_deg: 52.0,
        cliff_layer_index: TerrainLayerSlot::GraniteCliffTriplanar as usize,
        water_level_y,
        wet_band_height: 1.25,
        wetness_enabled: true,
        wet_albedo_scale: 0.44,
        wet_roughness: 0.14,
        triplanar_sharpness: 4.5,
        layers,
    }
}

/// Generate seamless tileable PBR RGBA8 texture arrays (up to `256x256`; albedo+height, normal, ORM)
/// for all 8 terrain layers so `TERRAIN_WGSL` renders crisp micro-relief with zero 404 fetches.
#[cfg(feature = "qualia-runtime")]
pub fn build_procedural_8layer_terrain_textures(
    side: u32,
) -> qualia_core_db::render::gpu::TerrainLayerTextures {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::f32::consts::TAU;
    let dim = side.clamp(16, 256) as usize;
    thread_local! {
        static CACHE: RefCell<BTreeMap<usize, qualia_core_db::render::gpu::TerrainLayerTextures>> =
            const { RefCell::new(BTreeMap::new()) };
    }
    if let Some(hit) = CACHE.with(|c| c.borrow().get(&dim).cloned()) {
        return hit;
    }
    let descs = default_terrain_layer_descs();
    let mut albedo_height_rgba8 = Vec::with_capacity(MAX_TERRAIN_SPLAT_LAYERS);
    let mut normal_rgba8 = Vec::with_capacity(MAX_TERRAIN_SPLAT_LAYERS);
    let mut orm_rgba8 = Vec::with_capacity(MAX_TERRAIN_SPLAT_LAYERS);

    let hash2 = |ix: i32, iy: i32, period: i32, seed: u32| -> f32 {
        let wx = ix.rem_euclid(period) as u32;
        let wy = iy.rem_euclid(period) as u32;
        let mut h = wx.wrapping_mul(374_761_393)
            ^ wy.wrapping_mul(668_265_263)
            ^ seed.wrapping_mul(2_246_822_519);
        h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        ((h ^ (h >> 16)) & 0x00ff_ffff) as f32 / 16_777_215.0
    };
    let periodic_noise = |u: f32, v: f32, freq: i32, seed: u32| -> f32 {
        let x = u * freq as f32;
        let y = v * freq as f32;
        let ix = x.floor() as i32;
        let iy = y.floor() as i32;
        let fx = x - ix as f32;
        let fy = y - iy as f32;
        let sx = fx * fx * (3.0 - 2.0 * fx);
        let sy = fy * fy * (3.0 - 2.0 * fy);
        let a = hash2(ix, iy, freq, seed);
        let b = hash2(ix + 1, iy, freq, seed);
        let c = hash2(ix, iy + 1, freq, seed);
        let d = hash2(ix + 1, iy + 1, freq, seed);
        (a + (b - a) * sx) + ((c + (d - c) * sx) - (a + (b - a) * sx)) * sy
    };
    // Seamless periodic Worley F1 and (F2 - F1) for river cobbles, granite joints, and talus plates.
    let worley_f1_edge = |u: f32, v: f32, cells: i32, seed: u32| -> (f32, f32) {
        let x = u * cells as f32;
        let y = v * cells as f32;
        let ix = x.floor() as i32;
        let iy = y.floor() as i32;
        let mut f1 = 9.0f32;
        let mut f2 = 9.0f32;
        for dy in -1..=1 {
            for dx in -1..=1 {
                let cx = ix + dx;
                let cy = iy + dy;
                let jx = hash2(cx, cy, cells, seed);
                let jy = hash2(cx, cy, cells, seed ^ 0x5bd1_e995);
                let d = (cx as f32 + jx - x).hypot(cy as f32 + jy - y);
                if d < f1 {
                    f2 = f1;
                    f1 = d;
                } else if d < f2 {
                    f2 = d;
                }
            }
        }
        (f1.clamp(0.0, 1.0), (f2 - f1).clamp(0.0, 1.0))
    };
    let sample_h_and_micro = |layer: usize, u: f32, v: f32| -> (f32, f32) {
        let s = (layer as u32).wrapping_mul(97).wrapping_add(17);
        let n1 = periodic_noise(u, v, 4, s);
        let n2 = periodic_noise(u, v, 8, s + 3);
        let n3 = periodic_noise(u, v, 16, s + 7);
        let n4 = periodic_noise(u, v, 32, s + 11);
        let n5 = periodic_noise(u, v, 64, s + 19);
        let n6 = periodic_noise(u, v, 128, s + 29);
        let fbm = n1 * 0.34 + n2 * 0.24 + n3 * 0.17 + n4 * 0.12 + n5 * 0.08 + n6 * 0.05;
        let grain = n5 * 0.55 + n6 * 0.45;
        let (f1, edge) = match layer {
            1 => worley_f1_edge(u, v, 9, s + 41),
            3 => worley_f1_edge(u, v, 14, s + 67),
            6 => worley_f1_edge(u, v, 7, s + 79),
            7 => worley_f1_edge(u, v, 11, s + 97),
            _ => (0.0, 0.0),
        };
        match layer {
            0 => (((fbm + ((u * 5.0 + n2 * 0.45) * TAU).sin() * 0.06 + (grain - 0.5) * 0.14).clamp(0.0, 1.0)), grain),
            1 => (((1.0 - f1 * 1.12).clamp(0.0, 1.0) * smoothstep(0.02, 0.16, edge) * 0.72 + fbm * 0.20 + grain * 0.12).clamp(0.0, 1.0), edge),
            2 => {
                let thatch = periodic_noise(u * 2.0, v * 0.5, 16, s + 53) * 0.5 + n4 * 0.5;
                let clump = smoothstep(0.28, 0.78, n2 * 0.65 + n3 * 0.35);
                ((fbm * 0.55 + thatch * 0.30 + clump * 0.22 - 0.08).clamp(0.0, 1.0), thatch)
            }
            3 => {
                let flake = smoothstep(0.32, 0.08, f1) * smoothstep(0.45, 0.75, n3);
                ((fbm * 0.66 + grain * 0.24 + flake * 0.18).clamp(0.0, 1.0), flake)
            }
            4 => {
                let hum = smoothstep(0.22, 0.80, n2 * 0.55 + n3 * 0.45);
                ((hum * 0.58 + fbm * 0.30 + grain * 0.12).clamp(0.0, 1.0), hum)
            }
            5 => {
                let speck = smoothstep(0.72, 0.94, n6 * 0.6 + n5 * 0.4);
                ((fbm * 0.76 + grain * 0.20 + speck * 0.12).clamp(0.0, 1.0), speck)
            }
            6 => {
                let strata = ((v * 6.0 + n2 * 0.35) * TAU).sin() * 0.06;
                let ridged = 1.0 - (fbm * 2.0 - 1.0).abs() * 0.65;
                ((ridged * 0.55 * (0.45 + 0.55 * smoothstep(0.0, 0.12, edge)) + strata + grain * 0.16).clamp(0.0, 1.0), grain)
            }
            _ => (((1.0 - f1 * 0.95).clamp(0.0, 1.0) * smoothstep(0.01, 0.10, edge) * 0.68 + fbm * 0.22 + (grain - 0.5) * 0.18).clamp(0.0, 1.0), edge),
        }
    };

    for (layer, desc) in descs.iter().enumerate() {
        let mut heights = vec![0.0f32; dim * dim];
        let mut micros = vec![0.0f32; dim * dim];
        for y in 0..dim {
            let v = y as f32 / dim as f32;
            for x in 0..dim {
                let u = x as f32 / dim as f32;
                let (h, m) = sample_h_and_micro(layer, u, v);
                heights[y * dim + x] = h;
                micros[y * dim + x] = m;
            }
        }
        let mut alb = Vec::with_capacity(dim * dim * 4);
        let mut nrm = Vec::with_capacity(dim * dim * 4);
        let mut orm = Vec::with_capacity(dim * dim * 4);
        let base_rgb = [
            desc.tint_and_roughness[0],
            desc.tint_and_roughness[1],
            desc.tint_and_roughness[2],
        ];
        let base_rough = desc.tint_and_roughness[3];
        let relief_strength = match layer {
            6 | 7 => 2.15,
            1 => 1.85,
            3 => 1.25,
            _ => 1.05,
        };
        for y in 0..dim {
            let ym = (y + dim - 1) % dim;
            let yp = (y + 1) % dim;
            for x in 0..dim {
                let xm = (x + dim - 1) % dim;
                let xp = (x + 1) % dim;
                let idx = y * dim + x;
                let h = heights[idx];
                let m = micros[idx];
                let hx = (heights[y * dim + xp] - heights[y * dim + xm]) * relief_strength;
                let hy = (heights[yp * dim + x] - heights[ym * dim + x]) * relief_strength;
                let mut nx = -hx;
                let mut ny = -hy;
                let mut nz = 1.0f32;
                let inv = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt().max(1e-5);
                nx *= inv;
                ny *= inv;
                nz *= inv;
                let shade = 0.78 + 0.38 * h;
                // Subtle geological/botanical hue modulation breaks up flat paint patches.
                let (wr, wg, wb) = match layer {
                    2 => (1.0 + 0.14 * m, 1.0 + 0.03 * m - 0.06 * (1.0 - h), 0.90 + 0.12 * (1.0 - m)),
                    3 => (1.0 + 0.18 * m, 1.0 + 0.04 * m, 0.88 - 0.06 * m),
                    6 | 7 => (0.96 + 0.09 * m, 0.97 + 0.07 * m, 0.98 + 0.06 * m),
                    1 => (0.94 + 0.12 * (1.0 - m), 0.95 + 0.08 * h, 0.96 + 0.08 * m),
                    _ => (0.97 + 0.06 * m, 0.98 + 0.05 * h, 0.96 + 0.06 * (1.0 - m)),
                };
                let tints = [wr, wg, wb];
                for c in 0..3 {
                    let lin = (base_rgb[c] * shade * tints[c]).clamp(0.02, 0.98);
                    let srgb = lin.powf(1.0 / 2.2);
                    alb.push((srgb * 255.0).round().clamp(0.0, 255.0) as u8);
                }
                alb.push((h * 255.0).round().clamp(0.0, 255.0) as u8);
                nrm.push(((nx * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8);
                nrm.push(((ny * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8);
                nrm.push(((nz * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8);
                nrm.push(255);
                let ao = (0.58 + 0.42 * h).clamp(0.32, 1.0);
                let rough = (base_rough + (0.5 - h) * 0.22 + (0.5 - m) * 0.06).clamp(0.18, 0.98);
                orm.push((ao * 255.0).round() as u8);
                orm.push((rough * 255.0).round() as u8);
                orm.push(0);
                orm.push(255);
            }
        }
        albedo_height_rgba8.push(alb);
        normal_rgba8.push(nrm);
        orm_rgba8.push(orm);
    }

    let out = qualia_core_db::render::gpu::TerrainLayerTextures {
        width: dim as u32,
        height: dim as u32,
        albedo_height_rgba8,
        normal_rgba8,
        orm_rgba8,
    };
    CACHE.with(|c| { c.borrow_mut().insert(dim, out.clone()); });
    out
}
