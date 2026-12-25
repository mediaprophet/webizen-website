//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Turtle-aware Q42 lexicon query helpers and species/terrain catalog extraction.

use super::super::catalog::{SpeciesCatalogEntry, SpeciesLodAsset};
use super::super::knowledge::QuinIndex;
use super::cache::canonicalize_catalog_asset_path;
use super::species_lod::CatchmentTerrainSpec;

/// Strip optional `<...>` angle brackets from Turtle/N-Triples IRIs stored in
/// `synth_compile_q42` Q42 lexicons (e.g. `se-australia-catchment.q42`,
/// `species-catalog.q42`).
pub fn strip_angle_brackets(s: &str) -> &str {
    s.trim()
        .strip_prefix('<')
        .and_then(|rest| rest.strip_suffix('>'))
        .unwrap_or(s.trim())
}

/// Unquote an RDF literal stored in a Q42 lexicon, stripping optional surrounding
/// quotes, `@lang` tags, and `^^<datatype>` suffixes (e.g. `"River Red Gum"@en`,
/// `"-0.004673"^^<http://www.w3.org/2001/XMLSchema#decimal>`).
pub fn unquote_rdf_literal(raw: &str) -> String {
    let trimmed = raw.trim();
    let core = if let Some(rest) = trimmed.strip_prefix('"') {
        if let Some(end_quote) = rest.rfind('"') {
            &rest[..end_quote]
        } else {
            rest
        }
    } else {
        strip_angle_brackets(trimmed)
    };
    core.replace("\\\"", "\"").replace("\\\\", "\\")
}

/// Query `(subject, full_predicate_iri)` against `QuinIndex`, matching both bare
/// IRIs (from `catalog.q42`) and `<...>` Turtle-encoded IRIs (from
/// `se-australia-catchment.q42` and `species-catalog.q42`).
fn qindex_many_pred(index: &QuinIndex, subject: &str, pred_iri: &str) -> Vec<String> {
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
    let pred_iri = format!("{}{rel_name}", super::super::knowledge::REL);
    qindex_many_pred(index, subject, &pred_iri)
}

pub(super) fn qindex_text(index: &QuinIndex, subject: &str, rel_name: &str) -> Option<String> {
    qindex_rel(index, subject, rel_name)
        .into_iter()
        .next()
        .map(|v| unquote_rdf_literal(&v))
}

pub(super) fn qindex_pred_text(
    index: &QuinIndex,
    subject: &str,
    pred_iri: &str,
) -> Option<String> {
    qindex_many_pred(index, subject, pred_iri)
        .into_iter()
        .next()
        .map(|v| unquote_rdf_literal(&v))
}

pub(super) fn qindex_number(index: &QuinIndex, subject: &str, rel_name: &str) -> Option<f64> {
    qindex_text(index, subject, rel_name).and_then(|s| s.parse::<f64>().ok())
}

pub(super) fn qindex_u64(index: &QuinIndex, subject: &str, rel_name: &str) -> Option<u64> {
    qindex_text(index, subject, rel_name).and_then(|s| s.parse::<u64>().ok())
}

fn parse_species_lod_from_qindex(index: &QuinIndex, lod_iri: &str) -> Option<SpeciesLodAsset> {
    let url = canonicalize_catalog_asset_path(&qindex_text(index, lod_iri, "url")?);
    let sha256 = qindex_text(index, lod_iri, "sha256")?;
    if url.is_empty() || !super::super::admission::is_valid_sha256_hex(&sha256) {
        return None;
    }
    let tier = qindex_text(index, lod_iri, "tier").unwrap_or_else(|| "lod1".into());
    let distance_band = qindex_text(index, lod_iri, "distanceBand").unwrap_or_default();
    let remote_url = qindex_text(index, lod_iri, "remoteUrl").unwrap_or_default();
    let bytes = qindex_u64(index, lod_iri, "bytes").unwrap_or(0);
    let triangles = qindex_u64(index, lod_iri, "triangles").unwrap_or(0);
    let vertices = qindex_u64(index, lod_iri, "vertices").unwrap_or(0);
    let aabb = match (
        qindex_number(index, lod_iri, "aabbMinX"),
        qindex_number(index, lod_iri, "aabbMinY"),
        qindex_number(index, lod_iri, "aabbMinZ"),
        qindex_number(index, lod_iri, "aabbMaxX"),
        qindex_number(index, lod_iri, "aabbMaxY"),
        qindex_number(index, lod_iri, "aabbMaxZ"),
    ) {
        (Some(x0), Some(y0), Some(z0), Some(x1), Some(y1), Some(z1)) => {
            Some(super::super::catalog::Aabb {
                min: [x0 as f32, y0 as f32, z0 as f32],
                max: [x1 as f32, y1 as f32, z1 as f32],
            })
        }
        _ => None,
    };
    Some(SpeciesLodAsset {
        tier,
        distance_band,
        url,
        remote_url,
        sha256,
        bytes,
        triangles,
        vertices,
        aabb,
    })
}

