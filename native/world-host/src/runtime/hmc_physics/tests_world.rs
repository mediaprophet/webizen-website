// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

use super::super::locomotion::catchment_river_x;
use super::*;

fn make_pontoon_spec() -> ArtefactPhysicsSpec {
    ArtefactPhysicsSpec {
        subject: "design:rev1".into(),
        slug: "river-pontoon".into(),
        label: "River pontoon".into(),
        length_m: Some(4.70),
        width_m: Some(2.10),
        height_m: Some(1.15),
        curb_mass_kg: Some(480.0),
        substrate: Some(SubstrateKind::WaterSurface),
        water_relation: Some(WaterRelation::Afloat),
        collision_response: Some(CollisionResponse::YieldThenStop),
        break_impulse_n: Some(4500.0),
        mount: Some(MountKind::Fixed),
        annual_energy_kwh: Some(0.0),
        ..ArtefactPhysicsSpec::default()
    }
}

fn make_rail_spec() -> ArtefactPhysicsSpec {
    ArtefactPhysicsSpec {
        subject: "design:rev1".into(),
        slug: "pastoral-stockyard-rail".into(),
        label: "Pastoral stockyard rail".into(),
        length_m: Some(8.0),
        width_m: Some(4.0),
        height_m: Some(1.45),
        curb_mass_kg: Some(320.0),
        substrate: Some(SubstrateKind::SoilFootings),
        water_relation: Some(WaterRelation::AboveGrade),
        collision_response: Some(CollisionResponse::Breakable),
        break_impulse_n: Some(1800.0),
        mount: Some(MountKind::Fixed),
        ..ArtefactPhysicsSpec::default()
    }
}

fn make_tree_spec() -> ArtefactPhysicsSpec {
    ArtefactPhysicsSpec {
        subject: "design:rev1".into(),
        slug: "orchard-fruit-tree".into(),
        label: "Orchard fruit tree".into(),
        length_m: Some(2.2),
        width_m: Some(2.2),
        height_m: Some(3.15),
        curb_mass_kg: Some(180.0),
        substrate: Some(SubstrateKind::SoilRooted),
        water_relation: Some(WaterRelation::AboveGrade),
        collision_response: Some(CollisionResponse::RootedSway),
        break_impulse_n: Some(2200.0),
        mount: Some(MountKind::Fixed),
        ..ArtefactPhysicsSpec::default()
    }
}

fn make_static_shed_spec() -> ArtefactPhysicsSpec {
    ArtefactPhysicsSpec {
        subject: "design:rev1".into(),
        slug: "community-ablution-block".into(),
        label: "Hot-shower ablution block".into(),
        length_m: Some(6.0),
        width_m: Some(3.0),
        height_m: Some(2.8),
        curb_mass_kg: Some(18_500.0),
        substrate: Some(SubstrateKind::EngineeredPad),
        water_relation: Some(WaterRelation::AboveGrade),
        collision_response: Some(CollisionResponse::StaticStop),
        break_impulse_n: Some(28_000.0),
        mount: Some(MountKind::Fixed),
        ..ArtefactPhysicsSpec::default()
    }
}

