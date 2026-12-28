// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! WASM DOM event wiring and live synchronization for `#webizen-civics-inspector`.

use super::epochs::InspectorTab;
use super::renderer::render_inspector_html;
use super::state::{
    close_inspector, current_card, current_epoch, current_inspector_tab, cycle_active_card_clip,
    format_hmc_stream_summary, hmc_range_summary_from_federation,
    hmc_range_summary_from_world_receipt, is_inspector_open, last_copied_place_pair,
    set_inspector_tab, trigger_copy_place_uri_and_embed, LAST_DECISION_SUMMARY,
};
use super::{DEFAULT_UNSTREAMED_HMC_SUMMARY, EVENT_DECISION_PROPOSE, INSPECTOR_ROOT_ID};
use std::cell::Cell;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement};

thread_local! {
    static DECISION_LISTENER_WIRED: Cell<bool> = const { Cell::new(false) };
}

pub fn emit_custom_event_json(name: &str, detail_json: &str) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(doc) = window.document() else {
        return;
    };
    let Ok(detail_js) = js_sys::JSON::parse(detail_json) else {
        return;
    };
    let Ok(ctor_val) = js_sys::Reflect::get(&window, &"CustomEvent".into()) else {
        return;
    };
    let Ok(ctor) = ctor_val.dyn_into::<js_sys::Function>() else {
        return;
    };
    let init = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&init, &"detail".into(), &detail_js);
    let _ = js_sys::Reflect::set(&init, &"bubbles".into(), &JsValue::TRUE);
    let _ = js_sys::Reflect::set(&init, &"composed".into(), &JsValue::TRUE);
    let args = js_sys::Array::of2(&JsValue::from_str(name), &init);
    if let Ok(ev_val) = js_sys::Reflect::construct(&ctor, &args) {
        if let Ok(ev) = ev_val.dyn_into::<web_sys::Event>() {
            let _ = doc.dispatch_event(&ev);
        }
    }
}

pub(super) fn try_clipboard_write(text: &str) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(nav) = js_sys::Reflect::get(&window, &"navigator".into()) else {
        return;
    };
    let Ok(clip) = js_sys::Reflect::get(&nav, &"clipboard".into()) else {
        return;
    };
    if clip.is_undefined() || clip.is_null() {
        return;
    }
    let Ok(write_fn_val) = js_sys::Reflect::get(&clip, &"writeText".into()) else {
        return;
    };
    if let Ok(write_fn) = write_fn_val.dyn_into::<js_sys::Function>() {
        let _ = write_fn.call1(&clip, &JsValue::from_str(text));
    }
}

fn resolve_live_hmc_range_summary(slug: &str) -> String {
    if let Some(live_fed) = hmc_range_summary_from_federation(slug) {
        return live_fed;
    }
    if let Some(window) = web_sys::window() {
        if let Ok(world_js) = js_sys::Reflect::get(&window, &"__webizenNativeWorld".into()) {
            if !world_js.is_undefined() && !world_js.is_null() {
                if let Ok(json_str) = js_sys::JSON::stringify(&world_js) {
                    if let Some(s) = json_str.as_string() {
                        if let Ok(receipt) = serde_json::from_str::<serde_json::Value>(&s) {
                            let from_receipt = hmc_range_summary_from_world_receipt(&receipt, slug);
                            if from_receipt != DEFAULT_UNSTREAMED_HMC_SUMMARY {
                                return from_receipt;
                            }
                        }
                    }
                }
            }
        }
    }
    let kit_url = format!("/poiesis/{slug}/dist/{slug}.hmc");
    if let Some(pkg) = crate::runtime::hmc_zone_loader::cached_hmc_package(&kit_url) {
        if pkg.transferred_bytes > 0 {
            return format_hmc_stream_summary(pkg.transferred_bytes as u64, pkg.total_bundle_bytes);
        }
    }
    if let Some(zone_pkg) = crate::runtime::hmc_zone_loader::cached_hmc_package(
        "/poiesis/community-grounds-kit/dist/zones/community-grounds.hmc",
    ) {
        if zone_pkg.transferred_bytes > 0 {
            return format_hmc_stream_summary(
                zone_pkg.transferred_bytes as u64,
                zone_pkg.total_bundle_bytes,
            );
        }
    }
    DEFAULT_UNSTREAMED_HMC_SUMMARY.into()
}

