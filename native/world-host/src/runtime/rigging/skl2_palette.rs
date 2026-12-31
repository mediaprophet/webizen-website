// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Shared `4,096`-joint `SKL2` GPU bone-palette allocator, WebGPU SSBO / WebGL2 `RGBA32F`
//! texel packer, and live PGA dual-quaternion multi-actor stepper (`REQ-RIG-01`).

use qualia_core_db::container_10d::skeletal_section::{
    KinematicSolverRegime, SkeletalSectionPayload, Skl2JointDescriptorV2, SwingTwistConeLimits,
    SKL2_NONE_INDEX,
};
use qualia_core_db::q_hash;
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
use qualia_core_db::render::portal::slot_residency::skl2_runtime::compute_rest_world_joint_positions;
#[cfg(not(all(target_arch = "wasm32", feature = "qualia-runtime")))]
#[path = "skl2_rest_native.rs"]
mod skl2_rest_native;
#[cfg(not(all(target_arch = "wasm32", feature = "qualia-runtime")))]
use skl2_rest_native::compute_rest_world_joint_positions;
use qualia_core_db::render::skeletal::{GpuSkinMotor32, Motor};
use serde::{Deserialize, Serialize};

/// Minimum required simultaneous GPU skinning palette joint capacity (`REQ-RIG-01`, unified WebGPU/WebGL2).
pub const MIN_SKIN_PALETTE_JOINTS: usize = 4_096;
/// Maximum GPU skinning palette joint capacity (matches `PortalGpu` SSBO & 256×32 dual-quat / 256×64 mat4).
pub const MAX_SKIN_PALETTE_JOINTS: usize = 4_096;
/// WebGL2 `RGBA32F` bone palette texture width (2 texels per `GpuSkinMotor32` -> 4,096 joints).
pub const BONE_PALETTE_TEX_WIDTH: u32 = 256;
/// WebGL2 `RGBA32F` bone palette texture height.
pub const BONE_PALETTE_TEX_HEIGHT: u32 = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Skl2PaletteBackend {
    WebGpuStorageBuffer,
    WebGl2Rgba32fTexture,
}

