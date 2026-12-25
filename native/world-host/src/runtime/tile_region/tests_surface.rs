//! Unit tests for road surfaces, spawns, eviction, f32le, and `.m64` strata tiles.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::vehicle::SurfaceType;
use super::tests_index::{sample_index, sample_tile_desc};
use super::*;

#[test]
fn road_surface_classification_covers_bitumen_gravel_grass_silt_and_creek_bank() {
    let roads = vec![
        TileRoad {
            id: "highway-bitumen".into(),
            name: Some("Cotter Road".into()),
            points_enu_m: vec![[0.0, 100.0], [1000.0, 100.0]],
            half_width_m: 6.0,
            surface: RoadSurfaceKind::Bitumen,
            speed_limit_kmh: Some(80.0),
            caravan_suitable: true,
        },
        TileRoad {
            id: "fire-trail-gravel".into(),
            name: Some("Pine Trail".into()),
            points_enu_m: vec![[0.0, 300.0], [1000.0, 300.0]],
            half_width_m: 4.0,
            surface: RoadSurfaceKind::Gravel,
            speed_limit_kmh: Some(40.0),
            caravan_suitable: true,
        },
        TileRoad {
            id: "floodplain-silt".into(),
            name: None,
            points_enu_m: vec![[0.0, 500.0], [1000.0, 500.0]],
            half_width_m: 5.0,
            surface: RoadSurfaceKind::Silt,
            speed_limit_kmh: None,
            caravan_suitable: false,
        },
        TileRoad {
            id: "creek-crossing".into(),
            name: None,
            points_enu_m: vec![[0.0, 700.0], [1000.0, 700.0]],
            half_width_m: 3.0,
            surface: RoadSurfaceKind::CreekBank,
            speed_limit_kmh: None,
            caravan_suitable: false,
        },
    ];
    let desc = sample_tile_desc("tile_0_0", [0, 0], [0.0, 0.0], 100.0, [11, 11], roads);
    let index = sample_index(vec![desc.clone()]);
    let mut reg = TileRegionRegistry::from_index(index).expect("registry");
    reg.insert_tile(LoadedTile::from_heights(desc, vec![550.0; 121]).unwrap())
        .unwrap();

    assert_eq!(reg.surface_at(500.0, 103.0), SurfaceType::BitumenRoad);
    assert_eq!(reg.surface_at(500.0, 107.0), SurfaceType::GrassClearing);
    assert_eq!(reg.surface_at(500.0, 302.5), SurfaceType::GravelTrack);
    assert_eq!(reg.surface_at(500.0, 504.0), SurfaceType::AlluvialSilt);
    assert_eq!(reg.surface_at(500.0, 702.0), SurfaceType::CreekBank);
    assert_eq!(reg.surface_at(500.0, 900.0), SurfaceType::GrassClearing);
}

#[test]
fn road_junction_prefers_bitumen_over_gravel_regardless_of_order() {
    let roads = vec![
        TileRoad {
            id: "gravel-cross".into(),
            name: None,
            points_enu_m: vec![[500.0, 0.0], [500.0, 1000.0]],
            half_width_m: 5.0,
            surface: RoadSurfaceKind::Gravel,
            speed_limit_kmh: None,
            caravan_suitable: true,
        },
        TileRoad {
            id: "bitumen-main".into(),
            name: None,
            points_enu_m: vec![[0.0, 500.0], [1000.0, 500.0]],
            half_width_m: 6.0,
            surface: RoadSurfaceKind::Bitumen,
            speed_limit_kmh: Some(80.0),
            caravan_suitable: true,
        },
    ];
    let desc = sample_tile_desc("tile_0_0", [0, 0], [0.0, 0.0], 100.0, [11, 11], roads);
    let index = sample_index(vec![desc.clone()]);
    let mut reg = TileRegionRegistry::from_index(index).expect("registry");
    reg.insert_tile(LoadedTile::from_heights(desc, vec![550.0; 121]).unwrap())
        .unwrap();

    assert_eq!(reg.surface_at(500.0, 500.0), SurfaceType::BitumenRoad);
    assert_eq!(reg.surface_at(500.0, 200.0), SurfaceType::GravelTrack);
}

