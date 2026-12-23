//! Ground-boundary and 3D spring-arm occlusion enforcement for orbit, chase, walk, and flight cameras.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Pulls camera `distance` smoothly inward along the sightline when terrain slopes, cliffs,
//! buildings, camper trailers, or tree trunks intersect the spring-arm ray — preserving the
//! user's `pitch` and `target` without violent overhead pitch-whip or inside-wall blindness.

/// Default minimum camera eye clearance above local terrain/water surface for 3rd-person/orbit rigs (metres).
pub const DEFAULT_CAMERA_GROUND_CLEARANCE_M: f64 = 0.50;

/// Reduced minimum clearance when Rhizosphere X-Ray cutaway is active (metres).
pub const RHIZOSPHERE_CAMERA_CLEARANCE_M: f64 = 0.18;

/// Minimal safety floor for 1st-person eye and rigid vehicle cockpit/bonnet mounts (metres).
pub const FIRST_PERSON_SAFETY_CLEARANCE_M: f64 = 0.12;

/// Minimum pulled-in spring-arm distance before gentle pitch assist engages (metres).
pub const MIN_SPRING_ARM_DISTANCE_M: f64 = 0.35;

/// Sphere-cast whisker padding around the camera lens against 3D solid obstacles (metres).
pub const SPRING_ARM_WHISKER_RADIUS_M: f64 = 0.22;

/// Solid 3D world obstacle (building, camper trailer, vehicle, boulder, or thick trunk)
/// tested by the camera spring-arm whisker occlusion solver.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraObstacle3d {
    /// World ENU `[x, base_y, z]` bottom-center of the obstacle.
    pub base_center: [f64; 3],
    /// `[half_width_x, height_y, half_length_z]` in metres.
    /// When `extents[2] <= 0.0`, treated as a vertical cylinder of radius `extents[0]`.
    pub extents: [f64; 3],
    /// Heading yaw in radians for oriented boxes (`0.0` for axis-aligned or cylinder).
    pub yaw_rad: f64,
}

impl CameraObstacle3d {
    #[inline]
    pub const fn obb(
        x: f64,
        base_y: f64,
        z: f64,
        half_width_x: f64,
        height_y: f64,
        half_length_z: f64,
        yaw_rad: f64,
    ) -> Self {
        Self {
            base_center: [x, base_y, z],
            extents: [half_width_x, height_y, half_length_z],
            yaw_rad,
        }
    }

    #[inline]
    pub const fn cylinder(x: f64, base_y: f64, z: f64, radius_m: f64, height_y: f64) -> Self {
        Self {
            base_center: [x, base_y, z],
            extents: [radius_m, height_y, 0.0],
            yaw_rad: 0.0,
        }
    }

    /// Returns earliest entry fraction `t` in `(0.02, 1.0)` along segment `p0 -> p1` into this
    /// obstacle inflated by `pad_m`. Ignores obstacles that already contain `p0` (`t_enter <= 0.02`).
    pub fn segment_hit_fraction(&self, p0: [f64; 3], p1: [f64; 3], pad_m: f64) -> Option<f64> {
        let pad = pad_m.max(0.0);
        let y_min = self.base_center[1] - pad * 0.5;
        let y_max = self.base_center[1] + self.extents[1].max(0.05) + pad;

        let (sin_y, cos_y) = self.yaw_rad.sin_cos();
        let to_local = |p: [f64; 3]| -> [f64; 3] {
            let dx = p[0] - self.base_center[0];
            let dz = p[2] - self.base_center[2];
            // Matches world-host right = [cos(yaw), -sin(yaw)], forward = [-sin(yaw), -cos(yaw)]
            let lx = dx * cos_y - dz * sin_y;
            let lz = -dx * sin_y - dz * cos_y;
            [lx, p[1], lz]
        };

        let a = to_local(p0);
        let b = to_local(p1);
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];

