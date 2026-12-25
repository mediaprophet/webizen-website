//! Drive region install, quaternion math, live ground sampling, camp obstacle clamping, and weather parsing.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(crate) fn install_drive_region(state: &Shared, region: Rc<super::super::drive_region::DriveRegion>) {
    // Harvest solid placed structures/trees/boulders from `scene.assets` so vehicles in
    // GIS `DriveRegion` places collide realistically instead of ghosting through props (`ANIM-07`).
    let scene_obstacles: Vec<CircleObstacle> = state
        .try_borrow()
        .map(|w| {
            let mut extra = Vec::new();
            for asset in &w.scene.assets {
                let id_l = asset.id.to_ascii_lowercase();
                if id_l.contains("terrain")
                    || id_l.contains("road")
                    || id_l.contains("grass")
                    || id_l.contains("herb")
                    || id_l.contains("fern")
                    || id_l.contains("explorer")
                    || id_l.contains("passat")
                    || id_l.contains("jayco")
                    || id_l.contains("wheel")
                {
                    continue;
                }
                let radius = if id_l.contains("building")
                    || id_l.contains("shed")
                    || id_l.contains("shelter")
                    || id_l.contains("cabin")
                    || id_l.contains("pavilion")
                {
                    2.4
                } else if id_l.contains("tent")
                    || id_l.contains("table")
                    || id_l.contains("boulder")
                    || id_l.contains("eucalyptus")
                    || id_l.contains("casuarina")
                {
                    0.85
                } else {
                    continue;
                };
                for p in asset.placements.iter().take(64) {
                    if !super::super::instances::is_stowed_scale(p.scale) {
                        extra.push(CircleObstacle {
                            x: p.translation[0],
                            z: p.translation[2],
                            radius,
                            label: "drive-region-prop",
                        });
                    }
                }
            }
            extra
        })
        .unwrap_or_default();

    let rig = PLAY_BRIDGE.with(|bridge| {
        let mut bridge = bridge.borrow_mut();
        bridge.vehicle = region.spawn();
        bridge.vehicle.active = false; // Start focused on the human character on foot, not inside the car
        ensure_parked_trailer_clearance(&mut bridge.vehicle);
        bridge.last_scene_asset_count = 0;
        bridge.last_camp_deployed = bridge.vehicle.camp_deployed;
        bridge.camp_deploy_t = if bridge.vehicle.camp_deployed { 1.0 } else { 0.0 };
        let rig = bridge.vehicle.clone();
        bridge.vehicle_camera.snap_to_rig(&rig);
        bridge.drive_region = Some(region);
        let mut obs = default_corridor_obstacles();
        obs.extend(scene_obstacles);
        bridge.vehicle_obstacles = obs;
        rig
    });
    {
        let mut w = state.borrow_mut();
        // Position the playable Male/Female Explorer right beside the driver-side door of the parked Passat
        // in 3rd-person WalkExplore mode so the human character is the primary interactive focus on boot!
        let right_x = rig.yaw.cos();
        let right_z = -rig.yaw.sin();
        let start_x = rig.x + right_x * 2.15;
        let start_z = rig.z + right_z * 2.15;
        let start_y = drive_region_terrain_at(start_x, start_z)
            .map(|(h, ..)| h)
            .unwrap_or(rig.y);
        let _ = apply_vehicle_scene_placements(&mut w, &rig);
        super::super::locomotion::place_walker_at(
            &mut w,
            start_x,
            start_y,
            start_z,
            rig.yaw as f32,
            true,
        );
        let _ = apply_player_explorer_placement(&mut w, &rig, 0.0);
        let _ = apply_wildlife_scene_placements(&mut w, &rig, 0.0);
        flush_resident_instances(&mut w);
        text(
            "native-world-status",
            "On foot as Explorer. WASD walk, Shift run, E interact, Q wave, V 1st/3rd person — press F or click Car to drive.",
        );
    }
    publish_vehicle_state(&rig);
}

pub(super) fn quat_rotate(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let tx = 2.0 * (q[1] * v[2] - q[2] * v[1]);
    let ty = 2.0 * (q[2] * v[0] - q[0] * v[2]);
    let tz = 2.0 * (q[0] * v[1] - q[1] * v[0]);
    [
        v[0] + q[3] * tx + (q[1] * tz - q[2] * ty),
        v[1] + q[3] * ty + (q[2] * tx - q[0] * tz),
        v[2] + q[3] * tz + (q[0] * ty - q[1] * tx),
    ]
}

