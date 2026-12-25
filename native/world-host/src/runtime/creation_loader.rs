//! Pure-Rust / WASM "Every mark is a beginning" Creation Loader controller.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Animates the Synth-exported SVG wordmark, historical human-creativity marks,
//! constellation ring, and progress thread defined in `/world/loader-art.json`
//! and `/world/loader.css` without external JavaScript files. In EWM streaming
//! mode, holds the curtain smoothly until the 600 m catchment + `intenteco`
//! bushland species finish their initial upload so legacy placeholder trees
//! never flash and vanish.

#![allow(dead_code)]

use serde::Deserialize;
use std::cell::RefCell;
use std::collections::BTreeMap;
use wasm_bindgen::{prelude::*, JsCast};

const SVG_NS: &str = "http://www.w3.org/2000/svg";
const LOADER_ID: &str = "creation-loader";
const LOADER_ART_URL: &str = "/world/loader-art.json";

#[derive(Clone, Debug, Deserialize)]
struct LoaderArtBundle {
    marks: Vec<MarkSpec>,
    art: BTreeMap<String, ArtEntry>,
}

#[derive(Clone, Debug, Deserialize)]
struct MarkSpec {
    id: String,
    era: String,
    title: String,
    line: String,
}

#[derive(Clone, Debug, Deserialize)]
struct ArtEntry {
    d: Vec<String>,
    #[serde(default)]
    #[serde(rename = "viewBox")]
    view_box: Option<String>,
}

#[derive(Default)]
struct LoaderState {
    installed: bool,
    wait_for_ewm_species: bool,
    boot_explore_seen: bool,
    done: bool,
    failed: bool,
    progress: f64,
    shown_idx: isize,
    bundle: Option<LoaderArtBundle>,
}

thread_local! {
    static LOADER: RefCell<LoaderState> = RefCell::new(LoaderState::default());
}

fn prefers_reduced_motion() -> bool {
    web_sys::window()
        .and_then(|w| w.match_media("(prefers-reduced-motion: reduce)").ok().flatten())
        .map(|mq| mq.matches())
        .unwrap_or(false)
}

fn add_class(el: &web_sys::Element, cls: &str) {
    let cur = el.get_attribute("class").unwrap_or_default();
    if cur.split_whitespace().any(|t| t == cls) {
        return;
    }
    let next = if cur.trim().is_empty() {
        cls.to_string()
    } else {
        format!("{} {cls}", cur.trim())
    };
    let _ = el.set_attribute("class", &next);
}

fn remove_class(el: &web_sys::Element, cls: &str) {
    let cur = el.get_attribute("class").unwrap_or_default();
    let kept: Vec<&str> = cur.split_whitespace().filter(|t| *t != cls).collect();
    let _ = el.set_attribute("class", &kept.join(" "));
}

fn parse_path_bounds(paths: &[String]) -> Option<(f64, f64, f64, f64)> {
    let mut x0 = f64::INFINITY;
    let mut y0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    let mut nums = Vec::new();
    for d in paths {
        nums.clear();
        let mut cur = String::new();
        for ch in d.chars() {
            if ch.is_ascii_digit() || ch == '.' || (ch == '-' && cur.is_empty()) {
                cur.push(ch);
            } else {
                if !cur.is_empty() && cur != "-" && cur != "." {
                    if let Ok(v) = cur.parse::<f64>() {
                        nums.push(v);
                    }
                }
                cur.clear();
                if ch == '-' {
                    cur.push('-');
                }
            }
        }
        if !cur.is_empty() && cur != "-" && cur != "." {
            if let Ok(v) = cur.parse::<f64>() {
                nums.push(v);
            }
        }
        for pair in nums.chunks(2) {
            if pair.len() == 2 {
                x0 = x0.min(pair[0]);
                y0 = y0.min(pair[1]);
                x1 = x1.max(pair[0]);
                y1 = y1.max(pair[1]);
            }
        }
    }
    if x0.is_finite() && y0.is_finite() && x1 > x0 && y1 > y0 {
        Some((x0, y0, x1, y1))
    } else {
        None
    }
}

