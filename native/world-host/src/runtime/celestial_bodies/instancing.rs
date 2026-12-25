//! Per-frame celestial instancing, camera rebase, and orbital exclusion queries.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::catalog::{
    bodies_for_regime, CelestialAssetSpec, FRAME_EARTH, ID_EARTH, MESH_EARTH_ATMOSPHERE,
    MESH_STARMAN,
};
use super::placement::EARTH_SOLAR_ORBIT_ALTITUDE_M;
use crate::runtime::instances::Placement;
use crate::runtime::ocs_frames::{
    rebase_to_camera_f32, select_regime_for_altitude_m, FloatingOrigin, OcsFrameTree, ScaleRegime,
    WorldPos64, DEFAULT_ENU_REBASE_THRESHOLD_M,
};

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
