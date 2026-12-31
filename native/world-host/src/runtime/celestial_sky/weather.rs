// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Dynamic weather atmosphere model, photosensitive lightning clamp, and sky tint helpers.

use super::weather_fields::{
    sanitize_pressure_hpa, BarometricWindField, CloudLayerSpec, WeatherRegime,
};
use crate::runtime::plenum_safety::{PhotosensitiveEnvelope, MAX_PHOTOSENSITIVE_FLASH_HZ};

/// Complete evaluated weather snapshot for a single simulation tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeatherSnapshot {
    pub regime: WeatherRegime,
    pub clouds: CloudLayerSpec,
    pub wind: BarometricWindField,
    /// Precipitation intensity (`0.0` = dry, `1.0` = heavy storm downpour).
    pub rain_intensity: f32,
    /// Wet-surface roughness multiplier (`1.0` = dry matte, `0.18` = drenched glossy sheen).
    pub wet_surface_roughness_factor: f32,
    /// `PhotosensitiveEnvelope`-safe lightning flash intensity (`0.0..=1.0`, soft-glow clamped).
    pub lightning_flash_intensity: f32,
    /// Observed lightning flash frequency in Hz (strictly `<= 3.0 Hz`).
    pub lightning_flash_hz: f32,
    /// `true` when the `PhotosensitiveEnvelope` clamped a rapid strobe to soft-glow slew.
    pub lightning_clamped_to_soft_glow: bool,
}

/// Deterministic, zero-external-dependency dynamic weather, cloud, barometric wind,
/// and photosensitive-safe lightning atmosphere model (V032-3).
#[derive(Clone, Debug)]
pub struct WeatherAtmosphereModel {
    regime: WeatherRegime,
    pressure_hpa: f32,
    prevailing_azimuth_rad: f32,
    photosensitive: PhotosensitiveEnvelope,
}

impl Default for WeatherAtmosphereModel {
    fn default() -> Self {
        Self::new(WeatherRegime::FairCumulus)
    }
}

impl WeatherAtmosphereModel {
    pub fn new(regime: WeatherRegime) -> Self {
        Self {
            regime,
            pressure_hpa: regime.nominal_pressure_hpa(),
            prevailing_azimuth_rad: 0.42, // Typical ENE/SE catchment breeze azimuth.
            photosensitive: PhotosensitiveEnvelope::default(),
        }
    }

    pub fn with_pressure(regime: WeatherRegime, pressure_hpa: f32) -> Self {
        Self {
            regime,
            pressure_hpa: sanitize_pressure_hpa(pressure_hpa),
            prevailing_azimuth_rad: 0.42,
            photosensitive: PhotosensitiveEnvelope::default(),
        }
    }

    pub fn regime(&self) -> WeatherRegime {
        self.regime
    }

    pub fn set_regime(&mut self, regime: WeatherRegime) {
        self.regime = regime;
        self.pressure_hpa = regime.nominal_pressure_hpa();
    }

    pub fn pressure_hpa(&self) -> f32 {
        self.pressure_hpa
    }

    pub fn set_pressure_hpa(&mut self, pressure_hpa: f32) {
        self.pressure_hpa = sanitize_pressure_hpa(pressure_hpa);
    }

    pub fn prevailing_azimuth_rad(&self) -> f32 {
        self.prevailing_azimuth_rad
    }

    pub fn set_prevailing_azimuth_rad(&mut self, azimuth_rad: f32) {
        if azimuth_rad.is_finite() {
            self.prevailing_azimuth_rad = azimuth_rad;
        }
    }

    /// Pass an explicit raw lightning luminance excitation through the internal
    /// `PhotosensitiveEnvelope` so flash rate is strictly clamped `<= 3.0 Hz`
    /// via soft-glow slew.
    pub fn clamp_lightning_excitation(
        &mut self,
        now_ms: u64,
        requested_luminance: f32,
        reduced_motion: bool,
    ) -> (f32, f32, bool) {
        let req = if reduced_motion {
            0.0
        } else {
            requested_luminance.clamp(0.0, 1.0)
        };
        let outcome = self.photosensitive.evaluate_frame(now_ms, req);
        (
            outcome.emitted_luminance,
            outcome.observed_flash_hz.min(MAX_PHOTOSENSITIVE_FLASH_HZ),
            outcome.clamped_to_soft_glow,
        )
    }

