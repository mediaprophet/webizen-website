//! Unit tests for GIS tile coordinates, 3x3 active ring LRU, and corridor placements.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#[cfg(target_arch = "wasm32")]
use super::super::catalog::{Aabb, CatalogEntry};
#[cfg(target_arch = "wasm32")]
use super::super::ocs_frames::ScaleRegime;
use super::*;

#[cfg(target_arch = "wasm32")]
fn unit_entry() -> CatalogEntry {
    CatalogEntry {
        entry_id: 1,
        scene_id: "unit".into(),
        place_id: "canberra-public-reference".into(),
        url: "/intenteco/cotter-bend-terrain/dist/unit.10d".into(),
        sha256: "00".into(),
        bytes: 1,
        triangles: 1,
        vertices: 1,
        role: "Base".into(),
        obligation: "Mandatory".into(),
        aabb: Some(Aabb {
            min: [-0.5, -0.5, -0.5],
            max: [0.5, 0.5, 0.5],
        }),
        tiles: vec![(0, 0)],
    }
}

#[test]
fn tile_xz_is_floor_division_not_xor() {
    assert_eq!(TILE_METRES, 100.0);
    assert_eq!(tile_xz(0.0, 0.0), (0, 0));
    assert_eq!(tile_xz(100.0, 0.0), (1, 0));
    assert_eq!(tile_xz(-0.1, -0.1), (-1, -1));
    assert_eq!(tile_xz(100.0, 200.0), (1, 2));
    assert_eq!(tile_xz(250.0, -150.0), (2, -2));
}

#[test]
fn camera_pose_copies_xz_yaw_pitch_without_zoom() {
    let pose = camera_pose([12.5, 99.0, -3.25], 1.5, -0.25);
    assert_eq!(pose.x, 12.5);
    assert_eq!(pose.z, -3.25);
    assert_eq!(pose.yaw, 1.5);
    assert_eq!(pose.pitch, -0.25);
    assert_eq!(pose.y, 99.0);
}

#[test]
fn aabb_overlaps_unit_at_origin_within_80m() {
    let pose = camera_pose([0.0, 0.0, 0.0], 0.0, 0.0);
    assert!(aabb_overlaps(
        [-0.5, -0.5, -0.5],
        [0.5, 0.5, 0.5],
        &pose,
        DEFAULT_RADIUS_M
    ));
    assert!(!aabb_overlaps(
        [200.0, -1.0, 200.0],
        [201.0, 1.0, 201.0],
        &pose,
        DEFAULT_RADIUS_M
    ));
}

#[cfg(target_arch = "wasm32")]
#[test]
fn overlapping_entries_windows_to_max_window() {
    let pose = camera_pose([0.0, 0.0, 0.0], 0.0, 0.0);
    let entries: Vec<CatalogEntry> = (0..MAX_WINDOW + 1).map(|_| unit_entry()).collect();
    let window = overlapping_entries(&entries, &pose, DEFAULT_RADIUS_M);
    assert_eq!(MAX_WINDOW, 64);
    assert_eq!(window.len(), MAX_WINDOW);
}

#[cfg(target_arch = "wasm32")]
#[test]
fn scale_regime_tile_and_radius_are_monotonic() {
    assert_eq!(tile_size_for_regime(ScaleRegime::LocalEnu), 100.0);
    assert_eq!(radius_for_regime(ScaleRegime::LocalEnu), 80.0);
    assert!(
        tile_size_for_regime(ScaleRegime::LocalEnu)
            < tile_size_for_regime(ScaleRegime::PlanetaryWgs84)
    );
    assert!(
        tile_size_for_regime(ScaleRegime::PlanetaryWgs84)
            < tile_size_for_regime(ScaleRegime::HeliocentricIcrf)
    );
    assert!(
        tile_size_for_regime(ScaleRegime::HeliocentricIcrf)
            < tile_size_for_regime(ScaleRegime::GalacticCosmos)
    );
    assert!(
        radius_for_regime(ScaleRegime::LocalEnu)
            < radius_for_regime(ScaleRegime::PlanetaryWgs84)
    );
    assert!(
        radius_for_regime(ScaleRegime::PlanetaryWgs84)
            < radius_for_regime(ScaleRegime::HeliocentricIcrf)
    );
    assert!(
        radius_for_regime(ScaleRegime::HeliocentricIcrf)
            < radius_for_regime(ScaleRegime::GalacticCosmos)
    );
    assert_eq!(
        tile_xz_for_regime(
            88_500_030_005.59,
            47_161_666_865.26,
            ScaleRegime::HeliocentricIcrf
        ),
        (88, 47)
    );
}

