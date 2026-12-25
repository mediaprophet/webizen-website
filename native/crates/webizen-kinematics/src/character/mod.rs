//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Playable human explorer character state, deterministic 28-joint `SKL2` pose &
//! analytic two-bone leg/arm IK solver, 1st/3rd-person camera rig, and
//! `DeviceTier` / `AnatomyXRayMode` `.10d` asset selection.
//!
//! Pure-Rust (`std` only) so this module compiles identically on `wasm32` and native.
//! Anthropometry and joint topology match `eco-intent/homo-sapiens/ontology/biomechanics.json`
//! (`WEB-WP-16`) and `eco-intent/homo-sapiens/dist/lods/manifest.json` (`WEB-WP-17`).

pub mod asset_selector;
pub mod camera_rig;
pub mod postures;
pub mod skl2_skeleton;
pub mod two_bone_ik;

#[cfg(test)]
mod tests;

pub use asset_selector::{
    select_character_asset, select_character_asset_url, select_character_asset_url_for_tier_id,
    select_character_asset_with_override, AnatomyXRayMode, CharacterAssetDescriptor, DeviceTier,
    ResolvedCharacterAsset, ASSET_ANATOMY_XRAY, ASSET_LOD0, ASSET_LOD1, ASSET_LOD2,
    HOMO_SAPIENS_ANATOMY_XRAY_URL, HOMO_SAPIENS_LOD0_URL, HOMO_SAPIENS_LOD1_URL,
    HOMO_SAPIENS_LOD2_URL,
};
pub use camera_rig::{
    avatar_proximity_ramp_for_zoom, avatar_visibility_for_zoom, compute_character_camera,
    CameraPerspective, CharacterCameraRig, AVATAR_RAMP_INNER_ZOOM_M, AVATAR_RAMP_OUTER_ZOOM_M,
    DEFAULT_CHASE_DISTANCE_M, THIRD_PERSON_TERRAIN_CLEARANCE_M,
};
pub use postures::{evaluate_character_pose, evaluate_character_pose_with_phases};
pub use skl2_skeleton::{
    euler_xyz_to_quat_wxyz, joint, rest_pose_28, JointPose, Skl2JointSpec, ADULT_STATURE_M,
    ANKLE_HEIGHT_M, ARM_LOWER_LENGTH_M, ARM_UPPER_LENGTH_M, EYE_HEIGHT_M, LEG_LOWER_LENGTH_M,
    LEG_UPPER_LENGTH_M, RESTING_RESPIRATION_HZ, SKL2_JOINT_COUNT, SKL2_REST_JOINTS,
    STANDING_HIP_HEIGHT_M,
};
pub use two_bone_ik::{solve_two_bone_ik_2d, TwoBoneIk2dResult};

/// Seated driver ergonomics (`biomechanics.json` `postures.seated_driver`).
pub const SEATED_DRIVER_PELVIS_OFFSET_M: [f32; 3] = [0.000, 0.610, -0.050];
pub const SEATED_DRIVER_HIP_PITCH_DEG: f32 = 95.0;
pub const SEATED_DRIVER_KNEE_PITCH_DEG: f32 = 65.0;

/// Steering wheel geometry relative to seated driver pelvis (`biomechanics.json`).
pub const STEERING_WHEEL_CENTER_REL_PELVIS_M: [f32; 3] = [0.000, 0.280, 0.390];
pub const STEERING_WHEEL_RADIUS_M: f32 = 0.185;
pub const STEERING_WHEEL_TILT_DEG: f32 = 24.0;
pub const STEERING_WHEEL_TARGET_L_M: [f32; 3] = [0.175, 0.310, 0.375];
pub const STEERING_WHEEL_TARGET_R_M: [f32; 3] = [-0.175, 0.310, 0.375];

/// Specimen close-inspection reach targets relative to pelvis (`biomechanics.json`).
pub const INSPECT_REACH_TARGET_L_M: [f32; 3] = [0.220, 0.280, 0.420];
pub const INSPECT_REACH_TARGET_R_M: [f32; 3] = [-0.220, 0.280, 0.420];

/// High-level locomotion / activity posture state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CharacterPoseState {
    #[default]
    IdleBreathing,
    Walking,
    Jogging,
    Sprinting,
    Crouching,
    SittingGround,
    Airborne,
    Inspecting,
    SeatedDriver,
}

