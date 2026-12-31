// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Milky Way logarithmic spiral-arm volumetric density field (Perseus, Scutum-Centaurus,
//! Sagittarius, Norma, Orion Spur), Sagittarius A* (`8,178 pc`), and physical 4D aurora hooks
//! backed by `qualia_core_db::render::gpu::astro_and_diag_lenses::aurora_emission_rgb`.

use super::healpix::{galactic_to_icrf_pc, GpuStarInstance, SGR_A_STAR_DIST_PC};
use qualia_core_db::render::gpu::astro_and_diag_lenses::aurora_emission_rgb;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

pub const SGR_A_STAR_ID: &str = "did:q42:cosmos:sgr-a-star";
pub const ALPHA_CENTAURI_ID: &str = "did:q42:cosmos:alpha-centauri";
/// Sol offset north of the Galactic midplane (Bennett & Bovy 2019, parsecs).
pub const SOL_GALACTIC_Z_OFFSET_PC: f64 = 20.8;
/// Sagittarius A* mass in solar masses (Gravity Collaboration 2022).
pub const SGR_A_STAR_MASS_SOLAR: f64 = 4.297e6;
/// Sagittarius A* event horizon Schwarzschild radius in metres.
pub const SGR_A_STAR_SCHWARZSCHILD_M: f64 = 1.269e10;
/// Spiral arm pitch angle in degrees (`tan(psi) = b`).
pub const SPIRAL_ARM_PITCH_DEG: f64 = 12.5;

/// Canonical Milky Way logarithmic spiral arm descriptor (`r = r0 * exp(b * (theta - theta0))`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpiralArmSpec {
    pub name: &'static str,
    pub r0_pc: f64,
    pub theta0_rad: f64,
    pub arm_width_pc: f64,
    pub peak_weight: f64,
    pub pitch_deg: f64,
}

/// Five canonical Milky Way spiral structures (major arms + Orion Spur).
pub const MILKY_WAY_SPIRAL_ARMS: &[SpiralArmSpec] = &[
    SpiralArmSpec { name: "Perseus", r0_pc: 3_400.0, theta0_rad: 0.45, arm_width_pc: 620.0, peak_weight: 1.00, pitch_deg: 12.5 },
    SpiralArmSpec { name: "Scutum-Centaurus", r0_pc: 3_100.0, theta0_rad: 3.59, arm_width_pc: 640.0, peak_weight: 1.05, pitch_deg: 12.5 },
    SpiralArmSpec { name: "Sagittarius", r0_pc: 2_900.0, theta0_rad: 2.02, arm_width_pc: 520.0, peak_weight: 0.78, pitch_deg: 12.2 },
    SpiralArmSpec { name: "Norma", r0_pc: 2_750.0, theta0_rad: 5.16, arm_width_pc: 500.0, peak_weight: 0.72, pitch_deg: 12.2 },
    SpiralArmSpec { name: "Orion Spur", r0_pc: 8_180.0, theta0_rad: PI, arm_width_pc: 380.0, peak_weight: 0.48, pitch_deg: 10.5 },
];

/// Galactocentric coordinates of Sol (`[-8178, 0, +20.8] pc`; `+X` points toward Galactic Center).
#[inline]
pub fn sol_galactocentric_pc() -> [f64; 3] {
    [-SGR_A_STAR_DIST_PC, 0.0, SOL_GALACTIC_Z_OFFSET_PC]
}

/// Sagittarius A* position in heliocentric IAU Galactic parsecs (`+X` toward `l = 0`).
#[inline]
pub fn sgr_a_star_galactic_pc() -> [f64; 3] {
    [SGR_A_STAR_DIST_PC, 0.0, -SOL_GALACTIC_Z_OFFSET_PC]
}

/// Sagittarius A* position in J2000 ICRF Cartesian parsecs relative to Sol.
#[inline]
pub fn sgr_a_star_icrf_pc() -> [f64; 3] {
    galactic_to_icrf_pc(sgr_a_star_galactic_pc())
}

/// Convert heliocentric IAU Galactic parsecs into Galactocentric parsecs (Sgr A* at origin).
#[inline]
pub fn heliocentric_gal_to_galactocentric_pc(helio_gal_pc: [f64; 3]) -> [f64; 3] {
    let sol = sol_galactocentric_pc();
    [helio_gal_pc[0] + sol[0], helio_gal_pc[1] + sol[1], helio_gal_pc[2] + sol[2]]
}

/// Convert Galactocentric parsecs back into heliocentric IAU Galactic parsecs.
#[inline]
pub fn galactocentric_to_heliocentric_gal_pc(gc_pc: [f64; 3]) -> [f64; 3] {
    let sol = sol_galactocentric_pc();
    [gc_pc[0] - sol[0], gc_pc[1] - sol[1], gc_pc[2] - sol[2]]
}