impl Skl2PaletteBackend {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::WebGpuStorageBuffer => "webgpu_storage_buffer",
            Self::WebGl2Rgba32fTexture => "webgl2_rgba32f_texture",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skl2PalettePlan {
    pub joint_capacity: u32,
    pub backend: Skl2PaletteBackend,
    pub byte_len: u64,
    pub tex_width: u32,
    pub tex_height: u32,
}

impl Skl2PalettePlan {
    /// Selects a `>= 2,048`-joint GPU palette backing (`WebGpuStorageBuffer` or `WebGl2Rgba32fTexture`),
    /// failing closed instead of silently degrading to CPU vertex skinning.
    pub fn for_limits(
        requested_joints: usize,
        max_storage_buffer_binding_size: u64,
        max_texture_dimension_2d: u32,
    ) -> Result<Self, String> {
        let target = requested_joints.max(MIN_SKIN_PALETTE_JOINTS);
        if target > MAX_SKIN_PALETTE_JOINTS {
            return Err(format!(
                "requested {target} SKL2 joints exceeds GPU palette cap {MAX_SKIN_PALETTE_JOINTS}"
            ));
        }
        let motor_bytes = std::mem::size_of::<GpuSkinMotor32>() as u64;
        if max_storage_buffer_binding_size > 0 {
            let needed = (target as u64).saturating_mul(motor_bytes);
            if needed > max_storage_buffer_binding_size {
                return Err(format!(
                    "maxStorageBufferBindingSize ({max_storage_buffer_binding_size} B) < {needed} B for {target} joints; refusing silent CPU skinning fallback"
                ));
            }
            let cap = ((max_storage_buffer_binding_size / motor_bytes) as usize)
                .min(MAX_SKIN_PALETTE_JOINTS)
                .max(target);
            let alloc = target.next_power_of_two().min(cap).max(target);
            return Ok(Self {
                joint_capacity: alloc as u32,
                backend: Skl2PaletteBackend::WebGpuStorageBuffer,
                byte_len: (alloc as u64) * motor_bytes,
                tex_width: 0,
                tex_height: 0,
            });
        }
        if max_texture_dimension_2d < BONE_PALETTE_TEX_WIDTH {
            return Err(format!(
                "maxTextureDimension2D ({max_texture_dimension_2d}) < {BONE_PALETTE_TEX_WIDTH} for WebGL2 RGBA32F bone palette"
            ));
        }
        let cap = (BONE_PALETTE_TEX_WIDTH as usize * BONE_PALETTE_TEX_HEIGHT as usize) / 2;
        if target > cap {
            return Err(format!(
                "requested {target} joints exceeds WebGL2 RGBA32F capacity {cap}"
            ));
        }
        Ok(Self {
            joint_capacity: cap as u32,
            backend: Skl2PaletteBackend::WebGl2Rgba32fTexture,
            byte_len: (BONE_PALETTE_TEX_WIDTH as u64) * (BONE_PALETTE_TEX_HEIGHT as u64) * 16,
            tex_width: BONE_PALETTE_TEX_WIDTH,
            tex_height: BONE_PALETTE_TEX_HEIGHT,
        })
    }
}

/// Compute texel coordinates `(r_coord, d_coord)` for `joint_index` inside an `RGBA32F` bone palette.
#[inline]
pub fn bone_palette_texel_coords(joint_index: u32, tex_width: u32) -> ([u32; 2], [u32; 2]) {
    let w = tex_width.max(1);
    let t0 = joint_index.saturating_mul(2);
    let t1 = t0.saturating_add(1);
    ([t0 % w, t0 / w], [t1 % w, t1 / w])
}

/// Pack GPU dual-quaternion motors into a WebGL2 `RGBA32F` texture (`2` texels per joint: `r` then `d`).
pub fn pack_bone_palette_rgba32f(
    motors: &[GpuSkinMotor32],
    tex_width: u32,
    tex_height: u32,
) -> Result<Vec<[f32; 4]>, String> {
    let total = (tex_width as usize)
        .checked_mul(tex_height as usize)
        .ok_or_else(|| "RGBA32F bone palette texture size overflow".to_string())?;
    let max_joints = total / 2;
    if motors.len() > max_joints {
        return Err(format!(
            "cannot pack {} joints into {tex_width}x{tex_height} RGBA32F bone palette (max {max_joints})",
            motors.len()
        ));
    }
    let mut texels = vec![[0.0f32; 4]; total];
    for j in 0..max_joints {
        let m = motors.get(j).copied().unwrap_or_else(GpuSkinMotor32::identity);
        let (c0, c1) = bone_palette_texel_coords(j as u32, tex_width);
        texels[(c0[1] * tex_width + c0[0]) as usize] = m.r;
        texels[(c1[1] * tex_width + c1[0]) as usize] = m.d;
    }
    Ok(texels)
}

fn is_humanoid_joint_id(joint_id: u64) -> bool {
    webizen_kinematics::character::SKL2_REST_JOINTS
        .iter()
        .any(|spec| q_hash(spec.name) == joint_id)
}

/// Match `joint_id` against canonical 28-joint `SKL2_REST_JOINTS` (`webizen-kinematics`) so
/// humanoids keep true anatomical rest offsets (`legs -Y`, `arms ±X`, `spine +Y`) instead of
/// stacking every bone straight along `+Y`. Non-humanoid chains fall back to `(0, bone_length_m, 0)`.
fn anatomical_rest_local(joint_id: u64, bone_length_m: f32) -> [f64; 3] {
    for spec in webizen_kinematics::character::SKL2_REST_JOINTS {
        if q_hash(spec.name) == joint_id {
            return [
                f64::from(spec.rest_local_m[0]),
                f64::from(spec.rest_local_m[1]),
                f64::from(spec.rest_local_m[2]),
            ];
        }
    }
    [0.0, f64::from(bone_length_m.max(0.05)), 0.0]
}

#[derive(Clone, Debug)]
pub struct Skl2ActorSlotRecord {
    pub actor_id: String,
    pub species_slug: String,
    pub joint_offset: u16,
    pub joint_count: u16,
    pub payload: SkeletalSectionPayload,
    pub rest_local: Vec<[f64; 3]>,
    pub rest_world: Vec<Motor>,
    pub inv_bind: Vec<Motor>,
    pub elapsed_s: f64,
    pub phase_seed: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Skl2RiggingTelemetry {
    pub gpu_skinning_active: bool,
    pub cpu_skinning_fallback: bool,
    pub palette_backend: String,
    pub palette_joint_capacity: u32,
    pub palette_tex_dims: [u32; 2],
    pub active_skl2_actors: u32,
    pub active_skl2_joints: u32,
    pub palette_uploads: u64,
    pub cpu_uploaded_vertices: u64,
    pub explorer_ik_joints_bound: u8,
    pub explorer_ik_total_joints: u8,
    pub explorer_pelvis_drop_m: f32,
    pub explorer_head_reset_clean: bool,
    pub explorer_head_euler_rad: [f32; 3],
    pub explorer_overridden_joints_active: u8,
    pub explorer_vehicle_exit_resets: u64,
    pub max_bone_stretch: f32,
}

impl Default for Skl2RiggingTelemetry {
    fn default() -> Self {
        Self {
            gpu_skinning_active: true,
            cpu_skinning_fallback: false,
            palette_backend: Skl2PaletteBackend::WebGpuStorageBuffer.as_str().into(),
            palette_joint_capacity: MAX_SKIN_PALETTE_JOINTS as u32,
            palette_tex_dims: [0, 0],
            active_skl2_actors: 0,
            active_skl2_joints: 0,
            palette_uploads: 0,
            cpu_uploaded_vertices: 0,
            explorer_ik_joints_bound: 13,
            explorer_ik_total_joints: 13,
            explorer_pelvis_drop_m: 0.0,
            explorer_head_reset_clean: true,
            explorer_head_euler_rad: [0.0; 3],
            explorer_overridden_joints_active: 0,
            explorer_vehicle_exit_resets: 0,
            max_bone_stretch: 1.0,
        }
    }
}

/// Shared multi-actor GPU `SKL2` bone palette (`>= 2,048` joints, up to `4,096` joints).
pub struct Skl2GpuPaletteRegistry {
    plan: Skl2PalettePlan,
    motors: Vec<GpuSkinMotor32>,
    actors: Vec<Skl2ActorSlotRecord>,
    next_joint_cursor: u16,
    palette_uploads: u64,
    last_max_bone_stretch: f32,
}

impl Default for Skl2GpuPaletteRegistry {
    fn default() -> Self {
        Self::new(
            Skl2PalettePlan::for_limits(MIN_SKIN_PALETTE_JOINTS, 1 << 24, 4_096)
                .expect("default WebGPU palette plan"),
        )
    }
}

impl Skl2GpuPaletteRegistry {
    pub fn new(plan: Skl2PalettePlan) -> Self {
        Self {
            motors: vec![GpuSkinMotor32::identity(); plan.joint_capacity as usize],
            plan,
            actors: Vec::new(),
            next_joint_cursor: 0,
            palette_uploads: 0,
            last_max_bone_stretch: 1.0,
        }
    }