#[test]
fn pontoon_floats_at_waterline_plus_022_heaves_yields_and_supports_player() {
    let mut water = ZoneWaterField::new();
    let rx0 = catchment_river_x(0.0);
    water.register_basin(WaterBasin {
        id: "test-river-channel".into(),
        center_xz: [rx0, 0.0],
        half_extents_xz: [6.0, 8.0],
        yaw_rad: 0.0,
        waterline_y: super::types::COTTER_RIVER_WATERLINE_Y_M,
        max_depth_m: 1.35,
        flow_xz: [0.0, 0.42],
        wave_amp_m: 0.035,
    });
    let mut world = HmcPhysicsWorld::with_water(water);
    world.register_instance(
        "pontoon-1",
        "river-pontoon",
        make_pontoon_spec(),
        [rx0, -0.5, 0.0],
        0.0,
        [1.0, 1.0, 1.0],
    );

    world.step_dynamics(0.016, 0.0, None, DEFAULT_EXPLORER_MASS_KG, |_, _| -0.5);
    let p_t0 = world.bodies[0].latest_pontoon.clone().unwrap();
    let sample_t0 = world.water.sample_water(rx0, 0.0, -0.5, 0.0);
    assert!(sample_t0.has_water);
    assert!(
        (p_t0.translation[1] - (sample_t0.waterline_y + 0.22 + sample_t0.wave_heave_m)).abs()
            < 1e-6
    );

    // Advance time -> pontoon heaves with the river wave.
    world.step_dynamics(0.016, 0.85, None, DEFAULT_EXPLORER_MASS_KG, |_, _| -0.5);
    let p_t1 = world.bodies[0].latest_pontoon.clone().unwrap();
    assert!((p_t1.translation[1] - p_t0.translation[1]).abs() > 1e-4);

    // Stand player on pontoon deck -> sinks by ~0.04 m and water state remains Dry.
    let on_deck_pos = [rx0, p_t1.deck_top_y, 0.0];
    let mut actor_pos = on_deck_pos;
    let mut actor_vel = [0.0, 0.0];
    let step_res = world.resolve_actor_collisions(
        &mut actor_pos,
        &mut actor_vel,
        DEFAULT_ACTOR_RADIUS_M,
        DEFAULT_ACTOR_HEIGHT_M,
        DEFAULT_EXPLORER_MASS_KG,
        0.016,
        0.85,
    );
    assert!(step_res.player_on_floating_deck);
    assert!(step_res.supported_deck_y.is_some());
    let p_loaded = world.bodies[0].latest_pontoon.clone().unwrap();
    assert!((p_loaded.load_sink_m + 0.04).abs() < 1e-6);
    assert_eq!(
        evaluate_player_water_state(&sample_t0, step_res.player_on_floating_deck),
        PlayerWaterState::Dry
    );

    // Bump pontoon from the side while in shallow edge -> yields horizontally (<= 0.35 m).
    let mut bump_pos = [rx0 + 2.55, p_t1.translation[1] + 0.2, 0.0];
    let mut bump_vel = [-3.0, 0.0];
    let bump_res = world.resolve_actor_collisions(
        &mut bump_pos,
        &mut bump_vel,
        DEFAULT_ACTOR_RADIUS_M,
        DEFAULT_ACTOR_HEIGHT_M,
        DEFAULT_EXPLORER_MASS_KG,
        0.016,
        0.85,
    );
    assert!(bump_res.collided_ids.contains(&"pontoon-1".to_string()));
    for _ in 0..10 {
        world.step_dynamics(0.02, 1.0, None, DEFAULT_EXPLORER_MASS_KG, |_, _| -0.5);
    }
    let disp = world.bodies[0].yield_offset_xz[0].hypot(world.bodies[0].yield_offset_xz[1]);
    assert!(disp > 0.005 && disp <= YIELD_MOORED_MAX_OFFSET_M + 1e-6);
}

#[test]
fn water_state_transitions_dry_wading_swimming() {
    let mut water = ZoneWaterField::new();
    water.register_basin(WaterBasin {
        id: "test-pool".into(),
        center_xz: [100.0, 100.0],
        half_extents_xz: [3.0, 3.0],
        yaw_rad: 0.0,
        waterline_y: 1.5,
        max_depth_m: 1.4,
        flow_xz: [0.05, 0.0],
        wave_amp_m: 0.01,
    });

    let dry = water.sample_water(200.0, 200.0, 3.0, 0.0);
    assert_eq!(evaluate_player_water_state(&dry, false), PlayerWaterState::Dry);

    let wade_sample = WaterSample {
        has_water: true,
        waterline_y: 0.24,
        depth_m: 0.55,
        flow_xz: [0.2, 0.0],
        wave_heave_m: 0.0,
        wave_pitch_rad: 0.0,
        wave_roll_rad: 0.0,
    };
    assert!(matches!(
        evaluate_player_water_state(&wade_sample, false),
        PlayerWaterState::Wading { depth_m, drag_factor } if (depth_m - 0.55).abs() < 1e-6 && drag_factor < 1.0
    ));

    let deep_pool = water.sample_water(100.0, 100.0, 0.1, 0.5);
    assert!(deep_pool.has_water && deep_pool.depth_m > WATER_SWIM_MIN_DEPTH_M);
    assert!(matches!(
        evaluate_player_water_state(&deep_pool, false),
        PlayerWaterState::Swimming { .. }
    ));
}

