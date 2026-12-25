//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! 28-joint `SKL2` human bipedal skeleton topology, anthropometry, and rotor helpers.

/// Canonical `SKL2` joint count (`human_bipedal_skl2_28`).
pub const SKL2_JOINT_COUNT: usize = 28;

/// Adult standing stature in metres (`biomechanics.json`).
pub const ADULT_STATURE_M: f32 = 1.74;

/// First-person camera eye height above character ground origin (`locomotion.rs` parity).
pub const EYE_HEIGHT_M: f32 = 1.65;

/// Standing hip height in metres (`pelvis_root` rest Y).
pub const STANDING_HIP_HEIGHT_M: f32 = 0.92;

/// Standing ankle height above ground plane in metres (`ankle_l`/`ankle_r` rest Y).
pub const ANKLE_HEIGHT_M: f32 = 0.08;

/// Leg two-bone IK segment lengths (`hip -> knee -> ankle`, `biomechanics.json`).
pub const LEG_UPPER_LENGTH_M: f32 = 0.4301;
pub const LEG_LOWER_LENGTH_M: f32 = 0.4105;

/// Arm two-bone IK segment lengths (`shoulder -> elbow -> wrist`, `biomechanics.json`).
pub const ARM_UPPER_LENGTH_M: f32 = 0.265;
pub const ARM_LOWER_LENGTH_M: f32 = 0.225;

/// Resting respiratory frequency in Hz (`biomechanics.json` `bioelectric_emf.respiratory`).
pub const RESTING_RESPIRATION_HZ: f32 = 0.2333;

/// Joint indices matching `eco-intent/homo-sapiens/ontology/biomechanics.json`.
pub mod joint {
    pub const PELVIS_ROOT: usize = 0;
    pub const SPINE_LUMBAR: usize = 1;
    pub const SPINE_THORACIC: usize = 2;
    pub const SPINE_CERVICAL: usize = 3;
    pub const NECK: usize = 4;
    pub const HEAD: usize = 5;
    pub const JAW: usize = 6;
    pub const RIBCAGE_STERNUM: usize = 7;
    pub const CLAVICLE_L: usize = 8;
    pub const SHOULDER_L: usize = 9;
    pub const ELBOW_L: usize = 10;
    pub const WRIST_L: usize = 11;
    pub const HAND_L: usize = 12;
    pub const THUMB_L: usize = 13;
    pub const CLAVICLE_R: usize = 14;
    pub const SHOULDER_R: usize = 15;
    pub const ELBOW_R: usize = 16;
    pub const WRIST_R: usize = 17;
    pub const HAND_R: usize = 18;
    pub const THUMB_R: usize = 19;
    pub const HIP_L: usize = 20;
    pub const KNEE_L: usize = 21;
    pub const ANKLE_L: usize = 22;
    pub const TOE_L: usize = 23;
    pub const HIP_R: usize = 24;
    pub const KNEE_R: usize = 25;
    pub const ANKLE_R: usize = 26;
    pub const TOE_R: usize = 27;
}

/// Static `SKL2` joint descriptor from `biomechanics.json`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skl2JointSpec {
    pub index: usize,
    pub name: &'static str,
    pub parent_index: i8,
    pub rest_local_m: [f32; 3],
    pub rest_world_m: [f32; 3],
    pub bone_length_m: f32,
}

