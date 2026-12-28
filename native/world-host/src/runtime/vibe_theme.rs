//! Projects VibeScript 0.2 `ui_theme()` tokens (`ui.theme` + `vec.to_svg`) onto the host surface.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde_json::Value;

#[cfg(target_arch = "wasm32")]
use qualia_core_db::vibe_host::PoetSnapshot;
#[cfg(target_arch = "wasm32")]
use web_sys::HtmlCanvasElement;

pub(crate) fn is_safe_css_token(raw: &str) -> bool {
    let s = raw.trim();
    !s.is_empty()
        && s.len() <= 96
        && !s.contains([';', '{', '}', '"', '\'', '\n', '\r', '\\'])
        && !s.to_ascii_lowercase().contains("javascript:")
        && !s.to_ascii_lowercase().contains("url(")
}

/// Validates and percent-encodes a VibeScript `vec.to_svg` string into a safe CSS `data:` URI.
pub(crate) fn svg_to_percent_data_uri(svg: &str) -> Option<String> {
    let trimmed = svg.trim();
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("<svg")
        || !lower.ends_with("</svg>")
        || trimmed.len() > 8192
        || lower.contains("<script")
        || lower.contains("javascript:")
        || lower.contains("onload=")
        || lower.contains("onerror=")
        || lower.contains("<foreignobject")
    {
        return None;
    }
    let mut out = String::with_capacity(trimmed.len() + 64);
    out.push_str("data:image/svg+xml;utf8,");
    for ch in trimmed.chars() {
        match ch {
            '%' => out.push_str("%25"),
            '#' => out.push_str("%23"),
            '<' => out.push_str("%3C"),
            '>' => out.push_str("%3E"),
            '"' => out.push_str("%27"),
            '\n' | '\r' | '\t' => out.push(' '),
            c => out.push(c),
        }
    }
    Some(out)
}

#[cfg(target_arch = "wasm32")]
fn apply_style_prop(el: &web_sys::Element, name: &str, val: &str) {
    if let Ok(style) = js_sys::Reflect::get(el.as_ref(), &"style".into()) {
        if let Ok(set_prop) = js_sys::Reflect::get(&style, &"setProperty".into()) {
            if let Some(f) = wasm_bindgen::JsCast::dyn_ref::<js_sys::Function>(&set_prop) {
                let _ = f.call2(&style, &name.into(), &val.into());
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn apply_theme_value(theme: &Value, canvas: &HtmlCanvasElement) {
    if theme.get("kind").and_then(Value::as_str) != Some("ui.theme") {
        return;
    }
    let doc_el = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element());

    if let Some(bg) = theme.get("bg").and_then(Value::as_str).filter(|s| is_safe_css_token(s)) {
        if let Some(root) = doc_el.as_ref() {
            apply_style_prop(root, "background-color", bg);
        }
        apply_style_prop(canvas.as_ref(), "background-color", bg);
    }
    for (field, var) in [
        ("panel", "--glass-panel"),
        ("panel", "--glass-bg"),
        ("border", "--glass-border"),
        ("accent", "--accent-cyan"),
        ("ink", "--text-main"),
    ] {
        if let Some(val) = theme.get(field).and_then(Value::as_str).filter(|s| is_safe_css_token(s)) {
            if let Some(root) = doc_el.as_ref() {
                apply_style_prop(root, var, val);
            }
        }
    }
    if let Some(svg) = theme.get("tile_svg").and_then(Value::as_str) {
        if let Some(uri) = svg_to_percent_data_uri(svg) {
            let css_url = format!("url(\"{uri}\")");
            apply_style_prop(canvas.as_ref(), "background-image", &css_url);
            apply_style_prop(canvas.as_ref(), "background-repeat", "repeat");
            apply_style_prop(canvas.as_ref(), "background-position", "center center");
        }
    }
    if let Some(surface) = theme
        .get("blank_surface")
        .and_then(Value::as_str)
        .filter(|s| is_safe_css_token(s))
    {
        let _ = canvas.set_attribute("data-vibe-ui-theme", surface);
    }
}

/// Evaluates `ui_theme()` from the active VibeScript module and applies returned tokens.
#[cfg(target_arch = "wasm32")]
pub(crate) fn evaluate_and_apply_vibe_theme(
    host: &mut PoetSnapshot,
    source: &str,
    canvas: &HtmlCanvasElement,
) {
    if let Ok(theme) = crate::policy::evaluate(host, source, "ui_theme", &[]) {
        apply_theme_value(&theme, canvas);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_core_db::vibe_host::PoetSnapshot;

    #[test]
    fn vibescript_ui_theme_evaluates_daylight_sky_svg_and_rejects_unsafe_svg() {
        assert!(svg_to_percent_data_uri("<svg><script>alert(1)</script></svg>").is_none());
        assert!(svg_to_percent_data_uri("not svg").is_none());
        for rel in [
            "../../site/realms/public-field-atlas.vibe",
            "../../site/world/history-exhibit-01/field-study.vibe",
            "../../site/world/field-study.vibe",
        ] {
            let src = std::fs::read_to_string(rel).expect("read .vibe source");
            let mut host = PoetSnapshot::default();
            let theme = crate::policy::evaluate(&mut host, &src, "ui_theme", &[])
                .unwrap_or_else(|e| panic!("{rel} ui_theme failed: {e}"));
            assert_eq!(theme["kind"], "ui.theme", "{rel}");
            assert_eq!(theme["blank_surface"], "daylight-sky", "{rel}");
            assert!(is_safe_css_token(theme["bg"].as_str().unwrap()));
            let svg = theme["tile_svg"].as_str().expect("tile_svg string");
            assert!(svg.starts_with("<svg"), "{rel}");
            assert!(svg.contains("#5c94dc"), "{rel}");
            assert!(svg.contains("rgba(255,255,255,0.16)"), "{rel}");
            let uri = svg_to_percent_data_uri(svg).expect("safe svg data uri");
            assert!(uri.starts_with("data:image/svg+xml;utf8,%3Csvg"));
        }
    }
}
