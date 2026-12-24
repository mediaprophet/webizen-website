//! Celestial GPU instances and floating-origin rebase (SPACE-10, NAV-04 Option A).
//!
//! When `ScaleRegime != LocalEnu`, instance Earth (+ atmosphere), and at
//! HeliocentricIcrf also Moon, Sun, and the Starman exhibit, at
//! `rebase_to_camera_f32(composed origin)` scaled by `OcsFrameNode.radius_m`.
//! LocalEnu emits nothing so the 500 m ENU rebase is unchanged.
//!
//! Integrator: `mod celestial_bodies;` in `runtime.rs`. Celestial `.10d` are
//! Enhancement files under `/intenteco/celestial-*` and `/poiesis/starman-roadster-exhibit/`.
//! On cold boot before `.10d` streams arrive, [`synthesize_cold_boot_globe_mesh`] provides
//! mathematical WGS84/ICRF ellipsoid/sphere geometry directly from geodetic parameters.
//! Do not fetch `.10d` globes at woodland boot. Do not compile `.10d` bytes into wasm.
//! `play.rs` calls [`instance_celestial_bodies`] each frame after they admit.
//! Do not teleport `earth-solar-orbit` to 420 m.

#![allow(dead_code)]

use super::instances::Placement;
use super::ocs_frames::{
    rebase_to_camera_f32, select_regime_for_altitude_m, FloatingOrigin, OcsFrameTree, ScaleRegime,
    WorldPos64, DEFAULT_ENU_REBASE_THRESHOLD_M,
};

/// Playable cabin DID (dual-asset lock). Not instanced here.
pub const PLAYABLE_CRAFT_DID: &str = "did:q42:design:ocs_star_taxi";

pub const ID_EARTH: &str = "earth";
pub const ID_EARTH_ATMOSPHERE: &str = "earth-atmosphere";
pub const ID_MOON: &str = "moon";
pub const ID_SUN: &str = "sun";
pub const ID_STARMAN: &str = "starman-roadster";
pub const ID_VENUS: &str = "venus";
pub const ID_MARS: &str = "mars";
pub const ID_JUPITER: &str = "jupiter";
pub const ID_SATURN: &str = "saturn";

pub const MESH_EARTH: &str = "celestial-earth";
pub const MESH_EARTH_ATMOSPHERE: &str = "celestial-earth-atmosphere";
pub const MESH_MOON: &str = "celestial-moon";
pub const MESH_SUN: &str = "celestial-sun";
pub const MESH_STARMAN: &str = "starman-roadster-exhibit";
pub const MESH_VENUS: &str = "celestial-venus";
pub const MESH_MARS: &str = "celestial-mars";
pub const MESH_JUPITER: &str = "celestial-jupiter";
pub const MESH_SATURN: &str = "celestial-saturn";

pub const DID_EARTH: &str = "did:q42:design:celestial_earth";
pub const DID_MOON: &str = "did:q42:design:celestial_moon";
pub const DID_SUN: &str = "did:q42:design:celestial_sun";
pub const DID_STARMAN: &str = "did:q42:design:starman_roadster_exhibit";
pub const DID_VENUS: &str = "did:q42:design:celestial_venus";
pub const DID_MARS: &str = "did:q42:design:celestial_mars";
pub const DID_JUPITER: &str = "did:q42:design:celestial_jupiter";
pub const DID_SATURN: &str = "did:q42:design:celestial_saturn";

pub const FRAME_EARTH: &str = "did:q42:cosmos:earth";
pub const FRAME_MOON: &str = "did:q42:cosmos:moon";
pub const FRAME_SUN: &str = "did:q42:cosmos:sun";
pub const FRAME_STARMAN: &str = "did:q42:cosmos:starman-roadster";
pub const FRAME_VENUS: &str = "did:q42:cosmos:venus";
pub const FRAME_MARS: &str = "did:q42:cosmos:mars";
pub const FRAME_JUPITER: &str = "did:q42:cosmos:jupiter";
pub const FRAME_SATURN: &str = "did:q42:cosmos:saturn";

pub const USRI_EARTH: &str = "urn:omni:v1:physical:observable:standard:earth:wgs84";
pub const USRI_MOON: &str = "urn:omni:v1:physical:observable:standard:moon:icrf";
pub const USRI_SUN: &str = "urn:omni:v1:physical:observable:standard:sun:icrf";
pub const USRI_STARMAN: &str = "urn:omni:v1:physical:observable:standard:sol:starman-roadster";
pub const USRI_VENUS: &str = "urn:omni:v1:physical:observable:standard:venus:icrf";
pub const USRI_MARS: &str = "urn:omni:v1:physical:observable:standard:mars:icrf";
pub const USRI_JUPITER: &str = "urn:omni:v1:physical:observable:standard:jupiter:icrf";
pub const USRI_SATURN: &str = "urn:omni:v1:physical:observable:standard:saturn:icrf";

pub const URL_EARTH: &str = "/intenteco/celestial-earth/dist/celestial-earth.10d";
pub const URL_EARTH_ATMOSPHERE: &str = "/intenteco/celestial-earth/dist/variants/celestial-earth-atmosphere.10d";
pub const URL_MOON: &str = "/intenteco/celestial-moon/dist/celestial-moon.10d";
pub const URL_SUN: &str = "/intenteco/celestial-sun/dist/celestial-sun.10d";
pub const URL_STARMAN: &str = "/poiesis/starman-roadster-exhibit/dist/starman-roadster-exhibit.10d";
pub const URL_VENUS: &str = "/intenteco/celestial-venus/dist/celestial-venus.10d";
pub const URL_MARS: &str = "/intenteco/celestial-mars/dist/celestial-mars.10d";
pub const URL_JUPITER: &str = "/intenteco/celestial-jupiter/dist/celestial-jupiter.10d";
pub const URL_SATURN: &str = "/intenteco/celestial-saturn/dist/celestial-saturn.10d";

/// Atmosphere shell is a second mesh with vertices at radius 1.016.
pub const ATMOSPHERE_AUTHORED_RADIUS: f64 = 1.016;
/// Globes are authored at radius 1; host scale is `OcsFrameNode.radius_m`.
pub const GLOBE_AUTHORED_RADIUS: f64 = 1.0;
/// Target `QualiaPortal::set_camera_far_plane` distance (`250 km`) for stratosphere & orbital regimes (`WP-21`).
pub const CELESTIAL_CAMERA_FAR_PLANE_M: f32 = 250_000.0;
/// Baseline `LocalEnu` camera far-plane distance (`45 km`) at ground elevation before stratosphere ascent.
pub const LOCAL_ENU_CAMERA_FAR_PLANE_M: f32 = 45_000.0;
/// Smooth stratosphere transition band (`7.5 km .. 16.0 km`) straddling the `10 km` `PlanetaryWgs84` boundary.
pub const ORBIT_TRANSITION_START_ALT_M: f64 = 7_500.0;
pub const ORBIT_TRANSITION_MID_ALT_M: f64 = 10_000.0;
pub const ORBIT_TRANSITION_FULL_ALT_M: f64 = 16_000.0;
/// Angular-horizon projection shell bounds (`[24 km, 175 km]`) fitting comfortably inside `CELESTIAL_CAMERA_FAR_PLANE_M` (`250 km`).
pub const HORIZON_SHELL_MIN_M: f64 = 24_000.0;
pub const HORIZON_SHELL_MAX_M: f64 = 175_000.0;
/// Visual orbital zoom reference calibrated for the `250_000.0 m` camera far plane; HUD retains true WGS84/ICRF metres and USRI.
pub const VISUAL_ORBIT_ZOOM: f32 = 54_000.0;

