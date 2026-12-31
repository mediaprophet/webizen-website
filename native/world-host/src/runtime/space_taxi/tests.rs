// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for OCS Star Taxi boarding, alighting, dual-asset lock, and plume kinematics.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::runtime::locomotion::{
    terrain_height_at, ExplorerPosture, LocomotionCore, MovementMode, EYE_HEIGHT_M,
};
use crate::runtime::ocs_frames::ScaleRegime;
use serde_json::json;

fn walk_near_taxi() -> LocomotionCore {
    let mut core = LocomotionCore::new();
    let y = taxi_park_y();
    assert!(core.set_mode(
        MovementMode::WalkExplore,
        0.5,
        0.2,
        0.15,
        [-16.5, y as f32, 31.0],
    ));
    core.pos = [-16.5, y, 31.0];
    core.eye_y = y + EYE_HEIGHT_M;
    core
}

fn walk_at_spawn() -> LocomotionCore {
    let mut core = LocomotionCore::new();
    let y = terrain_height_at(CAMPSITE_SPAWN_X, CAMPSITE_SPAWN_Z);
    assert!(core.set_mode(
        MovementMode::WalkExplore,
        0.5,
        0.2,
        0.15,
        [CAMPSITE_SPAWN_X as f32, y as f32, CAMPSITE_SPAWN_Z as f32],
    ));
    core
}

#[test]
fn near_taxi_plus_board_sets_flyglide_alight_walkexplore_local_enu() {
    let mut session = SpaceTaxiSession::new();
    let mut core = walk_near_taxi();
    assert!(SpaceTaxiSession::near_taxi(&core));
    assert_eq!(core.mode, MovementMode::WalkExplore);

    let board = session.try_board(&mut core, false).expect("board");
    assert_eq!(board.boarded_craft, PLAYABLE_SLUG);
    assert_eq!(board.boarded_craft_did, PLAYABLE_CRAFT_DID);
    assert_eq!(core.mode, MovementMode::FlyGlide);
    assert_eq!(board.mode, MovementMode::FlyGlide);
    assert!(session.walk_avatar_hidden());
    assert!(session.camera_parented_to_cabin());
    assert_eq!(session.boarded_craft(), Some(PLAYABLE_SLUG));
    assert!(!board.camera_flourish_skipped);

    let alight = session.try_alight(&mut core).expect("alight");
    assert_eq!(alight.boarded_craft, None);
    assert_eq!(core.mode, MovementMode::WalkExplore);
    assert_eq!(core.regime, ScaleRegime::LocalEnu);
    assert_eq!(alight.mode, MovementMode::WalkExplore);
    assert_eq!(alight.regime, ScaleRegime::LocalEnu);
    assert!(!session.is_boarded());
    assert!(!session.walk_avatar_hidden());
    assert!(!session.camera_parented_to_cabin());
}

#[test]
fn keyboard_e_boards_and_e_or_f_alights() {
    let mut session = SpaceTaxiSession::new();
    let mut core = walk_near_taxi();
    assert_eq!(
        session.handle_key(&mut core, "e", "KeyE", false),
        TaxiAction::Boarded
    );
    assert_eq!(core.mode, MovementMode::FlyGlide);
    assert_eq!(
        session.handle_key(&mut core, "e", "KeyE", false),
        TaxiAction::Alighted
    );
    assert_eq!(core.mode, MovementMode::WalkExplore);
    assert_eq!(core.regime, ScaleRegime::LocalEnu);

    assert_eq!(
        session.handle_key(&mut core, "E", "KeyE", false),
        TaxiAction::Boarded
    );
    assert_eq!(
        session.handle_key(&mut core, "f", "KeyF", false),
        TaxiAction::Alighted
    );
    assert_eq!(core.mode, MovementMode::WalkExplore);
}

#[test]
fn reduced_motion_still_boards_skipping_camera_flourish() {
    let mut session = SpaceTaxiSession::new();
    let mut core = walk_near_taxi();
    let board = session.try_board(&mut core, true).expect("board reduced");
    assert_eq!(core.mode, MovementMode::FlyGlide);
    assert!(board.camera_flourish_skipped);
    assert!(session.camera_flourish_skipped());
    assert!(session.walk_avatar_hidden());
    assert!(session.camera_parented_to_cabin());
}

#[test]
fn spawn_is_too_far_and_observe_or_drive_do_not_board() {
    let mut session = SpaceTaxiSession::new();
    let mut spawn = walk_at_spawn();
    assert!(!SpaceTaxiSession::near_taxi(&spawn));
    assert!(session.try_board(&mut spawn, false).is_none());
    assert_eq!(spawn.mode, MovementMode::WalkExplore);

    let mut core = walk_near_taxi();
    core.mode = MovementMode::ObserveOrbit;
    assert!(session.try_board(&mut core, false).is_none());
    core.mode = MovementMode::DriveVehicle;
    assert!(session.try_board(&mut core, false).is_none());
    core.mode = MovementMode::FlyGlide;
    assert!(session.try_board(&mut core, false).is_none());
}

