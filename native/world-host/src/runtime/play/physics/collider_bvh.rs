// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Static 3D `QuadBvh64` triangle-mesh collider & XPBD world backed by `.10d` meshes and 3D bounds.

use etalon_sim::{
    step_xpbd_world_with_trimesh, Aabb3D, BroadphaseBvh, ColliderShape3D, ContactManifold3D,
    MotorJoint3D, OwnedStaticTriMeshBvh, RigidBody3D, ShapeCastHit3D, StaticTriMeshBvh,
    XpbdSolverConfig,
};
use qualia_core_db::render::pga::{motor_translate, Motor};

/// Default coplanar internal-edge filter threshold (~5 degrees in radians) for `QuadBvh64`.
pub const COPLANAR_EDGE_THRESHOLD_RAD: f32 = 0.087_266_5;

/// Oriented 3D box collider derived from `.10d` asset bounding volumes or rigid hulls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrientedBoxCollider {
    pub center: [f32; 3],
    pub half_extents: [f32; 3],
    pub rotation_xyzw: [f32; 4],
}

impl OrientedBoxCollider {
    #[cfg(test)]
    pub fn from_center_extents_yaw(center: [f32; 3], half_extents: [f32; 3], yaw_rad: f32) -> Self {
        let (sy, cy) = (0.5 * yaw_rad).sin_cos();
        Self {
            center,
            half_extents: [
                half_extents[0].max(0.02),
                half_extents[1].max(0.02),
                half_extents[2].max(0.02),
            ],
            rotation_xyzw: [0.0, sy, 0.0, cy],
        }
    }
}

#[inline]
fn rotate_quat_xyzw(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let [qx, qy, qz, qw] = q;
    let tx = 2.0 * (qy * v[2] - qz * v[1]);
    let ty = 2.0 * (qz * v[0] - qx * v[2]);
    let tz = 2.0 * (qx * v[1] - qy * v[0]);
    [
        v[0] + qw * tx + (qy * tz - qz * ty),
        v[1] + qw * ty + (qz * tx - qx * tz),
        v[2] + qw * tz + (qx * ty - qy * tx),
    ]
}

/// Appends a closed 12-triangle outward-normal mesh for an [`OrientedBoxCollider`] into `positions` / `triangles`.
pub fn append_oriented_box_mesh(
    box_col: &OrientedBoxCollider,
    positions: &mut Vec<[f32; 3]>,
    triangles: &mut Vec<[u32; 3]>,
) {
    let base = positions.len() as u32;
    let [hx, hy, hz] = box_col.half_extents;
    let corners = [
        [-hx, -hy, -hz],
        [hx, -hy, -hz],
        [hx, hy, -hz],
        [-hx, hy, -hz],
        [-hx, -hy, hz],
        [hx, -hy, hz],
        [hx, hy, hz],
        [-hx, hy, hz],
    ];
    for c in corners {
        let r = rotate_quat_xyzw(box_col.rotation_xyzw, c);
        positions.push([
            box_col.center[0] + r[0],
            box_col.center[1] + r[1],
            box_col.center[2] + r[2],
        ]);
    }
    const FACES: [[u32; 3]; 12] = [
        [3, 7, 6], [3, 6, 2], // +Y top
        [0, 1, 5], [0, 5, 4], // -Y bottom
        [4, 5, 6], [4, 6, 7], // +Z front
        [1, 0, 3], [1, 3, 2], // -Z back
        [5, 1, 2], [5, 2, 6], // +X right
        [0, 4, 7], [0, 7, 3], // -X left
    ];
    for [a, b, c] in FACES {
        triangles.push([base + a, base + b, base + c]);
    }
}

/// Appends a terrain heightfield patch sampled over `[min_x..max_x] x [min_z..max_z]` with outward `+Y` normals.
pub fn append_heightfield_patch<F>(
    min_x: f32,
    max_x: f32,
    min_z: f32,
    max_z: f32,
    nx: usize,
    nz: usize,
    height_at: F,
    positions: &mut Vec<[f32; 3]>,
    triangles: &mut Vec<[u32; 3]>,
) where
    F: Fn(f32, f32) -> f32,
{
    let cols = nx.max(2);
    let rows = nz.max(2);
    let base = positions.len() as u32;
    let dx = (max_x - min_x) / ((cols - 1) as f32);
    let dz = (max_z - min_z) / ((rows - 1) as f32);
    for iz in 0..rows {
        let z = min_z + dz * (iz as f32);
        for ix in 0..cols {
            let x = min_x + dx * (ix as f32);
            let y = height_at(x, z);
            positions.push([x, if y.is_finite() { y } else { 0.0 }, z]);
        }
    }
    for iz in 0..(rows - 1) {
        for ix in 0..(cols - 1) {
            let i00 = base + (iz * cols + ix) as u32;
            let i10 = i00 + 1;
            let i01 = base + ((iz + 1) * cols + ix) as u32;
            let i11 = i01 + 1;
            triangles.push([i00, i01, i10]);
            triangles.push([i10, i01, i11]);
        }
    }
}

