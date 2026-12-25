//! Unit tests for orbital sky policy, hysteresis ramp, NAV-04 Option A, and star dome opacity.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::runtime::ocs_frames::{
    select_regime_with_hysteresis, ScaleRegime, HYSTERESIS_BAND_FRACTION,
};

pub(super) fn camp() -> SkyTickInput {
    SkyTickInput::default()
}

pub(super) fn orbit() -> SkyTickInput {
    SkyTickInput {
        boarded: true,
        regime: ScaleRegime::HeliocentricIcrf,
        altitude_m: EARTH_SOLAR_ORBIT_Y_M,
        reduced_motion: false,
        meshes: MeshAvailability::all_loaded(),
        ground: GroundAtmosphere::midday(),
    }
}

pub(super) fn assert_finite_rgba(c: [f64; 4]) {
    for v in c {
        assert!(
            v.is_finite() && (0.0..=1.0).contains(&v),
            "clear_color {c:?}"
        );
    }
}

fn trademark_banned(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    lower.contains("tesla") || lower.contains("spacex") || lower.contains("elon")
}

fn assert_no_trademarks(frame: &SkyFrame) {
    for id in &frame.celestial_mesh_ids {
        assert!(!trademark_banned(id), "mesh id {id}");
    }
    assert!(!trademark_banned(frame.sun_disk_mesh_id));
    assert!(!trademark_banned(DID_EARTH));
    assert!(!trademark_banned(DID_MOON));
    assert!(!trademark_banned(DID_SUN));
    assert!(!trademark_banned(DID_STARMAN));
    assert!(!trademark_banned(DID_TAXI));
    assert!(!trademark_banned(MESH_STARMAN));
}

#[test]
fn sky_preset_zero_carries_starfield_and_at_least_one_celestial_mesh() {
    let frame = resolve_sky(orbit());
    assert_eq!(frame.sky_preset, SKY_PRESET_SPACE);
    assert!(frame.starfield_active);
    assert!(frame.html_class_orbital_starfield);
    assert!(!frame.celestial_mesh_ids.is_empty());
    assert!(frame.celestial_mesh_ids.contains(&MESH_EARTH));
    assert!(frame.celestial_mesh_ids.contains(&MESH_SUN));
    assert!(frame.sky_preset_zero_is_accompanied());
    assert_eq!(frame.band, SkyBand::Space);
    assert!(!frame.ground_atmosphere);
    assert_eq!(frame.space_weight, 1.0);
    assert_eq!(frame.nav04_option, Nav04Option::GlobeAndRebase);
    assert_eq!(frame.earth_solar_orbit_y_m, EARTH_SOLAR_ORBIT_Y_M);
    assert_finite_rgba(frame.clear_color);
    assert!(frame.clear_color[0] < 0.05 && frame.clear_color[2] < 0.1);
    assert_no_trademarks(&frame);
}

#[test]
fn catchment_keeps_ground_atmosphere_below_10_km() {
    let mut input = camp();
    input.altitude_m = 150.0;
    input.regime = ScaleRegime::LocalEnu;
    input.boarded = false;
    let frame = resolve_sky(input);
    assert_eq!(frame.band, SkyBand::CatchmentGround);
    assert!(frame.ground_atmosphere);
    assert!(!frame.starfield_active);
    assert!(!frame.star_twinkle);
    assert_eq!(frame.sky_preset, SKY_PRESET_MIDDAY);
    assert_eq!(frame.clear_color, MIDDAY_CLEAR_COLOR);
    assert!(frame.celestial_mesh_ids.is_empty());
    assert_eq!(frame.authority, SkyAuthority::DeferToCatchment);
    assert!(frame.space_weight < 0.01);

    input.boarded = true;
    input.altitude_m = 5_000.0;
    let boarded_camp = resolve_sky(input);
    assert!(boarded_camp.ground_atmosphere);
    assert_ne!(boarded_camp.sky_preset, SKY_PRESET_SPACE);
    assert!(!boarded_camp.starfield_active);
    assert_eq!(boarded_camp.authority, SkyAuthority::Apply);
    assert!(boarded_camp.sky_preset_zero_is_accompanied());
}

