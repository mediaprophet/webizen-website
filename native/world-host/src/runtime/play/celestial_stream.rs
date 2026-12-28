// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Celestial globe, EVA pilot, and booster plume streaming.

#![allow(unused_imports)]

use super::super::federation::resolve_in_repo_manifest_digest;
use super::super::verified_digest::VerifiedSha256;
use super::super::*;
use super::prelude::*;
use super::*;

#[cfg(target_arch = "wasm32")]
fn resolve_verified_celestial_sha(w: &World, id: &str, url: &str) -> Option<VerifiedSha256> {
    w.scene
        .assets
        .iter()
        .find(|a| a.id == id)
        .and_then(|a| VerifiedSha256::from_hex(&a.sha256).ok())
        .or_else(|| VerifiedSha256::from_hex(&super::super::cartridge_expected_sha256(id)).ok())
        .or_else(|| resolve_in_repo_manifest_digest(id, url))
}

pub(super) fn request_celestial_stream(state: &Shared, w: &World) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (state, w);
    }
    #[cfg(target_arch = "wasm32")]
    {
        let regime = super::super::locomotion::current_regime();
        if regime == ScaleRegime::LocalEnu {
            return;
        }
        let mut missing: Vec<Asset> = Vec::new();
        if super::super::space_taxi::is_boarded()
            && !celestial_has_id(w, super::super::space_taxi::PLAYABLE_SLUG)
        {
            let existing = w
                .scene
                .assets
                .iter()
                .find(|a| a.id == super::super::space_taxi::PLAYABLE_SLUG);
            let url = existing
                .map(|a| a.url.clone())
                .unwrap_or_else(|| "/poiesis/ocs-star-taxi/dist/ocs-star-taxi.10d".to_string());
            if let Some(sha) =
                resolve_verified_celestial_sha(w, super::super::space_taxi::PLAYABLE_SLUG, &url)
            {
                missing.push(Asset {
                    id: super::super::space_taxi::PLAYABLE_SLUG.to_string(),
                    url,
                    colour: [1.0, 1.0, 1.0, 1.0],
                    sha256: sha.to_hex(),
                    placements: Vec::new(),
                });
            }
        }
        if super::super::space_taxi::is_boarded()
            && !celestial_has_id(w, super::super::space_taxi::EVA_PILOT_SLUG)
        {
            let existing = w
                .scene
                .assets
                .iter()
                .find(|a| a.id == super::super::space_taxi::EVA_PILOT_SLUG);
            let url = existing
                .map(|a| a.url.clone())
                .unwrap_or_else(|| super::super::space_taxi::EVA_PILOT_URL.to_string());
            if let Some(sha) =
                resolve_verified_celestial_sha(w, super::super::space_taxi::EVA_PILOT_SLUG, &url)
            {
                missing.push(Asset {
                    id: super::super::space_taxi::EVA_PILOT_SLUG.to_string(),
                    url,
                    colour: [1.0, 1.0, 1.0, 1.0],
                    sha256: sha.to_hex(),
                    placements: Vec::new(),
                });
            }
        }
        if !celestial_has_id(w, super::super::space_taxi::BOOSTER_PLUME_SLUG) {
            let existing = w
                .scene
                .assets
                .iter()
                .find(|a| a.id == super::super::space_taxi::BOOSTER_PLUME_SLUG);
            let url = existing
                .map(|a| a.url.clone())
                .unwrap_or_else(|| super::super::space_taxi::BOOSTER_PLUME_URL.to_string());
            if let Some(sha) = resolve_verified_celestial_sha(
                w,
                super::super::space_taxi::BOOSTER_PLUME_SLUG,
                &url,
            ) {
                missing.push(Asset {
                    id: super::super::space_taxi::BOOSTER_PLUME_SLUG.to_string(),
                    url,
                    colour: [1.0, 1.0, 1.0, 1.0],
                    sha256: sha.to_hex(),
                    placements: Vec::new(),
                });
            }
        }
        let (prop_attachments, chassis_prefix, flying_craft) = PLAY_BRIDGE.with(|b| {
            let br = b.borrow();
            let s = &br.convertible_craft.spec;
            (
                vec![
                    (s.pods_slug.clone(), s.pods_url.clone()),
                    (s.ion_plume_slug.clone(), s.ion_plume_url.clone()),
                    (s.warp_bubble_slug.clone(), s.warp_bubble_url.clone()),
                    (s.nav_guide_slug.clone(), s.nav_guide_url.clone()),
                ],
                s.chassis_asset_prefix.clone(),
                br.convertible_craft.flight_enabled,
            )
        });
        for (slug, default_url) in prop_attachments {
            if !celestial_has_id(w, &slug) {
                let existing = w.scene.assets.iter().find(|a| a.id == slug);
                let url = existing.map(|a| a.url.clone()).unwrap_or(default_url);
                if let Some(sha) = resolve_verified_celestial_sha(w, &slug, &url) {
                    missing.push(Asset {
                        id: slug,
                        url,
                        colour: [1.0, 1.0, 1.0, 1.0],
                        sha256: sha.to_hex(),
                        placements: Vec::new(),
                    });
                }
            }
        }
        if flying_craft {
            for car_part in w
                .scene
                .assets
                .iter()
                .filter(|a| a.id.starts_with(&chassis_prefix))
            {
                if !celestial_has_id(w, &car_part.id) {
                    if let Ok(sha) = VerifiedSha256::from_hex(&car_part.sha256) {
                        missing.push(Asset {
                            id: car_part.id.clone(),
                            url: car_part.url.clone(),
                            colour: car_part.colour,
                            sha256: sha.to_hex(),
                            placements: Vec::new(),
                        });
                    }
                }
            }
        }
        for spec in super::super::celestial_bodies::bodies_for_regime(regime) {
            if spec.mesh_id != super::super::celestial_bodies::MESH_EARTH_ATMOSPHERE
                && !celestial_has_id(w, spec.mesh_id)
            {
                let mut asset = spec.to_scene_asset();
                if VerifiedSha256::from_hex(&asset.sha256).is_err() {
                    if let Some(sha) = resolve_verified_celestial_sha(w, &asset.id, &asset.url) {
                        asset.sha256 = sha.to_hex();
                    } else {
                        continue;
                    }
                }
                missing.push(asset);
            }
        }
        let attempted = PLAY_BRIDGE.with(|b| b.borrow().celestial_stream_attempted.clone());
        missing.retain(|a| !attempted.contains(&a.id));
        if missing.is_empty() {
            return;
        }
        const MAX_CELESTIAL_BATCH: usize = 4;
        if missing.len() > MAX_CELESTIAL_BATCH {
            missing.truncate(MAX_CELESTIAL_BATCH);
        }
        let inflight = PLAY_BRIDGE.with(|b| b.borrow().celestial_stream_inflight);
        if inflight {
            return;
        }
        PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            br.celestial_stream_inflight = true;
            for asset in &missing {
                br.celestial_stream_attempted.insert(asset.id.clone());
            }
        });
        let s = state.clone();
        let dw = PLAY_BRIDGE.with(|b| b.borrow().dynamic_world.clone());
        wasm_bindgen_futures::spawn_local(async move {
            for asset in missing {
                match super::super::dynamic_world::fetch_and_mount_dynamic_mesh(
                    "space-camp-celestial",
                    asset,
                    0,
                    &s,
                    &dw,
                )
                .await
                {
                    Ok(rec) => {
                        web_sys::console::log_1(&super::super::err(format!(
                            "celestial {} uploaded_to_portal={} bytes={}",
                            rec.id, rec.uploaded_to_portal, rec.bytes
                        )));
                    }
                    Err(error) => web_sys::console::warn_1(&error),
                }
            }
            PLAY_BRIDGE.with(|b| b.borrow_mut().celestial_stream_inflight = false);
        });
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn request_local_pilot_stream(_state: &Shared, _w: &World) {}

