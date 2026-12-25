//! Generic flora wind sway and fauna behavioral loop helpers for `macros`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::instruments::species::{
    evaluate_fauna_behavior, evaluate_flora_wind_sway, FaunaBehaviorState, LocomotionClass,
};

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloraWindConfig {
    pub natural_freq_hz: f32,
    pub crown_height_m: f32,
    pub wind_stress: f32,
}

#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq)]
pub struct FaunaLoopActor {
    pub id: String,
    pub locomotion_class: LocomotionClass,
    pub seed: u64,
    pub site_vigor: f32,
    pub base_translation: [f64; 3],
}

#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq)]
pub struct FaunaLoopStep {
    pub id: String,
    pub state: FaunaBehaviorState,
    pub translation: [f64; 3],
    pub yaw_offset_rad: f64,
    pub pitch_offset_rad: f64,
    pub should_vocalize: bool,
}

/// Generic flora wind-sway offset helper driven by seed, world position, and natural sway frequency.
#[allow(dead_code)]
pub fn flora_wind_sway_offset(
    time_s: f64,
    seed: u64,
    world_xz: [f32; 2],
    cfg: &FloraWindConfig,
    reduced_motion: bool,
) -> [f64; 3] {
    evaluate_flora_wind_sway(
        time_s,
        seed,
        world_xz,
        cfg.natural_freq_hz,
        cfg.crown_height_m,
        cfg.wind_stress,
        reduced_motion,
    )
}

/// Generic data-driven fauna behavioral loop over placed actors (zero per-species branching).
#[allow(dead_code)]
pub fn step_fauna_behavioral_loop(
    actors: &[FaunaLoopActor],
    time_s: f64,
    reduced_motion: bool,
) -> Vec<FaunaLoopStep> {
    actors
        .iter()
        .map(|actor| {
            let sample = evaluate_fauna_behavior(
                actor.locomotion_class,
                actor.seed,
                time_s,
                actor.site_vigor,
                reduced_motion,
            );
            FaunaLoopStep {
                id: actor.id.clone(),
                state: sample.state,
                translation: [
                    actor.base_translation[0] + sample.translation_offset[0],
                    actor.base_translation[1] + sample.translation_offset[1],
                    actor.base_translation[2] + sample.translation_offset[2],
                ],
                yaw_offset_rad: sample.yaw_offset_rad,
                pitch_offset_rad: sample.pitch_offset_rad,
                should_vocalize: sample.should_vocalize,
            }
        })
        .collect()
}
