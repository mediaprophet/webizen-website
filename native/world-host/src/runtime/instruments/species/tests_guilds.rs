//! Unit tests for the 11-guild multi-kingdom biosphere upgrade (`guilds`,
//! `flora_kinematics`, `rhizosphere_lens`, and `card_renderer`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::tests::sample_flora_entry;
use super::*;

fn make_entry(slug: &str, sci: &str, common: &str, kingdom: &str, guild: Option<&str>) -> SpeciesCatalogEntry {
    let mut e = sample_flora_entry();
    e.taxon_iri = format!("did:q42:taxon:{slug}");
    e.slug = slug.into();
    e.scientific_name = sci.into();
    e.vernacular_name = common.into();
    e.kingdom = kingdom.into();
    e.biosphere_guild = guild.map(str::to_string);
    e.mycorrhizal_type = String::new();
    e.rhizosphere_signaling = String::new();
    e
}

#[test]
fn all_eleven_biosphere_guilds_have_kinematics_finish_and_chlorophyll_metadata() {
    let guilds = [
        BiosphereGuild::AustralianSclerophyll,
        BiosphereGuild::BroadleafDeciduous,
        BiosphereGuild::ConiferNeedle,
        BiosphereGuild::PalmMonocot,
        BiosphereGuild::FernFrond,
        BiosphereGuild::GraminoidGrassSedge,
        BiosphereGuild::FungiSporocarpMycelium,
        BiosphereGuild::LichenSymbiosis,
        BiosphereGuild::BryophyteMossLiverwort,
        BiosphereGuild::AquaticMacrophyteKelp,
        BiosphereGuild::SucculentCam,
    ];
    for g in guilds {
        let spec = guild_kinematics_spec(g);
        assert_eq!(spec.guild, g);
        assert!(!guild_display_label(g).is_empty());
        assert!(!guild_finish_summary(g).is_empty());
        assert!(!guild_kinematics_summary(g).is_empty());
        assert!(!guild_symbiosis_readout(g).is_empty());
        assert!(!guild_chlorophyll_status(g).is_empty());

        let sample = evaluate_guild_kinematics_with_phase(g, 2.5, 42, [10.0, -5.0], 0.7, 6.0, 0.5, false);
        assert!(sample.displacement_m.iter().all(|v| v.is_finite()));

        let reduced = evaluate_guild_kinematics_with_phase(g, 2.5, 42, [10.0, -5.0], 0.7, 6.0, 0.5, true);
        assert_eq!(reduced.displacement_m, [0.0, 0.0, 0.0]);
    }
}

