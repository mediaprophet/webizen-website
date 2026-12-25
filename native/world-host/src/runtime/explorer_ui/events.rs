//! DOM and window event wiring for the Explorer bar and drawer.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::instruments::civics_kit_hud::{self, TimeViewport};
use super::super::*;
use super::actions::dispatch_action;
use super::bar_render::{navigate_to_manifold, render_bar, sync_time_preset};
use super::drawer_render::render_drawer;
use super::state::{
    save_milestones, save_profile_and_sync, select_chart_route, UI_STATE,
};

pub(super) fn wire_dom_events(
    state: &Shared,
    bar: &Element,
    drawer: &Element,
) -> Result<(), JsValue> {
    let s_bar = state.clone();
    super::super::event(bar.unchecked_ref(), "click", move |e| {
        let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        let Ok(Some(btn)) = target.closest("button") else {
            return;
        };
        if let Ok(he) = btn.clone().dyn_into::<web_sys::HtmlElement>() {
            let _ = he.blur();
        }
        if let Some(epoch_slug) = btn.get_attribute("data-epoch") {
            if let Some(vp) = TimeViewport::from_slug(&epoch_slug) {
                UI_STATE.with(|u| u.borrow_mut().copied_uri_feedback = false);
                civics_kit_hud::set_epoch(vp);
                render_bar();
                render_drawer();
            }
            return;
        }
        if let Some(route_id) = btn.get_attribute("data-chart-route") {
            UI_STATE.with(|u| u.borrow_mut().drawer_open = false);
            render_bar();
            render_drawer();
            select_chart_route(&route_id);
            return;
        }
        if let Some(manifold_href) = btn.get_attribute("data-manifold-href") {
            UI_STATE.with(|u| u.borrow_mut().drawer_open = false);
            render_bar();
            render_drawer();
            navigate_to_manifold(&manifold_href);
            return;
        }
        if let Some(act) = btn.get_attribute("data-act") {
            dispatch_action(&s_bar, &act, btn.get_attribute("data-tab"));
        }
    })?;

    let s_drw = state.clone();
    super::super::event(drawer.unchecked_ref(), "click", move |e| {
        let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        if let Ok(Some(inp)) = target.closest("input[readonly]") {
            if let Ok(hi) = inp.dyn_into::<HtmlInputElement>() {
                hi.select();
            }
            return;
        }
        let Ok(Some(btn)) = target.closest("button") else {
            return;
        };
        if let Ok(he) = btn.clone().dyn_into::<web_sys::HtmlElement>() {
            let _ = he.blur();
        }
        if let Some(epoch_slug) = btn.get_attribute("data-epoch") {
            if let Some(vp) = TimeViewport::from_slug(&epoch_slug) {
                UI_STATE.with(|u| u.borrow_mut().copied_uri_feedback = false);
                civics_kit_hud::set_epoch(vp);
                render_bar();
                render_drawer();
            }
            return;
        }
        if let Some(posture_act) = btn.get_attribute("data-posture") {
            super::super::ui::emit_custom_event(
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
            super::super::ui::emit_custom_event(
                "webizen:time-of-day-set",
                &json!({ "preset": time_id }),
            );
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
                            m["station"]
                                .as_str()
                                .unwrap_or("Community Grounds")
                                .to_string(),
                        )
                    })
            });
            if let Some((x, z, label)) = coords {
                super::super::ui::emit_custom_event(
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
            super::super::ui::emit_custom_event(
                "webizen:character-action",
                &json!({ "action": "interact" }),
            );
            super::super::ui::emit_custom_event(
                "webizen:community-grounds-milestone",
                &json!({ "id": toggle_id, "completed": completed, "total": total }),
            );
            render_bar();
            render_drawer();
            return;
        }
        if let Some(route_id) = btn.get_attribute("data-chart-route") {
            UI_STATE.with(|u| u.borrow_mut().drawer_open = false);
            render_bar();
            render_drawer();
            select_chart_route(&route_id);
            return;
        }
        if let Some(manifold_href) = btn.get_attribute("data-manifold-href") {
            UI_STATE.with(|u| u.borrow_mut().drawer_open = false);
            render_bar();
            render_drawer();
            navigate_to_manifold(&manifold_href);
            return;
        }
        if let Some(act) = btn.get_attribute("data-act") {
            dispatch_action(&s_drw, &act, btn.get_attribute("data-tab"));
        }
    })?;

    let s_inp = state.clone();
    super::super::event(drawer.unchecked_ref(), "input", move |e| {
        let Some(el) = e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else {
            return;
        };
        let id = el.id();
        if id == "wex-name" {
            let val = el.value().trim().to_string();
            UI_STATE.with(|u| {
                u.borrow_mut().name = if val.is_empty() { "Tim".into() } else { val }
            });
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
    super::super::event(drawer.unchecked_ref(), "change", move |e| {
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

    if let Some(win) = web_sys::window() {
        super::super::event(win.unchecked_ref(), "message", move |e| {
            let Ok(data) = js_sys::Reflect::get(e.as_ref(), &"data".into()) else {
                return;
            };
            let parsed: Option<Value> = if let Some(raw_str) = data.as_string() {
                serde_json::from_str::<Value>(&raw_str).ok()
            } else if data.is_object() {
                js_sys::JSON::stringify(&data)
                    .ok()
                    .and_then(|s| s.as_string())
                    .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
            } else {
                None
            };
            let Some(msg) = parsed else {
                return;
            };
            if msg["type"].as_str() != Some("webizen:place-intent") {
                return;
            }
            if let Some(epoch_raw) = msg["epoch"].as_str() {
                if let Some(vp) = TimeViewport::from_slug(epoch_raw) {
                    UI_STATE.with(|u| u.borrow_mut().copied_uri_feedback = false);
                    civics_kit_hud::set_epoch(vp);
                    render_bar();
                    render_drawer();
                }
            }
            if let Some(focus_slug) = msg["focusSlug"]
                .as_str()
                .or_else(|| msg["focus_slug"].as_str())
            {
                let trimmed = focus_slug.trim();
                if !trimmed.is_empty() {
                    UI_STATE.with(|u| u.borrow_mut().active_zone = trimmed.to_string());
                    super::super::ui::emit_custom_event(
                        civics_kit_hud::EVENT_FOCUS_HMC_SLUG,
                        &json!({ "slug": trimmed }),
                    );
                    if trimmed == "noticeboard" || trimmed == "community-noticeboard" {
                        civics_kit_hud::open_noticeboard();
                    } else if let Some(card) = civics_kit_hud::CivicsArtefactCard::preset(trimmed) {
                        civics_kit_hud::open_inspector(card);
                    }
                    render_drawer();
                }
            }
        })?;

        super::super::event(win.unchecked_ref(), "webizen:drawer-change", move |e| {
            if let Ok(detail) = js_sys::Reflect::get(e.as_ref(), &"detail".into()) {
                if let Ok(active_val) = js_sys::Reflect::get(&detail, &"active".into()) {
                    if active_val.as_string().as_deref().is_some_and(|a| a != "none") {
                        let was_open = UI_STATE.with(|u| {
                            let mut s = u.borrow_mut();
                            let prev = s.drawer_open;
                            s.drawer_open = false;
                            prev
                        });
                        if was_open {
                            render_bar();
                            render_drawer();
                        }
                    }
                }
            }
        })?;

        super::super::event(win.unchecked_ref(), civics_kit_hud::EVENT_EPOCH_SELECT, move |e| {
            if let Ok(detail) = js_sys::Reflect::get(e.as_ref(), &"detail".into()) {
                if let Ok(epoch_val) = js_sys::Reflect::get(&detail, &"epoch".into()) {
                    if let Some(slug) = epoch_val.as_string() {
                        if let Some(vp) = TimeViewport::from_slug(&slug) {
                            civics_kit_hud::set_epoch_silent(vp);
                        }
                    }
                }
            }
            render_bar();
            render_drawer();
        })?;
    }

    Ok(())
}
