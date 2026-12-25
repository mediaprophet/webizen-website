//! Species catalog (`webizen.species-catalog/v1`) extraction from `QuinIndex`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::knowledge::QuinIndex;
use super::types::{Aabb, SpeciesCatalogEntry, SpeciesLodAsset};

const SPECIES_CATALOG_SCHEMA: &str = "webizen.species-catalog/v1";
const DWC_SCIENTIFIC_NAME: &str = "http://rs.tdwg.org/dwc/terms/scientificName";
const DWC_VERNACULAR_NAME: &str = "http://rs.tdwg.org/dwc/terms/vernacularName";
const RDFS_LABEL: &str = "http://www.w3.org/2000/01/rdf-schema#label";

fn strip_trailing_rdf_lang_tag(s: &str) -> &str {
    let trimmed = s.trim();
    if let Some(at_idx) = trimmed.rfind('@') {
        let tag = &trimmed[at_idx + 1..];
        let is_lang_tag = !tag.is_empty()
            && tag.len() <= 12
            && tag.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-')
            && (tag.eq_ignore_ascii_case("en")
                || tag.eq_ignore_ascii_case("en-au")
                || tag.eq_ignore_ascii_case("en-gb")
                || tag.eq_ignore_ascii_case("en-us")
                || tag.eq_ignore_ascii_case("la")
                || tag
                    .get(..3)
                    .map(|p| p.eq_ignore_ascii_case("en-"))
                    .unwrap_or(false));
        if is_lang_tag {
            return trimmed[..at_idx].trim_end();
        }
    }
    trimmed
}

fn is_dead_r2_host(url: &str) -> bool {
    url.to_ascii_lowercase().contains("r2.intenteco.org")
}

fn strip_rdf_literal(raw: &str) -> String {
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
        without_lang.to_string()
    };
    strip_trailing_rdf_lang_tag(&unquoted).to_string()
}

fn first_pred_text(index: &QuinIndex, subject: &str, pred: &str) -> Option<String> {
    index
        .many(subject, pred)
        .into_iter()
        .next()
        .map(|v| strip_rdf_literal(&v))
}

fn optional_aabb(index: &QuinIndex, uri: &str) -> Option<Aabb> {
    if index.rel(uri, "aabbMinX").len() == 1 {
        let min = index.f32x3(uri, "aabbMin").ok()?;
        let max = index.f32x3(uri, "aabbMax").ok()?;
        Some(Aabb { min, max })
    } else {
        None
    }
}

fn species_lod_from_index(index: &QuinIndex, uri: &str) -> Option<SpeciesLodAsset> {
    let tier = index.text(uri, "tier").ok()?;
    let url = index.text(uri, "url").ok()?;
    if is_dead_r2_host(&url) {
        return None;
    }
    let sha256 = index.text(uri, "sha256").ok()?;
    let remote_url = index
        .text(uri, "remoteUrl")
        .ok()
        .filter(|u| !is_dead_r2_host(u))
        .unwrap_or_default();
    Some(SpeciesLodAsset {
        tier,
        distance_band: index.text(uri, "distanceBand").unwrap_or_default(),
        url,
        remote_url,
        sha256,
        bytes: index.u64(uri, "bytes").unwrap_or(0),
        triangles: index.u64(uri, "triangles").unwrap_or(0),
        vertices: index.u64(uri, "vertices").unwrap_or(0),
        aabb: optional_aabb(index, uri),
    })
}

fn optional_sidecar(
    index: &QuinIndex,
    uri: &str,
    url_pred: &str,
    sha_pred: &str,
) -> Option<(String, String)> {
    let url = index.text(uri, url_pred).ok()?;
    let sha = index.text(uri, sha_pred).ok()?;
    Some((url, sha))
}

fn species_entry_from_index(index: &QuinIndex, taxon_iri: &str) -> Option<SpeciesCatalogEntry> {
    let slug = index.text(taxon_iri, "slug").ok()?;
    let url = index.text(taxon_iri, "canonicalUrl").ok()?;
    let sha256 = index.text(taxon_iri, "canonicalSha256").ok()?;
    let scientific_name = first_pred_text(index, taxon_iri, DWC_SCIENTIFIC_NAME).unwrap_or_default();
    let vernacular_name = first_pred_text(index, taxon_iri, DWC_VERNACULAR_NAME)
        .or_else(|| first_pred_text(index, taxon_iri, RDFS_LABEL))
        .unwrap_or_else(|| slug.clone());

    let mut lod0 = None;
    let mut lod1 = None;
    let mut lod2 = None;
    let mut aboveground_lod1 = None;
    let mut rhizosphere = None;
    for lod_iri in index.rel(taxon_iri, "hasLod") {
        let Some(lod) = species_lod_from_index(index, &lod_iri) else {
            continue;
        };
        match lod.tier.as_str() {
            "lod0" => lod0 = Some(lod),
            "lod1" => lod1 = Some(lod),
            "lod2" => lod2 = Some(lod),
            "aboveground_lod1" => aboveground_lod1 = Some(lod),
            "rhizosphere" => rhizosphere = Some(lod),
            _ => {}
        }
    }

    Some(SpeciesCatalogEntry {
        taxon_iri: taxon_iri.to_string(),
        slug,
        scientific_name,
        vernacular_name,
        kingdom: index.text(taxon_iri, "kingdom").unwrap_or_default(),
        ecological_zone: index.text(taxon_iri, "ecologicalZone").unwrap_or_default(),
        url,
        remote_url: index
            .text(taxon_iri, "canonicalRemoteUrl")
            .ok()
            .filter(|u| !is_dead_r2_host(u))
            .unwrap_or_default(),
        sha256,
        bytes: index.u64(taxon_iri, "canonicalBytes").unwrap_or(0),
        triangles: index.u64(taxon_iri, "canonicalTriangles").unwrap_or(0),
        vertices: index.u64(taxon_iri, "canonicalVertices").unwrap_or(0),
        aabb: optional_aabb(index, taxon_iri),
        sidecar_taxon_q42: optional_sidecar(
            index,
            taxon_iri,
            "sidecarTaxonQ42",
            "sidecarTaxonQ42Sha256",
        ),
        sidecar_field_emf: optional_sidecar(
            index,
            taxon_iri,
            "sidecarFieldEmf",
            "sidecarFieldEmfSha256",
        ),
        sidecar_substrate_m64: optional_sidecar(
            index,
            taxon_iri,
            "sidecarSubstrateM64",
            "sidecarSubstrateM64Sha256",
        ),
        lod0,
        lod1,
        lod2,
        aboveground_lod1,
        rhizosphere,
    })
}

/// Parse optional `species-catalog.q42` (`webizen.species-catalog/v1`) entries if admitted
/// into the graph. Returns an empty `Vec` when no species catalog is present so existing
/// woodland `Catalog::from_host` callers and tests remain unaffected.
pub fn species_from_index(index: &QuinIndex) -> Vec<SpeciesCatalogEntry> {
    let Ok(pack) = index.subject_of_schema(SPECIES_CATALOG_SCHEMA) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for taxon_iri in index.rel(&pack, "hasSpecies") {
        if let Some(entry) = species_entry_from_index(index, &taxon_iri) {
            out.push(entry);
        }
    }
    out.sort_by(|a, b| a.slug.cmp(&b.slug));
    out
}