#[test]
fn fungi_zero_chlorophyll_turgid_stipe_and_strict_nocturnal_bioluminescence() {
    let ghost = make_entry(
        "omphalotus-nidiformis",
        "Omphalotus nidiformis",
        "Ghost Fungus",
        "fungi",
        Some("fungi_sporocarp_mycelium"),
    );
    let pixie = make_entry(
        "mycena-interrupta",
        "Mycena interrupta",
        "Pixie's Parasol",
        "funga",
        None,
    );
    let panellus = make_entry("panellus-stipticus", "Panellus stipticus", "Bitter Oyster", "fungi", None);
    let honey = make_entry("armillaria-luteobubalina", "Armillaria luteobubalina", "Australian Honey Fungus", "fungi", None);
    let non_biolum = make_entry("amanita-muscaria", "Amanita muscaria", "Fly Agaric", "fungi", None);

    assert_eq!(resolve_biosphere_guild(&ghost), BiosphereGuild::FungiSporocarpMycelium);
    assert_eq!(resolve_biosphere_guild(&pixie), BiosphereGuild::FungiSporocarpMycelium);
    assert!(!BiosphereGuild::FungiSporocarpMycelium.has_chlorophyll());

    assert!(is_entry_bioluminescent(&ghost));
    assert!(!is_entry_bioluminescent(&pixie));
    assert!(is_entry_bioluminescent(&panellus));
    assert!(!is_entry_bioluminescent(&honey));
    assert!(!is_entry_bioluminescent(&non_biolum));
    let chlorophos = make_entry("mycena-chlorophos", "Mycena chlorophos", "Glowing Mycena", "fungi", None);
    assert!(is_entry_bioluminescent(&chlorophos));

    // Fungi stipe kinematics must be far stiffer (~0.12x) than floppy broadleaf/grass sway.
    let fungi_disp = evaluate_guild_kinematics(
        BiosphereGuild::FungiSporocarpMycelium,
        1.75,
        77,
        [4.0, 8.0],
        0.65,
        10.0,
        0.6,
        false,
    );
    let leaf_disp = evaluate_guild_kinematics(
        BiosphereGuild::BroadleafDeciduous,
        1.75,
        77,
        [4.0, 8.0],
        0.65,
        10.0,
        0.6,
        false,
    );
    assert!(fungi_disp[0].abs() < leaf_disp[0].abs() * 0.2);

    let state64 = InstanceState64::new(7, 0.9, 1.0, 1.1, [0.1; 4]);
    let ghost_card = render_species_card_html(&ghost, &state64);
    assert!(ghost_card.contains("Zero-chlorophyll chitin sporocarp (chl = 0)"));
    assert!(ghost_card.contains("Firm turgid stipe kinematics"));
    assert!(ghost_card.contains("Nocturnal Bioluminescence"));

    let amanita_card = render_species_card_html(&non_biolum, &state64);
    assert!(amanita_card.contains("Zero-chlorophyll chitin sporocarp (chl = 0)"));
    assert!(!amanita_card.contains("Nocturnal Bioluminescence"));

    let lens = RhizosphereLensState { active: true, ground_opacity: 0.28, show_emf_overlay: true };
    let readout = format_rhizosphere_emf_readout(&ghost, &lens, &state64);
    assert!(readout.summary_text.contains("Zero-chlorophyll chitin sporocarp (chl = 0)"));
    assert!(readout.summary_text.contains("0.1-50 Hz CMN action potentials"));
}

#[test]
fn lichen_bryophyte_kelp_and_sclerophyll_render_accurate_cards_and_kinematics() {
    let state64 = InstanceState64::new(11, 0.8, 1.0, 1.0, [0.1; 4]);
    let lens = RhizosphereLensState::default();

    let lichen = make_entry("xanthoparmelia-semipinnata", "Xanthoparmelia semipinnata", "Bush Shield Lichen", "lichen", None);
    let lichen_card = render_species_card_html(&lichen, &state64);
    assert!(lichen_card.contains("Dual mycobiont + photobiont"));
    assert!(lichen_card.contains("Rigid micro-tremor kinematics"));
    assert!(!lichen_card.contains("Nocturnal Bioluminescence"));

    let moss = make_entry("sphagnum-cristatum", "Sphagnum cristatum", "Alpine Bog Moss", "bryophyte", None);
    let moss_card = render_species_card_html(&moss, &state64);
    assert!(moss_card.contains("Poikilohydric"));
    assert!(moss_card.contains("Low-amplitude boundary-layer micro-sway"));

    let kelp = make_entry("macrocystis-pyrifera", "Macrocystis pyrifera", "Giant Kelp", "chromista", None);
    let kelp_card = render_species_card_html(&kelp, &state64);
    assert!(kelp_card.contains("Water caustics optical coupling"));
    assert!(kelp_card.contains("Underwater buoyant surge phase kinematics"));
    let kelp_kin = evaluate_guild_kinematics_with_phase(
        BiosphereGuild::AquaticMacrophyteKelp,
        2.0,
        19,
        [0.0, 0.0],
        0.3,
        8.0,
        0.5,
        false,
    );
    assert!(kelp_kin.buoyant_surge_phase > 0.0);
    assert!(kelp_kin.displacement_m[1].abs() > 0.0);

    let gum = sample_flora_entry();
    let gum_card = render_species_card_html_with_lens(&gum, &state64, &lens, 12.0);
    assert!(gum_card.contains("Australian Sclerophyll"));
    assert!(gum_card.contains("Pendulous V-cambered falcate leaf sprays"));
    assert!(gum_card.contains("two-sided foliage translucency"));
}
