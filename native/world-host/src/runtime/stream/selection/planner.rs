//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Distance + frustum hysteresis LOD switching, rhizosphere layer selection,
//! and multi-tile 3x3 corridor transition planning (`WP-07`).

use super::LodLevel;

/// Distance hysteresis multipliers (`~15%` deadband: `upgrade = boundary * 0.92`,
/// `downgrade = boundary * 1.08`) preventing LOD thrashing along ring boundaries (`WP-07`).
pub const LOD_HYSTERESIS_UPGRADE_FACTOR: f32 = 0.92;
pub const LOD_HYSTERESIS_DOWNGRADE_FACTOR: f32 = 1.08;

/// Resolve the baseline device LOD floor (`0 = Lod0`, `1 = Lod1`, `2 = Lod2`) for `tier_id`.
pub fn device_lod_floor_for_tier(tier_id: &str, rhizosphere_active: bool) -> LodLevel {
    if rhizosphere_active {
        return LodLevel::Lod1;
    }
    let tier_norm = tier_id.trim().to_ascii_lowercase();
    match tier_norm.as_str() {
        "tier-0" | "tier0" | "tier_0" | "0" | "native" | "tier-a" | "tiera" | "tier_a" | "a" => {
            LodLevel::Lod0
        }
        "tier-b" | "tierb" | "tier_b" | "b" => LodLevel::Lod0,
        "tier-c-low" | "lod2-only" => LodLevel::Lod2,
        _ => LodLevel::Lod1,
    }
}

fn evaluate_distance_hysteresis(
    d: f32,
    current_lod: Option<LodLevel>,
    b01: Option<f32>,
    b12: f32,
) -> LodLevel {
    let up_12 = b12 * LOD_HYSTERESIS_UPGRADE_FACTOR;
    let down_12 = b12 * LOD_HYSTERESIS_DOWNGRADE_FACTOR;
    if let Some(boundary_01) = b01 {
        let up_01 = boundary_01 * LOD_HYSTERESIS_UPGRADE_FACTOR;
        let down_01 = boundary_01 * LOD_HYSTERESIS_DOWNGRADE_FACTOR;
        match current_lod {
            None => {
                if d < boundary_01 {
                    LodLevel::Lod0
                } else if d <= b12 {
                    LodLevel::Lod1
                } else {
                    LodLevel::Lod2
                }
            }
            Some(LodLevel::Lod0) => {
                if d < down_01 {
                    LodLevel::Lod0
                } else if d <= down_12 {
                    LodLevel::Lod1
                } else {
                    LodLevel::Lod2
                }
            }
            Some(LodLevel::Lod1) => {
                if d <= up_01 {
                    LodLevel::Lod0
                } else if d > down_12 {
                    LodLevel::Lod2
                } else {
                    LodLevel::Lod1
                }
            }
            Some(LodLevel::Lod2) => {
                if d <= up_01 {
                    LodLevel::Lod0
                } else if d <= up_12 {
                    LodLevel::Lod1
                } else {
                    LodLevel::Lod2
                }
            }
        }
    } else {
        match current_lod {
            None => {
                if d < b12 {
                    LodLevel::Lod1
                } else {
                    LodLevel::Lod2
                }
            }
            Some(LodLevel::Lod0) | Some(LodLevel::Lod1) => {
                if d >= down_12 {
                    LodLevel::Lod2
                } else {
                    LodLevel::Lod1
                }
            }
            Some(LodLevel::Lod2) => {
                if d <= up_12 {
                    LodLevel::Lod1
                } else {
                    LodLevel::Lod2
                }
            }
        }
    }
}

/// Select the target [`LodLevel`] using `effective_lod = max_index(device_lod_floor, distance_lod(dist_m))`
/// (`Quality = min(DeviceCeiling, ScreenSpaceDemand)`) with `0.92 / 1.08` distance hysteresis:
///
/// - `Tier0` / `TierA` (discrete desktop, `device_lod_floor = 0`):
///   `< 38 m -> Lod0` (`[34.96, 41.04]`), `38..=110 m -> Lod1`, `> 110 m -> Lod2` (`[101.20, 118.80]`).
/// - `TierB` (integrated laptop GPU, `device_lod_floor = 0` for hero `< 20 m` flora within budget):
///   `< 20 m -> Lod0` (`[18.40, 21.60]`), `20..=75 m -> Lod1`, `> 75 m -> Lod2` (`[69.00, 81.00]`).
/// - `TierC` / `TierD` / Mobile / WebGL2 (`device_lod_floor = 1` or `2`):
///   `< 25 m -> Lod1` (`[23.00, 27.00]`), `>= 25 m -> Lod2`.
/// - When `rhizosphere_active` is `true`, `device_lod_floor` is `Lod1` so `aboveground_lod1`
///   pairs cleanly with the subterranean `rhizosphere` layer.
pub fn select_lod_with_device_floor(
    dist_m: f32,
    current_lod: Option<LodLevel>,
    tier_id: &str,
    device_lod_floor: LodLevel,
    rhizosphere_active: bool,
) -> LodLevel {
    if !dist_m.is_finite() {
        return LodLevel::Lod2;
    }
    let d = dist_m.max(0.0);
    let floor = std::cmp::max(
        device_lod_floor,
        device_lod_floor_for_tier(tier_id, rhizosphere_active),
    );
    if floor == LodLevel::Lod2 {
        return LodLevel::Lod2;
    }
    let tier_norm = tier_id.trim().to_ascii_lowercase();
    let distance_lod = match tier_norm.as_str() {
        "tier-0" | "tier0" | "tier_0" | "0" | "native" | "tier-a" | "tiera" | "tier_a" | "a" => {
            let b01 = if floor == LodLevel::Lod0 {
                Some(38.0_f32)
            } else {
                None
            };
            evaluate_distance_hysteresis(d, current_lod, b01, 110.0_f32)
        }
        "tier-b" | "tierb" | "tier_b" | "b" => {
            let b01 = if floor == LodLevel::Lod0 {
                Some(20.0_f32)
            } else {
                None
            };
            evaluate_distance_hysteresis(d, current_lod, b01, 75.0_f32)
        }
        _ => evaluate_distance_hysteresis(d, current_lod, None, 25.0_f32),
    };
    std::cmp::max(floor, distance_lod)
}

