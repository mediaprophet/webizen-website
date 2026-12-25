//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::instances::Placement;
use super::geometry::{compute_afloat_placement, quat_yaw_pitch_roll, yaw_axes_xz};
use super::types::{
    CollisionResponse, WaterRelation, TREE_BREEZE_AMPLITUDE_RAD, TREE_SWAY_DAMPING_ZETA,
    TREE_SWAY_OMEGA_RAD_S, YIELD_MOORED_MAX_OFFSET_M,
};
use super::world::HmcPhysicsWorld;

impl HmcPhysicsWorld {
    /// Advance damped springs (`RootedSway`, `YieldThenStop`), ambient tree breeze,
    /// and live `Afloat` buoyancy placements.
    pub fn step_dynamics(
        &mut self,
        dt_s: f64,
        time_s: f64,
        player_pos_opt: Option<[f64; 3]>,
        actor_mass_kg: f64,
        terrain_fn: impl Fn(f64, f64) -> f64,
    ) {
        let dt = if dt_s.is_finite() {
            dt_s.clamp(0.0, 0.25)
        } else {
            0.0
        };
        let t = if time_s.is_finite() { time_s } else { 0.0 };

        for body in &mut self.bodies {
            if body.fractured {
                continue;
            }

            let response = body
                .spec
                .collision_response
                .unwrap_or(CollisionResponse::StaticStop);

            // 1. Damped harmonic tree sway (`ω = 3.4 rad/s`) + ambient breeze (`0.018 * sin(...)`).
            if response == CollisionResponse::RootedSway {
                let omega = TREE_SWAY_OMEGA_RAD_S;
                let damping = 2.0 * TREE_SWAY_DAMPING_ZETA * omega;
                let substeps = ((dt / 0.015).ceil() as usize).clamp(1, 16);
                let sub_dt = dt / (substeps as f64);
                for _ in 0..substeps {
                    let accel = -omega * omega * body.sway_angle_rad - damping * body.sway_vel_rad_s;
                    body.sway_vel_rad_s += accel * sub_dt;
                    body.sway_angle_rad =
                        (body.sway_angle_rad + body.sway_vel_rad_s * sub_dt).clamp(-0.38, 0.38);
                }

                let breeze_x =
                    TREE_BREEZE_AMPLITUDE_RAD * (t * 1.15 + body.breeze_phase_rad).sin();
                let breeze_z = 0.65
                    * TREE_BREEZE_AMPLITUDE_RAD
                    * (t * 0.87 + body.breeze_phase_rad * 1.37).cos();
                let pitch = breeze_x + body.sway_angle_rad * body.sway_dir_xz[1];
                let roll = breeze_z - body.sway_angle_rad * body.sway_dir_xz[0];
                body.live_rotation = quat_yaw_pitch_roll(body.base_yaw_rad, pitch, roll);
            }

            // 2. YieldThenStop moored return spring (`<= 0.35 m`) + contact bob spring.
            if response == CollisionResponse::YieldThenStop {
                let k_moor = 14.0;
                let c_moor = 5.2;
                let k_bob = 18.0;
                let c_bob = 4.8;
                let substeps = ((dt / 0.015).ceil() as usize).clamp(1, 16);
                let sub_dt = dt / (substeps as f64);
                for _ in 0..substeps {
                    let ax = -k_moor * body.yield_offset_xz[0] - c_moor * body.yield_vel_xz[0];
                    let az = -k_moor * body.yield_offset_xz[1] - c_moor * body.yield_vel_xz[1];
                    body.yield_vel_xz[0] += ax * sub_dt;
                    body.yield_vel_xz[1] += az * sub_dt;
                    body.yield_offset_xz[0] += body.yield_vel_xz[0] * sub_dt;
                    body.yield_offset_xz[1] += body.yield_vel_xz[1] * sub_dt;

                    let disp = body.yield_offset_xz[0].hypot(body.yield_offset_xz[1]);
                    if disp > YIELD_MOORED_MAX_OFFSET_M {
                        let scale = YIELD_MOORED_MAX_OFFSET_M / disp;
                        body.yield_offset_xz[0] *= scale;
                        body.yield_offset_xz[1] *= scale;
                    }

                    let abob = -k_bob * body.contact_bob_y_m - c_bob * body.contact_bob_vel_y;
                    body.contact_bob_vel_y += abob * sub_dt;
                    body.contact_bob_y_m =
                        (body.contact_bob_y_m + body.contact_bob_vel_y * sub_dt).clamp(-0.14, 0.14);
                }

                if body.spec.water_relation != Some(WaterRelation::Afloat) {
                    body.live_translation[0] = body.base_translation[0] + body.yield_offset_xz[0];
                    body.live_translation[2] = body.base_translation[2] + body.yield_offset_xz[1];
                }
            }

            // 3. Live `Afloat` pontoon buoyancy.
            if body.spec.water_relation == Some(WaterRelation::Afloat) {
                let wx = body.base_translation[0] + body.yield_offset_xz[0];
                let wz = body.base_translation[2] + body.yield_offset_xz[1];
                let ground_y = terrain_fn(wx, wz);
                let eff_len = (body.spec.length_m.unwrap_or(4.7) * body.scale[0].abs()).max(0.5);
                let eff_wid = (body.spec.width_m.unwrap_or(2.1) * body.scale[2].abs()).max(0.5);
                let pose = compute_afloat_placement(
                    [body.base_translation[0], body.base_translation[2]],
                    body.base_yaw_rad,
                    eff_len,
                    eff_wid,
                    body.spec.waterline_offset_m,
                    body.spec.deck_surface_offset_m,
                    body.yield_offset_xz,
                    body.contact_bob_y_m,
                    &self.water,
                    ground_y,
                    player_pos_opt,
                    actor_mass_kg,
                    t,
                );
                body.live_translation = pose.translation;
                body.live_rotation = pose.rotation;
                body.latest_pontoon = Some(pose);
            }
        }
    }

