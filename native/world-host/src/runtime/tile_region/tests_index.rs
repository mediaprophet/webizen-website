//! Unit tests for `WorldTileIndex` validation, interpolation, and C0 tile seams.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;

pub(super) const SAMPLE_SHA: &str =
    "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

pub(super) fn sample_tile_desc(
    tile_id: &str,
    grid: [i32; 2],
    origin_enu_m: [f64; 2],
    spacing_m: f64,
    grid_size: [usize; 2],
    roads: Vec<TileRoad>,
) -> TileDescriptor {
    let bytes = (grid_size[0] * grid_size[1] * 4) as u64;
    TileDescriptor {
        tile_id: tile_id.to_string(),
        grid,
        label: Some(format!("Tile {tile_id}")),
        origin_enu_m,
        spacing_m,
        grid_size,
        bounds_wgs84: None,
        heightfield: TileHeightfield {
            url: format!("/data/open-world/{tile_id}.f32"),
            sha256: SAMPLE_SHA.to_string(),
            bytes,
            encoding: HeightfieldEncoding::F32le,
            min_elev_m: Some(500.0),
            max_elev_m: Some(700.0),
        },
        terrain_mesh_10d: None,
        road_mesh_10d: None,
        roads,
        scenery: Vec::new(),
        neighbors: None,
    }
}

pub(super) fn sample_index(tiles: Vec<TileDescriptor>) -> WorldTileIndex {
    WorldTileIndex {
        schema: WORLD_TILE_INDEX_SCHEMA.to_string(),
        version: "1.0.0".to_string(),
        title: Some("Canberra Open World Test".to_string()),
        anchor_wgs84: AnchorWgs84 {
            lat: -35.29,
            lon: 149.07,
            alt_m: 541.0,
            label: Some("Canberra".to_string()),
        },
        tile_size_m: 1000.0,
        load_radius_m: 1600.0,
        evict_radius_m: 2400.0,
        max_resident_tiles: 9,
        default_spawn: "camp-clearing".to_string(),
        spawns: vec![
            TileSpawn {
                id: "camp-clearing".to_string(),
                label: "Campsite Clearing".to_string(),
                position_enu_m: [250.0, 250.0],
                heading_enu: [1.0, 0.0],
                default_mode: "drive".to_string(),
                default_rig_id: Some("passat-jayco".to_string()),
                is_camp_bay: true,
                max_rig_length_m: Some(12.5),
            },
            TileSpawn {
                id: "lookout-ridge".to_string(),
                label: "Ridge Lookout".to_string(),
                position_enu_m: [1500.0, 1500.0],
                heading_enu: [0.0, 1.0],
                default_mode: "walk".to_string(),
                default_rig_id: None,
                is_camp_bay: false,
                max_rig_length_m: None,
            },
        ],
        tiles,
        provenance: Some(TileIndexProvenance {
            sources: vec!["ELVIS 1m DEM".to_string(), "OSM Road Network".to_string()],
            licence: "CC BY 4.0".to_string(),
            generated_at: Some("2026-12-01T00:00:00Z".to_string()),
            was_derived_from: None,
            pre_upgrade_sha256: None,
        }),
        odrl_policy: None,
        maturity_tier: None,
    }
}

fn analytic_height(x: f64, z: f64) -> f32 {
    (560.0 + 18.0 * (x * 0.004).sin() + 12.0 * (z * 0.003).cos() + 0.015 * x - 0.01 * z) as f32
}

fn build_analytic_tile(desc: TileDescriptor) -> LoadedTile {
    let [nx, nz] = desc.grid_size;
    let [ox, oz] = desc.origin_enu_m;
    let sp = desc.spacing_m;
    let mut heights = Vec::with_capacity(nx * nz);
    for iz in 0..nz {
        for ix in 0..nx {
            let x = ox + ix as f64 * sp;
            let z = oz + iz as f64 * sp;
            heights.push(analytic_height(x, z));
        }
    }
    LoadedTile::from_heights(desc, heights).expect("valid analytic tile")
}

