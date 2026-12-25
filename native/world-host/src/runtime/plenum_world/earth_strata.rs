//! Four-Stratum Bitemporal Earth Evaluator & reversible anthropogenic earthworks (`WP-21`, `WP-23`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::clock::{BitemporalEarthClock, ScenarioBranch};
use super::m64_types::DEFAULT_NATURAL_REGOLITH_SHEAR_KPA;
use serde::{Deserialize, Serialize};

/// Geometry footprint for reversible `Mode 0x03` anthropogenic cut-and-fill earthworks (Stratum 4).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum EarthworkFootprint {
    /// Road cut/fill corridor with batter slope apron (`Cotter Rd`, `Paddy's River Rd`).
    RoadCorridor {
        ax: f64,
        az: f64,
        bx: f64,
        bz: f64,
        half_width_m: f64,
        batter_margin_m: f64,
    },
    /// Bridge abutment or cleared camp / Community Grounds terrace pad.
    TerracePad {
        cx: f64,
        cz: f64,
        half_w_m: f64,
        half_d_m: f64,
        batter_margin_m: f64,
        yaw_rad: f64,
    },
}

impl EarthworkFootprint {
    /// Smooth spatial influence weight in `[0.0, 1.0]` at `(x, z)`.
    pub fn spatial_influence_01(&self, x: f64, z: f64) -> f64 {
        match *self {
            Self::RoadCorridor {
                ax,
                az,
                bx,
                bz,
                half_width_m,
                batter_margin_m,
            } => {
                let abx = bx - ax;
                let abz = bz - az;
                let len_sq = abx * abx + abz * abz;
                let t = if len_sq <= 1.0e-12 {
                    0.0
                } else {
                    (((x - ax) * abx + (z - az) * abz) / len_sq).clamp(0.0, 1.0)
                };
                let px = ax + t * abx;
                let pz = az + t * abz;
                let dist = (x - px).hypot(z - pz);
                let hw = half_width_m.max(0.1);
                if dist <= hw {
                    1.0
                } else {
                    let batter = batter_margin_m.max(0.25);
                    let u = (1.0 - (dist - hw) / batter).clamp(0.0, 1.0);
                    u * u * (3.0 - 2.0 * u)
                }
            }
            Self::TerracePad {
                cx,
                cz,
                half_w_m,
                half_d_m,
                batter_margin_m,
                yaw_rad,
            } => {
                let dx = x - cx;
                let dz = z - cz;
                let (sy, cy) = yaw_rad.sin_cos();
                let lx = (dx * cy - dz * sy).abs();
                let lz = (dx * sy + dz * cy).abs();
                let ox = (lx - half_w_m.max(0.1)).max(0.0);
                let oz = (lz - half_d_m.max(0.1)).max(0.0);
                let over = ox.hypot(oz);
                if over <= 0.0 {
                    1.0
                } else {
                    let batter = batter_margin_m.max(0.25);
                    let u = (1.0 - over / batter).clamp(0.0, 1.0);
                    u * u * (3.0 - 2.0 * u)
                }
            }
        }
    }
}

/// Reversible `Mode 0x03` anthropogenic earthwork modifier (Stratum 4).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnthropogenicEarthworkModifier {
    pub id: String,
    pub valid_from_year: f64,
    pub seal_upgrade_year: Option<f64>,
    pub construction_ramp_years: f64,
    /// Vertical cut (`< 0`) or fill (`> 0`) delta applied relative to Stratum 1 regolith (`m`).
    pub cut_fill_delta_m: f64,
    /// Unsealed compacted gravel / abutment shear strength (`kPa`).
    pub unsealed_shear_kpa: f32,
    /// Sealed bitumen / engineered slab shear strength (`kPa`) once `valid_year >= seal_upgrade_year`.
    pub sealed_shear_kpa: f32,
    /// When `true`, modern 2026 LiDAR `.m64` tiles already contain this earthwork baked in.
    pub baked_in_modern_lidar: bool,
    pub footprint: EarthworkFootprint,
}

impl AnthropogenicEarthworkModifier {
    /// Temporal activation weight `w_i(t)` in `[0.0, 1.0]`.
    pub fn temporal_weight_01(&self, valid_year: f64) -> f64 {
        if valid_year < self.valid_from_year {
            return 0.0;
        }
        let ramp = self.construction_ramp_years.max(0.05);
        let u = ((valid_year - self.valid_from_year) / ramp).clamp(0.0, 1.0);
        u * u * (3.0 - 2.0 * u)
    }

