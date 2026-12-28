// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Species catalog entry types, cartridge hydration, and RDF display-name sanitization.

use super::guilds::{is_known_bioluminescent_fungus, BiosphereGuild};
#[cfg(target_arch = "wasm32")]
use super::q42_index::{qindex_number, qindex_pred_text, qindex_text, strip_angle_brackets};
#[cfg(target_arch = "wasm32")]
use crate::runtime::knowledge::QuinIndex;
use webizen_cartridge::CartridgeSpeciesSpec;

/// 64-byte deterministic phenotype descriptor when running pure-Rust host unit tests.
#[cfg(not(target_arch = "wasm32"))]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InstanceState64 {
    pub seed: u64,
    pub ontogenetic_age_norm: f32,
    pub height_scale: f32,
    pub site_vigor: f32,
    pub environmental_stress: [f32; 4],
    pub _reserved: [u32; 7],
}

#[cfg(not(target_arch = "wasm32"))]
const _: () = assert!(std::mem::size_of::<InstanceState64>() == 64);

#[cfg(not(target_arch = "wasm32"))]
impl InstanceState64 {
    pub const fn new(
        seed: u64,
        ontogenetic_age_norm: f32,
        height_scale: f32,
        site_vigor: f32,
        environmental_stress: [f32; 4],
    ) -> Self {
        Self {
            seed,
            ontogenetic_age_norm,
            height_scale,
            site_vigor,
            environmental_stress,
            _reserved: [0u32; 7],
        }
    }
}

/// Generic species catalog record hydrated from admitted `.q42` volumes (`species-catalog.q42`
/// and `se-australia-catchment.q42`) and mounted `webizen.cartridge/v1` manifests.
#[derive(Clone, Debug, PartialEq)]
pub struct SpeciesCatalogEntry {
    pub taxon_iri: String,
    pub slug: String,
    pub scientific_name: String,
    pub vernacular_name: String,
    pub kingdom: String,
    pub ecological_zone: String,
    pub catchment_zone: String,
    pub locomotion_class: String,
    pub custodial_country: String,
    pub mycorrhizal_type: String,
    pub rhizosphere_signaling: String,
    pub natural_sway_freq_hz: f32,
    pub url: String,
    pub remote_url: String,
    pub sha256: String,
    pub taxon_q42_url: String,
    pub field_emf_url: String,
    pub substrate_m64_url: Option<String>,
    pub call_qac_url: Option<String>,
    pub call_qac_remote_url: Option<String>,
    pub call_name: String,
    pub call_fundamental_hz: f32,
    pub aboveground_lod1_url: Option<String>,
    pub rhizosphere_url: Option<String>,
    pub lod0_url: Option<String>,
    pub intenteco_repo_url: String,
    pub hmc_package_url: String,
    pub biosphere_guild: Option<String>,
    pub bioluminescent: bool,
}

impl SpeciesCatalogEntry {
    /// Construct a [`SpeciesCatalogEntry`] from a mounted `webizen-cartridge` [`CartridgeSpeciesSpec`].
    pub fn from_cartridge_spec(spec: CartridgeSpeciesSpec) -> Self {
        let guild = BiosphereGuild::from_hint(
            &spec.kingdom,
            spec.biosphere_guild.as_deref(),
            &spec.slug,
        );
        let bioluminescent = guild == BiosphereGuild::FungiSporocarpMycelium
            && (is_known_bioluminescent_fungus(&spec.slug)
                || is_known_bioluminescent_fungus(&spec.scientific_name));
        let locomotion_class = if spec.locomotion_class.trim().is_empty() {
            if spec.kingdom.eq_ignore_ascii_case("fauna") {
                "terrestrial_fauna".into()
            } else {
                "sessile_flora".into()
            }
        } else {
            spec.locomotion_class
        };
        let intenteco_repo_url = if spec.intenteco_repo_url.trim().is_empty() {
            format!("https://github.com/intenteco/{}", spec.slug)
        } else {
            spec.intenteco_repo_url
        };
        let hmc_package_url = if spec.hmc_package_url.trim().is_empty() {
            format!("{intenteco_repo_url}/tree/main/dist")
        } else {
            spec.hmc_package_url
        };
        Self {
            taxon_iri: spec.taxon_iri,
            slug: spec.slug,
            scientific_name: clean_species_display_name(&spec.scientific_name),
            vernacular_name: clean_species_display_name(&spec.vernacular_name),
            kingdom: spec.kingdom,
            ecological_zone: spec.ecological_zone,
            catchment_zone: spec.catchment_zone,
            locomotion_class,
            custodial_country: spec.custodial_country,
            mycorrhizal_type: spec.mycorrhizal_type,
            rhizosphere_signaling: spec.rhizosphere_signaling,
            natural_sway_freq_hz: if spec.natural_sway_freq_hz > 0.0 {
                spec.natural_sway_freq_hz
            } else {
                0.65
            },
            url: spec.url,
            remote_url: spec.remote_url,
            sha256: spec.sha256,
            taxon_q42_url: spec.taxon_q42_url,
            field_emf_url: spec.field_emf_url,
            substrate_m64_url: spec.substrate_m64_url,
            call_qac_url: spec.call_qac_url,
            call_qac_remote_url: spec.call_qac_remote_url,
            call_name: spec.call_name,
            call_fundamental_hz: spec.call_fundamental_hz,
            aboveground_lod1_url: spec.aboveground_lod1_url.filter(|u| !is_dead_r2_host(u)),
            rhizosphere_url: spec.rhizosphere_url.filter(|u| !is_dead_r2_host(u)),
            lod0_url: spec.lod0_url.filter(|u| !is_dead_r2_host(u)),
            intenteco_repo_url,
            hmc_package_url,
            biosphere_guild: Some(guild.as_str().to_string()),
            bioluminescent,
        }
    }

