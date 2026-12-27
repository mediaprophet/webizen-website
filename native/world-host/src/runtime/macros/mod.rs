// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Generic player for QualiaDB logic-engine macros stored in Q42 volumes.
//!
//! Apps, scenes, environments, and animations are authored in HMC containers,
//! Q42 SuperBlocks, and Vibe overlay functions. This host compiles those facts
//! with `pack_preset_command_quin` / `compile_norm_quin` and evaluates them with
//! `evaluate_predicate_triggers_zero_heap` and `evaluate_deontic_contract`.
//! Changing a sequence, including the woodland camp, must not require a new
//! per-scene Rust file or a host rebuild of the sequence.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#[cfg(target_arch = "wasm32")]
mod biosphere;
#[cfg(target_arch = "wasm32")]
mod host_api;
mod live;
mod loader;
mod steer;
#[cfg(test)]
mod tests;
mod triggers;
mod types;

#[cfg(target_arch = "wasm32")]
#[allow(unused_imports)]
pub use biosphere::{
    flora_wind_sway_offset, step_fauna_behavioral_loop, FaunaLoopActor, FaunaLoopStep,
    FloraWindConfig,
};
#[cfg(target_arch = "wasm32")]
pub use host_api::{fire, tick, travel_with_place};
pub use live::Live;
pub use types::{DEFAULT_HITCH_RADIUS_M, DEFAULT_STEER_MPS};
