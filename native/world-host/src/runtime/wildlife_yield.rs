//! Peaceful Non-Violent Ambient Wildlife Spline & Vehicle-Yield Controller (`OW-09`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Pure-Rust, deterministic ambient wildlife controller along closed creek and grassland
//! Catmull-Rom splines. Guarantees every wildlife actor smoothly yields laterally away from
//! any approaching vehicle's forward corridor and strictly preserves minimum separation
//! `>= vehicle_safety_radius_m + personal_buffer_m` (`>= 4.5 m`) — zero impact or harm possible.

#![allow(dead_code)]

use std::f64::consts::TAU;

/// Absolute minimum separation floor (metres) enforced between any vehicle and wildlife actor.
pub const ABSOLUTE_MIN_SEPARATION_M: f64 = 4.5;

/// Default radial trigger distance (metres) at which wildlife begins yielding calmly.
pub const DEFAULT_YIELD_TRIGGER_RADIUS_M: f64 = 28.0;

/// Species supported in the open-world ambient peaceful wildlife fleet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WildlifeKind {
    EasternGreyKangaroo,
    SuperbFairyWren,
    CrimsonRosella,
    Wombat,
}

impl WildlifeKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::EasternGreyKangaroo => "eastern-grey-kangaroo",
            Self::SuperbFairyWren => "superb-fairy-wren",
            Self::CrimsonRosella => "crimson-rosella",
            Self::Wombat => "wombat",
        }
    }

    pub const fn common_name(self) -> &'static str {
        match self {
            Self::EasternGreyKangaroo => "Eastern Grey Kangaroo",
            Self::SuperbFairyWren => "Superb Fairy-Wren",
            Self::CrimsonRosella => "Crimson Rosella",
            Self::Wombat => "Common Wombat",
        }
    }

    pub const fn default_cruise_speed_mps(self) -> f64 {
        match self {
            Self::EasternGreyKangaroo => 1.35,
            Self::SuperbFairyWren => 2.1,
            Self::CrimsonRosella => 3.2,
            Self::Wombat => 0.75,
        }
    }

    pub const fn default_yield_speed_mps(self) -> f64 {
        match self {
            Self::EasternGreyKangaroo => 8.5,
            Self::SuperbFairyWren => 10.5,
            Self::CrimsonRosella => 12.0,
            Self::Wombat => 5.5,
        }
    }

    pub const fn default_personal_buffer_m(self) -> f64 {
        match self {
            Self::EasternGreyKangaroo => 3.2,
            Self::SuperbFairyWren => 2.6,
            Self::CrimsonRosella => 2.8,
            Self::Wombat => 3.0,
        }
    }
}

/// A single peaceful wildlife actor traversing a closed ENU spline loop.
#[derive(Clone, Debug, PartialEq)]
pub struct WildlifeActor {
    pub id: String,
    pub kind: WildlifeKind,
    pub spline: Vec<[f64; 2]>,
    pub spline_progress: f64,
    pub spline_length_m: f64,
    pub cruise_speed_mps: f64,
    pub yield_speed_mps: f64,
    pub pos_enu: [f64; 2],
    pub vel_enu: [f64; 2],
    pub heading_rad: f64,
    pub lateral_offset_m: f64,
    pub personal_buffer_m: f64,
    pub yield_trigger_radius_m: f64,
    pub yielding: bool,
    pub calm_grazing: bool,
}

impl WildlifeActor {
    /// Constructs a new wildlife actor positioned at `initial_progress` in `[0.0, 1.0)`
    /// along the closed `spline`.
    pub fn new(
        id: impl Into<String>,
        kind: WildlifeKind,
        spline: Vec<[f64; 2]>,
        initial_progress: f64,
    ) -> Self {
        let progress = wrap_unit(initial_progress);
        let spline_length_m = estimate_closed_spline_length(&spline).max(1.0);
        let (pos_enu, tangent) = evaluate_closed_catmull_rom(&spline, progress);
        let heading_rad = tangent[1].atan2(tangent[0]);

        Self {
            id: id.into(),
            kind,
            spline,
            spline_progress: progress,
            spline_length_m,
            cruise_speed_mps: kind.default_cruise_speed_mps(),
            yield_speed_mps: kind.default_yield_speed_mps(),
            pos_enu,
            vel_enu: [0.0, 0.0],
            heading_rad,
            lateral_offset_m: 0.0,
            personal_buffer_m: kind.default_personal_buffer_m(),
            yield_trigger_radius_m: DEFAULT_YIELD_TRIGGER_RADIUS_M,
            yielding: false,
            calm_grazing: true,
        }
    }
}

