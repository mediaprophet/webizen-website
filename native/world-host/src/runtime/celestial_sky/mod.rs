// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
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

mod session;
mod types;
mod weather;
mod weather_fields;

#[cfg(test)]
mod tests_sky;
#[cfg(test)]
mod tests_weather;

pub use session::{
    star_dome_opacity, SkySession,
};
pub use types::{
    GroundAtmosphere, MeshAvailability, SkyAuthority, SkyTickInput, MESH_EARTH, MESH_EARTH_ATMOSPHERE, MESH_MOON, MESH_STARMAN,
    MESH_SUN, NAV04_OPTION_B_REJECTED,
};
pub use weather_fields::WeatherRegime;
