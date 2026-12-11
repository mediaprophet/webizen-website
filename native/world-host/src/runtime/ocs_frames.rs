//! Hierarchical World-to-Cosmos OCS Frame Tree & Camera-Relative Floating Origin,
//! plus OCS co-located infosphere (Noosphere) on Physical Earth. Public place IRIs only.
//! Does not invent RealmClass cyber.

#![allow(dead_code)]

use super::catalog::{ColocatedLayer, Place};
use serde::{Deserialize, Serialize};
use vibe::cosmic::atmosphere::{AtmosphericLayer, AtmosphericProfile};
use vibe::cosmic::cb_usri::HierarchyLevel;
use vibe::cosmic::colocated::{CoLocatedLayer, CoLocatedStack};
use vibe::cosmic::grounding::GroundingStatus;
use vibe::cosmic::nested::compute_healpix_index;
use vibe::cosmic::transforms::Geodetic;
use vibe::cosmic::usri::RealmClass;
use wasm_bindgen::JsValue;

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

/// Single node in the hierarchical World-to-Cosmos OCS Frame Tree.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OcsFrameNode {
    pub id: String,
    pub label: String,
    pub usri: String,
    pub regime: ScaleRegime,
    pub parent_id: Option<String>,
    pub origin_world: WorldPos64,
    pub velocity_m_s: Option<[f64; 3]>,
    pub geodetic_deg: Option<[f64; 3]>,
    pub radius_m: f64,
    pub min_altitude_m: f64,
    pub max_altitude_m: f64,
}

/// Hierarchical World-to-Cosmos OCS Frame Tree bridging LocalEnu -> PlanetaryWgs84 -> HeliocentricIcrf -> GalacticCosmos.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct OcsFrameTree {
    pub epoch_tdb: String,
    pub nodes: Vec<OcsFrameNode>,
}

impl OcsFrameTree {
    pub fn new(epoch_tdb: impl Into<String>) -> Self {
        Self {
            epoch_tdb: epoch_tdb.into(),
            nodes: Vec::new(),
        }
    }

    pub fn add_node(&mut self, node: OcsFrameNode) {
        self.nodes.push(node);
    }

    pub fn get(&self, id: &str) -> Option<&OcsFrameNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn children(&self, parent_id: &str) -> Vec<&OcsFrameNode> {
        self.nodes
            .iter()
            .filter(|n| n.parent_id.as_deref() == Some(parent_id))
            .collect()
    }

    pub fn nodes_in_regime(&self, regime: ScaleRegime) -> Vec<&OcsFrameNode> {
        self.nodes.iter().filter(|n| n.regime == regime).collect()
    }

    /// Walk upward from `id` to the root frame (cycle-safe, bounded by node count).
    pub fn ancestors(&self, id: &str) -> Vec<&OcsFrameNode> {
        let mut chain = Vec::new();
        let mut cursor = self.get(id);
        let mut steps = 0;
        while let Some(node) = cursor {
            chain.push(node);
            steps += 1;
            if steps > self.nodes.len() {
                break;
            }
            cursor = node.parent_id.as_deref().and_then(|pid| self.get(pid));
        }
        chain
    }