    pub fn effective_constructed_shear_kpa(&self, valid_year: f64) -> f32 {
        if let Some(seal_yr) = self.seal_upgrade_year {
            if valid_year >= seal_yr {
                let u = ((valid_year - seal_yr) / 1.5).clamp(0.0, 1.0) as f32;
                let s = u * u * (3.0 - 2.0 * u);
                return self.unsealed_shear_kpa * (1.0 - s) + self.sealed_shear_kpa * s;
            }
        }
        self.unsealed_shear_kpa
    }
}

/// Complete Four-Stratum Bitemporal Earth evaluation at `(x, z)` and [`BitemporalEarthClock`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FourStratumSample {
    pub regolith_baseline_m: f64,
    pub river_discharge_m3s: f64,
    pub water_surface_offset_m: f64,
    pub fluid_depth_m: f64,
    pub flow_xy_mps: [f32; 2],
    pub species_age_factor: f64,
    pub canopy_fire_recovery_01: f64,
    pub fire_char_intensity_01: f64,
    pub earthwork_weight_01: f64,
    pub earthwork_cut_fill_delta_m: f64,
    pub effective_elevation_m: f64,
    pub effective_shear_kpa: f32,
}

/// Unified Four-Stratum Bitemporal Earth Evaluator (`WP-21`, `WP-23`, `EARTH-01..05`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FourStratumEarthEvaluator {
    pub earthworks: Vec<AnthropogenicEarthworkModifier>,
    /// Reference mature woodland cohort germination year for default Stratum 3 evaluation.
    pub reference_germination_year: f64,
}

impl Default for FourStratumEarthEvaluator {
    fn default() -> Self {
        Self::cotter_bend_default()
    }
}

impl FourStratumEarthEvaluator {
    /// Canonical SE Australia / Cotter Bend four-stratum configuration.
    pub fn cotter_bend_default() -> Self {
        Self {
            reference_germination_year: 1945.0,
            earthworks: vec![
                AnthropogenicEarthworkModifier {
                    id: "cotter-road-cut".into(),
                    valid_from_year: 1912.0,
                    seal_upgrade_year: Some(1968.0),
                    construction_ramp_years: 2.0,
                    cut_fill_delta_m: -0.68,
                    unsealed_shear_kpa: 240.0,
                    sealed_shear_kpa: 950.0,
                    baked_in_modern_lidar: true,
                    footprint: EarthworkFootprint::RoadCorridor {
                        ax: -280.0,
                        az: 148.0,
                        bx: 280.0,
                        bz: 148.0,
                        half_width_m: 4.5,
                        batter_margin_m: 5.5,
                    },
                },
                AnthropogenicEarthworkModifier {
                    id: "paddys-river-road-cut".into(),
                    valid_from_year: 1912.0,
                    seal_upgrade_year: Some(1972.0),
                    construction_ramp_years: 2.0,
                    cut_fill_delta_m: -0.54,
                    unsealed_shear_kpa: 225.0,
                    sealed_shear_kpa: 920.0,
                    baked_in_modern_lidar: true,
                    footprint: EarthworkFootprint::RoadCorridor {
                        ax: 38.0,
                        az: -260.0,
                        bx: 52.0,
                        bz: 260.0,
                        half_width_m: 4.0,
                        batter_margin_m: 5.0,
                    },
                },
                AnthropogenicEarthworkModifier {
                    id: "cotter-bridge-abutment".into(),
                    valid_from_year: 1915.0,
                    seal_upgrade_year: Some(1965.0),
                    construction_ramp_years: 1.5,
                    cut_fill_delta_m: 0.95,
                    unsealed_shear_kpa: 480.0,
                    sealed_shear_kpa: 1200.0,
                    baked_in_modern_lidar: true,
                    footprint: EarthworkFootprint::TerracePad {
                        cx: 0.0,
                        cz: 148.0,
                        half_w_m: 8.5,
                        half_d_m: 5.5,
                        batter_margin_m: 4.0,
                        yaw_rad: 0.0,
                    },
                },
                AnthropogenicEarthworkModifier {
                    id: "cotter-camp-terrace-pad".into(),
                    valid_from_year: 1975.0,
                    seal_upgrade_year: None,
                    construction_ramp_years: 1.5,
                    cut_fill_delta_m: -0.42,
                    unsealed_shear_kpa: 195.0,
                    sealed_shear_kpa: 195.0,
                    baked_in_modern_lidar: true,
                    footprint: EarthworkFootprint::TerracePad {
                        cx: 28.0,
                        cz: 18.0,
                        half_w_m: 12.0,
                        half_d_m: 16.0,
                        batter_margin_m: 3.5,
                        yaw_rad: 0.0,
                    },
                },
                AnthropogenicEarthworkModifier {
                    id: "community-grounds-terrace-pad".into(),
                    valid_from_year: 1978.0,
                    seal_upgrade_year: Some(2028.0),
                    construction_ramp_years: 1.5,
                    cut_fill_delta_m: -0.36,
                    unsealed_shear_kpa: 210.0,
                    sealed_shear_kpa: 420.0,
                    baked_in_modern_lidar: true,
                    footprint: EarthworkFootprint::TerracePad {
                        cx: 52.0,
                        cz: 148.0,
                        half_w_m: 28.0,
                        half_d_m: 24.0,
                        batter_margin_m: 6.5,
                        yaw_rad: 0.0,
                    },
                },
            ],
        }
    }