/// `earth-solar-orbit` tour stop camera altitude. Option B (420 m) is rejected.
pub const EARTH_SOLAR_ORBIT_ALTITUDE_M: f64 = 12_500_000.0;
pub const OPTION_B_TELEPORT_ALTITUDE_M: f64 = 420.0;

/// Recommended `QualiaPortal::set_camera_far_plane` value (`m`) as a smooth C1 function of altitude.
/// Reaches the full `250_000.0 m` frustum by `9_500.0 m` (prior to the `10_000.0 m` `PlanetaryWgs84`
/// regime boundary) so ascending through `10 km` never triggers abrupt far-plane clipping.
pub fn recommended_camera_far_plane_m(altitude_m: f64) -> f32 {
    if !altitude_m.is_finite() || altitude_m <= 4_500.0 {
        return LOCAL_ENU_CAMERA_FAR_PLANE_M;
    }
    if altitude_m >= 9_500.0 {
        return CELESTIAL_CAMERA_FAR_PLANE_M;
    }
    let u = ((altitude_m - 4_500.0) / (9_500.0 - 4_500.0)).clamp(0.0, 1.0) as f32;
    let smooth = u * u * (3.0 - 2.0 * u);
    LOCAL_ENU_CAMERA_FAR_PLANE_M
        + smooth * (CELESTIAL_CAMERA_FAR_PLANE_M - LOCAL_ENU_CAMERA_FAR_PLANE_M)
}

#[inline]
fn log_hermite_lerp(a: f64, b: f64, u: f64) -> f32 {
    let t = u.clamp(0.0, 1.0);
    let s = t * t * (3.0 - 2.0 * t);
    (a.ln() * (1.0 - s) + b.ln() * s).exp() as f32
}

/// Adaptive `(near_m, far_m)` frustum envelope maintaining `far / near <= 2.5e6` (zero `f32`
/// depth-buffer Z-fighting on WebGPU/WebGL2) while expanding `far_m` to `500,000 km`
/// (`500_000_000.0 m`) to cover true metric `6,371 km` Earth + `384,400 km` Moon orbit (`WP-48`):
/// - `altitude_m <= 1_500.0`: `(0.05, 35_000.0)`
/// - `1_500.0 .. 10_000.0`: smooth C1 log-Hermite ramp to `(2.0, 250_000.0)`
/// - `10_000.0 .. 250_000.0`: smooth C1 log-Hermite ramp to `(120.0, 250_000_000.0)`
/// - `> 250_000.0`: `(250.0, 500_000_000.0)`
pub fn recommended_camera_near_far_m(altitude_m: f64) -> (f32, f32) {
    if !altitude_m.is_finite() || altitude_m <= 1_500.0 {
        return (0.05, 35_000.0);
    }
    if altitude_m < 10_000.0 {
        let u = (altitude_m - 1_500.0) / (10_000.0 - 1_500.0);
        return (
            log_hermite_lerp(0.05, 2.0, u),
            log_hermite_lerp(35_000.0, 250_000.0, u),
        );
    }
    if (altitude_m - 10_000.0).abs() <= 1.0e-6 {
        return (2.0, 250_000.0);
    }
    if altitude_m < 250_000.0 {
        let u = (altitude_m.ln() - 10_000.0_f64.ln()) / (250_000.0_f64.ln() - 10_000.0_f64.ln());
        return (
            log_hermite_lerp(2.0, 120.0, u),
            log_hermite_lerp(250_000.0, 250_000_000.0, u),
        );
    }
    if (altitude_m - 250_000.0).abs() <= 1.0e-6 {
        return (120.0, 250_000_000.0);
    }
    (250.0, 500_000_000.0)
}

/// Smooth C1 Hermite transition factor in `[0.0, 1.0]` across `[7_500 m, 16_000 m]` straddling `10 km`.
pub fn celestial_transition_alpha(altitude_m: f64) -> f64 {
    if !altitude_m.is_finite() || altitude_m <= ORBIT_TRANSITION_START_ALT_M {
        return 0.0;
    }
    if altitude_m >= ORBIT_TRANSITION_FULL_ALT_M {
        return 1.0;
    }
    let u = ((altitude_m - ORBIT_TRANSITION_START_ALT_M)
        / (ORBIT_TRANSITION_FULL_ALT_M - ORBIT_TRANSITION_START_ALT_M))
        .clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// Woodland first-paint four-tuple length. Celestial meshes are Enhancement.
pub const FIRST_PAINT_FOUR_TUPLE: usize = 24;

pub const ROLE_ENHANCEMENT: &str = "Enhancement";

/// True when `url` points to a standalone celestial or space-camp Enhancement artifact
/// under `/intenteco/` or `/poiesis/`.
pub fn is_celestial_or_space_enhancement_url(url: &str) -> bool {
    url.starts_with("/intenteco/celestial-")
        || url.starts_with("/intenteco/earth-magnetosphere/")
        || url.starts_with("/poiesis/starman-roadster-exhibit/")
        || url.starts_with("/poiesis/ocs-star-taxi/")
        || url.starts_with("/poiesis/eva-orbital-flight-suit/")
        || url.starts_with("/poiesis/orbital-")
        || url.contains("/variants/passat-")
}

/// Analytical cold-boot WGS84/ICRF ellipsoid/sphere mesh synthesized mathematically
/// before `.10d` Byte-Range streams complete (zero embedded asset bytes in WASM).
#[derive(Clone, Debug, PartialEq)]
pub struct ColdBootGlobeMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

/// Synthesize a closed analytical WGS84/ICRF ellipsoid/sphere mesh at `radius` with polar
/// flattening `flattening` (`1.0 / 298.257_223_563` for WGS84 Earth, `0.0` for spherical ICRF bodies).
pub fn synthesize_cold_boot_globe_mesh(
    lat_rings: u32,
    lon_segments: u32,
    radius: f32,
    flattening: f32,
) -> ColdBootGlobeMesh {
    let rings = lat_rings.clamp(4, 128);
    let segs = lon_segments.clamp(8, 256);
    let r_eq = radius.max(1.0e-4);
    let f = flattening.clamp(0.0, 0.5);
    let r_pol = r_eq * (1.0 - f);

    let v_count = ((rings + 1) * (segs + 1)) as usize;
    let mut positions = Vec::with_capacity(v_count);
    let mut normals = Vec::with_capacity(v_count);
    let mut uvs = Vec::with_capacity(v_count);

    for r in 0..=rings {
        let v = r as f32 / rings as f32;
        let theta = v * core::f32::consts::PI;
        let (sin_t, cos_t) = theta.sin_cos();
        for s in 0..=segs {
            let u = s as f32 / segs as f32;
            let phi = u * core::f32::consts::TAU;
            let (sin_p, cos_p) = phi.sin_cos();

            let px = r_eq * sin_t * cos_p;
            let py = r_pol * cos_t;
            let pz = r_eq * sin_t * sin_p;

            let nx_raw = (sin_t * cos_p) / r_eq;
            let ny_raw = cos_t / r_pol.max(1.0e-4);
            let nz_raw = (sin_t * sin_p) / r_eq;
            let n_len = (nx_raw * nx_raw + ny_raw * ny_raw + nz_raw * nz_raw)
                .sqrt()
                .max(1.0e-9);

            positions.push([px, py, pz]);
            normals.push([nx_raw / n_len, ny_raw / n_len, nz_raw / n_len]);
            uvs.push([u, v]);
        }
    }

    let stride = segs + 1;
    let mut indices = Vec::with_capacity((rings * segs * 6) as usize);
    for r in 0..rings {
        for s in 0..segs {
            let i0 = r * stride + s;
            let i1 = i0 + 1;
            let i2 = i0 + stride;
            let i3 = i2 + 1;
            indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
        }
    }

    ColdBootGlobeMesh {
        positions,
        normals,
        uvs,
        indices,
    }
}

const AU_M: f64 = 149_597_870_700.0;
const MOON_MEAN_M: f64 = 384_400_000.0;
const MOON_BAND_M: f64 = 20_000_000.0;

/// Catalog row for streamed Enhancement `.10d` (Range in; not boot-packed).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CelestialAssetSpec {
    pub instance_id: &'static str,
    pub mesh_id: &'static str,
    pub design_did: &'static str,
    pub frame_id: &'static str,
    pub usri: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub authored_radius: f64,
    /// False for the Starman exhibit (authored in metres, GPU scale 1).
    pub scale_from_node_radius: bool,
    pub role: &'static str,
}