    pub fn plan(&self) -> Skl2PalettePlan { self.plan }
    pub fn motors(&self) -> &[GpuSkinMotor32] { &self.motors }
    pub fn actor_count(&self) -> usize { self.actors.len() }
    pub fn active_joint_count(&self) -> usize { self.next_joint_cursor as usize }

    pub fn clear(&mut self) {
        self.actors.clear();
        self.next_joint_cursor = 0;
        self.motors.fill(GpuSkinMotor32::identity());
    }

    /// Returns the anatomical `rest_world` motors for a registered actor (if present).
    pub fn actor_rest_world(&self, actor_id: &str) -> Option<&[Motor]> {
        self.actors
            .iter()
            .find(|a| a.actor_id == actor_id)
            .map(|a| a.rest_world.as_slice())
    }

    /// Registers a validated `SKL2` actor without mesh positions (delegates to [`Self::register_actor_with_mesh`]).
    pub fn register_actor(
        &mut self,
        actor_id: impl Into<String>,
        species_slug: impl Into<String>,
        payload: SkeletalSectionPayload,
    ) -> Result<u16, String> {
        self.register_actor_with_mesh(actor_id, species_slug, payload, &[], &[])
    }

    /// Registers a validated `SKL2` actor using upstream landmark-resolved rest positions
    /// (`compute_rest_world_joint_positions`) for non-humanoid fauna & landmark-pinned rigs,
    /// while preserving canonical humanoid `SKL2_REST_JOINTS` offsets where unpinned.
    pub fn register_actor_with_mesh(
        &mut self,
        actor_id: impl Into<String>,
        species_slug: impl Into<String>,
        payload: SkeletalSectionPayload,
        positions: &[[f32; 3]],
        triangles: &[[u32; 3]],
    ) -> Result<u16, String> {
        let jc = payload.joints.len();
        if jc == 0 {
            return Err("SKL2 payload has zero joints".into());
        }
        let offset = self.next_joint_cursor;
        let end = (offset as usize).saturating_add(jc);
        if end > self.plan.joint_capacity as usize {
            return Err(format!(
                "SKL2 GPU palette full ({end} > {}); refusing silent CPU skinning fallback",
                self.plan.joint_capacity
            ));
        }
        let computed_world = compute_rest_world_joint_positions(&payload, positions, triangles);
        let is_humanoid = payload.joints.iter().any(|j| is_humanoid_joint_id(j.joint_id));
        let mut rest_local = Vec::with_capacity(jc);
        let mut rest_world = vec![Motor::identity(); jc];
        let mut inv_bind = vec![Motor::identity(); jc];
        let mut resolved_pos = vec![[0.0f64; 3]; jc];
        for (i, j) in payload.joints.iter().enumerate() {
            let has_landmark_pin = payload
                .landmarks
                .iter()
                .any(|lm| usize::from(lm.attached_joint) == i);
            let parent_idx = (j.parent_index != SKL2_NONE_INDEX && usize::from(j.parent_index) < i)
                .then_some(usize::from(j.parent_index));
            let loc_xyz = if is_humanoid && !has_landmark_pin {
                anatomical_rest_local(j.joint_id, j.bone_length_m)
            } else if let Some(pi) = parent_idx {
                let target = computed_world[i];
                let parent_w = resolved_pos[pi];
                [
                    target[0] - parent_w[0],
                    target[1] - parent_w[1],
                    target[2] - parent_w[2],
                ]
            } else {
                computed_world[i]
            };
            rest_local.push(loc_xyz);
            let local = Motor::from_translation(loc_xyz[0], loc_xyz[1], loc_xyz[2]);
            rest_world[i] = if let Some(pi) = parent_idx {
                rest_world[pi].mul(&local).normalize()
            } else {
                local
            };
            resolved_pos[i] = rest_world[i].transform_point([0.0, 0.0, 0.0]);
            inv_bind[i] = rest_world[i].conjugate().normalize();
        }
        let id = actor_id.into();
        let phase_seed = (q_hash(&id) % 1024) as f64 * (std::f64::consts::TAU / 1024.0);
        self.actors.push(Skl2ActorSlotRecord {
            actor_id: id,
            species_slug: species_slug.into(),
            joint_offset: offset,
            joint_count: jc as u16,
            payload,
            rest_local,
            rest_world,
            inv_bind,
            elapsed_s: 0.0,
            phase_seed,
        });
        self.next_joint_cursor = end as u16;
        Ok(offset)
    }

