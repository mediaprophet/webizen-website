//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Webizen Plenum Wave 1 World-Expansion Runtime Manifest Loaders & Queries.
//!
//! Typed `serde` / `serde_json` loaders and spatial/epoch/audio/civics query
//! surfaces for the five Wave 1 published world-expansion manifests:
//! - `data/ewm/plenum-world-index.json` (`UnifiedWorldIndex`, `SpatialZoneEntry`)
//! - `data/ewm/plenum/era-fleet-descriptors.json` (`EraFleetRegistry`, `EraVehicleDescriptor`)
//! - `data/ewm/plenum/buddy-companion-profile.json` (`BuddyCompanionProfile`)
//! - `data/ewm/plenum/audio-cues.json` (`AudioCueRegistry`)
//! - `data/ewm/plenum/civics-au-zone-manifest.json` (`CivicsCounterfactualZone`)

#![allow(dead_code)]

use serde::{Deserialize, Serialize};

mod biomes;
mod civics;
mod corridors;

#[cfg(test)]
mod tests;

pub use biomes::*;
pub use civics::*;
pub use corridors::*;

/// WGS84 mean Earth radius in kilometres (IUGG).
pub const EARTH_MEAN_RADIUS_KM: f64 = 6_371.0088;

/// Maximum permitted peak level under the Webizen `AcousticSPLCap` policy (dBFS).
pub const ACOUSTIC_SPL_CAP_MAX_DBFS: f64 = -6.0;

/// Great-circle distance in kilometres between two WGS84 points using the Haversine formula.
pub fn haversine_km(lat1_deg: f64, lon1_deg: f64, lat2_deg: f64, lon2_deg: f64) -> f64 {
    let d_lat = (lat2_deg - lat1_deg).to_radians();
    let d_lon = (lon2_deg - lon1_deg).to_radians();
    let lat1 = lat1_deg.to_radians();
    let lat2 = lat2_deg.to_radians();
    let sin_dlat = (d_lat * 0.5).sin();
    let sin_dlon = (d_lon * 0.5).sin();
    let a = sin_dlat * sin_dlat + lat1.cos() * lat2.cos() * sin_dlon * sin_dlon;
    let c = 2.0 * a.clamp(0.0, 1.0).sqrt().asin();
    EARTH_MEAN_RADIUS_KM * c
}

// ---------------------------------------------------------------------------
// Shared Cotter `.10d` Holographic Asset Reference
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CotterPlacement {
    pub id: String,
    #[serde(default)]
    pub translation: [f64; 3],
    #[serde(default)]
    pub rotation: [f64; 4],
    #[serde(default)]
    pub scale: [f64; 3],
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CotterAssetRef {
    #[serde(default)]
    pub scene_asset_id: String,
    pub cotter_10d_url: String,
    #[serde(default)]
    pub world_expansion_10d_url: String,
    pub sha256: String,
    #[serde(default)]
    pub bytes: u64,
    #[serde(default)]
    pub vertices: u64,
    #[serde(default)]
    pub container_format: String,
    #[serde(default)]
    pub holo_section: String,
    #[serde(default)]
    pub cotter_placements: Vec<CotterPlacement>,
}
