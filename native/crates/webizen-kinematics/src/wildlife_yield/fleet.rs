//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Wildlife fleet presets and per-step non-violent vehicle-yield simulation.

use super::avoidance::{corridor_clearance_score, evaluate_closed_catmull_rom, wrap_unit};
use super::{
    WildlifeActor, WildlifeKind, WildlifeStepSummary, ABSOLUTE_MIN_SEPARATION_M,
    DEFAULT_YIELD_TRIGGER_RADIUS_M,
};

/// Collection of ambient peaceful wildlife actors across the open world.
#[derive(Clone, Debug, Default)]
pub struct WildlifeFleet {
    pub actors: Vec<WildlifeActor>,
}

impl WildlifeFleet {
    pub fn new(actors: Vec<WildlifeActor>) -> Self {
        Self { actors }
    }

    /// Default Cotter Valley, Woodland Field Studio & Community Grounds ambient wildlife loops.
    pub fn cotter_woodland_default() -> Self {
        let actors = vec![
            WildlifeActor::new(
                "roo-woodland-creek-1",
                WildlifeKind::EasternGreyKangaroo,
                vec![
                    [-12.0, 8.0],
                    [6.0, 14.0],
                    [18.0, -4.0],
                    [4.0, -24.0],
                    [-16.0, -14.0],
                ],
                0.15,
            ),
            WildlifeActor::new(
                "wren-riparian-edge-1",
                WildlifeKind::SuperbFairyWren,
                vec![
                    [-4.0, 22.0],
                    [9.0, 24.0],
                    [11.0, 8.0],
                    [-5.0, 6.0],
                ],
                0.42,
            ),
            WildlifeActor::new(
                "rosella-community-gums-1",
                WildlifeKind::CrimsonRosella,
                vec![
                    [305.0, 38.0],
                    [338.0, 42.0],
                    [348.0, 72.0],
                    [312.0, 66.0],
                ],
                0.08,
            ),
            WildlifeActor::new(
                "wombat-cotter-bend-1",
                WildlifeKind::Wombat,
                vec![
                    [-198.0, -92.0],
                    [-168.0, -96.0],
                    [-154.0, -68.0],
                    [-186.0, -60.0],
                ],
                0.6,
            ),
        ];
        Self { actors }
    }

