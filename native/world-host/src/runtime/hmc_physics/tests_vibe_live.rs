//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::instances::Placement;
use super::super::knowledge::QuinIndex;
use super::super::locomotion::{catchment_height_at, catchment_river_x};
use super::emf_parser::crc32c_castagnoli;
use super::live_placements::apply_delta_to_asset_placements;
use super::*;
use qualia_core_db::vibe_host::PoetSnapshot;
use serde_json::Value as JsonValue;
use std::collections::BTreeMap;

#[test]
fn quin_index_extracts_both_curie_and_full_iri_forms() {
    let mut idx_curie = BTreeMap::new();
    idx_curie.insert(
        ("design:rev1".into(), "rdf:type".into()),
        vec!["made:Artefact".into()],
    );
    idx_curie.insert(
        ("design:rev1".into(), "made:substrate".into()),
        vec!["\"water_surface\"".into()],
    );
    idx_curie.insert(
        ("design:rev1".into(), "made:waterRelation".into()),
        vec!["\"afloat\"".into()],
    );
    idx_curie.insert(
        ("design:rev1".into(), "made:collisionResponse".into()),
        vec!["\"yield_then_stop\"".into()],
    );
    idx_curie.insert(
        ("design:rev1".into(), "made:lengthM".into()),
        vec!["\"4.700\"^^xsd:decimal".into()],
    );
    idx_curie.insert(
        ("design:rev1".into(), "q42:hasAnimationClip".into()),
        vec!["\"bob_wave\"".into(), "\"mooring_creak\"".into()],
    );
    let q_curie = QuinIndex {
        index: idx_curie,
        rows: 6,
    };
    let s_curie = extract_artefact_spec(&q_curie, None).unwrap();
    assert_eq!(s_curie.substrate, Some(SubstrateKind::WaterSurface));
    assert_eq!(s_curie.water_relation, Some(WaterRelation::Afloat));
    assert_eq!(
        s_curie.collision_response,
        Some(CollisionResponse::YieldThenStop)
    );
    assert!((s_curie.length_m.unwrap() - 4.7).abs() < 1e-6);
    assert_eq!(s_curie.animation_clips, vec!["bob_wave", "mooring_creak"]);

    let mut idx_iri = BTreeMap::new();
    let subj = "<urn:qualia:design:river-pontoon:rev1>";
    idx_iri.insert(
        (
            subj.into(),
            "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>".into(),
        ),
        vec!["<urn:qualia:made:Artefact>".into()],
    );
    idx_iri.insert(
        (subj.into(), "<urn:qualia:made:substrate>".into()),
        vec!["\"water_surface\"".into()],
    );
    idx_iri.insert(
        (subj.into(), "<urn:qualia:made:waterRelation>".into()),
        vec!["\"afloat\"".into()],
    );
    idx_iri.insert(
        (subj.into(), "<urn:qualia:made:collisionResponse>".into()),
        vec!["\"yield_then_stop\"".into()],
    );
    idx_iri.insert(
        (subj.into(), "<urn:qualia:made:lengthM>".into()),
        vec!["\"4.700\"^^<http://www.w3.org/2001/XMLSchema#decimal>".into()],
    );
    let q_iri = QuinIndex {
        index: idx_iri,
        rows: 5,
    };
    let s_iri = extract_artefact_spec(&q_iri, None).unwrap();
    assert_eq!(s_iri.slug, "river-pontoon");
    assert_eq!(s_iri.substrate, Some(SubstrateKind::WaterSurface));
    assert_eq!(s_iri.water_relation, Some(WaterRelation::Afloat));
    assert!((s_iri.length_m.unwrap() - 4.7).abs() < 1e-6);
}

#[test]
fn iso_skid_6bay_seating_and_thermal_bus_balance() {
    let modules = vec![
        BayModuleInput {
            id: "skid-mod-compute".into(),
            bay_index: 0,
            bay_span: 2,
            thermal_export_kw: 12.0,
        },
        BayModuleInput {
            id: "skid-mod-battery".into(),
            bay_index: 2,
            bay_span: 2,
            thermal_export_kw: -2.4,
        },
        BayModuleInput {
            id: "skid-mod-power-heat".into(),
            bay_index: 4,
            bay_span: 1,
            thermal_export_kw: 0.0,
        },
        BayModuleInput {
            id: "skid-mod-wash".into(),
            bay_index: 5,
            bay_span: 1,
            thermal_export_kw: -6.0,
        },
    ];
    let rack =
        solve_skid_rack_bay_bus("skid-iso-20-plant", [0.0, 0.0, 0.0], 0.0, &modules).unwrap();
    assert_eq!(rack.occupied_bays, [true; 6]);
    assert!((rack.seated_modules[0].local_bay_offset_m + 1.80).abs() < 1e-6);
    assert!((rack.seated_modules[1].local_bay_offset_m - 0.0).abs() < 1e-6);
    assert!((rack.seated_modules[2].local_bay_offset_m - 1.35).abs() < 1e-6);
    assert!((rack.seated_modules[3].local_bay_offset_m - 2.25).abs() < 1e-6);
    assert!((rack.net_thermal_export_kw - 3.6).abs() < 1e-6);
    assert!(rack.bay_bus_coupled);
}

