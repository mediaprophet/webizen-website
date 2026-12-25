//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::knowledge::QuinIndex;
use super::rdf_parse::{
    expand_known_curie_or_iri, local_slug_from_iri, parse_rdf_i64, predicate_matches,
    quin_first_f64, quin_first_text, quin_first_u32, quin_objects, strip_angle_brackets,
    subject_matches, unquote_rdf_literal, CIVICS_NS, MADE_NS,
};
use super::types::{
    ArtefactPhysicsSpec, CollisionResponse, CostEstimateSpec, MountKind, SubstrateKind,
    WaterRelation, DEFAULT_PONTOON_DECK_SURFACE_OFFSET_M, DEFAULT_PONTOON_WATERLINE_OFFSET_M,
    DEFAULT_ROOTED_TRUNK_RADIUS_M,
};
use std::collections::BTreeSet;

/// Discover root artefact subjects (`?s a made:Artefact` / `CivicsFacility` / `DarwinianTaxon`,
/// or `design:rev1` / `<urn:qualia:design:*:rev1>`).
pub fn discover_artefact_roots(index: &QuinIndex) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut roots = Vec::new();

    for ((s, p), objs) in &index.index {
        if predicate_matches(p, &["rdf:type", "a", "https://webizen.au/relation/kind"]) {
            let is_artefact_type = objs.iter().any(|o| {
                let expanded = expand_known_curie_or_iri(o);
                let clean = strip_angle_brackets(o);
                expanded == format!("{MADE_NS}Artefact")
                    || expanded == format!("{MADE_NS}CivicsFacility")
                    || expanded == format!("{CIVICS_NS}Artefact")
                    || clean.ends_with("DarwinianTaxon")
                    || clean == "made:Artefact"
                    || clean == "made:CivicsFacility"
            });
            if is_artefact_type && seen.insert(s.clone()) {
                roots.push(s.clone());
            }
        }
    }

    if roots.is_empty() {
        for ((s, p), _) in &index.index {
            let clean = strip_angle_brackets(s);
            if (clean == "design:rev1"
                || (clean.starts_with("urn:qualia:design:") && clean.ends_with(":rev1"))
                || predicate_matches(
                    p,
                    &[
                        "made:substrate",
                        "civics:substrate",
                        "made:lengthM",
                        "made:collisionResponse",
                    ],
                ))
                && seen.insert(s.clone())
            {
                roots.push(s.clone());
            }
        }
    }

    roots
}

fn extract_cost_estimate(index: &QuinIndex, subject: &str) -> CostEstimateSpec {
    CostEstimateSpec {
        subject: subject.to_string(),
        numeric_value: quin_first_f64(
            index,
            subject,
            &["qudt:numericValue", "civics:numericValue"],
        ),
        unit: quin_first_text(index, subject, &["qudt:unit", "civics:unit"]),
        price_year: quin_objects(index, subject, &["made:priceYear", "civics:priceYear"])
            .into_iter()
            .find_map(|o| parse_rdf_i64(&o)),
        price_status: quin_first_text(index, subject, &["made:priceStatus", "civics:priceStatus"]),
        price_basis: quin_first_text(index, subject, &["made:priceBasis", "civics:priceBasis"]),
    }
}

