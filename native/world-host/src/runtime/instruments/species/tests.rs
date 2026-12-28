// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Core unit tests for `instruments::species` (fauna FSM, guild cohorts, spatial `.qac`,
//! fail-visible non-fabricated rhizosphere decoding, Field Guide, and tour presets).

use super::card_renderer::{
    format_custodial_country, format_species_en_au_summary, render_field_guide_drawer_html,
    render_species_card_html,
};
use super::entry::{
    clean_species_display_name, merge_species_entries, merge_supplemental_riparian_entries,
};
use super::guilds::BiosphereGuild;
use super::tour_atmosphere::{FieldGuideDiscovery, ORBITAL_STARFIELD_ALTITUDE_M};
use super::vocalization::{
    compute_bush_soundscape_gains, compute_cabin_lowpass_hz, compute_narrator_duck_gain_linear,
    compute_species_framing_standoff_m, vocalize_species_call_with_opt_in,
};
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
        call_qac_url: None, call_qac_remote_url: None, call_name: String::new(), call_fundamental_hz: 0.0,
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
        mycorrhizal_type: "n/a".into(), rhizosphere_signaling: String::new(), natural_sway_freq_hz: 0.0,
        url: "/intenteco/dacelo-novaeguineae/dist/dacelo-novaeguineae.10d".into(),
        remote_url: "https://raw.githubusercontent.com/intenteco/dacelo-novaeguineae/main/dist/dacelo-novaeguineae.10d".into(),
        sha256: "81eaf882df7cb1aeef8251bf5df1443ae3d402ca3e30473dbd7d7c7f350fc065".into(),
        taxon_q42_url: "/intenteco/dacelo-novaeguineae/dist/taxon.q42".into(),
        field_emf_url: "/intenteco/dacelo-novaeguineae/dist/dacelo-novaeguineae-field.emf".into(),
        substrate_m64_url: None,
        call_qac_url: Some("/intenteco/dacelo-novaeguineae/dist/dacelo-novaeguineae-call.qac".into()),
        call_qac_remote_url: Some("https://raw.githubusercontent.com/intenteco/dacelo-novaeguineae/main/dist/dacelo-novaeguineae-call.qac".into()),
        call_name: "Territorial dawn/dusk laughing chorus".into(), call_fundamental_hz: 720.0,
        aboveground_lod1_url: None, rhizosphere_url: None,
        lod0_url: Some("/intenteco/dacelo-novaeguineae/dist/lods/dacelo-novaeguineae-lod0.10d".into()),
        intenteco_repo_url: "https://github.com/intenteco/dacelo-novaeguineae".into(),
        hmc_package_url: "https://github.com/intenteco/dacelo-novaeguineae/tree/main/dist".into(),
        biosphere_guild: None, bioluminescent: false,
    }
}

#[test]
fn fauna_behavior_transitions_across_all_five_locomotion_classes() {
    for class_name in ["saltatorial", "arboreal", "fossorial", "semi_aquatic", "avian"] {
        let loco = LocomotionClass::from_str(class_name).expect("valid locomotion class");
        let mut seen_states = BTreeSet::new();
        for step in 0..25 {
            let sample = evaluate_fauna_behavior(loco, 0x1234_5678, step as f64, 1.0, false);
            seen_states.insert(sample.state.as_str());
            assert!(sample.translation_offset.iter().all(|v| v.is_finite()));
            assert!(sample.yaw_offset_rad.is_finite() && sample.pitch_offset_rad.is_finite());
        }
        assert!(seen_states.len() >= 4, "locomotion {class_name} needs 4+ states, got {seen_states:?}");
    }
}

#[test]
fn fauna_behavior_flora_sway_and_cohort_cantilever_respect_reduced_motion() {
    let fauna = evaluate_fauna_behavior(LocomotionClass::Saltatorial, 99, 5.25, 1.2, true);
    assert_eq!(fauna.translation_offset, [0.0, 0.0, 0.0]);
    assert_eq!((fauna.yaw_offset_rad, fauna.pitch_offset_rad), (0.0, 0.0));

    let sway_active = evaluate_flora_wind_sway(3.5, 42, [15.0, -25.0], 0.66, 20.0, 0.4, false);
    assert!(sway_active[0].abs() > 1e-4 || sway_active[2].abs() > 1e-4);
    assert_eq!(evaluate_flora_wind_sway(3.5, 42, [15.0, -25.0], 0.66, 20.0, 0.4, true), [0.0; 3]);

    let (calm_d, _) = evaluate_guild_cohort_deflection(BiosphereGuild::AustralianSclerophyll, 10.0, [2.0, 0.0], 1.0, false);
    let (gust_d, _) = evaluate_guild_cohort_deflection(BiosphereGuild::AustralianSclerophyll, 10.0, [11.0, 0.0], 1.0, false);
    assert!(gust_d[0].abs() > calm_d[0].abs() * 5.0);
    assert_eq!(evaluate_guild_cohort_deflection(BiosphereGuild::AustralianSclerophyll, 10.0, [11.0, 0.0], 1.0, true).0, [0.0; 3]);
}

