// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! GPU structural cohort wind sway (`euler_bernoulli_cantilever_state_m`, `BiomeWindUniformGpu`),
//! live solar-ephemeris radiative balance audit, and `monaro_flora_rules.n3` gust coupling (`REQ-RIG-03`).

use qualia_core_db::render::gpu::{
    euler_bernoulli_cantilever_state_m, BiomeWindUniformGpu, CohortDescriptor,
    COHORT_FLAG_ACOUSTIC_EMITTER, COHORT_FLAG_WIND_COUPLED,
};
use serde::{Deserialize, Serialize};

/// Threshold from `monaro_flora_rules.n3` `WesterlyGustAndAcousticAlert` (`> 9,500 mm/s` = `9.5 m/s`).
pub const MONARO_GUST_ALERT_MM_S: u32 = 9_500;

/// Verify `monaro_flora_rules.n3` radiative energy conservation (`albedo + absorptivity + transmissivity <= 10,000 bps`).
#[inline]
pub const fn audit_monaro_radiative_balance(
    albedo_bps: u32,
    absorptivity_bps: u32,
    transmissivity_bps: u32,
) -> bool {
    albedo_bps
        .saturating_add(absorptivity_bps)
        .saturating_add(transmissivity_bps)
        <= 10_000
}

/// Derive live physical sclerophyll canopy radiative fractions `(albedo_bps, absorptivity_bps, transmissivity_bps)`
/// from active solar elevation and cloud diffuse fraction (never constant placeholder literals).
pub fn derive_canopy_radiative_bps(solar_elevation_deg: f64, cloud_cover_01: f32) -> (u32, u32, u32) {
    let el_rad = solar_elevation_deg.clamp(0.0, 90.0).to_radians();
    let cos_z = el_rad.sin().clamp(0.05, 1.0);
    let cloud = cloud_cover_01.clamp(0.0, 1.0) as f64;
    // Grazing solar incidence increases Fresnel canopy reflectance; overcast diffuse light moderates it.
    let grazing = (1.0 - cos_z).powf(2.2);
    let albedo = (0.14 + 0.14 * grazing * (1.0 - 0.55 * cloud)).clamp(0.10, 0.34);
    let transmissivity = (0.18 + 0.08 * cos_z + 0.04 * cloud).clamp(0.12, 0.32);
    let absorptivity = (1.0 - albedo - transmissivity - 0.02).clamp(0.30, 0.72);
    (
        (albedo * 10_000.0).round() as u32,
        (absorptivity * 10_000.0).round() as u32,
        (transmissivity * 10_000.0).round() as u32,
    )
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindCohortSample {
    pub cohort_id: u32,
    pub guild_label: String,
    pub tip_deflection_m: [f32; 3],
    pub tip_slope_xz: [f32; 2],
    pub flutter_energy_j: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindCohortTelemetry {
    pub wind_speed_mps: f32,
    pub wind_dir_xz: [f32; 2],
    pub gust_alert_active: bool,
    pub active_cohorts: usize,
    pub max_cantilever_deflection_m: f32,
    pub total_flutter_energy_j: f32,
    pub canopy_radiative_bps: [u32; 3],
    pub radiative_audit_passed: bool,
    /// True ONLY after live `BiomeWindUniformGpu` has actually been uploaded to `QualiaPortal`.
    pub biome_wind_uniform_updated: bool,
    pub gpu_wind_uploads: u64,
}

/// Build the canonical Monaro / Cotter multi-guild botanical `CohortDescriptor` set
/// (cohort ID `3` = `Eucalyptus pauciflora` Snow Gum canopy referenced in `monaro_flora_rules.n3`).
pub fn build_default_monaro_cohorts() -> Vec<(u32, &'static str, f32, CohortDescriptor)> {
    let flags = COHORT_FLAG_WIND_COUPLED | COHORT_FLAG_ACOUSTIC_EMITTER;
    vec![
        (0, "graminoid_tussock", 0.65, CohortDescriptor::from_circular_cantilever(0, 256, 0.008, 10, 1.8e8, 0.24, flags)),
        (1, "fern_frond", 1.25, CohortDescriptor::from_circular_cantilever(256, 64, 0.015, 11, 3.2e8, 0.28, flags)),
        (2, "riparian_casuarina", 9.5, CohortDescriptor::from_circular_cantilever(320, 48, 0.14, 12, 8.5e9, 0.18, flags)),
        (3, "monaro_eucalyptus_pauciflora", 11.0, CohortDescriptor::from_circular_cantilever(368, 64, 0.18, 13, 9.8e9, 0.16, flags)),
        (4, "fungi_turgid_stipe", 0.14, CohortDescriptor::from_circular_cantilever(432, 32, 0.018, 14, 4.2e7, 0.72, flags)),
    ]
}

/// Live GPU cohort wind forcing engine driving `BiomeWindUniformGpu` and `euler_bernoulli_cantilever_state_m`.
pub struct WindCohortEngine {
    pub cohorts: Vec<(u32, &'static str, f32, CohortDescriptor)>,
    pub time_s: f32,
    pub base_wind_mps: f32,
    pub wind_azimuth_rad: f32,
    pub override_wind_mps: Option<f32>,
    pub gust_threshold_mm_s: u32,
    pub solar_elevation_deg: f64,
    pub cloud_cover_01: f32,
    pub last_uniform: BiomeWindUniformGpu,
    pub last_samples: Vec<WindCohortSample>,
    pub last_telemetry: WindCohortTelemetry,
    last_gpu_upload_time_s: f32,
    last_gpu_upload_speed_mps: f32,
    last_gpu_upload_gust: bool,
    gpu_wind_uploads: u64,
}

impl WindCohortEngine {
    pub fn new_monaro_default() -> Self {
        let cohorts = build_default_monaro_cohorts();
        let active_cohorts = cohorts.len();
        let (alb, abs, trn) = derive_canopy_radiative_bps(42.0, 0.18);
        Self {
            cohorts,
            time_s: 0.0,
            base_wind_mps: 3.4,
            wind_azimuth_rad: 1.57,
            override_wind_mps: None,
            gust_threshold_mm_s: MONARO_GUST_ALERT_MM_S,
            solar_elevation_deg: 42.0,
            cloud_cover_01: 0.18,
            last_uniform: BiomeWindUniformGpu {
                wind_dir_speed: [3.4, 0.0, 0.0, 1.8],
                time_and_params: [0.0, 0.28, 1.0, 0.0],
            },
            last_samples: Vec::new(),
            last_telemetry: WindCohortTelemetry {
                wind_speed_mps: 3.4,
                wind_dir_xz: [1.0, 0.0],
                gust_alert_active: false,
                active_cohorts,
                max_cantilever_deflection_m: 0.0,
                total_flutter_energy_j: 0.0,
                canopy_radiative_bps: [alb, abs, trn],
                radiative_audit_passed: audit_monaro_radiative_balance(alb, abs, trn),
                biome_wind_uniform_updated: false,
                gpu_wind_uploads: 0,
            },
            last_gpu_upload_time_s: -10.0,
            last_gpu_upload_speed_mps: -1.0,
            last_gpu_upload_gust: false,
            gpu_wind_uploads: 0,
        }
    }

    pub fn update_solar_context(&mut self, solar_elevation_deg: f64, cloud_cover_01: f32) {
        if solar_elevation_deg.is_finite() {
            self.solar_elevation_deg = solar_elevation_deg.clamp(-90.0, 90.0);
        }
        if cloud_cover_01.is_finite() {
            self.cloud_cover_01 = cloud_cover_01.clamp(0.0, 1.0);
        }
    }

    /// Record a genuine GPU upload of `self.last_uniform` into `QualiaPortal`.
    pub fn mark_gpu_uploaded(&mut self) {
        self.gpu_wind_uploads = self.gpu_wind_uploads.saturating_add(1);
        self.last_gpu_upload_time_s = self.time_s;
        self.last_gpu_upload_speed_mps = self.last_telemetry.wind_speed_mps;
        self.last_gpu_upload_gust = self.last_telemetry.gust_alert_active;
        self.last_telemetry.biome_wind_uniform_updated = true;
        self.last_telemetry.gpu_wind_uploads = self.gpu_wind_uploads;
    }

    /// True when the GPU wind uniform should be flushed to `QualiaPortal`.
    pub fn needs_gpu_upload(&self) -> bool {
        self.gpu_wind_uploads == 0
            || self.last_telemetry.gust_alert_active != self.last_gpu_upload_gust
            || (self.last_telemetry.wind_speed_mps - self.last_gpu_upload_speed_mps).abs() >= 0.25
            || (self.time_s - self.last_gpu_upload_time_s) >= 0.45
    }

    /// Advance wind cohorts by `dt_s` seconds, optionally receiving live atmospheric wind `[vx, vz]`.
    pub fn step(&mut self, dt_s: f32, atmospheric_wind_xz: Option<[f32; 2]>) -> WindCohortTelemetry {
        let dt = if dt_s.is_finite() { dt_s.clamp(0.0, 0.25) } else { 0.0 };
        self.time_s += dt;
        let (dir_x, dir_z, speed_mps) = if let Some(ov) = self.override_wind_mps {
            (self.wind_azimuth_rad.sin(), self.wind_azimuth_rad.cos(), ov.max(0.0))
        } else if let Some([vx, vz]) = atmospheric_wind_xz {
            let spd = vx.hypot(vz);
            if spd > 1e-4 {
                (vx / spd, vz / spd, spd)
            } else {
                (self.wind_azimuth_rad.sin(), self.wind_azimuth_rad.cos(), self.base_wind_mps)
            }
        } else {
            let gust_wave = 1.0 + 0.28 * (self.time_s * 0.45).sin() + 0.14 * (self.time_s * 1.13).cos();
            (
                self.wind_azimuth_rad.sin(),
                self.wind_azimuth_rad.cos(),
                (self.base_wind_mps * gust_wave).max(0.4),
            )
        };

        let gust_amp = (0.18 + speed_mps * 0.035).clamp(0.15, 0.75);
        let gust_omega = (1.2 + speed_mps * 0.18).clamp(1.0, 6.5);
        let q_pa = 0.5 * 1.225 * speed_mps * speed_mps;

        self.last_samples.clear();
        let mut max_deflection = 0.0f32;
        let mut total_flutter = 0.0f32;
        for &(cid, label, beam_len_m, desc) in &self.cohorts {
            let drag_n_per_m = q_pa * desc.diameter_max_m * 1.15;
            let wind_load = [dir_x * drag_n_per_m, 0.0, dir_z * drag_n_per_m];
            let tip_load = [dir_x * drag_n_per_m * 0.35, 0.0, dir_z * drag_n_per_m * 0.35];
            let (delta, slope) = euler_bernoulli_cantilever_state_m(
                &desc, 1.0, beam_len_m, wind_load, tip_load, gust_amp, gust_omega, 0.85, self.time_s,
            );
            let mag = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
            max_deflection = max_deflection.max(mag);
            let flutter = 0.5 * drag_n_per_m * mag * beam_len_m;
            total_flutter += flutter;
            self.last_samples.push(WindCohortSample {
                cohort_id: cid, guild_label: label.to_string(),
                tip_deflection_m: delta, tip_slope_xz: slope, flutter_energy_j: flutter,
            });
        }

        self.last_uniform = BiomeWindUniformGpu {
            wind_dir_speed: [dir_x * speed_mps, 0.0, dir_z * speed_mps, gust_omega],
            time_and_params: [self.time_s, gust_amp, 1.0, max_deflection],
        };
        let wind_mm_s = (speed_mps * 1000.0).round().max(0.0) as u32;
        let gust_alert_active = wind_mm_s > self.gust_threshold_mm_s;
        let (alb, abs, trn) = derive_canopy_radiative_bps(self.solar_elevation_deg, self.cloud_cover_01);
        let tel = WindCohortTelemetry {
            wind_speed_mps: speed_mps,
            wind_dir_xz: [dir_x, dir_z],
            gust_alert_active,
            active_cohorts: self.cohorts.len(),
            max_cantilever_deflection_m: max_deflection,
            total_flutter_energy_j: total_flutter,
            canopy_radiative_bps: [alb, abs, trn],
            radiative_audit_passed: audit_monaro_radiative_balance(alb, abs, trn),
            biome_wind_uniform_updated: self.gpu_wind_uploads > 0,
            gpu_wind_uploads: self.gpu_wind_uploads,
        };
        self.last_telemetry = tel.clone();
        tel
    }

    pub fn telemetry_snapshot(&self) -> WindCohortTelemetry {
        self.last_telemetry.clone()
    }
}