        // Vertical Y slab clip [0.0, 1.0]
        let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
        if d[1].abs() < 1e-9 {
            if a[1] < y_min || a[1] > y_max {
                return None;
            }
        } else {
            let inv = 1.0 / d[1];
            let mut ty0 = (y_min - a[1]) * inv;
            let mut ty1 = (y_max - a[1]) * inv;
            if ty0 > ty1 {
                std::mem::swap(&mut ty0, &mut ty1);
            }
            t0 = t0.max(ty0);
            t1 = t1.min(ty1);
            if t0 > t1 {
                return None;
            }
        }

        if self.extents[2] <= 0.0 {
            // Vertical cylinder in local XZ of radius extents[0] + pad
            let r = self.extents[0].max(0.05) + pad;
            let qa = d[0] * d[0] + d[2] * d[2];
            let qb = 2.0 * (a[0] * d[0] + a[2] * d[2]);
            let qc = a[0] * a[0] + a[2] * a[2] - r * r;
            if qa < 1e-12 {
                if qc > 0.0 {
                    return None;
                }
            } else {
                let disc = qb * qb - 4.0 * qa * qc;
                if disc < 0.0 {
                    return None;
                }
                let root = disc.sqrt();
                let tc0 = (-qb - root) / (2.0 * qa);
                let tc1 = (-qb + root) / (2.0 * qa);
                t0 = t0.max(tc0);
                t1 = t1.min(tc1);
                if t0 > t1 {
                    return None;
                }
            }
        } else {
            // Oriented box in local XZ
            let hx = self.extents[0].max(0.05) + pad;
            let hz = self.extents[2].max(0.05) + pad;
            for (coord_a, coord_d, half) in [(a[0], d[0], hx), (a[2], d[2], hz)] {
                if coord_d.abs() < 1e-9 {
                    if coord_a.abs() > half {
                        return None;
                    }
                } else {
                    let inv = 1.0 / coord_d;
                    let mut ts0 = (-half - coord_a) * inv;
                    let mut ts1 = (half - coord_a) * inv;
                    if ts0 > ts1 {
                        std::mem::swap(&mut ts0, &mut ts1);
                    }
                    t0 = t0.max(ts0);
                    t1 = t1.min(ts1);
                    if t0 > t1 {
                        return None;
                    }
                }
            }
        }

        if t1 >= t0 && t0 > 0.02 && t0 < 1.0 {
            Some(t0)
        } else {
            None
        }
    }
}

/// Resolved ground- and obstacle-safe orbit camera parameters matching `QualiaPortal::set_camera_target`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClampedOrbitCamera {
    pub target: [f64; 3],
    pub yaw: f64,
    pub pitch: f64,
    pub distance: f64,
    pub eye: [f64; 3],
    pub clamped: bool,
}

/// World-space eye `[x, y, z]` matching `QualiaPortal::set_camera_target` & `policy::Camera::place`.
#[inline]
pub fn orbit_eye_xyz(target: [f64; 3], yaw: f64, pitch: f64, distance: f64) -> [f64; 3] {
    let horiz = distance * pitch.cos();
    [
        target[0] + horiz * yaw.sin(),
        target[1] + distance * pitch.sin(),
        target[2] + horiz * yaw.cos(),
    ]
}

