// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Q42 QuinIndex loader for `space-paths.q42` charted routes and waypoints.

use super::player::{ChartedPath, Waypoint, INDEX_IRI, SCHEMA};
use crate::runtime::knowledge::{QuinIndex, REL};
use crate::runtime::ocs_frames::{OcsGalacticPose64, ScaleRegime, PARSEC_M};

const OCS: &str = "https://webizen.au/ontology/ocs#";
const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const RDFS_LABEL: &str = "http://www.w3.org/2000/01/rdf-schema#label";

pub(super) fn load_paths(index: &QuinIndex) -> Result<Vec<ChartedPath>, String> {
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
    let galactic_pose = load_galactic_pose(index, iri);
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
        galactic_pose,
    })
}

fn load_galactic_pose(index: &QuinIndex, iri: &str) -> Option<OcsGalacticPose64> {
    if let (Some(cx), Some(cy), Some(cz)) = (
        first_i64(index, iri, "galCellX"),
        first_i64(index, iri, "galCellY"),
        first_i64(index, iri, "galCellZ"),
    ) {
        let rx = first_f64(index, iri, "galResX_m").unwrap_or(0.0);
        let ry = first_f64(index, iri, "galResY_m").unwrap_or(0.0);
        let rz = first_f64(index, iri, "galResZ_m").unwrap_or(0.0);
        return Some(OcsGalacticPose64::from_split([cx, cy, cz], [rx, ry, rz], 0.0));
    }
    if let (Some(xp), Some(yp), Some(zp)) = (
        first_f64(index, iri, "hygX_pc"),
        first_f64(index, iri, "hygY_pc"),
        first_f64(index, iri, "hygZ_pc"),
    ) {
        return Some(OcsGalacticPose64::from_galactic_meters_approx(
            [xp * PARSEC_M, yp * PARSEC_M, zp * PARSEC_M],
            0.0,
        ));
    }
    if let (Some(ix), Some(iy), Some(iz)) = (
        first_f64(index, iri, "icrfX_m"),
        first_f64(index, iri, "icrfY_m"),
        first_f64(index, iri, "icrfZ_m"),
    ) {
        return Some(OcsGalacticPose64::from_local_enu_m([ix, iy, iz], 0.0));
    }
    None
}

fn first_f64(index: &QuinIndex, s: &str, local: &str) -> Option<f64> {
    first_text(index, s, local)
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|n| n.is_finite())
}

fn first_i64(index: &QuinIndex, s: &str, local: &str) -> Option<i64> {
    first_text(index, s, local).and_then(|v| v.parse::<i64>().ok())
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
    let mut out = many_pred(index, s, &format!("{REL}{local}"));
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