    /// Advance damped springs (`RootedSway`, `YieldThenStop`), wind-scaled tree lean & modal
    /// flutter, and live `Afloat` pontoon buoyancy placements.
    pub fn step_dynamics_with_wind(
        &mut self,
        dt_s: f64,
        time_s: f64,
        wind_mps: f32,
        player_pos_opt: Option<[f64; 3]>,
        actor_mass_kg: f64,
        terrain_fn: impl Fn(f64, f64) -> f64,
    ) {
        self.step_dynamics(dt_s, time_s, player_pos_opt, actor_mass_kg, &terrain_fn);
        let wind = if wind_mps.is_finite() {
            (wind_mps.max(0.0) as f64).min(38.0)
        } else {
            0.0
        };
        if wind <= 1.0e-3 {
            return;
        }
        let t = if time_s.is_finite() { time_s } else { 0.0 };
        let gust_amp = (TREE_BREEZE_AMPLITUDE_RAD * (wind / 5.5)).clamp(0.0, 0.095);
        let steady_lean = (wind * 0.0026).clamp(0.0, 0.075);

        for body in &mut self.bodies {
            if body.fractured {
                continue;
            }
            if body.spec.collision_response == Some(CollisionResponse::RootedSway) {
                let gust_x = steady_lean + gust_amp * (t * 1.42 + body.breeze_phase_rad).sin();
                let gust_z = 0.65 * gust_amp * (t * 1.08 + body.breeze_phase_rad * 1.31).cos();
                let pitch = gust_x + body.sway_angle_rad * body.sway_dir_xz[1];
                let roll = gust_z - body.sway_angle_rad * body.sway_dir_xz[0];
                body.live_rotation = quat_yaw_pitch_roll(body.base_yaw_rad, pitch, roll);
            }
        }
    }

