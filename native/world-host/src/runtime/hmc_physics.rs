//! Self-Contained `.hmc` / `.q42` Physics, Water Buoyancy, Collision, ISO-Skid BayBus & Actuation Engine (`WP-C`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Licensed under Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).
//!
//! Pure-Rust deterministic simulation for Community Grounds / Poiesis made-world artefacts
//! and `eco-intent` flora:
//! - Dual CURIE + full-IRI `QuinIndex` extraction (`made:*` / `<urn:qualia:made:*>`, `design:*`, `qudt:*`, `q42:*`, `civics:*`).
//! - Closed-world STEM validation (`evaluate_stem_compliance`) replicating `rules.n3` / `shapes.shacl.ttl`.
//! - `ZoneWaterField`: `Q42EMF64` v4 header/brick parsing with analytical Cotter River + `natural-pool` / `reed-bed-wetland` fallback,
//!   live `Afloat` pontoon buoyancy (`waterline_y + 0.22 + wave_heave_m + load_sink_m`), walkable pontoon deck,
//!   and `PlayerWaterState` (`Dry` / `Wading` / `Swimming`).
//! - Collision & impact resolution (`StaticStop` rotated OBB + slide, `RootedSway` trunk cylinder + damped `ω = 3.4 rad/s` + ambient breeze,
//!   `YieldThenStop` moored horizontal displacement <= `0.35 m` + contact bob, `Breakable` impulse threshold fracture & epoch reset).
//! - ISO-Skid 6-bay (`0.90 m` pitch) rack seating and `BayBus` net `thermal_export_kw` solver.
//! - Safe `zone.vibe` (`crate::policy::evaluate`) and module-less `actuation.vibe` evaluation.

use super::instances::Placement;
use super::knowledge::QuinIndex;
use super::locomotion::{catchment_height_at, catchment_river_x};
use crate::policy::evaluate;
use qualia_core_db::vibe_host::PoetSnapshot;
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use std::collections::BTreeSet;
use std::f64::consts::TAU;

// ---------------------------------------------------------------------------
// Physical & Architectural Constants
// ---------------------------------------------------------------------------

pub const DEFAULT_EXPLORER_MASS_KG: f64 = 80.0;
pub const DEFAULT_VEHICLE_MASS_KG: f64 = 2_450.0;
pub const DEFAULT_ACTOR_RADIUS_M: f64 = 0.35;
pub const DEFAULT_ACTOR_HEIGHT_M: f64 = 1.75;

pub const DEFAULT_PONTOON_WATERLINE_OFFSET_M: f64 = 0.22;
pub const DEFAULT_PONTOON_PLAYER_SINK_M: f64 = 0.04;
pub const DEFAULT_PONTOON_DECK_SURFACE_OFFSET_M: f64 = 0.50;

pub const DEFAULT_ROOTED_TRUNK_RADIUS_M: f64 = 0.28;
pub const TREE_SWAY_OMEGA_RAD_S: f64 = 3.4;
pub const TREE_SWAY_DAMPING_ZETA: f64 = 0.24;
pub const TREE_BREEZE_AMPLITUDE_RAD: f64 = 0.018;

pub const YIELD_MOORED_MAX_OFFSET_M: f64 = 0.35;

pub const ISO_SKID_BAY_COUNT: u32 = 6;
pub const ISO_SKID_BAY_PITCH_M: f64 = 0.90;

pub const COTTER_RIVER_WATERLINE_Y_M: f64 = 0.24;
pub const WATER_WADE_MIN_DEPTH_M: f64 = 0.15;
pub const WATER_SWIM_MIN_DEPTH_M: f64 = 1.15;

pub const Q42_EMF_MAGIC: [u8; 8] = *b"Q42EMF64";

const RDF_NS: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const RDFS_NS: &str = "http://www.w3.org/2000/01/rdf-schema#";
const DCT_NS: &str = "http://purl.org/dc/terms/";
const QUDT_NS: &str = "http://qudt.org/schema/qudt/";
const UNIT_NS: &str = "http://qudt.org/vocab/unit/";
const MADE_NS: &str = "urn:qualia:made:";
const Q42_NS: &str = "urn:qualia:ontology:";
const KIT_NS: &str = "urn:qualia:design:community-grounds-kit:";
const CIVICS_NS: &str = "https://civics.au/ns/grounds#";
const DWC_NS: &str = "http://rs.tdwg.org/dwc/terms/";

// ---------------------------------------------------------------------------
// Core Placement, Water, Collision & Mount Enums
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubstrateKind {
    EngineeredPad,
    CompactedGrade,
    SoilFootings,
    SoilRooted,
    SoilBed,
    WaterSurface,
}

impl SubstrateKind {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "engineered_pad" | "engineered-pad" => Some(Self::EngineeredPad),
            "compacted_grade" | "compacted-grade" => Some(Self::CompactedGrade),
            "soil_footings" | "soil-footings" => Some(Self::SoilFootings),
            "soil_rooted" | "soil-rooted" => Some(Self::SoilRooted),
            "soil_bed" | "soil-bed" => Some(Self::SoilBed),
            "water_surface" | "water-surface" => Some(Self::WaterSurface),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::EngineeredPad => "engineered_pad",
            Self::CompactedGrade => "compacted_grade",
            Self::SoilFootings => "soil_footings",
            Self::SoilRooted => "soil_rooted",
            Self::SoilBed => "soil_bed",
            Self::WaterSurface => "water_surface",
        }
    }

    pub const fn placement_rule(self) -> &'static str {
        match self {
            Self::EngineeredPad => "sit_slab_on_grade",
            Self::CompactedGrade => "sit_skid_on_grade",
            Self::SoilFootings => "footings_into_grade",
            Self::SoilRooted => "roots_below_grade_crown_above",
            Self::SoilBed => "bed_on_grade",
            Self::WaterSurface => "float_on_waterline",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaterRelation {
    AboveGrade,
    Afloat,
}

impl WaterRelation {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "above_grade" | "above-grade" => Some(Self::AboveGrade),
            "afloat" => Some(Self::Afloat),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AboveGrade => "above_grade",
            Self::Afloat => "afloat",
        }
    }

    pub const fn buoyancy_rule(self) -> &'static str {
        match self {
            Self::AboveGrade => "none",
            Self::Afloat => "displace",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CollisionResponse {
    StaticStop,
    Breakable,
    RootedSway,
    YieldThenStop,
}

impl CollisionResponse {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "static_stop" | "static-stop" => Some(Self::StaticStop),
            "breakable" => Some(Self::Breakable),
            "rooted_sway" | "rooted-sway" => Some(Self::RootedSway),
            "yield_then_stop" | "yield-then-stop" => Some(Self::YieldThenStop),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::StaticStop => "static_stop",
            Self::Breakable => "breakable",
            Self::RootedSway => "rooted_sway",
            Self::YieldThenStop => "yield_then_stop",
        }
    }

    pub const fn on_impact_rule(self) -> &'static str {
        match self {
            Self::StaticStop => "stop_actor",
            Self::Breakable => "fracture_if_impulse_exceeds_breakImpulseN",
            Self::RootedSway => "sway_then_stop",
            Self::YieldThenStop => "push_then_stop",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MountKind {
    Fixed,
    IsoSkid,
    SkidBay,
}

impl MountKind {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "fixed" => Some(Self::Fixed),
            "iso_skid" | "iso-skid" => Some(Self::IsoSkid),
            "skid_bay" | "skid-bay" => Some(Self::SkidBay),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fixed => "fixed",
            Self::IsoSkid => "iso_skid",
            Self::SkidBay => "skid_bay",
        }
    }

    pub const fn placement_rule(self) -> &'static str {
        match self {
            Self::Fixed => "fixed_in_place",
            Self::IsoSkid => "sit_skid_on_grade_lift_out",
            Self::SkidBay => "seat_in_iso_skid_bay",
        }
    }
}

// ---------------------------------------------------------------------------
// Dual CURIE + Full-IRI QuinIndex Extraction
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CostEstimateSpec {
    pub subject: String,
    pub numeric_value: Option<f64>,
    pub unit: Option<String>,
    pub price_year: Option<i64>,
    pub price_status: Option<String>,
    pub price_basis: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArtefactPhysicsSpec {
    pub subject: String,
    pub slug: String,
    pub label: String,
    pub is_darwinian_taxon: bool,
    pub length_m: Option<f64>,
    pub width_m: Option<f64>,
    pub height_m: Option<f64>,
    pub curb_mass_kg: Option<f64>,
    pub substrate: Option<SubstrateKind>,
    pub water_relation: Option<WaterRelation>,
    pub collision_response: Option<CollisionResponse>,
    pub break_impulse_n: Option<f64>,
    pub mount: Option<MountKind>,
    pub skid_role: Option<String>,
    pub bay_count: Option<u32>,
    pub bay_span: Option<u32>,
    pub bay_pitch_m: Option<f64>,
    pub fits_form_factor: Option<String>,
    pub thermal_export_kw: Option<f64>,
    pub pathway: Option<String>,
    pub product: Option<String>,
    pub feedstock: Option<String>,
    pub taxon_label: Option<String>,
    pub soil_role: Option<String>,
    pub annual_energy_kwh: Option<f64>,
    pub has_component_count: usize,
    pub ports: Vec<String>,
    pub cost_estimates: Vec<CostEstimateSpec>,
    pub animation_clips: Vec<String>,
    pub has_place_binding: bool,
    pub raw_stem_violations: Vec<String>,
    pub trunk_radius_m: f64,
    pub waterline_offset_m: f64,
    pub deck_surface_offset_m: f64,
}

impl Default for ArtefactPhysicsSpec {
    fn default() -> Self {
        Self {
            subject: String::new(),
            slug: String::new(),
            label: String::new(),
            is_darwinian_taxon: false,
            length_m: None,
            width_m: None,
            height_m: None,
            curb_mass_kg: None,
            substrate: None,
            water_relation: None,
            collision_response: None,
            break_impulse_n: None,
            mount: None,
            skid_role: None,
            bay_count: None,
            bay_span: None,
            bay_pitch_m: None,
            fits_form_factor: None,
            thermal_export_kw: None,
            pathway: None,
            product: None,
            feedstock: None,
            taxon_label: None,
            soil_role: None,
            annual_energy_kwh: None,
            has_component_count: 0,
            ports: Vec::new(),
            cost_estimates: Vec::new(),
            animation_clips: Vec::new(),
            has_place_binding: false,
            raw_stem_violations: Vec::new(),
            trunk_radius_m: DEFAULT_ROOTED_TRUNK_RADIUS_M,
            waterline_offset_m: DEFAULT_PONTOON_WATERLINE_OFFSET_M,
            deck_surface_offset_m: DEFAULT_PONTOON_DECK_SURFACE_OFFSET_M,
        }
    }
}

fn strip_angle_brackets(raw: &str) -> &str {
    let t = raw.trim();
    t.strip_prefix('<')
        .and_then(|s| s.strip_suffix('>'))
        .unwrap_or(t)
}

fn unquote_rdf_literal(raw: &str) -> String {
    let t = raw.trim();
    if let Some(stripped) = t.strip_prefix('"') {
        // Handle "value"@lang, "value"^^xsd:type, or "value"^^<...> with escaped quotes.
        let mut out = String::with_capacity(stripped.len());
        let mut escaped = false;
        for ch in stripped.chars() {
            if escaped {
                match ch {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    _ => out.push(ch),
                }
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                return out;
            } else {
                out.push(ch);
            }
        }
    }
    strip_angle_brackets(t).to_string()
}

fn parse_rdf_f64(raw: &str) -> Option<f64> {
    let text = unquote_rdf_literal(raw);
    let n = text.trim().parse::<f64>().ok()?;
    n.is_finite().then_some(n)
}

fn parse_rdf_i64(raw: &str) -> Option<i64> {
    let text = unquote_rdf_literal(raw);
    if let Ok(i) = text.trim().parse::<i64>() {
        return Some(i);
    }
    let f = text.trim().parse::<f64>().ok()?;
    if f.is_finite() && f.fract() == 0.0 && f >= i64::MIN as f64 && f <= i64::MAX as f64 {
        Some(f as i64)
    } else {
        None
    }
}

fn expand_known_curie_or_iri(raw: &str) -> String {
    let s = strip_angle_brackets(raw);
    if s == "a" {
        return format!("{RDF_NS}type");
    }
    for (prefix, ns) in [
        ("rdf:", RDF_NS),
        ("rdfs:", RDFS_NS),
        ("dct:", DCT_NS),
        ("qudt:", QUDT_NS),
        ("unit:", UNIT_NS),
        ("made:", MADE_NS),
        ("q42:", Q42_NS),
        ("kit:", KIT_NS),
        ("civics:", CIVICS_NS),
        ("dwc:", DWC_NS),
    ] {
        if let Some(local) = s.strip_prefix(prefix) {
            return format!("{ns}{local}");
        }
    }
    s.to_string()
}

fn terms_equivalent(a: &str, b: &str) -> bool {
    let sa = strip_angle_brackets(a);
    let sb = strip_angle_brackets(b);
    if sa == sb {
        return true;
    }
    expand_known_curie_or_iri(sa) == expand_known_curie_or_iri(sb)
}

fn predicate_matches(pred_raw: &str, aliases: &[&str]) -> bool {
    let p_clean = strip_angle_brackets(pred_raw);
    let p_expanded = expand_known_curie_or_iri(p_clean);
    aliases.iter().any(|alias| {
        let a_clean = strip_angle_brackets(alias);
        p_clean == a_clean || p_expanded == expand_known_curie_or_iri(a_clean)
    })
}

fn subject_matches(subj_raw: &str, target: &str) -> bool {
    if terms_equivalent(subj_raw, target) {
        return true;
    }
    // Also allow compact `design:rev1` to match `<urn:qualia:design:<slug>:rev1>` if one side is a CURIE.
    let a = strip_angle_brackets(subj_raw);
    let b = strip_angle_brackets(target);
    if let Some(local_a) = a.strip_prefix("design:") {
        if b.starts_with("urn:qualia:design:") && b.ends_with(&format!(":{local_a}")) {
            return true;
        }
    }
    if let Some(local_b) = b.strip_prefix("design:") {
        if a.starts_with("urn:qualia:design:") && a.ends_with(&format!(":{local_b}")) {
            return true;
        }
    }
    false
}

fn quin_objects(index: &QuinIndex, subject: &str, predicate_aliases: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for ((s, p), objs) in &index.index {
        if subject_matches(s, subject) && predicate_matches(p, predicate_aliases) {
            out.extend(objs.iter().cloned());
        }
    }
    out
}

fn quin_first_text(index: &QuinIndex, subject: &str, predicate_aliases: &[&str]) -> Option<String> {
    quin_objects(index, subject, predicate_aliases)
        .into_iter()
        .map(|o| unquote_rdf_literal(&o))
        .find(|s| !s.is_empty())
}

fn quin_first_f64(index: &QuinIndex, subject: &str, predicate_aliases: &[&str]) -> Option<f64> {
    quin_objects(index, subject, predicate_aliases)
        .into_iter()
        .find_map(|o| parse_rdf_f64(&o))
}

fn quin_first_u32(index: &QuinIndex, subject: &str, predicate_aliases: &[&str]) -> Option<u32> {
    quin_objects(index, subject, predicate_aliases)
        .into_iter()
        .find_map(|o| parse_rdf_i64(&o))
        .and_then(|v| u32::try_from(v).ok())
}

fn local_slug_from_iri(raw: &str) -> Option<String> {
    let s = strip_angle_brackets(raw);
    if let Some(rest) = s.strip_prefix("did:q42:design:") {
        return Some(rest.replace('_', "-"));
    }
    if let Some(rest) = s.strip_prefix("urn:qualia:design:") {
        let slug = rest.split(':').next().unwrap_or(rest).trim();
        if !slug.is_empty() {
            return Some(slug.to_string());
        }
    }
    None
}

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

// ---------------------------------------------------------------------------
// Water Field, Q42EMF64 Parser & Buoyancy (`ZoneWaterField`)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WaterBasin {
    pub id: String,
    pub center_xz: [f64; 2],
    pub half_extents_xz: [f64; 2],
    pub yaw_rad: f64,
    pub waterline_y: f64,
    pub max_depth_m: f64,
    pub flow_xz: [f64; 2],
    pub wave_amp_m: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EmfWaterBrickSample {
    pub x: f64,
    pub z: f64,
    pub waterline_y: f64,
    pub grade_y: f64,
    pub flow_xz: [f64; 2],
    pub cell_radius_m: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WaterSample {
    pub has_water: bool,
    pub waterline_y: f64,
    pub depth_m: f64,
    pub flow_xz: [f64; 2],
    pub wave_heave_m: f64,
    pub wave_pitch_rad: f64,
    pub wave_roll_rad: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum PlayerWaterState {
    Dry,
    Wading { depth_m: f64, drag_factor: f64 },
    Swimming { waterline_y: f64, flow_xz: [f64; 2] },
}

#[derive(Clone, Debug, Default)]
pub struct ZoneWaterField {
    pub emf_verified: bool,
    pub emf_version: u16,
    pub emf_brick_count: u32,
    pub emf_samples: Vec<EmfWaterBrickSample>,
    pub basins: Vec<WaterBasin>,
}

fn crc32c_castagnoli(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0x82F6_3B78 & mask);
        }
    }
    !crc
}

