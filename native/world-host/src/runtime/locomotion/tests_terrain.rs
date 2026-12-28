// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::macros::DEFAULT_HITCH_RADIUS_M;
use super::super::ocs_frames::ScaleRegime;
use super::math::*;
use super::terrain::*;
use super::types::*;
use super::*;
use qualia_core_db::q_hash;

#[test]
fn hitch_radius_api_defaults_to_four_metres() {
    assert!((HITCH_RADIUS_M - 4.0).abs() < f32::EPSILON);
    assert!((STEER_MPS - 8.0).abs() < f32::EPSILON);
    assert!((DEFAULT_HITCH_RADIUS_M - 4.0).abs() < f32::EPSILON);
}

#[test]
fn clip_id_hashes_are_stable_q_hash_names() {
    assert_eq!(q_hash("walk_to_panels"), q_hash("walk_to_panels"));
    assert_ne!(q_hash("walk_to_panels"), q_hash("walk_to_hitch"));
    assert_ne!(q_hash("walk_to_panels"), 0);
}

#[test]
fn module_is_generic_player_only() {
    let src = concat!(
        include_str!("mod.rs"),
        include_str!("types.rs"),
        include_str!("terrain.rs"),
        include_str!("math.rs"),
        include_str!("core.rs"),
        include_str!("core_step.rs"),
        include_str!("state.rs"),
        include_str!("input.rs"),
        include_str!("tick.rs"),
        include_str!("effects.rs"),
    );
    let car = format!("if id == \"{}\"", "car");
    let camp = format!("{} camp", "mod");
    assert!(!src.contains(&car));
    assert!(!src.contains(&camp));
}

#[test]
fn terrain_height_and_creek_channel_behaviour() {
    clear_dem_heightfield();
    let camp_y = terrain_height_at(-22.0, 28.0);
    assert!(
        (camp_y - 4.4909216892549235).abs() < 1e-6,
        "natural terrain (-22, 28) expected ~4.4909 m, got {camp_y}"
    );

    let rx0 = catchment_river_x(0.0);
    assert!(rx0.abs() < 1e-9);
    let bed0 = terrain_height_at(rx0, 0.0);
    assert!(bed0 < CREEK_WATER_LEVEL_M, "creek bed at z=0 expected < 0.24 m, got {bed0}");

    let rx16 = catchment_river_x(16.0);
    let bed16 = terrain_height_at(rx16, 16.0);
    assert!(bed16 < CREEK_WATER_LEVEL_M, "creek bed at z=16 expected < 0.24 m, got {bed16}");
    assert!(creek_wade_factor(bed16) < 1.0);
    assert!((creek_wade_factor(camp_y) - 1.0).abs() < 1e-9);
}

#[test]
fn dem_heightfield_bilinear_sampling_and_validation() {
    // Reject invalid buffers fail-closed.
    assert!(register_dem_heightfield_f32(0.0, 10.0, 0.0, 10.0, 1, 2, vec![1.0, 2.0]).is_err());
    assert!(register_dem_heightfield_f32(0.0, 10.0, 0.0, 10.0, 2, 2, vec![1.0, 2.0]).is_err());
    assert!(register_dem_heightfield_f32(
        0.0,
        10.0,
        0.0,
        10.0,
        2,
        2,
        vec![480.0, f32::NAN, 482.0, 484.0]
    )
    .is_err());
    assert!(register_dem_heightfield_from_f32_bytes(0.0, 10.0, 0.0, 10.0, 2, 2, &[0, 1, 2]).is_err());

    // Valid 2x2 real-elevation Cotter DEM patch (480..486 m AHD) serialized as LE f32 bytes.
    let heights = [480.0_f32, 484.0, 482.0, 486.0];
    let mut raw = Vec::with_capacity(heights.len() * 4);
    for h in heights {
        raw.extend_from_slice(&h.to_le_bytes());
    }
    register_dem_heightfield_from_f32_bytes(-10.0, 10.0, -10.0, 10.0, 2, 2, &raw)
        .expect("valid f32 DEM must register");

    assert!((sample_active_dem_height(-10.0, -10.0).unwrap() - 480.0).abs() < 1e-6);
    assert!((sample_active_dem_height(10.0, 10.0).unwrap() - 486.0).abs() < 1e-6);
    assert!((terrain_height_at(0.0, 0.0) - 483.0).abs() < 1e-6);
    assert!(sample_active_dem_height(50.0, 0.0).is_none());

    // High-elevation GIS DEM values (>= 20 m) pass through safe_walk_ground_height unmodified.
    assert!((safe_walk_ground_height(0.0, 0.0, 483.0) - 483.0).abs() < 1e-9);
    clear_dem_heightfield();
    assert!(sample_active_dem_height(0.0, 0.0).is_none());
}