    /// Evaluate the complete deterministic weather state at `time_s`.
    pub fn evaluate(&mut self, time_s: f64, reduced_motion: bool) -> WeatherSnapshot {
        let t = if time_s.is_finite() && time_s >= 0.0 {
            time_s
        } else {
            0.0
        };
        let clouds = CloudLayerSpec::for_regime(self.regime, self.pressure_hpa);
        let wind = BarometricWindField::evaluate(
            self.pressure_hpa,
            self.prevailing_azimuth_rad,
            self.regime,
            t,
        );

        let rain_wave = (0.85 + 0.15 * (t * 0.37).sin()).clamp(0.70, 1.0) as f32;
        let rain_intensity = match self.regime {
            WeatherRegime::ClearCirrus => 0.0,
            WeatherRegime::FairCumulus => 0.0,
            WeatherRegime::OvercastStratus => 0.05 * rain_wave,
            WeatherRegime::SquallRain => (0.62 * rain_wave).clamp(0.0, 1.0),
            WeatherRegime::Thunderstorm => (0.94 * rain_wave).clamp(0.0, 1.0),
        };

        // Dry surfaces retain roughness factor 1.0; drenched surfaces drop smoothly to 0.18.
        let wet_surface_roughness_factor =
            (1.0 - 0.82 * rain_intensity.powf(0.75)).clamp(0.18, 1.0);

        let now_ms = (t * 1000.0).round() as u64;
        let raw_lightning = if matches!(self.regime, WeatherRegime::Thunderstorm) && !reduced_motion
        {
            // Natural convective sheet-lightning pulse envelope (~0.35 Hz fundamental
            // modulated by a slow storm-cell lull) guarded by `PhotosensitiveEnvelope` (<= 3.0 Hz).
            let carrier = 0.5 + 0.5 * (t * 2.2).sin();
            let cell_envelope = 0.5 + 0.5 * (t * 0.75 + 0.4).cos();
            let combined = (carrier * cell_envelope).clamp(0.0, 1.0) as f32;
            if combined > 0.68 {
                let u = ((combined - 0.68) / 0.32).clamp(0.0, 1.0);
                // Smooth soft-glow curve rather than a hard binary strobe.
                u * u * (3.0 - 2.0 * u) * 0.85
            } else {
                0.0
            }
        } else {
            0.0
        };

        let (lightning_flash_intensity, lightning_flash_hz, lightning_clamped_to_soft_glow) =
            self.clamp_lightning_excitation(now_ms, raw_lightning, reduced_motion);

        WeatherSnapshot {
            regime: self.regime,
            clouds,
            wind,
            rain_intensity,
            wet_surface_roughness_factor,
            lightning_flash_intensity,
            lightning_flash_hz,
            lightning_clamped_to_soft_glow,
        }
    }
}

/// Modulate the ground sky dome `clear_color` using multi-layer cloud tint, overcast
/// darkening, and soft-glow lightning sheet lift.
pub fn apply_weather_to_sky_color(
    base_clear_color: [f64; 4],
    weather: &WeatherSnapshot,
) -> [f64; 4] {
    let c = &weather.clouds;
    let cloud_mix = (c.cirrus_coverage * 0.14
        + c.cumulus_coverage * 0.42
        + c.cumulonimbus_density * 0.78)
        .clamp(0.0, 0.94) as f64;
    let darken = 1.0 - 0.62 * (c.overcast_darkening as f64).clamp(0.0, 1.0);
    let flash = (weather.lightning_flash_intensity as f64).clamp(0.0, 1.0);

    let r = (lerp_f64(base_clear_color[0], c.sky_tint_rgb[0], cloud_mix) * darken + 0.22 * flash)
        .clamp(0.0, 1.0);
    let g = (lerp_f64(base_clear_color[1], c.sky_tint_rgb[1], cloud_mix) * darken + 0.24 * flash)
        .clamp(0.0, 1.0);
    let b = (lerp_f64(base_clear_color[2], c.sky_tint_rgb[2], cloud_mix) * darken + 0.30 * flash)
        .clamp(0.0, 1.0);
    [r, g, b, base_clear_color[3].clamp(0.0, 1.0)]
}

/// Attenuate direct sun intensity under overcast clouds while adding soft-glow lightning ambient.
pub fn apply_weather_to_sun(base_sun: [f32; 5], weather: &WeatherSnapshot) -> [f32; 5] {
    let overcast = weather.clouds.overcast_darkening.clamp(0.0, 1.0);
    let flash = weather.lightning_flash_intensity.clamp(0.0, 1.0);
    [
        base_sun[0],
        base_sun[1],
        base_sun[2],
        (base_sun[3] * (1.0 - 0.78 * overcast) + 0.35 * flash).max(0.05),
        (base_sun[4] * (1.0 - 0.35 * overcast) + 0.25 * flash).clamp(0.05, 1.0),
    ]
}

/// Adjust exposure EV slightly for dark storm skies and soft-glow lightning.
pub fn apply_weather_to_exposure(base_exposure_ev: f32, weather: &WeatherSnapshot) -> f32 {
    let overcast = weather.clouds.overcast_darkening.clamp(0.0, 1.0);
    let flash = weather.lightning_flash_intensity.clamp(0.0, 1.0);
    base_exposure_ev - 0.25 * overcast + 0.10 * flash
}

pub(super) fn lerp_f64(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
