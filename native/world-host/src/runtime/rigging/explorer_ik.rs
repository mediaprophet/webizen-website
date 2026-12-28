// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! 13/13 Explorer IK solver with `quad_bvh64` foot/toe ground raycasts, `pelvis_root` hip drop
//! on slopes, and complete vehicle-exit joint reset including `head` (`REQ-RIG-02`).

use etalon_sim::physics3d::xpbd_solver::StaticTriMeshBvh;
use qualia_core_db::render::skeletal::Motor;
use webizen_kinematics::character::{
    evaluate_character_pose_with_phases, joint, CharacterPose, CharacterPoseState,
    SKL2_REST_JOINTS, STANDING_HIP_HEIGHT_M,
};

/// Canonical 13 Explorer IK joint indices bound on foot & on slopes (`REQ-RIG-02`).
pub const EXPLORER_IK_JOINTS: [usize; 13] = [
    joint::PELVIS_ROOT, joint::SPINE_LUMBAR, joint::SPINE_THORACIC, joint::RIBCAGE_STERNUM,
    joint::HEAD, joint::HIP_L, joint::KNEE_L, joint::ANKLE_L, joint::TOE_L,
    joint::HIP_R, joint::KNEE_R, joint::ANKLE_R, joint::TOE_R,
];

/// All 26 potentially overridden Explorer joints reset to `Motor::identity()` on vehicle exit
/// (explicitly covering all 13 canonical IK joints including `pelvis_root` and `head`, plus
/// seated steering-wheel arms, clavicles, wrists, hands, cervical spine, neck, and jaw).
pub const VEHICLE_EXIT_RESET_JOINTS: [&str; 26] = [
    "pelvis_root", "spine_lumbar", "spine_thoracic", "spine_cervical", "neck", "head", "jaw",
    "ribcage_sternum", "clavicle_l", "shoulder_l", "elbow_l", "wrist_l", "hand_l",
    "clavicle_r", "shoulder_r", "elbow_r", "wrist_r", "hand_r",
    "hip_l", "knee_l", "ankle_l", "toe_l", "hip_r", "knee_r", "ankle_r", "toe_r",
];

