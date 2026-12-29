// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Slot-level material & vertex-color conditioning for unhydrated substrate rocks
//! and woody Eucalyptus trees (`Opaque` River Red Gum bark vs PROSPECT-D canopy).

use super::slot_sync::{apply_shd11_foliage_materials, is_tussock_grass_slot};
use qualia_core_db::container_10d::{MaterialRecord, OpacityMode, SubmeshRange};
use qualia_core_db::render::portal::slot_residency::SlotMeshData;

const BARK_MAT_ID_SALT: u64 = 0xB4A7_C077_E200_0001;
const CANOPY_MAT_ID_SALT: u64 = 0xCA40_9E00_E200_0002;

#[inline]
fn hash_u32(v: u32) -> f32 {
    let mut h = v.wrapping_mul(0x9E37_79B1);
    h = (h ^ (h >> 15)).wrapping_mul(0x85EB_CA77);
    h ^= h >> 13;
    (h & 0xFFFF) as f32 / 65_535.0
}

#[inline]
fn is_substrate_rock_slot(slot_id: &str) -> bool {
    let l = slot_id.to_ascii_lowercase();
    ["boulder", "granite", "cobble", "ironstone", "rock"]
        .iter()
        .any(|tok| l.contains(tok))
}

#[inline]
fn is_non_foliage_wood_or_root_slot(slot_id: &str) -> bool {
    let l = slot_id.to_ascii_lowercase();
    ["rhizosphere", "root", "bark", "trunk", "wood", "stem", "soil"]
        .iter()
        .any(|tok| l.contains(tok))
}

fn rock_base_rgba(slot_id: &str) -> [f32; 4] {
    let l = slot_id.to_ascii_lowercase();
    if l.contains("cobble") {
        [0.32, 0.30, 0.28, 1.0]
    } else if l.contains("ironstone") {
        [0.24, 0.20, 0.18, 1.0]
    } else {
        [0.26, 0.25, 0.24, 1.0]
    }
}

fn is_achromatic_bright(c: [f32; 4], min_v: f32) -> bool {
    let hi = c[0].max(c[1]).max(c[2]);
    let lo = c[0].min(c[1]).min(c[2]);
    lo > min_v && (hi - lo) < 0.14
}

/// Replace untextured neutral-grey rock materials/vertex colors with dark mottled Cotter mineral tones.
fn condition_substrate_rock(mesh: &mut SlotMeshData, slot_id: &str) {
    let base = rock_base_rgba(slot_id);
    let mut recolored_any_mat = false;
    for mat in &mut mesh.materials {
        let untextured = mat.base_color_texture == [0; 32];
        if untextured && is_achromatic_bright(mat.base_color, 0.45) {
            mat.base_color = base;
            mat.roughness = mat.roughness.max(0.85);
            mat.metallic = 0.0;
            recolored_any_mat = true;
        }
    }
    if recolored_any_mat || mesh.colors.iter().any(|&c| is_achromatic_bright(c, 0.45)) {
        for (vi, col) in mesh.colors.iter_mut().enumerate() {
            if is_achromatic_bright(*col, 0.45) {
                let m = 0.82 + 0.30 * hash_u32(vi as u32);
                *col = [
                    (base[0] * m).clamp(0.10, 0.44),
                    (base[1] * m).clamp(0.10, 0.42),
                    (base[2] * m).clamp(0.09, 0.40),
                    col[3].clamp(0.0, 1.0),
                ];
            }
        }
    }
}

#[inline]
fn river_red_gum_bark_rgba(rel_y: f32, vi: usize) -> [f32; 4] {
    let t = (rel_y / 0.46).clamp(0.0, 1.0);
    let mottle = 0.86 + 0.28 * hash_u32(vi as u32);
    // Warm River Red Gum cream-tan upper trunk blending to darker brown buttress bark at ground.
    let r = (0.28 + (0.54 - 0.28) * t) * mottle;
    let g = (0.22 + (0.45 - 0.22) * t) * mottle;
    let b = (0.17 + (0.37 - 0.17) * t) * mottle;
    [r.clamp(0.14, 0.72), g.clamp(0.11, 0.62), b.clamp(0.09, 0.52), 1.0]
}

