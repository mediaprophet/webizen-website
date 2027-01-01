//! Zone `place.q42` placement parser and shared Q42 `QuinIndex` helpers.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::types::{ZoneManifest, ZonePlacementRecord};
use crate::runtime::knowledge::QuinIndex;

pub(super) const OCS_NS: &str = "https://webizen.au/ontology/ocs#";
pub(super) const REL_NS: &str = "https://webizen.au/relation/";
pub(super) const MADE_NS: &str = "urn:qualia:made:";
pub(super) const RDF_TYPE_IRI: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
pub(super) const RDFS_LABEL_IRI: &str = "http://www.w3.org/2000/01/rdf-schema#label";

pub(super) fn default_zone_epochs() -> Vec<String> {
    vec![
        "palaeo".to_string(),
        "pastoral".to_string(),
        "recent".to_string(),
        "present".to_string(),
        "nearFuture".to_string(),
    ]
}

/// Parse a zone `place.q42` (`ZoneManifest`: zone URI, epochs, and leaf `.hmc` placements).
pub fn parse_zone_placements_from_quin_index(idx: &QuinIndex) -> ZoneManifest {
    let mut zone_subject = None;
    let mut placement_subjects = Vec::new();
    let mut all_subjects = Vec::new();

    for ((s, p), objs) in &idx.index {
        let bare_s = strip_angle_brackets(s);
        let bare_p = strip_angle_brackets(p);
        if bare_s.is_empty() {
            continue;
        }
        if !all_subjects.iter().any(|existing| existing == bare_s) {
            all_subjects.push(bare_s.to_string());
        }
        if bare_p == RDF_TYPE_IRI
            || bare_p == format!("{REL_NS}kind")
            || bare_p == format!("{OCS_NS}kind")
        {
            for o in objs {
                let ot = strip_angle_brackets(o);
                if ot.ends_with("PublicPlace")
                    || ot.ends_with("ZoneManifest")
                    || ot.ends_with("SpatialZone")
                    || ot.ends_with("ConstructZone")
                    || ot.ends_with("#Zone")
                    || ot.ends_with("/Zone")
                {
                    zone_subject = Some(bare_s.to_string());
                }
                if ot.ends_with("ZonePlacement")
                    || ot.ends_with("HmcPlacement")
                    || ot.ends_with("SpatialPlacement")
                    || ot.ends_with("ConstructPlacement")
                    || ot.ends_with("LeafPlacement")
                {
                    if !placement_subjects.iter().any(|existing| existing == bare_s) {
                        placement_subjects.push(bare_s.to_string());
                    }
                }
            }
        }
        if pred_local_name(bare_p) == "hmcUrl"
            && !placement_subjects.iter().any(|existing| existing == bare_s)
        {
            placement_subjects.push(bare_s.to_string());
        }
        if matches!(
            pred_local_name(bare_p),
            "zoneUri" | "hasEpoch" | "supportedEpoch" | "hasZonePlacement"
        ) && zone_subject.is_none()
        {
            zone_subject = Some(bare_s.to_string());
        }
    }

    all_subjects.sort();
    placement_subjects.sort();
    if zone_subject.is_none() {
        zone_subject = all_subjects
            .iter()
            .find(|s| !placement_subjects.contains(s))
            .cloned();
    }

    let (zone_uri, zone_id, zone_title, mut epochs) = if let Some(ref zs) = zone_subject {
        let z_uri = prop_text(idx, zs, "zoneUri").unwrap_or_else(|| zs.clone());
        let z_id = prop_text(idx, zs, "id")
            .or_else(|| prop_text(idx, zs, "slug"))
            .unwrap_or_else(|| subject_tail(&z_uri));
        let z_title = prop_text(idx, zs, "title")
            .or_else(|| quin_text(idx, zs, RDFS_LABEL_IRI))
            .unwrap_or_else(|| z_id.clone());
        let mut ep = Vec::new();
        for key in ["hasEpoch", "supportedEpoch", "epoch", "epochs"] {
            for val in prop_values(idx, zs, key) {
                for tok in val.split([',', '|', ';']).map(str::trim) {
                    if !tok.is_empty() && !ep.iter().any(|e| e == tok) {
                        ep.push(tok.to_string());
                    }
                }
            }
        }
        (z_uri, z_id, z_title, ep)
    } else {
        (String::new(), String::new(), String::new(), Vec::new())
    };
    if epochs.is_empty() {
        epochs = default_zone_epochs();
    }

    let mut placements = Vec::new();
    for subj in placement_subjects {
        let Some(hmc_url) = prop_text(idx, &subj, "hmcUrl") else {
            continue;
        };
        let id = prop_text(idx, &subj, "placementId")
            .or_else(|| prop_text(idx, &subj, "id"))
            .unwrap_or_else(|| subject_tail(&subj));
        let slug = prop_text(idx, &subj, "assetSlug")
            .or_else(|| prop_text(idx, &subj, "slug"))
            .or_else(|| prop_text(idx, &subj, "id"))
            .unwrap_or_else(|| id.clone());
        let epoch_viewport = prop_text(idx, &subj, "epochViewport")
            .or_else(|| prop_text(idx, &subj, "epoch"))
            .unwrap_or_else(|| "all".to_string());
        let x = prop_f64(idx, &subj, "x")
            .or_else(|| prop_f64(idx, &subj, "posX"))
            .or_else(|| prop_f64(idx, &subj, "translationX"))
            .unwrap_or(0.0);
        let y = prop_f64(idx, &subj, "y")
            .or_else(|| prop_f64(idx, &subj, "posY"))
            .or_else(|| prop_f64(idx, &subj, "translationY"))
            .unwrap_or(0.0);
        let z = prop_f64(idx, &subj, "z")
            .or_else(|| prop_f64(idx, &subj, "posZ"))
            .or_else(|| prop_f64(idx, &subj, "translationZ"))
            .unwrap_or(0.0);
        let yaw_rad = prop_f64(idx, &subj, "yawRad").unwrap_or(0.0);
        let scale = prop_f64(idx, &subj, "scale")
            .filter(|s| *s > 0.0)
            .unwrap_or(1.0);
        let parent_rack_id = prop_text(idx, &subj, "parentRackId")
            .or_else(|| prop_text(idx, &subj, "seatedIn").map(|raw| subject_tail(&raw)));
        let bay_index = prop_f64(idx, &subj, "bayIndex")
            .or_else(|| prop_f64(idx, &subj, "bayStart"))
            .filter(|v| *v >= 0.0)
            .map(|v| v.round() as u32);
        let bay_span = prop_f64(idx, &subj, "baySpan")
            .filter(|v| *v >= 1.0)
            .map(|v| v.round() as u32);
        let wgs_lat = prop_f64(idx, &subj, "wgs84LatDeg")
            .or_else(|| prop_f64(idx, &subj, "latDeg"))
            .or_else(|| prop_f64(idx, &subj, "lat"))
            .or_else(|| {
                quin_text(idx, &subj, "http://www.w3.org/2003/01/geo/wgs84_pos#lat")
                    .and_then(|s| s.parse::<f64>().ok())
                    .filter(|n| n.is_finite())
            });
        let wgs_lon = prop_f64(idx, &subj, "wgs84LonDeg")
            .or_else(|| prop_f64(idx, &subj, "lonDeg"))
            .or_else(|| prop_f64(idx, &subj, "lon"))
            .or_else(|| {
                quin_text(idx, &subj, "http://www.w3.org/2003/01/geo/wgs84_pos#long")
                    .and_then(|s| s.parse::<f64>().ok())
                    .filter(|n| n.is_finite())
            });
        let wgs_elev = prop_f64(idx, &subj, "wgs84AltM")
            .or_else(|| prop_f64(idx, &subj, "elevM"));
        let wgs84 = match (wgs_lat, wgs_lon) {
            (Some(lat), Some(lon)) => Some([
                lat,
                lon,
                wgs_elev.unwrap_or(crate::runtime::ocs_frames::COTTER_DATUM_ELEV_AHD_M),
            ]),
            _ => None,
        };
        let declared_epistemic = prop_text(idx, &subj, "epistemicClass").or_else(|| {
            quin_text(idx, &subj, "https://ns.webcivics.net/plenum#epistemicClass")
                .or_else(|| quin_text(idx, &subj, "https://ns.civics.au/qualiadb/core#epistemicClass"))
        });
        let emf_code = prop_text(idx, &subj, "emfSchema134Code")
            .or_else(|| quin_text(idx, &subj, "https://ns.civics.au/qualiadb/core#emfSchema134Code"))
            .and_then(|s| s.parse::<u8>().ok());
        let epistemic_class = crate::runtime::epistemic_grid::resolve_asset_epistemic(
            declared_epistemic.as_deref(),
            emf_code,
        );
        let scenario_branch = prop_text(idx, &subj, "scenarioBranch")
            .or_else(|| quin_text(idx, &subj, "https://ns.webcivics.net/plenum#scenarioBranch"))
            .and_then(|s| crate::runtime::epistemic_grid::parse_scenario_branch_token(&s));
        let valid_from_year = prop_text(idx, &subj, "validFromYear")
            .or_else(|| quin_text(idx, &subj, "https://ns.webcivics.net/plenum#validFromYear"))
            .and_then(|s| s.parse::<i64>().ok());
        let valid_to_year = prop_text(idx, &subj, "validToYear")
            .or_else(|| quin_text(idx, &subj, "https://ns.webcivics.net/plenum#validToYear"))
            .and_then(|s| s.parse::<i64>().ok());
        let ocs_frame_id = prop_text(idx, &subj, "ocsFrameId")
            .or_else(|| prop_text(idx, &subj, "frameId"))
            .filter(|s| !s.is_empty());

        placements.push(ZonePlacementRecord {
            subject_iri: subj,
            id,
            slug,
            hmc_url,
            epoch_viewport,
            position: [x, y, z],
            yaw_rad,
            scale,
            parent_rack_id,
            bay_index,
            bay_span,
            wgs84,
            epistemic_class,
            scenario_branch,
            valid_from_year,
            valid_to_year,
            ocs_frame_id,
        });
    }
    placements.sort_by(|a, b| a.id.cmp(&b.id).then_with(|| a.subject_iri.cmp(&b.subject_iri)));

    ZoneManifest {
        zone_uri,
        id: zone_id,
        title: zone_title,
        epochs,
        placements,
    }
}