/// Parse `species-catalog.q42` (`webizen.species-catalog/v1`) entries directly from
/// `QuinIndex`, handling Turtle `<iri>` and `"literal"^^<xsd:...>` lexicon encoding.
pub(super) fn parse_species_catalog_from_index(index: &QuinIndex) -> Vec<SpeciesCatalogEntry> {
    let mut taxon_iris = Vec::new();
    let mut push_unique = |raw: &str| {
        let clean = strip_angle_brackets(raw);
        if !clean.is_empty() && !taxon_iris.iter().any(|existing| existing == clean) {
            taxon_iris.push(clean.to_string());
        }
    };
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
    let slug_pred = format!("{}slug", super::super::knowledge::REL);
    for (subj, pred) in index.index.keys() {
        if strip_angle_brackets(pred) == slug_pred {
            let clean_s = strip_angle_brackets(subj);
            if clean_s.starts_with("did:q42:taxon:")
                || qindex_text(index, clean_s, "canonicalUrl").is_some()
                || !qindex_rel(index, clean_s, "hasLod").is_empty()
            {
                push_unique(clean_s);
            }
        }
    }
    let mut out = Vec::new();
    for taxon_iri in taxon_iris {
        let Some(slug) = qindex_text(index, &taxon_iri, "slug") else {
            continue;
        };
        if slug.is_empty() || out.iter().any(|e: &SpeciesCatalogEntry| e.slug == slug) {
            continue;
        }
        let scientific_name =
            qindex_pred_text(index, &taxon_iri, "http://rs.tdwg.org/dwc/terms/scientificName")
                .unwrap_or_else(|| slug.clone());
        let vernacular_name =
            qindex_pred_text(index, &taxon_iri, "http://rs.tdwg.org/dwc/terms/vernacularName")
                .or_else(|| {
                    qindex_pred_text(
                        index,
                        &taxon_iri,
                        "http://www.w3.org/2000/01/rdf-schema#label",
                    )
                })
                .unwrap_or_else(|| slug.clone());
        let kingdom = qindex_text(index, &taxon_iri, "kingdom").unwrap_or_else(|| "flora".into());
        let ecological_zone = qindex_text(index, &taxon_iri, "ecologicalZone").unwrap_or_default();
        let url = canonicalize_catalog_asset_path(
            &qindex_text(index, &taxon_iri, "canonicalUrl").unwrap_or_default(),
        );
        let remote_url = qindex_text(index, &taxon_iri, "canonicalRemoteUrl").unwrap_or_default();
        let sha256 = qindex_text(index, &taxon_iri, "canonicalSha256").unwrap_or_default();
        let bytes = qindex_u64(index, &taxon_iri, "canonicalBytes").unwrap_or(0);
        let triangles = qindex_u64(index, &taxon_iri, "canonicalTriangles").unwrap_or(0);
        let vertices = qindex_u64(index, &taxon_iri, "canonicalVertices").unwrap_or(0);
        let aabb = match (
            qindex_number(index, &taxon_iri, "aabbMinX"),
            qindex_number(index, &taxon_iri, "aabbMinY"),
            qindex_number(index, &taxon_iri, "aabbMinZ"),
            qindex_number(index, &taxon_iri, "aabbMaxX"),
            qindex_number(index, &taxon_iri, "aabbMaxY"),
            qindex_number(index, &taxon_iri, "aabbMaxZ"),
        ) {
            (Some(x0), Some(y0), Some(z0), Some(x1), Some(y1), Some(z1)) => {
                Some(super::super::catalog::Aabb {
                    min: [x0 as f32, y0 as f32, z0 as f32],
                    max: [x1 as f32, y1 as f32, z1 as f32],
                })
            }
            _ => None,
        };
        let sidecar_taxon_q42 = qindex_text(index, &taxon_iri, "sidecarTaxonQ42").map(|u| {
            let s = qindex_text(index, &taxon_iri, "sidecarTaxonQ42Sha256").unwrap_or_default();
            (u, s)
        });
        let sidecar_field_emf = qindex_text(index, &taxon_iri, "sidecarFieldEmf").map(|u| {
            let s = qindex_text(index, &taxon_iri, "sidecarFieldEmfSha256").unwrap_or_default();
            (u, s)
        });
        let sidecar_substrate_m64 =
            qindex_text(index, &taxon_iri, "sidecarSubstrateM64").map(|u| {
                let s =
                    qindex_text(index, &taxon_iri, "sidecarSubstrateM64Sha256").unwrap_or_default();
                (u, s)
            });

        let mut lod0 = None;
        let mut lod1 = None;
        let mut lod2 = None;
        let mut aboveground_lod1 = None;
        let mut rhizosphere = None;
        for lod_iri in qindex_rel(index, &taxon_iri, "hasLod") {
            if let Some(lod) = parse_species_lod_from_qindex(index, &lod_iri) {
                match lod.tier.as_str() {
                    "lod0" => lod0 = Some(lod),
                    "lod1" => lod1 = Some(lod),
                    "lod2" => lod2 = Some(lod),
                    "aboveground_lod1" => aboveground_lod1 = Some(lod),
                    "rhizosphere" => rhizosphere = Some(lod),
                    _ => {}
                }
            }
        }
        out.push(SpeciesCatalogEntry {
            taxon_iri,
            slug,
            scientific_name,
            vernacular_name,
            kingdom,
            ecological_zone,
            url,
            remote_url,
            sha256,
            bytes,
            triangles,
            vertices,
            aabb,
            sidecar_taxon_q42,
            sidecar_field_emf,
            sidecar_substrate_m64,
            lod0,
            lod1,
            lod2,
            aboveground_lod1,
            rhizosphere,
        });
    }
    out.sort_by(|a, b| a.slug.cmp(&b.slug));
    out
}

