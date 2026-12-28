// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Priority-flood depression fill, D8 flow-direction/accumulation routing,
//! hydrostatic lake equalization, and Manning shallow-water velocity vectors
//! over the active DEM heightfield (`terrain-erosion-solvers` + `biosphere-authoring-forge`).

use biosphere_authoring_forge::evaluate_shallow_water_obstacle_interaction_zero_heap;
use serde::{Deserialize, Serialize};
use terrain_erosion_solvers::{
    D8_OFFSETS, LakeConfig, carve_channels, d8_flow_directions, fill_lakes, flow_accumulation,
    priority_flood_fill,
};

/// Configuration for building a DEM-conformed hydrology grid from a heightfield.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DemHydrologyConfig {
    pub water_floor_m: f32,
    pub precipitation: f32,
    pub shore_size_cells: f32,
    pub lake_iterations: usize,
    pub channel_downcutting: f32,
    pub stream_area_fraction: f32,
    pub manning_n: f32,
    pub riparian_root_density: f32,
}

impl Default for DemHydrologyConfig {
    fn default() -> Self {
        Self {
            water_floor_m: 0.24,
            precipitation: 0.14,
            shore_size_cells: 3.0,
            lake_iterations: 24,
            channel_downcutting: 1.4,
            stream_area_fraction: 0.03,
            manning_n: 0.035,
            riparian_root_density: 0.28,
        }
    }
}

/// Interpolated hydrological sample at an arbitrary world `(x, z)` coordinate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HydrologyCellSample {
    pub in_bounds: bool,
    pub has_water: bool,
    pub bed_height_m: f32,
    pub water_surface_y_m: f32,
    pub depth_m: f32,
    pub shore_mask: f32,
    pub accumulation: f32,
    /// Normalized unit horizontal flow vector `(ux, uz)` along D8 steepest descent.
    pub unit_flow_xz: [f32; 2],
    /// Physical shallow-water flow velocity `(vx, vz)` in m/s from Manning routing.
    pub flow_velocity_xz: [f32; 2],
    pub froude_number: f32,
    pub whitewater_foam: f32,
}

/// Solved DEM-conformed hydrology grid containing bathymetry, shoreline masks,
/// D8 drainage accumulation, and normalized + Manning velocity vectors.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DemHydrologyGrid {
    pub width: usize,
    pub height: usize,
    pub min_xz: [f64; 2],
    pub cell_size_m: f64,
    pub water_floor_m: f32,
    pub filled_height_m: Vec<f32>,
    pub carved_bed_m: Vec<f32>,
    pub water_surface_y_m: Vec<f32>,
    pub depth_m: Vec<f32>,
    pub shore_mask: Vec<f32>,
    pub d8_directions: Vec<u8>,
    pub flow_accumulation: Vec<f32>,
    pub unit_flow_xz: Vec<[f32; 2]>,
    pub flow_velocity_xz: Vec<[f32; 2]>,
    pub froude_number: Vec<f32>,
    pub whitewater_foam: Vec<f32>,
}

impl DemHydrologyGrid {
    /// Solve priority-flood depression fill, D8 flow routing, channel carving,
    /// hydrostatic lake equalization, and Manning shallow-water velocities.
    pub fn solve_from_heights(
        raw_heights: &[f32],
        width: usize,
        height: usize,
        min_xz: [f64; 2],
        cell_size_m: f64,
        cfg: DemHydrologyConfig,
    ) -> Result<Self, &'static str> {
        let total = width
            .checked_mul(height)
            .ok_or("DEM hydrology grid dimensions overflow")?;
        if width < 3 || height < 3 || raw_heights.len() != total {
            return Err("DEM hydrology requires width>=3, height>=3, matching buffer len");
        }
        let step_m = if cell_size_m.is_finite() && cell_size_m > 0.05 {
            cell_size_m
        } else {
            return Err("DEM hydrology cell_size_m must be finite and > 0.05 m");
        };

