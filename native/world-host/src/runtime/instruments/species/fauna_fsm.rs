//! Generic, data-driven fauna behavioral state machine (`Grazing`, `AlertTurn`,
//! `Foraging`, `Perching`, `Vocalizing`) across 5 locomotion classes.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FaunaBehaviorState {
    Grazing,
    AlertTurn,
    Foraging,
    Perching,
    Vocalizing,
}

impl FaunaBehaviorState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Grazing => "Grazing",
            Self::AlertTurn => "AlertTurn",
            Self::Foraging => "Foraging",
            Self::Perching => "Perching",
            Self::Vocalizing => "Vocalizing",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LocomotionClass {
    Saltatorial,
    Arboreal,
    Fossorial,
    SemiAquatic,
    Avian,
}

impl LocomotionClass {
    pub fn from_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "saltatorial" => Some(Self::Saltatorial),
            "arboreal" => Some(Self::Arboreal),
            "fossorial" => Some(Self::Fossorial),
            "semi_aquatic" | "semi-aquatic" | "semiaquatic" => Some(Self::SemiAquatic),
            "avian" => Some(Self::Avian),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Saltatorial => "saltatorial",
            Self::Arboreal => "arboreal",
            Self::Fossorial => "fossorial",
            Self::SemiAquatic => "semi_aquatic",
            Self::Avian => "avian",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Saltatorial => "Saltatorial (macropod hop / grazing stride)",
            Self::Arboreal => "Arboreal (canopy fork cling / leaf browse)",
            Self::Fossorial => "Fossorial (burrow apron / low-centre forage)",
            Self::SemiAquatic => "Semi-aquatic (riparian bank / electro-forage swim)",
            Self::Avian => "Avian (woodland limb perch / territorial chorus)",
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct BehaviorPhaseSpec {
    state: FaunaBehaviorState,
    duration_s: f64,
    stride_amp_m: f64,
    bob_amp_m: f64,
    yaw_sweep_rad: f64,
    pitch_amp_rad: f64,
    cadence_hz: f64,
}

const SALTATORIAL_CYCLE: &[BehaviorPhaseSpec] = &[
    BehaviorPhaseSpec {
        state: FaunaBehaviorState::Grazing,
        duration_s: 7.0,
        stride_amp_m: 0.25,
        bob_amp_m: 0.04,
        yaw_sweep_rad: 0.18,
        pitch_amp_rad: 0.22,
        cadence_hz: 0.45,
    },
    BehaviorPhaseSpec {
        state: FaunaBehaviorState::AlertTurn,
        duration_s: 3.0,
        stride_amp_m: 0.0,
        bob_amp_m: 0.06,
        yaw_sweep_rad: 0.85,
        pitch_amp_rad: -0.14,
        cadence_hz: 0.55,
    },
    BehaviorPhaseSpec {
        state: FaunaBehaviorState::Foraging,
        duration_s: 5.5,
        stride_amp_m: 1.40,
        bob_amp_m: 0.28,
        yaw_sweep_rad: 0.24,
        pitch_amp_rad: 0.10,
        cadence_hz: 1.35,
    },
    BehaviorPhaseSpec {
        state: FaunaBehaviorState::Vocalizing,
        duration_s: 2.5,
        stride_amp_m: 0.05,
        bob_amp_m: 0.03,
        yaw_sweep_rad: 0.30,
        pitch_amp_rad: -0.08,
        cadence_hz: 0.80,
    },
];

const ARBOREAL_CYCLE: &[BehaviorPhaseSpec] = &[
    BehaviorPhaseSpec {
        state: FaunaBehaviorState::Perching,
        duration_s: 8.0,
        stride_amp_m: 0.02,
        bob_amp_m: 0.02,
        yaw_sweep_rad: 0.08,
        pitch_amp_rad: 0.04,
        cadence_hz: 0.20,
    },
    BehaviorPhaseSpec {
        state: FaunaBehaviorState::Foraging,
        duration_s: 5.0,
        stride_amp_m: 0.16,
        bob_amp_m: 0.10,
        yaw_sweep_rad: 0.28,
        pitch_amp_rad: 0.12,
        cadence_hz: 0.40,
    },
    BehaviorPhaseSpec {
        state: FaunaBehaviorState::AlertTurn,
        duration_s: 3.0,
        stride_amp_m: 0.0,
        bob_amp_m: 0.02,
        yaw_sweep_rad: 0.65,
        pitch_amp_rad: -0.08,
        cadence_hz: 0.45,
    },
    BehaviorPhaseSpec {
        state: FaunaBehaviorState::Vocalizing,
        duration_s: 4.0,
        stride_amp_m: 0.0,
        bob_amp_m: 0.04,
        yaw_sweep_rad: 0.18,
        pitch_amp_rad: -0.18,
        cadence_hz: 0.90,
    },
];

const FOSSORIAL_CYCLE: &[BehaviorPhaseSpec] = &[
    BehaviorPhaseSpec {
        state: FaunaBehaviorState::Foraging,
        duration_s: 7.5,
        stride_amp_m: 0.65,
        bob_amp_m: 0.03,
        yaw_sweep_rad: 0.32,
        pitch_amp_rad: 0.14,
        cadence_hz: 0.85,
    },
    BehaviorPhaseSpec {
        state: FaunaBehaviorState::Grazing,
        duration_s: 5.5,
        stride_amp_m: 0.15,
        bob_amp_m: 0.02,
        yaw_sweep_rad: 0.16,
        pitch_amp_rad: 0.16,
        cadence_hz: 0.50,
    },
    BehaviorPhaseSpec {
        state: FaunaBehaviorState::AlertTurn,
        duration_s: 2.5,
        stride_amp_m: 0.0,
        bob_amp_m: 0.03,
        yaw_sweep_rad: 0.72,
        pitch_amp_rad: -0.06,
        cadence_hz: 0.60,
    },
    BehaviorPhaseSpec {
        state: FaunaBehaviorState::Vocalizing,
        duration_s: 2.5,
        stride_amp_m: 0.04,
        bob_amp_m: 0.02,
        yaw_sweep_rad: 0.22,
        pitch_amp_rad: 0.04,
        cadence_hz: 1.10,
    },
];

const SEMI_AQUATIC_CYCLE: &[BehaviorPhaseSpec] = &[
    BehaviorPhaseSpec {
        state: FaunaBehaviorState::Foraging,
        duration_s: 8.0,
        stride_amp_m: 1.15,
        bob_amp_m: 0.05,
        yaw_sweep_rad: 0.48,
        pitch_amp_rad: 0.08,
        cadence_hz: 1.60,
    },
    BehaviorPhaseSpec {
        state: FaunaBehaviorState::AlertTurn,
        duration_s: 2.5,
        stride_amp_m: 0.10,
        bob_amp_m: 0.03,
        yaw_sweep_rad: 0.78,
        pitch_amp_rad: -0.06,
        cadence_hz: 0.70,
    },
    BehaviorPhaseSpec {
        state: FaunaBehaviorState::Perching,
        duration_s: 5.0,
        stride_amp_m: 0.05,
        bob_amp_m: 0.01,
        yaw_sweep_rad: 0.15,
        pitch_amp_rad: 0.03,
        cadence_hz: 0.30,
    },
    BehaviorPhaseSpec {
        state: FaunaBehaviorState::Vocalizing,
        duration_s: 2.0,
        stride_amp_m: 0.0,
        bob_amp_m: 0.02,
        yaw_sweep_rad: 0.20,
        pitch_amp_rad: -0.05,
        cadence_hz: 0.90,
    },
];

const AVIAN_CYCLE: &[BehaviorPhaseSpec] = &[
    BehaviorPhaseSpec {
        state: FaunaBehaviorState::Perching,
        duration_s: 6.0,
        stride_amp_m: 0.0,
        bob_amp_m: 0.02,
        yaw_sweep_rad: 0.25,
        pitch_amp_rad: 0.06,
        cadence_hz: 0.35,
    },
    BehaviorPhaseSpec {
        state: FaunaBehaviorState::AlertTurn,
        duration_s: 3.5,
        stride_amp_m: 0.0,
        bob_amp_m: 0.03,
        yaw_sweep_rad: 1.05,
        pitch_amp_rad: -0.10,
        cadence_hz: 0.95,
    },
    BehaviorPhaseSpec {
        state: FaunaBehaviorState::Vocalizing,
        duration_s: 4.0,
        stride_amp_m: 0.0,
        bob_amp_m: 0.05,
        yaw_sweep_rad: 0.32,
        pitch_amp_rad: -0.24,
        cadence_hz: 2.40,
    },
    BehaviorPhaseSpec {
        state: FaunaBehaviorState::Foraging,
        duration_s: 4.5,
        stride_amp_m: 0.85,
        bob_amp_m: 0.22,
        yaw_sweep_rad: 0.42,
        pitch_amp_rad: 0.16,
        cadence_hz: 1.85,
    },
];

fn cycle_for_locomotion(locomotion: LocomotionClass) -> &'static [BehaviorPhaseSpec] {
    match locomotion {
        LocomotionClass::Saltatorial => SALTATORIAL_CYCLE,
        LocomotionClass::Arboreal => ARBOREAL_CYCLE,
        LocomotionClass::Fossorial => FOSSORIAL_CYCLE,
        LocomotionClass::SemiAquatic => SEMI_AQUATIC_CYCLE,
        LocomotionClass::Avian => AVIAN_CYCLE,
    }
}

