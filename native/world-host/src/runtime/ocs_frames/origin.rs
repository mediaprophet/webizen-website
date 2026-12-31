// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Scale regimes, OCS v2.2.0 geodesy (`qualia-geospatial` + `qualia-core-db`),
//! single authoritative Cotter datum (`GDA2020 EPSG:7844` / `WGS84` / `AHD EPSG:5711`),
//! and quantized `f64 -> f32` floating-origin rebasing backed by [`OcsGalacticPose64`].

#[cfg(feature = "qualia-runtime")]
pub use qualia_core_db::domains::geospatial::geodetic as core_geodetic;
pub use qualia_geospatial::ocs_geodesy::{
    rebase_floating_origin_xyz, split_f64_to_cell_residual, OcsCosmicRegime, OcsXyzRebaseDelta,
    OcsXyzRebaseTargets, AU_M, DEFAULT_POSE_CELL_SIZE_M, KILOPARSEC_M, LIGHT_YEAR_M,
    OCS_CISLUNAR_TO_HELIOCENTRIC_ALT_M, OCS_HELIOCENTRIC_TO_GALACTIC_ALT_M,
    OCS_HELIOCENTRIC_TO_INTERSTELLAR_ALT_M, OCS_INTERSTELLAR_TO_GALACTIC_ALT_M,
    OCS_LOCAL_TO_PLANETARY_ALT_M, OCS_PLANETARY_TO_HELIOCENTRIC_ALT_M, PARSEC_M,
};
use qualia_geospatial::ocs_geodesy::{
    ecef_to_enu as qg_ecef_to_enu, enu_to_ecef as qg_enu_to_ecef,
    geodetic_to_ecef as qg_geodetic_to_ecef,
};
pub use qualia_geospatial::{
    ausgeoid2020_undulation_m, ecef_to_heliocentric_icrf_m, galactic_to_heliocentric_icrf_m,
    geodesic_direct, geodesic_intermediate, geodesic_inverse, heliocentric_icrf_to_ecef_m,
    heliocentric_icrf_to_galactic_m, icrf_to_galactic_matrix, EcefCoord, OcsDatumAnchor,
    OcsFloatingOrigin64, OcsGalacticPose64, OcsRebaseDelta64, OcsScaleRegime,
    Wgs84EllipsoidalCoord, DEFAULT_OCS_REBASE_THRESHOLD_M, DEFAULT_OCS_SNAP_GRID_M, SRID_GDA2020,
    SRID_WGS84, VERTICAL_DATUM_AHD,
};
use serde::{Deserialize, Serialize};

/// Authoritative Cotter Reserve / Cotter-Murrumbidgee Confluence datum (`data/ewm/cartridges/cotter-datum.q42.yaml`).
pub const COTTER_DATUM_ID: &str = "urn:qualia:datum:cotter-reserve:v1";
pub const COTTER_DATUM_SRID_EPSG: u32 = SRID_GDA2020;
pub const COTTER_DATUM_WGS84_EPSG: u32 = SRID_WGS84;
pub const COTTER_DATUM_VERTICAL_EPSG: u16 = VERTICAL_DATUM_AHD;
pub const COTTER_DATUM_LAT_DEG: f64 = -35.325045;
pub const COTTER_DATUM_LON_DEG: f64 = 148.951647;
/// AHD orthometric height (m) bilinearly sampled from `data/ewm/datasets/cotter-gis/terrarium_z14/14_14970_9912.png`.
pub const COTTER_DATUM_ELEV_AHD_M: f64 = 480.12;

/// WGS84 semi-major axis in metres.
pub const WGS84_A_M: f64 = 6_378_137.0;
/// WGS84 flattening factor (`1 / 298.257223563`).
pub const WGS84_F: f64 = 1.0 / 298.257_223_563;
/// WGS84 first eccentricity squared: `e^2 = f * (2 - f)`.
pub const WGS84_E2: f64 = WGS84_F * (2.0 - WGS84_F);

