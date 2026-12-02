//! Native Rust/WASM Explorer Character Creator, Active Focus Switch (`Character` <-> `Car`),
//! Community Grounds Establishment Tracker, and Bush Time-of-Day Controller.
//!
//! All domain rules, defaults, options, milestones, and time-of-day ecology notes are authored
//! in VibeScript (`/world/explorer-character.vibe`) and evaluated natively via `PoetSnapshot`
//! (`crate::policy::evaluate`). Zero authored JavaScript.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

#![cfg(target_arch = "wasm32")]

use super::*;
use std::collections::BTreeSet;

const VIBE_URL: &str = "/world/explorer-character.vibe";
const PROFILE_STORAGE_KEY: &str = "webizen.character-profile.v1";
const CG_STORAGE_KEY: &str = "webizen.community-grounds-progress.v1";

#[derive(Clone, Debug)]
struct ExplorerUiState {
    vibe_source: String,
    sex: String,
    name: String,
    role: String,
    height_scale: f64,
    field_kit: String,
    roles: Vec<String>,
    kits: Vec<String>,
    milestones: Vec<Value>,
    time_presets: Vec<Value>,
    postures: Vec<Value>,
    completed_milestones: BTreeSet<String>,
    drawer_open: bool,
    active_tab: String,
    active_time: String,
    in_car: bool,
}

impl Default for ExplorerUiState {
    fn default() -> Self {
        Self {
            vibe_source: String::new(),
            sex: "male".into(),
            name: "Alex".into(),
            role: "Community Builder".into(),
            height_scale: 1.0,
            field_kit: "Field Notebook & Survey Kit".into(),
            roles: vec![
                "Community Builder".into(),
                "Field Ecologist".into(),
                "Commons Steward".into(),
                "Overland Traveller".into(),
            ],
            kits: vec![
                "Field Notebook & Survey Kit".into(),
                "Solar & Workshop Tool Roll".into(),
                "Binoculars & Acoustic Recorder".into(),
                "Seedbank & Garden Trowel".into(),
            ],
            milestones: Vec::new(),
            time_presets: Vec::new(),
            postures: Vec::new(),
            completed_milestones: BTreeSet::new(),
            drawer_open: false,
            active_tab: "character".into(),
            active_time: "golden-hour".into(),
            in_car: false,
        }
    }
}

thread_local! {
    static UI_STATE: RefCell<ExplorerUiState> = RefCell::new(ExplorerUiState::default());
}

fn storage_get(key: &str) -> Option<String> {
    web_sys::window()?
        .local_storage()
        .ok()??
        .get_item(key)
        .ok()?
}

fn storage_set(key: &str, val: &str) {
    if let Some(Ok(Some(st))) = web_sys::window().map(|w| w.local_storage()) {
        let _ = st.set_item(key, val);
    }
}

fn save_profile_and_sync(state: &Shared) {
    let (vibe, sex, name, role, height_scale, field_kit) = UI_STATE.with(|u| {
        let s = u.borrow();
        (
            s.vibe_source.clone(),
            s.sex.clone(),
            s.name.clone(),
            s.role.clone(),
            s.height_scale,
            s.field_kit.clone(),
        )
    });

    // Normalize via VibeScript `PoetSnapshot` when loaded
    let normalized = if !vibe.is_empty() {
        state.try_borrow_mut().ok().and_then(|mut w| {
            crate::policy::evaluate(
                &mut w.host,
                &vibe,
                "normalize_profile",
                &[
                    json!(sex),
                    json!(name),
                    json!(role),
                    json!(height_scale),
                    json!(field_kit),
                ],
            )
            .ok()
        })
    } else {
        None
    };

    let (clean_sex, clean_name, clean_role, clean_scale, clean_kit) = if let Some(ref v) = normalized {
        (
            v["sex"].as_str().unwrap_or(&sex).to_string(),
            v["name"].as_str().unwrap_or(&name).to_string(),
            v["role"].as_str().unwrap_or(&role).to_string(),
            v["height_scale"].as_f64().unwrap_or(height_scale),
            v["field_kit"].as_str().unwrap_or(&field_kit).to_string(),
        )
    } else {
        (sex, name, role, height_scale.clamp(0.92, 1.08), field_kit)
    };

    UI_STATE.with(|u| {
        let mut s = u.borrow_mut();
        s.sex = clean_sex.clone();
        s.name = clean_name.clone();
        s.role = clean_role.clone();
        s.height_scale = clean_scale;
        s.field_kit = clean_kit.clone();
    });

    let stored = json!({
        "sex": clean_sex,
        "name": clean_name,
        "role": clean_role,
        "height_scale": clean_scale,
        "field_kit": clean_kit,
    });
    storage_set(PROFILE_STORAGE_KEY, &stored.to_string());

    super::ui::emit_custom_event(
        "webizen:character-config",
        &json!({
            "sex": clean_sex,
            "name": clean_name,
            "role": clean_role,
            "height_scale": clean_scale,
            "field_kit": clean_kit,
        }),
    );
}

