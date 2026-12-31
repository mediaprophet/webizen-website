// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Proximity and Visitor-Stillness Lazy-Loading Scheduler + Emergent Ambient Encounters.
//!
//! Governs two coupled runtime behaviours without embedding assets in WASM:
//! 1. **Proximity & Stillness Lazy-Loading**: While the visitor is moving (walking, driving,
//!    flying, or rapidly sweeping the camera), streaming prioritizes immediate-proximity assets
//!    nearest-first with bounded per-tick HTTP fetches and compact LODs. As the visitor slows
//!    down (`Calm`) and rests (`Idle`), the streaming horizon and `Lod0` crispness radius expand
//!    progressively in the background.
//! 2. **Emergent Idle Wildlife Encounters**: When translational motion settles (`Idle`), nearby
//!    Eastern Grey Kangaroos (`Macropus giganteus`) and an Australian Magpie family
//!    (`Gymnorhina tibicen`) lazy-stream in and emerge from the bushline to graze, forage, and
//!    play in front of the visitor, retreating naturally into cover if startled by rapid motion.

mod choreography;
mod policy;
mod scheduler;

#[cfg(test)]
mod tests;

pub use choreography::compute_ambient_encounter_update;
pub use policy::{ActivityPhase, DigestBinding};
#[cfg(target_arch = "wasm32")]
pub use scheduler::{ensure_vibe_policy_streamed, publish_proximity_telemetry};
pub use scheduler::{
    current_activity_snapshot,
    hmc_kit_horizon_m, max_fetches_per_tick, optional_exhibit_cap, species_horizon_m,
    step_visitor_activity, ProximityActivitySnapshot,
};