    /// Advances all wildlife actors by `dt_s` while guaranteeing every actor yields smoothly
    /// outside the vehicle's safety envelope (`>= max(vehicle_safety_radius_m + personal_buffer_m, 4.5 m)`).
    pub fn step(
        &mut self,
        dt_s: f64,
        vehicle_pos_enu: [f64; 2],
        vehicle_vel_enu: [f64; 2],
        vehicle_safety_radius_m: f64,
    ) -> WildlifeStepSummary {
        let dt = if dt_s.is_finite() {
            dt_s.clamp(0.0, 0.25)
        } else {
            0.0
        };
        let safe_radius = if vehicle_safety_radius_m.is_finite() {
            vehicle_safety_radius_m.max(0.0)
        } else {
            2.0
        };
        let veh_x = if vehicle_pos_enu[0].is_finite() {
            vehicle_pos_enu[0]
        } else {
            0.0
        };
        let veh_z = if vehicle_pos_enu[1].is_finite() {
            vehicle_pos_enu[1]
        } else {
            0.0
        };
        let vx = if vehicle_vel_enu[0].is_finite() {
            vehicle_vel_enu[0]
        } else {
            0.0
        };
        let vz = if vehicle_vel_enu[1].is_finite() {
            vehicle_vel_enu[1]
        } else {
            0.0
        };
        let veh_speed = (vx * vx + vz * vz).sqrt();
        let veh_moving = veh_speed > 0.25;
        let veh_fwd = if veh_moving {
            [vx / veh_speed, vz / veh_speed]
        } else {
            [1.0, 0.0]
        };
        let veh_left = [-veh_fwd[1], veh_fwd[0]];

        let mut nearest_wildlife_m = f64::INFINITY;
        let mut nearest_kind = None;
        let mut yielding_count = 0usize;
        let mut min_separation_m = f64::INFINITY;

        for actor in &mut self.actors {
            let min_sep = (safe_radius + actor.personal_buffer_m.max(0.0))
                .max(ABSOLUTE_MIN_SEPARATION_M);

            let dx_cur = actor.pos_enu[0] - veh_x;
            let dz_cur = actor.pos_enu[1] - veh_z;
            let dist_cur = (dx_cur * dx_cur + dz_cur * dz_cur).sqrt();

            let along = dx_cur * veh_fwd[0] + dz_cur * veh_fwd[1];
            let cross = veh_fwd[0] * dz_cur - veh_fwd[1] * dx_cur;

            let in_forward_corridor =
                veh_moving && along > -4.0 && along < 36.0 && cross.abs() < (min_sep + 7.0);
            let exit_hysteresis = actor.yield_trigger_radius_m * 1.15;
            let should_yield = dist_cur <= actor.yield_trigger_radius_m
                || in_forward_corridor
                || (actor.yielding && dist_cur <= exit_hysteresis);

            // Advance along spline (slower forward drift while stepping laterally aside)
            let progress_rate = if should_yield {
                0.35 * actor.cruise_speed_mps
            } else {
                actor.cruise_speed_mps
            };
            if dt > 0.0 && actor.spline_length_m > 1e-6 {
                actor.spline_progress =
                    wrap_unit(actor.spline_progress + (progress_rate * dt) / actor.spline_length_m);
            }

            let (nom_pos, nom_tangent) =
                evaluate_closed_catmull_rom(&actor.spline, actor.spline_progress);
            let nom_normal = [-nom_tangent[1], nom_tangent[0]];

            if should_yield {
                actor.yielding = true;
                actor.calm_grazing = false;

                // Pick the lateral side (+/- nom_normal) that moves farthest away from the
                // vehicle's forward corridor (and current position).
                let target_mag = (min_sep + 6.5).max(10.5);
                let cand_pos_plus = [
                    nom_pos[0] + nom_normal[0] * target_mag,
                    nom_pos[1] + nom_normal[1] * target_mag,
                ];
                let cand_pos_minus = [
                    nom_pos[0] - nom_normal[0] * target_mag,
                    nom_pos[1] - nom_normal[1] * target_mag,
                ];

                let score_plus = corridor_clearance_score(
                    cand_pos_plus,
                    [veh_x, veh_z],
                    veh_fwd,
                    veh_moving,
                );
                let score_minus = corridor_clearance_score(
                    cand_pos_minus,
                    [veh_x, veh_z],
                    veh_fwd,
                    veh_moving,
                );
                let side_sign = if score_plus >= score_minus { 1.0 } else { -1.0 };
                let desired_offset = side_sign * target_mag;

                let max_step = actor.yield_speed_mps * dt;
                let diff = desired_offset - actor.lateral_offset_m;
                if diff.abs() <= max_step {
                    actor.lateral_offset_m = desired_offset;
                } else {
                    actor.lateral_offset_m += diff.signum() * max_step;
                }
            } else {
                // Smoothly return toward nominal spline grazing path once vehicle has passed.
                let return_step = (actor.cruise_speed_mps * 1.15).max(1.2) * dt;
                if actor.lateral_offset_m.abs() <= return_step {
                    actor.lateral_offset_m = 0.0;
                } else {
                    actor.lateral_offset_m -= actor.lateral_offset_m.signum() * return_step;
                }
                if actor.lateral_offset_m.abs() < 0.75 {
                    actor.yielding = false;
                    actor.calm_grazing = true;
                }
            }

            let mut new_pos = [
                nom_pos[0] + nom_normal[0] * actor.lateral_offset_m,
                nom_pos[1] + nom_normal[1] * actor.lateral_offset_m,
            ];

            // Unconditional non-violent safety envelope guard:
            // Guarantee post-step separation >= max(vehicle_safety_radius_m + personal_buffer_m, 4.5 m).
            let post_dx = new_pos[0] - veh_x;
            let post_dz = new_pos[1] - veh_z;
            let post_dist = (post_dx * post_dx + post_dz * post_dz).sqrt();

            if post_dist < min_sep {
                let mut out_dir = if post_dist > 1e-6 {
                    [post_dx / post_dist, post_dz / post_dist]
                } else if veh_moving {
                    veh_left
                } else {
                    nom_normal
                };

                // If directly in front of a moving vehicle, steer laterally out of the lane.
                if veh_moving {
                    let forward_align = out_dir[0] * veh_fwd[0] + out_dir[1] * veh_fwd[1];
                    if forward_align > 0.72 {
                        let lat_dot = out_dir[0] * veh_left[0] + out_dir[1] * veh_left[1];
                        let lat_sign = if lat_dot >= 0.0 { 1.0 } else { -1.0 };
                        let blended = [
                            out_dir[0] * 0.35 + veh_left[0] * lat_sign * 0.94,
                            out_dir[1] * 0.35 + veh_left[1] * lat_sign * 0.94,
                        ];
                        let len = (blended[0] * blended[0] + blended[1] * blended[1]).sqrt();
                        if len > 1e-6 {
                            out_dir = [blended[0] / len, blended[1] / len];
                        }
                    }
                }

                let push_radius = min_sep + 0.05;
                new_pos = [
                    veh_x + out_dir[0] * push_radius,
                    veh_z + out_dir[1] * push_radius,
                ];
                actor.lateral_offset_m =
                    (new_pos[0] - nom_pos[0]) * nom_normal[0] + (new_pos[1] - nom_pos[1]) * nom_normal[1];
                actor.yielding = true;
                actor.calm_grazing = false;
            }

            if dt > 1e-6 {
                let vx_a = (new_pos[0] - actor.pos_enu[0]) / dt;
                let vz_a = (new_pos[1] - actor.pos_enu[1]) / dt;
                actor.vel_enu = [vx_a, vz_a];
                if vx_a * vx_a + vz_a * vz_a > 1e-4 {
                    actor.heading_rad = vz_a.atan2(vx_a);
                } else {
                    actor.heading_rad = nom_tangent[1].atan2(nom_tangent[0]);
                }
            } else {
                actor.vel_enu = [0.0, 0.0];
            }
            actor.pos_enu = new_pos;

            let final_dist = ((actor.pos_enu[0] - veh_x).powi(2) + (actor.pos_enu[1] - veh_z).powi(2)).sqrt();
            if final_dist < nearest_wildlife_m {
                nearest_wildlife_m = final_dist;
                nearest_kind = Some(actor.kind);
            }
            if final_dist < min_separation_m {
                min_separation_m = final_dist;
            }
            if actor.yielding {
                yielding_count += 1;
            }
        }

        let caution_active = yielding_count > 0 || nearest_wildlife_m <= DEFAULT_YIELD_TRIGGER_RADIUS_M;
        let recommended_caution_speed_kmh = if caution_active {
            Some(if nearest_wildlife_m < 14.0 { 20.0 } else { 30.0 })
        } else {
            None
        };
        let hud_hint = if caution_active {
            Some("Wildlife ahead — yielding")
        } else {
            None
        };

        WildlifeStepSummary {
            nearest_wildlife_m,
            nearest_kind,
            yielding_count,
            min_separation_m,
            recommended_caution_speed_kmh,
            hud_hint,
        }
    }
}
