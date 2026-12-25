//! Core unit tests for `instruments::species`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use std::collections::BTreeSet;
use webizen_cartridge::CartridgeSpeciesSpec;

pub(super) fn sample_flora_entry() -> SpeciesCatalogEntry {
    SpeciesCatalogEntry {
        taxon_iri: "did:q42:taxon:eucalyptus-camaldulensis".into(),
        slug: "eucalyptus-camaldulensis".into(),
        scientific_name: "Eucalyptus camaldulensis Dehnh.".into(),
        vernacular_name: "River Red Gum".into(),
        kingdom: "flora".into(),
        ecological_zone: "Riverine floodplains & riparian corridors".into(),
        catchment_zone: "riparian-floodplain".into(),
        locomotion_class: "sessile_flora".into(),
        custodial_country: "Yorta Yorta Country; Wiradjuri Country; Wurundjeri Country".into(),
        mycorrhizal_type: "ECM (Common Mycorrhizal Network / Hartig net sheaths)".into(),
        rhizosphere_signaling: "0.1-50 Hz mycelial action potentials".into(),
        natural_sway_freq_hz: 0.66,
        url: "/intenteco/eucalyptus-camaldulensis/dist/eucalyptus-camaldulensis.10d".into(),
        remote_url: "https://raw.githubusercontent.com/intenteco/eucalyptus-camaldulensis/main/dist/eucalyptus-camaldulensis.10d".into(),
        sha256: "cc3a64a0353469776de571c27994425226ed92f7507b1b5c1de3bfd473777340".into(),
        taxon_q42_url: "/intenteco/eucalyptus-camaldulensis/dist/taxon.q42".into(),
        field_emf_url: "/intenteco/eucalyptus-camaldulensis/dist/eucalyptus-camaldulensis-field.emf".into(),
        substrate_m64_url: Some("/intenteco/eucalyptus-camaldulensis/dist/eucalyptus-camaldulensis-substrate.m64".into()),
        call_qac_url: None,
        call_qac_remote_url: None,
        call_name: String::new(),
        call_fundamental_hz: 0.0,
        aboveground_lod1_url: Some("/intenteco/eucalyptus-camaldulensis/dist/lods/eucalyptus-camaldulensis-aboveground-lod1.10d".into()),
        rhizosphere_url: Some("/intenteco/eucalyptus-camaldulensis/dist/lods/eucalyptus-camaldulensis-rhizosphere.10d".into()),
        lod0_url: Some("/intenteco/eucalyptus-camaldulensis/dist/lods/eucalyptus-camaldulensis-lod0.10d".into()),
        intenteco_repo_url: "https://github.com/intenteco/eucalyptus-camaldulensis".into(),
        hmc_package_url: "https://github.com/intenteco/eucalyptus-camaldulensis/tree/main/dist".into(),
        biosphere_guild: Some("australian_sclerophyll".into()),
        bioluminescent: false,
    }
}

