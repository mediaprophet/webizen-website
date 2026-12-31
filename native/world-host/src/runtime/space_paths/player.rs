// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Charted path types, `PathPlayer` FlyGlide step driver, and USRI node resolution
//! operating strictly in split-precision [`OcsGalacticPose64`] coordinates.

use super::q42_loader::load_paths;
use crate::runtime::knowledge::QuinIndex;
use crate::runtime::locomotion::{fly_speed_mps, LocomotionCore, MovementMode};
use crate::runtime::ocs_frames::{
    node_galactic_pose, reconcile_core_and_space_pose, select_regime_with_hysteresis,
    split_f64_to_cell_residual, FloatingOrigin, OcsFrameNode, OcsFrameTree, OcsGalacticPose64,
    ScaleRegime, DEFAULT_POSE_CELL_SIZE_M, HYSTERESIS_BAND_FRACTION, LOCAL_TO_PLANETARY_M,
};

pub const VOLUME_URL: &str = "/data/ewm/space-camp/space-paths.q42";
pub const SCHEMA: &str = "webizen.charted-path/v1";
#[cfg(test)]
pub const PLAYABLE_CRAFT: &str = "did:q42:design:ocs_star_taxi";
pub const INDEX_IRI: &str = "https://webizen.au/space-camp/space-paths";
const VIEW_XZ_M: f64 = 1.0e6;
/// Monotonic departure ascent clearance stages (m AGL) before orbital insertion.
const LOCAL_ASCENT_STAGES_M: [f64; 3] = [50.0, 500.0, 3_500.0];
/// Minimum heliocentric orbital gate altitude (`12,500 km`).
const ORBITAL_GATE_ALTITUDE_M: f64 = 12_500_000.0;

#[derive(Clone, Debug)]
pub struct Waypoint {
    #[allow(dead_code)]
    pub id: String,
    #[allow(dead_code)]
    pub seq: u32,
    pub frame: String,
    pub frame_id: String,
    pub usri: String,
    pub regime: ScaleRegime,
    pub altitude_m: f64,
    pub card_token: String,
    pub enu: Option<[f64; 3]>,
    /// Optional lossless split-precision Galactic pose (`i64` coarse cell + sub-mm residual).
    pub galactic_pose: Option<OcsGalacticPose64>,
}

#[derive(Clone, Debug)]
pub struct ChartedPath {
    pub id: String,
    pub label: String,
    pub copilot_line: String,
    pub waypoints: Vec<Waypoint>,
}

#[derive(Clone, Debug)]
pub struct PathPickerEntry {
    pub id: String,
    pub label: String,
    #[allow(dead_code)]
    pub card: String,
    #[allow(dead_code)]
    pub copilot_line: String,
}

#[derive(Clone, Debug)]
pub struct PathPlayer {
    paths: Vec<ChartedPath>,
    selected: Option<usize>,
    waypoint_index: usize,
    ascent_stage: usize,
}

impl PathPlayer {
    pub fn from_paths(paths: Vec<ChartedPath>) -> Result<Self, String> {
        if paths.is_empty() {
            return Err("Charted path volume has no paths".into());
        }
        for path in &paths {
            if path.id.is_empty() || path.waypoints.len() < 2 {
                return Err("Each charted path needs an id and at least two waypoints".into());
            }
            if path
                .copilot_line
                .chars()
                .any(|c| c.is_control() && c != '\n' && c != '\t')
            {
                return Err("Copilot lines must not contain control characters".into());
            }
        }
        Ok(Self {
            paths,
            selected: None,
            waypoint_index: 0,
            ascent_stage: 0,
        })
    }

    pub fn from_index(index: &QuinIndex) -> Result<Self, String> {
        Self::from_paths(load_paths(index)?)
    }

    #[cfg(test)]
    pub fn path_ids(&self) -> Vec<&str> {
        self.paths.iter().map(|p| p.id.as_str()).collect()
    }

    pub fn paths(&self) -> &[ChartedPath] {
        &self.paths
    }

    pub fn picker_entries(&self) -> Vec<PathPickerEntry> {
        self.paths
            .iter()
            .map(|p| PathPickerEntry {
                id: p.id.clone(),
                label: p.label.clone(),
                card: path_card(p),
                copilot_line: p.copilot_line.clone(),
            })
            .collect()
    }

