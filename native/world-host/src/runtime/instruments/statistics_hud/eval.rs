//! Statistical Sphere standpoint evaluation, live DOM rendering, and receipt publishing.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::catalog::StatsState;
use super::{resolve_cube_sha256, CubeSpec, CUBES, PRESENT_HORIZON_YEAR, SI_NS};
use super::super::*;
use qualia_core_db::{
    q_hash,
    query::sdmx_cube::{
        civil_to_unix_secs, filter_by_observer_standpoint, hash_edition_scoped_region,
        ObserverStandpoint, SdmxObservationV2, TemporalMatchQuality,
    },
    semantic_instruments::statistical_sphere::{
        evaluate_statistical_instrument, StatisticalEvalOutcome, StatisticalExecutionReceipt,
        StatisticalInstrumentSpec, StatisticalMethodKind, StatisticalResultClaim,
    },
};

pub(super) type InstrumentRun = (String, StatisticalExecutionReceipt, Option<StatisticalResultClaim>);

pub(super) struct Evaluation {
    pub(super) year: i64,
    pub(super) view_mode: &'static str,
    pub(super) lens: &'static str,
    pub(super) horizon_year: i64,
    pub(super) cube: CubeSpec,
    pub(super) cube_sha256: String,
    pub(super) standpoint: ObserverStandpoint,
    pub(super) match_quality: TemporalMatchQuality,
    pub(super) observed_persons: Option<f64>,
    pub(super) honesty_policy_iri: String,
    pub(super) instruments_q42_sha256: Option<String>,
    pub(super) primary: InstrumentRun,
    pub(super) secondary: InstrumentRun,
    pub(super) pivot_guard: (StatisticalExecutionReceipt, Option<StatisticalResultClaim>),
}

