// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Same-origin & QECP-signed federated mirror HTTP fetch helpers for `webizen-world-host`.

use super::*;

pub(super) fn same_origin(path: &str) -> Result<(), JsValue> {
    let norm = admission::normalize_qualia_or_http_logical_url(path);
    if !norm.starts_with('/')
        || norm.starts_with("//")
        || norm.contains("..")
        || norm.contains('\\')
    {
        Err(err("Invalid same-origin artifact path"))
    } else {
        Ok(())
    }
}

pub(crate) fn is_http_page_context() -> bool {
    web_sys::window()
        .and_then(|w| w.location().protocol().ok())
        .is_some_and(|p| p.eq_ignore_ascii_case("http:"))
}

pub(crate) fn resolve_fetch_url(path: &str) -> String {
    let normalized = admission::normalize_qualia_or_http_logical_url(path);
    let path = normalized.as_str();
    if let Some(rest) = path.strip_prefix("/source/") {
        return format!("https://mediaprophet.github.io/qualiaDB/{rest}");
    }
    if !path.starts_with('/') || path.starts_with("//") || path.starts_with("/webizen-website/") {
        return path.to_string();
    }
    let prefix = web_sys::window()
        .and_then(|w| w.location().pathname().ok())
        .and_then(|p| {
            if p == "/webizen-website" || p.starts_with("/webizen-website/") {
                Some("/webizen-website")
            } else {
                None
            }
        });
    match prefix {
        Some(base) if path == "/" => format!("{base}/"),
        Some(base) => format!("{base}{path}"),
        None => path.to_string(),
    }
}

pub(crate) fn is_local_dev_host() -> bool {
    web_sys::window()
        .and_then(|w| w.location().hostname().ok())
        .map(|h| {
            let lower = h.to_ascii_lowercase();
            lower == "localhost" || lower == "127.0.0.1" || lower == "::1" || lower == "[::1]"
        })
        .unwrap_or(false)
}

fn configured_asset_mirrors() -> Vec<String> {
    let attr = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("native-world"))
        .and_then(|el| {
            el.get_attribute("data-asset-mirror")
                .or_else(|| el.get_attribute("data-asset-cdn"))
        })
        .unwrap_or_default();
    let allow_http = is_local_dev_host() || is_http_page_context();
    attr.split(',')
        .map(str::trim)
        .filter(|s| s.starts_with("https://") || (allow_http && s.starts_with("http://")))
        .map(|s| s.trim_end_matches('/').to_string())
        .collect()
}

/// Resolve ordered candidate fetch URLs via `runtime::federation` (`SignedMirrorDirectory` +
/// `qualia-qdnf` routing + `MirrorHealthTracker`) with zero hardcoded GitHub org rewrites.
pub(crate) fn candidate_fetch_urls(raw_path: &str) -> Vec<String> {
    let norm = admission::normalize_qualia_or_http_logical_url(raw_path);
    let path = norm.as_str();
    let is_federated_ns = path.starts_with("/intenteco/")
        || path.starts_with("/poiesis/")
        || path.starts_with("/humancentrichealth/")
        || raw_path.starts_with("qualia://")
        || raw_path.starts_with("q42s://")
        || raw_path.starts_with("webizen://")
        || raw_path.starts_with("solid://");
    if !is_federated_ns {
        return vec![resolve_fetch_url(path)];
    }
    let overrides = configured_asset_mirrors();
    let prefer_local = is_local_dev_host() || overrides.is_empty();
    let mut urls: Vec<String> = Vec::new();
    let mut cands = federation::resolve_federated_candidates(raw_path, &overrides, prefer_local);
    if is_local_dev_host() && overrides.is_empty() {
        cands.retain(|(_, u)| u.starts_with('/'));
    }
    for (_, cand) in cands {
        let materialized = if cand.starts_with('/') {
            resolve_fetch_url(&cand)
        } else {
            cand
        };
        if !urls.iter().any(|u| u == &materialized) {
            urls.push(materialized);
        }
    }
    if urls.is_empty() {
        urls.push(resolve_fetch_url(path));
    }
    urls
}