    pub fn select(&mut self, id: &str) -> Result<&ChartedPath, String> {
        let idx = self
            .paths
            .iter()
            .position(|p| p.id == id)
            .ok_or_else(|| format!("Unknown charted path {id}"))?;
        self.selected = Some(idx);
        self.waypoint_index = 0;
        self.ascent_stage = 0;
        Ok(&self.paths[idx])
    }

    pub fn clear(&mut self) {
        self.selected = None;
        self.waypoint_index = 0;
        self.ascent_stage = 0;
    }

    pub fn selected_id(&self) -> Option<&str> {
        self.selected.map(|i| self.paths[i].id.as_str())
    }

    pub fn selected_path(&self) -> Option<&ChartedPath> {
        self.selected.map(|i| &self.paths[i])
    }

    pub fn copilot_line(&self) -> Option<&str> {
        self.selected_path().map(|p| p.copilot_line.as_str())
    }

    #[cfg(test)]
    pub fn copilot_line_for(&self, id: &str) -> Option<&str> {
        self.paths
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.copilot_line.as_str())
    }

    #[cfg(test)]
    pub fn path_card_ascii(&self) -> String {
        self.selected_path().map(path_card).unwrap_or_default()
    }

    pub fn current_waypoint(&self) -> Option<&Waypoint> {
        let path = self.selected_path()?;
        path.waypoints.get(self.waypoint_index)
    }

    pub fn waypoint_index(&self) -> usize {
        self.waypoint_index
    }

    pub fn is_guiding(&self) -> bool {
        self.selected.is_some()
    }

    #[cfg(test)]
    pub fn free_fly_available(&self) -> bool {
        true
    }

    /// Step FlyGlide toward the next USRI waypoint using OcsFrameTree origins.
    /// Manual WASD / arrows / joystick skip the auto-step so the path is an option, not a lock.
    pub fn step_flyglide(
        &mut self,
        core: &mut LocomotionCore,
        tree: &OcsFrameTree,
        dt_s: f64,
    ) -> bool {
        if core.mode != MovementMode::FlyGlide || self.selected.is_none() {
            return false;
        }
        if has_manual_fly_input(core) {
            return false;
        }
        let dt = if dt_s.is_finite() {
            dt_s.max(0.0)
        } else {
            return false;
        };
        if dt == 0.0 {
            return false;
        }
        let Some(wp) = self.current_waypoint().cloned() else {
            return false;
        };
        let is_orbital_ascent = self
            .selected_path()
            .map(|p| p.waypoints.iter().any(|w| w.regime != ScaleRegime::LocalEnu))
            .unwrap_or(false);

        let target = if is_orbital_ascent && wp.regime == ScaleRegime::LocalEnu {
            let ground = core.ground_y();
            while self.ascent_stage < LOCAL_ASCENT_STAGES_M.len()
                && core.pos[1] >= ground + LOCAL_ASCENT_STAGES_M[self.ascent_stage] - 1.0
            {
                self.ascent_stage += 1;
            }
            if self.ascent_stage >= LOCAL_ASCENT_STAGES_M.len() {
                self.advance();
                core.regime = select_regime_with_hysteresis(core.regime, core.altitude_m());
                return true;
            }
            [
                core.pos[0],
                (ground + LOCAL_ASCENT_STAGES_M[self.ascent_stage]).max(core.pos[1]),
                core.pos[2],
            ]
        } else {
            let Some(mut t) = waypoint_target(&wp, tree, core.pos) else {
                return false;
            };
            if is_orbital_ascent {
                t[1] = t[1].max(core.pos[1]);
            }
            t
        };

        let dx = target[0] - core.pos[0];
        let dy = target[1] - core.pos[1];
        let dz = target[2] - core.pos[2];
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        if !dist.is_finite() {
            return false;
        }
        let stage_arrival = if is_orbital_ascent && wp.regime == ScaleRegime::LocalEnu {
            1.0
        } else {
            arrival_m(&wp)
        };
        if dist <= stage_arrival {
            if is_orbital_ascent && wp.regime == ScaleRegime::LocalEnu {
                self.ascent_stage += 1;
                if self.ascent_stage >= LOCAL_ASCENT_STAGES_M.len() {
                    self.advance();
                }
            } else {
                self.advance();
            }
            core.regime = select_regime_with_hysteresis(core.regime, core.altitude_m());
            return true;
        }
        let speed = fly_speed_mps(core.altitude_m(), false);
        let step = (speed * dt).min(dist);
        let inv = step / dist;
        core.pos[0] += dx * inv;
        core.pos[1] += dy * inv;
        core.pos[2] += dz * inv;
        core.eye_y = core.pos[1];
        core.last_speed_mps = speed;
        let horiz = (dx * dx + dz * dz).sqrt();
        if horiz > 1e-4 {
            core.yaw = (-dx).atan2(-dz) as f32;
        }
        if dy > 0.0 {
            let climb_pitch = -(dy.atan2(horiz.max(1.0)) as f32).clamp(0.0, 0.65);
            let blend = (1.0 - (-dt * 4.0).exp()) as f32;
            core.pitch += (climb_pitch - core.pitch) * blend;
        }
        core.regime = select_regime_with_hysteresis(core.regime, core.altitude_m());
        true
    }

    /// Step FlyGlide strictly in split-precision [`OcsGalacticPose64`] coordinates,
    /// reconciling `core.pos` and `origin.pose` atomically across all 6 regimes.
    pub fn step_flyglide_pose(
        &mut self,
        core: &mut LocomotionCore,
        origin: &mut FloatingOrigin,
        tree: &OcsFrameTree,
        dt_s: f64,
    ) -> bool {
        if core.mode != MovementMode::FlyGlide || self.selected.is_none() || has_manual_fly_input(core) {
            return false;
        }
        let dt = if dt_s.is_finite() && dt_s > 0.0 { dt_s } else { return false };
        let Some(wp) = self.current_waypoint().cloned() else { return false };
        let Some(target_pose) = waypoint_target_pose(&wp, tree, &origin.pose) else {
            return false;
        };
        let rel = target_pose.relative_to_m(&origin.pose);
        let dist = (rel[0] * rel[0] + rel[1] * rel[1] + rel[2] * rel[2]).sqrt();
        if !dist.is_finite() {
            return false;
        }
        if dist <= arrival_m(&wp) {
            self.advance();
            let mut unused_space = [0.0; 3];
            reconcile_core_and_space_pose(origin, origin.pose, &mut core.pos, &mut unused_space);
            core.eye_y = core.pos[1];
            core.regime = origin.regime;
            return true;
        }
        let speed = fly_speed_mps(core.altitude_m(), false);
        let t = ((speed * dt) / dist).clamp(0.0, 1.0);
        let next_pose = origin.pose.lerp_split(&target_pose, t);
        let mut unused_space = [0.0; 3];
        reconcile_core_and_space_pose(origin, next_pose, &mut core.pos, &mut unused_space);
        core.eye_y = core.pos[1];
        core.last_speed_mps = speed;
        core.regime = origin.regime;
        let horiz = rel[0].hypot(rel[2]);
        if horiz > 1e-4 {
            core.yaw = (-rel[0]).atan2(-rel[2]) as f32;
        }
        true
    }

    fn advance(&mut self) {
        let Some(i) = self.selected else {
            return;
        };
        let n = self.paths[i].waypoints.len();
        if self.waypoint_index + 1 < n {
            self.waypoint_index += 1;
        }
    }
}