        // Guard datum offset so negative beds (e.g. -0.8 m river channel) are not clamped by carve_channels.
        let min_h = raw_heights
            .iter()
            .copied()
            .filter(|v| v.is_finite())
            .fold(f32::INFINITY, f32::min);
        let datum_shift = if min_h.is_finite() && min_h < 0.0 {
            -min_h
        } else {
            0.0
        };

        let mut filled_shifted: Vec<f32> = raw_heights
            .iter()
            .map(|&h| if h.is_finite() { h + datum_shift } else { datum_shift })
            .collect();
        priority_flood_fill(&mut filled_shifted, width, height);

        let d8_dirs = d8_flow_directions(&filled_shifted, width, height);
        let accum = flow_accumulation(&filled_shifted, &d8_dirs, width, height);

        let mut carved_shifted = filled_shifted.clone();
        let stream_threshold = ((total as f32) * cfg.stream_area_fraction.clamp(0.005, 0.25))
            .max(2.0);
        carve_channels(
            &mut carved_shifted,
            &accum,
            width,
            height,
            cfg.channel_downcutting.clamp(0.0, 8.0),
            stream_threshold,
        );

        let raw_shifted: Vec<f32> = raw_heights
            .iter()
            .map(|&h| if h.is_finite() { h + datum_shift } else { datum_shift })
            .collect();
        let mut bed_shifted = Vec::with_capacity(total);
        for idx in 0..total {
            bed_shifted.push(raw_shifted[idx].min(carved_shifted[idx]));
        }

        let lake_cfg = LakeConfig {
            water_floor: cfg.water_floor_m + datum_shift,
            precipitation: cfg.precipitation.max(0.0),
            shore_size: cfg.shore_size_cells.clamp(1.0, 12.0),
            iterations: cfg.lake_iterations.clamp(4, 64),
        };
        let lake_out = fill_lakes(&bed_shifted, width, height, &lake_cfg);

        let mut filled_height_m = Vec::with_capacity(total);
        let mut carved_bed_m = Vec::with_capacity(total);
        let mut water_surface_y_m = Vec::with_capacity(total);
        let mut depth_m = Vec::with_capacity(total);
        let mut shore_mask = Vec::with_capacity(total);
        let mut unit_flow_xz = Vec::with_capacity(total);
        let mut flow_velocity_xz = Vec::with_capacity(total);
        let mut froude_number = Vec::with_capacity(total);
        let mut whitewater_foam = Vec::with_capacity(total);

        let inv_2step = 1.0 / (2.0 * step_m as f32);
        let max_accum = accum.iter().copied().fold(1.0f32, f32::max).max(1.0);

