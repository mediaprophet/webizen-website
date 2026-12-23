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
    /// and GPU displacement) with smooth SDF edge feathering between priority layers and bilinear
    /// `.m64` `Mode 0x02` grid sampling when mounted.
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

// ─────────────────────────────────────────────────────────────────────────────
// Native Zero-Dependency Fail-Closed `.m64` (`m64\0` v1/v2/v3) Terrain,
// Hydrology & Soil-Shear Decoder (`WP-16`)
// ─────────────────────────────────────────────────────────────────────────────

pub const M64_CONTAINER_MAGIC: [u8; 4] = *b"m64\0";
pub const E64_CONTAINER_MAGIC: [u8; 4] = *b"e64\0";
pub const M64_LRM3_MAGIC: [u8; 4] = *b"LRM3";
pub const M64_GRM3_MAGIC: [u8; 4] = *b"GRM3";
pub const M64_MODE_STRATA_COLUMN: u8 = 0x02;
pub const M64_MODE_PHASE_JUNCTURE_CSG: u8 = 0x03;
pub const M64_FLAG_LOCAL_METRIC_LRM3_BIT: u32 = 1 << 5;
pub const M64_CODEC_RAW: u8 = 0;
pub const M64_CODEC_LEGACY_PREFIX: u8 = 2;
pub const M64_CODEC_BLAKE3_TRAILER: u8 = 3;
pub const M64_BLAKE3_TRAILER_BYTES: usize = 64;
pub const M64_MAX_DECODE_BYTES: usize = 64 * 1024 * 1024;
pub const M64_MAX_CHUNKS: usize = 16_384;
pub const M64_MAX_RECORDS: usize = 4_194_304;
pub const DEFAULT_NATURAL_REGOLITH_SHEAR_KPA: f32 = 45.0;

/// Per-cell decoded hydrological & soil-mechanical properties from `M64StrataColumnRecord`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct M64CellHydrology {
    /// Flowing surface water depth (`m`), derived from `surface_fluid_depth_mm`.
    pub fluid_depth_m: f32,
    /// Horizontal 2D channel flow velocity (`[vx_mps, vz_mps]`), derived from `fluid_velocity_xy` (`mm/s`).
    pub flow_xy_mps: [f32; 2],
    /// Homogenized Mohr-Coulomb bulk shear strength (`kPa`).
    pub bulk_shear_strength_kpa: f32,
    /// Depth from surface to phreatic water table (`m`).
    pub water_table_depth_m: f32,
    /// Upper horizon ConstituentLUT index (`layer_lut_index[0]`).
    pub top_layer_lut_index: u8,
    /// Upper horizon volumetric moisture (`0..=255`).
    pub top_layer_moisture_u8: u8,
}

/// Decoded `m64\0` (`v1`, `v2`, or `v3`) `Mode 0x02` heightfield, hydrology & soil-shear grid.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DecodedM64StrataGrid {
    pub version: u32,
    pub header_bytes: usize,
    pub grid_size: [usize; 2],
    pub cell_spacing_m: f64,
    pub spatial_origin_lat_lon: [f64; 2],
    pub elevation_datum_m: f64,
    pub vertical_scale: f64,
    pub scene_local_y_offset_m: f64,
    /// True when legacy subterranean `-301.5 m` (`elevation_datum <= -100 m`) corruption was
    /// automatically detected and cleanly rebased to local ground datum.
    pub legacy_subterranean_datum_rebased: bool,
    pub applied_datum_rebase_m: f64,
    /// Row-major (`iz * nx + ix`) calibrated surface elevations in metres.
    pub heights_m: Vec<f32>,
    /// Row-major (`iz * nx + ix`) hydrological & Mohr-Coulomb soil-shear samples.
    pub cells: Vec<M64CellHydrology>,
}

impl DecodedM64StrataGrid {
    /// Bilinearly sample `(elevation_m, fluid_depth_m, flow_xy_mps, shear_kpa)` at world `(x, z)`
    /// mapped across `[min_xz, max_xz]`.
    pub fn sample_bilinear_xz(
        &self,
        min_xz: [f64; 2],
        max_xz: [f64; 2],
        x: f64,
        z: f64,
    ) -> (f64, f64, [f32; 2], f32) {
        let [nx, nz] = self.grid_size;
        if nx == 0 || nz == 0 || self.heights_m.is_empty() {
            return (0.0, 0.0, [0.0, 0.0], DEFAULT_NATURAL_REGOLITH_SHEAR_KPA);
        }
        if nx == 1 && nz == 1 {
            let c = self.cells.first().copied().unwrap_or_default();
            return (
                self.heights_m[0] as f64,
                c.fluid_depth_m as f64,
                c.flow_xy_mps,
                c.bulk_shear_strength_kpa,
            );
        }

        let span_x = (max_xz[0] - min_xz[0]).max(1.0e-6);
        let span_z = (max_xz[1] - min_xz[1]).max(1.0e-6);
        let fx = (((x - min_xz[0]) / span_x) * ((nx.saturating_sub(1)) as f64))
            .clamp(0.0, (nx.saturating_sub(1)) as f64);
        let fz = (((z - min_xz[1]) / span_z) * ((nz.saturating_sub(1)) as f64))
            .clamp(0.0, (nz.saturating_sub(1)) as f64);

        let ix0 = (fx.floor() as usize).min(nx.saturating_sub(1));
        let iz0 = (fz.floor() as usize).min(nz.saturating_sub(1));
        let ix1 = (ix0 + 1).min(nx.saturating_sub(1));
        let iz1 = (iz0 + 1).min(nz.saturating_sub(1));
        let tx = (fx - ix0 as f64).clamp(0.0, 1.0);
        let tz = (fz - iz0 as f64).clamp(0.0, 1.0);
        let txf = tx as f32;
        let tzf = tz as f32;

        let i00 = iz0 * nx + ix0;
        let i10 = iz0 * nx + ix1;
        let i01 = iz1 * nx + ix0;
        let i11 = iz1 * nx + ix1;

        let h0 = (self.heights_m[i00] as f64) * (1.0 - tx) + (self.heights_m[i10] as f64) * tx;
        let h1 = (self.heights_m[i01] as f64) * (1.0 - tx) + (self.heights_m[i11] as f64) * tx;
        let elev_m = h0 * (1.0 - tz) + h1 * tz;

        let c00 = self.cells[i00];
        let c10 = self.cells[i10];
        let c01 = self.cells[i01];
        let c11 = self.cells[i11];

        let d0 = (c00.fluid_depth_m as f64) * (1.0 - tx) + (c10.fluid_depth_m as f64) * tx;
        let d1 = (c01.fluid_depth_m as f64) * (1.0 - tx) + (c11.fluid_depth_m as f64) * tx;
        let fluid_depth_m = (d0 * (1.0 - tz) + d1 * tz).max(0.0);

        let vx0 = c00.flow_xy_mps[0] * (1.0 - txf) + c10.flow_xy_mps[0] * txf;
        let vx1 = c01.flow_xy_mps[0] * (1.0 - txf) + c11.flow_xy_mps[0] * txf;
        let vz0 = c00.flow_xy_mps[1] * (1.0 - txf) + c10.flow_xy_mps[1] * txf;
        let vz1 = c01.flow_xy_mps[1] * (1.0 - txf) + c11.flow_xy_mps[1] * txf;
        let flow_xy_mps = [vx0 * (1.0 - tzf) + vx1 * tzf, vz0 * (1.0 - tzf) + vz1 * tzf];

        let s0 = c00.bulk_shear_strength_kpa * (1.0 - txf) + c10.bulk_shear_strength_kpa * txf;
        let s1 = c01.bulk_shear_strength_kpa * (1.0 - txf) + c11.bulk_shear_strength_kpa * txf;
        let shear_kpa = (s0 * (1.0 - tzf) + s1 * tzf).max(1.0);

        (elev_m, fluid_depth_m, flow_xy_mps, shear_kpa)
    }
}

#[inline]
fn m64_crc32c_update(mut crc: u32, bytes: &[u8]) -> u32 {
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0x82F6_3B78 & mask);
        }
    }
    crc
}

#[inline]
pub fn m64_crc32c(bytes: &[u8]) -> u32 {
    !m64_crc32c_update(0xFFFF_FFFF, bytes)
}

#[inline]
fn m64_header_crc_covering_flags(hdr64: &[u8]) -> u32 {
    let crc = m64_crc32c_update(0xFFFF_FFFF, &hdr64[..0x38]);
    !m64_crc32c_update(crc, &hdr64[0x3C..0x40])
}

