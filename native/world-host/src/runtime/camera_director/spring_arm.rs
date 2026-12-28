// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! 5-ray 3D damped spring-arm occlusion solver (`center + 4 frustum-corner whiskers`)
//! pulling camera distance smoothly without pitch whip (`REQ-SIM-03`).

use super::se3_slerp::avatar_proximity_fade_alpha;
use webizen_kinematics::camera_boundary::{orbit_eye_xyz, CameraObstacle3d};

/// Number of rays cast per spring-arm evaluation (`1` center + `4` frustum-corner whiskers).
pub const SPRING_ARM_RAY_COUNT: usize = 5;
/// Lateral/vertical frustum whisker half-offset in metres around the camera lens.
pub const SPRING_ARM_WHISKER_RADIUS_M: f32 = 0.22;
/// Safety standoff pulled forward in front of hit surfaces (metres).
pub const SPRING_ARM_SURFACE_CUSHION_M: f32 = 0.16;
/// Minimum pulled-in boom distance (metres).
pub const SPRING_ARM_MIN_DIST_M: f32 = 0.35;

/// Output of the 5-ray damped spring-arm occlusion pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringArmResult {
    pub distance_m: f32,
    pub desired_distance_m: f32,
    pub eye: [f32; 3],
    pub occluded: bool,
    pub hit_ray_count: u8,
    /// Always `0.0` during obstacle occlusion (no violent pitch whip!).
    pub pitch_whip_rad: f32,
    pub avatar_fade_alpha: f32,
}

/// Damped 5-ray spring-arm controller tracking smooth pull-in & recovery across frames.
#[derive(Clone, Copy, Debug)]
pub struct SpringArm5RaySolver {
    pub current_distance_m: f32,
    pub pull_in_tau_s: f32,
    pub recover_tau_s: f32,
    pub whisker_radius_m: f32,
    pub initialized: bool,
}

impl Default for SpringArm5RaySolver {
    fn default() -> Self {
        Self::new()
    }
}

impl SpringArm5RaySolver {
    pub const fn new() -> Self {
        Self {
            current_distance_m: 3.4,
            pull_in_tau_s: 0.030,
            recover_tau_s: 0.24,
            whisker_radius_m: SPRING_ARM_WHISKER_RADIUS_M,
            initialized: false,
        }
    }

    pub fn reset(&mut self, distance_m: f32) {
        self.current_distance_m = distance_m.max(SPRING_ARM_MIN_DIST_M);
        self.initialized = true;
    }

