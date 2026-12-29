// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Pure mesh/splat/water/scatter/overlay builders and non-tautological DEM seam/ground
//! measurement helpers backing `regional_render.rs` (`SOTA-07`/`08`).

use crate::runtime::terrain_splats::{
    BiomeScatterInstance, build_splat_rgba_layers, default_groundcover_rules,
    default_terrain_svt_pyramid, scatter_biome_instances,
};
use crate::runtime::water::{
    DemHydrologyConfig, DemHydrologyGrid, WaterOpticalEnvelope, WaterOpticsProfile,
};
use qualia_core_db::container_10d::{MaterialRecord, OpacityMode, SubmeshRange};
use qualia_core_db::render::gpu::TerrainMeshInput;
use qualia_core_db::render::portal::slot_residency::SlotMeshData;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct ElevationProfile {
    pub min_m: f32,
    pub max_m: f32,
    pub mean_m: f32,
    pub std_m: f32,
}

pub(crate) fn compute_elevation_profile(heights: &[f32]) -> ElevationProfile {
    let (mut min_m, mut max_m, mut sum, mut n) = (f32::INFINITY, f32::NEG_INFINITY, 0.0f64, 0usize);
    for &h in heights {
        if h.is_finite() { min_m = min_m.min(h); max_m = max_m.max(h); sum += h as f64; n += 1; }
    }
    if n == 0 || !min_m.is_finite() { return ElevationProfile::default(); }
    let mean = sum / n as f64;
    let var: f64 = heights.iter().filter(|h| h.is_finite()).map(|&h| (h as f64 - mean).powi(2)).sum();
    ElevationProfile {
        min_m: (min_m * 100.0).round() / 100.0,
        max_m: (max_m * 100.0).round() / 100.0,
        mean_m: (mean * 100.0).round() as f32 / 100.0,
        std_m: ((var / n as f64).sqrt() * 100.0).round() as f32 / 100.0,
    }
}

pub(crate) fn sample_grid_bilinear(heights: &[f32], src_w: usize, src_h: usize, u: f32, v: f32) -> f32 {
    if src_w < 2 || src_h < 2 || heights.len() < src_w * src_h { return 0.0; }
    let fx = u.clamp(0.0, 1.0) * (src_w - 1) as f32;
    let fz = v.clamp(0.0, 1.0) * (src_h - 1) as f32;
    let x0 = (fx.floor() as usize).min(src_w - 2);
    let z0 = (fz.floor() as usize).min(src_h - 2);
    let (tx, tz) = (fx - x0 as f32, fz - z0 as f32);
    let h00 = heights[z0 * src_w + x0];
    let h10 = heights[z0 * src_w + x0 + 1];
    let h01 = heights[(z0 + 1) * src_w + x0];
    let h11 = heights[(z0 + 1) * src_w + x0 + 1];
    let a = h00 + (h10 - h00) * tx;
    a + ((h01 + (h11 - h01) * tx) - a) * tz
}

pub(crate) fn wgs84_to_z14_tile_xy(lat_deg: f64, lon_deg: f64) -> (u8, u32, u32) {
    let z = 14u8;
    let n = (1u64 << z) as f64;
    let tx = (((lon_deg + 180.0) / 360.0) * n).floor().max(0.0) as u32;
    let lat_r = lat_deg.clamp(-85.0511, 85.0511).to_radians();
    let ty = (((1.0 - (lat_r.tan() + 1.0 / lat_r.cos()).ln() / std::f64::consts::PI) * 0.5) * n)
        .floor()
        .max(0.0) as u32;
    (z, tx, ty)
}