#[inline]
fn le_u16(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

#[inline]
fn le_i16(b: &[u8], off: usize) -> i16 {
    i16::from_le_bytes([b[off], b[off + 1]])
}

#[inline]
fn le_u32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

#[inline]
fn le_i32(b: &[u8], off: usize) -> i32 {
    i32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

#[inline]
fn le_u64(b: &[u8], off: usize) -> u64 {
    u64::from_le_bytes([
        b[off],
        b[off + 1],
        b[off + 2],
        b[off + 3],
        b[off + 4],
        b[off + 5],
        b[off + 6],
        b[off + 7],
    ])
}

#[inline]
fn le_f32(b: &[u8], off: usize) -> f32 {
    f32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

#[inline]
fn le_f64(b: &[u8], off: usize) -> f64 {
    f64::from_bits(le_u64(b, off))
}

#[derive(Clone, Copy)]
struct ParsedM64ChunkRow {
    byte_offset: usize,
    record_count: usize,
    mode: u8,
}

/// Decode an `m64\0` (`v1` `64 B`, `v2` `64 B` / `192 B` `LRM3`, or `v3` `192 B` `GRM3`) binary
/// container into calibrated terrain elevations (`m`), hydrology (`fluid_depth_m`, `flow_xy_mps`),
/// and Mohr-Coulomb soil shear (`bulk_shear_strength_kpa`).
///
/// Enforces fail-closed magic, bounds, alignment, and Castagnoli CRC-32C verification across
/// headers, extension blocks, directory entries, and every 64-byte `Mode 0x02` record.
pub fn decode_m64_height_and_hydrology(raw: &[u8]) -> Result<DecodedM64StrataGrid, String> {
    decode_m64_height_and_hydrology_with_dims(raw, None)
}

/// Decode an `m64\0` binary container with an optional expected `[nx, nz]` tile dimension check.
pub fn decode_m64_height_and_hydrology_with_dims(
    raw: &[u8],
    expected_dims: Option<[usize; 2]>,
) -> Result<DecodedM64StrataGrid, String> {
    if raw.len() < 64 {
        return Err(format!(
            "M64 container truncated: {} bytes < 64-byte header minimum",
            raw.len()
        ));
    }
    if raw.len() > M64_MAX_DECODE_BYTES {
        return Err(format!(
            "M64 container size {} exceeds {} byte decode cap",
            raw.len(),
            M64_MAX_DECODE_BYTES
        ));
    }

    let magic = &raw[0..4];
    if magic != M64_CONTAINER_MAGIC && magic != E64_CONTAINER_MAGIC {
        return Err("Invalid M64 container magic (expected 'm64\\0' or 'e64\\0')".into());
    }

    let version = le_u32(raw, 0x04);
    if !matches!(version, 1 | 2 | 3) {
        return Err(format!("Unsupported M64 container version {version}"));
    }

    let header_size_u64 = le_u64(raw, 0x08);
    let valid_header_size = match version {
        1 => header_size_u64 == 64,
        2 => header_size_u64 == 64 || header_size_u64 == 192,
        3 => header_size_u64 == 192,
        _ => false,
    };
    if !valid_header_size {
        return Err(format!(
            "Invalid M64 v{version} header_size {header_size_u64} (expected 64 or 192)"
        ));
    }
    let header_bytes = header_size_u64 as usize;
    if raw.len() < header_bytes {
        return Err("M64 container shorter than declared header_size".into());
    }

    let total_file_size = le_u64(raw, 0x10);
    if total_file_size != raw.len() as u64 {
        return Err(format!(
            "M64 total_file_size mismatch: header declares {total_file_size}, buffer has {}",
            raw.len()
        ));
    }

    let origin_lat = le_f32(raw, 0x18) as f64;
    let origin_lon = le_f32(raw, 0x1C) as f64;
    if !origin_lat.is_finite()
        || !origin_lon.is_finite()
        || !(-90.0..=90.0).contains(&origin_lat)
        || !(-180.0..=180.0).contains(&origin_lon)
    {
        return Err("M64 header spatial_origin out of valid WGS84 bounds".into());
    }

    let elevation_datum_m = le_f32(raw, 0x20) as f64;
    let vertical_scale = le_f32(raw, 0x24) as f64;
    if !elevation_datum_m.is_finite() || !vertical_scale.is_finite() || vertical_scale <= 0.0 {
        return Err("M64 header elevation_datum contains invalid or non-positive scale".into());
    }

    let chunk_table_offset_u64 = le_u64(raw, 0x28);
    let chunk_count_u64 = le_u64(raw, 0x30);
    let stored_hdr_crc = le_u32(raw, 0x38);
    let container_flags = le_u32(raw, 0x3C);

    let crc_cov = m64_header_crc_covering_flags(&raw[0..64]);
    let crc_leg = m64_crc32c(&raw[0..56]);
    if stored_hdr_crc != crc_cov && stored_hdr_crc != crc_leg {
        return Err(format!(
            "M64 header CRC-32C mismatch (stored {stored_hdr_crc:#010x}, computed {crc_cov:#010x})"
        ));
    }

    if chunk_count_u64 == 0 || chunk_count_u64 > M64_MAX_CHUNKS as u64 {
        return Err(format!("M64 chunk_count {chunk_count_u64} out of [1, {M64_MAX_CHUNKS}]"));
    }
    let chunk_count = chunk_count_u64 as usize;
    let chunk_table_offset =
        usize::try_from(chunk_table_offset_u64).map_err(|_| "M64 chunk_table_offset overflow")?;
    if chunk_table_offset % 64 != 0 {
        return Err("M64 chunk_table_offset is not 64-byte aligned".into());
    }

    // Parse optional 128-byte GRM3 (v3 georaster) or LRM3 (v2 local metric) extension header at 64..192.
    let mut grm3_dims: Option<([usize; 2], f64, [f64; 2], Option<i32>)> = None;
    let mut scene_local_y_offset_m = 0.0_f64;
    let mut metadata_end = header_bytes;

    let has_lrm3_flag = (container_flags & M64_FLAG_LOCAL_METRIC_LRM3_BIT) != 0;
    if version == 3 || (header_bytes == 192 && raw.len() >= 192 && raw[64..68] == M64_GRM3_MAGIC) {
        if raw.len() < 192 {
            return Err("M64 v3 container truncated before 192-byte GRM3 header".into());
        }
        let grm = &raw[64..192];
        if grm[0..4] != M64_GRM3_MAGIC {
            return Err("M64 v3 extension block missing 'GRM3' magic".into());
        }
        if le_u16(grm, 4) != 1 || le_u16(grm, 6) != 128 {
            return Err("Unsupported M64 GRM3 schema version or block length".into());
        }
        let grm_crc_stored = le_u32(grm, 124);
        let grm_crc_calc = m64_crc32c(&grm[..124]);
        if grm_crc_stored != grm_crc_calc {
            return Err(format!(
                "M64 GRM3 CRC-32C mismatch (stored {grm_crc_stored:#010x}, computed {grm_crc_calc:#010x})"
            ));
        }
        let width = usize::try_from(le_u64(grm, 8)).map_err(|_| "M64 GRM3 width overflow")?;
        let height = usize::try_from(le_u64(grm, 16)).map_err(|_| "M64 GRM3 height overflow")?;
        let grm_lat = le_f64(grm, 24);
        let grm_lon = le_f64(grm, 32);
        let cell_size_mm = le_u32(grm, 44);
        if width == 0 || height == 0 || cell_size_mm == 0 {
            return Err("M64 GRM3 dimensions and cell_size_mm must be positive".into());
        }
        if !grm_lat.is_finite()
            || !grm_lon.is_finite()
            || !(-90.0..=90.0).contains(&grm_lat)
            || !(-180.0..=180.0).contains(&grm_lon)
        {
            return Err("M64 GRM3 origin coordinates out of WGS84 bounds".into());
        }
        let has_nodata = grm[62];
        if has_nodata > 1 {
            return Err("M64 GRM3 invalid nodata flag".into());
        }
        let nodata_mm = if has_nodata == 1 {
            Some(le_i32(grm, 64))
        } else {
            None
        };
        grm3_dims = Some((
            [width, height],
            (cell_size_mm as f64) * 1.0e-3,
            [grm_lat, grm_lon],
            nodata_mm,
        ));
        metadata_end = 192;
    } else if has_lrm3_flag || (header_bytes == 192 && raw.len() >= 192 && raw[64..68] == M64_LRM3_MAGIC) {
        let lrm_start = if header_bytes == 192 { 64 } else { header_bytes };
        let lrm_end = lrm_start + 128;
        if raw.len() < lrm_end {
            return Err("M64 LRM3 extension block truncated".into());
        }
        let lrm = &raw[lrm_start..lrm_end];
        if lrm[0..4] != M64_LRM3_MAGIC || le_u16(lrm, 4) != 1 {
            return Err("Invalid M64 LRM3 magic or version".into());
        }
        let lrm_crc_stored = le_u32(lrm, 124);
        let lrm_crc_calc = m64_crc32c(&lrm[..124]);
        if lrm_crc_stored != lrm_crc_calc {
            return Err("M64 LRM3 header CRC-32C mismatch".into());
        }
        let y_off = le_f64(lrm, 24);
        if !y_off.is_finite() {
            return Err("M64 LRM3 origin_offset_m[1] is non-finite".into());
        }
        scene_local_y_offset_m = y_off;
        metadata_end = lrm_end;
    }

    let dir_bytes = chunk_count
        .checked_mul(64)
        .ok_or_else(|| "M64 directory byte size overflow".to_string())?;
    let dir_end = chunk_table_offset
        .checked_add(dir_bytes)
        .ok_or_else(|| "M64 directory end overflow".to_string())?;
    if chunk_table_offset < metadata_end || dir_end > raw.len() {
        return Err("M64 chunk directory bounds overlap header or exceed file size".into());
    }

    let mut chunks = Vec::with_capacity(chunk_count);
    let mut intervals: Vec<(usize, usize)> = Vec::with_capacity(chunk_count);
    let mut total_strata_records = 0usize;

    for idx in 0..chunk_count {
        let off = chunk_table_offset + idx * 64;
        let row = &raw[off..off + 64];
        let row_crc_stored = le_u32(row, 60);
        let row_crc_calc = m64_crc32c(&row[..60]);
        if row_crc_stored != row_crc_calc {
            return Err(format!(
                "M64 directory entry {idx} CRC-32C mismatch (stored {row_crc_stored:#010x}, computed {row_crc_calc:#010x})"
            ));
        }

        let byte_offset =
            usize::try_from(le_u64(row, 24)).map_err(|_| "M64 chunk byte_offset overflow")?;
        let byte_length = le_u32(row, 32) as usize;
        let record_count = le_u32(row, 36) as usize;
        let mode = row[46];
        let codec = row[47];

        if record_count == 0 {
            return Err(format!("M64 chunk {idx} has zero record_count"));
        }
        if byte_offset % 64 != 0 || byte_offset < metadata_end {
            return Err(format!("M64 chunk {idx} byte_offset misaligned or overlaps header"));
        }
        let trailer_bytes = match codec {
            M64_CODEC_RAW | M64_CODEC_LEGACY_PREFIX => 0usize,
            M64_CODEC_BLAKE3_TRAILER => M64_BLAKE3_TRAILER_BYTES,
            other => return Err(format!("Unsupported M64 chunk {idx} compression codec {other}")),
        };
        let expected_len = record_count
            .checked_mul(64)
            .and_then(|n| n.checked_add(trailer_bytes))
            .ok_or_else(|| "M64 chunk payload size overflow".to_string())?;
        if byte_length != expected_len {
            return Err(format!(
                "M64 chunk {idx} byte_length {byte_length} != expected {expected_len}"
            ));
        }
        let payload_end = byte_offset
            .checked_add(byte_length)
            .ok_or_else(|| "M64 chunk payload end overflow".to_string())?;
        if payload_end > raw.len() || (byte_offset < dir_end && payload_end > chunk_table_offset) {
            return Err(format!(
                "M64 chunk {idx} payload overlaps directory or exceeds file length"
            ));
        }

        intervals.push((byte_offset, payload_end));
        if mode == M64_MODE_STRATA_COLUMN {
            total_strata_records = total_strata_records
                .checked_add(record_count)
                .ok_or_else(|| "M64 strata record count overflow".to_string())?;
            if total_strata_records > M64_MAX_RECORDS {
                return Err("M64 strata record count exceeds safety limit".into());
            }
        }
        chunks.push(ParsedM64ChunkRow {
            byte_offset,
            record_count,
            mode,
        });
    }

    intervals.sort_unstable_by_key(|&(s, _)| s);
    if intervals.windows(2).any(|w| w[0].1 > w[1].0) {
        return Err("M64 chunk payloads overlap".into());
    }

    let strata_chunks: Vec<ParsedM64ChunkRow> = chunks
        .into_iter()
        .filter(|c| c.mode == M64_MODE_STRATA_COLUMN)
        .collect();
    if strata_chunks.is_empty() {
        return Err(
            "M64 container contains no Mode 0x02 (M64StrataColumnRecord) terrain chunks".into(),
        );
    }

    // Resolve output grid dimensions `[nx, nz]` and cell spacing.
    let (grid_size, cell_spacing_m, resolved_origin, nodata_mm) =
        if let Some((dims, spacing, orig, nodata)) = grm3_dims {
            if let Some(exp) = expected_dims {
                if exp != dims {
                    return Err(format!(
                        "M64 GRM3 grid_size {dims:?} does not match expected tile grid_size {exp:?}"
                    ));
                }
            }
            (dims, spacing, orig, nodata)
        } else if let Some([exp_nx, exp_nz]) = expected_dims {
            let needed = exp_nx
                .checked_mul(exp_nz)
                .ok_or_else(|| "Expected grid dimensions overflow".to_string())?;
            if needed == 0 || needed != total_strata_records {
                return Err(format!(
                    "M64 Mode 0x02 record count {total_strata_records} != expected {exp_nx}x{exp_nz} ({needed})"
                ));
            }
            ([exp_nx, exp_nz], 1.0, [origin_lat, origin_lon], None)
        } else {
            let side = (total_strata_records as f64).sqrt().round() as usize;
            if side == 0 || side * side != total_strata_records {
                return Err(format!(
                    "M64 v{version} record count {total_strata_records} is non-square without GRM3 or descriptor dimensions"
                ));
            }
            ([side, side], 1.0, [origin_lat, origin_lon], None)
        };

    let [nx, nz] = grid_size;
    let out_count = nx
        .checked_mul(nz)
        .ok_or_else(|| "M64 output grid overflow".to_string())?;
    let mut raw_heights_m = Vec::with_capacity(out_count);
    let mut cells = Vec::with_capacity(out_count);

    let decode_one_record = |rec: &[u8]| -> Result<(f64, M64CellHydrology), String> {
        let rec_crc_stored = le_u32(rec, 60);
        let rec_crc_calc = m64_crc32c(&rec[..60]);
        if rec_crc_stored != rec_crc_calc {
            return Err(format!(
                "M64 Mode 0x02 record CRC-32C mismatch (stored {rec_crc_stored:#010x}, computed {rec_crc_calc:#010x})"
            ));
        }
        let elev_mm = le_i32(rec, 0);
        let effective_mm = if nodata_mm == Some(elev_mm) {
            (elevation_datum_m * 1000.0).round() as i32
        } else {
            elev_mm
        };
        let water_table_mm = le_u16(rec, 4);
        let fluid_depth_mm = le_u16(rec, 6);
        let vx_mm_s = le_i16(rec, 8);
        let vz_mm_s = le_i16(rec, 10);
        let top_lut = rec[28];
        let top_moist = rec[34];
        let raw_shear_kpa = le_u16(rec, 52);

        let elev_m = (effective_mm as f64) * 1.0e-3 * vertical_scale + scene_local_y_offset_m;
        let shear_kpa = if raw_shear_kpa == 0 {
            DEFAULT_NATURAL_REGOLITH_SHEAR_KPA
        } else {
            raw_shear_kpa as f32
        };

        Ok((
            elev_m,
            M64CellHydrology {
                fluid_depth_m: (fluid_depth_mm as f32) * 1.0e-3,
                flow_xy_mps: [(vx_mm_s as f32) * 1.0e-3, (vz_mm_s as f32) * 1.0e-3],
                bulk_shear_strength_kpa: shear_kpa,
                water_table_depth_m: (water_table_mm as f32) * 1.0e-3,
                top_layer_lut_index: top_lut,
                top_layer_moisture_u8: top_moist,
            },
        ))
    };

    if grm3_dims.is_some() {
        // v3 GRM3 tiled 64x64 chunk layout (`sample_location` in `qualia-core-db`).
        let chunks_x = nx.div_ceil(64);
        let chunks_y = nz.div_ceil(64);
        if strata_chunks.len() != chunks_x * chunks_y
            || strata_chunks.iter().any(|c| c.record_count != 4096)
        {
            return Err("M64 v3 GRM3 chunk table does not match 64x64 chunk grid".into());
        }
        // Validate CRC on any padded border cells as well so corrupt padding still fails closed.
        for sc in &strata_chunks {
            for r_i in 0..sc.record_count {
                let rec = &raw[sc.byte_offset + r_i * 64..sc.byte_offset + (r_i + 1) * 64];
                if le_u32(rec, 60) != m64_crc32c(&rec[..60]) {
                    return Err("M64 v3 padded record CRC-32C mismatch".into());
                }
            }
        }
        for iz in 0..nz {
            for ix in 0..nx {
                let chunk_idx = (iz / 64) * chunks_x + (ix / 64);
                let rec_idx = (iz % 64) * 64 + (ix % 64);
                let sc = strata_chunks[chunk_idx];
                let rec_off = sc.byte_offset + rec_idx * 64;
                let (elev_m, hydro) = decode_one_record(&raw[rec_off..rec_off + 64])?;
                raw_heights_m.push(elev_m);
                cells.push(hydro);
            }
        }
    } else {
        // Sequential row-major Mode 0x02 records across v1/v2 strata chunks.
        for sc in &strata_chunks {
            for r_i in 0..sc.record_count {
                let rec_off = sc.byte_offset + r_i * 64;
                let (elev_m, hydro) = decode_one_record(&raw[rec_off..rec_off + 64])?;
                raw_heights_m.push(elev_m);
                cells.push(hydro);
            }
        }
    }

    // Automatic sanity guard against legacy subterranean `-301.5 m` catchment datum corruption:
    // Legacy `catchment-600m.m64` accidentally wrote horizontal half-span `-300.0 m` into
    // `elevation_datum[0] = -300.0`, shifting all terrestrial valley elevations underground
    // to `-301.5 m .. -241.7 m`. Detect when the entire grid lies below `-100.0 m` with a
    // negative subterranean datum (or uniform ~-300 m offset) and cleanly rebase to local datum!
    let mut min_elev = f64::INFINITY;
    let mut max_elev = f64::NEG_INFINITY;
    for &h in &raw_heights_m {
        if !h.is_finite() {
            return Err("M64 decoded non-finite surface elevation".into());
        }
        min_elev = min_elev.min(h);
        max_elev = max_elev.max(h);
    }

    let (legacy_subterranean_datum_rebased, applied_datum_rebase_m) =
        if max_elev < -100.0 && min_elev > -1_000.0 {
            let rebase = if elevation_datum_m <= -100.0 {
                -elevation_datum_m
            } else {
                300.0
            };
            (true, rebase)
        } else {
            (false, 0.0)
        };

    let mut heights_m = Vec::with_capacity(raw_heights_m.len());
    for h in raw_heights_m {
        let calibrated = h + applied_datum_rebase_m;
        if !(-500.0..=9_000.0).contains(&calibrated) {
            return Err(format!(
                "M64 calibrated elevation {calibrated:.2} m outside terrestrial bounds [-500, 9000]"
            ));
        }
        heights_m.push(calibrated as f32);
    }

    Ok(DecodedM64StrataGrid {
        version,
        header_bytes,
        grid_size,
        cell_spacing_m,
        spatial_origin_lat_lon: resolved_origin,
        elevation_datum_m,
        vertical_scale,
        scene_local_y_offset_m,
        legacy_subterranean_datum_rebased,
        applied_datum_rebase_m,
        heights_m,
        cells,
    })
}

// ─────────────────────────────────────────────────────────────────────────────
// Four-Stratum Bitemporal Earth Clock & Evaluator (`WP-21`, `WP-23`, `EARTH-01..05`)
// ─────────────────────────────────────────────────────────────────────────────

/// Scenario / counterfactual branch discriminant (`branch_q`) for bitemporal Earth evaluation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScenarioBranch {
    /// `q = 0`: Observed empirical / historical trajectory.
    #[default]
    EmpiricalBaseline,
    /// `q = 1`: 2027+ / 2050 cooperative commons microgrid, phytoremediation & riparian restoration.
    CooperativeCommons2050,
    /// `q = 2`: El Niño multi-year drought hydrological stress regime.
    DroughtStressRegime,
    /// `q = 3`: La Niña high-discharge montane flood pulse regime.
    StormFloodRegime,
    /// Arbitrary structured civics.au counterfactual branch identifier.
    Counterfactual(u16),
}

/// Unified Bitemporal Earth Clock normalizing all legacy epoch strings and calendar years
/// (`"present" | "nearFuture"`, `"Pre-2013" | "2013-2026" | "2027+"`, `"1788..=2050"`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BitemporalEarthClock {
    pub valid_year: f64,
    pub transaction_unix_s: i64,
    pub scenario_branch: ScenarioBranch,
}

impl Default for BitemporalEarthClock {
    fn default() -> Self {
        Self {
            valid_year: 2026.0,
            transaction_unix_s: 1_798_000_000,
            scenario_branch: ScenarioBranch::EmpiricalBaseline,
        }
    }
}

impl BitemporalEarthClock {
    pub fn new(
        valid_year: f64,
        transaction_unix_s: i64,
        scenario_branch: ScenarioBranch,
    ) -> Self {
        let clamped = if valid_year.is_finite() {
            valid_year.clamp(1788.0, 2050.0)
        } else {
            2026.0
        };
        Self {
            valid_year: clamped,
            transaction_unix_s,
            scenario_branch,
        }
    }

    /// Normalize all three legacy epoch vocabularies (`"present" | "nearFuture"`,
    /// `"Pre-2013" | "2013-2026" | "2027+"`, and calendar years `1788..=2050`, plus
    /// `"palaeo"`, `"pastoral"`, `"recent"`, `"1980s"`) into a canonical [`BitemporalEarthClock`].
    pub fn from_legacy_epoch(raw: &str, transaction_unix_s: i64) -> Self {
        let trimmed = raw.trim();
        let lower = trimmed.to_ascii_lowercase();
        match lower.as_str() {
            "" | "present" | "2013-2026" | "current" | "now" => {
                Self::new(2026.0, transaction_unix_s, ScenarioBranch::EmpiricalBaseline)
            }
            "nearfuture" | "near_future" | "near-future" | "2027+" => Self::new(
                2038.0,
                transaction_unix_s,
                ScenarioBranch::CooperativeCommons2050,
            ),
            "pre-2013" | "pre2013" | "pre_2013" => {
                Self::new(1996.0, transaction_unix_s, ScenarioBranch::EmpiricalBaseline)
            }
            "palaeo" | "pre-1788" | "pre1788" => {
                Self::new(1788.0, transaction_unix_s, ScenarioBranch::EmpiricalBaseline)
            }
            "pastoral" => {
                Self::new(1855.0, transaction_unix_s, ScenarioBranch::EmpiricalBaseline)
            }
            "recent" | "1980s" => {
                Self::new(1984.0, transaction_unix_s, ScenarioBranch::EmpiricalBaseline)
            }
            _ => {
                // Handle decade strings like "1920s", "2050+" or exact decimal years "1834", "2003.2".
                let cleaned = lower
                    .trim_end_matches('+')
                    .trim_end_matches('s')
                    .trim();
                let parsed = cleaned.parse::<f64>().ok().filter(|v| v.is_finite());
                let mut year = parsed.unwrap_or(2026.0);
                if lower.ends_with('s') && parsed.is_some() && (year % 10.0).abs() < 1.0e-6 {
                    year += 4.0;
                }
                let clamped = year.clamp(1788.0, 2050.0);
                let branch = if clamped > 2026.5 {
                    ScenarioBranch::CooperativeCommons2050
                } else {
                    ScenarioBranch::EmpiricalBaseline
                };
                Self::new(clamped, transaction_unix_s, branch)
            }
        }
    }

    pub const fn with_branch(mut self, branch: ScenarioBranch) -> Self {
        self.scenario_branch = branch;
        self
    }

    /// Approximate International Atomic Time (`TAI`) seconds relative to 1970-01-01T00:00:00 TAI.
    pub fn valid_time_tai_s(&self) -> i64 {
        const SECONDS_PER_TROPICAL_YEAR: f64 = 31_556_925.2;
        const TAI_MINUS_UTC_S: f64 = 37.0;
        (((self.valid_year - 1970.0) * SECONDS_PER_TROPICAL_YEAR) + TAI_MINUS_UTC_S).round()
            as i64
    }
}

/// Geometry footprint for reversible `Mode 0x03` anthropogenic cut-and-fill earthworks (Stratum 4).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum EarthworkFootprint {
    /// Road cut/fill corridor with batter slope apron (`Cotter Rd`, `Paddy's River Rd`).
    RoadCorridor {
        ax: f64,
        az: f64,
        bx: f64,
        bz: f64,
        half_width_m: f64,
        batter_margin_m: f64,
    },
    /// Bridge abutment or cleared camp / Community Grounds terrace pad.
    TerracePad {
        cx: f64,
        cz: f64,
        half_w_m: f64,
        half_d_m: f64,
        batter_margin_m: f64,
        yaw_rad: f64,
    },
}