    /// Casts 5 parallel rays (`center` + 4 frustum-corner whiskers) from `target` along the
    /// sightline toward the desired eye against `bvh_raycast`, `obstacles`, and `terrain_height_at`.
    /// Pulls distance inward without modifying pitch (`pitch_whip_rad == 0.0`) and recovers smoothly.
    #[allow(clippy::too_many_arguments)]
    pub fn resolve<B, G>(
        &mut self,
        target: [f32; 3],
        yaw: f32,
        pitch: f32,
        desired_distance_m: f32,
        ground_clearance_m: f32,
        dt_s: f32,
        reduced_motion: bool,
        obstacles: &[CameraObstacle3d],
        bvh_raycast: B,
        terrain_height_at: G,
    ) -> SpringArmResult
    where
        B: Fn([f32; 3], [f32; 3], f32) -> Option<f32>,
        G: Fn(f64, f64) -> f64,
    {
        let desired = desired_distance_m.max(SPRING_ARM_MIN_DIST_M);
        if !self.initialized {
            self.current_distance_m = desired;
            self.initialized = true;
        }
        let eye64 = orbit_eye_xyz(
            [target[0] as f64, target[1] as f64, target[2] as f64],
            yaw as f64,
            pitch as f64,
            desired as f64,
        );
        let raw_dir = [
            (eye64[0] as f32) - target[0],
            (eye64[1] as f32) - target[1],
            (eye64[2] as f32) - target[2],
        ];
        let len = (raw_dir[0] * raw_dir[0] + raw_dir[1] * raw_dir[1] + raw_dir[2] * raw_dir[2])
            .sqrt()
            .max(1e-5);
        let dir = [raw_dir[0] / len, raw_dir[1] / len, raw_dir[2] / len];

        // Orthonormal basis perpendicular to sightline for the 4 frustum-corner whisker offsets.
        let up_hint = if dir[1].abs() > 0.96 {
            [0.0_f32, 0.0, 1.0]
        } else {
            [0.0_f32, 1.0, 0.0]
        };
        let right = normalize3_or(cross3(up_hint, dir), [1.0, 0.0, 0.0]);
        let ortho_up = normalize3_or(cross3(dir, right), [0.0, 1.0, 0.0]);
        let r = self.whisker_radius_m;

        let offsets: [[f32; 3]; SPRING_ARM_RAY_COUNT] = [
            [0.0, 0.0, 0.0],
            [
                (right[0] + ortho_up[0]) * r,
                (right[1] + ortho_up[1]) * r,
                (right[2] + ortho_up[2]) * r,
            ],
            [
                (-right[0] + ortho_up[0]) * r,
                (-right[1] + ortho_up[1]) * r,
                (-right[2] + ortho_up[2]) * r,
            ],
            [
                (right[0] - ortho_up[0]) * r,
                (right[1] - ortho_up[1]) * r,
                (right[2] - ortho_up[2]) * r,
            ],
            [
                (-right[0] - ortho_up[0]) * r,
                (-right[1] - ortho_up[1]) * r,
                (-right[2] - ortho_up[2]) * r,
            ],
        ];

        let mut min_safe = desired;
        let mut hit_rays = 0u8;

        for off in offsets {
            let ray_origin = [target[0] + off[0], target[1] + off[1], target[2] + off[2]];
            let mut ray_hit_d: Option<f32> = None;

            // 1. Static `QuadBvh64` trimesh raycast.
            if let Some(toi) = bvh_raycast(ray_origin, dir, desired) {
                if toi.is_finite() && toi > 0.05 && toi < desired {
                    ray_hit_d = Some(ray_hit_d.map_or(toi, |prev| prev.min(toi)));
                }
            }

            // 2. Dynamic OBB / cylinder obstacle ray test.
            for obs in obstacles {
                if let Some(toi) = intersect_obstacle_ray(ray_origin, dir, desired, obs) {
                    if toi > 0.05 && toi < desired {
                        ray_hit_d = Some(ray_hit_d.map_or(toi, |prev| prev.min(toi)));
                    }
                }
            }

            // 3. Terrain slope clearance sampling along the whisker ray.
            if ground_clearance_m > 0.0 {
                const SAMPLES: usize = 8;
                for s in 1..=SAMPLES {
                    let frac = (s as f32) / (SAMPLES as f32);
                    let d = desired * frac;
                    let sx = ray_origin[0] + dir[0] * d;
                    let sy = ray_origin[1] + dir[1] * d;
                    let sz = ray_origin[2] + dir[2] * d;
                    let g = terrain_height_at(sx as f64, sz as f64);
                    if g.is_finite() && sy < (g as f32) + ground_clearance_m {
                        let safe_d = (d - 0.15).max(SPRING_ARM_MIN_DIST_M);
                        ray_hit_d = Some(ray_hit_d.map_or(safe_d, |prev| prev.min(safe_d)));
                        break;
                    }
                }
            }

            if let Some(hd) = ray_hit_d {
                hit_rays = hit_rays.saturating_add(1);
                let pulled = (hd - SPRING_ARM_SURFACE_CUSHION_M).max(SPRING_ARM_MIN_DIST_M);
                if pulled < min_safe {
                    min_safe = pulled;
                }
            }
        }

        let occluded = hit_rays > 0 && min_safe < desired - 1e-3;
        let dt = dt_s.clamp(0.0, 0.1);
        if reduced_motion || dt <= 1e-5 {
            self.current_distance_m = min_safe;
        } else if min_safe < self.current_distance_m {
            // Instant safety pull-in (fast tau) so camera never clips inside wall/cliff.
            let alpha = 1.0 - (-dt / self.pull_in_tau_s.max(1e-3)).exp();
            self.current_distance_m =
                (self.current_distance_m + (min_safe - self.current_distance_m) * alpha)
                    .min(min_safe + 0.05);
        } else {
            // Smooth damped extension back toward desired distance when occlusion clears.
            let alpha = 1.0 - (-dt / self.recover_tau_s.max(1e-3)).exp();
            self.current_distance_m += (min_safe - self.current_distance_m) * alpha;
        }
        self.current_distance_m = self.current_distance_m.clamp(SPRING_ARM_MIN_DIST_M, desired);

        let final_eye = [
            target[0] + dir[0] * self.current_distance_m,
            target[1] + dir[1] * self.current_distance_m,
            target[2] + dir[2] * self.current_distance_m,
        ];
        // Measure actual pitch deflection from (target -> final_eye) vs requested pitch.
        let rdx = final_eye[0] - target[0];
        let rdy = final_eye[1] - target[1];
        let rdz = final_eye[2] - target[2];
        let r_horiz = (rdx * rdx + rdz * rdz).sqrt().max(1e-5);
        let measured_pitch = rdy.atan2(r_horiz);
        let measured_whip = (measured_pitch - pitch.clamp(-1.535_889_7, 1.535_889_7)).abs();
        SpringArmResult {
            distance_m: self.current_distance_m,
            desired_distance_m: desired,
            eye: final_eye,
            occluded,
            hit_ray_count: hit_rays,
            pitch_whip_rad: if measured_whip < 1e-5 { 0.0 } else { measured_whip },
            avatar_fade_alpha: avatar_proximity_fade_alpha(self.current_distance_m),
        }
    }
}

