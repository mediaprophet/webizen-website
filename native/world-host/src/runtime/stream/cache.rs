//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Content-addressed Browser Cache Storage (`Cache` API), CDN origin ordering,
//! and single-copy WASM `.10d` staging receipts (`WP-09`, `WP-10`).

use super::super::*;
use super::{admit_fetch::ensure_catalog_attested_10d, selection, EWM_CACHE_NAME};
use std::collections::HashMap;

thread_local! {
    /// Lightweight post-upload receipts (`sha256`, `byte_len`, `uploaded: true`) replacing
    /// permanent multi-megabyte raw `Vec<u8>` retention in WASM linear memory (`WP-09`).
    static ADMITTED_ASSET_RECEIPTS: RefCell<HashMap<String, selection::AdmittedAssetReceipt>> =
        RefCell::new(HashMap::new());
    /// Transient single-copy staging map holding newly verified `.10d` bytes only until the
    /// next GPU upload consumes (`remove`s) and drops them (`WP-09`).
    static STAGED_UPLOAD_10D: RefCell<HashMap<String, Vec<u8>>> =
        RefCell::new(HashMap::new());
}

pub(super) fn sha_cache_key(sha256: &str) -> String {
    format!("/packages/by-sha256/{}", sha256.trim().to_ascii_lowercase())
}

#[cfg(test)]
pub fn admitted_asset_receipt(sha256: &str) -> Option<selection::AdmittedAssetReceipt> {
    let key = sha256.trim().to_ascii_lowercase();
    ADMITTED_ASSET_RECEIPTS.with(|c| c.borrow().get(&key).cloned())
}

pub fn record_admitted_asset_receipt(sha256: &str, byte_len: usize, uploaded: bool) {
    let key = sha256.trim().to_ascii_lowercase();
    ADMITTED_ASSET_RECEIPTS.with(|c| {
        c.borrow_mut().insert(
            key.clone(),
            selection::AdmittedAssetReceipt {
                sha256: key,
                byte_len,
                uploaded,
            },
        );
    });
}

pub(super) fn admitted_receipts_snapshot() -> HashMap<String, selection::AdmittedAssetReceipt> {
    ADMITTED_ASSET_RECEIPTS.with(|c| c.borrow().clone())
}

pub(super) fn remove_admitted_receipt(sha256: &str) {
    let key = sha256.trim().to_ascii_lowercase();
    ADMITTED_ASSET_RECEIPTS.with(|c| {
        c.borrow_mut().remove(&key);
    });
}

pub(super) fn stage_single_copy_10d(sha256: &str, bytes: Vec<u8>) {
    let key = sha256.trim().to_ascii_lowercase();
    let byte_len = bytes.len();
    STAGED_UPLOAD_10D.with(|c| {
        c.borrow_mut().insert(key.clone(), bytes);
    });
    ADMITTED_ASSET_RECEIPTS.with(|c| {
        let mut map = c.borrow_mut();
        let prev_uploaded = map.get(&key).map(|r| r.uploaded).unwrap_or(false);
        map.insert(
            key.clone(),
            selection::AdmittedAssetReceipt {
                sha256: key,
                byte_len,
                uploaded: prev_uploaded,
            },
        );
    });
}

pub(super) fn take_staged_10d(sha256: &str) -> Option<Vec<u8>> {
    let key = sha256.trim().to_ascii_lowercase();
    STAGED_UPLOAD_10D.with(|c| c.borrow_mut().remove(&key))
}

pub(super) fn clear_staged_10d() {
    STAGED_UPLOAD_10D.with(|c| c.borrow_mut().clear());
}

pub(super) fn has_staged_or_admitted_10d(sha256: &str) -> bool {
    let key = sha256.trim().to_ascii_lowercase();
    STAGED_UPLOAD_10D.with(|c| c.borrow().contains_key(&key))
        || ADMITTED_ASSET_RECEIPTS.with(|c| c.borrow().contains_key(&key))
}