impl EarthworkFootprint {
    /// Smooth spatial influence weight in `[0.0, 1.0]` at `(x, z)` (`1.0` on pad/carriageway,
    /// C1 smoothstep across `batter_margin_m`, `0.0` outside).
    pub fn spatial_influence_01(&self, x: f64, z: f64) -> f64 {
        match *self {
            Self::RoadCorridor {
                ax,
                az,
                bx,
                bz,
                half_width_m,
                batter_margin_m,
            } => {
                let abx = bx - ax;
                let abz = bz - az;
                let len_sq = abx * abx + abz * abz;
                let t = if len_sq <= 1.0e-12 {
                    0.0
                } else {
                    (((x - ax) * abx + (z - az) * abz) / len_sq).clamp(0.0, 1.0)
                };
                let px = ax + t * abx;
                let pz = az + t * abz;
                let dist = (x - px).hypot(z - pz);
                let hw = half_width_m.max(0.1);
                if dist <= hw {
                    1.0
                } else {
                    let batter = batter_margin_m.max(0.25);
                    let u = (1.0 - (dist - hw) / batter).clamp(0.0, 1.0);
                    u * u * (3.0 - 2.0 * u)
                }
            }
            Self::TerracePad {
                cx,
                cz,
                half_w_m,
                half_d_m,
                batter_margin_m,
                yaw_rad,
            } => {
                let dx = x - cx;
                let dz = z - cz;
                let (sy, cy) = yaw_rad.sin_cos();
                let lx = (dx * cy - dz * sy).abs();
                let lz = (dx * sy + dz * cy).abs();
                let ox = (lx - half_w_m.max(0.1)).max(0.0);
                let oz = (lz - half_d_m.max(0.1)).max(0.0);
                let over = ox.hypot(oz);
                if over <= 0.0 {
                    1.0
                } else {
                    let batter = batter_margin_m.max(0.25);
                    let u = (1.0 - over / batter).clamp(0.0, 1.0);
                    u * u * (3.0 - 2.0 * u)
                }
            }
        }
    }
}

