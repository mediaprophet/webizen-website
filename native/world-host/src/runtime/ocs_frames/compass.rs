//! ICRF/Galactic sky basis, HEALPix sectoring, atmospheric layer labels, and cosmic compass.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::colocated::ocs_hierarchy_label;
use super::origin::ScaleRegime;
use vibe::cosmic::atmosphere::{AtmosphericLayer, AtmosphericProfile};
use vibe::cosmic::nested::compute_healpix_index;

/// Camera look direction unit vector `[fx, fy, fz]` in scene space for orbit `(yaw_rad, pitch_rad)`.
///
/// Matches `etalon_render::spatial_math::camera::orbit_forward`:
/// horizontal forward is `[-sin(yaw), 0, -cos(yaw)]` and vertical look elevation is `-sin(pitch)`.
pub fn camera_scene_forward_unit_vec(yaw_rad: f32, pitch_rad: f32) -> [f64; 3] {
    let yaw = if yaw_rad.is_finite() {
        yaw_rad as f64
    } else {
        0.0
    };
    let pitch = if pitch_rad.is_finite() {
        (pitch_rad as f64).clamp(-1.45, 1.45)
    } else {
        0.0
    };
    let cp = pitch.cos();
    let raw = [-cp * yaw.sin(), -pitch.sin(), -cp * yaw.cos()];
    normalize_unit3(raw, [0.0, 0.0, -1.0])
}

/// Proper `SO(3)` rotation from scene look vector `[fx, fy, fz]` to ICRF `[X_icrf, Y_icrf, Z_icrf]`.
///
/// Maps `yaw = 0, pitch = 0` (`[0, 0, -1]`) to `RA 00h00m, Dec +00.0°` (`[1, 0, 0]`),
/// pitching up (`fy > 0`) toward `+Z_icrf` (Dec `+90°`), pitching down (`fy < 0`) toward `-Z_icrf`
/// (Southern sky, e.g. Crux `-63°`), with `det = +1` so constellations are never mirrored.
#[inline]
pub const fn scene_vec_to_icrf_vec(v: [f64; 3]) -> [f64; 3] {
    [-v[2], -v[0], v[1]]
}

/// Inverse `SO(3)` rotation from ICRF `[X_icrf, Y_icrf, Z_icrf]` back to scene space `[fx, fy, fz]`.
#[inline]
pub const fn icrf_vec_to_scene_vec(icrf: [f64; 3]) -> [f64; 3] {
    [-icrf[1], icrf[2], -icrf[0]]
}

/// Canonical camera-to-ICRF unit direction vector shared by `#native-compass-scale` and `hyg_star_dome`.
pub fn camera_icrf_unit_vec(yaw_rad: f32, pitch_rad: f32) -> [f64; 3] {
    let fwd = camera_scene_forward_unit_vec(yaw_rad, pitch_rad);
    normalize_unit3(scene_vec_to_icrf_vec(fwd), [1.0, 0.0, 0.0])
}

/// Convert an ICRF unit direction `[x, y, z]` into equatorial `(ra_deg, dec_deg)` with
/// `ra_deg in [0, 360)` and `dec_deg in [-90, +90]`.
pub fn icrf_unit_to_ra_dec_deg(icrf: [f64; 3]) -> (f64, f64) {
    let u = normalize_unit3(icrf, [1.0, 0.0, 0.0]);
    let ra_deg = u[1].atan2(u[0]).to_degrees().rem_euclid(360.0);
    let dec_deg = u[2].clamp(-1.0, 1.0).asin().to_degrees();
    (ra_deg, dec_deg)
}

/// Convert equatorial `(ra_deg, dec_deg)` into an ICRF J2000 unit direction `[x, y, z]`.
pub fn ra_dec_deg_to_icrf_unit(ra_deg: f64, dec_deg: f64) -> [f64; 3] {
    let ra = ra_deg.to_radians();
    let dec = dec_deg.clamp(-90.0, 90.0).to_radians();
    let cos_dec = dec.cos();
    [cos_dec * ra.cos(), cos_dec * ra.sin(), dec.sin()]
}

/// Format equatorial coordinates as `RA HHhMMm · Dec ±DD.D°`.
pub fn format_icrf_ra_dec(ra_deg: f64, dec_deg: f64) -> String {
    let ra_norm = if ra_deg.is_finite() {
        ra_deg.rem_euclid(360.0)
    } else {
        0.0
    };
    let total_min = ((ra_norm / 15.0) * 60.0).round() as i32;
    let wrapped_min = total_min.rem_euclid(24 * 60);
    let hh = wrapped_min / 60;
    let mm = wrapped_min % 60;

    let dec = if dec_deg.is_finite() {
        dec_deg.clamp(-90.0, 90.0)
    } else {
        0.0
    };
    let dec_clean = if dec.abs() < 0.05 { 0.0 } else { dec };
    format!("RA {hh:02}h{mm:02}m · Dec {dec_clean:+05.1}°")
}

/// Standard J2000 ICRF-to-Galactic 3x3 rotation matrix
/// (NGP `RA = 192.85948°`, `Dec = +27.12825°`, `l_NCP = 122.93192°`).
const ICRF_TO_GALACTIC_J2000: [[f64; 3]; 3] = [
    [-0.054_875_560_4, -0.873_437_090_2, -0.483_835_015_5],
    [0.494_109_427_9, -0.444_829_630_0, 0.746_982_244_5],
    [-0.867_666_149_0, -0.198_076_373_4, 0.455_983_776_2],
];