impl CelestialAssetSpec {
    pub fn to_scene_asset(self) -> super::Asset {
        super::Asset {
            id: self.mesh_id.to_string(),
            url: self.url.to_string(),
            colour: [1.0, 1.0, 1.0, 1.0],
            sha256: self.sha256.to_string(),
            placements: Vec::new(),
        }
    }
}

/// GPU instance of a celestial mesh: f64 world, camera-relative f32 translation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CelestialInstance {
    pub id: &'static str,
    pub mesh_id: &'static str,
    pub design_did: &'static str,
    pub frame_id: &'static str,
    pub usri: &'static str,
    /// Camera-relative render translation (`rebase_to_camera_f32`).
    pub translation: [f32; 3],
    /// Uniform GPU scale. Globes: `radius_m`. Atmosphere: same as Earth (mesh is 1.016).
    pub scale: f32,
    pub radius_m: f64,
    pub world: WorldPos64,
}

/// Enhancement asset table. Taxi cabin is not in this list.
pub const CELESTIAL_ASSETS: &[CelestialAssetSpec] = &[
    CelestialAssetSpec {
        instance_id: ID_EARTH,
        mesh_id: MESH_EARTH,
        design_did: DID_EARTH,
        frame_id: FRAME_EARTH,
        usri: USRI_EARTH,
        url: URL_EARTH,
        sha256: "1f3d2c826d3e3125d443e90ce17a7ec66e3790ed3df7da3181df002b23e98823",
        authored_radius: GLOBE_AUTHORED_RADIUS,
        scale_from_node_radius: true,
        role: ROLE_ENHANCEMENT,
    },
    CelestialAssetSpec {
        instance_id: ID_EARTH_ATMOSPHERE,
        mesh_id: MESH_EARTH_ATMOSPHERE,
        design_did: DID_EARTH,
        frame_id: FRAME_EARTH,
        usri: USRI_EARTH,
        url: URL_EARTH_ATMOSPHERE,
        sha256: "e97fef44e63f886d51a3c80447a46b75dc603c1b074392d32066605691956b3b",
        authored_radius: ATMOSPHERE_AUTHORED_RADIUS,
        scale_from_node_radius: true,
        role: ROLE_ENHANCEMENT,
    },
    CelestialAssetSpec {
        instance_id: ID_MOON,
        mesh_id: MESH_MOON,
        design_did: DID_MOON,
        frame_id: FRAME_MOON,
        usri: USRI_MOON,
        url: URL_MOON,
        sha256: "54ebf5f7a8f9b29fdc8e104015b0e79cd35ec0729079bd6075092f4ca15027ca",
        authored_radius: GLOBE_AUTHORED_RADIUS,
        scale_from_node_radius: true,
        role: ROLE_ENHANCEMENT,
    },
    CelestialAssetSpec {
        instance_id: ID_SUN,
        mesh_id: MESH_SUN,
        design_did: DID_SUN,
        frame_id: FRAME_SUN,
        usri: USRI_SUN,
        url: URL_SUN,
        sha256: "728df3d1bc3cd1dde880846e36c405f5885a6ade964afb07d62022d59037ca13",
        authored_radius: GLOBE_AUTHORED_RADIUS,
        scale_from_node_radius: true,
        role: ROLE_ENHANCEMENT,
    },
    CelestialAssetSpec {
        instance_id: ID_STARMAN,
        mesh_id: MESH_STARMAN,
        design_did: DID_STARMAN,
        frame_id: FRAME_STARMAN,
        usri: USRI_STARMAN,
        url: URL_STARMAN,
        sha256: "22e78d770e5801d38115a04707359feed8847403f77b299c28d4282e45ef124e",
        authored_radius: GLOBE_AUTHORED_RADIUS,
        scale_from_node_radius: false,
        role: ROLE_ENHANCEMENT,
    },
    CelestialAssetSpec {
        instance_id: ID_VENUS,
        mesh_id: MESH_VENUS,
        design_did: DID_VENUS,
        frame_id: FRAME_VENUS,
        usri: USRI_VENUS,
        url: URL_VENUS,
        sha256: "c6af2f928d15474faca7abc7d9434fab072910e30fa7790b578c4bd050932cd0",
        authored_radius: GLOBE_AUTHORED_RADIUS,
        scale_from_node_radius: true,
        role: ROLE_ENHANCEMENT,
    },
    CelestialAssetSpec {
        instance_id: ID_MARS,
        mesh_id: MESH_MARS,
        design_did: DID_MARS,
        frame_id: FRAME_MARS,
        usri: USRI_MARS,
        url: URL_MARS,
        sha256: "446445eda48263294317b70ab51896722db98f22f2c956f29fc8bf03ba15ab43",
        authored_radius: GLOBE_AUTHORED_RADIUS,
        scale_from_node_radius: true,
        role: ROLE_ENHANCEMENT,
    },
    CelestialAssetSpec {
        instance_id: ID_JUPITER,
        mesh_id: MESH_JUPITER,
        design_did: DID_JUPITER,
        frame_id: FRAME_JUPITER,
        usri: USRI_JUPITER,
        url: URL_JUPITER,
        sha256: "7b7253c0e075a55365c679f9387437f1434dd27cf80c75bac370819ad5bdcbe2",
        authored_radius: GLOBE_AUTHORED_RADIUS,
        scale_from_node_radius: true,
        role: ROLE_ENHANCEMENT,
    },
    CelestialAssetSpec {
        instance_id: ID_SATURN,
        mesh_id: MESH_SATURN,
        design_did: DID_SATURN,
        frame_id: FRAME_SATURN,
        usri: USRI_SATURN,
        url: URL_SATURN,
        sha256: "c26fcc8c9ce9538e4aef2b414ba27b90ed0ce9f44f41093b2353610988f5a9a0",
        authored_radius: GLOBE_AUTHORED_RADIUS,
        scale_from_node_radius: true,
        role: ROLE_ENHANCEMENT,
    },
];

impl CelestialInstance {
    pub fn translation_finite(&self) -> bool {
        self.translation.iter().all(|c| c.is_finite()) && self.scale.is_finite() && self.scale > 0.0
    }

    /// Camera-relative placement for the scene graph. Identity rotation.
    pub fn as_placement(&self) -> Placement {
        Placement {
            id: self.id.to_string(),
            translation: [
                self.translation[0] as f64,
                self.translation[1] as f64,
                self.translation[2] as f64,
            ],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [self.scale as f64, self.scale as f64, self.scale as f64],
        }
    }
}