pub fn install(ewm_streaming: bool) {
    let Some(win) = web_sys::window() else {
        return;
    };
    let Some(doc) = win.document() else {
        return;
    };
    let Some(root) = doc.get_element_by_id(LOADER_ID) else {
        return;
    };

    let already = LOADER.with(|s| {
        let mut st = s.borrow_mut();
        st.wait_for_ewm_species = ewm_streaming;
        if st.installed {
            true
        } else {
            st.installed = true;
            st.shown_idx = -1;
            st.progress = 0.06;
            false
        }
    });
    if already {
        return;
    }

    if let Some(html_el) = doc.document_element() {
        add_class(&html_el, "cl-loading");
    }

    // Wire "Open spatial view" skip button and Escape key
    if let Ok(Some(skip_btn)) = root.query_selector(".cl-skip") {
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            finish(true);
        }) as Box<dyn FnMut(_)>);
        let _ = skip_btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }
    let key_cb = Closure::wrap(Box::new(move |e: web_sys::KeyboardEvent| {
        if e.key() == "Escape" {
            finish(true);
        }
    }) as Box<dyn FnMut(_)>);
    let _ = doc.add_event_listener_with_callback("keydown", key_cb.as_ref().unchecked_ref());
    key_cb.forget();

    // Load /world/loader-art.json and start mark progression
    wasm_bindgen_futures::spawn_local(async move {
        let Ok(raw) = super::bytes(LOADER_ART_URL, 512 * 1024).await else {
            return;
        };
        let Ok(bundle) = serde_json::from_slice::<LoaderArtBundle>(&raw) else {
            return;
        };
        draw_wordmark(&bundle);
        LOADER.with(|s| {
            s.borrow_mut().bundle = Some(bundle);
        });
        sync_visuals();
    });
}

pub fn set_ewm_mode(ewm_streaming: bool) {
    LOADER.with(|s| {
        s.borrow_mut().wait_for_ewm_species = ewm_streaming;
    });
}

fn draw_wordmark(bundle: &LoaderArtBundle) {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Some(root) = doc.get_element_by_id(LOADER_ID) else {
        return;
    };
    let Ok(Some(wm)) = root.query_selector(".cl-wordmark") else {
        return;
    };
    let Some(wm_art) = bundle.art.get("wordmark") else {
        return;
    };
    wm.set_text_content(Some(""));
    if let Some(ref vb) = wm_art.view_box {
        let _ = wm.set_attribute("viewBox", vb);
    }
    for d in &wm_art.d {
        if let Ok(p) = doc.create_element_ns(Some(SVG_NS), "path") {
            let _ = p.set_attribute("d", d);
            let _ = p.set_attribute("style", "--len:680");
            let _ = wm.append_child(&p);
        }
    }
    add_class(&wm, "cl-live");
}

fn constellate_mark(doc: &web_sys::Document, root: &web_sys::Element, bundle: &LoaderArtBundle, idx: usize) {
    let count = bundle.marks.len().saturating_sub(1);
    if count == 0 || idx >= count {
        return;
    }
    let Ok(Some(ring)) = root.query_selector(".cl-ring") else {
        return;
    };
    let k = &bundle.marks[idx].id;
    let Some(entry) = bundle.art.get(k) else {
        return;
    };
    let a = (idx as f64) / (count as f64) * std::f64::consts::TAU - std::f64::consts::FRAC_PI_2;
    let r = 255.0_f64;
    if let Ok(g) = doc.create_element_ns(Some(SVG_NS), "g") {
        let _ = g.set_attribute("class", "cl-star");
        let _ = g.set_attribute(
            "transform",
            &format!("translate({:.1} {:.1})", a.cos() * r, a.sin() * r),
        );
        if let Ok(inner) = doc.create_element_ns(Some(SVG_NS), "g") {
            let tf = if k == "glyph" {
                "scale(.32) translate(-39 -75)"
            } else {
                "scale(.32)"
            };
            let _ = inner.set_attribute("transform", tf);
            for d in &entry.d {
                if let Ok(p) = doc.create_element_ns(Some(SVG_NS), "path") {
                    let _ = p.set_attribute("d", d);
                    let _ = p.set_attribute("class", &format!("cl-{k}"));
                    let _ = inner.append_child(&p);
                }
            }
            let _ = g.append_child(&inner);
        }
        let _ = ring.append_child(&g);
    }
    if idx > 0 {
        let b = ((idx - 1) as f64) / (count as f64) * std::f64::consts::TAU - std::f64::consts::FRAC_PI_2;
        if let Ok(link) = doc.create_element_ns(Some(SVG_NS), "path") {
            let _ = link.set_attribute("class", "cl-link");
            let _ = link.set_attribute(
                "d",
                &format!(
                    "M{:.1} {:.1}A{r:.0} {r:.0} 0 0 1 {:.1} {:.1}",
                    b.cos() * r,
                    b.sin() * r,
                    a.cos() * r,
                    a.sin() * r
                ),
            );
            let _ = ring.append_child(&link);
        }
    }
}