fn ensure_decision_receipt_listener() {
    let already = DECISION_LISTENER_WIRED.with(|w| {
        if w.get() {
            true
        } else {
            w.set(true);
            false
        }
    });
    if already {
        return;
    }
    let Some(win) = web_sys::window() else {
        return;
    };
    let cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
        let Ok(detail) = js_sys::Reflect::get(&e, &"detail".into()) else {
            return;
        };
        if detail.is_undefined() || detail.is_null() {
            return;
        }
        if let Ok(raw) = js_sys::JSON::stringify(&detail) {
            if let Some(s) = raw.as_string() {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&s) {
                    let verdict = v["verdict"].as_str().unwrap_or("Evaluated");
                    let why = v["why"].as_str().unwrap_or("Cooperative decision evaluated.");
                    let gates = v["logic_gates"]
                        .as_array()
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|x| x.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        })
                        .unwrap_or_default();
                    let summary = if gates.is_empty() {
                        format!("{verdict} — {why}")
                    } else {
                        format!("{verdict} [{gates}] — {why}")
                    };
                    LAST_DECISION_SUMMARY.with(|cell| {
                        *cell.borrow_mut() = Some(summary);
                    });
                    sync_inspector_dom();
                }
            }
        }
    });
    let _ = win.add_event_listener_with_callback("webizen:decision-receipt", cb.as_ref().unchecked_ref());
    cb.forget();
}

pub fn sync_inspector_dom() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(doc) = window.document() else {
        return;
    };
    ensure_decision_receipt_listener();

    let open = is_inspector_open();
    let card_opt = current_card();

    if !open || card_opt.is_none() {
        if let Some(el) = doc.get_element_by_id(INSPECTOR_ROOT_ID) {
            let _ = el.set_attribute("hidden", "");
        }
        return;
    }

    let mut card = card_opt.expect("checked is_some");
    card.hmc_range_summary = resolve_live_hmc_range_summary(&card.slug);

    let root: Element = if let Some(existing) = doc.get_element_by_id(INSPECTOR_ROOT_ID) {
        existing
    } else {
        let Ok(el) = doc.create_element("aside") else {
            return;
        };
        el.set_id(INSPECTOR_ROOT_ID);
        let _ = el.set_attribute("aria-label", "Community Grounds Civics Kit Inspector");
        let Some(body) = doc.body() else {
            return;
        };
        if body.append_child(&el).is_err() {
            return;
        }
        wire_inspector_events(&el);
        el
    };

    let _ = root.remove_attribute("hidden");
    let _ = root.set_attribute(
        "style",
        "position: fixed; left: max(12px, 4%); bottom: 72px; z-index: 11; max-width: min(24rem, calc(100vw - 24px)); max-height: max(220px, calc(100dvh - 180px)); overflow-y: auto; background: rgba(13, 20, 17, 0.94); color: #f3f7f2; border: 1px solid rgba(164, 219, 173, 0.36); border-radius: 12px; padding: 12px 13px; box-shadow: 0 14px 36px rgba(0,0,0,0.48); backdrop-filter: blur(10px); font-family: system-ui, -apple-system, Segoe UI, Roboto, sans-serif;",
    );

    let epoch = current_epoch();
    let tab = current_inspector_tab();
    let copied = last_copied_place_pair();
    root.set_inner_html(&render_inspector_html(&card, epoch, tab, copied.as_ref()));
}

fn wire_inspector_events(root: &Element) {
    let cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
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
        if let Some(tab) = btn.get_attribute("data-civics-tab") {
            let next = if tab == "noticeboard" {
                InspectorTab::Noticeboard
            } else {
                InspectorTab::Artefact
            };
            set_inspector_tab(next);
            return;
        }
        if let Some(act) = btn.get_attribute("data-civics-act") {
            match act.as_str() {
                "close" => close_inspector(),
                "cycle-clip" => {
                    let _ = cycle_active_card_clip();
                }
                "evaluate-proposal" => {
                    LAST_DECISION_SUMMARY.with(|cell| {
                        *cell.borrow_mut() = Some(
                            "Evaluating cooperative microgrid proposal via SHACL, Deontic & N3 gates…"
                                .into(),
                        );
                    });
                    sync_inspector_dom();
                    let role_payload = serde_json::json!({
                        "pack_id": "civics-welfare",
                        "role_id": "community-steward",
                    });
                    emit_custom_event_json("webizen:role-select", &role_payload.to_string());
                    let slug = current_card().map(|c| c.slug).unwrap_or_default();
                    let proposal = serde_json::json!({
                        "pack_id": "civics-welfare",
                        "scenario_id": "steward-microgrid-repair",
                        "node_id": "audit-prior-record",
                        "choice_id": "consult-and-record-history",
                        "facility_slug": slug,
                    });
                    emit_custom_event_json(EVENT_DECISION_PROPOSE, &proposal.to_string());
                }
                "copy-place-uri" => {
                    let origin = web_sys::window()
                        .and_then(|w| w.location().origin().ok())
                        .unwrap_or_else(|| "https://webizen.au".into());
                    let slug = current_card().map(|c| c.slug);
                    let zone = slug.as_deref().unwrap_or("community-grounds");
                    let _ = trigger_copy_place_uri_and_embed(
                        &origin,
                        "cotter-corridor",
                        zone,
                        current_epoch(),
                        slug.as_deref(),
                    );
                    sync_inspector_dom();
                }
                _ => {}
            }
        }
    });
    let _ = root.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
    cb.forget();
}
