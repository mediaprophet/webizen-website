// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for `runtime::stream`.

use super::super::catalog::{SpeciesCatalogEntry, SpeciesLodAsset};
use super::super::instances::Placement;
use super::super::knowledge::QuinIndex;
use super::rdf::{parse_species_catalog_from_index, qindex_rel};
use super::{
    admitted_asset_receipt, candidate_rhizosphere_urls, ewm_streaming_enabled,
    filter_base_ids_for_catchment, is_legacy_replaced_by_catchment, normalize_asset_cdn_origin,
    partition_species_distance_rings, prioritize_asset_candidates, record_admitted_asset_receipt,
    select_catchment_terrain_for_tier, select_species_effective_lod, select_species_lod_asset,
    selection, strip_angle_brackets, unquote_rdf_literal, CatchmentTerrainSpec,
    CATCHMENT_TERRAIN_LOD0_ID, CATCHMENT_TERRAIN_LOD1_ID, TIER_B_HERO_LOD0_MAX_BYTES,
};

fn sample_species_entry() -> SpeciesCatalogEntry {
    let lod = |tier: &str, url: &str, ch: char, bytes: u64| SpeciesLodAsset {
        tier: tier.into(),
        distance_band: tier.into(),
        url: url.into(),
        remote_url: String::new(),
        sha256: ch.to_string().repeat(64),
        bytes,
        triangles: 1000,
        vertices: 1500,
        aabb: None,
    };
    SpeciesCatalogEntry {
        taxon_iri: "https://webizen.au/taxon/eucalyptus-camaldulensis".into(),
        slug: "eucalyptus-camaldulensis".into(),
        scientific_name: "Eucalyptus camaldulensis".into(),
        vernacular_name: "River Red Gum".into(),
        kingdom: "flora".into(),
        ecological_zone: "riparian".into(),
        url: "/intenteco/eucalyptus-camaldulensis/dist/eucalyptus-camaldulensis.10d".into(),
        remote_url: String::new(),
        sha256: "a".repeat(64),
        bytes: 1_450_000,
        triangles: 32_000,
        vertices: 48_000,
        aabb: None,
        sidecar_taxon_q42: None,
        sidecar_field_emf: None,
        sidecar_substrate_m64: None,
        lod0: Some(lod(
            "lod0",
            "/intenteco/eucalyptus-camaldulensis/dist/lods/lod0.10d",
            'b',
            950_000,
        )),
        lod1: Some(lod(
            "lod1",
            "/intenteco/eucalyptus-camaldulensis/dist/lods/lod1.10d",
            'c',
            380_000,
        )),
        lod2: Some(lod(
            "lod2",
            "/intenteco/eucalyptus-camaldulensis/dist/lods/lod2.10d",
            'd',
            92_000,
        )),
        aboveground_lod1: Some(lod(
            "aboveground_lod1",
            "/intenteco/eucalyptus-camaldulensis/dist/lods/eucalyptus-camaldulensis-aboveground-lod1.10d",
            'e',
            420_000,
        )),
        rhizosphere: Some(lod(
            "rhizosphere",
            "/intenteco/eucalyptus-camaldulensis/dist/lods/rhizosphere.10d",
            'f',
            210_000,
        )),
    }
}

#[test]
fn ewm_streaming_enabled_by_default() {
    assert!(ewm_streaming_enabled("", None));
    assert!(ewm_streaming_enabled("?foo=bar", None));
    assert!(ewm_streaming_enabled("?backend=webgl2", None));
}

#[test]
fn ewm_streaming_respects_explicit_opt_out() {
    assert!(!ewm_streaming_enabled("?ewm=0", None));
    assert!(!ewm_streaming_enabled("?foo=1&ewm=0&bar=2", None));
    assert!(!ewm_streaming_enabled("", Some("0")));
    assert!(!ewm_streaming_enabled("?backend=webgpu", Some("0")));
}

#[test]
fn ewm_streaming_preserves_opt_in_and_query_precedence() {
    assert!(ewm_streaming_enabled("?ewm=1", None));
    assert!(ewm_streaming_enabled("", Some("1")));
    assert!(ewm_streaming_enabled("?ewm=1", Some("0")));
    assert!(!ewm_streaming_enabled("?ewm=0", Some("1")));
}

