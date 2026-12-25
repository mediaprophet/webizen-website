//! Dynamic CDN origin normalization and ordered candidate URL expansion (`WP-10`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

/// Normalize an optional `<canvas data-asset-cdn="https://assets.webizen.au">` origin override (`WP-10`).
pub fn normalize_dynamic_cdn_origin(raw_attr: Option<&str>) -> Option<String> {
    let trimmed = raw_attr?.trim().trim_end_matches('/');
    if trimmed.is_empty()
        || !trimmed.starts_with("https://")
        || trimmed.contains("..")
        || trimmed.contains('\\')
        || trimmed.contains('@')
        || trimmed
            .bytes()
            .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
    {
        return None;
    }
    let after_scheme = trimmed.strip_prefix("https://")?;
    if after_scheme.is_empty() || after_scheme.contains("//") {
        return None;
    }
    let host = after_scheme.split('/').next().unwrap_or("");
    if host.is_empty() {
        return None;
    }
    Some(trimmed.to_string())
}

/// Resolve ordered candidate fetch URLs for `/intenteco/`, `/poiesis/`, `/humancentrichealth/`,
/// and same-origin paths. When `asset_cdn_override` (`<canvas data-asset-cdn="https://assets.webizen.au">`)
/// is configured, R2 HTTP/3 is tried first (`priority 0`) with automatic fallback to
/// `raw.githubusercontent.com` (`priority 1`) and same-origin (`WP-10`).
pub fn expand_dynamic_asset_candidates(
    logical_url: &str,
    asset_cdn_override: Option<&str>,
    is_local_dev: bool,
) -> Vec<String> {
    let mut norm = super::super::admission::normalize_qualia_or_http_logical_url(logical_url);
    if let Some(rest) = norm.strip_prefix("https://raw.githubusercontent.com/intenteco/") {
        let mut parts = rest.splitn(3, '/');
        let slug = parts.next().unwrap_or("");
        let _branch = parts.next().unwrap_or("");
        let sub = parts.next().unwrap_or("");
        if !slug.is_empty() && !sub.is_empty() {
            norm = format!("/intenteco/{slug}/{sub}");
        }
    } else if let Some(rest) =
        norm.strip_prefix("https://raw.githubusercontent.com/qualia-poiesis/")
    {
        let mut parts = rest.splitn(3, '/');
        let slug = parts.next().unwrap_or("");
        let _branch = parts.next().unwrap_or("");
        let sub = parts.next().unwrap_or("");
        if !slug.is_empty() && !sub.is_empty() {
            norm = format!("/poiesis/{slug}/{sub}");
        }
    } else if let Some(rest) =
        norm.strip_prefix("https://raw.githubusercontent.com/humancentrichealth/")
    {
        let mut parts = rest.splitn(3, '/');
        let slug = parts.next().unwrap_or("");
        let _branch = parts.next().unwrap_or("");
        let sub = parts.next().unwrap_or("");
        if !slug.is_empty() && !sub.is_empty() {
            norm = format!("/humancentrichealth/{slug}/{sub}");
        }
    }
    let logical_url = norm.as_str();
    if !logical_url.starts_with('/') || logical_url.starts_with("//") {
        return vec![logical_url.to_string()];
    }
    let mut urls = Vec::new();
    let cdn = normalize_dynamic_cdn_origin(asset_cdn_override);
    if let Some(ref cdn_base) = cdn {
        urls.push(format!("{cdn_base}{logical_url}"));
    }
    if is_local_dev {
        urls.push(logical_url.to_string());
    }
    if let Some(rest) = logical_url.strip_prefix("/intenteco/") {
        if let Some((slug, sub)) = rest.split_once('/') {
            if !slug.is_empty() && !sub.is_empty() {
                urls.push(format!(
                    "https://raw.githubusercontent.com/intenteco/{slug}/main/{sub}"
                ));
            }
        }
    } else if let Some(rest) = logical_url.strip_prefix("/poiesis/") {
        if let Some((slug, sub)) = rest.split_once('/') {
            if !slug.is_empty() && !sub.is_empty() {
                urls.push(format!(
                    "https://raw.githubusercontent.com/qualia-poiesis/{slug}/main/{sub}"
                ));
            }
        }
    } else if let Some(rest) = logical_url.strip_prefix("/humancentrichealth/") {
        if let Some((slug, sub)) = rest.split_once('/') {
            if !slug.is_empty() && !sub.is_empty() {
                urls.push(format!(
                    "https://raw.githubusercontent.com/humancentrichealth/{slug}/main/{sub}"
                ));
            }
        }
    } else if let Some(sub) = logical_url.strip_prefix("/data/ewm/history-exhibit-01/assets/") {
        if !sub.is_empty() {
            urls.push(format!(
                "https://raw.githubusercontent.com/WebCivics/australian-history/main/exhibits/beyond_the_limits_lhotsky_mcfarlane/assets/{sub}"
            ));
        }
    }
    if !is_local_dev && !urls.iter().any(|u| u == logical_url) {
        urls.push(logical_url.to_string());
    }
    urls
}
