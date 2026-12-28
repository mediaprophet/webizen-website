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

mod clock;
mod earth_strata;
mod floating_origin;
mod live_singleton;
mod m64_decoder;
mod m64_types;
#[cfg(test)]
mod tests;
mod world;
mod zones;

pub use clock::{BitemporalEarthClock, ScenarioBranch};
#[cfg(not(target_arch = "wasm32"))]
pub use earth_strata::{
    AnthropogenicEarthworkModifier, EarthworkFootprint, FourStratumEarthEvaluator,
    FourStratumSample,
};
pub use floating_origin::{
    apply_rebase_delta_to_matrices, apply_rebase_delta_to_positions,
    rebase_instance_matrices_from_world_f64, recenter_quantized_and_apply_scene, FloatingOrigin,
    OcsDatumAnchor, OcsFloatingOrigin64, OcsRebaseDelta64, OcsScaleRegime, RebaseDelta,
    RebaseSceneFrame, ScaleRegime, WorldPos64, ENU_ANCHOR_SNAP_M, ENU_REBASE_THRESHOLD_M,
    MIN_TERRAIN_EDGE_SKIRT_M,
};
pub use live_singleton::{
    ensure_catchment_m64_streamed, sample_live_plenum_ground, sample_live_plenum_with_fallback,
    set_live_plenum_epoch, with_live_plenum_world,
};
#[cfg(not(target_arch = "wasm32"))]
pub use live_singleton::{
    live_plenum_has_mounted_m64, mount_live_catchment_m64, CATCHMENT_600M_GITHUB_RAW_URL,
    CATCHMENT_600M_MAX_XZ, CATCHMENT_600M_MIN_XZ, CATCHMENT_600M_M64_CHUNK_ID,
    CATCHMENT_600M_PRIMARY_PATH, CATCHMENT_600M_VARIANT_PATH,
};
pub use m64_decoder::decode_m64_height_and_hydrology_with_dims;
#[cfg(not(target_arch = "wasm32"))]
pub use m64_decoder::decode_m64_height_and_hydrology;
pub use m64_types::{DecodedM64StrataGrid, DEFAULT_NATURAL_REGOLITH_SHEAR_KPA};
#[cfg(not(target_arch = "wasm32"))]
pub use m64_types::{
    m64_crc32c, M64CellHydrology, E64_CONTAINER_MAGIC, M64_BLAKE3_TRAILER_BYTES,
    M64_CODEC_BLAKE3_TRAILER, M64_CODEC_LEGACY_PREFIX, M64_CODEC_RAW, M64_CONTAINER_MAGIC,
    M64_FLAG_LOCAL_METRIC_LRM3_BIT, M64_GRM3_MAGIC, M64_LRM3_MAGIC, M64_MAX_CHUNKS,
    M64_MAX_DECODE_BYTES, M64_MAX_RECORDS, M64_MODE_PHASE_JUNCTURE_CSG, M64_MODE_STRATA_COLUMN,
};
pub use world::PlenumWorld;
#[cfg(not(target_arch = "wasm32"))]
pub use world::MountedM64Chunk;
#[cfg(not(target_arch = "wasm32"))]
pub use zones::{
    ActiveSpatialWorldView, ExclusionVolume, SpatialZoneDescriptor, SpatialZoneRegistry,
};
