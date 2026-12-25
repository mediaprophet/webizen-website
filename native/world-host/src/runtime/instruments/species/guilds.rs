//! 11-Guild Multi-Kingdom Biosphere classification & Synth `v0.0.41.35` parity descriptors.
//!
//! Re-exports `webizen_cartridge::CartridgeBiosphereGuild as BiosphereGuild` and
//! `is_known_bioluminescent_fungus` so cartridge validation and the runtime HUD share a
//! single source of truth.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::entry::SpeciesCatalogEntry;

pub use webizen_cartridge::{
    is_known_bioluminescent_fungus, CartridgeBiosphereGuild as BiosphereGuild,
};

/// Resolve the canonical [`BiosphereGuild`] for any [`SpeciesCatalogEntry`] from its
/// explicit `biosphere_guild` hint, `kingdom`, `slug`, and `scientific_name`.
pub fn resolve_biosphere_guild(entry: &SpeciesCatalogEntry) -> BiosphereGuild {
    let from_slug = BiosphereGuild::from_hint(
        &entry.kingdom,
        entry.biosphere_guild.as_deref(),
        &entry.slug,
    );
    if entry.biosphere_guild.is_some()
        || !matches!(from_slug, BiosphereGuild::BroadleafDeciduous)
    {
        return from_slug;
    }
    BiosphereGuild::from_hint(&entry.kingdom, None, &entry.scientific_name)
}

/// Strict nocturnal bioluminescence check: ONLY *Omphalotus*, *Mycena*, *Panellus*, and
/// *Armillaria* within [`BiosphereGuild::FungiSporocarpMycelium`] carry the badge.
pub fn is_entry_bioluminescent(entry: &SpeciesCatalogEntry) -> bool {
    if resolve_biosphere_guild(entry) != BiosphereGuild::FungiSporocarpMycelium {
        return false;
    }
    is_known_bioluminescent_fungus(&entry.slug)
        || is_known_bioluminescent_fungus(&entry.scientific_name)
}

/// Return `true` for all non-fauna biosphere kingdoms (`flora`, `fungi`, `funga`,
/// `lichen`, `bryophyte`, `chromista`, `kelp`, `plantae`).
pub fn is_non_fauna_kingdom(kingdom: &str) -> bool {
    !kingdom.trim().eq_ignore_ascii_case("fauna")
}

/// Return `true` when `kingdom` explicitly designates fungi / funga.
pub fn is_fungi_kingdom(kingdom: &str) -> bool {
    let k = kingdom.trim().to_ascii_lowercase();
    k == "fungi" || k == "funga" || k.contains("fung")
}

/// Human-readable display label for each of the 11 biosphere guilds.
pub const fn guild_display_label(guild: BiosphereGuild) -> &'static str {
    match guild {
        BiosphereGuild::AustralianSclerophyll => "Australian Sclerophyll",
        BiosphereGuild::BroadleafDeciduous => "Broadleaf Deciduous",
        BiosphereGuild::ConiferNeedle => "Conifer Needle",
        BiosphereGuild::PalmMonocot => "Palm Monocot",
        BiosphereGuild::FernFrond => "Fern Frond",
        BiosphereGuild::GraminoidGrassSedge => "Graminoid Grass & Sedge",
        BiosphereGuild::FungiSporocarpMycelium => "Fungi Sporocarp & Mycelium",
        BiosphereGuild::LichenSymbiosis => "Lichen Symbiosis",
        BiosphereGuild::BryophyteMossLiverwort => "Bryophyte Moss & Liverwort",
        BiosphereGuild::AquaticMacrophyteKelp => "Aquatic Macrophyte & Kelp",
        BiosphereGuild::SucculentCam => "Succulent CAM",
    }
}

/// Chlorophyll & optical pigment status badge per guild.
pub const fn guild_chlorophyll_status(guild: BiosphereGuild) -> &'static str {
    match guild {
        BiosphereGuild::FungiSporocarpMycelium => "Zero-chlorophyll chitin sporocarp (chl = 0)",
        BiosphereGuild::LichenSymbiosis => "Dual mycobiont + photobiont chlorophyll/carotenoid thallus",
        BiosphereGuild::BryophyteMossLiverwort => "Poikilohydric chlorophyllous cushion (cuticle-free)",
        BiosphereGuild::AquaticMacrophyteKelp => "Fucoxanthin + chlorophyll a/c aquatic blade",
        BiosphereGuild::AustralianSclerophyll => "Two-sided foliage translucency + glaucous waxy cuticle",
        _ => "Chlorophyllous vascular foliage (PROSPECT tau4)",
    }
}

