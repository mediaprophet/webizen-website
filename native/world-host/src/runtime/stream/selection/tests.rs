//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Unit tests for `stream::selection`.

use super::*;
#[cfg(target_arch = "wasm32")]
use super::super::super::catalog::{Aabb, Candidate, CatalogEntry, Place, SparqlJoin};
#[cfg(target_arch = "wasm32")]
use super::super::super::gis_join::MAX_WINDOW;

#[cfg(target_arch = "wasm32")]
const CAMPER: &str = "vintage-windup-camper--chassis";
#[cfg(target_arch = "wasm32")]
const FIELD_STUDIO_PLACE: &str = "field-studio";
#[cfg(target_arch = "wasm32")]
const ORIGIN: [f32; 3] = [0.0, 0.0, 0.0];

#[cfg(target_arch = "wasm32")]
fn place(id: &str, base: &[&str], enhancement: &[&str]) -> Place {
    Place {
        id: id.into(),
        title: id.into(),
        crs: "EPSG:4326".into(),
        bbox_wsen: [0.0; 4],
        elevation_m: [0.0; 2],
        gis_terrain_id: "canberra-reference-terrain".into(),
        authored_ground_id: "habitat-terrain".into(),
        usri: "urn:omni:v1:physical:observable:standard:earth:wgs84".into(),
        realm_class: "physical".into(),
        colocated: Vec::new(),
        base: base.iter().map(|s| (*s).to_string()).collect(),
        enhancement: enhancement.iter().map(|s| (*s).to_string()).collect(),
    }
}

#[cfg(target_arch = "wasm32")]
fn entry(scene_id: &str, role: &str, place_id: &str) -> CatalogEntry {
    CatalogEntry {
        entry_id: 1,
        scene_id: scene_id.into(),
        place_id: place_id.into(),
        url: format!("/intenteco/cotter-bend-terrain/dist/{scene_id}.10d"),
        sha256: "00".into(),
        bytes: 1,
        triangles: 1,
        vertices: 1,
        role: role.into(),
        obligation: if role == "Enhancement" {
            "Optional".into()
        } else {
            "Mandatory".into()
        },
        aabb: Some(Aabb {
            min: [-1.0, 0.0, -1.0],
            max: [1.0, 4.0, 1.0],
        }),
        tiles: vec![(0, 0)],
    }
}

#[cfg(target_arch = "wasm32")]
fn catalog() -> super::super::super::catalog::Catalog {
    let first_paint = vec![
        "canberra-reference-terrain".into(),
        "habitat-terrain".into(),
        "prototype-eucalyptus-lush-mid".into(),
        CAMPER.into(),
    ];
    let paint_refs: Vec<&str> = first_paint.iter().map(String::as_str).collect();
    super::super::super::catalog::Catalog {
        schema: "webizen.ewm-catalog/v1".into(),
        pack_id: "test".into(),
        inner_ranges: false,
        streaming_default: false,
        places: vec![
            place("field-studio", &paint_refs, &["field-studio-operator-awning"]),
            place(
                "river",
                &[
                    "canberra-reference-terrain",
                    "habitat-terrain",
                    "prototype-eucalyptus-lush-mid",
                    "tidal-vessel--bronze",
                ],
                &[],
            ),
        ],
        candidate: Candidate {
            descriptor_sha384: "00".repeat(48),
            context_sha384: "00".repeat(48),
            generation: 1,
            entries: 4,
        },
        first_paint: first_paint.clone(),
        entries: vec![
            entry("canberra-reference-terrain", "Base", "field-studio"),
            entry("habitat-terrain", "Base", "field-studio"),
            entry("prototype-eucalyptus-lush-mid", "Base", "field-studio"),
            entry(CAMPER, "Base", "field-studio"),
            entry("tidal-vessel--bronze", "Base", "river"),
            entry("field-studio-operator-awning", "Enhancement", "field-studio"),
            entry("car-passat-b7--rubber", "Enhancement", "canberra-public-reference"),
        ],
        edges: Vec::new(),
        declared_bytes: 1,
        declared_triangles: 1,
        declared_vertices: 1,
        join: SparqlJoin {
            engine: "GraphDatabase.sparql".into(),
            gis_place: "canberra-public-reference".into(),
            gis_terrain: "canberra-reference-terrain".into(),
            first_paint,
            sparql_hits: 4,
        },
    }
}

#[cfg(target_arch = "wasm32")]
#[test]
fn compose_window_river_omits_camper_that_field_studio_keeps() {
    let catalog = catalog();
    let studio = compose_window(&catalog, "field-studio", ORIGIN, 0.0, 0.0);
    let river = compose_window(&catalog, "river", ORIGIN, 0.0, 0.0);
    assert!(studio.ids.contains(&CAMPER.to_string()));
    assert!(
        !river.ids.contains(&CAMPER.to_string()),
        "river Base does not name the camper, so compose_window must omit it"
    );
    assert!(river.ids.contains(&"tidal-vessel--bronze".to_string()));
    assert_eq!(river.place_id, "river");
    assert!(river.ids.len() <= MAX_WINDOW);
}

