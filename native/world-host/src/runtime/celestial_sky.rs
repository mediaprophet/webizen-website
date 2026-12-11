//! Atmosphere, dynamic weather/clouds, and starfield continuity so orbit is never a blank navy screen (SPACE-11, V032-3).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! NAV-04 Option A: when boarded or `ScaleRegime != LocalEnu`, apply a dusk-to-space
//! ramp, starfield, dark `clear_color`, and SPACE-10 celestial instances. Option B
//! (teleport `earth-solar-orbit` down to 420 m) is rejected.
//!
//! Integrator (`ui.rs`): call [`SkySession::tick`] / [`resolve_sky`] when boarded or
//! the hysteresis-gated regime is not LocalEnu. Do not unload first-paint identities.
//! Sun disk is the SPACE-03 emissive mesh; billboard only if that mesh failed to load.

#![allow(dead_code)]

use super::ocs_frames::{
    select_regime_with_hysteresis, ScaleRegime, HYSTERESIS_BAND_FRACTION, LOCAL_TO_PLANETARY_M,
    PLANETARY_TO_HELIOCENTRIC_M,
};
use super::plenum_safety::{PhotosensitiveEnvelope, MAX_PHOTOSENSITIVE_FLASH_HZ};

/// Tour-stop / orbit camera height. Matches `earth-solar-orbit` at 12 500 km, never 420 m.
pub const EARTH_SOLAR_ORBIT_Y_M: f64 = 12_500_000.0;
/// Rejected NAV-04 Option B overlook height.
pub const NAV04_OPTION_B_OVERLOOK_Y_M: f64 = 420.0;
pub const NAV04_OPTION_B_REJECTED: bool = true;

/// Catchment ground atmosphere is in force below this seam (with 15% hysteresis).
pub const GROUND_ATMOSPHERE_CEILING_M: f64 = LOCAL_TO_PLANETARY_M;

pub const SKY_PRESET_SPACE: u32 = 0;
pub const SKY_PRESET_DUSK: u32 = 3;
pub const SKY_PRESET_MIDDAY: u32 = 1;

pub const SPACE_CLEAR_COLOR: [f64; 4] = [0.02, 0.03, 0.07, 1.0];
pub const DUSK_CLEAR_COLOR: [f64; 4] = [0.09, 0.13, 0.24, 1.0];
pub const MIDDAY_CLEAR_COLOR: [f64; 4] = [0.36, 0.58, 0.86, 1.0];

pub const SPACE_SUN: [f32; 5] = [0.55, 0.42, 0.72, 1.95, 0.14];
pub const DUSK_SUN: [f32; 5] = [-0.30, 0.72, -0.58, 0.62, 0.18];
pub const MIDDAY_SUN: [f32; 5] = [-0.45, 0.82, 0.34, 1.75, 0.30];

pub const SPACE_EXPOSURE_EV: f32 = 0.0;
pub const DUSK_EXPOSURE_EV: f32 = -0.15;
pub const MIDDAY_EXPOSURE_EV: f32 = 0.0;

pub const ORBITAL_STARFIELD_CLASS: &str = "orbital-starfield";

/// SPACE-03 / SPACE-10 mesh ids. No Tesla/SpaceX/Elon tokens.
pub const MESH_EARTH: &str = "celestial-earth";
pub const MESH_EARTH_ATMOSPHERE: &str = "celestial-earth-atmosphere";
pub const MESH_MOON: &str = "celestial-moon";
pub const MESH_SUN: &str = "celestial-sun";
pub const MESH_STARMAN: &str = "starman-roadster-exhibit";
pub const MESH_SUN_BILLBOARD: &str = "sun-disk-billboard";

pub const DID_EARTH: &str = "did:q42:design:celestial_earth";
pub const DID_MOON: &str = "did:q42:design:celestial_moon";
pub const DID_SUN: &str = "did:q42:design:celestial_sun";
pub const DID_STARMAN: &str = "did:q42:design:starman_roadster_exhibit";
pub const DID_TAXI: &str = "did:q42:design:ocs_star_taxi";

pub const FRAME_EARTH_SOLAR_ORBIT: &str = "earth-solar-orbit";

const PLANETARY_MESHES: [&str; 2] = [MESH_EARTH, MESH_EARTH_ATMOSPHERE];
const HELIOCENTRIC_MESHES: [&str; 5] = [
    MESH_EARTH,
    MESH_EARTH_ATMOSPHERE,
    MESH_MOON,
    MESH_SUN,
    MESH_STARMAN,
];

/// Whether this module, not the catchment time-of-day presets, owns the sky.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkyAuthority {
    DeferToCatchment,
    Apply,
}

