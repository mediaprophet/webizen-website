//! Decentralized spatial Zone `.hmc` registry, paraconsistent overlap resolution, and exclusions.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::plenum_actor::SocialTrustPrincipal;
use super::floating_origin::{WorldPos64, MIN_TERRAIN_EDGE_SKIRT_M};
use super::m64_decoder::decode_m64_height_and_hydrology;
use super::m64_types::{DecodedM64StrataGrid, DEFAULT_NATURAL_REGOLITH_SHEAR_KPA};
use serde::{Deserialize, Serialize};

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
    m64_grids: Vec<(String, DecodedM64StrataGrid)>,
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
            if let Some(winner) = mounted
                .iter()
                .find(|m| m.priority_layer == cand.priority_layer && m.overlaps_xz(&cand))
            {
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

    /// Single ground truth `CompositeHeightfieldSampler`.
    pub fn sample_ground_height(&self, view: &ActiveSpatialWorldView, x: f64, z: f64) -> f64 {
        self.sample_view_ground_and_water(view, x, z).0
    }

    /// Bilinearly sample `(elevation_m, fluid_depth_m, flow_xy_mps, shear_kpa)` across mounted
    /// spatial zones and any attached `.m64` `Mode 0x02` strata grids.
    pub fn sample_view_ground_and_water(
        &self,
        view: &ActiveSpatialWorldView,
        x: f64,
        z: f64,
    ) -> (f64, f64, [f32; 2], f32) {
        let mut height = 0.0_f64;
        let mut fluid_depth = 0.0_f64;
        let mut flow_xy = [0.0_f32, 0.0_f32];
        let mut shear_kpa = DEFAULT_NATURAL_REGOLITH_SHEAR_KPA;
        let mut initialized = false;

        for zdesc in &view.mounted_zones {
            let sd = zdesc.signed_distance_xz(x, z);
            if sd > 0.0 {
                continue;
            }
            let (zh, zf, zv, zs) = if let Some(grid) = self.find_m64_grid(&zdesc.zone_uri) {
                grid.sample_bilinear_xz(zdesc.min_xz, zdesc.max_xz, x, z)
            } else {
                (
                    zdesc.base_elevation_m,
                    0.0,
                    [0.0, 0.0],
                    DEFAULT_NATURAL_REGOLITH_SHEAR_KPA,
                )
            };

            if !initialized {
                height = zh;
                fluid_depth = zf;
                flow_xy = zv;
                shear_kpa = zs;
                initialized = true;
            } else {
                let feather = zdesc.feather_margin_m.max(0.001);
                let w = ((-sd) / feather).clamp(0.0, 1.0);
                let smooth = w * w * (3.0 - 2.0 * w);
                let sf = smooth as f32;
                height = height * (1.0 - smooth) + zh * smooth;
                fluid_depth = fluid_depth * (1.0 - smooth) + zf * smooth;
                flow_xy = [
                    flow_xy[0] * (1.0 - sf) + zv[0] * sf,
                    flow_xy[1] * (1.0 - sf) + zv[1] * sf,
                ];
                shear_kpa = shear_kpa * (1.0 - sf) + zs * sf;
            }
        }
        (height, fluid_depth, flow_xy, shear_kpa)
    }

    /// Attach a decoded `Mode 0x02` `.m64` terrain/hydrology/soil-shear grid to `zone_uri`.
    pub fn attach_m64_grid(&mut self, zone_uri: impl Into<String>, grid: DecodedM64StrataGrid) {
        let uri = zone_uri.into();
        self.m64_grids.retain(|(u, _)| u != &uri);
        self.m64_grids.push((uri, grid));
    }

    /// Decode raw `.m64` container bytes and attach the resulting `Mode 0x02` grid to `zone_uri`.
    pub fn decode_and_attach_m64(
        &mut self,
        zone_uri: impl Into<String>,
        raw: &[u8],
    ) -> Result<(), String> {
        let grid = decode_m64_height_and_hydrology(raw)?;
        self.attach_m64_grid(zone_uri, grid);
        Ok(())
    }

    pub fn find_m64_grid(&self, zone_uri: &str) -> Option<&DecodedM64StrataGrid> {
        self.m64_grids
            .iter()
            .find(|(u, _)| u == zone_uri)
            .map(|(_, g)| g)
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