/// Volumetric density sample of the Milky Way disk, triaxial bulge, spiral arms, and dust lane.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GalacticDensitySample {
    pub total_density: f64,
    pub disk_density: f64,
    pub bulge_density: f64,
    pub arm_boost: f64,
    pub dust_extinction: f64,
    pub nearest_arm: &'static str,
    pub dist_to_nearest_arm_pc: f64,
}

/// Evaluate Milky Way volumetric stellar & dust density at a Galactocentric position (parsecs).
pub fn evaluate_milky_way_density(gc_pc: [f64; 3]) -> GalacticDensitySample {
    let x = gc_pc[0];
    let y = gc_pc[1];
    let z = gc_pc[2];
    let r = x.hypot(y);
    let theta = y.atan2(x);

    // Thin + thick exponential disks
    let thin = (-r / 2_600.0).exp() * (-z.abs() / 300.0).exp();
    let thick = 0.14 * (-r / 3_600.0).exp() * (-z.abs() / 900.0).exp();
    let disk_density = thin + thick;

    // Central triaxial Galactic bulge/bar (tilted ~27 deg from Sun-GC line)
    let bar_ang = 27.0_f64.to_radians();
    let bx = x * bar_ang.cos() + y * bar_ang.sin();
    let by = -x * bar_ang.sin() + y * bar_ang.cos();
    let r_bar = ((bx / 1_900.0).powi(2) + (by / 900.0).powi(2) + (z / 650.0).powi(2)).sqrt();
    let bulge_density = 4.5 * (-r_bar.powf(1.2)).exp();

    // Logarithmic spiral-arm distance evaluation (check +/- 2 turns for closest wrap)
    let mut best_arm = MILKY_WAY_SPIRAL_ARMS[0].name;
    let mut best_dist = f64::INFINITY;
    let mut arm_boost = 0.0_f64;
    for arm in MILKY_WAY_SPIRAL_ARMS {
        let b = arm.pitch_deg.to_radians().tan();
        let mut min_dr = f64::INFINITY;
        for turn in -2_i32..=2 {
            let dtheta = (theta - arm.theta0_rad) + f64::from(turn) * std::f64::consts::TAU;
            let r_arm = arm.r0_pc * (b * dtheta).exp();
            if (1_200.0..=18_500.0).contains(&r_arm) {
                min_dr = min_dr.min((r - r_arm).abs());
            }
        }
        if min_dr < best_dist {
            best_dist = min_dr;
            best_arm = arm.name;
        }
        let g = (-0.5 * (min_dr / arm.arm_width_pc).powi(2)).exp();
        arm_boost += arm.peak_weight * g;
    }

    let z_dust = (-z.abs() / 110.0).exp();
    let dust_extinction = (arm_boost * 0.45 * z_dust).clamp(0.0, 0.92);
    let total_density = (disk_density * (1.0 + 1.85 * arm_boost) + bulge_density).max(0.0);

    GalacticDensitySample {
        total_density,
        disk_density,
        bulge_density,
        arm_boost,
        dust_extinction,
        nearest_arm: best_arm,
        dist_to_nearest_arm_pc: if best_dist.is_finite() { best_dist } else { r },
    }
}

/// Sagittarius A* descriptor for HUD, lensing, and targetable descent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SagittariusAStarDescriptor {
    pub id: &'static str,
    pub name: &'static str,
    pub dist_pc: f64,
    pub mass_solar: f64,
    pub schwarzschild_radius_m: f64,
    pub shadow_diameter_uas: f64,
    pub pos_icrf_pc: [f64; 3],
    pub pos_galactic_pc: [f64; 3],
}

pub fn sagittarius_a_star_descriptor() -> SagittariusAStarDescriptor {
    SagittariusAStarDescriptor {
        id: SGR_A_STAR_ID,
        name: "Sagittarius A*",
        dist_pc: SGR_A_STAR_DIST_PC,
        mass_solar: SGR_A_STAR_MASS_SOLAR,
        schwarzschild_radius_m: SGR_A_STAR_SCHWARZSCHILD_M,
        shadow_diameter_uas: 51.8,
        pos_icrf_pc: sgr_a_star_icrf_pc(),
        pos_galactic_pc: sgr_a_star_galactic_pc(),
    }
}

