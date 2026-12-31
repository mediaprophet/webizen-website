// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for the 3D GPU HEALPix Stellar Octree, parsec parallax, Milky Way
//! spiral arms, Sagittarius A*, physical 4D aurora bands, consent-gated HTTP 206
//! descriptors, and smooth logarithmic/exponential super-luminal warp speed law.

use super::*;
use crate::runtime::hyg_star_dome::HygStarDome;
use crate::runtime::ocs_frames::OcsGalacticPose64;

#[test]
fn healpix_nested_bounds_and_determinism() {
    for order in 0..=5_u8 {
        let npix = healpix_npix(order);
        for dir in [
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
            [-0.5, -0.6, -0.62],
        ] {
            let p1 = icrf_unit_to_healpix_nest(dir, order);
            let p2 = icrf_unit_to_healpix_nest(dir, order);
            assert_eq!(p1, p2);
            assert!(p1 < npix, "order {order} pixel {p1} >= npix {npix}");
        }
    }
    assert!(coarse_vibe_sector_id([1.0, 0.0, 0.0], 64) < 12 * 64 * 64);
}

#[test]
fn zero_pre_consent_external_http_206_tile_plans() {
    let mut engine = StellarOctreeEngine::default();
    assert!(!engine.stream_policy.external_consent_granted);
    assert!(engine.request_gaia_tile(17).is_none());
    assert!(engine.request_exoplanet_tile(42).is_none());
    assert_eq!(engine.stream_policy.pre_consent_requests_blocked, 2);
    assert_eq!(engine.stream_policy.authorized_plans_emitted, 0);

    // After explicit consent, valid HTTP 206 Range plans are emitted.
    engine.stream_policy.external_consent_granted = true;
    let gaia = engine.request_gaia_tile(17).expect("gaia plan after consent");
    let exo = engine.request_exoplanet_tile(42).expect("exo plan after consent");
    assert!(gaia.range_header.starts_with("bytes="));
    assert!(exo.range_header.starts_with("bytes="));
    assert_eq!(gaia.catalog, TileCatalogKind::GaiaDr3Healpix);
    assert_eq!(exo.catalog, TileCatalogKind::NasaExoplanetSystems);
    assert_eq!(engine.stream_policy.authorized_plans_emitted, 2);
}

#[test]
fn alpha_centauri_parsec_parallax_distorts_constellation_vs_sol() {
    let dome = HygStarDome::fallback_seed();
    let octree = StellarOctree::from_hyg_dome(&dome);
    let alpha = octree
        .find_by_id(ALPHA_CENTAURI_ID)
        .expect("Alpha Centauri system node");
    assert!((alpha.dist_pc - ALPHA_CENTAURI_DIST_PC).abs() < 1e-3);

    // Measure angular separation between nearby Sirius (2.64 pc) and distant Acrux (98.7 pc).
    let report = octree
        .measure_parallax([0.0; 3], alpha.pos_icrf_pc, 32_349, 60_718)
        .expect("parallax report");
    assert!((report.baseline_pc - ALPHA_CENTAURI_DIST_PC).abs() < 1e-3);
    assert!(
        report.star_a_shift_deg > 10.0,
        "Sirius must show >10 deg 3D parallax shift from Alpha Cen vs Sol, got {}",
        report.star_a_shift_deg
    );
    assert!(
        report.distortion_deg > 1.0,
        "constellation separation must measurably distort, got {}",
        report.distortion_deg
    );

    // Approaching Alpha Centauri brightens its apparent magnitude via inverse-square law.
    let from_sol = octree.build_gpu_instances([0.0; 3], 500.0, 256);
    let near_ac = [
        alpha.pos_icrf_pc[0],
        alpha.pos_icrf_pc[1],
        alpha.pos_icrf_pc[2] + 0.001,
    ];
    let from_ac = octree.build_gpu_instances(near_ac, 500.0, 256);
    let m_sol = from_sol.iter().find(|i| i.hip_id == 71_683).unwrap().apparent_mag;
    let m_near = from_ac.iter().find(|i| i.hip_id == 71_683).unwrap().apparent_mag;
    assert!(m_near < m_sol - 10.0, "expected huge inverse-square brightening: {m_sol} -> {m_near}");
}

