//! Unit tests for `runtime::play` (picking, weather, vehicles, landing, cartridge-pinned anatomy, fauna habitats).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use std::collections::BTreeMap;

fn load_clinical_cartridge_pins_for_test() -> BTreeMap<String, String> {
    let manifest_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/ewm/cartridges/clinical-anatomy.cartridge.q42.yaml"
    );
    let raw = std::fs::read_to_string(manifest_path)
        .unwrap_or_else(|e| panic!("failed to read {manifest_path}: {e}"));
    let manifest = webizen_cartridge::parse_manifest_bytes(raw.as_bytes())
        .expect("valid clinical-anatomy.cartridge.q42.yaml");
    manifest
        .assets
        .into_iter()
        .filter(|a| !a.sha256.is_empty())
        .map(|a| (a.id, a.sha256))
        .collect()
}

#[test]
fn screen_from_world_maps_origin_to_canvas_centre() {
    let vp = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.5, 1.0],
    ];
    let (sx, sy, depth) = screen_from_world(&vp, [0.0, 0.0, 0.0], 1280.0, 800.0).unwrap();
    assert!((sx - 640.0).abs() < 0.01);
    assert!((sy - 400.0).abs() < 0.01);
    assert!((depth - 0.5).abs() < 0.01);
}

#[test]
fn screen_from_world_rejects_behind_camera() {
    let vp = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, -0.5, 1.0],
    ];
    assert!(screen_from_world(&vp, [0.0, 0.0, 0.0], 1280.0, 800.0).is_none());
}

#[test]
fn better_hit_prefers_nearer_pixel() {
    let a = (10.0, 0.2, "a".into(), "car".into());
    let b = (40.0, 0.1, "b".into(), "tree".into());
    assert!(better_hit(&a, Some(&b)));
    assert!(!better_hit(&b, Some(&a)));
}

#[test]
fn parse_weather_regime_maps_all_five_regimes() {
    use super::super::celestial_sky::WeatherRegime;
    assert_eq!(parse_weather_regime("clear-cirrus"), Some(WeatherRegime::ClearCirrus));
    assert_eq!(parse_weather_regime("clear"), Some(WeatherRegime::ClearCirrus));
    assert_eq!(parse_weather_regime("fair-cumulus"), Some(WeatherRegime::FairCumulus));
    assert_eq!(parse_weather_regime("cumulus"), Some(WeatherRegime::FairCumulus));
    assert_eq!(parse_weather_regime("overcast"), Some(WeatherRegime::OvercastStratus));
    assert_eq!(parse_weather_regime("stratus"), Some(WeatherRegime::OvercastStratus));
    assert_eq!(parse_weather_regime("squall-rain"), Some(WeatherRegime::SquallRain));
    assert_eq!(parse_weather_regime("rain"), Some(WeatherRegime::SquallRain));
    assert_eq!(parse_weather_regime("thunderstorm"), Some(WeatherRegime::Thunderstorm));
    assert_eq!(parse_weather_regime("storm"), Some(WeatherRegime::Thunderstorm));
    assert_eq!(parse_weather_regime("unknown"), None);
}

#[test]
fn era_vehicle_specs_resolve_and_validate() {
    for id in [
        "compact-cabriolet-1998-red",
        "peugeot-306-cabriolet",
        "awd-estate-wagon-1996-white",
        "subaru-liberty-1996",
        "crosscountry-estate-wagon-2006-grey",
        "volvo-xc70-2006",
        "touring-estate-wagon-2009-silver",
        "audi-a4-avant-2009",
        "touring-camper-van",
        "van",
        "passat-b7-jayco",
    ] {
        let spec = resolve_era_vehicle_spec(id).unwrap_or_else(|| panic!("missing spec for {id}"));
        let desc = spec.to_descriptor();
        assert!(
            desc.validate().is_ok(),
            "descriptor for {id} failed validate(): {:?}",
            desc.validate()
        );
    }
}