/// Canonical scale-regime boundary altitudes (metres) with +/-15% hysteresis bands.
pub const LOCAL_TO_PLANETARY_M: f64 = OCS_LOCAL_TO_PLANETARY_ALT_M;
pub const PLANETARY_TO_HELIOCENTRIC_M: f64 = OCS_PLANETARY_TO_HELIOCENTRIC_ALT_M;
/// Earth-Moon Cis-Lunar outer Hill sphere boundary (`1.5 Gm`).
pub const CISLUNAR_TO_HELIOCENTRIC_M: f64 = OCS_CISLUNAR_TO_HELIOCENTRIC_ALT_M;
/// Boundary from Heliocentric ICRF to Interstellar / Galactic space (`1.0e16 m ~ 1.057 ly`).
pub const HELIOCENTRIC_TO_GALACTIC_M: f64 = OCS_HELIOCENTRIC_TO_GALACTIC_ALT_M;
/// Boundary from Interstellar neighbourhood to Milky Way disc (`1 kpc`).
pub const INTERSTELLAR_TO_GALACTIC_M: f64 = OCS_INTERSTELLAR_TO_GALACTIC_ALT_M;
pub const HYSTERESIS_BAND_FRACTION: f64 = 0.15;

/// Default ENU rebasing threshold (metres), matching `qualia_geospatial::DEFAULT_OCS_REBASE_THRESHOLD_M`.
pub const DEFAULT_ENU_REBASE_THRESHOLD_M: f64 = DEFAULT_OCS_REBASE_THRESHOLD_M;
/// Quantized anchor snap grid (metres, `128 m`), preventing shadow-cascade and terrain-texel shimmer.
pub const ENU_ANCHOR_SNAP_M: f64 = DEFAULT_OCS_SNAP_GRID_M;

/// Authoritative `GDA2020 (EPSG:7844) / AHD (EPSG:5711)` anchor for Cotter Reserve with live `AusGeoid2020` undulation.
pub fn cotter_datum_anchor() -> OcsDatumAnchor {
    OcsDatumAnchor::from_gda2020_ahd(
        COTTER_DATUM_LAT_DEG,
        COTTER_DATUM_LON_DEG,
        COTTER_DATUM_ELEV_AHD_M,
    )
}

/// Unified native/WASM 4-tier scale regimes spanning a 1 cm leaf to the galactic cosmos.
/// Retained for backward compatibility; use [`OcsCosmicRegime`] for full 6-regime state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ScaleRegime {
    LocalEnu,
    PlanetaryWgs84,
    HeliocentricIcrf,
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

    pub const fn to_ocs_regime(self) -> OcsScaleRegime {
        match self {
            ScaleRegime::LocalEnu => OcsScaleRegime::LocalEnu,
            ScaleRegime::PlanetaryWgs84 => OcsScaleRegime::PlanetaryWgs84,
            ScaleRegime::HeliocentricIcrf => OcsScaleRegime::HeliocentricIcrf,
            ScaleRegime::GalacticCosmos => OcsScaleRegime::GalacticCosmos,
        }
    }

    pub const fn from_ocs_regime(r: OcsScaleRegime) -> Self {
        match r {
            OcsScaleRegime::LocalEnu => ScaleRegime::LocalEnu,
            OcsScaleRegime::PlanetaryWgs84 => ScaleRegime::PlanetaryWgs84,
            OcsScaleRegime::HeliocentricIcrf => ScaleRegime::HeliocentricIcrf,
            OcsScaleRegime::GalacticCosmos => ScaleRegime::GalacticCosmos,
        }
    }

    pub const fn to_cosmic_regime(self) -> OcsCosmicRegime {
        OcsCosmicRegime::from_legacy_regime(self.to_ocs_regime())
    }

    pub const fn from_cosmic_regime(r: OcsCosmicRegime) -> Self {
        Self::from_ocs_regime(r.to_legacy_regime())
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
        Self { x: 0.0, y: 0.0, z: 0.0 }
    }

    pub fn add(self, rhs: Self) -> Self {
        Self { x: self.x + rhs.x, y: self.y + rhs.y, z: self.z + rhs.z }
    }

    pub fn sub(self, rhs: Self) -> Self {
        Self { x: self.x - rhs.x, y: self.y - rhs.y, z: self.z - rhs.z }
    }

    pub fn scale(self, s: f64) -> Self {
        Self { x: self.x * s, y: self.y * s, z: self.z * s }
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

/// Atomic rebase delta emitted when `FloatingOrigin` shifts, shifting camera, tiles, actors, and instance matrices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RebaseDelta {
    pub old_anchor: WorldPos64,
    pub new_anchor: WorldPos64,
    pub shift: [f64; 3],
}

