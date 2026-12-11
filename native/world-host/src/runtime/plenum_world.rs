//! Webizen Plenum (`webizen-plenum`) Single Unified Continuous World & Spatial `.hmc` Streamer.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Replaces isolated `scene.json` "worlds" with one continuous multi-scale world:
//! - Canonical `WorldPos64` (`f64`) simulation state with `500.0 m` (`128.0 m`-snapped)
//!   `FloatingOrigin` ENU rebase + atomic TAA/motion-vector shift.
//! - Watertight `CompositeHeightfieldSampler` (`>= 1.5 m` edge skirts, single CPU/GPU ground truth).
//! - Decentralized, socially-defined `SpatialZoneRegistry` resolving Zone `.hmc` overlays by
//!   position, altitude `ScaleRegime`, bitemporal `epoch`, `ExclusionVolumes`, and relativistic
//!   `SocialTrustPrincipal` (preserving paraconsistent community alternatives without erasure).

#![allow(dead_code)]

use serde::{Deserialize, Serialize};

use super::plenum_actor::SocialTrustPrincipal;

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub use super::ocs_frames::{
    DEFAULT_ENU_REBASE_THRESHOLD_M as ENU_REBASE_THRESHOLD_M, ENU_ANCHOR_SNAP_M, FloatingOrigin,
    RebaseDelta, ScaleRegime, WorldPos64,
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

/// Axis-aligned exclusion volume declared by a building/camp Zone `.hmc` to suppress
/// overlapping lower-layer foliage/grass inside its footprint.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExclusionVolume {
    pub min_xz: [f64; 2],
    pub max_xz: [f64; 2],
}

impl ExclusionVolume {
    pub fn contains_xz(&self, x: f64, z: f64) -> bool {
        x >= self.min_xz[0] && x <= self.max_xz[0] && z >= self.min_xz[1] && z <= self.max_xz[1]
    }
}

/// A spatial Zone `.hmc` descriptor discovered via local Sanctuary, OPFS, HTTP Range, or `qualia://`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpatialZoneDescriptor {
    pub zone_uri: String,
    pub sha256: String,
    pub min_xz: [f64; 2],
    pub max_xz: [f64; 2],
    pub priority_layer: u8,
    pub trust_principal: SocialTrustPrincipal,
    pub epoch_valid_from: i64,
    pub epoch_valid_until: Option<i64>,
    pub base_elevation_m: f64,
    pub feather_margin_m: f64,
    pub edge_skirt_m: f64,
    pub exclusions: Vec<ExclusionVolume>,
}

impl SpatialZoneDescriptor {
    pub fn active_at_epoch(&self, epoch_s: i64) -> bool {
        epoch_s >= self.epoch_valid_from
            && self.epoch_valid_until.map(|u| epoch_s <= u).unwrap_or(true)
    }

    pub fn signed_distance_xz(&self, x: f64, z: f64) -> f64 {
        let dx = (self.min_xz[0] - x).max(0.0).max(x - self.max_xz[0]);
        let dz = (self.min_xz[1] - z).max(0.0).max(z - self.max_xz[1]);
        if dx > 0.0 || dz > 0.0 {
            dx.hypot(dz)
        } else {
            let inside_x = (x - self.min_xz[0]).min(self.max_xz[0] - x);
            let inside_z = (z - self.min_xz[1]).min(self.max_xz[1] - z);
            -inside_x.min(inside_z)
        }
    }

    pub fn overlaps_xz(&self, other: &Self) -> bool {
        self.min_xz[0] < other.max_xz[0]
            && self.max_xz[0] > other.min_xz[0]
            && self.min_xz[1] < other.max_xz[1]
            && self.max_xz[1] > other.min_xz[1]
    }
}

/// Result of resolving active spatial zones around an observer at `(pos, epoch)`.
#[derive(Clone, Debug, Default)]
pub struct ActiveSpatialWorldView {
    pub mounted_zones: Vec<SpatialZoneDescriptor>,
    /// Paraconsistent equal-priority community alternatives preserved without erasure.
    pub paraconsistent_alternatives: Vec<(String, String)>,
}

