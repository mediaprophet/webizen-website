//! Vehicle, trailer, hitch, and articulated wheel placement updates.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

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

    // Clean park offset for 1980s Vintage Jayco on dry campsite terrace (never pushed west into Cotter River).
    let (mut jayco_x, mut jayco_z) = (rig.trailer.x, rig.trailer.z);
    if !rig.trailer.hitch_attached {
        if (-34.0..=-14.0).contains(&rig.x) && (18.0..=38.0).contains(&rig.z) && jayco_x < -24.0 {
            jayco_x = -14.6;
            jayco_z = 27.6;
        } else {
            let dx = jayco_x - rig.x;
            let dz = jayco_z - rig.z;
            let dist = dx.hypot(dz);
            const MIN_PARKED_CENTER_DIST: f64 = 7.6;
            if dist < MIN_PARKED_CENTER_DIST {
                let (dir_x, dir_z) = if dist > 0.05 {
                    (dx / dist, dz / dist)
                } else {
                    (rig.yaw.sin(), rig.yaw.cos())
                };
                jayco_x = rig.x + dir_x * MIN_PARKED_CENTER_DIST;
                jayco_z = rig.z + dir_z * MIN_PARKED_CENTER_DIST;
            }
        }
    }

    let camper_fallback_y = rig.trailer.y - super::super::vehicle::JAYCO_WHEEL_RADIUS_M;
    let (camper_plane_y, camper_pitch, camper_roll) = sample_footprint_plane(
        jayco_x,
        jayco_z,
        rig.trailer.yaw,
        1.55,
        0.88,
        camper_fallback_y,
        region.as_deref(),
    );
    let camper_ground_y = camper_plane_y;
    let hide_car_for_cockpit = rig.camera_mode == DriveCameraMode::CockpitDriver;
    let hide_trailer = !rig.trailer_present;
    // Retracted stabilizer jacks lift the trailer +0.04 m with a slight hitched drawbar pitch.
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
            if hide_car_for_cockpit || active_era_ready {
                if !asset.placements.is_empty() {
                    asset.placements.clear();
                    changed = true;
                }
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
                if asset.placements.is_empty() {
                    asset.placements.push(super::super::instances::Placement {
                        id: format!("live-{}", asset.id),
                        translation: t,
                        rotation: q,
                        scale: sc,
                    });
                } else {
                    asset.placements[0].translation = t;
                    asset.placements[0].rotation = q;
                    asset.placements[0].scale = sc;
                }
                changed = true;
            }
        } else if asset.id.starts_with("era-vehicle-") {
            let is_selected = active_era_ready
                && active_era_asset.as_deref() == Some(asset.id.as_str())
                && !hide_car_for_cockpit;
            if is_selected {
                let (t, q, sc) = (
                    [rig.x, car_ground_y, rig.z],
                    quat_yaw_pitch_roll(rig.yaw + std::f64::consts::PI, car_pitch, car_roll),
                    [1.0, 1.0, 1.0],
                );
                if asset.placements.is_empty() {
                    asset.placements.push(super::super::instances::Placement {
                        id: format!("live-{}", asset.id),
                        translation: t,
                        rotation: q,
                        scale: sc,
                    });
                } else {
                    asset.placements[0].translation = t;
                    asset.placements[0].rotation = q;
                    asset.placements[0].scale = sc;
                }
                changed = true;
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
                // Uniform rigid scale [1.0, 1.0, 1.0] (`WP-41`): never non-uniformly squash
                // chassis/wheel/axle geometry into ovals!
                let (t, q, sc) = (
                    [jayco_x, camper_ground_y + hitch_jack_lift, jayco_z],
                    quat_yaw_pitch_roll(
                        rig.trailer.yaw + std::f64::consts::PI,
                        camper_pitch + hitch_drawbar_pitch,
                        camper_roll,
                    ),
                    [1.0, 1.0, 1.0],
                );
                if asset.placements.is_empty() {
                    asset.placements.push(super::super::instances::Placement {
                        id: format!("live-{}", asset.id),
                        translation: t,
                        rotation: q,
                        scale: sc,
                    });
                } else {
                    asset.placements[0].translation = t;
                    asset.placements[0].rotation = q;
                    asset.placements[0].scale = sc;
                }
                changed = true;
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
            // Deduplicate the redundant 11-part `vintage-windup-camper--*` cleanly (`WP-41`):
            // omit draw instances whenever `jayco-1980s-vintage-camper` is in the scene or EWM is active.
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
                let y_offset = if is_roof {
                    -1.24 * (1.0 - deploy_t)
                } else {
                    0.0
                };
                let (t, q, sc) = baked_mesh_placement_3d(
                    camper_origin_offset,
                    camper_origin_yaw,
                    [
                        rig.trailer.x,
                        camper_ground_y + y_offset + hitch_jack_lift,
                        rig.trailer.z,
                    ],
                    rig.trailer.yaw,
                    camper_pitch + hitch_drawbar_pitch,
                    camper_roll,
                    [1.0, 1.0, 1.0],
                );
                if asset.placements.is_empty() {
                    asset.placements.push(super::super::instances::Placement {
                        id: format!("live-{}", asset.id),
                        translation: t,
                        rotation: q,
                        scale: sc,
                    });
                } else {
                    asset.placements[0].translation = t;
                    asset.placements[0].rotation = q;
                    asset.placements[0].scale = sc;
                }
                changed = true;
            }
        } else if asset.id.starts_with("starlink-mini--") {
            let aid = asset.id.clone();
            // Mount Starlink Mini flush on the unpacked Jayco roof ONLY when camp is set up;
            // omit draw instances when packed for towing.
            let starlink_deployed = camp_active && deploy_t >= 0.85;
            if !starlink_deployed {
                if !asset.placements.is_empty() {
                    asset.placements.clear();
                    changed = true;
                }
            } else {
                // Seat flush on the 1980s Vintage Jayco's unpacked 2.66 m fiberglass roof (zero float).
                let (t, q, sc) = baked_mesh_placement_3d(
                    camper_origin_offset,
                    camper_origin_yaw,
                    [jayco_x, camper_ground_y - 0.48, jayco_z],
                    rig.trailer.yaw,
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
                // Route physical insulated DC solar power cables along the ground from the
                // deployed solar panel array directly into the Jayco camper's battery compartment.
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