/// Reversible `Mode 0x03` anthropogenic earthwork modifier (Stratum 4).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnthropogenicEarthworkModifier {
    pub id: String,
    pub valid_from_year: f64,
    pub seal_upgrade_year: Option<f64>,
    pub construction_ramp_years: f64,
    /// Vertical cut (`< 0`) or fill (`> 0`) delta applied relative to Stratum 1 regolith (`m`).
    pub cut_fill_delta_m: f64,
    /// Unsealed compacted gravel / abutment shear strength (`kPa`).
    pub unsealed_shear_kpa: f32,
    /// Sealed bitumen / engineered slab shear strength (`kPa`) once `valid_year >= seal_upgrade_year`.
    pub sealed_shear_kpa: f32,
    /// When `true`, modern 2026 LiDAR `.m64` tiles already contain this earthwork baked in,
    /// so rewinding to `1834` (`w_i = 0`) subtracts `cut_fill_delta_m` to restore natural regolith!
    pub baked_in_modern_lidar: bool,
    pub footprint: EarthworkFootprint,
}

impl AnthropogenicEarthworkModifier {
    /// Temporal activation weight $w_i(t) \in [0.0, 1.0]$.
    /// Strictly `0.0` before `valid_from_year` (e.g. `w_i(1834.0) == 0.0` for `>= 1912` roads & `>= 1975` pads).
    pub fn temporal_weight_01(&self, valid_year: f64) -> f64 {
        if valid_year < self.valid_from_year {
            return 0.0;
        }
        let ramp = self.construction_ramp_years.max(0.05);
        let u = ((valid_year - self.valid_from_year) / ramp).clamp(0.0, 1.0);
        u * u * (3.0 - 2.0 * u)
    }

    pub fn effective_constructed_shear_kpa(&self, valid_year: f64) -> f32 {
        if let Some(seal_yr) = self.seal_upgrade_year {
            if valid_year >= seal_yr {
                let u = ((valid_year - seal_yr) / 1.5).clamp(0.0, 1.0) as f32;
                let s = u * u * (3.0 - 2.0 * u);
                return self.unsealed_shear_kpa * (1.0 - s) + self.sealed_shear_kpa * s;
            }
        }
        self.unsealed_shear_kpa
    }
}

/// Complete Four-Stratum Bitemporal Earth evaluation at `(x, z)` and [`BitemporalEarthClock`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FourStratumSample {
    /// Stratum 1: Pre-excavation geological regolith / bedrock surface elevation (`m`).
    pub regolith_baseline_m: f64,
    /// Stratum 2: Continuous river discharge $Q(t)$ (`m^3/s`).
    pub river_discharge_m3s: f64,
    /// Stratum 2: Water-surface elevation offset (`m`) relative to 2026 calibrated e-flow datum.
    pub water_surface_offset_m: f64,
    /// Stratum 2: Effective local flowing water depth (`m`).
    pub fluid_depth_m: f64,
    /// Stratum 2: Effective 2D water flow velocity (`[vx_mps, vz_mps]`).
    pub flow_xy_mps: [f32; 2],
    /// Stratum 3: Continuous species allometric age factor $a_k(t) \in [0.15, 1.35]$.
    pub species_age_factor: f64,
    /// Stratum 3: Post-2003 Canberra bushfire canopy recovery factor in `[0.18, 1.0]`.
    pub canopy_fire_recovery_01: f64,
    /// Stratum 3: Residual bark char intensity in `[0.0, 1.0]`.
    pub fire_char_intensity_01: f64,
    /// Stratum 4: Active anthropogenic earthwork temporal*spatial weight $w_i(t) \in [0.0, 1.0]$.
    pub earthwork_weight_01: f64,
    /// Stratum 4: Net anthropogenic cut/fill vertical delta applied over Stratum 1 (`m`).
    pub earthwork_cut_fill_delta_m: f64,
    /// Final composed surface elevation (`regolith_baseline_m + earthwork_cut_fill_delta_m`).
    pub effective_elevation_m: f64,
    /// Final composed Mohr-Coulomb surface shear strength (`kPa`).
    pub effective_shear_kpa: f32,
}

/// Unified Four-Stratum Bitemporal Earth Evaluator (`WP-21`, `WP-23`, `EARTH-01..05`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FourStratumEarthEvaluator {
    pub earthworks: Vec<AnthropogenicEarthworkModifier>,
    /// Reference mature woodland cohort germination year for default Stratum 3 evaluation.
    pub reference_germination_year: f64,
}

impl Default for FourStratumEarthEvaluator {
    fn default() -> Self {
        Self::cotter_bend_default()
    }
}

impl FourStratumEarthEvaluator {
    /// Canonical SE Australia / Cotter Bend four-stratum configuration:
    /// - Cotter Road cut (`valid >= 1912`, bitumen sealed `1968`)
    /// - Paddy's River Road approach cut (`valid >= 1912`, sealed `1972`)
    /// - Cotter River timber/concrete bridge abutment (`valid >= 1915`)
    /// - Cotter Campground cleared terrace pad (`valid >= 1975`)
    /// - Community Grounds terrace pad (`valid >= 1978`, cooperative upgrade `2028`)
    pub fn cotter_bend_default() -> Self {
        Self {
            reference_germination_year: 1945.0,
            earthworks: vec![
                AnthropogenicEarthworkModifier {
                    id: "cotter-road-cut".into(),
                    valid_from_year: 1912.0,
                    seal_upgrade_year: Some(1968.0),
                    construction_ramp_years: 2.0,
                    cut_fill_delta_m: -0.68,
                    unsealed_shear_kpa: 240.0,
                    sealed_shear_kpa: 950.0,
                    baked_in_modern_lidar: true,
                    footprint: EarthworkFootprint::RoadCorridor {
                        ax: -280.0,
                        az: 148.0,
                        bx: 280.0,
                        bz: 148.0,
                        half_width_m: 4.5,
                        batter_margin_m: 5.5,
                    },
                },
                AnthropogenicEarthworkModifier {
                    id: "paddys-river-road-cut".into(),
                    valid_from_year: 1912.0,
                    seal_upgrade_year: Some(1972.0),
                    construction_ramp_years: 2.0,
                    cut_fill_delta_m: -0.54,
                    unsealed_shear_kpa: 225.0,
                    sealed_shear_kpa: 920.0,
                    baked_in_modern_lidar: true,
                    footprint: EarthworkFootprint::RoadCorridor {
                        ax: 38.0,
                        az: -260.0,
                        bx: 52.0,
                        bz: 260.0,
                        half_width_m: 4.0,
                        batter_margin_m: 5.0,
                    },
                },
                AnthropogenicEarthworkModifier {
                    id: "cotter-bridge-abutment".into(),
                    valid_from_year: 1915.0,
                    seal_upgrade_year: Some(1965.0),
                    construction_ramp_years: 1.5,
                    cut_fill_delta_m: 0.95,
                    unsealed_shear_kpa: 480.0,
                    sealed_shear_kpa: 1200.0,
                    baked_in_modern_lidar: true,
                    footprint: EarthworkFootprint::TerracePad {
                        cx: 0.0,
                        cz: 148.0,
                        half_w_m: 8.5,
                        half_d_m: 5.5,
                        batter_margin_m: 4.0,
                        yaw_rad: 0.0,
                    },
                },
                AnthropogenicEarthworkModifier {
                    id: "cotter-camp-terrace-pad".into(),
                    valid_from_year: 1975.0,
                    seal_upgrade_year: None,
                    construction_ramp_years: 1.5,
                    cut_fill_delta_m: -0.42,
                    unsealed_shear_kpa: 195.0,
                    sealed_shear_kpa: 195.0,
                    baked_in_modern_lidar: true,
                    footprint: EarthworkFootprint::TerracePad {
                        cx: 28.0,
                        cz: 18.0,
                        half_w_m: 12.0,
                        half_d_m: 16.0,
                        batter_margin_m: 3.5,
                        yaw_rad: 0.0,
                    },
                },
                AnthropogenicEarthworkModifier {
                    id: "community-grounds-terrace-pad".into(),
                    valid_from_year: 1978.0,
                    seal_upgrade_year: Some(2028.0),
                    construction_ramp_years: 1.5,
                    cut_fill_delta_m: -0.36,
                    unsealed_shear_kpa: 210.0,
                    sealed_shear_kpa: 420.0,
                    baked_in_modern_lidar: true,
                    footprint: EarthworkFootprint::TerracePad {
                        cx: 52.0,
                        cz: 148.0,
                        half_w_m: 28.0,
                        half_d_m: 24.0,
                        batter_margin_m: 6.5,
                        yaw_rad: 0.0,
                    },
                },
            ],
        }
    }

