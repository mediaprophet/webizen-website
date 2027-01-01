//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Unit tests for `stream::tiles`.

use super::super::super::tile_region::{
    AnchorWgs84, HeightfieldEncoding, TileDescriptor, TileHeightfield, TileMeshRef, TileSpawn,
    WorldTileIndex, WORLD_TILE_INDEX_SCHEMA,
};
use super::*;

const MIB: u64 = 1024 * 1024;
const SAMPLE_SHA: &str = "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789";

fn make_tile(gx: i32, gz: i32, mesh_bytes: u64) -> TileDescriptor {
    let tile_id = format!("tile_{}_{}", gx.unsigned_abs(), gz.unsigned_abs());
    let tile_id = if gx < 0 || gz < 0 {
        format!(
            "tile_{}{}_{}{}",
            if gx < 0 { "w" } else { "e" },
            gx.unsigned_abs(),
            if gz < 0 { "s" } else { "n" },
            gz.unsigned_abs()
        )
    } else {
        tile_id
    };
    let grid_size = [101, 101];
    let hf_bytes = (grid_size[0] * grid_size[1] * 4) as u64;
    TileDescriptor {
        tile_id: tile_id.clone(),
        grid: [gx, gz],
        label: None,
        origin_enu_m: [gx as f64 * 1000.0, gz as f64 * 1000.0],
        spacing_m: 10.0,
        grid_size,
        bounds_wgs84: None,
        heightfield: TileHeightfield {
            url: format!("/data/open-world/{tile_id}.f32"),
            sha256: SAMPLE_SHA.into(),
            bytes: hf_bytes,
            encoding: HeightfieldEncoding::F32le,
            min_elev_m: Some(500.0),
            max_elev_m: Some(650.0),
        },
        terrain_mesh_10d: if mesh_bytes > 0 {
            Some(TileMeshRef {
                url: format!("/intenteco/cotter-bend-terrain/dist/world-tiles/{tile_id}.10d"),
                sha256: SAMPLE_SHA.into(),
                bytes: mesh_bytes,
            })
        } else {
            None
        },
        road_mesh_10d: None,
        roads: Vec::new(),
        scenery: Vec::new(),
        neighbors: None,
    }
}

fn make_grid_index(cols: i32, rows: i32, mesh_bytes: u64) -> WorldTileIndex {
    let mut tiles = Vec::new();
    for gz in 0..rows {
        for gx in 0..cols {
            tiles.push(make_tile(gx, gz, mesh_bytes));
        }
    }
    WorldTileIndex {
        schema: WORLD_TILE_INDEX_SCHEMA.into(),
        version: "1.0.0".into(),
        title: Some("Open World Grid".into()),
        anchor_wgs84: AnchorWgs84 {
            lat: -35.29,
            lon: 149.07,
            alt_m: 541.0,
            label: None,
        },
        tile_size_m: 1000.0,
        load_radius_m: 1600.0,
        evict_radius_m: 2400.0,
        max_resident_tiles: 9,
        default_spawn: "start-bay".into(),
        spawns: vec![TileSpawn {
            id: "start-bay".into(),
            label: "Start Bay".into(),
            position_enu_m: [500.0, 500.0],
            heading_enu: [1.0, 0.0],
            default_mode: "drive".into(),
            default_rig_id: None,
            is_camp_bay: true,
            max_rig_length_m: None,
        }],
        tiles,
        provenance: None,
        odrl_policy: None,
        maturity_tier: None,
    }
}

#[test]
fn hysteresis_prevents_boundary_thrashing_on_oscillation() {
    let index = make_grid_index(2, 1, 2 * MIB);
    let mut sched = TileStreamScheduler::new(1100.0, 1500.0, 4, 64 * MIB).unwrap();

    let p1 = sched.plan_step([450.0, 500.0], 1, &index);
    assert_eq!(p1.to_load, vec!["tile_0_0".to_string(), "tile_1_0".to_string()]);
    assert!(p1.to_evict.is_empty());
    sched.apply_plan(&p1, &index, 1);

    for step in 2..=52 {
        let x = if step % 2 == 0 { 250.0 } else { 450.0 };
        let plan = sched.plan_step([x, 500.0], step, &index);
        assert!(plan.is_empty(), "step {step} at x={x} thrashed: {plan:?}");
    }

    let p_evict = sched.plan_step([-50.0, 500.0], 60, &index);
    assert_eq!(p_evict.to_evict, vec!["tile_1_0".to_string()]);
    assert!(p_evict.to_load.is_empty());
    sched.apply_plan(&p_evict, &index, 60);

    let p_stay_evicted = sched.plan_step([150.0, 500.0], 61, &index);
    assert!(p_stay_evicted.is_empty());
}

#[test]
fn loads_in_distance_priority_order_with_active_tile_first() {
    let index = make_grid_index(5, 1, 2 * MIB);
    let mut sched = TileStreamScheduler::new(1600.0, 2400.0, 9, 128 * MIB).unwrap();

    let plan = sched.plan_step([1800.0, 500.0], 1, &index);
    assert_eq!(
        plan.to_load,
        vec![
            "tile_1_0".to_string(),
            "tile_2_0".to_string(),
            "tile_0_0".to_string(),
        ]
    );
    assert!(plan.to_evict.is_empty());
}

#[test]
fn evicts_outside_evict_radius_in_lru_order() {
    let index = make_grid_index(6, 1, 2 * MIB);
    let mut sched = TileStreamScheduler::new(1200.0, 1800.0, 9, 128 * MIB).unwrap();

    sched.mark_loaded("tile_0_0", 2 * MIB, 15);
    sched.mark_loaded("tile_1_0", 2 * MIB, 5);
    sched.mark_loaded("tile_2_0", 2 * MIB, 25);
    sched.mark_loaded("tile_5_0", 2 * MIB, 30);

    let plan = sched.plan_step([5500.0, 500.0], 40, &index);
    assert_eq!(
        plan.to_evict,
        vec![
            "tile_1_0".to_string(),
            "tile_0_0".to_string(),
            "tile_2_0".to_string(),
        ]
    );
}

