// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Subject-aware clinical & botanical anatomy atlas: federated URL resolution, fail-closed
//! `VerifiedSha256` clinical organ pins (`clinical-anatomy.cartridge.q42.yaml`), 5-scale peelable
//! `PO:`/`UBERON:`/`FMA:` tissue layers, Cavity SDF containment, `ShEx->N3Logic->SHACL`, and 4-regime pathology.

use crate::runtime::verified_digest::VerifiedSha256;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

pub(super) const CATCHMENT_ORIGIN_LAT_DEG: f64 = -35.29;
pub(super) const CATCHMENT_ORIGIN_LON_DEG: f64 = 149.07;
pub(super) const CATCHMENT_ORIGIN_ALT_M: f64 = 541.0;

pub(super) const EXPLORER_TIM_SUBJECT_ID: &str = "explorer-tim";
pub(super) const EXPLORER_TIM_SUBJECT_LABEL: &str = "Tim · Homo sapiens (Adult Male XY)";
/// Logical federated prefix routed through `runtime::federation::resolve_federated_asset_url`
/// (zero hardcoded GitHub raw hostnames; `MEDIUM #4`).
pub(super) const HUMANCENTRICHEALTH_RAW_BASE: &str = "/humancentrichealth";

/// Sealed SHA-256 digests from `data/ewm/cartridges/clinical-anatomy.cartridge.q42.yaml`.
const CLINICAL_ANATOMY_PINNED_DIGESTS: &[(&str, &str)] = &[
    ("humancentrichealth-adult-male-hero", "d01aa03b91473b51739324490a5b209c1fd113fd88f7952abbb350591b5854aa"),
    ("humancentrichealth-organ-heart", "9175947bdb3225feed5e6d98f23d86599da5f4edac119020a0ee1f979157be22"),
    ("humancentrichealth-organ-brain", "b8ffbffc4f5c1d9ed4399a2d143654a958f619a6831b8e22fadecc1f15f13922"),
    ("humancentrichealth-organ-lung-left", "89eb975df22fa552335839f9ae3cb5bd4efdb6332af21024400f584ddc1b3cb4"),
    ("humancentrichealth-organ-lung-right", "b5cdc1c4851710518c8083ca17a576bae3524bdf9cad4ae58d260d50b23c69ad"),
    ("humancentrichealth-organ-resp-lungs", "7fdc7207d309125e389d2ea779a95e7c40c9ce2427a4be8a62261860e80472ab"),
    ("humancentrichealth-organ-liver", "cb09a15af91710df15a72d3c2fed2c47dbdac13c51c5d5a2c8e837ccacc5ab58"),
    ("humancentrichealth-organ-kidney-left", "27b1b62aa0d20351aa7af0117eb89f14e7968fdb1f7c1cb13c7353b1cdc13df5"),
    ("humancentrichealth-organ-kidney-right", "b5150f407e9d78fc427b282ae9c6af25d52c53b23c948987ea1112b9738a8080"),
    ("humancentrichealth-organ-uro-kidney", "536a8b92ed49c385de2feb0a1befa07b9d5833d599e733d0a23c3da5f3b1a061"),
    ("humancentrichealth-organ-spine", "10fb8d158312f506571e8f1220c37d4094781f72b5ee2f7aaa2f8a78b583d9f4"),
    ("humancentrichealth-organ-ribcage", "6cf931d94375e44f7cf33792a541ea988d0eece3bcc8d1fe7fdbb3c3e557c995"),
    ("humancentrichealth-organ-pelvis", "3f7913f4a25bcd6632f73f51357238c6440401f09c0cfa32aca1b22aeceefd1b"),
];

thread_local! {
    static CARTRIDGE_PIN_MAP: RefCell<BTreeMap<String, String>> = const { RefCell::new(BTreeMap::new()) };
    static CARTRIDGE_ORIGIN_WGS84: RefCell<Option<[f64; 3]>> = const { RefCell::new(None) };
}

#[allow(dead_code)]
pub(crate) fn set_cartridge_pin_map(pins: BTreeMap<String, String>) {
    CARTRIDGE_PIN_MAP.with(|m| {
        *m.borrow_mut() = pins.into_iter().map(|(k, v)| (k, v.trim().to_ascii_lowercase())).collect();
    });
}

#[allow(dead_code)]
pub(crate) fn clear_cartridge_pin_map() {
    CARTRIDGE_PIN_MAP.with(|m| m.borrow_mut().clear());
}

