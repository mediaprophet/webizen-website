//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Async texture hydration and catchment multi-kingdom PBR texture fetching.

use super::super::*;
use super::probe::{detect_texture_mime, extract_slug_from_asset_url};
use super::Texture;
use std::collections::{BTreeMap, BTreeSet};

thread_local! {
    static RESIDENT_TEXTURES: RefCell<BTreeSet<[u8; 32]>> = RefCell::new(BTreeSet::new());
}

pub(crate) fn is_texture_resident(digest: &[u8; 32]) -> bool {
    RESIDENT_TEXTURES.with(|s| s.borrow().contains(digest))
}

pub(crate) fn mark_texture_resident(digest: [u8; 32]) {
    RESIDENT_TEXTURES.with(|s| {
        s.borrow_mut().insert(digest);
    });
}

pub(crate) fn unmark_texture_resident(digest: &[u8; 32]) {
    RESIDENT_TEXTURES.with(|s| {
        s.borrow_mut().remove(digest);
    });
}

const TEXTURE_FETCH_BATCH_SIZE: usize = 4;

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
    if textures.len() > 512 {
        return Err(err("Native world exceeds 512 texture dependencies"));
    }
    let mut seen = BTreeSet::new();
    let mut validated: Vec<&Texture> = Vec::with_capacity(textures.len());
    for texture in textures {
        if texture.role > 3
            || !matches!(
                texture.mime_type.as_str(),
                "image/png" | "image/jpeg" | "image/ktx2" | "application/vnd.qualia.emf"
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
            // REQ-RENDER-05 fail-closed texture admission: reject Ok(false) and Err(...) explicitly.
            let (upload_res, encoding_label) = if texture.mime_type == super::EMF_MIME
                || encoded.starts_with(super::EMF_MAGIC)
            {
                let conv = super::decode_emf_to_rgba(&encoded, texture.role).map_err(err)?;
                let res = portal
                    .load_texture_encoded(
                        &digest,
                        "image/png",
                        texture.role,
                        cutoff,
                        &conv.encoded_png,
                    )
                    .map_err(|e| e.as_string().unwrap_or_else(|| format!("{e:?}")));
                (res, "emf->rgba8")
            } else {
                let res = portal
                    .load_texture_encoded(&digest, &texture.mime_type, texture.role, cutoff, &encoded)
                    .map_err(|e| e.as_string().unwrap_or_else(|| format!("{e:?}")));
                (res, texture.mime_type.as_str())
            };
            crate::boot_policy::check_fail_closed_texture_admission(&texture.url, upload_res)
                .map_err(err)?;
            mark_texture_resident(digest);
            resident_count += 1;
            // Yield back to the browser event loop via timer macrotask so slow GPU frames
            // never stall startup or catchment texture hydration.
            super::super::stream::sleep_ms(2).await;
            receipts.push(json!({
                "url": texture.url,
                "sha256": texture.sha256,
                "mime_type": texture.mime_type,
                "encoding": encoding_label,
                "role": texture.role,
                "cutoff": cutoff,
                "encoded_bytes": encoded.len(),
                "native_resident": true,
                "admission_note": "admitted",
            }));
        }
        let _ = portal.tick(
            canvas.clone(),
            crate::boot_policy::frame_dt_s_to_portal_ms(0.016),
        );
    }
    Ok(json!({
        "loader": "QualiaPortal::load_texture_encoded",
        "count": receipts.len(),
        "native_resident_count": resident_count,
        "skipped_count": 0,
        "diagnostic_note": Value::Null,
        "encoded_bytes": total,
        "dependencies": receipts,
    }))
}

/// Fetch unhydrated content-addressed PBR textures strictly from exact
/// `qhmc:OntologicalIndex` / `CartridgeAssetRegistry` digest entries — zero
/// speculative HTTP 404 probing.
pub(in crate::runtime) async fn fetch_catchment_textures_with_kingdoms(
    refs: &[(Option<String>, [u8; 32], u8, f32)],
    already_loaded: &BTreeSet<([u8; 32], u8)>,
    species_kingdoms: &BTreeMap<String, String>,
) -> Vec<([u8; 32], &'static str, u8, f32, Vec<u8>)> {
    let mut pending: Vec<([u8; 32], u8, f32, Vec<String>)> = Vec::new();
    let mut seen_this_batch: BTreeSet<([u8; 32], u8)> = BTreeSet::new();
    for (asset_url, digest, role, cutoff) in refs {
        let digest = *digest;
        let role = *role;
        let cutoff = *cutoff;
        if already_loaded.contains(&(digest, role)) || !seen_this_batch.insert((digest, role)) {
            continue;
        }
        let _kingdom = asset_url
            .as_deref()
            .and_then(extract_slug_from_asset_url)
            .and_then(|slug| species_kingdoms.get(&slug).map(String::as_str));
        let exact_urls = crate::boot_policy::select_exact_texture_urls(
            crate::runtime::cartridge_texture_candidates(&digest),
        );
        if !exact_urls.is_empty() {
            pending.push((digest, role, cutoff, exact_urls));
        }
    }
    let mut out = Vec::new();
    for chunk in pending.chunks(TEXTURE_FETCH_BATCH_SIZE) {
        let primary_urls: Vec<String> = chunk.iter().map(|(_, _, _, u)| u[0].clone()).collect();
        let results = fetch_texture_batch(&primary_urls).await;
        for ((digest, role, cutoff, exact_urls), first_res) in chunk.iter().zip(results) {
            let mut matched = None;
            if let Ok(encoded) = first_res {
                let actual: [u8; 32] = Sha256::digest(&encoded).into();
                if actual == *digest {
                    if let Some(mime) = detect_texture_mime(&encoded) {
                        matched = Some((mime, encoded));
                    }
                }
            }
            if matched.is_none() {
                for url in exact_urls.iter().skip(1) {
                    if let Ok(encoded) = bytes(url, 8 * 1024 * 1024).await {
                        let actual: [u8; 32] = Sha256::digest(&encoded).into();
                        if actual == *digest {
                            if let Some(mime) = detect_texture_mime(&encoded) {
                                matched = Some((mime, encoded));
                                break;
                            }
                        }
                    }
                }
            }
            if let Some((mime, encoded)) = matched {
                if mime == super::EMF_MIME || encoded.starts_with(super::EMF_MAGIC) {
                    if let Ok(conv) = super::decode_emf_to_rgba(&encoded, *role) {
                        out.push((*digest, "image/png", *role, *cutoff, conv.encoded_png));
                        mark_texture_resident(*digest);
                    }
                } else {
                    out.push((*digest, mime, *role, *cutoff, encoded));
                }
            }
        }
        super::super::stream::sleep_ms(2).await;
    }
    out
}