    /// Canonical Webizen World-to-Cosmos frame tree anchored on JPL Horizons DE441 (2026-11-16 TDB)
    /// and the four SE Australian bioregions + Canberra public reference catchment.
    pub fn default_webizen_cosmos() -> Self {
        let mut tree = Self::new("2026-11-16T00:00:00Z");

        // GalacticCosmos root
        tree.add_node(OcsFrameNode {
            id: "did:q42:cosmos:milky-way".into(),
            label: "Milky Way Galactic Cosmos".into(),
            usri: "urn:omni:v1:physical:observable:standard:cosmos:galactic".into(),
            regime: ScaleRegime::GalacticCosmos,
            parent_id: None,
            origin_world: WorldPos64::zero(),
            velocity_m_s: None,
            geodetic_deg: None,
            radius_m: 5.0e20,
            min_altitude_m: HELIOCENTRIC_TO_GALACTIC_M,
            max_altitude_m: f64::INFINITY,
        });

        // HeliocentricIcrf (JPL Horizons DE441, JD 2461360.5 = 2026-Nov-16 00:00:00 TDB)
        tree.add_node(OcsFrameNode {
            id: "did:q42:cosmos:sun".into(),
            label: "Sun (Sol)".into(),
            usri: "urn:omni:v1:physical:observable:standard:sun:icrf".into(),
            regime: ScaleRegime::HeliocentricIcrf,
            parent_id: Some("did:q42:cosmos:milky-way".into()),
            origin_world: WorldPos64::zero(),
            velocity_m_s: Some([0.0, 0.0, 0.0]),
            geodetic_deg: None,
            radius_m: 695_700_000.0,
            min_altitude_m: PLANETARY_TO_HELIOCENTRIC_M,
            max_altitude_m: HELIOCENTRIC_TO_GALACTIC_M,
        });

        let earth_icrf = WorldPos64::new(
            88_500_030_005.589_98,
            108_798_923_991.076_6,
            47_161_666_865.260_02,
        );
        tree.add_node(OcsFrameNode {
            id: "did:q42:cosmos:earth".into(),
            label: "Earth (WGS84 / JPL 399)".into(),
            usri: "urn:omni:v1:physical:observable:standard:earth:wgs84".into(),
            regime: ScaleRegime::HeliocentricIcrf,
            parent_id: Some("did:q42:cosmos:sun".into()),
            origin_world: earth_icrf,
            velocity_m_s: Some([-24_365.727_941_551_98, 16_238.386_443_689_1, 7_038.046_127_295_474]),
            geodetic_deg: None,
            radius_m: 6_371_010.0,
            min_altitude_m: LOCAL_TO_PLANETARY_M,
            max_altitude_m: HELIOCENTRIC_TO_GALACTIC_M,
        });

        // Packed Horizons 301 @ 500@399, epoch 2026-11-16T00:00:00Z JD 2461360.5 (km→m ICRF).
        tree.add_node(OcsFrameNode {
            id: "did:q42:cosmos:moon".into(),
            label: "Moon (Luna / JPL 301)".into(),
            usri: "urn:omni:v1:physical:observable:standard:moon:icrf".into(),
            regime: ScaleRegime::HeliocentricIcrf,
            parent_id: Some("did:q42:cosmos:earth".into()),
            origin_world: WorldPos64::new(
                241_295_645.756_724_5,
                -291_327_786.475_145_2,
                -138_211_424.169_816_4,
            ),
            velocity_m_s: Some([
                757.265_235_993_818_1,
                519.840_959_176_641_1,
                314.570_439_212_635_4,
            ]),
            geodetic_deg: None,
            radius_m: 1_737_400.0,
            min_altitude_m: PLANETARY_TO_HELIOCENTRIC_M,
            max_altitude_m: HELIOCENTRIC_TO_GALACTIC_M,
        });

        tree.add_node(OcsFrameNode {
            id: "did:q42:cosmos:mars".into(),
            label: "Mars (JPL 499)".into(),
            usri: "urn:omni:v1:physical:observable:standard:mars:icrf".into(),
            regime: ScaleRegime::HeliocentricIcrf,
            parent_id: Some("did:q42:cosmos:sun".into()),
            origin_world: WorldPos64::new(
                -72_391_939_208.309_78,
                208_026_428_048.865_2,
                97_369_318_095.567_12,
            ),
            velocity_m_s: Some([
                -22_190.850_396_625_03,
                -4_969.050_404_339_35,
                -1_680.704_404_674_567,
            ]),
            geodetic_deg: None,
            radius_m: 3_389_920.0,
            min_altitude_m: PLANETARY_TO_HELIOCENTRIC_M,
            max_altitude_m: HELIOCENTRIC_TO_GALACTIC_M,
        });

        // Packed Horizons -143205 @ 500@10, epoch 2026-11-16T00:00:00Z JD 2461360.5 (km→m ICRF).
        tree.add_node(OcsFrameNode {
            id: "did:q42:cosmos:starman-roadster".into(),
            label: "Starman Roadster exhibit (heliocentric dummy-payload homage)".into(),
            usri: "urn:omni:v1:physical:observable:standard:sol:starman-roadster".into(),
            regime: ScaleRegime::HeliocentricIcrf,
            parent_id: Some("did:q42:cosmos:sun".into()),
            origin_world: WorldPos64::new(
                198_522_702_615.152_5,
                58_694_433_521.338_97,
                29_199_239_553.388_43,
            ),
            velocity_m_s: Some([
                -13_257.190_983_762_39,
                18_856.615_782_065_88,
                8_297.467_650_146_531,
            ]),
            geodetic_deg: None,
            radius_m: 4.0,
            min_altitude_m: PLANETARY_TO_HELIOCENTRIC_M,
            max_altitude_m: HELIOCENTRIC_TO_GALACTIC_M,
        });

        // PlanetaryWgs84 SE Australian bioregions from data/ewm/gis/bioregions-se-au.json
        let bioregions = [
            (
                "did:q42:bioregion:northern-rivers-coastal",
                "Northern Rivers & Far North Coast (NSW)",
                -28.59,
                153.41,
                575.0,
                55_000.0,
            ),
            (
                "did:q42:bioregion:sydney-basin-sandstone",
                "Sydney Basin Sandstone Plateaus & Coastal Gorges",
                -33.80,
                150.80,
                625.0,
                75_000.0,
            ),
            (
                "did:q42:bioregion:snowy-mountains-alpine",
                "Snowy Mountains, Australian Alps & Monaro Tablelands",
                -35.95,
                148.625,
                1339.0,
                95_000.0,
            ),
            (
                "did:q42:bioregion:victorian-central-highlands",
                "Victorian Central Highlands & Yarra-Goulburn Catchments",
                -37.575,
                145.825,
                845.0,
                65_000.0,
            ),
        ];
        for (id, label, lat, lon, alt, radius_m) in bioregions {
            tree.add_node(OcsFrameNode {
                id: id.into(),
                label: label.into(),
                usri: "urn:omni:v1:physical:observable:standard:earth:wgs84".into(),
                regime: ScaleRegime::PlanetaryWgs84,
                parent_id: Some("did:q42:cosmos:earth".into()),
                origin_world: geodetic_to_ecef_m(lat, lon, alt),
                velocity_m_s: None,
                geodetic_deg: Some([lat, lon, alt]),
                radius_m,
                min_altitude_m: LOCAL_TO_PLANETARY_M,
                max_altitude_m: PLANETARY_TO_HELIOCENTRIC_M,
            });
        }

        // LocalEnu anchor: Canberra public reference catchment (-35.29, 149.07, 541 m)
        tree.add_node(OcsFrameNode {
            id: "canberra-public-reference".into(),
            label: "Canberra Southern Tablelands Catchment (Local ENU)".into(),
            usri: "urn:omni:v1:physical:observable:standard:earth:wgs84".into(),
            regime: ScaleRegime::LocalEnu,
            parent_id: Some("did:q42:bioregion:snowy-mountains-alpine".into()),
            origin_world: geodetic_to_ecef_m(-35.29, 149.07, 541.0),
            velocity_m_s: None,
            geodetic_deg: Some([-35.29, 149.07, 541.0]),
            radius_m: 300.0,
            min_altitude_m: 1.0e-2,
            max_altitude_m: LOCAL_TO_PLANETARY_M,
        });

        tree
    }