#[inline]
fn eucalyptus_canopy_rgba(vi: usize) -> [f32; 4] {
    let j = hash_u32((vi as u32).wrapping_add(131));
    [
        0.22 + 0.10 * j,
        0.36 + 0.10 * j,
        0.18 + 0.07 * j,
        1.0,
    ]
}

fn mesh_y_and_radius_bounds(positions: &[[f32; 3]]) -> Option<(f32, f32, f32)> {
    if positions.is_empty() { return None; }
    let (mut min_y, mut max_y, mut max_r2) = (f32::INFINITY, f32::NEG_INFINITY, 0.0f32);
    for p in positions {
        if !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite() { continue; }
        min_y = min_y.min(p[1]);
        max_y = max_y.max(p[1]);
        max_r2 = max_r2.max(p[0] * p[0] + p[2] * p[2]);
    }
    if !min_y.is_finite() || !max_y.is_finite() { return None; }
    Some((min_y, max_y, max_r2.sqrt()))
}

/// On multi-material trees (e.g. `eucalyptus-camaldulensis-pbr.10d`), recolor any green-baked
/// vertices owned by `Opaque` bark submeshes back to mottled River Red Gum bark.
fn recolor_multi_mat_bark_vertices(mesh: &mut SlotMeshData, min_y: f32, height: f32) {
    let mut is_bark_mat = vec![false; mesh.materials.len()];
    let mut bark_ids = Vec::new();
    for (idx, m) in mesh.materials.iter().enumerate() {
        let green = m.base_color[1] > m.base_color[0] + 0.03 && m.base_color[1] > m.base_color[2] + 0.03;
        if m.opacity_mode == OpacityMode::Opaque && !green {
            is_bark_mat[idx] = true;
            bark_ids.push(m.id);
        }
    }
    if bark_ids.is_empty() { return; }
    let mut bark_vert = vec![false; mesh.positions.len()];
    for range in &mesh.submesh_ranges {
        if !bark_ids.contains(&range.material_id) { continue; }
        let start = range.first_index as usize;
        let end = start.saturating_add(range.index_count as usize).min(mesh.indices.len());
        for &vi_u32 in &mesh.indices[start..end] {
            let vi = vi_u32 as usize;
            if vi < bark_vert.len() { bark_vert[vi] = true; }
        }
    }
    let inv_h = 1.0 / height.max(0.01);
    for (vi, &is_bark) in bark_vert.iter().enumerate() {
        if !is_bark || vi >= mesh.colors.len() { continue; }
        let c = mesh.colors[vi];
        if c[1] > c[0] + 0.02 || c[1] > c[2] + 0.04 {
            let rel_y = (mesh.positions[vi][1] - min_y) * inv_h;
            mesh.colors[vi] = river_red_gum_bark_rgba(rel_y, vi);
        }
    }
}

