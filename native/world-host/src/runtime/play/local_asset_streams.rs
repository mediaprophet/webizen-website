// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Local river habitat, Jayco camper, and explorer mesh streaming plus Tim pose resolution.

#![allow(unused_imports)]

use super::super::federation::resolve_in_repo_manifest_digest;
use super::super::verified_digest::VerifiedSha256;
use super::super::*;
use super::prelude::*;
use super::*;

#[cfg(target_arch = "wasm32")]
fn resolve_verified_local_sha(w: &World, id: &str, url: &str) -> Option<VerifiedSha256> {
    w.scene
        .assets
        .iter()
        .find(|a| a.id == id)
        .and_then(|a| VerifiedSha256::from_hex(&a.sha256).ok())
        .or_else(|| VerifiedSha256::from_hex(&super::super::cartridge_expected_sha256(id)).ok())
        .or_else(|| resolve_in_repo_manifest_digest(id, url))
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn request_local_river_habitat_stream(_state: &Shared, _w: &World) {}

#[cfg(target_arch = "wasm32")]
pub(super) fn request_local_river_habitat_stream(state: &Shared, w: &World) {
    if super::super::locomotion::current_regime() != ScaleRegime::LocalEnu {
        return;
    }
    let is_gis_region = PLAY_BRIDGE.with(|b| b.borrow().drive_region.is_some());
    if is_gis_region {
        return;
    }
    const BOULDER_ID: &str = "catchment-river-granite-boulder";
    const COBBLE_ID: &str = "catchment-river-cobble-bar";
    const RIFFLE_ID: &str = "catchment-river-riffle-rocks";

    let all_mounted = [BOULDER_ID, COBBLE_ID, RIFFLE_ID].iter().all(|slug| {
        let has = w.scene.assets.iter().any(|a| a.id == *slug);
        if w.resident_js_assets.is_some() {
            has && super::super::dynamic_world::resident_has_id(w, slug)
        } else {
            has
        }
    });
    if all_mounted {
        return;
    }
    let inflight_or_done = PLAY_BRIDGE.with(|b| {
        let br = b.borrow();
        br.local_river_habitat_inflight || br.local_river_habitat_attempted
    });
    if inflight_or_done {
        return;
    }
    PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        br.local_river_habitat_inflight = true;
        br.local_river_habitat_attempted = true;
    });

    let sample_bed_y = |x: f64, z: f64| -> f64 {
        super::super::sample_active_terrain_height(x, z)
            .filter(|h| h.is_finite())
            .unwrap_or_else(|| super::super::locomotion::terrain_height_at(x, z))
    };
    let mut boulder_pl = Vec::new();
    let mut cobble_pl = Vec::new();
    let mut riffle_pl = Vec::new();
    let z_stations = [
        -235.0_f64, -205.0, -175.0, -145.0, -118.0, -92.0, -68.0, -48.0, -34.0, -26.0, -16.0, -8.5,
        36.0, 46.0, 60.0, 74.0, 98.0, 126.0, 158.0, 192.0, 226.0,
    ];
    for (idx, &z) in z_stations.iter().enumerate() {
        let rx = super::super::locomotion::catchment_river_x(z);
        let rx_next = super::super::locomotion::catchment_river_x(z + 4.0);
        let yaw = (rx_next - rx).atan2(4.0);
        let side = if idx % 2 == 0 { -1.0 } else { 1.0 };
        let lat = if idx % 4 == 1 { 0.8 * side } else { 4.2 * side };
        let bx = rx + lat;
        let sc = 0.72 + ((idx * 37) % 10) as f64 * 0.065;
        let boulder_sink_m = (0.24 * sc).clamp(0.18, 0.32);
        let by = sample_bed_y(bx, z) - boulder_sink_m;
        let q = quat_yaw_pitch_roll(yaw + (idx as f64) * 0.55, 0.0, 0.0);
        boulder_pl.push(super::super::instances::Placement {
            id: format!("creek-boulder-{idx}"),
            translation: [bx, by, z],
            rotation: q,
            scale: [sc, sc * 0.92, sc],
        });

        if idx % 3 == 0 {
            let cx = rx - side * 3.8;
            let cy = sample_bed_y(cx, z) - 0.18;
            let q_bar = quat_yaw_pitch_roll(yaw, 0.0, 0.0);
            cobble_pl.push(super::super::instances::Placement {
                id: format!("creek-cobble-bar-{idx}"),
                translation: [cx, cy, z],
                rotation: q_bar,
                scale: [1.05, 0.90, 1.05],
            });
        }
        if idx % 2 == 1 {
            let ry = sample_bed_y(rx, z) - 0.22;
            let q_rif = quat_yaw_pitch_roll(yaw, 0.0, 0.0);
            riffle_pl.push(super::super::instances::Placement {
                id: format!("creek-riffle-{idx}"),
                translation: [rx, ry, z],
                rotation: q_rif,
                scale: [0.95, 0.95, 0.95],
            });
        }
    }

    let specs = [
        (
            BOULDER_ID,
            "/intenteco/cotter-river-riparian-substrate/dist/variants/cotter-dark-granite-boulder-84e4eaca87ae.10d",
            [0.24_f32, 0.23, 0.22, 1.0],
            boulder_pl,
        ),
        (
            COBBLE_ID,
            "/intenteco/cotter-river-riparian-substrate/dist/variants/cotter-dark-river-cobbles-55f04457b8bc.10d",
            [0.30_f32, 0.28, 0.26, 1.0],
            cobble_pl,
        ),
        (
            RIFFLE_ID,
            "/intenteco/cotter-river-riparian-substrate/dist/variants/cotter-dark-ironstone-rock-da6b489d4315.10d",
            [0.22_f32, 0.19, 0.17, 1.0],
            riffle_pl,
        ),
    ];
    let mut assets = Vec::with_capacity(specs.len());
    for (id, url, colour, placements) in specs {
        let Some(verified_sha) = resolve_verified_local_sha(w, id, url) else {
            continue;
        };
        assets.push(Asset {
            id: id.to_string(),
            url: url.to_string(),
            colour,
            sha256: verified_sha.to_hex(),
            placements,
        });
    }
    if assets.is_empty() {
        PLAY_BRIDGE.with(|b| b.borrow_mut().local_river_habitat_inflight = false);
        return;
    }
    let s = state.clone();
    let dw = PLAY_BRIDGE.with(|b| b.borrow().dynamic_world.clone());
    wasm_bindgen_futures::spawn_local(async move {
        for asset in assets {
            let _ = super::super::dynamic_world::fetch_and_mount_dynamic_mesh(
                "river-habitat-local",
                asset,
                0,
                &s,
                &dw,
            )
            .await;
        }
        PLAY_BRIDGE.with(|b| b.borrow_mut().local_river_habitat_inflight = false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn request_local_jayco_stream(_state: &Shared, _w: &mut World) {}

#[cfg(target_arch = "wasm32")]
pub(super) fn request_local_jayco_stream(state: &Shared, w: &mut World) {
    if super::super::locomotion::current_regime() != ScaleRegime::LocalEnu {
        return;
    }
    const JAYCO_ID: &str = "vintage-windup-camper-1980s";
    const JAYCO_URL: &str =
        "/poiesis/vintage-windup-camper-1980s/dist/variants/vintage-windup-camper-1980s-36903009079c.10d";

    if w.resident_js_assets.is_none() && w.ewm.is_none() {
        return;
    }
    let already_uploaded = uploaded_ids(w)
        .map(|ids| ids.contains(JAYCO_ID))
        .unwrap_or(false)
        || (w.ewm.is_some() && w.scene.assets.iter().any(|a| a.id == JAYCO_ID));
    if already_uploaded {
        PLAY_BRIDGE.with(|b| b.borrow_mut().jayco_mesh_streamed = true);
        return;
    }
    let Some(jayco_sha) = resolve_verified_local_sha(w, JAYCO_ID, JAYCO_URL) else {
        return;
    };
    let already_started = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        if br.jayco_mesh_streamed {
            true
        } else {
            br.jayco_mesh_streamed = true;
            false
        }
    });
    if already_started {
        return;
    }

    if let Some(ewm) = w.ewm.as_mut() {
        if !ewm.selection.ids.iter().any(|id| id == JAYCO_ID) {
            ewm.selection.ids.push(JAYCO_ID.to_string());
        }
        let target_place = if ewm.selection.place_id.is_empty() {
            "field-studio"
        } else {
            ewm.selection.place_id.as_str()
        };
        let first_paint = ewm.catalog.first_paint.clone();
        for place in &mut ewm.catalog.places {
            if place.id == "field-studio" || place.id == target_place {
                if place.base.is_empty() {
                    place.base = first_paint.clone();
                }
                if !place.base.iter().any(|id| id == JAYCO_ID) {
                    place.base.push(JAYCO_ID.to_string());
                }
            }
        }
    }

    let (jayco_x, jayco_z, camper_ground_y) = PLAY_BRIDGE.with(|b| {
        let br = b.borrow();
        let x = -14.6_f64;
        let z = 27.6_f64;
        let y = live_ground_at(x, z, br.drive_region.as_deref()) + 0.06;
        (x, z, y)
    });
    let asset = Asset {
        id: JAYCO_ID.to_string(),
        url: JAYCO_URL.to_string(),
        colour: [1.0, 1.0, 1.0, 1.0],
        sha256: jayco_sha.to_hex(),
        placements: vec![super::super::instances::Placement {
            id: "camp-vintage-windup-camper-1980s".to_string(),
            translation: [jayco_x, camper_ground_y, jayco_z],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0, 1.0, 1.0],
        }],
    };
    let s = state.clone();
    let dw = PLAY_BRIDGE.with(|b| b.borrow().dynamic_world.clone());
    wasm_bindgen_futures::spawn_local(async move {
        if super::super::dynamic_world::fetch_and_mount_dynamic_mesh(
            "field-studio-jayco",
            asset,
            2980,
            &s,
            &dw,
        )
        .await
        .is_ok()
        {
            let rig = PLAY_BRIDGE.with(|b| b.borrow().vehicle.clone());
            if let Ok(mut w) = s.try_borrow_mut() {
                sync_vehicle_scene_placements(&mut w, &rig);
            }
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn request_local_explorer_stream(_state: &Shared, _w: &World) {}

#[cfg(target_arch = "wasm32")]
pub(super) fn request_local_explorer_stream(state: &Shared, w: &World) {
    if super::super::locomotion::current_regime() != ScaleRegime::LocalEnu {
        return;
    }
    if w.resident_js_assets.is_none() && w.ewm.is_none() {
        return;
    }
    const EXPLORERS: [(&str, &str); 2] = [
        (
            "player-explorer-male",
            "/poiesis/field-studio-explorer-kit/dist/variants/explorer-male-v3-skl1-8645eee1a005.10d",
        ),
        (
            "player-explorer-female",
            "/poiesis/field-studio-explorer-kit/dist/variants/explorer-female-v3-skl1-dcdeb30eca08.10d",
        ),
    ];
    let mut missing: Vec<Asset> = Vec::new();
    for (slug, url) in EXPLORERS {
        let has_scene_asset = w.scene.assets.iter().any(|a| a.id == slug);
        let in_dynamic = PLAY_BRIDGE.with(|b| {
            b.borrow().dynamic_world.borrow().dynamic_assets.contains_key(slug)
        });
        let mounted = if w.ewm.is_some() {
            has_scene_asset || in_dynamic
        } else if w.resident_js_assets.is_some() {
            (has_scene_asset && super::super::dynamic_world::resident_has_id(w, slug)) || in_dynamic
        } else {
            has_scene_asset
        };
        if !mounted {
            let Some(verified_sha) = resolve_verified_local_sha(w, slug, url) else {
                continue;
            };
            missing.push(Asset {
                id: slug.to_string(),
                url: url.to_string(),
                colour: [1.0, 1.0, 1.0, 1.0],
                sha256: verified_sha.to_hex(),
                placements: vec![super::super::instances::Placement {
                    id: slug.to_string(),
                    translation: [0.0, -60.0, 0.0],
                    rotation: [0.0, 0.0, 0.0, 1.0],
                    scale: [0.001, 0.001, 0.001],
                }],
            });
        }
    }
    if missing.is_empty() {
        return;
    }
    let inflight = PLAY_BRIDGE.with(|b| b.borrow().local_explorer_stream_inflight);
    if inflight {
        return;
    }
    PLAY_BRIDGE.with(|b| b.borrow_mut().local_explorer_stream_inflight = true);
    let s = state.clone();
    let dw = PLAY_BRIDGE.with(|b| b.borrow().dynamic_world.clone());
    wasm_bindgen_futures::spawn_local(async move {
        for asset in missing {
            let _ = super::super::dynamic_world::fetch_and_mount_dynamic_mesh(
                "space-camp-local",
                asset,
                0,
                &s,
                &dw,
            )
            .await;
        }
        PLAY_BRIDGE.with(|b| b.borrow_mut().local_explorer_stream_inflight = false);
    });
}

pub(super) fn resolve_explorer_tim_pose() -> ([f64; 3], f64, f64, bool) {
    let mode = current_mode();
    let (walk_pos, walk_yaw, _, _, _, _, _) = super::super::locomotion::walker_full_state();
    PLAY_BRIDGE.with(|b| {
        let br = b.borrow();
        let scale_h = br.player_explorer.height_scale.clamp(0.88, 1.12);
        let region = br.drive_region.as_deref();
        if br.vehicle.active {
            (
                [br.vehicle.x, br.vehicle.y, br.vehicle.z],
                br.vehicle.yaw + std::f64::consts::PI,
                scale_h,
                true,
            )
        } else if mode == MovementMode::WalkExplore {
            let gy = live_ground_at(walk_pos[0], walk_pos[2], region);
            (
                [walk_pos[0], gy, walk_pos[2]],
                (walk_yaw as f64) + std::f64::consts::PI,
                scale_h,
                false,
            )
        } else {
            let (stand_x, stand_z) = if region.is_some() {
                let fwd_x = -br.vehicle.yaw.sin();
                let fwd_z = -br.vehicle.yaw.cos();
                let right_x = br.vehicle.yaw.cos();
                let right_z = -br.vehicle.yaw.sin();
                (
                    br.vehicle.x + right_x * 4.2 - fwd_x * 2.8,
                    br.vehicle.z + right_z * 4.2 - fwd_z * 2.8,
                )
            } else {
                (-17.85, 22.8)
            };
            let gy = live_ground_at(stand_x, stand_z, region);
            ([stand_x, gy, stand_z], br.player_explorer.facing_yaw, scale_h, false)
        }
    })
}
