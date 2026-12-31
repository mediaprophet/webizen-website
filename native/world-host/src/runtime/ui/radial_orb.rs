// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Poet contextual radial activity orb menu (`#native-radial-orb`) and epistemic badges.

use super::super::*;
use super::events_sky::emit_custom_event;
use super::state::{clean_label, is_element_open, read_js_f64, read_js_string};
use std::cell::Cell;

const RADIAL_ORB_ID: &str = "native-radial-orb";

thread_local! {
    static ORB_DISMISSED_AT_MS: Cell<f64> = const { Cell::new(-1.0e9) };
}

pub(crate) fn is_radial_orb_open() -> bool {
    is_element_open(&doc(), RADIAL_ORB_ID)
}

pub(crate) fn mark_orb_dismissed() {
    ORB_DISMISSED_AT_MS.with(|c| c.set(now()));
}

pub(crate) fn was_orb_just_dismissed() -> bool {
    let dt = now() - ORB_DISMISSED_AT_MS.with(Cell::get);
    dt >= 0.0 && dt < 450.0
}

fn target_is_inside_orb(target: Option<web_sys::EventTarget>) -> bool {
    let Some(el) = target.and_then(|t| t.dyn_into::<Element>().ok()) else {
        return false;
    };
    let mut cur = Some(el);
    while let Some(node) = cur {
        if node.id() == RADIAL_ORB_ID {
            return true;
        }
        cur = node.parent_element();
    }
    false
}

pub(crate) fn close_radial_orb() {
    let Some(orb) = doc().get_element_by_id(RADIAL_ORB_ID) else {
        return;
    };
    let _ = orb.set_attribute("data-open", "false");
    let _ = orb.set_attribute("hidden", "");
    let _ = orb.set_attribute("style", "display:none;pointer-events:none;");
    orb.set_text_content(None);
}

fn radial_orb_pills_for_kind(kind: &str) -> &'static [(&'static str, &'static str)] {
    match kind.trim().to_ascii_lowercase().as_str() {
        "vehicle" => &[
            ("Drive (F)", "drive"),
            ("Hitch / Unhitch", "hitch"),
            ("Lights (L)", "lights"),
            ("Inspect", "inspect"),
        ],
        "camper" => &[
            ("Pack / Deploy Camp", "pack-camp"),
            ("Hitch to Car", "hitch"),
            ("Inspect", "inspect"),
            ("Community Grounds", "community-grounds"),
        ],
        "camp-gear" => &[
            ("Pack / Deploy Gear", "pack-camp"),
            ("Inspect", "inspect"),
        ],
        "explorer" => &[
            ("My Anatomy Dyad", "anatomy"),
            ("Inspect", "inspect"),
        ],
        "fauna" => &[
            ("Inspect Species", "inspect"),
            ("Anatomy Layer", "anatomy"),
        ],
        "flora" => &[
            ("Inspect Species", "inspect"),
            ("Rhizosphere X-Ray", "rhizosphere"),
            ("Anatomy Layer", "anatomy"),
        ],
        "structure" => &[
            ("Inspect Structure", "inspect"),
            ("Community Grounds", "community-grounds"),
        ],
        _ => &[("Inspect", "inspect")],
    }
}

fn normalize_radial_epistemic(raw: &str) -> (&'static str, String) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return ("empirical", "EMPIRICAL".to_string());
    }
    let norm = trimmed.to_ascii_lowercase().replace(['_', '-'], " ");
    match norm.as_str() {
        "empirical" | "calibratedmeasurement" | "calibrated measurement" | "measured gis"
        | "measured" => ("empirical", "EMPIRICAL".to_string()),
        "model estimate" | "biophysical prospect" => ("model-estimate", "MODEL ESTIMATE".to_string()),
        "hypothesis" => ("hypothesis", "HYPOTHESIS".to_string()),
        "counterfactual" => ("counterfactual", "COUNTERFACTUAL".to_string()),
        "fictional" | "canonlore" | "canon lore" => ("fictional", "FICTIONAL".to_string()),
        _ => ("empirical", trimmed.replace('_', " ").to_ascii_uppercase()),
    }
}