/// Discrete sky band after 15% hysteresis. Ramp interpolates dusk into space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkyBand {
    CatchmentGround,
    DuskToSpaceRamp,
    Space,
}

/// Sun disk: SPACE-03 emissive photosphere, else a billboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SunDiskSource {
    EmissiveMesh,
    BillboardFallback,
}

/// Locked NAV-04 choice. Option B is never selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav04Option {
    GlobeAndRebase,
}

/// Loaded SPACE-10 / SPACE-03 companions. Billboard is used only when the Sun mesh is absent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct MeshAvailability {
    pub earth: bool,
    pub earth_atmosphere: bool,
    pub moon: bool,
    pub sun: bool,
    pub starman: bool,
}

impl MeshAvailability {
    pub const fn none_loaded() -> Self {
        Self {
            earth: false,
            earth_atmosphere: false,
            moon: false,
            sun: false,
            starman: false,
        }
    }

    pub const fn all_loaded() -> Self {
        Self {
            earth: true,
            earth_atmosphere: true,
            moon: true,
            sun: true,
            starman: true,
        }
    }

    pub fn sun_disk(self) -> SunDiskSource {
        if self.sun {
            SunDiskSource::EmissiveMesh
        } else {
            SunDiskSource::BillboardFallback
        }
    }

    pub fn sun_disk_mesh_id(self) -> &'static str {
        if self.sun {
            MESH_SUN
        } else {
            MESH_SUN_BILLBOARD
        }
    }
}

/// Catchment lighting retained below 10 km. Integrator may pass the live time-of-day.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundAtmosphere {
    pub sky_preset: u32,
    pub clear_color: [f64; 4],
    pub sun: [f32; 5],
    pub exposure_ev: f32,
}

impl GroundAtmosphere {
    pub const fn midday() -> Self {
        Self {
            sky_preset: SKY_PRESET_MIDDAY,
            clear_color: MIDDAY_CLEAR_COLOR,
            sun: MIDDAY_SUN,
            exposure_ev: MIDDAY_EXPOSURE_EV,
        }
    }

    pub const fn dusk() -> Self {
        Self {
            sky_preset: SKY_PRESET_DUSK,
            clear_color: DUSK_CLEAR_COLOR,
            sun: DUSK_SUN,
            exposure_ev: DUSK_EXPOSURE_EV,
        }
    }
}

/// One tick of sky policy. Integrator fills this from locomotion + boarding + mesh load.
#[derive(Clone, Copy, Debug)]
pub struct SkyTickInput {
    pub boarded: bool,
    pub regime: ScaleRegime,
    pub altitude_m: f64,
    pub reduced_motion: bool,
    pub meshes: MeshAvailability,
    pub ground: GroundAtmosphere,
}

impl Default for SkyTickInput {
    fn default() -> Self {
        Self {
            boarded: false,
            regime: ScaleRegime::LocalEnu,
            altitude_m: 5.0,
            reduced_motion: false,
            meshes: MeshAvailability::all_loaded(),
            ground: GroundAtmosphere::midday(),
        }
    }
}

/// Painted sky snapshot. `sky_preset == 0` always carries starfield plus a celestial mesh.
#[derive(Clone, Debug, PartialEq)]
pub struct SkyFrame {
    pub authority: SkyAuthority,
    pub band: SkyBand,
    pub sky_preset: u32,
    pub clear_color: [f64; 4],
    pub sun: [f32; 5],
    pub exposure_ev: f32,
    pub starfield_active: bool,
    pub star_twinkle: bool,
    pub html_class_orbital_starfield: bool,
    pub ground_atmosphere: bool,
    pub space_weight: f64,
    pub celestial_mesh_ids: Vec<&'static str>,
    pub sun_disk: SunDiskSource,
    pub sun_disk_mesh_id: &'static str,
    pub nav04_option: Nav04Option,
    pub earth_solar_orbit_y_m: f64,
    pub description_en_au: &'static str,
    pub weather: Option<WeatherSnapshot>,
}

impl SkyFrame {
    pub fn sky_preset_zero_is_accompanied(&self) -> bool {
        self.sky_preset != SKY_PRESET_SPACE
            || (self.starfield_active && !self.celestial_mesh_ids.is_empty())
    }
}

/// Sticky 15% hysteresis so the sky does not strobe at the 10 km seam.
#[derive(Clone, Debug)]
pub struct SkySession {
    last_regime: ScaleRegime,
    weather: WeatherAtmosphereModel,
}

impl Default for SkySession {
    fn default() -> Self {
        Self::new()
    }
}

