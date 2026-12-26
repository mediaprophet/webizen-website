//! WASM async World Pack, `.q42`, and `.vibe` loaders plus `.10d`/`.hmc` extraction helpers.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#[cfg(target_arch = "wasm32")]
use super::super::activity::WorldPack;
#[cfg(target_arch = "wasm32")]
use super::cdn::expand_dynamic_asset_candidates;
#[cfg(target_arch = "wasm32")]
use super::contribution::verify_container_bytes;
#[cfg(target_arch = "wasm32")]
use super::host::DynamicWorldHost;
#[cfg(target_arch = "wasm32")]
use super::types::{
    DynamicContainerKind, LoadedQ42Receipt, LoadedVibeReceipt, MAGIC_10D, MAGIC_QBDL_HMC,
};
#[cfg(target_arch = "wasm32")]
use serde_json::{json, Value};

#[cfg(target_arch = "wasm32")]
pub(in super::super) async fn next_animation_frame() {
    super::super::stream::sleep_ms(2).await;
}

#[cfg(target_arch = "wasm32")]
pub(super) async fn fetch_dynamic_bytes_with_cdn(
    path_or_url: &str,
    limit: usize,
) -> Result<Vec<u8>, wasm_bindgen::JsValue> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;

    let normalized = super::super::admission::normalize_qualia_or_http_logical_url(path_or_url);
    let path_or_url = normalized.as_str();
    if path_or_url.starts_with('/') {
        super::super::same_origin(path_or_url)?;
    } else if !super::super::admission::is_allowed_asset_url(
        path_or_url,
        &super::super::admission::default_allowlist(),
    ) {
        return Err(super::super::err(format!(
            "Refused dynamic asset URL outside allowlist: {path_or_url}"
        )));
    }
    let cdn_override = super::super::stream::configured_asset_cdn_origin();
    let candidates = expand_dynamic_asset_candidates(
        path_or_url,
        cdn_override.as_deref(),
        super::super::is_local_dev_host(),
    );
    let win = web_sys::window().ok_or_else(|| super::super::err("No browser window"))?;
    let mut last_status: u16 = 0;
    for candidate in &candidates {
        let fetch_url = if candidate.starts_with('/') {
            super::super::resolve_fetch_url(candidate)
        } else {
            candidate.clone()
        };
        let opts = web_sys::RequestInit::new();
        opts.set_method("GET");
        if fetch_url.starts_with("https://") {
            opts.set_mode(web_sys::RequestMode::Cors);
        } else {
            opts.set_mode(web_sys::RequestMode::SameOrigin);
        }
        let Ok(req) = web_sys::Request::new_with_str_and_init(&fetch_url, &opts) else {
            continue;
        };
        let Ok(resp_val) = JsFuture::from(win.fetch_with_request(&req)).await else {
            continue;
        };
        let Ok(response) = resp_val.dyn_into::<web_sys::Response>() else {
            continue;
        };
        if !response.ok() {
            last_status = response.status();
            continue;
        }
        let ab = JsFuture::from(response.array_buffer()?).await?;
        let raw = js_sys::Uint8Array::new(&ab);
        if raw.length() as usize > limit {
            return Err(super::super::err("Artifact exceeds native host load budget"));
        }
        return Ok(raw.to_vec());
    }
    Err(super::super::err(format!(
        "Could not load {path_or_url}: {last_status}"
    )))
}