/// Rotate an ICRF J2000 unit direction into the IAU Galactic frame.
pub fn icrf_unit_to_galactic_vec(icrf: [f64; 3]) -> [f64; 3] {
    let u = normalize_unit3(icrf, [1.0, 0.0, 0.0]);
    let m = &ICRF_TO_GALACTIC_J2000;
    let g = [
        m[0][0] * u[0] + m[0][1] * u[1] + m[0][2] * u[2],
        m[1][0] * u[0] + m[1][1] * u[1] + m[1][2] * u[2],
        m[2][0] * u[0] + m[2][1] * u[1] + m[2][2] * u[2],
    ];
    normalize_unit3(g, [1.0, 0.0, 0.0])
}

/// Convert an ICRF J2000 unit direction into IAU Galactic `(l_deg, b_deg)` with
/// `l_deg in [0, 360)` and `b_deg in [-90, +90]`.
pub fn icrf_unit_to_galactic_deg(icrf: [f64; 3]) -> (f64, f64) {
    let g = icrf_unit_to_galactic_vec(icrf);
    let l_deg = g[1].atan2(g[0]).to_degrees().rem_euclid(360.0);
    let b_deg = g[2].clamp(-1.0, 1.0).asin().to_degrees();
    (l_deg, b_deg)
}

/// Format IAU Galactic coordinates as `Gal l DDD.D° · b ±DD.D°`.
pub fn format_galactic_coords(l_deg: f64, b_deg: f64) -> String {
    let l_norm = if l_deg.is_finite() {
        l_deg.rem_euclid(360.0)
    } else {
        0.0
    };
    let l_clean = if (l_norm - 360.0).abs() < 0.05 {
        0.0
    } else {
        l_norm
    };
    let b = if b_deg.is_finite() {
        b_deg.clamp(-90.0, 90.0)
    } else {
        0.0
    };
    let b_clean = if b.abs() < 0.05 { 0.0 } else { b };
    format!("Gal l {l_clean:05.1}° · b {b_clean:+05.1}°")
}

/// Compute the deterministic OCS `HEALPix` sector index (`nside = 64`) for an ICRF unit direction.
pub fn icrf_healpix_sector(icrf_unit: [f64; 3]) -> u64 {
    let u = normalize_unit3(icrf_unit, [1.0, 0.0, 0.0]);
    let vec_i64 = [
        (u[0] * 1_000_000.0).round() as i64,
        (u[1] * 1_000_000.0).round() as i64,
        (u[2] * 1_000_000.0).round() as i64,
    ];
    compute_healpix_index(vec_i64, 64)
}

/// Classify a `PlanetaryWgs84` altitude (`10 km .. 10,000 km`) using `vibe::cosmic::atmosphere::AtmosphericLayer`.
pub fn planetary_atmospheric_layer(altitude_m: f64) -> AtmosphericLayer {
    let alt = if altitude_m.is_finite() {
        altitude_m.max(12_000.0)
    } else {
        12_000.0
    };
    AtmosphericProfile::earth().layer_at_altitude(alt)
}

/// Title-case atmospheric layer label for the `PlanetaryWgs84` HUD readout.
pub fn planetary_atmospheric_layer_label(altitude_m: f64) -> &'static str {
    match planetary_atmospheric_layer(altitude_m) {
        AtmosphericLayer::Troposphere | AtmosphericLayer::Stratosphere => "Stratosphere",
        AtmosphericLayer::Mesosphere => "Mesosphere",
        AtmosphericLayer::Thermosphere => "Thermosphere",
        AtmosphericLayer::Exosphere => "Exosphere",
    }
}

/// Format the OCS v2.2.0 cosmic heading & sector zone strings for space regimes (`ScaleRegime != LocalEnu`).
pub fn format_cosmic_compass(
    regime: ScaleRegime,
    yaw_rad: f32,
    pitch_rad: f32,
    altitude_m: f64,
) -> (String, String) {
    let icrf = camera_icrf_unit_vec(yaw_rad, pitch_rad);
    let pix = icrf_healpix_sector(icrf);
    let level = ocs_hierarchy_label(regime);
    match regime {
        ScaleRegime::PlanetaryWgs84 => {
            let (ra_deg, dec_deg) = icrf_unit_to_ra_dec_deg(icrf);
            let layer = planetary_atmospheric_layer_label(altitude_m);
            (
                format_icrf_ra_dec(ra_deg, dec_deg),
                format!("{level} · HPX #{pix} · {layer}"),
            )
        }
        ScaleRegime::HeliocentricIcrf => {
            let (ra_deg, dec_deg) = icrf_unit_to_ra_dec_deg(icrf);
            (
                format_icrf_ra_dec(ra_deg, dec_deg),
                format!("{level} · HPX #{pix} · Sol Sector"),
            )
        }
        ScaleRegime::GalacticCosmos => {
            let (l_deg, b_deg) = icrf_unit_to_galactic_deg(icrf);
            (
                format_galactic_coords(l_deg, b_deg),
                format!("{level} · HPX #{pix} · Galactic"),
            )
        }
        ScaleRegime::LocalEnu => {
            let (ra_deg, dec_deg) = icrf_unit_to_ra_dec_deg(icrf);
            (
                format_icrf_ra_dec(ra_deg, dec_deg),
                format!("{level} · HPX #{pix} · Local ENU"),
            )
        }
    }
}

fn normalize_unit3(v: [f64; 3], fallback: [f64; 3]) -> [f64; 3] {
    if !v.iter().all(|c| c.is_finite()) {
        return fallback;
    }
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len > 1e-12 && len.is_finite() {
        [v[0] / len, v[1] / len, v[2] / len]
    } else {
        fallback
    }
}
