//! Core constants, terrain sampling bridge, and POD state types for `macros`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::NQuin;

pub(super) const LOGIC_SCHEMA: &str = "webizen.logic-sequence/v1";
pub(super) const CAMP_SCHEMA: &str = "webizen.camp-sequence/v1";
pub(super) const MAX_GROUPS: usize = 16;
pub(super) const MAX_STAGES: usize = 32;
pub(super) const MAX_NORMS: usize = 16;
pub(super) const MAX_ACTIONS: usize = 8;

/// Authored hitch proximity default when Q42 omits hitchRadiusM.
pub const DEFAULT_HITCH_RADIUS_M: f32 = 4.0;
/// Continuous unhitched steer default when Q42 omits steerSpeedMps.
pub const DEFAULT_STEER_MPS: f32 = 8.0;

pub(super) const KEY_N: u8 = 1;
pub(super) const KEY_S: u8 = 2;
pub(super) const KEY_W: u8 = 4;
pub(super) const KEY_E: u8 = 8;

#[inline]
pub(super) fn macro_terrain_height_at(x: f64, z: f64) -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        super::super::play::live_ground_at(x, z, None)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        super::super::locomotion::safe_walk_ground_height(
            x,
            z,
            super::super::locomotion::catchment_height_at(x, z),
        )
    }
}

#[derive(Clone, Copy)]
pub(super) struct Group {
    pub id_hash: u64,
    pub delta: [f32; 3],
    pub origin: [f32; 3],
    /// Target scale at fold pose 1. [1,1,1] leaves the mesh unchanged.
    pub scale: [f32; 3],
    pub travels_hitched: bool,
    pub travels_unhitched: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Stage {
    pub trigger: u64,
    pub group: usize,
    pub follow: u64,
    pub duration_ms: u16,
    pub goal: f32,
    /// q_hash of authored clipId; 0 means translation-only.
    pub clip: u64,
    /// Fold channel drives scale (panel suitcase / side pop-in). Stow
    /// channel (false) drives translation.
    pub fold: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Norm {
    pub quin: NQuin,
    pub gate_defeater: bool,
    pub unhitch_defeater: bool,
    pub near_defeater: bool,
}

#[derive(Clone)]
pub struct Action {
    pub id: String,
    pub label: String,
    pub(super) uri: String,
    pub(super) trigger: String,
    pub(super) message: String,
    /// Group ids this action is about (rel:aboutGroup last path segment).
    pub about: Vec<String>,
}
