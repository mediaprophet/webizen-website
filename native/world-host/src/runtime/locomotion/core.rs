// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

use etalon_sim::{FixedTimestepAccumulator, SubmersionState};

use super::super::character::{AnatomyXRayMode, CameraPerspective, ExplorerCharacter};
use super::super::ocs_frames::{select_regime_with_hysteresis, ScaleRegime};
use super::terrain::{active_walk_bounds_and_height, safe_walk_ground_height, terrain_height_at};
use super::types::{
    wrap_yaw_pi, ExplorerPosture, MovementMode, CREEK_WATER_LEVEL_M, EYE_HEIGHT_M,
    FIRST_PERSON_WALK_ZOOM, JUMP_IMPULSE_MPS, LOCOMOTION_MAX_SUBSTEPS, LOOK_SENSITIVITY,
    PITCH_LIMIT_FIRST_PERSON, PITCH_LIMIT_WALK, SHOULDER_LATERAL_OFFSET_M,
    SHOULDER_VERTICAL_DROP_M, THIRD_PERSON_WALK_ZOOM,
};

/// Pure-Rust deterministic 64 Hz kinematic state for WalkExplore and FlyGlide modes.
#[derive(Clone, Debug)]
pub struct LocomotionCore {
    pub mode: MovementMode,
    pub posture: ExplorerPosture,
    pub pos: [f64; 3],
    pub vel_y: f64,
    pub grounded: bool,
    pub eye_y: f64,
    pub yaw: f32,
    pub pitch: f32,
    pub walk_zoom: f32,
    pub fly_zoom: f32,
    pub keys_forward: bool,
    pub keys_back: bool,
    pub keys_left: bool,
    pub keys_right: bool,
    pub keys_up: bool,
    pub keys_down: bool,
    pub keys_sprint: bool,
    pub look_left: bool,
    pub look_right: bool,
    pub look_up: bool,
    pub look_down: bool,
    pub joystick: [f64; 2],
    pub walk_goal: Option<[f64; 2]>,
    pub last_move_dir: [f64; 2],
    pub last_slope_deg: f64,
    pub last_speed_mps: f64,
    pub regime: ScaleRegime,
    pub rhizosphere_xray: bool,
    pub anatomy_xray: bool,
    pub third_person: bool,
    pub observer_saved: Option<[f32; 6]>,
    pub last_camera_target: [f32; 3],
    pub smoothed_cam_target: [f64; 3],
    pub character: ExplorerCharacter,
    pub portrait_framing_applied: bool,
    pub physics_accum: FixedTimestepAccumulator,
    pub last_substeps: usize,
    pub submersion: SubmersionState,
    pub water_depth_m: f64,
}

thread_local! {
    static CARTRIDGE_DEFAULT_SPAWN: std::cell::RefCell<Option<([f64; 3], f32)>> =
        const { std::cell::RefCell::new(None) };
}

/// Sets the default spawn position and yaw from mounted cartridge data (`default_spawn`).
pub fn set_cartridge_default_spawn(spawn: Option<([f64; 3], f32)>) {
    CARTRIDGE_DEFAULT_SPAWN.with(|s| *s.borrow_mut() = spawn);
}

fn default_spawn_pose() -> ([f64; 3], f32) {
    CARTRIDGE_DEFAULT_SPAWN
        .with(|s| *s.borrow())
        .unwrap_or(([0.0, 0.0, 0.0], 0.0))
}

impl Default for LocomotionCore {
    fn default() -> Self {
        Self::new()
    }
}