#[allow(dead_code)]
pub(crate) fn set_cartridge_origin_wgs84(origin: Option<[f64; 3]>) {
    CARTRIDGE_ORIGIN_WGS84.with(|o| *o.borrow_mut() = origin);
}

pub(crate) fn cartridge_origin_wgs84() -> Option<[f64; 3]> {
    CARTRIDGE_ORIGIN_WGS84.with(|o| *o.borrow())
}

pub(crate) fn catchment_origin_wgs84() -> (f64, f64, f64) {
    match cartridge_origin_wgs84() {
        Some([lat, lon, alt]) => (lat, lon, alt),
        None => (CATCHMENT_ORIGIN_LAT_DEG, CATCHMENT_ORIGIN_LON_DEG, CATCHMENT_ORIGIN_ALT_M),
    }
}

/// Fail-closed typed [`VerifiedSha256`] lookup for clinical organ `.10d` assets.
pub(crate) fn clinical_expected_verified_sha256(asset_id: &str) -> Option<VerifiedSha256> {
    let from_cartridge = CARTRIDGE_PIN_MAP
        .with(|m| m.borrow().get(asset_id).cloned())
        .and_then(|hex| VerifiedSha256::from_hex(&hex).ok());
    if from_cartridge.is_some() {
        return from_cartridge;
    }
    if let Some(d) = crate::runtime::federation::resolve_in_repo_manifest_digest(asset_id, "") {
        return Some(d);
    }
    CLINICAL_ANATOMY_PINNED_DIGESTS
        .iter()
        .find(|&&(id, _)| id == asset_id)
        .and_then(|&(_, hex)| VerifiedSha256::from_hex(hex).ok())
}

pub(crate) fn clinical_expected_sha256(asset_id: &str) -> String {
    clinical_expected_verified_sha256(asset_id)
        .map(|d| d.to_hex())
        .unwrap_or_default()
}

#[cfg(test)]
pub(super) fn humancentrichealth_expected_sha256(asset_id: &str) -> String {
    clinical_expected_sha256(asset_id)
}

pub(super) fn is_explorer_tim_subject(raw: &str) -> bool {
    let clean = raw.trim().to_ascii_lowercase();
    clean.is_empty()
        || matches!(
            clean.as_str(),
            "explorer-tim" | "tim" | "tim-homo-sapiens" | "explorer-male-v3-skl1"
                | "player-explorer-male" | "player-explorer-female" | "homo-sapiens"
                | "homo_sapiens" | "homo-sapiens-male" | "self"
        )
}

pub(super) fn clean_anatomy_organ_slug(raw: &str) -> String {
    let clean: String = raw
        .trim()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
        .collect();
    if clean.is_empty() { "whole-body-ecorche".into() } else { clean }
}

pub(super) fn sanitize_anatomy_organ(raw: &str) -> String {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty()
        || matches!(
            trimmed.as_str(),
            "whole-body-ecorche" | "adult-male" | "adult-male-hero" | "hero" | "full" | "body" | "all"
        )
    {
        return "adult-male-hero".into();
    }
    if trimmed == "lungs" { return "lung-left".into(); }
    if trimmed == "kidneys" { return "kidney-left".into(); }
    let clean: String = trimmed
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
        .collect();
    if clean.is_empty() { "adult-male-hero".into() } else { clean }
}

pub(super) fn humancentrichealth_asset_spec(organ: &str) -> (String, String) {
    let clean = sanitize_anatomy_organ(organ);
    let (asset_id, logical_path) = if clean == "adult-male-hero" {
        (
            "humancentrichealth-adult-male-hero".into(),
            format!("{HUMANCENTRICHEALTH_RAW_BASE}/anatomyAtlas-adult-male/main/dist/adult-male-hero-v2-emf.10d"),
        )
    } else {
        (
            format!("humancentrichealth-organ-{clean}"),
            format!("{HUMANCENTRICHEALTH_RAW_BASE}/anatomyAtlas-{clean}/main/dist/{clean}-hero-v2-emf.10d"),
        )
    };
    let resolved_url = crate::runtime::federation::resolve_federated_asset_url(&logical_path);
    (asset_id, resolved_url)
}

pub(super) fn humancentrichealth_asset_specs(organ: &str) -> Vec<(String, String)> {
    match clean_anatomy_organ_slug(organ).as_str() {
        "lungs" => vec![humancentrichealth_asset_spec("lung-left"), humancentrichealth_asset_spec("lung-right")],
        "kidneys" => vec![humancentrichealth_asset_spec("kidney-left"), humancentrichealth_asset_spec("kidney-right")],
        _ => vec![humancentrichealth_asset_spec(organ)],
    }
}