#[test]
fn milky_way_spiral_arms_and_sgr_a_star_match_galactic_geometry() {
    let sgr = sagittarius_a_star_descriptor();
    assert!((sgr.dist_pc - SGR_A_STAR_DIST_PC).abs() < 1e-3);
    let g = icrf_to_galactic_pc(sgr.pos_icrf_pc);
    let gl = g[1].atan2(g[0]).to_degrees().rem_euclid(360.0);
    let gn = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt().max(1e-12);
    let gb = (g[2] / gn).clamp(-1.0, 1.0).asin().to_degrees();
    assert!(gl < 1.0 || gl > 359.0, "Sgr A* galactic l={gl}");
    assert!(gb.abs() < 1.0, "Sgr A* galactic b={gb}");

    assert_eq!(MILKY_WAY_SPIRAL_ARMS.len(), 5);
    let core = evaluate_milky_way_density([0.0, 0.0, 0.0]);
    let sol = evaluate_milky_way_density(sol_galactocentric_pc());
    let halo = evaluate_milky_way_density([0.0, 0.0, 12_000.0]);
    assert!(core.total_density > sol.total_density);
    assert!(sol.total_density > halo.total_density * 100.0);

    let cloud = build_milky_way_volume_cloud([0.0; 3], 320, 7);
    assert_eq!(cloud.len(), 321);
    assert!(cloud.iter().any(|p| (p.flags & 8) != 0), "Sgr A* marker missing");
}

#[test]
fn physical_4d_aurora_hooks_separate_oi_and_n2_bands() {
    let green = sample_physical_aurora_emission(112.0, 7.0);
    let red = sample_physical_aurora_emission(255.0, 7.0);
    let violet = sample_physical_aurora_emission(96.0, 8.0);
    assert!(green.linear_rgb[1] > green.linear_rgb[0]);
    assert!(red.linear_rgb[0] > red.linear_rgb[1]);
    assert!(violet.linear_rgb[2] > violet.linear_rgb[0]);
    let profile = build_aurora_altitude_profile(6.0, 12);
    assert_eq!(profile.len(), 12);
    assert_eq!(sample_physical_aurora_emission(112.0, 0.0).linear_rgb, [0.0; 3]);
}

#[test]
fn clickable_ray_pick_and_superluminal_log_warp_reach_alpha_cen_and_sgr_a() {
    let mut engine = StellarOctreeEngine::default();
    let alpha_pos = engine.octree.find_by_id(ALPHA_CENTAURI_ID).unwrap().pos_icrf_pc;
    let plan = engine
        .pick_and_target_star(alpha_pos, 0.05)
        .expect("ray-pick Alpha Centauri");
    assert_eq!(plan.target_id, ALPHA_CENTAURI_ID);
    assert!(plan.estimated_transit_s < 20.0);

    let mut arrived = false;
    let mut max_speed = 0.0_f64;
    for _ in 0..400 {
        let (spd, done) = engine.step_descent(0.05, true);
        max_speed = max_speed.max(spd);
        if done {
            arrived = true;
            break;
        }
    }
    assert!(arrived, "must arrive at Alpha Centauri smoothly in real time");
    assert!(max_speed > SPEED_OF_LIGHT_MPS, "warp must exceed c cleanly");

    // Monotonic logarithmic curve spanning 10 m/s -> c -> kpc/s
    let v0 = log_speed_from_slider(0.0);
    let v_mid = log_speed_from_slider(0.5);
    let v1 = log_speed_from_slider(1.0);
    assert!((v0 - MIN_WARP_SPEED_MPS).abs() < 1e-6);
    assert!(v_mid > SPEED_OF_LIGHT_MPS);
    assert!((v1 - MAX_WARP_SPEED_MPS).abs() / MAX_WARP_SPEED_MPS < 1e-9);
    assert!((slider_from_log_speed(v_mid) - 0.5).abs() < 1e-9);
    assert!(format_warp_speed_label(KILOPARSEC_M).contains("kpc/s"));
    assert!(format_warp_speed_label(SPEED_OF_LIGHT_MPS).contains("c"));

    // Split-precision OcsGalacticPose64 propagation stays exact across 8,178 pc.
    let mut pose = OcsGalacticPose64 {
        ..OcsGalacticPose64::zero()
    };
    step_split_pose_along_warp(&mut pose, [1.0, 0.0, 0.0], KILOPARSEC_M, 0.1);
    let max_cell_abs = pose.coarse_cell.iter().map(|c| c.abs()).max().unwrap_or(0);
    assert!(max_cell_abs > 1_000_000_000, "expected >1e9 1024 m cells, got {max_cell_abs}");
    let half_cell = pose.cell_size_m * 0.5 + 1e-6;
    assert!(pose.local_residual_m.iter().all(|c| c.abs() <= half_cell));

    let (ac_s, sgr_s) = reference_transit_budget_s();
    assert!(ac_s < 20.0 && sgr_s < 25.0);
}
