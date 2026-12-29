// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Surface terrain/grass cutaway caching and camera-relative mounting for Rhizosphere X-Ray (`MAJOR #2`).

use crate::runtime::instances::Placement;
use crate::runtime::World;
use std::cell::RefCell;

thread_local! {
    static CACHED_SURFACE: RefCell<Vec<(String, Vec<Placement>)>> = const { RefCell::new(Vec::new()) };
}

fn is_surface_overlay_asset(id: &str) -> bool {
    matches!(
        id,
        "habitat-terrain"
            | "canberra-reference-terrain"
            | "cotter-roads"
            | "prototype-leaf-litter"
            | "prototype-grass-near"
            | "prototype-grass-mid"
    ) || id.starts_with("catchment-terrain")
        || id.starts_with("cotter-terrain")
        || id.starts_with("cotter-bend-terrain")
        || id.starts_with("ground-plane")
        || id.starts_with("prototype-grass-")
}

/// Resolve a world-space mount position for the subterranean root network right inside the active viewport.
pub(super) fn resolve_rhizosphere_mount_pos(w: &World) -> [f32; 3] {
    if crate::runtime::locomotion::current_mode() == crate::runtime::locomotion::MovementMode::WalkExplore {
        let (walk_pos, walk_yaw, ..) = crate::runtime::locomotion::walker_full_state();
        let fwd_x = -(walk_yaw as f64).sin();
        let fwd_z = -(walk_yaw as f64).cos();
        let tx = walk_pos[0] + fwd_x * 12.0;
        let tz = walk_pos[2] + fwd_z * 12.0;
        let ground_y = crate::terrain_grid::sample_active_terrain_surface(tx, tz)
            .map(|(y, _)| y)
            .unwrap_or(walk_pos[1]);
        return [tx as f32, (ground_y + 0.05) as f32, tz as f32];
    }
    let tx = w.camera.target[0];
    let ty = w.camera.target[1];
    let tz = w.camera.target[2];
    let ground_y = crate::terrain_grid::sample_active_terrain_surface(tx as f64, tz as f64)
        .map(|(y, _)| y as f32)
        .unwrap_or(ty - 0.85);
    [tx, ground_y + 0.05, tz]
}

/// Frame the mounted subterranean root network from its decoded AABB centroid and radius
/// at a clean ~32-degree cutaway angle in `ObserveOrbit` so `WalkExplore` cannot clip or override zoom.
pub(super) fn frame_rhizosphere_camera(w: &mut World, world_pos: [f32; 3], rhizo_bytes: &[u8]) {
    let (center_local, radius_m) = match qualia_core_db::render::compile_10d::decode_10d_mesh(rhizo_bytes) {
        Ok(mesh)
            if mesh.min.iter().chain(mesh.max.iter()).all(|v| v.is_finite())
                && (mesh.max[0] >= mesh.min[0])
                && (mesh.max[1] >= mesh.min[1])
                && (mesh.max[2] >= mesh.min[2]) =>
        {
            let cx = 0.5 * (mesh.min[0] + mesh.max[0]);
            let cy = 0.5 * (mesh.min[1] + mesh.max[1]);
            let cz = 0.5 * (mesh.min[2] + mesh.max[2]);
            let dx = mesh.max[0] - mesh.min[0];
            let dy = mesh.max[1] - mesh.min[1];
            let dz = mesh.max[2] - mesh.min[2];
            let r = 0.5 * (dx * dx + dy * dy + dz * dz).sqrt();
            ([cx, cy, cz], r.max(2.0))
        }
        _ => ([0.0, -1.0, 0.0], 5.5),
    };
    let zoom = (radius_m * 2.35).clamp(15.0, 28.0);
    let (walk_pos, ..) = crate::runtime::locomotion::walker_full_state();
    let dx_cam = (walk_pos[0] as f32) - (world_pos[0] + center_local[0]);
    let dz_cam = (walk_pos[2] as f32) - (world_pos[2] + center_local[2]);
    let cam_yaw = if dx_cam * dx_cam + dz_cam * dz_cam > 1.0e-3 {
        dx_cam.atan2(dz_cam)
    } else {
        w.goal.yaw
    };
    crate::runtime::locomotion::with_core_mut(|core| {
        core.mode = crate::runtime::locomotion::MovementMode::ObserveOrbit;
        core.walk_goal = None;
        core.clear_inputs();
    });
    crate::runtime::ui::sync_mode_ui(crate::runtime::locomotion::MovementMode::ObserveOrbit, true);
    w.goal.target = [
        world_pos[0] + center_local[0],
        world_pos[1] + center_local[1],
        world_pos[2] + center_local[2],
    ];
    w.goal.yaw = cam_yaw;
    w.goal.pitch = 0.44;
    w.goal.zoom = zoom;
    w.camera = w.goal.clone();
    let _ = crate::runtime::set_camera(w);
}

/// Hide opaque surface terrain/grass placements when Rhizosphere X-Ray is active so subterranean roots
/// render unobstructed, and restore them cleanly when deactivated.
pub(super) fn set_rhizosphere_surface_cutaway(w: &mut World, active: bool) {
    if crate::runtime::locomotion::current_mode() == crate::runtime::locomotion::MovementMode::WalkExplore {
        crate::runtime::locomotion::set_walk_pitch_override(w, if active { 0.56 } else { 0.16 });
    }
    if active {
        w.portal.clear_biome_grass();
    }
    let mut dirty = false;
    if active {
        let already_cached = CACHED_SURFACE.with(|c| !c.borrow().is_empty());
        if !already_cached {
            let mut saved = Vec::new();
            for asset in &mut w.scene.assets {
                if is_surface_overlay_asset(&asset.id) && !asset.placements.is_empty() {
                    saved.push((asset.id.clone(), std::mem::take(&mut asset.placements)));
                    dirty = true;
                }
            }
            if !saved.is_empty() {
                CACHED_SURFACE.with(|c| *c.borrow_mut() = saved);
            }
        }
    } else {
        let saved = CACHED_SURFACE.with(|c| std::mem::take(&mut *c.borrow_mut()));
        for (id, placements) in saved {
            if let Some(asset) = w.scene.assets.iter_mut().find(|a| a.id == id) {
                asset.placements = placements;
                dirty = true;
            }
        }
    }
    if dirty {
        let cam_xz = [w.camera.target[0] as f64, w.camera.target[2] as f64];
        let _ = crate::runtime::instances::bind_resident_culled_fast(
            &mut w.portal,
            &w.scene,
            &w.upload,
            w.macros.as_ref(),
            cam_xz,
        );
    }
}
