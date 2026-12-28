// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Runtime `ZeroHeapNavMesh` & 3D multi-layer `OwnedNavMesh3D` with Simple Stupid Funnel string-pulling.

use etalon_sim::{
    NavMeshBuildConfig, NavMeshBuilder, NavMeshError, NavPolygon, OwnedNavMesh3D, Point2D,
    Point3D, ZeroHeapNavMesh, DEFAULT_MAX_NAVMESH_SLOPE_RAD, MAX_NAVMESH_NODES, MAX_PATH_WAYPOINTS,
};

use super::collider_bvh::SceneColliderWorld;

/// Runtime navigation controller combining `OwnedNavMesh3D` (unbounded multi-layer bridges/ramps)
/// and `ZeroHeapNavMesh` (fast local fixed-capacity sector) with real funnel string-pulling.
#[derive(Clone, Debug, Default)]
pub struct WorldNavMeshController {
    pub navmesh_3d: OwnedNavMesh3D,
    pub sector_navmesh: ZeroHeapNavMesh,
    pub active_waypoints: Vec<Point3D>,
    pub active_index: usize,
    pub last_corridor_len: usize,
}

impl WorldNavMeshController {
    pub fn new() -> Self {
        Self::default()
    }

    /// Rebuilds the walkable 3D multi-layer NavMesh (`<= 42°` slope filter + standing headroom
    /// check against `QuadBvh64`) directly from `world`'s static collider triangles.
    pub fn rebuild_from_collider_world(
        &mut self,
        world: &SceneColliderWorld,
        check_headroom: bool,
    ) -> Result<usize, NavMeshError> {
        let cfg = NavMeshBuildConfig {
            max_slope_rad: DEFAULT_MAX_NAVMESH_SLOPE_RAD,
            max_step_height_m: 0.40,
            agent_height_m: 1.76,
            agent_radius_m: 0.36,
            vertex_weld_eps_m: 1e-3,
            min_triangle_area_m2: 1e-4,
            check_headroom,
        };
        let blocker = check_headroom.then(|| world.static_view()).flatten();
        let mesh = NavMeshBuilder::build_from_triangles(
            &world.positions,
            &world.triangles,
            &cfg,
            blocker.as_ref(),
        )?;
        self.sync_zero_heap_sector(&mesh);
        let count = mesh.polygon_count();
        self.navmesh_3d = mesh;
        Ok(count)
    }

    /// Mirrors up to `MAX_NAVMESH_NODES` (`128`) ground-layer polygons into a `ZeroHeapNavMesh`
    /// so zero-heap local path queries execute `ZeroHeapNavMesh::find_path` (funnel string-pulling).
    fn sync_zero_heap_sector(&mut self, mesh: &OwnedNavMesh3D) {
        let mut zh = ZeroHeapNavMesh::default();
        let limit = mesh.polygons.len().min(MAX_NAVMESH_NODES);
        zh.node_count = limit;
        for i in 0..limit {
            let src = &mesh.polygons[i];
            let vc = (src.vertex_count as usize).min(6);
            let mut poly = NavPolygon::default();
            poly.vertex_count = vc as u8;
            poly.center = [src.center[0], src.center[2]];
            for e in 0..vc {
                poly.vertices[e] = [src.vertices[e][0], src.vertices[e][2]];
                let nb = src.neighbors[e];
                poly.neighbors[e] = if nb != etalon_sim::NO_NEIGHBOR_U32 && (nb as usize) < limit {
                    nb as u8
                } else {
                    255
                };
            }
            zh.polygons[i] = poly;
        }
        self.sector_navmesh = zh;
    }

    /// Plans a smooth string-pulled 3D path from `start` to `goal` through `OwnedNavMesh3D`.
    pub fn plan_path_3d(&mut self, start: Point3D, goal: Point3D) -> &[Point3D] {
        let corridor = self.navmesh_3d.find_corridor_3d(start, goal);
        self.last_corridor_len = corridor.len();
        self.active_waypoints = self.navmesh_3d.find_path_3d(start, goal);
        self.active_index = if self.active_waypoints.len() > 1 { 1 } else { 0 };
        &self.active_waypoints
    }

    /// Plans a zero-heap string-pulled 2D path through `ZeroHeapNavMesh::find_path`.
    pub fn plan_sector_path_2d(
        &self,
        start: Point2D,
        goal: Point2D,
        out_path: &mut [Point2D; MAX_PATH_WAYPOINTS],
    ) -> usize {
        self.sector_navmesh.find_path(start, goal, out_path)
    }

    /// Computes a unit horizontal steering vector `[dx, dz]` toward the active funnel waypoint,
    /// advancing waypoints smoothly when within `arrival_radius_m`.
    pub fn steer_toward_waypoint(
        &mut self,
        current_pos: Point3D,
        arrival_radius_m: f32,
    ) -> Option<[f32; 2]> {
        let r_sq = arrival_radius_m.max(0.15).powi(2);
        while self.active_index < self.active_waypoints.len() {
            let wp = self.active_waypoints[self.active_index];
            let dx = wp[0] - current_pos[0];
            let dz = wp[2] - current_pos[2];
            let d_sq = dx * dx + dz * dz;
            if d_sq <= r_sq {
                self.active_index += 1;
                continue;
            }
            let inv = d_sq.sqrt().recip();
            return Some([dx * inv, dz * inv]);
        }
        None
    }

    pub fn clear_path(&mut self) {
        self.active_waypoints.clear();
        self.active_index = 0;
        self.last_corridor_len = 0;
    }

    #[inline]
    pub fn polygon_count(&self) -> usize {
        self.navmesh_3d.polygon_count()
    }

    #[inline]
    pub fn active_waypoint_count(&self) -> usize {
        self.active_waypoints.len()
    }
}

/// Computes total 3D Euclidean polyline length of a waypoint slice (used in funnel verification).
#[cfg(test)]
pub fn polyline_length_3d(points: &[Point3D]) -> f32 {
    if points.len() < 2 {
        return 0.0;
    }
    let mut sum = 0.0_f32;
    for w in points.windows(2) {
        let dx = w[1][0] - w[0][0];
        let dy = w[1][1] - w[0][1];
        let dz = w[1][2] - w[0][2];
        sum += (dx * dx + dy * dy + dz * dz).sqrt();
    }
    sum
}