#[cfg(target_arch = "wasm32")]
#[test]
fn field_studio_boot_window_still_uses_first_paint() {
    let catalog = catalog();
    let boot = live_selection_from_catalog(&catalog, ORIGIN, 0.0, 0.0);
    assert_eq!(boot.place_id, FIELD_STUDIO_PLACE);
    assert_eq!(
        &boot.ids[..catalog.first_paint.len()],
        catalog.first_paint.as_slice()
    );
    assert!(boot.ids.contains(&CAMPER.to_string()));
}

#[cfg(target_arch = "wasm32")]
#[test]
fn plan_place_change_omits_camper_and_fetches_river_members() {
    let catalog = catalog();
    let studio = compose_window(&catalog, "field-studio", ORIGIN, 0.0, 0.0);
    let change = plan_place_change(&catalog, "river", ORIGIN, 0.0, 0.0, &studio.ids);
    assert!(change.omitted.iter().any(|id| id == CAMPER));
    assert!(change.missing.iter().any(|id| id == "tidal-vessel--bronze"));
    assert_eq!(change.place_id, "river");
    assert_eq!(V1_UNLOAD, "omit-and-rebuild");
}

#[test]
fn tier_a_lod_hysteresis_prevents_boundary_thrashing() {
    let mut lod = select_lod_for_distance(15.0, None, "TierA", false);
    assert_eq!(lod, LodLevel::Lod0);

    lod = select_lod_for_distance(39.5, Some(lod), "TierA", false);
    assert_eq!(lod, LodLevel::Lod0);

    lod = select_lod_for_distance(41.5, Some(lod), "TierA", false);
    assert_eq!(lod, LodLevel::Lod1);

    for &d in &[40.2, 38.0, 36.5, 35.1] {
        lod = select_lod_for_distance(d, Some(lod), "TierA", false);
        assert_eq!(lod, LodLevel::Lod1);
    }

    lod = select_lod_for_distance(34.5, Some(lod), "TierA", false);
    assert_eq!(lod, LodLevel::Lod0);

    lod = select_lod_for_distance(112.0, Some(LodLevel::Lod1), "tier-a", false);
    assert_eq!(lod, LodLevel::Lod1);
    lod = select_lod_for_distance(119.5, Some(lod), "tier-a", false);
    assert_eq!(lod, LodLevel::Lod2);
    lod = select_lod_for_distance(108.0, Some(lod), "tier-a", false);
    assert_eq!(lod, LodLevel::Lod2);
    lod = select_lod_for_distance(100.5, Some(lod), "tier-a", false);
    assert_eq!(lod, LodLevel::Lod1);
}

#[test]
fn tier_b_hero_lod0_and_tier_c_25m_hysteresis_follow_device_ceiling_law() {
    for tier in ["TierB", "tier-b"] {
        let mut lod = select_lod_for_distance(12.0, None, tier, false);
        assert_eq!(lod, LodLevel::Lod0);
        lod = select_lod_for_distance(20.5, Some(lod), tier, false);
        assert_eq!(lod, LodLevel::Lod0);
        lod = select_lod_for_distance(22.0, Some(lod), tier, false);
        assert_eq!(lod, LodLevel::Lod1);
        lod = select_lod_for_distance(19.5, Some(lod), tier, false);
        assert_eq!(lod, LodLevel::Lod1);
        lod = select_lod_for_distance(18.0, Some(lod), tier, false);
        assert_eq!(lod, LodLevel::Lod0);

        let clamped = select_lod_with_device_floor(5.0, None, tier, LodLevel::Lod1, false);
        assert_eq!(clamped, LodLevel::Lod1);

        lod = select_lod_for_distance(78.0, Some(LodLevel::Lod1), tier, false);
        assert_eq!(lod, LodLevel::Lod1);
        lod = select_lod_for_distance(82.0, Some(lod), tier, false);
        assert_eq!(lod, LodLevel::Lod2);
        lod = select_lod_for_distance(72.0, Some(lod), tier, false);
        assert_eq!(lod, LodLevel::Lod2);
        lod = select_lod_for_distance(68.5, Some(lod), tier, false);
        assert_eq!(lod, LodLevel::Lod1);
    }

    for tier in ["TierC", "tier-c", "tier-d", "webgl2"] {
        let mut lod = select_lod_for_distance(10.0, None, tier, false);
        assert_eq!(lod, LodLevel::Lod1);
        assert_eq!(
            select_lod_for_distance(25.0, None, tier, false),
            LodLevel::Lod2
        );
        lod = select_lod_for_distance(26.0, Some(lod), tier, false);
        assert_eq!(lod, LodLevel::Lod1);
        lod = select_lod_for_distance(27.2, Some(lod), tier, false);
        assert_eq!(lod, LodLevel::Lod2);
        lod = select_lod_for_distance(24.5, Some(lod), tier, false);
        assert_eq!(lod, LodLevel::Lod2);
        lod = select_lod_for_distance(22.8, Some(lod), tier, false);
        assert_eq!(lod, LodLevel::Lod1);
        assert_eq!(
            select_lod_with_device_floor(8.0, None, tier, LodLevel::Lod2, false),
            LodLevel::Lod2
        );
    }
}

