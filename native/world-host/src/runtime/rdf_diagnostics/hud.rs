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
    let Some(win) = web_sys::window() else { return };
    let Some(doc) = win.document() else { return };
    if doc.get_element_by_id("native-asset-pill").is_some() {
        update_download_indicator_dom();
        return;
    }
    if doc.get_element_by_id("native-asset-hud-style").is_none() {
        if let Ok(style) = doc.create_element("style") {
            style.set_id("native-asset-hud-style");
            style.set_text_content(Some(concat!(
                "#native-asset-pill { position: fixed; left: 16px; bottom: 64px; z-index: 28; display: inline-flex; align-items: center; gap: 7px; padding: 6px 12px; border-radius: 999px; border: 1px solid rgba(182, 222, 196, 0.34); background: rgba(10, 26, 21, 0.88); color: #f4f1e6; font: 600 11.5px/1.1 system-ui, sans-serif; cursor: pointer; backdrop-filter: blur(14px); -webkit-backdrop-filter: blur(14px); box-shadow: 0 8px 24px rgba(2, 10, 8, 0.55); transition: border-color 140ms ease, background-color 140ms ease; }",
                "#native-asset-pill:hover { border-color: #dfc077; background: rgba(16, 42, 34, 0.94); }",
                "#native-asset-pill .asset-dot { width: 8px; height: 8px; border-radius: 50%; background: #f2cf66; flex-shrink: 0; }",
                "#native-asset-pill[data-state=\"ready\"] .asset-dot { background: #6ee7b7; }",
                "#native-asset-pill[data-state=\"error\"] { border-color: rgba(248, 113, 113, 0.72); }",
                "#native-asset-pill[data-state=\"error\"] .asset-dot { background: #f87171; }",
                "html.clean-view #native-asset-pill, html.clean-view #native-asset-drawer { display: none !important; }",
                "#native-asset-drawer { position: fixed; left: 16px; bottom: 104px; z-index: 29; width: min(440px, calc(100vw - 32px)); max-height: min(62vh, 520px); overflow-y: auto; padding: 13px 15px; border-radius: 14px; border: 1px solid rgba(182, 222, 196, 0.28); background: rgba(8, 22, 18, 0.94); color: #eef5f0; font: 500 11.5px/1.4 system-ui, sans-serif; backdrop-filter: blur(18px); -webkit-backdrop-filter: blur(18px); box-shadow: 0 18px 52px rgba(2, 10, 8, 0.78); }",
                "#native-asset-drawer[hidden] { display: none !important; }",
                "#native-asset-drawer .ad-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin-bottom: 8px; padding-bottom: 7px; border-bottom: 1px solid rgba(182, 222, 196, 0.18); }",
                "#native-asset-drawer .ad-head strong { font-size: 13px; color: #fff6dc; }",
                "#native-asset-drawer .ad-actions { display: flex; gap: 6px; }",
                "#native-asset-drawer .ad-btn { padding: 3px 8px; border-radius: 999px; border: 1px solid rgba(182, 222, 196, 0.30); background: rgba(18, 52, 42, 0.86); color: #eef5f0; font-size: 10.5px; font-weight: 600; cursor: pointer; }",
                "#native-asset-drawer .ad-btn:hover { border-color: #dfc077; color: #fff6dc; }",
                "#native-asset-drawer .ad-bar-wrap { height: 6px; border-radius: 999px; background: rgba(255, 255, 255, 0.10); overflow: hidden; margin: 6px 0 8px; }",
                "#native-asset-drawer .ad-bar { height: 100%; background: linear-gradient(90deg, #6ee7b7, #dfc077); transition: width 180ms ease; }",
                "#native-asset-drawer .ad-stats { display: grid; grid-template-columns: repeat(4, 1fr); gap: 6px; margin-bottom: 8px; }",
                "#native-asset-drawer .ad-stat { padding: 5px 6px; border-radius: 8px; background: rgba(16, 44, 36, 0.78); border: 1px solid rgba(182, 222, 196, 0.16); text-align: center; }",
                "#native-asset-drawer .ad-stat b { display: block; font-size: 13px; color: #fff6dc; }",
                "#native-asset-drawer .ad-stat span { font-size: 9.5px; color: #b7d7c8; text-transform: uppercase; letter-spacing: 0.05em; }",
                "#native-asset-drawer .ad-shaders { margin-bottom: 8px; padding: 6px 8px; border-radius: 8px; background: rgba(12, 34, 28, 0.82); border: 1px solid rgba(182, 222, 196, 0.18); font: 500 10.5px/1.35 ui-monospace, SFMono-Regular, Menlo, monospace; color: #bfe3d3; word-break: break-word; }",
                "#native-asset-drawer .ad-err { margin-bottom: 8px; padding: 7px 9px; border-radius: 8px; background: rgba(127, 29, 29, 0.45); border: 1px solid rgba(248, 113, 113, 0.55); color: #fecaca; font: 500 10.5px/1.35 ui-monospace, SFMono-Regular, Menlo, monospace; }",
                "#native-asset-drawer .ad-list { display: flex; flex-direction: column; gap: 4px; }",
                "#native-asset-drawer .ad-row { display: grid; grid-template-columns: 1fr auto auto; gap: 6px; align-items: center; padding: 4px 7px; border-radius: 7px; background: rgba(14, 38, 31, 0.65); font-size: 10.5px; }",
                "#native-asset-drawer .ad-row .ad-id { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: #f4f1e6; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; }",
                "#native-asset-drawer .ad-badge { padding: 1px 6px; border-radius: 999px; font-size: 9.5px; font-weight: 700; text-transform: uppercase; }",
                "#native-asset-drawer .ad-badge.rendered { background: rgba(16, 185, 129, 0.22); color: #6ee7b7; }",
                "#native-asset-drawer .ad-badge.verified { background: rgba(242, 207, 102, 0.22); color: #f6d97e; }",
                "#native-asset-drawer .ad-badge.downloading { background: rgba(56, 189, 248, 0.22); color: #7dd3fc; }",
                "#native-asset-drawer .ad-badge.error { background: rgba(239, 68, 68, 0.28); color: #fca5a5; }",
            )));
            if let Some(body) = doc.body() {
                let _ = body.append_child(&style);
            }
        }
    }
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