/// Deterministically sample volumetric Milky Way spiral-arm + bulge points in `observer_icrf_pc`-relative `f32`.
pub fn build_milky_way_volume_cloud(
    observer_icrf_pc: [f64; 3],
    count: usize,
    seed: u64,
) -> Vec<GpuStarInstance> {
    let mut state = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut next_u = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((state >> 11) as f64) / ((1_u64 << 53) as f64)
    };

    let mut out = Vec::with_capacity(count + 1);
    // Dedicated Sagittarius A* luminous accretion halo marker
    let sgr_icrf = sgr_a_star_icrf_pc();
    out.push(GpuStarInstance {
        pos_rel_pc: [
            (sgr_icrf[0] - observer_icrf_pc[0]) as f32,
            (sgr_icrf[1] - observer_icrf_pc[1]) as f32,
            (sgr_icrf[2] - observer_icrf_pc[2]) as f32,
        ],
        angular_scale: 0.22,
        color_rgba: [1.0, 0.72, 0.36, 1.0],
        apparent_mag: -2.0,
        hip_id: 0,
        flags: 8 | 4,
        _pad: 0,
    });

    let arm_count = MILKY_WAY_SPIRAL_ARMS.len();
    for i in 0..count {
        let gc_pc = if i % 5 == 0 {
            // Central triaxial bulge
            let u = next_u() * std::f64::consts::TAU;
            let rad = (-((1.0 - next_u()).max(1.0e-6)).ln()) * 1_100.0;
            let z = (next_u() - 0.5) * 900.0 * (-rad / 2_000.0).exp();
            [rad * u.cos(), rad * u.sin() * 0.65, z]
        } else {
            // Logarithmic spiral arm point
            let arm = MILKY_WAY_SPIRAL_ARMS[(i / 5) % arm_count];
            let b = arm.pitch_deg.to_radians().tan();
            let dtheta = if arm.name == "Orion Spur" {
                (next_u() - 0.5) * 0.7
            } else {
                next_u() * 1.45 * PI - 0.25 * PI
            };
            let r_arm = (arm.r0_pc * (b * dtheta).exp()).clamp(1_200.0, 16_500.0);
            let jitter_r = ((next_u() + next_u() + next_u()) - 1.5) * arm.arm_width_pc * 1.1;
            let theta = arm.theta0_rad + dtheta;
            let r = (r_arm + jitter_r).max(600.0);
            let z = (next_u() - 0.5) * (420.0 + 0.02 * r);
            [r * theta.cos(), r * theta.sin(), z]
        };
        let helio_gal = galactocentric_to_heliocentric_gal_pc(gc_pc);
        let icrf = galactic_to_icrf_pc(helio_gal);
        let dens = evaluate_milky_way_density(gc_pc);
        let is_bulge = i % 5 == 0;
        let color = if is_bulge {
            [1.0, 0.80, 0.55, 0.45]
        } else {
            let tint = (0.55 + 0.45 * dens.arm_boost.clamp(0.0, 1.0)) as f32;
            [0.62 * tint, 0.76 * tint, 1.0, (0.18 + 0.35 * (1.0 - dens.dust_extinction)) as f32]
        };
        out.push(GpuStarInstance {
            pos_rel_pc: [
                (icrf[0] - observer_icrf_pc[0]) as f32,
                (icrf[1] - observer_icrf_pc[1]) as f32,
                (icrf[2] - observer_icrf_pc[2]) as f32,
            ],
            angular_scale: if is_bulge { 0.06 } else { 0.035 },
            color_rgba: color,
            apparent_mag: (4.5 - dens.arm_boost * 1.8) as f32,
            hip_id: 0,
            flags: 4,
            _pad: 0,
        });
    }
    out
}

/// Physical 4D auroral emission sample linked to `astro_and_diag_lenses::aurora_emission_rgb`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AuroraBandSample {
    pub altitude_km: f32,
    pub kp_index: f32,
    pub linear_rgb: [f32; 3],
    pub dominant_band_nm: &'static str,
}

/// Sample physical 4D aurora emission RGB (`557.7 nm` `[OI]`, `630.0 nm` `[OI]`, `427.8 nm` `N2+`).
pub fn sample_physical_aurora_emission(altitude_km: f32, kp_index: f32) -> AuroraBandSample {
    let rgb = aurora_emission_rgb(altitude_km, kp_index);
    let dominant_band_nm = if altitude_km >= 180.0 {
        "630.0nm [OI] red"
    } else if altitude_km >= 102.0 {
        "557.7nm [OI] green"
    } else {
        "427.8nm N2+ violet"
    };
    AuroraBandSample {
        altitude_km,
        kp_index,
        linear_rgb: rgb,
        dominant_band_nm,
    }
}

/// Build an altitude emission ramp (`85..340 km`) for GPU volumetric aurora curtains.
pub fn build_aurora_altitude_profile(kp_index: f32, samples: usize) -> Vec<AuroraBandSample> {
    let n = samples.max(2);
    (0..n)
        .map(|i| {
            let t = (i as f32) / ((n - 1) as f32);
            let alt_km = 85.0 + t * (340.0 - 85.0);
            sample_physical_aurora_emission(alt_km, kp_index)
        })
        .collect()
}