impl CharacterPoseState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::IdleBreathing => "idle-breathing",
            Self::Walking => "walking",
            Self::Jogging => "jogging",
            Self::Sprinting => "sprinting",
            Self::Crouching => "crouching",
            Self::SittingGround => "sitting-ground",
            Self::Airborne => "airborne",
            Self::Inspecting => "inspecting",
            Self::SeatedDriver => "seated-driver",
        }
    }

    /// Classify pose state from kinematic speed and interaction flags.
    pub fn classify(speed_mps: f32, grounded: bool, inspecting: bool, seated: bool) -> Self {
        Self::classify_with_posture(speed_mps, grounded, inspecting, seated, false, false)
    }

    /// Classify pose state including explicit crouching and ground-sitting explorer stances.
    pub fn classify_with_posture(
        speed_mps: f32,
        grounded: bool,
        inspecting: bool,
        seated: bool,
        crouching: bool,
        sitting_ground: bool,
    ) -> Self {
        if seated {
            return Self::SeatedDriver;
        }
        if !grounded {
            return Self::Airborne;
        }
        if sitting_ground {
            return Self::SittingGround;
        }
        if crouching {
            return Self::Crouching;
        }
        if inspecting && speed_mps < 0.35 {
            return Self::Inspecting;
        }
        let s = if speed_mps.is_finite() {
            speed_mps.abs()
        } else {
            0.0
        };
        if s < 0.15 {
            Self::IdleBreathing
        } else if s < 3.2 {
            Self::Walking
        } else if s < 6.0 {
            Self::Jogging
        } else {
            Self::Sprinting
        }
    }
}

/// Complete 28-joint `SKL2` pose evaluation output.
#[derive(Clone, Debug, PartialEq)]
pub struct CharacterPose {
    pub state: CharacterPoseState,
    pub joints: [JointPose; SKL2_JOINT_COUNT],
    pub pelvis_offset_m: [f32; 3],
    pub left_foot_world_y_m: f32,
    pub right_foot_world_y_m: f32,
    pub gait_phase_rad: f32,
    pub breath_phase_rad: f32,
    pub chest_expansion_m: f32,
    pub slope_lean_rad: f32,
    pub steering_angle_rad: f32,
    pub left_hand_target_local_m: [f32; 3],
    pub right_hand_target_local_m: [f32; 3],
}

/// Compute rotated steering-wheel rim hand targets `(left, right)` relative to the seated pelvis.
pub fn steering_wheel_hand_targets_rel_pelvis(steering_angle_rad: f32) -> ([f32; 3], [f32; 3]) {
    let theta = if steering_angle_rad.is_finite() {
        steering_angle_rad.clamp(-1.35, 1.35)
    } else {
        0.0
    };
    let tilt = STEERING_WHEEL_TILT_DEG.to_radians();
    let cos_t = tilt.cos();
    let sin_t = tilt.sin();
    let c = STEERING_WHEEL_CENTER_REL_PELVIS_M;

    let rotate_point = |base: [f32; 3]| -> [f32; 3] {
        let rx = base[0] - c[0];
        let dy = base[1] - c[1];
        let dz = base[2] - c[2];
        // Decompose into tilted wheel plane (e_x, e_u) and column normal (e_n).
        let ru = dy * cos_t - dz * sin_t;
        let rn = dy * sin_t + dz * cos_t;

        let cos_a = theta.cos();
        let sin_a = theta.sin();
        let rx_rot = rx * cos_a - ru * sin_a;
        let ru_rot = rx * sin_a + ru * cos_a;

        [
            c[0] + rx_rot,
            c[1] + ru_rot * cos_t + rn * sin_t,
            c[2] - ru_rot * sin_t + rn * cos_t,
        ]
    };

    (
        rotate_point(STEERING_WHEEL_TARGET_L_M),
        rotate_point(STEERING_WHEEL_TARGET_R_M),
    )
}