impl RebaseDelta {
    #[inline]
    pub const fn to_ocs_delta(self) -> OcsRebaseDelta64 {
        OcsRebaseDelta64 {
            old_anchor_m: self.old_anchor.to_array(),
            new_anchor_m: self.new_anchor.to_array(),
            shift_m: self.shift,
        }
    }
}

const fn default_enu_rebase_threshold_m() -> f64 {
    DEFAULT_ENU_REBASE_THRESHOLD_M
}

const fn default_cosmic_regime() -> OcsCosmicRegime {
    OcsCosmicRegime::LocalEnu
}

/// Authoritative floating origin backed by split-precision [`OcsGalacticPose64`]
/// across all 6 regimes (`LocalEnu` .. `GalacticMilkyWay`) with full X/Y/Z rebasing.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FloatingOrigin {
    pub camera_world: WorldPos64,
    pub regime: ScaleRegime,
    #[serde(default)]
    pub anchor_enu: [f64; 2],
    #[serde(default)]
    pub anchor_y_m: f64,
    #[serde(default = "default_enu_rebase_threshold_m")]
    pub rebase_threshold_m: f64,
    #[serde(default)]
    pub rebase_count: u64,
    #[serde(default)]
    pub anchor_ecef_m: [f64; 3],
    /// Quantized full-XYZ anchor pose (`i64` coarse cell + sub-mm `f64` residual).
    #[serde(default)]
    pub anchor_pose: OcsGalacticPose64,
    /// Single authoritative observer/craft pose eliminating `core.pos` vs `space_pos_m` desync.
    #[serde(default)]
    pub pose: OcsGalacticPose64,
    /// Full 6-regime continuum state corresponding to `pose`.
    #[serde(default = "default_cosmic_regime")]
    pub cosmic_regime: OcsCosmicRegime,
}

impl FloatingOrigin {
    pub fn new(camera_world: WorldPos64, regime: ScaleRegime) -> Self {
        let anchor_ecef_m = cotter_datum_anchor().anchor_ecef_m();
        let pose = OcsGalacticPose64::from_local_enu_m(camera_world.to_array(), 0.0);
        Self {
            camera_world,
            regime,
            anchor_enu: [0.0, 0.0],
            anchor_y_m: 0.0,
            rebase_threshold_m: DEFAULT_ENU_REBASE_THRESHOLD_M,
            rebase_count: 0,
            anchor_ecef_m: [anchor_ecef_m.x, anchor_ecef_m.y, anchor_ecef_m.z],
            anchor_pose: OcsGalacticPose64::zero(),
            pose,
            cosmic_regime: regime.to_cosmic_regime(),
        }
    }

    pub const fn for_enu(anchor_enu: [f64; 2], rebase_threshold_m: f64) -> Self {
        Self {
            camera_world: WorldPos64::new(anchor_enu[0], 0.0, anchor_enu[1]),
            regime: ScaleRegime::LocalEnu,
            anchor_enu,
            anchor_y_m: 0.0,
            rebase_threshold_m,
            rebase_count: 0,
            anchor_ecef_m: [0.0, 0.0, 0.0],
            anchor_pose: OcsGalacticPose64::zero(),
            pose: OcsGalacticPose64::zero(),
            cosmic_regime: OcsCosmicRegime::LocalEnu,
        }
    }