#[test]
fn static_stop_obb_blocks_and_slides_actor() {
    let mut world = HmcPhysicsWorld::new();
    world.register_instance(
        "ablution-1",
        "community-ablution-block",
        make_static_shed_spec(),
        [10.0, 0.0, 10.0],
        0.0,
        [1.0, 1.0, 1.0],
    );

    // Shed length = 6 -> half_x = 3 (x in 7..13), width = 3 -> half_z = 1.5 (z in 8.5..11.5).
    let mut actor_pos = [10.0, 0.5, 11.7]; // overlapping by 0.15 m with radius 0.35 m
    let mut actor_vel = [3.0, -4.0]; // moving +X along wall and -Z into wall
    let res = world.resolve_actor_collisions(
        &mut actor_pos,
        &mut actor_vel,
        DEFAULT_ACTOR_RADIUS_M,
        DEFAULT_ACTOR_HEIGHT_M,
        DEFAULT_EXPLORER_MASS_KG,
        0.016,
        0.0,
    );
    assert_eq!(res.collided_ids, vec!["ablution-1".to_string()]);
    assert!(actor_pos[2] >= 11.5 + DEFAULT_ACTOR_RADIUS_M - 1e-6);
    assert!((actor_vel[0] - 3.0).abs() < 1e-6, "tangential slide preserved");
    assert!(actor_vel[1].abs() < 1e-6, "inward normal velocity zeroed");
}

#[test]
fn rooted_sway_imparts_damped_spring_and_ambient_breeze() {
    let mut world = HmcPhysicsWorld::new();
    world.register_instance(
        "tree-1",
        "orchard-fruit-tree",
        make_tree_spec(),
        [0.0, 0.0, 0.0],
        0.0,
        [1.0, 1.0, 1.0],
    );

    let mut actor_pos = [0.50, 0.5, 0.0];
    let mut actor_vel = [-3.5, 0.0];
    let res = world.resolve_actor_collisions(
        &mut actor_pos,
        &mut actor_vel,
        DEFAULT_ACTOR_RADIUS_M,
        DEFAULT_ACTOR_HEIGHT_M,
        DEFAULT_EXPLORER_MASS_KG,
        0.016,
        0.0,
    );
    assert_eq!(res.collided_ids, vec!["tree-1".to_string()]);
    assert!(actor_pos[0] >= DEFAULT_ROOTED_TRUNK_RADIUS_M + DEFAULT_ACTOR_RADIUS_M - 1e-6);
    assert!(world.bodies[0].sway_vel_rad_s.abs() > 0.1);

    world.step_dynamics(0.10, 0.10, None, DEFAULT_EXPLORER_MASS_KG, |_, _| 0.0);
    let peak_sway = world.bodies[0].sway_angle_rad.abs();
    assert!(peak_sway > 0.01);

    for i in 0..180 {
        world.step_dynamics(
            0.02,
            0.10 + (i as f64) * 0.02,
            None,
            DEFAULT_EXPLORER_MASS_KG,
            |_, _| 0.0,
        );
    }
    assert!(world.bodies[0].sway_angle_rad.abs() < peak_sway * 0.35);
}