pub(super) fn sample_fauna_entry() -> SpeciesCatalogEntry {
    SpeciesCatalogEntry {
        taxon_iri: "did:q42:taxon:dacelo-novaeguineae".into(),
        slug: "dacelo-novaeguineae".into(),
        scientific_name: "Dacelo novaeguineae (Hermann, 1783)".into(),
        vernacular_name: "Laughing Kookaburra".into(),
        kingdom: "fauna".into(),
        ecological_zone: "Open eucalypt woodlands & riparian perches".into(),
        catchment_zone: "box-gum-woodland".into(),
        locomotion_class: "avian".into(),
        custodial_country: "Wiradjuri Country, Ngunnawal Country, Yuin Country".into(),
        mycorrhizal_type: "n/a".into(),
        rhizosphere_signaling: String::new(),
        natural_sway_freq_hz: 0.0,
        url: "/intenteco/dacelo-novaeguineae/dist/dacelo-novaeguineae.10d".into(),
        remote_url: "https://raw.githubusercontent.com/intenteco/dacelo-novaeguineae/main/dist/dacelo-novaeguineae.10d".into(),
        sha256: "81eaf882df7cb1aeef8251bf5df1443ae3d402ca3e30473dbd7d7c7f350fc065".into(),
        taxon_q42_url: "/intenteco/dacelo-novaeguineae/dist/taxon.q42".into(),
        field_emf_url: "/intenteco/dacelo-novaeguineae/dist/dacelo-novaeguineae-field.emf".into(),
        substrate_m64_url: None,
        call_qac_url: Some("/intenteco/dacelo-novaeguineae/dist/dacelo-novaeguineae-call.qac".into()),
        call_qac_remote_url: Some("https://raw.githubusercontent.com/intenteco/dacelo-novaeguineae/main/dist/dacelo-novaeguineae-call.qac".into()),
        call_name: "Territorial dawn/dusk laughing chorus".into(),
        call_fundamental_hz: 720.0,
        aboveground_lod1_url: None,
        rhizosphere_url: None,
        lod0_url: Some("/intenteco/dacelo-novaeguineae/dist/lods/dacelo-novaeguineae-lod0.10d".into()),
        intenteco_repo_url: "https://github.com/intenteco/dacelo-novaeguineae".into(),
        hmc_package_url: "https://github.com/intenteco/dacelo-novaeguineae/tree/main/dist".into(),
        biosphere_guild: None,
        bioluminescent: false,
    }
}

#[test]
fn fauna_behavior_transitions_across_all_five_locomotion_classes() {
    for class_name in ["saltatorial", "arboreal", "fossorial", "semi_aquatic", "avian"] {
        let loco = LocomotionClass::from_str(class_name).expect("valid locomotion class");
        let mut seen_states = BTreeSet::new();
        for step in 0..25 {
            let sample = evaluate_fauna_behavior(loco, 0x1234_5678, step as f64 * 1.0, 1.0, false);
            seen_states.insert(sample.state.as_str());
            assert!(sample.translation_offset.iter().all(|v| v.is_finite()));
            assert!(sample.yaw_offset_rad.is_finite());
            assert!(sample.pitch_offset_rad.is_finite());
        }
        assert!(
            seen_states.len() >= 4,
            "locomotion {class_name} should transition through 4+ behavioral states, got {seen_states:?}"
        );
    }
}

#[test]
fn fauna_behavior_and_flora_sway_respect_reduced_motion() {
    let fauna = evaluate_fauna_behavior(LocomotionClass::Saltatorial, 99, 5.25, 1.2, true);
    assert_eq!(fauna.translation_offset, [0.0, 0.0, 0.0]);
    assert_eq!(fauna.yaw_offset_rad, 0.0);
    assert_eq!(fauna.pitch_offset_rad, 0.0);

    let sway_active = evaluate_flora_wind_sway(3.5, 42, [15.0, -25.0], 0.66, 20.0, 0.4, false);
    assert!(sway_active[0].abs() > 1e-4 || sway_active[2].abs() > 1e-4);

    let sway_reduced = evaluate_flora_wind_sway(3.5, 42, [15.0, -25.0], 0.66, 20.0, 0.4, true);
    assert_eq!(sway_reduced, [0.0, 0.0, 0.0]);
}

#[test]
fn spatial_qac_audio_enforces_opt_in_and_distance_attenuation() {
    let qac = "/intenteco/dacelo-novaeguineae/dist/dacelo-novaeguineae-call.qac";
    let blocked = vocalize_species_call_with_opt_in(qac, 5.0, false);
    assert!(!blocked.audible);
    assert!(blocked.user_gesture_required);
    assert_eq!(blocked.gain, 0.0);

    let near = vocalize_species_call_with_opt_in(qac, 3.0, true);
    let mid = vocalize_species_call_with_opt_in(qac, 25.0, true);
    let far = vocalize_species_call_with_opt_in(qac, 80.0, true);
    let silent = vocalize_species_call_with_opt_in(qac, 140.0, true);

    assert!(near.audible && (near.gain - 1.0).abs() < 1e-5);
    assert!(mid.audible && mid.gain < near.gain && mid.gain > far.gain);
    assert!(far.audible && far.lowpass_hz < mid.lowpass_hz);
    assert!(!silent.audible && silent.gain == 0.0);
}

