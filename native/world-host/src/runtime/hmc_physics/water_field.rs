//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::locomotion::{catchment_river_x, terrain_height_at};
use super::super::water::{
    DemHydrologyGrid, WaterOpticsProfile, evaluate_water_optical_envelope,
};
use super::types::{
    ArtefactPhysicsSpec, COTTER_RIVER_WATERLINE_Y_M, WATER_SWIM_MIN_DEPTH_M, WATER_WADE_MIN_DEPTH_M,
};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::sync::Arc;

thread_local! {
    static ACTIVE_DEM_HYDROLOGY: RefCell<Option<Arc<DemHydrologyGrid>>> = const { RefCell::new(None) };
}

/// Mount a solved DEM-conformed hydrology grid as the active runtime water routing source.
pub fn set_active_dem_hydrology(grid: Option<Arc<DemHydrologyGrid>>) {
    ACTIVE_DEM_HYDROLOGY.with(|slot| {
        *slot.borrow_mut() = grid;
    });
}

/// Sample the active mounted DEM-conformed hydrology grid at `(x, z)` when present and in bounds.
pub fn sample_active_dem_hydrology(
    x: f64,
    z: f64,
) -> Option<super::super::water::HydrologyCellSample> {
    ACTIVE_DEM_HYDROLOGY.with(|slot| {
        let s = slot.borrow().as_ref()?.sample(x, z);
        if s.in_bounds { Some(s) } else { None }
    })
}

