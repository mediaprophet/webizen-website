//! Canonical `WorldPos64`, `ScaleRegime`, `RebaseDelta`, and `FloatingOrigin` ENU rebase.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#[cfg(not(all(target_arch = "wasm32", feature = "qualia-runtime")))]
use serde::{Deserialize, Serialize};

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub use super::super::ocs_frames::{
    FloatingOrigin, ScaleRegime, WorldPos64,
};

/// Minimum vertical terrain chunk edge skirt (metres) preventing T-junction sky cracks.
pub const MIN_TERRAIN_EDGE_SKIRT_M: f64 = 1.5;

#[cfg(not(all(target_arch = "wasm32", feature = "qualia-runtime")))]
/// Aligned with `ocs_frames::DEFAULT_ENU_REBASE_THRESHOLD_M` for `< 0.05 mm` `f32` precision.
pub const ENU_REBASE_THRESHOLD_M: f64 = 500.0;
#[cfg(not(all(target_arch = "wasm32", feature = "qualia-runtime")))]
/// Quantized anchor snap grid (metres) preventing shadow-cascade and terrain-texel shimmer.
pub const ENU_ANCHOR_SNAP_M: f64 = 128.0;

#[cfg(not(all(target_arch = "wasm32", feature = "qualia-runtime")))]
/// Canonical anchor-invariant simulation coordinate (`f64` ENU/ECEF metres).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WorldPos64 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[cfg(not(all(target_arch = "wasm32", feature = "qualia-runtime")))]
impl WorldPos64 {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn dist_xz(self, other: Self) -> f64 {
        (self.x - other.x).hypot(self.z - other.z)
    }
}

#[cfg(not(all(target_arch = "wasm32", feature = "qualia-runtime")))]
/// Altitude-driven continuous scale regime (surface → Kármán blend → orbital ECEF).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScaleRegime {
    LocalEnu,
    StratosphereBlend,
    OrbitalEcef,
}

#[cfg(not(all(target_arch = "wasm32", feature = "qualia-runtime")))]
impl ScaleRegime {
    pub fn from_altitude_m(alt_m: f64) -> Self {
        if alt_m < 20_000.0 {
            Self::LocalEnu
        } else if alt_m <= 80_000.0 {
            Self::StratosphereBlend
        } else {
            Self::OrbitalEcef
        }
    }
}

#[cfg(not(all(target_arch = "wasm32", feature = "qualia-runtime")))]
/// Rebase delta emitted atomically when `FloatingOrigin` shifts, used to offset
/// `prev_camera_view_proj` and `GpuJointMotorPair::prev_d` with zero TAA ghosting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RebaseDelta {
    pub old_anchor: WorldPos64,
    pub new_anchor: WorldPos64,
    pub shift: [f64; 3],
}

#[cfg(not(all(target_arch = "wasm32", feature = "qualia-runtime")))]
#[derive(Clone, Copy, Debug, Default)]
pub struct FloatingOrigin {
    pub anchor: WorldPos64,
    pub rebase_count: u64,
}

#[cfg(not(all(target_arch = "wasm32", feature = "qualia-runtime")))]
impl FloatingOrigin {
    pub fn new(initial: WorldPos64) -> Self {
        Self {
            anchor: Self::snap_to_grid(initial),
            rebase_count: 0,
        }
    }

    fn snap_to_grid(p: WorldPos64) -> WorldPos64 {
        WorldPos64::new(
            (p.x / ENU_ANCHOR_SNAP_M).round() * ENU_ANCHOR_SNAP_M,
            0.0,
            (p.z / ENU_ANCHOR_SNAP_M).round() * ENU_ANCHOR_SNAP_M,
        )
    }

    /// Re-center anchor to nearest `128 m` grid multiple whenever observer drifts `> 500 m`.
    pub fn recenter_if_needed(&mut self, observer: WorldPos64) -> Option<RebaseDelta> {
        if observer.dist_xz(self.anchor) <= ENU_REBASE_THRESHOLD_M {
            return None;
        }
        let old = self.anchor;
        let new = Self::snap_to_grid(observer);
        self.anchor = new;
        self.rebase_count += 1;
        Some(RebaseDelta {
            old_anchor: old,
            new_anchor: new,
            shift: [new.x - old.x, new.y - old.y, new.z - old.z],
        })
    }

    /// Single GPU-pack boundary: subtract `anchor` in `f64` before narrowing to `f32`.
    pub fn to_render_f32(&self, pos: WorldPos64) -> [f32; 3] {
        [
            (pos.x - self.anchor.x) as f32,
            (pos.y - self.anchor.y) as f32,
            (pos.z - self.anchor.z) as f32,
        ]
    }
}
