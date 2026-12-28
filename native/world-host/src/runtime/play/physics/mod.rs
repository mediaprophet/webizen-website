// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! 64 Hz deterministic `etalon-sim` physics runtime (`REQ-SIM-01`):
//! `QuadBvh64` static trimesh colliders from real `.10d` bounds, XPBD rigid bodies,
//! `CharacterController` collide-and-slide, and `ZeroHeapNavMesh` / `NavMesh3D` funnel steering.

#![allow(dead_code)]

pub mod character_step;
pub mod collider_bvh;
pub mod navmesh_funnel;

#[cfg(test)]
mod tests;

use std::cell::RefCell;

use etalon_sim::{ColliderShape3D, SubmersionState};
use serde::Serialize;

pub use character_step::{
    CharacterPhysicsEngine, CharacterStepInput, CharacterStepOutput, FIXED_DT_S,
    MAX_SUBSTEPS_PER_FRAME, MAX_WALKABLE_SLOPE_DEG, MAX_WALKABLE_SLOPE_RAD,
};
pub use collider_bvh::{
    append_decoded_10d_mesh, append_heightfield_patch, append_oriented_box_mesh,
    OrientedBoxCollider, SceneColliderWorld, COPLANAR_EDGE_THRESHOLD_RAD,
};
pub use navmesh_funnel::{polyline_length_3d, WorldNavMeshController};

/// Snapshot published to `window.__webizenPhysicsTelemetry` and runtime receipts.
#[derive(Clone, Debug, Serialize)]
pub struct PhysicsTelemetrySnapshot {
    pub engine: &'static str,
    pub fixed_hz: f64,
    pub fixed_dt_s: f64,
    pub max_substeps: usize,
    pub total_substeps: u64,
    pub last_frame_substeps: usize,
    pub bvh_triangles: usize,
    pub bvh_nodes: usize,
    pub bvh_blocks: usize,
    pub xpbd_dynamic_bodies: usize,
    pub xpbd_contacts: usize,
    pub navmesh_polygons: usize,
    pub navmesh_funnel_waypoints: usize,
    pub character_grounded: bool,
    pub character_slope_deg: f32,
    pub character_submersion: &'static str,
    pub character_water_depth_m: f32,
    pub under_overhang: bool,
    pub legacy_substring_cylinders_retired: bool,
}

/// Complete live physics simulation state owned by `WORLD_PHYSICS`.
pub struct LivePhysicsWorld {
    pub colliders: SceneColliderWorld,
    pub character: CharacterPhysicsEngine,
    pub navmesh: WorldNavMeshController,
    pub step_up_floor_hold_y: Option<f64>,
    pub step_up_hold_frames: u8,
}

impl Default for LivePhysicsWorld {
    fn default() -> Self {
        Self {
            colliders: SceneColliderWorld::new(),
            character: CharacterPhysicsEngine::new([-22.0, 5.0, 28.0]),
            navmesh: WorldNavMeshController::new(),
            step_up_floor_hold_y: None,
            step_up_hold_frames: 0,
        }
    }
}

impl LivePhysicsWorld {
    pub fn rebuild_from_boxes_and_terrain<F>(
        &mut self,
        center_xz: [f32; 2],
        patch_half_span_m: f32,
        boxes: &[OrientedBoxCollider],
        height_at: F,
        sig: u64,
    ) where
        F: Fn(f32, f32) -> f32,
    {
        if sig != 0 && sig == self.colliders.signature && self.colliders.static_triangle_count() > 0
        {
            return;
        }
        let mut positions = Vec::with_capacity(boxes.len() * 8 + 16 * 16);
        let mut triangles = Vec::with_capacity(boxes.len() * 12 + 15 * 15 * 2);
        append_heightfield_patch(
            center_xz[0] - patch_half_span_m,
            center_xz[0] + patch_half_span_m,
            center_xz[1] - patch_half_span_m,
            center_xz[1] + patch_half_span_m,
            16,
            16,
            height_at,
            &mut positions,
            &mut triangles,
        );
        for b in boxes {
            append_oriented_box_mesh(b, &mut positions, &mut triangles);
        }
        self.colliders
            .rebuild_static_trimesh(positions, triangles, sig);
        let _ = self
            .navmesh
            .rebuild_from_collider_world(&self.colliders, true);
    }

