// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Per-frame true-scale celestial instancing, camera rebase, real Meeus/VSOP87/ELP2000-82
//! Julian-date ephemeris propagation across all 14+ Solar System bodies, and exclusion queries.

use super::catalog::{
    bodies_for_regime, CelestialAssetSpec, FRAME_EARTH, ID_EARTH, MESH_EARTH_ATMOSPHERE,
    MESH_STARMAN,
};
use super::ephemeris::{epoch_tdb_to_jd, propagate_body_icrf_m};
use super::placement::EARTH_SOLAR_ORBIT_ALTITUDE_M;
use crate::runtime::instances::Placement;
use crate::runtime::ocs_frames::{
    rebase_to_camera_f32, select_regime_for_altitude_m, FloatingOrigin, OcsFrameTree, ScaleRegime,
    WorldPos64, DEFAULT_ENU_REBASE_THRESHOLD_M,
};

/// GPU instance of a celestial mesh: f64 world, camera-relative f32 translation, true physical radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CelestialInstance {
    pub id: &'static str,
    pub mesh_id: &'static str,
    pub design_did: &'static str,
    pub frame_id: &'static str,
    pub usri: &'static str,
    /// Camera-relative render translation (`rebase_to_camera_f32`).
    pub translation: [f32; 3],
    /// Uniform GPU scale. Globes & atmosphere: true physical `radius_m`; Starman: `1.0`.
    pub scale: f32,
    pub radius_m: f64,
    pub world: WorldPos64,
}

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
/// `PlanetaryWgs84` uses ECEF Earth-centred `(0,0,0)`. `HeliocentricIcrf` / `GalacticCosmos`
/// compose parent chains so Moon sits beside Earth, not at the Sun.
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

fn body_world_pos_with_ephemeris(
    tree: &OcsFrameTree,
    spec: &CelestialAssetSpec,
    regime: ScaleRegime,
    jd_ut: f64,
    prefer_ephemeris: bool,
) -> Option<(WorldPos64, f64)> {
    let radius_m = tree
        .get(spec.frame_id)
        .map(|n| n.radius_m)
        .unwrap_or(spec.default_radius_m);
    match regime {
        ScaleRegime::LocalEnu => None,
        ScaleRegime::PlanetaryWgs84 => {
            if spec.frame_id == FRAME_EARTH {
                Some((WorldPos64::zero(), radius_m))
            } else {
                None
            }
        }
        ScaleRegime::HeliocentricIcrf | ScaleRegime::GalacticCosmos => {
            if prefer_ephemeris {
                if let Some(body) = spec.ephemeris_body {
                    let p = propagate_body_icrf_m(body, jd_ut);
                    if p.iter().all(|c| c.is_finite()) {
                        return Some((WorldPos64::new(p[0], p[1], p[2]), radius_m));
                    }
                }
            }
            if let Some(world) = composed_origin_world(tree, spec.frame_id) {
                return Some((world, radius_m));
            }
            let body = spec.ephemeris_body?;
            let p = propagate_body_icrf_m(body, jd_ut);
            if p.iter().all(|c| c.is_finite()) {
                Some((WorldPos64::new(p[0], p[1], p[2]), radius_m))
            } else {
                None
            }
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
    jd_ut: f64,
    prefer_ephemeris: bool,
) -> Option<CelestialInstance> {
    let (world, radius_m) =
        body_world_pos_with_ephemeris(tree, spec, regime, jd_ut, prefer_ephemeris)?;
    let translation = rebase_to_camera_f32(world, origin);
    if !translation.iter().all(|c| c.is_finite()) {
        return None;
    }
    let scale = gpu_scale(spec, radius_m);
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
        radius_m,
        world,
    })
}

/// Per-frame true-scale GPU instances. Empty in `LocalEnu`. Uses `tree` node vectors where present
/// and falls back to real Meeus/VSOP87/ELP2000-82 ephemeris at `tree.epoch_tdb` for all 14+ bodies.
pub fn instance_celestial_bodies(
    tree: &OcsFrameTree,
    camera_world: WorldPos64,
    regime: ScaleRegime,
) -> Vec<CelestialInstance> {
    let specs = bodies_for_regime(regime);
    if specs.is_empty() {
        return Vec::new();
    }
    let jd_ut = epoch_tdb_to_jd(&tree.epoch_tdb);
    let origin = FloatingOrigin::new(camera_world, regime);
    let mut out = Vec::with_capacity(specs.len());
    for spec in specs {
        if let Some(inst) = emit_body(tree, &origin, regime, spec, jd_ut, false) {
            out.push(inst);
        }
    }
    out
}

