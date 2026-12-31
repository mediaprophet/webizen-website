// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! WASM async fetch, SHA-256 verification, and active `webizen_gis_bg.wasm` admission helpers for `tile_region`.

#![cfg(target_arch = "wasm32")]

use super::loaded_tile::LoadedTile;
use super::registry::TileRegionRegistry;
use super::types::{HeightfieldEncoding, TileDescriptor, WorldTileIndex, MAX_TILE_ASSET_BYTES};
use super::validation::{
    is_safe_tile_url, is_valid_sha256_lower, validate_tile_descriptor, validate_world_tile_index,
};
use wasm_bindgen::JsValue;

/// Probe `webizen_gis_bg.wasm` capabilities actively so telemetry records real GIS WASM execution.
pub async fn probe_gis_chunk_for_tiles() -> Result<JsValue, JsValue> {
    #[cfg(feature = "qualia-runtime")]
    {
        super::super::gis_ingest::webizen_gis_probe_capabilities().await
    }
    #[cfg(not(feature = "qualia-runtime"))]
    {
        Ok(JsValue::NULL)
    }
}

/// Inspect a COG GeoTIFF buffer via the lazy `webizen_gis_bg.wasm` chunk.
pub async fn inspect_tile_cog_with_wasm(raw: &[u8]) -> Result<JsValue, JsValue> {
    #[cfg(feature = "qualia-runtime")]
    {
        super::super::gis_ingest::webizen_gis_inspect_cog(raw.to_vec()).await
    }
    #[cfg(not(feature = "qualia-runtime"))]
    {
        let _ = raw;
        Ok(JsValue::NULL)
    }
}

/// Decode a GeoTIFF/COG IFD via the lazy `webizen_gis_bg.wasm` chunk.
pub async fn decode_tile_geotiff_with_wasm(raw: &[u8], ifd_index: usize) -> Result<JsValue, JsValue> {
    #[cfg(feature = "qualia-runtime")]
    {
        super::super::gis_ingest::webizen_gis_decode_geotiff(raw, ifd_index).await
    }
    #[cfg(not(feature = "qualia-runtime"))]
    {
        let _ = (raw, ifd_index);
        Ok(JsValue::NULL)
    }
}

/// Inspect a JPEG 2000 (`.jp2`/`GeoJP2`/`GMLJP2`/`.j2k`) tile via `webizen_gis_bg.wasm`.
pub async fn inspect_tile_jpeg2000_with_wasm(raw: &[u8]) -> Result<JsValue, JsValue> {
    #[cfg(feature = "qualia-runtime")]
    {
        super::super::gis_ingest::webizen_gis_inspect_jpeg2000(raw.to_vec()).await
    }
    #[cfg(not(feature = "qualia-runtime"))]
    {
        let _ = raw;
        Ok(JsValue::NULL)
    }
}

/// Fetch and validate a semantic `WorldTileIndex` `yaml-ld-q42` manifest from a same-origin URL.
pub async fn load_world_tile_index(url: &str) -> Result<WorldTileIndex, JsValue> {
    let val = super::super::yaml_ld_file(url, 2 * 1024 * 1024).await?;
    let index: WorldTileIndex = serde_json::from_value(val).map_err(super::super::err)?;
    validate_world_tile_index(&index).map_err(super::super::err)?;
    if let Err(err) = probe_gis_chunk_for_tiles().await {
        web_sys::console::warn_1(&err);
    }
    Ok(index)
}