// ---------------------------------------------------------------------------
// Water Field & Buoyancy (`ZoneWaterField`)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WaterBasin {
    pub id: String,
    pub center_xz: [f64; 2],
    pub half_extents_xz: [f64; 2],
    pub yaw_rad: f64,
    pub waterline_y: f64,
    pub max_depth_m: f64,
    pub flow_xz: [f64; 2],
    pub wave_amp_m: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EmfWaterBrickSample {
    pub x: f64,
    pub z: f64,
    pub waterline_y: f64,
    pub grade_y: f64,
    pub flow_xz: [f64; 2],
    pub cell_radius_m: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WaterSample {
    pub has_water: bool,
    pub waterline_y: f64,
    pub depth_m: f64,
    pub flow_xz: [f64; 2],
    pub wave_heave_m: f64,
    pub wave_pitch_rad: f64,
    pub wave_roll_rad: f64,
}

/// Extended hydrological sample exposing shoreline blend, unit flow vector,
/// Froude rapids metric, whitewater aeration, and 550 nm complex permittivity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WaterHydrologySample {
    pub sample: WaterSample,
    pub shore_mask: f32,
    pub unit_flow_xz: [f32; 2],
    pub froude_number: f32,
    pub whitewater_foam: f32,
    pub complex_permittivity_550nm: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum PlayerWaterState {
    Dry,
    Wading { depth_m: f64, drag_factor: f64 },
    Swimming { waterline_y: f64, flow_xz: [f64; 2] },
}

#[derive(Clone, Debug, Default)]
pub struct ZoneWaterField {
    #[allow(dead_code)]
    pub emf_verified: bool,
    #[allow(dead_code)]
    pub emf_version: u16,
    pub emf_brick_count: u32,
    pub emf_samples: Vec<EmfWaterBrickSample>,
    pub basins: Vec<WaterBasin>,
}

impl ZoneWaterField {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_dem_hydrology(&mut self, grid: Arc<DemHydrologyGrid>) {
        set_active_dem_hydrology(Some(grid));
    }

    pub fn register_basin(&mut self, basin: WaterBasin) {
        self.basins.retain(|b| b.id != basin.id);
        self.basins.push(basin);
    }

    /// Automatically register a water basin when placing a `natural-pool` or `reed-bed-wetland`.
    pub fn register_artefact_basin(
        &mut self,
        instance_id: &str,
        spec: &ArtefactPhysicsSpec,
        center: [f64; 3],
        yaw_rad: f64,
    ) {
        let slug = spec.slug.as_str();
        let is_pool = slug == "natural-pool";
        let is_wetland = slug == "reed-bed-wetland";
        if !is_pool && !is_wetland {
            return;
        }
        let half_len = (spec.length_m.unwrap_or(if is_pool { 5.2 } else { 4.36 }) * 0.5)
            .clamp(0.5, 25.0);
        let half_wid = (spec.width_m.unwrap_or(if is_pool { 3.16 } else { 2.10 }) * 0.5)
            .clamp(0.5, 25.0);
        let max_depth = if is_pool { 1.35 } else { 0.36 };
        let waterline_y = center[1] + if is_pool { 0.25 } else { 0.18 };
        self.register_basin(WaterBasin {
            id: instance_id.to_string(),
            center_xz: [center[0], center[2]],
            half_extents_xz: [half_len * 0.85, half_wid * 0.85],
            yaw_rad,
            waterline_y,
            max_depth_m: max_depth,
            flow_xz: [0.02, 0.0],
            wave_amp_m: if is_pool { 0.012 } else { 0.006 },
        });
    }

    /// Sample water surface, depth, current velocity, and gentle wave kinematics at `(x, z)`.
    pub fn sample_water(&self, x: f64, z: f64, terrain_y: f64, time_s: f64) -> WaterSample {
        let t = if time_s.is_finite() { time_s } else { 0.0 };
        let ground_y = if terrain_y.is_finite() {
            terrain_y
        } else {
            terrain_height_at(x, z)
        };

        // 1. Check explicit Q42EMF64 brick samples if present and covering (x, z).
        let mut best_emf: Option<(f64, &EmfWaterBrickSample)> = None;
        for sample in &self.emf_samples {
            let d = (x - sample.x).hypot(z - sample.z);
            let closer = match best_emf {
                None => true,
                Some((best_d, _)) => d < best_d,
            };
            if d <= sample.cell_radius_m && closer {
                best_emf = Some((d, sample));
            }
        }
        if let Some((_, emf)) = best_emf {
            let depth = (emf.waterline_y - emf.grade_y.min(ground_y)).max(0.0);
            if depth > 0.01 {
                let (heave, pitch, roll) = evaluate_wave_kinematics(x, z, t, 0.032);
                return WaterSample {
                    has_water: true,
                    waterline_y: emf.waterline_y,
                    depth_m: depth,
                    flow_xz: emf.flow_xz,
                    wave_heave_m: heave,
                    wave_pitch_rad: pitch,
                    wave_roll_rad: roll,
                };
            }
        }

        // 2. Check registered Community Grounds basins (`natural-pool` / `reed-bed-wetland`).
        for basin in &self.basins {
            let dx = x - basin.center_xz[0];
            let dz = z - basin.center_xz[1];
            let (sy, cy) = basin.yaw_rad.sin_cos();
            let lx = dx * cy - dz * sy;
            let lz = dx * sy + dz * cy;
            if lx.abs() <= basin.half_extents_xz[0] && lz.abs() <= basin.half_extents_xz[1] {
                let edge_x = 1.0 - (lx.abs() / basin.half_extents_xz[0]).powi(2);
                let edge_z = 1.0 - (lz.abs() / basin.half_extents_xz[1]).powi(2);
                let profile = (edge_x.max(0.0) * edge_z.max(0.0)).sqrt();
                let depth = (basin.max_depth_m * (0.55 + 0.45 * profile)).max(0.05);
                let (heave, pitch, roll) = evaluate_wave_kinematics(x, z, t, basin.wave_amp_m);
                return WaterSample {
                    has_water: true,
                    waterline_y: basin.waterline_y,
                    depth_m: depth,
                    flow_xz: basin.flow_xz,
                    wave_heave_m: heave,
                    wave_pitch_rad: pitch,
                    wave_roll_rad: roll,
                };
            }
        }

        // 3. DEM-conformed priority-flood / D8 hydrology grid (active heightfield routing).
        if let Some(dem_h) = sample_active_dem_hydrology(x, z) {
            if dem_h.has_water && dem_h.depth_m > 0.01 {
                let amp = (0.016 + 0.024 * dem_h.whitewater_foam as f64).clamp(0.012, 0.048);
                let (heave, pitch, roll) = evaluate_wave_kinematics(x, z, t, amp);
                return WaterSample {
                    has_water: true,
                    waterline_y: dem_h.water_surface_y_m as f64,
                    depth_m: dem_h.depth_m as f64,
                    flow_xz: [dem_h.flow_velocity_xz[0] as f64, dem_h.flow_velocity_xz[1] as f64],
                    wave_heave_m: heave,
                    wave_pitch_rad: pitch,
                    wave_roll_rad: roll,
                };
            }
        }

        // 4. Analytical Cotter River channel fallback (`terrain-v2/build_terrain_v2.py` parity).
        if z.abs() <= 295.0 {
            let rx = catchment_river_x(z);
            let w_ch = 4.8 + 2.0 * (z * 0.023 + 0.4).sin().powi(2);
            let half_w = w_ch + 2.6;
            let dist_from_center = (x - rx).abs();
            if dist_from_center <= half_w {
                let depth_from_terrain = (COTTER_RIVER_WATERLINE_Y_M - ground_y).max(0.0);
                // Inside central channel core, preserve minimum navigable depth even if sampled on coarse terrain.
                let channel_core_depth = if dist_from_center <= w_ch * 0.65 {
                    (1.25 * (1.0 - (dist_from_center / (w_ch * 0.75)).powi(2)).max(0.15))
                        .max(depth_from_terrain)
                } else {
                    depth_from_terrain
                };
                if channel_core_depth > 0.01 {
                    let rx_ahead = catchment_river_x(z + 0.5);
                    let tx = rx_ahead - rx;
                    let tz = 0.5;
                    let tlen = tx.hypot(tz).max(1e-6);
                    let speed = 0.42;
                    let (heave, pitch, roll) = evaluate_wave_kinematics(x, z, t, 0.035);
                    return WaterSample {
                        has_water: true,
                        waterline_y: COTTER_RIVER_WATERLINE_Y_M,
                        depth_m: channel_core_depth,
                        flow_xz: [(tx / tlen) * speed, (tz / tlen) * speed],
                        wave_heave_m: heave,
                        wave_pitch_rad: pitch,
                        wave_roll_rad: roll,
                    };
                }
            }
        }

        WaterSample::default()
    }

    /// Sample water state together with shoreline blend mask, normalized flow direction,
    /// Froude rapids metric, whitewater foam, and 550 nm `.emf` complex permittivity.
    #[allow(dead_code)]
    pub fn sample_water_hydrology(
        &self,
        x: f64,
        z: f64,
        terrain_y: f64,
        time_s: f64,
    ) -> WaterHydrologySample {
        let sample = self.sample_water(x, z, terrain_y, time_s);
        if !sample.has_water {
            return WaterHydrologySample {
                sample,
                ..WaterHydrologySample::default()
            };
        }
        let speed = sample.flow_xz[0].hypot(sample.flow_xz[1]) as f32;
        let (shore_mask, unit_flow_xz, froude_number, whitewater_foam) =
            if let Some(dem_h) = sample_active_dem_hydrology(x, z).filter(|s| s.has_water) {
                (
                    dem_h.shore_mask,
                    dem_h.unit_flow_xz,
                    dem_h.froude_number,
                    dem_h.whitewater_foam,
                )
            } else {
                let len = sample.flow_xz[0].hypot(sample.flow_xz[1]).max(1e-6);
                let shore = (1.0 - (sample.depth_m as f32 / 0.35)).clamp(0.0, 1.0);
                let fr = speed / (9.80665f32 * (sample.depth_m as f32).max(0.05)).sqrt();
                let foam = ((fr - 0.65).max(0.0) * 0.55).clamp(0.0, 1.0);
                (
                    shore,
                    [(sample.flow_xz[0] / len) as f32, (sample.flow_xz[1] / len) as f32],
                    fr,
                    foam,
                )
            };
        let env = evaluate_water_optical_envelope(
            WaterOpticsProfile::eucalyptus_blackwater(),
            sample.depth_m as f32,
            1.334f32.atan(),
            speed,
        );
        WaterHydrologySample {
            sample,
            shore_mask,
            unit_flow_xz,
            froude_number,
            whitewater_foam,
            complex_permittivity_550nm: env.complex_permittivity_re_im[2],
        }
    }
}

fn evaluate_wave_kinematics(x: f64, z: f64, time_s: f64, amp: f64) -> (f64, f64, f64) {
    let p1 = x * 0.65 + z * 0.45 + time_s * 1.85;
    let p2 = x * 0.32 - z * 0.78 + time_s * 1.15;
    let heave = amp * (0.65 * p1.sin() + 0.35 * p2.cos());
    let dh_dx = amp * (0.65 * 0.65 * p1.cos() - 0.35 * 0.32 * p2.sin());
    let dh_dz = amp * (0.65 * 0.45 * p1.cos() + 0.35 * 0.78 * p2.sin());
    let pitch = (-dh_dz).atan().clamp(-0.045, 0.045);
    let roll = dh_dx.atan().clamp(-0.045, 0.045);
    (heave, pitch, roll)
}

/// Evaluate player water immersion state when off any floating pontoon deck.
pub fn evaluate_player_water_state(
    sample: &WaterSample,
    on_floating_deck: bool,
) -> PlayerWaterState {
    if on_floating_deck || !sample.has_water || sample.depth_m <= WATER_WADE_MIN_DEPTH_M {
        PlayerWaterState::Dry
    } else if sample.depth_m > WATER_SWIM_MIN_DEPTH_M {
        PlayerWaterState::Swimming {
            waterline_y: sample.waterline_y,
            flow_xz: sample.flow_xz,
        }
    } else {
        let t = ((sample.depth_m - WATER_WADE_MIN_DEPTH_M)
            / (WATER_SWIM_MIN_DEPTH_M - WATER_WADE_MIN_DEPTH_M))
            .clamp(0.0, 1.0);
        let drag_factor = 0.85 - t * 0.37;
        PlayerWaterState::Wading {
            depth_m: sample.depth_m,
            drag_factor,
        }
    }
}
