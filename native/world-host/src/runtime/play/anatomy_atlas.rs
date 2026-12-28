// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Subject-aware clinical & botanical anatomy atlas: cartridge-backed SHA-256 / origin lookup,
//! 5-scale peelable `PO:`/`UBERON:`/`FMA:` tissue layers, Cavity SDF containment,
//! 3-stage `ShEx -> N3Logic -> SHACL` validation, and 4-regime pathology (`REQ-RIG-03`).

use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

pub(super) const CATCHMENT_ORIGIN_LAT_DEG: f64 = -35.29;
pub(super) const CATCHMENT_ORIGIN_LON_DEG: f64 = 149.07;
pub(super) const CATCHMENT_ORIGIN_ALT_M: f64 = 541.0;

pub(super) const EXPLORER_TIM_SUBJECT_ID: &str = "explorer-tim";
pub(super) const EXPLORER_TIM_SUBJECT_LABEL: &str = "Tim · Homo sapiens (Adult Male XY)";
pub(super) const HUMANCENTRICHEALTH_RAW_BASE: &str =
    "https://raw.githubusercontent.com/humancentrichealth";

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

pub(crate) fn clinical_expected_sha256(asset_id: &str) -> String {
    CARTRIDGE_PIN_MAP.with(|m| m.borrow().get(asset_id).cloned().unwrap_or_default())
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
    if clean == "adult-male-hero" {
        (
            "humancentrichealth-adult-male-hero".into(),
            format!("{HUMANCENTRICHEALTH_RAW_BASE}/anatomyAtlas-adult-male/main/dist/adult-male-hero-v2-emf.10d"),
        )
    } else {
        (
            format!("humancentrichealth-organ-{clean}"),
            format!("{HUMANCENTRICHEALTH_RAW_BASE}/anatomyAtlas-{clean}/main/dist/{clean}-hero-v2-emf.10d"),
        )
    }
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
    let digest = super::super::hash(raw);
    if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("Clinical organ {asset_id} rejected: invalid SHA-256 digest"));
    }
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
    /// Intrinsic radial tissue depth interval `[d_min, d_max] ⊆ [0.0, 1.0]`
    /// (`periosteum_capsule` `[0.00, 0.08]` -> `dermis_epidermis` `[0.92, 1.00]`).
    pub(super) radial_depth_range: [f32; 2],
    pub(super) parent_id: Option<String>,
    /// Signed cavity SDF distance (`<= -epsilon` guarantees containment inside serous cavity).
    pub(super) phi_cavity_m: f32,
    pub(super) suspended_by_id: Option<String>,
    /// Streaming `.hmc` payload union (`"LoadedHmcPayload"` or `"WireframeStub"`).
    pub(super) hmc_payload_shape: String,
}

/// Canonical 4-regime anatomical pathology contract.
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

/// Canonical 5-scale peelable human (`UBERON:`/`FMA:`) or botanical (`PO:`) layer hierarchy.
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

/// Return layers visible at the active peel depth `peel_depth_01 ∈ [0.0, 1.0]` and scale `1..=5`.
pub(super) fn filter_peeled_layers(
    layers: &[PeelableAnatomyLayer],
    scale: AnatomyScaleLevel,
    peel_depth_01: f32,
) -> Vec<PeelableAnatomyLayer> {
    let depth = peel_depth_01.clamp(0.0, 1.0);
    let max_scale = scale as u8;
    layers
        .iter()
        .filter(|l| l.scale <= max_scale && l.radial_depth_range[0] <= depth + 1e-4)
        .cloned()
        .collect()
}