impl SkySession {
    pub fn new() -> Self {
        Self {
            last_regime: ScaleRegime::LocalEnu,
            weather: WeatherAtmosphereModel::default(),
        }
    }

    pub fn with_regime(last_regime: ScaleRegime) -> Self {
        Self {
            last_regime,
            weather: WeatherAtmosphereModel::default(),
        }
    }

    pub fn last_regime(&self) -> ScaleRegime {
        self.last_regime
    }

    pub fn weather_model(&self) -> &WeatherAtmosphereModel {
        &self.weather
    }

    pub fn weather_model_mut(&mut self) -> &mut WeatherAtmosphereModel {
        &mut self.weather
    }

    pub fn set_weather_regime(&mut self, regime: WeatherRegime) {
        self.weather.set_regime(regime);
    }

    pub fn set_barometric_pressure_hpa(&mut self, pressure_hpa: f32) {
        self.weather.set_pressure_hpa(pressure_hpa);
    }

    /// Advance hysteresis from the previous committed regime and paint a frame.
    pub fn tick(&mut self, input: SkyTickInput) -> SkyFrame {
        let gated = select_regime_with_hysteresis(self.last_regime, input.altitude_m);
        self.last_regime = gated;
        let mut next = input;
        next.regime = gated;
        resolve_sky(next)
    }

    /// Advance hysteresis and dynamic weather/cloud physics, modulating ground sky tint.
    pub fn tick_with_weather(&mut self, input: SkyTickInput, time_s: f64) -> SkyFrame {
        let gated = select_regime_with_hysteresis(self.last_regime, input.altitude_m);
        self.last_regime = gated;
        let mut next = input;
        next.regime = gated;
        let snapshot = self.weather.evaluate(time_s, input.reduced_motion);
        resolve_sky_with_weather(next, &snapshot)
    }
}

pub fn sky_authority(boarded: bool, regime: ScaleRegime) -> SkyAuthority {
    if boarded || regime != ScaleRegime::LocalEnu {
        SkyAuthority::Apply
    } else {
        SkyAuthority::DeferToCatchment
    }
}

/// Climb commit at 11.5 km; descend commit at 8.5 km. Same 15% band as `ocs_frames`.
pub fn space_commit_up_m() -> f64 {
    LOCAL_TO_PLANETARY_M * (1.0 + HYSTERESIS_BAND_FRACTION)
}

pub fn space_commit_down_m() -> f64 {
    LOCAL_TO_PLANETARY_M * (1.0 - HYSTERESIS_BAND_FRACTION)
}

/// Continuous dusk-to-space mix in the hysteresis band. 0 = ground, 1 = space.
pub fn space_weight(altitude_m: f64, gated_regime: ScaleRegime) -> f64 {
    if gated_regime != ScaleRegime::LocalEnu {
        return 1.0;
    }
    let alt = finite_alt(altitude_m);
    let down = space_commit_down_m();
    let up = space_commit_up_m();
    if !(up > down) {
        return 0.0;
    }
    ((alt - down) / (up - down)).clamp(0.0, 1.0)
}

pub fn companions_for_regime(regime: ScaleRegime) -> &'static [&'static str] {
    match regime {
        ScaleRegime::LocalEnu => &[],
        ScaleRegime::PlanetaryWgs84 => &PLANETARY_MESHES,
        ScaleRegime::HeliocentricIcrf | ScaleRegime::GalacticCosmos => &HELIOCENTRIC_MESHES,
    }
}

/// Space sky always names at least Earth (globe) so `sky_preset = 0` is never empty.
pub fn space_companion_ids(regime: ScaleRegime, meshes: MeshAvailability) -> Vec<&'static str> {
    let mut ids: Vec<&'static str> = companions_for_regime(regime).to_vec();
    if ids.is_empty() {
        ids.push(MESH_EARTH);
    }
    if !meshes.sun && !ids.contains(&MESH_SUN_BILLBOARD) {
        if let Some(pos) = ids.iter().position(|id| *id == MESH_SUN) {
            ids[pos] = MESH_SUN_BILLBOARD;
        } else {
            ids.push(MESH_SUN_BILLBOARD);
        }
    }
    ids
}

pub fn earth_solar_orbit_pose_y_m() -> f64 {
    EARTH_SOLAR_ORBIT_Y_M
}

pub fn is_rejected_option_b_height(y_m: f64) -> bool {
    (y_m - NAV04_OPTION_B_OVERLOOK_Y_M).abs() < 1.0
}

