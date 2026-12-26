//! Iterative zero-heap capsule/sphere/OBB collide-and-slide solver with crease projection,
//! smooth bounded depenetration, and walkable step-up support.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

/// Lightweight collider primitive populated dynamically from resident `.10d`/`.hmc`/`.q42`
/// asset bounds, tree lower-trunk cylinders, or moving vehicle OBBs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SlideCollider {
    Cylinder {
        x: f64,
        base_y: f64,
        z: f64,
        radius_m: f64,
        height_m: f64,
    },
    Obb {
        x: f64,
        base_y: f64,
        z: f64,
        half_w: f64,
        half_l: f64,
        height_m: f64,
        yaw_rad: f64,
    },
}

impl SlideCollider {
    #[inline]
    pub const fn cylinder(x: f64, base_y: f64, z: f64, radius_m: f64, height_m: f64) -> Self {
        Self::Cylinder {
            x,
            base_y,
            z,
            radius_m,
            height_m,
        }
    }

    #[inline]
    pub const fn obb(
        x: f64,
        base_y: f64,
        z: f64,
        half_w: f64,
        half_l: f64,
        height_m: f64,
        yaw_rad: f64,
    ) -> Self {
        Self::Obb {
            x,
            base_y,
            z,
            half_w,
            half_l,
            height_m,
            yaw_rad,
        }
    }

    /// Returns `(normal_xz, penetration_m, top_y)` if a horizontal body circle at `(px, base_y, pz)`
    /// with `radius` and `body_height` overlaps this collider.
    #[inline]
    pub fn overlap_xz(
        &self,
        px: f64,
        body_base_y: f64,
        pz: f64,
        radius: f64,
        body_height: f64,
    ) -> Option<([f64; 2], f64, f64)> {
        match *self {
            Self::Cylinder {
                x,
                base_y,
                z,
                radius_m,
                height_m,
            } => {
                let top_y = base_y + height_m.max(0.05);
                if body_base_y >= top_y || body_base_y + body_height <= base_y {
                    return None;
                }
                let dx = px - x;
                let dz = pz - z;
                let min_d = radius_m.max(0.05) + radius.max(0.01);
                let dist_sq = dx * dx + dz * dz;
                if dist_sq >= min_d * min_d {
                    return None;
                }
                let (nx, nz, dist) = if dist_sq > 1e-10 {
                    let d = dist_sq.sqrt();
                    (dx / d, dz / d, d)
                } else {
                    (1.0, 0.0, 0.0)
                };
                Some(([nx, nz], min_d - dist, top_y))
            }
            Self::Obb {
                x,
                base_y,
                z,
                half_w,
                half_l,
                height_m,
                yaw_rad,
            } => {
                let top_y = base_y + height_m.max(0.05);
                if body_base_y >= top_y || body_base_y + body_height <= base_y {
                    return None;
                }
                // Match world-host convention: right = [cos(yaw), -sin(yaw)], fwd = [-sin(yaw), -cos(yaw)].
                let (sin_y, cos_y) = yaw_rad.sin_cos();
                let rx = cos_y;
                let rz = -sin_y;
                let fx = -sin_y;
                let fz = -cos_y;
                let dx = px - x;
                let dz = pz - z;
                let lr = dx * rx + dz * rz;
                let lf = dx * fx + dz * fz;
                let hw = half_w.max(0.05);
                let hl = half_l.max(0.05);

                // Closest point on the OBB footprint in local space yields rounded corners so
                // agents glide around vehicle bumpers and building edges instead of snagging.
                let cr = lr.clamp(-hw, hw);
                let cf = lf.clamp(-hl, hl);
                let dr = lr - cr;
                let df = lf - cf;
                let dist_sq = dr * dr + df * df;
                let rad = radius.max(0.01);
                if dist_sq > 1e-12 {
                    if dist_sq >= rad * rad {
                        return None;
                    }
                    let d = dist_sq.sqrt();
                    let lnr = dr / d;
                    let lnf = df / d;
                    let wnx = lnr * rx + lnf * fx;
                    let wnz = lnr * rz + lnf * fz;
                    Some(([wnx, wnz], rad - d, top_y))
                } else {
                    // Inside the box: push out along the shallowest face normal.
                    let pen_r = hw - lr.abs();
                    let pen_f = hl - lf.abs();
                    if pen_r <= pen_f {
                        let s = if lr >= 0.0 { 1.0 } else { -1.0 };
                        Some(([rx * s, rz * s], pen_r + rad, top_y))
                    } else {
                        let s = if lf >= 0.0 { 1.0 } else { -1.0 };
                        Some(([fx * s, fz * s], pen_f + rad, top_y))
                    }
                }
            }
        }
    }
}

