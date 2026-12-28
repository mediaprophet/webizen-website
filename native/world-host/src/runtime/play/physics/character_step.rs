// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Deterministic 64 Hz `etalon-sim` CharacterController stepper (collide-and-slide, >42° cliff
//! blocking, under-bridge clearance, persistent step-up without 60 Hz bounce, and water buoyancy).

use etalon_sim::{
    CharacterConfig, CharacterController, FixedTimestepAccumulator, HydrologicalHysteresisGate,
    SubmersionState, FIXED_DELTA_SECONDS,
};

use super::collider_bvh::SceneColliderWorld;

/// Exact binary 64 Hz fixed physics timestep (`0.015625 s`).
pub const FIXED_DT_S: f64 = FIXED_DELTA_SECONDS;
/// Maximum substeps per frame preventing spiral-of-death stalls on tab switches (`REQ-SIM-01`).
pub const MAX_SUBSTEPS_PER_FRAME: usize = 4;
/// Maximum walkable slope angle in degrees (`> 42°` cliffs are blocked, `REQ-SIM-01`).
pub const MAX_WALKABLE_SLOPE_DEG: f32 = 42.0;
/// Maximum walkable slope angle in radians (`42°`).
pub const MAX_WALKABLE_SLOPE_RAD: f32 = 0.733_038_3;

/// Per-frame character input fed into the 64 Hz physics engine.
#[derive(Clone, Copy, Debug, Default)]
pub struct CharacterStepInput {
    /// World-host forward wish in `[-1, +1]` (aligned with camera forward `[-sin(yaw), -cos(yaw)]`).
    pub forward: f32,
    /// World-host strafe-right wish in `[-1, +1]` (aligned with camera right `[cos(yaw), -sin(yaw)]`).
    pub strafe_right: f32,
    /// Camera yaw in radians (world-host right-handed Y-up convention).
    pub yaw_rad: f32,
    /// Camera pitch in radians.
    pub pitch_rad: f32,
    pub sprint: bool,
    pub jump: bool,
    pub crouch: bool,
}

/// Output summary produced after consuming clamped 64 Hz substeps for a frame.
#[derive(Clone, Copy, Debug)]
pub struct CharacterStepOutput {
    pub position: [f64; 3],
    pub velocity: [f32; 3],
    pub grounded: bool,
    pub slope_deg: f32,
    pub submersion: SubmersionState,
    pub water_depth_m: f32,
    pub wetness: f32,
    pub under_overhang: bool,
    pub substeps_executed: usize,
    pub interpolation_alpha: f32,
}

/// Persistent 64 Hz `etalon-sim` kinematic capsule character controller with clamped accumulator.
pub struct CharacterPhysicsEngine {
    pub accumulator: FixedTimestepAccumulator,
    pub controller: CharacterController,
    pub hydro_gate: HydrologicalHysteresisGate,
    pub prev_position: [f32; 3],
    pub last_substeps: usize,
    pub last_slope_deg: f32,
    pub last_under_overhang: bool,
    pub water_level_m: f32,
}

impl Default for CharacterPhysicsEngine {
    fn default() -> Self {
        Self::new([0.0, 0.0, 0.0])
    }
}

impl CharacterPhysicsEngine {
    pub fn default_config() -> CharacterConfig {
        CharacterConfig {
            radius: 0.36,
            height: 1.76,
            crouch_height: 1.12,
            max_step_height: 0.36,
            step_up_height_m: 0.36,
            stick_to_floor_m: 0.18,
            max_slope_angle: MAX_WALKABLE_SLOPE_RAD,
            walk_speed: 1.85,
            run_speed: 4.45,
            ground_accel: 38.0,
            ground_decel: 32.0,
            air_accel: 9.0,
            jump_impulse: 5.4,
            gravity: -14.0,
            terminal_velocity: -32.0,
        }
    }

    pub fn new(start_pos: [f32; 3]) -> Self {
        let mut accumulator = FixedTimestepAccumulator::new();
        accumulator.max_substeps = MAX_SUBSTEPS_PER_FRAME;
        let mut controller = CharacterController::new(Self::default_config(), start_pos);
        controller.state.is_grounded = true;
        Self {
            accumulator,
            controller,
            hydro_gate: HydrologicalHysteresisGate::default(),
            prev_position: start_pos,
            last_substeps: 0,
            last_slope_deg: 0.0,
            last_under_overhang: false,
            water_level_m: 0.88,
        }
    }