/// Paint sky for one frame. `input.regime` should already be hysteresis-gated;
/// [`SkySession::tick`] re-gates from the previous commit when the caller only has altitude.
pub fn resolve_sky(input: SkyTickInput) -> SkyFrame {
    let altitude_m = finite_alt(input.altitude_m);
    let gated = select_regime_with_hysteresis(input.regime, altitude_m);
    let weight = space_weight(altitude_m, gated);
    let in_space = gated != ScaleRegime::LocalEnu;
    let in_ramp = !in_space && weight > 0.0 && weight < 1.0;
    let band = if in_space {
        SkyBand::Space
    } else if in_ramp {
        SkyBand::DuskToSpaceRamp
    } else {
        SkyBand::CatchmentGround
    };
    let authority = sky_authority(input.boarded, gated);

    let (sky_preset, clear_color, sun, exposure_ev, starfield_active, ground_atmosphere) =
        if in_space {
            (
                SKY_PRESET_SPACE,
                SPACE_CLEAR_COLOR,
                SPACE_SUN,
                SPACE_EXPOSURE_EV,
                true,
                false,
            )
        } else if in_ramp {
            (
                SKY_PRESET_DUSK,
                lerp_rgba(DUSK_CLEAR_COLOR, SPACE_CLEAR_COLOR, weight),
                lerp_sun(DUSK_SUN, SPACE_SUN, weight),
                lerp_f32(DUSK_EXPOSURE_EV, SPACE_EXPOSURE_EV, weight),
                false,
                false,
            )
        } else {
            (
                input.ground.sky_preset,
                input.ground.clear_color,
                input.ground.sun,
                input.ground.exposure_ev,
                false,
                true,
            )
        };

    let celestial_mesh_ids = if starfield_active || sky_preset == SKY_PRESET_SPACE {
        space_companion_ids(gated, input.meshes)
    } else {
        Vec::new()
    };
    let sun_disk = input.meshes.sun_disk();
    let sun_disk_mesh_id = input.meshes.sun_disk_mesh_id();
    let star_twinkle = starfield_active && !input.reduced_motion;

    SkyFrame {
        authority,
        band,
        sky_preset,
        clear_color,
        sun,
        exposure_ev,
        starfield_active,
        star_twinkle,
        html_class_orbital_starfield: starfield_active,
        ground_atmosphere,
        space_weight: weight,
        celestial_mesh_ids,
        sun_disk,
        sun_disk_mesh_id,
        nav04_option: Nav04Option::GlobeAndRebase,
        earth_solar_orbit_y_m: EARTH_SOLAR_ORBIT_Y_M,
        description_en_au: match band {
            SkyBand::CatchmentGround => {
                "Catchment ground atmosphere below 10 km. Starfield stays off."
            }
            SkyBand::DuskToSpaceRamp => "Dusk-to-space ramp across the 15 percent hysteresis band.",
            SkyBand::Space => {
                "Orbital starfield and celestial meshes. Orbit is not a blank navy screen."
            }
        },
        weather: None,
    }
}

/// Paint sky for one frame with dynamic cloud tint, overcast darkening, and
/// `PhotosensitiveEnvelope`-safe lightning glow wired into the ground sky dome.
pub fn resolve_sky_with_weather(input: SkyTickInput, weather: &WeatherSnapshot) -> SkyFrame {
    let mut frame = resolve_sky(input);
    match frame.band {
        SkyBand::CatchmentGround => {
            frame.clear_color = apply_weather_to_sky_color(frame.clear_color, weather);
            frame.sun = apply_weather_to_sun(frame.sun, weather);
            frame.exposure_ev = apply_weather_to_exposure(frame.exposure_ev, weather);
        }
        SkyBand::DuskToSpaceRamp => {
            // Smoothly fade tropospheric cloud tint out as altitude approaches space.
            let tro_weight = (1.0 - frame.space_weight).clamp(0.0, 1.0);
            let tinted = apply_weather_to_sky_color(frame.clear_color, weather);
            let sun_tinted = apply_weather_to_sun(frame.sun, weather);
            let exp_tinted = apply_weather_to_exposure(frame.exposure_ev, weather);
            frame.clear_color = lerp_rgba(frame.clear_color, tinted, tro_weight);
            frame.sun = lerp_sun(frame.sun, sun_tinted, tro_weight);
            frame.exposure_ev = lerp_f32(frame.exposure_ev, exp_tinted, tro_weight);
        }
        SkyBand::Space => {}
    }
    frame.weather = Some(*weather);
    frame
}