pub(super) fn baked_mesh_placement_3d(
    baked_origin: [f64; 3],
    baked_yaw_rad: f64,
    target_pos: [f64; 3],
    target_yaw_rad: f64,
    pitch_rad: f64,
    roll_rad: f64,
    scale: [f64; 3],
) -> ([f64; 3], [f64; 4], [f64; 3]) {
    // 1. Straighten baked mesh (-baked_yaw) -> local +Z forward, +X left
    // 2. Apply terrain pitch & roll in local vehicle frame
    // 3. Rotate to world heading (target_yaw + PI aligns +Z to forward_xz = (-sin, -cos))
    let q_unbake = [0.0, (-baked_yaw_rad * 0.5).sin(), 0.0, (-baked_yaw_rad * 0.5).cos()];
    let q_tilt = quat_yaw_pitch_roll(target_yaw_rad + std::f64::consts::PI, pitch_rad, roll_rad);
    let q_raw = quat_mul(q_tilt, q_unbake);
    let n = (q_raw[0] * q_raw[0] + q_raw[1] * q_raw[1] + q_raw[2] * q_raw[2] + q_raw[3] * q_raw[3]).sqrt();
    let q = if n > 1e-12 {
        [q_raw[0] / n, q_raw[1] / n, q_raw[2] / n, q_raw[3] / n]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    };
    let scaled_origin = [
        baked_origin[0] * scale[0],
        baked_origin[1] * scale[1],
        baked_origin[2] * scale[2],
    ];
    let rot_origin = quat_rotate(q, scaled_origin);
    let translation = [
        target_pos[0] - rot_origin[0],
        target_pos[1] - rot_origin[1],
        target_pos[2] - rot_origin[2],
    ];
    (translation, q, scale)
}

pub(crate) fn live_ground_at(
    x: f64,
    z: f64,
    region: Option<&super::super::drive_region::DriveRegion>,
) -> f64 {
    if let Some(r) = region {
        let h = super::super::sample_active_terrain_height(x, z).unwrap_or_else(|| r.height(x, z));
        return super::super::locomotion::safe_walk_ground_height(x, z, h);
    }
    // Primary Cotter catchment 4-stratum `PlenumWorld` `.m64` + `1834..2050` road-cut rewind (`WP-39`).
    if let Some(s) = super::super::plenum_world::sample_live_plenum_ground(x, z) {
        return super::super::locomotion::safe_walk_ground_height(x, z, s.effective_elevation_m);
    }
    let fallback_h = if let Some(h) = super::super::sample_active_terrain_height(x, z) {
        h
    } else if x.abs() <= 300.0 && z.abs() <= 300.0 {
        super::super::locomotion::catchment_height_at(x, z)
    } else {
        corridor_height_at(x, z)
    };
    let s = super::super::plenum_world::sample_live_plenum_with_fallback(x, z, fallback_h);
    super::super::locomotion::safe_walk_ground_height(x, z, s.effective_elevation_m)
}

pub(super) fn sample_footprint_plane(
    cx: f64,
    cz: f64,
    yaw_rad: f64,
    half_wheelbase: f64,
    half_track: f64,
    fallback_y: f64,
    region: Option<&super::super::drive_region::DriveRegion>,
) -> (f64, f64, f64) {
    let height = |x: f64, z: f64| -> f64 {
        if let Some(r) = region {
            r.height(x, z)
        } else {
            live_ground_at(x, z, None)
        }
    };
    let (avg_y, pitch, roll) = super::super::locomotion::sample_contact_plane(
        cx,
        cz,
        yaw_rad,
        half_wheelbase,
        half_track,
        height,
    );
    if avg_y.is_finite() {
        (avg_y, pitch, roll)
    } else {
        (fallback_y, 0.0, 0.0)
    }
}

pub(super) fn quat_mul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