/// Resolve a waypoint destination strictly in lossless split-precision [`OcsGalacticPose64`]
/// coordinates without collapsing heliocentric or Galactic vectors onto `VIEW_XZ_M`.
pub fn waypoint_target_pose(
    wp: &Waypoint,
    tree: &OcsFrameTree,
    current: &OcsGalacticPose64,
) -> Option<OcsGalacticPose64> {
    if let Some(p) = wp.galactic_pose {
        return Some(p.normalize());
    }
    let node = resolve_node(tree, wp)?;
    match wp.regime {
        ScaleRegime::LocalEnu => {
            let cur = current.to_world_m_approx();
            let [x, y, z] = wp.enu.unwrap_or([cur[0], wp.altitude_m, cur[2]]);
            Some(OcsGalacticPose64::from_local_enu_m([x, y, z], current.unix_time_s))
        }
        ScaleRegime::PlanetaryWgs84 => {
            let sz = current.cell_size_m.max(DEFAULT_POSE_CELL_SIZE_M);
            let y = wp.altitude_m.max(LOCAL_TO_PLANETARY_M);
            let (yc, yr) = split_f64_to_cell_residual(y, sz);
            Some(OcsGalacticPose64::from_split_with_cell_size(
                [current.coarse_cell[0], yc, current.coarse_cell[2]],
                [current.local_residual_m[0], yr, current.local_residual_m[2]],
                sz,
                current.unix_time_s,
            ))
        }
        ScaleRegime::HeliocentricIcrf | ScaleRegime::GalacticCosmos => {
            let standoff_y = wp.altitude_m.max(node.radius_m);
            Some(node_galactic_pose(node).translate_m([0.0, standoff_y, 0.0]))
        }
    }
}