    /// Resolves a dynamic capsule/body move-and-slide against `QuadBvh64` static colliders +
    /// vehicle hulls while preserving tangential velocity (never zero-velocity teleporting).
    pub fn resolve_body_slide_3d(
        &mut self,
        pos: [f64; 3],
        vel_xz: [f64; 2],
        radius_m: f32,
        body_height_m: f32,
        max_step_up_m: f32,
        dynamic_hulls: &[(ColliderShape3D, [f32; 3], [f32; 4])],
    ) -> ([f64; 3], [f64; 2], u32, bool) {
        self.colliders.sync_dynamic_collider_slots(dynamic_hulls);
        let r = radius_m.clamp(0.15, 2.0);
        let h = body_height_m.clamp(0.6, 3.0);
        let half_cyl = (h * 0.5 - r).max(0.05);
        let mut center = [pos[0] as f32, pos[1] as f32 + h * 0.5, pos[2] as f32];
        let mut vx = vel_xz[0] as f32;
        let mut vz = vel_xz[1] as f32;
        let dt = FIXED_DT_S as f32;
        let mut hits = 0u32;
        let mut stepped_up = false;

        let speed = (vx * vx + vz * vz).sqrt();
        if speed > 1e-4 {
            let dir = [vx / speed, 0.0, vz / speed];
            let dist = speed * dt;
            if let Some(hit) = self
                .colliders
                .cast_capsule_static(center, r, half_cyl, dir, dist)
            {
                hits += 1;
                let slope = hit.normal[1].clamp(-1.0, 1.0).acos();
                if slope > MAX_WALKABLE_SLOPE_RAD && max_step_up_m > 0.01 {
                    let raised = [center[0], center[1] + max_step_up_m, center[2]];
                    let blocked_high = self
                        .colliders
                        .cast_capsule_static(raised, r, half_cyl, dir, dist + r * 0.4)
                        .is_some();
                    if !blocked_high {
                        if let Some(land) = self.colliders.cast_capsule_static(
                            [raised[0] + dir[0] * dist, raised[1], raised[2] + dir[2] * dist],
                            r,
                            half_cyl,
                            [0.0, -1.0, 0.0],
                            max_step_up_m + 0.05,
                        ) {
                            let new_foot_y = raised[1] - (land.toi - 0.002).max(0.0) - h * 0.5;
                            let rise = new_foot_y - (pos[1] as f32);
                            if rise > 0.005 && rise <= max_step_up_m + 0.02 {
                                center[0] = raised[0] + dir[0] * dist;
                                center[1] = new_foot_y + h * 0.5;
                                center[2] = raised[2] + dir[2] * dist;
                                stepped_up = true;
                                self.step_up_floor_hold_y = Some(new_foot_y as f64);
                                self.step_up_hold_frames = 8;
                            }
                        }
                    }
                }
                if !stepped_up {
                    let safe = (hit.toi - 0.002).max(0.0);
                    center[0] += dir[0] * safe;
                    center[2] += dir[2] * safe;
                    // Tangential wall slide projection preserving parallel speed.
                    let n_len = (hit.normal[0] * hit.normal[0] + hit.normal[2] * hit.normal[2])
                        .sqrt()
                        .max(1e-5);
                    let nx = hit.normal[0] / n_len;
                    let nz = hit.normal[2] / n_len;
                    let vn = vx * nx + vz * nz;
                    if vn < 0.0 {
                        vx -= nx * vn;
                        vz -= nz * vn;
                    }
                    let rem = (dist - safe).max(0.0);
                    let rem_spd = (vx * vx + vz * vz).sqrt();
                    if rem_spd > 1e-4 && rem > 1e-4 {
                        let s = rem.min(rem_spd * dt) / rem_spd;
                        center[0] += vx * s;
                        center[2] += vz * s;
                    }
                }
            }
        }

        // Also depenetrate gently against static `QuadBvh64` triangles if starting slightly inside.
        if let Some(view) = self.colliders.static_view() {
            let seg_a = [center[0], center[1] - half_cyl, center[2]];
            let seg_b = [center[0], center[1] + half_cyl, center[2]];
            if let Some(contact) = view.collide_capsule(seg_a, seg_b, r) {
                let slope = contact.normal[1].clamp(-1.0, 1.0).acos();
                if slope > MAX_WALKABLE_SLOPE_RAD && contact.penetration > 1e-4 {
                    hits += 1;
                    let push = contact.penetration.min(0.35);
                    center[0] += contact.normal[0] * push;
                    center[2] += contact.normal[2] * push;
                    let vn = vx * contact.normal[0] + vz * contact.normal[2];
                    if vn < 0.0 {
                        vx -= contact.normal[0] * vn;
                        vz -= contact.normal[2] * vn;
                    }
                }
            }
        }

        let mut foot_y = (center[1] - h * 0.5) as f64;
        if let Some(hold_y) = self.step_up_floor_hold_y {
            if self.step_up_hold_frames > 0 && foot_y < hold_y && (hold_y - foot_y) <= (max_step_up_m as f64 + 0.05) {
                foot_y = hold_y;
                self.step_up_hold_frames -= 1;
            } else {
                self.step_up_floor_hold_y = None;
                self.step_up_hold_frames = 0;
            }
        }

        ([center[0] as f64, foot_y, center[2] as f64], [vx as f64, vz as f64], hits, stepped_up)
    }

