//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Closed Catmull-Rom spline evaluation and corridor clearance scoring helpers.

use std::f64::consts::TAU;

pub(crate) fn wrap_unit(t: f64) -> f64 {
    if !t.is_finite() {
        return 0.0;
    }
    let r = t.rem_euclid(1.0);
    if r >= 1.0 { 0.0 } else { r }
}

pub(crate) fn corridor_clearance_score(
    candidate_pos: [f64; 2],
    vehicle_pos: [f64; 2],
    veh_fwd: [f64; 2],
    veh_moving: bool,
) -> f64 {
    let dx = candidate_pos[0] - vehicle_pos[0];
    let dz = candidate_pos[1] - vehicle_pos[1];
    let radial = (dx * dx + dz * dz).sqrt();
    if !veh_moving {
        return radial;
    }
    let cross = (veh_fwd[0] * dz - veh_fwd[1] * dx).abs();
    cross * 1.4 + radial * 0.5
}

pub(crate) fn estimate_closed_spline_length(points: &[[f64; 2]]) -> f64 {
    if points.len() < 2 {
        return 0.0;
    }
    let samples = (points.len() * 16).max(32);
    let mut total = 0.0;
    let (mut prev, _) = evaluate_closed_catmull_rom(points, 0.0);
    for i in 1..=samples {
        let t = i as f64 / samples as f64;
        let (curr, _) = evaluate_closed_catmull_rom(points, t);
        let dx = curr[0] - prev[0];
        let dz = curr[1] - prev[1];
        total += (dx * dx + dz * dz).sqrt();
        prev = curr;
    }
    total
}

/// Evaluates a smooth closed Catmull-Rom spline at `t` in `[0.0, 1.0)` returning `(position, unit_tangent)`.
pub fn evaluate_closed_catmull_rom(points: &[[f64; 2]], t: f64) -> ([f64; 2], [f64; 2]) {
    let n = points.len();
    if n == 0 {
        return ([0.0, 0.0], [1.0, 0.0]);
    }
    if n == 1 {
        return (points[0], [1.0, 0.0]);
    }

    let u_global = wrap_unit(t) * n as f64;
    let seg = (u_global.floor() as usize) % n;
    let u = u_global - u_global.floor();
    let u2 = u * u;
    let u3 = u2 * u;

    let p0 = points[(seg + n - 1) % n];
    let p1 = points[seg];
    let p2 = points[(seg + 1) % n];
    let p3 = points[(seg + 2) % n];

    let x = 0.5
        * ((2.0 * p1[0])
            + (-p0[0] + p2[0]) * u
            + (2.0 * p0[0] - 5.0 * p1[0] + 4.0 * p2[0] - p3[0]) * u2
            + (-p0[0] + 3.0 * p1[0] - 3.0 * p2[0] + p3[0]) * u3);
    let z = 0.5
        * ((2.0 * p1[1])
            + (-p0[1] + p2[1]) * u
            + (2.0 * p0[1] - 5.0 * p1[1] + 4.0 * p2[1] - p3[1]) * u2
            + (-p0[1] + 3.0 * p1[1] - 3.0 * p2[1] + p3[1]) * u3);

    let dx = 0.5
        * ((-p0[0] + p2[0])
            + 2.0 * (2.0 * p0[0] - 5.0 * p1[0] + 4.0 * p2[0] - p3[0]) * u
            + 3.0 * (-p0[0] + 3.0 * p1[0] - 3.0 * p2[0] + p3[0]) * u2);
    let dz = 0.5
        * ((-p0[1] + p2[1])
            + 2.0 * (2.0 * p0[1] - 5.0 * p1[1] + 4.0 * p2[1] - p3[1]) * u
            + 3.0 * (-p0[1] + 3.0 * p1[1] - 3.0 * p2[1] + p3[1]) * u2);

    let len = (dx * dx + dz * dz).sqrt();
    let tangent = if len > 1e-8 {
        [dx / len, dz / len]
    } else {
        let angle = wrap_unit(t) * TAU;
        [angle.cos(), angle.sin()]
    };

    ([x, z], tangent)
}