/// Decentralized, socially-defined spatial Zone `.hmc` registry & single-truth `M64` height sampler.
#[derive(Clone, Debug, Default)]
pub struct SpatialZoneRegistry {
    zones: Vec<SpatialZoneDescriptor>,
}

impl SpatialZoneRegistry {
    pub fn register_zone(&mut self, mut zone: SpatialZoneDescriptor) {
        zone.edge_skirt_m = zone.edge_skirt_m.max(MIN_TERRAIN_EDGE_SKIRT_M);
        self.zones.push(zone);
    }

    /// Resolve active zones within `stream_radius_m` at `epoch_s`, sorted deterministically by
    /// `(priority_layer ASC, trust_principal ASC, epoch_valid_from DESC, sha256 ASC)`.
    pub fn resolve_view(
        &self,
        observer: WorldPos64,
        stream_radius_m: f64,
        epoch_s: i64,
    ) -> ActiveSpatialWorldView {
        let mut candidates: Vec<SpatialZoneDescriptor> = self
            .zones
            .iter()
            .filter(|z| z.active_at_epoch(epoch_s))
            .filter(|z| z.signed_distance_xz(observer.x, observer.z) <= stream_radius_m)
            .cloned()
            .collect();

        candidates.sort_by(|a, b| {
            a.priority_layer
                .cmp(&b.priority_layer)
                .then_with(|| a.trust_principal.cmp(&b.trust_principal))
                .then_with(|| b.epoch_valid_from.cmp(&a.epoch_valid_from))
                .then_with(|| a.sha256.cmp(&b.sha256))
        });

        let mut mounted: Vec<SpatialZoneDescriptor> = Vec::new();
        let mut paraconsistent = Vec::new();
        for cand in candidates {
            if let Some(winner) = mounted.iter().find(|m| {
                m.priority_layer == cand.priority_layer && m.overlaps_xz(&cand)
            }) {
                // Equal-priority parcel overlap: keep highest social-trust winner, preserve alternative!
                paraconsistent.push((winner.zone_uri.clone(), cand.zone_uri.clone()));
            } else {
                mounted.push(cand);
            }
        }
        ActiveSpatialWorldView {
            mounted_zones: mounted,
            paraconsistent_alternatives: paraconsistent,
        }
    }

    /// Single ground truth `CompositeHeightfieldSampler` (shared by CPU physics, `world.sample_ground`,
    /// and GPU displacement) with smooth SDF edge feathering between priority layers.
    pub fn sample_ground_height(&self, view: &ActiveSpatialWorldView, x: f64, z: f64) -> f64 {
        let mut height = 0.0;
        let mut initialized = false;
        for zdesc in &view.mounted_zones {
            let sd = zdesc.signed_distance_xz(x, z);
            if sd > 0.0 {
                continue;
            }
            if !initialized {
                height = zdesc.base_elevation_m;
                initialized = true;
            } else {
                let feather = zdesc.feather_margin_m.max(0.001);
                let w = ((-sd) / feather).clamp(0.0, 1.0);
                let smooth = w * w * (3.0 - 2.0 * w);
                height = height * (1.0 - smooth) + zdesc.base_elevation_m * smooth;
            }
        }
        height
    }

