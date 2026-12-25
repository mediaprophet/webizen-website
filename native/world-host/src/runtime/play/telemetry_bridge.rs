//! EWM state publishing, vehicle camera flags, frame quality governor, and camera obstacles.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(crate) fn publish_ewm_state(w: &mut World) {
    let mode = current_mode();
    let rhizo_active = rhizosphere_xray_active();
    let altitude_m = w
        .receipt
        .get("locomotion")
        .and_then(|l| l.get("altitude_m"))
        .and_then(Value::as_f64)
        .unwrap_or_else(|| (w.camera.target[1] as f64).max(0.0));
    let active_place = w
        .ewm
        .as_ref()
        .map(|e| {
            if e.selection.place_id.is_empty() {
                "field-studio".to_string()
            } else {
                e.selection.place_id.clone()
            }
        })
        .unwrap_or_else(|| "field-studio".to_string());

    let cam_target = w.camera.target;
    let payload = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        if br.rhizosphere_lens.active != rhizo_active {
            br.rhizosphere_lens.set_active(rhizo_active, None);
        }
        br.last_rhizosphere_active = rhizo_active;
        br.last_mode = mode;

        // Rebase camera into WGS84 ECEF / ICRF double-precision FloatingOrigin.
        let camera_ecef = enu_to_ecef(
            [cam_target[0] as f64, -cam_target[2] as f64, altitude_m],
            catchment_origin_wgs84().0,
            catchment_origin_wgs84().1,
            catchment_origin_wgs84().2,
        );
        let regime = br.floating_origin.update_altitude(camera_ecef, altitude_m);
        let frame_id = resolve_active_ocs_frame(&br.ocs_tree, regime);
        br.active_ocs_frame = frame_id.clone();

        let rebased_local = rebase_to_camera_f32(
            WorldPos64::new(camera_ecef.x, camera_ecef.y, camera_ecef.z),
            &br.floating_origin,
        );
        let rebased_err = (rebased_local[0] * rebased_local[0]
            + rebased_local[1] * rebased_local[1]
            + rebased_local[2] * rebased_local[2])
            .sqrt();

        let vehicle_active = br.vehicle.active;
        br.last_vehicle_active = vehicle_active;
        let t = &br.telemetry;
        let place_out = if t.active_place.is_empty() {
            active_place.clone()
        } else {
            t.active_place.clone()
        };

        let corridor_zone = if vehicle_active {
            br.vehicle.corridor_zone.as_str()
        } else {
            corridor_zone_at(cam_target[0] as f64, cam_target[2] as f64).as_str()
        };
        let movement_mode = if vehicle_active {
            "drive"
        } else {
            mode.as_str()
        };

        json!({
            "active_tier": t.active_tier,
            "active_place": place_out,
            "streamed_species_count": t.streamed_species_count,
            "streamed_species_slugs": t.streamed_species_slugs,
            "catchment_placements": t.catchment_placements,
            "catchment_terrain_active": t.catchment_terrain_active,
            "catchment_terrain_lod": t.catchment_terrain_lod,
            "resident_triangles": t.resident_triangles,
            "resident_bytes": t.resident_bytes,
            "budget_max_triangles": t.budget_max_triangles,
            "budget_max_bytes": t.budget_max_bytes,
            "rhizosphere_active": br.rhizosphere_lens.active,
            "rhizosphere_ground_opacity": br.rhizosphere_lens.ground_opacity,
            "rhizosphere_layers_mounted": t.rhizosphere_layers_mounted,
            "movement_mode": movement_mode,
            "vehicle_active": vehicle_active,
            "corridor_zone": corridor_zone,
            "active_ocs_frame": frame_id,
            "ocs_regime": regime.as_str(),
            "altitude_m": altitude_m,
            "floating_origin_error_m": rebased_err,
            "audio_opt_in": is_audio_opt_in_granted(),
            "streaming_phase": t.streaming_phase
        })
    });

    w.receipt["ocs_floating_origin"] = json!({
        "active_ocs_frame": payload["active_ocs_frame"],
        "ocs_regime": payload["ocs_regime"],
        "altitude_m": payload["altitude_m"],
        "floating_origin_error_m": payload["floating_origin_error_m"]
    });
    w.receipt["rhizosphere_lens"] = json!({
        "active": payload["rhizosphere_active"],
        "ground_opacity": payload["rhizosphere_ground_opacity"],
        "terrain_cutaway": payload["rhizosphere_active"],
        "layers_mounted": payload["rhizosphere_layers_mounted"]
    });

    if let Some(win) = web_sys::window() {
        if let Ok(parsed) = js_sys::JSON::parse(&payload.to_string()) {
            let _ = js_sys::Reflect::set(&win, &"__webizenEwmState".into(), &parsed);
        }
    }
}

pub(crate) fn is_vehicle_active() -> bool {
    PLAY_BRIDGE.with(|b| b.try_borrow().map(|br| br.vehicle.active).unwrap_or(false))
}

