// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Dynamic CDN origin normalization and QECP-signed federated candidate URL expansion (`WP-10`, `REQ-DECENT-01`).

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
                if !slug.is_empty()
                    && !rest.is_empty()
                    && matches!(branch_or_sub, "main" | "master")
                {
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

/// Resolve ordered candidate fetch URLs for `/intenteco/`, `/poiesis/`, `/humancentrichealth/`,
/// and `qualia://` logical paths via `runtime::federation::resolve_federated_candidates`
/// (`SignedMirrorDirectory` + `qualia-qdnf` routing + `MirrorHealthTracker`) — with zero
/// hardcoded third-party git host rewrites (`REQ-DECENT-01`).
pub fn expand_dynamic_asset_candidates(
    logical_url: &str,
    asset_cdn_override: Option<&str>,
    is_local_dev: bool,
) -> Vec<String> {
    let canonical = canonicalize_catalog_asset_path(logical_url);
    let logical_path = canonical.as_str();
    if !logical_path.starts_with('/') || logical_path.starts_with("//") {
        return vec![logical_path.to_string()];
    }
    let cdn = normalize_dynamic_cdn_origin(asset_cdn_override);
    let overrides: Vec<String> = cdn.iter().cloned().collect();
    let prefer_same_origin = is_local_dev || overrides.is_empty();
    let mut cands = crate::runtime::federation::resolve_federated_candidates(
        logical_path,
        &overrides,
        prefer_same_origin,
    );
    if is_local_dev && overrides.is_empty() {
        cands.retain(|(_, u)| u.starts_with('/'));
    }
    let mut urls: Vec<String> = Vec::with_capacity(cands.len() + 1);
    for (_, u) in cands {
        if !urls.iter().any(|existing| existing == &u) {
            urls.push(u);
        }
    }
    if !urls.iter().any(|existing| existing == logical_path) {
        urls.push(logical_path.to_string());
    }
    urls
}
