//! Scale regimes, WGS84/ECEF/ENU geodetic transforms, and camera-relative floating origin.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

/// WGS84 semi-major axis in metres.
pub const WGS84_A_M: f64 = 6_378_137.0;
/// WGS84 flattening factor (`1 / 298.257223563`).
pub const WGS84_F: f64 = 1.0 / 298.257_223_563;
/// WGS84 first eccentricity squared: `e^2 = f * (2 - f)`.
pub const WGS84_E2: f64 = WGS84_F * (2.0 - WGS84_F);

/// Canonical scale-regime boundary altitudes (metres) with +/-15% hysteresis bands.
pub const LOCAL_TO_PLANETARY_M: f64 = 1.0e4;
pub const PLANETARY_TO_HELIOCENTRIC_M: f64 = 1.0e7;
pub const HELIOCENTRIC_TO_GALACTIC_M: f64 = 1.0e12;
pub const HYSTERESIS_BAND_FRACTION: f64 = 0.15;

/// Scale regimes spanning continuous zoom from a 1 cm leaf to the galactic cosmos.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ScaleRegime {
    /// Local catchment East-North-Up metres (`10^-2 m` to `10^4 m`), anchored to WGS84 geodetic origin.
    LocalEnu,
    /// Planetary WGS84 / ECEF globe + regional bioregion anchors (`10^4 m` to `10^7 m`).
    PlanetaryWgs84,
    /// Sun-centred ICRF J2000 solar system frame backed by JPL Horizons DE441 (`10^7 m` to `10^12 m`).
    HeliocentricIcrf,
    /// Extensible `.q42` celestial catalog layer (`> 10^12 m`).
    GalacticCosmos,
}

impl ScaleRegime {
    pub const fn as_str(self) -> &'static str {
        match self {
            ScaleRegime::LocalEnu => "LocalEnu",
            ScaleRegime::PlanetaryWgs84 => "PlanetaryWgs84",
            ScaleRegime::HeliocentricIcrf => "HeliocentricIcrf",
            ScaleRegime::GalacticCosmos => "GalacticCosmos",
        }
    }

    pub const fn min_altitude_m(self) -> f64 {
        match self {
            ScaleRegime::LocalEnu => 1.0e-2,
            ScaleRegime::PlanetaryWgs84 => LOCAL_TO_PLANETARY_M,
            ScaleRegime::HeliocentricIcrf => PLANETARY_TO_HELIOCENTRIC_M,
            ScaleRegime::GalacticCosmos => HELIOCENTRIC_TO_GALACTIC_M,
        }
    }

    pub const fn max_altitude_m(self) -> f64 {
        match self {
            ScaleRegime::LocalEnu => LOCAL_TO_PLANETARY_M,
            ScaleRegime::PlanetaryWgs84 => PLANETARY_TO_HELIOCENTRIC_M,
            ScaleRegime::HeliocentricIcrf => HELIOCENTRIC_TO_GALACTIC_M,
            ScaleRegime::GalacticCosmos => f64::INFINITY,
        }
    }

    pub const fn parent(self) -> Option<ScaleRegime> {
        match self {
            ScaleRegime::LocalEnu => Some(ScaleRegime::PlanetaryWgs84),
            ScaleRegime::PlanetaryWgs84 => Some(ScaleRegime::HeliocentricIcrf),
            ScaleRegime::HeliocentricIcrf => Some(ScaleRegime::GalacticCosmos),
            ScaleRegime::GalacticCosmos => None,
        }
    }

    pub const fn child(self) -> Option<ScaleRegime> {
        match self {
            ScaleRegime::LocalEnu => None,
            ScaleRegime::PlanetaryWgs84 => Some(ScaleRegime::LocalEnu),
            ScaleRegime::HeliocentricIcrf => Some(ScaleRegime::PlanetaryWgs84),
            ScaleRegime::GalacticCosmos => Some(ScaleRegime::HeliocentricIcrf),
        }
    }
}