/// Visual GPU scale so a unit globe fills the `250 km` portal far plane without clipping. True radius stays on HUD.
pub fn visual_earth_radius_m(altitude_m: f64) -> f32 {
    let alt = if altitude_m.is_finite() {
        altitude_m.max(0.0)
    } else {
        ORBIT_TRANSITION_MID_ALT_M
    };
    let t = ((alt - ORBIT_TRANSITION_MID_ALT_M) / 12_490_000.0).clamp(0.0, 1.0) as f32;
    let ratio = 0.30 * (1.0 - t) + 0.16 * t;
    let entry_ramp = (0.58 + 0.42 * celestial_transition_alpha(alt)) as f32;
    VISUAL_ORBIT_ZOOM * ratio * entry_ramp
}

/// Portal placement for a celestial mesh inside the `250_000.0 m` far plane.
pub fn visual_gpu_placement(mesh_id: &str, altitude_m: f64, regime: ScaleRegime) -> Placement {
    let earth_r = visual_earth_radius_m(altitude_m) as f64;
    let (translation, scale) = match mesh_id {
        MESH_EARTH | MESH_EARTH_ATMOSPHERE => ([0.0, 0.0, 0.0], earth_r),
        MESH_MOON => ([earth_r * 3.1, earth_r * 0.15, 0.0], earth_r * 0.27),
        MESH_SUN => ([-earth_r * 4.6, earth_r * 1.1, -earth_r * 1.8], earth_r * 1.6),
        MESH_STARMAN => ([earth_r * 1.35, earth_r * 0.12, earth_r * 0.55], 45.0),
        _ => ([0.0, 0.0, 0.0], earth_r),
    };
    let scale = if regime == ScaleRegime::PlanetaryWgs84 && mesh_id != MESH_EARTH {
        0.01
    } else {
        scale.max(0.5)
    };
    Placement {
        id: mesh_id.to_string(),
        translation,
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [scale, scale, scale],
    }
}

/// Sidereal spin quaternion (`[x, y, z, w]`) for celestial globes.
/// Saturn composes its polar spin around its `26.73°` axial obliquity tilt.
pub fn sidereal_spin_quat(mesh_id: &str, sim_seconds: f64) -> [f64; 4] {
    if !sim_seconds.is_finite() {
        return [0.0, 0.0, 0.0, 1.0];
    }
    if mesh_id == MESH_SATURN {
        let tilt = 26.73_f64.to_radians();
        let spin = sim_seconds * 0.050;
        let qt = [(tilt * 0.5).sin(), 0.0, 0.0, (tilt * 0.5).cos()];
        let qs = [0.0, (spin * 0.5).sin(), 0.0, (spin * 0.5).cos()];
        let q = [
            qt[3] * qs[0] + qt[0] * qs[3] + qt[1] * qs[2] - qt[2] * qs[1],
            qt[3] * qs[1] - qt[0] * qs[2] + qt[1] * qs[3] + qt[2] * qs[0],
            qt[3] * qs[2] + qt[0] * qs[1] - qt[1] * qs[0] + qt[2] * qs[3],
            qt[3] * qs[3] - qt[0] * qs[0] - qt[1] * qs[1] - qt[2] * qs[2],
        ];
        let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
        return if n > 1e-12 {
            [q[0] / n, q[1] / n, q[2] / n, q[3] / n]
        } else {
            [0.0, 0.0, 0.0, 1.0]
        };
    }
    let rate = match mesh_id {
        MESH_EARTH | MESH_EARTH_ATMOSPHERE => 0.025,
        MESH_MARS => 0.024,
        MESH_JUPITER => 0.055,
        MESH_VENUS => -0.006,
        MESH_SUN => 0.008,
        MESH_MOON => 0.004,
        MESH_STARMAN => return [0.0, 0.0, 0.0, 1.0],
        _ => return [0.0, 0.0, 0.0, 1.0],
    };
    let angle = sim_seconds * rate;
    [0.0, (angle * 0.5).sin(), 0.0, (angle * 0.5).cos()]
}

fn planet_horizon_scale(far_scale: f64, radius_m: f64, dist_m: f64) -> f64 {
    const CLOSE_APPROACH_MAX_SCALE_M: f64 = 9_300.0;
    let r = radius_m.max(1.0);
    let ratio = dist_m / r;
    if ratio >= 15.0 || !ratio.is_finite() {
        return far_scale;
    }
    let close_t = ((15.0 - ratio) / 13.0).clamp(0.0, 1.0);
    let smooth = close_t * close_t * (3.0 - 2.0 * close_t);
    far_scale + smooth * (CLOSE_APPROACH_MAX_SCALE_M - far_scale)
}

/// Angular-horizon portal placement using the true `f64` rebased direction vector
/// `inst.translation` from [`instance_celestial_bodies`], projecting each body onto a
/// safe shell `[24_000.0, 175_000.0] m` inside the `250_000.0 m` frustum with smooth `10 km` entry.
pub fn horizon_gpu_placement(
    inst: &CelestialInstance,
    altitude_m: f64,
    regime: ScaleRegime,
) -> Placement {
    horizon_gpu_placement_with_spin(inst, altitude_m, regime, 0.0)
}

/// Angular-horizon portal placement with distance-aware planetary scaling, smooth `10 km`
/// transition ramp, and sidereal spin inside the `250_000.0 m` camera far plane.
pub fn horizon_gpu_placement_with_spin(
    inst: &CelestialInstance,
    altitude_m: f64,
    regime: ScaleRegime,
    sim_seconds: f64,
) -> Placement {
    let tx = inst.translation[0] as f64;
    let ty = inst.translation[1] as f64;
    let tz = inst.translation[2] as f64;
    let dist_m = (tx * tx + ty * ty + tz * tz).sqrt();
    let dir = if dist_m.is_finite() && dist_m > 1e-6 {
        [tx / dist_m, ty / dist_m, tz / dist_m]
    } else {
        [0.0, -1.0, 0.0]
    };

    let log_d = dist_m.max(ORBIT_TRANSITION_MID_ALT_M).log10();
    let t = ((log_d - 4.0) / (12.0 - 4.0)).clamp(0.0, 1.0);
    // Smooth entry shell expansion across 7.5 km .. 16 km so Earth never pops abruptly at 10 km.
    let transition = celestial_transition_alpha(altitude_m);
    let min_shell = HORIZON_SHELL_MIN_M * (0.82 + 0.18 * transition);
    let shell_dist = min_shell + t * (HORIZON_SHELL_MAX_M - min_shell);
    let translation = [
        dir[0] * shell_dist,
        dir[1] * shell_dist,
        dir[2] * shell_dist,
    ];

    let earth_r = (visual_earth_radius_m(altitude_m) as f64).clamp(7_800.0, 16_400.0);
    let raw_scale = match inst.mesh_id {
        MESH_EARTH | MESH_EARTH_ATMOSPHERE => {
            if dist_m <= inst.radius_m * 4.0 {
                earth_r
            } else {
                let far = planet_horizon_scale(975.0, inst.radius_m, dist_m);
                let u = ((dist_m / inst.radius_m.max(1.0) - 4.0) / 11.0).clamp(0.0, 1.0);
                earth_r + u * (far - earth_r)
            }
        }
        MESH_MOON => planet_horizon_scale(3_600.0, inst.radius_m, dist_m),
        MESH_VENUS => planet_horizon_scale(825.0, inst.radius_m, dist_m),
        MESH_MARS => planet_horizon_scale(975.0, inst.radius_m, dist_m),
        MESH_JUPITER => planet_horizon_scale(2_325.0, inst.radius_m, dist_m),
        MESH_SATURN => planet_horizon_scale(2_025.0, inst.radius_m, dist_m),
        MESH_SUN => planet_horizon_scale(10_200.0, inst.radius_m, dist_m).max(6_300.0),
        MESH_STARMAN => planet_horizon_scale(120.0, 2_500.0, dist_m).min(420.0),
        _ => {
            let ang = (inst.radius_m / dist_m.max(inst.radius_m * 1.25)).clamp(0.02, 0.35);
            (shell_dist * ang).clamp(180.0, earth_r)
        }
    };
    let scale = if regime == ScaleRegime::PlanetaryWgs84
        && inst.mesh_id != MESH_EARTH
        && inst.mesh_id != MESH_EARTH_ATMOSPHERE
    {
        0.01
    } else {
        // Guarantee outer limb (shell_dist + scale * 1.016) always stays strictly inside 250 km far plane.
        let max_unclipped_scale =
            ((CELESTIAL_CAMERA_FAR_PLANE_M as f64 - 8_000.0 - shell_dist) / ATMOSPHERE_AUTHORED_RADIUS)
                .max(1.0);
        raw_scale.min(max_unclipped_scale).max(0.5)
    };
    Placement {
        id: inst.mesh_id.to_string(),
        translation,
        rotation: sidereal_spin_quat(inst.mesh_id, sim_seconds),
        scale: [scale, scale, scale],
    }
}

