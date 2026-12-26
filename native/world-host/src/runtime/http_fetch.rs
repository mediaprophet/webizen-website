//! Same-origin HTTP fetch helpers and mirror URL resolution for `webizen-world-host`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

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
        .and_then(|el| el.get_attribute("data-asset-mirror"))
        .unwrap_or_default();
    let allow_http = is_local_dev_host() || is_http_page_context();
    attr.split(',')
        .map(str::trim)
        .filter(|s| s.starts_with("https://") || (allow_http && s.starts_with("http://")))
        .map(|s| s.trim_end_matches('/').to_string())
        .collect()
}

pub(crate) fn candidate_fetch_urls(raw_path: &str) -> Vec<String> {
    let norm = admission::normalize_qualia_or_http_logical_url(raw_path);
    let path = norm.as_str();
    let local_url = resolve_fetch_url(path);
    let mut remote_urls: Vec<String> = Vec::new();
    if path.starts_with("/intenteco/")
        || path.starts_with("/poiesis/")
        || path.starts_with("/humancentrichealth/")
    {
        for mirror in configured_asset_mirrors() {
            remote_urls.push(format!("{mirror}{path}"));
        }
    }
    if let Some(rest) = path.strip_prefix("/intenteco/") {
        if let Some((slug, sub)) = rest.split_once('/') {
            if !slug.is_empty() && !sub.is_empty() {
                remote_urls.push(format!(
                    "https://raw.githubusercontent.com/intenteco/{slug}/main/{sub}"
                ));
            }
        }
    } else if let Some(rest) = path.strip_prefix("/poiesis/") {
        if let Some((slug, sub)) = rest.split_once('/') {
            if !slug.is_empty() && !sub.is_empty() {
                remote_urls.push(format!(
                    "https://raw.githubusercontent.com/qualia-poiesis/{slug}/main/{sub}"
                ));
            }
        }
    } else if let Some(rest) = path.strip_prefix("/humancentrichealth/") {
        if let Some((slug, sub)) = rest.split_once('/') {
            if !slug.is_empty() && !sub.is_empty() {
                remote_urls.push(format!(
                    "https://raw.githubusercontent.com/humancentrichealth/{slug}/main/{sub}"
                ));
            }
        }
    } else if let Some(sub) = path.strip_prefix("/data/ewm/history-exhibit-01/assets/") {
        if !sub.is_empty() {
            remote_urls.push(format!(
                "https://raw.githubusercontent.com/WebCivics/australian-history/main/exhibits/beyond_the_limits_lhotsky_mcfarlane/assets/{sub}"
            ));
        }
    }
    let mut urls = Vec::with_capacity(remote_urls.len() + 1);
    if !remote_urls.is_empty() {
        if is_local_dev_host() {
            urls.push(local_url);
            urls.extend(remote_urls);
        } else {
            urls.extend(remote_urls);
            urls.push(local_url);
        }
    } else {
        urls.push(local_url);
    }
    urls
}

pub(super) async fn bytes(raw_path: &str, limit: usize) -> Result<Vec<u8>, JsValue> {
    let norm = admission::normalize_qualia_or_http_logical_url(raw_path);
    let path = norm.as_str();
    same_origin(path)?;
    let candidates = candidate_fetch_urls(path);
    let win = web_sys::window().ok_or_else(|| err("No browser window"))?;
    let mut last_status: u16 = 0;
    for fetch_url in &candidates {
        let revalidate_same_origin = fetch_url.starts_with('/')
            && (fetch_url.ends_with(".q42")
                || fetch_url.ends_with(".q42.yaml")
                || fetch_url.ends_with(".vibe")
                || fetch_url.ends_with(".cborld"));
        let needs_cors = fetch_url.starts_with("https://");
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