    /// Merge `ocs:OcsFrameNode` subjects from an admitted Q42 [`QuinIndex`]
    /// (`cosmos-catalog.q42` etc.), updating existing nodes or inserting new bodies.
    pub fn merge_from_quin_index(&mut self, index: &super::knowledge::QuinIndex) -> usize {
        const OCS_NS: &str = "https://webizen.au/ontology/ocs#";
        const RDF_TYPE_IRI: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
        const RDFS_LABEL_IRI: &str = "http://www.w3.org/2000/01/rdf-schema#label";
        const OCS_FRAME_NODE_CLASS: &str = "https://webizen.au/ontology/ocs#OcsFrameNode";

        let mut subjects: Vec<String> = Vec::new();
        for ((s, p), objs) in &index.index {
            if strip_angle_brackets(p) == RDF_TYPE_IRI
                && objs
                    .iter()
                    .any(|o| strip_angle_brackets(o) == OCS_FRAME_NODE_CLASS)
            {
                let bare = strip_angle_brackets(s).to_string();
                if !bare.is_empty() && !subjects.iter().any(|existing| existing == &bare) {
                    subjects.push(bare);
                }
            }
        }
        subjects.sort();

        let mut merged = 0usize;
        for subj in subjects {
            let slug = quin_text(index, &subj, &format!("{OCS_NS}slug"));
            let label = quin_text(index, &subj, RDFS_LABEL_IRI);
            let usri = quin_text(index, &subj, &format!("{OCS_NS}usri"));
            let regime = quin_text(index, &subj, &format!("{OCS_NS}scaleRegime"))
                .as_deref()
                .and_then(parse_scale_regime);
            let parent_id = quin_iri(index, &subj, &format!("{OCS_NS}parentFrame"));
            let radius_m = quin_f64(index, &subj, &format!("{OCS_NS}radiusM"));
            let min_alt_m = quin_f64(index, &subj, &format!("{OCS_NS}minAltitudeM"));
            let max_alt_m = quin_f64(index, &subj, &format!("{OCS_NS}maxAltitudeM"));

            let icrf = match (
                quin_f64(index, &subj, &format!("{OCS_NS}icrfX_m")),
                quin_f64(index, &subj, &format!("{OCS_NS}icrfY_m")),
                quin_f64(index, &subj, &format!("{OCS_NS}icrfZ_m")),
            ) {
                (Some(x), Some(y), Some(z)) => Some(WorldPos64::new(x, y, z)),
                _ => None,
            };
            let ecef = match (
                quin_f64(index, &subj, &format!("{OCS_NS}ecefX_m")),
                quin_f64(index, &subj, &format!("{OCS_NS}ecefY_m")),
                quin_f64(index, &subj, &format!("{OCS_NS}ecefZ_m")),
            ) {
                (Some(x), Some(y), Some(z)) => Some(WorldPos64::new(x, y, z)),
                _ => None,
            };
            let velocity = match (
                quin_f64(index, &subj, &format!("{OCS_NS}icrfVx_m_s")),
                quin_f64(index, &subj, &format!("{OCS_NS}icrfVy_m_s")),
                quin_f64(index, &subj, &format!("{OCS_NS}icrfVz_m_s")),
            ) {
                (Some(vx), Some(vy), Some(vz)) => Some([vx, vy, vz]),
                _ => None,
            };
            let geodetic = match (
                quin_f64(index, &subj, &format!("{OCS_NS}wgs84LatDeg")),
                quin_f64(index, &subj, &format!("{OCS_NS}wgs84LonDeg")),
                quin_f64(index, &subj, &format!("{OCS_NS}wgs84AltM")),
            ) {
                (Some(lat), Some(lon), Some(alt)) => Some([lat, lon, alt]),
                _ => None,
            };

            let existing_idx = self
                .nodes
                .iter()
                .position(|n| n.id == subj)
                .or_else(|| {
                    slug.as_ref()
                        .and_then(|sl| self.nodes.iter().position(|n| n.id == *sl))
                });

            if let Some(idx) = existing_idx {
                let node = &mut self.nodes[idx];
                if let Some(l) = label {
                    if !l.is_empty() {
                        node.label = l;
                    }
                }
                if let Some(u) = usri {
                    if !u.is_empty() {
                        node.usri = u;
                    }
                }
                if let Some(r) = regime {
                    node.regime = r;
                }
                if let Some(p) = parent_id {
                    if !p.is_empty() {
                        node.parent_id = Some(p);
                    }
                }
                if let Some(pos) = icrf.or(ecef) {
                    node.origin_world = pos;
                }
                if let Some(v) = velocity {
                    node.velocity_m_s = Some(v);
                }
                if let Some(g) = geodetic {
                    node.geodetic_deg = Some(g);
                }
                if let Some(r) = radius_m.filter(|v| *v > 0.0) {
                    node.radius_m = r;
                }
                if let Some(min_a) = min_alt_m {
                    node.min_altitude_m = min_a;
                }
                if let Some(max_a) = max_alt_m {
                    node.max_altitude_m = max_a;
                }
                merged += 1;
            } else {
                let active_regime = regime.unwrap_or_else(|| {
                    if icrf.is_some() {
                        ScaleRegime::HeliocentricIcrf
                    } else {
                        ScaleRegime::PlanetaryWgs84
                    }
                });
                let Some(usri_val) = usri.filter(|u| !u.is_empty()) else {
                    continue;
                };
                self.nodes.push(OcsFrameNode {
                    id: subj.clone(),
                    label: label.filter(|l| !l.is_empty()).unwrap_or(subj),
                    usri: usri_val,
                    regime: active_regime,
                    parent_id: parent_id.filter(|p| !p.is_empty()),
                    origin_world: icrf.or(ecef).unwrap_or_else(WorldPos64::zero),
                    velocity_m_s: velocity,
                    geodetic_deg: geodetic,
                    radius_m: radius_m.filter(|v| *v > 0.0).unwrap_or(1_000.0),
                    min_altitude_m: min_alt_m.unwrap_or_else(|| active_regime.min_altitude_m()),
                    max_altitude_m: max_alt_m.unwrap_or_else(|| active_regime.max_altitude_m()),
                });
                merged += 1;
            }
        }
        merged
    }
}

