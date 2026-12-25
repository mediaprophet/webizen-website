//! Allowlist validation, URI normalization (`qualia://` -> `/...`), and candidate URL resolution.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#[cfg(not(test))]
use super::super::*;

/// Trusted multi-source resolution prefixes mirroring `data/ewm/origins-allowlist.json`.
/// Tier 1 (zero-CORS same-origin) precedes Tier 2 (CORS-enabled HTTPS mirrors).
pub const DEFAULT_ALLOWED_ORIGINS: &[&str] = &[
    "/packages/",
    "/data/ewm/",
    "/intenteco/",
    "/poiesis/",
    "/realms/",
    "/manifolds/",
    "https://raw.githubusercontent.com/intenteco/",
    "https://raw.githubusercontent.com/qualia-poiesis/",
    "https://raw.githubusercontent.com/humancentrichealth/",
    "https://raw.githubusercontent.com/WebCivics/australian-history/",
    "https://assets.webizen.au/",
];

const RAW_INTENTECO_PREFIX: &str = "https://raw.githubusercontent.com/intenteco/";
const RAW_QUALIA_POIESIS_PREFIX: &str = "https://raw.githubusercontent.com/qualia-poiesis/";
const RAW_HUMANCENTRICHEALTH_PREFIX: &str = "https://raw.githubusercontent.com/humancentrichealth/";
const RAW_WEBCIVICS_HISTORY_PREFIX: &str =
    "https://raw.githubusercontent.com/WebCivics/australian-history/";

pub fn default_allowlist() -> Vec<String> {
    DEFAULT_ALLOWED_ORIGINS
        .iter()
        .map(|s| (*s).to_string())
        .collect()
}

pub fn is_valid_sha256_hex(sha256: &str) -> bool {
    sha256.len() == 64 && sha256.bytes().all(|b| b.is_ascii_hexdigit())
}

fn has_forbidden_url_pattern(url: &str) -> bool {
    if url.is_empty()
        || url.bytes().any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
        || url.starts_with("//")
        || url.contains("..")
        || url.contains('\\')
    {
        return true;
    }
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.contains("%2e%2e")
        || lower.contains("%5c")
        || lower.contains("github.com/")
        || lower.contains("/releases/download/")
    {
        return true;
    }
    if let Some(after_scheme) = lower.strip_prefix("https://") {
        let authority = after_scheme.split('/').next().unwrap_or("");
        if authority.is_empty() || authority.contains('@') || after_scheme.contains("//") {
            return true;
        }
    } else if url.contains("://") || url.contains("//") {
        return true;
    }
    false
}

fn is_safe_allowlist_prefix(prefix: &str) -> bool {
    if prefix.is_empty() || has_forbidden_url_pattern(prefix) {
        return false;
    }
    if prefix.starts_with('/') {
        prefix.ends_with('/')
    } else if let Some(rest) = prefix.strip_prefix("https://") {
        // Must include host and trailing slash so prefix matching cannot match lookalike domains.
        let mut parts = rest.splitn(2, '/');
        let host = parts.next().unwrap_or("");
        !host.is_empty() && prefix.ends_with('/')
    } else {
        false
    }
}

/// Returns `true` iff `url` is a safe, non-traversal, non-cleartext, non-GitHub-release URL
/// matching at least one safe prefix in `allowlist`.
pub fn is_allowed_asset_url(url: &str, allowlist: &[String]) -> bool {
    if has_forbidden_url_pattern(url) {
        return false;
    }
    allowlist
        .iter()
        .filter(|prefix| is_safe_allowlist_prefix(prefix))
        .any(|prefix| url.starts_with(prefix.as_str()) && url.len() > prefix.len())
}

fn push_unique_allowed(out: &mut Vec<String>, candidate: String, allowlist: &[String]) {
    if is_allowed_asset_url(&candidate, allowlist) && !out.iter().any(|u| u == &candidate) {
        out.push(candidate);
    }
}

