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
    pub(super) sha256: Vec<String>,
    #[serde(default)]
    pub(super) svg: Option<String>,
    #[serde(default)]
    #[serde(rename = "viewBox")]
    pub(super) view_box: Option<String>,
}

fn is_valid_sha256_hex(raw: &str) -> bool {
    let s = raw.trim();
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn is_safe_svg_path_data(d: &str) -> bool {
    !d.trim().is_empty()
        && d.bytes().all(|b| {
            b.is_ascii_digit()
                || b.is_ascii_whitespace()
                || matches!(
                    b,
                    b'M' | b'L' | b'H' | b'V' | b'C' | b'S' | b'Q' | b'T' | b'A' | b'Z'
                        | b'm' | b'l' | b'h' | b'v' | b'c' | b's' | b'q' | b't' | b'a' | b'z'
                        | b'.' | b',' | b'-' | b'+' | b'e' | b'E'
                )
        })
}

/// Fail-closed SHA-256 and SVG safety verification for `loader-art.q42.yaml`.
/// Entries carrying full `svg` source (`glyph`, `wordmark`) must match `sha256[0]` byte-for-byte;
/// path-only entries (`hand`, `helix`, etc.) must have parallel 64-hex digests and safe SVG path data.
pub(super) fn verify_loader_art_digests(bundle: &LoaderArtBundle) -> Result<usize, String> {
    use sha2::{Digest, Sha256};
    let mut verified_entries = 0usize;
    for (id, entry) in &bundle.art {
        if entry.d.len() != entry.sha256.len() {
            return Err(format!(
                "loader-art entry '{id}' has {} paths but {} sha256 digests",
                entry.d.len(),
                entry.sha256.len()
            ));
        }
        for (idx, (path_d, expected_hex)) in entry.d.iter().zip(entry.sha256.iter()).enumerate() {
            if !is_valid_sha256_hex(expected_hex) {
                return Err(format!("loader-art entry '{id}' path[{idx}] has invalid sha256 hex"));
            }
            if !is_safe_svg_path_data(path_d) {
                return Err(format!("loader-art entry '{id}' path[{idx}] failed safe SVG path check"));
            }
            verified_entries += 1;
        }
        if let Some(ref svg) = entry.svg {
            let trimmed = svg.trim();
            let lower = trimmed.to_ascii_lowercase();
            if !lower.starts_with("<svg")
                || !lower.ends_with("</svg>")
                || lower.contains("<script")
                || lower.contains("javascript:")
                || lower.contains("onload=")
                || lower.contains("onerror=")
                || lower.contains("<foreignobject")
            {
                return Err(format!("loader-art entry '{id}' failed safe SVG validation"));
            }
            let expected = entry.sha256[0].trim().to_ascii_lowercase();
            let actual = format!("{:x}", Sha256::digest(svg.as_bytes()));
            if actual != expected {
                return Err(format!(
                    "loader-art entry '{id}' SVG SHA-256 mismatch (expected {expected}, got {actual})"
                ));
            }
        }
    }
    Ok(verified_entries)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loader_art_digests_verify_real_yaml_and_reject_tampering() {
        let raw = include_str!("../../../../../site/world/loader-art.q42.yaml");
        let mut bundle: LoaderArtBundle =
            webizen_cartridge::parse_yaml_value(raw.as_bytes()).expect("parse loader-art");
        let verified = verify_loader_art_digests(&bundle).expect("all path digests match");
        assert!(verified > 0);

        if let Some(entry) = bundle.art.get_mut("glyph") {
            if let Some(ref mut svg) = entry.svg {
                svg.push(' ');
            }
        }
        assert!(verify_loader_art_digests(&bundle).is_err());
    }
}