pub(super) fn strip_angle_brackets(s: &str) -> &str {
    s.trim()
        .strip_prefix('<')
        .and_then(|rest| rest.strip_suffix('>'))
        .unwrap_or(s.trim())
}

pub(super) fn pred_local_name(pred_iri: &str) -> &str {
    let bare = strip_angle_brackets(pred_iri);
    bare.rsplit(['#', '/', ':']).next().unwrap_or(bare)
}

pub(super) fn subject_tail(subj: &str) -> String {
    let bare = strip_angle_brackets(subj);
    bare.rsplit(['/', ':', '#'])
        .next()
        .unwrap_or(bare)
        .to_string()
}

pub(super) fn unquote_rdf_literal(raw: &str) -> String {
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

pub(super) fn quin_values(idx: &QuinIndex, subject: &str, pred_iri: &str) -> Vec<String> {
    let bare_s = strip_angle_brackets(subject);
    let ang_s = format!("<{bare_s}>");
    let bare_p = strip_angle_brackets(pred_iri);
    let ang_p = format!("<{bare_p}>");
    let mut out = Vec::new();
    for s_key in [bare_s, ang_s.as_str()] {
        for p_key in [bare_p, ang_p.as_str()] {
            if let Some(vals) = idx.index.get(&(s_key.to_string(), p_key.to_string())) {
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

pub(super) fn quin_text(idx: &QuinIndex, subject: &str, pred_iri: &str) -> Option<String> {
    quin_values(idx, subject, pred_iri)
        .into_iter()
        .next()
        .map(|v| unquote_rdf_literal(&v))
}

pub(super) fn prop_values(idx: &QuinIndex, subject: &str, local_name: &str) -> Vec<String> {
    let mut out = Vec::new();
    for ns in [OCS_NS, REL_NS, MADE_NS] {
        for raw in quin_values(idx, subject, &format!("{ns}{local_name}")) {
            let clean = unquote_rdf_literal(&raw);
            if !clean.is_empty() && !out.iter().any(|existing| existing == &clean) {
                out.push(clean);
            }
        }
    }
    for curie_ns in ["ocs:", "rel:", "made:"] {
        for raw in quin_values(idx, subject, &format!("{curie_ns}{local_name}")) {
            let clean = unquote_rdf_literal(&raw);
            if !clean.is_empty() && !out.iter().any(|existing| existing == &clean) {
                out.push(clean);
            }
        }
    }
    out
}

pub(super) fn prop_text(idx: &QuinIndex, subject: &str, local_name: &str) -> Option<String> {
    prop_values(idx, subject, local_name).into_iter().next()
}

pub(super) fn prop_f64(idx: &QuinIndex, subject: &str, local_name: &str) -> Option<f64> {
    prop_text(idx, subject, local_name)
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|n| n.is_finite())
}