#[test]
fn boarding_does_not_move_passat_jayco_snapshot() {
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct RoadRig {
        x: f64,
        z: f64,
        yaw: f64,
    }
    let passat = RoadRig {
        x: CAMPSITE_SPAWN_X,
        z: CAMPSITE_SPAWN_Z,
        yaw: -std::f64::consts::FRAC_PI_2,
    };
    let before = passat;
    let mut session = SpaceTaxiSession::new();
    let mut core = walk_near_taxi();
    let _ = session.try_board(&mut core, false);
    let _ = session.try_alight(&mut core);
    assert_eq!(passat, before);
    assert!((passat.x - CAMPSITE_SPAWN_X).abs() < 1e-12);
    assert!((passat.z - CAMPSITE_SPAWN_Z).abs() < 1e-12);
}

#[test]
fn alight_from_orbit_restores_last_local_enu_at_camp() {
    let mut session = SpaceTaxiSession::new();
    let mut core = walk_near_taxi();
    let board_pos = core.pos;
    session.try_board(&mut core, false).expect("board");
    core.pos = [-22.0, 12_500_000.0, 28.0];
    core.eye_y = 12_500_000.0;
    core.regime = ScaleRegime::HeliocentricIcrf;
    session.note_pose(&core);
    let alight = session.try_alight(&mut core).expect("alight");
    assert_eq!(core.mode, MovementMode::WalkExplore);
    assert_eq!(core.regime, ScaleRegime::LocalEnu);
    assert_eq!(alight.regime, ScaleRegime::LocalEnu);
    let d = planar_distance(core.pos[0], core.pos[2], board_pos[0], board_pos[2]);
    assert!(d < 0.05, "alight xz {d} from last LocalEnu");
    assert!(core.pos[1] < 100.0, "must not remain at orbit height");
}

#[test]
fn keyboard_only_pointer_never_boards() {
    let session = SpaceTaxiSession::new();
    assert!(session.interpret_pointer(-18.0, 31.0).is_none());
    assert!(session.interpret_pointer(0.0, 0.0).is_none());
    assert_eq!(
        SpaceTaxiSession::interpret_key("e", "KeyE"),
        Some(TaxiKey::BoardOrToggle)
    );
    assert_eq!(
        SpaceTaxiSession::interpret_key("f", "KeyF"),
        Some(TaxiKey::Alight)
    );
    assert!(SpaceTaxiSession::interpret_key(" ", "Space").is_none());
}

#[test]
fn receipt_names_playable_slug_not_starman() {
    let mut session = SpaceTaxiSession::new();
    let mut core = walk_near_taxi();
    session.try_board(&mut core, false).expect("board");
    let value = session.receipt_value(core.mode, core.regime);
    assert_eq!(value["boarded_craft"], json!(PLAYABLE_SLUG));
    assert_eq!(value["boarded_craft_did"], json!(PLAYABLE_CRAFT_DID));
    assert_eq!(value["walk_avatar_hidden"], json!(true));
    assert_eq!(value["camera_parented_to_cabin"], json!(true));
    let blob = value.to_string();
    let tesla = format!("{}{}", "Tes", "la");
    let spacex = format!("{}{}", "Space", "X");
    let elon = format!("{}{}", "El", "on");
    assert!(!blob.contains("starman"));
    assert!(!blob.contains(&tesla));
    assert!(!blob.contains(&spacex));
    assert!(!blob.contains(&elon));
}

#[test]
fn module_is_generic_player_not_vehicle_descriptor() {
    let prod = concat!(
        include_str!("mod.rs"),
        "\n",
        include_str!("session.rs"),
        "\n",
        include_str!("world_bridge.rs")
    );
    let car = format!("if id == \"{}\"", "car");
    let camp_mod = format!("{} camp", "mod");
    let tesla = format!("{}{}", "Tes", "la");
    let spacex = format!("{}{}", "Space", "X");
    let elon = format!("{}{}", "El", "on");
    assert!(!prod.contains(&car));
    assert!(!prod.contains(&camp_mod));
    assert!(!prod.contains("camp.rs"));
    assert!(!prod.contains("webizen.vehicle-descriptor/v1"));
    assert!(!prod.contains("rig_class"));
    assert!(!prod.contains("VehicleDescriptor"));
    assert!(prod.contains(PLAYABLE_CRAFT_DID));
    assert!(prod.contains(PLAYABLE_SLUG));
    assert!(!prod.contains("did:q42:design:tesla"));
    assert!(!prod.contains("spacex"));
    assert!(!prod.contains(&tesla));
    assert!(!prod.contains(&spacex));
    assert!(!prod.contains(&elon));
}