/// Complete 28-joint `SKL2` rest-pose specification (`0..27`).
pub const SKL2_REST_JOINTS: [Skl2JointSpec; SKL2_JOINT_COUNT] = [
    Skl2JointSpec { index: 0,  name: "pelvis_root",     parent_index: -1, rest_local_m: [ 0.000,  0.920,  0.000], rest_world_m: [ 0.000, 0.920,  0.000], bone_length_m: 0.130 },
    Skl2JointSpec { index: 1,  name: "spine_lumbar",    parent_index:  0, rest_local_m: [ 0.000,  0.130, -0.010], rest_world_m: [ 0.000, 1.050, -0.010], bone_length_m: 0.220 },
    Skl2JointSpec { index: 2,  name: "spine_thoracic",  parent_index:  1, rest_local_m: [ 0.000,  0.220, -0.010], rest_world_m: [ 0.000, 1.270, -0.020], bone_length_m: 0.170 },
    Skl2JointSpec { index: 3,  name: "spine_cervical",  parent_index:  2, rest_local_m: [ 0.000,  0.170,  0.005], rest_world_m: [ 0.000, 1.440, -0.015], bone_length_m: 0.075 },
    Skl2JointSpec { index: 4,  name: "neck",            parent_index:  3, rest_local_m: [ 0.000,  0.075,  0.010], rest_world_m: [ 0.000, 1.515, -0.005], bone_length_m: 0.075 },
    Skl2JointSpec { index: 5,  name: "head",            parent_index:  4, rest_local_m: [ 0.000,  0.075,  0.010], rest_world_m: [ 0.000, 1.590,  0.005], bone_length_m: 0.220 },
    Skl2JointSpec { index: 6,  name: "jaw",             parent_index:  5, rest_local_m: [ 0.000, -0.025,  0.030], rest_world_m: [ 0.000, 1.565,  0.035], bone_length_m: 0.085 },
    Skl2JointSpec { index: 7,  name: "ribcage_sternum", parent_index:  2, rest_local_m: [ 0.000,  0.050,  0.105], rest_world_m: [ 0.000, 1.320,  0.085], bone_length_m: 0.200 },
    Skl2JointSpec { index: 8,  name: "clavicle_l",      parent_index:  2, rest_local_m: [ 0.045,  0.160,  0.040], rest_world_m: [ 0.045, 1.430,  0.020], bone_length_m: 0.176 },
    Skl2JointSpec { index: 9,  name: "shoulder_l",      parent_index:  8, rest_local_m: [ 0.175,  0.000, -0.020], rest_world_m: [ 0.220, 1.430,  0.000], bone_length_m: 0.265 },
    Skl2JointSpec { index: 10, name: "elbow_l",         parent_index:  9, rest_local_m: [ 0.265,  0.000,  0.000], rest_world_m: [ 0.485, 1.430,  0.000], bone_length_m: 0.225 },
    Skl2JointSpec { index: 11, name: "wrist_l",         parent_index: 10, rest_local_m: [ 0.225,  0.000,  0.000], rest_world_m: [ 0.710, 1.430,  0.000], bone_length_m: 0.075 },
    Skl2JointSpec { index: 12, name: "hand_l",          parent_index: 11, rest_local_m: [ 0.075,  0.000,  0.000], rest_world_m: [ 0.785, 1.430,  0.000], bone_length_m: 0.085 },
    Skl2JointSpec { index: 13, name: "thumb_l",         parent_index: 12, rest_local_m: [-0.030, -0.020,  0.035], rest_world_m: [ 0.755, 1.410,  0.035], bone_length_m: 0.055 },
    Skl2JointSpec { index: 14, name: "clavicle_r",      parent_index:  2, rest_local_m: [-0.045,  0.160,  0.040], rest_world_m: [-0.045, 1.430,  0.020], bone_length_m: 0.176 },
    Skl2JointSpec { index: 15, name: "shoulder_r",      parent_index: 14, rest_local_m: [-0.175,  0.000, -0.020], rest_world_m: [-0.220, 1.430,  0.000], bone_length_m: 0.265 },
    Skl2JointSpec { index: 16, name: "elbow_r",         parent_index: 15, rest_local_m: [-0.265,  0.000,  0.000], rest_world_m: [-0.485, 1.430,  0.000], bone_length_m: 0.225 },
    Skl2JointSpec { index: 17, name: "wrist_r",         parent_index: 16, rest_local_m: [-0.225,  0.000,  0.000], rest_world_m: [-0.710, 1.430,  0.000], bone_length_m: 0.075 },
    Skl2JointSpec { index: 18, name: "hand_r",          parent_index: 17, rest_local_m: [-0.075,  0.000,  0.000], rest_world_m: [-0.785, 1.430,  0.000], bone_length_m: 0.085 },
    Skl2JointSpec { index: 19, name: "thumb_r",         parent_index: 18, rest_local_m: [ 0.030, -0.020,  0.035], rest_world_m: [-0.755, 1.410,  0.035], bone_length_m: 0.055 },
    Skl2JointSpec { index: 20, name: "hip_l",           parent_index:  0, rest_local_m: [ 0.100,  0.000,  0.000], rest_world_m: [ 0.100, 0.920,  0.000], bone_length_m: 0.430 },
    Skl2JointSpec { index: 21, name: "knee_l",          parent_index: 20, rest_local_m: [ 0.000, -0.430,  0.010], rest_world_m: [ 0.100, 0.490,  0.010], bone_length_m: 0.410 },
    Skl2JointSpec { index: 22, name: "ankle_l",         parent_index: 21, rest_local_m: [ 0.000, -0.410, -0.020], rest_world_m: [ 0.100, 0.080, -0.010], bone_length_m: 0.150 },
    Skl2JointSpec { index: 23, name: "toe_l",           parent_index: 22, rest_local_m: [ 0.000, -0.055,  0.140], rest_world_m: [ 0.100, 0.025,  0.130], bone_length_m: 0.065 },
    Skl2JointSpec { index: 24, name: "hip_r",           parent_index:  0, rest_local_m: [-0.100,  0.000,  0.000], rest_world_m: [-0.100, 0.920,  0.000], bone_length_m: 0.430 },
    Skl2JointSpec { index: 25, name: "knee_r",          parent_index: 24, rest_local_m: [ 0.000, -0.430,  0.010], rest_world_m: [-0.100, 0.490,  0.010], bone_length_m: 0.410 },
    Skl2JointSpec { index: 26, name: "ankle_r",         parent_index: 25, rest_local_m: [ 0.000, -0.410, -0.020], rest_world_m: [-0.100, 0.080, -0.010], bone_length_m: 0.150 },
    Skl2JointSpec { index: 27, name: "toe_r",           parent_index: 26, rest_local_m: [ 0.000, -0.055,  0.140], rest_world_m: [-0.100, 0.025,  0.130], bone_length_m: 0.065 },
];

