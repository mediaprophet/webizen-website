//! Unit tests for UI label normalization, compass bearings, OCS formatting, and vehicle labels.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::compass::{
    bearing_deg_from_yaw, format_compass_heading, format_corridor_zone_label,
    format_drive_camera_label, format_ocs_scale_label, format_surface_traction,
    resolve_compass_hud_fields, COSMIC_COMPASS_ARIA, TERRESTRIAL_COMPASS_ARIA,
};
use super::state::clean_label;

#[test]
fn clean_label_strips_rdf_english_language_tags() {
    assert_eq!(clean_label("Field Studio@en"), "Field Studio");
    assert_eq!(clean_label("Cotter River@en-AU"), "Cotter River");
    assert_eq!(clean_label("Ghost Gum @en-au "), "Ghost Gum");
    assert_eq!(clean_label("Plain Label"), "Plain Label");
}

#[test]
fn compass_bearing_maps_orbit_yaw_to_cardinal_directions() {
    assert_eq!(format_compass_heading(bearing_deg_from_yaw(0.0)), "N · 000°");
    assert_eq!(
        format_compass_heading(bearing_deg_from_yaw(-std::f32::consts::FRAC_PI_2)),
        "E · 090°"
    );
    assert_eq!(
        format_compass_heading(bearing_deg_from_yaw(std::f32::consts::PI)),
        "S · 180°"
    );
    assert_eq!(
        format_compass_heading(bearing_deg_from_yaw(std::f32::consts::FRAC_PI_2)),
        "W · 270°"
    );
    assert_eq!(format_compass_heading(359.8), "N · 000°");
}

#[test]
fn corridor_zone_and_ocs_scale_format_cleanly() {
    assert_eq!(
        format_corridor_zone_label(Some("ForestCampsite"), 0.0, 0.0),
        "Forest Campsite"
    );
    assert_eq!(
        format_corridor_zone_label(Some("RoadCorridor"), 150.0, 50.0),
        "Country Road"
    );
    assert_eq!(
        format_corridor_zone_label(Some("TownOutskirtsCommunityGrounds"), 340.0, 56.0),
        "Community Grounds"
    );
    assert_eq!(
        format_corridor_zone_label(None, 180.0, 50.0),
        "Country Road"
    );

    assert_eq!(
        format_ocs_scale_label(Some("LocalEnu"), 1.70),
        "Local ENU · 1.7 m"
    );
    assert_eq!(
        format_ocs_scale_label(Some("PlanetaryWgs84"), 420_000.0),
        "Earth WGS84 · 420.0 km"
    );
    assert_eq!(
        format_ocs_scale_label(Some("HeliocentricIcrf"), 1.495_978_707e11),
        "Solar ICRF · 1.00 AU"
    );
}

#[test]
fn vehicle_surface_and_camera_labels_normalize_variants() {
    assert_eq!(format_surface_traction(Some("BitumenRoad")), "Bitumen");
    assert_eq!(format_surface_traction(Some("GravelTrack")), "Gravel");
    assert_eq!(format_surface_traction(Some("GrassClearing")), "Grass");
    assert_eq!(format_surface_traction(Some("AlluvialSilt")), "Silt");
    assert_eq!(format_surface_traction(Some("CreekBank")), "Silt");

    assert_eq!(format_drive_camera_label(Some("ChaseFollow")), "Cam: Chase");
    assert_eq!(format_drive_camera_label(Some("BonnetHood")), "Cam: Bonnet");
    assert_eq!(
        format_drive_camera_label(Some("CockpitDriver")),
        "Cam: Cockpit"
    );
}

#[test]
fn space_regimes_activate_ocs_v220_cosmic_coordinates_instead_of_cardinal_compass() {
    let (h_local, z_local, a_local) = resolve_compass_hud_fields(
        "LocalEnu",
        0.0,
        0.0,
        323.0,
        Some("ForestCampsite"),
        -22.0,
        28.0,
        4.5,
    );
    assert_eq!(h_local, "NW · 323°");
    assert_eq!(z_local, "Forest Campsite");
    assert_eq!(a_local, TERRESTRIAL_COMPASS_ARIA);

    let (h_planet, z_planet, a_planet) = resolve_compass_hud_fields(
        "PlanetaryWgs84",
        0.0,
        0.0,
        323.0,
        Some("ForestCampsite"),
        -22.0,
        28.0,
        400_000.0,
    );
    assert_eq!(h_planet, "RA 00h00m · Dec +00.0°");
    assert!(z_planet.starts_with("OCS L5 · HPX #"));
    assert!(z_planet.ends_with(" · Thermosphere"));
    assert!(!z_planet.contains("Forest Campsite"));
    assert_eq!(a_planet, COSMIC_COMPASS_ARIA);

    let (h_helio, z_helio, a_helio) = resolve_compass_hud_fields(
        "HeliocentricIcrf",
        std::f32::consts::PI,
        1.101287,
        180.0,
        None,
        0.0,
        0.0,
        12_500_000.0,
    );
    assert!(h_helio.starts_with("RA 12h"));
    assert!(h_helio.contains("Dec -63."));
    assert!(!h_helio.starts_with("S · "));
    assert!(z_helio.starts_with("OCS L7 · HPX #"));
    assert!(z_helio.ends_with(" · Sol Sector"));
    assert!(!z_helio.contains("Forest Campsite"));
    assert_eq!(a_helio, COSMIC_COMPASS_ARIA);

    let (h_gal, z_gal, a_gal) = resolve_compass_hud_fields(
        "GalacticCosmos",
        0.0,
        0.0,
        0.0,
        None,
        0.0,
        0.0,
        2.0e12,
    );
    assert!(h_gal.starts_with("Gal l "));
    assert!(h_gal.contains(" · b "));
    assert!(z_gal.starts_with("OCS L9 · HPX #"));
    assert!(z_gal.ends_with(" · Galactic"));
    assert_eq!(a_gal, COSMIC_COMPASS_ARIA);
}