#[test]
fn rhizosphere_mode_pairs_aboveground_lod1_with_subterranean_layer() {
    let active = select_flora_layers(12.0, None, "TierA", true);
    assert_eq!(active.aboveground_lod, LodLevel::Lod1);
    assert_eq!(active.aboveground_layer, "aboveground_lod1");
    assert_eq!(active.subterranean_layer, Some("rhizosphere"));
    let urls = active.asset_urls("eucalyptus-blakelyi");
    assert_eq!(
        urls,
        vec![
            "/intenteco/eucalyptus-blakelyi/aboveground_lod1.10d",
            "/intenteco/eucalyptus-blakelyi/rhizosphere.10d",
        ]
    );
    assert!(urls.iter().all(|u| static_member_url(u)));

    let inactive = select_flora_layers(12.0, None, "TierA", false);
    assert_eq!(inactive.aboveground_lod, LodLevel::Lod0);
    assert_eq!(inactive.aboveground_layer, "aboveground_lod0");
    assert_eq!(inactive.subterranean_layer, None);

    let far = select_flora_layers(125.0, Some(LodLevel::Lod1), "TierA", true);
    assert_eq!(far.aboveground_lod, LodLevel::Lod2);
    assert_eq!(far.aboveground_layer, "aboveground_lod2");
    assert_eq!(far.subterranean_layer, None);
}

#[test]
fn frustum_hysteresis_avoids_edge_popping() {
    assert!(!is_in_frustum_with_hysteresis(
        [1.10, 0.0],
        25.0,
        false,
        150.0
    ));
    assert!(is_in_frustum_with_hysteresis(
        [1.10, 0.0],
        25.0,
        true,
        150.0
    ));
    assert!(!is_in_frustum_with_hysteresis(
        [1.25, 0.0],
        25.0,
        true,
        150.0
    ));
}

#[test]
fn first_paint_is_not_an_immortal_window_invariant() {
    let src = concat!(
        include_str!("mod.rs"),
        include_str!("window.rs"),
        include_str!("planner.rs")
    );
    let stays = format!("{} stays in the window", "First-paint");
    let always = format!("{} is always the base", "First-paint");
    let car = format!("if id == \"{}\"", "car");
    assert!(src.contains("pub fn compose_window"));
    assert!(src.contains("FetchRangeService"));
    assert!(!src.contains(&format!("fn bytes_{}", "range")));
    assert!(!src.contains(&stays));
    assert!(!src.contains(&always));
    assert!(!src.contains(&car));
    assert!(src.contains("must keep streaming.default false"));
    assert!(src.contains("must keep inner_ranges false"));
}

#[test]
fn admit_prepared_keeps_loaded_receipt_when_catalog_triangles_differ() {
    let src = concat!(
        include_str!("mod.rs"),
        include_str!("window.rs"),
        include_str!("planner.rs")
    );
    assert!(src.contains("triangle_mismatch"));
    assert!(src.contains("load_scene_assets"));
    assert!(
        src.contains("Native GPU subset triangle total differs from the live window catalog sum"),
        "keep the mismatch phrase on the receipt so Pack-up can still rebind"
    );
    let load = src
        .find("let uploaded = portal.load_scene_assets")
        .expect("admit_prepared loads before it returns");
    let ret_err = src[load..].find("return Err(err(\n            \"Native GPU subset triangle total");
    assert!(
        ret_err.is_none(),
        "do not drop the loaded receipt on a catalog triangle mismatch"
    );
}

#[test]
fn multi_tile_ring_transition_streams_corridor_and_evicts_departing_column() {
    let init = plan_multi_tile_ring_transition(&[], (0, 0));
    assert_eq!(init.active_ring.len(), 9);
    assert_eq!(init.entering.len(), 9);
    assert!(init.departing.is_empty());
    assert!(init.retained.is_empty());

    let step1 = plan_multi_tile_ring_transition(&init.active_ring, (1, 0));
    assert_eq!(step1.active_ring.len(), 9);
    assert_eq!(step1.retained.len(), 6);
    assert_eq!(step1.entering, vec![(2, -1), (2, 0), (2, 1)]);
    assert_eq!(step1.departing, vec![(-1, -1), (-1, 0), (-1, 1)]);

    let step2 = plan_multi_tile_ring_transition(&step1.active_ring, (2, 0));
    let step3 = plan_multi_tile_ring_transition(&step2.active_ring, (3, 0));
    assert_eq!(step3.center, (3, 0));
    assert_eq!(step3.entering, vec![(4, -1), (4, 0), (4, 1)]);
    assert_eq!(step3.departing, vec![(1, -1), (1, 0), (1, 1)]);
}