/// Decodes a binary `.10d` asset via `qualia_core_db::render::compile_10d::decode_10d_mesh`,
/// transforms its triangles into world space, and appends them for `QuadBvh64` cooking.
pub fn append_decoded_10d_mesh(
    raw_10d: &[u8],
    translation: [f64; 3],
    rotation_xyzw: [f64; 4],
    scale: [f64; 3],
    positions: &mut Vec<[f32; 3]>,
    triangles: &mut Vec<[u32; 3]>,
) -> Result<usize, String> {
    let mesh = qualia_core_db::render::compile_10d::decode_10d_mesh(raw_10d)
        .map_err(|e| format!("decode_10d_mesh failed: {e:?}"))?;
    if mesh.positions.is_empty() || mesh.triangles.is_empty() {
        return Err("decoded .10d mesh has zero triangles".into());
    }
    let q = [
        rotation_xyzw[0] as f32,
        rotation_xyzw[1] as f32,
        rotation_xyzw[2] as f32,
        rotation_xyzw[3] as f32,
    ];
    let base = positions.len() as u32;
    for p in &mesh.positions {
        let scaled = [
            p[0] * (scale[0] as f32),
            p[1] * (scale[1] as f32),
            p[2] * (scale[2] as f32),
        ];
        let rot = rotate_quat_xyzw(q, scaled);
        positions.push([
            rot[0] + (translation[0] as f32),
            rot[1] + (translation[1] as f32),
            rot[2] + (translation[2] as f32),
        ]);
    }
    let tri_count = mesh.triangles.len();
    for &[a, b, c] in &mesh.triangles {
        triangles.push([base + a, base + b, base + c]);
    }
    Ok(tri_count)
}

/// Live 3D collision world uniting static `QuadBvh64` trimesh colliders and XPBD dynamic bodies.
pub struct SceneColliderWorld {
    pub positions: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
    pub static_bvh: OwnedStaticTriMeshBvh,
    pub dynamic_bvh: BroadphaseBvh<64>,
    pub dynamic_bodies: Vec<RigidBody3D>,
    pub dynamic_shapes: Vec<ColliderShape3D>,
    pub dynamic_motors: Vec<Motor>,
    pub dynamic_velocities: Vec<[f32; 3]>,
    pub manifolds: Vec<ContactManifold3D>,
    pub manifold_count: usize,
    pub xpbd_config: XpbdSolverConfig,
    pub last_xpbd_contacts: usize,
    pub signature: u64,
    pub patch_center_xz: [f32; 2],
    pub cooked_10d_meshes: usize,
}

impl Default for SceneColliderWorld {
    fn default() -> Self {
        Self::new()
    }
}

impl SceneColliderWorld {
    pub fn new() -> Self {
        Self {
            positions: Vec::new(),
            triangles: Vec::new(),
            static_bvh: OwnedStaticTriMeshBvh::default(),
            dynamic_bvh: BroadphaseBvh::<64>::new(0.15),
            dynamic_bodies: Vec::new(),
            dynamic_shapes: Vec::new(),
            dynamic_motors: Vec::new(),
            dynamic_velocities: Vec::new(),
            manifolds: vec![ContactManifold3D::default(); 64],
            manifold_count: 0,
            xpbd_config: XpbdSolverConfig::default(),
            last_xpbd_contacts: 0,
            signature: 0,
            patch_center_xz: [-22.0, 28.0],
            cooked_10d_meshes: 0,
        }
    }

    /// Rebuilds the 4-wide quantized SAH `QuadBvh64` from raw world-space triangles.
    pub fn rebuild_static_trimesh(&mut self, positions: Vec<[f32; 3]>, triangles: Vec<[u32; 3]>, sig: u64) {
        self.static_bvh =
            OwnedStaticTriMeshBvh::from_mesh(&positions, &triangles, COPLANAR_EDGE_THRESHOLD_RAD);
        self.positions = positions;
        self.triangles = triangles;
        self.signature = sig;
    }