    pub fn add_earthwork(&mut self, modifier: AnthropogenicEarthworkModifier) {
        self.earthworks.retain(|m| m.id != modifier.id);
        self.earthworks.push(modifier);
    }

    /// Evaluate Stratum 2 hydrological discharge `Q(t)` (`m^3/s`) and water-surface elevation offset (`m`).
    pub fn evaluate_hydrology_flux(&self, clock: &BitemporalEarthClock) -> (f64, f64) {
        let yr = clock.valid_year;
        let (mut q_m3s, mut wl_offset_m) = if yr < 1915.0 {
            (4.80, 0.18)
        } else if yr < 1951.0 {
            let u = ((yr - 1915.0) / 2.0).clamp(0.0, 1.0);
            let s = u * u * (3.0 - 2.0 * u);
            (4.80 + (2.60 - 4.80) * s, 0.18 + (0.04 - 0.18) * s)
        } else if yr < 2013.0 {
            let u = ((yr - 1951.0) / 2.0).clamp(0.0, 1.0);
            let s = u * u * (3.0 - 2.0 * u);
            let base_q = 2.60 + (1.35 - 2.60) * s;
            let base_wl = 0.04 + (-0.11 - 0.04) * s;
            let drought_gauss = (-((yr - 2006.5) / 3.2).powi(2)).exp();
            (base_q - 0.58 * drought_gauss, base_wl - 0.10 * drought_gauss)
        } else {
            let u = ((yr - 2013.0) / 1.5).clamp(0.0, 1.0);
            let s = u * u * (3.0 - 2.0 * u);
            (1.35 + (2.15 - 1.35) * s, -0.11 + (0.0 - (-0.11)) * s)
        };

        let frac = yr.rem_euclid(1.0);
        let seasonal = (core::f64::consts::TAU * (frac - 0.78)).cos();
        q_m3s *= 1.0 + 0.18 * seasonal;
        wl_offset_m += 0.04 * seasonal;

        match clock.scenario_branch {
            ScenarioBranch::EmpiricalBaseline => {}
            ScenarioBranch::CooperativeCommons2050 => {
                q_m3s *= 1.12;
                wl_offset_m += 0.06;
            }
            ScenarioBranch::DroughtStressRegime => {
                q_m3s *= 0.42;
                wl_offset_m -= 0.24;
            }
            ScenarioBranch::StormFloodRegime => {
                q_m3s *= 3.80;
                wl_offset_m += 0.85;
            }
            ScenarioBranch::Counterfactual(code) => {
                let phase = ((code % 11) as f64 - 5.0) * 0.03;
                q_m3s = (q_m3s * (1.0 + phase)).max(0.25);
                wl_offset_m += phase * 0.5;
            }
        }

        (q_m3s.max(0.15), wl_offset_m)
    }

