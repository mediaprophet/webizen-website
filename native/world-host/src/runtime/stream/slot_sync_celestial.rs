// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Material and vertex conditioning for planetary Earth relief and orbital spacecraft hulls.

use qualia_core_db::render::portal::slot_residency::SlotMeshData;

/// Smooth exaggerated Earth coastal relief steps and lift crushed dark Star Taxi hull shading.
pub(super) fn condition_celestial_or_spacecraft_mesh(mesh: &mut SlotMeshData, slot_id: &str) -> bool {
    let lower = slot_id.to_ascii_lowercase();
    if lower.contains("celestial-earth") && !lower.contains("atmosphere") {
        condition_celestial_earth_relief(mesh);
        return true;
    }
    if lower.contains("star-taxi") || lower.contains("star_taxi") {
        condition_star_taxi_hull(mesh);
        return true;
    }
    false
}

fn condition_celestial_earth_relief(mesh: &mut SlotMeshData) {
    if mesh.positions.is_empty() {
        return;
    }
    let mut sum_r = 0.0_f64;
    let mut count = 0usize;
    for p in &mesh.positions {
        let r = ((p[0] as f64).powi(2) + (p[1] as f64).powi(2) + (p[2] as f64).powi(2)).sqrt();
        if r.is_finite() && r > 1.0e-4 {
            sum_r += r;
            count += 1;
        }
    }
    if count == 0 {
        return;
    }
    let r_mean = sum_r / count as f64;
    for mat in &mut mesh.materials {
        mat.metallic = 0.0;
        mat.roughness = mat.roughness.max(0.62);
    }
    let has_normals = mesh.normals.len() == mesh.positions.len();
    for (vi, p) in mesh.positions.iter_mut().enumerate() {
        let r = ((p[0] as f64).powi(2) + (p[1] as f64).powi(2) + (p[2] as f64).powi(2)).sqrt();
        if !r.is_finite() || r <= 1.0e-4 {
            continue;
        }
        let rel = ((r - r_mean) / r_mean).clamp(-0.00015, 0.00025);
        let r_new = r_mean * (1.0 + rel);
        let scale = (r_new / r) as f32;
        p[0] *= scale;
        p[1] *= scale;
        p[2] *= scale;
        if has_normals {
            let inv = (1.0 / r_new) as f32;
            mesh.normals[vi] = [p[0] * inv, p[1] * inv, p[2] * inv];
        }
    }
}

fn condition_star_taxi_hull(mesh: &mut SlotMeshData) {
    for mat in &mut mesh.materials {
        let peak = mat.base_color[0].max(mat.base_color[1]).max(mat.base_color[2]);
        if peak < 0.24 {
            let lift = if peak > 0.01 { 0.30 / peak } else { 0.0 };
            if lift > 0.0 {
                mat.base_color[0] = (mat.base_color[0] * lift).clamp(0.24, 0.36);
                mat.base_color[1] = (mat.base_color[1] * lift).clamp(0.26, 0.38);
                mat.base_color[2] = (mat.base_color[2] * lift).clamp(0.28, 0.40);
            } else {
                mat.base_color[0] = 0.26;
                mat.base_color[1] = 0.28;
                mat.base_color[2] = 0.32;
            }
        }
        if mat.opacity_mode == qualia_core_db::container_10d::OpacityMode::Opaque {
            mat.roughness = mat.roughness.clamp(0.32, 0.58);
            mat.metallic = mat.metallic.min(0.60);
            mat.emissive = [
                mat.emissive[0].max(0.06),
                mat.emissive[1].max(0.07),
                mat.emissive[2].max(0.09),
            ];
        }
    }
    for col in &mut mesh.colors {
        let peak = col[0].max(col[1]).max(col[2]);
        if peak < 0.20 {
            col[0] = 0.28;
            col[1] = 0.30;
            col[2] = 0.34;
        }
    }
}
