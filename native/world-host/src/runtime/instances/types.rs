//! Core placement and upload cache-key types.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#[cfg(target_arch = "wasm32")]
use serde::Deserialize;

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
pub struct Placement {
    pub id: String,
    pub translation: [f64; 3],
    pub rotation: [f64; 4],
    pub scale: [f64; 3],
}

/// Scale threshold (`<= 0.0105`) below which stowed/hidden placements (`[0.01, 0.01, 0.01]`
/// or `[0.001, 0.001, 0.001]`) are culled on CPU with zero GPU upload/draw cost (`B-10`).
pub const STOWED_SCALE_CULL_THRESHOLD: f64 = 0.0105;

#[inline]
pub fn is_stowed_scale(scale: [f64; 3]) -> bool {
    scale[0].abs() <= STOWED_SCALE_CULL_THRESHOLD
        || scale[1].abs() <= STOWED_SCALE_CULL_THRESHOLD
        || scale[2].abs() <= STOWED_SCALE_CULL_THRESHOLD
}

/// Pure cache key `(upload_asset_count, first_index_sum)` identifying a static GPU mesh upload (`WP-44`).
#[inline]
pub fn upload_index_cache_key(
    upload_asset_count: usize,
    first_index_sum: u64,
    covered_indices: u32,
) -> (usize, u64) {
    (
        upload_asset_count,
        first_index_sum.wrapping_add(u64::from(covered_indices) << 32),
    )
}
