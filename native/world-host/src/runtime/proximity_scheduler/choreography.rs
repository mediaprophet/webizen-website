//! Emergent Idle Wildlife Choreography (Kangaroos & Australian Magpie Family).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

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

/// Find dry grassland near `(wx, wz)` so emergent wildlife never stands in creek water
/// (`y < 0.78 m`) or overlaps the parked vehicle/camperrig `(avoid_pos, avoid_r)`.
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
        // Search 8 compass directions upslope for dry grassland above creek level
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
        let hidden_y = snap.anchor_pos[1] - 45.0;
        let stowed = |prefix: &str, count: usize| -> Vec<Placement> {
            (0..count)
                .map(|i| Placement {
                    id: format!("{prefix}-{i}"),
                    translation: [snap.anchor_pos[0], hidden_y, snap.anchor_pos[2]],
                    rotation: [0.0, 0.0, 0.0, 1.0],
                    scale: [0.001, 0.001, 0.001],
                })
                .collect()
        };
        return AmbientEncounterUpdate {
            active: false,
            magpie_placements: stowed("ambient-magpie", 4),
            magpie_clip: "rest",
            roo_graze_placements: stowed("ambient-roo-graze", 3),
            roo_graze_clip: "rest",
            roo_play_placements: stowed("ambient-roo-play", 2),
            roo_play_clip: "rest",
        };
    }

    // Forward & right basis vectors from the camera yaw where the visitor paused:
    // In Webizen's camera convention, look forward horizontal direction is `(-sin(yaw), -cos(yaw))`
    // or let's place wildlife in the forward clearing around anchor_pos using standard camera forward!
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

    // Scale gently ramps from 0.25 at bushline edge (e=0) to full 1.0 by e=0.22 so emergence looks natural
    let vis_scale = (0.25 + 0.75 * (e / 0.22).clamp(0.0, 1.0)).clamp(0.25, 1.0);

    // 1. Australian Magpie Family (4 birds: 2 parents @ 1.0x + 2 playful juveniles @ 0.82x)
    //    Walk/flutter in from (+15 m right, +24 m fwd) to (+3.2 m right, +8.2 m fwd)
    let magpie_forage_burst = ((anim_s * 0.22).sin() > -0.25) || e < 0.92;
    let magpie_clip = if !is_dusk && magpie_forage_burst {
        "active"
    } else {
        "rest"
    };
    let magpie_base_r = 15.0 * (1.0 - e) + 3.2 * e;
    let magpie_base_f = 24.0 * (1.0 - e) + 8.2 * e;
    let mut magpie_placements = Vec::with_capacity(4);
    let magpie_specs = [
        // (role_scale, offset_r, offset_f, orbit_rx, orbit_rz, speed, phase)
        (1.02_f64, -0.9, 0.4, 1.35, 1.05, 0.52, 0.0),   // Adult male parent foraging
        (0.98_f64, 1.1, 0.9, 1.25, 0.95, -0.46, 1.7),   // Adult female parent foraging/carolling
        (0.82_f64, 0.2, -0.7, 1.75, 1.20, 0.95, 0.6),   // Juvenile #1 playful figure-eight chase
        (0.80_f64, 0.6, -0.4, 1.75, 1.20, 0.95, 0.15),  // Juvenile #2 playfully chasing #1!
    ];
    for (i, &(role_s, or_m, of_m, rx, rz, omega, ph)) in magpie_specs.iter().enumerate() {
        let t = anim_s * omega + ph;
        // Juveniles (i >= 2) weave a playful Lissajous figure-eight; parents walk calm foraging arcs
        let (local_dx, local_dz, vel_x, vel_z) = if i >= 2 {
            (
                rx * t.sin(),
                rz * (2.0 * t).sin() * 0.55,
                rx * omega * t.cos(),
                rz * 1.1 * omega * (2.0 * t).cos(),
            )
        } else {
            (
                rx * t.cos(),
                rz * t.sin(),
                -rx * omega * t.sin(),
                rz * omega * t.cos(),
            )
        };
        let (wx0, wz0) =
            to_world(magpie_base_r + or_m + local_dx, magpie_base_f + of_m + local_dz);
        let (wx, wz, gy) = dry_ground_spot(wx0, wz0, avoid_car, avoid_trailer, &sample_ground);
        let world_vx = right_x * vel_x + fwd_x * vel_z;
        let world_vz = right_z * vel_x + fwd_z * vel_z;
        let bird_yaw = world_vx.atan2(world_vz);
        // Playful tiny flutter hop for juveniles every ~3.4 s when fully emerged
        let hop_y = if i >= 2 && e > 0.75 {
            ((anim_s * 1.85 + (i as f64) * 1.1).sin() - 0.72).max(0.0) * 0.85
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

    // 2. Grazing Eastern Grey Kangaroos (3 individuals: boomer 1.10x, doe 0.96x, yearling 0.85x)
    //    Emerge via slow 5-legged pentapedal walk ("walk", 1.333 s tripod-vault) from (-18 m, +30 m)
    //    to (-4.8 m, +13.5 m), then alternate calm stationary tripod grazing ("rest") with slow pentapedal steps!
    let emerge_dur = snap.policy.emerge_duration_s.max(0.5);
    let raw_e = snap.encounter_emergence.clamp(0.0, 1.0);
    let settle = ((e - 0.99) / 0.01).clamp(0.0, 1.0);

    let graze_walk_frac = ((anim_s + 2.0) % 16.0) / 16.0;
    let graze_walking = e < 0.96 || graze_walk_frac < 0.34;
    let roo_graze_clip = if graze_walking { "walk" } else { "rest" };
    // Sync pentapedal forward step to the Ca3-Ca13 tripod-vault window (Frames 11-28 = frac 0.25..0.68)
    let walk_active_t = if graze_walking {
        ((anim_s + 2.0) / 16.0).floor() * (16.0 * 0.34) + (graze_walk_frac * 16.0).min(16.0 * 0.34)
    } else {
        ((anim_s + 2.0) / 16.0).floor() * (16.0 * 0.34) + (16.0 * 0.34)
    };
    let walk_cycles = walk_active_t / 1.333;
    let walk_idx = walk_cycles.floor();
    let walk_u = (((walk_cycles - walk_idx) - 0.25) / 0.43).clamp(0.0, 1.0);
    let walk_prog = walk_idx + smoothstep01(walk_u);
    // Step-lock emergence to the pentapedal tripod-vault window so grazing kangaroos stay planted during stance
    let walk_delta_s = (walk_prog - walk_cycles) * 1.333;
    let e_walk_stepped = smoothstep01((raw_e * emerge_dur + walk_delta_s) / emerge_dur);
    let e_walk = e_walk_stepped * (1.0 - settle) + e * settle;
    let roo_graze_base_r = -18.0 * (1.0 - e_walk) - 4.8 * e_walk;
    let roo_graze_base_f = 30.0 * (1.0 - e_walk) + 13.5 * e_walk;

    let mut roo_graze_placements = Vec::with_capacity(3);
    let graze_specs = [
        (1.10_f64, -1.8, 1.4, 0.9, 0.22, 0.0),  // Adult male boomer
        (0.96_f64, 0.9, -0.4, 0.8, -0.20, 2.1), // Adult female doe
        (0.84_f64, -0.3, 2.6, 0.7, 0.25, 4.0),  // Grazing yearling
    ];
    for (i, &(role_s, or_m, of_m, wander_r, omega, ph)) in graze_specs.iter().enumerate() {
        let t = walk_prog * omega + ph;
        let lx = wander_r * t.cos();
        let lz = wander_r * 0.7 * t.sin();
        let (wx0, wz0) = to_world(roo_graze_base_r + or_m + lx, roo_graze_base_f + of_m + lz);
        let (wx, wz, gy) = dry_ground_spot(wx0, wz0, avoid_car, avoid_trailer, &sample_ground);
        let vx = -wander_r * omega * t.sin();
        let vz = wander_r * 0.7 * omega * t.cos();
        let wvx = right_x * vx + fwd_x * vz;
        let wvz = right_z * vx + fwd_z * vz;
        let ryaw = wvx.atan2(wvz);
        let s = role_s * vis_scale;
        roo_graze_placements.push(Placement {
            id: format!("ambient-roo-graze-{i}"),
            translation: [wx, gy, wz],
            rotation: quat_from_yaw_pitch(ryaw, 0.0),
            scale: [s, s, s],
        });
    }

    // 3. Playful Young Kangaroos (2 joeys/sub-adults @ 0.80x & 0.73x)
    //    Bound in and alternate playful chasing loops ("active") with nose-to-nose pauses ("rest")!
    let play_cycle_frac = ((anim_s + 1.5) % 14.0) / 14.0;
    let play_hopping = e < 0.95 || play_cycle_frac < 0.58;
    let roo_play_clip = if play_hopping { "active" } else { "rest" };
    // Smooth saltatorial step synced to 20-frame @ 30 fps (0.667 s) hop clip (Takeoff 0.36 -> Landing 0.96)
    let active_time = if play_hopping {
        ((anim_s + 1.5) / 14.0).floor() * (14.0 * 0.58)
            + (play_cycle_frac * 14.0).min(14.0 * 0.58)
    } else {
        ((anim_s + 1.5) / 14.0).floor() * (14.0 * 0.58) + (14.0 * 0.58)
    };
    let hop_cycles = active_time / 0.667;
    let hop_idx = hop_cycles.floor();
    let hop_u = (((hop_cycles - hop_idx) - 0.36) / 0.60).clamp(0.0, 1.0);
    let step_prog = hop_idx + smoothstep01(hop_u);
    // Step-lock emergence to the airborne saltatorial hop window so bounding kangaroos stay planted during stance
    let hop_delta_s = (step_prog - hop_cycles) * 0.667;
    let e_hop_stepped = smoothstep01((raw_e * emerge_dur + hop_delta_s) / emerge_dur);
    let e_hop = e_hop_stepped * (1.0 - settle) + e * settle;
    let roo_play_base_r = -18.0 * (1.0 - e_hop) - 4.8 * e_hop;
    let roo_play_base_f = 30.0 * (1.0 - e_hop) + 13.5 * e_hop;

    let hopping_airborne = play_hopping && hop_u > 0.0 && hop_u < 1.0;
    let hop_y = if hopping_airborne {
        0.65 * (std::f64::consts::PI * hop_u).sin()
    } else {
        0.0
    };
    let hop_pitch = if hopping_airborne {
        0.16 * (std::f64::consts::PI * hop_u).cos()
    } else {
        0.0
    };

    let mut roo_play_placements = Vec::with_capacity(2);
    for i in 0..2 {
        let role_s = if i == 0 { 0.80 } else { 0.73 };
        let lag = if i == 0 { 0.0 } else { -0.42 };
        let theta = step_prog * 0.34 + lag;
        let rx = 3.2;
        let rz = 2.3;
        let (wx0, wz0) = to_world(
            roo_play_base_r + 2.4 + rx * theta.cos(),
            roo_play_base_f - 1.4 + rz * theta.sin(),
        );
        let (wx, wz, gy) = dry_ground_spot(wx0, wz0, avoid_car, avoid_trailer, &sample_ground);
        let ryaw = if play_hopping {
            let lv_x = -rx * theta.sin();
            let lv_z = rz * theta.cos();
            let wvx = right_x * lv_x + fwd_x * lv_z;
            let wvz = right_z * lv_x + fwd_z * lv_z;
            wvx.atan2(wvz)
        } else {
            // During rest pauses, face each other nose-to-nose playfully!
            let base_ang = (right_x).atan2(right_z);
            if i == 0 {
                base_ang
            } else {
                base_ang + std::f64::consts::PI
            }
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