fn evaluate(st: &StatsState) -> Result<Evaluation, JsValue> {
    if !st.loaded {
        return Err(err(st.load_error.clone().unwrap_or_else(|| {
            "Verifying sealed ABS .q42 cubes (ASGS_2016 & ASGS_2021)...".into()
        })));
    }
    let year = input_value("native-stats-year")
        .parse::<i64>()
        .unwrap_or(2024)
        .clamp(2016, 2025);
    let view_mode = if select_value("native-stats-view-mode") == "ContemporaryView" {
        "ContemporaryView"
    } else {
        "RetrospectiveView"
    };
    let lens = if select_value("native-stats-lens") == "gate" {
        "gate"
    } else {
        "compare"
    };

    let cube = if year <= 2020 { CUBES[0] } else { CUBES[1] };
    let cube_sha256 = resolve_cube_sha256(cube.resource_id);
    let horizon_year = if view_mode == "ContemporaryView" {
        year
    } else {
        PRESENT_HORIZON_YEAR
    };
    let standpoint = ObserverStandpoint::new(
        civil_to_unix_secs(year, 1, 1),
        civil_to_unix_secs(year, 12, 31) + 86_399,
        civil_to_unix_secs(horizon_year, 12, 31) + 86_399,
        q_hash(cube.edition),
    );
    let target_geo = hash_edition_scoped_region(cube.edition, cube.sa2_code);
    let scoped: Vec<SdmxObservationV2> = st
        .observations
        .iter()
        .copied()
        .filter(|o| o.geo_region_iri_hash == target_geo)
        .collect();
    let mut matched_buf = vec![SdmxObservationV2::default(); scoped.len().max(1)];
    let (matched_count, match_quality) =
        filter_by_observer_standpoint(&scoped, &standpoint, &mut matched_buf);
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
        cube_sha256,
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

pub(super) fn render_live(stats_state: &Rc<RefCell<StatsState>>) -> Result<(), JsValue> {
    let yr_raw = input_value("native-stats-year");
    text(
        "native-stats-year-value",
        &format!(
            "Observed year: {}",
            if yr_raw.is_empty() { "2024" } else { yr_raw.as_str() }
        ),
    );
    let output = doc()
        .get_element_by_id("native-stats-output")
        .ok_or_else(|| err("Missing statistics output container"))?;
    output.set_text_content(None);

    let st = stats_state.borrow();
    if !st.loaded {
        add(
            &output,
            "p",
            "",
            st.load_error.as_deref().unwrap_or(
                "Verifying and decoding sealed ABS .q42 cubes (ASGS_2016 & ASGS_2021)...",
            ),
        )?;
        return Ok(());
    }

    let ev = evaluate(&st)?;
    let pop_text = ev
        .observed_persons
        .map(format_persons)
        .unwrap_or_else(|| "No published record within knowledgeHorizon".into());
    let inst_vault_status = match &ev.instruments_q42_sha256 {
        Some(digest) => format!(
            "data/ewm/statistical-instruments.q42 ({})",
            &digest[..16.min(digest.len())]
        ),
        None => "Fallback built-in si: specification".into(),
    };
    add(&output, "h4", "", "ACT SA2 — Civic / Inner Canberra")?;
    table(
        &output,
        &["Standpoint Dimension", "Evaluated Value"],
        &[
            vec!["Spatial edition".into(), ev.cube.edition.into()],
            vec!["Edition-scoped sdmx-d:refArea".into(), ev.cube.ref_area_iri.into()],
            vec!["Sealed Q42 vault".into(), ev.cube.vault_path.into()],
            vec!["Verified Q42 SHA-256".into(), ev.cube_sha256.clone()],
            vec!["Instrument definitions vault".into(), inst_vault_status],
            vec!["Observed ERP population".into(), pop_text],
            vec!["View mode & horizon".into(), format!("{} (horizon {})", ev.view_mode, ev.horizon_year)],
            vec!["Dataset published year".into(), ev.cube.published_year.to_string()],
        ],
    )?;

    if ev.primary.1.outcome != StatisticalEvalOutcome::Evaluated {
        add(&output, "h4", "", "si:FailClosedMissingInputs")?;
        add(
            &output,
            "p",
            "",
            &format!(
                "Halted fail-closed under si:HonestyPolicy ({}): publishedYear {} exceeds active obs:knowledgeHorizon {}. Present-day data is never substituted.",
                ev.honesty_policy_iri, ev.cube.published_year, ev.horizon_year
            ),
        )?;
        return Ok(());
    }

    add(
        &output,
        "h4",
        "",
        if ev.lens == "compare" {
            "INT-AX-2 Plural Claims (Rival Semantic Instruments)"
        } else {
            "si:Evaluated — Regional Demographic & Data-Quality Gate"
        },
    )?;
    let rows: Vec<Vec<String>> = [&ev.primary, &ev.secondary]
        .iter()
        .map(|(label, rec, claim)| {
            let metric = claim
                .as_ref()
                .map(|c| {
                    if ev.lens == "gate" && rec.instrument_release_id.contains("shacl-quality") {
                        format!("{:.2} (passes SHACL gate: {})", c.computed_metric, c.threshold_triggered)
                    } else if ev.lens == "gate" {
                        format!(
                            "{} ({:.0} persons)",
                            if c.threshold_triggered { "Triggered" } else { "Below threshold" },
                            c.computed_metric
                        )
                    } else {
                        format!("Index {:.2}", c.computed_metric)
                    }
                })
                .unwrap_or_else(|| format!("{:?}", rec.outcome));
            vec![
                label.clone(),
                metric,
                rec.entry_point.clone(),
                format!("0x{:016x}", rec.receipt_id),
            ]
        })
        .collect();
    table(
        &output,
        &["Instrument", "Evaluated Claim", "Entry Point", "Receipt ID"],
        &rows,
    )?;
    add(
        &output,
        "p",
        "",
        &format!(
            "Source .q42 observations remain immutable (INT-AX-9). Person-pivot joins prohibited (STAT-AX-2 guard: {:?}).",
            ev.pivot_guard.0.outcome
        ),
    )?;
    Ok(())
}

pub(super) fn publish_receipt(stats_state: &Rc<RefCell<StatsState>>, lab: &Lab) -> Result<(), JsValue> {
    if lab.borrow().busy {
        return Err(err("Wait for or cancel the active operation first"));
    }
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
            "sha256": ev.cube_sha256, "published_year": ev.cube.published_year, "observed_persons": ev.observed_persons,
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
        (Some(p), Some(c1), Some(c2)) if ev.lens == "compare" => format!(
            "Statistical Sphere {} ({}): {} ({}) — Model A {:.2}, Model B {:.2}",
            ev.year, ev.view_mode, ev.cube.edition, format_persons(p), c1.computed_metric, c2.computed_metric
        ),
        (Some(p), Some(c1), _) => format!(
            "Statistical Sphere {} ({}): {} ({}) — Gate {}",
            ev.year, ev.view_mode, ev.cube.edition, format_persons(p),
            if c1.threshold_triggered { "Triggered" } else { "Below threshold" }
        ),
        _ => format!(
            "Statistical Sphere {} ({}): si:FailClosedMissingInputs ({} published {} > horizon {})",
            ev.year, ev.view_mode, ev.cube.edition, ev.cube.published_year, ev.horizon_year
        ),
    };
    publish(lab, receipt.clone(), &summary)?;
    let results = doc()
        .get_element_by_id("native-lab-results")
        .ok_or_else(|| err("Missing lab results"))?;
    table(
        &results,
        &["Measure", "Receipt Value"],
        &[
            vec!["Observed year".into(), ev.year.to_string()],
            vec!["View mode".into(), ev.view_mode.into()],
            vec!["Knowledge horizon".into(), ev.horizon_year.to_string()],
            vec!["Spatial edition".into(), ev.cube.edition.into()],
            vec!["Primary outcome".into(), format!("{:?}", ev.primary.1.outcome)],
            vec!["STAT-AX-2 person-pivot guard".into(), format!("{:?}", ev.pivot_guard.0.outcome)],
        ],
    )?;
    evidence(&results, &receipt)?;
    text("native-lab-status", &summary);
    Ok(())
}

fn si_spec(
    slug: &str,
    release_tag: &str,
    author: &str,
    method_kind: StatisticalMethodKind,
    ed_hash: u64,
    parameter: f64,
) -> StatisticalInstrumentSpec {
    StatisticalInstrumentSpec {
        instrument_id: format!("{SI_NS}/{slug}"),
        release_id: format!("{SI_NS}/{slug}/{release_tag}"),
        entry_point: format!("{SI_NS}/{slug}/1.0.0#assess"),
        author_agent: author.into(),
        method_kind,
        required_spatial_edition_hash: ed_hash,
        min_public_ratio: 1.0,
        parameter,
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

fn format_persons(v: f64) -> String {
    let s = (v.max(0.0).round() as u64).to_string();
    let mut rev = String::with_capacity(s.len() + s.len() / 3);
    for (idx, ch) in s.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            rev.push(',');
        }
        rev.push(ch);
    }
    format!("{} persons", rev.chars().rev().collect::<String>())
}