pub(crate) fn solve_dem_hydrology_from_grid(
    heights: &[f32], src_w: usize, src_h: usize, min_xz: [f64; 2], span_m: f64,
    water_floor_m: f32, base_offset_y: f32,
) -> Option<DemHydrologyGrid> {
    let dim = 33usize;
    let mut sampled = Vec::with_capacity(dim * dim);
    for iz in 0..dim {
        let v = iz as f32 / (dim - 1) as f32;
        for ix in 0..dim {
            let u = ix as f32 / (dim - 1) as f32;
            sampled.push(sample_grid_bilinear(heights, src_w, src_h, u, v) - base_offset_y);
        }
    }
    DemHydrologyGrid::solve_from_heights(
        &sampled, dim, dim, min_xz, span_m.max(100.0) / (dim - 1) as f64,
        DemHydrologyConfig { water_floor_m, ..DemHydrologyConfig::default() },
    ).ok()
}

pub(crate) fn regional_water_optics_profile(pack_id: &str) -> WaterOpticsProfile {
    match pack_id {
        "sydney" => WaterOpticsProfile {
            profile_name: "ocean", cdom_a412_m_inv: 0.42, cdom_slope_nm_inv: 0.0175,
            chlorophyll_mg_m3: 0.9, turbidity_ntu: 1.4, water_temp_c: 19.5, salinity_psu: 35.0,
            thin_film_nm: 0.0, shore_blend_width_m: 1.8,
        },
        "talbingo" | "omeo-1834" => WaterOpticsProfile::alpine_snowmelt(),
        _ => WaterOpticsProfile::eucalyptus_blackwater(),
    }
}