    /// Steps every registered `SKL2` actor with coherent posture/gait phases, rotating strictly
    /// around each joint's true 3D rest pivot so bone-length stretch stays `<= 1.02x` (`1.000x` rigid).
    pub fn step_all(&mut self, dt_s: f64) -> usize {
        let step_dt = if dt_s.is_finite() { dt_s.clamp(0.0, 0.05) } else { 0.0 };
        let mut updated_joints = 0usize;
        let mut max_stretch = 1.0_f64;
        for actor in &mut self.actors {
            actor.elapsed_s += step_dt;
            let jc = actor.payload.joints.len();
            let mut world = vec![Motor::identity(); jc];
            let mut depths = vec![0u16; jc];
            let at_rest = actor.elapsed_s <= 0.0;
            for (i, j) in actor.payload.joints.iter().enumerate() {
                let parent_idx = (j.parent_index != SKL2_NONE_INDEX && usize::from(j.parent_index) < i)
                    .then_some(usize::from(j.parent_index));
                let depth = parent_idx.map_or(0, |pi| depths[pi].saturating_add(1));
                depths[i] = depth;
                let loc_xyz = actor.rest_local[i];
                let local = if at_rest {
                    Motor::from_translation(loc_xyz[0], loc_xyz[1], loc_xyz[2])
                } else {
                    let max_swing = f64::from(j.swing_twist.swing_z_rad.clamp(0.08, 0.95)).min(0.32);
                    let theta = if parent_idx.is_none() {
                        (actor.elapsed_s * 1.6 + actor.phase_seed).sin() * (max_swing * 0.18)
                    } else if matches!(
                        KinematicSolverRegime::from_u8(j.solver_regime),
                        Ok(KinematicSolverRegime::CosseratRodContinuum)
                    ) {
                        (actor.elapsed_s * 2.4 + actor.phase_seed - f64::from(depth) * 0.18).sin()
                            * (max_swing * 0.35)
                    } else {
                        let stride_sign = if (depth & 1) == 0 { 1.0 } else { -1.0 };
                        (actor.elapsed_s * 1.85 + actor.phase_seed + f64::from(depth) * 0.10).sin()
                            * (stride_sign * max_swing * 0.30)
                    };
                    let (s, c) = (0.5 * theta).sin_cos();
                    let q = [c, 0.0, 0.0, s];
                    Motor::from_translation(loc_xyz[0], loc_xyz[1], loc_xyz[2])
                        .mul(&Motor::from_rotation_translation(q, [0.0, 0.0, 0.0]))
                        .normalize()
                };
                world[i] = if let Some(pi) = parent_idx {
                    world[pi].mul(&local).normalize()
                } else {
                    local
                };
                if let Some(pi) = parent_idx {
                    let rest_len = (loc_xyz[0] * loc_xyz[0] + loc_xyz[1] * loc_xyz[1] + loc_xyz[2] * loc_xyz[2]).sqrt();
                    if rest_len > 1e-4 {
                        let pw = world[pi].transform_point([0.0, 0.0, 0.0]);
                        let cw = world[i].transform_point([0.0, 0.0, 0.0]);
                        let dx = cw[0] - pw[0];
                        let dy = cw[1] - pw[1];
                        let dz = cw[2] - pw[2];
                        let live_len = (dx * dx + dy * dy + dz * dz).sqrt();
                        max_stretch = max_stretch.max(live_len / rest_len);
                    }
                }
                let skin = world[i].mul(&actor.inv_bind[i]).normalize();
                let slot_idx = usize::from(actor.joint_offset) + i;
                if slot_idx < self.motors.len() {
                    self.motors[slot_idx] = GpuSkinMotor32::from_motor(&skin);
                    updated_joints += 1;
                }
            }
        }
        if updated_joints > 0 {
            self.palette_uploads = self.palette_uploads.saturating_add(1);
            self.last_max_bone_stretch = max_stretch as f32;
        }
        updated_joints
    }

