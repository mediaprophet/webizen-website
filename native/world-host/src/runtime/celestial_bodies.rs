//! Celestial GPU instances and floating-origin rebase (SPACE-10, NAV-04 Option A).
//!
//! When `ScaleRegime != LocalEnu`, instance Earth (+ atmosphere), and at
//! HeliocentricIcrf also Moon, Sun, and the Starman exhibit, at
//! `rebase_to_camera_f32(composed origin)` scaled by `OcsFrameNode.radius_m`.
//! LocalEnu emits nothing so the 500 m ENU rebase is unchanged.
//!
//! Integrator: `mod celestial_bodies;` in `runtime.rs`. Celestial `.10d` are
//! Enhancement files under `/production/space-camp/`. They Range in when
//! `ScaleRegime != LocalEnu` (`play.rs` + `dynamic_world::fetch_and_mount_dynamic_mesh`).
//! Do not fetch them at woodland boot. Do not compile them into wasm.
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

pub const URL_EARTH: &str = "/production/space-camp/celestial-earth.10d";
pub const URL_EARTH_ATMOSPHERE: &str = "/production/space-camp/celestial-earth-atmosphere.10d";
pub const URL_MOON: &str = "/production/space-camp/celestial-moon.10d";
pub const URL_SUN: &str = "/production/space-camp/celestial-sun.10d";
pub const URL_STARMAN: &str = "/production/space-camp/starman-roadster-exhibit.10d";
pub const URL_VENUS: &str = "/production/space-camp/celestial-venus.10d";
pub const URL_MARS: &str = "/production/space-camp/celestial-mars.10d";
pub const URL_JUPITER: &str = "/production/space-camp/celestial-jupiter.10d";
pub const URL_SATURN: &str = "/production/space-camp/celestial-saturn.10d";

/// Atmosphere shell is a second mesh with vertices at radius 1.016.
pub const ATMOSPHERE_AUTHORED_RADIUS: f64 = 1.016;
/// Globes are authored at radius 1; host scale is `OcsFrameNode.radius_m`.
pub const GLOBE_AUTHORED_RADIUS: f64 = 1.0;
/// Portal orbit zoom / far plane cannot hold a 6 371 km globe (`CAMERA_MAX_ZOOM` 5 km,
/// `CAMERA_FAR_PLANE` 15 km). GPU instances use this visual orbit instead; HUD keeps
/// true altitude and USRI.
pub const VISUAL_ORBIT_ZOOM: f32 = 3_600.0;

/// `earth-solar-orbit` tour stop camera altitude. Option B (420 m) is rejected.
pub const EARTH_SOLAR_ORBIT_ALTITUDE_M: f64 = 12_500_000.0;
pub const OPTION_B_TELEPORT_ALTITUDE_M: f64 = 420.0;

/// Woodland first-paint four-tuple length. Celestial meshes are Enhancement.
pub const FIRST_PAINT_FOUR_TUPLE: usize = 24;

pub const ROLE_ENHANCEMENT: &str = "Enhancement";
pub const STATIC_PREFIX: &str = "/production/space-camp/";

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
        sha256: "bb30379966a4e60a260c44a3e77591385ab3c4791261054fac6f5e0533898a3e",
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
        sha256: "e175464504f27ad5980b0b608ab1f25d30fd942939faca5a0ccbb670042f27af",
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
        sha256: "572cde9e61fe840c6f71553a72766830bdf7f34a87869179949fca92df68748c",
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
        sha256: "e56a3049688f6e322b4ac3cd7966141f79095623554c1a0a4f61276b3f14b41a",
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
        sha256: "72f78ad520ab7c62c069d1fd5f5667f6be2610d572efbb19ffb7dd8d42d5f356",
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
        sha256: "751f960b40b74ad4d539397d13c398283f676a71b663231276314ac7d0ec859b",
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
        sha256: "49c1bd23878e0d59075cb2f55df828c52db3eb34a9c0688ca8b11074c0cf271b",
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
        sha256: "6e5ba01cd7686026c5219b1f54818ab4cac973dccfae6aca9d9c451517aa9f9c",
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

/// Visual GPU scale so a unit globe fills the portal far plane. True radius stays on HUD.
pub fn visual_earth_radius_m(altitude_m: f64) -> f32 {
    let t = ((altitude_m - 10_000.0) / 12_490_000.0).clamp(0.0, 1.0) as f32;
    let ratio = 0.30 * (1.0 - t) + 0.16 * t;
    VISUAL_ORBIT_ZOOM * ratio
}