/// Split a single-material tall woody tree into 2 submeshes (`Opaque` River Red Gum bark +
/// PROSPECT-D `double_sided` Eucalyptus canopy) so trunk & roots never shade solid leaf green.
fn split_single_mat_woody_tree(mesh: &mut SlotMeshData, min_y: f32, height: f32, max_r: f32, slot_id: &str) {
    if mesh.indices.len() < 3 || mesh.colors.len() != mesh.positions.len() { return; }
    let inv_h = 1.0 / height.max(0.01);
    let inner_r = (max_r * 0.16).max(0.35);
    let tri_count = mesh.indices.len() / 3;
    let mut bark_idx = Vec::with_capacity(mesh.indices.len() / 2);
    let mut canopy_idx = Vec::with_capacity(mesh.indices.len() / 2);
    let mut vert_bark = vec![false; mesh.positions.len()];
    let mut vert_canopy = vec![false; mesh.positions.len()];

    for t in 0..tri_count {
        let i0 = mesh.indices[t * 3] as usize;
        let i1 = mesh.indices[t * 3 + 1] as usize;
        let i2 = mesh.indices[t * 3 + 2] as usize;
        if i0 >= mesh.positions.len() || i1 >= mesh.positions.len() || i2 >= mesh.positions.len() {
            continue;
        }
        let cy = (mesh.positions[i0][1] + mesh.positions[i1][1] + mesh.positions[i2][1]) / 3.0;
        let cx = (mesh.positions[i0][0] + mesh.positions[i1][0] + mesh.positions[i2][0]) / 3.0;
        let cz = (mesh.positions[i0][2] + mesh.positions[i1][2] + mesh.positions[i2][2]) / 3.0;
        let rel_y = (cy - min_y) * inv_h;
        let radial = (cx * cx + cz * cz).sqrt();
        let is_bark = rel_y < 0.44 || (rel_y < 0.70 && radial < inner_r);
        if is_bark {
            bark_idx.extend_from_slice(&[i0 as u32, i1 as u32, i2 as u32]);
            vert_bark[i0] = true; vert_bark[i1] = true; vert_bark[i2] = true;
        } else {
            canopy_idx.extend_from_slice(&[i0 as u32, i1 as u32, i2 as u32]);
            vert_canopy[i0] = true; vert_canopy[i1] = true; vert_canopy[i2] = true;
        }
    }
    if bark_idx.is_empty() || canopy_idx.is_empty() { return; }

    let orig = mesh.materials[0];
    let bark_id = orig.id ^ BARK_MAT_ID_SALT;
    let canopy_id = orig.id ^ CANOPY_MAT_ID_SALT;
    let mut bark_mat: MaterialRecord = orig;
    bark_mat.id = bark_id;
    bark_mat.opacity_mode = OpacityMode::Opaque;
    bark_mat.double_sided = false;
    bark_mat.wind_animated = false;
    bark_mat.multiply_vertex_color = true;
    bark_mat.base_color = [1.0, 1.0, 1.0, 1.0];
    bark_mat.subsurface_weight = 0.0;
    bark_mat.roughness = bark_mat.roughness.max(0.86);

    let mut canopy_mat: MaterialRecord = orig;
    canopy_mat.id = canopy_id;
    canopy_mat.opacity_mode = OpacityMode::Mask;
    canopy_mat.double_sided = true;
    canopy_mat.multiply_vertex_color = true;
    canopy_mat.base_color = [1.0, 1.0, 1.0, 1.0];

    for vi in 0..mesh.positions.len() {
        let rel_y = (mesh.positions[vi][1] - min_y) * inv_h;
        if vert_bark[vi] && !vert_canopy[vi] {
            mesh.colors[vi] = river_red_gum_bark_rgba(rel_y, vi);
        } else if vert_canopy[vi] && mesh.colors[vi][1] <= mesh.colors[vi][0] + 0.02 {
            mesh.colors[vi] = eucalyptus_canopy_rgba(vi);
        }
    }

    let bark_len = bark_idx.len() as u32;
    let canopy_len = canopy_idx.len() as u32;
    let orig_sem = mesh.submesh_ranges.first().map(|r| r.semantic_id).unwrap_or(0);
    mesh.indices.clear();
    mesh.indices.extend_from_slice(&bark_idx);
    mesh.indices.extend_from_slice(&canopy_idx);
    if !mesh.material_ids.is_empty() {
        mesh.material_ids = vec![bark_id; mesh.positions.len()];
        for vi in 0..mesh.positions.len() {
            if vert_canopy[vi] && !vert_bark[vi] { mesh.material_ids[vi] = canopy_id; }
        }
    }
    mesh.materials = vec![bark_mat, canopy_mat];
    mesh.submesh_ranges = vec![
        SubmeshRange { first_index: 0, index_count: bark_len, material_id: bark_id, semantic_id: orig_sem },
        SubmeshRange { first_index: bark_len, index_count: canopy_len, material_id: canopy_id, semantic_id: orig_sem },
    ];
    apply_shd11_foliage_materials(&mut mesh.materials[1..], slot_id);
}