#[test]
fn rhizosphere_xray_lens_switches_10d_layers_and_formats_emf_readout() {
    let flora = sample_flora_entry();
    let state64 = InstanceState64::new(0x00ab_cdef_1234_5678, 0.85, 1.1, 1.15, [0.1, 0.05, 0.08, 0.1]);

    let mut lens = RhizosphereLensState::default();
    assert!(!lens.active);
    let off_layers = compute_rhizosphere_layers(&lens, &flora);
    assert_eq!(off_layers.active_tiers, vec!["lod0", "lod1", "lod2"]);
    assert!(!off_layers.terrain_cutaway);
    assert_eq!(off_layers.ground_opacity, 1.0);
    assert!(off_layers.rhizosphere_url.is_none());

    lens.toggle();
    assert!(lens.active);
    assert!(lens.show_emf_overlay);
    assert!(lens.ground_opacity < 0.5);

    let on_layers = compute_rhizosphere_layers(&lens, &flora);
    assert_eq!(on_layers.active_tiers, vec!["rhizosphere", "aboveground_lod1"]);
    assert!(on_layers.terrain_cutaway);
    assert!(on_layers.aboveground_url.as_deref().unwrap().contains("aboveground-lod1.10d"));
    assert!(on_layers.rhizosphere_url.as_deref().unwrap().contains("rhizosphere.10d"));
    assert!(on_layers.field_emf_url.as_deref().unwrap().contains("-field.emf"));

    let readout = format_rhizosphere_emf_readout(&flora, &lens, &state64);
    assert!(readout.is_flora);
    assert!((0.1..=50.0).contains(&readout.dominant_hz));
    assert!(readout.hydraulic_lift_l_per_day > 0.0);
    assert!(readout.glomalin_exudate_mg_c_per_g_day > 0.0);
    assert!(readout.summary_text.contains("0.1-50 Hz"));
    assert!(readout.summary_text.contains("Hydraulic lift"));
}

