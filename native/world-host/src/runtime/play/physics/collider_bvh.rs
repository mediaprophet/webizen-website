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
    pub fn from_aabb(min: [f32; 3], max: [f32; 3]) -> Option<Self> {
        let hx = 0.5 * (max[0] - min[0]);
        let hy = 0.5 * (max[1] - min[1]);
        let hz = 0.5 * (max[2] - min[2]);
        if !hx.is_finite() || !hy.is_finite() || !hz.is_finite() || hx <= 1e-3 || hy <= 1e-3 || hz <= 1e-3
        {
            return None;
        }
        Some(Self {
            center: [0.5 * (min[0] + max[0]), 0.5 * (min[1] + max[1]), 0.5 * (min[2] + max[2])],
            half_extents: [hx, hy, hz],
            rotation_xyzw: [0.0, 0.0, 0.0, 1.0],
        })
    }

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
        [-hx, -hy, -hz], // 0
        [hx, -hy, -hz],  // 1
        [hx, hy, -hz],   // 2
        [-hx, hy, -hz],  // 3
        [-hx, -hy, hz],  // 4
        [hx, -hy, hz],   // 5
        [hx, hy, hz],    // 6
        [-hx, hy, hz],   // 7
    ];
    for c in corners {
        let r = rotate_quat_xyzw(box_col.rotation_xyzw, c);
        positions.push([
            box_col.center[0] + r[0],
            box_col.center[1] + r[1],
            box_col.center[2] + r[2],
        ]);
    }
    // Counter-clockwise outward-facing winding (right-handed Y-up)
    const FACES: [[u32; 3]; 12] = [
        // +Y top (normal [0, +1, 0])
        [3, 7, 6],
        [3, 6, 2],
        // -Y bottom (normal [0, -1, 0])
        [0, 1, 5],
        [0, 5, 4],
        // +Z front (normal [0, 0, +1])
        [4, 5, 6],
        [4, 6, 7],
        // -Z back (normal [0, 0, -1])
        [1, 0, 3],
        [1, 3, 2],
        // +X right (normal [+1, 0, 0])
        [5, 1, 2],
        [5, 2, 6],
        // -X left (normal [-1, 0, 0])
        [0, 4, 7],
        [0, 7, 3],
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
            // e1 = (0, dy, +dz), e2 = (+dx, dy, 0) => cross(e1, e2) = (..., +dx*dz, ...) -> +Y normal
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

    /// Updates or registers a kinematic/static collider box (e.g. parked vehicle / trailer hull) in `dynamic_bvh`.
    pub fn sync_dynamic_collider_slots(&mut self, colliders: &[(ColliderShape3D, [f32; 3], [f32; 4])]) {
        self.dynamic_bvh = BroadphaseBvh::<64>::new(0.12);
        self.dynamic_bodies.clear();
        self.dynamic_shapes.clear();
        self.dynamic_motors.clear();
        self.dynamic_velocities.clear();
        for (idx, &(shape, pos, quat_wxyz)) in colliders.iter().take(64).enumerate() {
            let motor = Motor::from_quat_translation(quat_wxyz, pos)
                .unwrap_or_else(|| motor_translate(pos));
            let body = RigidBody3D::new_static(motor, shape);
            let _ = self.dynamic_bvh.insert(idx as u32, shape.world_aabb(&motor));
            self.dynamic_bodies.push(body);
            self.dynamic_shapes.push(shape);
            self.dynamic_motors.push(motor);
            self.dynamic_velocities.push([0.0; 3]);
        }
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

    /// Front-to-back 4-wide SIMD raycast against `QuadBvh64` returning `(tri_id, toi, unit_normal)`.
    #[inline]
    pub fn raycast_static(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
        max_toi: f32,
    ) -> Option<(u32, f32, [f32; 3])> {
        self.static_view()?.raycast(origin, dir, max_toi)
    }

    /// Sweeps a vertical capsule against `QuadBvh64` static geometry.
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

    /// Query world AABB overlap count against `QuadBvh64` (useful for spatial probes & telemetry).
    pub fn count_overlapping_blocks(&self, aabb: &Aabb3D) -> usize {
        let Some(view) = self.static_view() else {
            return 0;
        };
        let mut hits = 0usize;
        view.visit_aabb_blocks(aabb, |_| hits += 1);
        hits
    }
}
