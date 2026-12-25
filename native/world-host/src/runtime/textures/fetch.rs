//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Async texture hydration and catchment multi-kingdom PBR texture fetching.

use super::super::*;
use super::probe::{
    candidate_texture_urls_for_asset, detect_texture_mime, extract_slug_from_asset_url,
};
use super::Texture;
use std::collections::{BTreeMap, BTreeSet};

const TEXTURE_FETCH_BATCH_SIZE: usize = 8;

async fn fetch_texture_batch(batch: &[String]) -> Vec<Result<Vec<u8>, JsValue>> {
    let promises = js_sys::Array::new();
    let slots: Vec<Rc<RefCell<Option<Result<Vec<u8>, JsValue>>>>> = batch
        .iter()
        .map(|url| {
            let slot = Rc::new(RefCell::new(None));
            let slot_clone = slot.clone();
            let fetch_url = url.clone();
            let p = wasm_bindgen_futures::future_to_promise(async move {
                let res = bytes(&fetch_url, 16 * 1024 * 1024).await;
                *slot_clone.borrow_mut() = Some(res);
                Ok(JsValue::UNDEFINED)
            });
            promises.push(&p);
            slot
        })
        .collect();
    let _ = JsFuture::from(js_sys::Promise::all(&promises)).await;
    slots
        .into_iter()
        .map(|slot| {
            slot.borrow_mut()
                .take()
                .unwrap_or_else(|| Err(err("Texture fetch batch dropped result")))
        })
        .collect()
}

pub(in crate::runtime) async fn hydrate(
    portal: &mut QualiaPortal,
    canvas: &HtmlCanvasElement,
    textures: &[Texture],
) -> Result<Value, JsValue> {
    if textures.len() > 128 {
        return Err(err("Native world exceeds 128 texture dependencies"));
    }
    let mut seen = BTreeSet::new();
    let mut validated: Vec<&Texture> = Vec::with_capacity(textures.len());
    for texture in textures {
        if texture.role > 3
            || !matches!(
                texture.mime_type.as_str(),
                "image/png" | "image/jpeg" | "image/ktx2"
            )
        {
            return Err(err("Unsupported native texture role or MIME type"));
        }
        let cutoff = texture.cutoff.unwrap_or(0.5);
        if !cutoff.is_finite() || !(0.0..=1.0).contains(&cutoff) {
            return Err(err("Invalid texture alpha cutoff"));
        }
        if !seen.insert((texture.sha256.clone(), texture.role, cutoff.to_bits())) {
            return Err(err("Duplicate native texture dependency"));
        }
        validated.push(texture);
    }

    let mut total = 0usize;
    let mut resident_count = 0usize;
    let mut skipped_count = 0usize;
    let mut receipts = Vec::with_capacity(validated.len());
    for chunk in validated.chunks(TEXTURE_FETCH_BATCH_SIZE) {
        let urls: Vec<String> = chunk.iter().map(|t| t.url.clone()).collect();
        let fetched_batch = fetch_texture_batch(&urls).await;
        for (texture, fetched) in chunk.iter().zip(fetched_batch.into_iter()) {
            let cutoff = texture.cutoff.unwrap_or(0.5);
            text(
                "native-world-status",
                &format!(
                    "Opening native material maps — {} of {}",
                    receipts.len() + 1,
                    validated.len()
                ),
            );
            let encoded = fetched?;
            total += encoded.len();
            if total > 256 * 1024 * 1024 {
                return Err(err("Native texture dependencies exceed 256 MiB"));
            }
            let digest: [u8; 32] = Sha256::digest(&encoded).into();
            if hash(&encoded) != texture.sha256 {
                return Err(err(format!("Texture digest mismatch: {}", texture.url)));
            }
            let uploaded = portal.load_texture_encoded(
                &digest,
                &texture.mime_type,
                texture.role,
                cutoff,
                &encoded,
            )?;
            let admission_note = if uploaded {
                resident_count += 1;
                "admitted"
            } else {
                skipped_count += 1;
                if skipped_count == 1 {
                    web_sys::console::warn_1(
                        &format!(
                            "[webizen::textures] GPU texture upload skipped on active fallback/WebGL2 backend (meshes continue drawing): {}",
                            texture.url
                        )
                        .into(),
                    );
                }
                "gpu-texture-upload-skipped-mesh-fallback"
            };
            // Yield back to the browser event loop via timer macrotask so slow GPU frames
            // never stall startup or catchment texture hydration.
            super::super::stream::sleep_ms(2).await;
            receipts.push(json!({
                "url": texture.url,
                "sha256": texture.sha256,
                "mime_type": texture.mime_type,
                "role": texture.role,
                "cutoff": cutoff,
                "encoded_bytes": encoded.len(),
                "native_resident": uploaded,
                "admission_note": admission_note,
            }));
        }
        let _ = portal.tick(canvas.clone(), 0.016);
    }
    let diagnostic_note = if skipped_count > 0 {
        let msg = format!(
            "Skipped {skipped_count} of {} GPU texture uploads on fallback/WebGL2 backend; verified digests and continuing mesh render",
            receipts.len()
        );
        web_sys::console::info_1(&format!("[webizen::textures] {msg}").into());
        Value::String(msg)
    } else {
        Value::Null
    };
    Ok(json!({
        "loader": "QualiaPortal::load_texture_encoded",
        "count": receipts.len(),
        "native_resident_count": resident_count,
        "skipped_count": skipped_count,
        "diagnostic_note": diagnostic_note,
        "encoded_bytes": total,
        "dependencies": receipts,
    }))
}

/// Fetch unhydrated content-addressed PBR textures using optional `slug -> kingdom` metadata
/// from the admitted catalog (`flora`, `fungi`, `lichen`, `bryophyte`, `kelp`, `fauna`, `poiesis`).
pub(in crate::runtime) async fn fetch_catchment_textures_with_kingdoms(
    refs: &[(Option<String>, [u8; 32], u8, f32)],
    already_loaded: &BTreeSet<([u8; 32], u8)>,
    species_kingdoms: &BTreeMap<String, String>,
) -> Vec<([u8; 32], &'static str, u8, f32, Vec<u8>)> {
    let mut out = Vec::new();
    let mut seen_this_batch: BTreeSet<([u8; 32], u8)> = BTreeSet::new();
    for (asset_url, digest, role, cutoff) in refs {
        let digest = *digest;
        let role = *role;
        let cutoff = *cutoff;
        if already_loaded.contains(&(digest, role)) || !seen_this_batch.insert((digest, role)) {
            continue;
        }
        let kingdom = asset_url
            .as_deref()
            .and_then(extract_slug_from_asset_url)
            .and_then(|slug| species_kingdoms.get(&slug).map(String::as_str));
        let candidates = candidate_texture_urls_for_asset(
            &digest,
            asset_url.as_deref(),
            kingdom,
            role,
            false,
        );
        for url in candidates {
            if let Ok(encoded) = bytes(&url, 8 * 1024 * 1024).await {
                let actual: [u8; 32] = Sha256::digest(&encoded).into();
                if actual == digest {
                    if let Some(mime) = detect_texture_mime(&encoded) {
                        out.push((digest, mime, role, cutoff, encoded));
                        // Yield via timer task during catchment texture verification
                        // so slow GPU frames never stall Stage-0 terrain texture uploads.
                        super::super::stream::sleep_ms(2).await;
                        break;
                    }
                }
            }
        }
    }
    out
}