#[test]
fn spatial_qac_audio_enforces_opt_in_and_distance_attenuation() {
    let qac = "/intenteco/dacelo-novaeguineae/dist/dacelo-novaeguineae-call.qac";
    let blocked = vocalize_species_call_with_opt_in(qac, 5.0, false);
    assert!(!blocked.audible && blocked.user_gesture_required && blocked.gain == 0.0);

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
fn rhizosphere_xray_refuses_algebraic_fabrication_and_fails_visibly_on_missing_or_corrupt_buffers() {
    let flora = sample_flora_entry();
    clear_rhizosphere_buffers(&flora.slug);
    let state64 = InstanceState64::new(0x00ab_cdef_1234_5678, 0.85, 1.1, 1.15, [0.1, 0.05, 0.08, 0.1]);

    let mut lens = RhizosphereLensState::default();
    let off_layers = compute_rhizosphere_layers(&lens, &flora);
    assert_eq!(off_layers.active_tiers, vec!["lod0", "lod1", "lod2"]);
    assert!(!off_layers.terrain_cutaway && off_layers.ground_opacity == 1.0 && off_layers.rhizosphere_url.is_none());

    lens.toggle();
    assert!(lens.active && lens.show_emf_overlay && lens.ground_opacity < 0.5);
    let on_layers = compute_rhizosphere_layers(&lens, &flora);
    assert_eq!(on_layers.active_tiers, vec!["rhizosphere", "aboveground_lod1"]);
    assert!(on_layers.terrain_cutaway);
    assert!(on_layers.rhizosphere_url.as_deref().unwrap().contains("rhizosphere.10d"));
    assert!(on_layers.field_emf_url.as_deref().unwrap().contains("-field.emf"));

    // Unloaded buffer MUST emit 0.0 numeric telemetry (ZERO algebraic vigor/age fabrication!) + visible banner.
    let unloaded = format_rhizosphere_emf_readout(&flora, &lens, &state64);
    assert!(unloaded.is_flora && !unloaded.verified_from_buffers);
    assert_eq!(unloaded.dominant_hz, 0.0);
    assert_eq!(unloaded.action_potential_mv, 0.0);
    assert_eq!(unloaded.hydraulic_lift_l_per_day, 0.0);
    assert_eq!(unloaded.glomalin_exudate_mg_c_per_g_day, 0.0);
    assert!(unloaded.error_banner.is_some());
    assert!(unloaded.summary_text.contains("no fabricated telemetry"));

    // Corrupt rhizosphere.10d and SHA-256 mismatch MUST fail closed and surface an explicit error banner.
    let err = admit_rhizosphere_buffers(&flora.slug, b"NOT_A_10D_FILE", None, None);
    assert!(err.is_err());
    let wrong_sha = crate::runtime::verified_digest::VerifiedSha256::from_hex(
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    )
    .expect("valid hex");
    let sha_err = admit_rhizosphere_buffers_verified(
        &flora.slug,
        b"10d\0payload-mismatch",
        Some(wrong_sha),
        None,
        None,
    );
    assert!(sha_err.unwrap_err().contains("SHA-256 mismatch"));
    let missing = format_rhizosphere_emf_readout(&flora, &lens, &state64);
    assert_eq!(missing.buffer_status, "missing_asset");
    assert!(!missing.verified_from_buffers && missing.dominant_hz == 0.0);
    assert!(missing.error_banner.as_deref().unwrap_or("").contains("SHA-256 mismatch"));
    clear_rhizosphere_buffers(&flora.slug);
}

#[test]
fn species_card_html_includes_q42_provenance_state64_controls_and_escapes_html() {
    let flora = sample_flora_entry();
    let fauna = sample_fauna_entry();
    let state64 = InstanceState64::new(0xdead_beef_cafe_0001, 0.90, 1.05, 1.10, [0.12, 0.04, 0.08, 0.09]);

    let flora_html = render_species_card_html(&flora, &state64);
    assert!(flora_html.contains("River Red Gum") && flora_html.contains("did:q42:taxon:eucalyptus-camaldulensis"));
    assert!(flora_html.contains("Yorta Yorta Country") && flora_html.contains("0xdeadbeefcafe0001"));
    assert!(flora_html.contains("toggle-rhizosphere-xray") && flora_html.contains("taxon.q42"));

    let fauna_html = render_species_card_html(&fauna, &state64);
    assert!(fauna_html.contains("Laughing Kookaburra") && fauna_html.contains("vocalize-species-call"));

    let mut xss = fauna;
    xss.vernacular_name = "<script>alert(1)</script>".into();
    let escaped = render_species_card_html(&xss, &state64);
    assert!(!escaped.contains("<script>") && escaped.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
}

#[test]
fn bush_soundscape_cabin_ducking_framing_and_tour_stops_match_specs() {
    assert_eq!(compute_bush_soundscape_gains(false, 12_500_000.0, 5.0, 0.06), (0.0, 0.0, 0.0));
    assert_eq!(compute_bush_soundscape_gains(true, 1_850.0, 5.0, 0.06), (0.0, 0.0, 0.0));
    let (g_near, c_near, _) = compute_bush_soundscape_gains(true, 4.0, 3.0, 0.06);
    let (_, c_far, _) = compute_bush_soundscape_gains(true, 4.0, 95.0, 0.06);
    assert!((g_near - 0.06).abs() < 1e-6 && c_near > 0.90 && c_far < 0.10);

    assert_eq!(compute_cabin_lowpass_hz(true), 1_150.0);
    assert_eq!(compute_cabin_lowpass_hz(false), 20_000.0);
    assert!((compute_narrator_duck_gain_linear(true, 72.0, 80.0) - 0.25118864).abs() < 1e-4);

    let (r_tall, d_tall, _) = compute_species_framing_standoff_m(&sample_flora_entry());
    assert!((r_tall - 5.5).abs() < 1e-5 && (d_tall - 17.97).abs() < 0.15);

    assert_eq!(ECOLOGICAL_TOUR_STOPS.len(), 8);
    assert!(find_tour_stop("rhizosphere-xray").unwrap().activate_rhizosphere);
    let orbit = find_tour_stop("earth-solar-orbit").unwrap();
    assert!(orbit.altitude_m.unwrap_or(0.0) >= ORBITAL_STARFIELD_ALTITUDE_M);
}

#[test]
fn field_guide_discovery_time_of_day_status_pill_and_cartridge_dedup_work() {
    let mut discovery = FieldGuideDiscovery::default();
    assert!(discovery.mark_discovered("eucalyptus-camaldulensis"));
    assert!(!discovery.mark_discovered("eucalyptus-camaldulensis"));
    assert_eq!(discovery.discovered_count(), 1);

    let mut fauna = sample_fauna_entry();
    fauna.vernacular_name = "Kookaburra <img src=x onerror=alert(1)>".into();
    fauna.taxon_q42_url = "javascript:alert(1)".into();
    let html = render_field_guide_drawer_html(&[sample_flora_entry(), fauna], &discovery, None);
    assert!(!html.contains("<img") && !html.contains("javascript:alert(1)"));

    let mut sky_ids = BTreeSet::new();
    for preset in TimeOfDayPreset::all() {
        sky_ids.insert(preset.spec().id);
        assert!(resolve_atmosphere_for_altitude(*preset, 12_500_000.0).starfield_active);
    }
    assert_eq!(sky_ids.len(), 4);

    assert_eq!(
        format_streaming_status_pill(Some("webgpu"), Some("tier-a"), false, 13, None),
        "WebGPU · Tier A · 13 species"
    );
    assert_eq!(clean_species_display_name("\"Eucalyptus camaldulensis\"@en-AU"), "Eucalyptus camaldulensis");
    assert!(format_custodial_country("Wurundjeri Country; TK_Notice_Open_To_Collaborate").contains("Open to Collaborate"));
    assert!(format_species_en_au_summary(&sample_flora_entry()).len() > 10);

    let spec = CartridgeSpeciesSpec {
        taxon_iri: "did:q42:taxon:casuarina-cunninghamiana".into(),
        slug: "casuarina-cunninghamiana".into(),
        scientific_name: "Casuarina cunninghamiana".into(),
        vernacular_name: "River She-oak".into(),
        kingdom: "flora".into(),
        ecological_zone: "Riparian".into(), catchment_zone: "riparian".into(),
        locomotion_class: "sessile_flora".into(), custodial_country: "Ngunnawal Country".into(),
        mycorrhizal_type: "ECM".into(), rhizosphere_signaling: "0.1-50 Hz".into(),
        natural_sway_freq_hz: 0.72, url: "/intenteco/casuarina-cunninghamiana/dist/casuarina.10d".into(),
        remote_url: String::new(), sha256: "test-sha".into(), taxon_q42_url: "/t.q42".into(),
        field_emf_url: "/f.emf".into(), substrate_m64_url: None, call_qac_url: None,
        call_qac_remote_url: None, call_name: String::new(), call_fundamental_hz: 0.0,
        aboveground_lod1_url: None, rhizosphere_url: None, lod0_url: None,
        intenteco_repo_url: "https://github.com/intenteco/casuarina-cunninghamiana".into(),
        hmc_package_url: "https://github.com/intenteco/casuarina-cunninghamiana/tree/main/dist".into(),
        biosphere_guild: Some("australian_sclerophyll".into()), bioluminescent: false,
    };
    let mut entries = vec![sample_flora_entry()];
    let converted = vec![SpeciesCatalogEntry::from_cartridge_spec(spec)];
    merge_species_entries(&mut entries, converted.clone());
    merge_species_entries(&mut entries, converted);
    merge_supplemental_riparian_entries(&mut entries);
    assert_eq!(entries.len(), 2);
}
