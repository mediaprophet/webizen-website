// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! OCS co-located Physical Earth + Noosphere infosphere stack and hierarchy mapping.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::origin::{OcsCosmicRegime, ScaleRegime};
use crate::runtime::catalog::{ColocatedLayer, Place};
use vibe::cosmic::cb_usri::HierarchyLevel;
use vibe::cosmic::colocated::{CoLocatedLayer, CoLocatedStack};
use vibe::cosmic::grounding::GroundingStatus;
use vibe::cosmic::transforms::Geodetic;
use vibe::cosmic::usri::RealmClass;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsValue;

#[cfg(target_arch = "wasm32")]
type ColocatedError = JsValue;
#[cfg(not(target_arch = "wasm32"))]
type ColocatedError = &'static str;

#[inline]
fn colocated_err(msg: &'static str) -> ColocatedError {
    #[cfg(target_arch = "wasm32")]
    {
        JsValue::from_str(msg)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        msg
    }
}

pub fn physical_usri(place: &Place) -> Option<&str> {
    Some(place.usri.as_str())
}

pub fn infosphere_layer(place: &Place) -> Option<&ColocatedLayer> {
    place.colocated.iter().find(|layer| {
        layer.realm_class == "noosphere" && layer.grounding == "EmpiricallyAnchored"
    })
}

pub fn realm_class(token: &str) -> Option<RealmClass> {
    RealmClass::from_str(token)
}

pub fn infosphere_grounding(layer: &ColocatedLayer) -> Option<GroundingStatus> {
    if layer.grounding != "EmpiricallyAnchored" {
        return None;
    }
    Some(GroundingStatus::EmpiricallyAnchored {
        anchor_iri: layer.anchor_iri.clone(),
        confidence: 1.0,
        stratum_or_epoch: None,
    })
}

fn geodetic_from_place(place: &Place) -> Option<Geodetic> {
    let [west, south, east, north] = place.bbox_wsen;
    let alt = (place.elevation_m[0] + place.elevation_m[1]) * 0.5;
    Some(Geodetic {
        lat_deg: (south + north) * 0.5,
        lon_deg: (west + east) * 0.5,
        alt_m: alt,
    })
}

/// Catalog-backed stack: Physical Earth base plus a Noosphere infosphere layer.
pub fn colocated_stack(place: &Place) -> Result<CoLocatedStack, ColocatedError> {
    if realm_class(&place.realm_class) != Some(RealmClass::Physical) {
        return Err(colocated_err("EWM place realm_class must be physical"));
    }
    let usri = physical_usri(place).ok_or_else(|| colocated_err("EWM place missing usri"))?;
    if usri != "urn:omni:v1:physical:observable:standard:earth:wgs84" {
        return Err(colocated_err("EWM physical USRI must be WGS84 Earth"));
    }
    let geo = geodetic_from_place(place)
        .ok_or_else(|| colocated_err("EWM place bbox_wsen is required for OCS frames"))?;
    let mut base = CoLocatedLayer::physical_base(geo);
    base.usri = usri.into();
    let mut stack = CoLocatedStack::new(base);
    let layer = infosphere_layer(place)
        .ok_or_else(|| colocated_err("EWM place needs a Noosphere infosphere layer"))?;
    if realm_class(&layer.realm_class) != Some(RealmClass::Noosphere) {
        return Err(colocated_err("Infosphere realm_class must be noosphere"));
    }
    let _grounding = infosphere_grounding(layer)
        .ok_or_else(|| colocated_err("Infosphere grounding must be EmpiricallyAnchored"))?;
    if layer.realm_class.eq_ignore_ascii_case("cyber")
        || layer.usri.split(':').any(|part| part.eq_ignore_ascii_case("cyber"))
    {
        return Err(colocated_err(
            "Infosphere layer uses RealmClass::Noosphere on a public place IRI",
        ));
    }
    let name = if layer.label.is_empty() {
        "infosphere"
    } else {
        layer.label.as_str()
    };
    stack.add_layer(CoLocatedLayer {
        usri: layer.usri.clone(),
        name: name.into(),
        geodetic: geo,
        is_physical_base: false,
    });
    if stack.layers.len() < 2 {
        return Err(colocated_err(
            "Infosphere layer was not co-located on the physical base",
        ));
    }
    Ok(stack)
}

/// Canonical OCS v2.2.0 hierarchy level for a [`ScaleRegime`].
pub const fn ocs_hierarchy_level(regime: ScaleRegime) -> HierarchyLevel {
    match regime {
        ScaleRegime::LocalEnu => HierarchyLevel::L6,
        ScaleRegime::PlanetaryWgs84 => HierarchyLevel::L5,
        ScaleRegime::HeliocentricIcrf => HierarchyLevel::L7,
        ScaleRegime::GalacticCosmos => HierarchyLevel::L9,
    }
}

/// Short human-readable OCS hierarchy badge for a [`ScaleRegime`].
pub const fn ocs_hierarchy_label(regime: ScaleRegime) -> &'static str {
    match ocs_hierarchy_level(regime) {
        HierarchyLevel::L5 => "OCS L5",
        HierarchyLevel::L6 => "OCS L6",
        HierarchyLevel::L7 => "OCS L7",
        HierarchyLevel::L9 => "OCS L9",
        _ => "OCS",
    }
}

/// Canonical OCS v2.2.0 hierarchy level across all 6 regimes (`LocalEnu` .. `GalacticMilkyWay`).
pub const fn ocs_cosmic_hierarchy_level(regime: OcsCosmicRegime) -> HierarchyLevel {
    match regime {
        OcsCosmicRegime::LocalEnu => HierarchyLevel::L6,
        OcsCosmicRegime::PlanetaryOrbit => HierarchyLevel::L5,
        OcsCosmicRegime::CisLunar | OcsCosmicRegime::Heliocentric => HierarchyLevel::L7,
        OcsCosmicRegime::Interstellar => HierarchyLevel::L8,
        OcsCosmicRegime::GalacticMilkyWay => HierarchyLevel::L9,
    }
}

/// Short human-readable OCS hierarchy badge across all 6 cosmic regimes.
pub const fn ocs_cosmic_hierarchy_label(regime: OcsCosmicRegime) -> &'static str {
    match ocs_cosmic_hierarchy_level(regime) {
        HierarchyLevel::L5 => "OCS L5",
        HierarchyLevel::L6 => "OCS L6",
        HierarchyLevel::L7 => "OCS L7",
        HierarchyLevel::L8 => "OCS L8",
        HierarchyLevel::L9 => "OCS L9",
        _ => "OCS",
    }
}
