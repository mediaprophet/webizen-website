//! WASM HTTP `206` byte-range streamer for `.hmc` (`QBDL`) bundles.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::directory_probe::{
    decode_hmc_directory, parse_hmc_header_bytes, select_primary_10d_entry,
    verify_ranged_entry_sha256,
};
use super::policy::{cache_hmc_package, cached_hmc_package, should_abort_oversized_http200_fallback, HmcFetchPolicy};
use super::range_planner::plan_selective_hmc_fetches_with_policy;
use super::types::{LoadedHmcPackage, SelectiveFetchKind};
use super::{
    EMF_HEADER_PREFIX_BYTES, MAX_10D_ENTRY_BYTES, MAX_FULL_EMF_ENTRY_BYTES, MAX_HMC_INDEX_BYTES,
    MAX_Q42_ENTRY_BYTES, MAX_VIBE_ENTRY_BYTES,
};
use crate::runtime::stream::selection::select_lod_for_distance;
use qualia_core_db::bundle::{BundleEntry, HmcHeaderProbe, BUNDLE_HEADER_SIZE};

fn is_safe_range_url(url: &str) -> bool {
    if url.is_empty()
        || url.bytes().any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
        || url.starts_with("//")
        || url.contains("..")
        || url.contains('\\')
    {
        return false;
    }
    if url.starts_with('/') {
        return true;
    }
    crate::runtime::admission::is_allowed_asset_url(
        url,
        &crate::runtime::admission::default_allowlist(),
    )
}

/// Fetch an inclusive HTTP byte range `[start ..= end_inclusive]` (`Range: bytes=start-end_inclusive`).
///
/// Handles both `HTTP 206 Partial Content` and graceful `HTTP 200 OK` fallback (slicing
/// `[start..=end_inclusive]` safely when the response fits inside `max_bytes`).
pub async fn fetch_byte_range(
    url: &str,
    start: u64,
    end_inclusive: u64,
    max_bytes: usize,
) -> Result<Vec<u8>, wasm_bindgen::JsValue> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;

    if end_inclusive < start {
        return Err(crate::runtime::err(format!(
            "Invalid byte range {start}-{end_inclusive} for {url}"
        )));
    }
    let expected_len_u64 = end_inclusive - start + 1;
    let expected_len = usize::try_from(expected_len_u64)
        .map_err(|_| crate::runtime::err("Byte range length overflows usize"))?;
    if expected_len > max_bytes {
        return Err(crate::runtime::err(format!(
            "Requested range {expected_len} bytes exceeds {max_bytes}-byte cap for {url}"
        )));
    }
    if !is_safe_range_url(url) {
        return Err(crate::runtime::err(format!("Refused unsafe range URL: {url}")));
    }

    let resolved_url = crate::runtime::resolve_fetch_url(url);
    let controller = web_sys::AbortController::new()?;
    let signal = controller.signal();
    let headers = web_sys::Headers::new()?;
    headers.set("Range", &format!("bytes={start}-{end_inclusive}"))?;

    let opts = web_sys::RequestInit::new();
    opts.set_method("GET");
    opts.set_signal(Some(&signal));
    if resolved_url.starts_with("https://") {
        opts.set_mode(web_sys::RequestMode::Cors);
    } else {
        opts.set_mode(web_sys::RequestMode::SameOrigin);
    }
    opts.set_headers(headers.unchecked_ref());

    let req = web_sys::Request::new_with_str_and_init(&resolved_url, &opts)?;
    let window = web_sys::window().ok_or_else(|| crate::runtime::err("No browser window"))?;
    let resp: web_sys::Response = JsFuture::from(window.fetch_with_request(&req))
        .await?
        .dyn_into()?;
    let status = resp.status();
    if status != 206 && status != 200 {
        return Err(crate::runtime::err(format!(
            "HTTP {status} fetching range bytes={start}-{end_inclusive} from {url}"
        )));
    }

    // Abort oversized HTTP 200 full-bundle responses BEFORE reading the body into WASM RAM (`WP-04`).
    let content_length = resp
        .headers()
        .get("content-length")
        .ok()
        .flatten()
        .and_then(|s| s.trim().parse::<u64>().ok());
    if should_abort_oversized_http200_fallback(status, content_length, expected_len_u64) {
        controller.abort();
        let cl = content_length.unwrap_or(0);
        return Err(crate::runtime::err(format!(
            "Aborted oversized HTTP 200 fallback ({cl} bytes > 2x {expected_len_u64}-byte slice and > 2 MiB) for {url}"
        )));
    }

    let ab = JsFuture::from(resp.array_buffer()?).await?;
    let raw = js_sys::Uint8Array::new(&ab);
    let total_len = raw.length() as usize;
    if should_abort_oversized_http200_fallback(status, Some(total_len as u64), expected_len_u64) {
        controller.abort();
        return Err(crate::runtime::err(format!(
            "Aborted oversized HTTP 200 body ({total_len} bytes > 2x {expected_len_u64}-byte slice and > 2 MiB) for {url}"
        )));
    }
    if total_len > max_bytes {
        return Err(crate::runtime::err(format!(
            "Range response ({total_len} bytes) exceeds {max_bytes}-byte cap for {url}"
        )));
    }
    let vec = raw.to_vec();

    if status == 206 {
        if vec.len() != expected_len {
            return Err(crate::runtime::err(format!(
                "HTTP 206 range length mismatch for {url}: got {}, expected {expected_len}",
                vec.len()
            )));
        }
        return Ok(vec);
    }

    let start_usize =
        usize::try_from(start).map_err(|_| crate::runtime::err("Range start overflows usize"))?;
    let end_usize = usize::try_from(end_inclusive)
        .map_err(|_| crate::runtime::err("Range end overflows usize"))?;
    if end_usize >= vec.len() || start_usize > end_usize {
        return Err(crate::runtime::err(format!(
            "HTTP 200 fallback body ({} bytes) smaller than requested range {start}-{end_inclusive} for {url}",
            vec.len()
        )));
    }
    Ok(vec[start_usize..=end_usize].to_vec())
}