    /// Enrich an admitted `catalog::SpeciesCatalogEntry` with Q42 ecological traits.
    #[cfg(target_arch = "wasm32")]
    pub fn from_catalog_entry(
        entry: &crate::runtime::catalog::SpeciesCatalogEntry,
        catchment_zone: &str,
        locomotion_class: &str,
        custodial_country: &str,
        call_qac_url: Option<&str>,
    ) -> Self {
        let guild = BiosphereGuild::from_hint(&entry.kingdom, None, &entry.slug);
        let bioluminescent = guild == BiosphereGuild::FungiSporocarpMycelium
            && (is_known_bioluminescent_fungus(&entry.slug)
                || is_known_bioluminescent_fungus(&entry.scientific_name));
        Self {
            taxon_iri: entry.taxon_iri.clone(),
            slug: entry.slug.clone(),
            scientific_name: clean_species_display_name(&entry.scientific_name),
            vernacular_name: clean_species_display_name(&entry.vernacular_name),
            kingdom: entry.kingdom.clone(),
            ecological_zone: entry.ecological_zone.clone(),
            catchment_zone: catchment_zone.to_string(),
            locomotion_class: locomotion_class.to_string(),
            custodial_country: custodial_country.to_string(),
            mycorrhizal_type: String::new(),
            rhizosphere_signaling: String::new(),
            natural_sway_freq_hz: 0.65,
            url: entry.url.clone(),
            remote_url: entry.remote_url.clone(),
            sha256: entry.sha256.clone(),
            taxon_q42_url: entry
                .sidecar_taxon_q42
                .as_ref()
                .map(|(u, _)| u.clone())
                .unwrap_or_else(|| format!("/intenteco/{}/dist/taxon.q42", entry.slug)),
            field_emf_url: entry
                .sidecar_field_emf
                .as_ref()
                .map(|(u, _)| u.clone())
                .unwrap_or_else(|| {
                    format!("/intenteco/{}/dist/{}-field.emf", entry.slug, entry.slug)
                }),
            substrate_m64_url: entry.sidecar_substrate_m64.as_ref().map(|(u, _)| u.clone()),
            call_qac_url: call_qac_url.map(str::to_string),
            call_qac_remote_url: call_qac_url.map(|_| {
                crate::runtime::federation::resolve_federated_asset_url(&format!(
                    "/intenteco/{}/dist/{}-call.qac",
                    entry.slug, entry.slug
                ))
            }),
            call_name: String::new(),
            call_fundamental_hz: 0.0,
            aboveground_lod1_url: entry
                .aboveground_lod1
                .as_ref()
                .map(|l| l.url.clone())
                .filter(|u| !is_dead_r2_host(u)),
            rhizosphere_url: entry
                .rhizosphere
                .as_ref()
                .map(|l| l.url.clone())
                .filter(|u| !is_dead_r2_host(u)),
            lod0_url: entry
                .lod0
                .as_ref()
                .map(|l| l.url.clone())
                .filter(|u| !is_dead_r2_host(u)),
            intenteco_repo_url: format!("https://github.com/intenteco/{}", entry.slug),
            hmc_package_url: format!("https://github.com/intenteco/{}/tree/main/dist", entry.slug),
            biosphere_guild: Some(guild.as_str().to_string()),
            bioluminescent,
        }
    }