/// Apply rock mineral darkening, multi-material bark vertex recoloring, single-material woody tree
/// bark/canopy splitting, and `SHD-11` PROSPECT-D foliage conditioning strictly where valid.
pub(in crate::runtime) fn condition_slot_mesh_materials(
    mesh: &mut SlotMeshData,
    slot_id: &str,
    is_flora: bool,
) {
    if is_substrate_rock_slot(slot_id) {
        condition_substrate_rock(mesh, slot_id);
        return;
    }
    if !is_flora || is_non_foliage_wood_or_root_slot(slot_id) {
        return;
    }
    if !is_tussock_grass_slot(slot_id) {
        if let Some((min_y, max_y, max_r)) = mesh_y_and_radius_bounds(&mesh.positions) {
            let height = max_y - min_y;
            if height > 2.8 {
                if mesh.materials.len() == 1 {
                    split_single_mat_woody_tree(mesh, min_y, height, max_r, slot_id);
                    return;
                }
                recolor_multi_mat_bark_vertices(mesh, min_y, height);
            }
        }
    }
    apply_shd11_foliage_materials(&mut mesh.materials, slot_id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_single_mat_woody_tree_into_valid_bark_and_canopy() {
        let mut mat = MaterialRecord::legacy_default();
        mat.base_color = [0.22, 0.45, 0.18, 1.0];
        let mut mesh = SlotMeshData {
            positions: vec![
                [0.0, 0.0, 0.0], [0.2, 0.0, 0.0], [0.1, 1.5, 0.0],
                [-2.0, 7.0, 0.0], [2.0, 7.0, 0.0], [0.0, 9.0, 0.0],
            ],
            colors: vec![[0.22, 0.45, 0.18, 1.0]; 6],
            normals: vec![[0.0, 0.0, 1.0]; 6],
            tangents: vec![[1.0, 0.0, 0.0, 1.0]; 6],
            uvs: vec![[0.0, 0.0]; 6],
            indices: vec![0, 1, 2, 3, 4, 5],
            material_ids: vec![mat.id; 6],
            materials: vec![mat],
            submesh_ranges: vec![SubmeshRange { first_index: 0, index_count: 6, material_id: mat.id, semantic_id: 7 }],
            skin_morph: Vec::new(),
            skl2_payload: None,
            lod_level: 1,
        };
        condition_slot_mesh_materials(&mut mesh, "cotter-eucalyptus-camaldulensis-lod1", true);
        mesh.validate().expect("split woody tree SlotMeshData must pass validate()");
        assert_eq!(mesh.materials.len(), 2);
        assert_eq!(mesh.submesh_ranges.len(), 2);
        assert_eq!(mesh.materials[0].opacity_mode, OpacityMode::Opaque);
        assert!(!mesh.materials[0].double_sided);
        assert!(mesh.colors[0][0] > mesh.colors[0][1], "bark vertex must be warm brown/cream, not green");
        assert_eq!(mesh.materials[1].opacity_mode, OpacityMode::Mask);
        assert!(mesh.materials[1].double_sided);
    }

    #[test]
    fn darkens_untextured_white_cotter_boulder() {
        let mat = MaterialRecord::legacy_default();
        let mut mesh = SlotMeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            colors: vec![[1.0, 1.0, 1.0, 1.0]; 3],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            tangents: vec![[1.0, 0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.0, 0.0]; 3],
            indices: vec![0, 1, 2],
            material_ids: vec![mat.id; 3],
            materials: vec![mat],
            submesh_ranges: vec![SubmeshRange { first_index: 0, index_count: 3, material_id: mat.id, semantic_id: 1 }],
            skin_morph: Vec::new(),
            skl2_payload: None,
            lod_level: 0,
        };
        condition_slot_mesh_materials(&mut mesh, "cotter-river-granite-boulder-cluster", false);
        assert!(mesh.materials[0].base_color[0] < 0.35);
        assert!(mesh.colors.iter().all(|c| c[0] < 0.40));
    }
}
