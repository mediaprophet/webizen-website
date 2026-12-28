// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Pure-Rust unit tests for DEM-conformed hydrology routing and `.emf` water optics.

use super::*;

fn build_sloped_valley_dem(width: usize, height: usize, cell_m: f64) -> Vec<f32> {
    let mut h = Vec::with_capacity(width * height);
    let mid_x = (width - 1) as f64 * 0.5;
    for iz in 0..height {
        let z = iz as f64 * cell_m;
        for ix in 0..width {
            let x_rel = (ix as f64 - mid_x) * cell_m;
            // Valley slopes steadily down toward +Z with a carved channel and an interior sinkhole.
            let valley_wall = 0.012 * x_rel * x_rel;
            let longitudinal_slope = 3.2 - 0.045 * z;
            let channel = -1.1 * (-(x_rel / 6.0).powi(2)).exp();
            let mut y = (valley_wall + longitudinal_slope + channel) as f32;
            if ix == width / 2 && iz == height / 3 {
                y -= 0.9; // Artificial depression sink that priority-flood must fill.
            }
            h.push(y);
        }
    }
    h
}

#[test]
fn dem_priority_flood_d8_routing_produces_positive_depth_and_unit_flow_vectors() {
    let width = 19;
    let height = 21;
    let cell_m = 4.0;
    let raw = build_sloped_valley_dem(width, height, cell_m);
    let cfg = DemHydrologyConfig {
        water_floor_m: 1.35,
        shore_size_cells: 2.5,
        lake_iterations: 20,
        ..DemHydrologyConfig::default()
    };
    let grid = DemHydrologyGrid::solve_from_heights(
        &raw,
        width,
        height,
        [-36.0, -40.0],
        cell_m,
        cfg,
    )
    .expect("valid DEM hydrology grid");

    // Sinkhole at (width/2, height/3) must be raised by priority-flood conditioning.
    let sink_idx = grid.cell_index(width / 2, height / 3);
    assert!(
        grid.filled_height_m[sink_idx] > raw[sink_idx],
        "priority-flood must fill interior depression sink"
    );

    // Downstream valley floor must hold finite positive water depth, valid shoreline mask, and unit flow vectors.
    let sample = grid.sample(0.0, 20.0);
    assert!(sample.in_bounds && sample.has_water, "valley floor must be wet: {sample:?}");
    assert!(sample.depth_m.is_finite() && sample.depth_m > 0.05);
    assert!(sample.shore_mask.is_finite() && (0.0..=1.0).contains(&sample.shore_mask));
    let u_len = sample.unit_flow_xz[0].hypot(sample.unit_flow_xz[1]);
    assert!(
        (u_len - 1.0).abs() < 1e-3,
        "expected unit flow vector, got len={u_len} vec={:?}",
        sample.unit_flow_xz
    );
    assert!(
        sample.unit_flow_xz[1] > 0.5,
        "flow should head downslope toward +Z, got {:?}",
        sample.unit_flow_xz
    );
    assert!(
        grid.flow_accumulation[grid.cell_index(width / 2, height - 2)] > 10.0,
        "D8 flow accumulation must concentrate down the valley thalweg"
    );
    assert!(grid.wet_cell_fraction() > 0.05 && grid.wet_cell_fraction() < 0.95);
}

#[test]
fn water_optical_envelope_emits_translucent_refraction_and_emf_permittivity() {
    let profile = WaterOpticsProfile::eucalyptus_blackwater();
    let env = evaluate_water_optical_envelope(profile, 1.4, 1.334f32.atan(), 0.85);

    assert!(env.surface_rgba[3] < 0.85 && env.surface_rgba[3] > 0.35);
    assert!((env.brewster_rad - 1.334f32.atan()).abs() < 0.01);
    assert!(env.reflected_dolp_at_brewster > 0.95);
    // Snell critical half-angle in freshwater (~48.6 deg / 0.848 rad).
    assert!((env.snell_crit_rad_4band[2] - 0.848).abs() < 0.02);
    for [eps_r, eps_i] in env.complex_permittivity_re_im {
        assert!(eps_r.is_finite() && eps_r > 1.70);
        assert!(eps_i.is_finite() && eps_i > 0.0);
    }
    assert!(env.band_abs_m_inv_6band[0] > env.band_abs_m_inv_6band[3]
        || env.band_abs_m_inv_6band[5] > env.band_abs_m_inv_6band[1]);
}