    /// Pack the active palette into a WebGL2 `RGBA32F` texel buffer (`256×32`).
    pub fn pack_webgl2_rgba32f(&self) -> Result<Vec<[f32; 4]>, String> {
        let (w, h) = if self.plan.tex_width > 0 && self.plan.tex_height > 0 {
            (self.plan.tex_width, self.plan.tex_height)
        } else {
            (BONE_PALETTE_TEX_WIDTH, BONE_PALETTE_TEX_HEIGHT)
        };
        pack_bone_palette_rgba32f(&self.motors, w, h)
    }

    pub fn telemetry_snapshot(&self) -> Skl2RiggingTelemetry {
        Skl2RiggingTelemetry {
            gpu_skinning_active: true,
            cpu_skinning_fallback: false,
            palette_backend: self.plan.backend.as_str().into(),
            palette_joint_capacity: self.plan.joint_capacity,
            palette_tex_dims: [self.plan.tex_width, self.plan.tex_height],
            active_skl2_actors: self.actors.len() as u32,
            active_skl2_joints: self.next_joint_cursor as u32,
            palette_uploads: self.palette_uploads,
            cpu_uploaded_vertices: 0,
            max_bone_stretch: self.last_max_bone_stretch,
            ..Skl2RiggingTelemetry::default()
        }
    }
}

/// Build a canonical CRC-32C-sealed `SKL2` articulated fauna payload combining Regime I DCA limbs
/// with Regime II `CosseratRodContinuum` tail segments.
pub fn build_canonical_skl2_payload(seed_tag: &str, joint_count: usize) -> SkeletalSectionPayload {
    let n = joint_count.clamp(4, 64);
    let limits = SwingTwistConeLimits::symmetric(0.58, 0.32);
    let mut joints = Vec::with_capacity(n);
    for i in 0..n {
        let parent = if i == 0 {
            SKL2_NONE_INDEX
        } else if i <= 6 || i % 4 != 0 {
            (i - 1) as u16
        } else {
            0
        };
        let regime = if i >= n.saturating_sub(4) {
            KinematicSolverRegime::CosseratRodContinuum
        } else {
            KinematicSolverRegime::ArticulatedRigidBodyDca
        };
        let jid = q_hash(&format!("{seed_tag}:joint:{i}"));
        let len = if i == 0 { 0.45 } else { 0.16 + ((i % 3) as f32) * 0.04 };
        let mass = if i == 0 { 8.5 } else { 0.85 };
        joints.push(Skl2JointDescriptorV2::new(
            jid, parent, limits, regime, 260.0, 0.34, len, mass, 0, 1, 240,
        ));
    }
    SkeletalSectionPayload::new(joints)
}