/// Optical finish & wave-matter coupling summary per guild.
pub const fn guild_finish_summary(guild: BiosphereGuild) -> &'static str {
    match guild {
        BiosphereGuild::AustralianSclerophyll => {
            "Pendulous V-cambered falcate leaf sprays · glaucous high-roughness waxy finish · two-sided foliage translucency"
        }
        BiosphereGuild::FungiSporocarpMycelium => {
            "Chitin sporocarp cap & lamellae (chl = 0) · zero leaf translucency · CMN Hartig-net substrate"
        }
        BiosphereGuild::LichenSymbiosis => {
            "Dual mycobiont fungal cortex + green-algal/cyanobacterial photobiont layer"
        }
        BiosphereGuild::BryophyteMossLiverwort => {
            "Poikilohydric moss/liverwort cushion · hydration-coupled albedo & turgor"
        }
        BiosphereGuild::AquaticMacrophyteKelp => {
            "Submerged kelp stipe & pneumatocysts · water caustics optical coupling"
        }
        BiosphereGuild::SucculentCam => {
            "Thick CAM hydrenchyma mesophyll · epicuticular bloom & water-storage turgor"
        }
        BiosphereGuild::FernFrond => {
            "Pinnate fern frond pinnae · dappled understorey two-sided translucency"
        }
        BiosphereGuild::GraminoidGrassSedge => {
            "Linear silica-ribbed grass/sedge blades · specular grazing sheen"
        }
        BiosphereGuild::PalmMonocot => {
            "Fibrous monocot crownshaft & pleated palmate/pinnate segments"
        }
        BiosphereGuild::BroadleafDeciduous => {
            "Broad laminar foliage · seasonal anthocyanin/chlorophyll transition"
        }
        BiosphereGuild::ConiferNeedle => {
            "Resinous needle fascicles · deep canopy self-shadowing"
        }
    }
}

/// Kinematic regime summary per guild (matching `flora_kinematics.rs`).
pub const fn guild_kinematics_summary(guild: BiosphereGuild) -> &'static str {
    match guild {
        BiosphereGuild::AustralianSclerophyll => "Petiole flutter + pendulous branch sway",
        BiosphereGuild::FungiSporocarpMycelium => {
            "Firm turgid stipe kinematics (rigid, non-foliage micro-flex)"
        }
        BiosphereGuild::LichenSymbiosis => "Rigid micro-tremor kinematics (substrate-bonded)",
        BiosphereGuild::BryophyteMossLiverwort => "Low-amplitude boundary-layer micro-sway",
        BiosphereGuild::AquaticMacrophyteKelp => "Underwater buoyant surge phase kinematics",
        BiosphereGuild::SucculentCam => "Turgid hydrenchyma micro-sway",
        BiosphereGuild::FernFrond => "Arching rachis & pinna elastic sweep",
        BiosphereGuild::GraminoidGrassSedge => "Compliant tussock wind-wave ripple",
        BiosphereGuild::PalmMonocot => "Supple trunk bend + crown frond whip",
        BiosphereGuild::BroadleafDeciduous => "Laminar crown & twig gust response",
        BiosphereGuild::ConiferNeedle => "Resilient spire & whorl sway",
    }
}

/// Symbiotic / rhizosphere / hydration readout label per guild.
pub const fn guild_symbiosis_readout(guild: BiosphereGuild) -> &'static str {
    match guild {
        BiosphereGuild::FungiSporocarpMycelium => {
            "Common Mycorrhizal Network (CMN) Hartig-net / glomalin / 0.1-50 Hz action-potential readout"
        }
        BiosphereGuild::LichenSymbiosis => {
            "Dual mycobiont + photobiont symbiosis readout (carbon-nitrogen exchange)"
        }
        BiosphereGuild::BryophyteMossLiverwort => {
            "Poikilohydric cushion hydration readout (matric water retention & boundary vapour)"
        }
        BiosphereGuild::AquaticMacrophyteKelp => {
            "Submerged holdfast & water caustics optical coupling (dissolved nutrient flux)"
        }
        _ => "Rhizosphere 0.1-50 Hz mycelial action potentials & root exudate fluxes",
    }
}
