//! 64-byte deterministic phenotype descriptor and placement derivation.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::types::Placement;

/// 64-byte deterministic phenotype descriptor for GPU-instanced ecological individuals.
/// Allows one shared species `.10d` asset to instantiate hundreds of unique individuals
/// across a 600 m catchment with deterministic yaw, trunk lean, ontogenetic height,
/// and vigor-modulated scale variation.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InstanceState64 {
    pub seed: u64,
    pub ontogenetic_age_norm: f32,
    pub height_scale: f32,
    pub site_vigor: f32,
    pub environmental_stress: [f32; 4],
    pub _reserved: [u32; 7],
}

const _: () = assert!(std::mem::size_of::<InstanceState64>() == 64);

impl InstanceState64 {
    pub const fn new(
        seed: u64,
        ontogenetic_age_norm: f32,
        height_scale: f32,
        site_vigor: f32,
        environmental_stress: [f32; 4],
    ) -> Self {
        Self {
            seed,
            ontogenetic_age_norm,
            height_scale,
            site_vigor,
            environmental_stress,
            _reserved: [0u32; 7],
        }
    }
}

/// Deterministic `splitmix64` step for reproducible phenotype derivation.
#[inline]
fn splitmix64_next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Map a `splitmix64` output uniformly to `[0.0, 1.0)`.
#[inline]
fn next_unit_f64(state: &mut u64) -> f64 {
    let bits = splitmix64_next(state) >> 11;
    (bits as f64) * (1.0 / ((1u64 << 53) as f64))
}

/// Map a `splitmix64` output uniformly to `[-1.0, 1.0)`.
#[inline]
fn next_signed_f64(state: &mut u64) -> f64 {
    next_unit_f64(state) * 2.0 - 1.0
}

#[inline]
fn sanitize_f64(v: f32, default: f64, min: f64, max: f64) -> f64 {
    if v.is_finite() {
        (v as f64).clamp(min, max)
    } else {
        default
    }
}

/// Compose an intrinsic Y-X-Z Euler rotation (yaw around Y, slight trunk lean in X/Z)
/// into a normalized `[x, y, z, w]` quaternion.
fn quat_from_yaw_and_lean(yaw: f64, pitch_x: f64, roll_z: f64) -> [f64; 4] {
    let (sy, cy) = (yaw * 0.5).sin_cos();
    let (sx, cx) = (pitch_x * 0.5).sin_cos();
    let (sz, cz) = (roll_z * 0.5).sin_cos();

    // q = q_y * q_x * q_z
    let x = cy * sx * cz + sy * cx * sz;
    let y = sy * cx * cz - cy * sx * sz;
    let z = cy * cx * sz - sy * sx * cz;
    let w = cy * cx * cz + sy * sx * sz;

    let norm = (x * x + y * y + z * z + w * w).sqrt();
    if norm > 1e-12 && norm.is_finite() {
        [x / norm, y / norm, z / norm, w / norm]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

/// Deterministically derive a world-space [`Placement`] from `base_pos` and an
/// [`InstanceState64`] phenotype descriptor.
pub fn derive_placement_from_state64(base_pos: [f32; 3], state: &InstanceState64) -> Placement {
    let mut rng = state.seed;

    let age = sanitize_f64(state.ontogenetic_age_norm, 0.5, 0.0, 1.0);
    let height_scale = sanitize_f64(state.height_scale, 1.0, 0.25, 3.0);
    let site_vigor = sanitize_f64(state.site_vigor, 1.0, 0.25, 2.0);
    let stress_mean = state
        .environmental_stress
        .iter()
        .map(|&s| sanitize_f64(s, 0.0, 0.0, 1.0))
        .sum::<f64>()
        / 4.0;
    let wind_stress = sanitize_f64(state.environmental_stress[0], 0.0, 0.0, 1.0);

    // 1. Natural yaw in [0, 2*PI).
    let yaw = next_unit_f64(&mut rng) * std::f64::consts::TAU;

    // 2. Slight natural trunk lean (up to ~3.5 deg baseline, up to ~6.5 deg under wind stress).
    let max_lean_rad = 0.06 + 0.055 * wind_stress;
    let lean_x = next_signed_f64(&mut rng) * max_lean_rad;
    let lean_z = next_signed_f64(&mut rng) * max_lean_rad;
    let rotation = quat_from_yaw_and_lean(yaw, lean_x, lean_z);

    // 3. Ontogenetic height & crown/stem scale with natural deterministic variation.
    //    Saplings (age=0) start at ~0.35x; mature individuals (age=1) reach 1.0x.
    let ontogenetic_factor = 0.35 + 0.65 * age.powf(0.75);
    let stress_damping = 1.0 - 0.18 * stress_mean;
    let vigor_factor = 0.75 + 0.25 * site_vigor;

    let radial_jitter_x = 1.0 + 0.12 * next_signed_f64(&mut rng);
    let radial_jitter_z = 1.0 + 0.12 * next_signed_f64(&mut rng);
    let height_jitter = 1.0 + 0.10 * next_signed_f64(&mut rng);

    let sy = (ontogenetic_factor * height_scale * vigor_factor * stress_damping * height_jitter)
        .clamp(0.15, 4.0);
    let radial_base = (ontogenetic_factor
        * (0.8 + 0.2 * height_scale)
        * vigor_factor
        * stress_damping)
        .clamp(0.15, 4.0);
    let sx = (radial_base * radial_jitter_x).clamp(0.15, 4.0);
    let sz = (radial_base * radial_jitter_z).clamp(0.15, 4.0);

    let translation = [
        if base_pos[0].is_finite() { base_pos[0] as f64 } else { 0.0 },
        if base_pos[1].is_finite() { base_pos[1] as f64 } else { 0.0 },
        if base_pos[2].is_finite() { base_pos[2] as f64 } else { 0.0 },
    ];

    Placement {
        id: format!("inst-{:016x}", state.seed),
        translation,
        rotation,
        scale: [sx, sy, sz],
    }
}
