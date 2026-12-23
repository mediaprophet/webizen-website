//! Statistical Sphere HUD: Observer Standpoint, sealed ABS `.q42` cubes, and plural `si:` instruments.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! Licensed under Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use super::*;
use qualia_core_db::{
    q_hash,
    query::sdmx_cube::{
        civil_to_unix_secs, filter_by_observer_standpoint, hash_edition_scoped_region,
        parse_iso8601_time_period, ConfidentialityMark, ObserverStandpoint, SdmxObservationV2,
        TemporalMatchQuality, QB_CONF_STATUS, QB_DATASET, QB_OBSERVATION, QB_OBS_VALUE,
        QB_REF_AREA, QB_TIME_PERIOD, STAT_SPATIAL_EDITION,
    },
    semantic_instruments::statistical_sphere::{
        evaluate_statistical_instrument, StatisticalEvalOutcome, StatisticalExecutionReceipt,
        StatisticalInstrumentSpec, StatisticalMethodKind, StatisticalResultClaim,
    },
};

const PRESENT_HORIZON_YEAR: i64 = 2026;
const SERVICE_DEMAND_THRESHOLD: f64 = 4000.0;
const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const HONESTY_POLICY_IRI: &str = "https://ns.webizen.org/si/policy/fail-closed-no-person-pivot";
const SI_NS: &str = "https://ns.webizen.org/si";

#[derive(Clone, Copy)]
struct CubeSpec {
    edition: &'static str, url: &'static str, vault_path: &'static str,
    sha256: &'static str, sa2_code: &'static str, ref_area_iri: &'static str, published_year: i64,
}

const CUBES: [CubeSpec; 2] = [
    CubeSpec {
        edition: "ASGS_2016", url: "/data/ewm/abs/abs-erp-asgs2016-act-sa2.q42",
        vault_path: "data/ewm/abs/abs-erp-asgs2016-act-sa2.q42",
        sha256: "b844ad0ff4094e7d446758ca2d83bc201a652d71874f657497f9bf18a08799dc",
        sa2_code: "801051053", ref_area_iri: "https://linked.data.gov.au/dataset/asgs2016/SA2/801051053",
        published_year: 2022,
    },
    CubeSpec {
        edition: "ASGS_2021", url: "/data/ewm/abs/abs-erp-asgs2021-act-sa2.q42",
        vault_path: "data/ewm/abs/abs-erp-asgs2021-act-sa2.q42",
        sha256: "9c9a982c9c3f7a552c4f64d9d7e3a277202b7cf0b0c5168a349c81aafaa70f73",
        sa2_code: "801051055", ref_area_iri: "https://linked.data.gov.au/dataset/asgsed3/SA2/801051055",
        published_year: 2025,
    },
];

const STATISTICAL_INSTRUMENTS_Q42_URL: &str = "/data/ewm/statistical-instruments.q42";
const SI_TERM_NS: &str = "https://ns.webizen.org/semantic-instrument/";
const SKOS_PREF_LABEL: &str = "http://www.w3.org/2004/02/skos/core#prefLabel";

#[derive(Clone)]
struct HydratedInstrumentCatalog {
    loaded_from_q42: bool,
    vault_sha256: Option<String>,
    honesty_policy_iri: String,
    service_demand_threshold: f64,
    model_a_weight: f64,
    model_b_weight: f64,
    gate_entry_point: String,
    model_a_entry_point: String,
    model_b_entry_point: String,
    gate_label: String,
    model_a_label: String,
    model_b_label: String,
}