    pub fn add_earthwork(&mut self, modifier: AnthropogenicEarthworkModifier) {
        self.earthworks.retain(|m| m.id != modifier.id);
        self.earthworks.push(modifier);
    }

    /// Evaluate Stratum 2 hydrological discharge $Q(t)$ (`m^3/s`) and water-surface elevation
    /// offset (`m`) across historical Cotter River dam regimes and seasonal/climate branches.
    pub fn evaluate_hydrology_flux(&self, clock: &BitemporalEarthClock) -> (f64, f64) {
        let yr = clock.valid_year;
        // Historical dam regulation regime transitions:
        // - < 1915: Natural unregulated montane Cotter River & chains-of-ponds (~4.80 m^3/s, +0.18 m)
        // - 1915..1951: Original 1915 Cotter concrete gravity dam (~2.60 m^3/s, +0.04 m)
        // - 1951..2013: Raised 1951 Cotter + Bendora/Corin diversions (~1.35 m^3/s, -0.11 m; Millennium Drought dip 2001..2009)
        // - >= 2013: Enlarged Cotter Dam (80 m RCC) mandated environmental release (~2.15 m^3/s, 0.00 m datum)
        let (mut q_m3s, mut wl_offset_m) = if yr < 1915.0 {
            (4.80, 0.18)
        } else if yr < 1951.0 {
            let u = ((yr - 1915.0) / 2.0).clamp(0.0, 1.0);
            let s = u * u * (3.0 - 2.0 * u);
            (4.80 + (2.60 - 4.80) * s, 0.18 + (0.04 - 0.18) * s)
        } else if yr < 2013.0 {
            let u = ((yr - 1951.0) / 2.0).clamp(0.0, 1.0);
            let s = u * u * (3.0 - 2.0 * u);
            let base_q = 2.60 + (1.35 - 2.60) * s;
            let base_wl = 0.04 + (-0.11 - 0.04) * s;
            // Millennium Drought (2001..2010) Gaussian dip centered at 2006.5
            let drought_gauss = (-((yr - 2006.5) / 3.2).powi(2)).exp();
            (base_q - 0.58 * drought_gauss, base_wl - 0.10 * drought_gauss)
        } else {
            let u = ((yr - 2013.0) / 1.5).clamp(0.0, 1.0);
            let s = u * u * (3.0 - 2.0 * u);
            (1.35 + (2.15 - 1.35) * s, -0.11 + (0.0 - (-0.11)) * s)
        };

        // Seasonal spring snowmelt / autumn baseflow modulation from fractional year.
        let frac = yr.rem_euclid(1.0);
        let seasonal = (core::f64::consts::TAU * (frac - 0.78)).cos();
        q_m3s *= 1.0 + 0.18 * seasonal;
        wl_offset_m += 0.04 * seasonal;

        // Scenario branch modulation.
        match clock.scenario_branch {
            ScenarioBranch::EmpiricalBaseline => {}
            ScenarioBranch::CooperativeCommons2050 => {
                q_m3s *= 1.12;
                wl_offset_m += 0.06;
            }
            ScenarioBranch::DroughtStressRegime => {
                q_m3s *= 0.42;
                wl_offset_m -= 0.24;
            }
            ScenarioBranch::StormFloodRegime => {
                q_m3s *= 3.80;
                wl_offset_m += 0.85;
            }
            ScenarioBranch::Counterfactual(code) => {
                let phase = ((code % 11) as f64 - 5.0) * 0.03;
                q_m3s = (q_m3s * (1.0 + phase)).max(0.25);
                wl_offset_m += phase * 0.5;
            }
        }

        (q_m3s.max(0.15), wl_offset_m)
    }

    /// Evaluate Stratum 3 continuous species allometric age factor $a_k(t) \in [0.15, 1.35]$
    /// and post-2003 Canberra bushfire (`2003.05`) canopy recovery & bark-char decay.
    pub fn evaluate_ecology_and_fire(
        &self,
        clock: &BitemporalEarthClock,
        cohort_germination_year: Option<f64>,
    ) -> (f64, f64, f64) {
        let yr = clock.valid_year;
        let germ = cohort_germination_year.unwrap_or(self.reference_germination_year);
        // Continuous smooth allometric age curve (never binary pop-in), strictly in [0.15, 1.35].
        // Pre-germination epochs smoothly represent predecessor uneven-aged woodland cohorts
        // while post-germination years grow monotonically from sapling (0.15) to veteran crown (1.35).
        let raw_age_yrs = if yr >= germ {
            yr - germ
        } else {
            // Smooth multi-generational pre-clearing uneven-aged stand envelope in historical epochs
            55.0 + 25.0 * ((germ - yr) * 0.04).tanh()
        };
        let normalized_growth = 0.15 + 1.20 * (1.0 - (-raw_age_yrs / 48.0).exp());
        let species_age_factor = normalized_growth.clamp(0.15, 1.35);

        // January 18, 2003 Canberra / Cotter bushfire disturbance & epicormic recovery.
        const CANBERRA_BUSHFIRE_YEAR: f64 = 2003.05;
        let (canopy_fire_recovery_01, fire_char_intensity_01) = if yr < CANBERRA_BUSHFIRE_YEAR {
            (1.0, 0.0)
        } else {
            let dt = yr - CANBERRA_BUSHFIRE_YEAR;
            let recovery = (1.0 - 0.82 * (-dt / 8.5).exp()).clamp(0.18, 1.0);
            let char_residue = (0.92 * (-dt / 14.0).exp()).clamp(0.0, 1.0);
            (recovery, char_residue)
        };

        (
            species_age_factor,
            canopy_fire_recovery_01,
            fire_char_intensity_01,
        )
    }

    /// Evaluate all four temporal strata at `(x, z)` over a base terrain/hydrology sample.
    pub fn evaluate_at(
        &self,
        x: f64,
        z: f64,
        clock: &BitemporalEarthClock,
        sampled_elevation_m: f64,
        sampled_fluid_depth_m: f64,
        sampled_flow_xy_mps: [f32; 2],
        sampled_shear_kpa: f32,
        source_is_modern_surveyed_m64: bool,
    ) -> FourStratumSample {
        // Stratum 1 + Stratum 4: Recover pre-excavation geological regolith baseline if the
        // loaded `.m64` DEM comes from modern 2026 LiDAR, then apply reversible `w_i(t)` cuts/fills!
        let mut regolith_baseline_m = sampled_elevation_m;
        let mut natural_regolith_shear = sampled_shear_kpa;
        let mut any_modern_baked_hit = 0.0_f64;

        if source_is_modern_surveyed_m64 {
            for ew in &self.earthworks {
                if ew.baked_in_modern_lidar {
                    let sp = ew.footprint.spatial_influence_01(x, z);
                    if sp > 0.0 {
                        regolith_baseline_m -= sp * ew.cut_fill_delta_m;
                        any_modern_baked_hit = any_modern_baked_hit.max(sp);
                    }
                }
            }
            if any_modern_baked_hit > 0.0 {
                // Pre-excavation regolith beneath modern roadbase reverts to natural woodland loam shear.
                let sf = any_modern_baked_hit as f32;
                natural_regolith_shear = sampled_shear_kpa * (1.0 - sf)
                    + DEFAULT_NATURAL_REGOLITH_SHEAR_KPA * sf;
            }
        }

        let mut earthwork_cut_fill_delta_m = 0.0_f64;
        let mut earthwork_weight_01 = 0.0_f64;
        let mut effective_shear_kpa = natural_regolith_shear;

        for ew in &self.earthworks {
            let w_t = ew.temporal_weight_01(clock.valid_year);
            if w_t <= 0.0 {
                continue;
            }
            let w_s = ew.footprint.spatial_influence_01(x, z);
            let w = w_t * w_s;
            if w <= 0.0 {
                continue;
            }
            earthwork_cut_fill_delta_m += w * ew.cut_fill_delta_m;
            earthwork_weight_01 = earthwork_weight_01.max(w);
            let target_shear = ew.effective_constructed_shear_kpa(clock.valid_year);
            let wf = w as f32;
            effective_shear_kpa = effective_shear_kpa * (1.0 - wf) + target_shear * wf;
        }

        let effective_elevation_m = regolith_baseline_m + earthwork_cut_fill_delta_m;

        // Stratum 2: Hydrological flux & water-surface elevation offset.
        let (river_discharge_m3s, water_surface_offset_m) = self.evaluate_hydrology_flux(clock);
        let q_scale = (river_discharge_m3s / 2.15).sqrt() as f32;
        let fluid_depth_m = if sampled_fluid_depth_m > 0.001 {
            (sampled_fluid_depth_m + water_surface_offset_m).max(0.0)
        } else {
            0.0
        };
        let flow_xy_mps = if fluid_depth_m > 0.0 {
            [
                sampled_flow_xy_mps[0] * q_scale,
                sampled_flow_xy_mps[1] * q_scale,
            ]
        } else {
            [0.0, 0.0]
        };

        // Stratum 3: Ecological succession & post-2003 Canberra bushfire canopy recovery.
        let (species_age_factor, canopy_fire_recovery_01, fire_char_intensity_01) =
            self.evaluate_ecology_and_fire(clock, None);

        FourStratumSample {
            regolith_baseline_m,
            river_discharge_m3s,
            water_surface_offset_m,
            fluid_depth_m,
            flow_xy_mps,
            species_age_factor,
            canopy_fire_recovery_01,
            fire_char_intensity_01,
            earthwork_weight_01,
            earthwork_cut_fill_delta_m,
            effective_elevation_m,
            effective_shear_kpa,
        }
    }
}

/// Mounted standalone `.m64` terrain chunk entry in [`PlenumWorld`].
#[derive(Clone, Debug)]
pub struct MountedM64Chunk {
    pub chunk_id: String,
    pub min_xz: [f64; 2],
    pub max_xz: [f64; 2],
    pub grid: DecodedM64StrataGrid,
}

