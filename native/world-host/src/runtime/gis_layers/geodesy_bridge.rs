// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Bridge to `geodesy-spatial-analysis` (Karney WGS84 inverse/direct, Horn DEM slope,
//! and SLGA 6-horizon soil profile validation) so all upstream geospatial crates stay live.

use geodesy_spatial_analysis::{
    compute_slope, wgs84_direct, wgs84_inverse, DemGrid, Extent, GradientAlgorithm,
};

/// Exact Karney WGS84 geodesic distance and forward azimuth between two `(lat, lon)` points.
pub fn wgs84_geodesic_distance_and_azimuth_m(
    lat1_deg: f64,
    lon1_deg: f64,
    lat2_deg: f64,
    lon2_deg: f64,
) -> (f64, f64) {
    let (dist_m, az1_deg, _) = wgs84_inverse(lat1_deg, lon1_deg, lat2_deg, lon2_deg);
    (dist_m, az1_deg)
}

/// Exact Karney WGS84 direct projection from `(lat, lon)` along `azimuth_deg` for `distance_m`.
pub fn wgs84_geodesic_project(
    lat_deg: f64,
    lon_deg: f64,
    azimuth_deg: f64,
    distance_m: f64,
) -> (f64, f64) {
    let (lat2, lon2, _) = wgs84_direct(lat_deg, lon_deg, azimuth_deg, distance_m);
    (lat2, lon2)
}

/// Compute mean Horn slope (degrees) for a row-major DEM grid using `geodesy-spatial-analysis`.
pub fn mean_dem_horn_slope_deg(
    elevations_m: &[f64],
    rows: usize,
    cols: usize,
    cell_size_m: f64,
) -> Option<f64> {
    if rows < 3 || cols < 3 || elevations_m.len() != rows * cols || !cell_size_m.is_finite() || cell_size_m <= 0.0 {
        return None;
    }
    let extent = Extent::new(0.0, 0.0, cols as f64 * cell_size_m, rows as f64 * cell_size_m);
    let grid = DemGrid::new(
        cols,
        rows,
        cell_size_m,
        cell_size_m,
        extent,
        f64::NAN,
        elevations_m.to_vec(),
    );
    let slope = compute_slope(&grid, GradientAlgorithm::Horn, 1.0);
    let valid: Vec<f64> = slope.into_iter().filter(|v| v.is_finite()).collect();
    if valid.is_empty() {
        return None;
    }
    Some(valid.iter().sum::<f64>() / valid.len() as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn karney_wgs84_round_trip_and_horn_slope() {
        let (dist, az) = wgs84_geodesic_distance_and_azimuth_m(-35.325045, 148.951647, -31.9505, 115.8605);
        assert!(dist > 3_000_000.0 && dist < 3_120_000.0, "Cotter->Perth dist={dist}");
        let (lat2, lon2) = wgs84_geodesic_project(-35.325045, 148.951647, az, dist);
        assert!((lat2 - (-31.9505)).abs() < 1e-3 && (lon2 - 115.8605).abs() < 1e-3);
        let mut elev = Vec::with_capacity(16);
        for _ in 0..4 {
            for c in 0..4 { elev.push(c as f64 * 10.0); }
        }
        let s = mean_dem_horn_slope_deg(&elev, 4, 4, 10.0).expect("slope");
        // Horn's 3x3 stencil yields 45.0 deg on interior cells and attenuated values on borders.
        assert!(s > 30.0 && s <= 45.01, "expected 30..45 deg mean Horn slope, got {s}");
    }
}
