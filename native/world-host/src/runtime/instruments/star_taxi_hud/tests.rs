//! Unit tests for `star_taxi_hud`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::model::{
    trademark_banned, COPILOT_CAMP_TO_MOON, COPILOT_CAMP_TO_STARMAN, COPILOT_CAMP_TO_SUN,
    FRAME_CAMP, FRAME_EARTH, FRAME_MARS, FRAME_MILKY_WAY, FRAME_MOON, FRAME_STARMAN, FRAME_SUN,
    GROK_GALACTIC, GROK_HELIOCENTRIC, GROK_LOCAL_ENU, GROK_PLANETARY, PATH_CAMP_TO_MOON,
    PATH_CAMP_TO_STARMAN, PATH_CAMP_TO_SUN, USRI_EARTH_WGS84, USRI_MARS_ICRF, USRI_MOON_ICRF,
    USRI_STARMAN, USRI_SUN_ICRF,
};
use super::*;
use crate::runtime::instruments::space_weather_hud;

fn boarded(regime: &'static str) -> CabinHudInput<'static> {
    CabinHudInput {
        boarded_craft: Some(PLAYABLE_CRAFT_SLUG),
        regime,
        active_ocs_frame: preferred_frame_id_for_regime(regime),
        frame_usri: None,
        path_id: Some(PATH_CAMP_TO_MOON),
        copilot_line: None,
        chrome_hidden: false,
    }
}

fn assert_ascii(s: &str) {
    assert!(s.is_ascii(), "HUD copy must be ASCII: {s:?}");
    assert!(!trademark_banned(s), "trademark leak: {s:?}");
}

#[test]
fn hud_hidden_until_boarded() {
    set_minimized(false);
    reset_copilot_book();
    let foot = CabinHudInput {
        boarded_craft: None,
        regime: "LocalEnu",
        ..CabinHudInput::default()
    };
    let hidden = compose(&foot);
    assert!(!hidden.visible);
    assert!(hidden.regime_badge.is_empty());
    assert!(hidden.usri_header.is_empty());

    let roadster = CabinHudInput {
        boarded_craft: Some("did:q42:design:starman_roadster_exhibit"),
        regime: "HeliocentricIcrf",
        active_ocs_frame: FRAME_STARMAN,
        ..CabinHudInput::default()
    };
    assert!(!compose(&roadster).visible);

    let car = CabinHudInput {
        boarded_craft: Some("car"),
        regime: "LocalEnu",
        ..CabinHudInput::default()
    };
    assert!(!compose(&car).visible);
}

#[test]
fn boarded_slug_or_did_shows_four_panels() {
    set_minimized(false);
    reset_copilot_book();
    let slug = compose(&boarded("LocalEnu"));
    assert!(slug.visible);
    assert!(!slug.minimized);
    assert_eq!(CabinHudFrame::panel_ids(), PANEL_IDS);
    assert!(slug.regime_badge.starts_with("REGIME "));
    assert!(slug.usri_header.starts_with("USRI "));
    assert!(slug.path_card.starts_with("PATH "));
    assert!(slug.copilot_line.starts_with("GROK "));

    let did = CabinHudInput {
        boarded_craft: Some(PLAYABLE_CRAFT_DID),
        regime: "LocalEnu",
        active_ocs_frame: FRAME_CAMP,
        ..CabinHudInput::default()
    };
    assert!(compose(&did).visible);
}

#[test]
fn strings_update_on_regime_change_without_produce() {
    set_minimized(false);
    reset_copilot_book();
    let local = compose(&boarded("LocalEnu"));
    let planet = compose(&boarded("PlanetaryWgs84"));
    let helio = compose(&boarded("HeliocentricIcrf"));
    assert_ne!(local.regime_badge, planet.regime_badge);
    assert_ne!(planet.regime_badge, helio.regime_badge);
    assert_eq!(local.regime_badge, "REGIME LocalEnu");
    assert_eq!(planet.regime_badge, "REGIME PlanetaryWgs84");
    assert_eq!(helio.regime_badge, "REGIME HeliocentricIcrf");
    assert_eq!(local.usri_header, format!("USRI {USRI_EARTH_WGS84}"));
    assert_eq!(planet.usri_header, format!("USRI {USRI_EARTH_WGS84}"));
    assert_eq!(helio.usri_header, format!("USRI {USRI_SUN_ICRF}"));
    assert!(local.path_card.contains("[camp] -> LEO -> Moon"));
    assert!(planet.path_card.contains("camp -> [LEO] -> Moon"));
    assert!(helio.path_card.contains("camp -> LEO -> [Moon]"));
    assert_ne!(local.path_card, planet.path_card);
    assert_ne!(planet.path_card, helio.path_card);
}

#[test]
fn usri_header_uses_resolve_active_ocs_frame_ids() {
    assert_eq!(preferred_frame_id_for_regime("LocalEnu"), FRAME_CAMP);
    assert_eq!(preferred_frame_id_for_regime("PlanetaryWgs84"), FRAME_EARTH);
    assert_eq!(preferred_frame_id_for_regime("HeliocentricIcrf"), FRAME_SUN);
    assert_eq!(preferred_frame_id_for_regime("GalacticCosmos"), FRAME_MILKY_WAY);
    assert_eq!(
        usri_header_for("HeliocentricIcrf", FRAME_SUN, None),
        USRI_SUN_ICRF
    );
    assert_eq!(
        usri_header_for("HeliocentricIcrf", FRAME_MOON, None),
        USRI_MOON_ICRF
    );
    assert_eq!(
        usri_header_for("HeliocentricIcrf", FRAME_STARMAN, None),
        USRI_STARMAN
    );
    assert_eq!(
        usri_header_for("LocalEnu", FRAME_CAMP, Some(USRI_EARTH_WGS84)),
        USRI_EARTH_WGS84
    );
    assert_eq!(catalog_usri_for_frame(FRAME_MARS), Some(USRI_MARS_ICRF));
}

#[test]
fn path_card_ascii_camp_leo_moon_and_siblings() {
    assert_eq!(
        path_card_ascii(PATH_CAMP_TO_MOON, "LocalEnu"),
        "[camp] -> LEO -> Moon"
    );
    assert_eq!(
        path_card_ascii(PATH_CAMP_TO_SUN, "HeliocentricIcrf"),
        "camp -> LEO -> [Sun]"
    );
    assert_eq!(
        path_card_ascii(PATH_CAMP_TO_STARMAN, "HeliocentricIcrf"),
        "camp -> LEO -> [Orbital Roadster]"
    );
    assert!(!path_card_ascii(PATH_CAMP_TO_MOON, "LocalEnu").contains('\u{2192}'));
}

#[test]
fn grok_fallback_matches_charted_path_n3_and_is_local() {
    reset_copilot_book();
    let moon = compose(&boarded("LocalEnu"));
    assert!(moon.copilot_line.contains(COPILOT_CAMP_TO_MOON));
    let sun = CabinHudInput {
        path_id: Some(PATH_CAMP_TO_SUN),
        ..boarded("HeliocentricIcrf")
    };
    assert!(compose(&sun).copilot_line.contains(COPILOT_CAMP_TO_SUN));
    let starman = CabinHudInput {
        path_id: Some(PATH_CAMP_TO_STARMAN),
        ..boarded("HeliocentricIcrf")
    };
    assert!(compose(&starman)
        .copilot_line
        .contains(COPILOT_CAMP_TO_STARMAN));

    ingest_copilot_line(PATH_CAMP_TO_MOON, "Climb the catchment, then look for Luna.");
    let ingested = compose(&boarded("LocalEnu"));
    assert!(ingested
        .copilot_line
        .contains("Climb the catchment, then look for Luna."));
    reset_copilot_book();

    let free = CabinHudInput {
        path_id: None,
        copilot_line: None,
        boarded_craft: Some(PLAYABLE_CRAFT_SLUG),
        regime: "LocalEnu",
        active_ocs_frame: FRAME_CAMP,
        frame_usri: None,
        chrome_hidden: false,
    };
    assert!(compose(&free).copilot_line.contains("LocalEnu camp"));
}

#[test]
fn grok_regime_lines_are_australian_english_and_local() {
    for line in [
        GROK_LOCAL_ENU,
        GROK_PLANETARY,
        GROK_HELIOCENTRIC,
        GROK_GALACTIC,
        COPILOT_CAMP_TO_MOON,
        COPILOT_CAMP_TO_SUN,
        COPILOT_CAMP_TO_STARMAN,
    ] {
        assert_ascii(line);
        assert!(!line.contains("http://"));
        assert!(!line.contains("https://"));
        assert!(!line.to_ascii_lowercase().contains("api"));
    }
    assert!(GROK_LOCAL_ENU.contains("G'day"));
    assert!(GROK_HELIOCENTRIC.contains("exhibits, not the cabin"));
    assert!(!GROK_HELIOCENTRIC.to_ascii_lowercase().contains("tesla"));
}

#[test]
fn overlay_is_minimizable_and_does_not_fight_native_bar() {
    set_minimized(false);
    let open = compose(&boarded("LocalEnu"));
    assert!(open.visible && !open.minimized);
    set_minimized(true);
    let mini = compose(&boarded("LocalEnu"));
    assert!(mini.visible && mini.minimized);
    set_minimized(false);
    let chrome = CabinHudInput {
        chrome_hidden: true,
        ..boarded("LocalEnu")
    };
    assert!(!compose(&chrome).visible);
    for id in PANEL_IDS {
        assert!(!id.starts_with("native-compass"));
        assert!(!id.starts_with("native-veh"));
        assert!(!id.starts_with("native-explore"));
        assert!(!id.starts_with("native-mode"));
    }
    assert_eq!(HUD_ROOT_ID, "star-taxi-hud");
    assert_ne!(HUD_ROOT_ID, "native-compass-scale");
}

#[test]
fn labels_are_ascii_and_craft_lock_holds() {
    for label in ascii_labels() {
        assert_ascii(label);
    }
    assert_eq!(PLAYABLE_CRAFT_DID, "did:q42:design:ocs_star_taxi");
    assert_eq!(PLAYABLE_CRAFT_SLUG, "ocs-star-taxi");
    assert!(!PLAYABLE_CRAFT_DID.to_ascii_lowercase().contains("tesla"));
    assert!(!PLAYABLE_CRAFT_SLUG.contains("roadster"));
    assert!(!is_playable_craft("did:q42:cosmos:orbital-roadster-exhibit"));
    assert!(!is_playable_craft("car"));
    let snapshot = compose(&boarded("HeliocentricIcrf"));
    assert_ascii(&snapshot.regime_badge);
    assert_ascii(&snapshot.usri_header);
    assert_ascii(&snapshot.path_card);
    assert_ascii(&snapshot.copilot_line);
}

#[test]
fn embedded_space_weather_section_and_toggles_are_coherent() {
    space_weather_hud::set_mode(space_weather_hud::SpaceWeatherMode::Cycle25BenchmarkStorm);
    space_weather_hud::set_star_labels_visible(true);

    let storm = compose_space_weather_card();
    assert_eq!(
        storm.title,
        "Heliosphere & Space Weather (Sun -> L1 -> Canberra)"
    );
    assert!(storm.storm_active);
    assert!(storm.star_labels_visible);
    assert!(storm.l1_line.contains("680 km/s"));
    assert!(storm.l1_line.contains("-14.8 nT"));
    assert!(storm.l1_line.contains("6.37 Re"));
    assert!(storm.geomag_line.contains("Kp 9.0 (G5)"));
    assert!(storm.geomag_line.contains("Aurora Australis ACTIVE"));

    let next_mode = space_weather_hud::toggle_mode();
    assert_eq!(next_mode, space_weather_hud::SpaceWeatherMode::QuietSolarWind);
    let next_stars = space_weather_hud::toggle_star_labels();
    assert!(!next_stars);

    let quiet = compose_space_weather_card();
    assert!(!quiet.storm_active);
    assert!(!quiet.star_labels_visible);
    assert!(quiet.mode_badge.contains("Quiet Kp 2.3"));
    assert!(quiet.l1_line.contains("385 km/s"));
    assert!(!trademark_banned(&quiet.geomag_line));
    assert!(!quiet
        .geomag_line
        .to_ascii_lowercase()
        .contains(&format!("{}eign", "sover")));

    assert_eq!(SWX_DETAILS_ID, "star-taxi-hud-swx");
    assert_eq!(SWX_TOGGLE_BUTTON_ID, "star-taxi-swx-toggle");
    assert_eq!(STARS_TOGGLE_BUTTON_ID, "star-taxi-stars-toggle");

    space_weather_hud::set_mode(space_weather_hud::SpaceWeatherMode::Cycle25BenchmarkStorm);
    space_weather_hud::set_star_labels_visible(true);
}
