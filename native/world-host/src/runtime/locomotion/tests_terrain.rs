// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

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
fn catchment_height_parity_at_campsite_and_creek_bed() {
    // Matches site/world/field-study.vibe camp_rig origin Y = 4.4909216892549235
    let camp_y = catchment_height_at(-22.0, 28.0);
    assert!(
        (camp_y - 4.4909216892549235).abs() < 1e-6,
        "campsite (-22, 28) expected ~4.4909 m, got {camp_y}"
    );
    // Flat campsite clearing within 8 m radius
    assert!((catchment_height_at(-20.0, 28.0) - camp_y).abs() < 1e-9);

    // Creek bed centreline at z = 0 and z = 16 lies submerged below 0.24 m water surface
    let rx0 = catchment_river_x(0.0);
    assert!(rx0.abs() < 1e-9);
    let bed0 = catchment_height_at(rx0, 0.0);
    assert!(bed0 < CREEK_WATER_LEVEL_M, "creek bed at z=0 expected < 0.24 m, got {bed0}");

    let rx16 = catchment_river_x(16.0);
    let bed16 = catchment_height_at(rx16, 16.0);
    assert!(bed16 < CREEK_WATER_LEVEL_M, "creek bed at z=16 expected < 0.24 m, got {bed16}");
    assert!(creek_wade_factor(bed16) < 1.0);
    assert!((creek_wade_factor(camp_y) - 1.0).abs() < 1e-9);
}

#[test]
fn campsite_soil_is_level_and_hillside_normal_tilts() {
    let n_camp = catchment_normal_at(-22.0, 28.0);
    assert!(
        (n_camp[1] - 1.0).abs() < 0.02,
        "camp clearing must be nearly level, ny={}",
        n_camp[1]
    );
    assert!(catchment_slope_rad_at(-22.0, 28.0) < 0.05);

    // North woodland rise: finite-difference normal leans off +Y.
    let n_hill = catchment_normal_at(-40.0, -120.0);
    assert!(
        n_hill[1] < 0.995,
        "hillside normal should tilt, ny={}",
        n_hill[1]
    );
    let (y, pitch, roll) = sample_contact_plane(
        -40.0,
        -120.0,
        0.0,
        1.36,
        0.78,
        catchment_height_at,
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

    // Verify WalkExplore -> FlyGlide climb crosses into PlanetaryWgs84 (10 km+) then HeliocentricIcrf (10,000 km+)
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

    // Full up push (dy = -100, beyond max_radius 44) clamps to [0.0, 1.0] forward
    let up = normalize_joystick(0.0, -100.0, 44.0, 0.12);
    assert!(up[0].abs() < 1e-9);
    assert!((up[1] - 1.0).abs() < 1e-9);

    // Diagonal overflow stays inside unit circle
    let diag = normalize_joystick(80.0, -80.0, 44.0, 0.12);
    let mag = (diag[0] * diag[0] + diag[1] * diag[1]).sqrt();
    assert!((mag - 1.0).abs() < 1e-9);
    assert!(diag[0] > 0.0 && diag[1] > 0.0);
}

#[test]
fn walk_mode_pale_clearing_and_dry_bank_never_sink() {
    let camp_y = catchment_height_at(-22.0, 28.0);
    // Everywhere in the pale clearing behind the camper, feet stay >= clearing terrace.
    for &(x, z) in &[(-34.0, 16.0), (-25.6, 31.4), (-10.0, 20.0), (-8.0, 40.0)] {
        let safe = safe_walk_ground_height(x, z, 0.2);
        assert!(
            safe >= camp_y - 1e-6,
            "clearing ({x}, {z}) must stay >= {camp_y}, got {safe}"
        );
    }
    // Dry bank outside the creek channel never dips below CATCHMENT_WATER_LEVEL_M + 0.05.
    let dry_bank = safe_walk_ground_height(-40.0, 0.0, 0.1);
    assert!(dry_bank >= CATCHMENT_WATER_LEVEL_M + 0.05 - 1e-6);

    // Genuine creek channel still permits wading below CREEK_WATER_LEVEL_M.
    let rx16 = catchment_river_x(16.0);
    let bed16 = catchment_height_at(rx16, 16.0);
    assert!(safe_walk_ground_height(rx16, 16.0, bed16) < CREEK_WATER_LEVEL_M);
}

#[test]
fn pale_beige_clearing_behind_camper_matches_rendered_reference_terrain() {
    // B4-04: Behind the camper (z < 16), canberra-reference-terrain (reference-terrain-model.10d)
    // pokes up to 4.53 m above habitat-terrain's 2.0..3.1 m dip. Feet must stand on top of the
    // rendered pale beige surface with zero waist/chest sink.
    let clearing_samples: &[(f64, f64, f64)] = &[
        (-22.0, 16.0, 3.85),
        (-18.0, 12.0, 4.10),
        (-18.0, 8.0, 4.53),
        (-14.0, 12.0, 3.80),
        (-14.0, 4.0, 4.20),
        (-10.0, 12.0, 3.05),
        (-6.0, 8.0, 3.10),
        (-18.0, 0.0, 3.70),
    ];
    for &(x, z, rendered_min_y) in clearing_samples {
        let raw = catchment_height_at(x, z);
        let safe = safe_walk_ground_height(x, z, raw);
        assert!(
            safe >= rendered_min_y,
            "pale beige clearing ({x}, {z}): safe_walk_ground_height={safe:.3} < rendered {rendered_min_y:.3} (raw habitat-terrain={raw:.3})"
        );
    }
    // High-elevation GIS DriveRegion tablelands (y >= 20 m) are never altered by the woodland envelope.
    assert!((safe_walk_ground_height(-18.0, 8.0, 540.0) - 540.0).abs() < 1e-9);
}
