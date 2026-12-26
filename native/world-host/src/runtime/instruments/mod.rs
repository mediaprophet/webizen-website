//! Native in-experience proof laboratory; no authored JavaScript controller.
mod data;
mod fields;
mod measures;
mod output_guard_hud;
mod production;
mod references;
mod science;
mod statistics_hud;
mod story_studio_hud;
mod wesl_forge_hud;
pub mod civics_kit_hud;
pub mod species;
pub mod space_weather_hud;
pub mod star_taxi_hud;
use super::*;
use crate::proof;
type Lab = Rc<RefCell<LabState>>;
struct LabState {
    catalogue: Value,
    descriptor: Value,
    dataset: Option<proof::Dataset>,
    result: Value,
    page: usize,
    job: u64,
    busy: bool,
    world: Shared,
}
fn add(parent: &Element, tag: &str, id: &str, value: &str) -> Result<Element, JsValue> {
    let e = doc().create_element(tag)?;
    if !id.is_empty() {
        e.set_id(id);
    }
    e.set_text_content(Some(value));
    parent.append_child(&e)?;
    Ok(e)
}
fn button(parent: &Element, id: &str, label: &str) -> Result<Element, JsValue> {
    let b = add(parent, "button", id, label)?;
    b.set_attribute("type", "button")?;
    Ok(b)
}
fn input(
    parent: &Element,
    id: &str,
    label: &str,
    kind: &str,
    value: &str,
) -> Result<HtmlInputElement, JsValue> {
    let l = add(parent, "label", "", label)?;
    l.set_attribute("for", id)?;
    let e = add(parent, "input", id, "")?.dyn_into::<HtmlInputElement>()?;
    e.set_type(kind);
    e.set_value(value);
    Ok(e)
}
fn input_value(id: &str) -> String {
    doc()
        .get_element_by_id(id)
        .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
        .map(|e| e.value())
        .unwrap_or_default()
}
fn select_value(id: &str) -> String {
    doc()
        .get_element_by_id(id)
        .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
        .map(|e| e.value())
        .unwrap_or_default()
}
fn option(parent: &Element, value: &str, label: &str) -> Result<(), JsValue> {
    let e = add(parent, "option", "", label)?;
    e.set_attribute("value", value)
}
fn error(e: JsValue) {
    web_sys::console::error_1(&e);
    if let Some(status) = doc().get_element_by_id("native-lab-status") {
        let _ = status.set_attribute("data-state", "error");
        let _ = status.set_attribute("role", "alert");
    }
    text(
        "native-lab-status",
        &e.as_string()
            .unwrap_or("The operation could not complete".into()),
    );
}
fn table(parent: &Element, heads: &[&str], rows: &[Vec<String>]) -> Result<(), JsValue> {
    let t = add(parent, "table", "", "")?;
    let h = add(&t, "thead", "", "")?;
    let tr = add(&h, "tr", "", "")?;
    for name in heads {
        let th = add(&tr, "th", "", name)?;
        th.set_attribute("scope", "col")?;
    }
    let body = add(&t, "tbody", "", "")?;
    for row in rows {
        let tr = add(&body, "tr", "", "")?;
        for v in row {
            add(&tr, "td", "", v)?;
        }
    }
    Ok(())
}
fn publish(state: &Lab, value: Value, summary: &str) -> Result<(), JsValue> {
    if let Some(status) = doc().get_element_by_id("native-lab-status") {
        status.remove_attribute("data-state")?;
        status.set_attribute("role", "status")?;
    }
    let result = doc()
        .get_element_by_id("native-lab-results")
        .ok_or(err("Missing lab results"))?;
    result.set_text_content(None);
    add(&result, "h3", "", summary)?;
    let mut export_obj = serde_json::Map::new();
    export_obj.insert(
        "@context".into(),
        json!({
            "@vocab": "https://ns.civics.au/qualiadb/core#",
            "qdb": "https://ns.civics.au/qualiadb/core#",
            "qinst": "https://ns.civics.au/qualiadb/semantic-instruments#",
            "webizen": "https://ns.civics.au/webizen/fiduciary#"
        }),
    );
    export_obj.insert("@id".into(), json!("urn:qualia:instrument-result:webizen:v1"));
    export_obj.insert(
        "@type".into(),
        json!(["HypermediaDocument", "qinst:InstrumentExecutionReceipt"]),
    );
    export_obj.insert("result".into(), value.clone());
    let yaml_export = webizen_cartridge::encode_yaml_value(&Value::Object(export_obj))
        .unwrap_or_else(|_| value.to_string());
    let encoded = js_sys::encode_uri_component(&yaml_export);
    let a = add(
        &result,
        "a",
        "native-lab-export",
        "Export this result and evidence",
    )?;
    a.set_attribute(
        "href",
        &format!(
            "data:{};charset=utf-8,{encoded}",
            webizen_cartridge::YAML_LD_Q42_MEDIA_TYPE
        ),
    )?;
    a.set_attribute("download", "webizen-native-result.q42.yaml")?;
    state.borrow_mut().result = value.clone();
    js_sys::Reflect::set(
        &web_sys::window().unwrap(),
        &"__webizenNativeInstrument".into(),
        &js_sys::JSON::parse(&value.to_string())?,
    )?;
    Ok(())
}
fn evidence(parent: &Element, value: &Value) -> Result<(), JsValue> {
    let d = add(parent, "details", "", "")?;
    add(&d, "summary", "", "Inspect native execution receipt")?;
    add(
        &d,
        "pre",
        "",
        &serde_json::to_string_pretty(value).map_err(err)?,
    )?;
    Ok(())
}
async fn yield_browser() -> Result<(), JsValue> {
    let p = js_sys::Promise::new(&mut |resolve, _| {
        let cb = Closure::once(move || {
            let _ = resolve.call0(&JsValue::NULL);
        });
        let _ = web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(cb.as_ref().unchecked_ref(), 0);
        cb.forget();
    });
    JsFuture::from(p).await?;
    Ok(())
}
pub(super) async fn install(world: Shared) -> Result<(), JsValue> {
    let root = element("native-proof-lab", "details")?;
    root.set_class_name("native-proof-lab");
    let (lab_requested, lab_auto_open) = {
        let canvas_lab = doc()
            .get_element_by_id("native-world")
            .and_then(|c| c.get_attribute("data-lab"))
            .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
        let (query_lab, hash_open) = web_sys::window()
            .map(|w| {
                let loc = w.location();
                let q = loc.search().unwrap_or_default();
                let h = loc.hash().unwrap_or_default();
                let h_trim = h.trim_start_matches('#').to_ascii_lowercase();
                (
                    q.trim_start_matches('?')
                        .split('&')
                        .any(|p| p == "lab=1" || p == "lab=true"),
                    matches!(
                        h_trim.as_str(),
                        "native-proof-lab" | "lab" | "wesl" | "output" | "story" | "statistics"
                    ),
                )
            })
            .unwrap_or((false, false));
        (canvas_lab || query_lab || hash_open, hash_open)
    };
    if lab_requested {
        root.remove_attribute("hidden")?;
        if lab_auto_open {
            root.set_attribute("open", "")?;
        } else {
            root.remove_attribute("open")?;
        }
    } else {
        root.set_attribute("hidden", "")?;
    }
    add(&root, "summary", "", "Infosphere laboratory")?;
    add(&root, "h2", "", "Explore the evidence")?;
    add(&root,"p","","Inspect live Anvil H0–H5 hardware specialisation, all 256 WESL archetypes, OUT-01..06 output adaptation & Harding < 3.0 Hz flash guard, Synth Story Studio & CNSA 2.0 QECP-87 consent, Observer Standpoint .q42 statistical cubes, public queries, and native production — running directly in Rust/WASM, VibeScript, and Q42.")?;
    let status = add(
        &root,
        "p",
        "native-lab-status",
        "Opening the dataset catalogue...",
    )?;
    status.set_attribute("role", "status")?;
    status.set_attribute("aria-live", "polite")?;
    let state = Rc::new(RefCell::new(LabState {
        catalogue: Value::Null,
        descriptor: Value::Null,
        dataset: None,
        result: Value::Null,
        page: 0,
        job: 0,
        busy: false,
        world,
    }));
    let nav = add(&root, "nav", "native-lab-tabs", "")?;
    nav.set_attribute("aria-label", "Laboratory instruments")?;
    let requested_tab = web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .map(|h| h.trim_start_matches('#').to_ascii_lowercase())
        .unwrap_or_default();
    let initial_tab = match requested_tab.as_str() {
        "wesl" | "output" | "story" | "statistics" | "data" | "rights" | "space" | "checks"
        | "fields" | "species" | "production" => requested_tab.as_str(),
        _ => "wesl",
    };
    let all_tab_keys = [
        "wesl",
        "output",
        "story",
        "statistics",
        "data",
        "rights",
        "space",
        "checks",
        "fields",
        "species",
        "production",
    ];
    for (id, label) in [
        ("wesl", "WESL & Anvil H0–H5"),
        ("output", "OUT-01..06 & Harding"),
        ("story", "Story Studio & QECP"),
        ("statistics", "Statistical sphere"),
        ("data", "Data and queries"),
        ("rights", "Rights and consent"),
        ("space", "Earth and sky"),
        ("checks", "Tests and benchmarks"),
        ("fields", "Light and fields"),
        ("species", "Living biosphere"),
        ("production", "Make with Synth"),
    ] {
        let b = button(&nav, &format!("native-lab-tab-{id}"), label)?;
        b.set_attribute("aria-controls", &format!("native-lab-{id}"))?;
        b.set_attribute("aria-current", if id == initial_tab { "true" } else { "false" })?;
        let section = add(&root, "section", &format!("native-lab-{id}"), "")?;
        if id != initial_tab {
            section.set_attribute("hidden", "")?;
        }
        let selected = id.to_string();
        event(b.unchecked_ref(), "click", move |_| {
            for key in all_tab_keys {
                if let Some(tab) = doc().get_element_by_id(&format!("native-lab-tab-{key}")) {
                    let _ = tab.set_attribute(
                        "aria-current",
                        if key == selected { "true" } else { "false" },
                    );
                }
                if let Some(e) = doc().get_element_by_id(&format!("native-lab-{key}")) {
                    let _ = if key == selected {
                        e.remove_attribute("hidden")
                    } else {
                        e.set_attribute("hidden", "")
                    };
                }
            }
        })?;
    }
    let results = add(&root, "section", "native-lab-results", "")?;
    results.set_attribute("aria-label", "Instrument results")?;
    wesl_forge_hud::controls(&state)?;
    output_guard_hud::controls(&state)?;
    story_studio_hud::controls(&state)?;
    data::controls(&state)?;
    science::controls(&state)?;
    measures::controls(&state)?;
    fields::controls(&state)?;
    species::controls(&state)?;
    if let Err(e) = species::install(&state).await {
        error(e);
    }

    async fn hydrate_heavy_lab_datasets(state: Lab) -> Result<(), JsValue> {
        statistics_hud::controls(&state)?;
        let catalogue = yaml_ld_file("/data/publications/aaa/catalogue.q42.yaml", 1024 * 1024).await?;
        if catalogue["schema"] != "webizen.proof-data/v1" {
            return Err(err("Unsupported proof dataset catalogue"));
        }
        let rows = catalogue["datasets"]
            .as_array()
            .filter(|a| !a.is_empty() && a.len() <= 32)
            .ok_or(err("Dataset catalogue must contain 1..32 descriptors"))?;
        let selector = doc()
            .get_element_by_id("native-dataset")
            .ok_or(err("Missing dataset selector"))?;
        for d in rows {
            option(
                &selector,
                d["id"].as_str().ok_or(err("Dataset has no ID"))?,
                d["title"].as_str().ok_or(err("Dataset has no title"))?,
            )?;
        }
        let first = rows[0].clone();
        state.borrow_mut().catalogue = catalogue;
        data::load(&state, first).await?;
        references::install(&state).await?;
        if let Err(e) = production::install(&state).await {
            error(e);
        }
        Ok(())
    }

    if lab_requested {
        hydrate_heavy_lab_datasets(state).await?;
    } else {
        let hydrated = Rc::new(std::cell::Cell::new(false));
        let root_watch = root.clone();
        let state_lazy = state.clone();
        event(root.unchecked_ref(), "toggle", move |_| {
            if hydrated.get() || !root_watch.has_attribute("open") {
                return;
            }
            hydrated.set(true);
            let st = state_lazy.clone();
            wasm_bindgen_futures::spawn_local(async move {
                if let Err(e) = hydrate_heavy_lab_datasets(st).await {
                    error(e);
                }
            });
        })?;
    }
    Ok(())
}
