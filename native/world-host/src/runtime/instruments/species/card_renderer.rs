//! Q42 SPARQL Species Inspection Card & Field Guide Drawer HTML builders
//! with full 11-guild multi-kingdom biosphere badges and XSS-safe escaping.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::entry::{clean_species_display_name, format_custodial_country, SpeciesCatalogEntry};
#[cfg(not(target_arch = "wasm32"))]
use super::entry::InstanceState64;
use super::fauna_fsm::LocomotionClass;
use super::guilds::{
    guild_chlorophyll_status, guild_display_label, guild_finish_summary, guild_kinematics_summary,
    guild_symbiosis_readout, is_entry_bioluminescent, is_non_fauna_kingdom, resolve_biosphere_guild,
    BiosphereGuild,
};
use super::rhizosphere_lens::{
    compute_rhizosphere_layers, format_rhizosphere_emf_readout, RhizosphereLensState,
};
use super::tour_atmosphere::FieldGuideDiscovery;
use super::vocalization::compute_spatial_attenuation;
#[cfg(target_arch = "wasm32")]
use crate::runtime::instances::InstanceState64;
use std::fmt::Write as _;

fn escape_html(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Build an accessible, HTML-escaped Q42 SPARQL Species Inspection Card for any
/// flora, fungi, lichen, bryophyte, kelp, or fauna [`SpeciesCatalogEntry`] and [`InstanceState64`].
pub fn render_species_card_html(
    entry: &SpeciesCatalogEntry,
    state64: &InstanceState64,
) -> String {
    render_species_card_html_with_lens(entry, state64, &RhizosphereLensState::default(), 12.0)
}

/// Build a Species Inspection Card reflecting a live [`RhizosphereLensState`],
/// 11-guild multi-kingdom biosphere metadata, and camera distance.
pub fn render_species_card_html_with_lens(
    entry: &SpeciesCatalogEntry,
    state64: &InstanceState64,
    lens: &RhizosphereLensState,
    distance_m: f32,
) -> String {
    let common = escape_html(&clean_species_display_name(&entry.vernacular_name));
    let sci = escape_html(&clean_species_display_name(&entry.scientific_name));
    let did = escape_html(&entry.taxon_iri);
    let country = escape_html(&format_custodial_country(&entry.custodial_country));
    let zone = escape_html(&entry.ecological_zone);
    let catchment_zone = escape_html(&entry.catchment_zone);
    let repo_url = escape_html(&entry.intenteco_repo_url);
    let q42_url = escape_html(&resolve_intenteco_public_href(&entry.taxon_q42_url));
    let hmc_url = escape_html(&entry.hmc_package_url);
    let canonical_url = escape_html(&resolve_intenteco_public_href(&entry.url));
    let emf_url = escape_html(&resolve_intenteco_public_href(&entry.field_emf_url));
    let is_sessile = is_non_fauna_kingdom(&entry.kingdom);
    let guild = resolve_biosphere_guild(entry);
    let guild_attr = if is_sessile {
        guild.as_str()
    } else {
        LocomotionClass::from_str(&entry.locomotion_class)
            .map(|l| l.as_str())
            .unwrap_or("fauna")
    };

    let mut html = String::with_capacity(2560);
    let _ = write!(
        html,
        "<article class=\"species-card\" data-species-slug=\"{}\" data-kingdom=\"{}\" data-biosphere-guild=\"{}\">",
        escape_html(&entry.slug),
        escape_html(&entry.kingdom),
        escape_html(guild_attr),
    );
    let _ = write!(
        html,
        "<header class=\"species-card-head\"><h3>{common}</h3><p class=\"species-scientific\"><em>{sci}</em></p><p class=\"species-did\"><code>{did}</code></p>",
    );

    if is_sessile {
        let guild_label = escape_html(guild_display_label(guild));
        let chl_badge = escape_html(guild_chlorophyll_status(guild));
        let _ = write!(
            html,
            "<div class=\"species-guild-badges\"><span class=\"species-guild-badge\">{guild_label}</span> <span class=\"species-chl-badge\">{chl_badge}</span>",
        );
        if is_entry_bioluminescent(entry) {
            html.push_str(
                " <span class=\"species-biolum-badge\">Nocturnal Bioluminescence (520–530 nm luciferin)</span>",
            );
        }
        html.push_str("</div>");
    } else {
        let loco_label = LocomotionClass::from_str(&entry.locomotion_class)
            .map(|l| l.label())
            .unwrap_or("Native catchment locomotion");
        let _ = write!(
            html,
            "<div class=\"species-guild-badges\"><span class=\"species-guild-badge\">Fauna · {}</span></div>",
            escape_html(loco_label),
        );
    }
    html.push_str("</header>");

    let _ = write!(
        html,
        "<dl class=\"species-meta\">\
         <dt>Indigenous Country Provenance</dt><dd>{country}</dd>\
         <dt>Ecological Zone</dt><dd>{zone} ({catchment_zone})</dd>\
         <dt>InstanceState64 Phenotype</dt><dd>seed <code>0x{seed:016x}</code> · age {age:.2} · height_scale {hs:.2}x · site_vigor {sv:.2} · stress [{s0:.2}, {s1:.2}, {s2:.2}, {s3:.2}]</dd>",
        seed = state64.seed,
        age = state64.ontogenetic_age_norm,
        hs = state64.height_scale,
        sv = state64.site_vigor,
        s0 = state64.environmental_stress[0],
        s1 = state64.environmental_stress[1],
        s2 = state64.environmental_stress[2],
        s3 = state64.environmental_stress[3],
    );
    if is_sessile {
        let _ = write!(
            html,
            "<dt>Biosphere Guild &amp; Wave-Matter</dt><dd>{} (<code>{}</code> · preset <code>{}</code>) — {}</dd>\
             <dt>Kinematics</dt><dd>{}</dd>",
            escape_html(guild_display_label(guild)),
            escape_html(guild.as_str()),
            escape_html(guild.default_wave_matter_preset()),
            escape_html(guild_finish_summary(guild)),
            escape_html(guild_kinematics_summary(guild)),
        );
    }
    html.push_str("</dl>");

    if is_sessile {
        let layers = compute_rhizosphere_layers(lens, entry);
        let readout = format_rhizosphere_emf_readout(entry, lens, state64);
        let pressed = if lens.active { "true" } else { "false" };
        let label = if lens.active {
            "Disable Rhizosphere X-Ray Lens"
        } else {
            "Activate Rhizosphere & Mycelium X-Ray Lens"
        };
        let _ = write!(
            html,
            "<section class=\"species-rhizosphere\">\
             <button type=\"button\" data-action=\"toggle-rhizosphere-xray\" aria-pressed=\"{pressed}\">{label}</button>\
             <p class=\"species-layers\">Active .10d layers: <code>{}</code> · Terrain opacity: {:.2}</p>\
             <p class=\"species-symbiosis\">{}</p>\
             <p class=\"species-emf-readout\">{}</p>\
             </section>",
            escape_html(&layers.active_tiers.join(" + ")),
            layers.ground_opacity,
            escape_html(guild_symbiosis_readout(guild)),
            escape_html(&readout.summary_text),
        );
    } else if let Some(ref qac_url) = entry.call_qac_url {
        let (gain, att_db, _) = compute_spatial_attenuation(distance_m);
        let call_desc = if entry.call_name.is_empty() {
            "Vocalization call (.qac)".to_string()
        } else {
            escape_html(&entry.call_name)
        };
        let _ = write!(
            html,
            "<section class=\"species-audio\">\
             <p>{call_desc} (distance {distance_m:.1} m · gain {gain:.2} · {att_db:.1} dB)</p>\
             <button type=\"button\" data-action=\"vocalize-species-call\" data-qac-url=\"{}\">Listen to spatial .qac call (opt-in)</button>\
             </section>",
            escape_html(qac_url),
        );
    }

    let _ = write!(
        html,
        "<footer class=\"species-links\">\
         <a href=\"{repo_url}\" target=\"_blank\" rel=\"noopener\">intenteco repository</a> · \
         <a href=\"{q42_url}\">taxon.q42</a> · \
         <a href=\"{hmc_url}\" target=\"_blank\" rel=\"noopener\">.hmc / dist packages</a> · \
         <a href=\"{canonical_url}\">canonical .10d</a> · \
         <a href=\"{emf_url}\">field .emf</a>\
         </footer></article>"
    );
    html
}

pub(super) fn resolve_intenteco_public_href(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("/intenteco/") {
        if let Some((slug, sub)) = rest.split_once('/') {
            if !slug.is_empty()
                && !sub.is_empty()
                && !slug.contains("..")
                && !sub.contains("..")
                && !slug.contains('\\')
                && !sub.contains('\\')
            {
                return format!("https://raw.githubusercontent.com/intenteco/{slug}/main/{sub}");
            }
        }
    }
    trimmed.to_string()
}

fn is_safe_href(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains("..") || trimmed.contains('\\') {
        return false;
    }
    (trimmed.starts_with('/') && !trimmed.starts_with("//")) || trimmed.starts_with("https://")
}

const INTRODUCED_PASTURE_FLORA_SLUGS: &[&str] = &[
    "taraxacum-officinale",
    "hypochaeris-radicata",
    "lolium-perenne",
    "plantago-lanceolata",
    "trifolium-repens",
];

fn is_introduced_pasture_flora(entry: &SpeciesCatalogEntry) -> bool {
    let slug = entry.slug.trim();
    if INTRODUCED_PASTURE_FLORA_SLUGS
        .iter()
        .any(|s| slug.eq_ignore_ascii_case(s))
    {
        return true;
    }
    let sci = clean_species_display_name(&entry.scientific_name).to_ascii_lowercase();
    sci.starts_with("taraxacum officinale")
        || sci.starts_with("hypochaeris radicata")
        || sci.starts_with("lolium perenne")
        || sci.starts_with("plantago lanceolata")
        || sci.starts_with("trifolium repens")
}

/// Build an Australian English (`en-AU`) summary purely from admitted Q42 traits and guild metadata.
pub fn format_species_en_au_summary(entry: &SpeciesCatalogEntry) -> String {
    let zone = if entry.ecological_zone.trim().is_empty() {
        "SE Australian catchment habitat"
    } else {
        entry.ecological_zone.trim()
    };
    if is_non_fauna_kingdom(&entry.kingdom) {
        let guild = resolve_biosphere_guild(entry);
        match guild {
            BiosphereGuild::FungiSporocarpMycelium => {
                let biolum_note = if is_entry_bioluminescent(entry) {
                    " Nocturnal bioluminescence active."
                } else {
                    ""
                };
                format!(
                    "Zero-chlorophyll chitin sporocarp (chl = 0) in {zone}; firm turgid stipe & Common Mycorrhizal Network Hartig-net link.{biolum_note}"
                )
            }
            BiosphereGuild::LichenSymbiosis => format!(
                "Dual mycobiont + photobiont lichen symbiosis thriving in {zone}; rigid substrate-bonded thallus."
            ),
            BiosphereGuild::BryophyteMossLiverwort => format!(
                "Poikilohydric bryophyte cushion in {zone}; boundary-layer hydration & low-amplitude micro-sway."
            ),
            BiosphereGuild::AquaticMacrophyteKelp => format!(
                "Submerged aquatic macrophyte in {zone}; buoyant surge kinematics & water caustics optical coupling."
            ),
            _ => {
                let myco = if entry.mycorrhizal_type.trim().is_empty() {
                    "symbiotic soil mycorrhizae"
                } else {
                    entry.mycorrhizal_type.trim()
                };
                let flora_origin = if is_introduced_pasture_flora(entry) {
                    "Introduced / Naturalised pasture flora"
                } else {
                    "Native SE Australian flora"
                };
                format!("{flora_origin} thriving in {zone}; root guild links via {myco}.")
            }
        }
    } else {
        let loco = LocomotionClass::from_str(&entry.locomotion_class)
            .map(|l| l.label())
            .unwrap_or("Native catchment locomotion");
        if entry.call_name.trim().is_empty() {
            format!("Native SE Australian fauna inhabiting {zone}. Locomotion: {loco}.")
        } else {
            format!(
                "Native SE Australian fauna inhabiting {zone}. Locomotion: {loco}. Call: {}.",
                entry.call_name.trim()
            )
        }
    }
}

/// Render an accessible, HTML-escaped Species Field Guide drawer body from admitted Q42 entries.
pub fn render_field_guide_drawer_html(
    entries: &[SpeciesCatalogEntry],
    discovery: &FieldGuideDiscovery,
    kingdom_filter: Option<&str>,
) -> String {
    let filter = kingdom_filter.map(|k| k.trim().to_ascii_lowercase());
    let mut visible: Vec<&SpeciesCatalogEntry> = entries
        .iter()
        .filter(|e| match filter.as_deref() {
            Some("flora") => e.kingdom.eq_ignore_ascii_case("flora"),
            Some("fauna") => e.kingdom.eq_ignore_ascii_case("fauna"),
            Some("fungi") | Some("funga") => {
                resolve_biosphere_guild(e) == BiosphereGuild::FungiSporocarpMycelium
            }
            Some("lichen") => resolve_biosphere_guild(e) == BiosphereGuild::LichenSymbiosis,
            Some("bryophyte") => {
                resolve_biosphere_guild(e) == BiosphereGuild::BryophyteMossLiverwort
            }
            Some("kelp") | Some("chromista") => {
                resolve_biosphere_guild(e) == BiosphereGuild::AquaticMacrophyteKelp
            }
            _ => true,
        })
        .collect();
    visible.sort_by(|a, b| {
        let da = discovery.is_discovered(&a.slug);
        let db = discovery.is_discovered(&b.slug);
        db.cmp(&da)
            .then_with(|| a.kingdom.cmp(&b.kingdom))
            .then_with(|| {
                clean_species_display_name(&a.vernacular_name)
                    .cmp(&clean_species_display_name(&b.vernacular_name))
            })
    });

    if visible.is_empty() {
        return "<p class=\"fg-empty\">Loading admitted SE Australian species catalog from Q42…</p>".into();
    }

    let mut html = String::with_capacity(visible.len() * 832);
    for entry in visible {
        let discovered = discovery.is_discovered(&entry.slug);
        let status_label = if discovered { "Discovered" } else { "Unvisited" };
        let status_class = if discovered { "is-discovered" } else { "is-unvisited" };
        let slug_esc = escape_html(&entry.slug);
        let common = escape_html(&clean_species_display_name(&entry.vernacular_name));
        let sci = escape_html(&clean_species_display_name(&entry.scientific_name));
        let kingdom = escape_html(&entry.kingdom);
        let did = escape_html(&entry.taxon_iri);
        let zone = escape_html(&entry.ecological_zone);
        let catchment = escape_html(&entry.catchment_zone);
        let country = escape_html(&format_custodial_country(&entry.custodial_country));
        let summary = escape_html(&format_species_en_au_summary(entry));
        let is_sessile = is_non_fauna_kingdom(&entry.kingdom);
        let guild = resolve_biosphere_guild(entry);
        let guild_badge = if is_sessile {
            let mut b = format!(
                "{} · {}",
                guild_display_label(guild),
                if guild.has_chlorophyll() { "chl+" } else { "chl = 0" }
            );
            if is_entry_bioluminescent(entry) {
                b.push_str(" · Nocturnal Bioluminescence");
            }
            escape_html(&b)
        } else {
            escape_html("Fauna")
        };
        let (ecology_dt, ecology_dd) = if is_sessile {
            let myco = if entry.mycorrhizal_type.trim().is_empty() {
                guild_symbiosis_readout(guild)
            } else {
                entry.mycorrhizal_type.trim()
            };
            let sig = if entry.rhizosphere_signaling.trim().is_empty() {
                guild_kinematics_summary(guild)
            } else {
                entry.rhizosphere_signaling.trim()
            };
            ("Mycorrhizal / EMF", escape_html(&format!("{myco} · {sig}")))
        } else {
            let loco = LocomotionClass::from_str(&entry.locomotion_class)
                .map(|l| l.label())
                .unwrap_or("Native catchment locomotion");
            let call = if entry.call_name.trim().is_empty() {
                "Bio-electric .emf surface & ecological field trace"
            } else {
                entry.call_name.trim()
            };
            ("Habitat &amp; Ecology", escape_html(&format!("{loco} · {call}")))
        };

        let _ = write!(
            html,
            "<article class=\"fg-card {status_class}\" data-species-slug=\"{slug_esc}\" data-kingdom=\"{kingdom}\" data-biosphere-guild=\"{}\">\
             <div class=\"fg-card-head\">\
               <div><h4>{common}</h4><p class=\"fg-sci\"><em>{sci}</em> · <span class=\"fg-kingdom\">{kingdom}</span> · <span class=\"fg-guild\">{guild_badge}</span></p></div>\
               <span class=\"fg-badge {status_class}\">{status_label}</span>\
             </div>\
             <p class=\"fg-summary\">{summary}</p>\
             <dl class=\"fg-meta\">\
               <dt>Taxonomy ID</dt><dd><code>{did}</code></dd>\
               <dt>Ecological zone</dt><dd>{zone} (<code>{catchment}</code>)</dd>\
               <dt>{ecology_dt}</dt><dd>{ecology_dd}</dd>\
               <dt>Custodial Country</dt><dd>{country}</dd>\
             </dl>\
             <div class=\"fg-actions\">\
               <button type=\"button\" class=\"native-pill fg-btn\" data-focus-species=\"{slug_esc}\" aria-label=\"Focus {common} in the spatial model\">Visit</button>",
            escape_html(if is_sessile { guild.as_str() } else { "fauna" }),
        );

        if let Some(ref qac_url) = entry.call_qac_url {
            if is_safe_href(qac_url) {
                let qac_esc = escape_html(qac_url);
                let _ = write!(
                    html,
                    "<button type=\"button\" class=\"native-pill fg-btn\" data-vocalize-qac=\"{qac_esc}\" data-species-slug=\"{slug_esc}\" aria-label=\"Play spatial .qac call for {common}\">Listen (.qac)</button>"
                );
            }
        }

        html.push_str("</div><footer class=\"fg-links\">");
        if is_safe_href(&entry.taxon_q42_url) {
            let u = escape_html(&resolve_intenteco_public_href(&entry.taxon_q42_url));
            let _ = write!(html, "<a href=\"{u}\" target=\"_blank\" rel=\"noopener\">taxon.q42</a>");
        }
        if is_safe_href(&entry.hmc_package_url) {
            let u = escape_html(&entry.hmc_package_url);
            let _ = write!(html, " · <a href=\"{u}\" target=\"_blank\" rel=\"noopener\">.hmc / dist</a>");
        }
        if is_safe_href(&entry.field_emf_url) {
            let u = escape_html(&resolve_intenteco_public_href(&entry.field_emf_url));
            let _ = write!(html, " · <a href=\"{u}\" target=\"_blank\" rel=\"noopener\">field .emf</a>");
        }
        if is_safe_href(&entry.intenteco_repo_url) {
            let u = escape_html(&entry.intenteco_repo_url);
            let _ = write!(html, " · <a href=\"{u}\" target=\"_blank\" rel=\"noopener\">intenteco</a>");
        }
        html.push_str("</footer></article>");
    }
    html
}