pub(super) fn quat_yaw_pitch_roll(yaw: f64, pitch: f64, roll: f64) -> [f64; 4] {
    let qy = [0.0, (yaw * 0.5).sin(), 0.0, (yaw * 0.5).cos()];
    let qp = [(pitch * 0.5).sin(), 0.0, 0.0, (pitch * 0.5).cos()];
    let qr = [0.0, 0.0, (roll * 0.5).sin(), (roll * 0.5).cos()];
    let q = quat_mul(quat_mul(qy, qp), qr);
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if n > 1e-12 {
        [q[0] / n, q[1] / n, q[2] / n, q[3] / n]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

pub(super) fn avoid_vehicle_xz(x: f64, z: f64, rig: &VehicleRig, min_clear_m: f64) -> (f64, f64) {
    let mut ox = x;
    let mut oz = z;
    for &(vx, vz) in &[(rig.x, rig.z), (rig.trailer.x, rig.trailer.z)] {
        let dx = ox - vx;
        let dz = oz - vz;
        let dist_sq = dx * dx + dz * dz;
        if dist_sq < min_clear_m * min_clear_m {
            let dist = dist_sq.sqrt().max(0.01);
            let push = min_clear_m - dist;
            ox += (dx / dist) * push;
            oz += (dz / dist) * push;
        }
    }
    (ox, oz)
}

pub(super) fn push_outside_circle(ox: &mut f64, oz: &mut f64, cx: f64, cz: f64, min_dist: f64) {
    let dx = *ox - cx;
    let dz = *oz - cz;
    let dist_sq = dx * dx + dz * dz;
    if dist_sq < min_dist * min_dist {
        let (nx, nz, dist) = if dist_sq > 1e-8 {
            let d = dist_sq.sqrt();
            (dx / d, dz / d, d)
        } else {
            (1.0, 0.0, 0.0)
        };
        let push = min_dist - dist;
        *ox += nx * push;
        *oz += nz * push;
    }
}

pub(super) fn push_outside_obb(
    ox: &mut f64,
    oz: &mut f64,
    cx: f64,
    cz: f64,
    yaw: f64,
    half_w: f64,
    half_l: f64,
    radius: f64,
) {
    let fwd_x = -yaw.sin();
    let fwd_z = -yaw.cos();
    let right_x = yaw.cos();
    let right_z = -yaw.sin();
    let dx = *ox - cx;
    let dz = *oz - cz;
    let local_r = dx * right_x + dz * right_z;
    let local_f = dx * fwd_x + dz * fwd_z;
    let ex = half_w + radius;
    let ez = half_l + radius;
    if local_r.abs() < ex && local_f.abs() < ez {
        let pen_r = ex - local_r.abs();
        let pen_f = ez - local_f.abs();
        if pen_r <= pen_f {
            let nr = if local_r >= 0.0 { ex } else { -ex };
            *ox = cx + right_x * nr + fwd_x * local_f;
            *oz = cz + right_z * nr + fwd_z * local_f;
        } else {
            let nf = if local_f >= 0.0 { ez } else { -ez };
            *ox = cx + right_x * local_r + fwd_x * nf;
            *oz = cz + right_z * local_r + fwd_z * nf;
        }
    }
}

pub(super) fn clamp_outside_camp_obstacles_with_rig(
    x: f64,
    z: f64,
    radius: f64,
    rig: &VehicleRig,
    include_car: bool,
    include_trailer: bool,
    is_field_studio: bool,
) -> (f64, f64) {
    let mut ox = x;
    let mut oz = z;
    if is_field_studio {
        // Field Studio camp desk/chair and deployed solar arrays (2D solid footprints).
        const CAMP_PROPS: [(f64, f64, f64); 4] = [
            (-19.35, 27.12, 1.15), // Field Studio camp desk & chair
            (-17.40, 32.70, 1.45), // Solar array two
            (-22.50, 33.10, 1.55), // Solar array three A
            (-19.80, 33.10, 1.55), // Solar array three B
        ];
        for &(cx, cz, cr) in &CAMP_PROPS {
            push_outside_circle(&mut ox, &mut oz, cx, cz, cr + radius);
        }
    }
    if include_trailer && rig.trailer_present {
        push_outside_obb(
            &mut ox,
            &mut oz,
            rig.trailer.x,
            rig.trailer.z,
            rig.trailer.yaw,
            1.15,
            2.15,
            radius,
        );
    }
    if include_car {
        push_outside_obb(
            &mut ox,
            &mut oz,
            rig.x,
            rig.z,
            rig.yaw,
            0.96,
            2.40,
            radius,
        );
    }
    (ox, oz)
}

#[allow(dead_code)]
pub(super) fn clamp_outside_camp_obstacles(x: f64, z: f64, radius: f64) -> (f64, f64) {
    PLAY_BRIDGE.with(|b| {
        let Ok(br) = b.try_borrow() else {
            return (x, z);
        };
        clamp_outside_camp_obstacles_with_rig(
            x,
            z,
            radius,
            &br.vehicle,
            !br.vehicle.active,
            !br.vehicle.active || !br.vehicle.trailer.hitch_attached,
            br.drive_region.is_none(),
        )
    })
}

pub(super) fn parse_weather_regime(raw: &str) -> Option<super::super::celestial_sky::WeatherRegime> {
    use super::super::celestial_sky::WeatherRegime;
    match raw.trim().to_ascii_lowercase().as_str() {
        "clear" | "clear-cirrus" | "clear_cirrus" | "clearcirrus" | "cirrus" | "sunny" => {
            Some(WeatherRegime::ClearCirrus)
        }
        "cumulus" | "fair" | "fair-cumulus" | "fair_cumulus" | "faircumulus" => {
            Some(WeatherRegime::FairCumulus)
        }
        "overcast" | "stratus" | "overcast-stratus" | "overcast_stratus" | "overcaststratus"
        | "cloudy" => Some(WeatherRegime::OvercastStratus),
        "rain" | "squall" | "squall-rain" | "squall_rain" | "squallrain" | "rain-squall"
        | "rain_squall" => Some(WeatherRegime::SquallRain),
        "thunderstorm" | "storm" | "lightning" | "supercell" => Some(WeatherRegime::Thunderstorm),
        _ => None,
    }
}

pub(super) fn weather_regime_sky_params(
    regime: super::super::celestial_sky::WeatherRegime,
) -> (u32, [f64; 4], f32) {
    use super::super::celestial_sky::WeatherRegime;
    match regime {
        WeatherRegime::ClearCirrus => (0, [0.38, 0.62, 0.88, 1.0], 0.10),
        WeatherRegime::FairCumulus => (1, [0.42, 0.60, 0.80, 1.0], 0.00),
        WeatherRegime::OvercastStratus => (2, [0.44, 0.49, 0.54, 1.0], -0.22),
        WeatherRegime::SquallRain => (3, [0.28, 0.34, 0.40, 1.0], -0.42),
        WeatherRegime::Thunderstorm => (3, [0.18, 0.22, 0.29, 1.0], -0.58),
    }
}