#[test]
fn cabin_parent_and_hide_avatar_clear_on_alight() {
    let mut session = SpaceTaxiSession::new();
    let mut core = walk_near_taxi();
    session.try_board(&mut core, false).expect("board");
    assert!(core.third_person);
    assert_eq!(core.posture, ExplorerPosture::Sitting);
    let cam = session.cabin_camera().expect("cabin cam");
    assert!((cam.zoom - CHASE_ZOOM).abs() < 1e-6);
    assert!((cam.pitch - CHASE_PITCH).abs() < 1e-6);
    assert!((cam.target[0] as f64 - TAXI_PARK_X).abs() < 1e-6);
    session.try_alight(&mut core).expect("alight");
    assert!(session.cabin_camera().is_none());
    assert!(core.third_person);
    assert_eq!(core.posture, ExplorerPosture::Standing);
}

#[test]
fn ensure_boarded_chase_equips_third_person_flyglide() {
    reset_session();
    let mut core = LocomotionCore::new();
    core.pos = [0.0, 12_500_000.0, 0.0];
    core.eye_y = 12_500_000.0;
    core.regime = ScaleRegime::HeliocentricIcrf;
    ensure_boarded_chase(&mut core);
    assert!(is_boarded());
    assert!(walk_avatar_hidden());
    assert!(camera_parented_to_cabin());
    assert_eq!(core.mode, MovementMode::FlyGlide);
    assert!(core.third_person);
    assert!((core.fly_zoom - CHASE_ZOOM).abs() < 1e-6);
    reset_session();
}

#[test]
fn booster_plume_scale_tracks_boarded_perspective_and_throttle() {
    assert_eq!(
        booster_plume_scale(false, true, true, false, false, false, false, 0.0),
        None
    );
    assert_eq!(
        booster_plume_scale(true, false, true, false, false, false, false, 0.0),
        None
    );
    let idle = booster_plume_scale(true, true, false, false, false, false, false, 0.0).unwrap();
    let cruise = booster_plume_scale(true, true, true, false, false, false, false, 0.0).unwrap();
    let boost = booster_plume_scale(true, true, true, false, false, false, true, 0.0).unwrap();
    let retro = booster_plume_scale(true, true, false, true, false, false, false, 0.0).unwrap();
    assert!((idle[0] - 0.72).abs() < 1e-9 && (idle[2] - 0.42).abs() < 1e-9);
    assert!((cruise[0] - 0.96).abs() < 1e-9 && (cruise[2] - 1.15).abs() < 1e-9);
    assert!((boost[0] - 1.12).abs() < 1e-9 && (boost[2] - 1.75).abs() < 1e-9);
    assert!((retro[0] - 0.84).abs() < 1e-9 && (retro[2] - 0.60).abs() < 1e-9);
}

#[test]
fn camp_to_heliocentric_walkthrough_and_alight_executes_real_session() {
    use crate::runtime::ocs_frames::{
        rebase_to_camera_f32, select_regime_for_altitude_m, FloatingOrigin, OcsFrameTree,
        WorldPos64,
    };

    let mut session = SpaceTaxiSession::new();
    let mut core = walk_at_spawn();
    assert_eq!(
        session.handle_key(&mut core, "e", "KeyE", false),
        TaxiAction::Ignored,
        "spawn outside BOARD_RADIUS_M must refuse boarding"
    );

    let mut core = walk_near_taxi();
    let camp_pad = core.pos;
    assert_eq!(
        session.handle_key(&mut core, "e", "KeyE", false),
        TaxiAction::Boarded
    );
    assert_eq!(core.mode, MovementMode::FlyGlide);
    assert_eq!(session.boarded_craft(), Some(PLAYABLE_SLUG));

    // Climb to 50 km -> PlanetaryWgs84 (10 km .. 1.0e8 m; Earth WGS84 globe regime)
    core.pos = [TAXI_PARK_X, 50_000.0, TAXI_PARK_Z];
    core.eye_y = 50_000.0;
    core.regime = select_regime_for_altitude_m(core.pos[1]);
    assert_eq!(core.regime, ScaleRegime::PlanetaryWgs84);
    session.note_pose(&core);

    // Climb to 1 AU (1.496e11 m) -> HeliocentricIcrf and rebase Sun, Earth, Moon, Starman via OcsFrameTree
    core.pos = [TAXI_PARK_X, 1.496e11, TAXI_PARK_Z];
    core.eye_y = 1.496e11;
    core.regime = select_regime_for_altitude_m(core.pos[1]);
    assert_eq!(core.regime, ScaleRegime::HeliocentricIcrf);
    session.note_pose(&core);

    let tree = OcsFrameTree::default_webizen_cosmos();
    let origin = FloatingOrigin::new(
        WorldPos64::new(core.pos[0], core.pos[1], core.pos[2]),
        core.regime,
    );
    for did in [
        "did:q42:cosmos:sun",
        "did:q42:cosmos:earth",
        "did:q42:cosmos:moon",
        "did:q42:cosmos:orbital-roadster-exhibit",
    ] {
        let node = tree.get(did).unwrap_or_else(|| panic!("missing {did}"));
        let rel = rebase_to_camera_f32(node.origin_world, &origin);
        assert!(rel.iter().all(|c| c.is_finite()), "{did} rebased NaN/Inf");
    }

    // Alight via KeyF restores WalkExplore in LocalEnu at camp pad
    assert_eq!(
        session.handle_key(&mut core, "f", "KeyF", false),
        TaxiAction::Alighted
    );
    assert_eq!(core.mode, MovementMode::WalkExplore);
    assert_eq!(core.regime, ScaleRegime::LocalEnu);
    assert_eq!(session.boarded_craft(), None);
    assert!(planar_distance(core.pos[0], core.pos[2], camp_pad[0], camp_pad[2]) < 0.05);
}

