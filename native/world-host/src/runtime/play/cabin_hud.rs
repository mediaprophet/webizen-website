// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Cabin HUD snapshot, charted path picker entries, and charted/space dataset loaders.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(crate) fn cabin_hud_live() -> CabinHudLive {
    let regime = super::super::locomotion::current_regime().as_str();
    PLAY_BRIDGE.with(|b| {
        let br = b.borrow();
        let boarded_craft = if br.convertible_craft.flight_enabled {
            Some(br.convertible_craft.spec.craft_slug.clone())
        } else {
            super::super::space_taxi::boarded_craft().map(str::to_string)
        };
        let frame_usri = br
            .ocs_tree
            .get(&br.active_ocs_frame)
            .map(|n| n.usri.clone());
        let (path_id, copilot_line) = match br.path_player.as_ref() {
            Some(p) => (
                p.selected_id().map(str::to_string),
                p.copilot_line().map(str::to_string),
            ),
            None => (None, None),
        };
        CabinHudLive {
            boarded_craft,
            regime,
            active_ocs_frame: br.active_ocs_frame.clone(),
            frame_usri,
            path_id,
            copilot_line,
        }
    })
}

pub(crate) fn charted_path_picker_entries() -> Vec<(String, String)> {
    PLAY_BRIDGE.with(|b| {
        b.borrow()
            .path_player
            .as_ref()
            .map(|p| {
                p.picker_entries()
                    .into_iter()
                    .map(|e| (e.id, e.label))
                    .collect()
            })
            .unwrap_or_default()
    })
}

pub(crate) fn select_charted_path(id: &str) -> bool {
    PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        let Some(player) = br.path_player.as_mut() else {
            return id.is_empty();
        };
        if id.is_empty() {
            player.clear();
            true
        } else {
            player.select(id).is_ok()
        }
    })
}

/// SPACE-10: GPU-instance Earth/Moon/Sun/Starman when `ScaleRegime != LocalEnu`.
/// LocalEnu stows those Enhancement placements; first-paint identities are untouched.

pub(super) fn load_charted_paths(state: &Shared) {
    let s = state.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let Ok(raw) = super::super::bytes(super::super::space_paths::VOLUME_URL, 1024 * 1024).await else {
            return;
        };
        let Ok(mut w) = s.try_borrow_mut() else {
            return;
        };
        if super::super::knowledge::admit(&mut w.host, &raw, "space-paths", "space-paths.q42").is_err() {
            return;
        };
        let Ok(index) = super::super::knowledge::QuinIndex::from_host(&w.host) else {
            return;
        };
        let Ok(player) = super::super::space_paths::PathPlayer::from_index(&index) else {
            return;
        };
        for path in player.paths() {
            super::super::instruments::star_taxi_hud::ingest_copilot_line(&path.id, &path.copilot_line);
        }
        PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            Rc::make_mut(&mut br.ocs_tree).merge_from_quin_index(&index);
            br.path_player = Some(player);
        });
        #[cfg(target_arch = "wasm32")]
        if let Some(win) = web_sys::window() {
            if let Ok(Some(ss)) = win.session_storage() {
                if let Ok(Some(pending)) = ss.get_item("webizen.pending-space-path.v1") {
                    let _ = ss.remove_item("webizen.pending-space-path.v1");
                    let clean = pending.trim();
                    if !clean.is_empty() {
                        super::super::locomotion::with_core_mut(|core| {
                            super::super::space_taxi::ensure_boarded_chase(core);
                        });
                        let _ = select_charted_path(clean);
                    }
                }
            }
        }
    });
}

pub(super) fn load_space_datasets(state: &Shared) {
    // 1. Hydrate full 8-planet + Europa + Titan + Starman JPL Horizons DE441 frame tree from cosmos-catalog.q42
    let s_cos = state.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let Ok(raw) = super::super::bytes("/data/ewm/cosmos-catalog.q42", 1024 * 1024).await else {
            return;
        };
        let Ok(mut w) = s_cos.try_borrow_mut() else {
            return;
        };
        if super::super::knowledge::admit(&mut w.host, &raw, "cosmos-catalog", "cosmos-catalog.q42")
            .is_err()
        {
            return;
        }
        let Ok(index) = super::super::knowledge::QuinIndex::from_host(&w.host) else {
            return;
        };
        PLAY_BRIDGE.with(|b| {
            Rc::make_mut(&mut b.borrow_mut().ocs_tree).merge_from_quin_index(&index);
        });
    });

    // 2. Hydrate 79 Hipparcos/HYG v4.2 navigational stars into the 3D star dome
    wasm_bindgen_futures::spawn_local(async move {
        let Ok(raw) = super::super::bytes(super::super::hyg_star_dome::HYG_VOLUME_URL, 2 * 1024 * 1024).await
        else {
            return;
        };
        if let Ok(dome) = super::super::hyg_star_dome::HygStarDome::from_q42_bytes(&raw) {
            super::super::stellar_octree::sync_dome_into_octree(&dome);
            PLAY_BRIDGE.with(|b| {
                b.borrow_mut().star_dome = dome;
            });
        }
    });

    // 3. Hydrate 5-stage Sun -> L1 -> Canberra space-weather coupling & verify Q42EMF64 header
    let s_swx = state.clone();
    wasm_bindgen_futures::spawn_local(async move {
        if super::super::locomotion::current_regime() == ScaleRegime::LocalEnu {
            super::super::stream::sleep_ms(3000).await;
        }
        if let Ok(raw) = super::super::bytes(
            super::super::instruments::space_weather_hud::VOLUME_URL,
            1024 * 1024,
        )
        .await
        {
            if let Ok(mut w) = s_swx.try_borrow_mut() {
                if super::super::knowledge::admit(
                    &mut w.host,
                    &raw,
                    "space-weather-coupling",
                    "space-weather-coupling.q42",
                )
                .is_ok()
                {
                    if let Ok(index) = super::super::knowledge::QuinIndex::from_host(&w.host) {
                        let _ = super::super::instruments::space_weather_hud::hydrate_from_quin_index(
                            &index,
                        );
                    }
                }
            }
        }
        let emf_prefix = match super::super::hmc_zone_loader::fetch_byte_range(
            super::super::instruments::space_weather_hud::EMF_URL,
            0,
            127,
            8 * 1024 * 1024,
        )
        .await
        {
            Ok(prefix) => Ok(prefix),
            Err(_) => {
                super::super::bytes(
                    super::super::instruments::space_weather_hud::EMF_URL,
                    8 * 1024 * 1024,
                )
                .await
            }
        };
        if let Ok(emf_raw) = emf_prefix {
            if let Some(summary) =
                super::super::instruments::space_weather_hud::verify_emf_header(&emf_raw)
            {
                super::super::instruments::space_weather_hud::mark_emf_verified(summary);
            }
        }
    });
}