fn show_mark(doc: &web_sys::Document, root: &web_sys::Element, bundle: &LoaderArtBundle, idx: usize) {
    let Some(mark) = bundle.marks.get(idx) else {
        return;
    };
    if let Ok(Some(el)) = root.query_selector(".cl-era") {
        el.set_text_content(Some(&mark.era));
    }
    if let Ok(Some(el)) = root.query_selector(".cl-title") {
        el.set_text_content(Some(&mark.title));
    }
    if let Ok(Some(el)) = root.query_selector(".cl-line") {
        el.set_text_content(Some(&mark.line));
    }
    if let Ok(Some(cap)) = root.query_selector(".cl-caption") {
        add_class(&cap, "cl-in");
    }
    let Ok(Some(svg)) = root.query_selector(".cl-mark") else {
        return;
    };
    remove_class(&svg, "cl-live");
    svg.set_text_content(Some(""));

    let Ok(g) = doc.create_element_ns(Some(SVG_NS), "g") else {
        return;
    };
    let _ = g.set_attribute("class", &format!("cl-g cl-{}", mark.id));
    let reduced = prefers_reduced_motion();

    if mark.id == "world" {
        let order = ["hand", "wedges", "wave", "spiral", "glyph", "orbit", "helix", "network"];
        for (i, k) in order.iter().enumerate() {
            if let Some(ent) = bundle.art.get(*k) {
                let a = (i as f64) / (order.len() as f64) * std::f64::consts::TAU
                    - std::f64::consts::FRAC_PI_2;
                if let Ok(sub) = doc.create_element_ns(Some(SVG_NS), "g") {
                    let _ = sub.set_attribute(
                        "transform",
                        &format!("translate({:.1} {:.1}) scale(.28)", a.cos() * 82.0, a.sin() * 82.0),
                    );
                    for d in &ent.d {
                        if let Ok(p) = doc.create_element_ns(Some(SVG_NS), "path") {
                            let _ = p.set_attribute("d", d);
                            let _ = p.set_attribute("class", &format!("cl-p cl-{k}"));
                            if *k == "glyph" {
                                let _ = p.set_attribute("transform", "translate(-39 -75)");
                            }
                            let _ = p.set_attribute("style", "--len:520");
                            let _ = sub.append_child(&p);
                        }
                    }
                    let _ = g.append_child(&sub);
                }
            }
        }
        if let Ok(c) = doc.create_element_ns(Some(SVG_NS), "circle") {
            let _ = c.set_attribute("r", "24");
            let _ = c.set_attribute("class", "cl-p cl-sun");
            let _ = c.set_attribute("style", "--len:180");
            let _ = g.append_child(&c);
        }
        let _ = svg.set_attribute("viewBox", "-130 -130 260 260");
    } else if let Some(entry) = bundle.art.get(&mark.id) {
        let total = entry.d.len().max(1);
        for (i, d) in entry.d.iter().enumerate() {
            if let Ok(p) = doc.create_element_ns(Some(SVG_NS), "path") {
                let _ = p.set_attribute("d", d);
                let _ = p.set_attribute("class", "cl-p");
                let delay_ms = if reduced { 0 } else { (i * 800) / total };
                let _ = p.set_attribute("style", &format!("--len:640;animation-delay:{delay_ms}ms"));
                let _ = g.append_child(&p);
            }
        }
        if let Some(ref vb) = entry.view_box {
            let _ = svg.set_attribute("viewBox", vb);
        } else if let Some((x0, y0, x1, y1)) = parse_path_bounds(&entry.d) {
            let pad = (x1 - x0).max(y1 - y0) * 0.14;
            let _ = svg.set_attribute(
                "viewBox",
                &format!(
                    "{:.1} {:.1} {:.1} {:.1}",
                    x0 - pad,
                    y0 - pad,
                    (x1 - x0) + pad * 2.0,
                    (y1 - y0) + pad * 2.0
                ),
            );
        } else {
            let _ = svg.set_attribute("viewBox", "-110 -110 220 220");
        }
        if mark.id == "hand" {
            if let Ok(halo_node) = g.clone_node_with_deep(true) {
                if let Ok(halo_el) = halo_node.dyn_into::<web_sys::Element>() {
                    let _ = halo_el.set_attribute("class", "cl-halo");
                    let _ = svg.append_child(&halo_el);
                }
            }
        }
    }
    let _ = svg.append_child(&g);
    add_class(&svg, "cl-live");
}

fn estimate_progress(message: &str, wait_for_ewm_species: bool) -> (Option<f64>, bool, bool) {
    let lower = message.to_ascii_lowercase();
    if lower.contains("species loaded") || lower.contains("placements submitted") {
        return (Some(1.0), true, false);
    }
    if lower.contains("explore the spatial model") || lower.contains("explore the world") {
        if wait_for_ewm_species {
            return (Some(0.84), false, true);
        }
        return (Some(1.0), true, true);
    }
    // Match "X of Y"
    let tokens: Vec<&str> = message.split_whitespace().collect();
    for win in tokens.windows(3) {
        if win[1] == "of" {
            if let (Ok(done), Ok(total)) = (win[0].parse::<f64>(), win[2].trim_end_matches('.').parse::<f64>()) {
                if total > 0.0 {
                    let frac = (done / total).clamp(0.0, 1.0);
                    let base = if lower.contains("material") {
                        0.10 + 0.34 * frac
                    } else {
                        0.44 + 0.38 * frac
                    };
                    return (Some(base), false, false);
                }
            }
        }
    }
    if lower.contains("initialising") || lower.contains("loading") || lower.contains("opening") {
        return (Some(0.08), false, false);
    }
    (None, false, false)
}