/// Build a unit 6-DOF camera quaternion `[qx, qy, qz, qw]` from `(yaw, pitch, roll)` in radians,
/// matching `QualiaPortal::set_camera_pose_6dof` (`identity` looks along `-Z`, `+Y` up, `+X` right;
/// positive `pitch` elevates eye above target looking downward, positive `roll` banks right wing down).
#[inline]
pub fn pose_6dof_quat_from_yaw_pitch_roll(yaw: f32, pitch: f32, roll: f32) -> [f32; 4] {
    let y = if yaw.is_finite() { yaw } else { 0.0 };
    let p = if pitch.is_finite() { -pitch } else { 0.0 };
    let r = if roll.is_finite() { -roll } else { 0.0 };
    let (sy, cy) = (0.5 * y).sin_cos();
    let (sp, cp) = (0.5 * p).sin_cos();
    let (sr, cr) = (0.5 * r).sin_cos();
    // Intrinsic q = q_y(y) * q_x(-pitch) * q_z(-roll)
    let qx = cy * sp * cr + sy * cp * sr;
    let qy = sy * cp * cr - cy * sp * sr;
    let qz = cy * cp * sr - sy * sp * cr;
    let qw = cy * cp * cr + sy * sp * sr;
    let n2 = qx * qx + qy * qy + qz * qz + qw * qw;
    if n2.is_finite() && n2 > 1.0e-12 {
        let inv = 1.0 / n2.sqrt();
        [qx * inv, qy * inv, qz * inv, qw * inv]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

/// Outer distance (metres) where 3rd-person avatar Blue-Noise proximity fade begins (`WP-42`).
pub const AVATAR_PROXIMITY_FADE_OUTER_M: f32 = 0.85;

/// Inner distance (metres) where 3rd-person avatar proximity fade reaches zero opacity (`WP-42`).
pub const AVATAR_PROXIMITY_FADE_INNER_M: f32 = 0.35;

/// C1 cubic smoothstep $3u^2 - 2u^3$ on $[0, 1]$.
#[inline]
pub fn smoothstep_c1_f32(u: f32) -> f32 {
    if !u.is_finite() {
        return 1.0;
    }
    let t = u.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Smooth C1 avatar proximity opacity factor (`0.0` at `<= 0.35 m`, `1.0` at `>= 0.85 m`).
#[inline]
pub fn avatar_proximity_fade_alpha(camera_to_head_dist_m: f32) -> f32 {
    if !camera_to_head_dist_m.is_finite() {
        return 1.0;
    }
    let span = (AVATAR_PROXIMITY_FADE_OUTER_M - AVATAR_PROXIMITY_FADE_INNER_M).max(1.0e-4);
    smoothstep_c1_f32((camera_to_head_dist_m - AVATAR_PROXIMITY_FADE_INNER_M) / span)
}

/// Shortest-arc unit quaternion SLERP (`dot < 0 -> negate q1`) preventing `360 deg` flips (`WP-42`).
#[inline]
pub fn slerp_quat_shortest_arc(q0: [f32; 4], q1: [f32; 4], t: f32) -> [f32; 4] {
    let norm = |q: [f32; 4]| -> [f32; 4] {
        if q.iter().any(|v| !v.is_finite()) {
            return [0.0, 0.0, 0.0, 1.0];
        }
        let n2 = q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3];
        if !n2.is_finite() || n2 <= 1.0e-12 {
            [0.0, 0.0, 0.0, 1.0]
        } else {
            let inv = 1.0 / n2.sqrt();
            [q[0] * inv, q[1] * inv, q[2] * inv, q[3] * inv]
        }
    };
    let a = norm(q0);
    let mut b = norm(q1);
    let s = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let mut dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    if dot < 0.0 {
        dot = -dot;
        b = [-b[0], -b[1], -b[2], -b[3]];
    }
    if s <= 0.0 {
        return a;
    }
    if s >= 1.0 {
        return b;
    }
    if dot > 0.9995 {
        return norm([
            a[0] + (b[0] - a[0]) * s,
            a[1] + (b[1] - a[1]) * s,
            a[2] + (b[2] - a[2]) * s,
            a[3] + (b[3] - a[3]) * s,
        ]);
    }
    let theta = dot.clamp(-1.0, 1.0).acos();
    let sin_t = theta.sin();
    if sin_t.abs() <= 1.0e-6 {
        return a;
    }
    let w0 = ((1.0 - s) * theta).sin() / sin_t;
    let w1 = (s * theta).sin() / sin_t;
    norm([
        a[0] * w0 + b[0] * w1,
        a[1] * w0 + b[1] * w1,
        a[2] * w0 + b[2] * w1,
        a[3] * w0 + b[3] * w1,
    ])
}

/// 3D Spring-Arm Whisker & Terrain Occlusion Solver:
///
/// 1. Keeps `target[1]` above local terrain datum (`ground_at(tx, tz) + target_margin`).
/// 2. Casts center sightline + 4 frustum-corner whiskers against 3D `obstacles` (buildings,
///    campers, vehicles, boulders, trunks) and pulls `distance` inward cleanly in front of hits.
/// 3. Samples 16 sightline stations against `ground_at(x, z)` and **pulls `distance` inward**
///    (`distance = hit_t * distance - margin`) rather than whipping `pitch` to `79°` overhead,
///    preserving the user's `pitch` and `target` unless `distance` reaches `MIN_SPRING_ARM_DISTANCE_M`.
pub fn resolve_spring_arm_occlusion<F>(
    target: [f64; 3],
    yaw: f64,
    pitch: f64,
    distance: f64,
    min_clearance_m: f64,
    obstacles: &[CameraObstacle3d],
    ground_at: F,
) -> ClampedOrbitCamera
where
    F: Fn(f64, f64) -> f64,
{
    let clearance = if min_clearance_m.is_finite() {
        min_clearance_m.max(0.05)
    } else {
        DEFAULT_CAMERA_GROUND_CLEARANCE_M
    };
    let yaw_f = if yaw.is_finite() { yaw } else { 0.0 };
    let mut pitch_f = if pitch.is_finite() {
        pitch.clamp(-1.48, 1.48)
    } else {
        0.18
    };
    let desired_dist = if distance.is_finite() {
        distance.clamp(0.04, 1.0e12)
    } else {
        3.4
    };
    let tx = if target[0].is_finite() {
        target[0]
    } else {
        0.0
    };
    let mut ty = if target[1].is_finite() {
        target[1]
    } else {
        1.65
    };
    let tz = if target[2].is_finite() {
        target[2]
    } else {
        0.0
    };

    let mut clamped = false;

    // 1. Keep look-at target above local ground/water datum.
    let g_target = ground_at(tx, tz);
    let min_target_y = g_target + (clearance * 0.50).clamp(0.10, 0.25);
    if g_target.is_finite() && ty < min_target_y {
        ty = min_target_y;
        clamped = true;
    }

    // Near-zero pivot (1st-person eye, cockpit, bonnet): never alter pitch or distance;
    // enforce only the safety floor on eye Y.
    if desired_dist <= MIN_SPRING_ARM_DISTANCE_M {
        let mut eye = orbit_eye_xyz([tx, ty, tz], yaw_f, pitch_f, desired_dist);
        let g_eye = ground_at(eye[0], eye[2]);
        if g_eye.is_finite() && eye[1] + 1e-5 < g_eye + clearance {
            clamped = true;
            ty += (g_eye + clearance) - eye[1];
            eye = orbit_eye_xyz([tx, ty, tz], yaw_f, pitch_f, desired_dist);
        }
        return ClampedOrbitCamera {
            target: [tx, ty, tz],
            yaw: yaw_f,
            pitch: pitch_f,
            distance: desired_dist,
            eye,
            clamped,
        };
    }

    let mut dist_f = desired_dist;
    let anchor = [tx, ty, tz];
    let desired_eye = orbit_eye_xyz(anchor, yaw_f, pitch_f, dist_f);

    // 2. 3D Obstacle spring-arm ray + 4 lens-corner whiskers.
    if !obstacles.is_empty() {
        let right = [yaw_f.cos(), 0.0, -yaw_f.sin()];
        let whiskers: [[f64; 3]; 5] = [
            [0.0, 0.0, 0.0],
            [right[0] * 0.16, 0.12, right[2] * 0.16],
            [-right[0] * 0.16, 0.12, -right[2] * 0.16],
            [right[0] * 0.16, -0.12, right[2] * 0.16],
            [-right[0] * 0.16, -0.12, -right[2] * 0.16],
        ];
        let mut earliest_t = 1.0_f64;
        for w_off in &whiskers {
            let end_pt = [
                desired_eye[0] + w_off[0],
                desired_eye[1] + w_off[1],
                desired_eye[2] + w_off[2],
            ];
            for obs in obstacles {
                if let Some(hit_t) =
                    obs.segment_hit_fraction(anchor, end_pt, SPRING_ARM_WHISKER_RADIUS_M)
                {
                    if hit_t < earliest_t {
                        earliest_t = hit_t;
                    }
                }
            }
        }
        if earliest_t < 1.0 {
            clamped = true;
            dist_f =
                (earliest_t * dist_f - SPRING_ARM_WHISKER_RADIUS_M).max(MIN_SPRING_ARM_DISTANCE_M);
        }
    }

    // 3. Multi-station terrain sightline spring-arm pull-in (preserves user pitch!).
    let ray_dir = [
        pitch_f.cos() * yaw_f.sin(),
        pitch_f.sin(),
        pitch_f.cos() * yaw_f.cos(),
    ];
    let clearance_at_t = |t: f64| -> f64 { clearance * (0.35 + 0.65 * t) };
    let margin_at_dist = |d: f64| -> f64 {
        let t = (d / desired_dist).clamp(0.0, 1.0);
        let sx = tx + d * ray_dir[0];
        let sy = ty + d * ray_dir[1];
        let sz = tz + d * ray_dir[2];
        let g = ground_at(sx, sz);
        if g.is_finite() {
            sy - (g + clearance_at_t(t))
        } else {
            1.0
        }
    };

    let mut prev_d = 0.0_f64;
    let mut prev_m = margin_at_dist(0.0).max(0.0);
    const STATIONS: usize = 16;
    for step in 1..=STATIONS {
        let cur_d = dist_f * (step as f64 / STATIONS as f64);
        let cur_m = margin_at_dist(cur_d);
        if cur_m < -1e-5 {
            clamped = true;
            // Refine exact terrain contact along [prev_d, cur_d] with 6 bisection iterations.
            let mut lo = prev_d;
            let mut hi = cur_d;
            for _ in 0..6 {
                let mid = 0.5 * (lo + hi);
                if margin_at_dist(mid) >= 0.0 {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let _ = prev_m;
            let pullback_pad = (clearance * 0.18).min(0.10);
            dist_f = (lo - pullback_pad).max(MIN_SPRING_ARM_DISTANCE_M);
            break;
        }
        prev_d = cur_d;
        prev_m = cur_m;
    }

    // 4. Verify resolved eye at `dist_f`; only nudge pitch or target Y if `dist_f` hit minimum.
    let mut eye = orbit_eye_xyz([tx, ty, tz], yaw_f, pitch_f, dist_f);
    let mut g_eye = ground_at(eye[0], eye[2]);
    if g_eye.is_finite() && eye[1] + 1e-5 < g_eye + clearance {
        clamped = true;
        if dist_f > MIN_SPRING_ARM_DISTANCE_M + 1e-3 {
            // Secondary bisection in case full-clearance threshold at `t = 1.0` engages slightly earlier
            let mut lo = MIN_SPRING_ARM_DISTANCE_M;
            let mut hi = dist_f;
            for _ in 0..8 {
                let mid = 0.5 * (lo + hi);
                let e_mid = orbit_eye_xyz([tx, ty, tz], yaw_f, pitch_f, mid);
                let g_mid = ground_at(e_mid[0], e_mid[2]);
                if !g_mid.is_finite() || e_mid[1] >= g_mid + clearance {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            dist_f = lo;
            eye = orbit_eye_xyz([tx, ty, tz], yaw_f, pitch_f, dist_f);
            g_eye = ground_at(eye[0], eye[2]);
        }

        if g_eye.is_finite() && eye[1] + 1e-5 < g_eye + clearance {
            // Distance is at MIN_SPRING_ARM_DISTANCE_M (0.35 m): gently assist pitch, then target Y if needed.
            let needed_sin = ((g_eye + clearance - ty) / dist_f.max(0.05)).clamp(-0.96, 0.96);
            let min_pitch = needed_sin.asin();
            if min_pitch > pitch_f {
                pitch_f = min_pitch;
                eye = orbit_eye_xyz([tx, ty, tz], yaw_f, pitch_f, dist_f);
                g_eye = ground_at(eye[0], eye[2]);
            }
            if g_eye.is_finite() && eye[1] + 1e-5 < g_eye + clearance {
                ty += (g_eye + clearance) - eye[1];
                eye = orbit_eye_xyz([tx, ty, tz], yaw_f, pitch_f, dist_f);
            }
        }
    }

    ClampedOrbitCamera {
        target: [tx, ty, tz],
        yaw: yaw_f,
        pitch: pitch_f,
        distance: dist_f,
        eye,
        clamped,
    }
}

/// Backward-compatible terrain spring-arm boundary solver `(target, yaw, pitch, distance)`.
#[inline]
pub fn clamp_orbit_camera_above_ground<F>(
    target: [f64; 3],
    yaw: f64,
    pitch: f64,
    distance: f64,
    min_clearance_m: f64,
    ground_at: F,
) -> ClampedOrbitCamera
where
    F: Fn(f64, f64) -> f64,
{
    resolve_spring_arm_occlusion(
        target,
        yaw,
        pitch,
        distance,
        min_clearance_m,
        &[],
        ground_at,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn third_person_negative_pitch_pulls_in_above_flat_ground_preserving_upward_look() {
        let res = clamp_orbit_camera_above_ground(
            [0.0, 1.65, 0.0],
            0.0,
            -0.85,
            4.2,
            DEFAULT_CAMERA_GROUND_CLEARANCE_M,
            |_, _| 0.0,
        );
        assert!(res.clamped);
        assert!(
            res.eye[1] >= DEFAULT_CAMERA_GROUND_CLEARANCE_M - 1e-4,
            "eye Y ({:.3}) must respect flat ground clearance",
            res.eye[1]
        );
        assert!(
            (res.pitch - (-0.85)).abs() < 1e-4,
            "spring-arm pull-in must preserve upward-looking negative pitch (-0.85), got {:.4}",
            res.pitch
        );
        assert!(
            res.distance < 2.0 && res.distance >= MIN_SPRING_ARM_DISTANCE_M,
            "distance should pull inward smoothly, got {:.3}",
            res.distance
        );
    }

    #[test]
    fn intermediate_ridge_crest_pulls_spring_arm_inward_without_pitch_whip() {
        let ridge = |_x: f64, z: f64| {
            let d = (z - 6.0).abs();
            if d < 2.5 {
                4.8 * (1.0 - d / 2.5)
            } else {
                0.0
            }
        };
        let res = clamp_orbit_camera_above_ground(
            [0.0, 1.5, 0.0],
            0.0,
            0.08,
            12.0,
            DEFAULT_CAMERA_GROUND_CLEARANCE_M,
            ridge,
        );
        assert!(
            res.clamped,
            "intermediate ridge between target and eye must trigger spring-arm pull-in"
        );
        assert!(
            res.distance < 5.0 && res.distance >= MIN_SPRING_ARM_DISTANCE_M,
            "camera distance ({:.2}) must pull in front of ridge at z=6.0",
            res.distance
        );
        assert!(
            (res.pitch - 0.08).abs() < 1e-4,
            "spring-arm pull-in must NOT whip pitch overhead (expected 0.08, got {:.4})",
            res.pitch
        );
        let g_eye = ridge(res.eye[0], res.eye[2]);
        assert!(res.eye[1] >= g_eye + DEFAULT_CAMERA_GROUND_CLEARANCE_M - 1e-4);
    }

    #[test]
    fn panned_underground_target_and_steep_escarpment_stay_above_terrain() {
        let escarpment = |x: f64, z: f64| 12.0 + 0.85 * x.max(0.0) + 0.65 * z.max(0.0);
        let res = clamp_orbit_camera_above_ground(
            [20.0, 2.0, 15.0],
            0.6,
            0.05,
            18.0,
            DEFAULT_CAMERA_GROUND_CLEARANCE_M,
            escarpment,
        );
        assert!(res.clamped);
        let g_tgt = escarpment(res.target[0], res.target[2]);
        let g_eye = escarpment(res.eye[0], res.eye[2]);
        assert!(
            res.target[1] >= g_tgt + 0.22 - 1e-3,
            "target Y ({:.2}) must rise above escarpment ({:.2})",
            res.target[1],
            g_tgt
        );
        assert!(
            res.eye[1] >= g_eye + DEFAULT_CAMERA_GROUND_CLEARANCE_M - 1e-3,
            "eye Y ({:.2}) must clear escarpment ({:.2})",
            res.eye[1],
            g_eye
        );
    }

    #[test]
    fn building_and_camper_obb_pull_spring_arm_in_front_of_wall() {
        let camper = CameraObstacle3d::obb(0.0, 0.0, 2.4, 1.15, 2.6, 0.8, 0.0);
        let res = resolve_spring_arm_occlusion(
            [0.0, 1.5, 0.0],
            0.0,
            0.12,
            4.5,
            DEFAULT_CAMERA_GROUND_CLEARANCE_M,
            &[camper],
            |_, _| 0.0,
        );
        assert!(
            res.clamped,
            "camper OBB blocking sightline must pull camera in"
        );
        assert!(
            res.eye[2] <= 1.60,
            "camera eye Z ({:.3}) must stop in front of camper front wall at z=1.6",
            res.eye[2]
        );
        assert!(
            (res.pitch - 0.12).abs() < 1e-4,
            "wall occlusion must preserve user pitch"
        );
    }

    #[test]
    fn first_person_and_crouch_heights_are_never_forced_to_two_metres() {
        for eye_h in [0.85_f64, 1.05, 1.22, 1.65] {
            let res = clamp_orbit_camera_above_ground(
                [0.0, eye_h, 0.0],
                0.4,
                -0.95,
                0.05,
                FIRST_PERSON_SAFETY_CLEARANCE_M,
                |_, _| 0.0,
            );
            assert!(
                !res.clamped,
                "valid eye height {eye_h} m with upward look must not be clamped"
            );
            assert!((res.target[1] - eye_h).abs() < 1e-6);
            assert!((res.pitch - (-0.95)).abs() < 1e-6);
        }
    }

    #[test]
    fn shortest_arc_slerp_and_avatar_proximity_fade_continuity() {
        let q0 = pose_6dof_quat_from_yaw_pitch_roll(0.20, 0.0, 0.0);
        let q1 = pose_6dof_quat_from_yaw_pitch_roll(-0.20, 0.0, 0.0);
        let q1_neg = [-q1[0], -q1[1], -q1[2], -q1[3]];
        let mid = slerp_quat_shortest_arc(q0, q1_neg, 0.5);
        // Midpoint between +0.20 and -0.20 yaw is identity [0, 0, 0, 1]
        assert!(mid[0].abs() < 1e-5 && mid[1].abs() < 1e-5 && mid[2].abs() < 1e-5);
        assert!((mid[3] - 1.0).abs() < 1e-5);

        assert_eq!(avatar_proximity_fade_alpha(0.35), 0.0);
        assert!((avatar_proximity_fade_alpha(0.60) - 0.5).abs() < 1e-5);
        assert_eq!(avatar_proximity_fade_alpha(0.85), 1.0);
    }
}