/// Probe a remote `.hmc` (`QBDL`) bundle by fetching only its 64-byte header (`0..=63`)
/// and its CBOR index footer (`index_offset ..= index_offset + index_length - 1`).
pub async fn probe_remote_hmc_directory(
    url: &str,
) -> Result<(HmcHeaderProbe, Vec<BundleEntry>, Vec<u8>), wasm_bindgen::JsValue> {
    let header_bytes =
        fetch_byte_range(url, 0, (BUNDLE_HEADER_SIZE as u64) - 1, BUNDLE_HEADER_SIZE).await?;
    let probe = parse_hmc_header_bytes(&header_bytes).map_err(crate::runtime::err)?;
    if probe.index_length == 0 || probe.index_length > MAX_HMC_INDEX_BYTES as u64 {
        return Err(crate::runtime::err(format!(
            "Invalid .hmc index length {} for {url}",
            probe.index_length
        )));
    }
    let index_end = probe
        .index_offset
        .checked_add(probe.index_length - 1)
        .ok_or_else(|| crate::runtime::err("QBDL index range overflow"))?;
    let index_bytes =
        fetch_byte_range(url, probe.index_offset, index_end, MAX_HMC_INDEX_BYTES).await?;
    let (probe_ok, entries) =
        decode_hmc_directory(&header_bytes, &index_bytes).map_err(crate::runtime::err)?;
    Ok((probe_ok, entries, header_bytes))
}

fn resolve_hmc_candidate_urls(url: &str) -> Vec<String> {
    let base = crate::runtime::http_fetch::candidate_fetch_urls(url);
    let cdn_override = crate::runtime::stream::configured_asset_cdn_origin();
    crate::runtime::stream::prioritize_asset_candidates(
        url,
        base,
        cdn_override.as_deref(),
        crate::runtime::is_local_dev_host(),
    )
}