#[test]
fn species_card_html_includes_q42_provenance_state64_controls_and_escapes_html() {
    let flora = sample_flora_entry();
    let fauna = sample_fauna_entry();
    let state64 = InstanceState64::new(0xdead_beef_cafe_0001, 0.90, 1.05, 1.10, [0.12, 0.04, 0.08, 0.09]);

    let flora_html = render_species_card_html(&flora, &state64);
    assert!(flora_html.contains("River Red Gum"));
    assert!(flora_html.contains("Eucalyptus camaldulensis Dehnh."));
    assert!(flora_html.contains("did:q42:taxon:eucalyptus-camaldulensis"));
    assert!(flora_html.contains("Yorta Yorta Country"));
    assert!(flora_html.contains("0xdeadbeefcafe0001"));
    assert!(flora_html.contains("toggle-rhizosphere-xray"));
    assert!(flora_html.contains("https://github.com/intenteco/eucalyptus-camaldulensis"));
    assert!(flora_html.contains("taxon.q42"));

    let fauna_html = render_species_card_html(&fauna, &state64);
    assert!(fauna_html.contains("Laughing Kookaburra"));
    assert!(fauna_html.contains("vocalize-species-call"));
    assert!(fauna_html.contains("dacelo-novaeguineae-call.qac"));

    let mut xss = fauna.clone();
    xss.vernacular_name = "<script>alert(1)</script>".into();
    let escaped = render_species_card_html(&xss, &state64);
    assert!(!escaped.contains("<script>"));
    assert!(escaped.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
}

#[test]
fn bush_soundscape_fades_to_silence_in_space_and_attenuates_creek_by_river_distance() {
    let (g_space, c_space, w_space) = compute_bush_soundscape_gains(false, 12_500_000.0, 5.0, 0.06);
    assert_eq!((g_space, c_space, w_space), (0.0, 0.0, 0.0));

    let (g_high, c_high, w_high) = compute_bush_soundscape_gains(true, 1_850.0, 5.0, 0.06);
    assert_eq!((g_high, c_high, w_high), (0.0, 0.0, 0.0));

    let (g_near, c_near, _) = compute_bush_soundscape_gains(true, 4.0, 3.0, 0.06);
    let (g_far, c_far, _) = compute_bush_soundscape_gains(true, 4.0, 95.0, 0.06);
    let (_, c_ridge, _) = compute_bush_soundscape_gains(true, 4.0, 220.0, 0.06);
    assert!((g_near - 0.06).abs() < 1e-6 && (g_far - 0.06).abs() < 1e-6);
    assert!(c_near > 0.90 && c_far < 0.10 && c_ridge == 0.0);
}

#[test]
fn cabin_lowpass_narrator_ducking_and_bounding_sphere_framing_match_specs() {
    assert_eq!(compute_cabin_lowpass_hz(true), 1_150.0);
    assert_eq!(compute_cabin_lowpass_hz(false), 20_000.0);
    assert!((compute_narrator_duck_gain_linear(false, 80.0, 80.0) - 1.0).abs() < 1e-9);
    let ducked = compute_narrator_duck_gain_linear(true, 72.0, 80.0);
    assert!((ducked - 0.25118864).abs() < 1e-4);

    let tall = sample_flora_entry();
    let (r_tall, d_tall, _) = compute_species_framing_standoff_m(&tall);
    assert!((r_tall - 5.5).abs() < 1e-5 && (d_tall - 17.97).abs() < 0.15);

    let mut shrub = sample_flora_entry();
    shrub.slug = "acacia-pycnantha".into();
    shrub.scientific_name = "Acacia pycnantha".into();
    let (r_shrub, d_shrub, _) = compute_species_framing_standoff_m(&shrub);
    assert!((r_shrub - 3.0).abs() < 1e-5 && (d_shrub - 9.80).abs() < 0.15);

    let mut herb = sample_flora_entry();
    herb.slug = "themeda-triandra".into();
    herb.scientific_name = "Themeda triandra".into();
    let (_, d_herb, _) = compute_species_framing_standoff_m(&herb);
    assert!((d_herb - 4.18).abs() < 0.15);

    let fauna = sample_fauna_entry();
    let (_, d_fauna, _) = compute_species_framing_standoff_m(&fauna);
    assert!((d_fauna - 4.51).abs() < 0.15);

    let vehicle_qac =
        "https://raw.githubusercontent.com/qualia-poiesis/peugeot-306-cabriolet-red/main/dist/peugeot-306-cabriolet-red-idle.qac";
    let disp = vocalize_species_call_with_opt_in(vehicle_qac, 4.0, true);
    assert!(disp.audible);
}

#[test]
fn ecological_tour_stops_cover_all_eight_stops_with_valid_coordinates_and_modes() {
    assert_eq!(ECOLOGICAL_TOUR_STOPS.len(), 8);
    for id in [
        "campsite-clearing",
        "platypus-creek",
        "mountain-ash-canopy",
        "rhizosphere-xray",
        "kangaroo-meadow",
        "community-grounds",
        "star-taxi-pad",
        "earth-solar-orbit",
    ] {
        let stop = find_tour_stop(id).expect("expected tour stop");
        assert!(stop.target.iter().all(|v| v.is_finite()));
        assert!(stop.yaw.is_finite() && stop.pitch.is_finite());
        assert!(stop.zoom.is_finite() && stop.zoom > 0.0 && stop.zoom <= 10000.0);
        assert!(["observe", "walk", "fly"].contains(&stop.movement_mode));
        assert!(!stop.summary_en_au.is_empty());
    }
    let camp = find_tour_stop("campsite-clearing").unwrap();
    assert_eq!(camp.target[0], -22.0);
    assert_eq!(camp.target[2], 28.0);
    assert_eq!(camp.ocs_regime, "LocalEnu");
    assert!(find_tour_stop("rhizosphere-xray").unwrap().activate_rhizosphere);
    let orbit = find_tour_stop("earth-solar-orbit").unwrap();
    assert_eq!(orbit.movement_mode, "fly");
    assert!(orbit.altitude_m.unwrap_or(0.0) >= ORBITAL_STARFIELD_ALTITUDE_M);
}

#[test]
fn field_guide_discovery_tracks_17_species_and_escapes_drawer_html() {
    let mut discovery = FieldGuideDiscovery::default();
    assert_eq!(discovery.total_species, 17);
    assert_eq!(discovery.badge_label(), "Discovered 0 / 17 species");
    assert!(!discovery.mark_discovered("   "));
    assert!(discovery.mark_discovered("eucalyptus-camaldulensis"));
    assert!(!discovery.mark_discovered("eucalyptus-camaldulensis"));
    assert!(discovery.mark_discovered("dacelo-novaeguineae"));
    assert_eq!(discovery.discovered_count(), 2);

    let flora = sample_flora_entry();
    let mut fauna = sample_fauna_entry();
    fauna.vernacular_name = "Kookaburra <img src=x onerror=alert(1)>".into();
    fauna.taxon_q42_url = "javascript:alert(1)".into();
    let entries = vec![flora, fauna];

    let all_html = render_field_guide_drawer_html(&entries, &discovery, None);
    assert!(all_html.contains("River Red Gum"));
    assert!(all_html.contains("Discovered"));
    assert!(all_html.contains("ECM (Common Mycorrhizal Network"));
    assert!(!all_html.contains("<img"));
    assert!(all_html.contains("&lt;img src=x onerror=alert(1)&gt;"));
    assert!(!all_html.contains("javascript:alert(1)"));

    let flora_only = render_field_guide_drawer_html(&entries, &discovery, Some("flora"));
    assert!(flora_only.contains("River Red Gum") && !flora_only.contains("Kookaburra"));
    let fauna_only = render_field_guide_drawer_html(&entries, &discovery, Some("fauna"));
    assert!(!fauna_only.contains("River Red Gum") && fauna_only.contains("vocalize-qac"));
}

#[test]
fn time_of_day_presets_and_orbital_starfield_altitude_cue() {
    let mut sky_ids = BTreeSet::new();
    for preset in TimeOfDayPreset::all() {
        assert_eq!(TimeOfDayPreset::from_str(preset.as_str()), Some(*preset));
        let spec = preset.spec();
        assert!(!spec.starfield_active);
        assert!(spec.clear_color.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v)));
        assert!(spec.sun.iter().all(|v| v.is_finite()));
        sky_ids.insert(spec.id);
        assert!(!resolve_atmosphere_for_altitude(*preset, 150.0).starfield_active);
        let orbit = resolve_atmosphere_for_altitude(*preset, 12_500_000.0);
        assert!(orbit.starfield_active && orbit.sky_preset == 0);
    }
    assert_eq!(sky_ids.len(), 4);
}