    pub fn teleport(&mut self, pos: [f32; 3], yaw_rad: f32) {
        self.controller.state.position = pos;
        self.controller.state.velocity = [0.0; 3];
        self.controller.state.yaw = yaw_rad + std::f32::consts::PI;
        self.controller.state.is_grounded = true;
        self.controller.state.grounded_collider_id = u32::MAX;
        self.controller.state.has_platform_motor = false;
        self.prev_position = pos;
    }

    /// Advances the character controller using exact `1/64 s` fixed substeps (clamped to `<= 4`
    /// substeps per frame) against `world`'s `QuadBvh64` static trimesh and dynamic `BroadphaseBvh`.
    pub fn step_frame<W>(
        &mut self,
        raw_dt_s: f64,
        input: CharacterStepInput,
        world: &mut SceneColliderWorld,
        water_height_at: W,
    ) -> CharacterStepOutput
    where
        W: Fn(f32, f32) -> f32,
    {
        let safe_dt = if raw_dt_s.is_finite() && raw_dt_s > 0.0 {
            raw_dt_s
        } else {
            0.0
        };
        // Enforce hard <= 4 substep ceiling so tab switches never cause spiral-of-death stalls.
        self.accumulator.max_substeps = MAX_SUBSTEPS_PER_FRAME;
        let substeps = self.accumulator.advance(safe_dt);
        self.last_substeps = substeps;

        // World-host forward = [-sin(yaw), -cos(yaw)]; `CharacterController` forward = [sin(cc_yaw), cos(cc_yaw)].
        // Shifting cc_yaw by +PI aligns forward exactly and flips right -> negate strafe_right.
        self.controller.state.yaw = input.yaw_rad + std::f32::consts::PI;
        self.controller.state.pitch = input.pitch_rad;
        let wish_dir = [input.forward, -input.strafe_right];
        let mut jump_pending = input.jump;
        let dt_f32 = FIXED_DT_S as f32;

        for _ in 0..substeps {
            self.prev_position = self.controller.state.position;
            world.step_xpbd_substep(dt_f32);
            let static_view = world.static_view();
            let body_vels = (!world.dynamic_velocities.is_empty())
                .then_some(world.dynamic_velocities.as_slice());

            self.controller.step_character_3d_with_trimesh(
                wish_dir,
                input.sprint,
                jump_pending,
                input.crouch,
                dt_f32,
                &world.dynamic_bvh,
                &world.dynamic_shapes,
                &world.dynamic_motors,
                body_vels,
                static_view.as_ref(),
            );
            jump_pending = false;

            // Hydrological wading drag + Archimedes buoyancy in deep water without breaking 3D colliders.
            self.apply_water_buoyancy_substep(
                wish_dir,
                input.jump,
                input.crouch,
                dt_f32,
                &water_height_at,
            );
        }

        // Detect overhead bridge/overhang ceilings above the standing character (never snapping upward).
        let pos = self.controller.state.position;
        let head_origin = [pos[0], pos[1] + self.controller.config.height, pos[2]];
        self.last_under_overhang = world
            .raycast_static(head_origin, [0.0, 1.0, 0.0], 8.0)
            .is_some();

        let ny = self.controller.state.ground_normal[1].clamp(-1.0, 1.0);
        self.last_slope_deg = ny.acos().to_degrees();

        CharacterStepOutput {
            position: [pos[0] as f64, pos[1] as f64, pos[2] as f64],
            velocity: self.controller.state.velocity,
            grounded: self.controller.state.is_grounded,
            slope_deg: self.last_slope_deg,
            submersion: self.controller.state.submersion,
            water_depth_m: self.controller.state.water_depth,
            wetness: self.controller.state.wetness,
            under_overhang: self.last_under_overhang,
            substeps_executed: substeps,
            interpolation_alpha: self.accumulator.interpolation_alpha(),
        }
    }