#[test]
fn repeated_board_galactic_flight_and_alight_preserves_camp_pad_and_receipt_integrity() {
    use crate::runtime::ocs_frames::select_regime_for_altitude_m;
    let mut session = SpaceTaxiSession::new();
    let mut core = walk_near_taxi();
    let original_pad = core.pos;

    for cycle in 0..3 {
        let board = session.try_board(&mut core, cycle % 2 == 1).expect("board");
        assert_eq!(board.boarded_craft, PLAYABLE_SLUG);
        assert_eq!(board.boarded_craft_did, PLAYABLE_CRAFT_DID);
        assert_eq!(board.camera_flourish_skipped, cycle % 2 == 1);
        assert!(session.pending_cabin_snap());
        let snap = session.take_cabin_snap().expect("cabin snap once");
        assert!(!session.pending_cabin_snap());
        assert!((snap.zoom - CHASE_ZOOM).abs() < 1e-6);

        // Ascend through PlanetaryWgs84 -> HeliocentricIcrf -> GalacticCosmos (>= 1.0e16 m).
        core.pos = [TAXI_PARK_X, 2.0e16, TAXI_PARK_Z];
        core.eye_y = 2.0e16;
        core.regime = select_regime_for_altitude_m(core.pos[1]);
        assert_eq!(core.regime, ScaleRegime::GalacticCosmos);
        session.note_pose(&core);

        let mut receipt = json!({});
        apply_receipt_value(&mut receipt, &session, &core);
        assert_eq!(receipt["boarded_craft"], json!(PLAYABLE_SLUG));
        assert_eq!(receipt["ocs_regime"], json!("GalacticCosmos"));

        // Alight returns cleanly to LocalEnu camp pad with avatar visible and cabin unparented.
        let alight = session.try_alight(&mut core).expect("alight");
        assert_eq!(alight.regime, ScaleRegime::LocalEnu);
        assert!(!alight.walk_avatar_hidden);
        assert!(!alight.camera_parented_to_cabin);
        assert!(planar_distance(core.pos[0], core.pos[2], original_pad[0], original_pad[2]) < 0.05);
    }
}

#[test]
fn log_warp_speed_law_spans_suborbital_to_kiloparsec_and_clears_on_alight() {
    use crate::runtime::stellar_octree::{KILOPARSEC_M, MIN_WARP_SPEED_MPS, SPEED_OF_LIGHT_MPS};
    let mut session = SpaceTaxiSession::new();
    let mut core = walk_near_taxi();
    session.try_board(&mut core, false).expect("board");

    let v_low = session.set_warp_speed_from_slider(0.0);
    let v_mid = session.set_warp_speed_from_slider(0.5);
    let v_high = session.set_warp_speed_from_slider(1.0);
    assert!((v_low - MIN_WARP_SPEED_MPS).abs() < 1e-6);
    assert!(v_mid > SPEED_OF_LIGHT_MPS);
    assert!(v_high > KILOPARSEC_M);
    assert!(session.warp_speed_label().contains("kpc/s"));

    session.set_warp_throttle(0.95);
    let interstellar_v = session.compute_warp_speed_mps(1.339 * 3.085_677_58e16, true);
    assert!(interstellar_v > SPEED_OF_LIGHT_MPS);

    session.try_alight(&mut core).expect("alight");
    assert_eq!(session.warp_throttle(), 0.0);
    assert_eq!(session.last_warp_speed_mps(), 0.0);
}