#[test]
fn hillside_normal_tilts_and_contact_plane_is_finite() {
    clear_dem_heightfield();
    let n_hill = catchment_normal_at(-40.0, -120.0);
    assert!(
        n_hill[1] < 0.995,
        "hillside normal should tilt, ny={}",
        n_hill[1]
    );
    assert!(catchment_slope_rad_at(-40.0, -120.0) > 0.05);
    let (y, pitch, roll) = sample_contact_plane(
        -40.0,
        -120.0,
        0.0,
        1.36,
        0.78,
        terrain_height_at,
    );
    assert!(y.is_finite());
    assert!(pitch.abs() > 0.0 || roll.abs() > 0.0 || n_hill[1] < 1.0);
}

#[test]
fn slope_clamping_slows_steep_climbs_above_32_degrees() {
    assert!((slope_speed_factor(0.0) - 1.0).abs() < 1e-9);
    assert!((slope_speed_factor(32.0) - 1.0).abs() < 1e-9);
    let mid = slope_speed_factor(45.0);
    assert!(mid < 1.0 && mid > SLOPE_MIN_FACTOR, "mid slope factor={mid}");
    let steep = slope_speed_factor(60.0);
    assert!((steep - SLOPE_MIN_FACTOR).abs() < 1e-9, "steep slope factor={steep}");
    assert!(slope_speed_factor(f64::NAN) == 1.0);
}

#[test]
fn fly_speed_scales_smoothly_from_catchment_to_orbit() {
    clear_dem_heightfield();
    let s_ground = fly_speed_mps(0.0, false);
    let s_valley = fly_speed_mps(85.0, false);
    let s_500 = fly_speed_mps(500.0, false);
    let s_10k = fly_speed_mps(10_000.0, false);
    let s_10m = fly_speed_mps(10_000_000.0, false);
    assert!((s_ground - FLY_BASE_MPS).abs() < 1e-9);
    assert!(s_valley >= 55.0 && s_valley <= 70.0, "valley speed={s_valley}");
    assert!(s_500 >= 445.0, "500 m speed={s_500}");
    assert!(s_10k > s_500);
    assert!(s_10m > s_10k);
    assert!(
        (fly_speed_mps(100.0, true) - fly_speed_mps(100.0, false) * FLY_SPRINT_MULT).abs()
            < 1e-9
    );

    let mut core = LocomotionCore::new();
    core.set_mode(MovementMode::FlyGlide, 0.0, 0.0, 0.25, [-22.0, 10.0, 28.0]);
    core.keys_up = true;
    let mut saw_planetary = false;
    let mut saw_heliocentric = false;
    for _ in 0..500 {
        core.step(0.05, false);
        if core.regime == ScaleRegime::PlanetaryWgs84 {
            saw_planetary = true;
        }
        if core.regime == ScaleRegime::HeliocentricIcrf {
            saw_heliocentric = true;
            break;
        }
    }
    assert!(saw_planetary, "expected climb through PlanetaryWgs84 regime");
    assert!(saw_heliocentric, "expected climb into HeliocentricIcrf regime");
}

#[test]
fn virtual_joystick_normalizes_deadzone_and_unit_circle() {
    assert_eq!(normalize_joystick(0.0, 0.0, 44.0, 0.12), [0.0, 0.0]);
    assert_eq!(normalize_joystick(2.0, -2.0, 44.0, 0.12), [0.0, 0.0]);
    assert_eq!(normalize_joystick(f64::NAN, 10.0, 44.0, 0.12), [0.0, 0.0]);

    let up = normalize_joystick(0.0, -100.0, 44.0, 0.12);
    assert!(up[0].abs() < 1e-9);
    assert!((up[1] - 1.0).abs() < 1e-9);

    let diag = normalize_joystick(80.0, -80.0, 44.0, 0.12);
    let mag = (diag[0] * diag[0] + diag[1] * diag[1]).sqrt();
    assert!((mag - 1.0).abs() < 1e-9);
    assert!(diag[0] > 0.0 && diag[1] > 0.0);
}

#[test]
fn safe_walk_ground_height_keeps_dry_banks_above_water_and_allows_wading() {
    clear_dem_heightfield();
    let dry_bank = safe_walk_ground_height(-40.0, 0.0, 0.1);
    assert!(dry_bank >= CATCHMENT_WATER_LEVEL_M + 0.05 - 1e-6);

    let rx16 = catchment_river_x(16.0);
    let bed16 = terrain_height_at(rx16, 16.0);
    assert!(safe_walk_ground_height(rx16, 16.0, bed16) < CREEK_WATER_LEVEL_M);

    assert!((safe_walk_ground_height(-18.0, 8.0, 540.0) - 540.0).abs() < 1e-9);
}