impl LocomotionCore {
    pub fn new() -> Self {
        let (spawn_pos, spawn_yaw) = default_spawn_pose();
        let ground = safe_walk_ground_height(
            spawn_pos[0],
            spawn_pos[2],
            terrain_height_at(spawn_pos[0], spawn_pos[2]),
        );
        let mut character = ExplorerCharacter::default();
        character.set_perspective(CameraPerspective::FirstPerson);
        let mut physics_accum = FixedTimestepAccumulator::new();
        physics_accum.max_substeps = LOCOMOTION_MAX_SUBSTEPS;
        Self {
            mode: MovementMode::ObserveOrbit,
            posture: ExplorerPosture::Standing,
            pos: [spawn_pos[0], ground, spawn_pos[2]],
            vel_y: 0.0,
            grounded: true,
            eye_y: ground + EYE_HEIGHT_M,
            yaw: spawn_yaw,
            pitch: 0.08,
            walk_zoom: FIRST_PERSON_WALK_ZOOM,
            fly_zoom: 0.25,
            keys_forward: false,
            keys_back: false,
            keys_left: false,
            keys_right: false,
            keys_up: false,
            keys_down: false,
            keys_sprint: false,
            look_left: false,
            look_right: false,
            look_up: false,
            look_down: false,
            joystick: [0.0, 0.0],
            walk_goal: None,
            last_move_dir: [0.0, 0.0],
            last_slope_deg: 0.0,
            last_speed_mps: 0.0,
            regime: ScaleRegime::LocalEnu,
            rhizosphere_xray: false,
            anatomy_xray: false,
            third_person: false,
            observer_saved: None,
            last_camera_target: [
                spawn_pos[0] as f32,
                (ground + EYE_HEIGHT_M) as f32,
                spawn_pos[2] as f32,
            ],
            smoothed_cam_target: [spawn_pos[0], ground + EYE_HEIGHT_M, spawn_pos[2]],
            character,
            portrait_framing_applied: false,
            physics_accum,
            last_substeps: 0,
            submersion: SubmersionState::Dry,
            water_depth_m: 0.0,
        }
    }

    #[inline]
    pub fn pitch_limit(&self) -> f32 {
        if self.mode == MovementMode::WalkExplore && !self.third_person {
            PITCH_LIMIT_FIRST_PERSON
        } else if self.mode == MovementMode::FlyGlide && !self.third_person {
            PITCH_LIMIT_FIRST_PERSON
        } else {
            PITCH_LIMIT_WALK
        }
    }

