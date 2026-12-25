//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::knowledge::QuinIndex;

pub(super) const RDF_NS: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const RDFS_NS: &str = "http://www.w3.org/2000/01/rdf-schema#";
const DCT_NS: &str = "http://purl.org/dc/terms/";
const QUDT_NS: &str = "http://qudt.org/schema/qudt/";
const UNIT_NS: &str = "http://qudt.org/vocab/unit/";
pub(super) const MADE_NS: &str = "urn:qualia:made:";
const Q42_NS: &str = "urn:qualia:ontology:";
const KIT_NS: &str = "urn:qualia:design:community-grounds-kit:";
pub(super) const CIVICS_NS: &str = "https://civics.au/ns/grounds#";
const DWC_NS: &str = "http://rs.tdwg.org/dwc/terms/";

pub(super) fn strip_angle_brackets(raw: &str) -> &str {
    let t = raw.trim();
    t.strip_prefix('<')
        .and_then(|s| s.strip_suffix('>'))
        .unwrap_or(t)
}

pub(super) fn unquote_rdf_literal(raw: &str) -> String {
    let t = raw.trim();
    if let Some(stripped) = t.strip_prefix('"') {
        // Handle "value"@lang, "value"^^xsd:type, or "value"^^<...> with escaped quotes.
        let mut out = String::with_capacity(stripped.len());
        let mut escaped = false;
        for ch in stripped.chars() {
            if escaped {
                match ch {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    _ => out.push(ch),
                }
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                return out;
            } else {
                out.push(ch);
            }
        }
    }
    strip_angle_brackets(t).to_string()
}

pub(super) fn parse_rdf_f64(raw: &str) -> Option<f64> {
    let text = unquote_rdf_literal(raw);
    let n = text.trim().parse::<f64>().ok()?;
    n.is_finite().then_some(n)
}

pub(super) fn parse_rdf_i64(raw: &str) -> Option<i64> {
    let text = unquote_rdf_literal(raw);
    if let Ok(i) = text.trim().parse::<i64>() {
        return Some(i);
    }
    let f = text.trim().parse::<f64>().ok()?;
    if f.is_finite() && f.fract() == 0.0 && f >= i64::MIN as f64 && f <= i64::MAX as f64 {
        Some(f as i64)
    } else {
        None
    }
}

pub(super) fn expand_known_curie_or_iri(raw: &str) -> String {
    let s = strip_angle_brackets(raw);
    if s == "a" {
        return format!("{RDF_NS}type");
    }
    for (prefix, ns) in [
        ("rdf:", RDF_NS),
        ("rdfs:", RDFS_NS),
        ("dct:", DCT_NS),
        ("qudt:", QUDT_NS),
        ("unit:", UNIT_NS),
        ("made:", MADE_NS),
        ("q42:", Q42_NS),
        ("kit:", KIT_NS),
        ("civics:", CIVICS_NS),
        ("dwc:", DWC_NS),
    ] {
        if let Some(local) = s.strip_prefix(prefix) {
            return format!("{ns}{local}");
        }
    }
    s.to_string()
}

fn terms_equivalent(a: &str, b: &str) -> bool {
    let sa = strip_angle_brackets(a);
    let sb = strip_angle_brackets(b);
    if sa == sb {
        return true;
    }
    expand_known_curie_or_iri(sa) == expand_known_curie_or_iri(sb)
}

pub(super) fn predicate_matches(pred_raw: &str, aliases: &[&str]) -> bool {
    let p_clean = strip_angle_brackets(pred_raw);
    let p_expanded = expand_known_curie_or_iri(p_clean);
    aliases.iter().any(|alias| {
        let a_clean = strip_angle_brackets(alias);
        p_clean == a_clean || p_expanded == expand_known_curie_or_iri(a_clean)
    })
}

pub(super) fn subject_matches(subj_raw: &str, target: &str) -> bool {
    if terms_equivalent(subj_raw, target) {
        return true;
    }
    // Also allow compact `design:rev1` to match `<urn:qualia:design:<slug>:rev1>` if one side is a CURIE.
    let a = strip_angle_brackets(subj_raw);
    let b = strip_angle_brackets(target);
    if let Some(local_a) = a.strip_prefix("design:") {
        if b.starts_with("urn:qualia:design:") && b.ends_with(&format!(":{local_a}")) {
            return true;
        }
    }
    if let Some(local_b) = b.strip_prefix("design:") {
        if a.starts_with("urn:qualia:design:") && a.ends_with(&format!(":{local_b}")) {
            return true;
        }
    }
    false
}

pub(super) fn quin_objects(
    index: &QuinIndex,
    subject: &str,
    predicate_aliases: &[&str],
) -> Vec<String> {
    let mut out = Vec::new();
    for ((s, p), objs) in &index.index {
        if subject_matches(s, subject) && predicate_matches(p, predicate_aliases) {
            out.extend(objs.iter().cloned());
        }
    }
    out
}

pub(super) fn quin_first_text(
    index: &QuinIndex,
    subject: &str,
    predicate_aliases: &[&str],
) -> Option<String> {
    quin_objects(index, subject, predicate_aliases)
        .into_iter()
        .map(|o| unquote_rdf_literal(&o))
        .find(|s| !s.is_empty())
}

pub(super) fn quin_first_f64(
    index: &QuinIndex,
    subject: &str,
    predicate_aliases: &[&str],
) -> Option<f64> {
    quin_objects(index, subject, predicate_aliases)
        .into_iter()
        .find_map(|o| parse_rdf_f64(&o))
}

pub(super) fn quin_first_u32(
    index: &QuinIndex,
    subject: &str,
    predicate_aliases: &[&str],
) -> Option<u32> {
    quin_objects(index, subject, predicate_aliases)
        .into_iter()
        .find_map(|o| parse_rdf_i64(&o))
        .and_then(|v| u32::try_from(v).ok())
}

pub(super) fn local_slug_from_iri(raw: &str) -> Option<String> {
    let s = strip_angle_brackets(raw);
    if let Some(rest) = s.strip_prefix("did:q42:design:") {
        return Some(rest.replace('_', "-"));
    }
    if let Some(rest) = s.strip_prefix("urn:qualia:design:") {
        let slug = rest.split(':').next().unwrap_or(rest).trim();
        if !slug.is_empty() {
            return Some(slug.to_string());
        }
    }
    None
}
