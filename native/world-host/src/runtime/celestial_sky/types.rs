// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Sky policy types, constants, mesh availability, and painted sky frame snapshots.

use super::weather::WeatherSnapshot;
use crate::runtime::ocs_frames::{ScaleRegime, LOCAL_TO_PLANETARY_M};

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
pub const MIDDAY_SUN: [f32; 5] = [-0.64, 0.58, 0.50, 1.32, 0.36];

pub const SPACE_EXPOSURE_EV: f32 = 0.0;
pub const DUSK_EXPOSURE_EV: f32 = -0.15;
pub const MIDDAY_EXPOSURE_EV: f32 = 0.0;

pub const ORBITAL_STARFIELD_CLASS: &str = "orbital-starfield";

/// SPACE-03 / SPACE-10 mesh ids. No Tesla/SpaceX/Elon tokens.
pub const MESH_EARTH: &str = "celestial-earth";
pub const MESH_EARTH_ATMOSPHERE: &str = "celestial-earth-atmosphere";
pub const MESH_MOON: &str = "celestial-moon";
pub const MESH_SUN: &str = "celestial-sun";
pub const MESH_STARMAN: &str = "orbital-roadster-exhibit";
pub const MESH_SUN_BILLBOARD: &str = "sun-disk-billboard";

pub const DID_EARTH: &str = "did:q42:design:celestial_earth";
pub const DID_MOON: &str = "did:q42:design:celestial_moon";
pub const DID_SUN: &str = "did:q42:design:celestial_sun";
pub const DID_STARMAN: &str = "did:q42:design:starman_roadster_exhibit";
pub const DID_TAXI: &str = "did:q42:design:ocs_star_taxi";

pub const FRAME_EARTH_SOLAR_ORBIT: &str = "earth-solar-orbit";

pub(super) const PLANETARY_MESHES: [&str; 2] = [MESH_EARTH, MESH_EARTH_ATMOSPHERE];
pub(super) const HELIOCENTRIC_MESHES: [&str; 5] = [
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
