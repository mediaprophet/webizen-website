//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Webizen Plenum (`webizen-plenum`) Host Fiduciary Safety Supervisor &
//! Epistemic Manifold Quarantine (Phase E).
//!
//! Operates strictly ABOVE `WorldEventBus` and `.vibe` script execution so that
//! epistemic isolation, pre-GPU zero-leakage credential gating, photosensitive
//! luminance clamping, acoustic SPL limiting, and immutable `SafeExit` preemption
//! cannot be bypassed, delayed, or overridden by untrusted `.hmc` content.

#![allow(dead_code)]

mod bounds;
mod manifold_gate;
mod supervisor;

#[cfg(test)]
mod tests;

pub use bounds::*;
pub use manifold_gate::*;
pub use supervisor::*;

/// Canonical IRI for the empirical objective vault context.
pub const OBJECTIVE_CONTEXT_IRI: &str = "manifold:CivicEmpirical";

/// Default sanctuary calm clearing target for immutable `SafeExit` preemption.
pub const DEFAULT_CALM_CLEARING_IRI: &str = "wellfair:DefaultCalmClearing";

/// Maximum permitted general flash frequency (Hz) under the photosensitive safety envelope.
pub const MAX_PHOTOSENSITIVE_FLASH_HZ: f32 = 3.0;

/// Maximum permitted acoustic output peak level (dBFS).
pub const MAX_ACOUSTIC_PEAK_DBFS: f32 = -6.0;

/// Ambient bed attenuation (dB) applied whenever a narrator channel is active.
pub const NARRATOR_AMBIENT_DUCK_DB: f32 = -12.0;

/// Linear audio fade-to-silence duration (ms) on `SafeExit` preemption.
pub const SAFE_EXIT_AUDIO_FADE_MS: u64 = 400;
