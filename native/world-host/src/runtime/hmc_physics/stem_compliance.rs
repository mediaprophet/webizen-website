//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::types::{
    ArtefactPhysicsSpec, MountKind, SubstrateKind, WaterRelation, ISO_SKID_BAY_COUNT,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

// ---------------------------------------------------------------------------
// Closed-World STEM Compliance Evaluator
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StemCompliance {
    pub compliant: bool,
    pub violations: Vec<String>,
    pub factors: Vec<String>,
    pub placement_rule: Option<String>,
    pub on_impact_rule: Option<String>,
    pub buoyancy_rule: Option<String>,
    pub is_place_upgrade_claim: bool,
}

fn contains_token(text_opt: Option<&str>, needle: &str) -> bool {
    let Some(text) = text_opt else {
        return false;
    };
    text.split(|c: char| c == ',' || c.is_whitespace())
        .any(|tok| tok.trim().eq_ignore_ascii_case(needle))
}

fn ports_contain_token(ports: &[String], needle: &str) -> bool {
    ports.iter().any(|p| p.to_ascii_lowercase().contains(needle))
}

/// Replicate `community-grounds-kit/ontology/rules.n3` + `shapes.shacl.ttl` closed-world STEM
/// admission checks and award STEM factor badges for HUD telemetry.
pub fn evaluate_stem_compliance(spec: &ArtefactPhysicsSpec) -> StemCompliance {
    let mut violations = BTreeSet::new();
    let mut factors = BTreeSet::new();

    for v in &spec.raw_stem_violations {
        violations.insert(v.clone());
    }

    // 1. Water surface <-> afloat parity (`rules.n3` lines 29-35)
    if spec.substrate == Some(SubstrateKind::WaterSurface) {
        factors.insert("factorAfloatOnWater".to_string());
        if spec.water_relation != Some(WaterRelation::Afloat) {
            violations.insert("afloat_required_on_water_surface".to_string());
        }
    }
    if spec.water_relation == Some(WaterRelation::Afloat)
        && spec.substrate != Some(SubstrateKind::WaterSurface)
    {
        violations.insert("water_surface_required_when_afloat".to_string());
    }

    // 2. ISO-Skid bay fit (`rules.n3` lines 39-50, `shapes.shacl.ttl` lines 151-202)
    let is_bay_module =
        spec.mount == Some(MountKind::SkidBay) || spec.skid_role.as_deref() == Some("bay_module");
    if is_bay_module {
        factors.insert("factorBayFit".to_string());
        match spec.bay_span {
            Some(span) if (1..=2).contains(&span) => {}
            Some(_) => {
                violations.insert("bay_span_exceeds_two".to_string());
            }
            None => {
                violations.insert("bay_span_exceeds_two".to_string());
            }
        }
    }
    if spec.mount == Some(MountKind::IsoSkid)
        || matches!(
            spec.skid_role.as_deref(),
            Some("form_factor" | "composed_plant")
        )
    {
        factors.insert("factorBayFit".to_string());
        if let Some(count) = spec.bay_count {
            if count != ISO_SKID_BAY_COUNT {
                violations.insert("bay_count_not_six".to_string());
            }
        }
        if let Some(pitch) = spec.bay_pitch_m {
            if !(0.85..=0.95).contains(&pitch) {
                violations.insert("bay_pitch_out_of_range".to_string());
            }
        }
    }

    // 3. Syn-diesel composed plant completeness (`rules.n3` lines 91-93)
    if spec.skid_role.as_deref() == Some("composed_plant")
        && spec.pathway.as_deref() == Some("syn_diesel")
    {
        let has_hydrogen = contains_token(spec.feedstock.as_deref(), "hydrogen")
            || contains_token(spec.product.as_deref(), "hydrogen")
            || ports_contain_token(&spec.ports, "hydrogen");
        let has_blend_oil = contains_token(spec.feedstock.as_deref(), "blend_oil")
            || contains_token(spec.product.as_deref(), "blend_oil")
            || ports_contain_token(&spec.ports, "blend");
        if !has_hydrogen || !has_blend_oil {
            violations.insert("syn_diesel_incomplete_inputs".to_string());
        }
    }

    // 4. Positive geometry & mass guards
    if [spec.length_m, spec.width_m, spec.height_m]
        .into_iter()
        .flatten()
        .any(|d| !d.is_finite() || d <= 0.0)
    {
        violations.insert("non_positive_dimension".to_string());
    }
    if let Some(mass) = spec.curb_mass_kg {
        if !mass.is_finite() || mass <= 0.0 {
            violations.insert("non_positive_curb_mass".to_string());
        }
    }

    // 5. Earned STEM factors
    if spec.substrate.is_some()
        && spec.water_relation.is_some()
        && spec.collision_response.is_some()
        && spec.mount.is_some()
    {
        factors.insert("factorPlacementDeclared".to_string());
    }
    if spec.thermal_export_kw.is_some() {
        factors.insert("factorThermalBus".to_string());
    }
    if !spec.cost_estimates.is_empty() {
        factors.insert("factorPriceQudt".to_string());
    }
    if spec.curb_mass_kg.is_some() || spec.annual_energy_kwh.is_some() {
        factors.insert("factorMassEnergyDeclared".to_string());
    }
    if spec.feedstock.is_some() || spec.product.is_some() {
        factors.insert("factorFeedstockProductDeclared".to_string());
    }
    match spec.pathway.as_deref() {
        Some("syn_diesel") => {
            factors.insert("factorSynDieselCompleteness".to_string());
        }
        Some("crop_materials") => {
            factors.insert("factorCropMaterialsOfftake".to_string());
        }
        Some("fertility") => {
            factors.insert("factorFertilityLoop".to_string());
        }
        Some("water_cycle") => {
            factors.insert("factorWaterCycle".to_string());
        }
        _ => {}
    }
    if spec.has_place_binding {
        factors.insert("factorPlaceBinding".to_string());
    }

    let working_assumption = spec
        .cost_estimates
        .iter()
        .any(|c| c.price_status.as_deref() == Some("working-assumption"));

    StemCompliance {
        compliant: violations.is_empty(),
        violations: violations.into_iter().collect(),
        factors: factors.into_iter().collect(),
        placement_rule: spec.substrate.map(|s| s.placement_rule().to_string()),
        on_impact_rule: spec
            .collision_response
            .map(|c| c.on_impact_rule().to_string()),
        buoyancy_rule: spec
            .water_relation
            .map(|w| w.buoyancy_rule().to_string()),
        is_place_upgrade_claim: spec.has_place_binding && !working_assumption,
    }
}
