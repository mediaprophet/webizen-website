//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Surface grip, gearbox, drive camera mode, and corridor zone enumerations.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceType {
    BitumenRoad,
    GravelTrack,
    GrassClearing,
    AlluvialSilt,
    CreekBank,
    Water,
}

impl SurfaceType {
    /// Peak tyre-surface friction coefficient (mu).
    pub const fn friction_mu(self) -> f64 {
        match self {
            SurfaceType::BitumenRoad => 0.95,
            SurfaceType::GravelTrack => 0.72,
            SurfaceType::GrassClearing => 0.65,
            SurfaceType::AlluvialSilt => 0.52,
            SurfaceType::CreekBank => 0.40,
            SurfaceType::Water => 0.32,
        }
    }

    /// Rolling resistance coefficient (`C_rr`).
    pub const fn rolling_resistance(self) -> f64 {
        match self {
            SurfaceType::BitumenRoad => 0.014,
            SurfaceType::GravelTrack => 0.024,
            SurfaceType::GrassClearing => 0.032,
            SurfaceType::AlluvialSilt => 0.058,
            SurfaceType::CreekBank => 0.085,
            SurfaceType::Water => 0.180,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            SurfaceType::BitumenRoad => "BitumenRoad",
            SurfaceType::GravelTrack => "GravelTrack",
            SurfaceType::GrassClearing => "GrassClearing",
            SurfaceType::AlluvialSilt => "AlluvialSilt",
            SurfaceType::CreekBank => "CreekBank",
            SurfaceType::Water => "Water",
        }
    }

    /// Lowercase surface identifier matching `window.__webizenVehicleState` (`bridge-events.md`).
    pub const fn bridge_str(self) -> &'static str {
        match self {
            SurfaceType::BitumenRoad => "bitumen",
            SurfaceType::GravelTrack => "gravel",
            SurfaceType::GrassClearing => "grass",
            SurfaceType::AlluvialSilt => "silt",
            SurfaceType::CreekBank => "creek_bank",
            SurfaceType::Water => "water",
        }
    }

    /// Surface rolling roughness factor used for climb/tow thermal load modelling.
    pub const fn thermal_roughness(self) -> f64 {
        match self {
            SurfaceType::BitumenRoad => 0.04,
            SurfaceType::GravelTrack => 0.18,
            SurfaceType::GrassClearing => 0.24,
            SurfaceType::AlluvialSilt => 0.34,
            SurfaceType::CreekBank => 0.42,
            SurfaceType::Water => 0.38,
        }
    }

    /// Derive driving surface from live `PlenumWorld` 4-stratum geomechanics (`WP-41`):
    /// - `effective_shear_kpa >= 700.0` -> `BitumenRoad` (sealed bitumen / bridge deck)
    /// - `fluid_depth_m > 0.08` -> `Water` (shallow river ford)
    /// - `effective_shear_kpa >= 180.0` -> `GravelTrack` (compacted gravel road / terrace pad)
    /// - otherwise -> `GrassClearing` (woodland track / grass clearing).
    #[inline]
    pub fn from_plenum_geomechanics(effective_shear_kpa: f32, fluid_depth_m: f64) -> Self {
        if effective_shear_kpa.is_finite() && effective_shear_kpa >= 700.0 {
            Self::BitumenRoad
        } else if fluid_depth_m.is_finite() && fluid_depth_m > 0.08 {
            Self::Water
        } else if effective_shear_kpa.is_finite() && effective_shear_kpa >= 180.0 {
            Self::GravelTrack
        } else {
            Self::GrassClearing
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gear {
    Park,
    Reverse,
    Neutral,
    D1,
    D2,
    D3,
    D4,
    D5,
    D6,
}

impl Gear {
    pub const fn as_str(self) -> &'static str {
        match self {
            Gear::Park => "P",
            Gear::Reverse => "R",
            Gear::Neutral => "N",
            Gear::D1 => "D1",
            Gear::D2 => "D2",
            Gear::D3 => "D3",
            Gear::D4 => "D4",
            Gear::D5 => "D5",
            Gear::D6 => "D6",
        }
    }

    /// Approximate VW 6-speed DSG gear ratio.
    pub const fn ratio(self) -> f64 {
        match self {
            Gear::Park | Gear::Neutral => 0.0,
            Gear::Reverse => 3.15,
            Gear::D1 => 3.46,
            Gear::D2 => 2.05,
            Gear::D3 => 1.30,
            Gear::D4 => 0.90,
            Gear::D5 => 0.71,
            Gear::D6 => 0.58,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DriveCameraMode {
    ChaseFollow,
    WideTowChase,
    BonnetHood,
    CockpitDriver,
}

impl DriveCameraMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            DriveCameraMode::ChaseFollow => "ChaseFollow",
            DriveCameraMode::WideTowChase => "WideTowChase",
            DriveCameraMode::BonnetHood => "BonnetHood",
            DriveCameraMode::CockpitDriver => "CockpitDriver",
        }
    }

    /// Clean human-readable HUD label for drive camera mode.
    pub const fn display_label(self) -> &'static str {
        match self {
            DriveCameraMode::ChaseFollow => "Chase",
            DriveCameraMode::WideTowChase => "Wide Tow",
            DriveCameraMode::BonnetHood => "Bonnet",
            DriveCameraMode::CockpitDriver => "Cockpit",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            DriveCameraMode::ChaseFollow => DriveCameraMode::WideTowChase,
            DriveCameraMode::WideTowChase => DriveCameraMode::BonnetHood,
            DriveCameraMode::BonnetHood => DriveCameraMode::CockpitDriver,
            DriveCameraMode::CockpitDriver => DriveCameraMode::ChaseFollow,
        }
    }

    /// Parse UI / bridge camera mode string (`webizen:drive-camera-toggle`).
    pub fn parse_lossy(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "chase" | "chasefollow" | "chase-follow" => Some(DriveCameraMode::ChaseFollow),
            "wide" | "widetow" | "wide tow" | "widetowchase" | "wide-tow" | "wide-tow-chase" => {
                Some(DriveCameraMode::WideTowChase)
            }
            "bonnet" | "hood" | "bonnethood" | "bonnet-hood" => Some(DriveCameraMode::BonnetHood),
            "cockpit" | "driver" | "cockpitdriver" | "cockpit-driver" => {
                Some(DriveCameraMode::CockpitDriver)
            }
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CorridorZone {
    ForestCampsite,
    RoadCorridor,
    TownOutskirtsCommunityGrounds,
}

impl CorridorZone {
    pub const fn as_str(self) -> &'static str {
        match self {
            CorridorZone::ForestCampsite => "ForestCampsite",
            CorridorZone::RoadCorridor => "RoadCorridor",
            CorridorZone::TownOutskirtsCommunityGrounds => "TownOutskirtsCommunityGrounds",
        }
    }
}
