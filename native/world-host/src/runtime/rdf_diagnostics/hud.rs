//! WASM DOM diagnostic publisher and live asset download status HUD drawer.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::timeline::TIMELINE;
use super::types::{AssetTransferRecord, AssetTransferStatus};
use std::fmt::Write as _;

pub fn publish_dom_n3(now_ms: f64) {
    let Some(win) = web_sys::window() else { return };
    let Some(doc) = win.document() else { return };
    let (n3, archetypes, flora, legacy, violations, violation_summary) = TIMELINE.with(|t| {
        let tl = t.borrow();
        let (a, f, l, v) = tl.summary_counts(now_ms);
        let summary = tl
            .evaluate_violations(now_ms)
            .into_iter()
            .take(8)
            .map(|item| format!("{}({})", item.code, item.asset_id))
            .collect::<Vec<_>>()
            .join("; ");
        (tl.to_n3(now_ms), a, f, l, v, summary)
    });
    let el = doc.get_element_by_id("qualia-diagnostic-timeline").or_else(|| {
        let created = doc.create_element("script").ok()?;
        created.set_id("qualia-diagnostic-timeline");
        let _ = created.set_attribute("type", "text/n3");
        doc.body().and_then(|b| b.append_child(&created).ok())?;
        Some(created)
    });
    if let Some(node) = el {
        node.set_text_content(Some(&n3));
    }
    let pre = doc.get_element_by_id("qualia-diagnostic-timeline-n3").or_else(|| {
        let created = doc.create_element("pre").ok()?;
        created.set_id("qualia-diagnostic-timeline-n3");
        let _ = created.set_attribute("data-format", "text/n3");
        let _ = created.set_attribute("hidden", "");
        doc.body().and_then(|b| b.append_child(&created).ok())?;
        Some(created)
    });
    if let Some(node) = pre {
        node.set_text_content(Some(&n3));
    }
    if let Some(canvas) = doc.get_element_by_id("native-world") {
        let _ = canvas.set_attribute("data-diag-archetypes", &archetypes.to_string());
        let _ = canvas.set_attribute("data-diag-flora", &flora.to_string());
        let _ = canvas.set_attribute("data-diag-legacy", &legacy.to_string());
        let _ = canvas.set_attribute("data-diag-violations", &violations.to_string());
        let _ = canvas.set_attribute("data-diag-violation-summary", &violation_summary);
    }
    update_download_indicator_dom();
}

fn escape_html(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn install_download_indicator_hud() {
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;
    if !super::super::recovery::diagnostics_requested() {
        return;
    }
    let Some(win) = web_sys::window() else { return };
    let Some(doc) = win.document() else { return };
    if doc.get_element_by_id("native-asset-pill").is_some() {
        update_download_indicator_dom();
        return;
    }
    super::super::ui::request_vibe_hud_refresh();
    if let Ok(pill) = doc.create_element("button") {
        pill.set_id("native-asset-pill");
        let _ = pill.set_attribute("type", "button");
        let _ = pill.set_attribute("aria-expanded", "false");
        let _ = pill.set_attribute("aria-controls", "native-asset-drawer");
        let _ = pill.set_attribute("data-state", "streaming");
        pill.set_inner_html("<span class=\"asset-dot\"></span><span id=\"native-asset-pill-label\">Assets · Streaming…</span>");
        let doc_click = doc.clone();
        let cb = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(move |_| {
            if let Some(drawer) = doc_click.get_element_by_id("native-asset-drawer") {
                let is_hidden = drawer.has_attribute("hidden");
                if is_hidden {
                    let _ = drawer.remove_attribute("hidden");
                    if let Some(p) = doc_click.get_element_by_id("native-asset-pill") {
                        let _ = p.set_attribute("aria-expanded", "true");
                    }
                    update_download_indicator_dom();
                } else {
                    let _ = drawer.set_attribute("hidden", "");
                    if let Some(p) = doc_click.get_element_by_id("native-asset-pill") {
                        let _ = p.set_attribute("aria-expanded", "false");
                    }
                }
            }
        }));
        let _ = pill.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
        if let Some(body) = doc.body() {
            let _ = body.append_child(&pill);
        }
    }
    if let Ok(drawer) = doc.create_element("aside") {
        drawer.set_id("native-asset-drawer");
        let _ = drawer.set_attribute("hidden", "");
        let _ = drawer.set_attribute("aria-label", "Scene asset download and render status");
        if let Some(body) = doc.body() {
            let _ = body.append_child(&drawer);
        }
    }
    update_download_indicator_dom();
}

