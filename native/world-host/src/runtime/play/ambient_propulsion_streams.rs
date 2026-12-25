//! Local ambient wildlife and convertible craft propulsion kit mesh streaming.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn request_local_ambient_wildlife_stream(_state: &Shared, _w: &World) {}

#[cfg(target_arch = "wasm32")]
pub(super) fn request_local_ambient_wildlife_stream(state: &Shared, w: &World) {
    if super::super::locomotion::current_regime() != ScaleRegime::LocalEnu {
        return;
    }
    if w.resident_js_assets.is_none() && w.ewm.is_none() {
        return;
    }
    // Skip if a primary scene SKL1/SKL2 fauna pack is already loaded in this scene
    if w.scene
        .assets
        .iter()
        .any(|a| {
            !a.id.starts_with("ambient-")
                && !a.id.contains("explorer")
                && !a.url.contains("explorer-")
                && (a.url.contains("skl1") || a.url.contains("skl2"))
        })
    {
        return;
    }
    let snap = super::super::proximity_scheduler::current_activity_snapshot();
    if !snap.should_prefetch_wildlife {
        return;
    }
    let candidates = [
        (
            snap.policy.magpie_slug.clone(),
            snap.policy.magpie_url.clone(),
            snap.policy.magpie_sha256.clone(),
        ),
        (
            snap.policy.kangaroo_graze_slug.clone(),
            snap.policy.kangaroo_graze_url.clone(),
            snap.policy.kangaroo_graze_sha256.clone(),
        ),
        (
            snap.policy.kangaroo_play_slug.clone(),
            snap.policy.kangaroo_play_url.clone(),
            snap.policy.kangaroo_play_sha256.clone(),
        ),
    ];
    let mut missing: Vec<Asset> = Vec::new();
    for (slug, url, sha256) in candidates {
        if slug.is_empty() || url.is_empty() {
            continue;
        }
        let has_scene_asset = w.scene.assets.iter().any(|a| a.id == slug);
        let mounted = if w.resident_js_assets.is_some() {
            has_scene_asset && super::super::dynamic_world::resident_has_id(w, &slug)
        } else {
            has_scene_asset
        };
        if !mounted {
            missing.push(Asset {
                id: slug.clone(),
                url,
                colour: [1.0, 1.0, 1.0, 1.0],
                sha256,
                placements: vec![super::super::instances::Placement {
                    id: format!("{slug}-0"),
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
    let inflight_or_done = PLAY_BRIDGE.with(|b| {
        let br = b.borrow();
        br.local_ambient_wildlife_inflight || br.local_ambient_wildlife_attempted
    });
    if inflight_or_done {
        return;
    }
    PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        br.local_ambient_wildlife_inflight = true;
        br.local_ambient_wildlife_attempted = true;
    });
    let s = state.clone();
    let dw = PLAY_BRIDGE.with(|b| b.borrow().dynamic_world.clone());
    wasm_bindgen_futures::spawn_local(async move {
        for asset in missing {
            let _ = super::super::dynamic_world::fetch_and_mount_dynamic_mesh(
                "ambient-wildlife-local",
                asset,
                0,
                &s,
                &dw,
            )
            .await;
        }
        PLAY_BRIDGE.with(|b| b.borrow_mut().local_ambient_wildlife_inflight = false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn request_local_propulsion_kit_stream(_state: &Shared, _w: &World) {}

#[cfg(target_arch = "wasm32")]
pub(super) fn request_local_propulsion_kit_stream(state: &Shared, w: &World) {
    let attachments = PLAY_BRIDGE.with(|b| {
        let s = &b.borrow().convertible_craft.spec;
        vec![
            (s.pods_slug.clone(), s.pods_url.clone()),
            (s.ion_plume_slug.clone(), s.ion_plume_url.clone()),
            (s.warp_bubble_slug.clone(), s.warp_bubble_url.clone()),
            (s.nav_guide_slug.clone(), s.nav_guide_url.clone()),
        ]
    });
    let mut missing: Vec<Asset> = Vec::new();
    for (slug, url) in attachments {
        let has_scene_asset = w.scene.assets.iter().any(|a| a.id == slug);
        let mounted = if w.resident_js_assets.is_some() {
            has_scene_asset && super::super::dynamic_world::resident_has_id(w, &slug)
        } else {
            has_scene_asset
        };
        if !mounted {
            missing.push(Asset {
                id: slug,
                url,
                colour: [1.0, 1.0, 1.0, 1.0],
                sha256: String::new(),
                placements: Vec::new(),
            });
        }
    }
    if missing.is_empty() {
        return;
    }
    let inflight = PLAY_BRIDGE.with(|b| b.borrow().local_propulsion_stream_inflight);
    if inflight {
        return;
    }
    PLAY_BRIDGE.with(|b| b.borrow_mut().local_propulsion_stream_inflight = true);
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
        PLAY_BRIDGE.with(|b| b.borrow_mut().local_propulsion_stream_inflight = false);
    });
}
