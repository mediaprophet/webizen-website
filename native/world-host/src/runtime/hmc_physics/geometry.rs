//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::types::{
    COTTER_RIVER_WATERLINE_Y_M, DEFAULT_EXPLORER_MASS_KG, DEFAULT_PONTOON_PLAYER_SINK_M,
};
use super::water_field::ZoneWaterField;
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Geometry & Quaternion Helpers
// ---------------------------------------------------------------------------

#[inline]
pub(super) fn yaw_axes_xz(yaw_rad: f64) -> ([f64; 2], [f64; 2]) {
    let (sy, cy) = yaw_rad.sin_cos();
    // Matches `play.rs::quat_rotate([0, sin(yaw/2), 0, cos(yaw/2)], v)`.
    ([cy, -sy], [sy, cy])
}

pub(super) fn quat_yaw_pitch_roll(yaw: f64, pitch: f64, roll: f64) -> [f64; 4] {
    let qy = [0.0, (yaw * 0.5).sin(), 0.0, (yaw * 0.5).cos()];
    let qp = [(pitch * 0.5).sin(), 0.0, 0.0, (pitch * 0.5).cos()];
    let qr = [0.0, 0.0, (roll * 0.5).sin(), (roll * 0.5).cos()];
    let q = quat_mul(quat_mul(qy, qp), qr);
    normalize_quat(q)
}

fn quat_mul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

fn normalize_quat(q: [f64; 4]) -> [f64; 4] {
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if n > 1e-12 && n.is_finite() {
        [q[0] / n, q[1] / n, q[2] / n, q[3] / n]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

pub(super) fn local_xz_in_obb(
    point_xz: [f64; 2],
    center_xz: [f64; 2],
    yaw_rad: f64,
) -> ([f64; 2], [f64; 2], [f64; 2]) {
    let (axis_x, axis_z) = yaw_axes_xz(yaw_rad);
    let dx = point_xz[0] - center_xz[0];
    let dz = point_xz[1] - center_xz[1];
    let lx = dx * axis_x[0] + dz * axis_x[1];
    let lz = dx * axis_z[0] + dz * axis_z[1];
    ([lx, lz], axis_x, axis_z)
}

pub(super) fn deterministic_phase_from_id(id: &str) -> f64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in id.as_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    ((h % 6283) as f64) * 0.001
}

// ---------------------------------------------------------------------------
// Pontoon Afloat Buoyancy Placement
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PontoonFloatPose {
    pub translation: [f64; 3],
    pub rotation: [f64; 4],
    pub waterline_y: f64,
    pub deck_top_y: f64,
    pub load_sink_m: f64,
    pub player_on_deck: bool,
}

/// Compute live floating placement (`y = sample.waterline_y + 0.22 + wave_heave_m + load_sink_m`)
/// and check whether the player stands cleanly on the pontoon's walkable deck (`deck_top_y`).
pub fn compute_afloat_placement(
    center_xz: [f64; 2],
    yaw_rad: f64,
    length_m: f64,
    width_m: f64,
    waterline_offset_m: f64,
    deck_surface_offset_m: f64,
    yield_offset_xz: [f64; 2],
    contact_bob_y_m: f64,
    water_field: &ZoneWaterField,
    terrain_y: f64,
    player_pos_opt: Option<[f64; 3]>,
    actor_mass_kg: f64,
    time_s: f64,
) -> PontoonFloatPose {
    let wx = center_xz[0] + yield_offset_xz[0];
    let wz = center_xz[1] + yield_offset_xz[1];
    let sample = water_field.sample_water(wx, wz, terrain_y, time_s);
    let wl = if sample.has_water {
        sample.waterline_y
    } else {
        COTTER_RIVER_WATERLINE_Y_M
    };

    let half_len = (length_m * 0.5).max(0.25);
    let half_wid = (width_m * 0.5).max(0.25);

    let base_y = wl + waterline_offset_m + sample.wave_heave_m + contact_bob_y_m;
    let approx_deck_y = base_y + deck_surface_offset_m;

    let player_on_deck = player_pos_opt.is_some_and(|p| {
        let (local, _, _) = local_xz_in_obb([p[0], p[2]], [wx, wz], yaw_rad);
        let inside_xz = local[0].abs() <= half_len + 0.15 && local[1].abs() <= half_wid + 0.15;
        inside_xz && p[1] >= approx_deck_y - 0.55 && p[1] <= approx_deck_y + 1.65
    });

    let load_sink_m = if player_on_deck {
        -DEFAULT_PONTOON_PLAYER_SINK_M * (actor_mass_kg / DEFAULT_EXPLORER_MASS_KG).clamp(0.5, 2.5)
    } else {
        0.0
    };

    let live_y = base_y + load_sink_m;
    let deck_top_y = live_y + deck_surface_offset_m;
    let rotation = quat_yaw_pitch_roll(yaw_rad, sample.wave_pitch_rad, sample.wave_roll_rad);

    PontoonFloatPose {
        translation: [wx, live_y, wz],
        rotation,
        waterline_y: wl,
        deck_top_y,
        load_sink_m,
        player_on_deck,
    }
}