fn strip_angle_brackets(s: &str) -> &str {
    s.trim()
        .strip_prefix('<')
        .and_then(|rest| rest.strip_suffix('>'))
        .unwrap_or(s.trim())
}

fn unquote_rdf_literal(raw: &str) -> String {
    let trimmed = raw.trim();
    let core = if let Some(rest) = trimmed.strip_prefix('"') {
        if let Some(end_quote) = rest.rfind('"') {
            &rest[..end_quote]
        } else {
            rest
        }
    } else {
        strip_angle_brackets(trimmed)
    };
    core.replace("\\\"", "\"").replace("\\\\", "\\")
}

fn quin_values(index: &super::knowledge::QuinIndex, subject: &str, pred_iri: &str) -> Vec<String> {
    let bare_s = strip_angle_brackets(subject);
    let ang_s = format!("<{bare_s}>");
    let bare_p = strip_angle_brackets(pred_iri);
    let ang_p = format!("<{bare_p}>");
    let mut out = Vec::new();
    for s_key in [bare_s, ang_s.as_str()] {
        for p_key in [bare_p, ang_p.as_str()] {
            if let Some(vals) = index.index.get(&(s_key.to_string(), p_key.to_string())) {
                for v in vals {
                    if !out.iter().any(|existing| existing == v) {
                        out.push(v.clone());
                    }
                }
            }
        }
    }
    out
}

fn quin_text(index: &super::knowledge::QuinIndex, subject: &str, pred_iri: &str) -> Option<String> {
    quin_values(index, subject, pred_iri)
        .into_iter()
        .next()
        .map(|v| unquote_rdf_literal(&v))
}

fn quin_iri(index: &super::knowledge::QuinIndex, subject: &str, pred_iri: &str) -> Option<String> {
    quin_values(index, subject, pred_iri)
        .into_iter()
        .next()
        .map(|v| strip_angle_brackets(&v).to_string())
}

fn quin_f64(index: &super::knowledge::QuinIndex, subject: &str, pred_iri: &str) -> Option<f64> {
    quin_text(index, subject, pred_iri)
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|n| n.is_finite())
}

fn parse_scale_regime(s: &str) -> Option<ScaleRegime> {
    match s.trim() {
        "LocalEnu" => Some(ScaleRegime::LocalEnu),
        "PlanetaryWgs84" => Some(ScaleRegime::PlanetaryWgs84),
        "HeliocentricIcrf" => Some(ScaleRegime::HeliocentricIcrf),
        "GalacticCosmos" => Some(ScaleRegime::GalacticCosmos),
        _ => None,
    }
}

pub fn physical_usri(place: &Place) -> Option<&str> {
    Some(place.usri.as_str())
}

pub fn infosphere_layer(place: &Place) -> Option<&ColocatedLayer> {
    place.colocated.iter().find(|layer| {
        layer.realm_class == "noosphere" && layer.grounding == "EmpiricallyAnchored"
    })
}

pub fn realm_class(token: &str) -> Option<RealmClass> {
    RealmClass::from_str(token)
}

pub fn infosphere_grounding(layer: &ColocatedLayer) -> Option<GroundingStatus> {
    if layer.grounding != "EmpiricallyAnchored" {
        return None;
    }
    Some(GroundingStatus::EmpiricallyAnchored {
        anchor_iri: layer.anchor_iri.clone(),
        confidence: 1.0,
        stratum_or_epoch: None,
    })
}

fn geodetic_from_place(place: &Place) -> Option<Geodetic> {
    let [west, south, east, north] = place.bbox_wsen;
    let alt = (place.elevation_m[0] + place.elevation_m[1]) * 0.5;
    Some(Geodetic {
        lat_deg: (south + north) * 0.5,
        lon_deg: (west + east) * 0.5,
        alt_m: alt,
    })
}