/// Output of [`resolve_collide_and_slide`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlideResult {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vz: f64,
    pub hit_count: u8,
    pub stepped_up: bool,
    pub last_normal_xz: [f64; 2],
}

/// Default maximum walkable step-up height (`0.38 m`) and tangential slide friction (`0.04`).
pub const DEFAULT_MAX_STEP_UP_M: f64 = 0.38;
pub const DEFAULT_SLIDE_FRICTION: f64 = 0.04;
pub const DEFAULT_SLIDE_ITERATIONS: usize = 4;

/// 4-iteration zero-heap collide-and-slide solver:
/// - Slides velocity along contact tangent: `v_slide = v - n * min(0, dot(v, n))`.
/// - Applies gentle tangential friction (`friction`) instead of killing speed on glancing contact.
/// - Handles two-plane acute corners via crease projection so players/vehicles never lock up.
/// - Steps smoothly onto low ledges `<= max_step_up_m` when supported by a walkable top (`n_y >= 0.72`).
#[allow(clippy::too_many_arguments)]
pub fn resolve_collide_and_slide(
    mut x: f64,
    mut y: f64,
    mut z: f64,
    mut vx: f64,
    mut vz: f64,
    radius: f64,
    body_height: f64,
    max_step_up_m: f64,
    friction: f64,
    colliders: &[SlideCollider],
) -> SlideResult {
    let fric = friction.clamp(0.0, 0.5);
    let mut hit_count: u8 = 0;
    let mut stepped_up = false;
    let mut last_normal_xz = [0.0_f64; 2];
    let mut prev_normal: Option<[f64; 2]> = None;

    for _iter in 0..DEFAULT_SLIDE_ITERATIONS {
        let mut iter_hit = false;
        let mut best_pen = 0.0_f64;
        let mut best_n = [0.0_f64; 2];
        let mut best_step_y: Option<f64> = None;

        for col in colliders {
            if let Some((n, pen, top_y)) = col.overlap_xz(x, y, z, radius, body_height) {
                let step_delta = top_y - y;
                // Flat collider tops have n_y = 1.0 >= 0.72; step onto low curbs/ledges.
                if step_delta > 0.0 && step_delta <= max_step_up_m {
                    best_step_y = Some(best_step_y.map_or(top_y, |cur| cur.max(top_y)));
                    continue;
                }
                if pen > best_pen {
                    best_pen = pen;
                    best_n = n;
                    iter_hit = true;
                }
            }
        }

        if let Some(sy) = best_step_y {
            if sy > y {
                y = sy;
                stepped_up = true;
            }
        }

        if !iter_hit || best_pen <= 1e-6 {
            break;
        }

        hit_count = hit_count.saturating_add(1);
        last_normal_xz = best_n;

        // Smooth bounded depenetration (avoids explosive corner teleportation).
        let push = (best_pen + 1e-4).min(0.65);
        x += best_n[0] * push;
        z += best_n[1] * push;

        let vn = vx * best_n[0] + vz * best_n[1];
        if vn < 0.0 {
            if let Some(n1) = prev_normal {
                let dot_n = n1[0] * best_n[0] + n1[1] * best_n[1];
                // Acute 2-plane corner: project velocity along crease perpendicular to both planes,
                // cancelling into-corner components without trapping the agent.
                if dot_n < 0.0 {
                    let vn1 = vx * n1[0] + vz * n1[1];
                    if vn1 < 0.0 {
                        vx = 0.0;
                        vz = 0.0;
                    } else {
                        vx -= best_n[0] * vn;
                        vz -= best_n[1] * vn;
                    }
                } else {
                    vx -= best_n[0] * vn;
                    vz -= best_n[1] * vn;
                }
            } else {
                // Standard tangent slide: v_slide = v - n * min(0, dot(v, n)).
                vx -= best_n[0] * vn;
                vz -= best_n[1] * vn;
            }
            // Light tangential friction preserves >= 96% speed on glancing contact.
            let tang_scale = 1.0 - fric;
            vx *= tang_scale;
            vz *= tang_scale;
        }
        prev_normal = Some(best_n);
    }

    SlideResult {
        x,
        y,
        z,
        vx,
        vz,
        hit_count,
        stepped_up,
        last_normal_xz,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thousand_angle_approach_slides_smoothly_without_snagging() {
        let obs = [
            SlideCollider::cylinder(0.0, 0.0, 0.0, 0.85, 8.0),
            SlideCollider::obb(8.0, 0.0, 0.0, 1.1, 2.2, 2.5, 0.4),
        ];
        let speed = 6.0_f64;
        let radius = 0.42_f64;
        for i in 0..1_000 {
            let angle = (i as f64 / 1_000.0) * std::f64::consts::TAU;
            let nx = angle.cos();
            let nz = angle.sin();
            // Start slightly inside cylinder wall and approach at 45 degrees off the normal.
            let tangent_x = -nz;
            let tangent_z = nx;
            let approach_x = (-nx + tangent_x) * std::f64::consts::FRAC_1_SQRT_2;
            let approach_z = (-nz + tangent_z) * std::f64::consts::FRAC_1_SQRT_2;
            let start_x = nx * (0.85 + radius - 0.08);
            let start_z = nz * (0.85 + radius - 0.08);
            let res = resolve_collide_and_slide(
                start_x,
                0.0,
                start_z,
                approach_x * speed,
                approach_z * speed,
                radius,
                1.75,
                DEFAULT_MAX_STEP_UP_M,
                DEFAULT_SLIDE_FRICTION,
                &obs,
            );
            let out_speed = res.vx.hypot(res.vz);
            let expected_tang = speed * std::f64::consts::FRAC_1_SQRT_2;
            assert!(
                out_speed >= expected_tang * 0.65,
                "angle {i}: out_speed {out_speed:.3} < 65% of tangent speed {expected_tang:.3}"
            );
            assert!(res.x.hypot(res.z) >= 0.85 + radius - 1e-4);
        }
    }

    #[test]
    fn obb_and_low_curb_step_up_work_cleanly() {
        let curb = [SlideCollider::obb(0.0, 0.0, 0.0, 2.0, 2.0, 0.30, 0.0)];
        let stepped = resolve_collide_and_slide(
            0.0,
            0.0,
            2.1,
            0.0,
            -3.0,
            0.4,
            1.75,
            DEFAULT_MAX_STEP_UP_M,
            DEFAULT_SLIDE_FRICTION,
            &curb,
        );
        assert!(stepped.stepped_up);
        assert!((stepped.y - 0.30).abs() < 1e-6);

        // Tall OBB wall slides laterally at 45 deg.
        let wall = [SlideCollider::obb(0.0, 0.0, 0.0, 2.0, 1.0, 2.5, 0.0)];
        let slide = resolve_collide_and_slide(
            0.0,
            0.0,
            1.35,
            4.0,
            -4.0,
            0.4,
            1.75,
            DEFAULT_MAX_STEP_UP_M,
            DEFAULT_SLIDE_FRICTION,
            &wall,
        );
        assert!(slide.hit_count >= 1);
        assert!(slide.vx > 3.5, "expected X slide speed > 3.5, got {}", slide.vx);
        assert!(slide.vz.abs() < 1e-6, "normal velocity must cancel, got {}", slide.vz);
    }

    #[test]
    fn acute_corner_does_not_oscillate_or_explode() {
        let corner = [
            SlideCollider::cylinder(-1.0, 0.0, 0.0, 1.1, 4.0),
            SlideCollider::cylinder(1.0, 0.0, 0.0, 1.1, 4.0),
        ];
        let res = resolve_collide_and_slide(
            0.0,
            0.0,
            0.9,
            0.0,
            -5.0,
            0.4,
            1.75,
            DEFAULT_MAX_STEP_UP_M,
            DEFAULT_SLIDE_FRICTION,
            &corner,
        );
        assert!(res.x.is_finite() && res.z.is_finite());
        assert!(res.vx.is_finite() && res.vz.is_finite());
        assert!(res.hit_count <= DEFAULT_SLIDE_ITERATIONS as u8);
    }
}