/// Per-frame true-scale GPU instances propagated dynamically at Julian Date `jd_ut` (UT) via
/// real Meeus/VSOP87/ELP2000-82 + Standish/JPL Keplerian elements for all 14 Solar System bodies.
pub fn instance_celestial_bodies_at_jd(
    tree: &OcsFrameTree,
    camera_world: WorldPos64,
    regime: ScaleRegime,
    jd_ut: f64,
) -> Vec<CelestialInstance> {
    let specs = bodies_for_regime(regime);
    if specs.is_empty() {
        return Vec::new();
    }
    let origin = FloatingOrigin::new(camera_world, regime);
    let mut out = Vec::with_capacity(specs.len());
    for spec in specs {
        if let Some(inst) = emit_body(tree, &origin, regime, spec, jd_ut, true) {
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

/// Free 3rd-person Chase Camera world position anchored in `+Z`/`+Y` relative to Earth.
pub fn chase_space_camera_world(
    tree: &OcsFrameTree,
    core_pos: [f64; 3],
    altitude_m: f64,
) -> (WorldPos64, ScaleRegime) {
    let alt = altitude_m.max(0.0);
    let regime = select_regime_for_altitude_m(alt);
    let r_geocentric = super::ephemeris::EARTH_MEAN_RADIUS_M + alt;
    let camera = match regime {
        ScaleRegime::LocalEnu => WorldPos64::new(core_pos[0], alt, core_pos[2]),
        ScaleRegime::PlanetaryWgs84 => WorldPos64::new(core_pos[0], r_geocentric, core_pos[2]),
        ScaleRegime::HeliocentricIcrf | ScaleRegime::GalacticCosmos => {
            let earth = composed_origin_world(tree, FRAME_EARTH).unwrap_or_else(WorldPos64::zero);
            WorldPos64::new(
                earth.x + core_pos[0] * 100.0,
                earth.y + r_geocentric * 0.22,
                earth.z + r_geocentric * 0.975 + core_pos[2] * 100.0,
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
    let jd_ut = epoch_tdb_to_jd(&tree.epoch_tdb);
    let mut best = f64::INFINITY;
    for spec in specs {
        if spec.mesh_id == MESH_EARTH_ATMOSPHERE {
            continue;
        }
        let Some((world, radius_m)) =
            body_world_pos_with_ephemeris(tree, spec, regime, jd_ut, false)
        else {
            continue;
        };
        let dist = camera_world.distance(world);
        let surf = (dist - radius_m * 1.32).max(0.0);
        if surf < best {
            best = surf;
        }
    }
    if best.is_finite() { best } else { 1.5e11 }
}

/// Prevent `camera_world` from penetrating inside any celestial globe (`1.32 * radius_m`),
/// returning `(clamped_world_pos, arrived_within_warp_drop_zone)`.
pub fn enforce_body_exclusion(
    tree: &OcsFrameTree,
    mut camera_world: WorldPos64,
    regime: ScaleRegime,
) -> (WorldPos64, bool) {
    let specs = bodies_for_regime(regime);
    let jd_ut = epoch_tdb_to_jd(&tree.epoch_tdb);
    let mut in_orbital_capture = false;
    for spec in specs {
        if spec.mesh_id == MESH_EARTH_ATMOSPHERE || spec.mesh_id == MESH_STARMAN {
            continue;
        }
        let Some((world, radius_m)) =
            body_world_pos_with_ephemeris(tree, spec, regime, jd_ut, false)
        else {
            continue;
        };
        let dx = camera_world.x - world.x;
        let dy = camera_world.y - world.y;
        let dz = camera_world.z - world.z;
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        let min_dist = radius_m.max(1_000.0) * 1.32;
        if dist.is_finite() && dist < radius_m * 3.8 {
            in_orbital_capture = true;
        }
        if dist.is_finite() && dist < min_dist {
            if dist > 1.0e-3 {
                let k = min_dist / dist;
                camera_world = WorldPos64::new(world.x + dx * k, world.y + dy * k, world.z + dz * k);
            } else {
                camera_world =
                    WorldPos64::new(world.x, world.y + min_dist * 0.22, world.z + min_dist * 0.975);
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