const FOOT_STANCE_HALF_WIDTH_M: f32 = 0.105;
const HEEL_TO_TOE_LENGTH_M: f32 = 0.145;
const RAYCAST_ABOVE_M: f32 = 1.25;
const RAYCAST_MAX_TOI_M: f32 = 3.50;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FootGroundContact {
    pub heel_y_m: f32,
    pub toe_y_m: f32,
    pub normal: [f32; 3],
    pub foot_pitch_rad: f32,
    pub toe_roll_rad: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FootContactPair {
    pub left: FootGroundContact,
    pub right: FootGroundContact,
    pub slope_rad: f32,
    pub used_quad_bvh64: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExplorerJointDelta {
    pub joint_index: usize,
    pub joint_name: &'static str,
    pub euler_rad: [f32; 3],
    pub translation_m: [f64; 3],
    pub motor: Motor,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExplorerIkSolution {
    pub state: CharacterPoseState,
    pub joints: [ExplorerJointDelta; 13],
    pub pelvis_drop_m: f32,
    pub slope_rad: f32,
    pub left_foot_y_m: f32,
    pub right_foot_y_m: f32,
    pub used_quad_bvh64: bool,
    pub gait_phase_rad: f32,
    pub breath_phase_rad: f32,
}

/// Convert local joint Euler `[pitch, yaw, roll]` (radians) + translation into a normalized PGA `Motor`.
#[inline]
pub fn euler_pitch_yaw_roll_to_motor(rot_rad: [f32; 3], trans_m: [f64; 3]) -> Motor {
    let hp = 0.5 * (if rot_rad[0].is_finite() { rot_rad[0] as f64 } else { 0.0 });
    let hy = 0.5 * (if rot_rad[1].is_finite() { rot_rad[1] as f64 } else { 0.0 });
    let hr = 0.5 * (if rot_rad[2].is_finite() { rot_rad[2] as f64 } else { 0.0 });
    let (sp, cp) = hp.sin_cos();
    let (sy, cy) = hy.sin_cos();
    let (sr, cr) = hr.sin_cos();
    let rw = cy * cp * cr + sy * sp * sr;
    let rx = cy * sp * cr + sy * cp * sr;
    let ry = sy * cp * cr - cy * sp * sr;
    let rz = cy * cp * sr - sy * sp * cr;
    Motor::from_rotation_translation([rw, rx, ry, rz], trans_m)
}

fn sample_downward_ray<F: Fn(f64, f64) -> (f64, [f32; 3])>(
    x: f32,
    origin_y: f32,
    z: f32,
    bvh: Option<&StaticTriMeshBvh<'_>>,
    fallback: &F,
) -> (f32, [f32; 3], bool) {
    if let Some(tree) = bvh {
        if let Some((_, toi, n)) = tree.raycast([x, origin_y, z], [0.0, -1.0, 0.0], RAYCAST_MAX_TOI_M) {
            let norm = if n[1] < 0.0 { [-n[0], -n[1], -n[2]] } else { n };
            return (origin_y - toi, norm, true);
        }
    }
    let (h, n) = fallback(x as f64, z as f64);
    (h as f32, n, false)
}

/// Cast 4 downward rays (`left_heel`, `left_toe`, `right_heel`, `right_toe`) against `quad_bvh64`
/// (`StaticTriMeshBvh`) with fallback to the active live terrain surface.
pub fn raycast_feet_on_bvh<F: Fn(f64, f64) -> (f64, [f32; 3])>(
    pos_xyz: [f64; 3],
    facing_yaw_rad: f64,
    bvh: Option<&StaticTriMeshBvh<'_>>,
    fallback_surface: F,
) -> FootContactPair {
    let (fwd_x, fwd_z) = (facing_yaw_rad.sin() as f32, facing_yaw_rad.cos() as f32);
    let (right_x, right_z) = (facing_yaw_rad.cos() as f32, -facing_yaw_rad.sin() as f32);
    let (bx, ray_y, bz) = (pos_xyz[0] as f32, pos_xyz[1] as f32 + RAYCAST_ABOVE_M, pos_xyz[2] as f32);
    let (lx, lz) = (bx + right_x * FOOT_STANCE_HALF_WIDTH_M, bz + right_z * FOOT_STANCE_HALF_WIDTH_M);
    let (rx, rz) = (bx - right_x * FOOT_STANCE_HALF_WIDTH_M, bz - right_z * FOOT_STANCE_HALF_WIDTH_M);

    let (lh_y, lh_n, b0) = sample_downward_ray(lx, ray_y, lz, bvh, &fallback_surface);
    let (lt_y, _, b1) = sample_downward_ray(
        lx + fwd_x * HEEL_TO_TOE_LENGTH_M, ray_y, lz + fwd_z * HEEL_TO_TOE_LENGTH_M, bvh, &fallback_surface,
    );
    let (rh_y, rh_n, b2) = sample_downward_ray(rx, ray_y, rz, bvh, &fallback_surface);
    let (rt_y, _, b3) = sample_downward_ray(
        rx + fwd_x * HEEL_TO_TOE_LENGTH_M, ray_y, rz + fwd_z * HEEL_TO_TOE_LENGTH_M, bvh, &fallback_surface,
    );

    let left_pitch = ((lt_y - lh_y) / HEEL_TO_TOE_LENGTH_M).atan().clamp(-0.52, 0.52);
    let right_pitch = ((rt_y - rh_y) / HEEL_TO_TOE_LENGTH_M).atan().clamp(-0.52, 0.52);
    let left_roll = (lh_n[0] * right_x + lh_n[2] * right_z).clamp(-0.35, 0.35);
    let right_roll = (rh_n[0] * right_x + rh_n[2] * right_z).clamp(-0.35, 0.35);

    let avg_ny = (0.5 * (lh_n[1] + rh_n[1])).max(0.2);
    let avg_nx = 0.5 * (lh_n[0] + rh_n[0]);
    let avg_nz = 0.5 * (lh_n[2] + rh_n[2]);
    let slope_fwd = (-(avg_nx * fwd_x + avg_nz * fwd_z) / avg_ny).atan();
    let slope_lat = ((lh_y - rh_y) / (2.0 * FOOT_STANCE_HALF_WIDTH_M)).atan();
    let slope_rad = (if slope_fwd.abs() >= slope_lat.abs() { slope_fwd } else { slope_lat })
        .clamp(-0.75, 0.75);

    FootContactPair {
        left: FootGroundContact {
            heel_y_m: lh_y, toe_y_m: lt_y, normal: lh_n,
            foot_pitch_rad: left_pitch, toe_roll_rad: left_roll,
        },
        right: FootGroundContact {
            heel_y_m: rh_y, toe_y_m: rt_y, normal: rh_n,
            foot_pitch_rad: right_pitch, toe_roll_rad: right_roll,
        },
        slope_rad,
        used_quad_bvh64: b0 || b1 || b2 || b3,
    }
}

/// Evaluate all 13 canonical Explorer IK joints (`pelvis_root` hip drop, spine, ribcage, `head`,
/// bilateral hips/knees/ankles/toes) aligned to raycasted foot/toe surface contacts.
#[allow(clippy::too_many_arguments)]
pub fn solve_explorer_13_joint_ik(
    state: CharacterPoseState,
    contacts: FootContactPair,
    dt_s: f32,
    reduced_motion: bool,
    gait_phase_in: f32,
    breath_phase_in: f32,
    blend_alpha: f32,
) -> ExplorerIkSolution {
    let alpha = blend_alpha.clamp(0.0, 1.0);
    let pose = evaluate_character_pose_with_phases(
        state, contacts.left.heel_y_m, contacts.right.heel_y_m, contacts.slope_rad,
        0.0, dt_s, reduced_motion, gait_phase_in, breath_phase_in,
    );
    let pelvis_drop_m = (pose.pelvis_offset_m[1] - STANDING_HIP_HEIGHT_M) * alpha;
    let joints = EXPLORER_IK_JOINTS.map(|j_idx| {
        let mut rot = pose.joints[j_idx].rotation_rad;
        match j_idx {
            joint::ANKLE_L => {
                rot[0] = (rot[0] + contacts.left.foot_pitch_rad * 0.65).clamp(-0.62, 0.62);
                rot[2] = (rot[2] + contacts.left.toe_roll_rad * 0.45).clamp(-0.35, 0.35);
            }
            joint::TOE_L => rot[0] = (rot[0] + contacts.left.foot_pitch_rad * 0.35).clamp(-0.55, 0.55),
            joint::ANKLE_R => {
                rot[0] = (rot[0] + contacts.right.foot_pitch_rad * 0.65).clamp(-0.62, 0.62);
                rot[2] = (rot[2] + contacts.right.toe_roll_rad * 0.45).clamp(-0.35, 0.35);
            }
            joint::TOE_R => rot[0] = (rot[0] + contacts.right.foot_pitch_rad * 0.35).clamp(-0.55, 0.55),
            _ => {}
        }
        rot = [rot[0] * alpha, rot[1] * alpha, rot[2] * alpha];
        let trans_m = if j_idx == joint::PELVIS_ROOT {
            [(pose.pelvis_offset_m[0] * alpha) as f64, pelvis_drop_m as f64, (pose.pelvis_offset_m[2] * alpha) as f64]
        } else {
            [0.0; 3]
        };
        ExplorerJointDelta {
            joint_index: j_idx,
            joint_name: SKL2_REST_JOINTS[j_idx].name,
            euler_rad: rot,
            translation_m: trans_m,
            motor: euler_pitch_yaw_roll_to_motor(rot, trans_m),
        }
    });
    ExplorerIkSolution {
        state, joints, pelvis_drop_m, slope_rad: contacts.slope_rad,
        left_foot_y_m: contacts.left.heel_y_m, right_foot_y_m: contacts.right.heel_y_m,
        used_quad_bvh64: contacts.used_quad_bvh64,
        gait_phase_rad: pose.gait_phase_rad, breath_phase_rad: pose.breath_phase_rad,
    }
}

/// Extract all seated driver joint motor deltas (arms, legs, pelvis, spine, neck, and `head`).
pub fn solve_seated_driver_joints(pose: &CharacterPose) -> Vec<ExplorerJointDelta> {
    const SEATED: [usize; 18] = [
        joint::PELVIS_ROOT, joint::SPINE_LUMBAR, joint::SPINE_THORACIC, joint::SPINE_CERVICAL,
        joint::NECK, joint::HEAD, joint::RIBCAGE_STERNUM, joint::CLAVICLE_L, joint::SHOULDER_L,
        joint::ELBOW_L, joint::CLAVICLE_R, joint::SHOULDER_R, joint::ELBOW_R,
        joint::HIP_L, joint::KNEE_L, joint::ANKLE_L, joint::HIP_R, joint::KNEE_R,
    ];
    SEATED.iter().map(|&j_idx| {
        let rot = pose.joints[j_idx].rotation_rad;
        let trans = if j_idx == joint::PELVIS_ROOT {
            [pose.pelvis_offset_m[0] as f64, (pose.pelvis_offset_m[1] - STANDING_HIP_HEIGHT_M) as f64, pose.pelvis_offset_m[2] as f64]
        } else {
            [0.0; 3]
        };
        ExplorerJointDelta {
            joint_index: j_idx,
            joint_name: SKL2_REST_JOINTS[j_idx].name,
            euler_rad: rot,
            translation_m: trans,
            motor: euler_pitch_yaw_roll_to_motor(rot, trans),
        }
    }).collect()
}

/// Stateful Explorer IK controller guaranteeing 13/13 joint binding and clean vehicle-exit reset.
#[derive(Clone, Debug)]
pub struct ExplorerIkController {
    pub seated_active: bool,
    pub exit_blend_elapsed_s: f32,
    pub exit_blend_duration_s: f32,
    pub gait_phase_rad: f32,
    pub breath_phase_rad: f32,
    pub joints_bound_count: u8,
    pub last_pelvis_drop_m: f32,
    pub last_head_euler_rad: [f32; 3],
    pub head_reset_clean: bool,
    pub overridden_joints_active: u8,
    pub vehicle_exit_resets: u64,
}

impl Default for ExplorerIkController {
    fn default() -> Self {
        Self {
            seated_active: false, exit_blend_elapsed_s: 1.0, exit_blend_duration_s: 0.18,
            gait_phase_rad: 0.0, breath_phase_rad: 0.0,
            joints_bound_count: EXPLORER_IK_JOINTS.len() as u8, last_pelvis_drop_m: 0.0,
            last_head_euler_rad: [0.0; 3], head_reset_clean: true,
            overridden_joints_active: 0, vehicle_exit_resets: 0,
        }
    }
}

impl ExplorerIkController {
    /// Compute seated-driver joint overrides while driving, tracking `head` yaw/pitch.
    pub fn step_seated_driver(
        &mut self, rig_y: f32, pitch_rad: f32, steer_rad: f32, dt_s: f32, reduced_motion: bool,
    ) -> Vec<ExplorerJointDelta> {
        self.seated_active = true;
        let pose = evaluate_character_pose_with_phases(
            CharacterPoseState::SeatedDriver, rig_y, rig_y, pitch_rad, steer_rad,
            dt_s, reduced_motion, self.gait_phase_rad, self.breath_phase_rad,
        );
        self.gait_phase_rad = pose.gait_phase_rad;
        self.breath_phase_rad = pose.breath_phase_rad;
        let deltas = solve_seated_driver_joints(&pose);
        self.last_head_euler_rad = pose.joints[joint::HEAD].rotation_rad;
        self.head_reset_clean = false;
        self.last_pelvis_drop_m = pose.pelvis_offset_m[1] - STANDING_HIP_HEIGHT_M;
        self.joints_bound_count = EXPLORER_IK_JOINTS.len() as u8;
        self.overridden_joints_active = deltas.len() as u8;
        deltas
    }

    /// Reset EVERY overridden joint (all 13 canonical Explorer IK joints explicitly including
    /// `head` and `pelvis_root`, plus all seated arm/neck overrides) to `Motor::identity()`.
    pub fn on_vehicle_exit(&mut self) -> Vec<(&'static str, Motor)> {
        self.seated_active = false;
        self.exit_blend_elapsed_s = 0.0;
        self.last_head_euler_rad = [0.0; 3];
        self.last_pelvis_drop_m = 0.0;
        self.head_reset_clean = true;
        self.overridden_joints_active = 0;
        self.vehicle_exit_resets = self.vehicle_exit_resets.saturating_add(1);
        let ident = Motor::identity();
        VEHICLE_EXIT_RESET_JOINTS.iter().map(|&name| (name, ident)).collect()
    }

    /// Step on-foot 13/13 Explorer IK, smoothly ramping from identity rest pose after vehicle exit.
    pub fn step_on_foot(
        &mut self, state: CharacterPoseState, contacts: FootContactPair, dt_s: f32, reduced_motion: bool,
    ) -> ExplorerIkSolution {
        let dt = if dt_s.is_finite() { dt_s.clamp(0.0, 0.1) } else { 0.0 };
        self.exit_blend_elapsed_s = (self.exit_blend_elapsed_s + dt).min(self.exit_blend_duration_s);
        let t = if self.exit_blend_duration_s > 1e-4 {
            (self.exit_blend_elapsed_s / self.exit_blend_duration_s).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let smooth_alpha = t * t * (3.0 - 2.0 * t);
        let sol = solve_explorer_13_joint_ik(
            state, contacts, dt, reduced_motion, self.gait_phase_rad, self.breath_phase_rad, smooth_alpha,
        );
        self.gait_phase_rad = sol.gait_phase_rad;
        self.breath_phase_rad = sol.breath_phase_rad;
        self.joints_bound_count = sol.joints.len() as u8;
        self.last_pelvis_drop_m = sol.pelvis_drop_m;
        if let Some(head) = sol.joints.iter().find(|j| j.joint_index == joint::HEAD) {
            self.last_head_euler_rad = head.euler_rad;
        }
        self.overridden_joints_active = sol.joints.len() as u8;
        sol
    }

    pub fn populate_telemetry(&self, out: &mut super::skl2_palette::Skl2RiggingTelemetry) {
        out.explorer_ik_joints_bound = self.joints_bound_count;
        out.explorer_ik_total_joints = EXPLORER_IK_JOINTS.len() as u8;
        out.explorer_pelvis_drop_m = self.last_pelvis_drop_m;
        out.explorer_head_reset_clean = self.head_reset_clean;
        out.explorer_head_euler_rad = self.last_head_euler_rad;
        out.explorer_overridden_joints_active = self.overridden_joints_active;
        out.explorer_vehicle_exit_resets = self.vehicle_exit_resets;
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn apply_joint_deltas_to_portal(
    portal: &mut qualia_core_db::QualiaPortal, root_hash: u64, deltas: &[ExplorerJointDelta],
) -> u32 {
    let mut applied = 0u32;
    for d in deltas {
        if let Ok(n) = portal.set_scene_joint_delta(root_hash, qualia_core_db::q_hash(d.joint_name), d.motor) {
            applied = applied.saturating_add(n);
        }
    }
    applied
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn apply_identity_resets_to_portal(
    portal: &mut qualia_core_db::QualiaPortal, root_hash: u64, resets: &[(&'static str, Motor)],
) -> u32 {
    let mut applied = 0u32;
    for &(joint_name, motor) in resets {
        if let Ok(n) = portal.set_scene_joint_delta(root_hash, qualia_core_db::q_hash(joint_name), motor) {
            applied = applied.saturating_add(n);
        }
    }
    applied
}