/// Range-fetch and SHA-256-verify a single named `.10d` entry inside a remote `.hmc` (`QBDL`)
/// bundle (used when re-hydrating an evicted or CacheStorage-bypassed `.hmc#entry` slice, `WP-09`).
pub(in crate::runtime) async fn fetch_hmc_single_entry_10d(
    _id: &str,
    url: &str,
    entry_key: &str,
) -> Result<Vec<u8>, wasm_bindgen::JsValue> {
    let candidates = resolve_hmc_candidate_urls(url);
    let mut resolved_url = url.to_string();
    let mut entries_opt = None;
    let mut last_err = None;
    for candidate in &candidates {
        match probe_remote_hmc_directory(candidate).await {
            Ok((_probe, entries, _hdr)) => {
                resolved_url = candidate.clone();
                entries_opt = Some(entries);
                break;
            }
            Err(e) => last_err = Some(e),
        }
    }
    let entries = match entries_opt {
        Some(e) => e,
        None => {
            return Err(last_err.unwrap_or_else(|| crate::runtime::err("No HMC candidate URLs")))
        }
    };
    let entry = entries
        .iter()
        .find(|e| e.key == entry_key)
        .or_else(|| select_primary_10d_entry(&entries))
        .ok_or_else(|| crate::runtime::err(format!("Entry {entry_key:?} not found in {url}")))?;
    if entry.length == 0 || entry.length > MAX_10D_ENTRY_BYTES as u64 {
        return Err(crate::runtime::err(format!(
            "Invalid .10d entry length {} in {url}",
            entry.length
        )));
    }
    let end = entry
        .offset
        .checked_add(entry.length - 1)
        .ok_or_else(|| crate::runtime::err("HMC entry range overflow"))?;
    let bytes = fetch_byte_range(&resolved_url, entry.offset, end, MAX_10D_ENTRY_BYTES).await?;
    verify_ranged_entry_sha256(entry, &bytes).map_err(crate::runtime::err)?;
    Ok(bytes)
}

/// Selectively hydrate a `.hmc` (`QBDL`) package over HTTP `206` byte-ranges, verifying
/// every full ranged entry against its SHA-256 digest and caching by URL.
pub async fn fetch_hmc_package_selective(
    id: &str,
    url: &str,
) -> Result<LoadedHmcPackage, wasm_bindgen::JsValue> {
    fetch_hmc_package_selective_with_policy(id, url, &HmcFetchPolicy::default()).await
}

