//! Boot-time VibeScript source resolution and `taxi-park.q42` enhancement helpers.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;

pub(super) const SPATIAL_GRAPH_VOLUME: &str = "/data/ewm/spatial-graph.q42";
pub(super) const DEFAULT_PUBLIC_REALM_VOLUME: &str = "/data/ewm/realms/public-field-atlas.q42";
pub(super) const DEFAULT_CAMP_LOGIC_VOLUME: &str = "/data/ewm/camp.q42";
#[allow(dead_code)]
pub(super) const DEFAULT_TAXI_PARK_VOLUME: &str = "/data/ewm/space-camp/taxi-park.q42";
const TAXI_PARK_FRAGMENT_IRI: &str = "https://webizen.au/catalog/space-camp-taxi-park";
const SCENE_PLACEMENT_KIND: &str = "https://webizen.au/scene/placement";

/// LW-06: one-line fetch of `/data/ewm/places/<id>.q42` when it differs from the default realm.
pub(in super::super) fn place_scene_volume_if_differs(place_id: &str) -> Option<String> {
    if place_id.is_empty()
        || !place_id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return None;
    }
    let url = format!("/data/ewm/places/{place_id}.q42");
    if url == DEFAULT_PUBLIC_REALM_VOLUME {
        None
    } else {
        Some(url)
    }
}

/// LW-06: admit a logic volume only when it is not the default camp logic volume.
#[allow(dead_code)]
pub(in super::super) fn place_logic_volume_if_differs(url: Option<&str>) -> Option<String> {
    let url = url.filter(|u| !u.is_empty() && *u != DEFAULT_CAMP_LOGIC_VOLUME)?;
    Some(url.to_string())
}

/// Resolve inline `<script type="application/vnd.qualia.vibescript">` (or `application/x-vibe`)
/// when a public website embeds its no-login realm boot script directly in HTML.
pub(super) fn read_inline_realm_vibescript() -> Option<String> {
    let doc = super::super::doc();
    if let Some(el) = doc.get_element_by_id("webizen-realm-vibe") {
        let txt = el.text_content().unwrap_or_default();
        if !txt.trim().is_empty() {
            return Some(txt);
        }
    }
    if let Ok(Some(el)) = doc.query_selector(
        "script[type='application/vnd.qualia.vibescript'], script[type='application/x-vibe']",
    ) {
        let txt = el.text_content().unwrap_or_default();
        if !txt.trim().is_empty() {
            return Some(txt);
        }
    }
    None
}

/// SPACE-06 sidecar: Enhancement members from taxi-park.q42 as extra static scene assets.
/// Project the realm scene graph first so taxi index 0 cannot reorder first-paint organs.
pub(super) fn append_space_camp_enhancement_assets(host: &PoetSnapshot, scene: &mut Scene) {
    let Ok(index) = super::super::knowledge::QuinIndex::from_host(host) else {
        return;
    };
    let kind_pred = format!("{}kind", super::super::knowledge::REL);
    for uri in index.rel(TAXI_PARK_FRAGMENT_IRI, "hasEnhancementAsset") {
        let kind = index
            .many(&uri, &kind_pred)
            .into_iter()
            .next()
            .unwrap_or_default();
        if kind != super::super::knowledge::SCENE_ASSET {
            continue;
        }
        let Ok(id) = index.text(&uri, "id") else {
            continue;
        };
        if id == "ocs-star-taxi" || scene.assets.iter().any(|a| a.id == id) {
            continue;
        }
        let Ok(url) = index.text(&uri, "url") else {
            continue;
        };
        let Ok(sha256) = index.text(&uri, "sha256") else {
            continue;
        };
        let colour = index
            .f32x4(&uri, ["colourR", "colourG", "colourB", "colourA"])
            .unwrap_or([1.0, 1.0, 1.0, 1.0]);
        let mut placements = Vec::new();
        for p_uri in index.rel(&uri, "hasPlacement") {
            let p_kind = index
                .many(&p_uri, &kind_pred)
                .into_iter()
                .next()
                .unwrap_or_default();
            if p_kind != SCENE_PLACEMENT_KIND {
                continue;
            }
            let Ok(pid) = index.text(&p_uri, "id") else {
                continue;
            };
            let Ok(translation) = index.f64x3(&p_uri, "translation") else {
                continue;
            };
            let Ok(rotation) = index.f64x4(
                &p_uri,
                ["rotationX", "rotationY", "rotationZ", "rotationW"],
            ) else {
                continue;
            };
            let Ok(scale) = index.f64x3(&p_uri, "scale") else {
                continue;
            };
            placements.push(super::super::instances::Placement {
                id: pid,
                translation,
                rotation,
                scale,
            });
        }
        scene.assets.push(Asset {
            id,
            url,
            colour,
            sha256,
            placements,
        });
    }
}

pub(crate) fn scene_asset_object(asset: &Asset, raw: &[u8]) -> Result<JsValue, JsValue> {
    let value = js_sys::Object::new();
    js_sys::Reflect::set(&value, &"bytes".into(), &js_sys::Uint8Array::from(raw))?;
    js_sys::Reflect::set(&value, &"id".into(), &asset.id.clone().into())?;
    for (name, channel) in ["r", "g", "b", "a"].iter().zip(asset.colour) {
        js_sys::Reflect::set(&value, &(*name).into(), &JsValue::from_f64(channel as f64))?;
    }
    Ok(value.into())
}

pub(super) async fn resolve_boot_vibe(
    canvas: &HtmlCanvasElement,
) -> Result<(String, Vec<u8>), JsValue> {
    let explicit_vibe_attr = canvas
        .get_attribute("data-boot-vibe")
        .or_else(|| canvas.get_attribute("data-vibe"))
        .filter(|s| !s.trim().is_empty());
    if explicit_vibe_attr.as_deref() == Some("inline") {
        let inline_src = read_inline_realm_vibescript().ok_or_else(|| {
            err("data-boot-vibe='inline' specified but no inline VibeScript <script> found")
        })?;
        Ok((
            "inline:application/vnd.qualia.vibescript".to_string(),
            inline_src.into_bytes(),
        ))
    } else if let Some(url) = explicit_vibe_attr {
        let raw = bytes(&url, 512 * 1024).await?;
        Ok((url, raw))
    } else if let Some(inline_src) = read_inline_realm_vibescript() {
        Ok((
            "inline:application/vnd.qualia.vibescript".to_string(),
            inline_src.into_bytes(),
        ))
    } else if let Ok(raw) = bytes("/realms/public-field-atlas.vibe", 512 * 1024).await {
        Ok(("/realms/public-field-atlas.vibe".to_string(), raw))
    } else {
        let fallback = "/world/field-study.vibe".to_string();
        let raw = bytes(&fallback, 512 * 1024).await?;
        Ok((fallback, raw))
    }
}