#[test]
fn actuation_vibe_parses_safely_without_module_header() {
    let src = r#"
// Actuation clips for river-pontoon
fn clamp01(x) {
    if x < 0.0 { return 0.0; }
    if x > 1.0 { return 1.0; }
    return x;
}
fn evaluate_actuation_state(actuation_0, actuation_1, wear_01, power_soc_01, time_s) {
    let two_pi = 6.283185307179586;
    let f0 = 2.2;
    return {
        modal_freq_hz: f0,
        active_clip: "bob_wave",
        available_clips: ["bob_wave","mooring_creak"],
        primary_actuation_rad: clamp01(actuation_0) * 0.85,
        secondary_actuation_rad: clamp01(actuation_1) * 0.45,
        structural_vibration_m: 0.0028 * math.sin(two_pi * f0 * time_s),
        surface_weathering_factor: clamp01(wear_01),
        bus_power_active: clamp01(power_soc_01) > 0.05,
        ground_y: 0.0,
        collision_response: "yield_then_stop"
    };
}
let sample = evaluate_actuation_state(0.30, 0.18, 0.12, 0.84, 1.0);
"#;
    let mut host = PoetSnapshot::default();
    let st = evaluate_actuation_vibe(Some(&mut host), src, 0.30, 0.18, 0.12, 0.84, 0.25);
    assert!((st.modal_freq_hz - 2.2).abs() < 1e-6);
    assert_eq!(st.active_clip, "bob_wave");
    assert_eq!(st.available_clips, vec!["bob_wave", "mooring_creak"]);
    assert!(st.structural_vibration_m.is_finite());
    assert!(st.bus_power_active);
}

#[test]
fn zone_water_field_parses_q42_emf_v4_header_and_float_brick() {
    // Build a synthetic Q42EMF64 v4 container with 1 brick of 1 float64/f32x6 sample.
    let mut buf = vec![0u8; 128 + 128 + 24];
    buf[..8].copy_from_slice(&Q42_EMF_MAGIC);
    buf[8..10].copy_from_slice(&4u16.to_le_bytes()); // version = 4
    buf[10..12].copy_from_slice(&128u16.to_le_bytes()); // header_bytes = 128
    buf[12..16].copy_from_slice(&0u32.to_le_bytes()); // flags = 0 (64-byte align)
    buf[16..24].copy_from_slice(&(buf.len() as u64).to_le_bytes()); // file_bytes
    buf[24..32].copy_from_slice(&128u64.to_le_bytes()); // directory_offset
    buf[32..36].copy_from_slice(&1u32.to_le_bytes()); // brick_count = 1
    buf[36..38].copy_from_slice(&128u16.to_le_bytes()); // dir_entry_bytes = 128
    buf[38..40].copy_from_slice(&1u16.to_le_bytes()); // dir_schema_version = 1
    buf[40..48].copy_from_slice(&256u64.to_le_bytes()); // metadata_offset = 128 + 128
    buf[48..56].copy_from_slice(&0u64.to_le_bytes()); // metadata_len = 0
    let hdr_crc = crc32c_castagnoli(&buf[..128]);
    buf[124..128].copy_from_slice(&hdr_crc.to_le_bytes());

    // Directory entry at 128..256
    buf[128 + 40..128 + 48].copy_from_slice(&256u64.to_le_bytes()); // payload_offset
    buf[128 + 48..128 + 56].copy_from_slice(&24u64.to_le_bytes()); // stored_bytes
    buf[128 + 56..128 + 64].copy_from_slice(&24u64.to_le_bytes()); // decoded_bytes
    buf[128 + 64..128 + 72].copy_from_slice(&1u64.to_le_bytes()); // record_count
    buf[128 + 72..128 + 76].copy_from_slice(&24u32.to_le_bytes()); // stride = 24
    let dir_crc = crc32c_castagnoli(&buf[128..256]);
    buf[128 + 124..128 + 128].copy_from_slice(&dir_crc.to_le_bytes());

    // Payload at 256..280: [x=42.0, z=15.0, waterline_y=0.35, grade_y=-0.65, fx=0.3, fz=0.1]
    for (i, v) in [42.0f32, 15.0, 0.35, -0.65, 0.3, 0.1]
        .into_iter()
        .enumerate()
    {
        buf[256 + i * 4..256 + (i + 1) * 4].copy_from_slice(&v.to_le_bytes());
    }

    let field = ZoneWaterField::from_emf_bytes(&buf).unwrap();
    assert!(field.emf_verified);
    assert_eq!(field.emf_brick_count, 1);
    let s = field.sample_water(42.5, 15.0, -0.65, 0.0);
    assert!(s.has_water);
    assert!((s.waterline_y - 0.35).abs() < 1e-5);
    assert!((s.depth_m - 1.0).abs() < 1e-5);
}