    /// Evaluate Stratum 3 continuous species allometric age factor and post-2003 fire recovery.
    pub fn evaluate_ecology_and_fire(
        &self,
        clock: &BitemporalEarthClock,
        cohort_germination_year: Option<f64>,
    ) -> (f64, f64, f64) {
        let yr = clock.valid_year;
        let germ = cohort_germination_year.unwrap_or(self.reference_germination_year);
        let raw_age_yrs = if yr >= germ {
            yr - germ
        } else {
            55.0 + 25.0 * ((germ - yr) * 0.04).tanh()
        };
        let normalized_growth = 0.15 + 1.20 * (1.0 - (-raw_age_yrs / 48.0).exp());
        let species_age_factor = normalized_growth.clamp(0.15, 1.35);

        const CANBERRA_BUSHFIRE_YEAR: f64 = 2003.05;
        let (canopy_fire_recovery_01, fire_char_intensity_01) = if yr < CANBERRA_BUSHFIRE_YEAR {
            (1.0, 0.0)
        } else {
            let dt = yr - CANBERRA_BUSHFIRE_YEAR;
            let recovery = (1.0 - 0.82 * (-dt / 8.5).exp()).clamp(0.18, 1.0);
            let char_residue = (0.92 * (-dt / 14.0).exp()).clamp(0.0, 1.0);
            (recovery, char_residue)
        };

        (
            species_age_factor,
            canopy_fire_recovery_01,
            fire_char_intensity_01,
        )
    }

    /// Evaluate all four temporal strata at `(x, z)` over a base terrain/hydrology sample.
    #[allow(clippy::too_many_arguments)]
    pub fn evaluate_at(
        &self,
        x: f64,
        z: f64,
        clock: &BitemporalEarthClock,
        sampled_elevation_m: f64,
        sampled_fluid_depth_m: f64,
        sampled_flow_xy_mps: [f32; 2],
        sampled_shear_kpa: f32,
        source_is_modern_surveyed_m64: bool,
    ) -> FourStratumSample {
        let mut regolith_baseline_m = sampled_elevation_m;
        let mut natural_regolith_shear = sampled_shear_kpa;
        let mut any_modern_baked_hit = 0.0_f64;

        if source_is_modern_surveyed_m64 {
            for ew in &self.earthworks {
                if ew.baked_in_modern_lidar {
                    let sp = ew.footprint.spatial_influence_01(x, z);
                    if sp > 0.0 {
                        regolith_baseline_m -= sp * ew.cut_fill_delta_m;
                        any_modern_baked_hit = any_modern_baked_hit.max(sp);
                    }
                }
            }
            if any_modern_baked_hit > 0.0 {
                let sf = any_modern_baked_hit as f32;
                natural_regolith_shear =
                    sampled_shear_kpa * (1.0 - sf) + DEFAULT_NATURAL_REGOLITH_SHEAR_KPA * sf;
            }
        }

        let mut earthwork_cut_fill_delta_m = 0.0_f64;
        let mut earthwork_weight_01 = 0.0_f64;
        let mut effective_shear_kpa = natural_regolith_shear;

        for ew in &self.earthworks {
            let w_t = ew.temporal_weight_01(clock.valid_year);
            if w_t <= 0.0 {
                continue;
            }
            let w_s = ew.footprint.spatial_influence_01(x, z);
            let w = w_t * w_s;
            if w <= 0.0 {
                continue;
            }
            earthwork_cut_fill_delta_m += w * ew.cut_fill_delta_m;
            earthwork_weight_01 = earthwork_weight_01.max(w);
            let target_shear = ew.effective_constructed_shear_kpa(clock.valid_year);
            let wf = w as f32;
            effective_shear_kpa = effective_shear_kpa * (1.0 - wf) + target_shear * wf;
        }

        let effective_elevation_m = regolith_baseline_m + earthwork_cut_fill_delta_m;

        let (river_discharge_m3s, water_surface_offset_m) = self.evaluate_hydrology_flux(clock);
        let q_scale = (river_discharge_m3s / 2.15).sqrt() as f32;
        let fluid_depth_m = if sampled_fluid_depth_m > 0.001 {
            (sampled_fluid_depth_m + water_surface_offset_m).max(0.0)
        } else {
            0.0
        };
        let flow_xy_mps = if fluid_depth_m > 0.0 {
            [
                sampled_flow_xy_mps[0] * q_scale,
                sampled_flow_xy_mps[1] * q_scale,
            ]
        } else {
            [0.0, 0.0]
        };

        let (species_age_factor, canopy_fire_recovery_01, fire_char_intensity_01) =
            self.evaluate_ecology_and_fire(clock, None);

        FourStratumSample {
            regolith_baseline_m,
            river_discharge_m3s,
            water_surface_offset_m,
            fluid_depth_m,
            flow_xy_mps,
            species_age_factor,
            canopy_fire_recovery_01,
            fire_char_intensity_01,
            earthwork_weight_01,
            earthwork_cut_fill_delta_m,
            effective_elevation_m,
            effective_shear_kpa,
        }
    }
}