#[test]
fn hysteresis_15_percent_does_not_strobe_starfield() {
    let mut session = SkySession::new();
    let mut flips = 0;
    let mut last = false;
    // Oscillate across the 10 km seam inside the 8.5..11.5 km band.
    let alts = [
        9_500.0, 10_000.0, 10_500.0, 10_000.0, 9_500.0, 10_200.0, 10_800.0, 9_800.0,
    ];
    for alt in alts {
        let frame = session.tick(SkyTickInput {
            boarded: true,
            regime: ScaleRegime::LocalEnu,
            altitude_m: alt,
            ..SkyTickInput::default()
        });
        if frame.starfield_active != last {
            flips += 1;
            last = frame.starfield_active;
        }
        assert_ne!(
            frame.sky_preset, SKY_PRESET_SPACE,
            "climb from LocalEnu must not commit space at {alt}"
        );
        assert!(!frame.starfield_active);
        assert_eq!(session.last_regime(), ScaleRegime::LocalEnu);
    }
    assert_eq!(
        flips, 0,
        "starfield must not strobe inside the hysteresis band"
    );

    let committed = session.tick(SkyTickInput {
        boarded: true,
        regime: ScaleRegime::LocalEnu,
        altitude_m: 12_000.0,
        ..SkyTickInput::default()
    });
    assert_eq!(session.last_regime(), ScaleRegime::PlanetaryWgs84);
    assert_eq!(committed.sky_preset, SKY_PRESET_SPACE);
    assert!(committed.starfield_active);
    assert!(committed.sky_preset_zero_is_accompanied());

    // Descend through 9.5 km: still Planetary, sky stays space (no strobe).
    let mut space_flips = 0;
    let mut space_last = committed.starfield_active;
    for alt in [11_000.0, 10_000.0, 9_500.0, 10_200.0, 9_200.0] {
        let frame = session.tick(SkyTickInput {
            boarded: true,
            regime: ScaleRegime::PlanetaryWgs84,
            altitude_m: alt,
            ..SkyTickInput::default()
        });
        if frame.starfield_active != space_last {
            space_flips += 1;
            space_last = frame.starfield_active;
        }
        assert_eq!(session.last_regime(), ScaleRegime::PlanetaryWgs84);
        assert_eq!(frame.sky_preset, SKY_PRESET_SPACE);
        assert!(frame.starfield_active);
    }
    assert_eq!(space_flips, 0);

    let back = session.tick(SkyTickInput {
        boarded: true,
        regime: ScaleRegime::PlanetaryWgs84,
        altitude_m: 8_000.0,
        ..SkyTickInput::default()
    });
    assert_eq!(session.last_regime(), ScaleRegime::LocalEnu);
    assert!(back.ground_atmosphere);
    assert!(!back.starfield_active);
    assert_ne!(back.sky_preset, SKY_PRESET_SPACE);
}

#[test]
fn reduced_motion_skips_star_twinkle() {
    let mut input = orbit();
    input.reduced_motion = false;
    let twinkle = resolve_sky(input);
    assert!(twinkle.starfield_active);
    assert!(twinkle.star_twinkle);

    input.reduced_motion = true;
    let still = resolve_sky(input);
    assert!(still.starfield_active);
    assert!(!still.star_twinkle);
    assert_eq!(still.sky_preset, SKY_PRESET_SPACE);
    assert!(still.sky_preset_zero_is_accompanied());

    input.altitude_m = 150.0;
    input.regime = ScaleRegime::LocalEnu;
    let ground = resolve_sky(input);
    assert!(!ground.star_twinkle);
    assert!(!ground.starfield_active);
}

#[test]
fn nav04_option_b_is_rejected() {
    assert!(NAV04_OPTION_B_REJECTED);
    assert_eq!(earth_solar_orbit_pose_y_m(), 12_500_000.0);
    assert_ne!(earth_solar_orbit_pose_y_m(), NAV04_OPTION_B_OVERLOOK_Y_M);
    assert!(is_rejected_option_b_height(420.0));
    assert!(!is_rejected_option_b_height(EARTH_SOLAR_ORBIT_Y_M));
    let frame = resolve_sky(orbit());
    assert_eq!(frame.nav04_option, Nav04Option::GlobeAndRebase);
    assert_eq!(frame.earth_solar_orbit_y_m, 12_500_000.0);
    assert!((frame.earth_solar_orbit_y_m - 420.0).abs() > 1_000.0);
    assert_eq!(frame.authority, SkyAuthority::Apply);
}

#[test]
fn dusk_to_space_ramp_is_monotonic_in_the_band() {
    let mut session = SkySession::new();
    let mut prev_w = -1.0;
    let mut prev_blue = f64::INFINITY;
    for alt in [8_500.0, 9_500.0, 10_500.0, 11_400.0] {
        let frame = session.tick(SkyTickInput {
            boarded: true,
            regime: ScaleRegime::LocalEnu,
            altitude_m: alt,
            ground: GroundAtmosphere::dusk(),
            ..SkyTickInput::default()
        });
        assert!(
            frame.space_weight >= prev_w - 1e-12,
            "ramp must not reverse at {alt}"
        );
        assert!(
            frame.clear_color[2] <= prev_blue + 1e-12,
            "dusk-to-space clear_color must darken"
        );
        assert_ne!(frame.sky_preset, SKY_PRESET_SPACE);
        assert!(!frame.starfield_active);
        prev_w = frame.space_weight;
        prev_blue = frame.clear_color[2];
        if alt > space_commit_down_m() + 1.0 && alt < space_commit_up_m() {
            assert_eq!(frame.band, SkyBand::DuskToSpaceRamp);
        }
    }
    let space = session.tick(SkyTickInput {
        boarded: true,
        regime: ScaleRegime::LocalEnu,
        altitude_m: 12_000.0,
        ..SkyTickInput::default()
    });
    assert_eq!(space.band, SkyBand::Space);
    assert_eq!(space.space_weight, 1.0);
    assert_eq!(space.clear_color, SPACE_CLEAR_COLOR);
}