fn intersect_obstacle_ray(
    origin: [f32; 3],
    dir: [f32; 3],
    max_dist: f32,
    obs: &CameraObstacle3d,
) -> Option<f32> {
    let [cx, base_y, cz] = obs.base_center;
    let [half_w, height, half_l] = obs.extents;
    if half_l <= 0.0 {
        let ox = origin[0] - (cx as f32);
        let oz = origin[2] - (cz as f32);
        let dx = dir[0];
        let dz = dir[2];
        let a = dx * dx + dz * dz;
        if a < 1e-8 {
            return None;
        }
        let b = 2.0 * (ox * dx + oz * dz);
        let c = ox * ox + oz * oz - (half_w as f32) * (half_w as f32);
        let disc = b * b - 4.0 * a * c;
        if disc < 0.0 {
            return None;
        }
        let t = (-b - disc.sqrt()) / (2.0 * a);
        if t > 0.0 && t <= max_dist {
            let hy = origin[1] + dir[1] * t;
            if hy >= (base_y as f32) && hy <= (base_y + height) as f32 {
                return Some(t);
            }
        }
        None
    } else {
        let (sy, cy) = (obs.yaw_rad as f32).sin_cos();
        let rel_x = origin[0] - (cx as f32);
        let rel_z = origin[2] - (cz as f32);
        let lx = rel_x * cy - rel_z * sy;
        let lz = rel_x * sy + rel_z * cy;
        let ly = origin[1] - ((base_y + height * 0.5) as f32);
        let ldx = dir[0] * cy - dir[2] * sy;
        let ldz = dir[0] * sy + dir[2] * cy;
        let ldy = dir[1];
        let half = [half_w as f32, (height * 0.5) as f32, half_l as f32];
        ray_aabb_slab([lx, ly, lz], [ldx, ldy, ldz], half, max_dist)
    }
}

#[inline]
fn ray_aabb_slab(o: [f32; 3], d: [f32; 3], half: [f32; 3], max_t: f32) -> Option<f32> {
    let mut tmin = 0.0_f32;
    let mut tmax = max_t;
    for i in 0..3 {
        if d[i].abs() < 1e-7 {
            if o[i] < -half[i] || o[i] > half[i] {
                return None;
            }
        } else {
            let inv = 1.0 / d[i];
            let mut t0 = (-half[i] - o[i]) * inv;
            let mut t1 = (half[i] - o[i]) * inv;
            if t0 > t1 {
                std::mem::swap(&mut t0, &mut t1);
            }
            tmin = tmin.max(t0);
            tmax = tmax.min(t1);
            if tmin > tmax {
                return None;
            }
        }
    }
    (tmin > 0.0 && tmin <= max_t).then_some(tmin)
}

#[inline]
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn normalize3_or(v: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    let l2 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if l2.is_finite() && l2 > 1e-10 {
        let inv = l2.sqrt().recip();
        [v[0] * inv, v[1] * inv, v[2] * inv]
    } else {
        fallback
    }
}
