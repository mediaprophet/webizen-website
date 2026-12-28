// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Guild-aware flora, fungi, lichen, bryophyte, and kelp kinematics (11 biosphere guilds)
//! coupled with GPU structural cohort Euler-Bernoulli cantilever deflection (`REQ-RIG-03`).

use super::fauna_fsm::seed_unit_f64;
use super::guilds::BiosphereGuild;
use qualia_core_db::render::gpu::{
    euler_bernoulli_cantilever_state_m, CohortDescriptor, COHORT_FLAG_ACOUSTIC_EMITTER,
    COHORT_FLAG_WIND_COUPLED,
};

/// Kinematic parameters governing wind/current response across all 11 biosphere guilds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GuildKinematicsSpec {
    pub guild: BiosphereGuild,
    pub amplitude_scale: f64,
    pub stiffness: f64,
    pub damping: f64,
    pub uses_turgid_stipe: bool,
    pub uses_micro_tremor: bool,
    pub uses_buoyant_surge: bool,
    pub uses_petiole_flutter: bool,
    pub mode_label: &'static str,
}

/// Evaluated kinematic displacement & secondary motion channels for a biosphere guild.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GuildKinematicsSample {
    pub guild: BiosphereGuild,
    pub displacement_m: [f64; 3],
    pub stipe_tilt_rad: f64,
    pub petiole_flutter: f64,
    pub buoyant_surge_phase: f64,
    pub mode_label: &'static str,
}

/// Return the canonical [`GuildKinematicsSpec`] for each of the 11 biosphere guilds.
pub const fn guild_kinematics_spec(guild: BiosphereGuild) -> GuildKinematicsSpec {
    match guild {
        BiosphereGuild::AustralianSclerophyll => GuildKinematicsSpec {
            guild, amplitude_scale: 1.0, stiffness: 0.78, damping: 0.42,
            uses_turgid_stipe: false, uses_micro_tremor: false, uses_buoyant_surge: false,
            uses_petiole_flutter: true, mode_label: "pendulous_falcate_petiole_flutter",
        },
        BiosphereGuild::BroadleafDeciduous => GuildKinematicsSpec {
            guild, amplitude_scale: 1.0, stiffness: 0.72, damping: 0.48,
            uses_turgid_stipe: false, uses_micro_tremor: false, uses_buoyant_surge: false,
            uses_petiole_flutter: true, mode_label: "laminar_canopy_sway",
        },
        BiosphereGuild::ConiferNeedle => GuildKinematicsSpec {
            guild, amplitude_scale: 0.85, stiffness: 0.84, damping: 0.50,
            uses_turgid_stipe: false, uses_micro_tremor: false, uses_buoyant_surge: false,
            uses_petiole_flutter: false, mode_label: "resilient_spire_sway",
        },
        BiosphereGuild::PalmMonocot => GuildKinematicsSpec {
            guild, amplitude_scale: 1.12, stiffness: 0.65, damping: 0.40,
            uses_turgid_stipe: false, uses_micro_tremor: false, uses_buoyant_surge: false,
            uses_petiole_flutter: true, mode_label: "monocot_frond_whip",
        },
        BiosphereGuild::FernFrond => GuildKinematicsSpec {
            guild, amplitude_scale: 1.15, stiffness: 0.58, damping: 0.44,
            uses_turgid_stipe: false, uses_micro_tremor: false, uses_buoyant_surge: false,
            uses_petiole_flutter: true, mode_label: "arching_rachis_elastic_sweep",
        },
        BiosphereGuild::GraminoidGrassSedge => GuildKinematicsSpec {
            guild, amplitude_scale: 1.25, stiffness: 0.48, damping: 0.36,
            uses_turgid_stipe: false, uses_micro_tremor: false, uses_buoyant_surge: false,
            uses_petiole_flutter: false, mode_label: "graminoid_tussock_wave",
        },
        BiosphereGuild::FungiSporocarpMycelium => GuildKinematicsSpec {
            guild, amplitude_scale: 0.12, stiffness: 0.96, damping: 0.86,
            uses_turgid_stipe: true, uses_micro_tremor: false, uses_buoyant_surge: false,
            uses_petiole_flutter: false, mode_label: "firm_turgid_stipe",
        },
        BiosphereGuild::LichenSymbiosis => GuildKinematicsSpec {
            guild, amplitude_scale: 0.04, stiffness: 0.99, damping: 0.94,
            uses_turgid_stipe: false, uses_micro_tremor: true, uses_buoyant_surge: false,
            uses_petiole_flutter: false, mode_label: "rigid_micro_tremor",
        },
        BiosphereGuild::BryophyteMossLiverwort => GuildKinematicsSpec {
            guild, amplitude_scale: 0.18, stiffness: 0.90, damping: 0.78,
            uses_turgid_stipe: false, uses_micro_tremor: true, uses_buoyant_surge: false,
            uses_petiole_flutter: false, mode_label: "boundary_layer_micro_sway",
        },
        BiosphereGuild::AquaticMacrophyteKelp => GuildKinematicsSpec {
            guild, amplitude_scale: 1.35, stiffness: 0.34, damping: 0.68,
            uses_turgid_stipe: false, uses_micro_tremor: false, uses_buoyant_surge: true,
            uses_petiole_flutter: false, mode_label: "underwater_buoyant_surge",
        },
        BiosphereGuild::SucculentCam => GuildKinematicsSpec {
            guild, amplitude_scale: 0.22, stiffness: 0.92, damping: 0.80,
            uses_turgid_stipe: false, uses_micro_tremor: false, uses_buoyant_surge: false,
            uses_petiole_flutter: false, mode_label: "turgid_hydrenchyma_flex",
        },
    }
}