// ============================================================================
// V032-3: Dynamic Clouds, Weather States, Barometric Pressure & Wind Physics
// ============================================================================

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
            WeatherRegime::FairCumulus => (
                0.18,
                0.45,
                0.04,
                0.18,
                [0.54, 0.69, 0.85],
                6.0,
            ),
            WeatherRegime::OvercastStratus => (
                0.35,
                0.72,
                0.32,
                0.52,
                [0.46, 0.50, 0.55],
                9.5,
            ),
            WeatherRegime::SquallRain => (
                0.25,
                0.65,
                0.68,
                0.72,
                [0.29, 0.34, 0.41],
                14.5,
            ),
            WeatherRegime::Thunderstorm => (
                0.20,
                0.55,
                0.95,
                0.88,
                [0.14, 0.17, 0.23],
                20.0,
            ),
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
        Self::new(WeatherRegime::ClearCirrus)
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
        let wet_surface_roughness_factor = (1.0 - 0.82 * rain_intensity.powf(0.75)).clamp(0.18, 1.0);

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

fn sanitize_pressure_hpa(pressure_hpa: f32) -> f32 {
    if pressure_hpa.is_finite() {
        pressure_hpa.clamp(BAROMETRIC_MIN_HPA, BAROMETRIC_MAX_HPA)
    } else {
        1013.25
    }
}

fn barometric_pressure_deficit(pressure_hpa: f32) -> f32 {
    let span = (BAROMETRIC_REFERENCE_HIGH_HPA - BAROMETRIC_STORM_LOW_HPA).max(1.0);
    ((BAROMETRIC_REFERENCE_HIGH_HPA - pressure_hpa) / span).clamp(0.0, 1.35)
}

/// Overlay opacity for the 3D HYG v4.2 navigational star dome.
///
/// - `1.0` in `HeliocentricIcrf` and `GalacticCosmos`
/// - Smooth logarithmic ramp `0.35..=0.95` across `PlanetaryWgs84` (`10 km .. 10,000 km`)
/// - `0.75` at Dusk/Night in `LocalEnu`
/// - `0.0` at Midday in `LocalEnu`
pub fn star_dome_opacity(regime: ScaleRegime, altitude_m: f64, is_night_or_dusk: bool) -> f32 {
    match regime {
        ScaleRegime::HeliocentricIcrf | ScaleRegime::GalacticCosmos => 1.0,
        ScaleRegime::PlanetaryWgs84 => {
            let alt = finite_alt(altitude_m).clamp(LOCAL_TO_PLANETARY_M, PLANETARY_TO_HELIOCENTRIC_M);
            let min_log = LOCAL_TO_PLANETARY_M.log10();
            let max_log = PLANETARY_TO_HELIOCENTRIC_M.log10();
            let span = (max_log - min_log).max(1e-6);
            let t = ((alt.log10() - min_log) / span).clamp(0.0, 1.0);
            (0.35 + 0.60 * t) as f32
        }
        ScaleRegime::LocalEnu => {
            if is_night_or_dusk {
                0.75
            } else {
                0.0
            }
        }
    }
}

fn finite_alt(altitude_m: f64) -> f64 {
    if altitude_m.is_finite() {
        altitude_m.max(0.0)
    } else {
        0.0
    }
}

fn lerp_f64(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn lerp_f32(a: f32, b: f32, t: f64) -> f32 {
    (a as f64 + (b as f64 - a as f64) * t) as f32
}

fn lerp_rgba(a: [f64; 4], b: [f64; 4], t: f64) -> [f64; 4] {
    [
        lerp_f64(a[0], b[0], t),
        lerp_f64(a[1], b[1], t),
        lerp_f64(a[2], b[2], t),
        lerp_f64(a[3], b[3], t),
    ]
}

fn lerp_sun(a: [f32; 5], b: [f32; 5], t: f64) -> [f32; 5] {
    [
        lerp_f32(a[0], b[0], t),
        lerp_f32(a[1], b[1], t),
        lerp_f32(a[2], b[2], t),
        lerp_f32(a[3], b[3], t),
        lerp_f32(a[4], b[4], t),
    ]
}

fn trademark_banned(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    lower.contains("tesla") || lower.contains("spacex") || lower.contains("elon")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camp() -> SkyTickInput {
        SkyTickInput::default()
    }

    fn orbit() -> SkyTickInput {
        SkyTickInput {
            boarded: true,
            regime: ScaleRegime::HeliocentricIcrf,
            altitude_m: EARTH_SOLAR_ORBIT_Y_M,
            reduced_motion: false,
            meshes: MeshAvailability::all_loaded(),
            ground: GroundAtmosphere::midday(),
        }
    }

    fn assert_finite_rgba(c: [f64; 4]) {
        for v in c {
            assert!(
                v.is_finite() && (0.0..=1.0).contains(&v),
                "clear_color {c:?}"
            );
        }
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
}