#[cfg(target_arch = "wasm32")]
pub(super) fn request_local_pilot_stream(state: &Shared, w: &World) {
    let has_scene_asset = w
        .scene
        .assets
        .iter()
        .any(|a| a.id == super::super::space_taxi::EVA_PILOT_SLUG);
    let mounted = if w.resident_js_assets.is_some() {
        has_scene_asset
            && super::super::dynamic_world::resident_has_id(
                w,
                super::super::space_taxi::EVA_PILOT_SLUG,
            )
    } else if has_scene_asset {
        let in_upload = w
            .upload
            .get("parts")
            .and_then(Value::as_array)
            .map(|parts| {
                parts.iter().any(|p| {
                    p.get("id").and_then(Value::as_str)
                        == Some(super::super::space_taxi::EVA_PILOT_SLUG)
                })
            })
            .unwrap_or(false);
        let queued_for_ewm = w.ewm.is_some()
            && w.scene.assets.iter().any(|a| {
                a.id == super::super::space_taxi::EVA_PILOT_SLUG
                    && VerifiedSha256::from_hex(&a.sha256).is_ok()
            });
        in_upload || queued_for_ewm
    } else {
        false
    };
    if mounted {
        return;
    }
    let Some(verified_sha) = resolve_verified_celestial_sha(
        w,
        super::super::space_taxi::EVA_PILOT_SLUG,
        super::super::space_taxi::EVA_PILOT_URL,
    ) else {
        return;
    };
    let inflight = PLAY_BRIDGE.with(|b| b.borrow().local_pilot_stream_inflight);
    if inflight {
        return;
    }
    PLAY_BRIDGE.with(|b| b.borrow_mut().local_pilot_stream_inflight = true);
    let s = state.clone();
    let dw = PLAY_BRIDGE.with(|b| b.borrow().dynamic_world.clone());
    let asset = Asset {
        id: super::super::space_taxi::EVA_PILOT_SLUG.to_string(),
        url: super::super::space_taxi::EVA_PILOT_URL.to_string(),
        colour: [1.0, 1.0, 1.0, 1.0],
        sha256: verified_sha.to_hex(),
        placements: Vec::new(),
    };
    wasm_bindgen_futures::spawn_local(async move {
        match super::super::dynamic_world::fetch_and_mount_dynamic_mesh(
            "space-camp-local",
            asset,
            0,
            &s,
            &dw,
        )
        .await
        {
            Ok(rec) => {
                web_sys::console::log_1(&super::super::err(format!(
                    "local pilot {} uploaded_to_portal={} bytes={}",
                    rec.id, rec.uploaded_to_portal, rec.bytes
                )));
            }
            Err(error) => web_sys::console::warn_1(&error),
        }
        PLAY_BRIDGE.with(|b| b.borrow_mut().local_pilot_stream_inflight = false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn request_local_plume_stream(_state: &Shared, _w: &World) {}

#[cfg(target_arch = "wasm32")]
pub(super) fn request_local_plume_stream(state: &Shared, w: &World) {
    let has_scene_asset = w
        .scene
        .assets
        .iter()
        .any(|a| a.id == super::super::space_taxi::BOOSTER_PLUME_SLUG);
    let mounted = if w.resident_js_assets.is_some() {
        has_scene_asset
            && super::super::dynamic_world::resident_has_id(
                w,
                super::super::space_taxi::BOOSTER_PLUME_SLUG,
            )
    } else if has_scene_asset {
        let in_upload = w
            .upload
            .get("parts")
            .and_then(Value::as_array)
            .map(|parts| {
                parts.iter().any(|p| {
                    p.get("id").and_then(Value::as_str)
                        == Some(super::super::space_taxi::BOOSTER_PLUME_SLUG)
                })
            })
            .unwrap_or(false);
        let queued_for_ewm = w.ewm.is_some()
            && w.scene.assets.iter().any(|a| {
                a.id == super::super::space_taxi::BOOSTER_PLUME_SLUG
                    && VerifiedSha256::from_hex(&a.sha256).is_ok()
            });
        in_upload || queued_for_ewm
    } else {
        false
    };
    if mounted {
        return;
    }
    let Some(verified_sha) = resolve_verified_celestial_sha(
        w,
        super::super::space_taxi::BOOSTER_PLUME_SLUG,
        super::super::space_taxi::BOOSTER_PLUME_URL,
    ) else {
        return;
    };
    let inflight = PLAY_BRIDGE.with(|b| b.borrow().local_plume_stream_inflight);
    if inflight {
        return;
    }
    PLAY_BRIDGE.with(|b| b.borrow_mut().local_plume_stream_inflight = true);
    let s = state.clone();
    let dw = PLAY_BRIDGE.with(|b| b.borrow().dynamic_world.clone());
    let asset = Asset {
        id: super::super::space_taxi::BOOSTER_PLUME_SLUG.to_string(),
        url: super::super::space_taxi::BOOSTER_PLUME_URL.to_string(),
        colour: [1.0, 1.0, 1.0, 1.0],
        sha256: verified_sha.to_hex(),
        placements: Vec::new(),
    };
    wasm_bindgen_futures::spawn_local(async move {
        let _ = super::super::dynamic_world::fetch_and_mount_dynamic_mesh(
            "space-camp-local",
            asset,
            0,
            &s,
            &dw,
        )
        .await;
        PLAY_BRIDGE.with(|b| b.borrow_mut().local_plume_stream_inflight = false);
    });
}