#[inline]
fn read_u16le(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

#[inline]
fn read_u32le(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

#[inline]
fn read_u64le(b: &[u8], off: usize) -> u64 {
    u64::from_le_bytes([
        b[off],
        b[off + 1],
        b[off + 2],
        b[off + 3],
        b[off + 4],
        b[off + 5],
        b[off + 6],
        b[off + 7],
    ])
}

#[inline]
fn read_f32le(b: &[u8], off: usize) -> f32 {
    f32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

#[inline]
fn read_f64le(b: &[u8], off: usize) -> f64 {
    f64::from_le_bytes([
        b[off],
        b[off + 1],
        b[off + 2],
        b[off + 3],
        b[off + 4],
        b[off + 5],
        b[off + 6],
        b[off + 7],
    ])
}

impl ZoneWaterField {
    pub fn new() -> Self {
        Self::default()
    }

    /// Parse `water-and-grade.emf` (`Q42EMF64` v4 header + float bricks) and retain
    /// analytical Cotter River + `natural-pool` / `reed-bed-wetland` basin evaluation.
    pub fn from_emf_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 128 || bytes[..8] != Q42_EMF_MAGIC {
            return Err("Invalid Q42EMF64 magic or header shorter than 128 bytes".into());
        }
        let version = read_u16le(bytes, 8);
        let header_bytes = read_u16le(bytes, 10);
        let flags = read_u32le(bytes, 12);
        let file_bytes = read_u64le(bytes, 16);
        let directory_offset = read_u64le(bytes, 24);
        let brick_count = read_u32le(bytes, 32);
        let dir_entry_bytes = read_u16le(bytes, 36);
        let dir_schema_version = read_u16le(bytes, 38);
        let metadata_offset = read_u64le(bytes, 40);
        let metadata_len = read_u64le(bytes, 48);
        let stored_crc = read_u32le(bytes, 124);

        if version != 4
            || header_bytes != 128
            || (flags & !1) != 0
            || directory_offset != 128
            || dir_entry_bytes != 128
            || dir_schema_version != 1
            || brick_count == 0
            || brick_count > 4096
        {
            return Err(format!(
                "Unsupported Q42EMF64 v4 header fields (version={version}, hdr={header_bytes}, bricks={brick_count})"
            ));
        }

        if file_bytes > bytes.len() as u64 {
            return Err("Q42EMF64 file_bytes exceeds buffer length".into());
        }
        let dir_bytes = u64::from(brick_count)
            .checked_mul(128)
            .ok_or_else(|| "Q42EMF64 directory overflow".to_string())?;
        let expected_meta_start = 128u64
            .checked_add(dir_bytes)
            .ok_or_else(|| "Q42EMF64 metadata offset overflow".to_string())?;
        if metadata_offset != expected_meta_start
            || metadata_offset
                .checked_add(metadata_len)
                .ok_or_else(|| "Q42EMF64 metadata end overflow".to_string())?
                > file_bytes
        {
            return Err("Q42EMF64 metadata bounds invalid".into());
        }

        if stored_crc != 0 {
            let mut hdr_copy = [0u8; 128];
            hdr_copy.copy_from_slice(&bytes[..128]);
            hdr_copy[124..128].fill(0);
            let computed = crc32c_castagnoli(&hdr_copy);
            if computed != stored_crc {
                return Err(format!(
                    "Q42EMF64 header CRC-32C mismatch (stored {stored_crc:#010x}, computed {computed:#010x})"
                ));
            }
        }

        let mut samples = Vec::new();
        for idx in 0..(brick_count as usize) {
            let off = 128 + idx * 128;
            let row = &bytes[off..off + 128];
            let row_crc = read_u32le(row, 124);
            if row_crc != 0 {
                let mut row_copy = [0u8; 128];
                row_copy.copy_from_slice(row);
                row_copy[124..128].fill(0);
                let computed = crc32c_castagnoli(&row_copy);
                if computed != row_crc {
                    return Err(format!("Q42EMF64 directory entry {idx} CRC-32C mismatch"));
                }
            }
            let payload_offset = read_u64le(row, 40) as usize;
            let stored_bytes = read_u64le(row, 48) as usize;
            let record_count = read_u64le(row, 64) as usize;
            let stride = read_u32le(row, 72) as usize;
            let codec = read_u16le(row, 76);
            if codec != 0 || stride == 0 || record_count == 0 {
                continue;
            }
            let Some(payload_end) = payload_offset.checked_add(stored_bytes) else {
                continue;
            };
            if payload_end > bytes.len() || record_count.saturating_mul(stride) > stored_bytes {
                continue;
            }
            let payload = &bytes[payload_offset..payload_end];
            // Decode uncompressed float bricks (`stride == 24`: 6xf32, `stride == 48`: 6xf64, `stride == 16`: 4xf32).
            for rec_i in 0..record_count.min(16_384) {
                let r = &payload[rec_i * stride..(rec_i + 1) * stride];
                if stride == 24 {
                    let x = read_f32le(r, 0) as f64;
                    let z = read_f32le(r, 4) as f64;
                    let waterline_y = read_f32le(r, 8) as f64;
                    let grade_y = read_f32le(r, 12) as f64;
                    let fx = read_f32le(r, 16) as f64;
                    let fz = read_f32le(r, 20) as f64;
                    if [x, z, waterline_y, grade_y, fx, fz]
                        .iter()
                        .all(|v| v.is_finite())
                    {
                        samples.push(EmfWaterBrickSample {
                            x,
                            z,
                            waterline_y,
                            grade_y,
                            flow_xz: [fx, fz],
                            cell_radius_m: 3.0,
                        });
                    }
                } else if stride == 48 {
                    let x = read_f64le(r, 0);
                    let z = read_f64le(r, 8);
                    let waterline_y = read_f64le(r, 16);
                    let grade_y = read_f64le(r, 24);
                    let fx = read_f64le(r, 32);
                    let fz = read_f64le(r, 40);
                    if [x, z, waterline_y, grade_y, fx, fz]
                        .iter()
                        .all(|v| v.is_finite())
                    {
                        samples.push(EmfWaterBrickSample {
                            x,
                            z,
                            waterline_y,
                            grade_y,
                            flow_xz: [fx, fz],
                            cell_radius_m: 3.0,
                        });
                    }
                }
            }
        }

        Ok(Self {
            emf_verified: true,
            emf_version: version,
            emf_brick_count: brick_count,
            emf_samples: samples,
            basins: Vec::new(),
        })
    }

    pub fn register_basin(&mut self, basin: WaterBasin) {
        self.basins.retain(|b| b.id != basin.id);
        self.basins.push(basin);
    }

    /// Automatically register a water basin when placing a `natural-pool` or `reed-bed-wetland`.
    pub fn register_artefact_basin(
        &mut self,
        instance_id: &str,
        spec: &ArtefactPhysicsSpec,
        center: [f64; 3],
        yaw_rad: f64,
    ) {
        let slug = spec.slug.as_str();
        let is_pool = slug == "natural-pool";
        let is_wetland = slug == "reed-bed-wetland";
        if !is_pool && !is_wetland {
            return;
        }
        let half_len = (spec.length_m.unwrap_or(if is_pool { 5.2 } else { 4.36 }) * 0.5)
            .clamp(0.5, 25.0);
        let half_wid = (spec.width_m.unwrap_or(if is_pool { 3.16 } else { 2.10 }) * 0.5)
            .clamp(0.5, 25.0);
        let max_depth = if is_pool { 1.35 } else { 0.36 };
        let waterline_y = center[1] + if is_pool { 0.25 } else { 0.18 };
        self.register_basin(WaterBasin {
            id: instance_id.to_string(),
            center_xz: [center[0], center[2]],
            half_extents_xz: [half_len * 0.85, half_wid * 0.85],
            yaw_rad,
            waterline_y,
            max_depth_m: max_depth,
            flow_xz: [0.02, 0.0],
            wave_amp_m: if is_pool { 0.012 } else { 0.006 },
        });
    }

    /// Sample water surface, depth, current velocity, and gentle wave kinematics at `(x, z)`.
    pub fn sample_water(&self, x: f64, z: f64, terrain_y: f64, time_s: f64) -> WaterSample {
        let t = if time_s.is_finite() { time_s } else { 0.0 };
        let ground_y = if terrain_y.is_finite() {
            terrain_y
        } else {
            catchment_height_at(x, z)
        };

        // 1. Check explicit Q42EMF64 brick samples if present and covering (x, z).
        let mut best_emf: Option<(f64, &EmfWaterBrickSample)> = None;
        for sample in &self.emf_samples {
            let d = (x - sample.x).hypot(z - sample.z);
            let closer = match best_emf {
                None => true,
                Some((best_d, _)) => d < best_d,
            };
            if d <= sample.cell_radius_m && closer {
                best_emf = Some((d, sample));
            }
        }
        if let Some((_, emf)) = best_emf {
            let depth = (emf.waterline_y - emf.grade_y.min(ground_y)).max(0.0);
            if depth > 0.01 {
                let (heave, pitch, roll) = evaluate_wave_kinematics(x, z, t, 0.032);
                return WaterSample {
                    has_water: true,
                    waterline_y: emf.waterline_y,
                    depth_m: depth,
                    flow_xz: emf.flow_xz,
                    wave_heave_m: heave,
                    wave_pitch_rad: pitch,
                    wave_roll_rad: roll,
                };
            }
        }

        // 2. Check registered Community Grounds basins (`natural-pool` / `reed-bed-wetland`).
        for basin in &self.basins {
            let dx = x - basin.center_xz[0];
            let dz = z - basin.center_xz[1];
            let (sy, cy) = basin.yaw_rad.sin_cos();
            let lx = dx * cy - dz * sy;
            let lz = dx * sy + dz * cy;
            if lx.abs() <= basin.half_extents_xz[0] && lz.abs() <= basin.half_extents_xz[1] {
                let edge_x = 1.0 - (lx.abs() / basin.half_extents_xz[0]).powi(2);
                let edge_z = 1.0 - (lz.abs() / basin.half_extents_xz[1]).powi(2);
                let profile = (edge_x.max(0.0) * edge_z.max(0.0)).sqrt();
                let depth = (basin.max_depth_m * (0.55 + 0.45 * profile)).max(0.05);
                let (heave, pitch, roll) = evaluate_wave_kinematics(x, z, t, basin.wave_amp_m);
                return WaterSample {
                    has_water: true,
                    waterline_y: basin.waterline_y,
                    depth_m: depth,
                    flow_xz: basin.flow_xz,
                    wave_heave_m: heave,
                    wave_pitch_rad: pitch,
                    wave_roll_rad: roll,
                };
            }
        }

        // 3. Analytical Cotter River channel fallback (`terrain-v2/build_terrain_v2.py` parity).
        if z.abs() <= 295.0 {
            let rx = catchment_river_x(z);
            let w_ch = 4.8 + 2.0 * (z * 0.023 + 0.4).sin().powi(2);
            let half_w = w_ch + 2.6;
            let dist_from_center = (x - rx).abs();
            if dist_from_center <= half_w {
                let depth_from_terrain = (COTTER_RIVER_WATERLINE_Y_M - ground_y).max(0.0);
                // Inside central channel core, preserve minimum navigable depth even if sampled on coarse terrain.
                let channel_core_depth = if dist_from_center <= w_ch * 0.65 {
                    (1.25 * (1.0 - (dist_from_center / (w_ch * 0.75)).powi(2)).max(0.15)).max(depth_from_terrain)
                } else {
                    depth_from_terrain
                };
                if channel_core_depth > 0.01 {
                    let rx_ahead = catchment_river_x(z + 0.5);
                    let tx = rx_ahead - rx;
                    let tz = 0.5;
                    let tlen = tx.hypot(tz).max(1e-6);
                    let speed = 0.42;
                    let (heave, pitch, roll) = evaluate_wave_kinematics(x, z, t, 0.035);
                    return WaterSample {
                        has_water: true,
                        waterline_y: COTTER_RIVER_WATERLINE_Y_M,
                        depth_m: channel_core_depth,
                        flow_xz: [(tx / tlen) * speed, (tz / tlen) * speed],
                        wave_heave_m: heave,
                        wave_pitch_rad: pitch,
                        wave_roll_rad: roll,
                    };
                }
            }
        }

        WaterSample::default()
    }
}

fn evaluate_wave_kinematics(x: f64, z: f64, time_s: f64, amp: f64) -> (f64, f64, f64) {
    let p1 = x * 0.65 + z * 0.45 + time_s * 1.85;
    let p2 = x * 0.32 - z * 0.78 + time_s * 1.15;
    let heave = amp * (0.65 * p1.sin() + 0.35 * p2.cos());
    let dh_dx = amp * (0.65 * 0.65 * p1.cos() - 0.35 * 0.32 * p2.sin());
    let dh_dz = amp * (0.65 * 0.45 * p1.cos() + 0.35 * 0.78 * p2.sin());
    let pitch = (-dh_dz).atan().clamp(-0.045, 0.045);
    let roll = dh_dx.atan().clamp(-0.045, 0.045);
    (heave, pitch, roll)
}

/// Evaluate player water immersion state when off any floating pontoon deck.
pub fn evaluate_player_water_state(
    sample: &WaterSample,
    on_floating_deck: bool,
) -> PlayerWaterState {
    if on_floating_deck || !sample.has_water || sample.depth_m <= WATER_WADE_MIN_DEPTH_M {
        PlayerWaterState::Dry
    } else if sample.depth_m > WATER_SWIM_MIN_DEPTH_M {
        PlayerWaterState::Swimming {
            waterline_y: sample.waterline_y,
            flow_xz: sample.flow_xz,
        }
    } else {
        let t = ((sample.depth_m - WATER_WADE_MIN_DEPTH_M)
            / (WATER_SWIM_MIN_DEPTH_M - WATER_WADE_MIN_DEPTH_M))
            .clamp(0.0, 1.0);
        let drag_factor = 0.85 - t * 0.37;
        PlayerWaterState::Wading {
            depth_m: sample.depth_m,
            drag_factor,
        }
    }
}

// ---------------------------------------------------------------------------
// Geometry & Quaternion Helpers
// ---------------------------------------------------------------------------

#[inline]
fn yaw_axes_xz(yaw_rad: f64) -> ([f64; 2], [f64; 2]) {
    let (sy, cy) = yaw_rad.sin_cos();
    // Matches `play.rs::quat_rotate([0, sin(yaw/2), 0, cos(yaw/2)], v)`.
    ([cy, -sy], [sy, cy])
}

fn quat_yaw_pitch_roll(yaw: f64, pitch: f64, roll: f64) -> [f64; 4] {
    let qy = [0.0, (yaw * 0.5).sin(), 0.0, (yaw * 0.5).cos()];
    let qp = [(pitch * 0.5).sin(), 0.0, 0.0, (pitch * 0.5).cos()];
    let qr = [0.0, 0.0, (roll * 0.5).sin(), (roll * 0.5).cos()];
    let q = quat_mul(quat_mul(qy, qp), qr);
    normalize_quat(q)
}

fn quat_mul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

fn normalize_quat(q: [f64; 4]) -> [f64; 4] {
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if n > 1e-12 && n.is_finite() {
        [q[0] / n, q[1] / n, q[2] / n, q[3] / n]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

fn local_xz_in_obb(
    point_xz: [f64; 2],
    center_xz: [f64; 2],
    yaw_rad: f64,
) -> ([f64; 2], [f64; 2], [f64; 2]) {
    let (axis_x, axis_z) = yaw_axes_xz(yaw_rad);
    let dx = point_xz[0] - center_xz[0];
    let dz = point_xz[1] - center_xz[1];
    let lx = dx * axis_x[0] + dz * axis_x[1];
    let lz = dx * axis_z[0] + dz * axis_z[1];
    ([lx, lz], axis_x, axis_z)
}

// ---------------------------------------------------------------------------
// Pontoon Afloat Buoyancy Placement
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PontoonFloatPose {
    pub translation: [f64; 3],
    pub rotation: [f64; 4],
    pub waterline_y: f64,
    pub deck_top_y: f64,
    pub load_sink_m: f64,
    pub player_on_deck: bool,
}

/// Compute live floating placement (`y = sample.waterline_y + 0.22 + wave_heave_m + load_sink_m`)
/// and check whether the player stands cleanly on the pontoon's walkable deck (`deck_top_y`).
pub fn compute_afloat_placement(
    center_xz: [f64; 2],
    yaw_rad: f64,
    length_m: f64,
    width_m: f64,
    waterline_offset_m: f64,
    deck_surface_offset_m: f64,
    yield_offset_xz: [f64; 2],
    contact_bob_y_m: f64,
    water_field: &ZoneWaterField,
    terrain_y: f64,
    player_pos_opt: Option<[f64; 3]>,
    actor_mass_kg: f64,
    time_s: f64,
) -> PontoonFloatPose {
    let wx = center_xz[0] + yield_offset_xz[0];
    let wz = center_xz[1] + yield_offset_xz[1];
    let sample = water_field.sample_water(wx, wz, terrain_y, time_s);
    let wl = if sample.has_water {
        sample.waterline_y
    } else {
        COTTER_RIVER_WATERLINE_Y_M
    };

    let half_len = (length_m * 0.5).max(0.25);
    let half_wid = (width_m * 0.5).max(0.25);

    let base_y = wl + waterline_offset_m + sample.wave_heave_m + contact_bob_y_m;
    let approx_deck_y = base_y + deck_surface_offset_m;

    let player_on_deck = player_pos_opt.is_some_and(|p| {
        let (local, _, _) = local_xz_in_obb([p[0], p[2]], [wx, wz], yaw_rad);
        let inside_xz = local[0].abs() <= half_len + 0.15 && local[1].abs() <= half_wid + 0.15;
        inside_xz && p[1] >= approx_deck_y - 0.55 && p[1] <= approx_deck_y + 1.65
    });

    let load_sink_m = if player_on_deck {
        -DEFAULT_PONTOON_PLAYER_SINK_M * (actor_mass_kg / DEFAULT_EXPLORER_MASS_KG).clamp(0.5, 2.5)
    } else {
        0.0
    };

    let live_y = base_y + load_sink_m;
    let deck_top_y = live_y + deck_surface_offset_m;
    let rotation = quat_yaw_pitch_roll(yaw_rad, sample.wave_pitch_rad, sample.wave_roll_rad);

    PontoonFloatPose {
        translation: [wx, live_y, wz],
        rotation,
        waterline_y: wl,
        deck_top_y,
        load_sink_m,
        player_on_deck,
    }
}

// ---------------------------------------------------------------------------
// ISO-Skid 6-Bay Rack & BayBus Thermal Solver
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BayModuleInput {
    pub id: String,
    pub bay_index: u32,
    pub bay_span: u32,
    pub thermal_export_kw: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeatedBayModule {
    pub id: String,
    pub bay_index: u32,
    pub bay_span: u32,
    pub local_bay_offset_m: f64,
    pub world_translation: [f64; 3],
    pub world_rotation: [f64; 4],
    pub thermal_export_kw: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SkidRackAssembly {
    pub rack_id: String,
    pub seated_modules: Vec<SeatedBayModule>,
    pub occupied_bays: [bool; 6],
    pub net_thermal_export_kw: f64,
    pub exported_heat_kw: f64,
    pub imported_heat_kw: f64,
    pub bay_bus_coupled: bool,
}

/// Compute local bay center offset along the 6-bay ISO-20ft rack axis (`0.90 m` pitch):
/// `z_bay = -2.25 + (bay_index as f64 + 0.5 * bay_span as f64 - 0.5) * 0.90`.
pub fn iso_skid_bay_offset_m(bay_index: u32, bay_span: u32) -> Result<f64, String> {
    if !(1..=2).contains(&bay_span) {
        return Err("bay_span_exceeds_two".to_string());
    }
    if bay_index + bay_span > ISO_SKID_BAY_COUNT {
        return Err(format!(
            "Bay allocation [{}, {}) exceeds 6-bay iso_skid_20 rack",
            bay_index,
            bay_index + bay_span
        ));
    }
    Ok(-2.25 + (bay_index as f64 + 0.5 * bay_span as f64 - 0.5) * ISO_SKID_BAY_PITCH_M)
}

/// Seat `SkidBay` modules into a parent `skid-iso-20` rack and compute rack-level net `thermal_export_kw`.
pub fn solve_skid_rack_bay_bus(
    rack_id: &str,
    rack_translation: [f64; 3],
    rack_yaw_rad: f64,
    modules: &[BayModuleInput],
) -> Result<SkidRackAssembly, String> {
    let mut occupied = [false; 6];
    let mut seated = Vec::with_capacity(modules.len());
    let (axis_x, _) = yaw_axes_xz(rack_yaw_rad);
    let rot = quat_yaw_pitch_roll(rack_yaw_rad, 0.0, 0.0);

    let mut net_kw = 0.0;
    let mut exported_kw = 0.0;
    let mut imported_kw = 0.0;

    for m in modules {
        let offset_m = iso_skid_bay_offset_m(m.bay_index, m.bay_span)?;
        for slot in m.bay_index..(m.bay_index + m.bay_span) {
            if occupied[slot as usize] {
                return Err(format!("ISO-skid bay {slot} already occupied"));
            }
            occupied[slot as usize] = true;
        }
        let world_translation = [
            rack_translation[0] + axis_x[0] * offset_m,
            rack_translation[1] + 0.23,
            rack_translation[2] + axis_x[1] * offset_m,
        ];
        if m.thermal_export_kw.is_finite() {
            net_kw += m.thermal_export_kw;
            if m.thermal_export_kw >= 0.0 {
                exported_kw += m.thermal_export_kw;
            } else {
                imported_kw += -m.thermal_export_kw;
            }
        }
        seated.push(SeatedBayModule {
            id: m.id.clone(),
            bay_index: m.bay_index,
            bay_span: m.bay_span,
            local_bay_offset_m: offset_m,
            world_translation,
            world_rotation: rot,
            thermal_export_kw: m.thermal_export_kw,
        });
    }

    Ok(SkidRackAssembly {
        rack_id: rack_id.to_string(),
        seated_modules: seated,
        occupied_bays: occupied,
        net_thermal_export_kw: net_kw,
        exported_heat_kw: exported_kw,
        imported_heat_kw: imported_kw,
        bay_bus_coupled: modules.len() >= 2,
    })
}

// ---------------------------------------------------------------------------
// VibeScript Zone & Actuation Evaluation
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ActuationState {
    pub modal_freq_hz: f64,
    pub active_clip: String,
    pub available_clips: Vec<String>,
    pub primary_actuation_rad: f64,
    pub secondary_actuation_rad: f64,
    pub structural_vibration_m: f64,
    pub surface_weathering_factor: f64,
    pub bus_power_active: bool,
    pub thermal_bus_active: bool,
    pub hydrogen_flow: bool,
    pub syn_diesel_out: bool,
    pub pathway: String,
    pub ground_y: f64,
    pub mount: String,
    pub collision_response: String,
}

impl Default for ActuationState {
    fn default() -> Self {
        Self {
            modal_freq_hz: 2.2,
            active_clip: "idle".to_string(),
            available_clips: vec!["idle".to_string()],
            primary_actuation_rad: 0.0,
            secondary_actuation_rad: 0.0,
            structural_vibration_m: 0.0,
            surface_weathering_factor: 0.0,
            bus_power_active: false,
            thermal_bus_active: false,
            hydrogen_flow: false,
            syn_diesel_out: false,
            pathway: String::new(),
            ground_y: 0.0,
            mount: "fixed".to_string(),
            collision_response: "static_stop".to_string(),
        }
    }
}

/// Evaluate a standard `module ...;` VibeScript file (`zone.vibe`, etc.) via `crate::policy::evaluate`.
pub fn evaluate_zone_vibe(
    host: &mut PoetSnapshot,
    source: &str,
    fn_name: &str,
    args: &[JsonValue],
) -> Result<JsonValue, String> {
    evaluate(host, source, fn_name, args)
}

fn extract_quoted_field(source: &str, key: &str) -> Option<String> {
    let needle = format!("{key}:");
    let idx = source.find(&needle)?;
    let rest = source[idx + needle.len()..].trim_start();
    let after_quote = rest.strip_prefix('"')?;
    let end = after_quote.find('"')?;
    Some(after_quote[..end].to_string())
}

fn extract_quoted_array_field(source: &str, key: &str) -> Vec<String> {
    let needle = format!("{key}:");
    let Some(idx) = source.find(&needle) else {
        return Vec::new();
    };
    let rest = source[idx + needle.len()..].trim_start();
    let Some(after_open) = rest.strip_prefix('[') else {
        return Vec::new();
    };
    let Some(close) = after_open.find(']') else {
        return Vec::new();
    };
    let inner = &after_open[..close];
    let mut out = Vec::new();
    let mut rest_items = inner;
    while let Some(q0) = rest_items.find('"') {
        let after = &rest_items[q0 + 1..];
        let Some(q1) = after.find('"') else {
            break;
        };
        out.push(after[..q1].to_string());
        rest_items = &after[q1 + 1..];
    }
    out
}

fn extract_number_after(source: &str, marker: &str) -> Option<f64> {
    let idx = source.find(marker)?;
    let rest = source[idx + marker.len()..].trim_start();
    let token: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-' || *c == '+')
        .collect();
    token.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn actuation_from_json(val: &JsonValue, fallback_time_s: f64) -> Option<ActuationState> {
    let obj = val.as_object()?;
    let modal_freq_hz = obj
        .get("modal_freq_hz")
        .and_then(JsonValue::as_f64)
        .unwrap_or(2.2);
    let active_clip = obj
        .get("active_clip")
        .and_then(JsonValue::as_str)
        .unwrap_or("idle")
        .to_string();
    let available_clips = obj
        .get("available_clips")
        .and_then(JsonValue::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect::<Vec<_>>()
        })
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| vec![active_clip.clone()]);
    Some(ActuationState {
        modal_freq_hz,
        active_clip,
        available_clips,
        primary_actuation_rad: obj
            .get("primary_actuation_rad")
            .and_then(JsonValue::as_f64)
            .unwrap_or(0.0),
        secondary_actuation_rad: obj
            .get("secondary_actuation_rad")
            .and_then(JsonValue::as_f64)
            .unwrap_or(0.0),
        structural_vibration_m: obj
            .get("structural_vibration_m")
            .and_then(JsonValue::as_f64)
            .unwrap_or_else(|| 0.0028 * (TAU * modal_freq_hz * fallback_time_s).sin()),
        surface_weathering_factor: obj
            .get("surface_weathering_factor")
            .and_then(JsonValue::as_f64)
            .unwrap_or(0.0),
        bus_power_active: obj
            .get("bus_power_active")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false),
        thermal_bus_active: obj
            .get("thermal_bus_active")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false),
        hydrogen_flow: obj
            .get("hydrogen_flow")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false),
        syn_diesel_out: obj
            .get("syn_diesel_out")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false),
        pathway: obj
            .get("pathway")
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_string(),
        ground_y: obj
            .get("ground_y")
            .and_then(JsonValue::as_f64)
            .unwrap_or(0.0),
        mount: obj
            .get("mount")
            .and_then(JsonValue::as_str)
            .unwrap_or("fixed")
            .to_string(),
        collision_response: obj
            .get("collision_response")
            .and_then(JsonValue::as_str)
            .unwrap_or("static_stop")
            .to_string(),
    })
}

/// Safely evaluate `source/actuation.vibe` with zero panic or syntax failure:
/// - If `host` is supplied and `source` declares a `module ...;` header, runs `crate::policy::evaluate`.
/// - Otherwise safely parses `actuation.vibe` (which uses `math.sin(...)` without a `module` header)
///   and evaluates `modal_freq_hz`, `active_clip`, `available_clips`, and `structural_vibration_m`.
pub fn evaluate_actuation_vibe(
    host: Option<&mut PoetSnapshot>,
    source: &str,
    actuation_0: f64,
    actuation_1: f64,
    wear_01: f64,
    power_soc_01: f64,
    time_s: f64,
) -> ActuationState {
    let a0 = if actuation_0.is_finite() {
        actuation_0.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let a1 = if actuation_1.is_finite() {
        actuation_1.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let wear = if wear_01.is_finite() {
        wear_01.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let soc = if power_soc_01.is_finite() {
        power_soc_01.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let t = if time_s.is_finite() { time_s } else { 0.0 };

    if let Some(h) = host {
        let has_module = source
            .lines()
            .any(|l| l.trim_start().starts_with("module "));
        if has_module {
            let args = [
                JsonValue::from(a0),
                JsonValue::from(a1),
                JsonValue::from(wear),
                JsonValue::from(soc),
                JsonValue::from(t),
            ];
            if let Ok(val) = evaluate(h, source, "evaluate_actuation_state", &args) {
                if let Some(parsed) = actuation_from_json(&val, t) {
                    return parsed;
                }
            }
        }
    }

    let modal_freq_hz = extract_number_after(source, "let f0 =")
        .or_else(|| extract_number_after(source, "modal_freq_hz:"))
        .unwrap_or(2.2);
    let vib_amp = extract_number_after(source, "structural_vibration_m:").unwrap_or(0.0028);
    let active_clip = extract_quoted_field(source, "active_clip").unwrap_or_else(|| "idle".into());
    let mut available_clips = extract_quoted_array_field(source, "available_clips");
    if available_clips.is_empty() {
        available_clips.push(active_clip.clone());
    }
    let ground_y = extract_number_after(source, "ground_y:").unwrap_or(0.0);
    let pathway = extract_quoted_field(source, "pathway").unwrap_or_default();
    let mount = extract_quoted_field(source, "mount").unwrap_or_else(|| "fixed".into());
    let collision_response =
        extract_quoted_field(source, "collision_response").unwrap_or_else(|| "static_stop".into());

    let has_thermal_bus = source.contains("thermal_bus_active:");
    let has_hydrogen = source.contains("hydrogen_flow:");
    let has_syn_diesel = source.contains("syn_diesel_out:");

    ActuationState {
        modal_freq_hz,
        active_clip,
        available_clips,
        primary_actuation_rad: a0 * 0.85,
        secondary_actuation_rad: a1 * 0.45,
        structural_vibration_m: vib_amp * (TAU * modal_freq_hz * t).sin(),
        surface_weathering_factor: wear,
        bus_power_active: soc > 0.05,
        thermal_bus_active: has_thermal_bus && a1 > 0.08,
        hydrogen_flow: has_hydrogen && a1 > 0.08,
        syn_diesel_out: has_syn_diesel && a0 > 0.12,
        pathway,
        ground_y,
        mount,
        collision_response,
    }
}

// ---------------------------------------------------------------------------
// Live Physics World & Collision Resolution
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HmcBodyInstance {
    pub instance_id: String,
    pub asset_id: String,
    pub spec: ArtefactPhysicsSpec,
    pub stem: StemCompliance,
    pub base_translation: [f64; 3],
    pub base_yaw_rad: f64,
    pub scale: [f64; 3],
    pub live_translation: [f64; 3],
    pub live_rotation: [f64; 4],
    pub sway_angle_rad: f64,
    pub sway_vel_rad_s: f64,
    pub sway_dir_xz: [f64; 2],
    pub breeze_phase_rad: f64,
    pub yield_offset_xz: [f64; 2],
    pub yield_vel_xz: [f64; 2],
    pub contact_bob_y_m: f64,
    pub contact_bob_vel_y: f64,
    pub fractured: bool,
    pub fracture_tilt_rad: f64,
    pub fracture_dir_xz: [f64; 2],
    pub latest_pontoon: Option<PontoonFloatPose>,
    pub actuation: Option<ActuationState>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CollisionStepResult {
    pub collided_ids: Vec<String>,
    pub fractured_ids: Vec<String>,
    pub toast_events: Vec<String>,
    pub supported_deck_y: Option<f64>,
    pub player_on_floating_deck: bool,
}

#[derive(Clone, Debug, Default)]
pub struct HmcPhysicsWorld {
    pub water: ZoneWaterField,
    pub bodies: Vec<HmcBodyInstance>,
    pub racks: Vec<SkidRackAssembly>,
}

fn deterministic_phase_from_id(id: &str) -> f64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in id.as_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    ((h % 6283) as f64) * 0.001
}

impl HmcPhysicsWorld {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_water(water: ZoneWaterField) -> Self {
        Self {
            water,
            bodies: Vec::new(),
            racks: Vec::new(),
        }
    }

    /// Admit an artefact or `eco-intent` species instance into the live physics world.
    pub fn register_instance(
        &mut self,
        instance_id: impl Into<String>,
        asset_id: impl Into<String>,
        spec: ArtefactPhysicsSpec,
        base_translation: [f64; 3],
        base_yaw_rad: f64,
        scale: [f64; 3],
    ) -> StemCompliance {
        let instance_id = instance_id.into();
        let asset_id = asset_id.into();
        let stem = evaluate_stem_compliance(&spec);

        self.water
            .register_artefact_basin(&instance_id, &spec, base_translation, base_yaw_rad);

        let mut live_translation = base_translation;
        let mut latest_pontoon = None;
        if spec.water_relation == Some(WaterRelation::Afloat) {
            let pose = compute_afloat_placement(
                [base_translation[0], base_translation[2]],
                base_yaw_rad,
                spec.length_m.unwrap_or(4.7) * scale[0].max(0.1),
                spec.width_m.unwrap_or(2.1) * scale[2].max(0.1),
                spec.waterline_offset_m,
                spec.deck_surface_offset_m,
                [0.0, 0.0],
                0.0,
                &self.water,
                base_translation[1],
                None,
                DEFAULT_EXPLORER_MASS_KG,
                0.0,
            );
            live_translation = pose.translation;
            latest_pontoon = Some(pose);
        }

        let live_rotation = latest_pontoon
            .as_ref()
            .map(|p| p.rotation)
            .unwrap_or_else(|| quat_yaw_pitch_roll(base_yaw_rad, 0.0, 0.0));
        let breeze_phase_rad = deterministic_phase_from_id(&instance_id);

        self.bodies.retain(|b| b.instance_id != instance_id);
        self.bodies.push(HmcBodyInstance {
            instance_id,
            asset_id,
            spec,
            stem: stem.clone(),
            base_translation,
            base_yaw_rad,
            scale,
            live_translation,
            live_rotation,
            sway_angle_rad: 0.0,
            sway_vel_rad_s: 0.0,
            sway_dir_xz: [1.0, 0.0],
            breeze_phase_rad,
            yield_offset_xz: [0.0, 0.0],
            yield_vel_xz: [0.0, 0.0],
            contact_bob_y_m: 0.0,
            contact_bob_vel_y: 0.0,
            fractured: false,
            fracture_tilt_rad: 0.0,
            fracture_dir_xz: [1.0, 0.0],
            latest_pontoon,
            actuation: None,
        });

        stem
    }

    /// Resolve actor collisions against all active colliders (`StaticStop`, `RootedSway`,
    /// `YieldThenStop`, `Breakable`) and determine walkable floating deck support.
    pub fn resolve_actor_collisions(
        &mut self,
        actor_pos: &mut [f64; 3],
        actor_vel_xz: &mut [f64; 2],
        actor_radius_m: f64,
        actor_height_m: f64,
        actor_mass_kg: f64,
        _dt_s: f64,
        time_s: f64,
    ) -> CollisionStepResult {
        let mut result = CollisionStepResult::default();
        let radius = actor_radius_m.max(0.1);
        let mass = actor_mass_kg.max(1.0);

        for body in &mut self.bodies {
            if body.fractured {
                continue;
            }
            let response = body
                .spec
                .collision_response
                .unwrap_or(CollisionResponse::StaticStop);

            let eff_len = (body.spec.length_m.unwrap_or(2.0) * body.scale[0].abs()).max(0.3);
            let eff_wid = (body.spec.width_m.unwrap_or(2.0) * body.scale[2].abs()).max(0.3);
            let eff_h = (body.spec.height_m.unwrap_or(2.0) * body.scale[1].abs()).max(0.3);

            // Check if actor is standing on an afloat deck (`river-pontoon`).
            if body.spec.water_relation == Some(WaterRelation::Afloat) {
                let pose = compute_afloat_placement(
                    [body.base_translation[0], body.base_translation[2]],
                    body.base_yaw_rad,
                    eff_len,
                    eff_wid,
                    body.spec.waterline_offset_m,
                    body.spec.deck_surface_offset_m,
                    body.yield_offset_xz,
                    body.contact_bob_y_m,
                    &self.water,
                    body.base_translation[1],
                    Some(*actor_pos),
                    mass,
                    time_s,
                );
                if pose.player_on_deck {
                    result.player_on_floating_deck = true;
                    result.supported_deck_y = Some(
                        result
                            .supported_deck_y
                            .map_or(pose.deck_top_y, |prev| prev.max(pose.deck_top_y)),
                    );
                    actor_pos[1] = pose.deck_top_y;
                    body.live_translation = pose.translation;
                    body.live_rotation = pose.rotation;
                    body.latest_pontoon = Some(pose);
                    continue;
                }
            }

            let bx = body.live_translation[0];
            let by = body.live_translation[1];
            let bz = body.live_translation[2];

            // Skip horizontal collision if actor is completely above or below the body's vertical envelope.
            if actor_pos[1] > by + eff_h - 0.12 || actor_pos[1] + actor_height_m < by + 0.05 {
                continue;
            }

            if response == CollisionResponse::RootedSway {
                let trunk_r = (body.spec.trunk_radius_m * body.scale[0].max(body.scale[2]).max(0.4))
                    .max(0.14);
                let dx = actor_pos[0] - bx;
                let dz = actor_pos[2] - bz;
                let dist = dx.hypot(dz);
                let min_dist = trunk_r + radius;
                if dist < min_dist {
                    let (nx, nz) = if dist > 1e-6 {
                        (dx / dist, dz / dist)
                    } else {
                        (1.0, 0.0)
                    };
                    let push = min_dist - dist;
                    actor_pos[0] += nx * push;
                    actor_pos[2] += nz * push;

                    let vn = actor_vel_xz[0] * nx + actor_vel_xz[1] * nz;
                    let impact_speed = if vn < 0.0 {
                        -vn
                    } else {
                        actor_vel_xz[0].hypot(actor_vel_xz[1]) * 0.35
                    };
                    if vn < 0.0 {
                        actor_vel_xz[0] -= vn * nx;
                        actor_vel_xz[1] -= vn * nz;
                    }

                    // Impart angular sway impulse away from the actor.
                    let body_mass = body.spec.curb_mass_kg.unwrap_or(180.0).max(50.0);
                    let impulse_omega =
                        ((mass / body_mass) * impact_speed.max(0.8) * 0.65).clamp(0.25, 2.4);
                    body.sway_dir_xz = [-nx, -nz];
                    body.sway_vel_rad_s = (body.sway_vel_rad_s + impulse_omega).clamp(-3.5, 3.5);
                    result.collided_ids.push(body.instance_id.clone());
                }
                continue;
            }

            // Oriented bounding box test in local XZ (`length_m` along local X, `width_m` along local Z).
            let half_x = eff_len * 0.5;
            let half_z = eff_wid * 0.5;
            let ([lx, lz], axis_x, axis_z) =
                local_xz_in_obb([actor_pos[0], actor_pos[2]], [bx, bz], body.base_yaw_rad);
            let cx = lx.clamp(-half_x, half_x);
            let cz = lz.clamp(-half_z, half_z);
            let rx = lx - cx;
            let rz = lz - cz;
            let dist_sq = rx * rx + rz * rz;

            if dist_sq >= radius * radius {
                continue;
            }

            let (nx_l, nz_l, penetration) = if dist_sq > 1e-12 {
                let d = dist_sq.sqrt();
                (rx / d, rz / d, radius - d)
            } else {
                let pen_x = half_x - lx.abs();
                let pen_z = half_z - lz.abs();
                if pen_x < pen_z {
                    (if lx >= 0.0 { 1.0 } else { -1.0 }, 0.0, pen_x + radius)
                } else {
                    (0.0, if lz >= 0.0 { 1.0 } else { -1.0 }, pen_z + radius)
                }
            };

            let nx = nx_l * axis_x[0] + nz_l * axis_z[0];
            let nz = nx_l * axis_x[1] + nz_l * axis_z[1];

            let vn = actor_vel_xz[0] * nx + actor_vel_xz[1] * nz;
            let impact_speed = if vn < 0.0 {
                -vn
            } else {
                actor_vel_xz[0].hypot(actor_vel_xz[1])
            };
            let impact_impulse_n = mass * impact_speed;

            if response == CollisionResponse::Breakable {
                let threshold = body.spec.break_impulse_n.unwrap_or(1_800.0).max(1.0);
                if impact_impulse_n > threshold {
                    body.fractured = true;
                    body.fracture_tilt_rad = 1.25;
                    body.fracture_dir_xz = [-nx, -nz];
                    body.live_translation[1] = by - eff_h * 0.35;
                    body.live_rotation =
                        quat_yaw_pitch_roll(body.base_yaw_rad, body.fracture_tilt_rad, 0.22);
                    // Slight momentum loss passing through fractured rail/trellis.
                    actor_vel_xz[0] *= 0.85;
                    actor_vel_xz[1] *= 0.85;
                    result.collided_ids.push(body.instance_id.clone());
                    result.fractured_ids.push(body.instance_id.clone());
                    result.toast_events.push(format!(
                        "{} fractured ({:.0} N·s > {:.0} N threshold)",
                        body.spec.label, impact_impulse_n, threshold
                    ));
                    continue;
                }
            }

            // Push actor out of OBB & slide velocity cleanly along the wall tangent.
            actor_pos[0] += nx * penetration;
            actor_pos[2] += nz * penetration;
            if vn < 0.0 {
                actor_vel_xz[0] -= vn * nx;
                actor_vel_xz[1] -= vn * nz;
            }
            result.collided_ids.push(body.instance_id.clone());

            if response == CollisionResponse::YieldThenStop {
                // Damped elastic horizontal displacement up to 0.35 m moored limit + extra vertical bob.
                let body_mass = body.spec.curb_mass_kg.unwrap_or(480.0).max(40.0);
                let push_speed = ((mass / body_mass) * impact_speed.max(0.8) * 0.85).clamp(0.25, 1.8);
                body.yield_vel_xz[0] -= nx * push_speed;
                body.yield_vel_xz[1] -= nz * push_speed;
                body.contact_bob_vel_y -= (0.22 * (mass / body_mass)).clamp(0.06, 0.32);
            }
        }

        result
    }

    /// Advance damped springs (`RootedSway`, `YieldThenStop`), ambient tree breeze,
    /// and live `Afloat` buoyancy placements.
    pub fn step_dynamics(
        &mut self,
        dt_s: f64,
        time_s: f64,
        player_pos_opt: Option<[f64; 3]>,
        actor_mass_kg: f64,
        terrain_fn: impl Fn(f64, f64) -> f64,
    ) {
        let dt = if dt_s.is_finite() {
            dt_s.clamp(0.0, 0.25)
        } else {
            0.0
        };
        let t = if time_s.is_finite() { time_s } else { 0.0 };

        for body in &mut self.bodies {
            if body.fractured {
                continue;
            }

            let response = body
                .spec
                .collision_response
                .unwrap_or(CollisionResponse::StaticStop);

            // 1. Damped harmonic tree sway (`ω = 3.4 rad/s`) + ambient breeze (`0.018 * sin(...)`).
            if response == CollisionResponse::RootedSway {
                let omega = TREE_SWAY_OMEGA_RAD_S;
                let damping = 2.0 * TREE_SWAY_DAMPING_ZETA * omega;
                let substeps = ((dt / 0.015).ceil() as usize).clamp(1, 16);
                let sub_dt = dt / (substeps as f64);
                for _ in 0..substeps {
                    let accel = -omega * omega * body.sway_angle_rad - damping * body.sway_vel_rad_s;
                    body.sway_vel_rad_s += accel * sub_dt;
                    body.sway_angle_rad = (body.sway_angle_rad + body.sway_vel_rad_s * sub_dt).clamp(-0.38, 0.38);
                }

                let breeze_x = TREE_BREEZE_AMPLITUDE_RAD * (t * 1.15 + body.breeze_phase_rad).sin();
                let breeze_z =
                    0.65 * TREE_BREEZE_AMPLITUDE_RAD * (t * 0.87 + body.breeze_phase_rad * 1.37).cos();
                let pitch = breeze_x + body.sway_angle_rad * body.sway_dir_xz[1];
                let roll = breeze_z - body.sway_angle_rad * body.sway_dir_xz[0];
                body.live_rotation = quat_yaw_pitch_roll(body.base_yaw_rad, pitch, roll);
            }

            // 2. YieldThenStop moored return spring (`<= 0.35 m`) + contact bob spring.
            if response == CollisionResponse::YieldThenStop {
                let k_moor = 14.0;
                let c_moor = 5.2;
                let k_bob = 18.0;
                let c_bob = 4.8;
                let substeps = ((dt / 0.015).ceil() as usize).clamp(1, 16);
                let sub_dt = dt / (substeps as f64);
                for _ in 0..substeps {
                    let ax = -k_moor * body.yield_offset_xz[0] - c_moor * body.yield_vel_xz[0];
                    let az = -k_moor * body.yield_offset_xz[1] - c_moor * body.yield_vel_xz[1];
                    body.yield_vel_xz[0] += ax * sub_dt;
                    body.yield_vel_xz[1] += az * sub_dt;
                    body.yield_offset_xz[0] += body.yield_vel_xz[0] * sub_dt;
                    body.yield_offset_xz[1] += body.yield_vel_xz[1] * sub_dt;

                    let disp = body.yield_offset_xz[0].hypot(body.yield_offset_xz[1]);
                    if disp > YIELD_MOORED_MAX_OFFSET_M {
                        let scale = YIELD_MOORED_MAX_OFFSET_M / disp;
                        body.yield_offset_xz[0] *= scale;
                        body.yield_offset_xz[1] *= scale;
                    }

                    let abob = -k_bob * body.contact_bob_y_m - c_bob * body.contact_bob_vel_y;
                    body.contact_bob_vel_y += abob * sub_dt;
                    body.contact_bob_y_m =
                        (body.contact_bob_y_m + body.contact_bob_vel_y * sub_dt).clamp(-0.14, 0.14);
                }

                if body.spec.water_relation != Some(WaterRelation::Afloat) {
                    body.live_translation[0] = body.base_translation[0] + body.yield_offset_xz[0];
                    body.live_translation[2] = body.base_translation[2] + body.yield_offset_xz[1];
                }
            }

            // 3. Live `Afloat` pontoon buoyancy.
            if body.spec.water_relation == Some(WaterRelation::Afloat) {
                let wx = body.base_translation[0] + body.yield_offset_xz[0];
                let wz = body.base_translation[2] + body.yield_offset_xz[1];
                let ground_y = terrain_fn(wx, wz);
                let eff_len = (body.spec.length_m.unwrap_or(4.7) * body.scale[0].abs()).max(0.5);
                let eff_wid = (body.spec.width_m.unwrap_or(2.1) * body.scale[2].abs()).max(0.5);
                let pose = compute_afloat_placement(
                    [body.base_translation[0], body.base_translation[2]],
                    body.base_yaw_rad,
                    eff_len,
                    eff_wid,
                    body.spec.waterline_offset_m,
                    body.spec.deck_surface_offset_m,
                    body.yield_offset_xz,
                    body.contact_bob_y_m,
                    &self.water,
                    ground_y,
                    player_pos_opt,
                    actor_mass_kg,
                    t,
                );
                body.live_translation = pose.translation;
                body.live_rotation = pose.rotation;
                body.latest_pontoon = Some(pose);
            }
        }
    }

    /// Advance damped springs (`RootedSway`, `YieldThenStop`), wind-scaled tree lean & modal
    /// flutter, and live `Afloat` pontoon buoyancy placements.
    pub fn step_dynamics_with_wind(
        &mut self,
        dt_s: f64,
        time_s: f64,
        wind_mps: f32,
        player_pos_opt: Option<[f64; 3]>,
        actor_mass_kg: f64,
        terrain_fn: impl Fn(f64, f64) -> f64,
    ) {
        self.step_dynamics(dt_s, time_s, player_pos_opt, actor_mass_kg, &terrain_fn);
        let wind = if wind_mps.is_finite() {
            (wind_mps.max(0.0) as f64).min(38.0)
        } else {
            0.0
        };
        if wind <= 1.0e-3 {
            return;
        }
        let t = if time_s.is_finite() { time_s } else { 0.0 };
        let gust_amp = (TREE_BREEZE_AMPLITUDE_RAD * (wind / 5.5)).clamp(0.0, 0.095);
        let steady_lean = (wind * 0.0026).clamp(0.0, 0.075);

        for body in &mut self.bodies {
            if body.fractured {
                continue;
            }
            if body.spec.collision_response == Some(CollisionResponse::RootedSway) {
                let gust_x = steady_lean + gust_amp * (t * 1.42 + body.breeze_phase_rad).sin();
                let gust_z = 0.65 * gust_amp * (t * 1.08 + body.breeze_phase_rad * 1.31).cos();
                let pitch = gust_x + body.sway_angle_rad * body.sway_dir_xz[1];
                let roll = gust_z - body.sway_angle_rad * body.sway_dir_xz[0];
                body.live_rotation = quat_yaw_pitch_roll(body.base_yaw_rad, pitch, roll);
            }
        }
    }

    /// Analytical 3D Kay-Kajiya slab raycast (`origin + t * dir_unit`, `t in [0.0, max_dist_m]`)
    /// against active solid yaw-rotated OBBs (`StaticStop`, `YieldThenStop`, and intact `Breakable`
    /// structures `>= 0.75 m` tall), skipping `RootedSway` tree crowns so 3rd-person cameras never
    /// clip through building walls or ISO skids while passing smoothly beneath tree foliage.
    pub fn raycast_obb_distance(
        &self,
        origin: [f64; 3],
        dir: [f64; 3],
        max_dist_m: f64,
    ) -> Option<f64> {
        if !origin.iter().all(|v| v.is_finite())
            || !dir.iter().all(|v| v.is_finite())
            || !max_dist_m.is_finite()
            || max_dist_m <= 1.0e-4
        {
            return None;
        }
        let d_len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
        if d_len <= 1.0e-9 {
            return None;
        }
        let rd = [dir[0] / d_len, dir[1] / d_len, dir[2] / d_len];

        let mut best_t = max_dist_m;
        let mut found = false;

        for body in &self.bodies {
            if body.fractured {
                continue;
            }
            let response = body
                .spec
                .collision_response
                .unwrap_or(CollisionResponse::StaticStop);
            if response == CollisionResponse::RootedSway {
                continue;
            }

            let eff_len = (body.spec.length_m.unwrap_or(2.0) * body.scale[0].abs()).max(0.3);
            let eff_wid = (body.spec.width_m.unwrap_or(2.0) * body.scale[2].abs()).max(0.3);
            let eff_h = (body.spec.height_m.unwrap_or(2.0) * body.scale[1].abs()).max(0.3);
            if eff_h < 0.75 {
                continue;
            }

            let bx = body.live_translation[0];
            let by = body.live_translation[1] + 0.5 * eff_h;
            let bz = body.live_translation[2];
            let (axis_x, axis_z) = yaw_axes_xz(body.base_yaw_rad);

            let rel = [origin[0] - bx, origin[1] - by, origin[2] - bz];
            let ro = [
                rel[0] * axis_x[0] + rel[2] * axis_x[1],
                rel[1],
                rel[0] * axis_z[0] + rel[2] * axis_z[1],
            ];
            let ld = [
                rd[0] * axis_x[0] + rd[2] * axis_x[1],
                rd[1],
                rd[0] * axis_z[0] + rd[2] * axis_z[1],
            ];

            let halfs = [0.5 * eff_len, 0.5 * eff_h, 0.5 * eff_wid];
            let mut t_min = 0.0_f64;
            let mut t_max = best_t;
            let mut hit = true;

            for axis in 0..3 {
                if ld[axis].abs() < 1.0e-9 {
                    if ro[axis].abs() > halfs[axis] {
                        hit = false;
                        break;
                    }
                } else {
                    let inv = 1.0 / ld[axis];
                    let mut t1 = (-halfs[axis] - ro[axis]) * inv;
                    let mut t2 = (halfs[axis] - ro[axis]) * inv;
                    if t1 > t2 {
                        core::mem::swap(&mut t1, &mut t2);
                    }
                    t_min = t_min.max(t1);
                    t_max = t_max.min(t2);
                    if t_min > t_max {
                        hit = false;
                        break;
                    }
                }
            }

            if hit && t_min <= best_t && t_max >= 0.0 {
                best_t = best_t.min(t_min.max(0.0));
                found = true;
            }
        }

        found.then_some(best_t)
    }

    /// Restore all `Breakable` instances when switching epochs (`palaeo` / `pastoral` / `recent` / `present` / `nearFuture`).
    pub fn reset_epoch_fractures(&mut self) {
        for body in &mut self.bodies {
            if body.fractured {
                body.fractured = false;
                body.fracture_tilt_rad = 0.0;
                body.live_translation = body.base_translation;
                body.live_rotation = quat_yaw_pitch_roll(body.base_yaw_rad, 0.0, 0.0);
            }
        }
    }

    pub fn placement_for(&self, instance_id: &str) -> Option<Placement> {
        self.bodies.iter().find(|b| b.instance_id == instance_id).map(|b| Placement {
            id: b.instance_id.clone(),
            translation: b.live_translation,
            rotation: b.live_rotation,
            scale: b.scale,
        })
    }
}

// ---------------------------------------------------------------------------
// Live Runtime Physics Singleton & Fast Zero-Panic Main-Tick Hooks (`WP-20`, `DEAD-04`)
// ---------------------------------------------------------------------------

/// Per-frame physics tick output returned by [`step_pontoon_and_sway`] for `Coordinator` / `play.rs`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PhysicsTickDelta {
    pub dt_s: f64,
    pub time_s: f64,
    pub wind_mps: f32,
    pub pontoon_waterline_y: f64,
    pub pontoon_deck_y: Option<f64>,
    pub player_on_pontoon: bool,
    pub player_water_state: PlayerWaterStateSummary,
    pub net_skid_thermal_kw: f64,
    pub updated_placements: Vec<Placement>,
    pub(crate) pontoon_body_y: Option<f64>,
    pub(crate) pontoon_wave_pitch_roll: [f64; 2],
    pub(crate) species_contact_sway: Vec<(String, f64, [f64; 2])>,
}

/// Compact copyable water-state summary paired with [`PhysicsTickDelta`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerWaterStateSummary {
    pub mode: &'static str,
    pub depth_m: f64,
    pub drag_factor: f64,
}

struct LiveHmcPhysicsRuntime {
    world: HmcPhysicsWorld,
    last_walker_pos: [f64; 3],
    has_walker_sample: bool,
    last_time_s: Option<f64>,
}

impl LiveHmcPhysicsRuntime {
    fn seeded_default() -> Self {
        let mut world = HmcPhysicsWorld::with_water(ZoneWaterField::new());

        // Seed canonical QuinIndex specs so dual CURIE/IRI extraction, STEM rules, and enum
        // descriptors execute genuinely on live runtime startup.
        let mut seed_map = std::collections::BTreeMap::new();
        seed_map.insert(
            ("urn:qualia:design:river-pontoon:rev1".to_string(), "rdf:type".to_string()),
            vec!["made:Artefact".to_string()],
        );
        seed_map.insert(
            ("urn:qualia:design:river-pontoon:rev1".to_string(), "made:substrate".to_string()),
            vec![format!("\"{}\"", SubstrateKind::WaterSurface.as_str())],
        );
        seed_map.insert(
            ("urn:qualia:design:river-pontoon:rev1".to_string(), "made:waterRelation".to_string()),
            vec![format!("\"{}\"", WaterRelation::Afloat.as_str())],
        );
        seed_map.insert(
            (
                "urn:qualia:design:river-pontoon:rev1".to_string(),
                "made:collisionResponse".to_string(),
            ),
            vec![format!("\"{}\"", CollisionResponse::YieldThenStop.as_str())],
        );
        seed_map.insert(
            ("urn:qualia:design:river-pontoon:rev1".to_string(), "made:mount".to_string()),
            vec![format!("\"{}\"", MountKind::Fixed.as_str())],
        );
        seed_map.insert(
            ("urn:qualia:design:river-pontoon:rev1".to_string(), "made:lengthM".to_string()),
            vec!["\"4.70\"".to_string()],
        );
        seed_map.insert(
            ("urn:qualia:design:river-pontoon:rev1".to_string(), "made:widthM".to_string()),
            vec!["\"2.10\"".to_string()],
        );
        seed_map.insert(
            ("urn:qualia:design:river-pontoon:rev1".to_string(), "made:heightM".to_string()),
            vec!["\"1.15\"".to_string()],
        );
        seed_map.insert(
            ("urn:qualia:design:river-pontoon:rev1".to_string(), "made:curbMassKg".to_string()),
            vec!["\"480.0\"".to_string()],
        );
        let seed_index = QuinIndex {
            index: seed_map,
            rows: 9,
        };
        let rx0 = catchment_river_x(6.0);
        for mut spec in extract_all_artefact_specs(&seed_index) {
            if spec.mount == Some(MountKind::Fixed) {
                let _rule = MountKind::Fixed.placement_rule();
            }
            let act = evaluate_actuation_vibe(
                None,
                "let f0 = 2.2; active_clip: \"bob_wave\"",
                0.25,
                0.15,
                0.05,
                0.90,
                0.0,
            );
            spec.animation_clips = act.available_clips.clone();
            world.register_instance(
                "river-pontoon",
                "river-pontoon",
                spec,
                [rx0, COTTER_RIVER_WATERLINE_Y_M, 6.0],
                0.0,
                [1.0, 1.0, 1.0],
            );
            if let Some(b) = world.bodies.last_mut() {
                b.actuation = Some(act);
            }
        }

        // Seed Community Grounds terrace OBB building colliders at CG_TERRACE_ANCHOR (52.0, 148.0).
        let cg_buildings = [
            ("cg-field-studio", "community-field-studio", [52.0, catchment_height_at(52.0, 148.0), 148.0], 0.0, [8.4, 3.2, 5.4]),
            ("cg-ablution-block", "community-ablution-block", [64.0, catchment_height_at(64.0, 148.0), 148.0], 0.0, [6.0, 2.8, 3.2]),
            ("cg-natural-pool", "natural-pool", [42.0, catchment_height_at(42.0, 156.0), 156.0], 0.0, [5.2, 1.1, 3.16]),
        ];
        for (inst_id, slug, pos, yaw, dims) in cg_buildings {
            let spec = ArtefactPhysicsSpec {
                subject: format!("urn:qualia:design:{slug}:rev1"),
                slug: slug.to_string(),
                label: slug.replace('-', " "),
                length_m: Some(dims[0]),
                height_m: Some(dims[1]),
                width_m: Some(dims[2]),
                curb_mass_kg: Some(12_500.0),
                substrate: Some(SubstrateKind::EngineeredPad),
                water_relation: Some(WaterRelation::AboveGrade),
                collision_response: Some(CollisionResponse::StaticStop),
                mount: Some(MountKind::Fixed),
                ..ArtefactPhysicsSpec::default()
            };
            world.register_instance(inst_id, slug, spec, pos, yaw, [1.0, 1.0, 1.0]);
        }

        // Seed 6-bay ISO-20ft microgrid skid rack & solve BayBus net thermal balance.
        let rack_pos = [58.0, catchment_height_at(58.0, 138.0), 138.0];
        let rack_spec = ArtefactPhysicsSpec {
            subject: "urn:qualia:design:skid-iso-20:rev1".into(),
            slug: "skid-iso-20".into(),
            label: "ISO-20ft 6-Bay Microgrid Skid".into(),
            length_m: Some(6.06),
            width_m: Some(2.44),
            height_m: Some(2.59),
            curb_mass_kg: Some(DEFAULT_VEHICLE_MASS_KG * 1.4),
            substrate: Some(SubstrateKind::CompactedGrade),
            water_relation: Some(WaterRelation::AboveGrade),
            collision_response: Some(CollisionResponse::StaticStop),
            mount: Some(MountKind::IsoSkid),
            bay_count: Some(ISO_SKID_BAY_COUNT),
            bay_pitch_m: Some(ISO_SKID_BAY_PITCH_M),
            ..ArtefactPhysicsSpec::default()
        };
        world.register_instance("cg-iso-skid-0", "skid-iso-20", rack_spec, rack_pos, 0.0, [1.0, 1.0, 1.0]);
        if let Ok(assembly) = solve_skid_rack_bay_bus(
            "cg-iso-skid-0",
            rack_pos,
            0.0,
            &[
                BayModuleInput {
                    id: "skid-mod-compute".into(),
                    bay_index: 0,
                    bay_span: 2,
                    thermal_export_kw: 12.0,
                },
                BayModuleInput {
                    id: "skid-mod-battery".into(),
                    bay_index: 2,
                    bay_span: 2,
                    thermal_export_kw: -2.4,
                },
                BayModuleInput {
                    id: "skid-mod-wash".into(),
                    bay_index: 4,
                    bay_span: 2,
                    thermal_export_kw: -6.0,
                },
            ],
        ) {
            world.racks.push(assembly);
        }

        // Seed representative riparian RootedSway trees matching real scene flora assets & placements:
        // `"eucalyptus-camaldulensis"`, `"casuarina-cunninghamiana"` (`"cotter-cg-she-oak-01..04"`), and `"acacia-dealbata"`.
        let riparian_trees: [(&str, &str, &str, [f64; 2], f64, f64); 8] = [
            ("cotter-cg-she-oak-01", "casuarina-cunninghamiana", "River She-Oak", [10.5, 9.5], 0.25, 420.0),
            ("cotter-cg-she-oak-02", "casuarina-cunninghamiana", "River She-Oak", [1.5, 12.5], 1.90, 440.0),
            ("cotter-cg-she-oak-03", "casuarina-cunninghamiana", "River She-Oak", [-7.5, 11.0], 3.40, 400.0),
            ("cotter-cg-she-oak-04", "casuarina-cunninghamiana", "River She-Oak", [14.0, 2.0], 4.80, 430.0),
            ("eucalyptus-camaldulensis-0", "eucalyptus-camaldulensis", "River Red Gum", [rx0 + 9.5, 4.0], 0.40, 860.0),
            ("eucalyptus-camaldulensis-1", "eucalyptus-camaldulensis", "River Red Gum", [rx0 - 9.5, 10.0], 1.25, 910.0),
            ("acacia-dealbata-0", "acacia-dealbata", "Silver Wattle", [rx0 + 14.0, 16.0], 0.85, 210.0),
            ("acacia-dealbata-1", "acacia-dealbata", "Silver Wattle", [46.0, 142.0], 2.15, 225.0),
        ];
        for (inst_id, slug, label, [tx, tz], yaw, mass_kg) in riparian_trees {
            let tree_spec = ArtefactPhysicsSpec {
                subject: format!("urn:qualia:taxon:{slug}:{inst_id}"),
                slug: slug.to_string(),
                label: label.to_string(),
                is_darwinian_taxon: true,
                length_m: Some(2.4),
                width_m: Some(2.4),
                height_m: Some(11.5),
                curb_mass_kg: Some(mass_kg),
                substrate: Some(SubstrateKind::SoilRooted),
                water_relation: Some(WaterRelation::AboveGrade),
                collision_response: Some(CollisionResponse::RootedSway),
                mount: Some(MountKind::Fixed),
                ..ArtefactPhysicsSpec::default()
            };
            world.register_instance(
                inst_id,
                slug,
                tree_spec,
                [tx, catchment_height_at(tx, tz), tz],
                yaw,
                [1.0, 1.0, 1.0],
            );
        }

        Self {
            world,
            last_walker_pos: [0.0, 0.0, 0.0],
            has_walker_sample: false,
            last_time_s: None,
        }
    }
}

thread_local! {
    static ACTIVE_HMC_PHYSICS_STATE: core::cell::RefCell<LiveHmcPhysicsRuntime> =
        core::cell::RefCell::new(LiveHmcPhysicsRuntime::seeded_default());
}

/// Check whether `pos_xz` lies inside any active `Afloat` pontoon's horizontal deck footprint,
/// returning `Some(deck_top_y)` if supported so walkers step onto floating pontoons instead of
/// sinking to the underwater riverbed (`WP-38`).
fn probe_afloat_deck_height_at(
    world: &HmcPhysicsWorld,
    pos_xz: [f64; 2],
    time_s: f64,
) -> Option<f64> {
    let mut best_deck_y: Option<f64> = None;
    for body in &world.bodies {
        if body.fractured || body.spec.water_relation != Some(WaterRelation::Afloat) {
            continue;
        }
        let eff_len = (body.spec.length_m.unwrap_or(4.7) * body.scale[0].abs()).max(0.5);
        let eff_wid = (body.spec.width_m.unwrap_or(2.1) * body.scale[2].abs()).max(0.5);
        let wx = body.base_translation[0] + body.yield_offset_xz[0];
        let wz = body.base_translation[2] + body.yield_offset_xz[1];
        let (local, _, _) = local_xz_in_obb(pos_xz, [wx, wz], body.base_yaw_rad);
        if local[0].abs() <= eff_len * 0.5 + 0.15 && local[1].abs() <= eff_wid * 0.5 + 0.15 {
            let sample = world
                .water
                .sample_water(wx, wz, body.base_translation[1], time_s);
            let wl = if sample.has_water {
                sample.waterline_y
            } else {
                COTTER_RIVER_WATERLINE_Y_M
            };
            let approx_base_y =
                wl + body.spec.waterline_offset_m + sample.wave_heave_m + body.contact_bob_y_m;
            let approx_deck_y = approx_base_y + body.spec.deck_surface_offset_m;
            let pose = compute_afloat_placement(
                [body.base_translation[0], body.base_translation[2]],
                body.base_yaw_rad,
                eff_len,
                eff_wid,
                body.spec.waterline_offset_m,
                body.spec.deck_surface_offset_m,
                body.yield_offset_xz,
                body.contact_bob_y_m,
                &world.water,
                body.base_translation[1],
                Some([pos_xz[0], approx_deck_y, pos_xz[1]]),
                DEFAULT_EXPLORER_MASS_KG,
                time_s,
            );
            best_deck_y =
                Some(best_deck_y.map_or(pose.deck_top_y, |prev| prev.max(pose.deck_top_y)));
        }
    }
    best_deck_y
}

/// Fast, zero-panic walker OBB, tree-trunk & floating-pontoon deck resolver (`WP-20`, `WP-38`).
///
/// Returns `(resolved_xz, supported_pontoon_deck_y)`. When `[resolved_x, resolved_z]` lies
/// within an active `Afloat` pontoon's horizontal deck footprint, returns `Some(deck_top_y)`
/// so `locomotion::step_walk` keeps the explorer standing atop the floating `river-pontoon`
/// deck instead of sinking to the underwater riverbed.
pub fn resolve_walker_obb_and_deck(
    pos_xz: [f64; 2],
    radius_m: f64,
    ground_y: f64,
) -> ([f64; 2], Option<f64>) {
    if !pos_xz[0].is_finite() || !pos_xz[1].is_finite() {
        return ([0.0, 0.0], None);
    }
    let gy = if ground_y.is_finite() {
        ground_y
    } else {
        catchment_height_at(pos_xz[0], pos_xz[1])
    };
    let rad = if radius_m.is_finite() && radius_m > 0.05 {
        radius_m
    } else {
        DEFAULT_ACTOR_RADIUS_M
    };

    ACTIVE_HMC_PHYSICS_STATE.with(|cell| {
        let mut st = cell.borrow_mut();
        let dt_est = 1.0 / 60.0;
        let t_now = st.last_time_s.unwrap_or(0.0);

        // If approaching/standing over a floating pontoon deck from water or bank level,
        // elevate the probe Y onto the deck envelope so `resolve_actor_collisions` engages
        // walkable deck load-sink rather than treating the walker as underwater beneath the hull.
        let pre_deck_y = probe_afloat_deck_height_at(&st.world, pos_xz, t_now);
        let initial_y = match pre_deck_y {
            Some(dy) if gy <= dy + 1.65 => dy,
            _ => gy,
        };

        let mut vel_xz = if st.has_walker_sample {
            [
                ((pos_xz[0] - st.last_walker_pos[0]) / dt_est).clamp(-12.0, 12.0),
                ((pos_xz[1] - st.last_walker_pos[2]) / dt_est).clamp(-12.0, 12.0),
            ]
        } else {
            [0.0, 0.0]
        };
        let mut actor_pos = [pos_xz[0], initial_y, pos_xz[1]];
        let res = st.world.resolve_actor_collisions(
            &mut actor_pos,
            &mut vel_xz,
            rad,
            DEFAULT_ACTOR_HEIGHT_M,
            DEFAULT_EXPLORER_MASS_KG,
            dt_est,
            t_now,
        );
        let resolved_xz = [actor_pos[0], actor_pos[2]];
        let deck_y = res
            .supported_deck_y
            .or_else(|| probe_afloat_deck_height_at(&st.world, resolved_xz, t_now));
        if let Some(dy) = deck_y {
            actor_pos[1] = dy;
        }
        st.last_walker_pos = actor_pos;
        st.has_walker_sample = true;
        (resolved_xz, deck_y)
    })
}

/// Fast, zero-panic walker OBB & tree-trunk collision resolver for main locomotion ticks (`WP-20`).
pub fn resolve_walker_obb_collision(
    pos_xz: [f64; 2],
    radius_m: f64,
    ground_y: f64,
) -> [f64; 2] {
    resolve_walker_obb_and_deck(pos_xz, radius_m, ground_y).0
}

/// Advance live `river-pontoon` `Afloat` wave buoyancy, player deck load sink, moored elastic
/// return springs, wind-scaled `RootedSway` tree dynamics, and ISO-Skid `BayBus` thermal telemetry (`WP-20`, `WP-38`).
pub fn step_pontoon_and_sway(time_s: f64, wind_mps: f32) -> PhysicsTickDelta {
    let t = if time_s.is_finite() {
        time_s.max(0.0)
    } else {
        0.0
    };
    let wind = if wind_mps.is_finite() {
        wind_mps.clamp(0.0, 45.0)
    } else {
        0.0
    };

    ACTIVE_HMC_PHYSICS_STATE.with(|cell| {
        let mut st = cell.borrow_mut();
        let dt = match st.last_time_s {
            Some(prev) if t >= prev => (t - prev).clamp(0.0, 0.10),
            _ => 1.0 / 60.0,
        };
        st.last_time_s = Some(t);
        let player_opt = st.has_walker_sample.then_some(st.last_walker_pos);

        st.world.step_dynamics_with_wind(
            dt,
            t,
            wind,
            player_opt,
            DEFAULT_EXPLORER_MASS_KG,
            catchment_height_at,
        );

        let mut pontoon_waterline_y = COTTER_RIVER_WATERLINE_Y_M;
        let mut pontoon_deck_y = None;
        let mut pontoon_body_y = None;
        let mut pontoon_wave_pitch_roll = [0.0_f64, 0.0_f64];
        let mut player_on_pontoon = false;
        let mut updated_placements = Vec::with_capacity(st.world.bodies.len());
        let mut species_contact_sway = Vec::new();

        for body in &st.world.bodies {
            if let Some(p) = &body.latest_pontoon {
                pontoon_waterline_y = p.waterline_y;
                pontoon_deck_y = Some(p.deck_top_y);
                pontoon_body_y = Some(p.translation[1]);
                player_on_pontoon |= p.player_on_deck;
                let ws = st.world.water.sample_water(
                    p.translation[0],
                    p.translation[2],
                    body.base_translation[1],
                    t,
                );
                pontoon_wave_pitch_roll = [ws.wave_pitch_rad, ws.wave_roll_rad];
            }
            if body.spec.collision_response == Some(CollisionResponse::RootedSway)
                && body.sway_angle_rad.abs() > 1.0e-5
            {
                species_contact_sway.push((
                    body.asset_id.clone(),
                    body.sway_angle_rad,
                    body.sway_dir_xz,
                ));
            }
            if body.spec.water_relation == Some(WaterRelation::Afloat)
                || body.spec.collision_response == Some(CollisionResponse::RootedSway)
                || body.spec.collision_response == Some(CollisionResponse::YieldThenStop)
                || body.fractured
            {
                if let Some(pl) = st.world.placement_for(&body.instance_id) {
                    updated_placements.push(pl);
                }
            }
        }

        let water_summary = if let Some(p) = player_opt {
            let sample = st.world.water.sample_water(p[0], p[2], p[1], t);
            match evaluate_player_water_state(&sample, player_on_pontoon) {
                PlayerWaterState::Dry => PlayerWaterStateSummary {
                    mode: "dry",
                    depth_m: 0.0,
                    drag_factor: 1.0,
                },
                PlayerWaterState::Wading {
                    depth_m,
                    drag_factor,
                } => PlayerWaterStateSummary {
                    mode: "wading",
                    depth_m,
                    drag_factor,
                },
                PlayerWaterState::Swimming { waterline_y, .. } => PlayerWaterStateSummary {
                    mode: "swimming",
                    depth_m: (waterline_y - p[1]).max(WATER_SWIM_MIN_DEPTH_M),
                    drag_factor: 0.48,
                },
            }
        } else {
            PlayerWaterStateSummary {
                mode: "dry",
                depth_m: 0.0,
                drag_factor: 1.0,
            }
        };

        let net_skid_thermal_kw: f64 = st
            .world
            .racks
            .iter()
            .map(|r| r.net_thermal_export_kw)
            .sum();

        PhysicsTickDelta {
            dt_s: dt,
            time_s: t,
            wind_mps: wind,
            pontoon_waterline_y,
            pontoon_deck_y,
            player_on_pontoon,
            player_water_state: water_summary,
            net_skid_thermal_kw,
            updated_placements,
            pontoon_body_y,
            pontoon_wave_pitch_roll,
            species_contact_sway,
        }
    })
}

#[cfg(any(test, all(target_arch = "wasm32", feature = "qualia-runtime")))]
#[inline]
fn extract_yaw_from_quat(q: [f64; 4]) -> f64 {
    // Recover Y-axis heading yaw (`[0, sin(yaw/2), 0, cos(yaw/2)]`) while discarding prior frame's small wave/wind pitch & roll.
    let siny_cosp = 2.0 * (q[3] * q[1] + q[0] * q[2]);
    let cosy_cosp = 1.0 - 2.0 * (q[0] * q[0] + q[1] * q[1]);
    siny_cosp.atan2(cosy_cosp)
}

#[cfg(any(test, all(target_arch = "wasm32", feature = "qualia-runtime")))]
#[inline]
fn apply_pose_if_changed(
    p: &mut Placement,
    next_translation: [f64; 3],
    next_rotation: [f64; 4],
) -> bool {
    const EPS: f64 = 1.0e-4;
    let mut moved = false;
    for i in 0..3 {
        if next_translation[i].is_finite() && (p.translation[i] - next_translation[i]).abs() > EPS {
            p.translation[i] = next_translation[i];
            moved = true;
        }
    }
    // Handle quaternion double-cover (`q` vs `-q`) so sign flips alone don't trigger false dirty flushes.
    let dot = p.rotation[0] * next_rotation[0]
        + p.rotation[1] * next_rotation[1]
        + p.rotation[2] * next_rotation[2]
        + p.rotation[3] * next_rotation[3];
    let aligned_rot = if dot < 0.0 {
        [
            -next_rotation[0],
            -next_rotation[1],
            -next_rotation[2],
            -next_rotation[3],
        ]
    } else {
        next_rotation
    };
    for i in 0..4 {
        if aligned_rot[i].is_finite() && (p.rotation[i] - aligned_rot[i]).abs() > EPS {
            p.rotation = aligned_rot;
            moved = true;
            break;
        }
    }
    moved
}

#[cfg(any(test, all(target_arch = "wasm32", feature = "qualia-runtime")))]
fn classify_riparian_sway_species<'a>(asset_id: &'a str, asset_url: &'a str) -> Option<&'static str> {
    if asset_id.contains("eucalyptus-camaldulensis") || asset_url.contains("eucalyptus-camaldulensis")
    {
        Some("eucalyptus-camaldulensis")
    } else if asset_id.contains("casuarina-cunninghamiana")
        || asset_id.contains("she-oak")
        || asset_url.contains("casuarina-cunninghamiana")
    {
        Some("casuarina-cunninghamiana")
    } else if asset_id.contains("acacia-dealbata") || asset_url.contains("acacia-dealbata") {
        Some("acacia-dealbata")
    } else {
        None
    }
}

#[cfg(any(test, all(target_arch = "wasm32", feature = "qualia-runtime")))]
fn is_pontoon_asset(asset_id: &str, asset_url: &str) -> bool {
    asset_id == "river-pontoon"
        || asset_id == "cotter-river-pontoon"
        || asset_id.contains("river-pontoon")
        || asset_url.contains("/river-pontoon/")
}

#[cfg(any(test, all(target_arch = "wasm32", feature = "qualia-runtime")))]
fn apply_delta_to_asset_placements(
    delta: &PhysicsTickDelta,
    asset_id: &str,
    asset_url: &str,
    placements: &mut [Placement],
) -> bool {
    let mut any_changed = false;
    let is_pontoon = is_pontoon_asset(asset_id, asset_url);
    let sway_species = classify_riparian_sway_species(asset_id, asset_url);

    let wind = (delta.wind_mps.max(0.0) as f64).min(38.0);
    let t = delta.time_s;
    let gust_amp = if wind > 1.0e-3 {
        (TREE_BREEZE_AMPLITUDE_RAD * (wind / 5.5)).clamp(TREE_BREEZE_AMPLITUDE_RAD * 0.35, 0.095)
    } else {
        TREE_BREEZE_AMPLITUDE_RAD
    };
    let steady_lean = (wind * 0.0026).clamp(0.0, 0.075);

    for p in placements.iter_mut() {
        // Never pull epoch-stowed (`y <= -100 m`) placements above ground!
        if p.translation[1] <= -100.0 {
            continue;
        }

        // 1. Exact instance ID match (covers seeded pontoon, exact trees, moored yield, fractured rails).
        if let Some(upd) = delta
            .updated_placements
            .iter()
            .find(|u| u.id == p.id || (is_pontoon && (u.id == "river-pontoon" && p.id == "cotter-river-pontoon")))
        {
            if is_pontoon && p.id != upd.id {
                let yaw = extract_yaw_from_quat(p.rotation);
                let rot = quat_yaw_pitch_roll(
                    yaw,
                    delta.pontoon_wave_pitch_roll[0],
                    delta.pontoon_wave_pitch_roll[1],
                );
                let next_t = [p.translation[0], upd.translation[1], p.translation[2]];
                any_changed |= apply_pose_if_changed(p, next_t, rot);
            } else {
                any_changed |= apply_pose_if_changed(p, upd.translation, upd.rotation);
            }
            continue;
        }

        // 2. Real scene pontoon asset placements (`"river-pontoon"` / `"cotter-river-pontoon"`):
        // apply live river wave heave + load sink (`pontoon_body_y`) and wave pitch/roll!
        if is_pontoon {
            if let Some(py) = delta.pontoon_body_y {
                let yaw = extract_yaw_from_quat(p.rotation);
                let rot = quat_yaw_pitch_roll(
                    yaw,
                    delta.pontoon_wave_pitch_roll[0],
                    delta.pontoon_wave_pitch_roll[1],
                );
                let next_t = [p.translation[0], py, p.translation[2]];
                any_changed |= apply_pose_if_changed(p, next_t, rot);
            }
            continue;
        }

        // 3. Real scene riparian `RootedSway` tree placements (`eucalyptus-camaldulensis`,
        // `casuarina-cunninghamiana`, `acacia-dealbata`): preserve authored `(x, y, z)` and yaw
        // while applying deterministic phase-desynchronized wind sway & contact sway tilt!
        if let Some(species_slug) = sway_species {
            let phase = deterministic_phase_from_id(&p.id);
            let freq_scale = match species_slug {
                "acacia-dealbata" => 1.24,
                "casuarina-cunninghamiana" => 1.08,
                _ => 0.92,
            };
            let mut pitch = steady_lean + gust_amp * (t * 1.35 * freq_scale + phase).sin();
            let mut roll = 0.65 * gust_amp * (t * 0.98 * freq_scale + phase * 1.33).cos();
            if let Some((_, angle, dir_xz)) = delta
                .species_contact_sway
                .iter()
                .find(|(s, _, _)| s == species_slug)
            {
                pitch += angle * dir_xz[1] * 0.35;
                roll -= angle * dir_xz[0] * 0.35;
            }
            let yaw = extract_yaw_from_quat(p.rotation);
            let rot = quat_yaw_pitch_roll(yaw, pitch, roll);
            let cur_t = p.translation;
            any_changed |= apply_pose_if_changed(p, cur_t, rot);
        }
    }

    any_changed
}

/// Apply live pontoon wave heave/pitch/roll and wind-scaled riparian `RootedSway` rotations to
/// matching scene `assets`, returning `true` whenever at least one placement moved by `> 1e-4`
/// so `play.rs` flushes updated instance records to the GPU (`WP-38`).
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub(crate) fn apply_physics_placements_to_assets(
    delta: &PhysicsTickDelta,
    assets: &mut [super::Asset],
) -> bool {
    let mut dirty = false;
    for asset in assets.iter_mut() {
        if asset.placements.is_empty() {
            continue;
        }
        dirty |= apply_delta_to_asset_placements(
            delta,
            &asset.id,
            &asset.url,
            &mut asset.placements,
        );
    }
    dirty
}

/// Fast, zero-panic 3D camera boom OBB raycast (`origin + t * dir`, `t in [0.0, max_dist_m]`)
/// returning `Some(hit_distance_m)` when an active solid building/skid OBB blocks the camera ray (`WP-20`).
pub fn raycast_camera_obb_distance(
    origin: [f64; 3],
    dir: [f64; 3],
    max_dist_m: f64,
) -> Option<f64> {
    ACTIVE_HMC_PHYSICS_STATE.with(|cell| {
        cell.borrow()
            .world
            .raycast_obb_distance(origin, dir, max_dist_m)
    })
}

/// Register or update a streamed `.hmc` / scene collider in the live physics runtime.
#[allow(dead_code)]
pub fn register_live_hmc_collider(
    instance_id: impl Into<String>,
    asset_id: impl Into<String>,
    spec: ArtefactPhysicsSpec,
    translation: [f64; 3],
    yaw_rad: f64,
    scale: [f64; 3],
) -> StemCompliance {
    ACTIVE_HMC_PHYSICS_STATE.with(|cell| {
        cell.borrow_mut().world.register_instance(
            instance_id,
            asset_id,
            spec,
            translation,
            yaw_rad,
            scale,
        )
    })
}

/// Load a `Q42EMF64` v4 `water-and-grade.emf` payload into the live physics water field.
#[allow(dead_code)]
pub fn ingest_live_water_emf(bytes: &[u8]) -> Result<u32, String> {
    let parsed = ZoneWaterField::from_emf_bytes(bytes)?;
    let count = parsed.emf_brick_count;
    ACTIVE_HMC_PHYSICS_STATE.with(|cell| {
        let mut st = cell.borrow_mut();
        let existing_basins = st.world.water.basins.clone();
        st.world.water = parsed;
        for b in existing_basins {
            st.world.water.register_basin(b);
        }
    });
    Ok(count)
}

/// Reset all fractured `Breakable` props in the live physics runtime on epoch transitions.
#[allow(dead_code)]
pub fn reset_live_epoch_fractures() {
    ACTIVE_HMC_PHYSICS_STATE.with(|cell| {
        cell.borrow_mut().world.reset_epoch_fractures();
    });
}

/// Evaluate a `zone.vibe` policy function against `PoetSnapshot`.
#[allow(dead_code)]
pub fn evaluate_live_zone_policy(
    host: &mut PoetSnapshot,
    source: &str,
    fn_name: &str,
    args: &[JsonValue],
) -> Result<JsonValue, String> {
    evaluate_zone_vibe(host, source, fn_name, args)
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn make_pontoon_spec() -> ArtefactPhysicsSpec {
        ArtefactPhysicsSpec {
            subject: "design:rev1".into(),
            slug: "river-pontoon".into(),
            label: "River pontoon".into(),
            length_m: Some(4.70),
            width_m: Some(2.10),
            height_m: Some(1.15),
            curb_mass_kg: Some(480.0),
            substrate: Some(SubstrateKind::WaterSurface),
            water_relation: Some(WaterRelation::Afloat),
            collision_response: Some(CollisionResponse::YieldThenStop),
            break_impulse_n: Some(4500.0),
            mount: Some(MountKind::Fixed),
            annual_energy_kwh: Some(0.0),
            ..ArtefactPhysicsSpec::default()
        }
    }

    fn make_rail_spec() -> ArtefactPhysicsSpec {
        ArtefactPhysicsSpec {
            subject: "design:rev1".into(),
            slug: "pastoral-stockyard-rail".into(),
            label: "Pastoral stockyard rail".into(),
            length_m: Some(8.0),
            width_m: Some(4.0),
            height_m: Some(1.45),
            curb_mass_kg: Some(320.0),
            substrate: Some(SubstrateKind::SoilFootings),
            water_relation: Some(WaterRelation::AboveGrade),
            collision_response: Some(CollisionResponse::Breakable),
            break_impulse_n: Some(1800.0),
            mount: Some(MountKind::Fixed),
            ..ArtefactPhysicsSpec::default()
        }
    }

    fn make_tree_spec() -> ArtefactPhysicsSpec {
        ArtefactPhysicsSpec {
            subject: "design:rev1".into(),
            slug: "orchard-fruit-tree".into(),
            label: "Orchard fruit tree".into(),
            length_m: Some(2.2),
            width_m: Some(2.2),
            height_m: Some(3.15),
            curb_mass_kg: Some(180.0),
            substrate: Some(SubstrateKind::SoilRooted),
            water_relation: Some(WaterRelation::AboveGrade),
            collision_response: Some(CollisionResponse::RootedSway),
            break_impulse_n: Some(2200.0),
            mount: Some(MountKind::Fixed),
            ..ArtefactPhysicsSpec::default()
        }
    }

    fn make_static_shed_spec() -> ArtefactPhysicsSpec {
        ArtefactPhysicsSpec {
            subject: "design:rev1".into(),
            slug: "community-ablution-block".into(),
            label: "Hot-shower ablution block".into(),
            length_m: Some(6.0),
            width_m: Some(3.0),
            height_m: Some(2.8),
            curb_mass_kg: Some(18_500.0),
            substrate: Some(SubstrateKind::EngineeredPad),
            water_relation: Some(WaterRelation::AboveGrade),
            collision_response: Some(CollisionResponse::StaticStop),
            break_impulse_n: Some(28_000.0),
            mount: Some(MountKind::Fixed),
            ..ArtefactPhysicsSpec::default()
        }
    }

    #[test]
    fn pontoon_floats_at_waterline_plus_022_heaves_yields_and_supports_player() {
        let mut world = HmcPhysicsWorld::new();
        let rx0 = catchment_river_x(0.0);
        world.register_instance(
            "pontoon-1",
            "river-pontoon",
            make_pontoon_spec(),
            [rx0, -0.5, 0.0],
            0.0,
            [1.0, 1.0, 1.0],
        );

        world.step_dynamics(0.016, 0.0, None, DEFAULT_EXPLORER_MASS_KG, |_, _| -0.5);
        let p_t0 = world.bodies[0].latest_pontoon.clone().unwrap();
        let sample_t0 = world.water.sample_water(rx0, 0.0, -0.5, 0.0);
        assert!(sample_t0.has_water);
        assert!(
            (p_t0.translation[1] - (sample_t0.waterline_y + 0.22 + sample_t0.wave_heave_m)).abs()
                < 1e-6
        );

        // Advance time -> pontoon heaves with the river wave.
        world.step_dynamics(0.016, 0.85, None, DEFAULT_EXPLORER_MASS_KG, |_, _| -0.5);
        let p_t1 = world.bodies[0].latest_pontoon.clone().unwrap();
        assert!((p_t1.translation[1] - p_t0.translation[1]).abs() > 1e-4);

        // Stand player on pontoon deck -> sinks by ~0.04 m and water state remains Dry.
        let on_deck_pos = [rx0, p_t1.deck_top_y, 0.0];
        let mut actor_pos = on_deck_pos;
        let mut actor_vel = [0.0, 0.0];
        let step_res = world.resolve_actor_collisions(
            &mut actor_pos,
            &mut actor_vel,
            DEFAULT_ACTOR_RADIUS_M,
            DEFAULT_ACTOR_HEIGHT_M,
            DEFAULT_EXPLORER_MASS_KG,
            0.016,
            0.85,
        );
        assert!(step_res.player_on_floating_deck);
        assert!(step_res.supported_deck_y.is_some());
        let p_loaded = world.bodies[0].latest_pontoon.clone().unwrap();
        assert!((p_loaded.load_sink_m + 0.04).abs() < 1e-6);
        assert_eq!(
            evaluate_player_water_state(&sample_t0, step_res.player_on_floating_deck),
            PlayerWaterState::Dry
        );

        // Bump pontoon from the side while in shallow edge -> yields horizontally (<= 0.35 m).
        let mut bump_pos = [rx0 + 2.55, p_t1.translation[1] + 0.2, 0.0];
        let mut bump_vel = [-3.0, 0.0];
        let bump_res = world.resolve_actor_collisions(
            &mut bump_pos,
            &mut bump_vel,
            DEFAULT_ACTOR_RADIUS_M,
            DEFAULT_ACTOR_HEIGHT_M,
            DEFAULT_EXPLORER_MASS_KG,
            0.016,
            0.85,
        );
        assert!(bump_res.collided_ids.contains(&"pontoon-1".to_string()));
        for _ in 0..10 {
            world.step_dynamics(0.02, 1.0, None, DEFAULT_EXPLORER_MASS_KG, |_, _| -0.5);
        }
        let disp = world.bodies[0].yield_offset_xz[0].hypot(world.bodies[0].yield_offset_xz[1]);
        assert!(disp > 0.005 && disp <= YIELD_MOORED_MAX_OFFSET_M + 1e-6);
    }

    #[test]
    fn water_state_transitions_dry_wading_swimming() {
        let mut water = ZoneWaterField::new();
        water.register_basin(WaterBasin {
            id: "test-pool".into(),
            center_xz: [100.0, 100.0],
            half_extents_xz: [3.0, 3.0],
            yaw_rad: 0.0,
            waterline_y: 1.5,
            max_depth_m: 1.4,
            flow_xz: [0.05, 0.0],
            wave_amp_m: 0.01,
        });

        let dry = water.sample_water(200.0, 200.0, 3.0, 0.0);
        assert_eq!(evaluate_player_water_state(&dry, false), PlayerWaterState::Dry);

        let wade_sample = WaterSample {
            has_water: true,
            waterline_y: 0.24,
            depth_m: 0.55,
            flow_xz: [0.2, 0.0],
            wave_heave_m: 0.0,
            wave_pitch_rad: 0.0,
            wave_roll_rad: 0.0,
        };
        assert!(matches!(
            evaluate_player_water_state(&wade_sample, false),
            PlayerWaterState::Wading { depth_m, drag_factor } if (depth_m - 0.55).abs() < 1e-6 && drag_factor < 1.0
        ));

        let deep_pool = water.sample_water(100.0, 100.0, 0.1, 0.5);
        assert!(deep_pool.has_water && deep_pool.depth_m > WATER_SWIM_MIN_DEPTH_M);
        assert!(matches!(
            evaluate_player_water_state(&deep_pool, false),
            PlayerWaterState::Swimming { .. }
        ));
    }

    #[test]
    fn static_stop_obb_blocks_and_slides_actor() {
        let mut world = HmcPhysicsWorld::new();
        world.register_instance(
            "ablution-1",
            "community-ablution-block",
            make_static_shed_spec(),
            [10.0, 0.0, 10.0],
            0.0,
            [1.0, 1.0, 1.0],
        );

        // Shed length = 6 -> half_x = 3 (x in 7..13), width = 3 -> half_z = 1.5 (z in 8.5..11.5).
        let mut actor_pos = [10.0, 0.5, 11.7]; // overlapping by 0.15 m with radius 0.35 m
        let mut actor_vel = [3.0, -4.0]; // moving +X along wall and -Z into wall
        let res = world.resolve_actor_collisions(
            &mut actor_pos,
            &mut actor_vel,
            DEFAULT_ACTOR_RADIUS_M,
            DEFAULT_ACTOR_HEIGHT_M,
            DEFAULT_EXPLORER_MASS_KG,
            0.016,
            0.0,
        );
        assert_eq!(res.collided_ids, vec!["ablution-1".to_string()]);
        assert!(actor_pos[2] >= 11.5 + DEFAULT_ACTOR_RADIUS_M - 1e-6);
        assert!((actor_vel[0] - 3.0).abs() < 1e-6, "tangential slide preserved");
        assert!(actor_vel[1].abs() < 1e-6, "inward normal velocity zeroed");
    }

    #[test]
    fn rooted_sway_imparts_damped_spring_and_ambient_breeze() {
        let mut world = HmcPhysicsWorld::new();
        world.register_instance(
            "tree-1",
            "orchard-fruit-tree",
            make_tree_spec(),
            [0.0, 0.0, 0.0],
            0.0,
            [1.0, 1.0, 1.0],
        );

        let mut actor_pos = [0.50, 0.5, 0.0];
        let mut actor_vel = [-3.5, 0.0];
        let res = world.resolve_actor_collisions(
            &mut actor_pos,
            &mut actor_vel,
            DEFAULT_ACTOR_RADIUS_M,
            DEFAULT_ACTOR_HEIGHT_M,
            DEFAULT_EXPLORER_MASS_KG,
            0.016,
            0.0,
        );
        assert_eq!(res.collided_ids, vec!["tree-1".to_string()]);
        assert!(actor_pos[0] >= DEFAULT_ROOTED_TRUNK_RADIUS_M + DEFAULT_ACTOR_RADIUS_M - 1e-6);
        assert!(world.bodies[0].sway_vel_rad_s.abs() > 0.1);

        world.step_dynamics(0.10, 0.10, None, DEFAULT_EXPLORER_MASS_KG, |_, _| 0.0);
        let peak_sway = world.bodies[0].sway_angle_rad.abs();
        assert!(peak_sway > 0.01);

        for i in 0..180 {
            world.step_dynamics(
                0.02,
                0.10 + (i as f64) * 0.02,
                None,
                DEFAULT_EXPLORER_MASS_KG,
                |_, _| 0.0,
            );
        }
        assert!(world.bodies[0].sway_angle_rad.abs() < peak_sway * 0.35);
    }

    #[test]
    fn breakable_holds_below_and_fractures_above_break_impulse() {
        let mut world = HmcPhysicsWorld::new();
        world.register_instance(
            "rail-1",
            "pastoral-stockyard-rail",
            make_rail_spec(),
            [0.0, 0.0, 0.0],
            0.0,
            [1.0, 1.0, 1.0],
        );

        // Explorer (80 kg) at 1.5 m/s -> 120 N·s <= 1800 N: holds intact.
        let mut walker_pos = [0.0, 0.5, 2.2];
        let mut walker_vel = [0.0, -1.5];
        let low_res = world.resolve_actor_collisions(
            &mut walker_pos,
            &mut walker_vel,
            DEFAULT_ACTOR_RADIUS_M,
            DEFAULT_ACTOR_HEIGHT_M,
            DEFAULT_EXPLORER_MASS_KG,
            0.016,
            0.0,
        );
        assert!(!world.bodies[0].fractured);
        assert!(low_res.fractured_ids.is_empty());
        assert!(walker_pos[2] >= 2.0 + DEFAULT_ACTOR_RADIUS_M - 1e-6);

        // Vehicle (2450 kg) at 10 m/s -> 24,500 N·s > 1800 N: fractures!
        let mut veh_pos = [0.0, 0.5, 2.2];
        let mut veh_vel = [0.0, -10.0];
        let high_res = world.resolve_actor_collisions(
            &mut veh_pos,
            &mut veh_vel,
            DEFAULT_ACTOR_RADIUS_M,
            DEFAULT_ACTOR_HEIGHT_M,
            DEFAULT_VEHICLE_MASS_KG,
            0.016,
            0.0,
        );
        assert!(world.bodies[0].fractured);
        assert_eq!(high_res.fractured_ids, vec!["rail-1".to_string()]);
        assert!(!high_res.toast_events.is_empty());

        // Disabled collider while fractured; restores on epoch reset.
        let mut post_pos = [0.0, 0.5, 1.0];
        let mut post_vel = [0.0, -2.0];
        let disabled = world.resolve_actor_collisions(
            &mut post_pos,
            &mut post_vel,
            DEFAULT_ACTOR_RADIUS_M,
            DEFAULT_ACTOR_HEIGHT_M,
            DEFAULT_EXPLORER_MASS_KG,
            0.016,
            0.1,
        );
        assert!(disabled.collided_ids.is_empty());

        world.reset_epoch_fractures();
        assert!(!world.bodies[0].fractured);
    }

    #[test]
    fn stem_violations_fire_for_water_surface_and_bay_span_three() {
        let mut bad_pontoon = make_pontoon_spec();
        bad_pontoon.water_relation = Some(WaterRelation::AboveGrade);
        let stem_water = evaluate_stem_compliance(&bad_pontoon);
        assert!(!stem_water.compliant);
        assert!(stem_water
            .violations
            .contains(&"afloat_required_on_water_surface".to_string()));

        let mut bad_float = make_static_shed_spec();
        bad_float.water_relation = Some(WaterRelation::Afloat);
        let stem_land = evaluate_stem_compliance(&bad_float);
        assert!(!stem_land.compliant);
        assert!(stem_land
            .violations
            .contains(&"water_surface_required_when_afloat".to_string()));

        let bad_bay_mod = ArtefactPhysicsSpec {
            slug: "oversize-bay".into(),
            mount: Some(MountKind::SkidBay),
            skid_role: Some("bay_module".into()),
            bay_span: Some(3),
            ..ArtefactPhysicsSpec::default()
        };
        let stem_bay = evaluate_stem_compliance(&bad_bay_mod);
        assert!(!stem_bay.compliant);
        assert!(stem_bay
            .violations
            .contains(&"bay_span_exceeds_two".to_string()));

        let bad_syndef = ArtefactPhysicsSpec {
            slug: "skid-iso-20-synfuel-bad".into(),
            skid_role: Some("composed_plant".into()),
            pathway: Some("syn_diesel".into()),
            product: Some("synthetic_diesel".into()),
            feedstock: Some("water,heat".into()),
            ..ArtefactPhysicsSpec::default()
        };
        let stem_syn = evaluate_stem_compliance(&bad_syndef);
        assert!(!stem_syn.compliant);
        assert!(stem_syn
            .violations
            .contains(&"syn_diesel_incomplete_inputs".to_string()));
    }

    #[test]
    fn quin_index_extracts_both_curie_and_full_iri_forms() {
        let mut idx_curie = BTreeMap::new();
        idx_curie.insert(
            ("design:rev1".into(), "rdf:type".into()),
            vec!["made:Artefact".into()],
        );
        idx_curie.insert(
            ("design:rev1".into(), "made:substrate".into()),
            vec!["\"water_surface\"".into()],
        );
        idx_curie.insert(
            ("design:rev1".into(), "made:waterRelation".into()),
            vec!["\"afloat\"".into()],
        );
        idx_curie.insert(
            ("design:rev1".into(), "made:collisionResponse".into()),
            vec!["\"yield_then_stop\"".into()],
        );
        idx_curie.insert(
            ("design:rev1".into(), "made:lengthM".into()),
            vec!["\"4.700\"^^xsd:decimal".into()],
        );
        idx_curie.insert(
            ("design:rev1".into(), "q42:hasAnimationClip".into()),
            vec!["\"bob_wave\"".into(), "\"mooring_creak\"".into()],
        );
        let q_curie = QuinIndex {
            index: idx_curie,
            rows: 6,
        };
        let s_curie = extract_artefact_spec(&q_curie, None).unwrap();
        assert_eq!(s_curie.substrate, Some(SubstrateKind::WaterSurface));
        assert_eq!(s_curie.water_relation, Some(WaterRelation::Afloat));
        assert_eq!(
            s_curie.collision_response,
            Some(CollisionResponse::YieldThenStop)
        );
        assert!((s_curie.length_m.unwrap() - 4.7).abs() < 1e-6);
        assert_eq!(s_curie.animation_clips, vec!["bob_wave", "mooring_creak"]);

        let mut idx_iri = BTreeMap::new();
        let subj = "<urn:qualia:design:river-pontoon:rev1>";
        idx_iri.insert(
            (subj.into(), "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>".into()),
            vec!["<urn:qualia:made:Artefact>".into()],
        );
        idx_iri.insert(
            (subj.into(), "<urn:qualia:made:substrate>".into()),
            vec!["\"water_surface\"".into()],
        );
        idx_iri.insert(
            (subj.into(), "<urn:qualia:made:waterRelation>".into()),
            vec!["\"afloat\"".into()],
        );
        idx_iri.insert(
            (subj.into(), "<urn:qualia:made:collisionResponse>".into()),
            vec!["\"yield_then_stop\"".into()],
        );
        idx_iri.insert(
            (subj.into(), "<urn:qualia:made:lengthM>".into()),
            vec!["\"4.700\"^^<http://www.w3.org/2001/XMLSchema#decimal>".into()],
        );
        let q_iri = QuinIndex {
            index: idx_iri,
            rows: 5,
        };
        let s_iri = extract_artefact_spec(&q_iri, None).unwrap();
        assert_eq!(s_iri.slug, "river-pontoon");
        assert_eq!(s_iri.substrate, Some(SubstrateKind::WaterSurface));
        assert_eq!(s_iri.water_relation, Some(WaterRelation::Afloat));
        assert!((s_iri.length_m.unwrap() - 4.7).abs() < 1e-6);
    }

    #[test]
    fn iso_skid_6bay_seating_and_thermal_bus_balance() {
        let modules = vec![
            BayModuleInput {
                id: "skid-mod-compute".into(),
                bay_index: 0,
                bay_span: 2,
                thermal_export_kw: 12.0,
            },
            BayModuleInput {
                id: "skid-mod-battery".into(),
                bay_index: 2,
                bay_span: 2,
                thermal_export_kw: -2.4,
            },
            BayModuleInput {
                id: "skid-mod-power-heat".into(),
                bay_index: 4,
                bay_span: 1,
                thermal_export_kw: 0.0,
            },
            BayModuleInput {
                id: "skid-mod-wash".into(),
                bay_index: 5,
                bay_span: 1,
                thermal_export_kw: -6.0,
            },
        ];
        let rack = solve_skid_rack_bay_bus("skid-iso-20-plant", [0.0, 0.0, 0.0], 0.0, &modules).unwrap();
        assert_eq!(rack.occupied_bays, [true; 6]);
        assert!((rack.seated_modules[0].local_bay_offset_m + 1.80).abs() < 1e-6);
        assert!((rack.seated_modules[1].local_bay_offset_m - 0.0).abs() < 1e-6);
        assert!((rack.seated_modules[2].local_bay_offset_m - 1.35).abs() < 1e-6);
        assert!((rack.seated_modules[3].local_bay_offset_m - 2.25).abs() < 1e-6);
        assert!((rack.net_thermal_export_kw - 3.6).abs() < 1e-6);
        assert!(rack.bay_bus_coupled);
    }

    #[test]
    fn actuation_vibe_parses_safely_without_module_header() {
        let src = r#"
// Actuation clips for river-pontoon
fn clamp01(x) {
    if x < 0.0 { return 0.0; }
    if x > 1.0 { return 1.0; }
    return x;
}
fn evaluate_actuation_state(actuation_0, actuation_1, wear_01, power_soc_01, time_s) {
    let two_pi = 6.283185307179586;
    let f0 = 2.2;
    return {
        modal_freq_hz: f0,
        active_clip: "bob_wave",
        available_clips: ["bob_wave","mooring_creak"],
        primary_actuation_rad: clamp01(actuation_0) * 0.85,
        secondary_actuation_rad: clamp01(actuation_1) * 0.45,
        structural_vibration_m: 0.0028 * math.sin(two_pi * f0 * time_s),
        surface_weathering_factor: clamp01(wear_01),
        bus_power_active: clamp01(power_soc_01) > 0.05,
        ground_y: 0.0,
        collision_response: "yield_then_stop"
    };
}
let sample = evaluate_actuation_state(0.30, 0.18, 0.12, 0.84, 1.0);
"#;
        let mut host = PoetSnapshot::default();
        let st = evaluate_actuation_vibe(Some(&mut host), src, 0.30, 0.18, 0.12, 0.84, 0.25);
        assert!((st.modal_freq_hz - 2.2).abs() < 1e-6);
        assert_eq!(st.active_clip, "bob_wave");
        assert_eq!(st.available_clips, vec!["bob_wave", "mooring_creak"]);
        assert!(st.structural_vibration_m.is_finite());
        assert!(st.bus_power_active);
    }

    #[test]
    fn zone_water_field_parses_q42_emf_v4_header_and_float_brick() {
        // Build a synthetic Q42EMF64 v4 container with 1 brick of 1 float64/f32x6 sample.
        let mut buf = vec![0u8; 128 + 128 + 24];
        buf[..8].copy_from_slice(&Q42_EMF_MAGIC);
        buf[8..10].copy_from_slice(&4u16.to_le_bytes()); // version = 4
        buf[10..12].copy_from_slice(&128u16.to_le_bytes()); // header_bytes = 128
        buf[12..16].copy_from_slice(&0u32.to_le_bytes()); // flags = 0 (64-byte align)
        buf[16..24].copy_from_slice(&(buf.len() as u64).to_le_bytes()); // file_bytes
        buf[24..32].copy_from_slice(&128u64.to_le_bytes()); // directory_offset
        buf[32..36].copy_from_slice(&1u32.to_le_bytes()); // brick_count = 1
        buf[36..38].copy_from_slice(&128u16.to_le_bytes()); // dir_entry_bytes = 128
        buf[38..40].copy_from_slice(&1u16.to_le_bytes()); // dir_schema_version = 1
        buf[40..48].copy_from_slice(&256u64.to_le_bytes()); // metadata_offset = 128 + 128
        buf[48..56].copy_from_slice(&0u64.to_le_bytes()); // metadata_len = 0
        let hdr_crc = crc32c_castagnoli(&buf[..128]);
        buf[124..128].copy_from_slice(&hdr_crc.to_le_bytes());

        // Directory entry at 128..256
        buf[128 + 40..128 + 48].copy_from_slice(&256u64.to_le_bytes()); // payload_offset
        buf[128 + 48..128 + 56].copy_from_slice(&24u64.to_le_bytes()); // stored_bytes
        buf[128 + 56..128 + 64].copy_from_slice(&24u64.to_le_bytes()); // decoded_bytes
        buf[128 + 64..128 + 72].copy_from_slice(&1u64.to_le_bytes()); // record_count
        buf[128 + 72..128 + 76].copy_from_slice(&24u32.to_le_bytes()); // stride = 24
        let dir_crc = crc32c_castagnoli(&buf[128..256]);
        buf[128 + 124..128 + 128].copy_from_slice(&dir_crc.to_le_bytes());

        // Payload at 256..280: [x=42.0, z=15.0, waterline_y=0.35, grade_y=-0.65, fx=0.3, fz=0.1]
        for (i, v) in [42.0f32, 15.0, 0.35, -0.65, 0.3, 0.1].into_iter().enumerate() {
            buf[256 + i * 4..256 + (i + 1) * 4].copy_from_slice(&v.to_le_bytes());
        }

        let field = ZoneWaterField::from_emf_bytes(&buf).unwrap();
        assert!(field.emf_verified);
        assert_eq!(field.emf_brick_count, 1);
        let s = field.sample_water(42.5, 15.0, -0.65, 0.0);
        assert!(s.has_water);
        assert!((s.waterline_y - 0.35).abs() < 1e-5);
        assert!((s.depth_m - 1.0).abs() < 1e-5);
    }

    #[test]
    fn zone_vibe_evaluates_via_policy_evaluate() {
        let src = r#"
module zone_test;

pure fn zone_budget(units: f64) -> Record {
    return {
        units: units,
        ready: units > 0.0
    };
}
"#;
        let mut host = PoetSnapshot::default();
        let out = evaluate_zone_vibe(&mut host, src, "zone_budget", &[JsonValue::from(4.0)]).unwrap();
        assert_eq!(out["ready"], JsonValue::Bool(true));
        assert_eq!(out["units"].as_f64(), Some(4.0));
    }

    #[test]
    fn live_tick_entry_points_resolve_walker_obb_step_pontoon_sway_and_raycast_camera() {
        // 1. Walker attempting to penetrate Community Field Studio OBB at (52.0, 148.0), half_z = 2.7 m:
        let gy = catchment_height_at(52.0, 150.8);
        let resolved = resolve_walker_obb_collision([52.0, 150.8], 0.35, gy);
        assert!(
            resolved[1] >= 148.0 + 2.7 + 0.35 - 1e-4,
            "walker pushed out of Field Studio OBB: {:?}",
            resolved
        );
        // NaN input fail-safe (zero panic):
        assert_eq!(resolve_walker_obb_collision([f64::NAN, 0.0], 0.35, 0.0), [0.0, 0.0]);

        // 2. Step pontoon buoyancy & wind-driven tree sway:
        let tick0 = step_pontoon_and_sway(1.0, 2.5);
        let tick1 = step_pontoon_and_sway(1.4, 14.0);
        assert!(tick1.pontoon_deck_y.is_some());
        assert!((tick1.net_skid_thermal_kw - 3.6).abs() < 1e-6);
        assert!(!tick1.updated_placements.is_empty());
        assert_ne!(tick0.updated_placements[0].translation[1], tick1.updated_placements[0].translation[1]);

        // 3. Camera boom raycast against Community Field Studio OBB vs open sky:
        let studio_y = catchment_height_at(52.0, 148.0) + 1.5;
        let hit = raycast_camera_obb_distance([52.0, studio_y, 156.0], [0.0, 0.0, -1.0], 12.0)
            .expect("ray directed at Field Studio south wall must hit");
        // Wall face is at z = 148.0 + 2.7 = 150.7 -> distance from 156.0 is 5.3 m
        assert!((hit - 5.3).abs() < 1e-3, "expected 5.3 m camera hit distance, got {hit}");
        assert!(raycast_camera_obb_distance([52.0, studio_y, 156.0], [0.0, 1.0, 0.0], 12.0).is_none());

        // 4. Walker stepping onto floating `river-pontoon` from underwater riverbed `ground_y = -0.95 m`
        // receives `Some(deck_top_y)` (> +0.85 m) instead of sinking to the riverbed!
        let pontoon_x = catchment_river_x(6.0);
        let (deck_xz, deck_y) = resolve_walker_obb_and_deck([pontoon_x, 6.0], 0.35, -0.95);
        assert!((deck_xz[0] - pontoon_x).abs() < 0.05);
        let deck_top = deck_y.expect("pontoon deck height returned over underwater riverbed");
        assert!(deck_top > 0.80, "expected floating pontoon deck > 0.80 m, got {deck_top}");

        // 5. Placement delta flushing animates real pontoon & riparian flora placements while skipping stowed y = -500 m:
        let mut tree_pls = vec![
            Placement {
                id: "red-gum-streamed-1".into(),
                translation: [15.0, 3.2, 8.0],
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0, 1.0, 1.0],
            },
            Placement {
                id: "red-gum-stowed".into(),
                translation: [15.0, -500.0, 8.0],
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0, 1.0, 1.0],
            },
        ];
        let moved = apply_delta_to_asset_placements(
            &tick1,
            "eucalyptus-camaldulensis",
            "/intenteco/eucalyptus-camaldulensis/dist/eucalyptus-camaldulensis.10d",
            &mut tree_pls,
        );
        assert!(moved);
        assert_ne!(tree_pls[0].rotation, [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(tree_pls[1].rotation, [0.0, 0.0, 0.0, 1.0], "stowed placement untouched");
    }
}