    /// Adds a dynamic XPBD rigid body (capped to 64 active bodies matching `BroadphaseBvh<64>`).
    pub fn push_dynamic_body(&mut self, body: RigidBody3D) -> Option<usize> {
        if self.dynamic_bodies.len() >= 64 {
            return None;
        }
        let idx = self.dynamic_bodies.len();
        let shape = body.collider_shape;
        let motor = body.pose;
        let vel = body.linear_velocity;
        let aabb = shape.world_aabb(&motor);
        self.dynamic_bvh.insert(idx as u32, aabb)?;
        self.dynamic_bodies.push(body);
        self.dynamic_shapes.push(shape);
        self.dynamic_motors.push(motor);
        self.dynamic_velocities.push(vel);
        Some(idx)
    }

    /// Updates kinematic/static vehicle & trailer hulls in `dynamic_bvh` while preserving dynamic XPBD props.
    pub fn sync_dynamic_collider_slots(&mut self, colliders: &[(ColliderShape3D, [f32; 3], [f32; 4])]) {
        let mut preserved_dynamic: Vec<RigidBody3D> = self
            .dynamic_bodies
            .iter()
            .copied()
            .filter(|b| b.inv_mass > 0.0)
            .collect();
        self.dynamic_bvh = BroadphaseBvh::<64>::new(0.12);
        self.dynamic_bodies.clear();
        self.dynamic_shapes.clear();
        self.dynamic_motors.clear();
        self.dynamic_velocities.clear();
        for &(shape, pos, quat_wxyz) in colliders.iter().take(48) {
            let motor = Motor::from_quat_translation(quat_wxyz, pos)
                .unwrap_or_else(|| motor_translate(pos));
            let body = RigidBody3D::new_static(motor, shape);
            let idx = self.dynamic_bodies.len() as u32;
            let _ = self.dynamic_bvh.insert(idx, shape.world_aabb(&motor));
            self.dynamic_bodies.push(body);
            self.dynamic_shapes.push(shape);
            self.dynamic_motors.push(motor);
            self.dynamic_velocities.push([0.0; 3]);
        }
        for body in preserved_dynamic.drain(..).take(64 - self.dynamic_bodies.len()) {
            let _ = self.push_dynamic_body(body);
        }
    }