/// Sample a trajectory/route arc strictly in split-precision [`OcsGalacticPose64`] coordinates.
pub fn sample_route_arc_poses(
    start: &OcsGalacticPose64,
    end: &OcsGalacticPose64,
    segments: usize,
) -> Vec<OcsGalacticPose64> {
    let n = segments.max(1);
    let mut out = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f64 / n as f64;
        out.push(start.lerp_split(end, t));
    }
    out
}

/// Legacy `[f64; 3]` wrapper for local/orbital tests; prefer [`waypoint_target_pose`] for full
/// split-precision 3D coordinates across Solar System, Interstellar, and Milky Way scales.
pub fn waypoint_target(wp: &Waypoint, tree: &OcsFrameTree, current: [f64; 3]) -> Option<[f64; 3]> {
    let node = resolve_node(tree, wp)?;
    match wp.regime {
        ScaleRegime::LocalEnu | ScaleRegime::PlanetaryWgs84 => {
            let cur_pose = OcsGalacticPose64::from_local_enu_m(current, 0.0);
            Some(waypoint_target_pose(wp, tree, &cur_pose)?.to_world_m_approx())
        }
        ScaleRegime::HeliocentricIcrf | ScaleRegime::GalacticCosmos => {
            let floor = (wp.regime.min_altitude_m() * (1.0 + HYSTERESIS_BAND_FRACTION))
                .max(ORBITAL_GATE_ALTITUDE_M);
            let y = wp.altitude_m.max(floor);
            let (dx, dz) = approach_xz(node);
            Some([dx, y, dz])
        }
    }
}

pub fn resolve_node<'a>(tree: &'a OcsFrameTree, wp: &Waypoint) -> Option<&'a OcsFrameNode> {
    if !wp.frame_id.is_empty() {
        if let Some(n) = tree.get(&wp.frame_id) {
            return Some(n);
        }
    }
    if !wp.frame.is_empty() {
        if let Some(n) = tree.get(&wp.frame) {
            return Some(n);
        }
    }
    let matches: Vec<&OcsFrameNode> = tree.nodes.iter().filter(|n| n.usri == wp.usri).collect();
    matches
        .iter()
        .copied()
        .find(|n| n.regime == wp.regime)
        .or_else(|| matches.first().copied())
}

fn approach_xz(node: &OcsFrameNode) -> (f64, f64) {
    let p = node_galactic_pose(node).to_world_m_approx();
    let len = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
    if !len.is_finite() || len < 1.0 {
        return (VIEW_XZ_M, 0.0);
    }
    (p[0] / len * VIEW_XZ_M, p[2] / len * VIEW_XZ_M)
}

fn arrival_m(wp: &Waypoint) -> f64 {
    match wp.regime {
        ScaleRegime::LocalEnu => 4.0,
        ScaleRegime::PlanetaryWgs84 => (wp.altitude_m.abs() * 0.02).max(500.0),
        ScaleRegime::HeliocentricIcrf | ScaleRegime::GalacticCosmos => {
            (wp.altitude_m.abs() * 0.05).max(25_000.0)
        }
    }
}

fn has_manual_fly_input(core: &LocomotionCore) -> bool {
    core.keys_forward
        || core.keys_back
        || core.keys_left
        || core.keys_right
        || core.keys_up
        || core.keys_down
        || core.joystick[0].abs() > 1e-4
        || core.joystick[1].abs() > 1e-4
}

fn path_card(path: &ChartedPath) -> String {
    path.waypoints
        .iter()
        .map(|w| w.card_token.as_str())
        .collect::<Vec<_>>()
        .join(" -> ")
}
