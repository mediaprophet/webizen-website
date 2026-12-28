// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Era vehicle mesh streaming and named-place / regional-pack WGS84 relocation.

#![allow(unused_imports)]

use super::super::federation::resolve_in_repo_manifest_digest;
use super::super::verified_digest::VerifiedSha256;
use super::super::*;
use super::prelude::*;
use super::*;

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn request_era_vehicle_stream(_state: &Shared, _asset_id: String, _asset_url: String) {}

#[cfg(target_arch = "wasm32")]
pub(super) fn request_era_vehicle_stream(state: &Shared, asset_id: String, asset_url: String) {
    let (already_mounted, scene_sha) = state
        .try_borrow()
        .ok()
        .map(|w| {
            let existing = w.scene.assets.iter().find(|a| a.id == asset_id);
            let has_scene_asset = existing.is_some();
            let sha = existing.and_then(|a| VerifiedSha256::from_hex(&a.sha256).ok());
            let mounted = if w.resident_js_assets.is_some() {
                has_scene_asset && super::super::dynamic_world::resident_has_id(&w, &asset_id)
            } else {
                has_scene_asset
            };
            (mounted, sha)
        })
        .unwrap_or((false, None));
    if already_mounted {
        let rig = PLAY_BRIDGE.with(|b| b.borrow().vehicle.clone());
        if let Ok(mut w) = state.try_borrow_mut() {
            sync_vehicle_scene_placements(&mut w, &rig);
        }
        return;
    }
    let Some(verified_sha) = scene_sha
        .or_else(|| VerifiedSha256::from_hex(&super::super::cartridge_expected_sha256(&asset_id)).ok())
        .or_else(|| resolve_in_repo_manifest_digest(&asset_id, &asset_url))
    else {
        web_sys::console::warn_1(&super::super::err(format!(
            "ENF-07 fail-closed: skipping unverified era vehicle {asset_id} ({asset_url})"
        )));
        return;
    };
    let inflight = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        if br.era_vehicle_stream_inflight.contains(&asset_id) {
            true
        } else {
            br.era_vehicle_stream_inflight.insert(asset_id.clone());
            false
        }
    });
    if inflight {
        return;
    }
    let asset = Asset {
        id: asset_id.clone(),
        url: asset_url,
        colour: [1.0, 1.0, 1.0, 1.0],
        sha256: verified_sha.to_hex(),
        placements: Vec::new(),
    };
    let s = state.clone();
    let dw = PLAY_BRIDGE.with(|b| b.borrow().dynamic_world.clone());
    wasm_bindgen_futures::spawn_local(async move {
        let _ = super::super::dynamic_world::fetch_and_mount_dynamic_mesh(
            "era-vehicle-swap",
            asset,
            0,
            &s,
            &dw,
        )
        .await;
        let rig = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            br.era_vehicle_stream_inflight.remove(&asset_id);
            br.vehicle.clone()
        });
        if let Ok(mut w) = s.try_borrow_mut() {
            sync_vehicle_scene_placements(&mut w, &rig);
        }
    });
}

pub(super) fn relocate_to_place(
    state: &Shared,
    x: f64,
    z: f64,
    yaw: f64,
    label: &str,
    place_slug: Option<&str>,
    teleport_vehicle: bool,
) {
    let min_dry_y = super::super::vehicle::CATCHMENT_WATER_LEVEL_M + 0.35;
    let (rig, safe_y) = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        let region = br.drive_region.clone();
        let gy = if let Some(region) = region {
            let h = region.height(x, z).max(min_dry_y);
            if teleport_vehicle || br.vehicle.active {
                br.vehicle.teleport_to(x, z, yaw, |px, pz| region.height(px, pz));
            }
            h
        } else {
            let h = live_ground_at(x, z, None).max(min_dry_y);
            if teleport_vehicle || br.vehicle.active {
                br.vehicle
                    .teleport_to(x, z, yaw, |px, pz| live_ground_at(px, pz, None));
            }
            h
        };
        if let Some(slug) = place_slug {
            br.telemetry.active_place = slug.to_string();
        }
        let rig = br.vehicle.clone();
        br.vehicle_camera.snap_to_rig(&rig);
        (rig, gy)
    });
    let is_community_grounds = place_slug.map(is_community_grounds_place).unwrap_or(false);
    if is_community_grounds {
        request_community_grounds_stream(state, x, z);
    }
    if let Ok(mut w) = state.try_borrow_mut() {
        let (safe_wx, safe_wz) = clamp_outside_camp_obstacles(x + 2.0, z + 1.5, 0.55);
        let region = PLAY_BRIDGE.with(|b| b.borrow().drive_region.clone());
        let safe_wy = live_ground_at(safe_wx, safe_wz, region.as_deref()).max(min_dry_y);
        if rig.active {
            apply_vehicle_scene_placements(&mut w, &rig);
            apply_vehicle_camera(&mut w, &rig);
        } else if current_mode() == MovementMode::WalkExplore {
            super::super::locomotion::place_walker_at(
                &mut w,
                safe_wx,
                safe_wy,
                safe_wz,
                yaw as f32,
                true,
            );
            apply_vehicle_scene_placements(&mut w, &rig);
        } else if is_community_grounds {
            // Aim cleanly across the Cotter Campground BBQ shelter, dome tent, granite boulders & river steps
            w.camera.target = [(x - 1.5) as f32, (safe_y + 1.8) as f32, (z - 2.5) as f32];
            w.camera.yaw = 0.55;
            w.camera.pitch = 0.24;
            w.camera.zoom = 16.5;
            w.goal = w.camera.clone();
            let _ = set_camera(&mut w);
            apply_vehicle_scene_placements(&mut w, &rig);
        } else {
            w.camera.target = [x as f32, (safe_y + 1.5) as f32, z as f32];
            w.goal.target = w.camera.target;
            let _ = set_camera(&mut w);
            apply_vehicle_scene_placements(&mut w, &rig);
        }
        let anim_s = PLAY_BRIDGE.with(|b| b.borrow().wildlife_clock_s);
        let _ = apply_player_explorer_placement(&mut w, &rig, anim_s);
        flush_resident_instances(&mut w);
        publish_ewm_state(&mut w);
    }
    publish_vehicle_state(&rig);
    if is_community_grounds {
        text(
            "native-world-status",
            &format!(
                "Cotter Campground & Community Grounds (WGS84 {:.4}°, {:.4}°, GDA2020/AHD) — BBQ shelter, dome tent & river access streaming",
                super::super::ocs_frames::COTTER_DATUM_LAT_DEG,
                super::super::ocs_frames::COTTER_DATUM_LON_DEG,
            ),
        );
    } else if let Some(pack) = place_slug.and_then(super::super::world_grid::zone_routing::regional_pack_by_id) {
        text(
            "native-world-status",
            &format!(
                "Arrived at {label} (WGS84 {:.4}°, {:.4}° · {:.0} m AHD · pack: {}).",
                pack.anchor_lat, pack.anchor_lon, pack.anchor_alt_m, pack.pack_id
            ),
        );
    } else {
        text("native-world-status", &format!("Arrived at {label}."));
    }
}