pub(super) fn parse_catchment_terrain_spec(index: &QuinIndex) -> CatchmentTerrainSpec {
    let mut spec = CatchmentTerrainSpec::default();
    let place_iri = "https://webizen.au/catalog/place/se-australia-catchment";
    if let Some(u) = qindex_text(index, place_iri, "terrainLod0Url") {
        if !u.is_empty() {
            spec.lod0_url = u;
        }
    }
    if let Some(s) = qindex_text(index, place_iri, "terrainLod0Sha256") {
        if super::super::admission::is_valid_sha256_hex(&s) {
            spec.lod0_sha256 = s;
        }
    }
    if let Some(u) = qindex_text(index, place_iri, "terrainLod1Url") {
        if !u.is_empty() {
            spec.lod1_url = u;
        }
    }
    if let Some(s) = qindex_text(index, place_iri, "terrainLod1Sha256") {
        if super::super::admission::is_valid_sha256_hex(&s) {
            spec.lod1_sha256 = s;
        }
    }
    if let Some(u) = qindex_text(index, place_iri, "waterUrl") {
        if !u.is_empty() {
            spec.water_url = u;
        }
    }
    if let Some(s) = qindex_text(index, place_iri, "waterSha256") {
        if super::super::admission::is_valid_sha256_hex(&s) {
            spec.water_sha256 = s;
        }
    }
    spec
}