    /// Analytical 3D Kay-Kajiya slab raycast (`origin + t * dir_unit`, `t in [0.0, max_dist_m]`)
    /// against active solid yaw-rotated OBBs (`StaticStop`, `YieldThenStop`, and intact `Breakable`
    /// structures `>= 0.75 m` tall), skipping `RootedSway` tree crowns so 3rd-person cameras never
    /// clip through building walls or ISO skids while passing smoothly beneath tree foliage.
    pub fn raycast_obb_distance(
        &self,
        origin: [f64; 3],
        dir: [f64; 3],
        max_dist_m: f64,
    ) -> Option<f64> {
        if !origin.iter().all(|v| v.is_finite())
            || !dir.iter().all(|v| v.is_finite())
            || !max_dist_m.is_finite()
            || max_dist_m <= 1.0e-4
        {
            return None;
        }
        let d_len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
        if d_len <= 1.0e-9 {
            return None;
        }
        let rd = [dir[0] / d_len, dir[1] / d_len, dir[2] / d_len];

        let mut best_t = max_dist_m;
        let mut found = false;

        for body in &self.bodies {
            if body.fractured {
                continue;
            }
            let response = body
                .spec
                .collision_response
                .unwrap_or(CollisionResponse::StaticStop);
            if response == CollisionResponse::RootedSway {
                continue;
            }

            let eff_len = (body.spec.length_m.unwrap_or(2.0) * body.scale[0].abs()).max(0.3);
            let eff_wid = (body.spec.width_m.unwrap_or(2.0) * body.scale[2].abs()).max(0.3);
            let eff_h = (body.spec.height_m.unwrap_or(2.0) * body.scale[1].abs()).max(0.3);
            if eff_h < 0.75 {
                continue;
            }

            let bx = body.live_translation[0];
            let by = body.live_translation[1] + 0.5 * eff_h;
            let bz = body.live_translation[2];
            let (axis_x, axis_z) = yaw_axes_xz(body.base_yaw_rad);

            let rel = [origin[0] - bx, origin[1] - by, origin[2] - bz];
            let ro = [
                rel[0] * axis_x[0] + rel[2] * axis_x[1],
                rel[1],
                rel[0] * axis_z[0] + rel[2] * axis_z[1],
            ];
            let ld = [
                rd[0] * axis_x[0] + rd[2] * axis_x[1],
                rd[1],
                rd[0] * axis_z[0] + rd[2] * axis_z[1],
            ];

            let halfs = [0.5 * eff_len, 0.5 * eff_h, 0.5 * eff_wid];
            let mut t_min = 0.0_f64;
            let mut t_max = best_t;
            let mut hit = true;

            for axis in 0..3 {
                if ld[axis].abs() < 1.0e-9 {
                    if ro[axis].abs() > halfs[axis] {
                        hit = false;
                        break;
                    }
                } else {
                    let inv = 1.0 / ld[axis];
                    let mut t1 = (-halfs[axis] - ro[axis]) * inv;
                    let mut t2 = (halfs[axis] - ro[axis]) * inv;
                    if t1 > t2 {
                        core::mem::swap(&mut t1, &mut t2);
                    }
                    t_min = t_min.max(t1);
                    t_max = t_max.min(t2);
                    if t_min > t_max {
                        hit = false;
                        break;
                    }
                }
            }

            if hit && t_min <= best_t && t_max >= 0.0 {
                best_t = best_t.min(t_min.max(0.0));
                found = true;
            }
        }

        found.then_some(best_t)
    }

    /// Restore all `Breakable` instances when switching epochs (`palaeo` / `pastoral` / `recent` / `present` / `nearFuture`).
    pub fn reset_epoch_fractures(&mut self) {
        for body in &mut self.bodies {
            if body.fractured {
                body.fractured = false;
                body.fracture_tilt_rad = 0.0;
                body.live_translation = body.base_translation;
                body.live_rotation = quat_yaw_pitch_roll(body.base_yaw_rad, 0.0, 0.0);
            }
        }
    }

    pub fn placement_for(&self, instance_id: &str) -> Option<Placement> {
        self.bodies
            .iter()
            .find(|b| b.instance_id == instance_id)
            .map(|b| Placement {
                id: b.instance_id.clone(),
                translation: b.live_translation,
                rotation: b.live_rotation,
                scale: b.scale,
            })
    }
}