#[cfg(target_arch = "wasm32")]
pub(in super::super) async fn fetch_and_mount_pack(
    pack_url: &str,
    state: &super::super::Shared,
    host_slot: &std::rc::Rc<std::cell::RefCell<DynamicWorldHost>>,
) -> Result<Value, wasm_bindgen::JsValue> {
    use qualia_core_db::q42::q42_volume::WasmSliceQ42Reader;

    if pack_url.to_ascii_lowercase().ends_with(".json") {
        return Err(super::super::err(
            "Plain JSON world packs are retired; use namespaced pack.q42.yaml",
        ));
    }
    let raw_pack_bytes = super::super::bytes(pack_url, 512 * 1024).await?;
    let raw_pack_text = core::str::from_utf8(&raw_pack_bytes).map_err(super::super::err)?;
    let pack = WorldPack::from_yaml_ld(raw_pack_text).map_err(super::super::err)?;

    let q42_ref = &pack.artifacts.ontology_q42;
    let q42_bytes = fetch_dynamic_bytes_with_cdn(&q42_ref.url, 8 * 1024 * 1024).await?;
    let q42_digest = verify_container_bytes(
        DynamicContainerKind::Q42Volume,
        &q42_bytes,
        &q42_ref.sha256,
        8 * 1024 * 1024,
    )
    .map_err(super::super::err)?;
    let reader = WasmSliceQ42Reader::open(&q42_bytes).map_err(|e| super::super::err(e.to_string()))?;
    let quins = reader
        .collect_all_quins()
        .map_err(|e| super::super::err(e.to_string()))?
        .len();
    let q42_len = q42_bytes.len();
    let admitted_to_host = if let Ok(mut w) = state.try_borrow_mut() {
        w.host
            .admit_q42_slice(&q42_bytes, &pack.id, &q42_ref.url, None, true)
            .is_ok()
    } else {
        false
    };
    drop(q42_bytes);
    next_animation_frame().await;
    let q42_receipt = LoadedQ42Receipt {
        owner_id: pack.id.clone(),
        url: q42_ref.url.clone(),
        sha256: q42_digest,
        bytes: q42_len,
        quins,
        admitted_to_host,
    };

    let vibe_loaded = if let Some(vibe_ref) = &pack.artifacts.logic_vibe {
        let vibe_bytes = fetch_dynamic_bytes_with_cdn(&vibe_ref.url, 256 * 1024).await?;
        let vibe_digest = verify_container_bytes(
            DynamicContainerKind::VibeScript,
            &vibe_bytes,
            &vibe_ref.sha256,
            256 * 1024,
        )
        .map_err(super::super::err)?;
        let vibe_src = String::from_utf8(vibe_bytes).map_err(super::super::err)?;

        let (probe_fn, probe_ok, probe_result) = if let Ok(mut w) = state.try_borrow_mut() {
            if vibe_src.contains("fn rig_spec(") {
                match crate::policy::evaluate(
                    &mut w.host,
                    &vibe_src,
                    "rig_spec",
                    &[json!("passat-b7-jayco")],
                ) {
                    Ok(val) => (Some("rig_spec".into()), true, Some(val)),
                    Err(e) => (Some("rig_spec".into()), false, Some(json!({ "error": e }))),
                }
            } else {
                (None, true, None)
            }
        } else {
            (None, false, None)
        };

        let receipt = LoadedVibeReceipt {
            owner_id: pack.id.clone(),
            url: vibe_ref.url.clone(),
            sha256: vibe_digest,
            bytes: vibe_src.len(),
            probe_fn,
            probe_ok,
            probe_result,
        };
        Some((vibe_src, receipt))
    } else {
        None
    };

    let mut dw = host_slot.borrow_mut();
    let pack_id = dw
        .register_loaded_pack(pack, Some(q42_receipt), vibe_loaded)
        .map_err(super::super::err)?;
    let _ = dw.packs.select_pack(&pack_id);
    Ok(dw.receipt_json())
}

#[cfg(target_arch = "wasm32")]
pub(in super::super) fn extract_10d_payload_from_bytes(raw: &[u8]) -> Result<Vec<u8>, String> {
    if raw.len() < 4 {
        return Err("dynamic container is too short".into());
    }
    if &raw[..4] == MAGIC_10D {
        return Ok(raw.to_vec());
    }
    if &raw[..4] == MAGIC_QBDL_HMC {
        use qualia_core_db::bundle::BundleReader;
        let reader = BundleReader::parse(raw)
            .map_err(|e| format!("invalid .hmc (QBDL) bundle: {e:?}"))?;
        for entry in reader.entries() {
            if let Some(slice) = reader.get(&entry.key) {
                if slice.len() >= 4 && &slice[..4] == MAGIC_10D {
                    return Ok(slice.to_vec());
                }
            }
        }
        return Err(".hmc (QBDL) bundle does not contain an embedded .10d geometry entry".into());
    }
    Err("expected .10d or .hmc (QBDL) container bytes".into())
}

#[cfg(target_arch = "wasm32")]
pub(in super::super) fn js_assets_contains_id(assets: &js_sys::Array, id: &str) -> bool {
    for idx in 0..assets.length() {
        let item = assets.get(idx);
        if let Ok(val) = js_sys::Reflect::get(&item, &wasm_bindgen::JsValue::from_str("id")) {
            if val.as_string().as_deref() == Some(id) {
                return true;
            }
        }
    }
    false
}

#[cfg(target_arch = "wasm32")]
pub(in super::super) fn resident_has_id(w: &super::super::World, id: &str) -> bool {
    w.resident_js_assets
        .as_ref()
        .is_some_and(|arr| js_assets_contains_id(arr, id))
}

#[cfg(all(not(target_arch = "wasm32"), feature = "qualia-runtime", not(test)))]
pub(in super::super) fn resident_has_id(_w: &super::super::World, _id: &str) -> bool {
    false
}

#[cfg(target_arch = "wasm32")]
pub(in super::super) fn publish_dynamic_world_receipt(receipt: &Value) {
    if let Some(win) = web_sys::window() {
        if let Ok(parsed) = js_sys::JSON::parse(&receipt.to_string()) {
            let _ = js_sys::Reflect::set(&win, &"__webizenDynamicWorld".into(), &parsed);
        }
    }
}
