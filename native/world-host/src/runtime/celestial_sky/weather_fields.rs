//! Weather regimes, multi-layer cloud coverage, and barometric wind field (V032-3).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

/// Minimum clamped sea-level barometric pressure (hPa).
pub const BAROMETRIC_MIN_HPA: f32 = 980.0;
/// Maximum clamped sea-level barometric pressure (hPa).
pub const BAROMETRIC_MAX_HPA: f32 = 1040.0;
/// Reference high-pressure ridge (hPa) for wind-gradient coupling.
pub const BAROMETRIC_REFERENCE_HIGH_HPA: f32 = 1026.0;
/// Reference low-pressure storm trough (hPa) for wind-gradient coupling.
pub const BAROMETRIC_STORM_LOW_HPA: f32 = 992.0;

/// Five deterministic Australian catchment weather regimes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WeatherRegime {
    /// Bright high-pressure Australian blue sky with sparse high-altitude wispy cirrus.
    ClearCirrus,
    /// Fair-weather sky with scattered buoyant cumulus puffs and gentle breeze.
    FairCumulus,
    /// Broad low-to-mid stratus cloud deck softening sunlight into cool diffuse grey.
    OvercastStratus,
    /// Passing rain squall with dense cloud cover, precipitation, and wet-surface sheen.
    SquallRain,
    /// Deep convective cumulonimbus storm cell with heavy rain, strong gusts, and
    /// `PhotosensitiveEnvelope`-clamped soft-glow lightning (`<= 3.0 Hz`).
    Thunderstorm,
}

impl Default for WeatherRegime {
    fn default() -> Self {
        Self::ClearCirrus
    }
}

impl WeatherRegime {
    pub const fn all() -> [Self; 5] {
        [
            Self::ClearCirrus,
            Self::FairCumulus,
            Self::OvercastStratus,
            Self::SquallRain,
            Self::Thunderstorm,
        ]
    }

    pub const fn label_en_au(self) -> &'static str {
        match self {
            Self::ClearCirrus => "Clear Cirrus",
            Self::FairCumulus => "Fair Cumulus",
            Self::OvercastStratus => "Overcast Stratus",
            Self::SquallRain => "Squall Rain",
            Self::Thunderstorm => "Thunderstorm",
        }
    }

    /// Typical sea-level barometric pressure (hPa) associated with this weather regime.
    pub const fn nominal_pressure_hpa(self) -> f32 {
        match self {
            Self::ClearCirrus => 1022.0,
            Self::FairCumulus => 1016.0,
            Self::OvercastStratus => 1009.0,
            Self::SquallRain => 1001.0,
            Self::Thunderstorm => 994.0,
        }
    }
}

/// Multi-layer cloud coverage (`0.0..=1.0`) and optical tint parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CloudLayerSpec {
    /// High-altitude wispy ice-crystal cirrus coverage (`0.0..=1.0`).
    pub cirrus_coverage: f32,
    /// Mid/low-altitude puffy fair-weather cumulus coverage (`0.0..=1.0`).
    pub cumulus_coverage: f32,
    /// Deep convective dark cumulonimbus storm density (`0.0..=1.0`).
    pub cumulonimbus_density: f32,
    /// Effective overcast darkening factor (`0.0` = bright clear sky, `1.0` = deep storm overcast).
    pub overcast_darkening: f32,
    /// Cloud-scattered sky tint target RGB (`0.0..=1.0`) blended over the clear dome.
    pub sky_tint_rgb: [f64; 3],
    /// Upper-level cloud drift speed (m/s).
    pub drift_speed_mps: f32,
}

impl CloudLayerSpec {
    /// Deterministic baseline cloud layer specification for a regime and barometric pressure.
    pub fn for_regime(regime: WeatherRegime, pressure_hpa: f32) -> Self {
        let p = sanitize_pressure_hpa(pressure_hpa);
        let deficit = barometric_pressure_deficit(p);
        let (cirrus, cumulus, storm, overcast, tint, base_drift) = match regime {
            WeatherRegime::ClearCirrus => (
                0.22_f32,
                0.05_f32,
                0.00_f32,
                0.04_f32,
                [0.42_f64, 0.64, 0.90],
                3.5_f32,
            ),
            WeatherRegime::FairCumulus => {
                (0.18, 0.45, 0.04, 0.18, [0.54, 0.69, 0.85], 6.0)
            }
            WeatherRegime::OvercastStratus => {
                (0.35, 0.72, 0.32, 0.52, [0.46, 0.50, 0.55], 9.5)
            }
            WeatherRegime::SquallRain => {
                (0.25, 0.65, 0.68, 0.72, [0.29, 0.34, 0.41], 14.5)
            }
            WeatherRegime::Thunderstorm => {
                (0.20, 0.55, 0.95, 0.88, [0.14, 0.17, 0.23], 20.0)
            }
        };
        // Slight barometric deepening when pressure falls below standard ridge.
        let pressure_boost = (deficit * 0.08).clamp(0.0, 0.10);
        Self {
            cirrus_coverage: cirrus.clamp(0.0, 1.0),
            cumulus_coverage: (cumulus + pressure_boost * 0.5).clamp(0.0, 1.0),
            cumulonimbus_density: if matches!(regime, WeatherRegime::ClearCirrus) {
                0.0
            } else {
                (storm + pressure_boost).clamp(0.0, 1.0)
            },
            overcast_darkening: (overcast + pressure_boost * 0.4).clamp(0.0, 1.0),
            sky_tint_rgb: tint,
            drift_speed_mps: (base_drift + 6.0 * deficit).max(0.5),
        }
    }
}