    /// Hydrate a `SpeciesCatalogEntry` directly from the admitted Q42 `QuinIndex`,
    /// handling both bare IRIs and Turtle `<...>`-encoded IRIs from `synth_compile_q42`.
    #[cfg(target_arch = "wasm32")]
    pub fn from_quin_index(index: &QuinIndex, taxon_iri: &str) -> Option<Self> {
        let clean_iri = strip_angle_brackets(taxon_iri).to_string();
        let slug = qindex_text(index, &clean_iri, "slug")?;
        if slug.is_empty() {
            return None;
        }
        let scientific_name = qindex_pred_text(
            index,
            &clean_iri,
            "http://rs.tdwg.org/dwc/terms/scientificName",
        )
        .unwrap_or_else(|| slug.clone());
        let vernacular_name = qindex_pred_text(
            index,
            &clean_iri,
            "http://rs.tdwg.org/dwc/terms/vernacularName",
        )
        .or_else(|| {
            qindex_pred_text(
                index,
                &clean_iri,
                "http://www.w3.org/2000/01/rdf-schema#label",
            )
        })
        .unwrap_or_else(|| slug.clone());
        let custodial_country = qindex_text(index, &clean_iri, "custodialCountry")
            .or_else(|| {
                qindex_pred_text(
                    index,
                    &clean_iri,
                    "https://localcontexts.org/ontology/tk-bc.ttl#custodial_country",
                )
            })
            .unwrap_or_else(|| {
                "SE Australian Country (custodial attribution in taxon.q42)".into()
            });
        let intenteco_repo_url = qindex_text(index, &clean_iri, "intentecoRepo")
            .unwrap_or_else(|| format!("https://github.com/intenteco/{slug}"));
        let kingdom = qindex_text(index, &clean_iri, "kingdom").unwrap_or_else(|| "flora".into());
        let ecological_zone = qindex_text(index, &clean_iri, "ecologicalZone").unwrap_or_default();
        let catchment_zone = qindex_text(index, &clean_iri, "catchmentZone")
            .unwrap_or_else(|| ecological_zone.clone());
        let call_qac_url = qindex_text(index, &clean_iri, "sidecarCallQac")
            .or_else(|| qindex_text(index, &clean_iri, "callQacUrl"));
        let call_qac_remote_url = qindex_text(index, &clean_iri, "sidecarCallQacRemote").or_else(
            || {
                call_qac_url.as_ref().map(|_| {
                    crate::runtime::federation::resolve_federated_asset_url(&format!(
                        "/intenteco/{slug}/dist/{slug}-call.qac"
                    ))
                })
            },
        );
        let raw_guild = qindex_text(index, &clean_iri, "biosphereGuild");
        let guild = BiosphereGuild::from_hint(&kingdom, raw_guild.as_deref(), &slug);
        let bioluminescent = guild == BiosphereGuild::FungiSporocarpMycelium
            && (is_known_bioluminescent_fungus(&slug)
                || is_known_bioluminescent_fungus(&scientific_name));
        Some(Self {
            taxon_iri: clean_iri.clone(),
            slug: slug.clone(),
            scientific_name: clean_species_display_name(&scientific_name),
            vernacular_name: clean_species_display_name(&vernacular_name),
            kingdom: kingdom.clone(),
            ecological_zone,
            catchment_zone,
            locomotion_class: qindex_text(index, &clean_iri, "locomotionClass").unwrap_or_else(
                || {
                    if kingdom.eq_ignore_ascii_case("fauna") {
                        "terrestrial_fauna".into()
                    } else {
                        "sessile_flora".into()
                    }
                },
            ),
            custodial_country,
            mycorrhizal_type: qindex_text(index, &clean_iri, "mycorrhizalType").unwrap_or_default(),
            rhizosphere_signaling: qindex_text(index, &clean_iri, "rhizosphereSignaling")
                .unwrap_or_default(),
            natural_sway_freq_hz: qindex_number(index, &clean_iri, "naturalSwayFreqHz")
                .unwrap_or(0.65) as f32,
            url: qindex_text(index, &clean_iri, "canonicalUrl")
                .unwrap_or_else(|| format!("/intenteco/{slug}/dist/{slug}.10d")),
            remote_url: qindex_text(index, &clean_iri, "canonicalRemoteUrl")
                .filter(|u| !is_dead_r2_host(u))
                .unwrap_or_else(|| {
                    crate::runtime::federation::resolve_federated_asset_url(&format!(
                        "/intenteco/{slug}/dist/{slug}.10d"
                    ))
                }),
            sha256: qindex_text(index, &clean_iri, "canonicalSha256").unwrap_or_default(),
            taxon_q42_url: qindex_text(index, &clean_iri, "sidecarTaxonQ42")
                .unwrap_or_else(|| format!("/intenteco/{slug}/dist/taxon.q42")),
            field_emf_url: qindex_text(index, &clean_iri, "sidecarFieldEmf")
                .unwrap_or_else(|| format!("/intenteco/{slug}/dist/{slug}-field.emf")),
            substrate_m64_url: qindex_text(index, &clean_iri, "sidecarSubstrateM64"),
            call_qac_url,
            call_qac_remote_url,
            call_name: qindex_text(index, &clean_iri, "callName").unwrap_or_default(),
            call_fundamental_hz: qindex_number(index, &clean_iri, "callFundamentalHz")
                .unwrap_or(0.0) as f32,
            aboveground_lod1_url: qindex_text(index, &clean_iri, "abovegroundLod1Url")
                .filter(|u| !is_dead_r2_host(u)),
            rhizosphere_url: qindex_text(index, &clean_iri, "rhizosphereUrl")
                .filter(|u| !is_dead_r2_host(u)),
            lod0_url: qindex_text(index, &clean_iri, "lod0Url").filter(|u| !is_dead_r2_host(u)),
            hmc_package_url: format!("{intenteco_repo_url}/tree/main/dist"),
            intenteco_repo_url,
            biosphere_guild: Some(guild.as_str().to_string()),
            bioluminescent,
        })
    }
}

