// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Q42 ABS cube loader, cartridge SHA-256 verification, and `si:` instrument catalog hydration.

use super::{resolve_cube_sha256, CubeSpec, CUBES, HONESTY_POLICY_IRI, RDF_TYPE, SERVICE_DEMAND_THRESHOLD, SI_NS};
use super::super::*;
use qualia_core_db::{
    q_hash,
    query::sdmx_cube::{
        civil_to_unix_secs, hash_edition_scoped_region, parse_iso8601_time_period,
        ConfidentialityMark, SdmxObservationV2, QB_CONF_STATUS, QB_DATASET, QB_OBSERVATION,
        QB_OBS_VALUE, QB_REF_AREA, QB_TIME_PERIOD, STAT_SPATIAL_EDITION,
    },
};

const STATISTICAL_INSTRUMENTS_Q42_URL: &str = "/data/ewm/statistical-instruments.q42";
const SI_TERM_NS: &str = "https://ns.webizen.org/semantic-instrument/";
const SKOS_PREF_LABEL: &str = "http://www.w3.org/2004/02/skos/core#prefLabel";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum InstrumentVaultDigest {
    Verified(crate::runtime::verified_digest::VerifiedSha256),
    UnverifiedFallbackDefaults,
}

impl InstrumentVaultDigest {
    pub(super) fn as_hex(self) -> Option<String> {
        match self {
            Self::Verified(d) => Some(d.to_hex()),
            Self::UnverifiedFallbackDefaults => None,
        }
    }

    pub(super) fn status_label(self) -> String {
        match self {
            Self::Verified(d) => {
                let hex = d.to_hex();
                format!("data/ewm/statistical-instruments.q42 ({})", &hex[..16])
            }
            Self::UnverifiedFallbackDefaults => {
                "UnverifiedFallbackDefaults (cartridge-pinned si: vault not hydrated)".into()
            }
        }
    }
}

#[derive(Clone)]
pub(super) struct HydratedInstrumentCatalog {
    pub(super) vault_sha256: InstrumentVaultDigest,
    pub(super) honesty_policy_iri: String,
    pub(super) service_demand_threshold: f64,
    pub(super) model_a_weight: f64,
    pub(super) model_b_weight: f64,
    pub(super) gate_entry_point: String,
    pub(super) model_a_entry_point: String,
    pub(super) model_b_entry_point: String,
    pub(super) gate_label: String,
    pub(super) model_a_label: String,
    pub(super) model_b_label: String,
}

impl Default for HydratedInstrumentCatalog {
    fn default() -> Self {
        Self {
            vault_sha256: InstrumentVaultDigest::UnverifiedFallbackDefaults,
            honesty_policy_iri: HONESTY_POLICY_IRI.into(),
            service_demand_threshold: SERVICE_DEMAND_THRESHOLD,
            model_a_weight: 0.025,
            model_b_weight: 0.032,
            gate_entry_point: format!("{SI_NS}/regional-demographic-gate/1.0.0#assess"),
            model_a_entry_point: format!("{SI_NS}/housing-stress-model-a/1.0.0#assess"),
            model_b_entry_point: format!("{SI_NS}/housing-stress-model-b/1.0.0#assess"),
            gate_label: "Regional Demographic Threshold (>= 4,000)".into(),
            model_a_label: "Model A (Specialist 30/40 Benchmark)".into(),
            model_b_label: "Model B (Community Living-Cost Lens)".into(),
        }
    }
}

pub(super) struct StatsState {
    pub(super) observations: Vec<SdmxObservationV2>,
    pub(super) instruments: HydratedInstrumentCatalog,
    pub(super) loaded: bool,
    pub(super) load_error: Option<String>,
}