#[test]
fn catchment_terrain_selects_lod0_for_desktop_and_lod1_for_mobile_tier_c() {
    let spec = CatchmentTerrainSpec::default();
    let (id_a, lod_a, _, _, _, tris_a) = select_catchment_terrain_for_tier("tier-a", &spec);
    assert_eq!(id_a, CATCHMENT_TERRAIN_LOD0_ID);
    assert_eq!(lod_a, "lod0");
    assert_eq!(tris_a, 115_200);

    let (id_b, lod_b, _, _, _, tris_b) = select_catchment_terrain_for_tier("tier-b", &spec);
    assert_eq!(id_b, CATCHMENT_TERRAIN_LOD1_ID);
    assert_eq!(lod_b, "lod1");
    assert!(tris_b <= 32_000);

    let (id_c, lod_c, _, _, _, tris_c) = select_catchment_terrain_for_tier("tier-c", &spec);
    assert_eq!(id_c, CATCHMENT_TERRAIN_LOD1_ID);
    assert_eq!(lod_c, "lod1");
    assert!(tris_c <= 32_000);
}

#[test]
fn filter_base_ids_omits_legacy_habitat_terrain_while_preserving_exhibits() {
    let base = vec![
        "canberra-reference-terrain".into(),
        "habitat-terrain".into(),
        "vintage-windup-camper--chassis".into(),
        "solar-array-three--panel".into(),
    ];
    let filtered = filter_base_ids_for_catchment(&base);
    assert!(!filtered.iter().any(|id| id == "habitat-terrain"));
    assert_eq!(filtered.len(), 3);
    assert!(filtered.iter().any(|id| id == "vintage-windup-camper--chassis"));
}

#[test]
fn filter_base_ids_omits_legacy_white_trunk_trees_and_keeps_clearing_exhibits() {
    super::hmc_chunk_streamer::with_hmc_streamer_mut(|s| {
        s.legacy_policy.register_prefix("prototype-");
        s.legacy_policy.register_prefix("lush-lush-near");
        s.legacy_policy.register_prefix("lush-lush-mid");
        s.legacy_policy.register_prefix("eucalyptus--");
        s.legacy_policy.register_prefix("eucalyptus-far--");
    });
    let base = vec![
        "habitat-terrain".into(),
        "prototype-eucalyptus-lush-mid".into(),
        "prototype-eucalyptus-lush-near".into(),
        "lush-lush-near-01".into(),
        "lush-lush-mid-02".into(),
        "eucalyptus--pale-bark".into(),
        "eucalyptus-far--leaf-olive".into(),
        "car-passat-b7--gold".into(),
        "vintage-windup-camper--chassis".into(),
        "solar-array-three--panel".into(),
        "observatory--pale-limestone".into(),
        "tidal-vessel--bronze".into(),
        "starlink-mini--dish-front".into(),
    ];
    assert!(is_legacy_replaced_by_catchment("habitat-terrain"));
    assert!(is_legacy_replaced_by_catchment("prototype-eucalyptus-lush-mid"));
    assert!(is_legacy_replaced_by_catchment("lush-lush-near-01"));
    assert!(is_legacy_replaced_by_catchment("lush-lush-mid-02"));
    assert!(!is_legacy_replaced_by_catchment("car-passat-b7--gold"));
    let filtered = filter_base_ids_for_catchment(&base);
    assert_eq!(
        filtered,
        vec![
            "car-passat-b7--gold",
            "vintage-windup-camper--chassis",
            "solar-array-three--panel",
            "observatory--pale-limestone",
            "tidal-vessel--bronze",
            "starlink-mini--dish-front",
        ]
    );
}

#[test]
fn hmc_chunk_streamer_counts_real_m64_cells_and_cooked_10d_meshes() {
    let mut m64 = vec![0u8; 128 + 3 * 64];
    m64[0..4].copy_from_slice(b"m64\0");
    assert_eq!(super::count_m64_cells_in_container(&m64), 3);
    assert_eq!(super::count_m64_cells_in_container(b"bad"), 0);

    let mut streamer = super::HmcChunkStreamer::new();
    streamer.record_10d_slot_admitted("slot-a", &m64, true, true);
    let tel = streamer.telemetry();
    assert_eq!(tel.cooked_10d_meshes, 1);
    assert_eq!(tel.m64_cells, 3);
    assert_eq!(tel.skl1_morph_slots_preserved, 1);
    // LOD swap with 1 cell replaces previous 3 cells instead of leaking upward.
    let mut m64_lod1 = vec![0u8; 128 + 64];
    m64_lod1[0..4].copy_from_slice(b"m64\0");
    streamer.record_10d_slot_admitted("slot-a", &m64_lod1, false, false);
    assert_eq!(streamer.telemetry().cooked_10d_meshes, 1);
    assert_eq!(streamer.telemetry().m64_cells, 1);
    streamer.record_slot_id_evicted("slot-a");
    assert_eq!(streamer.telemetry().cooked_10d_meshes, 0);
    assert_eq!(streamer.telemetry().m64_cells, 0);
}