#[test]
fn streaming_status_pill_formats_backend_tier_mobile_and_species_count() {
    assert_eq!(
        format_streaming_status_pill(Some("webgpu"), Some("tier-a"), false, 13, None),
        "WebGPU · Tier A · 13 species"
    );
    assert_eq!(
        format_streaming_status_pill(Some("webgl2"), Some("tier-c"), true, 0, None),
        "WebGL2 · Tier C · Mobile"
    );
    assert_eq!(
        format_streaming_status_pill(Some("webgl2"), Some("tier-c"), true, 13, Some("Streaming")),
        "WebGL2 · Tier C · Mobile · Streaming · 13 species"
    );
}

#[test]
fn field_guide_and_inspect_clean_rdf_tags_introduced_flora_fauna_headers_and_custodial_copy() {
    assert_eq!(clean_species_display_name("River Red Gum@en"), "River Red Gum");
    assert_eq!(clean_species_display_name("Dandelion@en-AU"), "Dandelion");
    assert_eq!(
        clean_species_display_name("\"Eucalyptus camaldulensis\"@en-AU"),
        "Eucalyptus camaldulensis"
    );
    assert_eq!(
        format_custodial_country("Wurundjeri Country; Wurundjeri Country; TK_Notice_Open_To_Collaborate; BC_Notice_Biocultural_Provenance"),
        "Wurundjeri Country; Traditional Knowledge Notice: Open to Collaborate; Biocultural Provenance Notice"
    );

    let discovery = FieldGuideDiscovery::default();
    let state64 = InstanceState64::new(42, 0.8, 1.0, 1.0, [0.1; 4]);
    for (slug, name, sci) in [
        ("taraxacum-officinale", "Dandelion@en", "Taraxacum officinale@en-AU"),
        ("hypochaeris-radicata", "Flatweed@en-AU", "Hypochaeris radicata"),
        ("lolium-perenne", "Perennial Ryegrass@en", "Lolium perenne"),
        ("plantago-lanceolata", "Ribwort Plantain@en-AU", "Plantago lanceolata"),
        ("trifolium-repens", "White Clover@en", "Trifolium repens"),
    ] {
        let mut weed = sample_flora_entry();
        weed.slug = slug.into();
        weed.vernacular_name = name.into();
        weed.scientific_name = sci.into();
        weed.custodial_country = "Wurundjeri Country; Wurundjeri Country; TK_Notice_Open_To_Collaborate".into();
        assert!(format_species_en_au_summary(&weed).starts_with("Introduced / Naturalised pasture flora"));
        let drawer = render_field_guide_drawer_html(&[weed.clone()], &discovery, None);
        assert!(!drawer.contains("@en"));
        assert!(drawer.contains("<dt>Mycorrhizal / EMF</dt>"));
        assert!(drawer.contains("Traditional Knowledge Notice: Open to Collaborate"));
        assert!(!render_species_card_html(&weed, &state64).contains("@en"));
    }

    let mut fauna = sample_fauna_entry();
    fauna.vernacular_name = "Laughing Kookaburra@en-AU".into();
    fauna.custodial_country = "Wurundjeri Country; BC_Notice_Biocultural_Provenance".into();
    let fauna_drawer = render_field_guide_drawer_html(&[fauna], &discovery, Some("fauna"));
    assert!(!fauna_drawer.contains("@en"));
    assert!(fauna_drawer.contains("<dt>Habitat &amp; Ecology</dt>"));
    assert!(fauna_drawer.contains("Biocultural Provenance Notice"));
}