/// Catalog-backed stack: Physical Earth base plus a Noosphere infosphere layer.
pub fn colocated_stack(place: &Place) -> Result<CoLocatedStack, JsValue> {
    if realm_class(&place.realm_class) != Some(RealmClass::Physical) {
        return Err(JsValue::from_str("EWM place realm_class must be physical"));
    }
    let usri = physical_usri(place).ok_or_else(|| JsValue::from_str("EWM place missing usri"))?;
    if usri != "urn:omni:v1:physical:observable:standard:earth:wgs84" {
        return Err(JsValue::from_str("EWM physical USRI must be WGS84 Earth"));
    }
    let geo = geodetic_from_place(place)
        .ok_or_else(|| JsValue::from_str("EWM place bbox_wsen is required for OCS frames"))?;
    let mut base = CoLocatedLayer::physical_base(geo);
    base.usri = usri.into();
    let mut stack = CoLocatedStack::new(base);
    let layer = infosphere_layer(place)
        .ok_or_else(|| JsValue::from_str("EWM place needs a Noosphere infosphere layer"))?;
    if realm_class(&layer.realm_class) != Some(RealmClass::Noosphere) {
        return Err(JsValue::from_str("Infosphere realm_class must be noosphere"));
    }
    let _grounding = infosphere_grounding(layer)
        .ok_or_else(|| JsValue::from_str("Infosphere grounding must be EmpiricallyAnchored"))?;
    if layer.realm_class.eq_ignore_ascii_case("cyber")
        || layer.usri.split(':').any(|part| part.eq_ignore_ascii_case("cyber"))
    {
        return Err(JsValue::from_str(
            "Infosphere layer uses RealmClass::Noosphere on a public place IRI",
        ));
    }
    let name = if layer.label.is_empty() {
        "infosphere"
    } else {
        layer.label.as_str()
    };
    stack.add_layer(CoLocatedLayer {
        usri: layer.usri.clone(),
        name: name.into(),
        geodetic: geo,
        is_physical_base: false,
    });
    if stack.layers.len() < 2 {
        return Err(JsValue::from_str("Infosphere layer was not co-located on the physical base"));
    }
    Ok(stack)
}

/// Canonical OCS v2.2.0 hierarchy level for a [`ScaleRegime`].
pub const fn ocs_hierarchy_level(regime: ScaleRegime) -> HierarchyLevel {
    match regime {
        ScaleRegime::LocalEnu => HierarchyLevel::L6,
        ScaleRegime::PlanetaryWgs84 => HierarchyLevel::L5,
        ScaleRegime::HeliocentricIcrf => HierarchyLevel::L7,
        ScaleRegime::GalacticCosmos => HierarchyLevel::L9,
    }
}

