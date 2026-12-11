//! Generic charted-USRI path player for Q42 facts in `space-paths.q42`.
//!
//! Paths are N3 producer RDF sealed to Q42. Changing the N3 and resealing the
//! volume changes waypoints without a host rebuild of the sequence facts.
//! No per-path host branch and no extra scene module. Free-fly WASD stays available.

use super::knowledge::QuinIndex;
use super::locomotion::{fly_speed_mps, LocomotionCore, MovementMode};
use super::ocs_frames::{
    select_regime_with_hysteresis, OcsFrameNode, OcsFrameTree, ScaleRegime, HYSTERESIS_BAND_FRACTION,
    LOCAL_TO_PLANETARY_M,
};

pub const VOLUME_URL: &str = "/data/ewm/space-camp/space-paths.q42";
pub const SCHEMA: &str = "webizen.charted-path/v1";
pub const PLAYABLE_CRAFT: &str = "did:q42:design:ocs_star_taxi";
pub const INDEX_IRI: &str = "https://webizen.au/space-camp/space-paths";
const OCS: &str = "https://webizen.au/ontology/ocs#";
const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const RDFS_LABEL: &str = "http://www.w3.org/2000/01/rdf-schema#label";
const VIEW_XZ_M: f64 = 1.0e6;
/// Monotonic departure ascent clearance stages (m AGL) before orbital insertion.
const LOCAL_ASCENT_STAGES_M: [f64; 3] = [50.0, 500.0, 3_500.0];
/// Minimum heliocentric orbital gate altitude (`12,500 km`).
const ORBITAL_GATE_ALTITUDE_M: f64 = 12_500_000.0;

#[derive(Clone, Debug)]
pub struct Waypoint {
    pub id: String,
    pub seq: u32,
    pub frame: String,
    pub frame_id: String,
    pub usri: String,
    pub regime: ScaleRegime,
    pub altitude_m: f64,
    pub card_token: String,
    pub enu: Option<[f64; 3]>,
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
    pub card: String,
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
            if path.copilot_line.chars().any(|c| c.is_control() && c != '\n' && c != '\t') {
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

    pub fn copilot_line_for(&self, id: &str) -> Option<&str> {
        self.paths
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.copilot_line.as_str())
    }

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
}

