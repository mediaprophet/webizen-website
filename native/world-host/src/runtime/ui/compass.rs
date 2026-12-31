//! Compass bearing, OCS scale regime, corridor zone, and vehicle label formatting helpers.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

pub(super) fn bearing_deg_from_yaw(yaw_rad: f32) -> f64 {
    if !yaw_rad.is_finite() {
        return 0.0;
    }
    (-yaw_rad as f64).to_degrees().rem_euclid(360.0)
}

fn cardinal_from_bearing_deg(deg: f64) -> (&'static str, i32) {
    const DIRS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let norm = if deg.is_finite() {
        deg.rem_euclid(360.0)
    } else {
        0.0
    };
    let rounded = (norm.round() as i32).rem_euclid(360);
    let idx = (((norm + 22.5) / 45.0).floor() as usize) % 8;
    (DIRS[idx], rounded)
}

pub(super) fn format_compass_heading(deg: f64) -> String {
    let (cardinal, rounded) = cardinal_from_bearing_deg(deg);
    format!("{cardinal} · {rounded:03}°")
}

pub(super) fn format_corridor_zone_label(raw: Option<&str>, x: f64, z: f64) -> &'static str {
    if let Some(s) = raw {
        let lower = s.trim().to_ascii_lowercase();
        if lower.contains("community") || lower.contains("town") {
            return "Community Grounds";
        }
        if lower.contains("road") {
            return "Country Road";
        }
        if lower.contains("campsite") || lower.contains("forest") {
            return "Forest Campsite";
        }
        if lower.contains("riparian") || lower.contains("creek") {
            return "Riparian Creek";
        }
        if lower.contains("montane") || lower.contains("slope") {
            return "Montane Slope";
        }
    }
    if x >= 300.0 {
        "Community Grounds"
    } else if x >= 100.0 {
        "Country Road"
    } else if z >= 100.0 && x <= 100.0 {
        "Riparian Creek"
    } else {
        "Forest Campsite"
    }
}

pub(super) fn normalize_ocs_regime_attr(regime: Option<&str>, alt_m: f64) -> &'static str {
    if let Some(r) = regime {
        let lower = r.trim().to_ascii_lowercase();
        if lower.contains("galactic") {
            return "GalacticCosmos";
        }
        if lower.contains("helio") || lower.contains("icrf") || lower.contains("solar") {
            return "HeliocentricIcrf";
        }
        if lower.contains("planet") || lower.contains("wgs84") || lower.contains("earth") {
            return "PlanetaryWgs84";
        }
        if lower.contains("local") || lower.contains("enu") {
            return "LocalEnu";
        }
    }
    if alt_m >= crate::runtime::ocs_frames::HELIOCENTRIC_TO_GALACTIC_M {
        "GalacticCosmos"
    } else if alt_m >= 1.0e7 {
        "HeliocentricIcrf"
    } else if alt_m >= 1.0e4 {
        "PlanetaryWgs84"
    } else {
        "LocalEnu"
    }
}

pub(super) fn format_ocs_scale_label(regime: Option<&str>, alt_m: f64) -> String {
    let frame = match normalize_ocs_regime_attr(regime, alt_m) {
        "GalacticCosmos" => "Galactic",
        "HeliocentricIcrf" => "Solar ICRF",
        "PlanetaryWgs84" => "Earth WGS84",
        _ => "Local ENU",
    };
    let alt = if alt_m.is_finite() && alt_m >= 0.0 {
        alt_m
    } else {
        0.0
    };
    let alt_text = if alt < 100.0 {
        format!("{alt:.1} m")
    } else if alt < 1_000.0 {
        format!("{alt:.0} m")
    } else if alt < 1_000_000.0 {
        format!("{:.1} km", alt / 1_000.0)
    } else if alt < 1.0e10 {
        format!("{:.2} Mm", alt / 1_000_000.0)
    } else {
        format!("{:.2} AU", alt / 1.495_978_707e11)
    };
    format!("{frame} · {alt_text}")
}

pub(super) const TERRESTRIAL_COMPASS_ARIA: &str =
    "Heading compass, corridor zone, and OCS scale frame";
pub(super) const COSMIC_COMPASS_ARIA: &str =
    "OCS v2.2.0 cosmic coordinates, HEALPix sector, and scale frame";

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve_compass_hud_fields(
    regime_attr: &str,
    yaw_rad: f32,
    pitch_rad: f32,
    bearing_deg: f64,
    raw_zone: Option<&str>,
    pos_x: f64,
    pos_z: f64,
    alt_m: f64,
) -> (String, String, &'static str) {
    use super::super::ocs_frames::{format_cosmic_compass, ScaleRegime};
    match regime_attr {
        "PlanetaryWgs84" => {
            let (heading, zone) =
                format_cosmic_compass(ScaleRegime::PlanetaryWgs84, yaw_rad, pitch_rad, alt_m);
            (heading, zone, COSMIC_COMPASS_ARIA)
        }
        "HeliocentricIcrf" => {
            let (heading, zone) =
                format_cosmic_compass(ScaleRegime::HeliocentricIcrf, yaw_rad, pitch_rad, alt_m);
            (heading, zone, COSMIC_COMPASS_ARIA)
        }
        "GalacticCosmos" => {
            let (heading, zone) =
                format_cosmic_compass(ScaleRegime::GalacticCosmos, yaw_rad, pitch_rad, alt_m);
            (heading, zone, COSMIC_COMPASS_ARIA)
        }
        _ => (
            format_compass_heading(bearing_deg),
            format_corridor_zone_label(raw_zone, pos_x, pos_z).to_string(),
            TERRESTRIAL_COMPASS_ARIA,
        ),
    }
}

pub(super) fn format_surface_traction(raw: Option<&str>) -> &'static str {
    let Some(s) = raw else {
        return "Bitumen";
    };
    let lower = s.trim().to_ascii_lowercase();
    if lower.contains("gravel") {
        "Gravel"
    } else if lower.contains("grass") {
        "Grass"
    } else if lower.contains("silt") || lower.contains("creek") {
        "Silt"
    } else {
        "Bitumen"
    }
}

pub(super) fn format_drive_camera_label(raw: Option<&str>) -> &'static str {
    let Some(s) = raw else {
        return "Cam: Chase";
    };
    let lower = s.trim().to_ascii_lowercase();
    if lower.contains("bonnet") || lower.contains("hood") {
        "Cam: Bonnet"
    } else if lower.contains("cockpit") || lower.contains("driver") {
        "Cam: Cockpit"
    } else {
        "Cam: Chase"
    }
}