/// Bodies GPU-instanced for `regime`. LocalEnu is empty (camp ENU rebase stays 500 m).
pub fn bodies_for_regime(regime: ScaleRegime) -> &'static [CelestialAssetSpec] {
    match regime {
        ScaleRegime::LocalEnu => &[],
        ScaleRegime::PlanetaryWgs84 => &CELESTIAL_ASSETS[0..2],
        ScaleRegime::HeliocentricIcrf | ScaleRegime::GalacticCosmos => CELESTIAL_ASSETS,
    }
}

pub fn is_celestial_mesh_id(id: &str) -> bool {
    CELESTIAL_ASSETS
        .iter()
        .any(|a| a.mesh_id == id || a.instance_id == id)
}

pub fn find_instance<'a>(
    instances: &'a [CelestialInstance],
    id: &str,
) -> Option<&'a CelestialInstance> {
    instances.iter().find(|i| i.id == id)
}

/// Sum `origin_world` from `id` up the parent chain (Moon is Earth-relative 500@399).
pub fn composed_origin_world(tree: &OcsFrameTree, id: &str) -> Option<WorldPos64> {
    let chain = tree.ancestors(id);
    if chain.is_empty() {
        return None;
    }
    let mut acc = WorldPos64::zero();
    for node in chain {
        acc = acc.add(node.origin_world);
    }
    Some(acc)
}

/// Body origin in the frame implied by `regime`.
///
/// PlanetaryWgs84 uses ECEF Earth-centred (0,0,0) for the globe. Heliocentric
/// uses packed ICRF with parent composition so Moon sits beside Earth, not at 0.
pub fn body_world_pos(
    tree: &OcsFrameTree,
    frame_id: &str,
    regime: ScaleRegime,
) -> Option<WorldPos64> {
    match regime {
        ScaleRegime::LocalEnu => None,
        ScaleRegime::PlanetaryWgs84 => {
            if frame_id == FRAME_EARTH {
                Some(WorldPos64::zero())
            } else {
                None
            }
        }
        ScaleRegime::HeliocentricIcrf | ScaleRegime::GalacticCosmos => {
            composed_origin_world(tree, frame_id)
        }
    }
}

fn gpu_scale(spec: &CelestialAssetSpec, radius_m: f64) -> f32 {
    if spec.scale_from_node_radius {
        radius_m as f32
    } else {
        1.0
    }
}

fn emit_body(
    tree: &OcsFrameTree,
    origin: &FloatingOrigin,
    regime: ScaleRegime,
    spec: &CelestialAssetSpec,
) -> Option<CelestialInstance> {
    let node = tree.get(spec.frame_id)?;
    let world = body_world_pos(tree, spec.frame_id, regime)?;
    let translation = rebase_to_camera_f32(world, origin);
    if !translation.iter().all(|c| c.is_finite()) {
        return None;
    }
    let scale = gpu_scale(spec, node.radius_m);
    if !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    Some(CelestialInstance {
        id: spec.instance_id,
        mesh_id: spec.mesh_id,
        design_did: spec.design_did,
        frame_id: spec.frame_id,
        usri: spec.usri,
        translation,
        scale,
        radius_m: node.radius_m,
        world,
    })
}

/// Per-frame GPU instances. Empty in LocalEnu. Does not mutate first-paint assets.
pub fn instance_celestial_bodies(
    tree: &OcsFrameTree,
    camera_world: WorldPos64,
    regime: ScaleRegime,
) -> Vec<CelestialInstance> {
    let specs = bodies_for_regime(regime);
    if specs.is_empty() {
        return Vec::new();
    }
    let origin = FloatingOrigin::new(camera_world, regime);
    let mut out = Vec::with_capacity(specs.len());
    for spec in specs {
        if let Some(inst) = emit_body(tree, &origin, regime, spec) {
            out.push(inst);
        }
    }
    out
}

/// Camera hanging `altitude_m` above Earth's origin in the active regime frame.
pub fn camera_above_earth(tree: &OcsFrameTree, altitude_m: f64) -> (WorldPos64, ScaleRegime) {
    let alt = altitude_m.max(0.0);
    let regime = select_regime_for_altitude_m(alt);
    let camera = match regime {
        ScaleRegime::LocalEnu | ScaleRegime::PlanetaryWgs84 => WorldPos64::new(0.0, alt, 0.0),
        ScaleRegime::HeliocentricIcrf | ScaleRegime::GalacticCosmos => {
            let earth = composed_origin_world(tree, FRAME_EARTH).unwrap_or_else(WorldPos64::zero);
            WorldPos64::new(earth.x, earth.y + alt, earth.z)
        }
    };
    (camera, regime)
}

/// Free 3rd-person Chase Camera world position anchored in `+Z`/`+Y` relative to Earth
/// so Earth sits straight ahead along `-Z` and slightly below the nose at `yaw = 0, pitch = 0.18`.
pub fn chase_space_camera_world(
    tree: &OcsFrameTree,
    core_pos: [f64; 3],
    altitude_m: f64,
) -> (WorldPos64, ScaleRegime) {
    let alt = altitude_m.max(0.0);
    let regime = select_regime_for_altitude_m(alt);
    let camera = match regime {
        ScaleRegime::LocalEnu => WorldPos64::new(core_pos[0], alt, core_pos[2]),
        ScaleRegime::PlanetaryWgs84 => WorldPos64::new(
            core_pos[0] * 50.0,
            alt * 0.22,
            alt * 0.975 + core_pos[2] * 50.0,
        ),
        ScaleRegime::HeliocentricIcrf | ScaleRegime::GalacticCosmos => {
            let earth = composed_origin_world(tree, FRAME_EARTH).unwrap_or_else(WorldPos64::zero);
            WorldPos64::new(
                earth.x + core_pos[0] * 100.0,
                earth.y + alt * 0.22,
                earth.z + alt * 0.975 + core_pos[2] * 100.0,
            )
        }
    };
    (camera, regime)
}

/// Nearest distance from `camera_world` to any active celestial body's safe orbital envelope (`m`).
pub fn nearest_body_surface_distance_m(
    tree: &OcsFrameTree,
    camera_world: WorldPos64,
    regime: ScaleRegime,
) -> f64 {
    let specs = bodies_for_regime(regime);
    let mut best = f64::INFINITY;
    for spec in specs {
        if spec.mesh_id == MESH_EARTH_ATMOSPHERE {
            continue;
        }
        let Some(node) = tree.get(spec.frame_id) else {
            continue;
        };
        let Some(world) = body_world_pos(tree, spec.frame_id, regime) else {
            continue;
        };
        let dist = camera_world.distance(world);
        let surf = (dist - node.radius_m * 1.32).max(0.0);
        if surf < best {
            best = surf;
        }
    }
    if best.is_finite() {
        best
    } else {
        1.5e11
    }
}