/// Solved pose for a single `SKL2` joint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JointPose {
    /// Local Euler angles `[pitch_rad, yaw_rad, roll_rad]`.
    pub rotation_rad: [f32; 3],
    /// Joint position in character-local metres (`y = 0` at character ground datum).
    pub local_pos_m: [f32; 3],
}

/// Build the canonical 28-joint `SKL2` rest pose (standing T-pose from `biomechanics.json`).
pub fn rest_pose_28() -> [JointPose; SKL2_JOINT_COUNT] {
    let mut joints = [JointPose {
        rotation_rad: [0.0; 3],
        local_pos_m: [0.0; 3],
    }; SKL2_JOINT_COUNT];
    for (i, spec) in SKL2_REST_JOINTS.iter().enumerate() {
        joints[i].local_pos_m = spec.rest_world_m;
    }
    joints
}

/// Convert local joint Euler `[rx, ry, rz]` (radians) into a normalized `[w, x, y, z]` rotor
/// matching `qualia_core_db::render::skeletal::Motor::from_rotation_translation` (`WP-43`).
#[inline]
pub fn euler_xyz_to_quat_wxyz(rot_rad: [f32; 3]) -> [f64; 4] {
    let rx = if rot_rad[0].is_finite() { rot_rad[0] as f64 } else { 0.0 };
    let ry = if rot_rad[1].is_finite() { rot_rad[1] as f64 } else { 0.0 };
    let rz = if rot_rad[2].is_finite() { rot_rad[2] as f64 } else { 0.0 };
    let (sx, cx) = (0.5 * rx).sin_cos();
    let (sy, cy) = (0.5 * ry).sin_cos();
    let (sz, cz) = (0.5 * rz).sin_cos();
    let w = cx * cy * cz + sx * sy * sz;
    let x = sx * cy * cz - cx * sy * sz;
    let y = cx * sy * cz + sx * cy * sz;
    let z = cx * cy * sz - sx * sy * cz;
    let n2 = w * w + x * x + y * y + z * z;
    if n2.is_finite() && n2 > 1.0e-15 {
        let inv = 1.0 / n2.sqrt();
        [w * inv, x * inv, y * inv, z * inv]
    } else {
        [1.0, 0.0, 0.0, 0.0]
    }
}