fn save_milestones() {
    let completed: Vec<String> = UI_STATE.with(|u| {
        u.borrow().completed_milestones.iter().cloned().collect()
    });
    storage_set(CG_STORAGE_KEY, &json!({ "completed": completed }).to_string());
}

fn esc_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub(super) fn sync_focus_state(in_car: bool) {
    let changed = UI_STATE.with(|u| {
        let mut s = u.borrow_mut();
        if s.in_car != in_car {
            s.in_car = in_car;
            true
        } else {
            false
        }
    });
    if changed {
        render_bar();
        render_drawer();
    }
}

pub(super) fn sync_time_preset(preset_id: &str) {
    let changed = UI_STATE.with(|u| {
        let mut s = u.borrow_mut();
        if s.active_time != preset_id {
            s.active_time = preset_id.to_string();
            true
        } else {
            false
        }
    });
    if changed {
        render_bar();
        render_drawer();
    }
}

fn render_bar() {
    let Some(bar) = doc().get_element_by_id("webizen-explorer-bar") else {
        return;
    };
    let html = UI_STATE.with(|u| {
        let s = u.borrow();
        let sex_lbl = if s.sex == "female" { "Female" } else { "Male" };
        let done_count = s.completed_milestones.len();
        let total_cg = s.milestones.len().max(6);
        let time_lbl = s
            .time_presets
            .iter()
            .find(|t| t["id"].as_str() == Some(s.active_time.as_str()))
            .and_then(|t| t["label"].as_str())
            .unwrap_or("Golden Hr");
        format!(
            concat!(
                r#"<span class="wex-focus-switch" role="group" aria-label="Active interactive focus">"#,
                r#"<button type="button" data-act="focus-character" aria-pressed="{}">Character</button>"#,
                r#"<button type="button" data-act="focus-car" aria-pressed="{}">Car (F)</button>"#,
                r#"</span>"#,
                r#"<button type="button" data-act="toggle-drawer" data-tab="character">{} ({})</button>"#,
                r#"<button type="button" data-act="toggle-drawer" data-tab="grounds">Community Grounds ({}/{})</button>"#,
                r#"<button type="button" data-act="toggle-drawer" data-tab="time">Bush Time: {}</button>"#
            ),
            if !s.in_car { "true" } else { "false" },
            if s.in_car { "true" } else { "false" },
            esc_html(&s.name),
            sex_lbl,
            done_count,
            total_cg,
            esc_html(time_lbl),
        )
    });
    bar.set_inner_html(&html);
}