/// Bound a JS Promise (e.g. `window.caches.*` or `Response.arrayBuffer()`) by `timeout_ms`
/// so a locked or stalled Cache Storage backend in multi-tab / headless WebGL2 contexts
/// never blocks first-paint asset loading. Returns `None` on timeout, rejection, or `undefined`/`null`.
async fn race_promise_timeout(promise: js_sys::Promise, timeout_ms: i32) -> Option<JsValue> {
    let timer = js_sys::Promise::new(&mut |resolve, _reject| {
        if let Some(win) = web_sys::window() {
            let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, timeout_ms);
        } else {
            let _ = resolve.call0(&JsValue::NULL);
        }
    });
    let racers = js_sys::Array::of2(&promise, &timer);
    let raced = js_sys::Promise::race(&racers);
    let val = JsFuture::from(raced).await.ok()?;
    if val.is_undefined() || val.is_null() {
        None
    } else {
        Some(val)
    }
}

async fn open_ewm_cache() -> Option<JsValue> {
    let window = web_sys::window()?;
    let caches = js_sys::Reflect::get(&window, &JsValue::from_str("caches")).ok()?;
    if caches.is_undefined() || caches.is_null() {
        return None;
    }
    let open_fn = js_sys::Reflect::get(&caches, &JsValue::from_str("open"))
        .ok()?
        .dyn_into::<js_sys::Function>()
        .ok()?;
    let promise = open_fn
        .call1(&caches, &JsValue::from_str(EWM_CACHE_NAME))
        .ok()?
        .dyn_into::<js_sys::Promise>()
        .ok()?;
    race_promise_timeout(promise, 500).await
}

async fn cache_delete_best_effort(cache: &JsValue, url: &str) {
    if let Ok(del_fn) = js_sys::Reflect::get(cache, &JsValue::from_str("delete"))
        .and_then(|v| v.dyn_into::<js_sys::Function>().map_err(JsValue::from))
    {
        if let Ok(Ok(promise)) = del_fn
            .call1(cache, &JsValue::from_str(url))
            .map(|v| v.dyn_into::<js_sys::Promise>())
        {
            let _ = race_promise_timeout(promise, 400).await;
        }
    }
}

/// Look up a cached asset in the browser Cache API (`webizen-ewm-v2-content-addressed`)
/// and verify its SHA-256 digest. Corrupted entries are evicted so the caller self-heals
/// by re-fetching from the allowlisted resolution chain. Gracefully returns `None` in
/// private browsing, restricted contexts, or if Cache Storage does not respond within 500 ms.
pub async fn cache_get_verified(url: &str, expected_sha256: &str) -> Option<Vec<u8>> {
    if !super::super::admission::is_valid_sha256_hex(expected_sha256) {
        return None;
    }
    let cache = open_ewm_cache().await?;
    let match_fn = js_sys::Reflect::get(&cache, &JsValue::from_str("match"))
        .ok()?
        .dyn_into::<js_sys::Function>()
        .ok()?;
    let promise = match_fn
        .call1(&cache, &JsValue::from_str(url))
        .ok()?
        .dyn_into::<js_sys::Promise>()
        .ok()?;
    let matched = race_promise_timeout(promise, 500).await?;
    if matched.is_undefined() || matched.is_null() {
        return None;
    }
    let response: web_sys::Response = matched.dyn_into().ok()?;
    if !response.ok() {
        cache_delete_best_effort(&cache, url).await;
        return None;
    }
    let ab_promise = response.array_buffer().ok()?;
    let ab = race_promise_timeout(ab_promise, 800).await?;
    let bytes = js_sys::Uint8Array::new(&ab).to_vec();
    if hash(&bytes).eq_ignore_ascii_case(expected_sha256) {
        Some(bytes)
    } else {
        cache_delete_best_effort(&cache, url).await;
        None
    }
}