#[test]
fn never_evicts_active_tile_containing_player_position() {
    let index = make_grid_index(3, 1, 4 * MIB);
    let mut sched = TileStreamScheduler::new(100.0, 200.0, 1, 8 * MIB).unwrap();

    sched.mark_loaded("tile_0_0", 4 * MIB, 1);
    sched.mark_loaded("tile_1_0", 4 * MIB, 100);

    let plan = sched.plan_step([50.0, 50.0], 101, &index);
    assert!(
        !plan.to_evict.contains(&"tile_0_0".to_string()),
        "active tile must never be evicted: {plan:?}"
    );
    assert_eq!(plan.to_evict, vec!["tile_1_0".to_string()]);
    assert_eq!(sched.resident_entry("tile_0_0").unwrap().last_used_tick, 101);
}

#[test]
fn tier_a_b_c_budget_caps_enforce_bytes_and_resident_counts() {
    let index = make_grid_index(3, 3, 15 * MIB);

    let mut sched_c = TileStreamScheduler::for_tier("tier-c", &index).unwrap();
    assert_eq!(sched_c.max_bytes, 48 * MIB);
    assert_eq!(sched_c.max_resident_tiles, 4);
    let plan_c = sched_c.plan_step([1500.0, 1500.0], 1, &index);
    assert_eq!(plan_c.to_load.len(), 3);
    assert_eq!(plan_c.to_load[0], "tile_1_1");
    sched_c.apply_plan(&plan_c, &index, 1);
    assert!(sched_c.resident_bytes() <= sched_c.max_bytes);
    assert!(sched_c.resident_count() <= sched_c.max_resident_tiles);

    let mut sched_b = TileStreamScheduler::for_tier("TierB", &index).unwrap();
    assert_eq!(sched_b.max_bytes, 96 * MIB);
    let plan_b = sched_b.plan_step([1500.0, 1500.0], 1, &index);
    assert_eq!(plan_b.to_load.len(), 6);
    sched_b.apply_plan(&plan_b, &index, 1);
    assert!(sched_b.resident_bytes() <= sched_b.max_bytes);

    let mut sched_a = TileStreamScheduler::for_tier("TierA", &index).unwrap();
    assert_eq!(sched_a.max_bytes, 192 * MIB);
    let plan_a = sched_a.plan_step([1500.0, 1500.0], 1, &index);
    assert_eq!(plan_a.to_load.len(), 9);
    sched_a.apply_plan(&plan_a, &index, 1);
    assert!(sched_a.resident_bytes() <= sched_a.max_bytes);

    sched_a.set_tier("tier-c", &index);
    let downgrade = sched_a.plan_step([1500.0, 1500.0], 2, &index);
    assert_eq!(downgrade.to_evict.len(), 6);
    assert!(!downgrade.to_evict.contains(&"tile_1_1".to_string()));
    sched_a.apply_plan(&downgrade, &index, 2);
    assert!(sched_a.resident_bytes() <= 48 * MIB);
    assert!(sched_a.is_resident("tile_1_1"));
}

#[test]
fn constructor_validation_and_in_flight_deduplication() {
    assert!(TileStreamScheduler::new(1600.0, 1600.0, 9, 64 * MIB).is_err());
    assert!(TileStreamScheduler::new(1600.0, 1200.0, 9, 64 * MIB).is_err());
    assert!(TileStreamScheduler::new(0.0, 1000.0, 9, 64 * MIB).is_err());
    assert!(TileStreamScheduler::new(1000.0, 1500.0, 0, 64 * MIB).is_err());
    assert!(TileStreamScheduler::new(1000.0, 1500.0, 4, 0).is_err());

    let index = make_grid_index(3, 1, 2 * MIB);
    let mut sched = TileStreamScheduler::new(1600.0, 2400.0, 2, 64 * MIB).unwrap();

    let p1 = sched.plan_step([500.0, 500.0], 1, &index);
    assert_eq!(p1.to_load, vec!["tile_0_0".to_string(), "tile_1_0".to_string()]);
    for id in &p1.to_load {
        sched.mark_in_flight(id.clone());
    }
    let p2 = sched.plan_step([500.0, 500.0], 2, &index);
    assert!(p2.is_empty());

    sched.mark_loaded("tile_0_0", 2 * MIB, 3);
    assert!(sched.is_resident("tile_0_0"));
    assert!(!sched.is_in_flight("tile_0_0"));
}

#[test]
fn continuous_6km_corridor_drive_maintains_sliding_window_and_caps() {
    let index = make_grid_index(6, 1, 6 * MIB);
    let mut sched = TileStreamScheduler::new(1200.0, 2000.0, 3, 24 * MIB).unwrap();

    for step in 0..=60 {
        let x = step as f64 * 95.0 + 50.0;
        let pos = [x, 500.0];
        let active = index.tile_id_at(pos[0], pos[1]).expect("inside corridor");
        let plan = sched.plan_step(pos, step as u64 + 1, &index);
        assert!(
            !plan.to_evict.contains(&active.to_string()),
            "step {step}: active tile {active} evicted"
        );
        sched.apply_plan(&plan, &index, step as u64 + 1);
        assert!(
            sched.is_resident(active),
            "step {step}: active tile {active} not resident"
        );
        assert!(sched.resident_count() <= 3);
        assert!(sched.resident_bytes() <= 24 * MIB);
    }
}