pub fn update_download_indicator_dom() {
    if !super::super::recovery::diagnostics_requested() {
        return;
    }
    let Some(win) = web_sys::window() else { return };
    let Some(doc) = win.document() else { return };
    let (total, downloaded, rendered, pending, errors, shader_summary, records) = TIMELINE.with(|t| {
        let tl = t.borrow();
        let (tot, dl, ren, pend, err_n) = tl.transfer_counts();
        let mut recs: Vec<AssetTransferRecord> = tl.transfers.values().cloned().collect();
        recs.sort_by_key(|r| match r.status {
            AssetTransferStatus::Error => 0,
            AssetTransferStatus::Downloading => 1,
            AssetTransferStatus::Verified => 2,
            AssetTransferStatus::Rendered => 3,
        });
        (tot, dl, ren, pend, err_n, tl.gpu_shader_summary.clone(), recs)
    });
    let state_slug = if errors > 0 {
        "error"
    } else if total > 0 && pending == 0 && rendered >= total {
        "ready"
    } else {
        "streaming"
    };
    let pill_text = if errors > 0 {
        format!("Assets · {rendered}/{total} · {errors} Error(s)")
    } else if total > 0 && pending == 0 && rendered >= total {
        format!("Assets · {rendered}/{total} Rendered")
    } else if total > 0 {
        format!("Streaming · {downloaded}/{total} ({rendered} rendered)")
    } else {
        "Assets · Preparing…".to_string()
    };
    if let Some(pill) = doc.get_element_by_id("native-asset-pill") {
        let _ = pill.set_attribute("data-state", state_slug);
        let _ = pill.set_attribute("data-total", &total.to_string());
        let _ = pill.set_attribute("data-rendered", &rendered.to_string());
        let _ = pill.set_attribute("data-errors", &errors.to_string());
        if let Some(lbl) = doc.get_element_by_id("native-asset-pill-label") {
            lbl.set_text_content(Some(&pill_text));
        }
    }
    if let Some(drawer) = doc.get_element_by_id("native-asset-drawer") {
        if drawer.has_attribute("hidden") {
            return;
        }
        let pct = if total > 0 {
            ((rendered as f64 / total as f64) * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };
        let mut html = String::with_capacity(4096);
        let _ = write!(
            html,
            "<div class=\"ad-head\"><strong>Scene Asset Stream &amp; Debug</strong><div class=\"ad-actions\"><button type=\"button\" class=\"ad-btn\" id=\"ad-close-btn\">Close</button></div></div>"
        );
        let _ = write!(
            html,
            "<div class=\"ad-bar-wrap\"><div class=\"ad-bar\" style=\"width:{pct:.1}%\"></div></div>"
        );
        let _ = write!(
            html,
            "<div class=\"ad-stats\"><div class=\"ad-stat\"><b>{downloaded}/{total}</b><span>Downloaded</span></div><div class=\"ad-stat\"><b>{rendered}</b><span>Rendered</span></div><div class=\"ad-stat\"><b>{pending}</b><span>Pending</span></div><div class=\"ad-stat\"><b>{errors}</b><span>Errors</span></div></div>"
        );
        if !shader_summary.is_empty() {
            let _ = write!(
                html,
                "<div class=\"ad-shaders\"><b>Active GPU Shaders:</b> {}</div>",
                escape_html(&shader_summary)
            );
        }
        for rec in records.iter().filter(|r| r.status == AssetTransferStatus::Error) {
            let _ = write!(
                html,
                "<div class=\"ad-err\"><b>ERROR {}</b><br>URL: {}<br>Detail: {}</div>",
                escape_html(&rec.id),
                escape_html(&rec.url),
                escape_html(rec.error.as_deref().unwrap_or("unknown error"))
            );
        }
        html.push_str("<div class=\"ad-list\">");
        for rec in records.iter().take(60) {
            let cls = rec.status.as_str();
            let meta = if rec.instances > 0 {
                format!("{} · {} inst", rec.format, rec.instances)
            } else {
                rec.format.to_string()
            };
            let _ = write!(
                html,
                "<div class=\"ad-row\" title=\"{}\"><span class=\"ad-id\">{}</span><span style=\"color:#9ec5b4\">{}</span><span class=\"ad-badge {cls}\">{cls}</span></div>",
                escape_html(&rec.url),
                escape_html(&rec.id),
                escape_html(&meta)
            );
        }
        if records.len() > 60 {
            let _ = write!(
                html,
                "<div style=\"text-align:center;color:#9ec5b4;padding:4px 0;font-size:10px\">… and {} more assets</div>",
                records.len() - 60
            );
        }
        html.push_str("</div>");
        drawer.set_inner_html(&html);
        if let Some(close_btn) = doc.get_element_by_id("ad-close-btn") {
            use wasm_bindgen::closure::Closure;
            use wasm_bindgen::JsCast;
            let doc_close = doc.clone();
            let cb = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(move |_| {
                if let Some(d) = doc_close.get_element_by_id("native-asset-drawer") {
                    let _ = d.set_attribute("hidden", "");
                }
                if let Some(p) = doc_close.get_element_by_id("native-asset-pill") {
                    let _ = p.set_attribute("aria-expanded", "false");
                }
            }));
            let _ = close_btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
            cb.forget();
        }
    }
}
