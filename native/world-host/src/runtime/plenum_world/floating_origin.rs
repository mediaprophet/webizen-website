// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Unified native/WASM `FloatingOrigin`, `ScaleRegime`, `RebaseDelta`, and atomic
//! `f64 -> f32` scene rebase across camera, terrain tiles, vehicles, actors, and instance matrices.

pub use super::super::ocs_frames::{
    FloatingOrigin, OcsDatumAnchor, OcsFloatingOrigin64, OcsRebaseDelta64, OcsScaleRegime,
    RebaseDelta, ScaleRegime, WorldPos64, DEFAULT_ENU_REBASE_THRESHOLD_M as ENU_REBASE_THRESHOLD_M,
    ENU_ANCHOR_SNAP_M,
};

/// Minimum vertical terrain chunk edge skirt (metres) preventing T-junction sky cracks.
pub const MIN_TERRAIN_EDGE_SKIRT_M: f64 = 1.5;

/// Live render-frame state updated atomically whenever `recenter_quantized_if_needed` fires.
pub struct RebaseSceneFrame<'a> {
    pub camera_target_f32: &'a mut [f32; 3],
    pub terrain_tile_origins_f32: &'a mut [[f32; 3]],
    pub vehicle_origins_f32: &'a mut [[f32; 3]],
    pub actor_origins_f32: &'a mut [[f32; 3]],
    pub instance_world_origins_f64: &'a [[f64; 3]],
    pub instance_matrices_f32: &'a mut [[[f32; 4]; 4]],
}

/// Trigger a quantized `512 m` / `128 m`-snapped rebase via `qualia_geospatial::OcsFloatingOrigin64`
/// and apply the exact anchor shift atomically to camera, tiles, vehicles, actors, and matrices.
pub fn recenter_quantized_and_apply_scene(
    origin: &mut FloatingOrigin,
    observer_world_m: [f64; 3],
    scene: RebaseSceneFrame<'_>,
) -> Option<RebaseDelta> {
    let delta = origin.recenter_quantized_if_needed([observer_world_m[0], observer_world_m[2]])?;
    let ocs_delta = delta.to_ocs_delta();
    apply_rebase_delta_to_positions(core::slice::from_mut(scene.camera_target_f32), &ocs_delta);
    apply_rebase_delta_to_positions(scene.terrain_tile_origins_f32, &ocs_delta);
    apply_rebase_delta_to_positions(scene.vehicle_origins_f32, &ocs_delta);
    apply_rebase_delta_to_positions(scene.actor_origins_f32, &ocs_delta);
    let ocs_origin = origin.to_ocs_origin();
    if scene.instance_world_origins_f64.len() == scene.instance_matrices_f32.len() {
        rebase_instance_matrices_from_world_f64(
            &ocs_origin,
            scene.instance_world_origins_f64,
            scene.instance_matrices_f32,
        );
    } else {
        apply_rebase_delta_to_matrices(scene.instance_matrices_f32, &ocs_delta);
    }
    Some(delta)
}

/// Atomically shift render-relative `f32` positions by `-delta.shift_m`.
#[inline]
pub fn apply_rebase_delta_to_positions(positions: &mut [[f32; 3]], delta: &OcsRebaseDelta64) {
    OcsFloatingOrigin64::apply_rebase_to_render_positions(positions, delta);
}

/// Atomically shift near-field column-major `f32` instance matrix translations by `-delta.shift_m`.
#[inline]
pub fn apply_rebase_delta_to_matrices(
    col_major_matrices: &mut [[[f32; 4]; 4]],
    delta: &OcsRebaseDelta64,
) {
    OcsFloatingOrigin64::apply_rebase_to_instance_matrices(col_major_matrices, delta);
}

/// Recompute `col[3].xyz` directly from authoritative `f64` world poses after a rebase.
#[inline]
pub fn rebase_instance_matrices_from_world_f64(
    origin: &OcsFloatingOrigin64,
    world_origins_m: &[[f64; 3]],
    col_major_matrices: &mut [[[f32; 4]; 4]],
) {
    origin.rebase_instance_matrices_from_world_f64(world_origins_m, col_major_matrices);
}

impl RebaseSceneFrame<'_> {
    /// Atomically evaluate quantized floating-origin rebasing across all locomotion modes
    /// (`WalkExplore`, `FlyGlide`, `ObserveOrbit`, `Drive`) via [`recenter_quantized_and_apply_scene`]
    /// and shift camera target, goal target, vehicle + trailer poses, walker pose, `ACTIVE_DEM_GRID`,
    /// and any caller-owned scene placements / cached homes in lockstep.
    #[allow(clippy::too_many_arguments)]
    pub fn recenter_quantized_live_world<F>(
        origin: &mut FloatingOrigin,
        observer_local_m: [f64; 3],
        camera_target_f32: &mut [f32; 3],
        goal_target_f32: &mut [f32; 3],
        vehicle_xz: &mut [f64; 2],
        trailer_xz: Option<&mut [f64; 2]>,
        walker_pos_f64: &mut [f64; 3],
        shift_scene_and_extras: F,
    ) -> Option<RebaseDelta>
    where
        F: FnOnce(f64, f64),
    {
        if !observer_local_m[0].is_finite() || !observer_local_m[2].is_finite() {
            return None;
        }
        let observer_world_m = [
            origin.anchor_enu[0] + observer_local_m[0],
            observer_local_m[1],
            origin.anchor_enu[1] + observer_local_m[2],
        ];
        let mut empty_tiles: [[f32; 3]; 0] = [];
        let mut empty_vehicles: [[f32; 3]; 0] = [];
        let mut empty_mats: [[[f32; 4]; 4]; 0] = [];
        let delta = recenter_quantized_and_apply_scene(
            origin,
            observer_world_m,
            RebaseSceneFrame {
                camera_target_f32,
                terrain_tile_origins_f32: &mut empty_tiles,
                vehicle_origins_f32: &mut empty_vehicles,
                actor_origins_f32: core::slice::from_mut(goal_target_f32),
                instance_world_origins_f64: &[],
                instance_matrices_f32: &mut empty_mats,
            },
        )?;
        let dx = delta.shift[0];
        let dz = delta.shift[2];
        vehicle_xz[0] -= dx;
        vehicle_xz[1] -= dz;
        if let Some(tr) = trailer_xz {
            tr[0] -= dx;
            tr[1] -= dz;
        }
        walker_pos_f64[0] -= dx;
        walker_pos_f64[2] -= dz;
        super::super::locomotion::shift_active_dem_origin(dx, dz);
        shift_scene_and_extras(dx, dz);
        Some(delta)
    }
}