pub fn select_lod_for_distance(
    dist_m: f32,
    current_lod: Option<LodLevel>,
    tier_id: &str,
    rhizosphere_active: bool,
) -> LodLevel {
    let floor = device_lod_floor_for_tier(tier_id, rhizosphere_active);
    select_lod_with_device_floor(dist_m, current_lod, tier_id, floor, rhizosphere_active)
}

/// Selected `.10d` layers for a flora species at a given distance, tier, and rhizosphere mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FloraLayerSelection {
    pub aboveground_lod: LodLevel,
    pub aboveground_layer: &'static str,
    pub subterranean_layer: Option<&'static str>,
}

impl FloraLayerSelection {
    /// Resolve same-origin `/intenteco/<species_slug>/<layer>.10d` URLs for the selected layers.
    pub fn asset_urls(&self, species_slug: &str) -> Vec<String> {
        let slug = species_slug.trim_matches('/');
        let mut urls = vec![format!("/intenteco/{slug}/{}.10d", self.aboveground_layer)];
        if let Some(sub) = self.subterranean_layer {
            urls.push(format!("/intenteco/{slug}/{sub}.10d"));
        }
        urls
    }
}

/// Resolve aboveground LOD layer plus optional subterranean `rhizosphere` `.10d` layer.
/// When `rhizosphere_active` is `true` and the species is within active viewing range
/// (not culled to `Lod2`), selects `aboveground_lod1` alongside `rhizosphere`.
pub fn select_flora_layers(
    dist_m: f32,
    current_lod: Option<LodLevel>,
    tier_id: &str,
    rhizosphere_active: bool,
) -> FloraLayerSelection {
    let aboveground_lod =
        select_lod_for_distance(dist_m, current_lod, tier_id, rhizosphere_active);
    let aboveground_layer = match aboveground_lod {
        LodLevel::Lod0 => "aboveground_lod0",
        LodLevel::Lod1 => "aboveground_lod1",
        LodLevel::Lod2 => "aboveground_lod2",
    };
    let subterranean_layer = if rhizosphere_active && aboveground_lod != LodLevel::Lod2 {
        Some("rhizosphere")
    } else {
        None
    };
    FloraLayerSelection {
        aboveground_lod,
        aboveground_layer,
        subterranean_layer,
    }
}

/// Frustum visibility test with NDC and far-distance hysteresis to avoid edge popping.
pub fn is_in_frustum_with_hysteresis(
    ndc_xy: [f32; 2],
    depth_m: f32,
    was_visible: bool,
    max_dist_m: f32,
) -> bool {
    if !ndc_xy[0].is_finite()
        || !ndc_xy[1].is_finite()
        || !depth_m.is_finite()
        || !max_dist_m.is_finite()
        || max_dist_m <= 0.0
    {
        return false;
    }
    let (ndc_limit, min_depth, max_depth) = if was_visible {
        (1.18_f32, -2.0_f32, max_dist_m * 1.08)
    } else {
        (1.05_f32, 0.0_f32, max_dist_m)
    };
    ndc_xy[0].abs() <= ndc_limit
        && ndc_xy[1].abs() <= ndc_limit
        && depth_m >= min_depth
        && depth_m <= max_depth
}

pub fn tile_changed(prev: (i32, i32), next: (i32, i32)) -> bool {
    prev != next
}

/// Deterministic 3x3 tile neighborhood around `center = (tx, ty)` on the 100 m local ENU grid.
pub fn ring_3x3_coords(center: (i32, i32)) -> [(i32, i32); 9] {
    let (tx, ty) = center;
    [
        (tx - 1, ty - 1),
        (tx, ty - 1),
        (tx + 1, ty - 1),
        (tx - 1, ty),
        (tx, ty),
        (tx + 1, ty),
        (tx - 1, ty + 1),
        (tx, ty + 1),
        (tx + 1, ty + 1),
    ]
}

/// Multi-tile 3x3 streaming transition plan produced when the camera/player/vehicle
/// crosses a 100 m tile boundary along the Forest-to-Community-Grounds corridor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiTileRingPlan {
    pub center: (i32, i32),
    pub active_ring: Vec<(i32, i32)>,
    pub entering: Vec<(i32, i32)>,
    pub departing: Vec<(i32, i32)>,
    pub retained: Vec<(i32, i32)>,
}

/// Compute entering, departing, and retained tiles between `prev_active` and the
/// new 3x3 active ring centered on `next_center`.
pub fn plan_multi_tile_ring_transition(
    prev_active: &[(i32, i32)],
    next_center: (i32, i32),
) -> MultiTileRingPlan {
    let active_ring = ring_3x3_coords(next_center).to_vec();
    let entering: Vec<(i32, i32)> = active_ring
        .iter()
        .copied()
        .filter(|t| !prev_active.contains(t))
        .collect();
    let departing: Vec<(i32, i32)> = prev_active
        .iter()
        .copied()
        .filter(|t| !active_ring.contains(t))
        .collect();
    let retained: Vec<(i32, i32)> = active_ring
        .iter()
        .copied()
        .filter(|t| prev_active.contains(t))
        .collect();
    MultiTileRingPlan {
        center: next_center,
        active_ring,
        entering,
        departing,
        retained,
    }
}
