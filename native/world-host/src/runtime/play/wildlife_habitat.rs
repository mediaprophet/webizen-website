//! Fauna habitat classification, default root joint lookup, and Cotter wet/dry bank bounds.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FaunaHabitatKind {
    ObligateAquatic,
    AvianOrArboreal,
    TerrestrialDry,
}

pub(super) fn classify_fauna_habitat(asset_id: &str, agl_offset_m: f64) -> FaunaHabitatKind {
    let lower = asset_id.to_ascii_lowercase();
    if lower.contains("ornithorhynchus")
        || lower.contains("platypus")
        || lower.contains("maccullochella")
        || lower.contains("murray-cod")
        || lower.contains("anas-superciliosa")
        || lower.contains("black-duck")
        || lower.contains("hydromys")
        || lower.contains("rakali")
        || lower.contains("chelodina")
        || lower.contains("litoria")
    {
        return FaunaHabitatKind::ObligateAquatic;
    }
    let avian_or_arboreal_taxon = lower.contains("cacatua")
        || lower.contains("cockatoo")
        || lower.contains("aquila")
        || lower.contains("eagle")
        || lower.contains("dacelo")
        || lower.contains("kookaburra")
        || lower.contains("phascolarctos")
        || lower.contains("koala")
        || lower.contains("platycercus")
        || lower.contains("rosella")
        || lower.contains("malurus")
        || lower.contains("fairy-wren")
        || lower.contains("strepera")
        || lower.contains("currawong")
        || lower.contains("corvus")
        || lower.contains("falco")
        || lower.contains("hirundo");
    if agl_offset_m > 1.35 || (agl_offset_m > 0.30 && avian_or_arboreal_taxon) {
        return FaunaHabitatKind::AvianOrArboreal;
    }
    FaunaHabitatKind::TerrestrialDry
}

pub(super) fn default_fauna_root_joint(asset_id: &str) -> String {
    let lower = asset_id.to_ascii_lowercase();
    if lower.contains("vombatus") || lower.contains("wombat") {
        "wombat_root".to_string()
    } else if lower.contains("macropus")
        || lower.contains("wallabia")
        || lower.contains("kangaroo")
        || lower.contains("wallaby")
    {
        "pelvis_root".to_string()
    } else if lower.contains("gymnorhina") || lower.contains("magpie") {
        "magpie_root".to_string()
    } else if lower.contains("ornithorhynchus") || lower.contains("platypus") {
        "platypus_root".to_string()
    } else {
        asset_id.to_string()
    }
}

/// Constrain `(x, z)` to wet river channel (`ObligateAquatic`) or dry bank (`TerrestrialDry`)
/// in the Cotter catchment (`B-07`, `B-08`, `WP-28`).
pub(super) fn enforce_cotter_habitat_xz(
    mut x: f64,
    z: f64,
    home_x: f64,
    home_z: f64,
    habitat: FaunaHabitatKind,
    in_cotter_catchment: bool,
) -> f64 {
    if !in_cotter_catchment {
        return x;
    }
    let rx = super::super::locomotion::catchment_river_x(z);
    match habitat {
        FaunaHabitatKind::ObligateAquatic => {
            // Keep platypus, duck, and Murray cod strictly inside the wet river channel (<= 5.8 m).
            let dx = x - rx;
            if dx.abs() > 5.8 {
                x = rx + dx.signum() * 5.8;
            }
            x
        }
        FaunaHabitatKind::TerrestrialDry => {
            // Keep kangaroos, wombats, magpies, and Buddy strictly on dry banks (>= 9.2 m from river centreline).
            let dx = x - rx;
            if dx.abs() < 9.2 {
                let home_rx = super::super::locomotion::catchment_river_x(home_z);
                let bank_sign = if (home_x - home_rx) >= 0.0 { 1.0 } else { -1.0 };
                let sign = if dx.abs() > 0.25 { dx.signum() } else { bank_sign };
                x = rx + sign * 9.2;
            }
            x
        }
        FaunaHabitatKind::AvianOrArboreal => x,
    }
}