/// Build the GPU structural [`CohortDescriptor`] matching a [`BiosphereGuild`]'s flexural rigidity.
pub fn guild_cohort_descriptor(guild: BiosphereGuild, instance_offset: u32, count: u32) -> CohortDescriptor {
    let flags = COHORT_FLAG_WIND_COUPLED | COHORT_FLAG_ACOUSTIC_EMITTER;
    let (radius_m, youngs_pa, damp, matter_id) = match guild {
        BiosphereGuild::AustralianSclerophyll => (0.18, 9.8e9, 0.18, 13),
        BiosphereGuild::BroadleafDeciduous => (0.15, 7.6e9, 0.22, 14),
        BiosphereGuild::ConiferNeedle => (0.16, 10.2e9, 0.20, 15),
        BiosphereGuild::PalmMonocot => (0.11, 4.5e9, 0.25, 16),
        BiosphereGuild::FernFrond => (0.015, 3.2e8, 0.28, 11),
        BiosphereGuild::GraminoidGrassSedge => (0.008, 1.8e8, 0.24, 10),
        BiosphereGuild::FungiSporocarpMycelium => (0.022, 4.8e7, 0.78, 17),
        BiosphereGuild::LichenSymbiosis => (0.030, 1.4e8, 0.90, 18),
        BiosphereGuild::BryophyteMossLiverwort => (0.012, 3.5e7, 0.72, 19),
        BiosphereGuild::AquaticMacrophyteKelp => (0.014, 1.1e8, 0.55, 20),
        BiosphereGuild::SucculentCam => (0.065, 2.6e8, 0.68, 21),
    };
    CohortDescriptor::from_circular_cantilever(instance_offset, count, radius_m, matter_id, youngs_pa, damp, flags)
}

/// Evaluate exact Euler-Bernoulli GPU cohort cantilever tip deflection (`cohort_deform.wgsl` parity).
pub fn evaluate_guild_cohort_deflection(
    guild: BiosphereGuild,
    beam_len_m: f32,
    wind_xz_mps: [f32; 2],
    time_s: f32,
    reduced_motion: bool,
) -> ([f32; 3], [f32; 2]) {
    if reduced_motion {
        return ([0.0; 3], [0.0; 2]);
    }
    let desc = guild_cohort_descriptor(guild, 0, 1);
    let spd = wind_xz_mps[0].hypot(wind_xz_mps[1]);
    if !spd.is_finite() || spd <= 1e-4 {
        return ([0.0; 3], [0.0; 2]);
    }
    let (dx, dz) = (wind_xz_mps[0] / spd, wind_xz_mps[1] / spd);
    let q_pa = 0.5 * 1.225 * spd * spd;
    let drag = q_pa * desc.diameter_max_m * 1.15;
    euler_bernoulli_cantilever_state_m(
        &desc,
        1.0,
        beam_len_m.max(0.05),
        [dx * drag, 0.0, dz * drag],
        [dx * drag * 0.35, 0.0, dz * drag * 0.35],
        (0.18 + spd * 0.03).clamp(0.15, 0.70),
        (1.2 + spd * 0.18).clamp(1.0, 6.0),
        0.85,
        time_s.max(0.0),
    )
}

/// Generic flora wind-sway kinematics driven by seed, world XZ position, natural
/// sway frequency (`natural_freq_hz`), crown height (`crown_height_m`), and wind stress.
pub fn evaluate_flora_wind_sway(
    time_s: f64,
    seed: u64,
    world_xz: [f32; 2],
    natural_freq_hz: f32,
    crown_height_m: f32,
    wind_stress: f32,
    reduced_motion: bool,
) -> [f64; 3] {
    if reduced_motion {
        return [0.0; 3];
    }
    let t = if time_s.is_finite() { time_s.max(0.0) } else { 0.0 };
    let freq = if natural_freq_hz.is_finite() && natural_freq_hz > 0.05 {
        (natural_freq_hz as f64).clamp(0.15, 2.5)
    } else {
        0.65
    };
    let h_factor = if crown_height_m.is_finite() {
        (crown_height_m as f64 / 18.0).clamp(0.15, 2.0)
    } else {
        0.5
    };
    let stress = if wind_stress.is_finite() {
        (wind_stress as f64).clamp(0.0, 1.0)
    } else {
        0.15
    };
    let wx = if world_xz[0].is_finite() { world_xz[0] as f64 } else { 0.0 };
    let wz = if world_xz[1].is_finite() { world_xz[1] as f64 } else { 0.0 };

    let phase = seed_unit_f64(seed) * std::f64::consts::TAU + wx * 0.045 + wz * 0.032;
    let gust = 0.65 + 0.35 * (t * 0.22 + wx * 0.015 - wz * 0.012).sin();
    let amp = (0.04 + 0.14 * stress) * h_factor * gust;
    let primary = (t * freq * std::f64::consts::TAU + phase).sin();
    let secondary = (t * freq * 1.618 * std::f64::consts::TAU + phase * 0.7).cos();

    [
        amp * (0.75 * primary + 0.25 * secondary),
        0.0,
        amp * (0.55 * secondary - 0.30 * primary),
    ]
}

