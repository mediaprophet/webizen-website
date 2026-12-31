// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Statistical Sphere HUD: Observer Standpoint, sealed ABS `.q42` cubes, and plural `si:` instruments.

mod catalog;
mod eval;

use super::*;
use catalog::{load_all_cubes_and_instruments, StatsState};
use eval::{publish_receipt, render_live};

pub(super) const PRESENT_HORIZON_YEAR: i64 = 2026;
pub(super) const SERVICE_DEMAND_THRESHOLD: f64 = 4000.0;
pub(super) const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
pub(super) const HONESTY_POLICY_IRI: &str =
    "https://ns.webizen.org/si/policy/fail-closed-no-person-pivot";
pub(super) const SI_NS: &str = "https://ns.webizen.org/si";

#[derive(Clone, Copy)]
pub(super) struct CubeSpec {
    pub(super) edition: &'static str,
    pub(super) resource_id: &'static str,
    pub(super) url: &'static str,
    pub(super) vault_path: &'static str,
    pub(super) sa2_code: &'static str,
    pub(super) ref_area_iri: &'static str,
    pub(super) published_year: i64,
}

/// ABS SA2 `.q42` cube descriptors; SHA-256 digests are resolved dynamically from
/// the mounted `cotter-field-study.cartridge.q42.yaml` via `crate::runtime::cartridge_resource_sha256`.
pub(super) const CUBES: [CubeSpec; 2] = [
    CubeSpec {
        edition: "ASGS_2016",
        resource_id: "abs-erp-asgs2016-act-sa2",
        url: "/data/ewm/abs/abs-erp-asgs2016-act-sa2.q42",
        vault_path: "data/ewm/abs/abs-erp-asgs2016-act-sa2.q42",
        sa2_code: "801051053",
        ref_area_iri: "https://linked.data.gov.au/dataset/asgs2016/SA2/801051053",
        published_year: 2022,
    },
    CubeSpec {
        edition: "ASGS_2021",
        resource_id: "abs-erp-asgs2021-act-sa2",
        url: "/data/ewm/abs/abs-erp-asgs2021-act-sa2.q42",
        vault_path: "data/ewm/abs/abs-erp-asgs2021-act-sa2.q42",
        sa2_code: "801051055",
        ref_area_iri: "https://linked.data.gov.au/dataset/asgsed3/SA2/801051055",
        published_year: 2025,
    },
];

pub(super) fn resolve_cube_sha256(resource_id: &str) -> String {
    crate::runtime::cartridge_resource_sha256(resource_id).unwrap_or_default()
}

pub(super) fn controls(state: &Lab) -> Result<(), JsValue> {
    let root = doc()
        .get_element_by_id("native-lab-statistics")
        .ok_or_else(|| err("Missing statistics instrument"))?;
    add(&root, "h3", "", "Webizen & Civics Statistical Sphere")?;
    add(
        &root,
        "p",
        "",
        "Inspect immutable ABS .q42 cubes under an explicit obs:ObserverStandpoint and si:HonestyPolicy. Contemporary views never substitute later releases when publishedYear exceeds obs:knowledgeHorizon.",
    )?;

    let slider = input(
        &root,
        "native-stats-year",
        "Observed Time (obs:observedTime)",
        "range",
        "2024",
    )?;
    slider.set_min("2016");
    slider.set_max("2025");
    slider.set_step("1");
    slider.set_value("2024");
    add(&root, "p", "native-stats-year-value", "Observed year: 2024")?;

    let mode_sel = add_select(
        &root,
        "native-stats-view-mode",
        "View Mode (obs:viewMode)",
        &[
            ("RetrospectiveView", "RetrospectiveView (knowledgeHorizon = Present)"),
            ("ContemporaryView", "ContemporaryView (knowledgeHorizon = observedTime)"),
        ],
        "RetrospectiveView",
    )?;
    let lens_sel = add_select(
        &root,
        "native-stats-lens",
        "Semantic Instrument Lens (si:)",
        &[
            ("compare", "Compare Rival Models (A vs B)"),
            ("gate", "Regional Demographic & Data-Quality Gate"),
        ],
        "compare",
    )?;

    let publish_btn = button(&root, "native-stats-publish", "Publish Standpoint Receipt")?;
    let standalone = add(
        &root,
        "a",
        "native-stats-standalone",
        "Inspect standalone Statistical Sphere (/statistics-sphere.html)",
    )?;
    standalone.set_attribute("href", "/statistics-sphere.html")?;
    standalone.set_attribute("target", "_blank")?;
    standalone.set_attribute("rel", "noopener")?;
    add(&root, "div", "native-stats-output", "")?;

    let stats_state = Rc::new(RefCell::new(StatsState {
        observations: Vec::new(),
        instruments: catalog::HydratedInstrumentCatalog::default(),
        loaded: false,
        load_error: None,
    }));
    for (target, ev_name) in [
        (slider.unchecked_ref::<web_sys::EventTarget>(), "input"),
        (mode_sel.unchecked_ref::<web_sys::EventTarget>(), "change"),
        (lens_sel.unchecked_ref::<web_sys::EventTarget>(), "change"),
    ] {
        let ss = stats_state.clone();
        event(target, ev_name, move |_| {
            if let Err(e) = render_live(&ss) {
                error(e);
            }
        })?;
    }

    let (ss_pub, lab_pub) = (stats_state.clone(), state.clone());
    event(publish_btn.unchecked_ref(), "click", move |_| {
        if let Err(e) = publish_receipt(&ss_pub, &lab_pub) {
            error(e);
        }
    })?;
    render_live(&stats_state)?;

    let ss_load = stats_state.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let (loaded, hydrated_inst) = load_all_cubes_and_instruments().await;
        {
            let mut st = ss_load.borrow_mut();
            st.instruments = hydrated_inst;
            match loaded {
                Ok(obs) => {
                    st.observations = obs;
                    st.loaded = true;
                    st.load_error = None;
                }
                Err(e) => {
                    st.loaded = false;
                    st.load_error = Some(
                        e.as_string()
                            .unwrap_or_else(|| "Failed to verify sealed ABS .q42 cubes".into()),
                    );
                }
            }
        }
        if let Err(e) = render_live(&ss_load) {
            error(e);
        }
    });
    Ok(())
}

fn add_select(
    parent: &Element,
    id: &str,
    label: &str,
    opts: &[(&str, &str)],
    default: &str,
) -> Result<Element, JsValue> {
    let lbl = add(parent, "label", "", label)?;
    lbl.set_attribute("for", id)?;
    let sel = add(parent, "select", id, "")?;
    for (v, l) in opts {
        option(&sel, v, l)?;
    }
    if let Ok(s) = sel.clone().dyn_into::<HtmlSelectElement>() {
        s.set_value(default);
    }
    Ok(sel)
}