#[test]
fn spawn_lookup_and_default_spawn() {
    let desc = sample_tile_desc("tile_0_0", [0, 0], [0.0, 0.0], 100.0, [11, 11], vec![]);
    let reg = TileRegionRegistry::from_index(sample_index(vec![desc])).expect("registry");

    let def = reg.default_spawn().expect("default spawn");
    assert_eq!(def.id, "camp-clearing");
    assert!(def.is_camp_bay);
    assert_eq!(def.default_mode, "drive");

    let ridge = reg.spawn_by_id("lookout-ridge").expect("ridge spawn");
    assert_eq!(ridge.position_enu_m, [1500.0, 1500.0]);
    assert!(!ridge.is_camp_bay);

    assert!(reg.spawn_by_id("does-not-exist").is_none());
}

#[test]
fn tile_eviction_clears_height_surface_and_reclaims_bytes() {
    let road = TileRoad {
        id: "r1".into(),
        name: None,
        points_enu_m: vec![[100.0, 100.0], [900.0, 100.0]],
        half_width_m: 5.0,
        surface: RoadSurfaceKind::Bitumen,
        speed_limit_kmh: Some(60.0),
        caravan_suitable: true,
    };
    let t00 = sample_tile_desc("tile_0_0", [0, 0], [0.0, 0.0], 100.0, [11, 11], vec![road]);
    let t10 = sample_tile_desc("tile_1_0", [1, 0], [1000.0, 0.0], 100.0, [11, 11], vec![]);
    let index = sample_index(vec![t00.clone(), t10.clone()]);
    let mut reg = TileRegionRegistry::from_index(index).expect("registry");

    let tile0 = LoadedTile::from_heights(t00, vec![550.0; 121]).unwrap();
    let tile1 = LoadedTile::from_heights(t10, vec![560.0; 121]).unwrap();
    let expected_each = tile0.byte_footprint();
    assert_eq!(expected_each, 121 * 4);

    reg.insert_tile(tile0).unwrap();
    reg.insert_tile(tile1).unwrap();
    assert_eq!(reg.loaded_count(), 2);
    assert_eq!(reg.resident_bytes(), expected_each * 2);
    assert_eq!(reg.height_at(500.0, 100.0), Some(550.0));
    assert_eq!(reg.surface_at(500.0, 100.0), SurfaceType::BitumenRoad);

    let evicted = reg.evict_tile("tile_0_0");
    assert!(evicted.is_some());
    assert_eq!(reg.loaded_count(), 1);
    assert_eq!(reg.resident_bytes(), expected_each);
    assert!(reg.height_at(500.0, 100.0).is_none());
    assert_eq!(reg.surface_at(500.0, 100.0), SurfaceType::GrassClearing);
    assert_eq!(reg.loaded_tile_id_at(500.0, 100.0), None);
    assert_eq!(reg.tile_id_at(500.0, 100.0), Some("tile_0_0"));
    assert_eq!(reg.height_at(1500.0, 500.0), Some(560.0));
    assert!(reg.seam_delta_m("tile_0_0", "tile_1_0").is_none());
}

#[test]
fn from_f32le_decodes_payload_and_rejects_corrupt_data() {
    let desc = sample_tile_desc("tile_raw", [0, 0], [0.0, 0.0], 50.0, [3, 3], vec![]);
    let samples = [540.0_f32, 541.5, 543.0, 542.0, 544.25, 546.0, 545.0, 547.5, 550.0];
    let mut raw = Vec::with_capacity(samples.len() * 4);
    for s in samples {
        raw.extend_from_slice(&s.to_le_bytes());
    }
    let tile = LoadedTile::from_f32le(desc.clone(), &raw).expect("decode f32le");
    assert!((tile.height(50.0, 50.0) - 544.25).abs() < 1e-6);

    assert!(LoadedTile::from_f32le(desc.clone(), &raw[..raw.len() - 4]).is_err());

    let mut bad_nan = raw.clone();
    bad_nan[0..4].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(LoadedTile::from_f32le(desc.clone(), &bad_nan).is_err());

    let other = sample_tile_desc("tile_other", [9, 9], [9000.0, 9000.0], 50.0, [3, 3], vec![]);
    let mut reg = TileRegionRegistry::from_index(sample_index(vec![desc])).unwrap();
    let rogue = LoadedTile::from_heights(other, vec![550.0; 9]).unwrap();
    assert!(reg.insert_tile(rogue).is_err());
}