    fn apply_water_buoyancy_substep<W>(
        &mut self,
        wish_dir: [f32; 2],
        jump: bool,
        crouch: bool,
        dt: f32,
        water_height_at: &W,
    ) where
        W: Fn(f32, f32) -> f32,
    {
        let pos = self.controller.state.position;
        let water_y = water_height_at(pos[0], pos[2]);
        if !water_y.is_finite() {
            return;
        }
        let depth = (water_y - pos[1]).max(0.0);
        self.controller.state.water_depth = depth;
        let _ = self
            .hydro_gate
            .update(depth, self.accumulator.total_steps, dt);
        self.controller.state.wetness = self.hydro_gate.wetness_ratio;

        let submersion = if depth <= 0.05 {
            SubmersionState::Dry
        } else if depth < 0.70 {
            SubmersionState::Wading
        } else if depth < 1.55 {
            SubmersionState::Swimming
        } else {
            SubmersionState::Diving
        };
        self.controller.state.submersion = submersion;

        match submersion {
            SubmersionState::Dry => {}
            SubmersionState::Wading => {
                let drag = (1.0 - (depth / 0.70) * 0.42).clamp(0.45, 1.0);
                self.controller.state.position[0] =
                    self.prev_position[0] + (pos[0] - self.prev_position[0]) * drag;
                self.controller.state.position[2] =
                    self.prev_position[2] + (pos[2] - self.prev_position[2]) * drag;
                self.controller.state.velocity[0] *= drag;
                self.controller.state.velocity[2] *= drag;
            }
            SubmersionState::Swimming | SubmersionState::Diving => {
                // Archimedes buoyancy lifts toward chest-level equilibrium (`water_y - 1.15 m`).
                let target_y = if submersion == SubmersionState::Diving && crouch {
                    pos[1] - 1.2 * dt
                } else if jump {
                    water_y - 0.85
                } else {
                    water_y - 1.15
                };
                let buoy_accel = ((target_y - pos[1]) * 14.0).clamp(-8.0, 14.0);
                self.controller.state.velocity[1] =
                    (self.controller.state.velocity[1] + buoy_accel * dt) * (1.0 - 4.0 * dt).max(0.0);
                self.controller.state.position[1] += self.controller.state.velocity[1] * dt;
                self.controller.state.is_grounded = false;
                if wish_dir[0].abs() > 0.05 || wish_dir[1].abs() > 0.05 {
                    self.controller.state.velocity[0] *= 0.86;
                    self.controller.state.velocity[2] *= 0.86;
                }
            }
        }
    }

    /// Evaluates water wading/swimming directly via `CharacterController::step_with_water` when
    /// stepping against a pure analytical/DEM ground & water heightfield.
    #[cfg(test)]
    pub fn step_heightfield_with_water<G, W>(
        &mut self,
        raw_dt_s: f64,
        input: CharacterStepInput,
        ground_probe: G,
        water_probe: W,
    ) -> CharacterStepOutput
    where
        G: Fn(f32, f32) -> (f32, [f32; 3]),
        W: Fn(f32, f32) -> f32,
    {
        self.accumulator.max_substeps = MAX_SUBSTEPS_PER_FRAME;
        let substeps = self.accumulator.advance(raw_dt_s.max(0.0));
        self.last_substeps = substeps;
        self.controller.state.yaw = input.yaw_rad + std::f32::consts::PI;
        self.controller.state.pitch = input.pitch_rad;
        let wish = [input.forward, -input.strafe_right];
        let mut jump_pending = input.jump;
        let dt_f32 = FIXED_DT_S as f32;
        for _ in 0..substeps {
            self.prev_position = self.controller.state.position;
            let _ = self.controller.step_with_water(
                wish,
                input.sprint,
                jump_pending,
                input.crouch,
                dt_f32,
                &ground_probe,
                &water_probe,
            );
            jump_pending = false;
        }
        let pos = self.controller.state.position;
        let ny = self.controller.state.ground_normal[1].clamp(-1.0, 1.0);
        self.last_slope_deg = ny.acos().to_degrees();
        CharacterStepOutput {
            position: [pos[0] as f64, pos[1] as f64, pos[2] as f64],
            velocity: self.controller.state.velocity,
            grounded: self.controller.state.is_grounded,
            slope_deg: self.last_slope_deg,
            submersion: self.controller.state.submersion,
            water_depth_m: self.controller.state.water_depth,
            wetness: self.controller.state.wetness,
            under_overhang: false,
            substeps_executed: substeps,
            interpolation_alpha: self.accumulator.interpolation_alpha(),
        }
    }
}