pub async fn fetch_hmc_package_selective_with_policy(
    id: &str,
    url: &str,
    policy: &HmcFetchPolicy,
) -> Result<LoadedHmcPackage, wasm_bindgen::JsValue> {
    let expected_lod = select_lod_for_distance(
        policy.distance_m,
        policy.current_lod,
        &policy.tier_id,
        false,
    );
    if let Some(mut cached) = cached_hmc_package(url) {
        let lod_matches = cached.selected_lod.is_none() || cached.selected_lod == Some(expected_lod);
        let has_payload_or_uploaded = cached.primary_10d.is_some()
            || cached
                .admitted_receipt
                .as_ref()
                .is_some_and(|r| r.uploaded);
        if lod_matches && has_payload_or_uploaded {
            if !id.is_empty() {
                cached.id = id.to_string();
            }
            return Ok(cached);
        }
    }

    let candidates = resolve_hmc_candidate_urls(url);
    let mut resolved_url = url.to_string();
    let mut probe_result = None;
    let mut last_err = None;
    for candidate in &candidates {
        match probe_remote_hmc_directory(candidate).await {
            Ok(ok) => {
                resolved_url = candidate.clone();
                probe_result = Some(ok);
                break;
            }
            Err(e) => {
                last_err = Some(e);
            }
        }
    }
    let (probe, entries, header_bytes) = match probe_result {
        Some(ok) => ok,
        None => {
            return Err(last_err.unwrap_or_else(|| crate::runtime::err("No HMC candidate URLs")))
        }
    };
    let mut transferred_bytes = BUNDLE_HEADER_SIZE + probe.index_length as usize;
    let plan = plan_selective_hmc_fetches_with_policy(&entries, policy);

    let mut q42_volumes = Vec::new();
    let mut vibe_scripts = Vec::new();
    let mut vbc1_controllers = Vec::new();
    let mut primary_10d = None;
    let mut lod_10d = Vec::new();
    let mut holo_10d = None;
    let mut impostor_entries = Vec::new();
    let mut texture_ktx2_prefixes = Vec::new();
    let mut qac_entries = Vec::new();
    let mut m64_entries = Vec::new();
    let mut p64_entries = Vec::new();
    let mut emf_headers_or_fields = Vec::new();

    for item in plan.items {
        let cap = match item.fetch_kind {
            SelectiveFetchKind::Q42 => MAX_Q42_ENTRY_BYTES,
            SelectiveFetchKind::Vibe => MAX_VIBE_ENTRY_BYTES,
            SelectiveFetchKind::Vbc1 => vibe::bytecode::MAX_CODE,
            SelectiveFetchKind::Primary10d
            | SelectiveFetchKind::Lod10d(_)
            | SelectiveFetchKind::Holo10d
            | SelectiveFetchKind::Impostor
            | SelectiveFetchKind::TextureKtx2Prefix { .. } => MAX_10D_ENTRY_BYTES,
            SelectiveFetchKind::EmfFull
            | SelectiveFetchKind::Qac
            | SelectiveFetchKind::M64
            | SelectiveFetchKind::P64 => MAX_FULL_EMF_ENTRY_BYTES,
            SelectiveFetchKind::EmfHeaderPrefix => EMF_HEADER_PREFIX_BYTES as usize,
        };
        let bytes = fetch_byte_range(&resolved_url, item.start, item.end_inclusive, cap).await?;
        transferred_bytes = transferred_bytes.saturating_add(bytes.len());
        if item.verify_full_sha256 {
            verify_ranged_entry_sha256(&item.entry, &bytes).map_err(crate::runtime::err)?;
        }
        match item.fetch_kind {
            SelectiveFetchKind::Q42 => q42_volumes.push((item.entry.key, bytes)),
            SelectiveFetchKind::Vbc1 => vbc1_controllers.push((item.entry.key, bytes)),
            SelectiveFetchKind::Vibe => {
                let text = String::from_utf8(bytes).map_err(|_| {
                    crate::runtime::err(format!(
                        "Embedded .vibe entry {:?} in {url} is not valid UTF-8",
                        item.entry.key
                    ))
                })?;
                if text.contains('\u{FFFD}') {
                    return Err(crate::runtime::err(format!(
                        "Embedded .vibe entry {:?} in {url} contains UTF-8 replacement character",
                        item.entry.key
                    )));
                }
                vibe_scripts.push((item.entry.key, text));
            }
            SelectiveFetchKind::Primary10d => primary_10d = Some((item.entry.key, bytes)),
            SelectiveFetchKind::Lod10d(level) => {
                if primary_10d.is_none() {
                    primary_10d = Some((item.entry.key, bytes));
                } else {
                    lod_10d.push((level, item.entry.key, bytes));
                }
            }
            SelectiveFetchKind::Holo10d => {
                if primary_10d.is_none() {
                    primary_10d = Some((item.entry.key, bytes));
                } else {
                    holo_10d = Some((item.entry.key, bytes));
                }
            }
            SelectiveFetchKind::Impostor => impostor_entries.push((item.entry.key, bytes)),
            SelectiveFetchKind::TextureKtx2Prefix { first_resident_mip } => {
                texture_ktx2_prefixes.push((item.entry.key, first_resident_mip, bytes));
            }
            SelectiveFetchKind::Qac => qac_entries.push((item.entry.key, bytes)),
            SelectiveFetchKind::M64 => m64_entries.push((item.entry.key, bytes)),
            SelectiveFetchKind::P64 => p64_entries.push((item.entry.key, bytes)),
            SelectiveFetchKind::EmfFull | SelectiveFetchKind::EmfHeaderPrefix => {
                emf_headers_or_fields.push((item.entry.key, bytes));
            }
        }
    }

    let pkg = LoadedHmcPackage {
        id: id.to_string(),
        url: url.to_string(),
        total_bundle_bytes: probe.total_length,
        transferred_bytes,
        header_bytes,
        q42_volumes,
        vibe_scripts,
        vbc1_controllers,
        primary_10d,
        lod_10d,
        holo_10d,
        impostor_entries,
        texture_ktx2_prefixes,
        qac_entries,
        m64_entries,
        p64_entries,
        emf_headers_or_fields,
        inline_optical_envelope: plan.inline_optical_envelope,
        selected_lod: plan.selected_lod,
        admitted_entry_key: None,
        admitted_receipt: None,
    };
    cache_hmc_package(pkg.clone());
    Ok(pkg)
}
