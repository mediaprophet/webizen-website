//! Atmosphere and starfield continuity so orbit is never a blank navy screen (SPACE-11).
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
}

impl SkyFrame {
    pub fn sky_preset_zero_is_accompanied(&self) -> bool {
        self.sky_preset != SKY_PRESET_SPACE
            || (self.starfield_active && !self.celestial_mesh_ids.is_empty())
    }
}

/// Sticky 15% hysteresis so the sky does not strobe at the 10 km seam.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkySession {
    last_regime: ScaleRegime,
}

impl Default for SkySession {
    fn default() -> Self {
        Self::new()
    }
}

impl SkySession {
    pub const fn new() -> Self {
        Self {
            last_regime: ScaleRegime::LocalEnu,
        }
    }

    pub const fn with_regime(last_regime: ScaleRegime) -> Self {
        Self { last_regime }
    }

    pub fn last_regime(self) -> ScaleRegime {
        self.last_regime
    }

    /// Advance hysteresis from the previous committed regime and paint a frame.
    pub fn tick(&mut self, input: SkyTickInput) -> SkyFrame {
        let gated = select_regime_with_hysteresis(self.last_regime, input.altitude_m);
        self.last_regime = gated;
        let mut next = input;
        next.regime = gated;
        resolve_sky(next)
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
    }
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
}