#[test]
fn resolve_place_coords_handles_community_grounds_and_field_studio() {
    let (cx, cz, _, clbl) = resolve_place_coords("#community-grounds").unwrap();
    assert!((cx - 52.0).abs() < 1e-6);
    assert!((cz - 148.0).abs() < 1e-6);
    assert!(clbl.contains("Community Grounds"));
    assert!(resolve_place_coords("field-studio").is_some());
    assert!(resolve_place_coords("star-taxi-pad").is_some());
}

#[test]
fn safe_visit_landing_offsets_and_stays_above_water_and_outside_obstacles() {
    let (lx, ly, lz, _yaw) = compute_safe_visit_landing(
        10.0,
        20.0,
        10.0,
        30.0,
        |_x, _z| 0.2, // below water level
        |x, z, _r| (x, z),
    );
    assert!((lx - 10.0).abs() < 1e-6);
    assert!((lz - 23.5).abs() < 1e-6);
    assert!(ly >= super::super::vehicle::CATCHMENT_WATER_LEVEL_M + 0.35 - 1e-6);
}

#[test]
fn humancentrichealth_organ_urls_and_sanitization() {
    clear_cartridge_pin_map();
    assert_eq!(humancentrichealth_expected_sha256("humancentrichealth-organ-heart"), "");

    let (hero_id, hero_url) = humancentrichealth_asset_spec("adult-male");
    assert_eq!(hero_id, "humancentrichealth-adult-male-hero");
    assert_eq!(
        hero_url,
        "https://raw.githubusercontent.com/humancentrichealth/anatomyAtlas-adult-male/main/dist/adult-male-hero-v2-emf.10d"
    );
    for organ in [
        "heart",
        "brain",
        "lung-left",
        "lung-right",
        "liver",
        "kidney-left",
        "kidney-right",
        "spine",
        "ribcage",
        "pelvis",
    ] {
        let (oid, ourl) = humancentrichealth_asset_spec(organ);
        assert_eq!(oid, format!("humancentrichealth-organ-{organ}"));
        assert_eq!(
            ourl,
            format!(
                "https://raw.githubusercontent.com/humancentrichealth/anatomyAtlas-{organ}/main/dist/{organ}-hero-v2-emf.10d"
            )
        );
    }
    let (ecorche_id, ecorche_url) = humancentrichealth_asset_spec("whole-body-ecorche");
    assert_eq!(ecorche_id, "humancentrichealth-adult-male-hero");
    assert_eq!(ecorche_url, hero_url);
    let (lungs_id, lungs_url) = humancentrichealth_asset_spec("lungs");
    assert_eq!(lungs_id, "humancentrichealth-organ-lung-left");
    assert_eq!(
        lungs_url,
        "https://raw.githubusercontent.com/humancentrichealth/anatomyAtlas-lung-left/main/dist/lung-left-hero-v2-emf.10d"
    );
    let (kidneys_id, kidneys_url) = humancentrichealth_asset_spec("kidneys");
    assert_eq!(kidneys_id, "humancentrichealth-organ-kidney-left");
    assert_eq!(
        kidneys_url,
        "https://raw.githubusercontent.com/humancentrichealth/anatomyAtlas-kidney-left/main/dist/kidney-left-hero-v2-emf.10d"
    );
    let bilateral_lungs = humancentrichealth_asset_specs("lungs");
    assert_eq!(bilateral_lungs.len(), 2);
    assert_eq!(bilateral_lungs[0].0, "humancentrichealth-organ-lung-left");
    assert_eq!(bilateral_lungs[1].0, "humancentrichealth-organ-lung-right");
    let bilateral_kidneys = humancentrichealth_asset_specs("kidneys");
    assert_eq!(bilateral_kidneys.len(), 2);
    assert_eq!(bilateral_kidneys[0].0, "humancentrichealth-organ-kidney-left");
    assert_eq!(bilateral_kidneys[1].0, "humancentrichealth-organ-kidney-right");

    set_cartridge_pin_map(load_clinical_cartridge_pins_for_test());
    for (aid, _) in [
        humancentrichealth_asset_spec("adult-male"),
        humancentrichealth_asset_spec("heart"),
        humancentrichealth_asset_spec("brain"),
        humancentrichealth_asset_spec("lung-left"),
        humancentrichealth_asset_spec("lung-right"),
        humancentrichealth_asset_spec("resp-lungs"),
        humancentrichealth_asset_spec("liver"),
        humancentrichealth_asset_spec("kidney-left"),
        humancentrichealth_asset_spec("kidney-right"),
        humancentrichealth_asset_spec("uro-kidney"),
        humancentrichealth_asset_spec("spine"),
        humancentrichealth_asset_spec("ribcage"),
        humancentrichealth_asset_spec("pelvis"),
    ] {
        let pin = humancentrichealth_expected_sha256(&aid);
        assert_eq!(pin.len(), 64, "missing 64-hex SHA-256 pin for {aid}");
        assert!(pin.bytes().all(|b| b.is_ascii_hexdigit()));
    }
    clear_cartridge_pin_map();

    assert!(is_explorer_tim_subject(""));
    assert!(is_explorer_tim_subject("explorer-tim"));
    assert!(is_explorer_tim_subject("tim"));
    assert!(is_explorer_tim_subject("tim-homo-sapiens"));
    assert!(is_explorer_tim_subject("explorer-male-v3-skl1"));
    assert!(is_explorer_tim_subject("homo-sapiens"));
    assert!(!is_explorer_tim_subject("macropus-giganteus"));
    assert!(is_community_grounds_place("#community-grounds"));
    assert!(is_community_grounds_place("cotter-campground"));
    assert!(resolve_place_coords("talbingo-jounama").is_some());
    assert_eq!(sanitize_anatomy_organ("../evil/path"), "evilpath");
}