        for iz in 0..height {
            for ix in 0..width {
                let idx = iz * width + ix;
                filled_height_m.push(filled_shifted[idx] - datum_shift);
                let bed_y = bed_shifted[idx] - datum_shift;
                carved_bed_m.push(bed_y);
                let surf_y = lake_out.surface[idx] - datum_shift;
                water_surface_y_m.push(surf_y);

                // Ensure high-accumulation carved channels retain realistic thalweg water depth.
                let base_depth = lake_out.depth[idx].max(0.0);
                let channel_bonus = if accum[idx] >= stream_threshold {
                    let frac = (accum[idx] / max_accum).sqrt().clamp(0.0, 1.0);
                    (0.18 + 0.55 * frac).max(base_depth)
                } else {
                    base_depth
                };
                let d = if base_depth > 0.005 {
                    base_depth
                } else if accum[idx] >= stream_threshold * 1.5 {
                    channel_bonus
                } else {
                    0.0
                };
                depth_m.push(d);

                let mut shore = lake_out.shore[idx].clamp(0.0, 1.0);
                if d > 0.0 && d < 0.35 && shore < 0.01 {
                    shore = (1.0 - d / 0.35).clamp(0.0, 1.0);
                }
                shore_mask.push(shore);

                let lx = ix.saturating_sub(1);
                let rx = (ix + 1).min(width - 1);
                let uz_i = iz.saturating_sub(1);
                let dz_i = (iz + 1).min(height - 1);
                let grad_x = (bed_shifted[iz * width + rx] - bed_shifted[iz * width + lx]) * inv_2step;
                let grad_z = (bed_shifted[dz_i * width + ix] - bed_shifted[uz_i * width + ix]) * inv_2step;

                let dir = d8_dirs[idx];
                let (mut ux, mut uz) = if dir < 8 {
                    let (ox, oz) = D8_OFFSETS[dir as usize];
                    let len = ((ox * ox + oz * oz) as f32).sqrt().max(1e-6);
                    (ox as f32 / len, oz as f32 / len)
                } else {
                    let g_len = grad_x.hypot(grad_z);
                    if g_len > 1e-5 {
                        (-grad_x / g_len, -grad_z / g_len)
                    } else {
                        (0.0, 0.0)
                    }
                };
                let ulen = ux.hypot(uz);
                if ulen > 1e-6 {
                    ux /= ulen;
                    uz /= ulen;
                }
                unit_flow_xz.push([ux, uz]);

                if d > 0.005 {
                    let effective_slope = if grad_x.hypot(grad_z) > 1e-4 {
                        [grad_x, grad_z]
                    } else {
                        [-ux * 0.004, -uz * 0.004]
                    };
                    let report = evaluate_shallow_water_obstacle_interaction_zero_heap(
                        d,
                        effective_slope,
                        cfg.manning_n,
                        cfg.riparian_root_density,
                        0.45,
                        d.min(0.45),
                        1.0,
                    );
                    let spd = report.flow_speed_m_s.clamp(0.0, 6.0);
                    flow_velocity_xz.push([ux * spd, uz * spd]);
                    froude_number.push(report.froude_number);
                    whitewater_foam.push(report.whitewater_foam_intensity.clamp(0.0, 1.0));
                } else {
                    flow_velocity_xz.push([0.0, 0.0]);
                    froude_number.push(0.0);
                    whitewater_foam.push(0.0);
                }
            }
        }