#[test]
fn breakable_holds_below_and_fractures_above_break_impulse() {
    let mut world = HmcPhysicsWorld::new();
    world.register_instance(
        "rail-1",
        "pastoral-stockyard-rail",
        make_rail_spec(),
        [0.0, 0.0, 0.0],
        0.0,
        [1.0, 1.0, 1.0],
    );

    // Explorer (80 kg) at 1.5 m/s -> 120 N·s <= 1800 N: holds intact.
    let mut walker_pos = [0.0, 0.5, 2.2];
    let mut walker_vel = [0.0, -1.5];
    let low_res = world.resolve_actor_collisions(
        &mut walker_pos,
        &mut walker_vel,
        DEFAULT_ACTOR_RADIUS_M,
        DEFAULT_ACTOR_HEIGHT_M,
        DEFAULT_EXPLORER_MASS_KG,
        0.016,
        0.0,
    );
    assert!(!world.bodies[0].fractured);
    assert!(low_res.fractured_ids.is_empty());
    assert!(walker_pos[2] >= 2.0 + DEFAULT_ACTOR_RADIUS_M - 1e-6);

    // Vehicle (2450 kg) at 10 m/s -> 24,500 N·s > 1800 N: fractures!
    let mut veh_pos = [0.0, 0.5, 2.2];
    let mut veh_vel = [0.0, -10.0];
    let high_res = world.resolve_actor_collisions(
        &mut veh_pos,
        &mut veh_vel,
        DEFAULT_ACTOR_RADIUS_M,
        DEFAULT_ACTOR_HEIGHT_M,
        DEFAULT_VEHICLE_MASS_KG,
        0.016,
        0.0,
    );
    assert!(world.bodies[0].fractured);
    assert_eq!(high_res.fractured_ids, vec!["rail-1".to_string()]);
    assert!(!high_res.toast_events.is_empty());

    // Disabled collider while fractured; restores on epoch reset.
    let mut post_pos = [0.0, 0.5, 1.0];
    let mut post_vel = [0.0, -2.0];
    let disabled = world.resolve_actor_collisions(
        &mut post_pos,
        &mut post_vel,
        DEFAULT_ACTOR_RADIUS_M,
        DEFAULT_ACTOR_HEIGHT_M,
        DEFAULT_EXPLORER_MASS_KG,
        0.016,
        0.1,
    );
    assert!(disabled.collided_ids.is_empty());

    world.reset_epoch_fractures();
    assert!(!world.bodies[0].fractured);
}

#[test]
fn stem_violations_fire_for_water_surface_and_bay_span_three() {
    let mut bad_pontoon = make_pontoon_spec();
    bad_pontoon.water_relation = Some(WaterRelation::AboveGrade);
    let stem_water = evaluate_stem_compliance(&bad_pontoon);
    assert!(!stem_water.compliant);
    assert!(stem_water
        .violations
        .contains(&"afloat_required_on_water_surface".to_string()));

    let mut bad_float = make_static_shed_spec();
    bad_float.water_relation = Some(WaterRelation::Afloat);
    let stem_land = evaluate_stem_compliance(&bad_float);
    assert!(!stem_land.compliant);
    assert!(stem_land
        .violations
        .contains(&"water_surface_required_when_afloat".to_string()));

    let bad_bay_mod = ArtefactPhysicsSpec {
        slug: "oversize-bay".into(),
        mount: Some(MountKind::SkidBay),
        skid_role: Some("bay_module".into()),
        bay_span: Some(3),
        ..ArtefactPhysicsSpec::default()
    };
    let stem_bay = evaluate_stem_compliance(&bad_bay_mod);
    assert!(!stem_bay.compliant);
    assert!(stem_bay
        .violations
        .contains(&"bay_span_exceeds_two".to_string()));

    let bad_syndef = ArtefactPhysicsSpec {
        slug: "skid-iso-20-synfuel-bad".into(),
        skid_role: Some("composed_plant".into()),
        pathway: Some("syn_diesel".into()),
        product: Some("synthetic_diesel".into()),
        feedstock: Some("water,heat".into()),
        ..ArtefactPhysicsSpec::default()
    };
    let stem_syn = evaluate_stem_compliance(&bad_syndef);
    assert!(!stem_syn.compliant);
    assert!(stem_syn
        .violations
        .contains(&"syn_diesel_incomplete_inputs".to_string()));
}
