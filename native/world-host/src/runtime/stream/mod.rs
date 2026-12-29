//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! EWM streaming boot (PR6a/6b). Woodland scene graph is Q42 (CBOR-LD).
//! Flag off fails closed to the reading view; it does not fetch scene.json.
//! Camera-move SelectionIntent recompile is [`selection`].

mod admit_fetch;
pub(in crate::runtime) mod cache;
mod catchment_catalog;
mod catchment_fetch;
mod catchment_loop;
mod catchment_plan;
mod catchment_rhizo;
mod catchment_setup;
mod catchment_snapshot;
mod catchment_upload;
mod first_paint;
mod first_paint_extras;
#[allow(dead_code)]
mod flag;
pub(in crate::runtime) mod hooks;
mod rdf;
#[allow(dead_code)]
pub mod selection;
pub(in crate::runtime) mod slot_sync;
pub(in crate::runtime) mod slot_sync_materials;
pub(in crate::runtime) mod species_lod;
#[cfg(test)]
mod tests;
#[allow(dead_code)]
pub(super) mod tiles;
#[allow(dead_code)]
pub mod unload;
mod worker_bridge;

use super::*;
use qualia_core_db::bundle::stream::plan::EntryFamily;
use qualia_core_db::container_10d::MAGIC_10D;
use qualia_core_db::net::qdnf::types::StrongDigest;

pub const EWM_CACHE_NAME: &str = "webizen-ewm-v2-content-addressed";
pub const CATCHMENT_PLACE_Q42: &str = "/data/ewm/places/se-australia-catchment.q42";
pub const CATCHMENT_TERRAIN_LOD0_ID: &str = "catchment-600m-lod0";
pub const CATCHMENT_TERRAIN_LOD1_ID: &str = "catchment-600m-lod1";
pub const CATCHMENT_WATER_ID: &str = "catchment-600m-water";

pub const TIER_B_HERO_LOD0_MAX_BYTES: u64 = 4 * 1024 * 1024;
pub const FORCE_TICK_COALESCE_MS: f64 = 450.0;

pub(in crate::runtime) use cache::admit_and_cache_hmc_10d;
pub use cache::{
    canonicalize_catalog_asset_path, prioritize_asset_candidates,
};
pub(crate) use cache::configured_asset_cdn_origin;
pub(in crate::runtime) use catchment_loop::spawn_catchment_streaming_loop;
pub use first_paint::load_first_paint;
pub(in crate::runtime) use hooks::request_coalesced_force_tick;
pub(in crate::runtime) use species_lod::upload_has_catchment_terrain;

/// Pure Rust evaluation of the EWM streaming toggle.
/// Enabled by default unless `?ewm=0` or `data-ewm-streaming="0"` is explicitly passed.
/// Explicit query parameters (`?ewm=0` / `?ewm=1`) take precedence over the canvas attribute.
pub fn ewm_streaming_enabled(query: &str, data_attr: Option<&str>) -> bool {
    let q = query.trim_start_matches('?');
    let mut query_override = None;
    for part in q.split('&') {
        if part == "ewm=0" {
            query_override = Some(false);
        } else if part == "ewm=1" {
            query_override = Some(true);
        }
    }
    if let Some(enabled) = query_override {
        return enabled;
    }
    match data_attr {
        Some("0") => false,
        Some("1") => true,
        _ => true,
    }
}

pub fn ewm_query_enabled(query: &str, canvas: &HtmlCanvasElement) -> bool {
    let attr = canvas.get_attribute("data-ewm-streaming");
    ewm_streaming_enabled(query, attr.as_deref())
}

/// Per-frame instanced triangle submission budget scaled by hardware capability tier:
/// - `TierA` (discrete workstation/desktop WebGPU): `4_500_000` triangles
/// - `TierB` (integrated laptop iGPU / mobile WebGPU): `1_400_000` triangles
/// - `TierC` (WebGL2 / mobile WebGL2 / software fallback): `550_000` triangles
pub fn instanced_draw_budget_for_tier(tier_id: &str) -> u64 {
    match tier_id.trim().to_ascii_lowercase().as_str() {
        "tier-a" | "tiera" | "tier_a" | "a" => 4_500_000,
        "tier-b" | "tierb" | "tier_b" | "b" => 1_400_000,
        _ => 550_000,
    }
}

pub(super) async fn sleep_ms(ms: i32) {
    let promise = js_sys::Promise::new(&mut |resolve, _reject| {
        if let Some(win) = web_sys::window() {
            let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
        } else {
            let _ = resolve.call0(&JsValue::NULL);
        }
    });
    let _ = JsFuture::from(promise).await;
}

/// Yield back to the browser event loop until the next `requestAnimationFrame` boundary
/// (bounded by a 32 ms timer fallback so backgrounded tabs never stall) (`WP-02`).
#[allow(dead_code)]
pub(super) async fn next_animation_frame() {
    let promise = js_sys::Promise::new(&mut |resolve, _reject| {
        if let Some(win) = web_sys::window() {
            let _ = win.request_animation_frame(&resolve);
            let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 32);
        } else {
            let _ = resolve.call0(&JsValue::NULL);
        }
    });
    let _ = JsFuture::from(promise).await;
}

pub(super) fn parse_hex48(hex: &str) -> Result<StrongDigest, JsValue> {
    if hex.len() != 96 {
        return Err(err("EWM candidate digest must be 96 hex characters"));
    }
    let mut out = [0u8; 48];
    for i in 0..48 {
        out[i] = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).map_err(err)?;
    }
    StrongDigest::from_bytes(&out).map_err(err)
}

pub(super) fn family_from_magic(bytes: &[u8]) -> Result<EntryFamily, JsValue> {
    if bytes.len() >= 4 && bytes[..4] == MAGIC_10D {
        Ok(EntryFamily::TenD)
    } else {
        Err(err("EWM family re-check failed: expected 10d magic"))
    }
}
