//! Slope-grounded trunk elevation and deterministic tree proximity halo generator.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::spatial::ExclusionMask;
use std::f64::consts::TAU;

/// Compute the grounded Y elevation for a tree trunk of radius `trunk_radius_m` on a terrain
/// slope of `slope_rad` radians so no root flare can ever float on a hillside.
///
/// Formula: `center_y - trunk_radius_m * slope_rad.tan().abs().min(1.5) - min_embed_m`.
#[inline]
pub fn slope_grounded_y(
    center_y: f64,
    trunk_radius_m: f64,
    slope_rad: f64,
    min_embed_m: f64,
) -> f64 {
    let radius = trunk_radius_m.max(0.0);
    let embed = min_embed_m.max(0.0);
    let slope_factor = slope_rad.tan().abs().min(1.5);
    center_y - radius * slope_factor - embed
}

/// Deterministic SplitMix64 PRNG (zero external crates, identical on wasm32 & native).
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    #[inline]
    fn new(seed: u64) -> Self {
        // Avoid the degenerate all-zero seed state.
        Self {
            state: seed ^ 0x9E37_79B9_7F4A_7C15,
        }
    }

    #[inline]
    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform `f64` in `[0.0, 1.0)`.
    #[inline]
    fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / ((1u64 << 53) as f64))
    }
}

/// Deterministically generate `4..=8` micro-grid proximity placements around a tree trunk
/// (`r` in `[trunk_r + 0.45 ..= trunk_r + 2.2]`) for shade-tolerant tussock grasses
/// (*Lomandra* / *Poa*) and leaf litter, automatically skipping any candidate that falls
/// inside `exclusion`.
///
/// Each returned element is `[world_x, world_z, yaw_rad]` in Local ENU metres / radians.
pub fn generate_tree_proximity_halo(
    tree_x: f64,
    tree_z: f64,
    trunk_r: f64,
    seed: u64,
    exclusion: &ExclusionMask,
) -> Vec<[f64; 3]> {
    let mut rng = SplitMix64::new(seed);
    let count = 4 + (rng.next_u64() % 5) as usize; // 4..=8 inclusive
    let base_angle = rng.next_f64() * TAU;
    let sector = TAU / (count as f64);

    let r_min = trunk_r.max(0.0) + 0.45;
    let r_max = trunk_r.max(0.0) + 2.2;
    let r_span = r_max - r_min;

    let mut placements = Vec::with_capacity(count);
    for i in 0..count {
        let jitter = (rng.next_f64() - 0.5) * sector * 0.65;
        let angle = base_angle + (i as f64) * sector + jitter;
        let r = r_min + rng.next_f64() * r_span;
        let yaw = rng.next_f64() * TAU;

        let px = tree_x + r * angle.cos();
        let pz = tree_z + r * angle.sin();
        if !exclusion.is_excluded(px, pz) {
            placements.push([px, pz, yaw]);
        }
    }

    placements
}