#[cfg(test)]
pub(super) fn verify_and_pin_clinical_10d_bytes(
    asset_id: &str, raw: &[u8], expected_sha256: Option<&str>,
) -> Result<String, String> {
    if raw.len() < 64 || &raw[0..4] != b"10d\0" {
        return Err(format!("Clinical organ {asset_id} rejected: missing 10d\\0 container magic (len={})", raw.len()));
    }
    let digest = VerifiedSha256::compute(raw).to_hex();
    if let Some(exp) = expected_sha256.filter(|s| !s.is_empty()) {
        if !exp.eq_ignore_ascii_case(&digest) {
            return Err(format!("Clinical organ {asset_id} SHA-256 pin mismatch (expected {exp}, got {digest})"));
        }
    }
    Ok(digest)
}

// --- 5-Scale Peelable PO:/UBERON:/FMA: Anatomy, Cavity SDF & 4-Regime Pathology (`REQ-RIG-03`) ---

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub(super) enum AnatomyScaleLevel {
    WholeOrganism = 1,
    OrganSystem = 2,
    OrganAndCavity = 3,
    TissueRadialDepth = 4,
    CellularPathologyMicro = 5,
}

impl AnatomyScaleLevel {
    pub(super) fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::WholeOrganism,
            2 => Self::OrganSystem,
            3 => Self::OrganAndCavity,
            4 => Self::TissueRadialDepth,
            _ => Self::CellularPathologyMicro,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct PeelableAnatomyLayer {
    pub(super) id: String,
    pub(super) label: String,
    pub(super) ontology_iri: String,
    pub(super) scale: u8,
    pub(super) radial_depth_range: [f32; 2],
    pub(super) parent_id: Option<String>,
    pub(super) phi_cavity_m: f32,
    pub(super) suspended_by_id: Option<String>,
    pub(super) hmc_payload_shape: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) enum PathologyRegime {
    AdiposeHypertrophy { v_cell_pl: f32, rho_cell_per_mm3: f32, retinacula_cutis_septa: bool },
    DisplaceOnlyCyst { mode: String, radius_mm: f32, phi_cavity_m: f32 },
    InvasiveNeoplasm { ontology_code: String, margin_mm: f32 },
    CutaneousReactionDiffusionRash { mesh_triangles: u32, feed_rate: f32, kill_rate: f32 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct AnatomyValidationReport {
    pub(super) shex_passed: bool,
    pub(super) n3logic_passed: bool,
    pub(super) shacl_passed: bool,
    pub(super) cavity_sdf_containment_ok: bool,
    pub(super) pathology_regimes_verified: u8,
    pub(super) diagnostics: Vec<String>,
}

pub(super) fn canonical_peelable_layers(is_botanical: bool) -> Vec<PeelableAnatomyLayer> {
    if is_botanical {
        vec![
            PeelableAnatomyLayer {
                id: "periderm-bark".into(), label: "Periderm & Bark".into(), ontology_iri: "PO:0005046".into(),
                scale: 1, radial_depth_range: [0.92, 1.00], parent_id: None,
                phi_cavity_m: -0.01, suspended_by_id: None, hmc_payload_shape: "LoadedHmcPayload".into(),
            },
            PeelableAnatomyLayer {
                id: "phloem-cortex".into(), label: "Phloem & Cortex".into(), ontology_iri: "PO:0005417".into(),
                scale: 2, radial_depth_range: [0.68, 0.92], parent_id: Some("periderm-bark".into()),
                phi_cavity_m: -0.02, suspended_by_id: Some("cambial-sheath".into()), hmc_payload_shape: "LoadedHmcPayload".into(),
            },
            PeelableAnatomyLayer {
                id: "vascular-xylem".into(), label: "Secondary Xylem Vessels".into(), ontology_iri: "PO:0005352".into(),
                scale: 3, radial_depth_range: [0.28, 0.68], parent_id: Some("phloem-cortex".into()),
                phi_cavity_m: -0.04, suspended_by_id: Some("vascular-cambium".into()), hmc_payload_shape: "LoadedHmcPayload".into(),
            },
            PeelableAnatomyLayer {
                id: "root-rhizosphere".into(), label: "Root System & Hartig Net".into(), ontology_iri: "PO:0009005".into(),
                scale: 4, radial_depth_range: [0.08, 0.28], parent_id: Some("vascular-xylem".into()),
                phi_cavity_m: -0.05, suspended_by_id: Some("endodermis-casparian".into()), hmc_payload_shape: "WireframeStub".into(),
            },
            PeelableAnatomyLayer {
                id: "parenchyma-meristem".into(), label: "Meristematic Cellular Tissue".into(), ontology_iri: "PO:0009002".into(),
                scale: 5, radial_depth_range: [0.00, 0.08], parent_id: Some("root-rhizosphere".into()),
                phi_cavity_m: -0.06, suspended_by_id: Some("cell-wall-pectin".into()), hmc_payload_shape: "LoadedHmcPayload".into(),
            },
        ]
    } else {
        vec![
            PeelableAnatomyLayer {
                id: "dermis-epidermis".into(), label: "Integument (Dermis / Epidermis)".into(), ontology_iri: "FMA:72979".into(),
                scale: 1, radial_depth_range: [0.92, 1.00], parent_id: None,
                phi_cavity_m: -0.005, suspended_by_id: None, hmc_payload_shape: "LoadedHmcPayload".into(),
            },
            PeelableAnatomyLayer {
                id: "subcutis-adipose".into(), label: "Subcutis & Retinacula Cutis".into(), ontology_iri: "UBERON:0002072".into(),
                scale: 2, radial_depth_range: [0.68, 0.92], parent_id: Some("dermis-epidermis".into()),
                phi_cavity_m: -0.015, suspended_by_id: Some("retinacula-cutis".into()), hmc_payload_shape: "LoadedHmcPayload".into(),
            },
            PeelableAnatomyLayer {
                id: "myology-fascia".into(), label: "Skeletal Myology & Deep Fascia".into(), ontology_iri: "FMA:72954".into(),
                scale: 3, radial_depth_range: [0.30, 0.68], parent_id: Some("subcutis-adipose".into()),
                phi_cavity_m: -0.025, suspended_by_id: Some("aponeurotic-enthesis".into()), hmc_payload_shape: "LoadedHmcPayload".into(),
            },
            PeelableAnatomyLayer {
                id: "thoracic-viscera".into(), label: "Cardiopulmonary Thoracic Viscera".into(), ontology_iri: "UBERON:0004535".into(),
                scale: 4, radial_depth_range: [0.08, 0.30], parent_id: Some("myology-fascia".into()),
                phi_cavity_m: -0.032, suspended_by_id: Some("pericardial-serous-ligament".into()), hmc_payload_shape: "LoadedHmcPayload".into(),
            },
            PeelableAnatomyLayer {
                id: "periosteum-osteology".into(), label: "Periosteum & Cortical Osteology".into(), ontology_iri: "FMA:23881".into(),
                scale: 5, radial_depth_range: [0.00, 0.08], parent_id: Some("thoracic-viscera".into()),
                phi_cavity_m: -0.045, suspended_by_id: Some("sharpey-fibres".into()), hmc_payload_shape: "LoadedHmcPayload".into(),
            },
        ]
    }
}

pub(super) fn filter_peeled_layers(
    layers: &[PeelableAnatomyLayer], scale: AnatomyScaleLevel, peel_depth_01: f32,
) -> Vec<PeelableAnatomyLayer> {
    let depth = peel_depth_01.clamp(0.0, 1.0);
    let max_scale = scale as u8;
    layers.iter().filter(|l| l.scale <= max_scale && l.radial_depth_range[0] <= depth + 1e-4).cloned().collect()
}

pub(super) fn validate_anatomy_pipeline(
    layers: &[PeelableAnatomyLayer], pathologies: &[PathologyRegime],
) -> AnatomyValidationReport {
    let mut diagnostics = Vec::new();
    let id_set: BTreeSet<&str> = layers.iter().map(|l| l.id.as_str()).collect();
    let parent_map: BTreeMap<&str, Option<&str>> = layers.iter().map(|l| (l.id.as_str(), l.parent_id.as_deref())).collect();

    let mut shex_ok = !layers.is_empty();
    for l in layers {
        if l.hmc_payload_shape != "LoadedHmcPayload" && l.hmc_payload_shape != "WireframeStub" {
            shex_ok = false; diagnostics.push(format!("ShEx: invalid hmc_payload_shape on {}", l.id));
        }
        let (mut cursor, mut steps) = (l.parent_id.as_deref(), 0usize);
        while let Some(pid) = cursor {
            if pid == l.id.as_str() || steps > layers.len() || !id_set.contains(pid) {
                shex_ok = false; diagnostics.push(format!("ShEx: cyclic/dangling parent on {}", l.id)); break;
            }
            cursor = parent_map.get(pid).copied().flatten();
            steps += 1;
        }
    }
    const CAVITY_EPS: f32 = 0.001;
    let (mut cavity_ok, mut n3_ok) = (true, true);
    for l in layers {
        if !(l.radial_depth_range[0] >= 0.0 && l.radial_depth_range[1] <= 1.0 && l.radial_depth_range[0] < l.radial_depth_range[1]) {
            n3_ok = false; diagnostics.push(format!("N3Logic: invalid radial depth on {}", l.id));
        }
        if l.phi_cavity_m > -CAVITY_EPS {
            cavity_ok = false; n3_ok = false; diagnostics.push(format!("N3Logic: cavity SDF breach on {}", l.id));
        }
        if l.scale >= 3 && l.suspended_by_id.as_deref().unwrap_or("").is_empty() {
            cavity_ok = false; n3_ok = false; diagnostics.push(format!("N3Logic: missing suspended_by_id on {}", l.id));
        }
    }
    let mut shacl_ok = true;
    for l in layers {
        if !(l.ontology_iri.starts_with("PO:") || l.ontology_iri.starts_with("UBERON:")
            || l.ontology_iri.starts_with("FMA:") || l.ontology_iri.starts_with("CL:"))
        {
            shacl_ok = false; diagnostics.push(format!("SHACL: non-canonical IRI '{}' on {}", l.ontology_iri, l.id));
        }
    }
    let mut verified_regimes = 0u8;
    for p in pathologies {
        match p {
            PathologyRegime::AdiposeHypertrophy { v_cell_pl, rho_cell_per_mm3, retinacula_cutis_septa }
                if *v_cell_pl > 0.0 && *rho_cell_per_mm3 > 0.0 && *retinacula_cutis_septa => verified_regimes += 1,
            PathologyRegime::DisplaceOnlyCyst { mode, radius_mm, phi_cavity_m }
                if mode == "displace_only" && *radius_mm > 0.0 && *phi_cavity_m <= -CAVITY_EPS => verified_regimes += 1,
            PathologyRegime::InvasiveNeoplasm { ontology_code, margin_mm }
                if (ontology_code.starts_with("DOID:") || ontology_code.starts_with("HP:")) && *margin_mm > 0.0 => verified_regimes += 1,
            PathologyRegime::CutaneousReactionDiffusionRash { mesh_triangles, feed_rate, kill_rate }
                if *mesh_triangles == 0 && *feed_rate > 0.0 && *kill_rate > 0.0 => verified_regimes += 1,
            _ => { shacl_ok = false; diagnostics.push("SHACL: pathology regime constraint violated".into()); }
        }
    }
    AnatomyValidationReport { shex_passed: shex_ok, n3logic_passed: n3_ok, shacl_passed: shacl_ok, cavity_sdf_containment_ok: cavity_ok, pathology_regimes_verified: verified_regimes, diagnostics }
}

#[cfg(test)]
mod peel_tests {
    use super::*;

    #[test]
    fn five_scale_anatomy_and_verified_clinical_pins_fail_closed() {
        assert!(clinical_expected_verified_sha256("humancentrichealth-organ-heart").is_some());
        assert!(clinical_expected_verified_sha256("humancentrichealth-unknown-organ").is_none());
        let regimes = vec![
            PathologyRegime::AdiposeHypertrophy { v_cell_pl: 420.0, rho_cell_per_mm3: 1850.0, retinacula_cutis_septa: true },
            PathologyRegime::DisplaceOnlyCyst { mode: "displace_only".into(), radius_mm: 8.0, phi_cavity_m: -0.02 },
            PathologyRegime::InvasiveNeoplasm { ontology_code: "DOID:162".into(), margin_mm: 4.0 },
            PathologyRegime::CutaneousReactionDiffusionRash { mesh_triangles: 0, feed_rate: 0.037, kill_rate: 0.06 },
        ];
        for is_bot in [false, true] {
            let layers = canonical_peelable_layers(is_bot);
            let rep = validate_anatomy_pipeline(&layers, &regimes);
            assert!(rep.shex_passed && rep.n3logic_passed && rep.shacl_passed && rep.cavity_sdf_containment_ok);
            assert_eq!(rep.pathology_regimes_verified, 4);
        }
        let mut bad = canonical_peelable_layers(false);
        bad[3].phi_cavity_m = 0.02;
        let bad_rep = validate_anatomy_pipeline(&bad, &[PathologyRegime::InvasiveNeoplasm { ontology_code: "UNAUTH".into(), margin_mm: 2.0 }]);
        assert!(!bad_rep.cavity_sdf_containment_ok && !bad_rep.n3logic_passed && !bad_rep.shacl_passed);
    }
}