/// Persist verified asset bytes into the browser Cache API (`webizen-ewm-v2-content-addressed`).
/// Gracefully no-ops in private browsing or when storage quota is unavailable.
pub async fn cache_put(url: &str, bytes: &[u8]) {
    let Some(cache) = open_ewm_cache().await else {
        return;
    };
    let mut copy = bytes.to_vec();
    let Ok(response) = web_sys::Response::new_with_opt_u8_array(Some(&mut copy)) else {
        return;
    };
    let Ok(put_fn) = js_sys::Reflect::get(&cache, &JsValue::from_str("put"))
        .and_then(|v| v.dyn_into::<js_sys::Function>().map_err(JsValue::from))
    else {
        return;
    };
    if let Ok(Ok(promise)) = put_fn
        .call2(&cache, &JsValue::from_str(url), &response)
        .map(|v| v.dyn_into::<js_sys::Promise>())
    {
        let _ = race_promise_timeout(promise, 1000).await;
    }
}

pub(super) async fn fetch_candidate_bytes(
    url: &str,
    max_bytes: usize,
    signal: Option<&web_sys::AbortSignal>,
) -> Result<Vec<u8>, JsValue> {
    let resolved_url = super::super::resolve_fetch_url(url);
    let opts = web_sys::RequestInit::new();
    opts.set_method("GET");
    if resolved_url.starts_with("https://") || resolved_url.starts_with("http://") {
        opts.set_mode(web_sys::RequestMode::Cors);
    } else {
        opts.set_mode(web_sys::RequestMode::SameOrigin);
    }
    if let Some(sig) = signal {
        opts.set_signal(Some(sig));
    }
    let req = web_sys::Request::new_with_str_and_init(&resolved_url, &opts)?;
    let window = web_sys::window().ok_or_else(|| err("No browser window"))?;
    let resp: web_sys::Response = JsFuture::from(window.fetch_with_request(&req))
        .await?
        .dyn_into()?;
    if !resp.ok() {
        return Err(err(format!("HTTP {} fetching {url}", resp.status())));
    }
    let ab = JsFuture::from(resp.array_buffer()?).await?;
    let raw = js_sys::Uint8Array::new(&ab);
    if raw.length() as usize > max_bytes {
        return Err(err(format!("Asset {url} exceeds byte budget")));
    }
    Ok(raw.to_vec())
}

pub(in crate::runtime) fn admit_and_cache_hmc_10d(
    id: &str,
    url_or_path: &str,
    bytes: &[u8],
) -> Result<(String, Vec<u8>), JsValue> {
    let raw_sha = hash(bytes);
    let attested = ensure_catalog_attested_10d(id, url_or_path, bytes, &raw_sha)?;
    let final_sha = hash(&attested);
    let cache_sha_url = sha_cache_key(&final_sha);
    let cache_bytes = attested.clone();
    stage_single_copy_10d(&final_sha, attested.clone());
    wasm_bindgen_futures::spawn_local(async move {
        cache_put(&cache_sha_url, &cache_bytes).await;
    });
    Ok((final_sha, attested))
}

/// Normalize and validate an optional `<canvas data-asset-cdn="https://assets.webizen.au">`
/// origin override (`WP-10`). Allows `https://` origins and local `http://localhost[:port]` /
/// `http://127.0.0.1[:port]` HTTP dev mirrors while rejecting remote cleartext HTTP, traversal, or credentials.
pub fn normalize_asset_cdn_origin(raw_attr: Option<&str>) -> Option<String> {
    let trimmed = raw_attr?.trim().trim_end_matches('/');
    if trimmed.is_empty()
        || trimmed.contains("..")
        || trimmed.contains('\\')
        || trimmed.contains('@')
        || trimmed.bytes().any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
    {
        return None;
    }
    let after_scheme = if let Some(rest) = trimmed.strip_prefix("https://") {
        rest
    } else if let Some(rest) = trimmed.strip_prefix("http://") {
        let host_port = rest.split('/').next().unwrap_or("");
        let host_only = host_port.split(':').next().unwrap_or("");
        if !matches!(host_only, "localhost" | "127.0.0.1") {
            return None;
        }
        rest
    } else {
        return None;
    };
    if after_scheme.is_empty() || after_scheme.contains("//") {
        return None;
    }
    let host = after_scheme.split('/').next().unwrap_or("");
    if host.is_empty() {
        return None;
    }
    Some(trimmed.to_string())
}