/// Translate `qualia://...` logical asset/place URIs, `https://webizen.au/...` canonical URLs,
/// and local `http://localhost[:port]/...` / `http://127.0.0.1[:port]/...` HTTP development URLs
/// into canonical same-origin HTTP paths (`/intenteco/...`, `/poiesis/...`, `/data/ewm/...`, `/p/...`)
/// so every asset remains accessible over standard HTTP/HTTPS while preserving `qualia://`
/// forward/backward compatibility.
pub fn normalize_qualia_or_http_logical_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let lower = trimmed.to_ascii_lowercase();
    for prefix in ["qualia://intenteco/", "qualia://eco-intent/"] {
        if lower.starts_with(prefix) {
            let rest = &trimmed[prefix.len()..];
            return format!("/intenteco/{}", rest.trim_start_matches('/'));
        }
    }
    for prefix in ["qualia://poiesis/", "qualia://qualia-poiesis/"] {
        if lower.starts_with(prefix) {
            let rest = &trimmed[prefix.len()..];
            return format!("/poiesis/{}", rest.trim_start_matches('/'));
        }
    }
    if lower.starts_with("qualia://humancentrichealth/") {
        let rest = &trimmed["qualia://humancentrichealth/".len()..];
        return format!("/humancentrichealth/{}", rest.trim_start_matches('/'));
    }
    for prefix in [
        "qualia://spatial/webizen/",
        "qualia://construct/webizen/",
        "qualia://webizen/",
    ] {
        if lower.starts_with(prefix) {
            let rest = trimmed[prefix.len()..].trim_start_matches('/');
            let rest_lower = rest.to_ascii_lowercase();
            if rest_lower.starts_with("data/")
                || rest_lower.starts_with("packages/")
                || rest_lower.starts_with("realms/")
                || rest_lower.starts_with("manifolds/")
                || rest_lower.starts_with("intenteco/")
                || rest_lower.starts_with("poiesis/")
                || rest_lower.starts_with("humancentrichealth/")
                || rest_lower.starts_with("world/")
                || rest_lower.starts_with("publication/")
                || rest_lower.starts_with("pkg/")
                || rest_lower.starts_with("p/")
            {
                return format!("/{rest}");
            }
            return format!("/p/{rest}");
        }
    }
    if lower.starts_with("https://webizen.au/") {
        return format!(
            "/{}",
            trimmed["https://webizen.au/".len()..].trim_start_matches('/')
        );
    }
    if let Some(after_http) = lower
        .strip_prefix("http://")
        .or_else(|| lower.strip_prefix("https://"))
    {
        let host_port = after_http.split('/').next().unwrap_or("");
        let host_only = if host_port.starts_with('[') {
            host_port.split(']').next().unwrap_or("").trim_start_matches('[')
        } else {
            host_port.split(':').next().unwrap_or("")
        };
        if matches!(host_only, "localhost" | "127.0.0.1" | "::1") {
            let scheme_len = if lower.starts_with("https://") { 8 } else { 7 };
            let after_orig = &trimmed[scheme_len..];
            if let Some((_, path_rest)) = after_orig.split_once('/') {
                return format!("/{}", path_rest.trim_start_matches('/'));
            }
        }
    }
    trimmed.to_string()
}