#[test]
fn turtle_rdf_lexicon_helpers_unquote_iris_and_typed_literals() {
    assert_eq!(
        strip_angle_brackets("<https://webizen.au/catalog/place/se-australia-catchment>"),
        "https://webizen.au/catalog/place/se-australia-catchment"
    );
    assert_eq!(
        strip_angle_brackets("https://webizen.au/catalog/place/se-australia-catchment"),
        "https://webizen.au/catalog/place/se-australia-catchment"
    );
    assert_eq!(
        unquote_rdf_literal("\"eucalyptus-camaldulensis\""),
        "eucalyptus-camaldulensis"
    );
    assert_eq!(
        unquote_rdf_literal("\"River Red Gum\"@en"),
        "River Red Gum"
    );
    assert_eq!(
        unquote_rdf_literal("\"-0.004673\"^^<http://www.w3.org/2001/XMLSchema#decimal>"),
        "-0.004673"
    );
    assert_eq!(
        unquote_rdf_literal("\"67\"^^<http://www.w3.org/2001/XMLSchema#integer>"),
        "67"
    );
}

#[test]
fn select_species_lod_asset_loads_textured_canonical_lod0_up_close_and_lod2_far_or_mobile() {
    let mut gum = sample_species_entry();

    let lod_near_a = select_species_effective_lod(&gum, 12.0, None, "tier-a", false);
    assert_eq!(lod_near_a, selection::LodLevel::Lod0);
    let asset_near_a = select_species_lod_asset(&gum, lod_near_a, false).expect("near lod0");
    assert!(asset_near_a.url.contains("aboveground-lod1.10d"));

    let lod_mid_a = select_species_effective_lod(&gum, 64.0, None, "tier-a", false);
    assert_eq!(lod_mid_a, selection::LodLevel::Lod1);
    let asset_mid_a = select_species_lod_asset(&gum, lod_mid_a, false).expect("mid lod1");
    assert!(asset_mid_a.url.contains("aboveground-lod1.10d"));

    let lod_far_a = select_species_effective_lod(&gum, 140.0, None, "tier-a", false);
    assert_eq!(lod_far_a, selection::LodLevel::Lod2);
    let asset_far_a = select_species_lod_asset(&gum, lod_far_a, false).expect("far lod2");
    assert!(asset_far_a.url.contains("aboveground-lod1.10d"));

    assert_eq!(
        select_species_effective_lod(&gum, 14.0, None, "tier-b", false),
        selection::LodLevel::Lod0
    );
    gum.bytes = TIER_B_HERO_LOD0_MAX_BYTES + 1024;
    assert_eq!(
        select_species_effective_lod(&gum, 14.0, None, "tier-b", false),
        selection::LodLevel::Lod1
    );

    assert_eq!(
        select_species_effective_lod(&gum, 16.0, None, "tier-c", false),
        selection::LodLevel::Lod1
    );
    let lod_far_c = select_species_effective_lod(&gum, 28.0, None, "tier-c", false);
    assert_eq!(lod_far_c, selection::LodLevel::Lod2);
    assert!(select_species_lod_asset(&gum, lod_far_c, false)
        .unwrap()
        .url
        .contains("aboveground-lod1.10d"));
}