/// Double-precision (`f64`) 3D world position in metres within the active OCS frame.
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct WorldPos64 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl WorldPos64 {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub const fn zero() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn add(self, rhs: Self) -> Self {
        Self {
            x: self.x + rhs.x,
            y: self.y + rhs.y,
            z: self.z + rhs.z,
        }
    }

    pub fn sub(self, rhs: Self) -> Self {
        Self {
            x: self.x - rhs.x,
            y: self.y - rhs.y,
            z: self.z - rhs.z,
        }
    }

    pub fn scale(self, s: f64) -> Self {
        Self {
            x: self.x * s,
            y: self.y * s,
            z: self.z * s,
        }
    }

    pub fn length(self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn distance(self, other: Self) -> f64 {
        self.sub(other).length()
    }

    pub fn dist_xz(self, other: Self) -> f64 {
        (self.x - other.x).hypot(self.z - other.z)
    }

    pub const fn to_array(self) -> [f64; 3] {
        [self.x, self.y, self.z]
    }
}

/// Default horizontal ENU rebasing threshold (metres).
/// Keeping local `f32` coordinates within `<= 500 m` guarantees `< 0.05 mm` quantization error.
pub const DEFAULT_ENU_REBASE_THRESHOLD_M: f64 = 500.0;
/// Quantized anchor snap grid (metres) preventing shadow-cascade and terrain-texel shimmer.
pub const ENU_ANCHOR_SNAP_M: f64 = 128.0;

/// Atomic rebase delta emitted when `FloatingOrigin` shifts, used to offset
/// `prev_camera_view_proj` and `GpuJointMotorPair::prev_d` with zero TAA ghosting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RebaseDelta {
    pub old_anchor: WorldPos64,
    pub new_anchor: WorldPos64,
    pub shift: [f64; 3],
}

const fn default_enu_rebase_threshold_m() -> f64 {
    DEFAULT_ENU_REBASE_THRESHOLD_M
}

/// Camera-relative floating origin eliminating `f32` GPU jitter across 10^11+ m scales
/// and multi-kilometre open-world ENU drives.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FloatingOrigin {
    pub camera_world: WorldPos64,
    pub regime: ScaleRegime,
    /// Horizontal ENU world anchor `[east_m, z_m]` subtracted in `f64` before narrowing to `f32`.
    #[serde(default)]
    pub anchor_enu: [f64; 2],
    /// Horizontal distance threshold in metres from `anchor_enu` before rebasing triggers.
    #[serde(default = "default_enu_rebase_threshold_m")]
    pub rebase_threshold_m: f64,
}

impl FloatingOrigin {
    pub const fn new(camera_world: WorldPos64, regime: ScaleRegime) -> Self {
        Self {
            camera_world,
            regime,
            anchor_enu: [0.0, 0.0],
            rebase_threshold_m: DEFAULT_ENU_REBASE_THRESHOLD_M,
        }
    }

    /// Construct a `LocalEnu` floating origin anchored at `anchor_enu` (`[x_m, z_m]`)
    /// with an explicit horizontal rebasing threshold in metres.
    pub const fn for_enu(anchor_enu: [f64; 2], rebase_threshold_m: f64) -> Self {
        Self {
            camera_world: WorldPos64::new(anchor_enu[0], 0.0, anchor_enu[1]),
            regime: ScaleRegime::LocalEnu,
            anchor_enu,
            rebase_threshold_m,
        }
    }

    pub fn for_altitude(camera_world: WorldPos64, altitude_m: f64) -> Self {
        Self {
            camera_world,
            regime: select_regime_for_altitude_m(altitude_m),
            anchor_enu: [0.0, 0.0],
            rebase_threshold_m: DEFAULT_ENU_REBASE_THRESHOLD_M,
        }
    }

    pub fn update_altitude(&mut self, camera_world: WorldPos64, altitude_m: f64) -> ScaleRegime {
        self.camera_world = camera_world;
        self.regime = select_regime_with_hysteresis(self.regime, altitude_m);
        self.regime
    }

    /// Check whether `pos_enu` (`[x_m, z_m]`) has moved at least `rebase_threshold_m`
    /// from `self.anchor_enu`. When rebasing triggers, updates `self.anchor_enu` to
    /// `pos_enu` and returns `Some([delta_x, delta_z])` (the anchor shift in metres)
    /// so callers can offset existing local transforms by `[-delta_x, -delta_z]`.
    pub fn maybe_rebase(&mut self, pos_enu: [f64; 2]) -> Option<[f64; 2]> {
        if !pos_enu[0].is_finite() || !pos_enu[1].is_finite() {
            return None;
        }
        let threshold = if self.rebase_threshold_m.is_finite() && self.rebase_threshold_m > 0.0 {
            self.rebase_threshold_m
        } else {
            DEFAULT_ENU_REBASE_THRESHOLD_M
        };
        let dx = pos_enu[0] - self.anchor_enu[0];
        let dz = pos_enu[1] - self.anchor_enu[1];
        if dx.hypot(dz) >= threshold {
            self.anchor_enu = pos_enu;
            Some([dx, dz])
        } else {
            None
        }
    }