/// Extract the 8 active `SeatedDriver` limb IK joint rotation deltas
/// (`shoulder_l`, `elbow_l`, `shoulder_r`, `elbow_r`, `hip_l`, `knee_l`, `hip_r`, `knee_r`)
/// as `(joint_name, quat_wxyz)` pairs for `QualiaPortal::set_scene_joint_delta` (`WP-43`).
pub fn seated_driver_ik_joint_quats(pose: &CharacterPose) -> [(&'static str, [f64; 4]); 8] {
    let indices = [
        joint::SHOULDER_L,
        joint::ELBOW_L,
        joint::SHOULDER_R,
        joint::ELBOW_R,
        joint::HIP_L,
        joint::KNEE_L,
        joint::HIP_R,
        joint::KNEE_R,
    ];
    indices.map(|idx| {
        (
            SKL2_REST_JOINTS[idx].name,
            euler_xyz_to_quat_wxyz(pose.joints[idx].rotation_rad),
        )
    })
}

/// Stateful playable human explorer character combining locomotion posture,
/// camera perspective, `AnatomyXRayMode`, and `DeviceTier` LOD selection.
#[derive(Clone, Debug)]
pub struct ExplorerCharacter {
    pub pos: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub speed_mps: f32,
    pub grounded: bool,
    pub pose_state: CharacterPoseState,
    pub perspective: CameraPerspective,
    pub anatomy_xray: AnatomyXRayMode,
    pub device_tier: DeviceTier,
    pub gait_phase_rad: f32,
    pub breath_phase_rad: f32,
    pub chase_distance_m: f32,
    pub last_pose: CharacterPose,
}

impl Default for ExplorerCharacter {
    fn default() -> Self {
        Self::new(DeviceTier::default())
    }
}

impl ExplorerCharacter {
    pub fn new(device_tier: DeviceTier) -> Self {
        let initial_pose = evaluate_character_pose(
            CharacterPoseState::IdleBreathing,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            false,
        );
        Self {
            pos: [-22.0, 4.4909215, 28.0],
            yaw: 0.63275,
            pitch: 0.17555,
            speed_mps: 0.0,
            grounded: true,
            pose_state: CharacterPoseState::IdleBreathing,
            perspective: CameraPerspective::ThirdPersonChase,
            anatomy_xray: AnatomyXRayMode::Integument,
            device_tier,
            gait_phase_rad: 0.0,
            breath_phase_rad: 0.0,
            chase_distance_m: DEFAULT_CHASE_DISTANCE_M,
            last_pose: initial_pose,
        }
    }

    pub fn toggle_perspective(&mut self) -> CameraPerspective {
        self.perspective = self.perspective.toggle();
        self.perspective
    }

    pub fn set_perspective(&mut self, perspective: CameraPerspective) {
        self.perspective = perspective;
    }

    pub fn toggle_anatomy_xray(&mut self) -> AnatomyXRayMode {
        self.anatomy_xray = self.anatomy_xray.toggle();
        self.anatomy_xray
    }

    pub fn set_anatomy_xray(&mut self, mode: AnatomyXRayMode) {
        self.anatomy_xray = mode;
    }

    pub fn active_asset(&self) -> CharacterAssetDescriptor {
        select_character_asset(self.device_tier, self.anatomy_xray)
    }

    pub fn active_asset_url(&self) -> &'static str {
        select_character_asset_url(self.device_tier, self.anatomy_xray)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_pose(
        &mut self,
        state: CharacterPoseState,
        ground_left_y: f32,
        ground_right_y: f32,
        slope_rad: f32,
        steering_angle_rad: f32,
        dt_s: f32,
        reduced_motion: bool,
    ) -> &CharacterPose {
        self.pose_state = state;
        let pose = evaluate_character_pose_with_phases(
            state,
            ground_left_y,
            ground_right_y,
            slope_rad,
            steering_angle_rad,
            dt_s,
            reduced_motion,
            self.gait_phase_rad,
            self.breath_phase_rad,
        );
        self.gait_phase_rad = pose.gait_phase_rad;
        self.breath_phase_rad = pose.breath_phase_rad;
        self.last_pose = pose;
        &self.last_pose
    }

    pub fn camera_rig<F>(&self, terrain_height_fn: F) -> CharacterCameraRig
    where
        F: Fn(f32, f32) -> f32,
    {
        compute_character_camera(
            self.perspective,
            self.pos,
            self.yaw,
            self.pitch,
            self.chase_distance_m,
            terrain_height_fn,
        )
    }
}