#[test]
fn validates_valid_multi_tile_index_and_json_roundtrip() {
    let mut roads = Vec::new();
    for i in 0..32 {
        roads.push(TileRoad {
            id: format!("road-{i}"),
            name: Some(format!("Track {i}")),
            points_enu_m: vec![[i as f64 * 20.0, 10.0], [i as f64 * 20.0, 990.0]],
            half_width_m: 3.5,
            surface: RoadSurfaceKind::Gravel,
            speed_limit_kmh: Some(60.0),
            caravan_suitable: true,
        });
    }
    let tiles = vec![
        sample_tile_desc("tile_0_0", [0, 0], [0.0, 0.0], 4.0, [251, 251], roads),
        sample_tile_desc("tile_1_0", [1, 0], [1000.0, 0.0], 2.0, [501, 501], vec![]),
        sample_tile_desc("tile_0_1", [0, 1], [0.0, 1000.0], 4.0, [251, 251], vec![]),
    ];
    let index = sample_index(tiles);
    let serialized = serde_json::to_string(&index).expect("serialize");
    let reg = TileRegionRegistry::from_index_json(&serialized).expect("parse & validate");
    assert_eq!(reg.index().tiles.len(), 3);
    assert_eq!(reg.index().tiles[0].roads.len(), 32);
    let total_samples: usize = reg
        .index()
        .tiles
        .iter()
        .map(|t| t.grid_size[0] * t.grid_size[1])
        .sum();
    assert!(total_samples > 512 * 512);
}

#[test]
fn rejects_invalid_schema_spacing_coords_and_byte_caps() {
    let base_tile = sample_tile_desc("tile_0_0", [0, 0], [0.0, 0.0], 10.0, [101, 101], vec![]);

    let mut bad_schema = sample_index(vec![base_tile.clone()]);
    bad_schema.schema = "webizen.drive-region/v1".into();
    assert!(TileRegionRegistry::from_index(bad_schema).is_err());

    let mut bad_coord = sample_index(vec![base_tile.clone()]);
    bad_coord.tiles[0].origin_enu_m = [f64::NAN, 0.0];
    assert!(TileRegionRegistry::from_index(bad_coord).is_err());

    let mut bad_spacing = sample_index(vec![base_tile.clone()]);
    bad_spacing.tiles[0].spacing_m = 0.5;
    assert!(TileRegionRegistry::from_index(bad_spacing).is_err());
    let mut bad_spacing_hi = sample_index(vec![base_tile.clone()]);
    bad_spacing_hi.tiles[0].spacing_m = 101.0;
    assert!(TileRegionRegistry::from_index(bad_spacing_hi).is_err());

    let mut bad_bytes = sample_index(vec![base_tile.clone()]);
    bad_bytes.tiles[0].terrain_mesh_10d = Some(TileMeshRef {
        url: "/intenteco/cotter-bend-terrain/dist/world-tiles/tile_0_0.10d".into(),
        sha256: SAMPLE_SHA.into(),
        bytes: MAX_TILE_ASSET_BYTES + 1,
    });
    assert!(TileRegionRegistry::from_index(bad_bytes).is_err());

    let mut bad_hyst = sample_index(vec![base_tile.clone()]);
    bad_hyst.load_radius_m = 2000.0;
    bad_hyst.evict_radius_m = 2000.0;
    assert!(TileRegionRegistry::from_index(bad_hyst).is_err());

    let mut bad_spawn = sample_index(vec![base_tile.clone()]);
    bad_spawn.default_spawn = "nonexistent-spawn".into();
    assert!(TileRegionRegistry::from_index(bad_spawn).is_err());

    let mut bad_url = sample_index(vec![base_tile]);
    bad_url.tiles[0].heightfield.url = "/data/../secret.f32".into();
    assert!(TileRegionRegistry::from_index(bad_url).is_err());
}

#[test]
fn diagonal_triangle_interpolation_matches_drive_region_rule() {
    let desc = sample_tile_desc("tile_diag", [0, 0], [0.0, 0.0], 10.0, [3, 3], vec![]);
    let heights = vec![
        0.0, 10.0, 20.0, // iz = 0
        20.0, 40.0, 50.0, // iz = 1
        30.0, 60.0, 80.0, // iz = 2
    ];
    let tile = LoadedTile::from_heights(desc, heights).expect("tile");

    assert!((tile.height(7.5, 2.5) - 15.0).abs() < 1e-9);
    assert!((tile.height(2.5, 7.5) - 20.0).abs() < 1e-9);
    assert!((tile.height(5.0, 5.0) - 20.0).abs() < 1e-9);
}