#[test]
fn sun_disk_uses_emissive_mesh_and_billboard_only_on_load_fail() {
    let mut input = orbit();
    input.meshes = MeshAvailability::all_loaded();
    let mesh = resolve_sky(input);
    assert_eq!(mesh.sun_disk, SunDiskSource::EmissiveMesh);
    assert_eq!(mesh.sun_disk_mesh_id, MESH_SUN);
    assert!(mesh.celestial_mesh_ids.contains(&MESH_SUN));
    assert!(!mesh.celestial_mesh_ids.contains(&MESH_SUN_BILLBOARD));

    input.meshes = MeshAvailability::none_loaded();
    let billboard = resolve_sky(input);
    assert_eq!(billboard.sun_disk, SunDiskSource::BillboardFallback);
    assert_eq!(billboard.sun_disk_mesh_id, MESH_SUN_BILLBOARD);
    assert_eq!(billboard.sky_preset, SKY_PRESET_SPACE);
    assert!(billboard.starfield_active);
    assert!(billboard.celestial_mesh_ids.contains(&MESH_SUN_BILLBOARD));
    assert!(billboard.sky_preset_zero_is_accompanied());
}

#[test]
fn planetary_and_heliocentric_list_distinct_space10_companions() {
    let planet = resolve_sky(SkyTickInput {
        boarded: true,
        regime: ScaleRegime::PlanetaryWgs84,
        altitude_m: 400_000.0,
        ..SkyTickInput::default()
    });
    assert_eq!(planet.sky_preset, SKY_PRESET_SPACE);
    assert_eq!(
        planet.celestial_mesh_ids,
        vec![MESH_EARTH, MESH_EARTH_ATMOSPHERE]
    );

    let helio = resolve_sky(orbit());
    assert!(helio.celestial_mesh_ids.contains(&MESH_MOON));
    assert!(helio.celestial_mesh_ids.contains(&MESH_STARMAN));
    assert_ne!(planet.celestial_mesh_ids, helio.celestial_mesh_ids);
    assert_eq!(helio.sun_disk, SunDiskSource::EmissiveMesh);
}

#[test]
fn hysteresis_constants_match_ocs_fifteen_percent() {
    assert!((HYSTERESIS_BAND_FRACTION - 0.15).abs() < 1e-12);
    assert!((space_commit_up_m() - 11_500.0).abs() < 1e-9);
    assert!((space_commit_down_m() - 8_500.0).abs() < 1e-9);
    assert_eq!(GROUND_ATMOSPHERE_CEILING_M, 10_000.0);
    assert_eq!(
        select_regime_with_hysteresis(ScaleRegime::LocalEnu, 10_500.0),
        ScaleRegime::LocalEnu
    );
    assert_eq!(
        select_regime_with_hysteresis(ScaleRegime::LocalEnu, 12_000.0),
        ScaleRegime::PlanetaryWgs84
    );
    assert_eq!(
        select_regime_with_hysteresis(ScaleRegime::PlanetaryWgs84, 9_500.0),
        ScaleRegime::PlanetaryWgs84
    );
    assert_eq!(
        select_regime_with_hysteresis(ScaleRegime::PlanetaryWgs84, 8_000.0),
        ScaleRegime::LocalEnu
    );
}

#[test]
fn playable_craft_is_star_taxi_not_starman() {
    assert_eq!(DID_TAXI, "did:q42:design:ocs_star_taxi");
    assert_ne!(DID_TAXI, DID_STARMAN);
    assert!(!trademark_banned(DID_TAXI));
    assert!(!trademark_banned(DID_STARMAN));
    assert!(!trademark_banned(MESH_STARMAN));
}

#[test]
fn star_dome_opacity_ramps_across_regimes_and_time_of_day() {
    assert_eq!(star_dome_opacity(ScaleRegime::LocalEnu, 5.0, false), 0.0);
    assert_eq!(star_dome_opacity(ScaleRegime::LocalEnu, 5.0, true), 0.75);

    let p_low = star_dome_opacity(ScaleRegime::PlanetaryWgs84, 10_000.0, false);
    let p_mid = star_dome_opacity(ScaleRegime::PlanetaryWgs84, 400_000.0, false);
    let p_high = star_dome_opacity(ScaleRegime::PlanetaryWgs84, 10_000_000.0, false);
    assert!((p_low - 0.35).abs() < 1e-4);
    assert!((p_high - 0.95).abs() < 1e-4);
    assert!(p_low < p_mid && p_mid < p_high);

    assert_eq!(
        star_dome_opacity(ScaleRegime::HeliocentricIcrf, 12_500_000.0, false),
        1.0
    );
    assert_eq!(
        star_dome_opacity(ScaleRegime::GalacticCosmos, 2.0e12, false),
        1.0
    );
}
