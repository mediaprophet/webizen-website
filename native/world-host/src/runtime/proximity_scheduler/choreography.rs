// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Emergent Idle Wildlife Encounter Anchors & Stance-Locked Gait Envelope
//! (retires subterranean hiding sentinels and Lissajous/ellipse sine orbits; `MAJOR #6`, `MEDIUM #3`).

use super::super::instances::Placement;
use super::scheduler::ProximityActivitySnapshot;

#[derive(Clone, Debug)]
pub struct AmbientEncounterUpdate {
    pub active: bool,
    pub magpie_placements: Vec<Placement>,
    pub magpie_clip: &'static str,
    pub roo_graze_placements: Vec<Placement>,
    pub roo_graze_clip: &'static str,
    pub roo_play_placements: Vec<Placement>,
    pub roo_play_clip: &'static str,
}

fn quat_from_yaw_pitch(yaw: f64, pitch: f64) -> [f64; 4] {
    let (hy, hp) = (yaw * 0.5, pitch * 0.5);
    let (sy, cy) = hy.sin_cos();
    let (sp, cp) = hp.sin_cos();
    [cy * sp, sy * cp, -sy * sp, cy * cp]
}

fn smoothstep01(t: f64) -> f64 {
    let u = t.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// Interpolate linearly along a closed piecewise-linear foraging waypoint polygon (no Lissajous
/// or circular sine-wave loops), returning `(local_x, local_z, vel_x, vel_z)`.
fn piecewise_waypoint_pos_vel(waypoints: &[[f64; 2]], progress: f64) -> (f64, f64, f64, f64) {
    let n = waypoints.len();
    if n < 2 {
        return (0.0, 0.0, 0.0, 1.0);
    }
    let wrapped = progress.rem_euclid(n as f64);
    let seg = (wrapped.floor() as usize) % n;
    let next = (seg + 1) % n;
    let frac = wrapped - wrapped.floor();
    let a = waypoints[seg];
    let b = waypoints[next];
    let dx = b[0] - a[0];
    let dz = b[1] - a[1];
    (a[0] + dx * frac, a[1] + dz * frac, dx, dz)
}

/// Find dry grassland near `(wx, wz)` so emergent wildlife never stands in creek water
/// (`y < 0.80 m`) or overlaps the parked vehicle/camper rig.
fn dry_ground_spot<F>(
    mut wx: f64,
    mut wz: f64,
    avoid_a: [f64; 2],
    avoid_b: [f64; 2],
    sample_ground: &F,
) -> (f64, f64, f64)
where
    F: Fn(f64, f64) -> f64,
{
    for &(ax, az, ar) in &[(avoid_a[0], avoid_a[1], 5.0), (avoid_b[0], avoid_b[1], 5.2)] {
        let dx = wx - ax;
        let dz = wz - az;
        let d = dx.hypot(dz);
        if d < ar {
            let push = if d > 1e-3 { (ar - d) / d } else { 1.0 };
            wx += if d > 1e-3 { dx * push } else { ar };
            wz += if d > 1e-3 { dz * push } else { 0.0 };
        }
    }
    let mut gy = sample_ground(wx, wz);
    if gy < 0.80 {
        let mut best = (wx, wz, gy);
        for step_r in [4.5_f64, 9.0, 14.0] {
            for k in 0..8 {
                let ang = (k as f64) * std::f64::consts::FRAC_PI_4;
                let cx = wx + step_r * ang.cos();
                let cz = wz + step_r * ang.sin();
                let cy = sample_ground(cx, cz);
                if cy > best.2 {
                    best = (cx, cz, cy);
                }
            }
            if best.2 >= 0.85 {
                break;
            }
        }
        wx = best.0;
        wz = best.1;
        gy = best.2;
    }
    (wx, wz, gy)
}

pub fn compute_ambient_encounter_update<F>(
    snap: &ProximityActivitySnapshot,
    anim_s: f64,
    is_dusk: bool,
    avoid_car: [f64; 2],
    avoid_trailer: [f64; 2],
    sample_ground: F,
) -> AmbientEncounterUpdate
where
    F: Fn(f64, f64) -> f64,
{
    let e = smoothstep01(snap.encounter_emergence);
    if e <= 0.002 {
        // Omit hidden placements cleanly (zero subterranean y - 45 m sentinel).
        return AmbientEncounterUpdate {
            active: false,
            magpie_placements: Vec::new(),
            magpie_clip: "rest",
            roo_graze_placements: Vec::new(),
            roo_graze_clip: "rest",
            roo_play_placements: Vec::new(),
            roo_play_clip: "rest",
        };
    }

    let yaw = snap.anchor_yaw as f64;
    let fwd_x = -yaw.sin();
    let fwd_z = -yaw.cos();
    let right_x = fwd_z;
    let right_z = -fwd_x;
    let to_world = |right_m: f64, fwd_m: f64| -> (f64, f64) {
        (
            snap.anchor_pos[0] + right_x * right_m + fwd_x * fwd_m,
            snap.anchor_pos[2] + right_z * right_m + fwd_z * fwd_m,
        )
    };
    let vis_scale = (0.25 + 0.75 * (e / 0.22).clamp(0.0, 1.0)).clamp(0.25, 1.0);

    // 1. Australian Magpie Family (4 birds) on piecewise-linear dry-ground foraging waypoints
    let magpie_forage_burst = ((anim_s * 0.22).rem_euclid(1.0) < 0.68) || e < 0.92;
    let magpie_clip = if !is_dusk && magpie_forage_burst { "active" } else { "rest" };
    let magpie_base_r = 15.0 * (1.0 - e) + 3.2 * e;
    let magpie_base_f = 24.0 * (1.0 - e) + 8.2 * e;
    const MAGPIE_WAYPOINTS: [[f64; 2]; 4] = [[-1.2, -0.8], [1.1, -0.5], [0.9, 1.1], [-1.0, 0.9]];
    let magpie_specs = [
        (1.02_f64, -0.9, 0.4, 0.14, 0.0),
        (0.98_f64, 1.1, 0.9, 0.12, 1.4),
        (0.82_f64, 0.2, -0.7, 0.22, 2.3),
        (0.80_f64, 0.6, -0.4, 0.22, 2.7),
    ];
    let mut magpie_placements = Vec::with_capacity(4);
    for (i, &(role_s, or_m, of_m, rate, offset)) in magpie_specs.iter().enumerate() {
        let (lx, lz, vx, vz) = piecewise_waypoint_pos_vel(&MAGPIE_WAYPOINTS, anim_s * rate + offset);
        let (wx0, wz0) = to_world(magpie_base_r + or_m + lx, magpie_base_f + of_m + lz);
        let (wx, wz, gy) = dry_ground_spot(wx0, wz0, avoid_car, avoid_trailer, &sample_ground);
        let wvx = right_x * vx + fwd_x * vz;
        let wvz = right_z * vx + fwd_z * vz;
        let bird_yaw = wvx.atan2(wvz);
        let hop_phase = (anim_s * 0.55 + (i as f64) * 0.35).rem_euclid(1.0);
        let hop_y = if i >= 2 && e > 0.75 && hop_phase > 0.78 {
            let u = (hop_phase - 0.78) / 0.22;
            0.22 * (std::f64::consts::PI * u).sin()
        } else {
            0.0
        };
        let s = role_s * vis_scale;
        magpie_placements.push(Placement {
            id: format!("ambient-magpie-{i}"),
            translation: [wx, gy + hop_y, wz],
            rotation: quat_from_yaw_pitch(bird_yaw, 0.0),
            scale: [s, s, s],
        });
    }

    // 2. Grazing Eastern Grey Kangaroos (3 individuals): stance-locked pentapedal stepping
    let emerge_dur = snap.policy.emerge_duration_s.max(0.5);
    let raw_e = snap.encounter_emergence.clamp(0.0, 1.0);
    let settle = ((e - 0.99) / 0.01).clamp(0.0, 1.0);
    let graze_walk_frac = ((anim_s + 2.0) % 16.0) / 16.0;
    let graze_walking = e < 0.96 || graze_walk_frac < 0.34;
    let roo_graze_clip = if graze_walking { "walk" } else { "rest" };
    let walk_active_t = if graze_walking {
        ((anim_s + 2.0) / 16.0).floor() * (16.0 * 0.34) + (graze_walk_frac * 16.0).min(16.0 * 0.34)
    } else {
        ((anim_s + 2.0) / 16.0).floor() * (16.0 * 0.34) + (16.0 * 0.34)
    };
    let walk_cycles = walk_active_t / 1.333;
    let walk_idx = walk_cycles.floor();
    let walk_u = (((walk_cycles - walk_idx) - 0.25) / 0.43).clamp(0.0, 1.0);
    let walk_prog = walk_idx + smoothstep01(walk_u);
    let walk_delta_s = (walk_prog - walk_cycles) * 1.333;
    let e_walk_stepped = smoothstep01((raw_e * emerge_dur + walk_delta_s) / emerge_dur);
    let e_walk = e_walk_stepped * (1.0 - settle) + e * settle;
    let roo_graze_base_r = -18.0 * (1.0 - e_walk) - 4.8 * e_walk;
    let roo_graze_base_f = 30.0 * (1.0 - e_walk) + 13.5 * e_walk;

    const GRAZE_WAYPOINTS: [[f64; 2]; 4] = [[-0.85, -0.55], [0.80, -0.45], [0.75, 0.65], [-0.80, 0.60]];
    let graze_specs = [(1.10_f64, -1.8, 1.4, 0.08, 0.0), (0.96, 0.9, -0.4, 0.07, 1.5), (0.84, -0.3, 2.6, 0.09, 2.8)];
    let mut roo_graze_placements = Vec::with_capacity(3);
    for (i, &(role_s, or_m, of_m, rate, offset)) in graze_specs.iter().enumerate() {
        let (lx, lz, vx, vz) = piecewise_waypoint_pos_vel(&GRAZE_WAYPOINTS, walk_prog * rate + offset);
        let (wx0, wz0) = to_world(roo_graze_base_r + or_m + lx, roo_graze_base_f + of_m + lz);
        let (wx, wz, gy) = dry_ground_spot(wx0, wz0, avoid_car, avoid_trailer, &sample_ground);
        let wvx = right_x * vx + fwd_x * vz;
        let wvz = right_z * vx + fwd_z * vz;
        let s = role_s * vis_scale;
        roo_graze_placements.push(Placement {
            id: format!("ambient-roo-graze-{i}"),
            translation: [wx, gy, wz],
            rotation: quat_from_yaw_pitch(wvx.atan2(wvz), 0.0),
            scale: [s, s, s],
        });
    }

    // 3. Playful Young Kangaroos (2 individuals): stride-locked saltatorial hop arc on piecewise waypoints
    let play_cycle_frac = ((anim_s + 1.5) % 14.0) / 14.0;
    let play_hopping = e < 0.95 || play_cycle_frac < 0.58;
    let roo_play_clip = if play_hopping { "active" } else { "rest" };
    let active_time = if play_hopping {
        ((anim_s + 1.5) / 14.0).floor() * (14.0 * 0.58) + (play_cycle_frac * 14.0).min(14.0 * 0.58)
    } else {
        ((anim_s + 1.5) / 14.0).floor() * (14.0 * 0.58) + (14.0 * 0.58)
    };
    let hop_cycles = active_time / 0.667;
    let hop_idx = hop_cycles.floor();
    let hop_u = (((hop_cycles - hop_idx) - 0.36) / 0.60).clamp(0.0, 1.0);
    let step_prog = hop_idx + smoothstep01(hop_u);
    let hop_delta_s = (step_prog - hop_cycles) * 0.667;
    let e_hop_stepped = smoothstep01((raw_e * emerge_dur + hop_delta_s) / emerge_dur);
    let e_hop = e_hop_stepped * (1.0 - settle) + e * settle;
    let roo_play_base_r = -18.0 * (1.0 - e_hop) - 4.8 * e_hop;
    let roo_play_base_f = 30.0 * (1.0 - e_hop) + 13.5 * e_hop;

    let hopping_airborne = play_hopping && hop_u > 0.0 && hop_u < 1.0;
    let hop_y = if hopping_airborne { 0.65 * (std::f64::consts::PI * hop_u).sin() } else { 0.0 };
    let hop_pitch = if hopping_airborne { 0.16 * (std::f64::consts::PI * hop_u).cos() } else { 0.0 };

    const PLAY_WAYPOINTS: [[f64; 2]; 4] = [[-2.6, -1.8], [2.8, -1.4], [2.4, 2.0], [-2.5, 1.7]];
    let mut roo_play_placements = Vec::with_capacity(2);
    for i in 0..2 {
        let role_s = if i == 0 { 0.80 } else { 0.73 };
        let lag = if i == 0 { 0.0 } else { -0.35 };
        let (lx, lz, vx, vz) = piecewise_waypoint_pos_vel(&PLAY_WAYPOINTS, step_prog * 0.12 + lag);
        let (wx0, wz0) = to_world(roo_play_base_r + 2.4 + lx, roo_play_base_f - 1.4 + lz);
        let (wx, wz, gy) = dry_ground_spot(wx0, wz0, avoid_car, avoid_trailer, &sample_ground);
        let ryaw = if play_hopping {
            (right_x * vx + fwd_x * vz).atan2(right_z * vx + fwd_z * vz)
        } else {
            let base_ang = right_x.atan2(right_z);
            if i == 0 { base_ang } else { base_ang + std::f64::consts::PI }
        };
        let s = role_s * vis_scale;
        roo_play_placements.push(Placement {
            id: format!("ambient-roo-play-{i}"),
            translation: [wx, gy + hop_y, wz],
            rotation: quat_from_yaw_pitch(ryaw, hop_pitch),
            scale: [s, s, s],
        });
    }

    AmbientEncounterUpdate {
        active: true,
        magpie_placements,
        magpie_clip,
        roo_graze_placements,
        roo_graze_clip,
        roo_play_placements,
        roo_play_clip,
    }
}
