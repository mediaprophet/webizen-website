//! Creation Loader DOM/SVG helpers and shared thread-local state.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::Deserialize;
use std::cell::RefCell;
use std::collections::BTreeMap;

pub(super) const SVG_NS: &str = "http://www.w3.org/2000/svg";
pub(super) const LOADER_ID: &str = "creation-loader";
pub(super) const LOADER_ART_URL: &str = "/world/loader-art.q42.yaml";

#[derive(Clone, Debug, Deserialize)]
pub(super) struct LoaderArtBundle {
    pub(super) marks: Vec<MarkSpec>,
    pub(super) art: BTreeMap<String, ArtEntry>,
}

#[derive(Clone, Debug, Deserialize)]
pub(super) struct MarkSpec {
    pub(super) id: String,
    pub(super) era: String,
    pub(super) title: String,
    pub(super) line: String,
}

#[derive(Clone, Debug, Deserialize)]
pub(super) struct ArtEntry {
    pub(super) d: Vec<String>,
    #[serde(default)]
    #[serde(rename = "viewBox")]
    pub(super) view_box: Option<String>,
}

#[derive(Default)]
pub(super) struct LoaderState {
    pub(super) installed: bool,
    pub(super) wait_for_ewm_species: bool,
    pub(super) boot_explore_seen: bool,
    pub(super) done: bool,
    pub(super) failed: bool,
    pub(super) progress: f64,
    pub(super) shown_idx: isize,
    pub(super) bundle: Option<LoaderArtBundle>,
}

thread_local! {
    pub(super) static LOADER: RefCell<LoaderState> = RefCell::new(LoaderState::default());
}

pub(super) fn prefers_reduced_motion() -> bool {
    web_sys::window()
        .and_then(|w| w.match_media("(prefers-reduced-motion: reduce)").ok().flatten())
        .map(|mq| mq.matches())
        .unwrap_or(false)
}

pub(super) fn add_class(el: &web_sys::Element, cls: &str) {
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

pub(super) fn remove_class(el: &web_sys::Element, cls: &str) {
    let cur = el.get_attribute("class").unwrap_or_default();
    let kept: Vec<&str> = cur.split_whitespace().filter(|t| *t != cls).collect();
    let _ = el.set_attribute("class", &kept.join(" "));
}

pub(super) fn parse_path_bounds(paths: &[String]) -> Option<(f64, f64, f64, f64)> {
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