fn decode_statistical_instruments_q42(raw: &[u8]) -> Option<HydratedInstrumentCatalog> {
    let mut host = PoetSnapshot::default();
    crate::runtime::knowledge::admit(
        &mut host,
        raw,
        "statistical-instruments",
        "data/ewm/statistical-instruments.q42",
    )
    .ok()?;
    let index = crate::runtime::knowledge::QuinIndex::from_host(&host).ok()?;
    let cat_digest = crate::runtime::verified_digest::VerifiedSha256::compute(raw);
    let mut cat = HydratedInstrumentCatalog {
        vault_sha256: InstrumentVaultDigest::Verified(cat_digest),
        ..HydratedInstrumentCatalog::default()
    };

    let entry_pred = format!("{SI_TERM_NS}entryPoint");
    let policy_pred = format!("{SI_TERM_NS}honestyPolicy");
    for (slug, ep_slot, lbl_slot, param_slot) in [
        (
            "regional-demographic-gate",
            &mut cat.gate_entry_point,
            &mut cat.gate_label,
            &mut cat.service_demand_threshold,
        ),
        (
            "housing-stress-model-a",
            &mut cat.model_a_entry_point,
            &mut cat.model_a_label,
            &mut cat.model_a_weight,
        ),
        (
            "housing-stress-model-b",
            &mut cat.model_b_entry_point,
            &mut cat.model_b_label,
            &mut cat.model_b_weight,
        ),
    ] {
        let inst_iri = format!("{SI_NS}/{slug}");
        let rel_iri = format!("{SI_NS}/{slug}/1.0.0");
        if let Some(ep) = pred_text(&index, &rel_iri, &entry_pred) {
            if !ep.is_empty() {
                *ep_slot = ep;
            }
        }
        if let Some(pol) = pred_text(&index, &rel_iri, &policy_pred) {
            if !pol.is_empty() {
                cat.honesty_policy_iri = pol;
            }
        }
        if let Some(pref) = pred_text(&index, &inst_iri, SKOS_PREF_LABEL) {
            if !pref.is_empty() {
                *lbl_slot = pref;
            }
        }
        for p_local in ["threshold", "serviceDemandThreshold", "parameter", "weight"] {
            let p_iri = format!("{SI_TERM_NS}{p_local}");
            if let Some(num) = pred_text(&index, &rel_iri, &p_iri)
                .or_else(|| pred_text(&index, &inst_iri, &p_iri))
                .and_then(|s| s.parse::<f64>().ok())
                .filter(|v| v.is_finite() && *v > 0.0)
            {
                *param_slot = num;
                break;
            }
        }
    }
    Some(cat)
}

pub(super) async fn load_all_cubes_and_instruments(
) -> (Result<Vec<SdmxObservationV2>, JsValue>, HydratedInstrumentCatalog) {
    let hydrated = match bytes(STATISTICAL_INSTRUMENTS_Q42_URL, 2 * 1024 * 1024).await {
        Ok(raw) => {
            let expected = crate::runtime::federation::resolve_in_repo_manifest_digest(
                "statistical-instruments",
                STATISTICAL_INSTRUMENTS_Q42_URL,
            );
            if expected.is_some_and(|exp| exp.verify_bytes(&raw)) {
                decode_statistical_instruments_q42(&raw).unwrap_or_default()
            } else {
                HydratedInstrumentCatalog::default()
            }
        }
        Err(_) => HydratedInstrumentCatalog::default(),
    };
    let cubes_res = async {
        let mut all = Vec::new();
        for spec in CUBES {
            let raw = bytes(spec.url, 4 * 1024 * 1024).await?;
            all.extend(decode_cube(spec, &raw)?);
        }
        Ok(all)
    }
    .await;
    (cubes_res, hydrated)
}