impl MountedM64Chunk {
    pub fn contains_xz(&self, x: f64, z: f64) -> bool {
        x >= self.min_xz[0] && x <= self.max_xz[0] && z >= self.min_xz[1] && z <= self.max_xz[1]
    }
}

/// Unified continuous planetary & catchment substrate coupling [`SpatialZoneRegistry`],
/// bilinear `Mode 0x02` `.m64` grids, and the [`FourStratumEarthEvaluator`].
#[derive(Clone, Debug)]
pub struct PlenumWorld {
    pub floating_origin: FloatingOrigin,
    pub zone_registry: SpatialZoneRegistry,
    pub clock: BitemporalEarthClock,
    pub strata_evaluator: FourStratumEarthEvaluator,
    pub m64_chunks: Vec<MountedM64Chunk>,
    pub stream_radius_m: f64,
}

impl Default for PlenumWorld {
    fn default() -> Self {
        Self::new(WorldPos64::new(0.0, 0.0, 0.0))
    }
}

impl PlenumWorld {
    pub fn new(initial_origin: WorldPos64) -> Self {
        #[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
        let floating_origin = FloatingOrigin::new(initial_origin, ScaleRegime::LocalEnu);
        #[cfg(not(all(target_arch = "wasm32", feature = "qualia-runtime")))]
        let floating_origin = FloatingOrigin::new(initial_origin);

        Self {
            floating_origin,
            zone_registry: SpatialZoneRegistry::default(),
            clock: BitemporalEarthClock::default(),
            strata_evaluator: FourStratumEarthEvaluator::cotter_bend_default(),
            m64_chunks: Vec::new(),
            stream_radius_m: 1_600.0,
        }
    }

    pub fn set_clock(&mut self, clock: BitemporalEarthClock) {
        self.clock = clock;
    }

    pub fn set_epoch_str(&mut self, legacy_or_year: &str, transaction_unix_s: i64) {
        self.clock = BitemporalEarthClock::from_legacy_epoch(legacy_or_year, transaction_unix_s);
    }

    /// Decode and mount a `Mode 0x02` `.m64` terrain/hydrology chunk covering `[min_xz, max_xz]`.
    pub fn mount_m64_bytes(
        &mut self,
        chunk_id: impl Into<String>,
        min_xz: [f64; 2],
        max_xz: [f64; 2],
        raw: &[u8],
    ) -> Result<(), String> {
        let grid = decode_m64_height_and_hydrology(raw)?;
        self.mount_decoded_m64(chunk_id, min_xz, max_xz, grid);
        Ok(())
    }

    pub fn mount_decoded_m64(
        &mut self,
        chunk_id: impl Into<String>,
        min_xz: [f64; 2],
        max_xz: [f64; 2],
        grid: DecodedM64StrataGrid,
    ) {
        let id = chunk_id.into();
        self.m64_chunks.retain(|c| c.chunk_id != id);
        self.m64_chunks.push(MountedM64Chunk {
            chunk_id: id,
            min_xz,
            max_xz,
            grid,
        });
    }

    /// True if any mounted `Mode 0x02` `.m64` grid covers `(x, z)`.
    pub fn has_m64_coverage_at(&self, x: f64, z: f64) -> bool {
        if self.m64_chunks.iter().any(|c| c.contains_xz(x, z)) {
            return true;
        }
        let view = self.zone_registry.resolve_view(
            WorldPos64::new(x, 0.0, z),
            self.stream_radius_m.max(100.0),
            self.clock.valid_time_tai_s(),
        );
        view.mounted_zones.iter().any(|zdesc| {
            zdesc.signed_distance_xz(x, z) <= 0.0
                && self.zone_registry.find_m64_grid(&zdesc.zone_uri).is_some()
        })
    }

    /// Evaluate the full Four-Stratum Bitemporal Earth model at `(x, z)`, bilinearly sampling
    /// loaded `Mode 0x02` `.m64` grids and composing reversible Stratum 4 earthworks + Stratum 2 hydrology.
    pub fn sample_four_strata(&self, x: f64, z: f64) -> FourStratumSample {
        let mut base_elev = 0.0_f64;
        let mut base_depth = 0.0_f64;
        let mut base_flow = [0.0_f32, 0.0_f32];
        let mut base_shear = DEFAULT_NATURAL_REGOLITH_SHEAR_KPA;
        let mut has_m64 = false;

        if let Some(chunk) = self.m64_chunks.iter().rev().find(|c| c.contains_xz(x, z)) {
            let (e, d, f, s) = chunk.grid.sample_bilinear_xz(chunk.min_xz, chunk.max_xz, x, z);
            base_elev = e;
            base_depth = d;
            base_flow = f;
            base_shear = s;
            has_m64 = true;
        } else {
            let view = self.zone_registry.resolve_view(
                WorldPos64::new(x, 0.0, z),
                self.stream_radius_m.max(100.0),
                self.clock.valid_time_tai_s(),
            );
            if !view.mounted_zones.is_empty() {
                let (e, d, f, s) = self.zone_registry.sample_view_ground_and_water(&view, x, z);
                base_elev = e;
                base_depth = d;
                base_flow = f;
                base_shear = s;
                has_m64 = view.mounted_zones.iter().any(|zd| {
                    zd.signed_distance_xz(x, z) <= 0.0
                        && self.zone_registry.find_m64_grid(&zd.zone_uri).is_some()
                });
            }
        }

        self.strata_evaluator.evaluate_at(
            x,
            z,
            &self.clock,
            base_elev,
            base_depth,
            base_flow,
            base_shear,
            has_m64,
        )
    }