/// Read `<canvas id="native-world" data-asset-cdn="...">` if configured (`WP-10`).
pub(crate) fn configured_asset_cdn_origin() -> Option<String> {
    let attr = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| {
            d.get_element_by_id("native-world")
                .and_then(|el| el.get_attribute("data-asset-cdn"))
                .or_else(|| {
                    d.query_selector("canvas[data-asset-cdn]")
                        .ok()
                        .flatten()
                        .and_then(|el| el.get_attribute("data-asset-cdn"))
                })
        });
    normalize_asset_cdn_origin(attr.as_deref())
}

/// Canonicalize federated mirror URLs carrying `/intenteco/`, `/qualia-poiesis/`,
/// `/poiesis/`, or `/humancentrichealth/` namespaces into logical `/...` paths
/// without hardcoding third-party git hosts (`REQ-DECENT-01`).
pub fn canonicalize_catalog_asset_path(raw: &str) -> String {
    let norm = super::super::admission::normalize_qualia_or_http_logical_url(raw);
    if norm.starts_with('/') {
        return norm;
    }
    if let Some(after_scheme) = norm.strip_prefix("https://") {
        if let Some((_host, path_part)) = after_scheme.split_once('/') {
            let mut segs = path_part.splitn(4, '/');
            let ns = segs.next().unwrap_or("");
            let slug = segs.next().unwrap_or("");
            let branch_or_sub = segs.next().unwrap_or("");
            let rest = segs.next().unwrap_or("");
            let logical_prefix = match ns {
                "intenteco" => Some("/intenteco"),
                "poiesis" | "qualia-poiesis" => Some("/poiesis"),
                "humancentrichealth" => Some("/humancentrichealth"),
                _ => None,
            };
            if let Some(prefix) = logical_prefix {
                if !slug.is_empty() && !rest.is_empty() && matches!(branch_or_sub, "main" | "master") {
                    return format!("{prefix}/{slug}/{rest}");
                }
                if !slug.is_empty() && !branch_or_sub.is_empty() {
                    let tail = if rest.is_empty() {
                        branch_or_sub.to_string()
                    } else {
                        format!("{branch_or_sub}/{rest}")
                    };
                    return format!("{prefix}/{slug}/{tail}");
                }
            }
        }
    }
    norm
}

/// Order candidate fetch URLs so an explicit `<canvas data-asset-cdn="https://assets.webizen.au">`
/// first-party R2 HTTP/3 endpoint is queried FIRST (`priority 0`), followed by local same-origin
/// paths on dev hosts or signed HTTPS mirrors (`REQ-DECENT-01`, `WP-10`).
pub fn prioritize_asset_candidates(
    logical_url: &str,
    mut candidates: Vec<String>,
    asset_cdn_override: Option<&str>,
    is_local_dev: bool,
) -> Vec<String> {
    let canonical = canonicalize_catalog_asset_path(logical_url);
    let logical_url = canonical.as_str();
    let cdn = normalize_asset_cdn_origin(asset_cdn_override);
    if let Some(ref cdn_base) = cdn {
        if logical_url.starts_with('/') && !logical_url.starts_with("//") {
            let cdn_url = format!("{cdn_base}{logical_url}");
            if !candidates.iter().any(|u| u == &cdn_url) {
                candidates.insert(0, cdn_url);
            }
        }
    } else {
        candidates.retain(|u| !u.starts_with("https://assets.webizen.au/"));
    }

    if !logical_url.starts_with('/') {
        return candidates;
    }

    candidates.sort_by_key(|u| {
        if let Some(ref cdn_base) = cdn {
            let prefix = format!("{cdn_base}/");
            if u.starts_with(&prefix) {
                return 0_u8;
            }
        }
        if is_local_dev && u.starts_with('/') {
            return 1_u8;
        }
        if u.starts_with("https://") {
            return 2_u8;
        }
        3_u8
    });
    candidates
}