    pub fn for_altitude(camera_world: WorldPos64, altitude_m: f64) -> Self {
        let mut fo = Self::new(camera_world, select_regime_for_altitude_m(altitude_m));
        fo.cosmic_regime = OcsCosmicRegime::from_distance_m(altitude_m);
        fo
    }

    pub fn update_altitude(&mut self, camera_world: WorldPos64, altitude_m: f64) -> ScaleRegime {
        self.camera_world = camera_world;
        self.pose = OcsGalacticPose64::from_local_enu_m(camera_world.to_array(), self.pose.unix_time_s);
        self.cosmic_regime = self.cosmic_regime.update_with_hysteresis(altitude_m, HYSTERESIS_BAND_FRACTION);
        self.regime = select_regime_with_hysteresis(self.regime, altitude_m);
        self.regime
    }

    pub fn to_ocs_origin(&self) -> OcsFloatingOrigin64 {
        let threshold = if self.rebase_threshold_m.is_finite() && self.rebase_threshold_m > 0.0 {
            self.rebase_threshold_m
        } else {
            DEFAULT_ENU_REBASE_THRESHOLD_M
        };
        OcsFloatingOrigin64 {
            anchor_m: [self.anchor_enu[0], self.anchor_y_m, self.anchor_enu[1]],
            snap_grid_m: ENU_ANCHOR_SNAP_M,
            rebase_threshold_m: threshold,
            rebase_count: self.rebase_count,
        }
    }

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
            self.rebase_count = self.rebase_count.saturating_add(1);
            let ecef = cotter_datum_anchor().enu_to_ecef_m([pos_enu[0], pos_enu[1], self.anchor_y_m]);
            self.anchor_ecef_m = [ecef.x, ecef.y, ecef.z];
            self.anchor_pose = OcsGalacticPose64::from_local_enu_m(
                [pos_enu[0], self.anchor_y_m, pos_enu[1]],
                self.anchor_pose.unix_time_s,
            );
            Some([dx, dz])
        } else {
            None
        }
    }

    pub fn snap_enu_grid(pos_enu: [f64; 2]) -> [f64; 2] {
        [
            (pos_enu[0] / ENU_ANCHOR_SNAP_M).round() * ENU_ANCHOR_SNAP_M,
            (pos_enu[1] / ENU_ANCHOR_SNAP_M).round() * ENU_ANCHOR_SNAP_M,
        ]
    }

    /// Quantized ENU rebase via `qualia_geospatial::OcsFloatingOrigin64`, shifting
    /// `anchor_enu`, `anchor_y_m`, `anchor_pose`, and `anchor_ecef_m` atomically.
    pub fn recenter_quantized_if_needed(&mut self, pos_enu: [f64; 2]) -> Option<RebaseDelta> {
        if !pos_enu[0].is_finite() || !pos_enu[1].is_finite() {
            return None;
        }
        let mut ocs = self.to_ocs_origin();
        let ocs_delta = ocs.recenter_quantized_if_needed([pos_enu[0], self.anchor_y_m, pos_enu[1]])?;
        self.anchor_enu = [ocs.anchor_m[0], ocs.anchor_m[2]];
        self.anchor_y_m = ocs.anchor_m[1];
        self.rebase_count = ocs.rebase_count;
        self.anchor_pose = OcsGalacticPose64::from_local_enu_m(ocs.anchor_m, self.anchor_pose.unix_time_s);
        let ecef = cotter_datum_anchor().enu_to_ecef_m([self.anchor_enu[0], self.anchor_enu[1], self.anchor_y_m]);
        self.anchor_ecef_m = [ecef.x, ecef.y, ecef.z];
        Some(RebaseDelta {
            old_anchor: WorldPos64::new(ocs_delta.old_anchor_m[0], ocs_delta.old_anchor_m[1], ocs_delta.old_anchor_m[2]),
            new_anchor: WorldPos64::new(ocs_delta.new_anchor_m[0], ocs_delta.new_anchor_m[1], ocs_delta.new_anchor_m[2]),
            shift: ocs_delta.shift_m,
        })
    }

    pub fn world_to_local_f32(&self, pos_enu: [f64; 2], y: f64) -> [f32; 3] {
        self.to_ocs_origin().to_render_f32([pos_enu[0], y, pos_enu[1]])
    }

    pub fn local_to_world_f64(&self, local: [f32; 3]) -> [f64; 3] {
        self.to_ocs_origin().from_render_f32(local)
    }
}

