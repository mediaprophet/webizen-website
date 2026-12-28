// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

use super::types::{
    FLY_BASE_MPS, FLY_SPRINT_MULT, PORTRAIT_OBSERVE_TARGET_X_OFFSET_M,
    PORTRAIT_OBSERVE_YAW_OFFSET_RAD,
};

/// Altitude-scaled flight speed accelerating smoothly with altitude AGL:
/// `8 m/s` near ground, `~60 m/s` at valley altitude (`~85 m`), `~450 m/s` at `500 m`,
/// and smoothly into orbital/heliocentric speeds, with a `3x` Shift boost.
pub fn fly_speed_mps(altitude_m: f64, sprint: bool) -> f64 {
    let alt = if altitude_m.is_finite() {
        altitude_m.max(0.0)
    } else {
        0.0
    };
    let base = FLY_BASE_MPS + 0.50 * alt + 0.35 * alt * (1.0 + alt / 250.0).ln();
    if sprint {
        base * FLY_SPRINT_MULT
    } else {
        base
    }
}

/// Normalize virtual thumbstick offset `(dx, dy)` in CSS pixels into `[strafe_right, forward]`
/// within the unit circle, applying a smooth deadzone so small jitter stays zero.
/// Screen-up (`dy < 0`) maps to positive `forward`.
pub fn normalize_joystick(dx: f64, dy: f64, max_radius: f64, deadzone: f64) -> [f64; 2] {
    if !dx.is_finite()
        || !dy.is_finite()
        || !max_radius.is_finite()
        || max_radius <= 1e-6
        || !deadzone.is_finite()
    {
        return [0.0, 0.0];
    }
    let dz = deadzone.clamp(0.0, 0.95);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-9 {
        return [0.0, 0.0];
    }
    let mag = (len / max_radius).clamp(0.0, 1.0);
    if mag <= dz {
        return [0.0, 0.0];
    }
    let scaled = (mag - dz) / (1.0 - dz);
    let ux = dx / len;
    let uy = -dy / len;
    [ux * scaled, uy * scaled]
}

/// Aspect-ratio-aware initial `ObserveOrbit` framing offset `(yaw_rad, target_x_m)` for
/// portrait viewports (`viewport_width < viewport_height`). Leaves landscape / desktop
/// (`viewport_width >= viewport_height`) framing untouched `(0.0, 0.0)`.
pub fn portrait_observe_framing_offset(viewport_width: f64, viewport_height: f64) -> (f32, f32) {
    if !viewport_width.is_finite()
        || !viewport_height.is_finite()
        || viewport_width <= 0.0
        || viewport_height <= 0.0
        || viewport_width >= viewport_height
    {
        return (0.0, 0.0);
    }
    let aspect = (viewport_width / viewport_height).clamp(0.25, 1.0);
    let t = ((1.0 - aspect) / 0.45).clamp(0.0, 1.0);
    let smooth = t * t * (3.0 - 2.0 * t);
    (
        (PORTRAIT_OBSERVE_YAW_OFFSET_RAD * smooth) as f32,
        (PORTRAIT_OBSERVE_TARGET_X_OFFSET_M * smooth) as f32,
    )
}

/// Apply the portrait observe offset to `(yaw, target)` when `viewport_width < viewport_height`.
pub fn apply_portrait_observe_offset(
    yaw: f32,
    target: [f32; 3],
    viewport_width: f64,
    viewport_height: f64,
) -> (f32, [f32; 3]) {
    let (dyaw, dtx) = portrait_observe_framing_offset(viewport_width, viewport_height);
    (yaw + dyaw, [target[0] + dtx, target[1], target[2]])
}

pub(super) fn unproject(inv: &[[f64; 4]; 4], ndc_x: f32, ndc_y: f32, ndc_z: f32) -> Option<[f64; 3]> {
    let x = ndc_x as f64;
    let y = ndc_y as f64;
    let z = ndc_z as f64;
    let cx = inv[0][0] * x + inv[1][0] * y + inv[2][0] * z + inv[3][0];
    let cy = inv[0][1] * x + inv[1][1] * y + inv[2][1] * z + inv[3][1];
    let cz = inv[0][2] * x + inv[1][2] * y + inv[2][2] * z + inv[3][2];
    let cw = inv[0][3] * x + inv[1][3] * y + inv[2][3] * z + inv[3][3];
    if cw.abs() < 1e-9 || !cw.is_finite() {
        return None;
    }
    Some([cx / cw, cy / cw, cz / cw])
}

pub(super) fn invert_mat4(m: [[f32; 4]; 4]) -> Option<[[f64; 4]; 4]> {
    let mut a = [[0.0_f64; 8]; 4];
    for r in 0..4 {
        for c in 0..4 {
            a[r][c] = m[c][r] as f64;
        }
        a[r][r + 4] = 1.0;
    }
    for i in 0..4 {
        let mut pivot = i;
        let mut best = a[i][i].abs();
        for r in (i + 1)..4 {
            if a[r][i].abs() > best {
                best = a[r][i].abs();
                pivot = r;
            }
        }
        if best < 1e-12 {
            return None;
        }
        a.swap(i, pivot);
        let div = a[i][i];
        for c in 0..8 {
            a[i][c] /= div;
        }
        for r in 0..4 {
            if r == i {
                continue;
            }
            let factor = a[r][i];
            for c in 0..8 {
                a[r][c] -= factor * a[i][c];
            }
        }
    }
    let mut out = [[0.0_f64; 4]; 4];
    for r in 0..4 {
        for c in 0..4 {
            out[c][r] = a[r][c + 4];
        }
    }
    Some(out)
}
