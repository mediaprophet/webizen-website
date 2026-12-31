// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Hysteresis-gated sky session, space ramp, and star-dome opacity resolution.

use super::types::{
    MeshAvailability, Nav04Option, SkyAuthority, SkyBand, SkyFrame, SkyTickInput,
    DUSK_CLEAR_COLOR, DUSK_EXPOSURE_EV, DUSK_SUN, EARTH_SOLAR_ORBIT_Y_M, HELIOCENTRIC_MESHES,
    MESH_EARTH, MESH_SUN, MESH_SUN_BILLBOARD, NAV04_OPTION_B_OVERLOOK_Y_M, PLANETARY_MESHES,
    SKY_PRESET_DUSK, SKY_PRESET_SPACE, SPACE_CLEAR_COLOR, SPACE_EXPOSURE_EV, SPACE_SUN,
};
use super::weather::{
    apply_weather_to_exposure, apply_weather_to_sky_color, apply_weather_to_sun, lerp_f64,
    WeatherAtmosphereModel, WeatherSnapshot,
};
use super::weather_fields::WeatherRegime;
use crate::runtime::ocs_frames::{
    select_regime_with_hysteresis, ScaleRegime, HYSTERESIS_BAND_FRACTION, LOCAL_TO_PLANETARY_M,
    PLANETARY_TO_HELIOCENTRIC_M,
};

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

    pub fn weather_regime(&self) -> WeatherRegime {
        self.weather.regime()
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
            SkyBand::DuskToSpaceRamp => {
                "Dusk-to-space ramp across the 15 percent hysteresis band."
            }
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
