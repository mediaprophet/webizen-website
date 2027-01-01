// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Admitted Q42 `QuinIndex` merge into [`OcsFrameTree`].

use super::origin::{
    geodetic_to_ecef_m, heliocentric_icrf_to_galactic_m, EcefCoord, OcsGalacticPose64, ScaleRegime,
    WorldPos64, HELIOCENTRIC_TO_GALACTIC_M, PARSEC_M,
};
use super::tree::{OcsFrameNode, OcsFrameTree};
use crate::runtime::knowledge::QuinIndex;

impl OcsFrameTree {
    /// Merge `ocs:OcsFrameNode` subjects from an admitted Q42 [`QuinIndex`]
    /// (`cosmos-catalog.q42` etc.), updating existing nodes or inserting new bodies.
    pub fn merge_from_quin_index(&mut self, index: &QuinIndex) -> usize {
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
            let pose_galactic = match (
                quin_i64(index, &subj, &format!("{OCS_NS}galCellX")),
                quin_i64(index, &subj, &format!("{OCS_NS}galCellY")),
                quin_i64(index, &subj, &format!("{OCS_NS}galCellZ")),
            ) {
                (Some(cx), Some(cy), Some(cz)) => {
                    let rx = quin_f64(index, &subj, &format!("{OCS_NS}galResX_m")).unwrap_or(0.0);
                    let ry = quin_f64(index, &subj, &format!("{OCS_NS}galResY_m")).unwrap_or(0.0);
                    let rz = quin_f64(index, &subj, &format!("{OCS_NS}galResZ_m")).unwrap_or(0.0);
                    Some(OcsGalacticPose64::from_split([cx, cy, cz], [rx, ry, rz], 0.0))
                }
                _ => match (
                    quin_f64(index, &subj, &format!("{OCS_NS}hygX_pc")),
                    quin_f64(index, &subj, &format!("{OCS_NS}hygY_pc")),
                    quin_f64(index, &subj, &format!("{OCS_NS}hygZ_pc")),
                ) {
                    (Some(x_pc), Some(y_pc), Some(z_pc)) => {
                        Some(OcsGalacticPose64::from_galactic_meters_approx(
                            [x_pc * PARSEC_M, y_pc * PARSEC_M, z_pc * PARSEC_M],
                            0.0,
                        ))
                    }
                    _ => {
                        if let Some(p) = icrf {
                            let gal = heliocentric_icrf_to_galactic_m(p.to_array(), [0.0; 3]);
                            Some(OcsGalacticPose64::from_galactic_meters_approx(gal, 0.0))
                        } else if let Some([lat, lon, alt]) = geodetic {
                            let ecef = geodetic_to_ecef_m(lat, lon, alt);
                            Some(OcsGalacticPose64::from_ecef(
                                EcefCoord::new(ecef.x, ecef.y, ecef.z),
                                0.0,
                                [0.0; 3],
                                [0.0; 3],
                            ))
                        } else {
                            ecef.map(|p| OcsGalacticPose64::from_local_enu_m(p.to_array(), 0.0))
                        }
                    }
                },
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
                if let Some(pg) = pose_galactic {
                    node.pose_galactic = Some(pg);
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
                    node.min_altitude_m = if node.regime == ScaleRegime::GalacticCosmos {
                        min_a.max(HELIOCENTRIC_TO_GALACTIC_M)
                    } else {
                        min_a
                    };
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
                    pose_galactic,
                    velocity_m_s: velocity,
                    geodetic_deg: geodetic,
                    radius_m: radius_m.filter(|v| *v > 0.0).unwrap_or(1_000.0),
                    min_altitude_m: match (active_regime, min_alt_m) {
                        (ScaleRegime::GalacticCosmos, Some(m)) => m.max(HELIOCENTRIC_TO_GALACTIC_M),
                        (_, Some(m)) => m,
                        (_, None) => active_regime.min_altitude_m(),
                    },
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

fn quin_values(index: &QuinIndex, subject: &str, pred_iri: &str) -> Vec<String> {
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

fn quin_text(index: &QuinIndex, subject: &str, pred_iri: &str) -> Option<String> {
    quin_values(index, subject, pred_iri)
        .into_iter()
        .next()
        .map(|v| unquote_rdf_literal(&v))
}

fn quin_iri(index: &QuinIndex, subject: &str, pred_iri: &str) -> Option<String> {
    quin_values(index, subject, pred_iri)
        .into_iter()
        .next()
        .map(|v| strip_angle_brackets(&v).to_string())
}

fn quin_f64(index: &QuinIndex, subject: &str, pred_iri: &str) -> Option<f64> {
    quin_text(index, subject, pred_iri)
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|n| n.is_finite())
}

fn quin_i64(index: &QuinIndex, subject: &str, pred_iri: &str) -> Option<i64> {
    quin_text(index, subject, pred_iri).and_then(|s| s.parse::<i64>().ok())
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