    pub const fn perspective_str(&self) -> &'static str {
        if self.third_person {
            "third-person-chase"
        } else {
            "first-person"
        }
    }

    pub fn toggle_perspective(&mut self) -> bool {
        self.set_third_person(!self.third_person)
    }

    pub fn set_third_person(&mut self, third_person: bool) -> bool {
        self.third_person = third_person;
        self.walk_zoom = if third_person {
            THIRD_PERSON_WALK_ZOOM
        } else {
            FIRST_PERSON_WALK_ZOOM
        };
        self.character
            .set_perspective(CameraPerspective::from_third_person_flag(third_person));
        self.smoothed_cam_target = self.desired_walk_target_f64();
        let lim = self.pitch_limit();
        self.pitch = self.pitch.clamp(-lim, lim);
        self.third_person
    }

    #[cfg(test)]
    pub fn toggle_anatomy_xray(&mut self) -> bool {
        self.anatomy_xray = !self.anatomy_xray;
        self.character
            .set_anatomy_xray(AnatomyXRayMode::from_bool(self.anatomy_xray));
        self.anatomy_xray
    }

    pub fn set_anatomy_xray(&mut self, active: bool) -> bool {
        self.anatomy_xray = active;
        self.character
            .set_anatomy_xray(AnatomyXRayMode::from_bool(active));
        self.anatomy_xray
    }

    pub fn clear_inputs(&mut self) {
        self.keys_forward = false;
        self.keys_back = false;
        self.keys_left = false;
        self.keys_right = false;
        self.keys_up = false;
        self.keys_down = false;
        self.keys_sprint = false;
        self.look_left = false;
        self.look_right = false;
        self.look_up = false;
        self.look_down = false;
        self.joystick = [0.0, 0.0];
        self.walk_goal = None;
    }

    pub fn set_mode(
        &mut self,
        next: MovementMode,
        cam_yaw: f32,
        cam_pitch: f32,
        cam_zoom: f32,
        cam_target: [f32; 3],
    ) -> bool {
        if self.mode == next {
            return false;
        }
        let prev = self.mode;
        if prev == MovementMode::ObserveOrbit {
            self.observer_saved = Some([
                cam_yaw,
                cam_pitch,
                cam_zoom,
                cam_target[0],
                cam_target[1],
                cam_target[2],
            ]);
            self.yaw = wrap_yaw_pi(cam_yaw);
            let lim = self.pitch_limit();
            self.pitch = cam_pitch.clamp(-lim, lim);
            let (_, min_x, max_x, min_z, max_z) =
                active_walk_bounds_and_height(cam_target[0] as f64, cam_target[2] as f64);
            let x = (cam_target[0] as f64).clamp(min_x, max_x);
            let z = (cam_target[2] as f64).clamp(min_z, max_z);
            let (ground, _, _, _, _) = active_walk_bounds_and_height(x, z);
            if next == MovementMode::FlyGlide {
                let start_y = if (cam_target[1] as f64) < ground + 8.0 {
                    ground + 16.0
                } else {
                    cam_target[1] as f64
                };
                self.pos = [x, start_y, z];
                self.eye_y = start_y;
                self.pitch = 0.28;
            } else {
                let safe_y = super::terrain::safe_walk_ground_height(x, z, ground);
                self.pitch = cam_pitch.clamp(-0.18, 0.10);
                self.pos = [x, safe_y, z];
                self.eye_y = safe_y + EYE_HEIGHT_M;
            }
        } else if next == MovementMode::WalkExplore {
            let (_, min_x, max_x, min_z, max_z) =
                active_walk_bounds_and_height(self.pos[0], self.pos[2]);
            let x = self.pos[0].clamp(min_x, max_x);
            let z = self.pos[2].clamp(min_z, max_z);
            let (ground, _, _, _, _) = active_walk_bounds_and_height(x, z);
            self.pos = [x, ground, z];
            self.eye_y = ground + EYE_HEIGHT_M;
        } else if next == MovementMode::FlyGlide {
            let (ground, _, _, _, _) = active_walk_bounds_and_height(self.pos[0], self.pos[2]);
            self.pos[1] = if self.eye_y < ground + 8.0 {
                ground + 16.0
            } else {
                self.eye_y
            };
            self.eye_y = self.pos[1];
            self.pitch = 0.28;
        }
        self.vel_y = 0.0;
        self.grounded = true;
        self.clear_inputs();
        self.mode = next;
        let lim = self.pitch_limit();
        self.pitch = self.pitch.clamp(-lim, lim);
        self.smoothed_cam_target = self.desired_walk_target_f64();
        self.regime = select_regime_with_hysteresis(self.regime, self.altitude_m());
        true
    }

    pub fn take_restored_observer_camera(&mut self) -> (f32, f32, f32, [f32; 3]) {
        let (ground, _, _, _, _) = active_walk_bounds_and_height(self.pos[0], self.pos[2]);
        let target = [
            self.pos[0] as f32,
            (ground + 1.5) as f32,
            self.pos[2] as f32,
        ];
        if let Some([saved_yaw, saved_pitch, saved_zoom, ..]) = self.observer_saved.take() {
            (
                wrap_yaw_pi(saved_yaw),
                saved_pitch.clamp(0.24, 1.40),
                saved_zoom.max(12.0),
                target,
            )
        } else {
            (
                wrap_yaw_pi(self.yaw),
                self.pitch.max(0.28).min(1.35),
                16.0,
                target,
            )
        }
    }

    pub fn trigger_hop(&mut self) {
        if self.mode == MovementMode::WalkExplore && self.grounded {
            self.posture = ExplorerPosture::Standing;
            self.vel_y = JUMP_IMPULSE_MPS;
            self.grounded = false;
        }
    }

    pub fn set_posture(&mut self, posture: ExplorerPosture) {
        self.posture = posture;
        if posture == ExplorerPosture::Sitting {
            self.walk_goal = None;
            self.keys_sprint = false;
        }
    }

    pub fn toggle_crouch(&mut self) -> ExplorerPosture {
        self.posture = if self.posture == ExplorerPosture::Crouching {
            ExplorerPosture::Standing
        } else {
            self.keys_sprint = false;
            ExplorerPosture::Crouching
        };
        self.posture
    }

    pub fn toggle_sit(&mut self) -> ExplorerPosture {
        self.posture = if self.posture == ExplorerPosture::Sitting {
            ExplorerPosture::Standing
        } else {
            self.walk_goal = None;
            self.keys_sprint = false;
            ExplorerPosture::Sitting
        };
        self.posture
    }

    pub fn apply_look_delta(&mut self, dx: f32, dy: f32) {
        if !dx.is_finite() || !dy.is_finite() {
            return;
        }
        let lim = self.pitch_limit();
        self.yaw = wrap_yaw_pi(self.yaw - dx * LOOK_SENSITIVITY);
        self.pitch = (self.pitch + dy * LOOK_SENSITIVITY).clamp(-lim, lim);
    }

    pub fn apply_zoom_delta(&mut self, dy: f32) {
        if !dy.is_finite() {
            return;
        }
        let scale = (dy * 0.001).exp();
        match self.mode {
            MovementMode::WalkExplore => {
                self.walk_zoom = (self.walk_zoom * scale).clamp(FIRST_PERSON_WALK_ZOOM, 14.0);
                let now_third = self.walk_zoom >= 0.45;
                if now_third != self.third_person {
                    self.third_person = now_third;
                    self.character
                        .set_perspective(CameraPerspective::from_third_person_flag(now_third));
                }
            }
            MovementMode::FlyGlide => {
                self.fly_zoom = (self.fly_zoom * scale).clamp(0.15, 24.0);
            }
            MovementMode::ObserveOrbit | MovementMode::DriveVehicle => {}
        }
    }

    pub fn active_zoom(&self) -> f32 {
        match self.mode {
            MovementMode::WalkExplore => self.walk_zoom,
            MovementMode::FlyGlide => self.fly_zoom,
            MovementMode::ObserveOrbit => 16.0,
            MovementMode::DriveVehicle => 6.5,
        }
    }

    pub fn desired_walk_target_f64(&self) -> [f64; 3] {
        if self.mode == MovementMode::WalkExplore && self.third_person {
            let right_x = (self.yaw as f64).cos();
            let right_z = -(self.yaw as f64).sin();
            [
                self.pos[0] + right_x * SHOULDER_LATERAL_OFFSET_M,
                self.eye_y - SHOULDER_VERTICAL_DROP_M,
                self.pos[2] + right_z * SHOULDER_LATERAL_OFFSET_M,
            ]
        } else {
            [self.pos[0], self.eye_y, self.pos[2]]
        }
    }

    pub fn eye_target(&self) -> [f32; 3] {
        let t = self.desired_walk_target_f64();
        [t[0] as f32, t[1] as f32, t[2] as f32]
    }

    pub fn ground_y(&self) -> f64 {
        active_walk_bounds_and_height(self.pos[0], self.pos[2]).0
    }

    pub fn altitude_m(&self) -> f64 {
        (self.eye_y - self.ground_y()).max(0.0)
    }

    pub fn is_wading(&self) -> bool {
        self.mode == MovementMode::WalkExplore
            && (self.pos[1] <= CREEK_WATER_LEVEL_M
                || matches!(
                    self.submersion,
                    SubmersionState::Wading | SubmersionState::Swimming | SubmersionState::Diving
                ))
    }
}