/// Per-step summary emitted for the eco-drive HUD and spatial audio proximity hooks.
#[derive(Clone, Debug, PartialEq)]
pub struct WildlifeStepSummary {
    pub nearest_wildlife_m: f64,
    pub nearest_kind: Option<WildlifeKind>,
    pub yielding_count: usize,
    pub min_separation_m: f64,
    pub recommended_caution_speed_kmh: Option<f64>,
    pub hud_hint: Option<&'static str>,
}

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

fn wrap_unit(t: f64) -> f64 {
    if !t.is_finite() {
        return 0.0;
    }
    let r = t.rem_euclid(1.0);
    if r >= 1.0 { 0.0 } else { r }
}

fn corridor_clearance_score(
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

fn estimate_closed_spline_length(points: &[[f64; 2]]) -> f64 {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
    }

    #[test]
    fn closed_spline_loops_smoothly_and_is_periodic() {
        let loop_pts = vec![[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]];
        let (p_start, t_start) = evaluate_closed_catmull_rom(&loop_pts, 0.0);
        let (p_end, t_end) = evaluate_closed_catmull_rom(&loop_pts, 1.0);
        assert!(dist(p_start, p_end) < 1e-9);
        assert!(dist(t_start, t_end) < 1e-9);

        let mut actor = WildlifeActor::new(
            "test-loop",
            WildlifeKind::EasternGreyKangaroo,
            loop_pts,
            0.98,
        );
        let mut fleet = WildlifeFleet::new(vec![actor.clone()]);
        for _ in 0..200 {
            fleet.step(0.1, [500.0, 500.0], [0.0, 0.0], 2.0);
        }
        actor = fleet.actors.remove(0);
        assert!((0.0..1.0).contains(&actor.spline_progress));
        assert!(actor.calm_grazing);
        assert!(!actor.yielding);
    }

    #[test]
    fn head_on_vehicle_approach_triggers_lateral_yield_and_never_breaches_safety_envelope() {
        let actor = WildlifeActor::new(
            "roo-corridor",
            WildlifeKind::EasternGreyKangaroo,
            vec![[-2.0, 2.0], [4.0, 4.0], [10.0, -4.0], [-4.0, -6.0]],
            0.0,
        );
        let mut fleet = WildlifeFleet::new(vec![actor]);

        let mut veh_x = -48.0;
        let veh_z = 2.0;
        let veh_vx = 16.67; // ~60 km/h head-on along +X
        let dt = 0.05;
        let mut saw_yield = false;
        let mut saw_caution_hint = false;

        for _ in 0..500 {
            veh_x += veh_vx * dt;
            let summary = fleet.step(dt, [veh_x, veh_z], [veh_vx, 0.0], 2.0);
            assert!(
                summary.min_separation_m >= ABSOLUTE_MIN_SEPARATION_M,
                "separation breached safety floor: {}",
                summary.min_separation_m
            );
            if summary.yielding_count > 0 {
                saw_yield = true;
            }
            if summary.hud_hint == Some("Wildlife ahead — yielding")
                && summary.recommended_caution_speed_kmh.is_some()
            {
                saw_caution_hint = true;
            }
        }

        assert!(saw_yield, "expected actor to enter yielding state during head-on approach");
        assert!(saw_caution_hint, "expected caution speed and HUD hint during approach");
    }

    #[test]
    fn minimum_separation_guaranteed_even_on_sudden_close_spawn() {
        let actor = WildlifeActor::new(
            "wombat-close",
            WildlifeKind::Wombat,
            vec![[0.0, 0.0], [15.0, 0.0], [15.0, 15.0], [0.0, 15.0]],
            0.0,
        );
        let vehicle_safety_radius_m = 2.4;
        let expected_min = (vehicle_safety_radius_m + actor.personal_buffer_m).max(ABSOLUTE_MIN_SEPARATION_M);
        let mut fleet = WildlifeFleet::new(vec![actor]);

        // Place vehicle directly on top of the actor's initial spline coordinate.
        for _ in 0..500 {
            let summary = fleet.step(0.05, [0.0, 0.0], [8.0, 0.0], vehicle_safety_radius_m);
            assert!(
                summary.min_separation_m >= expected_min - 1e-6,
                "expected >= {expected_min}, got {}",
                summary.min_separation_m
            );
            assert!(summary.min_separation_m >= ABSOLUTE_MIN_SEPARATION_M);
        }
    }

    #[test]
    fn returns_to_calm_grazing_after_vehicle_passes() {
        let actor = WildlifeActor::new(
            "wren-creek",
            WildlifeKind::SuperbFairyWren,
            vec![[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]],
            0.0,
        );
        let mut fleet = WildlifeFleet::new(vec![actor]);

        // Trigger yielding with a close vehicle pass
        for _ in 0..40 {
            fleet.step(0.05, [2.0, 1.0], [10.0, 0.0], 2.0);
        }
        assert!(fleet.actors[0].yielding);
        assert!(!fleet.actors[0].calm_grazing);

        // Vehicle drives far away and parks
        for _ in 0..250 {
            fleet.step(0.1, [220.0, 220.0], [0.0, 0.0], 2.0);
        }

        let a = &fleet.actors[0];
        assert!(!a.yielding, "expected yielding to clear after vehicle left");
        assert!(a.calm_grazing, "expected actor to resume calm grazing");
        assert!(
            a.lateral_offset_m.abs() < 0.1,
            "expected lateral offset to settle near 0, got {}",
            a.lateral_offset_m
        );
    }

    #[test]
    fn stationary_parked_camp_vehicle_far_away_leaves_wildlife_calm() {
        let mut fleet = WildlifeFleet::cotter_woodland_default();
        let summary = fleet.step(0.1, [900.0, 900.0], [0.0, 0.0], 2.5);
        assert_eq!(summary.yielding_count, 0);
        assert_eq!(summary.recommended_caution_speed_kmh, None);
        assert_eq!(summary.hud_hint, None);
        assert!(fleet.actors.iter().all(|a| a.calm_grazing && !a.yielding));
    }

    #[test]
    fn fleet_default_covers_all_four_species_and_handles_edge_dt() {
        let mut fleet = WildlifeFleet::cotter_woodland_default();
        assert_eq!(fleet.actors.len(), 4);
        assert!(fleet.actors.iter().any(|a| a.kind == WildlifeKind::EasternGreyKangaroo));
        assert!(fleet.actors.iter().any(|a| a.kind == WildlifeKind::SuperbFairyWren));
        assert!(fleet.actors.iter().any(|a| a.kind == WildlifeKind::CrimsonRosella));
        assert!(fleet.actors.iter().any(|a| a.kind == WildlifeKind::Wombat));

        let summary_nan = fleet.step(f64::NAN, [0.0, 12.0], [0.0, 0.0], 2.0);
        assert!(summary_nan.nearest_wildlife_m.is_finite());
        assert!(summary_nan.min_separation_m >= ABSOLUTE_MIN_SEPARATION_M);
        assert!(summary_nan.nearest_kind.is_some());
    }

    #[test]
    fn lateral_yield_chooses_consistent_corridor_side() {
        let left_actor = WildlifeActor::new(
            "left-side",
            WildlifeKind::CrimsonRosella,
            vec![[0.0, 5.0], [20.0, 5.0], [20.0, 25.0], [0.0, 25.0]],
            0.0,
        );
        let right_actor = WildlifeActor::new(
            "right-side",
            WildlifeKind::CrimsonRosella,
            vec![[0.0, -5.0], [20.0, -5.0], [20.0, -25.0], [0.0, -25.0]],
            0.0,
        );
        let mut fleet = WildlifeFleet::new(vec![left_actor, right_actor]);

        for _ in 0..30 {
            let summary = fleet.step(0.05, [-8.0, 0.0], [12.0, 0.0], 2.0);
            assert!(summary.min_separation_m >= ABSOLUTE_MIN_SEPARATION_M);
        }

        // Left-side actor should stay on +Z side, right-side actor on -Z side.
        assert!(fleet.actors[0].pos_enu[1] > 5.0);
        assert!(fleet.actors[1].pos_enu[1] < -5.0);
    }
}
