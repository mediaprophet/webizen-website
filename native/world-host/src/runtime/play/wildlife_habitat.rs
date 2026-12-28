// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Fauna habitat classification (terrestrial dry, obligate aquatic, avian/arboreal)
//! and Cotter River corridor wet/dry boundary constraints.

use super::super::*;
use super::prelude::*;
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FaunaHabitatKind {
    TerrestrialDry,
    ObligateAquatic,
    AvianOrArboreal,
}

impl FaunaHabitatKind {
    pub(super) const fn to_ethology_code(self) -> u8 {
        match self {
            Self::TerrestrialDry => super::super::ethology::HABITAT_TERRESTRIAL_DRY,
            Self::ObligateAquatic => super::super::ethology::HABITAT_OBLIGATE_AQUATIC,
            Self::AvianOrArboreal => super::super::ethology::HABITAT_AVIAN_ARBOREAL,
        }
    }
}

pub(super) fn classify_fauna_habitat(asset_id: &str, home_agl_m: f64) -> FaunaHabitatKind {
    let lower = asset_id.to_ascii_lowercase();
    if lower.contains("platypus")
        || lower.contains("ornithorhynchus")
        || lower.contains("duck")
        || lower.contains("anas")
        || lower.contains("cod")
        || lower.contains("maccullochella")
    {
        FaunaHabitatKind::ObligateAquatic
    } else if lower.contains("cockatoo")
        || lower.contains("cacatua")
        || lower.contains("magpie")
        || lower.contains("gymnorhina")
        || lower.contains("kookaburra")
        || lower.contains("dacelo")
        || lower.contains("lyrebird")
        || lower.contains("menura")
        || lower.contains("koala")
        || lower.contains("phascolarctos")
        || home_agl_m >= 2.2
    {
        FaunaHabitatKind::AvianOrArboreal
    } else {
        FaunaHabitatKind::TerrestrialDry
    }
}

/// Canonical root-joint name for each Cotter fauna archetype's skeletal rig.
pub(super) fn default_fauna_root_joint(asset_id: &str) -> &'static str {
    let lower = asset_id.to_ascii_lowercase();
    if lower.contains("macropus") || lower.contains("kangaroo") {
        "roo_pelvis"
    } else if lower.contains("vombatus") || lower.contains("wombat") {
        "wombat_pelvis"
    } else if lower.contains("ornithorhynchus") || lower.contains("platypus") {
        "platypus_pelvis"
    } else if lower.contains("cacatua") || lower.contains("cockatoo") {
        "cockatoo_pelvis"
    } else if lower.contains("gymnorhina") || lower.contains("magpie") {
        "magpie_pelvis"
    } else if lower.contains("dacelo") || lower.contains("kookaburra") {
        "kooka_pelvis"
    } else if lower.contains("anas") || lower.contains("duck") {
        "duck_pelvis"
    } else if lower.contains("maccullochella") || lower.contains("cod") {
        "cod_pelvis"
    } else if lower.contains("phascolarctos") || lower.contains("koala") {
        "koala_pelvis"
    } else {
        "root"
    }
}

/// Clamp wildlife X against the Cotter River wet channel (`x ≈ catchment_river_x(z)`):
/// terrestrial fauna stay on dry banks (`>= 9.2 m` from river centreline) and aquatic fauna
/// stay inside the wetted channel (`<= 5.8 m`).
pub(super) fn enforce_cotter_habitat_xz(
    x: f64,
    z: f64,
    home_x: f64,
    home_z: f64,
    habitat: FaunaHabitatKind,
    apply_cotter_river_bounds: bool,
) -> f64 {
    if !apply_cotter_river_bounds {
        return x;
    }
    let rx = super::super::locomotion::catchment_river_x(z);
    match habitat {
        FaunaHabitatKind::TerrestrialDry => {
            const MIN_BANK_OFFSET_M: f64 = 9.2;
            let home_rx = super::super::locomotion::catchment_river_x(home_z);
            let side = if home_x < home_rx { -1.0 } else { 1.0 };
            if (x - rx) * side < MIN_BANK_OFFSET_M {
                rx + side * MIN_BANK_OFFSET_M
            } else {
                x
            }
        }
        FaunaHabitatKind::ObligateAquatic => {
            const MAX_CHANNEL_HALF_M: f64 = 5.8;
            x.clamp(rx - MAX_CHANNEL_HALF_M, rx + MAX_CHANNEL_HALF_M)
        }
        FaunaHabitatKind::AvianOrArboreal => x,
    }
}