/// Lock-free `Copy` snapshot of `LocomotionCore` read safely even if `ENGINE` is currently
/// mutably borrowed (eliminates `RefCell already mutably borrowed` panics on re-entrant calls).
#[derive(Clone, Copy, Debug)]
pub struct LocomotionMirror {
    pub mode: MovementMode,
    pub posture: ExplorerPosture,
    pub pos: [f64; 3],
    pub yaw: f32,
    pub walk_zoom: f32,
    pub grounded: bool,
    pub keys_sprint: bool,
    pub last_speed_mps: f64,
    pub last_move_dir: [f64; 2],
    pub regime: ScaleRegime,
    pub rhizosphere_xray: bool,
    pub anatomy_xray: bool,
    pub third_person: bool,
}

impl LocomotionMirror {
    pub fn from_core(core: &LocomotionCore) -> Self {
        Self {
            mode: core.mode,
            posture: core.posture,
            pos: core.pos,
            yaw: core.yaw,
            walk_zoom: core.walk_zoom,
            grounded: core.grounded,
            keys_sprint: core.keys_sprint,
            last_speed_mps: core.last_speed_mps,
            last_move_dir: core.last_move_dir,
            regime: core.regime,
            rhizosphere_xray: core.rhizosphere_xray,
            anatomy_xray: core.anatomy_xray,
            third_person: core.third_person,
        }
    }
}

impl Default for LocomotionMirror {
    fn default() -> Self {
        Self::from_core(&LocomotionCore::new())
    }
}

/// Cross-target re-entrancy-safe cell wrapping `RefCell<LocomotionCore>` with a `Copy` mirror.
pub struct LocomotionEngineCell {
    pub engine: std::cell::RefCell<LocomotionCore>,
    pub mirror: std::cell::Cell<LocomotionMirror>,
}

impl LocomotionEngineCell {
    pub fn new() -> Self {
        let core = LocomotionCore::new();
        let snap = LocomotionMirror::from_core(&core);
        Self {
            engine: std::cell::RefCell::new(core),
            mirror: std::cell::Cell::new(snap),
        }
    }

    pub fn snapshot(&self) -> LocomotionMirror {
        match self.engine.try_borrow() {
            Ok(core) => {
                let m = LocomotionMirror::from_core(&core);
                self.mirror.set(m);
                m
            }
            Err(_) => self.mirror.get(),
        }
    }

    pub fn sync_from(&self, core: &LocomotionCore) {
        self.mirror.set(LocomotionMirror::from_core(core));
    }
}