#[test]
fn data_asset_cdn_override_prioritizes_r2_with_github_raw_fallback_and_receipt_only_ram() {
    assert_eq!(
        normalize_asset_cdn_origin(Some(" https://assets.webizen.au/ ")).as_deref(),
        Some("https://assets.webizen.au")
    );
    assert!(normalize_asset_cdn_origin(Some("http://assets.webizen.au")).is_none());

    let logical = "/intenteco/eucalyptus-camaldulensis/dist/eucalyptus-camaldulensis.10d";
    let base_cands = vec![
        logical.to_string(),
        "https://raw.githubusercontent.com/intenteco/eucalyptus-camaldulensis/main/dist/eucalyptus-camaldulensis.10d".into(),
        "https://assets.webizen.au/intenteco/eucalyptus-camaldulensis/dist/eucalyptus-camaldulensis.10d".into(),
    ];

    let with_cdn = prioritize_asset_candidates(
        logical,
        base_cands.clone(),
        Some("https://assets.webizen.au"),
        false,
    );
    assert_eq!(
        with_cdn[0],
        "https://assets.webizen.au/intenteco/eucalyptus-camaldulensis/dist/eucalyptus-camaldulensis.10d"
    );
    assert_eq!(
        with_cdn[1],
        "https://raw.githubusercontent.com/intenteco/eucalyptus-camaldulensis/main/dist/eucalyptus-camaldulensis.10d"
    );

    let without_cdn = prioritize_asset_candidates(logical, base_cands, None, false);
    assert_eq!(
        without_cdn[0],
        "https://raw.githubusercontent.com/intenteco/eucalyptus-camaldulensis/main/dist/eucalyptus-camaldulensis.10d"
    );

    let sha = "a".repeat(64);
    record_admitted_asset_receipt(&sha, 312_400, true);
    let rec = admitted_asset_receipt(&sha).expect("lightweight receipt present");
    assert!(rec.uploaded);
    assert_eq!(rec.byte_len, 312_400);
}

#[test]
fn partitions_multi_ring_flora_placements_disjointly_and_builds_rhizosphere_candidates() {
    let mk_p = |id: &str, x: f64, z: f64| Placement {
        id: id.into(),
        translation: [x, 4.0, z],
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0, 1.0, 1.0],
    };
    let placements = vec![
        mk_p("gum-hero-12m", 12.0, 0.0),
        mk_p("gum-mid-55m", 55.0, 0.0),
        mk_p("gum-far-135m", 135.0, 0.0),
        mk_p("gum-far-180m", 0.0, 180.0),
    ];
    let (near_a, far_a) = partition_species_distance_rings([0.0, 4.0, 0.0], &placements, "tier-a");
    assert_eq!(near_a.len(), 2);
    assert_eq!(far_a.len(), 2);
    assert!(near_a.iter().all(|p| !far_a.iter().any(|q| q.id == p.id)));

    let (near_b, far_b) = partition_species_distance_rings([0.0, 4.0, 0.0], &placements, "tier-b");
    assert_eq!(near_b.len(), 2);
    assert_eq!(far_b.len(), 2);

    let close_only = vec![mk_p("gum-a", 10.0, 0.0), mk_p("gum-b", 22.0, 0.0)];
    let (single_near, single_far) =
        partition_species_distance_rings([0.0, 4.0, 0.0], &close_only, "tier-a");
    assert_eq!(single_near.len(), 2);
    assert!(single_far.is_empty());

    let mut gum = sample_species_entry();
    gum.rhizosphere = None;
    let rhizo_urls = candidate_rhizosphere_urls(&gum);
    assert!(rhizo_urls.contains(
        &"/intenteco/eucalyptus-camaldulensis/dist/eucalyptus-camaldulensis-rhizosphere.10d"
            .into()
    ));
    assert!(rhizo_urls.contains(&"/intenteco/eucalyptus-camaldulensis/dist/rhizosphere.10d".into()));
}

#[test]
fn parses_real_species_catalog_and_catchment_q42_volumes() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let sp_bytes =
        std::fs::read(root.join("data/ewm/species-catalog.q42")).expect("species-catalog.q42");
    let ca_bytes = std::fs::read(root.join("data/ewm/places/se-australia-catchment.q42"))
        .expect("se-australia-catchment.q42");
    let mut host = qualia_core_db::vibe_host::PoetSnapshot::new();
    super::super::knowledge::admit(&mut host, &sp_bytes, "species-catalog", "species-catalog.q42")
        .expect("admit species-catalog.q42");
    super::super::knowledge::admit(
        &mut host,
        &ca_bytes,
        "catchment",
        "se-australia-catchment.q42",
    )
    .expect("admit se-australia-catchment.q42");
    let index = QuinIndex::from_host(&host).expect("QuinIndex");
    let species = parse_species_catalog_from_index(&index);
    assert!(
        species.len() >= 17,
        "expected >= 17 species from real .q42 volumes, got {}",
        species.len()
    );
    assert!(species.iter().any(|s| s.slug == "eucalyptus-camaldulensis"));
    assert!(species.iter().any(|s| s.slug == "themeda-triandra"));
    let placements = qindex_rel(
        &index,
        "https://webizen.au/catalog/place/se-australia-catchment",
        "hasPlacement",
    );
    assert!(
        placements.len() >= 200,
        "expected >= 200 catchment placements, got {}",
        placements.len()
    );
}
