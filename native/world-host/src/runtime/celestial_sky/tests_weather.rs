//! Unit tests for dynamic clouds, weather regimes, barometric wind, and lightning clamping.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::tests_sky::{assert_finite_rgba, camp, orbit};
use super::*;
use crate::runtime::plenum_safety::MAX_PHOTOSENSITIVE_FLASH_HZ;

#[test]
fn all_five_weather_regimes_shift_clouds_rain_roughness_and_sky_dome_color() {
    let mut prev_overcast = -1.0_f32;
    let mut prev_sky_blue = f64::INFINITY;
    let mut prev_storm_density = -1.0_f32;

    for regime in WeatherRegime::all() {
        let mut model = WeatherAtmosphereModel::new(regime);
        let snap = model.evaluate(1.25, true);

        assert_eq!(snap.regime, regime);
        assert!(!regime.label_en_au().is_empty());
        assert!((0.0..=1.0).contains(&snap.clouds.cirrus_coverage));
        assert!((0.0..=1.0).contains(&snap.clouds.cumulus_coverage));
        assert!((0.0..=1.0).contains(&snap.clouds.cumulonimbus_density));
        assert!((0.0..=1.0).contains(&snap.clouds.overcast_darkening));
        assert!((0.0..=1.0).contains(&snap.rain_intensity));
        assert!((0.18..=1.0).contains(&snap.wet_surface_roughness_factor));
        assert!((0.0..=1.0).contains(&snap.wind.water_wave_chop));
        assert!(snap.clouds.overcast_darkening > prev_overcast);
        assert!(snap.clouds.cumulonimbus_density >= prev_storm_density);

        let frame = resolve_sky_with_weather(camp(), &snap);
        assert_eq!(frame.band, SkyBand::CatchmentGround);
        assert_finite_rgba(frame.clear_color);
        assert_eq!(frame.weather, Some(snap));
        assert!(
            frame.clear_color[2] < prev_sky_blue,
            "sky blue channel should darken across regimes ({regime:?}): {:?} vs {prev_sky_blue}",
            frame.clear_color
        );

        prev_overcast = snap.clouds.overcast_darkening;
        prev_storm_density = snap.clouds.cumulonimbus_density;
        prev_sky_blue = frame.clear_color[2];
    }

    // Verify bright clear Australian blue vs dark stormy sky endpoints.
    let mut clear_session = SkySession::new();
    clear_session.set_weather_regime(WeatherRegime::ClearCirrus);
    let clear_frame = clear_session.tick_with_weather(camp(), 2.0);
    let clear_snap = clear_frame.weather.expect("weather snapshot attached");
    assert_eq!(clear_snap.rain_intensity, 0.0);
    assert!((clear_snap.wet_surface_roughness_factor - 1.0).abs() < 1e-6);
    assert!(clear_frame.clear_color[2] > 0.75);

    let mut storm_session = SkySession::new();
    storm_session.set_weather_regime(WeatherRegime::Thunderstorm);
    let storm_frame = storm_session.tick_with_weather(
        SkyTickInput {
            reduced_motion: true,
            ..camp()
        },
        2.0,
    );
    let storm_snap = storm_frame.weather.expect("weather snapshot attached");
    assert!(storm_snap.rain_intensity > 0.65);
    assert!(storm_snap.wet_surface_roughness_factor < 0.35);
    assert!(storm_frame.clear_color[2] < 0.25);

    // Space sky remains unaffected by tropospheric cloud darkening.
    let space_frame = resolve_sky_with_weather(orbit(), &storm_snap);
    assert_eq!(space_frame.band, SkyBand::Space);
    assert_eq!(space_frame.clear_color, SPACE_CLEAR_COLOR);
}