fn is_dead_r2_host(url: &str) -> bool {
    url.to_ascii_lowercase().contains("r2.intenteco.org")
}

/// Strip RDF quotes, datatype suffixes, and trailing language tags such as `@en` or `@en-AU`
/// (handling both quoted `"Name"@en-AU` and unquoted `Name@en-AU` values).
pub fn clean_species_display_name(raw: &str) -> String {
    let mut s = raw.trim();
    if let Some(idx) = s.rfind("\"@") {
        s = &s[..idx + 1];
    } else if let Some(idx) = s.rfind("\"^^") {
        s = &s[..idx + 1];
    }
    let unquoted = if s.starts_with('"') && s.ends_with('"') && s.len() >= 2 {
        &s[1..s.len() - 1]
    } else {
        s
    };
    let trimmed = unquoted.trim();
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
            return trimmed[..at_idx].trim_end().to_string();
        }
    }
    trimmed.to_string()
}

/// Deduplicate repeated Custodial Country segments and expand raw Local Contexts
/// tokens (`TK_Notice_Open_To_Collaborate`, `BC_Notice_Biocultural_Provenance`)
/// into clean human-readable labels.
pub fn format_custodial_country(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "SE Australian Country (custodial attribution in taxon.q42)".to_string();
    }
    let (sep, joiner) = if trimmed.contains(';') {
        (';', "; ")
    } else if trimmed.contains(',') {
        (',', ", ")
    } else {
        (';', "; ")
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for part in trimmed.split(sep) {
        let cleaned = clean_species_display_name(part)
            .replace(
                "TK_Notice_Open_To_Collaborate",
                "Traditional Knowledge Notice: Open to Collaborate",
            )
            .replace(
                "BC_Notice_Biocultural_Provenance",
                "Biocultural Provenance Notice",
            );
        let cleaned = cleaned.trim();
        if cleaned.is_empty() {
            continue;
        }
        if seen.insert(cleaned.to_ascii_lowercase()) {
            out.push(cleaned.to_string());
        }
    }
    if out.is_empty() {
        "SE Australian Country (custodial attribution in taxon.q42)".to_string()
    } else {
        out.join(joiner)
    }
}

/// Hydrate supplemental riparian and multi-kingdom Field Guide entries dynamically
/// from mounted `webizen.cartridge/v1` manifests (`crate::runtime::cartridge_all_species()`).
/// Returns `Vec::new()` when no cartridge is mounted (e.g. non-WASM unit tests).
pub fn supplemental_riparian_field_guide_entries() -> Vec<SpeciesCatalogEntry> {
    #[cfg(target_arch = "wasm32")]
    {
        crate::runtime::cartridge_all_species()
            .into_iter()
            .map(SpeciesCatalogEntry::from_cartridge_spec)
            .collect()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        Vec::new()
    }
}

/// Merge `incoming` species entries into `entries` without duplicating `slug`.
pub fn merge_species_entries(
    entries: &mut Vec<SpeciesCatalogEntry>,
    incoming: Vec<SpeciesCatalogEntry>,
) {
    for extra in incoming {
        if !entries
            .iter()
            .any(|existing| existing.slug.eq_ignore_ascii_case(&extra.slug))
        {
            entries.push(extra);
        }
    }
}

/// Append all species from mounted cartridges into a Field Guide entry list
/// when not already hydrated from an admitted `.q42` catalog volume.
pub fn merge_supplemental_riparian_entries(entries: &mut Vec<SpeciesCatalogEntry>) {
    merge_species_entries(entries, supplemental_riparian_field_guide_entries());
}