#[test]
fn catchment_origin_prefers_mounted_cartridge_and_falls_back() {
    set_cartridge_origin_wgs84(None);
    assert_eq!(
        catchment_origin_wgs84(),
        (
            CATCHMENT_ORIGIN_LAT_DEG,
            CATCHMENT_ORIGIN_LON_DEG,
            CATCHMENT_ORIGIN_ALT_M
        )
    );
    set_cartridge_origin_wgs84(Some([-35.30, 149.10, 560.0]));
    assert_eq!(catchment_origin_wgs84(), (-35.30, 149.10, 560.0));
    set_cartridge_origin_wgs84(None);
}

#[test]
fn fauna_habitat_classifier_and_cotter_wet_dry_boundaries() {
    assert_eq!(
        classify_fauna_habitat("ornithorhynchus-anatinus", 0.0),
        FaunaHabitatKind::ObligateAquatic
    );
    assert_eq!(
        classify_fauna_habitat("maccullochella-peelii", 0.0),
        FaunaHabitatKind::ObligateAquatic
    );
    assert_eq!(
        classify_fauna_habitat("cacatua-galerita", 12.0),
        FaunaHabitatKind::AvianOrArboreal
    );
    assert_eq!(
        classify_fauna_habitat("phascolarctos-cinereus", 4.5),
        FaunaHabitatKind::AvianOrArboreal
    );
    assert_eq!(
        classify_fauna_habitat("macropus-giganteus", 0.0),
        FaunaHabitatKind::TerrestrialDry
    );

    let rx = super::super::locomotion::catchment_river_x(16.0);
    // Kangaroo wandering onto the river centreline is pushed >= 9.2 m onto its home bank.
    let dry_x = enforce_cotter_habitat_xz(
        rx + 1.0,
        16.0,
        rx - 18.0,
        16.0,
        FaunaHabitatKind::TerrestrialDry,
        true,
    );
    assert!((dry_x - rx).abs() >= 9.2 - 1e-6);

    // Platypus wandering onto dry bank is kept <= 5.8 m inside the wet creek channel.
    let wet_x = enforce_cotter_habitat_xz(
        rx + 14.0,
        16.0,
        rx,
        16.0,
        FaunaHabitatKind::ObligateAquatic,
        true,
    );
    assert!((wet_x - rx).abs() <= 5.8 + 1e-6);
}
