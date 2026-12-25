//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Peaceful Non-Violent Ambient Wildlife Spline & Vehicle-Yield Controller (`OW-09`).
//!
//! Pure-Rust, deterministic ambient wildlife controller along closed creek and grassland
//! Catmull-Rom splines. Guarantees every wildlife actor smoothly yields laterally away from
//! any approaching vehicle's forward corridor and strictly preserves minimum separation
//! `>= vehicle_safety_radius_m + personal_buffer_m` (`>= 4.5 m`) — zero impact or harm possible.

#![allow(dead_code)]

pub mod avoidance;
pub mod fleet;

#[cfg(test)]
mod tests;

pub use avoidance::evaluate_closed_catmull_rom;
pub use fleet::WildlifeFleet;

use avoidance::{estimate_closed_spline_length, wrap_unit};

/// Absolute minimum separation floor (metres) enforced between any vehicle and wildlife actor.
pub const ABSOLUTE_MIN_SEPARATION_M: f64 = 4.5;

/// Default radial trigger distance (metres) at which wildlife begins yielding calmly.
pub const DEFAULT_YIELD_TRIGGER_RADIUS_M: f64 = 28.0;

/// Species supported in the open-world ambient peaceful wildlife fleet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WildlifeKind {
    EasternGreyKangaroo,
    SuperbFairyWren,
    CrimsonRosella,
    Wombat,
}

impl WildlifeKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::EasternGreyKangaroo => "eastern-grey-kangaroo",
            Self::SuperbFairyWren => "superb-fairy-wren",
            Self::CrimsonRosella => "crimson-rosella",
            Self::Wombat => "wombat",
        }
    }

    pub const fn common_name(self) -> &'static str {
        match self {
            Self::EasternGreyKangaroo => "Eastern Grey Kangaroo",
            Self::SuperbFairyWren => "Superb Fairy-Wren",
            Self::CrimsonRosella => "Crimson Rosella",
            Self::Wombat => "Common Wombat",
        }
    }

    pub const fn default_cruise_speed_mps(self) -> f64 {
        match self {
            Self::EasternGreyKangaroo => 1.35,
            Self::SuperbFairyWren => 2.1,
            Self::CrimsonRosella => 3.2,
            Self::Wombat => 0.75,
        }
    }

    pub const fn default_yield_speed_mps(self) -> f64 {
        match self {
            Self::EasternGreyKangaroo => 8.5,
            Self::SuperbFairyWren => 10.5,
            Self::CrimsonRosella => 12.0,
            Self::Wombat => 5.5,
        }
    }

    pub const fn default_personal_buffer_m(self) -> f64 {
        match self {
            Self::EasternGreyKangaroo => 3.2,
            Self::SuperbFairyWren => 2.6,
            Self::CrimsonRosella => 2.8,
            Self::Wombat => 3.0,
        }
    }
}

/// A single peaceful wildlife actor traversing a closed ENU spline loop.
#[derive(Clone, Debug, PartialEq)]
pub struct WildlifeActor {
    pub id: String,
    pub kind: WildlifeKind,
    pub spline: Vec<[f64; 2]>,
    pub spline_progress: f64,
    pub spline_length_m: f64,
    pub cruise_speed_mps: f64,
    pub yield_speed_mps: f64,
    pub pos_enu: [f64; 2],
    pub vel_enu: [f64; 2],
    pub heading_rad: f64,
    pub lateral_offset_m: f64,
    pub personal_buffer_m: f64,
    pub yield_trigger_radius_m: f64,
    pub yielding: bool,
    pub calm_grazing: bool,
}

impl WildlifeActor {
    /// Constructs a new wildlife actor positioned at `initial_progress` in `[0.0, 1.0)`
    /// along the closed `spline`.
    pub fn new(
        id: impl Into<String>,
        kind: WildlifeKind,
        spline: Vec<[f64; 2]>,
        initial_progress: f64,
    ) -> Self {
        let progress = wrap_unit(initial_progress);
        let spline_length_m = estimate_closed_spline_length(&spline).max(1.0);
        let (pos_enu, tangent) = evaluate_closed_catmull_rom(&spline, progress);
        let heading_rad = tangent[1].atan2(tangent[0]);

        Self {
            id: id.into(),
            kind,
            spline,
            spline_progress: progress,
            spline_length_m,
            cruise_speed_mps: kind.default_cruise_speed_mps(),
            yield_speed_mps: kind.default_yield_speed_mps(),
            pos_enu,
            vel_enu: [0.0, 0.0],
            heading_rad,
            lateral_offset_m: 0.0,
            personal_buffer_m: kind.default_personal_buffer_m(),
            yield_trigger_radius_m: DEFAULT_YIELD_TRIGGER_RADIUS_M,
            yielding: false,
            calm_grazing: true,
        }
    }
}

/// Per-step summary emitted for the eco-drive HUD and spatial audio proximity hooks.
#[derive(Clone, Debug, PartialEq)]
pub struct WildlifeStepSummary {
    pub nearest_wildlife_m: f64,
    pub nearest_kind: Option<WildlifeKind>,
    pub yielding_count: usize,
    pub min_separation_m: f64,
    pub recommended_caution_speed_kmh: Option<f64>,
    pub hud_hint: Option<&'static str>,
}