#[inline]
pub(super) fn splitmix64_hash(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

#[inline]
pub(super) fn seed_unit_f64(seed: u64) -> f64 {
    ((splitmix64_hash(seed) >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaunaBehaviorSample {
    pub state: FaunaBehaviorState,
    pub state_progress: f32,
    pub translation_offset: [f64; 3],
    pub yaw_offset_rad: f64,
    pub pitch_offset_rad: f64,
    pub should_vocalize: bool,
}

/// Evaluate a deterministic fauna behavioral frame purely from locomotion class,
/// `seed`, `time_s`, `site_vigor`, and `reduced_motion` — zero per-species branching.
pub fn evaluate_fauna_behavior(
    locomotion: LocomotionClass,
    seed: u64,
    time_s: f64,
    site_vigor: f32,
    reduced_motion: bool,
) -> FaunaBehaviorSample {
    let cycle = cycle_for_locomotion(locomotion);
    let total_duration: f64 = cycle.iter().map(|p| p.duration_s).sum();
    let t_safe = if time_s.is_finite() { time_s.max(0.0) } else { 0.0 };
    let vigor = if site_vigor.is_finite() {
        (site_vigor as f64).clamp(0.4, 1.8)
    } else {
        1.0
    };
    let phase_offset_s = seed_unit_f64(seed) * total_duration;
    let mut cursor = (t_safe + phase_offset_s) % total_duration;

    let mut active = &cycle[0];
    for phase in cycle {
        if cursor < phase.duration_s {
            active = phase;
            break;
        }
        cursor -= phase.duration_s;
    }

    let progress = (cursor / active.duration_s).clamp(0.0, 1.0) as f32;
    let should_vocalize = active.state == FaunaBehaviorState::Vocalizing;

    if reduced_motion {
        return FaunaBehaviorSample {
            state: active.state,
            state_progress: progress,
            translation_offset: [0.0; 3],
            yaw_offset_rad: 0.0,
            pitch_offset_rad: 0.0,
            should_vocalize,
        };
    }

    let heading = seed_unit_f64(seed ^ 0xa5a5_5a5a_1234_5678) * std::f64::consts::TAU;
    let omega = active.cadence_hz * std::f64::consts::TAU;
    let wave = (cursor * omega).sin();
    let bob_wave = (cursor * omega).sin().abs();

    let stride =
        active.stride_amp_m * vigor * (cursor / active.duration_s * std::f64::consts::PI).sin();
    let dx = heading.cos() * stride;
    let dz = heading.sin() * stride;
    let dy = active.bob_amp_m * vigor * bob_wave;

    FaunaBehaviorSample {
        state: active.state,
        state_progress: progress,
        translation_offset: [dx, dy, dz],
        yaw_offset_rad: active.yaw_sweep_rad * wave,
        pitch_offset_rad: active.pitch_amp_rad * (cursor * omega * 0.5).sin(),
        should_vocalize,
    }
}
