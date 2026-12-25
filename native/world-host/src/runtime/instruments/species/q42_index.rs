//! WASM `QuinIndex` RDF lookup helpers for species catalog & placement hydration.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::entry::{clean_species_display_name, SpeciesCatalogEntry};
use crate::runtime::knowledge::{self, QuinIndex};

pub(super) fn strip_angle_brackets(s: &str) -> &str {
    s.trim()
        .strip_prefix('<')
        .and_then(|rest| rest.strip_suffix('>'))
        .unwrap_or(s.trim())
}

pub(super) fn strip_literal(raw: &str) -> String {
    let t = raw.trim();
    let without_lang = if let Some(idx) = t.rfind("\"@") {
        &t[..idx + 1]
    } else if let Some(idx) = t.rfind("\"^^") {
        &t[..idx + 1]
    } else {
        t
    };
    let unquoted = if without_lang.starts_with('"') {
        if let Ok(s) = serde_json::from_str::<String>(without_lang) {
            s
        } else if without_lang.len() >= 2 && without_lang.ends_with('"') {
            without_lang[1..without_lang.len() - 1].to_string()
        } else {
            without_lang.to_string()
        }
    } else {
        strip_angle_brackets(without_lang).to_string()
    };
    clean_species_display_name(&unquoted)
}

pub(super) fn qindex_many_pred(index: &QuinIndex, subject: &str, pred_iri: &str) -> Vec<String> {
    let bare_s = strip_angle_brackets(subject);
    let ang_s = format!("<{bare_s}>");
    let bare_p = strip_angle_brackets(pred_iri);
    let ang_p = format!("<{bare_p}>");
    let mut out = Vec::new();
    for s_key in [bare_s, ang_s.as_str()] {
        for p_key in [bare_p, ang_p.as_str()] {
            if let Some(vals) = index.index.get(&(s_key.to_string(), p_key.to_string())) {
                for v in vals {
                    if !out.iter().any(|existing| existing == v) {
                        out.push(v.clone());
                    }
                }
            }
        }
    }
    out
}

pub(super) fn qindex_rel(index: &QuinIndex, subject: &str, rel_name: &str) -> Vec<String> {
    let pred_iri = format!("{}{rel_name}", knowledge::REL);
    qindex_many_pred(index, subject, &pred_iri)
}

pub(super) fn qindex_text(index: &QuinIndex, subject: &str, rel_name: &str) -> Option<String> {
    qindex_rel(index, subject, rel_name)
        .into_iter()
        .next()
        .map(|v| strip_literal(&v))
}

pub(super) fn qindex_pred_text(
    index: &QuinIndex,
    subject: &str,
    pred_iri: &str,
) -> Option<String> {
    qindex_many_pred(index, subject, pred_iri)
        .into_iter()
        .next()
        .map(|v| strip_literal(&v))
}

pub(super) fn qindex_number(index: &QuinIndex, subject: &str, rel_name: &str) -> Option<f64> {
    qindex_text(index, subject, rel_name).and_then(|s| s.parse::<f64>().ok())
}

pub(super) fn qindex_u64(index: &QuinIndex, subject: &str, rel_name: &str) -> Option<u64> {
    qindex_text(index, subject, rel_name).and_then(|s| s.parse::<u64>().ok())
}

pub(super) fn collect_species_entries_from_index(
    index: &QuinIndex,
    extra_taxon_iris: &[String],
) -> Vec<SpeciesCatalogEntry> {
    let mut candidate_iris: Vec<String> = Vec::new();
    let mut push_unique = |raw: &str| {
        let clean = strip_angle_brackets(raw);
        if !clean.is_empty() && !candidate_iris.iter().any(|existing| existing == clean) {
            candidate_iris.push(clean.to_string());
        }
    };
    for iri in extra_taxon_iris {
        push_unique(iri);
    }
    for iri in qindex_rel(
        index,
        "https://webizen.au/catalog/se-australia-species",
        "hasSpecies",
    ) {
        push_unique(&iri);
    }
    for iri in qindex_rel(
        index,
        "https://webizen.au/catalog/place/se-australia-catchment",
        "hasSpecies",
    ) {
        push_unique(&iri);
    }
    let slug_pred = format!("{}slug", knowledge::REL);
    for (subj, pred) in index.index.keys() {
        if strip_angle_brackets(pred) == slug_pred {
            push_unique(subj);
        }
    }
    let mut entries = Vec::new();
    for taxon_iri in candidate_iris {
        if let Some(entry) = SpeciesCatalogEntry::from_quin_index(index, &taxon_iri) {
            if !entries
                .iter()
                .any(|e: &SpeciesCatalogEntry| e.slug.eq_ignore_ascii_case(&entry.slug))
            {
                entries.push(entry);
            }
        }
    }
    entries
}