pub(crate) fn is_interior_or_bonnet_vehicle_camera() -> bool {
    PLAY_BRIDGE.with(|b| {
        b.try_borrow()
            .map(|br| {
                br.vehicle.active
                    && matches!(
                        br.vehicle.camera_mode,
                        DriveCameraMode::CockpitDriver | DriveCameraMode::BonnetHood
                    )
            })
            .unwrap_or(false)
    })
}

pub(crate) fn note_manual_camera_pan(active: bool) {
    PLAY_BRIDGE.with(|b| {
        if let Ok(mut br) = b.try_borrow_mut() {
            br.manual_pan_active = active;
        }
    });
}

/// Step the live Plenum frame-time governor (`WP-01`) and dynamically shed SSAO / water quality
/// if sustained frame times exceed `24 ms` (`quality_q < 0.72`).
pub(crate) fn step_frame_quality_governor(w: &mut World, frame_ms: f64) {
    let (q, mute_change) = PLAY_BRIDGE.with(|b| {
        let Ok(mut br) = b.try_borrow_mut() else {
            return (1.0, None);
        };
        let q = br.plenum.quality_governor.record_frame_ms(frame_ms);
        let change = if q < 0.72 && !br.ssao_governor_muted {
            br.ssao_governor_muted = true;
            Some(true)
        } else if q > 0.93 && br.ssao_governor_muted {
            br.ssao_governor_muted = false;
            Some(false)
        } else {
            None
        };
        (q, change)
    });
    let _ = q;
    if let Some(mute) = mute_change {
        if mute {
            w.portal.set_screen_space_ao_enabled(false);
        } else {
            let desktop_webgpu = w.receipt["graphics_backend"].as_str() == Some("webgpu")
                && !w.receipt["is_mobile"].as_bool().unwrap_or(false);
            if desktop_webgpu {
                w.portal.set_screen_space_ao_enabled(true);
            }
        }
    }
}

/// Append live swimming aquatic fauna & fording vehicle Kelvin wakes (`8` floats each).
pub(crate) fn append_live_water_wakes(t_s: f64, wakes: &mut Vec<f32>) -> usize {
    PLAY_BRIDGE.with(|b| {
        let Ok(br) = b.try_borrow() else {
            return 0;
        };
        for w in &br.active_aquatic_wakes {
            wakes.extend_from_slice(&[
                w[0],
                w[1],
                t_s as f32,
                w[2],
                w[3],
                w[4],
                w[5],
                1.0_f32,
            ]);
        }
        br.active_aquatic_wakes.len()
    })
}

/// Build active 3D camera occlusion obstacles (parked camper trailer, parked vehicle, camp
/// structures, and nearby solid trunks/boulders/buildings) for the spring-arm whisker solver (`WP-36`).
pub(crate) fn active_camera_obstacles_3d() -> Vec<crate::camera_boundary::CameraObstacle3d> {
    use crate::camera_boundary::CameraObstacle3d;
    PLAY_BRIDGE.with(|b| {
        let Ok(br) = b.try_borrow() else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(16);
        let region_ref = br.drive_region.as_deref();
        let rig = &br.vehicle;

        // Include Jayco camper trailer OBB when parked (not actively towed in exterior chase).
        if rig.trailer_present && (!rig.active || !rig.trailer.hitch_attached) {
            let ty = live_ground_at(rig.trailer.x, rig.trailer.z, region_ref);
            out.push(CameraObstacle3d::obb(
                rig.trailer.x,
                ty,
                rig.trailer.z,
                1.18,
                2.55,
                2.20,
                rig.trailer.yaw,
            ));
        }
        // Include parked tow car OBB when exploring on foot / orbit.
        if !rig.active {
            let cy = live_ground_at(rig.x, rig.z, region_ref);
            out.push(CameraObstacle3d::obb(
                rig.x, cy, rig.z, 0.96, 1.52, 2.40, rig.yaw,
            ));
        }
        let anchor_xz = if rig.active {
            [rig.x, rig.z]
        } else {
            let (wp, ..) = super::super::locomotion::walker_pose();
            [wp[0], wp[2]]
        };
        for obs in &br.vehicle_obstacles {
            if obs.radius >= 0.65 {
                let dx = obs.x - anchor_xz[0];
                let dz = obs.z - anchor_xz[1];
                if dx * dx + dz * dz <= 34.0 * 34.0 {
                    let gy = live_ground_at(obs.x, obs.z, region_ref);
                    out.push(CameraObstacle3d::cylinder(
                        obs.x,
                        gy,
                        obs.z,
                        obs.radius.min(3.5),
                        (obs.radius * 2.2).clamp(1.6, 5.5),
                    ));
                }
            }
        }
        out
    })
}

/// Authoritative ground height under `(x, z)` in `LocalEnu` for universal camera boundary clamping.
pub(crate) fn live_camera_ground_at(x: f64, z: f64) -> f64 {
    PLAY_BRIDGE.with(|b| match b.try_borrow() {
        Ok(br) => live_ground_at(x, z, br.drive_region.as_deref()),
        Err(_) => super::super::locomotion::terrain_datum_at(x, z),
    })
}