#[test]
fn zone_vibe_evaluates_via_policy_evaluate() {
    let src = r#"
module zone_test;

pure fn zone_budget(units: f64) -> Record {
    return {
        units: units,
        ready: units > 0.0
    };
}
"#;
    let mut host = PoetSnapshot::default();
    let out = evaluate_zone_vibe(&mut host, src, "zone_budget", &[JsonValue::from(4.0)]).unwrap();
    assert_eq!(out["ready"], JsonValue::Bool(true));
    assert_eq!(out["units"].as_f64(), Some(4.0));
}

#[test]
fn live_tick_entry_points_resolve_walker_obb_step_pontoon_sway_and_raycast_camera() {
    // 1. Walker attempting to penetrate Community Field Studio OBB at (52.0, 148.0), half_z = 2.7 m:
    let gy = catchment_height_at(52.0, 150.8);
    let resolved = resolve_walker_obb_collision([52.0, 150.8], 0.35, gy);
    assert!(
        resolved[1] >= 148.0 + 2.7 + 0.35 - 1e-4,
        "walker pushed out of Field Studio OBB: {:?}",
        resolved
    );
    // NaN input fail-safe (zero panic):
    assert_eq!(
        resolve_walker_obb_collision([f64::NAN, 0.0], 0.35, 0.0),
        [0.0, 0.0]
    );

    // 2. Step pontoon buoyancy & wind-driven tree sway:
    let tick0 = step_pontoon_and_sway(1.0, 2.5);
    let tick1 = step_pontoon_and_sway(1.4, 14.0);
    assert!(tick1.pontoon_deck_y.is_some());
    assert!((tick1.net_skid_thermal_kw - 3.6).abs() < 1e-6);
    assert!(!tick1.updated_placements.is_empty());
    assert_ne!(
        tick0.updated_placements[0].translation[1],
        tick1.updated_placements[0].translation[1]
    );

    // 3. Camera boom raycast against Community Field Studio OBB vs open sky:
    let studio_y = catchment_height_at(52.0, 148.0) + 1.5;
    let hit = raycast_camera_obb_distance([52.0, studio_y, 156.0], [0.0, 0.0, -1.0], 12.0)
        .expect("ray directed at Field Studio south wall must hit");
    // Wall face is at z = 148.0 + 2.7 = 150.7 -> distance from 156.0 is 5.3 m
    assert!(
        (hit - 5.3).abs() < 1e-3,
        "expected 5.3 m camera hit distance, got {hit}"
    );
    assert!(raycast_camera_obb_distance([52.0, studio_y, 156.0], [0.0, 1.0, 0.0], 12.0).is_none());

    // 4. Walker stepping onto floating `river-pontoon` from underwater riverbed `ground_y = -0.95 m`
    // receives `Some(deck_top_y)` (> +0.85 m) instead of sinking to the riverbed!
    let pontoon_x = catchment_river_x(6.0);
    let (deck_xz, deck_y) = resolve_walker_obb_and_deck([pontoon_x, 6.0], 0.35, -0.95);
    assert!((deck_xz[0] - pontoon_x).abs() < 0.05);
    let deck_top = deck_y.expect("pontoon deck height returned over underwater riverbed");
    assert!(
        deck_top > 0.80,
        "expected floating pontoon deck > 0.80 m, got {deck_top}"
    );

    // 5. Placement delta flushing animates real pontoon & riparian flora placements while skipping legacy stowed y <= -100 m:
    let mut tree_pls = vec![
        Placement {
            id: "red-gum-streamed-1".into(),
            translation: [15.0, 3.2, 8.0],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0, 1.0, 1.0],
        },
        Placement {
            id: "red-gum-stowed".into(),
            translation: [15.0, -150.0, 8.0],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0, 1.0, 1.0],
        },
    ];
    let moved = apply_delta_to_asset_placements(
        &tick1,
        "eucalyptus-camaldulensis",
        "/intenteco/eucalyptus-camaldulensis/dist/eucalyptus-camaldulensis.10d",
        &mut tree_pls,
    );
    assert!(moved);
    assert_ne!(tree_pls[0].rotation, [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(
        tree_pls[1].rotation,
        [0.0, 0.0, 0.0, 1.0],
        "stowed placement untouched"
    );
}