/// Prevent `camera_world` from penetrating inside any celestial globe (`1.32 * radius_m`),
/// returning `(clamped_world_pos, arrived_within_warp_drop_zone)`.
pub fn enforce_body_exclusion(
    tree: &OcsFrameTree,
    mut camera_world: WorldPos64,
    regime: ScaleRegime,
) -> (WorldPos64, bool) {
    let specs = bodies_for_regime(regime);
    let mut in_orbital_capture = false;
    for spec in specs {
        if spec.mesh_id == MESH_EARTH_ATMOSPHERE || spec.mesh_id == MESH_STARMAN {
            continue;
        }
        let Some(node) = tree.get(spec.frame_id) else {
            continue;
        };
        let Some(world) = body_world_pos(tree, spec.frame_id, regime) else {
            continue;
        };
        let dx = camera_world.x - world.x;
        let dy = camera_world.y - world.y;
        let dz = camera_world.z - world.z;
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        let min_dist = node.radius_m.max(1_000.0) * 1.32;
        if dist.is_finite() && dist < node.radius_m * 3.8 {
            in_orbital_capture = true;
        }
        if dist.is_finite() && dist < min_dist {
            if dist > 1e-3 {
                let k = min_dist / dist;
                camera_world = WorldPos64::new(world.x + dx * k, world.y + dy * k, world.z + dz * k);
            } else {
                camera_world = WorldPos64::new(world.x, world.y + min_dist * 0.22, world.z + min_dist * 0.975);
            }
        }
    }
    (camera_world, in_orbital_capture)
}

/// Instances at the `earth-solar-orbit` tour stop (y = 12_500_000 m). Not 420 m.
pub fn instances_at_earth_solar_orbit(tree: &OcsFrameTree) -> Vec<CelestialInstance> {
    let (camera, regime) = camera_above_earth(tree, EARTH_SOLAR_ORBIT_ALTITUDE_M);
    instance_celestial_bodies(tree, camera, regime)
}

pub fn orbit_view_has_earth(instances: &[CelestialInstance]) -> bool {
    find_instance(instances, ID_EARTH)
        .map(CelestialInstance::translation_finite)
        .unwrap_or(false)
}