#[test]
fn multi_tile_2x2_height_interpolation_and_tile_id_lookup() {
    let t00 = sample_tile_desc("tile_0_0", [0, 0], [0.0, 0.0], 4.0, [251, 251], vec![]);
    let t10 = sample_tile_desc("tile_1_0", [1, 0], [1000.0, 0.0], 4.0, [251, 251], vec![]);
    let t01 = sample_tile_desc("tile_0_1", [0, 1], [0.0, 1000.0], 4.0, [251, 251], vec![]);
    let t11 = sample_tile_desc("tile_1_1", [1, 1], [1000.0, 1000.0], 4.0, [251, 251], vec![]);

    let index = sample_index(vec![t00.clone(), t10.clone(), t01.clone(), t11.clone()]);
    let mut reg = TileRegionRegistry::from_index(index).expect("registry");
    for desc in [t00, t10, t01, t11] {
        reg.insert_tile(build_analytic_tile(desc)).expect("insert");
    }

    assert_eq!(reg.tile_id_at(320.0, 410.0), Some("tile_0_0"));
    assert_eq!(reg.tile_id_at(1420.0, 210.0), Some("tile_1_0"));
    assert_eq!(reg.tile_id_at(110.0, 1780.0), Some("tile_0_1"));
    assert_eq!(reg.tile_id_at(1890.0, 1920.0), Some("tile_1_1"));
    assert_eq!(reg.tile_id_at(2500.0, 500.0), None);

    for (x, z) in [(200.0, 400.0), (1400.0, 600.0), (600.0, 1200.0), (1800.0, 1800.0)] {
        let h = reg.height_at(x, z).expect("resident height");
        assert!((h - analytic_height(x, z) as f64).abs() < 1e-5);
    }
    assert!(reg.height_at(2500.0, 500.0).is_none());
}

#[test]
fn exact_zero_seam_delta_across_adjacent_1km_tiles_east_west_and_north_south() {
    let t00 = sample_tile_desc("tile_0_0", [0, 0], [0.0, 0.0], 4.0, [251, 251], vec![]);
    let t10 = sample_tile_desc("tile_1_0", [1, 0], [1000.0, 0.0], 4.0, [251, 251], vec![]);
    let t01 = sample_tile_desc("tile_0_1", [0, 1], [0.0, 1000.0], 4.0, [251, 251], vec![]);
    let t11 = sample_tile_desc("tile_1_1", [1, 1], [1000.0, 1000.0], 4.0, [251, 251], vec![]);

    let index = sample_index(vec![t00.clone(), t10.clone(), t01.clone(), t11.clone()]);
    let mut reg = TileRegionRegistry::from_index(index).expect("registry");
    for desc in [t00, t10, t01, t11] {
        reg.insert_tile(build_analytic_tile(desc)).expect("insert");
    }

    assert_eq!(reg.seam_delta_m("tile_0_0", "tile_1_0"), Some(0.0));
    assert_eq!(reg.seam_delta_m("tile_1_0", "tile_0_0"), Some(0.0));
    assert_eq!(reg.seam_delta_m("tile_0_1", "tile_1_1"), Some(0.0));
    assert_eq!(reg.seam_delta_m("tile_0_0", "tile_0_1"), Some(0.0));
    assert_eq!(reg.seam_delta_m("tile_1_0", "tile_1_1"), Some(0.0));
    assert_eq!(reg.seam_delta_m("tile_0_0", "tile_1_1"), None);
    assert_eq!(reg.seam_delta_m("tile_0_0", "tile_0_0"), None);

    let a = reg.loaded_tile("tile_0_0").unwrap();
    let b = reg.loaded_tile("tile_1_0").unwrap();
    for step in 0..=200 {
        let z = step as f64 * 4.97;
        if z <= 1000.0 {
            assert!((a.height(1000.0, z) - b.height(1000.0, z)).abs() < 1e-12);
        }
    }
}

#[test]
fn seam_delta_detects_elevation_mismatch_on_shared_edge() {
    let t00 = sample_tile_desc("tile_0_0", [0, 0], [0.0, 0.0], 100.0, [11, 11], vec![]);
    let t10 = sample_tile_desc("tile_1_0", [1, 0], [1000.0, 0.0], 100.0, [11, 11], vec![]);
    let index = sample_index(vec![t00.clone(), t10.clone()]);
    let mut reg = TileRegionRegistry::from_index(index).expect("registry");

    let a = LoadedTile::from_heights(t00, vec![550.0_f32; 121]).expect("a");
    let mut heights_b = vec![550.0_f32; 121];
    heights_b[5 * 11] = 550.35;
    let b = LoadedTile::from_heights(t10, heights_b).expect("b");

    reg.insert_tile(a).unwrap();
    reg.insert_tile(b).unwrap();

    let delta = reg.seam_delta_m("tile_0_0", "tile_1_0").expect("seam");
    assert!((delta - 0.35).abs() < 1e-4, "expected 0.35 m step, got {delta}");
}