pub(super) async fn bytes(raw_path: &str, limit: usize) -> Result<Vec<u8>, JsValue> {
    federation::publish_federation_telemetry();
    let norm = admission::normalize_qualia_or_http_logical_url(raw_path);
    let path = norm.as_str();
    same_origin(path)?;
    let overrides = configured_asset_mirrors();
    let prefer_local = is_local_dev_host() || overrides.is_empty();
    let candidates: Vec<(String, String)> = if path.starts_with("/intenteco/")
        || path.starts_with("/poiesis/")
        || path.starts_with("/humancentrichealth/")
    {
        let mut cands = federation::resolve_federated_candidates(raw_path, &overrides, prefer_local);
        if is_local_dev_host() && overrides.is_empty() {
            cands.retain(|(_, u)| u.starts_with('/'));
        }
        cands
            .into_iter()
            .map(|(mid, u)| {
                let resolved = if u.starts_with('/') { resolve_fetch_url(&u) } else { u };
                (mid, resolved)
            })
            .collect()
    } else {
        vec![("same-origin-edge".into(), resolve_fetch_url(path))]
    };

    let win = web_sys::window().ok_or_else(|| err("No browser window"))?;
    let mut last_status: u16 = 0;
    for (idx, (mirror_id, fetch_url)) in candidates.iter().enumerate() {
        let revalidate_same_origin = fetch_url.starts_with('/')
            && (fetch_url.ends_with(".q42")
                || fetch_url.ends_with(".q42.yaml")
                || fetch_url.ends_with(".vibe")
                || fetch_url.ends_with(".cborld"));
        let needs_cors = fetch_url.starts_with("https://") || fetch_url.starts_with("http://");
        let fetch_promise = if revalidate_same_origin || needs_cors {
            let init = web_sys::RequestInit::new();
            if revalidate_same_origin {
                let _ = js_sys::Reflect::set(
                    &init,
                    &JsValue::from_str("cache"),
                    &JsValue::from_str("no-cache"),
                );
            }
            if needs_cors {
                init.set_mode(web_sys::RequestMode::Cors);
            }
            win.fetch_with_str_and_init(fetch_url, &init)
        } else {
            win.fetch_with_str(fetch_url)
        };
        let Ok(resp_val) = JsFuture::from(fetch_promise).await else {
            if idx + 1 < candidates.len() {
                federation::mark_federated_mirror_degraded(mirror_id);
            }
            continue;
        };
        let Ok(response) = resp_val.dyn_into::<web_sys::Response>() else {
            continue;
        };
        if !response.ok() {
            last_status = response.status();
            if idx + 1 < candidates.len() {
                federation::mark_federated_mirror_degraded(mirror_id);
            }
            continue;
        }
        let ab = JsFuture::from(response.array_buffer()?).await?;
        let raw = js_sys::Uint8Array::new(&ab);
        if raw.length() as usize > limit {
            return Err(err("Artifact exceeds native host load budget"));
        }
        return Ok(raw.to_vec());
    }
    Err(err(format!("Could not load {path}: {last_status}")))
}

pub(super) async fn yaml_ld_file(path: &str, limit: usize) -> Result<Value, JsValue> {
    if path.to_ascii_lowercase().ends_with(".json") {
        return Err(err(
            "Plain JSON runtime documents lack semantic @context namespaces; use .q42, .q42.yaml, .cborld, or .vibe",
        ));
    }
    let raw = bytes(path, limit).await?;
    let val: Value = webizen_cartridge::parse_yaml_value(&raw).map_err(err)?;
    webizen_cartridge::validate_yaml_ld_q42_envelope(&val)
        .map_err(|e| err(format!("Semantic yaml-ld-q42 document {path} invalid: {e}")))?;
    Ok(val)
}

pub(super) fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