    /// Snap an ENU horizontal position to the nearest `ENU_ANCHOR_SNAP_M` (`128 m`) grid multiple
    /// so shadow cascades and terrain texels never sub-pixel shimmer across rebases.
    pub fn snap_enu_grid(pos_enu: [f64; 2]) -> [f64; 2] {
        [
            (pos_enu[0] / ENU_ANCHOR_SNAP_M).round() * ENU_ANCHOR_SNAP_M,
            (pos_enu[1] / ENU_ANCHOR_SNAP_M).round() * ENU_ANCHOR_SNAP_M,
        ]
    }

    /// Quantized ENU rebase returning a canonical [`RebaseDelta`] for TAA & GPU skinning history shifts.
    pub fn recenter_quantized_if_needed(&mut self, pos_enu: [f64; 2]) -> Option<RebaseDelta> {
        if !pos_enu[0].is_finite() || !pos_enu[1].is_finite() {
            return None;
        }
        let threshold = if self.rebase_threshold_m.is_finite() && self.rebase_threshold_m > 0.0 {
            self.rebase_threshold_m
        } else {
            DEFAULT_ENU_REBASE_THRESHOLD_M
        };
        let dx = pos_enu[0] - self.anchor_enu[0];
        let dz = pos_enu[1] - self.anchor_enu[1];
        if dx.hypot(dz) < threshold {
            return None;
        }
        let old = WorldPos64::new(self.anchor_enu[0], 0.0, self.anchor_enu[1]);
        let snapped = Self::snap_enu_grid(pos_enu);
        self.anchor_enu = snapped;
        let new = WorldPos64::new(snapped[0], 0.0, snapped[1]);
        Some(RebaseDelta {
            old_anchor: old,
            new_anchor: new,
            shift: [new.x - old.x, 0.0, new.z - old.z],
        })
    }

    /// Convert a double-precision ENU horizontal position `[x_m, z_m]` and elevation `y`
    /// into floating-origin-relative `f32` render coordinates `[local_x, local_y, local_z]`.
    /// Subtraction happens in `f64` before narrowing to `f32`.
    pub fn world_to_local_f32(&self, pos_enu: [f64; 2], y: f64) -> [f32; 3] {
        [
            (pos_enu[0] - self.anchor_enu[0]) as f32,
            y as f32,
            (pos_enu[1] - self.anchor_enu[1]) as f32,
        ]
    }

    /// Convert floating-origin-relative `f32` coordinates `[local_x, local_y, local_z]`
    /// back into double-precision world coordinates `[world_x, world_y, world_z]`.
    pub fn local_to_world_f64(&self, local: [f32; 3]) -> [f64; 3] {
        [
            self.anchor_enu[0] + local[0] as f64,
            local[1] as f64,
            self.anchor_enu[1] + local[2] as f64,
        ]
    }
}

/// Rebase a double-precision world coordinate into camera-relative `f32` render coordinates.
/// Subtraction occurs in `f64` before narrowing to `f32`, eliminating precision jitter at orbital scales.
pub fn rebase_to_camera_f32(object_world: WorldPos64, origin: &FloatingOrigin) -> [f32; 3] {
    [
        (object_world.x - origin.camera_world.x) as f32,
        (object_world.y - origin.camera_world.y) as f32,
        (object_world.z - origin.camera_world.z) as f32,
    ]
}

/// Stateless canonical regime selector for a given camera altitude above the local reference surface.
pub fn select_regime_for_altitude_m(altitude_m: f64) -> ScaleRegime {
    let alt = altitude_m.max(0.0);
    if alt < LOCAL_TO_PLANETARY_M {
        ScaleRegime::LocalEnu
    } else if alt < PLANETARY_TO_HELIOCENTRIC_M {
        ScaleRegime::PlanetaryWgs84
    } else if alt < HELIOCENTRIC_TO_GALACTIC_M {
        ScaleRegime::HeliocentricIcrf
    } else {
        ScaleRegime::GalacticCosmos
    }
}