pub fn rebase_to_camera_f32(object_world: WorldPos64, origin: &FloatingOrigin) -> [f32; 3] {
    [
        (object_world.x - origin.camera_world.x) as f32,
        (object_world.y - origin.camera_world.y) as f32,
        (object_world.z - origin.camera_world.z) as f32,
    ]
}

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

pub fn select_regime_with_hysteresis(current: ScaleRegime, altitude_m: f64) -> ScaleRegime {
    let alt = if altitude_m.is_finite() { altitude_m.max(0.0) } else { 0.0 };
    let up = 1.0 + HYSTERESIS_BAND_FRACTION;
    let down = 1.0 - HYSTERESIS_BAND_FRACTION;
    let bounds = [LOCAL_TO_PLANETARY_M, PLANETARY_TO_HELIOCENTRIC_M, HELIOCENTRIC_TO_GALACTIC_M];
    let variants = [
        ScaleRegime::LocalEnu,
        ScaleRegime::PlanetaryWgs84,
        ScaleRegime::HeliocentricIcrf,
        ScaleRegime::GalacticCosmos,
    ];
    let idx = match current {
        ScaleRegime::LocalEnu => 0,
        ScaleRegime::PlanetaryWgs84 => 1,
        ScaleRegime::HeliocentricIcrf => 2,
        ScaleRegime::GalacticCosmos => 3,
    };
    let mut next = idx;
    for (b_idx, &thresh) in bounds.iter().enumerate() {
        if b_idx >= idx && alt >= thresh * up {
            next = b_idx + 1;
        }
    }
    if next == idx {
        for (b_idx, &thresh) in bounds.iter().enumerate() {
            if b_idx < idx && alt < thresh * down {
                next = b_idx;
                break;
            }
        }
    }
    variants[next]
}

/// Convert WGS84 geodetic coordinates to ECEF metres via `qualia_geospatial::geodetic_to_ecef`.
pub fn geodetic_to_ecef_m(lat_deg: f64, lon_deg: f64, alt_m: f64) -> WorldPos64 {
    let e = qg_geodetic_to_ecef(Wgs84EllipsoidalCoord::new(lat_deg, lon_deg, alt_m));
    WorldPos64::new(e.x, e.y, e.z)
}

/// Convert local ENU `[east_m, north_m, up_m]` offset anchored at `(lat, lon, alt)` to ECEF metres.
pub fn enu_to_ecef(
    local_enu: [f64; 3],
    origin_lat_deg: f64,
    origin_lon_deg: f64,
    origin_alt_m: f64,
) -> WorldPos64 {
    let e = qg_enu_to_ecef(
        local_enu,
        Wgs84EllipsoidalCoord::new(origin_lat_deg, origin_lon_deg, origin_alt_m),
    );
    WorldPos64::new(e.x, e.y, e.z)
}

/// Convert ECEF metres into local ENU `[east_m, north_m, up_m]` relative to `(lat, lon, alt)`.
pub fn ecef_to_enu(
    ecef: WorldPos64,
    origin_lat_deg: f64,
    origin_lon_deg: f64,
    origin_alt_m: f64,
) -> [f64; 3] {
    qg_ecef_to_enu(
        EcefCoord::new(ecef.x, ecef.y, ecef.z),
        Wgs84EllipsoidalCoord::new(origin_lat_deg, origin_lon_deg, origin_alt_m),
    )
}