    pub fn telemetry_snapshot(&self) -> PhysicsTelemetrySnapshot {
        let submersion_str = match self.character.controller.state.submersion {
            SubmersionState::Dry => "dry",
            SubmersionState::Wading => "wading",
            SubmersionState::Swimming => "swimming",
            SubmersionState::Diving => "diving",
        };
        PhysicsTelemetrySnapshot {
            engine: "etalon-sim-64hz",
            fixed_hz: 64.0,
            fixed_dt_s: FIXED_DT_S,
            max_substeps: self.character.accumulator.max_substeps,
            total_substeps: self.character.accumulator.total_steps,
            last_frame_substeps: self.character.last_substeps,
            bvh_triangles: self.colliders.static_triangle_count(),
            bvh_nodes: self.colliders.bvh_node_count(),
            bvh_blocks: self.colliders.bvh_block_count(),
            xpbd_dynamic_bodies: self.colliders.dynamic_bodies.len(),
            xpbd_contacts: self.colliders.last_xpbd_contacts,
            navmesh_polygons: self.navmesh.polygon_count(),
            navmesh_funnel_waypoints: self.navmesh.active_waypoint_count(),
            character_grounded: self.character.controller.state.is_grounded,
            character_slope_deg: self.character.last_slope_deg,
            character_submersion: submersion_str,
            character_water_depth_m: self.character.controller.state.water_depth,
            under_overhang: self.character.last_under_overhang,
            legacy_substring_cylinders_retired: true,
        }
    }
}

thread_local! {
    pub static WORLD_PHYSICS: RefCell<LivePhysicsWorld> = RefCell::new(LivePhysicsWorld::default());
}

pub fn with_world_physics_mut<R>(f: impl FnOnce(&mut LivePhysicsWorld) -> R) -> R {
    WORLD_PHYSICS.with(|p| f(&mut p.borrow_mut()))
}

pub fn with_world_physics<R>(f: impl FnOnce(&LivePhysicsWorld) -> R) -> R {
    WORLD_PHYSICS.with(|p| f(&p.borrow()))
}

/// Raycast the live `QuadBvh64` static world geometry (used by 5-ray camera spring arm & ground probes).
pub fn raycast_world_bvh(
    origin: [f32; 3],
    dir: [f32; 3],
    max_toi: f32,
) -> Option<(u32, f32, [f32; 3])> {
    WORLD_PHYSICS.with(|p| p.borrow().colliders.raycast_static(origin, dir, max_toi))
}

#[cfg(target_arch = "wasm32")]
pub fn publish_physics_telemetry() {
    let snap = with_world_physics(LivePhysicsWorld::telemetry_snapshot);
    let Ok(json_str) = serde_json::to_string(&snap) else {
        return;
    };
    if let Some(win) = web_sys::window() {
        if let Ok(parsed) = js_sys::JSON::parse(&json_str) {
            let _ = js_sys::Reflect::set(&win, &"__webizenPhysicsTelemetry".into(), &parsed);
        }
    }
}