/// Hysteresis-guarded regime selector (+/-15% band) so continuous zoom never chatters at regime seams.
pub fn select_regime_with_hysteresis(current: ScaleRegime, altitude_m: f64) -> ScaleRegime {
    let alt = altitude_m.max(0.0);
    let up = 1.0 + HYSTERESIS_BAND_FRACTION;
    let down = 1.0 - HYSTERESIS_BAND_FRACTION;
    match current {
        ScaleRegime::LocalEnu => {
            if alt >= HELIOCENTRIC_TO_GALACTIC_M * up {
                ScaleRegime::GalacticCosmos
            } else if alt >= PLANETARY_TO_HELIOCENTRIC_M * up {
                ScaleRegime::HeliocentricIcrf
            } else if alt >= LOCAL_TO_PLANETARY_M * up {
                ScaleRegime::PlanetaryWgs84
            } else {
                ScaleRegime::LocalEnu
            }
        }
        ScaleRegime::PlanetaryWgs84 => {
            if alt < LOCAL_TO_PLANETARY_M * down {
                ScaleRegime::LocalEnu
            } else if alt >= HELIOCENTRIC_TO_GALACTIC_M * up {
                ScaleRegime::GalacticCosmos
            } else if alt >= PLANETARY_TO_HELIOCENTRIC_M * up {
                ScaleRegime::HeliocentricIcrf
            } else {
                ScaleRegime::PlanetaryWgs84
            }
        }
        ScaleRegime::HeliocentricIcrf => {
            if alt < LOCAL_TO_PLANETARY_M * down {
                ScaleRegime::LocalEnu
            } else if alt < PLANETARY_TO_HELIOCENTRIC_M * down {
                ScaleRegime::PlanetaryWgs84
            } else if alt >= HELIOCENTRIC_TO_GALACTIC_M * up {
                ScaleRegime::GalacticCosmos
            } else {
                ScaleRegime::HeliocentricIcrf
            }
        }
        ScaleRegime::GalacticCosmos => {
            if alt < LOCAL_TO_PLANETARY_M * down {
                ScaleRegime::LocalEnu
            } else if alt < PLANETARY_TO_HELIOCENTRIC_M * down {
                ScaleRegime::PlanetaryWgs84
            } else if alt < HELIOCENTRIC_TO_GALACTIC_M * down {
                ScaleRegime::HeliocentricIcrf
            } else {
                ScaleRegime::GalacticCosmos
            }
        }
    }
}

/// Convert WGS84 geodetic coordinates (degrees latitude, degrees longitude, ellipsoidal height in metres)
/// into Earth-Centred Earth-Fixed (ECEF) Cartesian metres.
pub fn geodetic_to_ecef_m(lat_deg: f64, lon_deg: f64, alt_m: f64) -> WorldPos64 {
    let lat = lat_deg.to_radians();
    let lon = lon_deg.to_radians();
    let sin_lat = lat.sin();
    let cos_lat = lat.cos();
    let sin_lon = lon.sin();
    let cos_lon = lon.cos();
    let n = WGS84_A_M / (1.0 - WGS84_E2 * sin_lat * sin_lat).sqrt();
    WorldPos64 {
        x: (n + alt_m) * cos_lat * cos_lon,
        y: (n + alt_m) * cos_lat * sin_lon,
        z: (n * (1.0 - WGS84_E2) + alt_m) * sin_lat,
    }
}

/// Convert local East-North-Up (`[east_m, north_m, up_m]`) offset anchored at a WGS84 geodetic origin
/// into Earth-Centred Earth-Fixed (ECEF) Cartesian metres.
pub fn enu_to_ecef(
    local_enu: [f64; 3],
    origin_lat_deg: f64,
    origin_lon_deg: f64,
    origin_alt_m: f64,
) -> WorldPos64 {
    let origin = geodetic_to_ecef_m(origin_lat_deg, origin_lon_deg, origin_alt_m);
    let lat = origin_lat_deg.to_radians();
    let lon = origin_lon_deg.to_radians();
    let sin_lat = lat.sin();
    let cos_lat = lat.cos();
    let sin_lon = lon.sin();
    let cos_lon = lon.cos();
    let [e, n, u] = local_enu;
    let dx = -sin_lon * e - sin_lat * cos_lon * n + cos_lat * cos_lon * u;
    let dy = cos_lon * e - sin_lat * sin_lon * n + cos_lat * sin_lon * u;
    let dz = cos_lat * n + sin_lat * u;
    WorldPos64 {
        x: origin.x + dx,
        y: origin.y + dy,
        z: origin.z + dz,
    }
}

/// Inverse transform: convert an ECEF position in metres into local East-North-Up metres
/// relative to a WGS84 geodetic origin.
pub fn ecef_to_enu(
    ecef: WorldPos64,
    origin_lat_deg: f64,
    origin_lon_deg: f64,
    origin_alt_m: f64,
) -> [f64; 3] {
    let origin = geodetic_to_ecef_m(origin_lat_deg, origin_lon_deg, origin_alt_m);
    let delta = ecef.sub(origin);
    let lat = origin_lat_deg.to_radians();
    let lon = origin_lon_deg.to_radians();
    let sin_lat = lat.sin();
    let cos_lat = lat.cos();
    let sin_lon = lon.sin();
    let cos_lon = lon.cos();
    let e = -sin_lon * delta.x + cos_lon * delta.y;
    let n = -sin_lat * cos_lon * delta.x - sin_lat * sin_lon * delta.y + cos_lat * delta.z;
    let u = cos_lat * cos_lon * delta.x + cos_lat * sin_lon * delta.y + sin_lat * delta.z;
    [e, n, u]
}