impl PathPlayer {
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

pub fn waypoint_target(wp: &Waypoint, tree: &OcsFrameTree, current: [f64; 3]) -> Option<[f64; 3]> {
    let node = resolve_node(tree, wp)?;
    match wp.regime {
        ScaleRegime::LocalEnu => {
            let [x, y, z] = wp.enu.unwrap_or([current[0], wp.altitude_m, current[2]]);
            Some([x, y, z])
        }
        ScaleRegime::PlanetaryWgs84 => {
            let y = wp.altitude_m.max(LOCAL_TO_PLANETARY_M);
            Some([current[0], y, current[2]])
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
    let p = node.origin_world;
    let len = p.length();
    if !len.is_finite() || len < 1.0 {
        return (VIEW_XZ_M, 0.0);
    }
    (p.x / len * VIEW_XZ_M, p.z / len * VIEW_XZ_M)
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

fn load_paths(index: &QuinIndex) -> Result<Vec<ChartedPath>, String> {
    let root = index
        .subject_of_schema(SCHEMA)
        .unwrap_or_else(|_| INDEX_IRI.to_string());
    let mut iris = values(index, &root, "hasPath");
    let mut seen = std::collections::BTreeSet::new();
    iris.retain(|iri| seen.insert(iri.clone()));
    if iris.is_empty() {
        return Err("Charted path index has no hasPath facts".into());
    }
    iris.sort_by_key(|iri| {
        values(index, iri, "index")
            .first()
            .and_then(|s| lex(s).parse::<i64>().ok())
            .unwrap_or(i64::MAX)
    });
    let mut paths = Vec::new();
    for iri in iris {
        paths.push(load_path(index, &iri)?);
    }
    Ok(paths)
}

fn load_path(index: &QuinIndex, iri: &str) -> Result<ChartedPath, String> {
    let id = first_text(index, iri, "id").unwrap_or_else(|| local_id(iri));
    let label = first_text(index, iri, "label").unwrap_or_else(|| id.clone());
    let copilot = first_text(index, iri, "copilotLine")
        .ok_or_else(|| format!("Path {id} is missing copilotLine"))?;
    let mut wps = values(index, iri, "hasWaypoint");
    if wps.is_empty() {
        wps = values(index, iri, "waypoint");
    }
    wps.sort_by_key(|w| {
        values(index, w, "seq")
            .first()
            .and_then(|s| lex(s).parse::<u32>().ok())
            .or_else(|| {
                values(index, w, "index")
                    .first()
                    .and_then(|s| lex(s).parse::<u32>().ok())
            })
            .unwrap_or(u32::MAX)
    });
    let mut waypoints = Vec::new();
    for wp_iri in wps {
        waypoints.push(load_waypoint(index, &wp_iri)?);
    }
    Ok(ChartedPath {
        id,
        label,
        copilot_line: copilot,
        waypoints,
    })
}

fn load_waypoint(index: &QuinIndex, iri: &str) -> Result<Waypoint, String> {
    let id = first_text(index, iri, "id").unwrap_or_else(|| local_id(iri));
    let seq = first_text(index, iri, "seq")
        .or_else(|| first_text(index, iri, "index"))
        .and_then(|s| s.parse::<u32>().ok())
        .ok_or_else(|| format!("Waypoint {id} is missing seq"))?;
    let frame = first_text(index, iri, "frame").unwrap_or_default();
    let frame_id = first_text(index, iri, "frameId").unwrap_or_else(|| frame.clone());
    let usri = first_text(index, iri, "usri").ok_or_else(|| format!("Waypoint {id} is missing usri"))?;
    let regime = first_text(index, iri, "scaleRegime")
        .as_deref()
        .and_then(regime_from_str)
        .ok_or_else(|| format!("Waypoint {id} is missing scaleRegime"))?;
    let altitude_m = first_text(index, iri, "altitudeM")
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|n| n.is_finite())
        .unwrap_or(0.0);
    let card_token = first_text(index, iri, "cardToken").unwrap_or_else(|| id.clone());
    let enu = match (
        first_text(index, iri, "enuX").and_then(|s| s.parse::<f64>().ok()),
        first_text(index, iri, "enuY").and_then(|s| s.parse::<f64>().ok()),
        first_text(index, iri, "enuZ").and_then(|s| s.parse::<f64>().ok()),
    ) {
        (Some(x), Some(y), Some(z)) if x.is_finite() && y.is_finite() && z.is_finite() => {
            Some([x, y, z])
        }
        _ => None,
    };
    Ok(Waypoint {
        id,
        seq,
        frame,
        frame_id,
        usri,
        regime,
        altitude_m,
        card_token,
        enu,
    })
}

fn regime_from_str(s: &str) -> Option<ScaleRegime> {
    match s {
        "LocalEnu" => Some(ScaleRegime::LocalEnu),
        "PlanetaryWgs84" => Some(ScaleRegime::PlanetaryWgs84),
        "HeliocentricIcrf" => Some(ScaleRegime::HeliocentricIcrf),
        "GalacticCosmos" => Some(ScaleRegime::GalacticCosmos),
        _ => None,
    }
}

fn strip_angle(s: &str) -> &str {
    s.trim()
        .strip_prefix('<')
        .and_then(|rest| rest.strip_suffix('>'))
        .unwrap_or(s.trim())
}

fn many_pred(index: &QuinIndex, subject: &str, pred: &str) -> Vec<String> {
    let bare_s = strip_angle(subject);
    let ang_s = format!("<{bare_s}>");
    let bare_p = strip_angle(pred);
    let ang_p = format!("<{bare_p}>");
    let mut out = Vec::new();
    for sk in [bare_s, ang_s.as_str()] {
        for pk in [bare_p, ang_p.as_str()] {
            for val in index.many(sk, pk) {
                if !out.iter().any(|existing| existing == &val) {
                    out.push(val);
                }
            }
        }
    }
    out
}

fn values(index: &QuinIndex, s: &str, local: &str) -> Vec<String> {
    let mut out = many_pred(index, s, &format!("{}{local}", super::knowledge::REL));
    if out.is_empty() {
        out = many_pred(index, s, &format!("{OCS}{local}"));
    }
    if out.is_empty() && local == "label" {
        out = many_pred(index, s, RDFS_LABEL);
    }
    if out.is_empty() && local == "kind" {
        out = many_pred(index, s, RDF_TYPE);
    }
    out.into_iter().map(|v| lex(&v)).filter(|v| !v.is_empty()).collect()
}

fn first_text(index: &QuinIndex, s: &str, local: &str) -> Option<String> {
    values(index, s, local).into_iter().next()
}

fn lex(raw: &str) -> String {
    let t = raw.trim();
    if let Some(rest) = t.strip_prefix('"') {
        if let Some(end_quote) = rest.rfind('"') {
            let quoted = &t[..=end_quote + 1];
            if let Ok(s) = serde_json::from_str::<String>(quoted) {
                return s;
            }
            return rest[..end_quote]
                .replace("\\\"", "\"")
                .replace("\\\\", "\\");
        }
    }
    strip_angle(t).to_string()
}

fn local_id(iri: &str) -> String {
    iri.rsplit(['/', ':', '#'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(iri)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wp(
        id: &str,
        seq: u32,
        frame_id: &str,
        usri: &str,
        regime: ScaleRegime,
        altitude_m: f64,
        card: &str,
        enu: Option<[f64; 3]>,
    ) -> Waypoint {
        Waypoint {
            id: id.into(),
            seq,
            frame: frame_id.into(),
            frame_id: frame_id.into(),
            usri: usri.into(),
            regime,
            altitude_m,
            card_token: card.into(),
            enu,
        }
    }

    fn sample_paths() -> Vec<ChartedPath> {
        let camp = wp(
            "wp-camp",
            1,
            "canberra-public-reference",
            "urn:omni:v1:physical:observable:standard:earth:wgs84",
            ScaleRegime::LocalEnu,
            4.4909216892549235,
            "camp",
            Some([-18.0, 4.4909216892549235, 31.0]),
        );
        let leo = wp(
            "wp-leo",
            2,
            "did:q42:cosmos:earth",
            "urn:omni:v1:physical:observable:standard:earth:wgs84",
            ScaleRegime::PlanetaryWgs84,
            400_000.0,
            "LEO",
            None,
        );
        let moon = wp(
            "wp-moon",
            3,
            "did:q42:cosmos:moon",
            "urn:omni:v1:physical:observable:standard:moon:icrf",
            ScaleRegime::HeliocentricIcrf,
            100_000.0,
            "Moon",
            None,
        );
        let sun = wp(
            "wp-sun",
            3,
            "did:q42:cosmos:sun",
            "urn:omni:v1:physical:observable:standard:sun:icrf",
            ScaleRegime::HeliocentricIcrf,
            20_000_000.0,
            "Sun",
            None,
        );
        let starman = wp(
            "wp-starman",
            3,
            "did:q42:cosmos:starman-roadster",
            "urn:omni:v1:physical:observable:standard:sol:starman-roadster",
            ScaleRegime::HeliocentricIcrf,
            1_000.0,
            "Starman",
            None,
        );
        vec![
            ChartedPath {
                id: "camp-to-moon".into(),
                label: "Camp to lunar approach".into(),
                copilot_line: "Charted. LocalEnu camp, PlanetaryWgs84 climb, then HeliocentricIcrf to the Moon.".into(),
                waypoints: vec![camp.clone(), leo.clone(), moon],
            },
            ChartedPath {
                id: "camp-to-sun".into(),
                label: "Camp to solar look".into(),
                copilot_line: "Heat-tile belly toward Sol. We will hold a safe standoff and look at the photosphere.".into(),
                waypoints: vec![camp.clone(), leo.clone(), sun],
            },
            ChartedPath {
                id: "camp-to-starman".into(),
                label: "Camp to Starman exhibit".into(),
                copilot_line: "Starman is still out there on the heliocentric ellipse. Climb through Earth, then rendezvous with the exhibit.".into(),
                waypoints: vec![camp, leo, starman],
            },
        ]
    }

    fn fly_at(pos: [f64; 3]) -> LocomotionCore {
        let mut core = LocomotionCore::new();
        core.set_mode(
            MovementMode::FlyGlide,
            0.0,
            0.0,
            0.25,
            [pos[0] as f32, pos[1] as f32, pos[2] as f32],
        );
        core.pos = pos;
        core.eye_y = pos[1];
        core
    }

    #[test]
    fn three_charted_paths_and_ascii_copilot() {
        let player = PathPlayer::from_paths(sample_paths()).unwrap();
        assert_eq!(
            player.path_ids(),
            vec!["camp-to-moon", "camp-to-sun", "camp-to-starman"]
        );
        assert!(player.copilot_line_for("camp-to-moon").unwrap().contains("Moon"));
        assert_eq!(VOLUME_URL, "/data/ewm/space-camp/space-paths.q42");
        for line in [
            player.copilot_line_for("camp-to-moon"),
            player.copilot_line_for("camp-to-sun"),
            player.copilot_line_for("camp-to-starman"),
        ] {
            let line = line.unwrap();
            assert!(!line.chars().any(|c| c.is_control() && c != '\n' && c != '\t'));
            let lower = line.to_ascii_lowercase();
            assert!(!lower.contains("tesla"));
            assert!(!lower.contains("spacex"));
            assert!(!lower.contains("elon"));
        }
        assert!(player.free_fly_available());
        assert_eq!(PLAYABLE_CRAFT, "did:q42:design:ocs_star_taxi");
    }

    #[test]
    fn utf8_copilot_lines_allowed_control_chars_rejected() {
        let mut paths = sample_paths();
        paths[0].copilot_line = "G’day — charted to Luna (384,400 km).".into();
        let player = PathPlayer::from_paths(paths.clone()).unwrap();
        assert!(player.copilot_line_for("camp-to-moon").unwrap().contains('’'));
        paths[0].copilot_line = "Bad\x07bell".into();
        assert!(PathPlayer::from_paths(paths).is_err());
    }

    #[test]
    fn destinations_resolve_via_usri_not_path_id_branch() {
        let tree = OcsFrameTree::default_webizen_cosmos();
        let player = PathPlayer::from_paths(sample_paths()).unwrap();
        let here = [-18.0, 10.0, 31.0];
        let mut targets = Vec::new();
        for path in player.paths() {
            let dest = path.waypoints.last().unwrap();
            let node = resolve_node(&tree, dest).expect("host catalog USRI must resolve");
            assert_eq!(node.usri, dest.usri);
            assert_eq!(node.id, dest.frame_id);
            let t = waypoint_target(dest, &tree, here).unwrap();
            assert!(t[1].is_finite() && t[0].is_finite() && t[2].is_finite());
            assert!(t[1] >= ScaleRegime::HeliocentricIcrf.min_altitude_m());
            targets.push((path.id.clone(), t));
        }
        assert_ne!(targets[0].1, targets[1].1);
        assert_ne!(targets[0].1, targets[2].1);
        assert_ne!(targets[1].1, targets[2].1);
        const SRC: &str = include_str!("space_paths.rs");
        let moon_branch = String::from("path == ") + "\"moon\"";
        let scene_mod = String::from("mod space_") + "scene";
        assert!(!SRC.contains(&moon_branch));
        assert!(!SRC.contains(&scene_mod));
    }

    #[test]
    fn selected_path_climbs_through_tested_regime_boundaries() {
        let mut player = PathPlayer::from_paths(sample_paths()).unwrap();
        player.select("camp-to-moon").unwrap();
        assert_eq!(player.path_card_ascii(), "camp -> LEO -> Moon");
        let mut core = fly_at([-18.0, 16.0, 31.0]);
        let tree = OcsFrameTree::default_webizen_cosmos();
        let mut saw_planetary = false;
        let mut saw_heliocentric = false;
        let mut prev_y = core.pos[1];
        for _ in 0..800 {
            player.step_flyglide(&mut core, &tree, 0.05);
            assert!(
                core.pos[1] >= prev_y - 1e-9,
                "orbital ascent must climb monotonically: prev={prev_y}, now={}",
                core.pos[1]
            );
            prev_y = core.pos[1];
            if core.regime == ScaleRegime::PlanetaryWgs84 {
                saw_planetary = true;
            }
            if core.regime == ScaleRegime::HeliocentricIcrf {
                saw_heliocentric = true;
                break;
            }
        }
        assert!(saw_planetary, "expected climb through PlanetaryWgs84");
        assert!(saw_heliocentric, "expected climb into HeliocentricIcrf");
    }

    #[test]
    fn free_fly_wasd_skips_auto_step() {
        let mut player = PathPlayer::from_paths(sample_paths()).unwrap();
        player.select("camp-to-sun").unwrap();
        let mut core = fly_at([-18.0, 10.0, 31.0]);
        core.keys_forward = true;
        let tree = OcsFrameTree::default_webizen_cosmos();
        let before = core.pos;
        assert!(!player.step_flyglide(&mut core, &tree, 0.05));
        assert_eq!(core.pos, before);
        assert_eq!(player.selected_id(), Some("camp-to-sun"));
        core.keys_forward = false;
        assert!(player.step_flyglide(&mut core, &tree, 0.05));
        player.clear();
        assert!(player.selected_id().is_none());
        assert!(!player.step_flyglide(&mut core, &tree, 0.05));
    }

    #[test]
    fn resealed_facts_change_destination_without_code_branch() {
        let mut paths = sample_paths();
        paths[0].waypoints[2].altitude_m = 30_000_000.0;
        let player = PathPlayer::from_paths(paths).unwrap();
        let dest = player.paths()[0].waypoints.last().unwrap();
        let tree = OcsFrameTree::default_webizen_cosmos();
        let target = waypoint_target(dest, &tree, [-18.0, 10.0, 31.0]).unwrap();
        assert!((target[1] - 30_000_000.0).abs() < 1.0);
    }

    #[test]
    fn six_charted_paths_load_in_index_order_and_resolve_planets() {
        use std::collections::BTreeMap;
        use super::super::ocs_frames::WorldPos64;

        let mut tree = OcsFrameTree::default_webizen_cosmos();
        tree.add_node(OcsFrameNode {
            id: "did:q42:cosmos:jupiter".into(),
            label: "Jupiter (JPL 599)".into(),
            usri: "urn:omni:v1:physical:observable:standard:jupiter:icrf".into(),
            regime: ScaleRegime::HeliocentricIcrf,
            parent_id: Some("did:q42:cosmos:sun".into()),
            origin_world: WorldPos64::new(-5.0e11, 6.0e11, 1.0e10),
            velocity_m_s: None,
            geodetic_deg: None,
            radius_m: 69_911_000.0,
            min_altitude_m: 1.0e7,
            max_altitude_m: 1.0e12,
        });
        tree.add_node(OcsFrameNode {
            id: "did:q42:cosmos:saturn".into(),
            label: "Saturn (JPL 699)".into(),
            usri: "urn:omni:v1:physical:observable:standard:saturn:icrf".into(),
            regime: ScaleRegime::HeliocentricIcrf,
            parent_id: Some("did:q42:cosmos:sun".into()),
            origin_world: WorldPos64::new(1.3e12, 4.0e11, -2.0e11),
            velocity_m_s: None,
            geodetic_deg: None,
            radius_m: 58_232_000.0,
            min_altitude_m: 1.0e7,
            max_altitude_m: 1.0e12,
        });

        let mut idx: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
        let rel = super::super::knowledge::REL;
        idx.insert(
            (INDEX_IRI.into(), format!("{rel}schema")),
            vec![format!("\"{SCHEMA}\"")],
        );

        let routes = [
            ("camp-to-moon", 0, "did:q42:cosmos:moon", "urn:omni:v1:physical:observable:standard:moon:icrf", "Moon", 100_000.0),
            ("camp-to-sun", 1, "did:q42:cosmos:sun", "urn:omni:v1:physical:observable:standard:sun:icrf", "Sun", 20_000_000.0),
            ("camp-to-starman", 2, "did:q42:cosmos:starman-roadster", "urn:omni:v1:physical:observable:standard:sol:starman-roadster", "Starman", 1_000.0),
            ("camp-to-mars", 3, "did:q42:cosmos:mars", "urn:omni:v1:physical:observable:standard:mars:icrf", "Mars", 15_000_000.0),
            ("camp-to-jupiter", 4, "did:q42:cosmos:jupiter", "urn:omni:v1:physical:observable:standard:jupiter:icrf", "Jupiter", 80_000_000.0),
            ("camp-to-saturn", 5, "did:q42:cosmos:saturn", "urn:omni:v1:physical:observable:standard:saturn:icrf", "Saturn", 90_000_000.0),
        ];

        for (pid, order, frame_id, usri, token, alt_m) in routes {
            let p_iri = format!("https://webizen.au/space-camp/path/{pid}");
            idx.entry((INDEX_IRI.into(), format!("{rel}hasPath")))
                .or_default()
                .push(p_iri.clone());
            idx.insert((p_iri.clone(), format!("{rel}id")), vec![format!("\"{pid}\"")]);
            idx.insert((p_iri.clone(), format!("{rel}index")), vec![order.to_string()]);
            idx.insert((p_iri.clone(), format!("{rel}label")), vec![format!("\"Camp to {token}\"")]);
            idx.insert((p_iri.clone(), format!("{rel}copilotLine")), vec![format!("\"Charted to {token}.\"")]);

            let wp1 = format!("{p_iri}/wp1");
            let wp2 = format!("{p_iri}/wp2");
            idx.insert((p_iri, format!("{rel}hasWaypoint")), vec![wp1.clone(), wp2.clone()]);

            idx.insert((wp1.clone(), format!("{rel}seq")), vec!["1".into()]);
            idx.insert((wp1.clone(), format!("{rel}frameId")), vec!["\"canberra-public-reference\"".into()]);
            idx.insert((wp1.clone(), format!("{rel}usri")), vec!["\"urn:omni:v1:physical:observable:standard:earth:wgs84\"".into()]);
            idx.insert((wp1.clone(), format!("{rel}scaleRegime")), vec!["\"LocalEnu\"".into()]);
            idx.insert((wp1.clone(), format!("{rel}altitudeM")), vec!["4.49".into()]);
            idx.insert((wp1, format!("{rel}cardToken")), vec!["\"camp\"".into()]);

            idx.insert((wp2.clone(), format!("{rel}seq")), vec!["2".into()]);
            idx.insert((wp2.clone(), format!("{rel}frameId")), vec![format!("\"{frame_id}\"")]);
            idx.insert((wp2.clone(), format!("{rel}usri")), vec![format!("\"{usri}\"")]);
            idx.insert((wp2.clone(), format!("{rel}scaleRegime")), vec!["\"HeliocentricIcrf\"".into()]);
            idx.insert((wp2.clone(), format!("{rel}altitudeM")), vec![alt_m.to_string()]);
            idx.insert((wp2, format!("{rel}cardToken")), vec![format!("\"{token}\"")]);
        }

        let qi = QuinIndex { index: idx, rows: 1 };
        let player = PathPlayer::from_index(&qi).expect("6 routes load cleanly");
        assert_eq!(
            player.path_ids(),
            vec![
                "camp-to-moon",
                "camp-to-sun",
                "camp-to-starman",
                "camp-to-mars",
                "camp-to-jupiter",
                "camp-to-saturn",
            ]
        );
        for path in player.paths() {
            let dest = path.waypoints.last().unwrap();
            let node = resolve_node(&tree, dest).expect("planet frame resolves");
            assert_eq!(node.id, dest.frame_id);
            let target = waypoint_target(dest, &tree, [0.0, 12_500_000.0, 0.0]).unwrap();
            assert!(target.iter().all(|v| v.is_finite()));
        }
    }
}