pub(crate) struct BuiltSplattedTerrain {
    pub mesh: TerrainMeshInput,
    pub splat_8ch: Vec<u8>,
    pub splat_dim: (u32, u32),
    pub scattered: Vec<BiomeScatterInstance>,
    pub svt_target_near_texel_m: f32,
    pub grass_samples: Vec<[f32; 4]>,
    pub grass_dim: (u32, u32),
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_splatted_terrain_bundle(
    src_heights: &[f32], src_w: usize, src_h: usize, min_xz: [f64; 2], max_xz: [f64; 2],
    out_side: usize, base_offset_y: f32, depress_cotter_core: bool, hydrology: Option<&DemHydrologyGrid>,
) -> Result<BuiltSplattedTerrain, String> {
    let side = out_side.clamp(16, 161);
    let (mut sampled_elev, mut sampled_ahd) = (Vec::with_capacity(side * side), Vec::with_capacity(side * side));
    let (mut moistures, mut depths) = (Vec::with_capacity(side * side), Vec::with_capacity(side * side));
    let span_x = (max_xz[0] - min_xz[0]).max(1.0);
    let span_z = (max_xz[1] - min_xz[1]).max(1.0);
    let (dx, dz) = (span_x / (side - 1) as f64, span_z / (side - 1) as f64);

    for iz in 0..side {
        let (v, z) = (iz as f32 / (side - 1) as f32, min_xz[1] + iz as f64 * dz);
        for ix in 0..side {
            let (u, x) = (ix as f32 / (side - 1) as f32, min_xz[0] + ix as f64 * dx);
            let raw_h = sample_grid_bilinear(src_heights, src_w, src_h, u, v);
            let mut y = raw_h - base_offset_y;
            if depress_cotter_core {
                y = crate::runtime::locomotion::cotter_blended_dem_height(x, z, y, true);
            }
            sampled_elev.push(y);
            sampled_ahd.push(raw_h);
            let (depth, shore) = hydrology.map(|g| { let s = g.sample(x, z); (s.depth_m, s.shore_mask) }).unwrap_or((0.0, 0.0));
            depths.push(depth);
            let elev_m = (y * 0.015).clamp(0.0, 0.55);
            moistures.push((0.36 + shore * 0.58 + (if depth > 0.01 { 0.35 } else { 0.0 }) - elev_m * 0.25).clamp(0.08, 1.0));
        }
    }

    let mesh = TerrainMeshInput::from_heightfield(
        side, side, [min_xz[0] as f32, min_xz[1] as f32], [max_xz[0] as f32, max_xz[1] as f32],
        |x, z| {
            let ix = ((((x as f64 - min_xz[0]) / span_x).clamp(0.0, 1.0) as f32) * (side - 1) as f32).round() as usize;
            let iz = ((((z as f64 - min_xz[1]) / span_z).clamp(0.0, 1.0) as f32) * (side - 1) as f32).round() as usize;
            sampled_elev[iz.min(side - 1) * side + ix.min(side - 1)]
        },
    )?;
    let normals: Vec<[f32; 3]> = mesh.vertices.iter().map(|v| v.normal).collect();
    let grass_samples: Vec<[f32; 4]> = mesh.vertices.iter().map(|v| [v.position[1], v.normal[0], v.normal[1], v.normal[2]]).collect();
    let (s03, s47) = build_splat_rgba_layers(&sampled_ahd, &normals, &moistures, &depths, side, side)?;
    let mut splat_8ch = Vec::with_capacity(s03.len() + s47.len());
    splat_8ch.extend_from_slice(&s03);
    splat_8ch.extend_from_slice(&s47);

    let svt = default_terrain_svt_pyramid();
    let rules = default_groundcover_rules();
    let mut scattered = scatter_biome_instances(
        &sampled_elev, &normals, &moistures, &depths, side, side, min_xz, dx.max(dz), 0xC077_E820_26_u64, &rules, 256,
    );
    // Re-ground every jittered scatter instance precisely onto the bilinear DEM surface and exclude wet cells.
    scattered.retain_mut(|inst| {
        let (wx, wz) = (inst.position_xyz[0] as f64, inst.position_xyz[2] as f64);
        if wx < min_xz[0] || wx > max_xz[0] || wz < min_xz[1] || wz > max_xz[1] { return false; }
        if let Some(g) = hydrology { if g.sample(wx, wz).depth_m > 0.04 { return false; } }
        let u = ((wx - min_xz[0]) / span_x).clamp(0.0, 1.0) as f32;
        let v = ((wz - min_xz[1]) / span_z).clamp(0.0, 1.0) as f32;
        let mut y = sample_grid_bilinear(src_heights, src_w, src_h, u, v) - base_offset_y;
        if depress_cotter_core { y = crate::runtime::locomotion::cotter_blended_dem_height(wx, wz, y, true); }
        inst.position_xyz[1] = y;
        y.is_finite()
    });

    Ok(BuiltSplattedTerrain {
        mesh, splat_8ch, splat_dim: (side as u32, side as u32), scattered,
        svt_target_near_texel_m: svt.texel_size_at_distance_m(12.0), grass_samples, grass_dim: (side as u32, side as u32),
    })
}

/// Build a real GPU-uploaded botanical groundcover slot from `BiomeScatterInstance` records
/// using `OpacityMode::Mask`, `double_sided = true`, and `wind_animated = true` (`SHD-11`).
pub(crate) fn build_biome_scatter_slot_mesh(
    instances: &[BiomeScatterInstance], exclude_inner_radius_m: f32,
) -> Option<(SlotMeshData, usize)> {
    let (mut positions, mut colors, mut normals) = (Vec::new(), Vec::new(), Vec::new());
    let (mut tangents, mut uvs, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    let mut count = 0usize;

    for inst in instances {
        if !inst.is_foliage { continue; }
        let [cx, cy, cz] = inst.position_xyz;
        if exclude_inner_radius_m > 0.0 && cx.hypot(cz) < exclude_inner_radius_m { continue; }
        let s = inst.scale.clamp(0.45, 2.2);
        let (half_w, height) = (0.65 * s, 1.25 * s);
        let refl = inst.optical.prospect_d_refl_6band;
        let base_r = (0.14 + refl[3] * 0.55).clamp(0.06, 0.45);
        let base_g = (0.24 + refl[2] * 0.65).clamp(0.12, 0.56);
        let base_b = (0.09 + refl[1] * 0.45).clamp(0.04, 0.28);

        for plane in 0..2 {
            let (sa, ca) = (inst.yaw_rad + (plane as f32) * core::f32::consts::FRAC_PI_2).sin_cos();
            let (dx, dz) = (ca * half_w, sa * half_w);
            let (nrm, tan) = ([-sa * 0.35, 0.937, ca * 0.35], [ca, 0.0, sa, 1.0]);
            let base = positions.len() as u32;
            positions.extend_from_slice(&[
                [cx - dx, cy, cz - dz], [cx + dx, cy, cz + dz],
                [cx + dx * 0.72, cy + height, cz + dz * 0.72], [cx - dx * 0.72, cy + height, cz - dz * 0.72],
            ]);
            let bot = [base_r * 0.68, base_g * 0.72, base_b * 0.65, 1.0];
            let top = [(base_r * 1.18).min(0.62), (base_g * 1.20).min(0.72), (base_b * 1.10).min(0.36), 1.0];
            colors.extend_from_slice(&[bot, bot, top, top]);
            normals.extend_from_slice(&[nrm; 4]);
            tangents.extend_from_slice(&[tan; 4]);
            uvs.extend_from_slice(&[[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]);
            indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        count += 1;
    }
    if count == 0 || indices.is_empty() { return None; }
    let mut mat = MaterialRecord::legacy_default();
    mat.id = 0x507A_F011;
    mat.opacity_mode = OpacityMode::Mask;
    mat.double_sided = true;
    mat.wind_animated = true;
    mat.multiply_vertex_color = true;
    mat.alpha_cutoff = 0.42;
    mat.roughness = 0.72;
    let range = SubmeshRange { first_index: 0, index_count: indices.len() as u32, material_id: mat.id, semantic_id: 0 };
    Some((SlotMeshData {
        positions, colors, normals, tangents, uvs, indices, material_ids: vec![mat.id],
        materials: vec![mat], submesh_ranges: vec![range], skin_morph: Vec::new(), skl2_payload: None, lod_level: 0,
    }, count))
}

#[inline]
fn wet_quad_indices(grid: &DemHydrologyGrid, ix: usize, iz: usize) -> Option<[usize; 4]> {
    let q = [
        grid.cell_index(ix, iz), grid.cell_index(ix + 1, iz),
        grid.cell_index(ix, iz + 1), grid.cell_index(ix + 1, iz + 1),
    ];
    if q.iter().all(|&i| grid.depth_m[i] <= 0.02) { None } else { Some(q) }
}

/// Build flat `(positions_xyz, indices, mean_depth_m, mean_speed_m_s)` for `QualiaPortal::set_water_geometry`
/// (`WATER_SURFACE_WGSL`) directly from a solved `DemHydrologyGrid`.
pub(crate) fn build_regional_water_surface_geometry(
    grid: &DemHydrologyGrid, base_y: f32,
) -> Option<(Vec<f32>, Vec<u32>, f32, f32)> {
    let (mut positions_xyz, mut indices) = (Vec::new(), Vec::new());
    let (mut depth_sum, mut speed_sum, mut wet_n) = (0.0f32, 0.0f32, 0usize);
    let step = grid.cell_size_m as f32;
    for iz in 0..grid.height.saturating_sub(1) {
        for ix in 0..grid.width.saturating_sub(1) {
            let Some([i00, i10, i01, i11]) = wet_quad_indices(grid, ix, iz) else { continue; };
            let (x0, z0) = (grid.min_xz[0] as f32 + ix as f32 * step, grid.min_xz[1] as f32 + iz as f32 * step);
            let base = (positions_xyz.len() / 3) as u32;
            for (dx, dz, idx) in [(0.0, 0.0, i00), (step, 0.0, i10), (0.0, step, i01), (step, step, i11)] {
                positions_xyz.extend_from_slice(&[x0 + dx, grid.water_surface_y_m[idx] - base_y + 0.06, z0 + dz]);
                if grid.depth_m[idx] > 0.02 {
                    depth_sum += grid.depth_m[idx];
                    speed_sum += grid.flow_velocity_xz[idx][0].hypot(grid.flow_velocity_xz[idx][1]);
                    wet_n += 1;
                }
            }
            indices.extend_from_slice(&[base, base + 2, base + 1, base + 1, base + 2, base + 3]);
        }
    }
    if indices.is_empty() { return None; }
    let mean_depth = if wet_n > 0 { depth_sum / wet_n as f32 } else { 1.2 };
    let mean_speed = if wet_n > 0 { speed_sum / wet_n as f32 } else { 0.45 };
    Some((positions_xyz, indices, mean_depth, mean_speed))
}

/// Translucent `OpacityMode::Blend` water fallback strictly for WebGL2 when `set_water_geometry`
/// returns `Ok(false)` (never used on WebGPU where `WATER_SURFACE_WGSL` renders the water).
pub(crate) fn build_regional_water_webgl2_translucent_slot(
    grid: &DemHydrologyGrid, base_y: f32, env: &WaterOpticalEnvelope,
) -> Option<SlotMeshData> {
    let (mut positions, mut colors, mut normals) = (Vec::new(), Vec::new(), Vec::new());
    let (mut uvs, mut indices) = (Vec::new(), Vec::new());
    let step = grid.cell_size_m as f32;
    let [sr, sg, sb, sa] = env.surface_rgba;
    for iz in 0..grid.height.saturating_sub(1) {
        for ix in 0..grid.width.saturating_sub(1) {
            let Some([i00, i10, i01, i11]) = wet_quad_indices(grid, ix, iz) else { continue; };
            let (x0, z0) = (grid.min_xz[0] as f32 + ix as f32 * step, grid.min_xz[1] as f32 + iz as f32 * step);
            let base = positions.len() as u32;
            for (dx, dz, idx) in [(0.0, 0.0, i00), (step, 0.0, i10), (0.0, step, i01), (step, step, i11)] {
                let (wx, wz) = (x0 + dx, z0 + dz);
                let d = grid.depth_m[idx].clamp(0.0, 12.0);
                let shore = grid.shore_mask[idx].clamp(0.0, 1.0);
                positions.push([wx, grid.water_surface_y_m[idx] - base_y + 0.06, wz]);
                uvs.push([wx * 0.08, wz * 0.08]);
                // Multi-frequency capillary ripple normals break up flat mirror grey reflections.
                let nx = (wx * 0.19 + wz * 0.11).sin() * 0.045 + (wx * 0.43 - wz * 0.31).cos() * 0.025;
                let nz = (wz * 0.23 - wx * 0.13).cos() * 0.045 + (wx * 0.29 + wz * 0.47).sin() * 0.025;
                let inv_n = 1.0 / (nx * nx + 1.0 + nz * nz).sqrt();
                normals.push([nx * inv_n, inv_n, nz * inv_n]);
                let depth_t = (1.0 - (-d * 0.55).exp()).clamp(0.0, 1.0);
                let foam = ((shore - 0.55) / 0.45).clamp(0.0, 1.0) * 0.22;
                let alpha = (sa * (0.62 + 0.38 * depth_t) * (1.0 - 0.28 * shore)).clamp(0.38, 0.84);
                let river_r = 0.07 + 0.09 * (1.0 - depth_t);
                let river_g = 0.22 + 0.16 * (1.0 - depth_t);
                let river_b = 0.29 + 0.17 * (1.0 - depth_t);
                colors.push([
                    (sr * 0.42 + river_r * 0.58 + foam).clamp(0.04, 0.52),
                    (sg * 0.42 + river_g * 0.58 + foam).clamp(0.14, 0.66),
                    (sb * 0.42 + river_b * 0.58 + foam).clamp(0.18, 0.74),
                    alpha,
                ]);
            }
            indices.extend_from_slice(&[base, base + 2, base + 1, base + 1, base + 2, base + 3]);
        }
    }
    let n = positions.len();
    if n == 0 { return None; }
    let mut mat = MaterialRecord::legacy_default();
    mat.id = 0x507A_A0A0;
    mat.opacity_mode = OpacityMode::Blend;
    mat.double_sided = true;
    mat.casts_shadow = false;
    mat.receives_shadow = true;
    mat.multiply_vertex_color = true;
    mat.base_color = [1.0, 1.0, 1.0, 1.0];
    mat.roughness = 0.05;
    mat.specular = 0.85;
    let range = SubmeshRange { first_index: 0, index_count: indices.len() as u32, material_id: mat.id, semantic_id: 0 };
    Some(SlotMeshData {
        positions, colors, normals, tangents: vec![[1.0, 0.0, 0.0, 1.0]; n],
        uvs, indices, material_ids: vec![mat.id], materials: vec![mat],
        submesh_ranges: vec![range], skin_morph: Vec::new(), skl2_payload: None, lod_level: 0,
    })
}

/// Measure real quadrant-boundary height continuity across the 4 halves of a regional DEM
/// compared directly against the bilinearly-sampled mounted `ACTIVE_DEM_GRID`.
pub(crate) fn measure_dem_quadrant_seam_delta_m(heights: &[f32], side: usize, extent_m: f64, min_m: f32) -> f32 {
    if side < 4 || heights.len() < side * side { return 0.0; }
    let (half, mid, mut worst) = (extent_m * 0.5, side / 2, 0.0f32);
    let mid_frac = mid as f64 / (side - 1) as f64;
    for k in 1..(side - 1) {
        let frac = k as f64 / (side - 1) as f64;
        let (vx, vz) = (-half + mid_frac * extent_m, -half + frac * extent_m);
        if let Some(dem_v) = crate::runtime::locomotion::sample_active_dem_height(vx, vz) {
            worst = worst.max(((heights[k * side + mid] - min_m) as f64 - dem_v).abs() as f32);
        }
        let (hx, hz) = (-half + frac * extent_m, -half + mid_frac * extent_m);
        if let Some(dem_h) = crate::runtime::locomotion::sample_active_dem_height(hx, hz) {
            worst = worst.max(((heights[mid * side + k] - min_m) as f64 - dem_h).abs() as f32);
        }
    }
    (worst * 10_000.0).round() / 10_000.0
}

/// Non-tautological regional ground-gap measurement across all GPU-submitted scatter instances
/// and a 5x5 locomotion-vs-`ACTIVE_DEM_GRID` conformity grid.
pub(crate) fn measure_regional_ground_gap_m(scattered: &[BiomeScatterInstance], extent_m: f64) -> f64 {
    let mut worst = 0.0f64;
    for inst in scattered {
        if let Some(dem_y) = crate::runtime::locomotion::sample_active_dem_height(inst.position_xyz[0] as f64, inst.position_xyz[2] as f64) {
            let gap = (inst.position_xyz[1] as f64 - dem_y).abs();
            if gap.is_finite() { worst = worst.max(gap); }
        }
    }
    let step = (extent_m * 0.18).max(40.0);
    for iz in -2..=2 {
        for ix in -2..=2 {
            let (x, z) = (ix as f64 * step, iz as f64 * step);
            let h_loc = crate::runtime::locomotion::terrain_height_at(x, z);
            if let Some(h_dem) = crate::runtime::locomotion::sample_active_dem_height(x, z) {
                let gap = (h_loc - h_dem).abs();
                if gap.is_finite() { worst = worst.max(gap); }
            }
        }
    }
    (worst * 10_000.0).round() / 10_000.0
}

pub(crate) fn overlay_verts_to_slot_mesh(
    verts: &[webizen_render::geo_viewport::VectorOverlayVertex], idxs: &[u32],
    heights: &[f32], grid_side: usize, extent_m: f64, base_y: f32,
) -> Option<SlotMeshData> {
    if verts.is_empty() || idxs.len() < 3 { return None; }
    let half = extent_m * 0.5;
    let positions: Vec<[f32; 3]> = verts.iter().map(|v| {
        let u = ((v.rel_pos_m[0] as f64 + half) / extent_m).clamp(0.0, 1.0) as f32;
        let vv = ((v.rel_pos_m[2] as f64 + half) / extent_m).clamp(0.0, 1.0) as f32;
        let dem_y = sample_grid_bilinear(heights, grid_side, grid_side, u, vv) - base_y;
        // Tight draped clearance avoids floating ribbons, vertical poles, and dark trenches.
        let rel_lift = if v.rel_pos_m[1].is_finite() { v.rel_pos_m[1].clamp(0.0, 0.10) } else { 0.0 };
        let bias = if v.layer_bias_m.is_finite() { v.layer_bias_m.clamp(0.0, 0.04) } else { 0.0 };
        [v.rel_pos_m[0], dem_y + (rel_lift + bias).clamp(0.03, 0.14), v.rel_pos_m[2]]
    }).collect();
    let n = positions.len();
    let normals: Vec<[f32; 3]> = verts.iter().map(|v| {
        if v.normal_enu[1].is_finite() && v.normal_enu[1] > 0.25 { v.normal_enu } else { [0.0, 1.0, 0.0] }
    }).collect();
    let colors: Vec<[f32; 4]> = verts.iter().map(|v| {
        let c = v.fill_rgba8.to_le_bytes();
        [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, (c[3] as f32 / 255.0).max(0.85)]
    }).collect();
    Some(SlotMeshData {
        positions, colors, normals,
        tangents: vec![[1.0, 0.0, 0.0, 1.0]; n], uvs: verts.iter().map(|v| v.edge_uv).collect(),
        indices: idxs.to_vec(), material_ids: vec![0u64; n], materials: Vec::new(),
        submesh_ranges: Vec::new(), skin_morph: Vec::new(), skl2_payload: None, lod_level: 0,
    })
}

pub(crate) fn select_regional_overlook_camera(
    pack_id: &str, heights: &[f32], grid_side: usize, tile_extent_m: f64, min_m: f32,
) -> ([f32; 3], f32, f32, f32) {
    let sample_rel = |x: f64, z: f64| -> f64 {
        let half = tile_extent_m * 0.5;
        let u = ((x + half) / tile_extent_m).clamp(0.0, 1.0) as f32;
        let v = ((z + half) / tile_extent_m).clamp(0.0, 1.0) as f32;
        (sample_grid_bilinear(heights, grid_side, grid_side, u, v) - min_m).max(0.0) as f64
    };
    let (pitch, zoom, preferred_yaw) = match pack_id {
        "talbingo" => (0.58_f64, 420.0_f64, 0.72_f64),
        "omeo-1834" => (0.44_f64, 340.0_f64, -0.84_f64),
        "sydney" => (0.44_f64, 340.0_f64, 0.28_f64),
        _ => (0.44_f64, 340.0_f64, 0.40_f64),
    };
    let (mut yaw, horiz) = (preferred_yaw, zoom * pitch.cos());
    if pack_id == "talbingo" {
        let mut best_ground = f64::INFINITY;
        for k in 0..8 {
            let cand = preferred_yaw + (k as f64) * std::f64::consts::FRAC_PI_4;
            let (ex, ez) = (horiz * cand.sin(), horiz * cand.cos());
            let g = sample_rel(ex, ez).max(sample_rel(ex * 0.6, ez * 0.6));
            if g < best_ground { best_ground = g; yaw = cand; }
        }
    }
    let (ex, ez) = (horiz * yaw.sin(), horiz * yaw.cos());
    let min_target = sample_rel(ex, ez).max(sample_rel(ex * 0.5, ez * 0.5)) + 85.0 - zoom * pitch.sin();
    ([0.0, (sample_rel(0.0, 0.0) + 16.0).max(min_target) as f32, 0.0], yaw as f32, pitch as f32, zoom as f32)
}