/// Fetch, SHA-256 verify, and decode a single tile heightfield (`f32le` or `m64`) into a `LoadedTile`.
pub async fn fetch_and_load_tile(desc: &TileDescriptor) -> Result<LoadedTile, JsValue> {
    validate_tile_descriptor(desc).map_err(super::super::err)?;
    let hf = &desc.heightfield;
    let limit = usize::try_from(hf.bytes).map_err(super::super::err)?;
    let raw = super::super::bytes(&hf.url, limit).await?;
    if raw.len() >= 4
        && (raw[..4] == [0x49, 0x49, 0x2A, 0x00]
            || raw[..4] == [0x4D, 0x4D, 0x00, 0x2A]
            || raw[..4] == [0x49, 0x49, 0x2B, 0x00]
            || raw[..4] == [0x4D, 0x4D, 0x00, 0x2B])
    {
        let _ = inspect_tile_cog_with_wasm(&raw).await;
    } else if raw.len() >= 12
        && raw[..12] == [0x00, 0x00, 0x00, 0x0C, b'j', b'P', b' ', b' ', 0x0D, 0x0A, 0x87, 0x0A]
    {
        let _ = inspect_tile_jpeg2000_with_wasm(&raw).await;
    } else if let Err(err) = probe_gis_chunk_for_tiles().await {
        web_sys::console::warn_1(&err);
    }
    if raw.len() as u64 != hf.bytes {
        return Err(super::super::err(format!(
            "Tile '{}' heightfield length mismatch ({} != {})",
            desc.tile_id,
            raw.len(),
            hf.bytes
        )));
    }
    let actual_sha = super::super::hash(&raw);
    if !actual_sha.eq_ignore_ascii_case(&hf.sha256) {
        return Err(super::super::err(format!(
            "Tile '{}' heightfield SHA-256 digest mismatch",
            desc.tile_id
        )));
    }
    match hf.encoding {
        HeightfieldEncoding::F32le => {
            LoadedTile::from_f32le(desc.clone(), &raw).map_err(super::super::err)
        }
        HeightfieldEncoding::M64 => {
            LoadedTile::from_m64(desc.clone(), &raw).map_err(super::super::err)
        }
    }
}

/// Fetch a declared tile by `tile_id`, verify SHA-256, and insert it into `registry`.
pub async fn load_tile_into_registry(
    registry: &mut TileRegionRegistry,
    tile_id: &str,
) -> Result<(), JsValue> {
    let desc = registry
        .descriptor(tile_id)
        .cloned()
        .ok_or_else(|| super::super::err(format!("Unknown tile_id '{tile_id}'")))?;
    let loaded = fetch_and_load_tile(&desc).await?;
    registry.insert_tile(loaded).map_err(super::super::err)?;
    Ok(())
}

/// Fetch and verify a tile's optional `.10d` mesh or scenery asset via SHA-256 + admission check.
pub async fn fetch_verified_tile_10d(
    asset_id: &str,
    url: &str,
    expected_sha256: &str,
    declared_bytes: u64,
) -> Result<Vec<u8>, JsValue> {
    if !is_safe_tile_url(url) {
        return Err(super::super::err(format!(
            "Tile asset '{asset_id}' url '{url}' rejected"
        )));
    }
    if !is_valid_sha256_lower(expected_sha256) {
        return Err(super::super::err(format!(
            "Tile asset '{asset_id}' invalid sha256"
        )));
    }
    if !(1..=MAX_TILE_ASSET_BYTES).contains(&declared_bytes) {
        return Err(super::super::err(format!(
            "Tile asset '{asset_id}' bytes {declared_bytes} exceeds 24 MiB cap"
        )));
    }
    let limit = usize::try_from(declared_bytes).map_err(super::super::err)?;
    let raw = super::super::bytes(url, limit).await?;
    if raw.len() as u64 != declared_bytes {
        return Err(super::super::err(format!(
            "Tile asset '{asset_id}' length mismatch ({} != {declared_bytes})",
            raw.len()
        )));
    }
    if !super::super::hash(&raw).eq_ignore_ascii_case(expected_sha256) {
        return Err(super::super::err(format!(
            "Tile asset '{asset_id}' SHA-256 digest mismatch"
        )));
    }
    super::super::admission::check(asset_id, &raw)?;
    Ok(raw)
}