/// Portal placement for a celestial mesh inside the 15 km far plane.
pub fn visual_gpu_placement(mesh_id: &str, altitude_m: f64, regime: ScaleRegime) -> Placement {
    let earth_r = visual_earth_radius_m(altitude_m) as f64;
    let (translation, scale) = match mesh_id {
        MESH_EARTH | MESH_EARTH_ATMOSPHERE => ([0.0, 0.0, 0.0], earth_r),
        MESH_MOON => ([earth_r * 3.1, earth_r * 0.15, 0.0], earth_r * 0.27),
        MESH_SUN => ([-earth_r * 4.6, earth_r * 1.1, -earth_r * 1.8], earth_r * 1.6),
        MESH_STARMAN => ([earth_r * 1.35, earth_r * 0.12, earth_r * 0.55], 12.0),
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
    let r = radius_m.max(1.0);
    let ratio = dist_m / r;
    if ratio >= 15.0 || !ratio.is_finite() {
        return far_scale;
    }
    let close_t = ((15.0 - ratio) / 13.0).clamp(0.0, 1.0);
    let smooth = close_t * close_t * (3.0 - 2.0 * close_t);
    far_scale + smooth * (620.0 - far_scale)
}

/// Angular-horizon portal placement using the true `f64` rebased direction vector
/// `inst.translation` from [`instance_celestial_bodies`], projecting each body onto a
/// safe shell `[1_200.0, 5_400.0] m` inside the 15 000 m frustum with readable angular scale.
pub fn horizon_gpu_placement(
    inst: &CelestialInstance,
    altitude_m: f64,
    regime: ScaleRegime,
) -> Placement {
    horizon_gpu_placement_with_spin(inst, altitude_m, regime, 0.0)
}

/// Angular-horizon portal placement with distance-aware planetary scaling and sidereal spin.
pub fn horizon_gpu_placement_with_spin(
    inst: &CelestialInstance,
    altitude_m: f64,
    regime: ScaleRegime,
    sim_seconds: f64,
) -> Placement {
    const SHELL_MIN_M: f64 = 1_200.0;
    const SHELL_MAX_M: f64 = 5_400.0;
    let tx = inst.translation[0] as f64;
    let ty = inst.translation[1] as f64;
    let tz = inst.translation[2] as f64;
    let dist_m = (tx * tx + ty * ty + tz * tz).sqrt();
    let dir = if dist_m.is_finite() && dist_m > 1e-6 {
        [tx / dist_m, ty / dist_m, tz / dist_m]
    } else {
        [0.0, -1.0, 0.0]
    };

    let log_d = dist_m.max(10_000.0).log10();
    let t = ((log_d - 4.0) / (12.0 - 4.0)).clamp(0.0, 1.0);
    let shell_dist = SHELL_MIN_M + t * (SHELL_MAX_M - SHELL_MIN_M);
    let translation = [
        dir[0] * shell_dist,
        dir[1] * shell_dist,
        dir[2] * shell_dist,
    ];

    let earth_r = (visual_earth_radius_m(altitude_m) as f64).clamp(520.0, 760.0);
    let raw_scale = match inst.mesh_id {
        MESH_EARTH | MESH_EARTH_ATMOSPHERE => {
            if dist_m <= inst.radius_m * 4.0 {
                earth_r
            } else {
                let far = planet_horizon_scale(65.0, inst.radius_m, dist_m);
                let u = ((dist_m / inst.radius_m.max(1.0) - 4.0) / 11.0).clamp(0.0, 1.0);
                earth_r + u * (far - earth_r)
            }
        }
        MESH_MOON => planet_horizon_scale(240.0, inst.radius_m, dist_m),
        MESH_VENUS => planet_horizon_scale(55.0, inst.radius_m, dist_m),
        MESH_MARS => planet_horizon_scale(65.0, inst.radius_m, dist_m),
        MESH_JUPITER => planet_horizon_scale(155.0, inst.radius_m, dist_m),
        MESH_SATURN => planet_horizon_scale(135.0, inst.radius_m, dist_m),
        MESH_SUN => planet_horizon_scale(680.0, inst.radius_m, dist_m).max(420.0),
        MESH_STARMAN => planet_horizon_scale(8.0, 2_500.0, dist_m).min(28.0),
        _ => {
            let ang = (inst.radius_m / dist_m.max(inst.radius_m * 1.25)).clamp(0.02, 0.35);
            (shell_dist * ang).clamp(12.0, earth_r)
        }
    };
    let scale = if regime == ScaleRegime::PlanetaryWgs84
        && inst.mesh_id != MESH_EARTH
        && inst.mesh_id != MESH_EARTH_ATMOSPHERE
    {
        0.01
    } else {
        raw_scale.max(0.5)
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
            assert!(spec.url.starts_with(STATIC_PREFIX));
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
                (1_200.0..=8_500.0).contains(&shell_dist),
                "{} shell distance {shell_dist} outside [1200, 8500]",
                inst.id
            );
            assert!(p.scale[0].is_finite() && p.scale[0] >= 0.5);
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
        assert!((far_p.scale[0] - 135.0).abs() < 1e-6);

        let close_inst = CelestialInstance {
            translation: [58_232_000.0 * 3.0, 0.0, 0.0],
            ..far_inst
        };
        let close_p = horizon_gpu_placement_with_spin(&close_inst, EARTH_SOLAR_ORBIT_ALTITUDE_M, ScaleRegime::HeliocentricIcrf, 10.0);
        assert!(close_p.scale[0] > 500.0 && close_p.scale[0] <= 620.0);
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
