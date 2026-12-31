// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Single-source-of-truth 14-body Solar System ephemeris bridge delegating directly to
//! `qualia_core_db::render::gpu::astro_and_diag_lenses` (Meeus/VSOP87/ELP2000-82 + Standish JPL).

#[cfg(feature = "qualia-runtime")]
pub use qualia_core_db::render::gpu::astro_and_diag_lenses::{
    compute_solar_system_ephemeris, julian_date_from_unix_s, kepler_elements_j2000,
    propagate_body_icrf_m, solve_kepler_eccentric_anomaly, BodyEphemerisState, SolarSystemBody,
    AU_M, EARTH_MEAN_RADIUS_M, J2000_JD,
};

#[cfg(not(feature = "qualia-runtime"))]
pub const J2000_JD: f64 = 2_451_545.0;
#[cfg(not(feature = "qualia-runtime"))]
pub const AU_M: f64 = 149_597_870_700.0;
#[cfg(not(feature = "qualia-runtime"))]
pub const EARTH_MEAN_RADIUS_M: f64 = 6_371_010.0;

#[cfg(not(feature = "qualia-runtime"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SolarSystemBody {
    Sun, Mercury, Venus, Earth, Moon, Mars, Phobos, Deimos,
    Ceres, Jupiter, Saturn, Uranus, Neptune, Pluto,
}

#[cfg(not(feature = "qualia-runtime"))]
impl SolarSystemBody {
    pub const ALL: [Self; 14] = [
        Self::Sun, Self::Mercury, Self::Venus, Self::Earth, Self::Moon, Self::Mars,
        Self::Phobos, Self::Deimos, Self::Ceres, Self::Jupiter, Self::Saturn,
        Self::Uranus, Self::Neptune, Self::Pluto,
    ];
    pub const fn radius_m(self) -> f64 {
        match self {
            Self::Sun => 695_700_000.0, Self::Mercury => 2_439_400.0,
            Self::Venus => 6_051_840.0, Self::Earth => EARTH_MEAN_RADIUS_M,
            Self::Moon => 1_737_400.0, Self::Mars => 3_389_920.0,
            Self::Phobos => 11_266.7, Self::Deimos => 6_200.0,
            Self::Ceres => 469_700.0, Self::Jupiter => 69_911_000.0,
            Self::Saturn => 58_232_000.0, Self::Uranus => 25_362_000.0,
            Self::Neptune => 24_622_000.0, Self::Pluto => 1_188_300.0,
        }
    }
}

#[cfg(not(feature = "qualia-runtime"))]
pub fn propagate_body_icrf_m(_body: SolarSystemBody, _jd_ut: f64) -> [f64; 3] {
    [f64::NAN; 3]
}

/// Converts an ISO-8601 UTC/TDB date-time string (`YYYY-MM-DDTHH:MM:SSZ`) into a Julian Date
/// using Howard Hinnant's civil-from-days proleptic Gregorian formula, falling back to `J2000_JD`.
pub fn epoch_tdb_to_jd(epoch_tdb: &str) -> f64 {
    let s = epoch_tdb.trim().trim_end_matches('Z');
    let mut parts = s.split('T');
    let Some(date_str) = parts.next() else { return J2000_JD; };
    let mut d = date_str.split('-');
    let (Ok(y), Ok(m), Ok(day)) = (
        d.next().unwrap_or("").parse::<i64>(),
        d.next().unwrap_or("").parse::<i64>(),
        d.next().unwrap_or("").parse::<i64>(),
    ) else {
        return J2000_JD;
    };
    let frac = if let Some(time_str) = parts.next() {
        let mut t = time_str.split(':');
        let h = t.next().unwrap_or("0").parse::<f64>().unwrap_or(0.0);
        let min = t.next().unwrap_or("0").parse::<f64>().unwrap_or(0.0);
        let sec = t.next().unwrap_or("0").parse::<f64>().unwrap_or(0.0);
        (h * 3600.0 + min * 60.0 + sec) / 86_400.0
    } else {
        0.0
    };
    let y_adj = y - if m <= 2 { 1 } else { 0 };
    let era = y_adj.div_euclid(400);
    let yoe = y_adj - era * 400;
    let mp = m + if m > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days_since_unix = era * 146_097 + doe - 719_468;
    2_440_587.5 + (days_since_unix as f64) + frac
}