#[test]
fn active_tile_ring_3x3_tracks_entering_departing_and_lru_eviction() {
    let mut ring = ActiveTileRing::new(9);

    // Initial spawn at Forest Campsite (tile 0, 0) -> 9 entering, 0 departing.
    let d0 = ring.update_for_position(50.0, 50.0, 0);
    assert_eq!(d0.center, TileCoord::new(0, 0, 0));
    assert_eq!(d0.active.len(), 9);
    assert_eq!(d0.entering.len(), 9);
    assert!(d0.departing.is_empty());
    assert!(d0.lru_evicted.is_empty());

    // Moving inside the same tile produces a no-op delta.
    let d_same = ring.update_for_position(75.0, 20.0, 0);
    assert!(d_same.entering.is_empty());
    assert!(d_same.departing.is_empty());

    // Stepping east into RoadCorridor (tile 1, 0) -> 3 entering (tx=2), 3 departing (tx=-1).
    let d1 = ring.update_for_position(150.0, 50.0, 0);
    assert_eq!(d1.center, TileCoord::new(1, 0, 0));
    assert_eq!(d1.active.len(), 9);
    assert_eq!(d1.entering.len(), 3);
    assert_eq!(d1.departing.len(), 3);
    assert!(d1.entering.iter().all(|t| t.tx == 2));
    assert!(d1.departing.iter().all(|t| t.tx == -1));
    assert_eq!(d1.lru_evicted.len(), 3);
    assert!(d1.lru_evicted.iter().all(|t| t.tx == -1));
}

#[test]
fn corridor_classification_spans_forest_campsite_road_and_community_grounds() {
    assert_eq!(
        classify_corridor_tile(TileCoord::new(0, 0, 0)),
        CorridorZone::ForestCampsite
    );
    assert_eq!(
        classify_corridor_tile(TileCoord::new(0, 1, 0)),
        CorridorZone::RiparianCreek
    );
    assert_eq!(
        classify_corridor_tile(TileCoord::new(1, 0, 0)),
        CorridorZone::RoadCorridor
    );
    assert_eq!(
        classify_corridor_tile(TileCoord::new(2, 0, 0)),
        CorridorZone::RoadCorridor
    );
    assert_eq!(
        classify_corridor_tile(TileCoord::new(1, 1, 0)),
        CorridorZone::MontaneSlope
    );
    assert_eq!(
        classify_corridor_tile(TileCoord::new(3, 0, 0)),
        CorridorZone::TownOutskirtsCommunityGrounds
    );
}

#[test]
fn dataset_driven_placements_are_deterministic_and_keep_roads_and_oval_clear() {
    let road_tile = TileCoord::new(1, 0, 0);
    let road_profile = corridor_tile_profile(road_tile);
    let p1 = generate_tile_placements(road_tile, &road_profile, 0xCAFE_BABE);
    let p2 = generate_tile_placements(road_tile, &road_profile, 0xCAFE_BABE);
    assert_eq!(p1, p2, "placement generation must be strictly deterministic");
    assert!(!p1.is_empty());

    // Road centreline at z_local = 50.0, half_width = 6.5 -> no trees within 9.5 m of centreline.
    let rz = road_profile.road_centreline_z_local.unwrap();
    for inst in &p1 {
        let lz = inst.world_pos[2] - road_tile.world_origin_xz().1;
        if matches!(
            inst.stratum,
            EcologicalStratum::CanopyTree | EcologicalStratum::SubcanopyTree
        ) {
            assert!(
                (lz - rz).abs() >= road_profile.road_half_width_m + 3.0 - 1e-4,
                "tree {} encroached on road centreline at lz={lz}",
                inst.species_slug
            );
        }
    }

    // Community Grounds (3, 0) must keep cleared oval paddock + gravel loop + shelter pad free of trees!
    let cg_tile = TileCoord::new(3, 0, 0);
    let cg_profile = corridor_tile_profile(cg_tile);
    let cg_placements = generate_tile_placements(cg_tile, &cg_profile, 0x15B0_2026);
    let cg = cg_profile.community_grounds.as_ref().unwrap();
    let (ox, oz) = cg_tile.world_origin_xz();

    let mut has_tree = false;
    let mut has_grass = false;
    let mut has_fauna = false;
    for inst in &cg_placements {
        let lx = inst.world_pos[0] - ox;
        let lz = inst.world_pos[2] - oz;
        match inst.stratum {
            EcologicalStratum::CanopyTree | EcologicalStratum::SubcanopyTree => {
                has_tree = true;
                let dist_oval = ((lx - cg.cleared_oval_center_local[0]).powi(2)
                    + (lz - cg.cleared_oval_center_local[1]).powi(2))
                .sqrt();
                let dist_shelter = ((lx - cg.shelter_pad_local[0]).powi(2)
                    + (lz - cg.shelter_pad_local[1]).powi(2))
                .sqrt();
                assert!(
                    dist_oval >= cg.gravel_loop_outer_m + 2.0 - 1e-4,
                    "tree placed inside Community Grounds cleared oval/gravel loop (dist={dist_oval})"
                );
                assert!(
                    dist_shelter >= cg.shelter_pad_radius_m + 3.0 - 1e-4,
                    "tree placed inside Community Grounds shelter pad (dist={dist_shelter})"
                );
            }
            EcologicalStratum::GrassTussock => has_grass = true,
            EcologicalStratum::Fauna => has_fauna = true,
            EcologicalStratum::Shrub => {}
        }
    }
    assert!(has_tree, "Community Grounds perimeter must still include trees");
    assert!(has_grass, "Community Grounds must include native grass tussocks");
    assert!(has_fauna, "Community Grounds must include native fauna");
}