/// Evaluate guild-accurate 3D displacement for any of the 11 multi-kingdom biosphere guilds.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_guild_kinematics(
    guild: BiosphereGuild,
    time_s: f64,
    seed: u64,
    world_xz: [f32; 2],
    natural_freq_hz: f32,
    crown_height_m: f32,
    wind_stress: f32,
    reduced_motion: bool,
) -> [f64; 3] {
    evaluate_guild_kinematics_with_phase(
        guild, time_s, seed, world_xz, natural_freq_hz, crown_height_m, wind_stress, reduced_motion,
    )
    .displacement_m
}

/// Full multi-channel kinematic evaluation returning displacement, stipe tilt, petiole flutter,
/// and underwater buoyant surge phase for any [`BiosphereGuild`].
#[allow(clippy::too_many_arguments)]
pub fn evaluate_guild_kinematics_with_phase(
    guild: BiosphereGuild,
    time_s: f64,
    seed: u64,
    world_xz: [f32; 2],
    natural_freq_hz: f32,
    crown_height_m: f32,
    wind_stress: f32,
    reduced_motion: bool,
) -> GuildKinematicsSample {
    let spec = guild_kinematics_spec(guild);
    if reduced_motion {
        return GuildKinematicsSample {
            guild, displacement_m: [0.0; 3], stipe_tilt_rad: 0.0, petiole_flutter: 0.0,
            buoyant_surge_phase: 0.0, mode_label: spec.mode_label,
        };
    }

    let t = if time_s.is_finite() { time_s.max(0.0) } else { 0.0 };
    let wx = if world_xz[0].is_finite() { world_xz[0] as f64 } else { 0.0 };
    let wz = if world_xz[1].is_finite() { world_xz[1] as f64 } else { 0.0 };
    let phase = seed_unit_f64(seed) * std::f64::consts::TAU + wx * 0.045 + wz * 0.032;

    if spec.uses_buoyant_surge {
        let freq = if natural_freq_hz.is_finite() && natural_freq_hz > 0.05 {
            (natural_freq_hz as f64).clamp(0.10, 0.85)
        } else {
            0.28
        };
        let surge_phase = (t * freq * std::f64::consts::TAU + phase) % std::f64::consts::TAU;
        let h_factor = if crown_height_m.is_finite() {
            (crown_height_m as f64 / 12.0).clamp(0.25, 2.0)
        } else {
            0.8
        };
        let current = if wind_stress.is_finite() {
            (wind_stress as f64).clamp(0.05, 1.0)
        } else {
            0.35
        };
        let amp = (0.08 + 0.22 * current) * h_factor * spec.amplitude_scale;
        return GuildKinematicsSample {
            guild,
            displacement_m: [
                amp * surge_phase.sin(),
                amp * 0.22 * (surge_phase * 2.0).cos(),
                amp * 0.65 * (surge_phase + 0.85).cos(),
            ],
            stipe_tilt_rad: 0.0,
            petiole_flutter: 0.0,
            buoyant_surge_phase: surge_phase,
            mode_label: spec.mode_label,
        };
    }

    let base = evaluate_flora_wind_sway(
        t, seed, world_xz, natural_freq_hz, crown_height_m, wind_stress, false,
    );
    let displacement_m = [
        base[0] * spec.amplitude_scale,
        base[1] * spec.amplitude_scale,
        base[2] * spec.amplitude_scale,
    ];
    let stipe_tilt_rad = if spec.uses_turgid_stipe {
        (displacement_m[0].hypot(displacement_m[2]) * 0.15).clamp(0.0, 0.06)
    } else {
        0.0
    };
    let petiole_flutter = if spec.uses_petiole_flutter {
        let flutter_freq = (natural_freq_hz.max(0.5) as f64) * 4.2;
        (t * flutter_freq * std::f64::consts::TAU + phase * 1.7).sin()
            * (wind_stress.clamp(0.0, 1.0) as f64)
            * 0.5
    } else {
        0.0
    };

    GuildKinematicsSample {
        guild, displacement_m, stipe_tilt_rad, petiole_flutter,
        buoyant_surge_phase: 0.0, mode_label: spec.mode_label,
    }
}
