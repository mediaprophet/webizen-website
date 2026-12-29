// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Vehicle, trailer, hitch, and articulated per-wheel hierarchical child transform placements.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

fn declarative_vehicle_origin(vehicle_key: &str) -> ([f64; 3], f64) {
    let src = include_str!("../../../../../data/ewm/cartridges/cotter-vehicle-offsets.q42.yaml");
    let header = format!("{vehicle_key}:");
    let mut in_block = false;
    let mut offset = [0.0_f64; 3];
    let mut yaw = 0.0_f64;
    for line in src.lines() {
        let trimmed = line.trim();
        if trimmed == header {
            in_block = true;
            continue;
        }
        if in_block {
            if !line.starts_with("    ") && !trimmed.is_empty() {
                break;
            }
            if let Some(rest) = trimmed.strip_prefix("origin_offset_m:") {
                let inner = rest.trim().trim_start_matches('[').trim_end_matches(']');
                let mut iter = inner.split(',').filter_map(|s| s.trim().parse::<f64>().ok());
                if let (Some(x), Some(y), Some(z)) = (iter.next(), iter.next(), iter.next()) {
                    offset = [x, y, z];
                }
            } else if let Some(rest) = trimmed.strip_prefix("origin_yaw_rad:") {
                if let Ok(v) = rest.trim().parse::<f64>() {
                    yaw = v;
                }
            }
        }
    }
    (offset, yaw)
}

const CANONICAL_WHEEL_JOINT_URNS: [&str; 4] = [
    "urn:webizen:vehicle:joint:wheel_fl",
    "urn:webizen:vehicle:joint:wheel_fr",
    "urn:webizen:vehicle:joint:wheel_rl",
    "urn:webizen:vehicle:joint:wheel_rr",
];

/// Drives hierarchical per-wheel child transforms (`urn:webizen:vehicle:joint:wheel_fl..rr` + short
/// aliases + `urn:webizen:vehicle:joint:suspension`) onto `QualiaPortal::set_scene_joint_delta`
/// every frame from live 64 Hz `LandVehicle6Dof` spin, steer, and suspension travel.
fn apply_hierarchical_wheel_joint_deltas(w: &mut World, rig: &VehicleRig) {
    if !rig.active {
        let ctrl_active = super::vehicles::with_vehicle_ctrl(|c| c.active);
        if ctrl_active {
            super::vehicles::sync_controller_from_rig(rig);
        }
    }
    let wheels = super::vehicles::with_vehicle_ctrl(|c| c.wheels);
    let avg_comp = (wheels[0].suspension_travel_m
        + wheels[1].suspension_travel_m
        + wheels[2].suspension_travel_m
        + wheels[3].suspension_travel_m)
        * 0.25;
    let candidate_roots = [
        q_hash(&rig.descriptor.id),
        q_hash("urn:webizen:vehicle:joint:chassis"),
        q_hash("car-passat-b7"),
        q_hash("passat-b7-jayco"),
        q_hash("vehicle_root"),
    ];
    for root_hash in candidate_roots {
        let mut matched_any = false;
        let susp_motor = qualia_core_db::render::skeletal::Motor::from_rotation_translation(
            [1.0, 0.0, 0.0, 0.0],
            [0.0, -(avg_comp as f64), 0.0],
        );
        if let Ok(applied) = w.portal.set_scene_joint_delta(
            root_hash,
            q_hash("urn:webizen:vehicle:joint:suspension"),
            susp_motor,
        ) {
            if applied > 0 {
                matched_any = true;
            }
        }
        for (i, wt) in wheels.iter().enumerate() {
            let (sy, cy) = (0.5 * (wt.steer_rad as f64)).sin_cos();
            let (sx, cx) = (0.5 * (wt.spin_rad as f64)).sin_cos();
            let rw = cy * cx;
            let rx = cy * sx;
            let ry = sy * cx;
            let rz = -sy * sx;
            let motor = qualia_core_db::render::skeletal::Motor::from_rotation_translation(
                [rw, rx, ry, rz],
                [0.0, -(wt.suspension_travel_m as f64), 0.0],
            );
            for jname in [CANONICAL_WHEEL_JOINT_URNS[i], wt.joint_name] {
                if let Ok(applied) = w
                    .portal
                    .set_scene_joint_delta(root_hash, q_hash(jname), motor)
                {
                    if applied > 0 {
                        matched_any = true;
                        break;
                    }
                }
            }
        }
        if matched_any {
            break;
        }
    }
    super::vehicles::publish_vehicle_physics_telemetry();
}