/// Execute the 3-stage `ShEx -> N3Logic -> SHACL` validation pipeline over peelable anatomy layers
/// and 4-regime pathology descriptors.
pub(super) fn validate_anatomy_pipeline(
    layers: &[PeelableAnatomyLayer],
    pathologies: &[PathologyRegime],
) -> AnatomyValidationReport {
    let mut diagnostics = Vec::new();
    let id_set: BTreeSet<&str> = layers.iter().map(|l| l.id.as_str()).collect();
    let parent_map: BTreeMap<&str, Option<&str>> = layers
        .iter()
        .map(|l| (l.id.as_str(), l.parent_id.as_deref()))
        .collect();

    // Stage 1: ShEx — cycle guard + streaming `.hmc` payload union (`LoadedHmcPayload | WireframeStub`).
    let mut shex_ok = !layers.is_empty();
    for l in layers {
        if l.hmc_payload_shape != "LoadedHmcPayload" && l.hmc_payload_shape != "WireframeStub" {
            shex_ok = false;
            diagnostics.push(format!("ShEx: invalid hmc_payload_shape on {}", l.id));
        }
        let mut cursor = l.parent_id.as_deref();
        let mut steps = 0usize;
        while let Some(pid) = cursor {
            if pid == l.id.as_str() || steps > layers.len() || !id_set.contains(pid) {
                shex_ok = false;
                diagnostics.push(format!("ShEx: cyclic or dangling parent on {}", l.id));
                break;
            }
            cursor = parent_map.get(pid).copied().flatten();
            steps += 1;
        }
    }

    // Stage 2: N3Logic — cavity SDF containment (`phi_cavity <= -epsilon` + `suspended_by_id`) & radial depth.
    const CAVITY_EPS: f32 = 0.001;
    let mut cavity_ok = true;
    let mut n3_ok = true;
    for l in layers {
        if !(l.radial_depth_range[0] >= 0.0
            && l.radial_depth_range[1] <= 1.0
            && l.radial_depth_range[0] < l.radial_depth_range[1])
        {
            n3_ok = false;
            diagnostics.push(format!("N3Logic: invalid radial depth range on {}", l.id));
        }
        if l.phi_cavity_m > -CAVITY_EPS {
            cavity_ok = false;
            n3_ok = false;
            diagnostics.push(format!("N3Logic: cavity SDF breach on {} (phi={})", l.id, l.phi_cavity_m));
        }
        if l.scale >= 3 && l.suspended_by_id.as_deref().unwrap_or("").is_empty() {
            cavity_ok = false;
            n3_ok = false;
            diagnostics.push(format!("N3Logic: missing serous suspended_by_id on {}", l.id));
        }
    }

    // Stage 3: SHACL — mandatory `PO:` / `UBERON:` / `FMA:` / `CL:` ontology prefixes & 4-regime pathology rules.
    let mut shacl_ok = true;
    for l in layers {
        let valid_iri = l.ontology_iri.starts_with("PO:")
            || l.ontology_iri.starts_with("UBERON:")
            || l.ontology_iri.starts_with("FMA:")
            || l.ontology_iri.starts_with("CL:");
        if !valid_iri {
            shacl_ok = false;
            diagnostics.push(format!("SHACL: non-canonical ontology IRI '{}' on {}", l.ontology_iri, l.id));
        }
    }
    let mut verified_regimes = 0u8;
    for p in pathologies {
        match p {
            PathologyRegime::AdiposeHypertrophy { v_cell_pl, rho_cell_per_mm3, retinacula_cutis_septa } => {
                if *v_cell_pl > 0.0 && *rho_cell_per_mm3 > 0.0 && *retinacula_cutis_septa {
                    verified_regimes += 1;
                } else {
                    shacl_ok = false;
                    diagnostics.push("SHACL: invalid AdiposeHypertrophy septa/density".into());
                }
            }
            PathologyRegime::DisplaceOnlyCyst { mode, radius_mm, phi_cavity_m } => {
                if mode == "displace_only" && *radius_mm > 0.0 && *phi_cavity_m <= -CAVITY_EPS {
                    verified_regimes += 1;
                } else {
                    shacl_ok = false;
                    diagnostics.push("SHACL: DisplaceOnlyCyst violated displace_only or cavity SDF".into());
                }
            }
            PathologyRegime::InvasiveNeoplasm { ontology_code, margin_mm } => {
                if (ontology_code.starts_with("DOID:") || ontology_code.starts_with("HP:")) && *margin_mm > 0.0 {
                    verified_regimes += 1;
                } else {
                    shacl_ok = false;
                    diagnostics.push(format!("SHACL: InvasiveNeoplasm requires DOID:/HP: code, got '{ontology_code}'"));
                }
            }
            PathologyRegime::CutaneousReactionDiffusionRash { mesh_triangles, feed_rate, kill_rate } => {
                if *mesh_triangles == 0 && *feed_rate > 0.0 && *kill_rate > 0.0 {
                    verified_regimes += 1;
                } else {
                    shacl_ok = false;
                    diagnostics.push("SHACL: CutaneousReactionDiffusionRash must be 0-mesh 2D field".into());
                }
            }
        }
    }

    AnatomyValidationReport {
        shex_passed: shex_ok,
        n3logic_passed: n3_ok,
        shacl_passed: shacl_ok,
        cavity_sdf_containment_ok: cavity_ok,
        pathology_regimes_verified: verified_regimes,
        diagnostics,
    }
}

#[cfg(test)]
mod peel_tests {
    use super::*;

    #[test]
    fn five_scale_human_and_botanical_anatomy_passes_shex_n3logic_shacl_and_rejects_violations() {
        let regimes = vec![
            PathologyRegime::AdiposeHypertrophy { v_cell_pl: 420.0, rho_cell_per_mm3: 1850.0, retinacula_cutis_septa: true },
            PathologyRegime::DisplaceOnlyCyst { mode: "displace_only".into(), radius_mm: 8.0, phi_cavity_m: -0.02 },
            PathologyRegime::InvasiveNeoplasm { ontology_code: "DOID:162".into(), margin_mm: 4.0 },
            PathologyRegime::CutaneousReactionDiffusionRash { mesh_triangles: 0, feed_rate: 0.037, kill_rate: 0.06 },
        ];
        for is_bot in [false, true] {
            let layers = canonical_peelable_layers(is_bot);
            assert_eq!(layers.len(), 5);
            let rep = validate_anatomy_pipeline(&layers, &regimes);
            assert!(rep.shex_passed && rep.n3logic_passed && rep.shacl_passed && rep.cavity_sdf_containment_ok);
            assert_eq!(rep.pathology_regimes_verified, 4);
            assert_eq!(filter_peeled_layers(&layers, AnatomyScaleLevel::CellularPathologyMicro, 0.25).len(), 2);
            assert_eq!(filter_peeled_layers(&layers, AnatomyScaleLevel::CellularPathologyMicro, 1.0).len(), 5);
        }
        // Cavity SDF breach + unauthorized InvasiveNeoplasm must fail closed.
        let mut bad_layers = canonical_peelable_layers(false);
        bad_layers[3].phi_cavity_m = 0.02;
        let bad_regimes = vec![PathologyRegime::InvasiveNeoplasm { ontology_code: "UNAUTH".into(), margin_mm: 2.0 }];
        let bad_rep = validate_anatomy_pipeline(&bad_layers, &bad_regimes);
        assert!(!bad_rep.cavity_sdf_containment_ok && !bad_rep.n3logic_passed && !bad_rep.shacl_passed);
    }
}
