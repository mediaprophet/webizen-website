//! Spatial directory parser for `data/ewm/spatial-directory.q42`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::types::{SpatialDirectory, SpatialDirectoryEntry};
use super::zone_q42::{
    pred_local_name, prop_f64, prop_text, prop_values, quin_text, strip_angle_brackets,
    subject_tail, OCS_NS, RDFS_LABEL_IRI, RDF_TYPE_IRI, REL_NS,
};
use crate::runtime::knowledge::QuinIndex;

/// Parse `data/ewm/spatial-directory.q42` into a [`SpatialDirectory`].
pub fn parse_spatial_directory(idx: &QuinIndex) -> SpatialDirectory {
    let mut directory_uri = String::new();
    let mut entry_subjects = Vec::new();

    for ((s, p), objs) in &idx.index {
        let bare_s = strip_angle_brackets(s);
        let bare_p = strip_angle_brackets(p);
        if bare_s.is_empty() {
            continue;
        }
        if bare_p == RDF_TYPE_IRI
            || bare_p == format!("{REL_NS}kind")
            || bare_p == format!("{OCS_NS}kind")
        {
            for o in objs {
                let ot = strip_angle_brackets(o);
                if ot.ends_with("SpatialDirectory") || ot.ends_with("ConstructDirectory") {
                    directory_uri = bare_s.to_string();
                } else if ot.ends_with("SpatialEntry")
                    || ot.ends_with("SpatialZone")
                    || ot.ends_with("ConstructEntry")
                    || ot.ends_with("ConstructZone")
                    || ot.ends_with("CivicsKitItem")
                    || ot.ends_with("PublicPlace")
                    || ot.ends_with("#Zone")
                    || ot.ends_with("/Zone")
                {
                    if !entry_subjects.iter().any(|e| e == bare_s) {
                        entry_subjects.push(bare_s.to_string());
                    }
                }
            }
        }
        if matches!(
            pred_local_name(bare_p),
            "hmcUrl" | "zoneUri" | "q42Url" | "httpsRoute" | "zoneSlug" | "zoneBundleUrl"
        ) && bare_s != directory_uri
            && !entry_subjects.iter().any(|e| e == bare_s)
        {
            entry_subjects.push(bare_s.to_string());
        }
    }
    entry_subjects.sort();

    let mut entries = Vec::new();
    for subj in entry_subjects {
        let id = prop_text(idx, &subj, "id")
            .or_else(|| prop_text(idx, &subj, "slug"))
            .unwrap_or_else(|| subject_tail(&subj));
        let slug = prop_text(idx, &subj, "zoneSlug")
            .or_else(|| prop_text(idx, &subj, "slug"))
            .unwrap_or_else(|| id.clone());
        let title = prop_text(idx, &subj, "title")
            .or_else(|| quin_text(idx, &subj, RDFS_LABEL_IRI))
            .unwrap_or_else(|| id.clone());
        let kind = prop_text(idx, &subj, "kind")
            .or_else(|| quin_text(idx, &subj, RDF_TYPE_IRI))
            .unwrap_or_else(|| "SpatialEntry".to_string());
        let zone_uri = prop_text(idx, &subj, "zoneUri");
        let https_route = prop_text(idx, &subj, "httpsRoute");
        let manifold_id = prop_text(idx, &subj, "manifoldId");
        let spawn = match (
            prop_f64(idx, &subj, "spawnX"),
            prop_f64(idx, &subj, "spawnY"),
            prop_f64(idx, &subj, "spawnZ"),
        ) {
            (Some(sx), Some(sy), Some(sz)) => Some([sx, sy, sz]),
            _ => None,
        };
        let yaw_rad = prop_f64(idx, &subj, "yawRad");
        let ocs_regime =
            prop_text(idx, &subj, "ocsRegime").or_else(|| prop_text(idx, &subj, "scaleRegime"));
        let default_epoch = prop_text(idx, &subj, "defaultEpoch");
        let hmc_url =
            prop_text(idx, &subj, "hmcUrl").or_else(|| prop_text(idx, &subj, "zoneBundleUrl"));
        let q42_url = prop_text(idx, &subj, "q42Url");
        let usri = prop_text(idx, &subj, "usri");
        let mut epochs = Vec::new();
        for key in ["hasEpoch", "supportedEpoch", "epoch", "epochs", "defaultEpoch"] {
            for val in prop_values(idx, &subj, key) {
                for tok in val.split([',', '|', ';']).map(str::trim) {
                    if !tok.is_empty() && !epochs.iter().any(|e| e == tok) {
                        epochs.push(tok.to_string());
                    }
                }
            }
        }
        entries.push(SpatialDirectoryEntry {
            subject_iri: subj,
            id,
            slug,
            title,
            kind,
            zone_uri,
            https_route,
            manifold_id,
            spawn,
            yaw_rad,
            ocs_regime,
            default_epoch,
            hmc_url,
            q42_url,
            usri,
            epochs,
        });
    }
    entries.sort_by(|a, b| a.id.cmp(&b.id).then_with(|| a.subject_iri.cmp(&b.subject_iri)));

    SpatialDirectory {
        directory_uri,
        entries,
    }
}