#[test]
fn from_m64_decodes_height_hydrology_soil_shear_and_normalizes_subterranean_datum() {
    use super::super::plenum_world::{m64_crc32c, M64_CONTAINER_MAGIC, M64_MODE_STRATA_COLUMN};

    let nx = 8usize;
    let nz = 8usize;
    let rec_count = nx * nz;
    let total_bytes = 64 + 64 + rec_count * 64;
    let mut raw = vec![0u8; total_bytes];
    raw[0..4].copy_from_slice(&M64_CONTAINER_MAGIC);
    raw[4..8].copy_from_slice(&2u32.to_le_bytes());
    raw[8..16].copy_from_slice(&64u64.to_le_bytes());
    raw[16..24].copy_from_slice(&(total_bytes as u64).to_le_bytes());
    raw[24..28].copy_from_slice(&(-35.3240_f32).to_le_bytes());
    raw[28..32].copy_from_slice(&148.9480_f32.to_le_bytes());
    raw[32..36].copy_from_slice(&(-300.0_f32).to_le_bytes());
    raw[36..40].copy_from_slice(&1.0_f32.to_le_bytes());
    raw[40..48].copy_from_slice(&64u64.to_le_bytes());
    raw[48..56].copy_from_slice(&1u64.to_le_bytes());
    let mut hdr_crc_in = Vec::with_capacity(60);
    hdr_crc_in.extend_from_slice(&raw[0..56]);
    hdr_crc_in.extend_from_slice(&raw[60..64]);
    let h_crc = m64_crc32c(&hdr_crc_in);
    raw[56..60].copy_from_slice(&h_crc.to_le_bytes());

    {
        let row = &mut raw[64..128];
        row[24..32].copy_from_slice(&128u64.to_le_bytes());
        row[32..36].copy_from_slice(&((rec_count * 64) as u32).to_le_bytes());
        row[36..40].copy_from_slice(&(rec_count as u32).to_le_bytes());
        row[40..44].copy_from_slice(&7844u32.to_le_bytes());
        row[46] = M64_MODE_STRATA_COLUMN;
        row[47] = 0;
        let r_crc = m64_crc32c(&row[..60]);
        row[60..64].copy_from_slice(&r_crc.to_le_bytes());
    }

    for iz in 0..nz {
        for ix in 0..nx {
            let idx = iz * nx + ix;
            let rec = &mut raw[128 + idx * 64..128 + (idx + 1) * 64];
            let elev_mm = -301_500 + ((ix + iz) as i32) * 500;
            let depth_mm: u16 = if ix == 3 { 720 } else { 0 };
            let shear_kpa: u16 = if ix == 6 { 950 } else { 65 };
            rec[0..4].copy_from_slice(&elev_mm.to_le_bytes());
            rec[6..8].copy_from_slice(&depth_mm.to_le_bytes());
            rec[8..10].copy_from_slice(&0i16.to_le_bytes());
            rec[10..12].copy_from_slice(&480i16.to_le_bytes());
            rec[52..54].copy_from_slice(&shear_kpa.to_le_bytes());
            let c_crc = m64_crc32c(&rec[..60]);
            rec[60..64].copy_from_slice(&c_crc.to_le_bytes());
        }
    }

    let mut desc = sample_tile_desc("tile_m64", [0, 0], [0.0, 0.0], 10.0, [nx, nz], vec![]);
    desc.heightfield.encoding = HeightfieldEncoding::M64;
    desc.heightfield.bytes = total_bytes as u64;
    desc.heightfield.min_elev_m = Some(-5.0);
    desc.heightfield.max_elev_m = Some(25.0);

    let tile = LoadedTile::from_m64(desc.clone(), &raw).expect("decode m64 tile");
    assert!(tile.m64_grid().unwrap().legacy_subterranean_datum_rebased);
    assert!((tile.height(0.0, 0.0) - (-1.5)).abs() < 1e-4);
    assert_eq!(tile.surface(30.0, 20.0), SurfaceType::CreekBank);
    assert_eq!(tile.surface(60.0, 20.0), SurfaceType::BitumenRoad);
    let (depth, flow) = tile.water_surface_and_flow(30.0, 20.0);
    assert!((depth - 0.72).abs() < 1e-4);
    assert!((flow[1] - 0.48).abs() < 1e-4);

    let mut reg = TileRegionRegistry::from_index(sample_index(vec![desc])).unwrap();
    reg.insert_tile(tile).unwrap();
    assert!(reg.sample_ground_and_water(30.0, 20.0).is_some());
}