    /// Queries `dynamic_bvh` for horizontal depenetration of a vertical capsule `(center, radius, half_h)`
    /// against dynamic/kinematic vehicle/trailer cuboids and XPBD bodies (`MAJOR #1`).
    pub fn resolve_dynamic_bvh_depenetration(
        &self,
        center: &mut [f32; 3],
        vel_xz: &mut [f32; 2],
        radius: f32,
        half_height: f32,
    ) -> u32 {
        if self.dynamic_shapes.is_empty() {
            return 0;
        }
        let query_aabb = Aabb3D::from_center_half_extents(
            *center,
            [radius + 0.05, half_height + radius + 0.05, radius + 0.05],
        );
        let mut candidates = [0u32; 32];
        let hit_n = self.dynamic_bvh.overlap_aabb(&query_aabb, &mut candidates);
        let mut contacts = 0u32;
        for &cid in &candidates[..hit_n] {
            let idx = cid as usize;
            let (Some(shape), Some(motor)) = (self.dynamic_shapes.get(idx), self.dynamic_motors.get(idx)) else {
                continue;
            };
            let (q_wxyz, pos) = motor.to_quat_translation();
            let aabb = shape.world_aabb(motor);
            if center[1] - half_height - radius > aabb.max[1] || center[1] + half_height + radius < aabb.min[1] {
                continue;
            }
            let (hx, hz) = match *shape {
                ColliderShape3D::Cuboid { half_extents } => (half_extents[0], half_extents[2]),
                ColliderShape3D::Sphere { radius: sr } => (sr, sr),
                ColliderShape3D::Capsule { radius: cr, .. }
                | ColliderShape3D::Cylinder { radius: cr, .. } => (cr, cr),
                ColliderShape3D::ConvexHull { .. } | ColliderShape3D::SdfAnalytical { .. } => (
                    (aabb.max[0] - aabb.min[0]).max(0.05) * 0.5,
                    (aabb.max[2] - aabb.min[2]).max(0.05) * 0.5,
                ),
            };
            // Rotate delta into collider local XZ using inverse yaw from quaternion.
            let yaw = (2.0 * (q_wxyz[0] * q_wxyz[2] + q_wxyz[1] * q_wxyz[3]))
                .atan2(1.0 - 2.0 * (q_wxyz[2] * q_wxyz[2] + q_wxyz[3] * q_wxyz[3]));
            let (sy, cy) = yaw.sin_cos();
            let dx = center[0] - pos[0];
            let dz = center[2] - pos[2];
            let lx = dx * cy - dz * sy;
            let lz = dx * sy + dz * cy;
            let cx = lx.clamp(-hx, hx);
            let cz = lz.clamp(-hz, hz);
            let rx = lx - cx;
            let rz = lz - cz;
            let dist_sq = rx * rx + rz * rz;
            if dist_sq < radius * radius {
                let (lnx, lnz, pen) = if dist_sq > 1e-8 {
                    let d = dist_sq.sqrt();
                    (rx / d, rz / d, radius - d)
                } else {
                    let px = hx - lx.abs();
                    let pz = hz - lz.abs();
                    if px < pz {
                        (if lx >= 0.0 { 1.0 } else { -1.0 }, 0.0, px + radius)
                    } else {
                        (0.0, if lz >= 0.0 { 1.0 } else { -1.0 }, pz + radius)
                    }
                };
                let wnx = lnx * cy + lnz * sy;
                let wnz = -lnx * sy + lnz * cy;
                let push = pen.min(0.45);
                center[0] += wnx * push;
                center[2] += wnz * push;
                let vn = vel_xz[0] * wnx + vel_xz[1] * wnz;
                if vn < 0.0 {
                    vel_xz[0] -= wnx * vn;
                    vel_xz[1] -= wnz * vn;
                }
                contacts = contacts.saturating_add(1);
            }
        }
        contacts
    }

    /// Steps the XPBD rigid-body solver against the cooked `QuadBvh64` static trimesh.
    pub fn step_xpbd_substep(&mut self, dt_s: f32) -> (usize, usize) {
        if self.dynamic_bodies.is_empty() || dt_s <= 0.0 || !dt_s.is_finite() {
            self.last_xpbd_contacts = 0;
            return (0, 0);
        }
        let static_view = (!self.static_bvh.blocks.is_empty()).then(|| self.static_bvh.as_view());
        let mut joints: [MotorJoint3D; 0] = [];
        let (active, contacts) = step_xpbd_world_with_trimesh(
            &mut self.dynamic_bodies,
            &mut joints,
            &mut self.manifolds,
            &mut self.manifold_count,
            &mut self.dynamic_bvh,
            static_view.as_ref(),
            [0.0, -9.81, 0.0],
            dt_s,
            1,
            &mut self.xpbd_config,
        );
        self.dynamic_shapes.clear();
        self.dynamic_motors.clear();
        self.dynamic_velocities.clear();
        for body in &self.dynamic_bodies {
            self.dynamic_shapes.push(body.collider_shape);
            self.dynamic_motors.push(body.pose);
            self.dynamic_velocities.push(body.linear_velocity);
        }
        self.last_xpbd_contacts = contacts;
        (active, contacts)
    }

    #[inline]
    pub fn static_view(&self) -> Option<StaticTriMeshBvh<'_>> {
        (!self.static_bvh.blocks.is_empty()).then(|| self.static_bvh.as_view())
    }

    #[inline]
    pub fn raycast_static(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
        max_toi: f32,
    ) -> Option<(u32, f32, [f32; 3])> {
        self.static_view()?.raycast(origin, dir, max_toi)
    }

    #[inline]
    pub fn cast_capsule_static(
        &self,
        center: [f32; 3],
        radius: f32,
        half_height: f32,
        dir: [f32; 3],
        max_dist: f32,
    ) -> Option<ShapeCastHit3D> {
        self.static_view()?
            .cast_capsule(center, radius, half_height, dir, max_dist)
    }

    #[inline]
    pub fn static_triangle_count(&self) -> usize {
        self.triangles.len()
    }

    #[inline]
    pub fn bvh_node_count(&self) -> usize {
        self.static_bvh.nodes.len()
    }

    #[inline]
    pub fn bvh_block_count(&self) -> usize {
        self.static_bvh.blocks.len()
    }
}
