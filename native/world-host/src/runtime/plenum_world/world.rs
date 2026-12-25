//! Unified `PlenumWorld` planetary & catchment substrate and `MountedM64Chunk`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::clock::BitemporalEarthClock;
use super::earth_strata::{FourStratumEarthEvaluator, FourStratumSample};
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
use super::floating_origin::ScaleRegime;
use super::floating_origin::{FloatingOrigin, WorldPos64};
use super::m64_decoder::decode_m64_height_and_hydrology;
use super::m64_types::{DecodedM64StrataGrid, DEFAULT_NATURAL_REGOLITH_SHEAR_KPA};
use super::zones::SpatialZoneRegistry;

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