/// Directional wind field coupled to barometric pressure gradient (`hPa`) and gust turbulence.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarometricWindField {
    /// Sea-level barometric pressure in hectopascals (typically `992.0..=1026.0` hPa).
    pub pressure_hpa: f32,
    /// Prevailing wind azimuth in radians (`0.0` = +X East, `PI/2` = +Z North in ENU).
    pub prevailing_azimuth_rad: f32,
    /// Deterministic wind velocity vector `[vx, vy, vz]` in m/s.
    pub wind_vector_mps: [f32; 3],
    /// Instantaneous wind speed magnitude in m/s (`|wind_vector_mps|`).
    pub wind_speed_mps: f32,
    /// Gust turbulence envelope (`0.0..=1.0`).
    pub gust_turbulence: f32,
    /// Flora sway amplitude (radians) for `SKL1` trees and shrubs.
    pub flora_sway_amplitude_rad: f32,
    /// Flora sway oscillation frequency (Hz) for `SKL1` trees and shrubs.
    pub flora_sway_frequency_hz: f32,
    /// River and lake surface wave chop factor (`0.0..=1.0`).
    pub water_wave_chop: f32,
}

impl BarometricWindField {
    /// Evaluate deterministic barometric wind, gust turbulence, `SKL1` flora sway,
    /// and river/lake wave chop at `time_s`.
    pub fn evaluate(
        pressure_hpa: f32,
        prevailing_azimuth_rad: f32,
        regime: WeatherRegime,
        time_s: f64,
    ) -> Self {
        let p = sanitize_pressure_hpa(pressure_hpa);
        let t = if time_s.is_finite() { time_s } else { 0.0 };
        let az_base = if prevailing_azimuth_rad.is_finite() {
            prevailing_azimuth_rad
        } else {
            0.0
        };
        let deficit = barometric_pressure_deficit(p);

        let (regime_speed_boost, regime_gust_bias) = match regime {
            WeatherRegime::ClearCirrus => (0.0_f32, 0.00_f32),
            WeatherRegime::FairCumulus => (0.8, 0.06),
            WeatherRegime::OvercastStratus => (1.5, 0.10),
            WeatherRegime::SquallRain => (4.0, 0.20),
            WeatherRegime::Thunderstorm => (6.5, 0.30),
        };

        // Low pressure drives steeper horizontal pressure gradients and stronger sustained wind.
        let base_speed_mps = 1.2 + 16.5 * deficit.powf(1.25) + regime_speed_boost;

        // Deterministic multi-harmonic gust envelope (zero external RNG).
        let gust_wave = (0.50
            + 0.30 * (t * 0.73).sin()
            + 0.20 * (t * 1.91 + 1.1).cos())
        .clamp(0.0, 1.0) as f32;
        let gust_intensity = (0.10 + 0.72 * deficit.min(1.0) + regime_gust_bias).clamp(0.0, 1.0);
        let gust_turbulence = (gust_intensity * (0.55 + 0.45 * gust_wave)).clamp(0.0, 1.0);

        let gust_mps = base_speed_mps * (0.10 + 0.50 * gust_turbulence);
        let horiz_mps = base_speed_mps + gust_mps;

        // Slight directional veer + vertical convective turbulence.
        let veer = 0.18 * gust_turbulence * (t * 0.47).sin() as f32;
        let az = az_base + veer;
        let vx = horiz_mps * az.cos();
        let vz = horiz_mps * az.sin();
        let vy = (0.04 + 0.12 * gust_turbulence) * horiz_mps * (t * 1.13 + 0.7).sin() as f32;
        let wind_speed_mps = (vx * vx + vy * vy + vz * vz).sqrt();

        let wind_norm = (wind_speed_mps / 26.0).clamp(0.0, 1.0);
        let flora_sway_amplitude_rad =
            (0.015 + 0.30 * wind_norm.powf(1.15) * (0.75 + 0.25 * gust_turbulence))
                .clamp(0.0, 0.42);
        let flora_sway_frequency_hz = (0.28 + 1.45 * wind_norm).clamp(0.20, 2.20);
        let water_wave_chop = (wind_norm * 0.85 + gust_turbulence * 0.15).clamp(0.0, 1.0);

        Self {
            pressure_hpa: p,
            prevailing_azimuth_rad: az_base,
            wind_vector_mps: [vx, vy, vz],
            wind_speed_mps,
            gust_turbulence,
            flora_sway_amplitude_rad,
            flora_sway_frequency_hz,
            water_wave_chop,
        }
    }
}

pub(super) fn sanitize_pressure_hpa(pressure_hpa: f32) -> f32 {
    if pressure_hpa.is_finite() {
        pressure_hpa.clamp(BAROMETRIC_MIN_HPA, BAROMETRIC_MAX_HPA)
    } else {
        1013.25
    }
}

pub(super) fn barometric_pressure_deficit(pressure_hpa: f32) -> f32 {
    let span = (BAROMETRIC_REFERENCE_HIGH_HPA - BAROMETRIC_STORM_LOW_HPA).max(1.0);
    ((BAROMETRIC_REFERENCE_HIGH_HPA - pressure_hpa) / span).clamp(0.0, 1.35)
}