pub(super) fn apply_vehicle_scene_placements(w: &mut World, rig: &VehicleRig) -> bool {
    let has_jayco_scene = w
        .scene
        .assets
        .iter()
        .any(|a| a.id == "jayco-1980s-vintage-camper");
    let has_jayco_1980s = has_jayco_scene
        && uploaded_ids(w)
            .map(|ids| ids.contains("jayco-1980s-vintage-camper"))
            .unwrap_or(false);
    let has_vehicle_assets = has_jayco_scene
        || w.scene.assets.iter().any(|a| {
            a.id.starts_with("car-passat-b7--")
                || a.id.starts_with("vintage-windup-camper--")
                || a.id.starts_with("era-vehicle-")
                || a.id.starts_with("starlink-mini--")
                || a.id.starts_with("solar-array-three--")
                || a.id.starts_with("solar-array-two--")
                || is_thruster_plume_asset_id(&a.id)
        });
    if !has_vehicle_assets || w.upload.is_null() {
        return false;
    }

    apply_hierarchical_wheel_joint_deltas(w, rig);
    let wheels = super::vehicles::with_vehicle_ctrl(|c| c.wheels);

    let (car_origin_offset, car_origin_yaw) = declarative_vehicle_origin("passat-b7");
    let (camper_origin_offset, camper_origin_yaw) =
        declarative_vehicle_origin("vintage-windup-camper");

    let (region, active_era_asset, camp_deploy_t) = PLAY_BRIDGE.with(|b| {
        let br = b.borrow();
        (
            br.drive_region.clone(),
            br.active_era_vehicle_asset_id.clone(),
            br.camp_deploy_t,
        )
    });
    let active_era_ready = active_era_asset
        .as_deref()
        .map(|id| w.scene.assets.iter().any(|a| a.id == id))
        .unwrap_or(false);
    let car_fallback_y = rig.wheels.contact_y.iter().sum::<f64>() * 0.25;
    let (car_plane_y, plane_pitch, plane_roll) = sample_footprint_plane(
        rig.x,
        rig.z,
        rig.yaw,
        1.36,
        0.78,
        car_fallback_y,
        region.as_deref(),
    );
    let rig_heave = if rig.y.is_finite() {
        (rig.y - (car_plane_y + rig.suspension.rest_length)).clamp(-0.18, 0.22)
    } else {
        0.0
    };
    let car_ground_y = car_plane_y + rig_heave;
    let car_pitch = if rig.pitch_rad.is_finite() {
        rig.pitch_rad.clamp(-0.48, 0.48)
    } else {
        plane_pitch
    };
    let car_roll = if rig.roll_rad.is_finite() {
        rig.roll_rad.clamp(-0.38, 0.38)
    } else {
        plane_roll
    };

    // Preserve exact parked unhitched trailer pose (never teleporting to 7.6 m when driving nearby).
    let (mut jayco_x, mut jayco_z, mut jayco_yaw) = (rig.trailer.x, rig.trailer.z, rig.trailer.yaw);
    if !rig.trailer.hitch_attached
        && !rig.active
        && (-34.0..=-14.0).contains(&rig.x)
        && (18.0..=38.0).contains(&rig.z)
        && jayco_x < -24.0
        && super::vehicles::get_parked_vehicle_pose(&rig.descriptor.id).is_none()
    {
        jayco_x = -14.6;
        jayco_z = 27.6;
        // Drawbar is authored at local +Z and rendered with yaw + PI; FRAC_PI_2 points it west (-X) toward the Passat B7.
        jayco_yaw = std::f64::consts::FRAC_PI_2;
    }

    let camper_fallback_y = rig.trailer.y - super::super::vehicle::JAYCO_WHEEL_RADIUS_M;
    let (camper_plane_y, camper_pitch, camper_roll) = sample_footprint_plane(
        jayco_x,
        jayco_z,
        jayco_yaw,
        1.55,
        0.88,
        camper_fallback_y,
        region.as_deref(),
    );
    let camper_ground_y = camper_plane_y;
    let hide_car_for_cockpit = rig.camera_mode == DriveCameraMode::CockpitDriver;
    let hide_trailer = !rig.trailer_present;
    let hitch_jack_lift = if rig.trailer.hitch_attached { 0.04 } else { 0.0 };
    let hitch_drawbar_pitch = if rig.trailer.hitch_attached { 0.015 } else { 0.0 };
    let camp_active = rig.camp_deployed && !rig.trailer.hitch_attached;
    let deploy_t = camp_deploy_t.clamp(0.0, 1.0);
    let in_ground_non_flight = super::super::locomotion::current_regime() == ScaleRegime::LocalEnu
        && !is_convertible_craft_flying()
        && !super::super::space_taxi::is_boarded();

    let mut changed = false;
    for asset in &mut w.scene.assets {
        if asset.id.starts_with("car-passat-b7--") {
            let occludes_cockpit = hide_car_for_cockpit
                && matches!(
                    asset.id.as_str(),
                    "car-passat-b7--glass"
                        | "car-passat-b7--roofbox"
                        | "car-passat-b7--roofbox-base"
                        | "car-passat-b7--chrome"
                        | "car-passat-b7--trim"
                );
            if occludes_cockpit || active_era_ready {
                if !asset.placements.is_empty() {
                    asset.placements.clear();
                    changed = true;
                }
            } else if let Some(w_idx) = wheel_part_index(&asset.id) {
                // Separate articulated wheel child part: drive exact hierarchical wheel spin/steer/compression.
                let wt = wheels[w_idx];
                let aid = asset.id.clone();
                changed |= upsert_single_placement(asset, &aid, wt.world_pos, wt.world_quat_xyzw, [1.0, 1.0, 1.0]);
            } else {
                let (t, q, sc) = baked_mesh_placement_3d(
                    car_origin_offset,
                    car_origin_yaw,
                    [rig.x, car_ground_y, rig.z],
                    rig.yaw,
                    car_pitch,
                    car_roll,
                    [1.0, 1.0, 1.0],
                );
                let aid = asset.id.clone();
                changed |= upsert_single_placement(asset, &aid, t, q, sc);
            }
        } else if asset.id.starts_with("era-vehicle-") {
            let is_selected = active_era_ready
                && active_era_asset.as_deref() == Some(asset.id.as_str())
                && !hide_car_for_cockpit;
            if is_selected {
                let t = [rig.x, car_ground_y, rig.z];
                let q = quat_yaw_pitch_roll(rig.yaw + std::f64::consts::PI, car_pitch, car_roll);
                let aid = asset.id.clone();
                changed |= upsert_single_placement(asset, &aid, t, q, [1.0, 1.0, 1.0]);
            } else if !asset.placements.is_empty() {
                asset.placements.clear();
                changed = true;
            }
        } else if asset.id == "jayco-1980s-vintage-camper" {
            if hide_trailer {
                if !asset.placements.is_empty() {
                    asset.placements.clear();
                    changed = true;
                }
            } else {
                let t = [jayco_x, camper_ground_y + hitch_jack_lift, jayco_z];
                // Match baked_mesh_placement_3d (which adds +PI internally): local +Z drawbar maps to world (-sin(yaw), -cos(yaw)).
                let q = quat_yaw_pitch_roll(
                    jayco_yaw + std::f64::consts::PI,
                    camper_pitch + hitch_drawbar_pitch,
                    camper_roll,
                );
                let aid = asset.id.clone();
                changed |= upsert_single_placement(asset, &aid, t, q, [1.0, 1.0, 1.0]);
            }
        } else if asset.id.starts_with("vintage-windup-camper--") {
            let is_camp_deployed_only = matches!(
                asset.id.as_str(),
                "vintage-windup-camper--canvas"
                    | "vintage-windup-camper--screen"
                    | "vintage-windup-camper--canvas-seam"
                    | "vintage-windup-camper--screen-wire"
                    | "vintage-windup-camper--canvas-roof"
                    | "vintage-windup-camper--chrome"
                    | "vintage-windup-camper--steel"
                    | "vintage-windup-camper--step"
            );
            let is_roof = asset.id == "vintage-windup-camper--roof";
            if has_jayco_scene
                || has_jayco_1980s
                || w.ewm.is_some()
                || hide_trailer
                || (is_camp_deployed_only && !camp_active)
            {
                if !asset.placements.is_empty() {
                    asset.placements.clear();
                    changed = true;
                }
            } else {
                let y_offset = if is_roof { -1.24 * (1.0 - deploy_t) } else { 0.0 };
                let (t, q, sc) = baked_mesh_placement_3d(
                    camper_origin_offset,
                    camper_origin_yaw,
                    [
                        jayco_x,
                        camper_ground_y + y_offset + hitch_jack_lift,
                        jayco_z,
                    ],
                    jayco_yaw,
                    camper_pitch + hitch_drawbar_pitch,
                    camper_roll,
                    [1.0, 1.0, 1.0],
                );
                let aid = asset.id.clone();
                changed |= upsert_single_placement(asset, &aid, t, q, sc);
            }
        } else if asset.id.starts_with("starlink-mini--") {
            let aid = asset.id.clone();
            let starlink_deployed = camp_active && deploy_t >= 0.85;
            if !starlink_deployed {
                if !asset.placements.is_empty() {
                    asset.placements.clear();
                    changed = true;
                }
            } else {
                let (t, q, sc) = baked_mesh_placement_3d(
                    camper_origin_offset,
                    camper_origin_yaw,
                    [jayco_x, camper_ground_y - 0.48, jayco_z],
                    jayco_yaw,
                    camper_pitch,
                    camper_roll,
                    [1.0, 1.0, 1.0],
                );
                changed |= upsert_single_placement(asset, &aid, t, q, sc);
            }
        } else if asset.id.starts_with("solar-array-three--")
            || asset.id.starts_with("solar-array-two--")
        {
            let saved_homes = PLAY_BRIDGE.with(|b| {
                let mut br = b.borrow_mut();
                br.camp_gear_homes
                    .entry(asset.id.clone())
                    .or_insert_with(|| asset.placements.clone())
                    .clone()
            });
            if !camp_active {
                if !asset.placements.is_empty() {
                    asset.placements.clear();
                    changed = true;
                }
            } else {
                let mut target_placements = saved_homes;
                if asset.id == "solar-array-three--rubber" {
                    let batt_x = jayco_x;
                    let batt_z = jayco_z;
                    let batt_y = camper_ground_y + 0.14;
                    let panel_anchors = [
                        ("solar-dc-cable-a", -22.5_f64, 33.1_f64),
                        ("solar-dc-cable-b", -19.8_f64, 33.1_f64),
                        ("solar-dc-cable-c", -17.4_f64, 32.7_f64),
                    ];
                    for (cable_id, px, pz) in panel_anchors {
                        let dx = batt_x - px;
                        let dz = batt_z - pz;
                        let len = dx.hypot(dz).max(0.25);
                        let yaw = dx.atan2(dz);
                        let mx = (px + batt_x) * 0.5;
                        let mz = (pz + batt_z) * 0.5;
                        let my = live_ground_at(mx, mz, region.as_deref()).max(batt_y - 0.10) + 0.03;
                        target_placements.push(super::super::instances::Placement {
                            id: cable_id.to_string(),
                            translation: [mx, my, mz],
                            rotation: quat_yaw_pitch_roll(yaw, 0.0, 0.0),
                            scale: [0.045, 0.035, len * 0.85],
                        });
                    }
                }
                if asset.placements != target_placements {
                    asset.placements = target_placements;
                    changed = true;
                }
            }
        } else if in_ground_non_flight && is_thruster_plume_asset_id(&asset.id) {
            if !asset.placements.is_empty() {
                asset.placements.clear();
                changed = true;
            }
        }
    }
    changed
}

fn wheel_part_index(asset_id: &str) -> Option<usize> {
    if asset_id.ends_with("--wheel-fl") || asset_id.ends_with("--wheel_fl") {
        Some(0)
    } else if asset_id.ends_with("--wheel-fr") || asset_id.ends_with("--wheel_fr") {
        Some(1)
    } else if asset_id.ends_with("--wheel-rl") || asset_id.ends_with("--wheel_rl") {
        Some(2)
    } else if asset_id.ends_with("--wheel-rr") || asset_id.ends_with("--wheel_rr") {
        Some(3)
    } else {
        None
    }
}