    /// Returns `true` if `(x, z)` is excluded for a lower-layer asset (`asset_layer < zone.priority_layer`).
    pub fn is_excluded_for_layer(
        &self,
        view: &ActiveSpatialWorldView,
        asset_layer: u8,
        x: f64,
        z: f64,
    ) -> bool {
        view.mounted_zones
            .iter()
            .filter(|zdesc| zdesc.priority_layer > asset_layer)
            .any(|zdesc| zdesc.exclusions.iter().any(|ex| ex.contains_xz(x, z)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floating_origin_rebases_at_500m_snapped_to_128m_grid_with_exact_delta() {
        let mut fo = FloatingOrigin::new(WorldPos64::new(0.0, 0.0, 0.0));
        assert!(fo.recenter_if_needed(WorldPos64::new(499.0, 10.0, 0.0)).is_none());

        let delta = fo
            .recenter_if_needed(WorldPos64::new(515.0, 10.0, 260.0))
            .expect("must rebase past 500 m");
        assert_eq!(delta.new_anchor.x, 512.0);
        assert_eq!(delta.new_anchor.z, 256.0);
        assert_eq!(delta.shift, [512.0, 0.0, 256.0]);
        assert_eq!(fo.rebase_count, 1);

        let r = fo.to_render_f32(WorldPos64::new(515.25, 10.5, 260.125));
        assert!((r[0] - 3.25).abs() < 1e-6);
        assert!((r[1] - 10.5).abs() < 1e-6);
        assert!((r[2] - 4.125).abs() < 1e-6);
    }

    #[test]
    fn continuous_world_resolves_social_trust_paraconsistent_overlap_exclusions_and_feather_height() {
        let mut reg = SpatialZoneRegistry::default();
        // Base regional terrain layer 0 (Cotter Valley)
        reg.register_zone(SpatialZoneDescriptor {
            zone_uri: "qualia://eco-intent/cotter-valley-base".into(),
            sha256: "aaaa".into(),
            min_xz: [-1000.0, -1000.0],
            max_xz: [2000.0, 2000.0],
            priority_layer: 0,
            trust_principal: SocialTrustPrincipal::SubscribedCommons,
            epoch_valid_from: 0,
            epoch_valid_until: None,
            base_elevation_m: 500.0,
            feather_margin_m: 10.0,
            edge_skirt_m: 2.0,
            exclusions: vec![],
        });
        // Community Circle site proposal (TrustedCircle wins over UntrustedSandbox on same parcel!)
        reg.register_zone(SpatialZoneDescriptor {
            zone_uri: "qualia://community/field-studio-steward".into(),
            sha256: "bbbb".into(),
            min_xz: [1480.0, 440.0],
            max_xz: [1540.0, 500.0],
            priority_layer: 2,
            trust_principal: SocialTrustPrincipal::TrustedCircle,
            epoch_valid_from: 100,
            epoch_valid_until: None,
            base_elevation_m: 504.0,
            feather_margin_m: 10.0,
            edge_skirt_m: 2.0,
            exclusions: vec![ExclusionVolume {
                min_xz: [1500.0, 460.0],
                max_xz: [1515.0, 475.0],
            }],
        });
        // Competing untrusted proposal on the same parcel -> preserved paraconsistently, never Z-fights!
        reg.register_zone(SpatialZoneDescriptor {
            zone_uri: "qualia://peer/alt-studio-proposal".into(),
            sha256: "cccc".into(),
            min_xz: [1485.0, 445.0],
            max_xz: [1535.0, 495.0],
            priority_layer: 2,
            trust_principal: SocialTrustPrincipal::UntrustedSandbox,
            epoch_valid_from: 200,
            epoch_valid_until: None,
            base_elevation_m: 510.0,
            feather_margin_m: 10.0,
            edge_skirt_m: 2.0,
            exclusions: vec![],
        });

        let view = reg.resolve_view(WorldPos64::new(1505.0, 504.0, 465.0), 100.0, 500);
        assert_eq!(view.mounted_zones.len(), 2);
        assert_eq!(view.mounted_zones[1].zone_uri, "qualia://community/field-studio-steward");
        assert_eq!(view.paraconsistent_alternatives.len(), 1);
        // ExclusionVolume suppresses layer-0 grass inside building footprint
        assert!(reg.is_excluded_for_layer(&view, 0, 1505.0, 465.0));
        assert!(!reg.is_excluded_for_layer(&view, 0, 1490.0, 450.0));
        // Smooth feathered height: 504.0 well inside studio, blended near edge (1485 = 5 m inside 10 m feather)
        assert!((reg.sample_ground_height(&view, 1510.0, 470.0) - 504.0).abs() < 1e-6);
        let edge_h = reg.sample_ground_height(&view, 1485.0, 470.0);
        assert!(edge_h > 500.5 && edge_h < 503.5, "expected smooth feather height, got {edge_h}");
    }
}