fn decode_cube(spec: CubeSpec, raw: &[u8]) -> Result<Vec<SdmxObservationV2>, JsValue> {
    let expected = crate::runtime::verified_digest::VerifiedSha256::from_hex(&resolve_cube_sha256(spec.resource_id))
        .ok()
        .or_else(|| crate::runtime::federation::resolve_in_repo_manifest_digest(spec.resource_id, spec.url))
        .ok_or_else(|| {
            err(format!(
                "ENF-07 fail-closed: missing pinned SHA-256 for ABS cube {}",
                spec.vault_path
            ))
        })?;
    if !expected.verify_bytes(raw) {
        return Err(err(format!(
            "{} digest mismatch",
            spec.vault_path
        )));
    }
    let mut host = PoetSnapshot::default();
    crate::runtime::knowledge::admit(&mut host, raw, spec.edition, spec.vault_path).map_err(err)?;
    let index = crate::runtime::knowledge::QuinIndex::from_host(&host).map_err(err)?;

    let mut obs_subjects = Vec::new();
    for ((subj, pred), objects) in &index.index {
        if strip_angles(pred) == RDF_TYPE && objects.iter().any(|o| strip_angles(o) == QB_OBSERVATION) {
            let clean = strip_angles(subj).to_string();
            if !obs_subjects.iter().any(|x| x == &clean) {
                obs_subjects.push(clean);
            }
        }
    }

    let published_at_unix = civil_to_unix_secs(spec.published_year, 1, 1);
    let mut out = Vec::new();
    for obs_iri in obs_subjects {
        let (Some(ref_area), Some(period), Some(val_str)) = (
            pred_text(&index, &obs_iri, QB_REF_AREA),
            pred_text(&index, &obs_iri, QB_TIME_PERIOD),
            pred_text(&index, &obs_iri, QB_OBS_VALUE),
        ) else {
            continue;
        };
        let Some((valid_start_unix, valid_end_unix)) = parse_iso8601_time_period(&period) else {
            continue;
        };
        let Some(measure_value) = val_str.parse::<f64>().ok().filter(|v| v.is_finite()) else {
            continue;
        };
        let edition = pred_text(&index, &obs_iri, STAT_SPATIAL_EDITION).unwrap_or_else(|| spec.edition.into());
        let dataset_iri = pred_text(&index, &obs_iri, QB_DATASET).unwrap_or_default();
        let conf_str = pred_text(&index, &obs_iri, QB_CONF_STATUS).unwrap_or_default();
        let area_code = ref_area.rsplit('/').next().unwrap_or(spec.sa2_code);
        out.push(SdmxObservationV2 {
            dataset_id: q_hash(&dataset_iri),
            observation_id: q_hash(&obs_iri),
            valid_start_unix,
            valid_end_unix,
            published_at_unix,
            spatial_edition_hash: q_hash(&edition),
            geo_region_iri_hash: hash_edition_scoped_region(&edition, area_code),
            measure_uri: q_hash("ERP"),
            unit_uri: q_hash("PSNS"),
            measure_value,
            confidentiality: parse_conf(&conf_str),
        });
    }
    let target_geo = hash_edition_scoped_region(spec.edition, spec.sa2_code);
    if !out.iter().any(|o| o.geo_region_iri_hash == target_geo) {
        return Err(err(format!(
            "No SA2/{} qb:Observation records decoded from {}",
            spec.sa2_code, spec.vault_path
        )));
    }
    Ok(out)
}

fn strip_angles(s: &str) -> &str {
    let t = s.trim();
    t.strip_prefix('<').and_then(|r| r.strip_suffix('>')).unwrap_or(t)
}

fn strip_lit(raw: &str) -> String {
    let mut t = raw.trim();
    if let Some((h, _)) = t.split_once("\"^^") {
        t = h;
    } else if let Some((h, _)) = t.rsplit_once("\"@") {
        t = h;
    }
    strip_angles(t.trim_matches('"')).trim().to_string()
}

fn pred_text(index: &crate::runtime::knowledge::QuinIndex, subject: &str, pred_iri: &str) -> Option<String> {
    let (bare_s, ang_s) = (strip_angles(subject), format!("<{}>", strip_angles(subject)));
    let (bare_p, ang_p) = (strip_angles(pred_iri), format!("<{}>", strip_angles(pred_iri)));
    for s in [bare_s, ang_s.as_str()] {
        for p in [bare_p, ang_p.as_str()] {
            if let Some(first) = index.index.get(&(s.to_string(), p.to_string())).and_then(|v| v.first()) {
                return Some(strip_lit(first));
            }
        }
    }
    None
}

fn parse_conf(raw: &str) -> ConfidentialityMark {
    let local = raw.rsplit('/').next().unwrap_or(raw).rsplit(':').next().unwrap_or(raw);
    match local.trim().to_ascii_uppercase().as_str() {
        "C" | "N" | "CONFIDENTIAL" | "SUPPRESSED" | "SUPPRESSEDFORPRIVACY" => {
            ConfidentialityMark::SuppressedForPrivacy
        }
        "P" | "PERTURBED" | "PROVISIONAL" => ConfidentialityMark::Perturbed,
        "E" | "ESTIMATED" | "MODELLED" | "MODELLEDESTIMATE" => {
            ConfidentialityMark::ModelledEstimate
        }
        _ => ConfidentialityMark::Public,
    }
}
