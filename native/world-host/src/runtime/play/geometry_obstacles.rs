// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Drive region install, quaternion math, live ground sampling, `QuadBvh64` 3D collision bridge,
//! and weather regime parsing (retiring legacy 2D English-substring cylinders per `REQ-SIM-01`).

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(crate) fn install_drive_region(state: &Shared, region: Rc<super::super::drive_region::DriveRegion>) {
    if let Ok(w) = state.try_borrow() {
        sync_dynamic_obstacles_from_scene(&w.scene.assets);
    }

    let rig = PLAY_BRIDGE.with(|bridge| {
        let mut bridge = bridge.borrow_mut();
        bridge.vehicle = region.spawn();
        bridge.vehicle.active = false;
        ensure_parked_trailer_clearance(&mut bridge.vehicle);
        bridge.last_scene_asset_count = 0;
        bridge.last_camp_deployed = bridge.vehicle.camp_deployed;
        bridge.camp_deploy_t = if bridge.vehicle.camp_deployed { 1.0 } else { 0.0 };
        let rig = bridge.vehicle.clone();
        bridge.vehicle_camera.snap_to_rig(&rig);
        bridge.drive_region = Some(region);
        bridge.vehicle_obstacles.clear();
        rig
    });
    super::vehicles::sync_controller_from_rig(&rig);
    {
        let mut w = state.borrow_mut();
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
            "On foot as Explorer. WASD walk, Shift run, E interact, Z wave, V 1st/3rd person — press F or click Car to drive.",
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
    let q_unbake = [
        0.0,
        (-baked_yaw_rad * 0.5).sin(),
        0.0,
        (-baked_yaw_rad * 0.5).cos(),
    ];
    let q_tilt = quat_yaw_pitch_roll(target_yaw_rad + std::f64::consts::PI, pitch_rad, roll_rad);
    let q_raw = quat_mul(q_tilt, q_unbake);
    let n = (q_raw[0] * q_raw[0]
        + q_raw[1] * q_raw[1]
        + q_raw[2] * q_raw[2]
        + q_raw[3] * q_raw[3])
        .sqrt();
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
    if let Some(s) = super::super::plenum_world::sample_live_plenum_ground(x, z) {
        return super::super::locomotion::safe_walk_ground_height(x, z, s.effective_elevation_m);
    }
    let fallback_h = super::super::sample_active_terrain_height(x, z)
        .unwrap_or_else(|| crate::runtime::locomotion::terrain_height_at(x, z));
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

/// Real 3D `etalon-sim` `QuadBvh64` + `dynamic_bvh` vehicle/trailer collide-and-slide
/// preserving tangential velocity and persistent step-up (zero legacy cylinder/fallback duplication).
#[allow(clippy::too_many_arguments)]
pub(super) fn slide_outside_dynamic_obstacles(
    x: f64,
    y: f64,
    z: f64,
    vx: f64,
    vz: f64,
    radius: f64,
    body_height: f64,
    rig: &VehicleRig,
    _obstacles: &[CircleObstacle],
    include_car: bool,
    include_trailer: bool,
    max_step_up_m: f64,
) -> webizen_kinematics::collision_slide::SlideResult {
    use etalon_sim::ColliderShape3D;

    // Use caller-supplied velocity directly — NEVER re-borrow `locomotion::ENGINE` here because
    // callers such as `ewm_tick.rs` invoke `slide_outside_dynamic_obstacles` inside `with_core_mut`.
    let (eff_vx, eff_vz) = (vx, vz);

    let mut hulls: Vec<(ColliderShape3D, [f32; 3], [f32; 4])> = Vec::with_capacity(4);
    if include_trailer && rig.trailer_present {
        let (sy, cy) = (0.5 * rig.trailer.yaw as f32).sin_cos();
        hulls.push((
            ColliderShape3D::Cuboid {
                half_extents: [1.05, 1.10, 2.15],
            },
            [rig.trailer.x as f32, rig.trailer.y as f32 + 1.0, rig.trailer.z as f32],
            [cy, 0.0, sy, 0.0],
        ));
    }
    if include_car {
        let (sy, cy) = (0.5 * rig.yaw as f32).sin_cos();
        hulls.push((
            ColliderShape3D::Cuboid {
                half_extents: [0.92, 0.78, 2.38],
            },
            [rig.x as f32, rig.y as f32 + 0.78, rig.z as f32],
            [cy, 0.0, sy, 0.0],
        ));
    }
    let (bvh_pos, bvh_vel, bvh_hits, bvh_stepped) =
        super::physics::with_world_physics_mut(|phys| {
            phys.resolve_body_slide_3d(
                [x, y, z],
                [eff_vx, eff_vz],
                radius as f32,
                body_height as f32,
                max_step_up_m as f32,
                &hulls,
            )
        });

    webizen_kinematics::collision_slide::SlideResult {
        x: bvh_pos[0],
        y: bvh_pos[1],
        z: bvh_pos[2],
        vx: bvh_vel[0],
        vz: bvh_vel[1],
        stepped_up: bvh_stepped,
        hit_count: bvh_hits.min(u32::from(u8::MAX)) as u8,
        last_normal_xz: [0.0, 0.0],
    }
}

thread_local! {
    static LAST_OBSTACLE_SYNC_SIG: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static LAST_PATCH_CENTER_CELL: std::cell::Cell<(i32, i32)> = const { std::cell::Cell::new((i32::MAX, i32::MAX)) };
    static LAST_RESIDENT_10D_LEN: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Decodes newly-mounted lightweight resident `.10d` asset meshes into `QuadBvh64` via
/// `register_10d_collider_mesh` -> `append_decoded_10d_mesh` (`Wave 4 MAJOR #1`).
#[cfg(target_arch = "wasm32")]
pub(super) fn cook_resident_10d_colliders(w: &World) {
    let Some(arr) = w.resident_js_assets.as_ref() else {
        return;
    };
    let len = arr.length();
    if LAST_RESIDENT_10D_LEN.with(|c| c.get() == len) {
        return;
    }
    for idx in 0..len {
        let item = arr.get(idx);
        let Some(id) = js_sys::Reflect::get(&item, &"id".into())
            .ok()
            .and_then(|v| v.as_string())
        else {
            continue;
        };
        if id == "habitat-terrain"
            || id.starts_with("catchment-600m-")
            || id.starts_with("regional-terrain-")
            || id.starts_with("regional-water-")
            || id.starts_with("car-passat-b7--")
            || id.starts_with("era-vehicle-")
            || id.starts_with("player-explorer-")
        {
            continue;
        }
        let Some(p0) = w
            .scene
            .assets
            .iter()
            .find(|a| a.id == id)
            .and_then(|a| a.placements.first())
            .filter(|p| !super::super::instances::is_stowed_scale(p.scale))
        else {
            continue;
        };
        let Ok(bytes_val) = js_sys::Reflect::get(&item, &"bytes".into()) else {
            continue;
        };
        let Ok(u8_arr) = bytes_val.dyn_into::<js_sys::Uint8Array>() else {
            continue;
        };
        if u8_arr.length() < 64 || u8_arr.length() > 384 * 1024 {
            continue;
        }
        let raw = u8_arr.to_vec();
        let _ = super::physics::with_world_physics_mut(|phys| {
            phys.register_10d_collider_mesh(&id, &raw, p0.translation, p0.rotation, p0.scale)
        });
    }
    LAST_RESIDENT_10D_LEN.with(|c| c.set(len));
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn cook_resident_10d_colliders(_w: &World) {}

/// Builds 3D `QuadBvh64` static colliders and `OwnedNavMesh3D` centered on the active walker/player
/// (rebuilding when assets change or player moves `> 12 m`) and cooks registered `.10d` triangles.
pub(super) fn sync_dynamic_obstacles_from_scene(assets: &[Asset]) {
    let (center_xz, region_opt) = PLAY_BRIDGE.with(|b| {
        let Ok(br) = b.try_borrow() else {
            return ([-22.0_f32, 28.0_f32], None);
        };
        let c = if br.vehicle.active {
            [br.vehicle.x as f32, br.vehicle.z as f32]
        } else {
            let (wp, ..) = super::super::locomotion::walker_pose();
            [wp[0] as f32, wp[2] as f32]
        };
        (c, br.drive_region.clone())
    });
    let cell = ((center_xz[0] / 12.0).floor() as i32, (center_xz[1] / 12.0).floor() as i32);

    let mut sig: u64 = (assets.len() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    for a in assets {
        sig ^= (a.placements.len() as u64).rotate_left(7);
        sig = sig.wrapping_mul(0x0100_0000_01b3);
    }
    let unchanged = LAST_OBSTACLE_SYNC_SIG.with(|c| c.get() == sig)
        && LAST_PATCH_CENTER_CELL.with(|c| c.get() == cell);
    if unchanged {
        return;
    }

    let mut boxes: Vec<super::physics::OrientedBoxCollider> = Vec::new();
    for asset in assets {
        if asset.placements.is_empty()
            || asset.id == "habitat-terrain"
            || asset.id.starts_with("catchment-600m-")
            || asset.id.starts_with("regional-terrain-")
            || asset.id.starts_with("regional-water-")
            || asset.id.starts_with("regional-biome-scatter")
            || asset.id.starts_with("car-passat-b7--")
            || asset.id.starts_with("era-vehicle-")
            || matches!(asset.id.as_str(), "vintage-windup-camper-1980s" | "jayco-1980s-vintage-camper")
            || asset.id.starts_with("player-explorer-")
        {
            continue;
        }
        for p in asset.placements.iter().take(64) {
            if super::super::instances::is_stowed_scale(p.scale) {
                continue;
            }
            let dx = (p.translation[0] as f32) - center_xz[0];
            let dz = (p.translation[2] as f32) - center_xz[1];
            if dx * dx + dz * dz > 64.0 * 64.0 {
                continue;
            }
            let sx = p.scale[0].abs().clamp(0.25, 4.0) as f32;
            let sy = p.scale[1].abs().clamp(0.25, 6.0) as f32;
            let sz = p.scale[2].abs().clamp(0.25, 4.0) as f32;
            let half = [0.42 * sx, 0.90 * sy, 0.42 * sz];
            boxes.push(super::physics::OrientedBoxCollider {
                center: [
                    p.translation[0] as f32,
                    p.translation[1] as f32 + half[1],
                    p.translation[2] as f32,
                ],
                half_extents: half,
                rotation_xyzw: [
                    p.rotation[0] as f32,
                    p.rotation[1] as f32,
                    p.rotation[2] as f32,
                    p.rotation[3] as f32,
                ],
            });
        }
    }

    super::physics::with_world_physics_mut(|phys| {
        phys.rebuild_from_boxes_and_terrain(
            center_xz,
            48.0,
            &boxes,
            |gx, gz| live_ground_at(gx as f64, gz as f64, region_opt.as_deref()) as f32,
            sig,
        );
    });
    #[cfg(target_arch = "wasm32")]
    super::physics::publish_physics_telemetry();
    LAST_OBSTACLE_SYNC_SIG.with(|c| c.set(sig));
    LAST_PATCH_CENTER_CELL.with(|c| c.set(cell));
}

pub(super) fn clamp_outside_camp_obstacles(x: f64, z: f64, radius: f64) -> (f64, f64) {
    PLAY_BRIDGE.with(|b| {
        let Ok(br) = b.try_borrow() else {
            return (x, z);
        };
        let res = slide_outside_dynamic_obstacles(
            x,
            br.vehicle.y,
            z,
            0.0,
            0.0,
            radius,
            1.75,
            &br.vehicle,
            &br.vehicle_obstacles,
            !br.vehicle.active,
            !br.vehicle.active || !br.vehicle.trailer.hitch_attached,
            0.0,
        );
        (res.x, res.z)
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