/// Short human-readable OCS hierarchy badge for a [`ScaleRegime`].
pub const fn ocs_hierarchy_label(regime: ScaleRegime) -> &'static str {
    match ocs_hierarchy_level(regime) {
        HierarchyLevel::L5 => "OCS L5",
        HierarchyLevel::L6 => "OCS L6",
        HierarchyLevel::L7 => "OCS L7",
        HierarchyLevel::L9 => "OCS L9",
        _ => "OCS",
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    fn public_place() -> Place {
        Place {
            id: "canberra-public-reference".into(),
            title: "Southern Tablelands".into(),
            crs: "EPSG:4326".into(),
            bbox_wsen: [149.06, -35.30, 149.08, -35.28],
            elevation_m: [541.0, 677.0],
            gis_terrain_id: "canberra-reference-terrain".into(),
            authored_ground_id: "habitat-terrain".into(),
            usri: "urn:omni:v1:physical:observable:standard:earth:wgs84".into(),
            realm_class: "physical".into(),
            colocated: vec![ColocatedLayer {
                id: "canberra-public-infosphere".into(),
                label: "infosphere".into(),
                realm_class: "noosphere".into(),
                usri: "urn:omni:v1:noosphere:webizen:public:world/canberra-public-reference".into(),
                grounding: "EmpiricallyAnchored".into(),
                anchor_iri: "https://webizen.au/world/canberra-public-reference".into(),
            }],
        }
    }

    #[test]
    fn colocated_stack_is_physical_earth_plus_noosphere() {
        let place = public_place();
        let stack = colocated_stack(&place).expect("public place");
        assert_eq!(stack.layers.len(), 2);
        assert!(stack.layers[0].is_physical_base);
        assert!(!stack.layers[1].is_physical_base);
        assert_eq!(
            physical_usri(&place),
            Some("urn:omni:v1:physical:observable:standard:earth:wgs84")
        );
        assert_eq!(realm_class("noosphere"), Some(RealmClass::Noosphere));
        assert_eq!(realm_class("cyber"), None);
    }

    #[test]
    fn infosphere_rejects_cyber_realm_and_keeps_public_iris() {
        let mut place = public_place();
        place.colocated[0].realm_class = "cyber".into();
        assert!(colocated_stack(&place).is_err());
        place.colocated[0].realm_class = "noosphere".into();
        place.colocated[0].usri = "urn:omni:v1:cyber:example".into();
        assert!(colocated_stack(&place).is_err());
        let valid_place = public_place();
        let layer = infosphere_layer(&valid_place).expect("noosphere layer");
        assert_eq!(
            layer.anchor_iri,
            "https://webizen.au/world/canberra-public-reference"
        );
    }

    #[test]
    fn floating_origin_eliminates_f32_jitter_at_one_au() {
        // Earth at ~1 AU (~1.496e11 m) from the Sun in ICRF; two objects 0.05 m apart.
        let camera = WorldPos64::new(
            88_500_030_005.589_98,
            108_798_923_991.076_6,
            47_161_666_865.260_02,
        );
        let leaf = WorldPos64::new(camera.x + 0.05, camera.y + 1.25, camera.z - 0.75);
        let origin = FloatingOrigin::new(camera, ScaleRegime::HeliocentricIcrf);
        let rel = rebase_to_camera_f32(leaf, &origin);
        // At 1 AU (~10^11 m), f64 ULP is ~15 micrometres vs ~8.2 km in naive f32.
        assert!((rel[0] - 0.05_f32).abs() < 1e-4);
        assert!((rel[1] - 1.25_f32).abs() < 1e-4);
        assert!((rel[2] + 0.75_f32).abs() < 1e-4);
    }

    #[test]
    fn wgs84_geodetic_ecef_and_enu_roundtrip() {
        let eq = geodetic_to_ecef_m(0.0, 0.0, 0.0);
        assert!((eq.x - WGS84_A_M).abs() < 1e-6);
        assert!(eq.y.abs() < 1e-6);
        assert!(eq.z.abs() < 1e-6);

        let pole = geodetic_to_ecef_m(90.0, 0.0, 0.0);
        let wgs84_b = WGS84_A_M * (1.0 - WGS84_F);
        assert!(pole.x.abs() < 1e-6);
        assert!((pole.z - wgs84_b).abs() < 1e-6);

        // Canberra catchment local ENU -> ECEF -> ENU round-trip
        let local = [125.5, -240.25, 37.8];
        let ecef = enu_to_ecef(local, -35.29, 149.07, 541.0);
        let back = ecef_to_enu(ecef, -35.29, 149.07, 541.0);
        assert!((back[0] - local[0]).abs() < 1e-6);
        assert!((back[1] - local[1]).abs() < 1e-6);
        assert!((back[2] - local[2]).abs() < 1e-6);
    }

    #[test]
    fn scale_regime_transitions_and_hysteresis() {
        assert_eq!(select_regime_for_altitude_m(1.0), ScaleRegime::LocalEnu);
        assert_eq!(select_regime_for_altitude_m(600.0), ScaleRegime::LocalEnu);
        assert_eq!(
            select_regime_for_altitude_m(6_371_000.0),
            ScaleRegime::PlanetaryWgs84
        );
        assert_eq!(
            select_regime_for_altitude_m(1.496e11),
            ScaleRegime::HeliocentricIcrf
        );
        assert_eq!(
            select_regime_for_altitude_m(2.0e12),
            ScaleRegime::GalacticCosmos
        );

        // Hysteresis prevents chatter around 10 km seam (8.5 km .. 11.5 km)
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
    fn default_webizen_cosmos_tree_spans_all_four_regimes() {
        let tree = OcsFrameTree::default_webizen_cosmos();
        assert_eq!(tree.nodes_in_regime(ScaleRegime::GalacticCosmos).len(), 1);
        assert_eq!(tree.nodes_in_regime(ScaleRegime::HeliocentricIcrf).len(), 5);
        assert_eq!(tree.nodes_in_regime(ScaleRegime::PlanetaryWgs84).len(), 4);
        assert_eq!(tree.nodes_in_regime(ScaleRegime::LocalEnu).len(), 1);
        let chain = tree.ancestors("canberra-public-reference");
        assert_eq!(chain.len(), 5);
        assert_eq!(chain[0].id, "canberra-public-reference");
        assert_eq!(chain[1].id, "did:q42:bioregion:snowy-mountains-alpine");
        assert_eq!(chain[2].id, "did:q42:cosmos:earth");
        assert_eq!(chain[3].id, "did:q42:cosmos:sun");
        assert_eq!(chain[4].id, "did:q42:cosmos:milky-way");
        let starman = tree
            .get("did:q42:cosmos:starman-roadster")
            .expect("SPACE-04 Starman node");
        assert_eq!(starman.parent_id.as_deref(), Some("did:q42:cosmos:sun"));
        assert_eq!(
            starman.usri,
            "urn:omni:v1:physical:observable:standard:sol:starman-roadster"
        );
        let earth = tree.get("did:q42:cosmos:earth").expect("earth");
        assert!((earth.origin_world.x - 88_500_030_005.589_98).abs() < 1e-6);
        let moon = tree.get("did:q42:cosmos:moon").expect("moon");
        assert!((moon.origin_world.x - 241_295_645.756_724_5).abs() < 1e-6);
        assert!((starman.origin_world.x - 198_522_702_615.152_5).abs() < 1e-4);
    }

    #[test]
    fn enu_floating_origin_sub_millimeter_precision_across_10km_drive() {
        let mut origin = FloatingOrigin::for_enu([0.0, 0.0], 500.0);
        let mut rebase_count = 0usize;
        let mut total_delta = [0.0_f64; 2];

        // Drive 10 km along a diagonal corridor (8 km east, 6 km north) in 25 m steps.
        let steps = 400;
        for i in 0..=steps {
            let t = i as f64 / steps as f64;
            let pos = [t * 8_000.0 + 0.123_456, t * 6_000.0 - 0.654_321];
            let y = 540.0 + 180.0 * (t * std::f64::consts::PI).sin();

            if let Some(delta) = origin.maybe_rebase(pos) {
                rebase_count += 1;
                total_delta[0] += delta[0];
                total_delta[1] += delta[1];
            }

            let local = origin.world_to_local_f32(pos, y);
            // Local horizontal coordinates stay strictly within the rebase radius.
            let local_dist = (local[0] as f64).hypot(local[2] as f64);
            assert!(
                local_dist < origin.rebase_threshold_m + 1e-3,
                "step {i}: local distance {local_dist} exceeded threshold"
            );

            // Round-trip error remains strictly sub-millimeter (< 1e-3 m, actually < 1e-4 m).
            let back = origin.local_to_world_f64(local);
            assert!(
                (back[0] - pos[0]).abs() < 1e-4,
                "step {i}: X round-trip error {}",
                (back[0] - pos[0]).abs()
            );
            assert!(
                (back[1] - y).abs() < 1e-4,
                "step {i}: Y round-trip error {}",
                (back[1] - y).abs()
            );
            assert!(
                (back[2] - pos[1]).abs() < 1e-4,
                "step {i}: Z round-trip error {}",
                (back[2] - pos[1]).abs()
            );

            // Relative separation between two nearby objects (5 cm apart) stays < 0.1 mm.
            let neighbor = [pos[0] + 0.05, pos[1] - 0.03];
            let local_neighbor = origin.world_to_local_f32(neighbor, y + 0.02);
            assert!(((local_neighbor[0] - local[0]) as f64 - 0.05).abs() < 1e-4);
            assert!(((local_neighbor[1] - local[1]) as f64 - 0.02).abs() < 1e-4);
            assert!(((local_neighbor[2] - local[2]) as f64 + 0.03).abs() < 1e-4);
        }

        // 10,000 m / 500 m = 20 rebases across the 10 km drive.
        assert!(rebase_count >= 19, "expected ~20 rebases, got {rebase_count}");
        assert!((origin.anchor_enu[0] - total_delta[0]).abs() < 1e-9);
        assert!((origin.anchor_enu[1] - total_delta[1]).abs() < 1e-9);
    }

    #[test]
    fn enu_floating_origin_threshold_and_non_finite_guard() {
        let mut origin = FloatingOrigin::for_enu([100.0, -200.0], 250.0);
        // Inside threshold: no rebase.
        assert_eq!(origin.maybe_rebase([200.0, -100.0]), None);
        assert_eq!(origin.anchor_enu, [100.0, -200.0]);

        // Non-finite inputs are ignored without mutating anchor.
        assert_eq!(origin.maybe_rebase([f64::NAN, 0.0]), None);
        assert_eq!(origin.maybe_rebase([0.0, f64::INFINITY]), None);
        assert_eq!(origin.anchor_enu, [100.0, -200.0]);

        // Reaching >= 250 m triggers rebase and returns exact shift delta.
        let delta = origin
            .maybe_rebase([350.0, -200.0])
            .expect("should rebase at exact threshold");
        assert!((delta[0] - 250.0).abs() < 1e-12);
        assert!(delta[1].abs() < 1e-12);
        assert_eq!(origin.anchor_enu, [350.0, -200.0]);
        assert_eq!(origin.world_to_local_f32([350.0, -200.0], 12.5), [0.0, 12.5, 0.0]);
    }

    #[test]
    fn enu_floating_origin_roundtrip_large_negative_coordinates() {
        let mut origin = FloatingOrigin::for_enu([0.0, 0.0], 500.0);
        let pos = [-12_345.678_9, -9_876.543_2];
        let y = 612.345;
        let delta = origin.maybe_rebase(pos).expect("rebase to negative ENU");
        assert_eq!(delta, pos);
        let local = origin.world_to_local_f32([pos[0] + 123.456, pos[1] - 234.567], y);
        let back = origin.local_to_world_f64(local);
        assert!((back[0] - (pos[0] + 123.456)).abs() < 1e-4);
        assert!((back[1] - y).abs() < 1e-4);
        assert!((back[2] - (pos[1] - 234.567)).abs() < 1e-4);
    }

    #[test]
    fn merge_from_quin_index_updates_and_inserts_nodes() {
        use std::collections::BTreeMap;
        let mut tree = OcsFrameTree::default_webizen_cosmos();
        let mut idx: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
        let rdf_type = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>";
        let rdfs_label = "<http://www.w3.org/2000/01/rdf-schema#label>";
        let ocs_node = "<https://webizen.au/ontology/ocs#OcsFrameNode>";
        let ocs = "https://webizen.au/ontology/ocs#";

        // Insert a new Jupiter node using Turtle <...> and ^^<xsd:double> encoding
        let jupiter = "<did:q42:cosmos:jupiter>";
        idx.insert((jupiter.into(), rdf_type.into()), vec![ocs_node.into()]);
        idx.insert((jupiter.into(), rdfs_label.into()), vec!["\"Jupiter (JPL 599)\"".into()]);
        idx.insert((jupiter.into(), format!("<{ocs}scaleRegime>")), vec!["\"HeliocentricIcrf\"".into()]);
        idx.insert(
            (jupiter.into(), format!("<{ocs}usri>")),
            vec!["\"urn:omni:v1:physical:observable:standard:jupiter:icrf\"".into()],
        );
        idx.insert(
            (jupiter.into(), format!("<{ocs}parentFrame>")),
            vec!["<did:q42:cosmos:sun>".into()],
        );
        idx.insert(
            (jupiter.into(), format!("<{ocs}icrfX_m>")),
            vec!["\"-500000000000.0\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
        );
        idx.insert(
            (jupiter.into(), format!("<{ocs}icrfY_m>")),
            vec!["\"600000000000.0\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
        );
        idx.insert(
            (jupiter.into(), format!("<{ocs}icrfZ_m>")),
            vec!["\"10000000000.0\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
        );
        idx.insert(
            (jupiter.into(), format!("<{ocs}radiusM>")),
            vec!["\"69911000.0\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
        );

        let qi = super::super::knowledge::QuinIndex {
            index: idx,
            rows: 9,
        };
        let merged = tree.merge_from_quin_index(&qi);
        assert_eq!(merged, 1);
        let jup = tree.get("did:q42:cosmos:jupiter").expect("Jupiter inserted");
        assert_eq!(jup.regime, ScaleRegime::HeliocentricIcrf);
        assert_eq!(jup.parent_id.as_deref(), Some("did:q42:cosmos:sun"));
        assert!((jup.origin_world.x + 500_000_000_000.0).abs() < 1e-3);
        assert!((jup.radius_m - 69_911_000.0).abs() < 1e-3);
    }

    #[test]
    fn ocs_hierarchy_levels_map_canonically() {
        assert_eq!(ocs_hierarchy_level(ScaleRegime::LocalEnu), HierarchyLevel::L6);
        assert_eq!(ocs_hierarchy_level(ScaleRegime::PlanetaryWgs84), HierarchyLevel::L5);
        assert_eq!(ocs_hierarchy_level(ScaleRegime::HeliocentricIcrf), HierarchyLevel::L7);
        assert_eq!(ocs_hierarchy_level(ScaleRegime::GalacticCosmos), HierarchyLevel::L9);
        assert_eq!(ocs_hierarchy_label(ScaleRegime::LocalEnu), "OCS L6");
        assert_eq!(ocs_hierarchy_label(ScaleRegime::PlanetaryWgs84), "OCS L5");
        assert_eq!(ocs_hierarchy_label(ScaleRegime::HeliocentricIcrf), "OCS L7");
        assert_eq!(ocs_hierarchy_label(ScaleRegime::GalacticCosmos), "OCS L9");
    }

    #[test]
    fn camera_icrf_unit_vec_origin_pitch_and_so3_roundtrip() {
        let origin = camera_icrf_unit_vec(0.0, 0.0);
        assert!((origin[0] - 1.0).abs() < 1e-12);
        assert!(origin[1].abs() < 1e-12);
        assert!(origin[2].abs() < 1e-12);
        let (ra0, dec0) = icrf_unit_to_ra_dec_deg(origin);
        assert_eq!(format_icrf_ra_dec(ra0, dec0), "RA 00h00m · Dec +00.0°");

        // Pitching up (pitch < 0) increases Declination toward +90°
        let north_up = camera_icrf_unit_vec(0.0, -1.1);
        let (_, dec_up) = icrf_unit_to_ra_dec_deg(north_up);
        assert!(dec_up > 60.0);

        // Pitching down (pitch > 0) looks into the Southern sky (Dec < 0°, e.g. Crux -63°)
        let south_down = camera_icrf_unit_vec(std::f32::consts::PI, 1.101287);
        let (ra_south, dec_south) = icrf_unit_to_ra_dec_deg(south_down);
        assert!((ra_south - 180.0).abs() < 1e-3);
        assert!((dec_south + 63.1).abs() < 0.1);

        // Exact SO(3) round-trip for Acrux
        let acrux = ra_dec_deg_to_icrf_unit(186.649665, -63.099092);
        let back = scene_vec_to_icrf_vec(icrf_vec_to_scene_vec(acrux));
        for i in 0..3 {
            assert!((acrux[i] - back[i]).abs() < 1e-12);
        }
        let (ra_a, dec_a) = icrf_unit_to_ra_dec_deg(acrux);
        assert!((ra_a - 186.649665).abs() < 1e-6);
        assert!((dec_a + 63.099092).abs() < 1e-6);
        assert_eq!(format_icrf_ra_dec(ra_a, dec_a), "RA 12h27m · Dec -63.1°");
    }

    #[test]
    fn galactic_j2000_matrix_maps_sgr_a_and_ngp_accurately() {
        let ngp = ra_dec_deg_to_icrf_unit(192.85948, 27.12825);
        let (_, b_ngp) = icrf_unit_to_galactic_deg(ngp);
        assert!((b_ngp - 90.0).abs() < 1e-3, "NGP b={b_ngp}");

        let sgr_a = ra_dec_deg_to_icrf_unit(266.4168, -29.0078);
        let (l_sgr, b_sgr) = icrf_unit_to_galactic_deg(sgr_a);
        assert!(l_sgr > 359.8 || l_sgr < 0.2, "Sgr A* l={l_sgr}");
        assert!(b_sgr.abs() < 0.15, "Sgr A* b={b_sgr}");
        let formatted = format_galactic_coords(96.4, -60.2);
        assert_eq!(formatted, "Gal l 096.4° · b -60.2°");
    }

    #[test]
    fn healpix_and_planetary_atmospheric_layers_match_ocs_v220() {
        let acrux = ra_dec_deg_to_icrf_unit(186.649665, -63.099092);
        let pix = icrf_healpix_sector(acrux);
        assert!(pix < 12 * 64 * 64);
        assert_eq!(pix, icrf_healpix_sector(acrux));

        assert_eq!(planetary_atmospheric_layer_label(25_000.0), "Stratosphere");
        assert_eq!(planetary_atmospheric_layer_label(65_000.0), "Mesosphere");
        assert_eq!(planetary_atmospheric_layer_label(400_000.0), "Thermosphere");
        assert_eq!(planetary_atmospheric_layer_label(1_200_000.0), "Exosphere");

        let (h_p, z_p) = format_cosmic_compass(ScaleRegime::PlanetaryWgs84, 0.0, 0.0, 400_000.0);
        assert!(h_p.starts_with("RA "));
        assert!(z_p.starts_with("OCS L5 · HPX #"));
        assert!(z_p.ends_with(" · Thermosphere"));

        let (h_h, z_h) = format_cosmic_compass(ScaleRegime::HeliocentricIcrf, 0.0, 0.0, 12_500_000.0);
        assert!(h_h.starts_with("RA "));
        assert!(z_h.starts_with("OCS L7 · HPX #"));
        assert!(z_h.ends_with(" · Sol Sector"));

        let (h_g, z_g) = format_cosmic_compass(ScaleRegime::GalacticCosmos, 0.0, 0.0, 2.0e12);
        assert!(h_g.starts_with("Gal l "));
        assert!(z_g.starts_with("OCS L9 · HPX #"));
        assert!(z_g.ends_with(" · Galactic"));
    }
}