#[test]
fn riparian_field_guide_hydrates_from_cartridge_specs_and_deduplicates() {
    let cartridge_specs = vec![
        CartridgeSpeciesSpec {
            taxon_iri: "did:q42:taxon:casuarina-cunninghamiana".into(),
            slug: "casuarina-cunninghamiana".into(),
            scientific_name: "Casuarina cunninghamiana Miq. subsp. cunninghamiana".into(),
            vernacular_name: "River She-oak".into(),
            kingdom: "flora".into(),
            ecological_zone: "Riparian corridors & cobble riverbanks".into(),
            catchment_zone: "riparian-cobble-bank".into(),
            locomotion_class: "sessile_flora".into(),
            custodial_country: "Ngunnawal & Ngambri Country".into(),
            mycorrhizal_type: "Actinorhizal Frankia N2-fixing root nodules & ECM".into(),
            rhizosphere_signaling: "0.1-50 Hz bio-electric root potentials".into(),
            natural_sway_freq_hz: 0.72,
            url: "/intenteco/casuarina-cunninghamiana/dist/casuarina-cunninghamiana-pbr.10d".into(),
            remote_url: String::new(),
            sha256: "test-sha256-casuarina".into(),
            taxon_q42_url: "/intenteco/casuarina-cunninghamiana/dist/taxon.q42".into(),
            field_emf_url: "/intenteco/casuarina-cunninghamiana/dist/casuarina-cunninghamiana-field.emf".into(),
            substrate_m64_url: None,
            call_qac_url: None,
            call_qac_remote_url: None,
            call_name: String::new(),
            call_fundamental_hz: 0.0,
            aboveground_lod1_url: None,
            rhizosphere_url: None,
            lod0_url: None,
            intenteco_repo_url: "https://github.com/intenteco/casuarina-cunninghamiana".into(),
            hmc_package_url: "https://github.com/intenteco/casuarina-cunninghamiana/tree/main/dist".into(),
            biosphere_guild: Some("australian_sclerophyll".into()),
            bioluminescent: false,
        },
        CartridgeSpeciesSpec {
            taxon_iri: "did:q42:taxon:anas-superciliosa".into(),
            slug: "anas-superciliosa".into(),
            scientific_name: "Anas superciliosa Gmelin, 1789".into(),
            vernacular_name: "Pacific Black Duck".into(),
            kingdom: "fauna".into(),
            ecological_zone: "Freshwater rivers & billabongs".into(),
            catchment_zone: "riparian-pool".into(),
            locomotion_class: "semi_aquatic".into(),
            custodial_country: "Ngunnawal & Ngambri Country".into(),
            mycorrhizal_type: String::new(),
            rhizosphere_signaling: String::new(),
            natural_sway_freq_hz: 0.0,
            url: "/intenteco/anas-superciliosa/dist/anas-superciliosa-pbr.10d".into(),
            remote_url: String::new(),
            sha256: "test-sha256-anas".into(),
            taxon_q42_url: "/intenteco/anas-superciliosa/dist/taxon.q42".into(),
            field_emf_url: "/intenteco/anas-superciliosa/dist/anas-superciliosa-field.emf".into(),
            substrate_m64_url: None,
            call_qac_url: None,
            call_qac_remote_url: None,
            call_name: "Resonant descending decrescendo quack".into(),
            call_fundamental_hz: 680.0,
            aboveground_lod1_url: None,
            rhizosphere_url: None,
            lod0_url: None,
            intenteco_repo_url: "https://github.com/intenteco/anas-superciliosa".into(),
            hmc_package_url: "https://github.com/intenteco/anas-superciliosa/tree/main/dist".into(),
            biosphere_guild: None,
            bioluminescent: false,
        },
    ];
    let converted: Vec<SpeciesCatalogEntry> = cartridge_specs
        .into_iter()
        .map(SpeciesCatalogEntry::from_cartridge_spec)
        .collect();

    let mut entries = vec![sample_flora_entry()];
    merge_species_entries(&mut entries, converted.clone());
    merge_species_entries(&mut entries, converted);
    merge_supplemental_riparian_entries(&mut entries);
    assert_eq!(entries.len(), 3);
    assert!(entries.iter().any(|e| e.slug == "casuarina-cunninghamiana" && e.kingdom == "flora"));
    assert!(entries.iter().any(|e| e.slug == "anas-superciliosa" && e.kingdom == "fauna"));

    let discovery = FieldGuideDiscovery::new(entries.len());
    let all_html = render_field_guide_drawer_html(&entries, &discovery, None);
    assert!(all_html.contains("River She-oak"));
    assert!(all_html.contains("Pacific Black Duck"));
}