/// Resolve an ordered, deduplicated list of allowlisted candidate URLs for a content-addressed
/// asset. Tier 1 same-origin paths (including `/intenteco/`) are always tried before Tier 2
/// CORS-enabled remote mirrors (`raw.githubusercontent.com/intenteco/`, Cloudflare R2, Webizen
/// Hosts). Transparently normalizes `qualia://...`, `https://webizen.au/...`, and local `http://`
/// development URLs into HTTP/HTTPS candidates. Requires a valid 64-character SHA-256 hex digest.
pub fn resolve_asset_candidates(
    logical_url: &str,
    sha256: &str,
    allowlist: &[String],
) -> Result<Vec<String>, String> {
    if !is_valid_sha256_hex(sha256) {
        return Err("Asset resolution requires a valid 64-character SHA-256 digest".into());
    }
    let normalized = normalize_qualia_or_http_logical_url(logical_url);
    let logical_url = normalized.as_str();
    if has_forbidden_url_pattern(logical_url) {
        return Err(format!("Rejected forbidden asset URL: {logical_url}"));
    }

    let mut candidates = Vec::new();

    if let Some(rest) = logical_url.strip_prefix("/intenteco/") {
        let mut parts = rest.splitn(2, '/');
        let slug = parts.next().unwrap_or("");
        let sub_path = parts.next().unwrap_or("");
        if slug.is_empty() || sub_path.is_empty() {
            return Err(format!("Incomplete /intenteco/ asset path: {logical_url}"));
        }
        // Tier 1: same-origin local zero-copy mount or same-origin Pages mount.
        push_unique_allowed(&mut candidates, logical_url.to_string(), allowlist);
        // Tier 2: CORS-enabled remote mirrors.
        for prefix in allowlist {
            if !is_safe_allowlist_prefix(prefix)
                || !prefix.starts_with("https://")
                || prefix == RAW_HUMANCENTRICHEALTH_PREFIX
                || prefix == RAW_QUALIA_POIESIS_PREFIX
                || prefix == RAW_WEBCIVICS_HISTORY_PREFIX
            {
                continue;
            }
            if prefix == RAW_INTENTECO_PREFIX {
                let raw_url = format!("{RAW_INTENTECO_PREFIX}{slug}/main/{sub_path}");
                push_unique_allowed(&mut candidates, raw_url, allowlist);
            } else {
                let mirror_url = format!("{prefix}intenteco/{slug}/{sub_path}");
                push_unique_allowed(&mut candidates, mirror_url, allowlist);
            }
        }
    } else if let Some(rest) = logical_url.strip_prefix("/poiesis/") {
        let mut parts = rest.splitn(2, '/');
        let slug = parts.next().unwrap_or("");
        let sub_path = parts.next().unwrap_or("");
        if slug.is_empty() || sub_path.is_empty() {
            return Err(format!("Incomplete /poiesis/ asset path: {logical_url}"));
        }
        push_unique_allowed(&mut candidates, logical_url.to_string(), allowlist);
        for prefix in allowlist {
            if !is_safe_allowlist_prefix(prefix)
                || !prefix.starts_with("https://")
                || prefix == RAW_HUMANCENTRICHEALTH_PREFIX
                || prefix == RAW_INTENTECO_PREFIX
                || prefix == RAW_WEBCIVICS_HISTORY_PREFIX
            {
                continue;
            }
            if prefix == RAW_QUALIA_POIESIS_PREFIX {
                let raw_url = format!("{RAW_QUALIA_POIESIS_PREFIX}{slug}/main/{sub_path}");
                push_unique_allowed(&mut candidates, raw_url, allowlist);
            } else {
                let mirror_url = format!("{prefix}poiesis/{slug}/{sub_path}");
                push_unique_allowed(&mut candidates, mirror_url, allowlist);
            }
        }
    } else if let Some(rest) = logical_url.strip_prefix(RAW_INTENTECO_PREFIX) {
        let mut parts = rest.splitn(3, '/');
        let slug = parts.next().unwrap_or("");
        let branch = parts.next().unwrap_or("");
        let sub_path = parts.next().unwrap_or("");
        if !slug.is_empty() && !branch.is_empty() && !sub_path.is_empty() {
            // Prefer Tier 1 local zero-copy /intenteco/ mount before remote mirror.
            let local_url = format!("/intenteco/{slug}/{sub_path}");
            push_unique_allowed(&mut candidates, local_url, allowlist);
        }
        push_unique_allowed(&mut candidates, logical_url.to_string(), allowlist);
        if !slug.is_empty() && !sub_path.is_empty() {
            for prefix in allowlist {
                if !is_safe_allowlist_prefix(prefix)
                    || !prefix.starts_with("https://")
                    || prefix == RAW_INTENTECO_PREFIX
                    || prefix == RAW_QUALIA_POIESIS_PREFIX
                    || prefix == RAW_HUMANCENTRICHEALTH_PREFIX
                    || prefix == RAW_WEBCIVICS_HISTORY_PREFIX
                {
                    continue;
                }
                let mirror_url = format!("{prefix}intenteco/{slug}/{sub_path}");
                push_unique_allowed(&mut candidates, mirror_url, allowlist);
            }
        }
    } else if let Some(rest) = logical_url.strip_prefix(RAW_QUALIA_POIESIS_PREFIX) {
        let mut parts = rest.splitn(3, '/');
        let slug = parts.next().unwrap_or("");
        let branch = parts.next().unwrap_or("");
        let sub_path = parts.next().unwrap_or("");
        if !slug.is_empty() && !branch.is_empty() && !sub_path.is_empty() {
            let local_url = format!("/poiesis/{slug}/{sub_path}");
            push_unique_allowed(&mut candidates, local_url, allowlist);
        }
        push_unique_allowed(&mut candidates, logical_url.to_string(), allowlist);
        if !slug.is_empty() && !sub_path.is_empty() {
            for prefix in allowlist {
                if !is_safe_allowlist_prefix(prefix)
                    || !prefix.starts_with("https://")
                    || prefix == RAW_INTENTECO_PREFIX
                    || prefix == RAW_QUALIA_POIESIS_PREFIX
                    || prefix == RAW_HUMANCENTRICHEALTH_PREFIX
                    || prefix == RAW_WEBCIVICS_HISTORY_PREFIX
                {
                    continue;
                }
                let mirror_url = format!("{prefix}poiesis/{slug}/{sub_path}");
                push_unique_allowed(&mut candidates, mirror_url, allowlist);
            }
        }
    } else if logical_url.starts_with('/') {
        // Tier 1 same-origin (/packages/, /data/ewm/, /realms/, /manifolds/).
        push_unique_allowed(&mut candidates, logical_url.to_string(), allowlist);
        let rel = logical_url.trim_start_matches('/');
        for prefix in allowlist {
            if !is_safe_allowlist_prefix(prefix)
                || !prefix.starts_with("https://")
                || prefix == RAW_INTENTECO_PREFIX
                || prefix == RAW_QUALIA_POIESIS_PREFIX
                || prefix == RAW_HUMANCENTRICHEALTH_PREFIX
                || prefix == RAW_WEBCIVICS_HISTORY_PREFIX
            {
                continue;
            }
            let mirror_url = format!("{prefix}{rel}");
            push_unique_allowed(&mut candidates, mirror_url, allowlist);
        }
    } else if logical_url.starts_with("https://") {
        push_unique_allowed(&mut candidates, logical_url.to_string(), allowlist);
    }

    if candidates.is_empty() {
        return Err(format!(
            "No allowlisted asset candidates resolved for {logical_url}"
        ));
    }
    Ok(candidates)
}

#[cfg(not(test))]
#[allow(dead_code)]
pub fn parse_allowlist_json(raw: &str) -> Result<Vec<String>, String> {
    let val: Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    if let Some(arr) = val.get("allowed_prefixes").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(s) = item.as_str() {
                if is_safe_allowlist_prefix(s) && !out.iter().any(|p| p == s) {
                    out.push(s.to_string());
                }
            }
        }
    }
    if out.is_empty() {
        return Err("origins-allowlist.json contains no valid prefixes".into());
    }
    Ok(out)
}