        Ok(Self {
            width,
            height,
            min_xz,
            cell_size_m: step_m,
            water_floor_m: cfg.water_floor_m,
            filled_height_m,
            carved_bed_m,
            water_surface_y_m,
            depth_m,
            shore_mask,
            d8_directions: d8_dirs,
            flow_accumulation: accum,
            unit_flow_xz,
            flow_velocity_xz,
            froude_number,
            whitewater_foam,
        })
    }

    /// Sample the active runtime DEM heightfield (`locomotion::sample_active_dem_height`
    /// falling back to `locomotion::terrain_height_at`) and run full hydrology routing.
    #[cfg(feature = "qualia-runtime")]
    pub fn from_active_terrain(
        min_xz: [f64; 2],
        width: usize,
        height: usize,
        cell_size_m: f64,
        cfg: DemHydrologyConfig,
    ) -> Result<Self, &'static str> {
        let total = width
            .checked_mul(height)
            .ok_or("DEM hydrology dimensions overflow")?;
        let mut heights = Vec::with_capacity(total);
        for iz in 0..height {
            let z = min_xz[1] + (iz as f64) * cell_size_m;
            for ix in 0..width {
                let x = min_xz[0] + (ix as f64) * cell_size_m;
                let h = crate::runtime::locomotion::sample_active_dem_height(x, z)
                    .unwrap_or_else(|| crate::runtime::locomotion::terrain_height_at(x, z));
                heights.push(if h.is_finite() { h as f32 } else { 0.0 });
            }
        }
        Self::solve_from_heights(&heights, width, height, min_xz, cell_size_m, cfg)
    }

    #[inline]
    pub fn max_xz(&self) -> [f64; 2] {
        [
            self.min_xz[0] + ((self.width.saturating_sub(1)) as f64) * self.cell_size_m,
            self.min_xz[1] + ((self.height.saturating_sub(1)) as f64) * self.cell_size_m,
        ]
    }

    /// Nearest cell index for `(ix, iz)`.
    #[inline]
    pub fn cell_index(&self, ix: usize, iz: usize) -> usize {
        iz * self.width + ix
    }

    /// Dominant flow angle in radians (`atan2(vz, vx)`) across wet cells.
    pub fn dominant_flow_angle_rad(&self) -> f32 {
        let mut sx = 0.0f32;
        let mut sz = 0.0f32;
        for (i, &d) in self.depth_m.iter().enumerate() {
            if d > 0.01 {
                let weight = d * (1.0 + self.flow_accumulation[i].ln().max(0.0));
                sx += self.unit_flow_xz[i][0] * weight;
                sz += self.unit_flow_xz[i][1] * weight;
            }
        }
        if sx.hypot(sz) < 1e-5 {
            0.0
        } else {
            sz.atan2(sx)
        }
    }

    /// Fraction of grid cells covered by active routed water (`0.0..=1.0`).
    pub fn wet_cell_fraction(&self) -> f32 {
        if self.depth_m.is_empty() {
            return 0.0;
        }
        let wet = self.depth_m.iter().filter(|&&d| d > 0.01).count();
        wet as f32 / self.depth_m.len() as f32
    }

    /// Bilinearly sample bathymetry, shoreline blend mask, normalized flow direction,
    /// and Manning velocity at world `(x, z)`.
    pub fn sample(&self, x: f64, z: f64) -> HydrologyCellSample {
        if !x.is_finite() || !z.is_finite() || self.width < 2 || self.height < 2 {
            return HydrologyCellSample::default();
        }
        let gx = (x - self.min_xz[0]) / self.cell_size_m;
        let gz = (z - self.min_xz[1]) / self.cell_size_m;
        let max_x = (self.width - 1) as f64;
        let max_z = (self.height - 1) as f64;
        if gx < 0.0 || gz < 0.0 || gx > max_x || gz > max_z {
            return HydrologyCellSample::default();
        }

        let x0 = (gx.floor() as usize).min(self.width - 2);
        let z0 = (gz.floor() as usize).min(self.height - 2);
        let tx = (gx - x0 as f64) as f32;
        let tz = (gz - z0 as f64) as f32;
        let i00 = z0 * self.width + x0;
        let i10 = i00 + 1;
        let i01 = i00 + self.width;
        let i11 = i01 + 1;

        let bilerp = |arr: &[f32]| -> f32 {
            let a = arr[i00] + (arr[i10] - arr[i00]) * tx;
            let b = arr[i01] + (arr[i11] - arr[i01]) * tx;
            a + (b - a) * tz
        };
        let bilerp2 = |arr: &[[f32; 2]]| -> [f32; 2] {
            let ax = arr[i00][0] + (arr[i10][0] - arr[i00][0]) * tx;
            let bx = arr[i01][0] + (arr[i11][0] - arr[i01][0]) * tx;
            let az = arr[i00][1] + (arr[i10][1] - arr[i00][1]) * tx;
            let bz = arr[i01][1] + (arr[i11][1] - arr[i01][1]) * tx;
            [ax + (bx - ax) * tz, az + (bz - az) * tz]
        };

        let depth = bilerp(&self.depth_m).max(0.0);
        let raw_unit = bilerp2(&self.unit_flow_xz);
        let ulen = raw_unit[0].hypot(raw_unit[1]);
        let unit_flow_xz = if ulen > 1e-6 {
            [raw_unit[0] / ulen, raw_unit[1] / ulen]
        } else {
            [0.0, 0.0]
        };

        HydrologyCellSample {
            in_bounds: true,
            has_water: depth > 0.01,
            bed_height_m: bilerp(&self.carved_bed_m),
            water_surface_y_m: bilerp(&self.water_surface_y_m),
            depth_m: depth,
            shore_mask: bilerp(&self.shore_mask).clamp(0.0, 1.0),
            accumulation: bilerp(&self.flow_accumulation),
            unit_flow_xz,
            flow_velocity_xz: bilerp2(&self.flow_velocity_xz),
            froude_number: bilerp(&self.froude_number).max(0.0),
            whitewater_foam: bilerp(&self.whitewater_foam).clamp(0.0, 1.0),
        }
    }
}