    /// Bilinearly sample `(elevation_m, fluid_depth_m, flow_xy_mps, shear_kpa)` at `(x, z)`
    /// across loaded `Mode 0x02` `.m64` grids and the active [`BitemporalEarthClock`].
    pub fn sample_ground_and_water(&self, x: f64, z: f64) -> (f64, f64, [f32; 2], f32) {
        let s = self.sample_four_strata(x, z);
        (
            s.effective_elevation_m,
            s.fluid_depth_m,
            s.flow_xy_mps,
            s.effective_shear_kpa,
        )
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Live Production `PlenumWorld` Singleton & Async `catchment-600m.m64` Streamer (`WP-39`)
// ─────────────────────────────────────────────────────────────────────────────

pub const CATCHMENT_600M_M64_CHUNK_ID: &str = "cotter-catchment-600m";
pub const CATCHMENT_600M_MIN_XZ: [f64; 2] = [-300.0, -300.0];
pub const CATCHMENT_600M_MAX_XZ: [f64; 2] = [300.0, 300.0];
pub const CATCHMENT_600M_PRIMARY_PATH: &str =
    "/intenteco/cotter-bend-terrain/dist/catchment-600m.m64";
pub const CATCHMENT_600M_VARIANT_PATH: &str =
    "/intenteco/cotter-bend-terrain/dist/variants/catchment-600m.m64";
pub const CATCHMENT_600M_GITHUB_RAW_URL: &str =
    "https://raw.githubusercontent.com/intenteco/cotter-bend-terrain/main/dist/catchment-600m.m64";

struct LivePlenumSingleton {
    plenum: PlenumWorld,
    has_mounted_m64: bool,
}

impl Default for LivePlenumSingleton {
    fn default() -> Self {
        Self {
            plenum: PlenumWorld::new(WorldPos64::new(0.0, 0.0, 0.0)),
            has_mounted_m64: false,
        }
    }
}

thread_local! {
    static LIVE_PLENUM_WORLD: core::cell::RefCell<LivePlenumSingleton> =
        core::cell::RefCell::new(LivePlenumSingleton::default());
    static CATCHMENT_M64_STREAM_STARTED: core::cell::Cell<bool> =
        const { core::cell::Cell::new(false) };
}

#[inline]
fn current_transaction_unix_s() -> i64 {
    #[cfg(target_arch = "wasm32")]
    {
        let ms = js_sys::Date::now();
        if ms.is_finite() && ms > 0.0 {
            return (ms / 1000.0).round() as i64;
        }
    }
    1_798_000_000
}

/// Borrow the live production [`PlenumWorld`] singleton read-only (`WP-39`).
pub fn with_live_plenum_world<R>(f: impl FnOnce(&PlenumWorld) -> R) -> R {
    LIVE_PLENUM_WORLD.with(|cell| {
        let st = cell.borrow();
        f(&st.plenum)
    })
}

/// True once `catchment-600m.m64` (or another catchment `.m64` chunk) has mounted into `LIVE_PLENUM_WORLD`.
pub fn live_plenum_has_mounted_m64() -> bool {
    LIVE_PLENUM_WORLD.with(|cell| cell.borrow().has_mounted_m64)
}

/// Update `LIVE_PLENUM_WORLD`'s [`BitemporalEarthClock`] from any legacy epoch token or calendar year (`1788..=2050`).
pub fn set_live_plenum_epoch(band_or_year: &str) {
    let tx_s = current_transaction_unix_s();
    LIVE_PLENUM_WORLD.with(|cell| {
        cell.borrow_mut().plenum.set_epoch_str(band_or_year, tx_s);
    });
}

/// Decode and mount `catchment-600m.m64` into `LIVE_PLENUM_WORLD` over `[-300.0, -300.0]..[300.0, 300.0]`.
pub fn mount_live_catchment_m64(bytes: &[u8]) -> Result<(), String> {
    let grid = decode_m64_height_and_hydrology(bytes)?;
    LIVE_PLENUM_WORLD.with(|cell| {
        let mut st = cell.borrow_mut();
        st.plenum.mount_decoded_m64(
            CATCHMENT_600M_M64_CHUNK_ID,
            CATCHMENT_600M_MIN_XZ,
            CATCHMENT_600M_MAX_XZ,
            grid,
        );
        st.has_mounted_m64 = true;
    });
    Ok(())
}

/// Sample `LIVE_PLENUM_WORLD` at `(x, z)` when `.m64` terrain is mounted (or when a non-2026
/// bitemporal epoch / earthwork rewind is active inside `[-300, 300]`).
pub fn sample_live_plenum_ground(x: f64, z: f64) -> Option<FourStratumSample> {
    if !x.is_finite() || !z.is_finite() {
        return None;
    }
    LIVE_PLENUM_WORLD.with(|cell| {
        let st = cell.borrow();
        if st.has_mounted_m64 && st.plenum.has_m64_coverage_at(x, z) {
            return Some(st.plenum.sample_four_strata(x, z));
        }
        let in_catchment = (-300.0..=300.0).contains(&x) && (-300.0..=300.0).contains(&z);
        let non_default_clock = (st.plenum.clock.valid_year - 2026.0).abs() > 1.0e-3
            || st.plenum.clock.scenario_branch != ScenarioBranch::EmpiricalBaseline;
        if in_catchment && (st.has_mounted_m64 || non_default_clock) {
            Some(st.plenum.sample_four_strata(x, z))
        } else {
            None
        }
    })
}

/// Evaluate the Four-Stratum Bitemporal Earth model at `(x, z)` using mounted `.m64` terrain when
/// resident, or applying reversible `1834..2050` road/pad earthwork rewinds, 2003 bushfire recovery,
/// and river discharge offsets directly atop `fallback_elev_m` while `catchment-600m.m64` is still
/// downloading (`WP-39`).
pub fn sample_live_plenum_with_fallback(
    x: f64,
    z: f64,
    fallback_elev_m: f64,
) -> FourStratumSample {
    let safe_x = if x.is_finite() { x } else { 0.0 };
    let safe_z = if z.is_finite() { z } else { 0.0 };
    let safe_fb = if fallback_elev_m.is_finite() {
        fallback_elev_m
    } else {
        0.0
    };

    LIVE_PLENUM_WORLD.with(|cell| {
        let st = cell.borrow();
        if st.has_mounted_m64 && st.plenum.has_m64_coverage_at(safe_x, safe_z) {
            return st.plenum.sample_four_strata(safe_x, safe_z);
        }
        st.plenum.strata_evaluator.evaluate_at(
            safe_x,
            safe_z,
            &st.plenum.clock,
            safe_fb,
            0.0,
            [0.0, 0.0],
            DEFAULT_NATURAL_REGOLITH_SHEAR_KPA,
            true,
        )
    })
}

/// Once-guarded background fetch & mount of `catchment-600m.m64` into `LIVE_PLENUM_WORLD` (`WP-39`).
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub fn ensure_catchment_m64_streamed() {
    let already_done = CATCHMENT_M64_STREAM_STARTED.with(|f| {
        if f.get() {
            true
        } else {
            f.set(true);
            false
        }
    });
    if already_done || live_plenum_has_mounted_m64() {
        return;
    }

    wasm_bindgen_futures::spawn_local(async move {
        use wasm_bindgen::JsCast;
        const MAX_M64_BYTES: usize = 16 * 1024 * 1024;

        // 1. Try primary and `variants/` logical paths via `super::bytes` (which expands `super::candidate_fetch_urls`).
        for logical_path in [CATCHMENT_600M_PRIMARY_PATH, CATCHMENT_600M_VARIANT_PATH] {
            if let Ok(raw) = super::bytes(logical_path, MAX_M64_BYTES).await {
                if mount_live_catchment_m64(&raw).is_ok() {
                    return;
                }
            }
        }

        // 2. Explicit direct mirror fallback to `raw.githubusercontent.com` if local path was absent.
        if let Some(win) = web_sys::window() {
            for url in super::candidate_fetch_urls(CATCHMENT_600M_PRIMARY_PATH)
                .into_iter()
                .chain(core::iter::once(CATCHMENT_600M_GITHUB_RAW_URL.to_string()))
            {
                let Ok(resp_val) = wasm_bindgen_futures::JsFuture::from(win.fetch_with_str(&url)).await else {
                    continue;
                };
                let Ok(resp) = resp_val.dyn_into::<web_sys::Response>() else {
                    continue;
                };
                if !resp.ok() {
                    continue;
                }
                let Ok(ab_promise) = resp.array_buffer() else {
                    continue;
                };
                let Ok(ab) = wasm_bindgen_futures::JsFuture::from(ab_promise).await else {
                    continue;
                };
                let arr = js_sys::Uint8Array::new(&ab);
                if (arr.length() as usize) <= MAX_M64_BYTES && mount_live_catchment_m64(&arr.to_vec()).is_ok() {
                    return;
                }
            }
        }
    });
}

/// Native / non-WASM no-op stub for [`ensure_catchment_m64_streamed`].
#[cfg(not(all(target_arch = "wasm32", feature = "qualia-runtime")))]
pub fn ensure_catchment_m64_streamed() {}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a synthetically valid, CRC-32C sealed `m64\0` container (v2 `64 B` or v3 `192 B` `GRM3`)
    /// for unit testing `decode_m64_height_and_hydrology`.
    fn build_test_m64_container(
        version: u32,
        width: usize,
        height: usize,
        datum_base_m: f32,
        cell_fn: impl Fn(usize, usize) -> (i32, u16, [i16; 2], u16),
    ) -> Vec<u8> {
        if version == 3 {
            let chunks_x = width.div_ceil(64);
            let chunks_y = height.div_ceil(64);
            let chunks = chunks_x * chunks_y;
            let header_bytes = 192usize;
            let dir_bytes = chunks * 64;
            let payload_start = header_bytes + dir_bytes;
            let total_bytes = payload_start + chunks * 4096 * 64;
            let mut buf = vec![0u8; total_bytes];

            let origin_lat = -35.3240_f64;
            let origin_lon = 148.9480_f64;
            let origin_elev_mm = (datum_base_m * 1000.0).round() as i32;

            buf[0..4].copy_from_slice(&M64_CONTAINER_MAGIC);
            buf[4..8].copy_from_slice(&3u32.to_le_bytes());
            buf[8..16].copy_from_slice(&(header_bytes as u64).to_le_bytes());
            buf[16..24].copy_from_slice(&(total_bytes as u64).to_le_bytes());
            buf[24..28].copy_from_slice(&(origin_lat as f32).to_le_bytes());
            buf[28..32].copy_from_slice(&(origin_lon as f32).to_le_bytes());
            buf[32..36].copy_from_slice(&((origin_elev_mm as f32) / 1000.0).to_le_bytes());
            buf[36..40].copy_from_slice(&1.0_f32.to_le_bytes());
            buf[40..48].copy_from_slice(&(header_bytes as u64).to_le_bytes());
            buf[48..56].copy_from_slice(&(chunks as u64).to_le_bytes());
            buf[60..64].copy_from_slice(&0u32.to_le_bytes());
            let h_crc = m64_header_crc_covering_flags(&buf[0..64]);
            buf[56..60].copy_from_slice(&h_crc.to_le_bytes());

            // GRM3 block at 64..192
            {
                let grm = &mut buf[64..192];
                grm[0..4].copy_from_slice(&M64_GRM3_MAGIC);
                grm[4..6].copy_from_slice(&1u16.to_le_bytes());
                grm[6..8].copy_from_slice(&128u16.to_le_bytes());
                grm[8..16].copy_from_slice(&(width as u64).to_le_bytes());
                grm[16..24].copy_from_slice(&(height as u64).to_le_bytes());
                grm[24..32].copy_from_slice(&origin_lat.to_bits().to_le_bytes());
                grm[32..40].copy_from_slice(&origin_lon.to_bits().to_le_bytes());
                grm[40..44].copy_from_slice(&origin_elev_mm.to_le_bytes());
                grm[44..48].copy_from_slice(&1000u32.to_le_bytes()); // 1.0 m cells
                grm[48..52].copy_from_slice(&2026.0_f32.to_bits().to_le_bytes());
                grm[52..56].copy_from_slice(&7844u32.to_le_bytes());
                grm[56..58].copy_from_slice(&5711u16.to_le_bytes());
                grm[58] = 1; // South
                grm[61] = 1; // RepeatNearest
                grm[68..72].copy_from_slice(&64u32.to_le_bytes());
                let total_recs = (chunks * 4096) as u64;
                grm[72..80].copy_from_slice(&total_recs.to_le_bytes());
                grm[80..88].copy_from_slice(&(chunks as u64).to_le_bytes());
                grm[88..96].copy_from_slice(&(total_recs * 64).to_le_bytes());
                let g_crc = m64_crc32c(&grm[..124]);
                grm[124..128].copy_from_slice(&g_crc.to_le_bytes());
            }

            for c in 0..chunks {
                let d_off = header_bytes + c * 64;
                let c_byte_off = payload_start + c * 4096 * 64;
                {
                    let row = &mut buf[d_off..d_off + 64];
                    row[24..32].copy_from_slice(&(c_byte_off as u64).to_le_bytes());
                    row[32..36].copy_from_slice(&((4096 * 64) as u32).to_le_bytes());
                    row[36..40].copy_from_slice(&4096u32.to_le_bytes());
                    row[40..44].copy_from_slice(&7844u32.to_le_bytes());
                    row[46] = M64_MODE_STRATA_COLUMN;
                    row[47] = M64_CODEC_RAW;
                    let r_crc = m64_crc32c(&row[..60]);
                    row[60..64].copy_from_slice(&r_crc.to_le_bytes());
                }
                let cx = c % chunks_x;
                let cy = c / chunks_x;
                for r in 0..4096 {
                    let ix = (cx * 64 + (r % 64)).min(width - 1);
                    let iz = (cy * 64 + (r / 64)).min(height - 1);
                    let (elev_mm, depth_mm, vel_xy, shear_kpa) = cell_fn(ix, iz);
                    let rec_off = c_byte_off + r * 64;
                    let rec = &mut buf[rec_off..rec_off + 64];
                    rec[0..4].copy_from_slice(&elev_mm.to_le_bytes());
                    rec[4..6].copy_from_slice(&1200u16.to_le_bytes());
                    rec[6..8].copy_from_slice(&depth_mm.to_le_bytes());
                    rec[8..10].copy_from_slice(&vel_xy[0].to_le_bytes());
                    rec[10..12].copy_from_slice(&vel_xy[1].to_le_bytes());
                    rec[28] = 1;
                    rec[34] = 96;
                    rec[52..54].copy_from_slice(&shear_kpa.to_le_bytes());
                    let crc = m64_crc32c(&rec[..60]);
                    rec[60..64].copy_from_slice(&crc.to_le_bytes());
                }
            }
            buf
        } else {
            let rec_count = width * height;
            let total_bytes = 64 + 64 + rec_count * 64;
            let mut buf = vec![0u8; total_bytes];
            buf[0..4].copy_from_slice(&M64_CONTAINER_MAGIC);
            buf[4..8].copy_from_slice(&version.to_le_bytes());
            buf[8..16].copy_from_slice(&64u64.to_le_bytes());
            buf[16..24].copy_from_slice(&(total_bytes as u64).to_le_bytes());
            buf[24..28].copy_from_slice(&(-35.3240_f32).to_le_bytes());
            buf[28..32].copy_from_slice(&148.9480_f32.to_le_bytes());
            buf[32..36].copy_from_slice(&datum_base_m.to_le_bytes());
            buf[36..40].copy_from_slice(&1.0_f32.to_le_bytes());
            buf[40..48].copy_from_slice(&64u64.to_le_bytes());
            buf[48..56].copy_from_slice(&1u64.to_le_bytes());
            let h_crc = m64_header_crc_covering_flags(&buf[0..64]);
            buf[56..60].copy_from_slice(&h_crc.to_le_bytes());

            {
                let row = &mut buf[64..128];
                row[24..32].copy_from_slice(&128u64.to_le_bytes());
                row[32..36].copy_from_slice(&((rec_count * 64) as u32).to_le_bytes());
                row[36..40].copy_from_slice(&(rec_count as u32).to_le_bytes());
                row[40..44].copy_from_slice(&4326u32.to_le_bytes());
                row[46] = M64_MODE_STRATA_COLUMN;
                row[47] = M64_CODEC_RAW;
                let r_crc = m64_crc32c(&row[..60]);
                row[60..64].copy_from_slice(&r_crc.to_le_bytes());
            }

            for iz in 0..height {
                for ix in 0..width {
                    let idx = iz * width + ix;
                    let (elev_mm, depth_mm, vel_xy, shear_kpa) = cell_fn(ix, iz);
                    let rec = &mut buf[128 + idx * 64..128 + (idx + 1) * 64];
                    rec[0..4].copy_from_slice(&elev_mm.to_le_bytes());
                    rec[4..6].copy_from_slice(&900u16.to_le_bytes());
                    rec[6..8].copy_from_slice(&depth_mm.to_le_bytes());
                    rec[8..10].copy_from_slice(&vel_xy[0].to_le_bytes());
                    rec[10..12].copy_from_slice(&vel_xy[1].to_le_bytes());
                    rec[28] = 2;
                    rec[34] = 120;
                    rec[52..54].copy_from_slice(&shear_kpa.to_le_bytes());
                    let crc = m64_crc32c(&rec[..60]);
                    rec[60..64].copy_from_slice(&crc.to_le_bytes());
                }
            }
            buf
        }
    }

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
        assert!(reg.is_excluded_for_layer(&view, 0, 1505.0, 465.0));
        assert!(!reg.is_excluded_for_layer(&view, 0, 1490.0, 450.0));
        assert!((reg.sample_ground_height(&view, 1510.0, 470.0) - 504.0).abs() < 1e-6);
        let edge_h = reg.sample_ground_height(&view, 1485.0, 470.0);
        assert!(edge_h > 500.5 && edge_h < 503.5, "expected smooth feather height, got {edge_h}");
    }