impl Default for HydratedInstrumentCatalog {
    fn default() -> Self {
        Self {
            loaded_from_q42: false,
            vault_sha256: None,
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

struct StatsState {
    observations: Vec<SdmxObservationV2>,
    instruments: HydratedInstrumentCatalog,
    loaded: bool,
    load_error: Option<String>,
}
type InstrumentRun = (String, StatisticalExecutionReceipt, Option<StatisticalResultClaim>);

struct Evaluation {
    year: i64, view_mode: &'static str, lens: &'static str, horizon_year: i64, cube: CubeSpec,
    standpoint: ObserverStandpoint, match_quality: TemporalMatchQuality, observed_persons: Option<f64>,
    honesty_policy_iri: String, instruments_q42_sha256: Option<String>,
    primary: InstrumentRun, secondary: InstrumentRun,
    pivot_guard: (StatisticalExecutionReceipt, Option<StatisticalResultClaim>),
}

pub(super) fn controls(state: &Lab) -> Result<(), JsValue> {
    let root = doc().get_element_by_id("native-lab-statistics").ok_or_else(|| err("Missing statistics instrument"))?;
    add(&root, "h3", "", "Webizen & Civics Statistical Sphere")?;
    add(&root, "p", "", "Inspect immutable ABS .q42 cubes under an explicit obs:ObserverStandpoint and si:HonestyPolicy. Contemporary views never substitute later releases when publishedYear exceeds obs:knowledgeHorizon.")?;

    let slider = input(&root, "native-stats-year", "Observed Time (obs:observedTime)", "range", "2024")?;
    slider.set_min("2016");
    slider.set_max("2025");
    slider.set_step("1");
    slider.set_value("2024");
    add(&root, "p", "native-stats-year-value", "Observed year: 2024")?;

    let mode_sel = add_select(&root, "native-stats-view-mode", "View Mode (obs:viewMode)", &[
        ("RetrospectiveView", "RetrospectiveView (knowledgeHorizon = Present)"),
        ("ContemporaryView", "ContemporaryView (knowledgeHorizon = observedTime)"),
    ], "RetrospectiveView")?;
    let lens_sel = add_select(&root, "native-stats-lens", "Semantic Instrument Lens (si:)", &[
        ("compare", "Compare Rival Models (A vs B)"),
        ("gate", "Regional Demographic & Data-Quality Gate"),
    ], "compare")?;

    let publish_btn = button(&root, "native-stats-publish", "Publish Standpoint Receipt")?;
    let standalone = add(&root, "a", "native-stats-standalone", "Inspect standalone Statistical Sphere (/statistics-sphere.html)")?;
    standalone.set_attribute("href", "/statistics-sphere.html")?;
    standalone.set_attribute("target", "_blank")?;
    standalone.set_attribute("rel", "noopener")?;
    add(&root, "div", "native-stats-output", "")?;

    let stats_state = Rc::new(RefCell::new(StatsState {
        observations: Vec::new(),
        instruments: HydratedInstrumentCatalog::default(),
        loaded: false,
        load_error: None,
    }));
    for (target, ev_name) in [
        (slider.unchecked_ref::<web_sys::EventTarget>(), "input"),
        (mode_sel.unchecked_ref::<web_sys::EventTarget>(), "change"),
        (lens_sel.unchecked_ref::<web_sys::EventTarget>(), "change"),
    ] {
        let ss = stats_state.clone();
        event(target, ev_name, move |_| { if let Err(e) = render_live(&ss) { error(e); } })?;
    }

    let (ss_pub, lab_pub) = (stats_state.clone(), state.clone());
    event(publish_btn.unchecked_ref(), "click", move |_| { if let Err(e) = publish_receipt(&ss_pub, &lab_pub) { error(e); } })?;
    render_live(&stats_state)?;

    let ss_load = stats_state.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let (loaded, hydrated_inst) = load_all_cubes_and_instruments().await;
        {
            let mut st = ss_load.borrow_mut();
            st.instruments = hydrated_inst;
            match loaded {
                Ok(obs) => { st.observations = obs; st.loaded = true; st.load_error = None; }
                Err(e) => {
                    st.loaded = false;
                    st.load_error = Some(e.as_string().unwrap_or_else(|| "Failed to verify sealed ABS .q42 cubes".into()));
                }
            }
        }
        if let Err(e) = render_live(&ss_load) { error(e); }
    });
    Ok(())
}

fn add_select(parent: &Element, id: &str, label: &str, opts: &[(&str, &str)], default: &str) -> Result<Element, JsValue> {
    let lbl = add(parent, "label", "", label)?;
    lbl.set_attribute("for", id)?;
    let sel = add(parent, "select", id, "")?;
    for (v, l) in opts { option(&sel, v, l)?; }
    if let Ok(s) = sel.clone().dyn_into::<HtmlSelectElement>() { s.set_value(default); }
    Ok(sel)
}

fn decode_statistical_instruments_q42(raw: &[u8]) -> Option<HydratedInstrumentCatalog> {
    let mut host = PoetSnapshot::default();
    super::super::knowledge::admit(
        &mut host,
        raw,
        "statistical-instruments",
        "data/ewm/statistical-instruments.q42",
    )
    .ok()?;
    let index = super::super::knowledge::QuinIndex::from_host(&host).ok()?;
    let mut cat = HydratedInstrumentCatalog {
        loaded_from_q42: true,
        vault_sha256: Some(hash(raw)),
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

async fn load_all_cubes_and_instruments() -> (Result<Vec<SdmxObservationV2>, JsValue>, HydratedInstrumentCatalog) {
    let hydrated = match bytes(STATISTICAL_INSTRUMENTS_Q42_URL, 2 * 1024 * 1024).await {
        Ok(raw) => decode_statistical_instruments_q42(&raw).unwrap_or_default(),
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
    let actual = hash(raw);
    if actual != spec.sha256 {
        return Err(err(format!("{} digest mismatch: expected {}, got {actual}", spec.vault_path, spec.sha256)));
    }
    let mut host = PoetSnapshot::default();
    super::super::knowledge::admit(&mut host, raw, spec.edition, spec.vault_path).map_err(err)?;
    let index = super::super::knowledge::QuinIndex::from_host(&host).map_err(err)?;

    let mut obs_subjects = Vec::new();
    for ((subj, pred), objects) in &index.index {
        if strip_angles(pred) == RDF_TYPE && objects.iter().any(|o| strip_angles(o) == QB_OBSERVATION) {
            let clean = strip_angles(subj).to_string();
            if !obs_subjects.iter().any(|x| x == &clean) { obs_subjects.push(clean); }
        }
    }

    let published_at_unix = civil_to_unix_secs(spec.published_year, 1, 1);
    let mut out = Vec::new();
    for obs_iri in obs_subjects {
        let (Some(ref_area), Some(period), Some(val_str)) = (
            pred_text(&index, &obs_iri, QB_REF_AREA),
            pred_text(&index, &obs_iri, QB_TIME_PERIOD),
            pred_text(&index, &obs_iri, QB_OBS_VALUE),
        ) else { continue };
        let Some((valid_start_unix, valid_end_unix)) = parse_iso8601_time_period(&period) else { continue };
        let Some(measure_value) = val_str.parse::<f64>().ok().filter(|v| v.is_finite()) else { continue };
        let edition = pred_text(&index, &obs_iri, STAT_SPATIAL_EDITION).unwrap_or_else(|| spec.edition.into());
        let dataset_iri = pred_text(&index, &obs_iri, QB_DATASET).unwrap_or_default();
        let conf_str = pred_text(&index, &obs_iri, QB_CONF_STATUS).unwrap_or_default();
        let area_code = ref_area.rsplit('/').next().unwrap_or(spec.sa2_code);
        out.push(SdmxObservationV2 {
            dataset_id: q_hash(&dataset_iri), observation_id: q_hash(&obs_iri),
            valid_start_unix, valid_end_unix, published_at_unix,
            spatial_edition_hash: q_hash(&edition),
            geo_region_iri_hash: hash_edition_scoped_region(&edition, area_code),
            measure_uri: q_hash("ERP"), unit_uri: q_hash("PSNS"),
            measure_value, confidentiality: parse_conf(&conf_str),
        });
    }
    let target_geo = hash_edition_scoped_region(spec.edition, spec.sa2_code);
    if !out.iter().any(|o| o.geo_region_iri_hash == target_geo) {
        return Err(err(format!("No SA2/{} qb:Observation records decoded from {}", spec.sa2_code, spec.vault_path)));
    }
    Ok(out)
}

fn evaluate(st: &StatsState) -> Result<Evaluation, JsValue> {
    if !st.loaded {
        return Err(err(st.load_error.clone().unwrap_or_else(|| {
            "Verifying sealed ABS .q42 cubes (ASGS_2016 & ASGS_2021)...".into()
        })));
    }
    let year = input_value("native-stats-year").parse::<i64>().unwrap_or(2024).clamp(2016, 2025);
    let view_mode = if select_value("native-stats-view-mode") == "ContemporaryView" { "ContemporaryView" } else { "RetrospectiveView" };
    let lens = if select_value("native-stats-lens") == "gate" { "gate" } else { "compare" };

    let cube = if year <= 2020 { CUBES[0] } else { CUBES[1] };
    let horizon_year = if view_mode == "ContemporaryView" { year } else { PRESENT_HORIZON_YEAR };
    let standpoint = ObserverStandpoint::new(
        civil_to_unix_secs(year, 1, 1),
        civil_to_unix_secs(year, 12, 31) + 86_399,
        civil_to_unix_secs(horizon_year, 12, 31) + 86_399,
        q_hash(cube.edition),
    );
    let target_geo = hash_edition_scoped_region(cube.edition, cube.sa2_code);
    let scoped: Vec<SdmxObservationV2> = st.observations.iter().copied().filter(|o| o.geo_region_iri_hash == target_geo).collect();
    let mut matched_buf = vec![SdmxObservationV2::default(); scoped.len().max(1)];
    let (matched_count, match_quality) = filter_by_observer_standpoint(&scoped, &standpoint, &mut matched_buf);
    let observed_persons = (matched_count > 0).then(|| matched_buf[0].measure_value);

    let ed = q_hash(cube.edition);
    let inst = &st.instruments;
    let mut spec_a = si_spec(
        "housing-stress-model-a",
        "1.0.0",
        "did:webizen:specialist-a",
        StatisticalMethodKind::RivalCompositeModel,
        ed,
        inst.model_a_weight,
    );
    spec_a.entry_point = inst.model_a_entry_point.clone();
    let mut spec_b = si_spec(
        "housing-stress-model-b",
        "1.0.0",
        "did:webizen:community-b",
        StatisticalMethodKind::RivalCompositeModel,
        ed,
        inst.model_b_weight,
    );
    spec_b.entry_point = inst.model_b_entry_point.clone();
    let mut spec_gate = si_spec(
        "regional-demographic-gate",
        "1.0.0",
        "did:webizen:shacl-gate",
        StatisticalMethodKind::N3LogicThreshold,
        ed,
        inst.service_demand_threshold,
    );
    spec_gate.entry_point = inst.gate_entry_point.clone();
    let spec_qual = si_spec(
        "regional-demographic-gate",
        "1.0.0#shacl-quality",
        "did:webizen:shacl-gate",
        StatisticalMethodKind::ShaclQualityGate,
        ed,
        1.0,
    );

    let (primary, secondary, guard_spec) = if lens == "gate" {
        let (rg, cg) = evaluate_statistical_instrument(&spec_gate, &scoped, &standpoint, false);
        let (rq, cq) = evaluate_statistical_instrument(&spec_qual, &scoped, &standpoint, false);
        (
            (
                format!("{} (>= {:.0})", inst.gate_label, inst.service_demand_threshold),
                rg,
                cg,
            ),
            ("SHACL Non-Suppressed Quality Gate".to_string(), rq, cq),
            &spec_gate,
        )
    } else {
        let (ra, ca) = evaluate_statistical_instrument(&spec_a, &scoped, &standpoint, false);
        let (rb, cb) = evaluate_statistical_instrument(&spec_b, &scoped, &standpoint, false);
        (
            (inst.model_a_label.clone(), ra, ca),
            (inst.model_b_label.clone(), rb, cb),
            &spec_a,
        )
    };
    let pivot_guard = evaluate_statistical_instrument(guard_spec, &scoped, &standpoint, true);
    Ok(Evaluation {
        year,
        view_mode,
        lens,
        horizon_year,
        cube,
        standpoint,
        match_quality,
        observed_persons,
        honesty_policy_iri: inst.honesty_policy_iri.clone(),
        instruments_q42_sha256: inst.vault_sha256.clone(),
        primary,
        secondary,
        pivot_guard,
    })
}

fn render_live(stats_state: &Rc<RefCell<StatsState>>) -> Result<(), JsValue> {
    let yr_raw = input_value("native-stats-year");
    text("native-stats-year-value", &format!("Observed year: {}", if yr_raw.is_empty() { "2024" } else { yr_raw.as_str() }));
    let output = doc().get_element_by_id("native-stats-output").ok_or_else(|| err("Missing statistics output container"))?;
    output.set_text_content(None);

    let st = stats_state.borrow();
    if !st.loaded {
        add(&output, "p", "", st.load_error.as_deref().unwrap_or("Verifying and decoding sealed ABS .q42 cubes (ASGS_2016 & ASGS_2021)..."))?;
        return Ok(());
    }

    let ev = evaluate(&st)?;
    let pop_text = ev.observed_persons.map(format_persons).unwrap_or_else(|| "No published record within knowledgeHorizon".into());
    let inst_vault_status = match &ev.instruments_q42_sha256 {
        Some(digest) => format!("data/ewm/statistical-instruments.q42 ({})", &digest[..16.min(digest.len())]),
        None => "Fallback built-in si: specification".into(),
    };
    add(&output, "h4", "", "ACT SA2 — Civic / Inner Canberra")?;
    table(&output, &["Standpoint Dimension", "Evaluated Value"], &[
        vec!["Spatial edition".into(), ev.cube.edition.into()],
        vec!["Edition-scoped sdmx-d:refArea".into(), ev.cube.ref_area_iri.into()],
        vec!["Sealed Q42 vault".into(), ev.cube.vault_path.into()],
        vec!["Verified Q42 SHA-256".into(), ev.cube.sha256.into()],
        vec!["Instrument definitions vault".into(), inst_vault_status],
        vec!["Observed ERP population".into(), pop_text],
        vec!["View mode & horizon".into(), format!("{} (horizon {})", ev.view_mode, ev.horizon_year)],
        vec!["Dataset published year".into(), ev.cube.published_year.to_string()],
    ])?;

    if ev.primary.1.outcome != StatisticalEvalOutcome::Evaluated {
        add(&output, "h4", "", "si:FailClosedMissingInputs")?;
        add(&output, "p", "", &format!("Halted fail-closed under si:HonestyPolicy ({}): publishedYear {} exceeds active obs:knowledgeHorizon {}. Present-day data is never substituted.", ev.honesty_policy_iri, ev.cube.published_year, ev.horizon_year))?;
        return Ok(());
    }

    add(&output, "h4", "", if ev.lens == "compare" { "INT-AX-2 Plural Claims (Rival Semantic Instruments)" } else { "si:Evaluated — Regional Demographic & Data-Quality Gate" })?;
    let rows: Vec<Vec<String>> = [&ev.primary, &ev.secondary].iter().map(|(label, rec, claim)| {
        let metric = claim.as_ref().map(|c| {
            if ev.lens == "gate" && rec.instrument_release_id.contains("shacl-quality") {
                format!("{:.2} (passes SHACL gate: {})", c.computed_metric, c.threshold_triggered)
            } else if ev.lens == "gate" {
                format!("{} ({:.0} persons)", if c.threshold_triggered { "Triggered" } else { "Below threshold" }, c.computed_metric)
            } else {
                format!("Index {:.2}", c.computed_metric)
            }
        }).unwrap_or_else(|| format!("{:?}", rec.outcome));
        vec![label.clone(), metric, rec.entry_point.clone(), format!("0x{:016x}", rec.receipt_id)]
    }).collect();
    table(&output, &["Instrument", "Evaluated Claim", "Entry Point", "Receipt ID"], &rows)?;
    add(&output, "p", "", &format!("Source .q42 observations remain immutable (INT-AX-9). Person-pivot joins prohibited (STAT-AX-2 guard: {:?}).", ev.pivot_guard.0.outcome))?;
    Ok(())
}

fn publish_receipt(stats_state: &Rc<RefCell<StatsState>>, lab: &Lab) -> Result<(), JsValue> {
    if lab.borrow().busy { return Err(err("Wait for or cancel the active operation first")); }
    let st = stats_state.borrow();
    let ev = evaluate(&st)?;
    let receipt = json!({
        "schema": "webizen.statistical-standpoint-receipt/v1", "licence": "CC-BY-NC-ND-4.0",
        "engine": "QualiaDB sdmx_cube + semantic_instruments::statistical_sphere",
        "observer_standpoint": {
            "observed_year": ev.year, "view_mode": ev.view_mode, "derived_view_mode": format!("{:?}", ev.standpoint.view_mode),
            "knowledge_horizon_year": ev.horizon_year, "observed_start_unix": ev.standpoint.observed_start_unix,
            "observed_end_unix": ev.standpoint.observed_end_unix, "knowledge_horizon_unix": ev.standpoint.knowledge_horizon_unix,
            "temporal_match_quality": format!("{:?}", ev.match_quality),
        },
        "active_cube": {
            "spatial_edition": ev.cube.edition, "ref_area_iri": ev.cube.ref_area_iri, "vault_path": ev.cube.vault_path,
            "sha256": ev.cube.sha256, "published_year": ev.cube.published_year, "observed_persons": ev.observed_persons,
        },
        "instrument_definitions_q42": {
            "vault_path": "data/ewm/statistical-instruments.q42",
            "sha256": ev.instruments_q42_sha256,
        },
        "lens": ev.lens,
        "honesty_policy": { "iri": ev.honesty_policy_iri, "halted_fail_closed": ev.observed_persons.is_none(), "present_day_substituted": false },
        "axioms": {
            "int_ax_2_plural_claims": ev.lens == "compare" && ev.observed_persons.is_some(),
            "int_ax_9_immutable_observations": true,
            "stat_ax_2_person_pivot_outcome": format!("{:?}", ev.pivot_guard.0.outcome),
            "stat_ax_2_person_pivot_claim_emitted": ev.pivot_guard.1.is_some(),
        },
        "executions": [execution_json(&ev.primary.0, &ev.primary.1, ev.primary.2.as_ref()), execution_json(&ev.secondary.0, &ev.secondary.1, ev.secondary.2.as_ref())],
    });
    let summary = match (ev.observed_persons, ev.primary.2.as_ref(), ev.secondary.2.as_ref()) {
        (Some(p), Some(c1), Some(c2)) if ev.lens == "compare" => format!("Statistical Sphere {} ({}): {} ({}) — Model A {:.2}, Model B {:.2}", ev.year, ev.view_mode, ev.cube.edition, format_persons(p), c1.computed_metric, c2.computed_metric),
        (Some(p), Some(c1), _) => format!("Statistical Sphere {} ({}): {} ({}) — Gate {}", ev.year, ev.view_mode, ev.cube.edition, format_persons(p), if c1.threshold_triggered { "Triggered" } else { "Below threshold" }),
        _ => format!("Statistical Sphere {} ({}): si:FailClosedMissingInputs ({} published {} > horizon {})", ev.year, ev.view_mode, ev.cube.edition, ev.cube.published_year, ev.horizon_year),
    };
    publish(lab, receipt.clone(), &summary)?;
    let results = doc().get_element_by_id("native-lab-results").ok_or_else(|| err("Missing lab results"))?;
    table(&results, &["Measure", "Receipt Value"], &[
        vec!["Observed year".into(), ev.year.to_string()], vec!["View mode".into(), ev.view_mode.into()],
        vec!["Knowledge horizon".into(), ev.horizon_year.to_string()], vec!["Spatial edition".into(), ev.cube.edition.into()],
        vec!["Primary outcome".into(), format!("{:?}", ev.primary.1.outcome)], vec!["STAT-AX-2 person-pivot guard".into(), format!("{:?}", ev.pivot_guard.0.outcome)],
    ])?;
    evidence(&results, &receipt)?;
    text("native-lab-status", &summary);
    Ok(())
}

fn si_spec(slug: &str, release_tag: &str, author: &str, method_kind: StatisticalMethodKind, ed_hash: u64, parameter: f64) -> StatisticalInstrumentSpec {
    StatisticalInstrumentSpec {
        instrument_id: format!("{SI_NS}/{slug}"), release_id: format!("{SI_NS}/{slug}/{release_tag}"),
        entry_point: format!("{SI_NS}/{slug}/1.0.0#assess"), author_agent: author.into(),
        method_kind, required_spatial_edition_hash: ed_hash, min_public_ratio: 1.0, parameter,
    }
}

fn execution_json(label: &str, r: &StatisticalExecutionReceipt, claim: Option<&StatisticalResultClaim>) -> Value {
    json!({
        "label": label, "receipt_id": format!("0x{:016x}", r.receipt_id), "instrument_release_id": r.instrument_release_id,
        "entry_point": r.entry_point, "input_commitment": format!("0x{:016x}", r.input_commitment),
        "output_commitment": format!("0x{:016x}", r.output_commitment), "matched_observations": r.matched_observations,
        "suppressed_observations": r.suppressed_observations, "outcome": format!("{:?}", r.outcome),
        "claim": claim.map(|c| json!({
            "claim_id": format!("0x{:016x}", c.claim_id), "computed_metric": c.computed_metric,
            "threshold_triggered": c.threshold_triggered, "epistemic_certainty": c.epistemic_certainty, "summary": c.summary,
        })),
    })
}

fn strip_angles(s: &str) -> &str { let t = s.trim(); t.strip_prefix('<').and_then(|r| r.strip_suffix('>')).unwrap_or(t) }
fn strip_lit(raw: &str) -> String {
    let mut t = raw.trim();
    if let Some((h, _)) = t.split_once("\"^^") { t = h; } else if let Some((h, _)) = t.rsplit_once("\"@") { t = h; }
    strip_angles(t.trim_matches('"')).trim().to_string()
}

fn pred_text(index: &super::super::knowledge::QuinIndex, subject: &str, pred_iri: &str) -> Option<String> {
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
        "C" | "N" | "CONFIDENTIAL" | "SUPPRESSED" | "SUPPRESSEDFORPRIVACY" => ConfidentialityMark::SuppressedForPrivacy,
        "P" | "PERTURBED" | "PROVISIONAL" => ConfidentialityMark::Perturbed,
        "E" | "ESTIMATED" | "MODELLED" | "MODELLEDESTIMATE" => ConfidentialityMark::ModelledEstimate,
        _ => ConfidentialityMark::Public,
    }
}

fn format_persons(v: f64) -> String {
    let s = (v.max(0.0).round() as u64).to_string();
    let mut rev = String::with_capacity(s.len() + s.len() / 3);
    for (idx, ch) in s.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 { rev.push(','); }
        rev.push(ch);
    }
    format!("{} persons", rev.chars().rev().collect::<String>())
}