fn render_drawer() {
    let Some(drawer) = doc().get_element_by_id("webizen-explorer-drawer") else {
        return;
    };
    let is_open = UI_STATE.with(|u| u.borrow().drawer_open);
    if !is_open {
        let _ = drawer.set_attribute("hidden", "");
        return;
    }
    let _ = drawer.remove_attribute("hidden");

    let html = UI_STATE.with(|u| {
        let s = u.borrow();
        let body = match s.active_tab.as_str() {
            "character" => {
                let role_opts: String = s
                    .roles
                    .iter()
                    .map(|r| {
                        let sel = if *r == s.role { " selected" } else { "" };
                        format!(r#"<option value="{0}"{1}>{0}</option>"#, esc_html(r), sel)
                    })
                    .collect();
                let kit_opts: String = s
                    .kits
                    .iter()
                    .map(|k| {
                        let sel = if *k == s.field_kit { " selected" } else { "" };
                        format!(r#"<option value="{0}"{1}>{0}</option>"#, esc_html(k), sel)
                    })
                    .collect();
                let pct = (s.height_scale * 100.0).round() as i32;
                let mut posture_btns = String::new();
                if s.postures.is_empty() {
                    for (act, lbl) in [
                        ("stand", "Stand Ready"),
                        ("crouch", "Crouch (C)"),
                        ("sit", "Sit Down (X)"),
                        ("jump", "Jump (Space)"),
                        ("interact", "Inspect / Work (E)"),
                        ("wave", "Wave / Greet (Q)"),
                    ] {
                        posture_btns.push_str(&format!(
                            r#"<button type="button" data-posture="{}">{}</button>"#,
                            act, lbl
                        ));
                    }
                } else {
                    for p in &s.postures {
                        let act = p["action"].as_str().unwrap_or("stand");
                        let lbl = p["label"].as_str().unwrap_or(act);
                        posture_btns.push_str(&format!(
                            r#"<button type="button" data-posture="{}">{}</button>"#,
                            esc_html(act),
                            esc_html(lbl)
                        ));
                    }
                }
                format!(
                    concat!(
                        r#"<div class="wex-field"><label>Character Body / Frame (SKL1 Articulated Rig)</label>"#,
                        r#"<div class="wex-seg">"#,
                        r#"<button type="button" data-sex="male" aria-pressed="{}">Male Explorer</button>"#,
                        r#"<button type="button" data-sex="female" aria-pressed="{}">Female Explorer</button>"#,
                        r#"</div></div>"#,
                        r#"<div class="wex-field"><label for="wex-name">Character Name</label>"#,
                        r#"<input id="wex-name" type="text" maxlength="32" value="{}"></div>"#,
                        r#"<div class="wex-field"><label for="wex-role">Community Role</label>"#,
                        r#"<select id="wex-role">{}</select></div>"#,
                        r#"<div class="wex-field"><label for="wex-kit">Field Kit</label>"#,
                        r#"<select id="wex-kit">{}</select></div>"#,
                        r#"<div class="wex-field"><label for="wex-height">Build / Stature Scale: {}%</label>"#,
                        r#"<input id="wex-height" type="range" min="0.92" max="1.08" step="0.02" value="{:.2}" style="width:100%"></div>"#,
                        r#"<div class="wex-field"><label>Movement &amp; Postures</label><div class="wex-actions" style="margin-top:0;">{}</div></div>"#,
                        r#"<div class="wex-actions">"#,
                        r#"<button type="button" data-act="focus-character">Focus Character (On Foot)</button>"#,
                        r#"<button type="button" data-act="focus-car">Focus Car (Drive)</button>"#,
                        r#"<button type="button" data-act="toggle-view">1st / 3rd Person (V)</button>"#,
                        r#"<button type="button" data-act="goto-grounds">Go to Community Grounds</button>"#,
                        r#"</div>"#,
                        r#"<p class="wex-note">Powered by <code>explorer-character.vibe</code> in Rust/WASM. Controls: <strong>WASD / Arrows</strong> walk, <strong>Shift</strong> run, <strong>C</strong> crouch, <strong>X</strong> sit, <strong>Space</strong> jump, <strong>E</strong> interact, <strong>Q</strong> wave, <strong>V</strong> camera, <strong>F</strong> Car.</p>"#
                    ),
                    if s.sex == "male" { "true" } else { "false" },
                    if s.sex == "female" { "true" } else { "false" },
                    esc_html(&s.name),
                    role_opts,
                    kit_opts,
                    pct,
                    s.height_scale,
                    posture_btns,
                )
            }
            "grounds" => {
                let mut cards = String::new();
                for m in &s.milestones {
                    let id = m["id"].as_str().unwrap_or("");
                    let title = m["title"].as_str().unwrap_or("");
                    let detail = m["detail"].as_str().unwrap_or("");
                    let done = s.completed_milestones.contains(id);
                    cards.push_str(&format!(
                        concat!(
                            r#"<div class="wex-cg-card {}"><h4>{}{}</h4><p>{}</p>"#,
                            r#"<div class="wex-cg-row">"#,
                            r#"<button type="button" data-cg-visit="{}">Visit Station</button>"#,
                            r#"<button type="button" data-cg-toggle="{}">{}</button>"#,
                            r#"</div></div>"#
                        ),
                        if done { "done" } else { "" },
                        if done { "✓ " } else { "" },
                        esc_html(title),
                        esc_html(detail),
                        esc_html(id),
                        esc_html(id),
                        if done { "Established ✓" } else { "Establish Here (Work)" },
                    ));
                }
                format!(
                    concat!(
                        r#"<div class="wex-actions" style="margin-top:0;margin-bottom:10px;">"#,
                        r#"<button type="button" data-act="goto-grounds">Go to Community Grounds</button>"#,
                        r#"<button type="button" data-act="goto-field-studio">Return to Field Studio</button>"#,
                        r#"</div>"#,
                        r#"<p class="wex-note" style="margin-top:0;margin-bottom:10px;"><strong>Establishing the Community Grounds</strong> ({}/{} established) — walk or drive to each station and press <strong>E</strong> or mark it established below.</p>{}"#
                    ),
                    s.completed_milestones.len(),
                    s.milestones.len().max(6),
                    cards,
                )
            }
            _ => {
                let mut btns = String::new();
                let mut active_note = String::new();
                for t in &s.time_presets {
                    let id = t["id"].as_str().unwrap_or("");
                    let label = t["label"].as_str().unwrap_or("");
                    let hour = t["hour"].as_str().unwrap_or("");
                    let wildlife = t["wildlife"].as_str().unwrap_or("");
                    let pressed = id == s.active_time;
                    if pressed {
                        active_note = format!(
                            r#"<strong>{} ({}):</strong> {}"#,
                            esc_html(label),
                            esc_html(hour),
                            esc_html(wildlife)
                        );
                    }
                    btns.push_str(&format!(
                        r#"<button type="button" data-time="{}" aria-pressed="{}">{}<br><small style="opacity:.75;font-weight:400">{}</small></button>"#,
                        esc_html(id),
                        if pressed { "true" } else { "false" },
                        esc_html(label),
                        esc_html(hour),
                    ));
                }
                format!(
                    concat!(
                        r#"<div class="wex-time-grid">{}</div>"#,
                        r#"<p class="wex-note">{}</p>"#,
                        r#"<p class="wex-note">In the Australian bush, birds appear intermittently through the day while kangaroos, wallabies, wombats &amp; platypus emerge mainly at <strong>Dawn</strong>, <strong>Golden Hour</strong>, and <strong>Dusk</strong> — resting calmly between brief natural movements.</p>"#
                    ),
                    btns,
                    active_note,
                )
            }
        };

        format!(
            concat!(
                r#"<div class="wex-head"><h2>Webizen Explorer &amp; Community Grounds</h2>"#,
                r#"<button type="button" class="wex-close" data-act="close">Close</button></div>"#,
                r#"<div class="wex-tabs" role="tablist">"#,
                r#"<button type="button" role="tab" data-tab="character" aria-selected="{}">Character</button>"#,
                r#"<button type="button" role="tab" data-tab="grounds" aria-selected="{}">Community Grounds</button>"#,
                r#"<button type="button" role="tab" data-tab="time" aria-selected="{}">Bush Time</button>"#,
                r#"</div>{}"#
            ),
            if s.active_tab == "character" { "true" } else { "false" },
            if s.active_tab == "grounds" { "true" } else { "false" },
            if s.active_tab == "time" { "true" } else { "false" },
            body,
        )
    });
    drawer.set_inner_html(&html);
}

fn dispatch_action(state: &Shared, act: &str, tab: Option<String>) {
    match act {
        "toggle-drawer" => {
            let next_tab = tab.unwrap_or_else(|| "character".into());
            UI_STATE.with(|u| {
                let mut s = u.borrow_mut();
                if s.drawer_open && s.active_tab == next_tab {
                    s.drawer_open = false;
                } else {
                    s.active_tab = next_tab;
                    s.drawer_open = true;
                }
            });
            render_drawer();
        }
        "close" => {
            UI_STATE.with(|u| u.borrow_mut().drawer_open = false);
            render_drawer();
        }
        "focus-character" => {
            super::ui::emit_custom_event("webizen:drive-toggle", &json!({ "active": false }));
            sync_focus_state(false);
        }
        "focus-car" => {
            super::ui::emit_custom_event("webizen:drive-toggle", &json!({ "active": true }));
            sync_focus_state(true);
        }
        "toggle-view" => {
            super::ui::emit_custom_event(
                "webizen:character-action",
                &json!({ "action": "toggle-perspective" }),
            );
        }
        "char-interact" => {
            super::ui::emit_custom_event(
                "webizen:character-action",
                &json!({ "action": "interact" }),
            );
        }
        "char-wave" => {
            super::ui::emit_custom_event(
                "webizen:character-action",
                &json!({ "action": "wave" }),
            );
        }
        "goto-grounds" => {
            super::ui::emit_custom_event(
                "webizen:tour-stop",
                &json!({ "stop": "community-grounds" }),
            );
        }
        "goto-field-studio" => {
            super::ui::emit_custom_event(
                "webizen:tour-stop",
                &json!({ "stop": "cotter-field-studio" }),
            );
        }
        _ => {}
    }
    let _ = state;
}

fn wire_dom_events(state: &Shared, bar: &Element, drawer: &Element) -> Result<(), JsValue> {
    let s_bar = state.clone();
    super::event(bar.unchecked_ref(), "click", move |e| {
        let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        let Ok(Some(btn)) = target.closest("button") else {
            return;
        };
        if let Ok(he) = btn.clone().dyn_into::<web_sys::HtmlElement>() {
            let _ = he.blur();
        }
        if let Some(act) = btn.get_attribute("data-act") {
            dispatch_action(&s_bar, &act, btn.get_attribute("data-tab"));
        }
    })?;

    let s_drw = state.clone();
    super::event(drawer.unchecked_ref(), "click", move |e| {
        let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        let Ok(Some(btn)) = target.closest("button") else {
            return;
        };
        if let Ok(he) = btn.clone().dyn_into::<web_sys::HtmlElement>() {
            let _ = he.blur();
        }
        if let Some(posture_act) = btn.get_attribute("data-posture") {
            super::ui::emit_custom_event(
                "webizen:character-action",
                &json!({ "action": posture_act }),
            );
            return;
        }
        if let Some(tab) = btn.get_attribute("data-tab") {
            UI_STATE.with(|u| u.borrow_mut().active_tab = tab);
            render_drawer();
            return;
        }
        if let Some(sex) = btn.get_attribute("data-sex") {
            UI_STATE.with(|u| {
                u.borrow_mut().sex = if sex == "female" { "female".into() } else { "male".into() };
            });
            save_profile_and_sync(&s_drw);
            render_bar();
            render_drawer();
            return;
        }
        if let Some(time_id) = btn.get_attribute("data-time") {
            sync_time_preset(&time_id);
            super::ui::emit_custom_event("webizen:time-of-day-set", &json!({ "preset": time_id }));
            return;
        }
        if let Some(visit_id) = btn.get_attribute("data-cg-visit") {
            let coords = UI_STATE.with(|u| {
                u.borrow()
                    .milestones
                    .iter()
                    .find(|m| m["id"].as_str() == Some(visit_id.as_str()))
                    .map(|m| {
                        (
                            m["x"].as_f64().unwrap_or(330.0),
                            m["z"].as_f64().unwrap_or(55.1),
                            m["station"].as_str().unwrap_or("Community Grounds").to_string(),
                        )
                    })
            });
            if let Some((x, z, label)) = coords {
                super::ui::emit_custom_event(
                    "webizen:tour-stop",
                    &json!({ "x": x, "z": z, "label": label }),
                );
            }
            return;
        }
        if let Some(toggle_id) = btn.get_attribute("data-cg-toggle") {
            let (completed, total) = UI_STATE.with(|u| {
                let mut s = u.borrow_mut();
                let now_done = if s.completed_milestones.contains(&toggle_id) {
                    s.completed_milestones.remove(&toggle_id);
                    false
                } else {
                    s.completed_milestones.insert(toggle_id.clone());
                    true
                };
                (now_done, s.completed_milestones.len())
            });
            save_milestones();
            super::ui::emit_custom_event("webizen:character-action", &json!({ "action": "interact" }));
            super::ui::emit_custom_event(
                "webizen:community-grounds-milestone",
                &json!({ "id": toggle_id, "completed": completed, "total": total }),
            );
            render_bar();
            render_drawer();
            return;
        }
        if let Some(act) = btn.get_attribute("data-act") {
            dispatch_action(&s_drw, &act, btn.get_attribute("data-tab"));
        }
    })?;

    let s_inp = state.clone();
    super::event(drawer.unchecked_ref(), "input", move |e| {
        let Some(el) = e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else {
            return;
        };
        let id = el.id();
        if id == "wex-name" {
            let val = el.value().trim().to_string();
            UI_STATE.with(|u| u.borrow_mut().name = if val.is_empty() { "Alex".into() } else { val });
            save_profile_and_sync(&s_inp);
            render_bar();
        } else if id == "wex-height" {
            if let Ok(v) = el.value().parse::<f64>() {
                UI_STATE.with(|u| u.borrow_mut().height_scale = v.clamp(0.92, 1.08));
                save_profile_and_sync(&s_inp);
                if let Some(lbl) = doc()
                    .query_selector(r#"label[for="wex-height"]"#)
                    .ok()
                    .flatten()
                {
                    lbl.set_text_content(Some(&format!(
                        "Build / Stature Scale: {}%",
                        (v.clamp(0.92, 1.08) * 100.0).round() as i32
                    )));
                }
            }
        }
    })?;

    let s_chg = state.clone();
    super::event(drawer.unchecked_ref(), "change", move |e| {
        let Some(el) = e.target().and_then(|t| t.dyn_into::<HtmlSelectElement>().ok()) else {
            return;
        };
        let id = el.id();
        if id == "wex-role" {
            UI_STATE.with(|u| u.borrow_mut().role = el.value());
            save_profile_and_sync(&s_chg);
        } else if id == "wex-kit" {
            UI_STATE.with(|u| u.borrow_mut().field_kit = el.value());
            save_profile_and_sync(&s_chg);
        }
    })?;

    Ok(())
}

/// Async-load `/world/explorer-character.vibe`, evaluate via `PoetSnapshot`,
/// hydrate saved local preferences, and mount the native Rust/WASM HUD bar & drawer.
pub(super) fn spawn_mount(state: Shared) {
    spawn_local(async move {
        let vibe_source = match super::bytes(VIBE_URL, 128 * 1024).await {
            Ok(raw) => String::from_utf8(raw).unwrap_or_default(),
            Err(_) => String::new(),
        };

        // Evaluate VibeScript definitions inside PoetSnapshot
        let (defaults, options, milestones, presets, postures) = if !vibe_source.is_empty() {
            if let Ok(mut w) = state.try_borrow_mut() {
                let d = crate::policy::evaluate(&mut w.host, &vibe_source, "character_defaults", &[]).ok();
                let o = crate::policy::evaluate(&mut w.host, &vibe_source, "character_options", &[]).ok();
                let m = crate::policy::evaluate(&mut w.host, &vibe_source, "community_grounds_milestones", &[]).ok();
                let t = crate::policy::evaluate(&mut w.host, &vibe_source, "bush_time_presets", &[]).ok();
                let p = crate::policy::evaluate(&mut w.host, &vibe_source, "explorer_postures", &[]).ok();
                (d, o, m, t, p)
            } else {
                (None, None, None, None, None)
            }
        } else {
            (None, None, None, None, None)
        };

        UI_STATE.with(|u| {
            let mut s = u.borrow_mut();
            s.vibe_source = vibe_source;
            if let Some(d) = defaults {
                if let Some(v) = d["sex"].as_str() { s.sex = v.into(); }
                if let Some(v) = d["name"].as_str() { s.name = v.into(); }
                if let Some(v) = d["role"].as_str() { s.role = v.into(); }
                if let Some(v) = d["height_scale"].as_f64() { s.height_scale = v; }
                if let Some(v) = d["field_kit"].as_str() { s.field_kit = v.into(); }
            }
            if let Some(o) = options {
                if let Some(arr) = o["roles"].as_array() {
                    let list: Vec<String> = arr.iter().filter_map(|v| v.as_str().map(String::from)).collect();
                    if !list.is_empty() { s.roles = list; }
                }
                if let Some(arr) = o["kits"].as_array() {
                    let list: Vec<String> = arr.iter().filter_map(|v| v.as_str().map(String::from)).collect();
                    if !list.is_empty() { s.kits = list; }
                }
            }
            if let Some(Value::Array(arr)) = milestones {
                s.milestones = arr;
            }
            if let Some(Value::Array(arr)) = presets {
                s.time_presets = arr;
            }
            if let Some(Value::Array(arr)) = postures {
                s.postures = arr;
            }
            // Hydrate saved local profile & milestones
            if let Some(raw) = storage_get(PROFILE_STORAGE_KEY) {
                if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                    if let Some(x) = v["sex"].as_str() { s.sex = x.into(); }
                    if let Some(x) = v["name"].as_str() { s.name = x.into(); }
                    if let Some(x) = v["role"].as_str() { s.role = x.into(); }
                    if let Some(x) = v["height_scale"].as_f64().or_else(|| v["heightScale"].as_f64()) {
                        s.height_scale = x.clamp(0.92, 1.08);
                    }
                    if let Some(x) = v["field_kit"].as_str().or_else(|| v["fieldKit"].as_str()) {
                        s.field_kit = x.into();
                    }
                }
            }
            if let Some(raw) = storage_get(CG_STORAGE_KEY) {
                if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                    if let Some(arr) = v["completed"].as_array() {
                        for item in arr {
                            if let Some(id) = item.as_str() {
                                s.completed_milestones.insert(id.to_string());
                            }
                        }
                    }
                }
            }
            s.in_car = super::play::is_vehicle_active();
        });

        // Create native DOM bar & drawer (zero JS)
        let Ok(bar) = super::element("webizen-explorer-bar", "div") else { return; };
        let _ = bar.set_attribute("role", "region");
        let _ = bar.set_attribute("aria-label", "Explorer character, focus switch, Community Grounds, and bush time");
        let Ok(drawer) = super::element("webizen-explorer-drawer", "aside") else { return; };
        let _ = drawer.set_attribute("hidden", "");

        let _ = wire_dom_events(&state, &bar, &drawer);
        save_profile_and_sync(&state);
        render_bar();

        // Deep-link support: `/?stop=community-grounds`
        if let Some(win) = web_sys::window() {
            if let Ok(search) = win.location().search() {
                if search.contains("stop=community-grounds") {
                    super::ui::emit_custom_event(
                        "webizen:tour-stop",
                        &json!({ "stop": "community-grounds" }),
                    );
                }
            }
        }
    });
}