/// Extract an [`ArtefactPhysicsSpec`] from a [`QuinIndex`], handling both compact CURIEs
/// (`made:substrate`, `design:rev1`, `qudt:numericValue`, `q42:hasAnimationClip`) and full IRIs.
pub fn extract_artefact_spec(
    index: &QuinIndex,
    explicit_subject: Option<&str>,
) -> Result<ArtefactPhysicsSpec, String> {
    let subject = match explicit_subject {
        Some(s) => s.to_string(),
        None => discover_artefact_roots(index)
            .into_iter()
            .next()
            .ok_or_else(|| "QuinIndex contains no made:Artefact or DarwinianTaxon root".to_string())?,
    };

    let types = quin_objects(index, &subject, &["rdf:type", "a"]);
    let is_darwinian_taxon = types
        .iter()
        .any(|t| strip_angle_brackets(t).ends_with("DarwinianTaxon"));

    let mut slug = String::new();
    for id_raw in quin_objects(index, &subject, &["dct:identifier"]) {
        if let Some(found) = local_slug_from_iri(&id_raw) {
            if strip_angle_brackets(&id_raw).starts_with("did:q42:design:") || slug.is_empty() {
                slug = found;
            }
        }
    }
    if slug.is_empty() {
        slug = local_slug_from_iri(&subject).unwrap_or_else(|| {
            strip_angle_brackets(&subject)
                .rsplit([':', '/', '#'])
                .next()
                .unwrap_or("artefact")
                .to_string()
        });
    }

    let label = quin_first_text(
        index,
        &subject,
        &["rdfs:label", "dct:title", "dwc:scientificName"],
    )
    .unwrap_or_else(|| slug.clone());

    let substrate = quin_first_text(index, &subject, &["made:substrate", "civics:substrate"])
        .and_then(|s| SubstrateKind::parse(&s));
    let water_relation =
        quin_first_text(index, &subject, &["made:waterRelation", "civics:waterRelation"])
            .and_then(|s| WaterRelation::parse(&s));
    let collision_response = quin_first_text(
        index,
        &subject,
        &["made:collisionResponse", "civics:collisionResponse"],
    )
    .and_then(|s| CollisionResponse::parse(&s));
    let mount = quin_first_text(index, &subject, &["made:mount", "civics:mount"])
        .and_then(|s| MountKind::parse(&s));

    let cost_refs = quin_objects(
        index,
        &subject,
        &["made:hasCostEstimate", "civics:hasCostEstimate"],
    );
    let mut cost_estimates = Vec::new();
    for cref in &cost_refs {
        cost_estimates.push(extract_cost_estimate(index, cref));
    }
    if cost_estimates.is_empty() {
        // Also check conventional design:capex / design:opex if present without edge matching.
        for fallback in ["design:capex", "design:opex"] {
            if index
                .index
                .keys()
                .any(|(s, _)| subject_matches(s, fallback))
            {
                cost_estimates.push(extract_cost_estimate(index, fallback));
            }
        }
    }

    let ports: Vec<String> = quin_objects(index, &subject, &["made:hasPort", "civics:hasPort"])
        .into_iter()
        .map(|p| unquote_rdf_literal(&p))
        .collect();

    let animation_clips: Vec<String> = quin_objects(
        index,
        &subject,
        &["q42:hasAnimationClip", "made:hasAnimationClip"],
    )
    .into_iter()
    .map(|c| unquote_rdf_literal(&c))
    .filter(|c| !c.is_empty())
    .collect();

    let has_place_binding = !quin_objects(
        index,
        &subject,
        &["civics:claimedOfPlace", "civics:stewardConsent"],
    )
    .is_empty();

    let raw_stem_violations = quin_objects(
        index,
        &subject,
        &["made:stemViolation", "civics:stemViolation"],
    )
    .into_iter()
    .map(|v| unquote_rdf_literal(&v))
    .filter(|v| !v.is_empty())
    .collect();

    let mut spec = ArtefactPhysicsSpec {
        subject: subject.clone(),
        slug,
        label,
        is_darwinian_taxon,
        length_m: quin_first_f64(index, &subject, &["made:lengthM", "civics:lengthM"]),
        width_m: quin_first_f64(index, &subject, &["made:widthM", "civics:widthM"]),
        height_m: quin_first_f64(index, &subject, &["made:heightM", "civics:heightM"]),
        curb_mass_kg: quin_first_f64(index, &subject, &["made:curbMassKg", "civics:curbMassKg"]),
        substrate,
        water_relation,
        collision_response,
        break_impulse_n: quin_first_f64(
            index,
            &subject,
            &["made:breakImpulseN", "civics:breakImpulseN"],
        ),
        mount,
        skid_role: quin_first_text(index, &subject, &["made:skidRole", "civics:skidRole"]),
        bay_count: quin_first_u32(index, &subject, &["made:bayCount", "civics:bayCount"]),
        bay_span: quin_first_u32(index, &subject, &["made:baySpan", "civics:baySpan"]),
        bay_pitch_m: quin_first_f64(index, &subject, &["made:bayPitchM", "civics:bayPitchM"]),
        fits_form_factor: quin_first_text(
            index,
            &subject,
            &["made:fitsFormFactor", "civics:fitsFormFactor"],
        ),
        thermal_export_kw: quin_first_f64(
            index,
            &subject,
            &["made:thermalExportKw", "civics:thermalExportKw"],
        ),
        pathway: quin_first_text(index, &subject, &["made:pathway", "civics:pathway"]),
        product: quin_first_text(index, &subject, &["made:product", "civics:product"]),
        feedstock: quin_first_text(index, &subject, &["made:feedstock", "civics:feedstock"]),
        taxon_label: quin_first_text(
            index,
            &subject,
            &["made:taxonLabel", "civics:taxonLabel", "dwc:scientificName"],
        ),
        soil_role: quin_first_text(index, &subject, &["made:soilRole", "civics:soilRole"]),
        annual_energy_kwh: quin_first_f64(
            index,
            &subject,
            &["made:annualEnergyKWh", "civics:annualEnergyKWh"],
        ),
        has_component_count: quin_objects(
            index,
            &subject,
            &["made:hasComponent", "civics:hasComponent"],
        )
        .len(),
        ports,
        cost_estimates,
        animation_clips,
        has_place_binding,
        raw_stem_violations,
        trunk_radius_m: DEFAULT_ROOTED_TRUNK_RADIUS_M,
        waterline_offset_m: DEFAULT_PONTOON_WATERLINE_OFFSET_M,
        deck_surface_offset_m: DEFAULT_PONTOON_DECK_SURFACE_OFFSET_M,
    };

    // Apply biosphere DarwinianTaxon defaults when no explicit kit predicates exist.
    if spec.is_darwinian_taxon {
        if spec.substrate.is_none() {
            spec.substrate = Some(SubstrateKind::SoilRooted);
        }
        if spec.water_relation.is_none() {
            spec.water_relation = Some(WaterRelation::AboveGrade);
        }
        if spec.collision_response.is_none() {
            spec.collision_response = Some(CollisionResponse::RootedSway);
        }
        if spec.mount.is_none() {
            spec.mount = Some(MountKind::Fixed);
        }
    }

    Ok(spec)
}

pub fn extract_all_artefact_specs(index: &QuinIndex) -> Vec<ArtefactPhysicsSpec> {
    discover_artefact_roots(index)
        .into_iter()
        .filter_map(|root| extract_artefact_spec(index, Some(&root)).ok())
        .collect()
}