#[test]
fn barometric_low_pressure_drives_stronger_wind_gusts_and_flora_sway() {
    for &t in &[0.0_f64, 1.7, 4.3, 9.1] {
        let low_p = BarometricWindField::evaluate(995.0, 0.5, WeatherRegime::FairCumulus, t);
        let high_p = BarometricWindField::evaluate(1022.0, 0.5, WeatherRegime::FairCumulus, t);

        let low_mag = (low_p.wind_vector_mps[0].powi(2)
            + low_p.wind_vector_mps[1].powi(2)
            + low_p.wind_vector_mps[2].powi(2))
        .sqrt();
        assert!((low_mag - low_p.wind_speed_mps).abs() < 1e-4);

        assert!(
            low_p.wind_speed_mps > high_p.wind_speed_mps * 2.0,
            "995 hPa ({}) must produce much stronger wind than 1022 hPa ({}) at t={t}",
            low_p.wind_speed_mps,
            high_p.wind_speed_mps
        );
        assert!(
            low_p.gust_turbulence > high_p.gust_turbulence,
            "995 hPa gust ({}) must exceed 1022 hPa gust ({})",
            low_p.gust_turbulence,
            high_p.gust_turbulence
        );
        assert!(
            low_p.flora_sway_amplitude_rad > high_p.flora_sway_amplitude_rad,
            "995 hPa flora sway amplitude ({}) must exceed 1022 hPa ({})",
            low_p.flora_sway_amplitude_rad,
            high_p.flora_sway_amplitude_rad
        );
        assert!(
            low_p.flora_sway_frequency_hz > high_p.flora_sway_frequency_hz,
            "995 hPa flora sway frequency ({}) must exceed 1022 hPa ({})",
            low_p.flora_sway_frequency_hz,
            high_p.flora_sway_frequency_hz
        );
        assert!(
            low_p.water_wave_chop > high_p.water_wave_chop,
            "995 hPa wave chop ({}) must exceed 1022 hPa ({})",
            low_p.water_wave_chop,
            high_p.water_wave_chop
        );
    }
}

#[test]
fn thunderstorm_lightning_is_clamped_under_three_hz_photosensitive_envelope() {
    // 1. Natural thunderstorm ticks over 10 seconds at 50 ms cadence.
    let mut storm = WeatherAtmosphereModel::new(WeatherRegime::Thunderstorm);
    let mut saw_glow = false;
    for step in 0..200_u64 {
        let t = step as f64 * 0.05;
        let snap = storm.evaluate(t, false);
        assert!(
            snap.lightning_flash_hz <= MAX_PHOTOSENSITIVE_FLASH_HZ,
            "natural storm flash rate {} Hz exceeded {} Hz cap",
            snap.lightning_flash_hz,
            MAX_PHOTOSENSITIVE_FLASH_HZ
        );
        assert!((0.0..=1.0).contains(&snap.lightning_flash_intensity));
        if snap.lightning_flash_intensity > 0.01 {
            saw_glow = true;
        }
    }
    assert!(saw_glow, "thunderstorm should emit bounded soft-glow lightning");

    // 2. Adversarial rapid 12.5 Hz strobe excitation (alternating every 40 ms).
    let mut stress = WeatherAtmosphereModel::new(WeatherRegime::Thunderstorm);
    let mut clamped_count = 0_u32;
    for step in 0..40_u64 {
        let now_ms = step * 40;
        let req = if step % 2 == 0 { 1.0 } else { 0.0 };
        let (emitted, flash_hz, clamped) =
            stress.clamp_lightning_excitation(now_ms, req, false);
        assert!((0.0..=1.0).contains(&emitted));
        assert!(
            flash_hz <= MAX_PHOTOSENSITIVE_FLASH_HZ,
            "strobe flash rate {flash_hz} Hz exceeded {MAX_PHOTOSENSITIVE_FLASH_HZ} Hz cap"
        );
        if clamped {
            clamped_count += 1;
        }
    }
    assert!(
        clamped_count > 0,
        "rapid strobe must trigger soft-glow photosensitive clamping"
    );

    // 3. Reduced motion suppresses lightning entirely.
    let mut rm_storm = WeatherAtmosphereModel::new(WeatherRegime::Thunderstorm);
    let rm_snap = rm_storm.evaluate(2.5, true);
    assert_eq!(rm_snap.lightning_flash_intensity, 0.0);
    assert_eq!(rm_snap.lightning_flash_hz, 0.0);
}