pub fn on_status_update(message: &str) {
    let (ready_now, trigger_ewm_fallback_timer) = LOADER.with(|s| {
        let mut st = s.borrow_mut();
        if st.done || !st.installed {
            return (false, false);
        }
        let (next_p, is_ready, saw_explore) = estimate_progress(message, st.wait_for_ewm_species);
        if let Some(p) = next_p {
            if p > st.progress {
                st.progress = p.min(1.0);
            }
        }
        let arm_timer = saw_explore && !st.boot_explore_seen && st.wait_for_ewm_species && !is_ready;
        if saw_explore {
            st.boot_explore_seen = true;
        }
        (is_ready, arm_timer)
    });

    if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
        if let Some(root) = doc.get_element_by_id(LOADER_ID) {
            if let Ok(Some(st_el)) = root.query_selector(".cl-state") {
                let display = if message.contains("Explore the spatial model") || message.contains("Explore the world") {
                    "Streaming Southeast Australian catchment & field model…"
                } else {
                    message
                };
                st_el.set_text_content(Some(display));
            }
        }
    }

    sync_visuals();

    if ready_now {
        finish(false);
    } else if trigger_ewm_fallback_timer {
        // Safety cap: if remote species take > 5.5 s after boot, unveil cleanly anyway
        if let Some(win) = web_sys::window() {
            let cb = Closure::once_into_js(move || {
                finish(false);
            });
            let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(
                cb.unchecked_ref(),
                5500,
            );
        }
    }
}

pub fn on_failed(message: &str) {
    LOADER.with(|s| {
        let mut st = s.borrow_mut();
        st.failed = true;
        st.progress = 1.0;
    });
    if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
        if let Some(root) = doc.get_element_by_id(LOADER_ID) {
            add_class(&root, "cl-failed");
            if let Ok(Some(st_el)) = root.query_selector(".cl-state") {
                st_el.set_text_content(Some(message));
            }
            if let Ok(Some(bar)) = root.query_selector(".cl-thread span") {
                let _ = bar.set_attribute("style", "transform:scaleX(1)");
            }
        }
    }
}

fn sync_visuals() {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Some(root) = doc.get_element_by_id(LOADER_ID) else {
        return;
    };
    LOADER.with(|s| {
        let mut st = s.borrow_mut();
        if st.done {
            return;
        }
        if let Ok(Some(bar)) = root.query_selector(".cl-thread span") {
            let _ = bar.set_attribute("style", &format!("transform:scaleX({:.3})", st.progress));
        }
        let Some(bundle) = st.bundle.clone() else {
            return;
        };
        if bundle.marks.is_empty() {
            return;
        }
        let max_idx = bundle.marks.len().saturating_sub(1);
        let target_idx = if st.progress >= 0.99 {
            max_idx
        } else {
            ((st.progress * (max_idx as f64)).floor() as usize).min(max_idx.saturating_sub(1))
        };
        if (target_idx as isize) > st.shown_idx {
            let next = (st.shown_idx + 1) as usize;
            if st.shown_idx >= 0 {
                constellate_mark(&doc, &root, &bundle, st.shown_idx as usize);
            }
            st.shown_idx = next as isize;
            show_mark(&doc, &root, &bundle, next);
        }
    });
}

pub fn finish(focus_world: bool) {
    let was_done = LOADER.with(|s| {
        let mut st = s.borrow_mut();
        if st.done {
            true
        } else {
            st.done = true;
            false
        }
    });
    if was_done {
        return;
    }
    let Some(win) = web_sys::window() else {
        return;
    };
    let Some(doc) = win.document() else {
        return;
    };
    if let Some(html_el) = doc.document_element() {
        remove_class(&html_el, "cl-loading");
    }
    if let Some(root) = doc.get_element_by_id(LOADER_ID) {
        add_class(&root, "cl-out");
        let _ = root.set_attribute("inert", "");
        if focus_world {
            if let Some(canvas) = doc.get_element_by_id("native-world") {
                if let Ok(el) = canvas.dyn_into::<web_sys::HtmlElement>() {
                    let _ = el.focus();
                }
            }
        }
        let delay = if prefers_reduced_motion() { 10 } else { 360 };
        let cb = Closure::once_into_js(move || {
            if let Some(d) = web_sys::window().and_then(|w| w.document()) {
                if let Some(r) = d.get_element_by_id(LOADER_ID) {
                    r.remove();
                }
            }
        });
        let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(), delay);
    }
}