pub(super) fn install_radial_orb_menu(
    doc: &web_sys::Document,
    win: &web_sys::Window,
) -> Result<(), JsValue> {
    if doc.get_element_by_id(RADIAL_ORB_ID).is_some() {
        return Ok(());
    }
    let orb = doc.create_element("div")?;
    orb.set_id(RADIAL_ORB_ID);
    orb.set_attribute("role", "menu")?;
    orb.set_attribute("aria-label", "Poet contextual activity orb")?;
    orb.set_attribute("data-open", "false")?;
    orb.set_attribute("hidden", "")?;
    if let Some(body) = doc.body() {
        body.append_child(&orb)?;
    }

    event(orb.unchecked_ref(), "click", move |e| {
        let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        if target.id() == RADIAL_ORB_ID {
            e.stop_propagation();
            mark_orb_dismissed();
            close_radial_orb();
            return;
        }
        let mut cur = Some(target);
        while let Some(el) = cur {
            if el.get_attribute("data-orb-close").as_deref() == Some("1") {
                e.stop_propagation();
                close_radial_orb();
                return;
            }
            if let Some(action) = el.get_attribute("data-orb-action") {
                e.stop_propagation();
                let asset_id = el.get_attribute("data-orb-asset-id").unwrap_or_default();
                let label = el.get_attribute("data-orb-label").unwrap_or_default();
                emit_custom_event(
                    "webizen:orb-action",
                    &json!({
                        "action": action,
                        "asset_id": asset_id,
                        "label": label,
                    }),
                );
                close_radial_orb();
                return;
            }
            if el.id() == RADIAL_ORB_ID {
                break;
            }
            cur = el.parent_element();
        }
    })?;

    let doc_open = doc.clone();
    let win_open = win.clone();
    event(win.unchecked_ref(), "webizen:radial-orb-open", move |e| {
        let Ok(detail) = js_sys::Reflect::get(e.as_ref(), &"detail".into()) else {
            return;
        };
        let Some(orb) = doc_open.get_element_by_id(RADIAL_ORB_ID) else {
            return;
        };
        let vw = win_open
            .inner_width()
            .ok()
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(1280.0);
        let vh = win_open
            .inner_height()
            .ok()
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(720.0);
        let raw_x = read_js_f64(&detail, "x").unwrap_or(vw * 0.5);
        let raw_y = read_js_f64(&detail, "y").unwrap_or(vh * 0.5);
        let cx = if vw <= 312.0 {
            vw * 0.5
        } else {
            raw_x.clamp(156.0, vw - 156.0)
        };
        let cy = if vh <= 312.0 {
            vh * 0.5
        } else {
            raw_y.clamp(156.0, vh - 156.0)
        };
        let asset_id = read_js_string(&detail, "asset_id").unwrap_or_default();
        let label_raw = read_js_string(&detail, "label").unwrap_or_else(|| "Object".to_string());
        let label = clean_label(&label_raw).to_string();
        let kind = read_js_string(&detail, "kind").unwrap_or_default();
        let epistemic_raw = read_js_string(&detail, "epistemic").unwrap_or_default();
        let (epistemic_slug, epistemic_label) = normalize_radial_epistemic(&epistemic_raw);
        let ocs_coords = read_js_string(&detail, "ocs_coords").unwrap_or_default();

        orb.set_text_content(None);
        let _ = orb.set_attribute("data-asset-id", &asset_id);
        let _ = orb.set_attribute("data-kind", &kind);
        let _ = orb.set_attribute("data-epistemic", epistemic_slug);
        let _ = orb.set_attribute("style", &format!("left:{cx:.1}px;top:{cy:.1}px;display:block;pointer-events:auto;"));

        if let Ok(ring) = doc_open.create_element("div") {
            ring.set_class_name("radial-orb-ring");
            let _ = ring.set_attribute("aria-hidden", "true");
            let _ = orb.append_child(&ring);
        }

        if let Ok(ep_wrap) = doc_open.create_element("div") {
            ep_wrap.set_class_name("radial-orb-epistemic-wrap");
            let _ = ep_wrap.set_attribute(
                "aria-label",
                &format!("Epistemic 10D class: {epistemic_label}"),
            );
            if let Ok(ep_badge) = doc_open.create_element("span") {
                ep_badge.set_class_name("radial-orb-epistemic");
                let _ = ep_badge.set_attribute("data-epistemic", epistemic_slug);
                ep_badge.set_text_content(Some(&format!("10D · {epistemic_label}")));
                let _ = ep_wrap.append_child(&ep_badge);
            }
            if !ocs_coords.trim().is_empty() {
                if let Ok(ocs_el) = doc_open.create_element("span") {
                    ocs_el.set_class_name("radial-orb-ocs");
                    ocs_el.set_text_content(Some(ocs_coords.trim()));
                    let _ = ep_wrap.append_child(&ocs_el);
                }
            }
            let _ = orb.append_child(&ep_wrap);
        }

        if let Ok(center) = doc_open.create_element("button") {
            let _ = center.set_attribute("type", "button");
            center.set_class_name("radial-orb-center");
            let _ = center.set_attribute("data-orb-close", "1");
            let _ = center.set_attribute("aria-label", &format!("Close {label} menu"));
            if let Ok(title_el) = doc_open.create_element("span") {
                title_el.set_class_name("radial-orb-title");
                title_el.set_text_content(Some(&label));
                let _ = center.append_child(&title_el);
            }
            if let Ok(close_el) = doc_open.create_element("span") {
                close_el.set_class_name("radial-orb-close");
                close_el.set_text_content(Some("×"));
                let _ = close_el.set_attribute("aria-hidden", "true");
                let _ = center.append_child(&close_el);
            }
            let _ = orb.append_child(&center);
        }

        let pills = radial_orb_pills_for_kind(&kind);
        let count = pills.len().min(5);
        for (idx, (pill_label, action)) in pills.iter().take(count).enumerate() {
            let angle = -std::f64::consts::FRAC_PI_2
                + std::f64::consts::TAU * (idx as f64) / (count.max(1) as f64);
            let px = 140.0 + 108.0 * angle.cos();
            let py = 140.0 + 108.0 * angle.sin();
            if let Ok(btn) = doc_open.create_element("button") {
                let _ = btn.set_attribute("type", "button");
                let _ = btn.set_attribute("role", "menuitem");
                btn.set_class_name("radial-orb-pill");
                let _ = btn.set_attribute("data-orb-action", action);
                let _ = btn.set_attribute("data-orb-asset-id", &asset_id);
                let _ = btn.set_attribute("data-orb-label", &label);
                let _ = btn.set_attribute("style", &format!("left:{px:.1}px;top:{py:.1}px;"));
                btn.set_text_content(Some(pill_label));
                let _ = orb.append_child(&btn);
            }
        }

        let _ = orb.remove_attribute("hidden");
        let _ = orb.set_attribute("data-open", "true");
    })?;

    // Capture-phase outside-click / pointerdown dismissal so clicking anywhere outside
    // `#native-radial-orb` cleanly closes it without re-opening or walking on pointerup.
    let outside_pd = Closure::<dyn FnMut(Event)>::new(move |e: Event| {
        if !is_radial_orb_open() {
            return;
        }
        if !target_is_inside_orb(e.target()) {
            mark_orb_dismissed();
            close_radial_orb();
        }
    });
    let win_target: &web_sys::EventTarget = win.unchecked_ref();
    win_target.add_event_listener_with_callback_and_bool(
        "pointerdown",
        outside_pd.as_ref().unchecked_ref(),
        true,
    )?;
    outside_pd.forget();

    // Capture-phase keydown dismissal: Escape always closes & consumes; any non-modifier
    // key pressed outside the orb closes it cleanly so shortcuts/WASD never leave it stuck.
    let key_dismiss = Closure::<dyn FnMut(Event)>::new(move |e: Event| {
        if !is_radial_orb_open() {
            return;
        }
        let Ok(k) = e.dyn_into::<KeyboardEvent>() else {
            return;
        };
        let key = k.key();
        if key == "Escape" {
            k.prevent_default();
            k.stop_propagation();
            close_radial_orb();
            return;
        }
        if matches!(key.as_str(), "Shift" | "Control" | "Alt" | "Meta") {
            return;
        }
        if !target_is_inside_orb(k.target()) {
            close_radial_orb();
        }
    });
    win_target.add_event_listener_with_callback_and_bool(
        "keydown",
        key_dismiss.as_ref().unchecked_ref(),
        true,
    )?;
    key_dismiss.forget();

    event(win.unchecked_ref(), "wheel", move |_| {
        if is_radial_orb_open() {
            close_radial_orb();
        }
    })?;
    event(win.unchecked_ref(), "blur", move |_| {
        if is_radial_orb_open() {
            close_radial_orb();
        }
    })?;

    Ok(())
}