/// LocalEnu horizontal rebase threshold. SPACE-10 must not change this.
pub fn local_enu_rebase_threshold_m() -> f64 {
    DEFAULT_ENU_REBASE_THRESHOLD_M
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> OcsFrameTree {
        OcsFrameTree::default_webizen_cosmos()
    }

    fn assert_finite(inst: &CelestialInstance) {
        assert!(
            inst.translation_finite(),
            "{} translation {:?} scale {} must be finite",
            inst.id,
            inst.translation,
            inst.scale
        );
        assert!(inst.world.x.is_finite() && inst.world.y.is_finite() && inst.world.z.is_finite());
        assert!(!inst.translation.iter().any(|c| c.is_nan()));
        assert!(!inst.scale.is_nan());
    }

    #[test]
    fn camera_at_y_12500000_has_earth_instance_finite_no_nan() {
        let tree = tree();
        let (camera, regime) = camera_above_earth(&tree, 12_500_000.0);
        assert_eq!(
            camera.y - composed_origin_world(&tree, FRAME_EARTH).unwrap().y,
            12_500_000.0
        );
        assert_eq!(regime, ScaleRegime::HeliocentricIcrf);
        let instances = instance_celestial_bodies(&tree, camera, regime);
        let earth = find_instance(&instances, ID_EARTH).expect("Earth instance present");
        assert_finite(earth);
        let atm = find_instance(&instances, ID_EARTH_ATMOSPHERE).expect("atmosphere");
        assert_finite(atm);
        assert_eq!(earth.translation[0], 0.0);
        assert!((earth.translation[1] + 12_500_000.0).abs() < 1.0);
        assert_eq!(earth.translation[2], 0.0);
        assert!(orbit_view_has_earth(&instances));
        assert!(
            !instances.is_empty(),
            "earth-solar-orbit is not a blank navy screen"
        );
    }

    #[test]
    fn earth_solar_orbit_helper_matches_tour_stop_not_option_b() {
        assert_eq!(EARTH_SOLAR_ORBIT_ALTITUDE_M, 12_500_000.0);
        assert_ne!(EARTH_SOLAR_ORBIT_ALTITUDE_M, OPTION_B_TELEPORT_ALTITUDE_M);
        let instances = instances_at_earth_solar_orbit(&tree());
        assert!(orbit_view_has_earth(&instances));
        assert!(find_instance(&instances, ID_EARTH_ATMOSPHERE).is_some());
    }

    #[test]
    fn heliocentric_look_at_moon_sun_starman_distinct_rebased_positions() {
        let tree = tree();
        let earth = composed_origin_world(&tree, FRAME_EARTH).expect("earth");
        let instances = instance_celestial_bodies(&tree, earth, ScaleRegime::HeliocentricIcrf);
        let moon = find_instance(&instances, ID_MOON).expect("Moon");
        let sun = find_instance(&instances, ID_SUN).expect("Sun");
        let starman = find_instance(&instances, ID_STARMAN).expect("Starman");
        assert_finite(moon);
        assert_finite(sun);
        assert_finite(starman);
        let pos = |i: &CelestialInstance| (i.translation[0], i.translation[1], i.translation[2]);
        assert_ne!(pos(moon), pos(sun));
        assert_ne!(pos(moon), pos(starman));
        assert_ne!(pos(sun), pos(starman));
        assert_eq!(moon.usri, USRI_MOON);
        assert_eq!(sun.usri, USRI_SUN);
        assert_eq!(starman.usri, USRI_STARMAN);
        assert_eq!(starman.design_did, DID_STARMAN);
        assert_ne!(starman.design_did, PLAYABLE_CRAFT_DID);
    }

    #[test]
    fn zero_jitter_across_local_enu_planetary_heliocentric() {
        let tree = tree();
        let samples = [
            (100.0, ScaleRegime::LocalEnu),
            (50_000.0, ScaleRegime::PlanetaryWgs84),
            (12_500_000.0, ScaleRegime::HeliocentricIcrf),
        ];
        for (alt, expect_regime) in samples {
            let (camera, regime) = camera_above_earth(&tree, alt);
            assert_eq!(regime, expect_regime);
            let instances = instance_celestial_bodies(&tree, camera, regime);
            if regime == ScaleRegime::LocalEnu {
                assert!(
                    instances.is_empty(),
                    "LocalEnu must not GPU-instance celestial meshes"
                );
                continue;
            }
            let earth = find_instance(&instances, ID_EARTH).expect("Earth");
            assert_finite(earth);

            let step = 0.05;
            let camera_b = WorldPos64::new(camera.x + step, camera.y, camera.z);
            let inst_b = instance_celestial_bodies(&tree, camera_b, regime);
            let earth_b = find_instance(&inst_b, ID_EARTH).expect("Earth after 0.05 m step");
            assert_finite(earth_b);
            let dx = (earth.translation[0] - earth_b.translation[0]).abs();
            assert!(
                (dx as f64 - step).abs() < 1e-4,
                "rebase must preserve a 0.05 m camera step; got dx={dx}"
            );
            if regime == ScaleRegime::HeliocentricIcrf {
                let naive_dx = ((earth.world.x as f32) - (camera.x as f32))
                    - ((earth.world.x as f32) - (camera_b.x as f32));
                assert!(
                    (naive_dx as f64).abs() < 1e-3,
                    "naive f32 world subtract collapses a 0.05 m step at 1 AU (got {naive_dx})"
                );
            }
        }
        assert_eq!(local_enu_rebase_threshold_m(), 500.0);
        let mut enu = FloatingOrigin::for_enu([0.0, 0.0], 500.0);
        assert!(enu.maybe_rebase([499.0, 0.0]).is_none());
        assert!(enu.maybe_rebase([500.0, 0.0]).is_some());
    }

    #[test]
    fn planetary_wgs84_instances_earth_globe_and_atmosphere_only() {
        let tree = tree();
        let (camera, regime) = camera_above_earth(&tree, 50_000.0);
        assert_eq!(regime, ScaleRegime::PlanetaryWgs84);
        let instances = instance_celestial_bodies(&tree, camera, regime);
        assert_eq!(instances.len(), 2);
        assert!(find_instance(&instances, ID_EARTH).is_some());
        assert!(find_instance(&instances, ID_EARTH_ATMOSPHERE).is_some());
        assert!(find_instance(&instances, ID_MOON).is_none());
        assert!(find_instance(&instances, ID_SUN).is_none());
        assert!(find_instance(&instances, ID_STARMAN).is_none());
        let earth = find_instance(&instances, ID_EARTH).unwrap();
        assert_eq!(earth.world, WorldPos64::zero());
        assert!((earth.scale as f64 - 6_371_010.0).abs() < 1.0);
        let atm = find_instance(&instances, ID_EARTH_ATMOSPHERE).unwrap();
        assert_eq!(atm.scale, earth.scale);
        assert!((ATMOSPHERE_AUTHORED_RADIUS - 1.016).abs() < 1e-9);
    }

    #[test]
    fn composed_moon_and_starman_match_horizons_bands() {
        let tree = tree();
        let earth = composed_origin_world(&tree, FRAME_EARTH).unwrap();
        let moon = composed_origin_world(&tree, FRAME_MOON).unwrap();
        let starman = composed_origin_world(&tree, FRAME_STARMAN).unwrap();
        let moon_dist = moon.distance(earth);
        assert!(
            (moon_dist - MOON_MEAN_M).abs() < MOON_BAND_M,
            "Moon distance {moon_dist} m"
        );
        let starman_au = starman.length() / AU_M;
        assert!(
            (0.99..=1.66).contains(&starman_au),
            "Starman heliocentric {starman_au} AU"
        );
    }

    #[test]
    fn celestial_meshes_are_enhancement_not_first_paint() {
        assert_eq!(FIRST_PAINT_FOUR_TUPLE, 24);
        for spec in CELESTIAL_ASSETS {
            assert_eq!(spec.role, ROLE_ENHANCEMENT);
            assert!(is_celestial_or_space_enhancement_url(spec.url));
            assert!(!spec.url.contains(".json"));
            assert!(spec.url.ends_with(".10d"));
            if matches!(spec.instance_id, ID_VENUS | ID_MARS | ID_JUPITER | ID_SATURN) {
                assert!(spec.sha256.is_empty() || spec.sha256.len() == 64);
            } else {
                assert_eq!(spec.sha256.len(), 64);
            }
            assert!(!spec.url.starts_with("data:"));
            assert_ne!(spec.design_did, PLAYABLE_CRAFT_DID);
            assert!(!is_woodland_first_paint_id(spec.mesh_id));
            assert!(!is_woodland_first_paint_id(spec.instance_id));
            let asset = spec.to_scene_asset();
            assert_eq!(asset.id, spec.mesh_id);
            assert_eq!(asset.url, spec.url);
            assert_eq!(asset.sha256, spec.sha256);
            assert!(asset.placements.is_empty());
        }
        assert_eq!(bodies_for_regime(ScaleRegime::LocalEnu).len(), 0);
        assert_eq!(bodies_for_regime(ScaleRegime::PlanetaryWgs84).len(), 2);
        assert_eq!(bodies_for_regime(ScaleRegime::HeliocentricIcrf).len(), 9);
    }

    #[test]
    fn no_tesla_spacex_elon_in_ids() {
        let mut blob = String::new();
        for spec in CELESTIAL_ASSETS {
            blob.push_str(spec.instance_id);
            blob.push_str(spec.mesh_id);
            blob.push_str(spec.design_did);
            blob.push_str(spec.frame_id);
            blob.push_str(spec.usri);
            blob.push_str(spec.url);
        }
        blob.push_str(PLAYABLE_CRAFT_DID);
        let lower = blob.to_ascii_lowercase();
        for banned in ["tesla", "spacex", "elon", "roadster-tesla"] {
            assert!(!lower.contains(banned), "banned token {banned} in {lower}");
        }
        assert!(lower.contains("starman-roadster"));
        assert!(is_celestial_mesh_id(MESH_EARTH));
        assert!(!is_celestial_mesh_id("car-passat-b7--red"));
    }

    #[test]
    fn as_placement_is_camera_relative_identity_rotation() {
        let tree = tree();
        let instances = instances_at_earth_solar_orbit(&tree);
        let earth = find_instance(&instances, ID_EARTH).unwrap();
        let p = earth.as_placement();
        assert_eq!(p.id, ID_EARTH);
        assert_eq!(p.rotation, [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(p.translation[1] as f32, earth.translation[1]);
        assert_eq!(p.scale[0] as f32, earth.scale);
    }

    #[test]
    fn horizon_gpu_placement_projects_along_true_direction_inside_frustum() {
        let tree = tree();
        let instances = instances_at_earth_solar_orbit(&tree);
        for inst in &instances {
            let p = horizon_gpu_placement(inst, EARTH_SOLAR_ORBIT_ALTITUDE_M, ScaleRegime::HeliocentricIcrf);
            let shell_dist = (p.translation[0].powi(2) + p.translation[1].powi(2) + p.translation[2].powi(2)).sqrt();
            assert!(
                (HORIZON_SHELL_MIN_M * 0.80..=HORIZON_SHELL_MAX_M + 1.0).contains(&shell_dist),
                "{} shell distance {shell_dist} outside [{}, {}]",
                inst.id,
                HORIZON_SHELL_MIN_M * 0.80,
                HORIZON_SHELL_MAX_M
            );
            assert!(p.scale[0].is_finite() && p.scale[0] >= 0.5);
            assert!(
                shell_dist + p.scale[0] * ATMOSPHERE_AUTHORED_RADIUS < CELESTIAL_CAMERA_FAR_PLANE_M as f64,
                "{} outer limb {} exceeds 250 km far plane",
                inst.id,
                shell_dist + p.scale[0] * ATMOSPHERE_AUTHORED_RADIUS
            );
            let raw_len = ((inst.translation[0] as f64).powi(2)
                + (inst.translation[1] as f64).powi(2)
                + (inst.translation[2] as f64).powi(2))
            .sqrt();
            if raw_len > 1e-6 {
                let dot = (p.translation[0] / shell_dist) * (inst.translation[0] as f64 / raw_len)
                    + (p.translation[1] / shell_dist) * (inst.translation[1] as f64 / raw_len)
                    + (p.translation[2] / shell_dist) * (inst.translation[2] as f64 / raw_len);
                assert!(dot > 0.999, "{} direction drifted: dot={dot}", inst.id);
            }
        }
    }

    #[test]
    fn chase_space_camera_world_places_earth_ahead_along_minus_z() {
        let tree = tree();
        let (cam, regime) =
            chase_space_camera_world(&tree, [0.0, EARTH_SOLAR_ORBIT_ALTITUDE_M, 0.0], EARTH_SOLAR_ORBIT_ALTITUDE_M);
        assert_eq!(regime, ScaleRegime::HeliocentricIcrf);
        let instances = instance_celestial_bodies(&tree, cam, regime);
        let earth = find_instance(&instances, ID_EARTH).expect("Earth");
        assert!(earth.translation[2] < -10_000_000.0);
        assert!(earth.translation[1] < -2_000_000.0);
        assert!(earth.translation[0].abs() < 1.0);
    }

    #[test]
    fn sidereal_spin_and_planet_close_approach_scale() {
        let saturn_q0 = sidereal_spin_quat(MESH_SATURN, 0.0);
        assert!(saturn_q0[0].abs() > 0.2, "Saturn 26.73 deg obliquity tilt present at t=0");
        let len = (saturn_q0[0].powi(2) + saturn_q0[1].powi(2) + saturn_q0[2].powi(2) + saturn_q0[3].powi(2)).sqrt();
        assert!((len - 1.0).abs() < 1e-9);
        assert!(sidereal_spin_quat(MESH_VENUS, 10.0)[1] < 0.0, "Venus retrograde spin");
        assert_eq!(sidereal_spin_quat(MESH_STARMAN, 42.0), [0.0, 0.0, 0.0, 1.0]);

        let far_inst = CelestialInstance {
            id: ID_SATURN,
            mesh_id: MESH_SATURN,
            design_did: DID_SATURN,
            frame_id: FRAME_SATURN,
            usri: USRI_SATURN,
            translation: [1.3e12, 0.0, 0.0],
            scale: 58_232_000.0,
            radius_m: 58_232_000.0,
            world: WorldPos64::new(1.3e12, 0.0, 0.0),
        };
        let far_p = horizon_gpu_placement_with_spin(&far_inst, EARTH_SOLAR_ORBIT_ALTITUDE_M, ScaleRegime::HeliocentricIcrf, 10.0);
        assert!((far_p.scale[0] - 2_025.0).abs() < 1e-6);

        let close_inst = CelestialInstance {
            translation: [58_232_000.0 * 3.0, 0.0, 0.0],
            ..far_inst
        };
        let close_p = horizon_gpu_placement_with_spin(&close_inst, EARTH_SOLAR_ORBIT_ALTITUDE_M, ScaleRegime::HeliocentricIcrf, 10.0);
        assert!(close_p.scale[0] > 7_500.0 && close_p.scale[0] <= 9_300.0);
    }

    #[test]
    fn ascending_through_10km_ramps_far_plane_and_avoids_250km_clipping() {
        assert_eq!(recommended_camera_far_plane_m(100.0), LOCAL_ENU_CAMERA_FAR_PLANE_M);
        let mid_fp = recommended_camera_far_plane_m(7_000.0);
        assert!(mid_fp > LOCAL_ENU_CAMERA_FAR_PLANE_M && mid_fp < CELESTIAL_CAMERA_FAR_PLANE_M);
        // Full 250 km far plane is open prior to the 10 km PlanetaryWgs84 boundary:
        assert_eq!(recommended_camera_far_plane_m(9_600.0), CELESTIAL_CAMERA_FAR_PLANE_M);
        assert_eq!(recommended_camera_far_plane_m(10_000.0), CELESTIAL_CAMERA_FAR_PLANE_M);

        let tree = tree();
        let mut prev_alpha = -1.0;
        for alt in [7_500.0, 9_000.0, 10_000.0, 12_000.0, 16_000.0, 50_000.0] {
            let alpha = celestial_transition_alpha(alt);
            assert!(alpha >= prev_alpha);
            prev_alpha = alpha;
            if alt >= 10_000.0 {
                let (cam, regime) = chase_space_camera_world(&tree, [0.0, alt, 0.0], alt);
                let insts = instance_celestial_bodies(&tree, cam, regime);
                let earth = find_instance(&insts, ID_EARTH).unwrap();
                let p = horizon_gpu_placement_with_spin(earth, alt, regime, 0.0);
                let d = (p.translation[0].powi(2) + p.translation[1].powi(2) + p.translation[2].powi(2)).sqrt();
                assert!(d - p.scale[0] * ATMOSPHERE_AUTHORED_RADIUS > 250.0, "no near-plane clip at {alt} m");
                assert!(
                    d + p.scale[0] * ATMOSPHERE_AUTHORED_RADIUS < CELESTIAL_CAMERA_FAR_PLANE_M as f64,
                    "no 250 km far-plane clip at {alt} m"
                );
            }
        }
    }

    #[test]
    fn recommended_camera_near_far_maintains_depth_ratio_and_covers_earth_moon_500m_km() {
        assert_eq!(recommended_camera_near_far_m(0.0), (0.05, 35_000.0));
        assert_eq!(recommended_camera_near_far_m(1_500.0), (0.05, 35_000.0));
        assert_eq!(recommended_camera_near_far_m(10_000.0), (2.0, 250_000.0));
        assert_eq!(recommended_camera_near_far_m(250_000.0), (120.0, 250_000_000.0));
        assert_eq!(recommended_camera_near_far_m(250_001.0), (250.0, 500_000_000.0));
        assert_eq!(
            recommended_camera_near_far_m(EARTH_SOLAR_ORBIT_ALTITUDE_M),
            (250.0, 500_000_000.0)
        );

        // Verify strict monotonicity and `far / near <= 2.5e6` across all intermediate altitudes:
        let mut prev_near = 0.0_f32;
        let mut prev_far = 0.0_f32;
        for alt in [
            0.0, 500.0, 1_500.0, 2_500.0, 5_000.0, 8_500.0, 10_000.0, 15_000.0, 35_000.0,
            80_000.0, 160_000.0, 250_000.0, 300_000.0, 12_500_000.0,
        ] {
            let (near, far) = recommended_camera_near_far_m(alt);
            assert!(near >= prev_near, "near plane decreased at {alt}: {near} < {prev_near}");
            assert!(far >= prev_far, "far plane decreased at {alt}: {far} < {prev_far}");
            let ratio = (far as f64) / (near as f64);
            assert!(
                ratio <= 2.5e6,
                "depth ratio far/near = {ratio:.1} exceeds 2.5e6 at altitude {alt} m"
            );
            prev_near = near;
            prev_far = far;
        }
        // True metric Earth radius (6,371 km) + Moon orbit (384,400 km) fits inside 500,000 km:
        assert!(500_000_000.0_f64 > MOON_MEAN_M + 6_371_010.0 * 2.0);
    }

    #[test]
    fn cold_boot_wgs84_globe_synthesizes_finite_closed_mesh() {
        let globe = synthesize_cold_boot_globe_mesh(16, 32, 1.0, 1.0 / 298.257_223_563);
        assert_eq!(globe.positions.len(), 17 * 33);
        assert_eq!(globe.normals.len(), globe.positions.len());
        assert_eq!(globe.uvs.len(), globe.positions.len());
        assert_eq!(globe.indices.len(), 16 * 32 * 6);
        assert!(globe.positions.iter().all(|p| p.iter().all(|c| c.is_finite())));
        assert!(globe.normals.iter().all(|n| {
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            (len - 1.0).abs() < 1e-4
        }));
    }

    fn is_woodland_first_paint_id(id: &str) -> bool {
        id.starts_with("car-passat-b7--")
            || id.starts_with("vintage-windup-camper--")
            || id.starts_with("field-studio-operator-")
            || id.starts_with("solar-array-")
            || id.starts_with("starlink-mini--")
            || id.starts_with("canopy--")
            || id.starts_with("tidal-vessel--")
            || id == "habitat-terrain"
    }
}