    #[test]
    fn m64_decoder_reads_v2_and_v3_bilinear_hydrology_and_normalizes_corrupt_subterranean_datum() {
        // 1. Valid v2 16x16 grid with sloping elevation, river channel depth, flow, and shear.
        let v2_bytes = build_test_m64_container(2, 16, 16, 531.4, |ix, iz| {
            let elev_mm = 4_000 + (ix as i32) * 200 + (iz as i32) * 100;
            let is_river = (6..=9).contains(&ix);
            let depth_mm = if is_river { 850 } else { 0 };
            let vel = if is_river { [120, 640] } else { [0, 0] };
            let shear = if is_river { 28 } else { 185 };
            (elev_mm, depth_mm, vel, shear)
        });
        let decoded_v2 = decode_m64_height_and_hydrology(&v2_bytes).expect("valid v2 m64");
        assert_eq!(decoded_v2.version, 2);
        assert_eq!(decoded_v2.grid_size, [16, 16]);
        assert!(!decoded_v2.legacy_subterranean_datum_rebased);

        let mut plenum = PlenumWorld::new(WorldPos64::new(0.0, 0.0, 0.0));
        plenum
            .mount_m64_bytes("cotter-near", [0.0, 0.0], [15.0, 15.0], &v2_bytes)
            .expect("mount v2");
        // Sub-grid bilinear sample at (7.5, 4.5) right in the river channel:
        let (elev, depth, flow, shear) = plenum.sample_ground_and_water(7.5, 4.5);
        // Expected elevation: 4.0 + 7.5 * 0.2 + 4.5 * 0.1 = 5.95 m (away from road/pad footprints)
        assert!((elev - 5.95).abs() < 1e-4, "expected 5.95 m bilinear elev, got {elev}");
        assert!(depth > 0.75, "expected river depth > 0.75 m, got {depth}");
        assert!(flow[1] > 0.50, "expected southward flow > 0.5 m/s, got {:?}", flow);
        assert!((shear - 28.0).abs() < 1.0);

        // 2. Legacy corrupted v3 `catchment-600m.m64` datum (`elevation_datum = -300.0`, cells `-301.5 m .. -241.7 m`).
        let corrupt_v3 = build_test_m64_container(3, 64, 64, -300.0, |ix, iz| {
            // -301,500 mm at (0,0) up to -241,700 mm at (63,63)
            let t = ((ix + iz) as f64) / 126.0;
            let mm = (-301_500.0 + t * (301_500.0 - 241_700.0)).round() as i32;
            (mm, 0, [0, 0], 0)
        });
        let rebased = decode_m64_height_and_hydrology(&corrupt_v3).expect("v3 rebased cleanly");
        assert_eq!(rebased.version, 3);
        assert_eq!(rebased.header_bytes, 192);
        assert!(rebased.legacy_subterranean_datum_rebased);
        assert!((rebased.applied_datum_rebase_m - 300.0).abs() < 1e-5);
        assert!((rebased.heights_m[0] - (-1.5)).abs() < 1e-3);
        assert!((*rebased.heights_m.last().unwrap() - 58.3).abs() < 1e-2);

        // 3. Fail-closed CRC corruption rejection.
        let mut tampered = v2_bytes.clone();
        tampered[140] ^= 0xFF;
        assert!(decode_m64_height_and_hydrology(&tampered).is_err());
    }

    #[test]
    fn four_stratum_bitemporal_clock_rewinds_earthworks_in_1834_and_recovers_2003_fire() {
        let mut plenum = PlenumWorld::new(WorldPos64::new(0.0, 0.0, 0.0));
        // Mount a modern 2026 LiDAR 16x16 grid covering Cotter Road (z = 148) & Camp Pad (24, 18).
        let modern_lidar = build_test_m64_container(2, 16, 16, 531.4, |_ix, _iz| {
            (4_500, 420, [0, 500], 950)
        });
        plenum
            .mount_m64_bytes("cotter-main", [-100.0, -50.0], [100.0, 200.0], &modern_lidar)
            .unwrap();

        // Normalize all three legacy epoch schemes:
        assert_eq!(BitemporalEarthClock::from_legacy_epoch("present", 0).valid_year, 2026.0);
        assert!(BitemporalEarthClock::from_legacy_epoch("nearFuture", 0).valid_year > 2026.0);
        assert!(BitemporalEarthClock::from_legacy_epoch("Pre-2013", 0).valid_year < 2013.0);
        assert_eq!(BitemporalEarthClock::from_legacy_epoch("2013-2026", 0).valid_year, 2026.0);
        assert!(BitemporalEarthClock::from_legacy_epoch("2027+", 0).valid_year > 2026.0);
        assert_eq!(BitemporalEarthClock::from_legacy_epoch("1834", 0).valid_year, 1834.0);

        // At 2026 on Cotter Road (-20.0, 148.0): road cut weight = 1.0, bitumen shear = 950 kPa.
        plenum.set_epoch_str("2026", 1_798_000_000);
        let s_2026 = plenum.sample_four_strata(-20.0, 148.0);
        assert!((s_2026.earthwork_weight_01 - 1.0).abs() < 1e-6);
        assert!((s_2026.effective_elevation_m - 4.5).abs() < 1e-3);
        assert!(s_2026.effective_shear_kpa > 900.0);

        // Rewind to 1834: w_i(1834) == 0.0 -> road cut (-0.68 m) is removed, restoring natural hillside (+0.68 m higher) and loam shear (~45 kPa)!
        plenum.set_epoch_str("1834", 1_798_000_000);
        let s_1834 = plenum.sample_four_strata(-20.0, 148.0);
        assert_eq!(s_1834.earthwork_weight_01, 0.0);
        assert_eq!(s_1834.earthwork_cut_fill_delta_m, 0.0);
        assert!((s_1834.effective_elevation_m - (4.5 + 0.68)).abs() < 1e-3);
        assert!((s_1834.effective_shear_kpa - DEFAULT_NATURAL_REGOLITH_SHEAR_KPA).abs() < 1e-3);
        assert!(s_1834.river_discharge_m3s > s_2026.river_discharge_m3s);
        assert_eq!(s_1834.canopy_fire_recovery_01, 1.0);

        // Camp terrace pad (24.0, 18.0): absent in 1920 (`valid >= 1975`), active in 1980s (`1984`).
        plenum.set_epoch_str("1920", 1_798_000_000);
        let pad_1920 = plenum.sample_four_strata(24.0, 18.0);
        assert_eq!(pad_1920.earthwork_weight_01, 0.0);
        plenum.set_epoch_str("1980s", 1_798_000_000);
        let pad_1984 = plenum.sample_four_strata(24.0, 18.0);
        assert!((pad_1984.earthwork_weight_01 - 1.0).abs() < 1e-6);

        // Post-2003 Canberra bushfire canopy recovery: defoliated in 2003.1, mostly recovered by 2026.
        plenum.set_epoch_str("2003.1", 1_798_000_000);
        let fire_2003 = plenum.sample_four_strata(0.0, 0.0);
        assert!(fire_2003.canopy_fire_recovery_01 < 0.25);
        assert!(fire_2003.fire_char_intensity_01 > 0.85);
        assert!(s_2026.canopy_fire_recovery_01 > 0.90);
        assert!((0.15..=1.35).contains(&s_2026.species_age_factor));
    }

    #[test]
    fn live_plenum_singleton_fallback_and_mounted_m64_rewind_earthworks() {
        ensure_catchment_m64_streamed();
        // Reset singleton to clean unmounted 2026 state for deterministic test execution:
        LIVE_PLENUM_WORLD.with(|c| {
            *c.borrow_mut() = LivePlenumSingleton::default();
        });

        // 1. Before `catchment-600m.m64` finishes downloading:
        // `sample_live_plenum_ground` returns `None` at baseline 2026, while
        // `sample_live_plenum_with_fallback` preserves 2026 fallback height and rewinds 1834 road cuts!
        set_live_plenum_epoch("2026");
        assert!(sample_live_plenum_ground(-20.0, 148.0).is_none());
        let fb_2026 = sample_live_plenum_with_fallback(-20.0, 148.0, 4.50);
        assert!((fb_2026.effective_elevation_m - 4.50).abs() < 1e-4);

        set_live_plenum_epoch("1834");
        let fb_1834 = sample_live_plenum_with_fallback(-20.0, 148.0, 4.50);
        assert_eq!(fb_1834.earthwork_weight_01, 0.0);
        // Cotter Road cut (-0.68 m) is reversed atop fallback_elev_m -> 4.50 + 0.68 = 5.18 m!
        assert!((fb_1834.effective_elevation_m - 5.18).abs() < 1e-3);
        assert!(sample_live_plenum_ground(-20.0, 148.0).is_some());

        // 2. Mount live `catchment-600m.m64` bytes into `LIVE_PLENUM_WORLD`:
        let m64_bytes = build_test_m64_container(2, 16, 16, 531.4, |_ix, _iz| {
            (3_800, 600, [0, 450], 950)
        });
        mount_live_catchment_m64(&m64_bytes).expect("mount live catchment m64");
        assert!(live_plenum_has_mounted_m64());

        set_live_plenum_epoch("present");
        let live_2026 = sample_live_plenum_ground(10.0, 148.0).expect("mounted m64 sample");
        assert!((live_2026.effective_elevation_m - 3.80).abs() < 1e-3);
        assert!(live_2026.fluid_depth_m > 0.50);

        let via_fb = sample_live_plenum_with_fallback(10.0, 148.0, 99.0);
        assert!((via_fb.effective_elevation_m - 3.80).abs() < 1e-3, "mounted m64 overrides fallback");
    }
}

