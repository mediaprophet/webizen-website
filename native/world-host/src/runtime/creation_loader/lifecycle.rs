//! Creation Loader installation, status progress tracking, and dismissal lifecycle.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::state::{
    add_class, prefers_reduced_motion, remove_class, LoaderArtBundle, LOADER, LOADER_ART_URL,
    LOADER_ID,
};
use super::svg::{constellate_mark, draw_wordmark, show_mark};
use wasm_bindgen::{prelude::*, JsCast};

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

    // Load /world/loader-art.q42.yaml and start mark progression
    wasm_bindgen_futures::spawn_local(async move {
        let Ok(raw) = super::super::bytes(LOADER_ART_URL, 512 * 1024).await else {
            return;
        };
        let Ok(bundle) = webizen_cartridge::parse_yaml_value::<LoaderArtBundle>(&raw) else {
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
            if let (Ok(done), Ok(total)) = (
                win[0].parse::<f64>(),
                win[2].trim_end_matches('.').parse::<f64>(),
            ) {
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
                let display = if message.contains("Explore the spatial model")
                    || message.contains("Explore the world")
                {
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
        // Safety cap: if remote species take > 1.5 s after boot, unveil cleanly anyway
        if let Some(win) = web_sys::window() {
            let cb = Closure::once_into_js(move || {
                finish(false);
            });
            let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(
                cb.unchecked_ref(),
                1500,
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
