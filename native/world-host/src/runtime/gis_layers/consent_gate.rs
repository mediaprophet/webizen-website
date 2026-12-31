// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Strict default-deny per-(layer, origin) consent gate ensuring zero pre-consent
//! external HTTP requests across all 9 composable Open Earth GIS layers.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const MAX_BLOCKED_HISTORY: usize = 32;

/// Audit record for a blocked external or unconsented GIS request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockedRequestRecord {
    pub layer_id: String,
    pub url: String,
    pub origin_host: String,
    pub reason: String,
}

/// Persistent in-session consent ledger keyed by `(layer_id, origin_host)`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GisConsentGate {
    catalog_hosts: BTreeMap<String, BTreeSet<String>>,
    grants: BTreeMap<String, BTreeSet<String>>,
    grant_timestamps: BTreeMap<(String, String), i64>,
    blocked_attempts: u64,
    authorized_external_requests: u64,
    pre_consent_external_requests: u64,
    recent_blocked: Vec<BlockedRequestRecord>,
}

pub fn valid_layer_id(layer_id: &str) -> bool {
    !layer_id.is_empty()
        && layer_id.len() <= 64
        && layer_id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

pub fn normalize_host(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains('?')
        || trimmed.contains('#')
        || trimmed.contains('@')
        || trimmed.contains("..")
        || trimmed.bytes().any(|b| b <= b' ' || b == 0x7f)
    {
        return None;
    }
    let host = if let Some(stripped) = trimmed.strip_suffix(":443") {
        stripped
    } else if trimmed.contains(':') {
        return None;
    } else {
        trimmed
    };
    if host.is_empty() || host.starts_with('.') || host.ends_with('.') {
        return None;
    }
    let lower = host.to_ascii_lowercase();
    if !lower
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
    {
        return None;
    }
    Some(lower)
}

/// Extract the exact normalized lowercase host from an `https://` URL, rejecting
/// insecure `http://`, userinfo `@`, non-443 ports, path traversal, and control bytes.
pub fn extract_https_host(url: &str) -> Option<String> {
    let trimmed = url.trim();
    if trimmed.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return None;
    }
    let rest = trimmed.strip_prefix("https://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.is_empty() || authority.contains('@') || authority.contains('\\') {
        return None;
    }
    normalize_host(authority)
}

/// Accept bare hostnames or canonical `https://<origin>` strings.
pub fn normalize_origin_host(origin_or_host: &str) -> Option<String> {
    let trimmed = origin_or_host.trim();
    if trimmed.starts_with("https://") {
        let host = extract_https_host(trimmed)?;
        let rest = trimmed.strip_prefix("https://")?;
        if rest.contains('?') || rest.contains('#') {
            return None;
        }
        return Some(host);
    }
    if trimmed.contains("://") || trimmed.starts_with("//") {
        return None;
    }
    normalize_host(trimmed)
}

/// Validate a safe same-origin relative path (never external, never `//`, never `..`).
pub fn is_safe_same_origin_path(path: &str) -> bool {
    let trimmed = path.trim();
    if !trimmed.starts_with('/')
        || trimmed.starts_with("//")
        || trimmed.contains('\\')
        || trimmed.bytes().any(|b| b < 0x20 || b == 0x7f)
    {
        return false;
    }
    let path_only = trimmed.split(['?', '#']).next().unwrap_or(trimmed);
    !path_only.split('/').any(|seg| seg == "..")
}

impl GisConsentGate {
    pub fn new_default_deny() -> Self {
        Self::default()
    }

    /// Pin the catalog-approved HTTPS origin hosts for a layer. Any future consent grant
    /// or request targeting a host outside this set is rejected fail-closed.
    pub fn register_catalog_origins(
        &mut self,
        layer_id: &str,
        origins: &[String],
    ) -> Result<(), String> {
        if !valid_layer_id(layer_id) {
            return Err(format!("Invalid GIS layer id: '{layer_id}'"));
        }
        let mut hosts = BTreeSet::new();
        for origin in origins {
            let host = extract_https_host(origin)
                .ok_or_else(|| format!("Layer '{layer_id}' declares disallowed origin '{origin}'"))?;
            hosts.insert(host);
        }
        self.catalog_hosts.insert(layer_id.to_string(), hosts.clone());
        if let Some(existing) = self.grants.get_mut(layer_id) {
            existing.retain(|h| hosts.contains(h));
            if existing.is_empty() {
                self.grants.remove(layer_id);
            }
        }
        self.grant_timestamps
            .retain(|(lid, h), _| lid != layer_id || hosts.contains(h));
        Ok(())
    }

    pub fn clear_catalog_hosts(&mut self) {
        self.catalog_hosts.clear();
        self.grants.clear();
        self.grant_timestamps.clear();
    }

    pub fn grant_origin(
        &mut self,
        layer_id: &str,
        origin_or_host: &str,
        granted_at_unix_s: i64,
    ) -> Result<String, String> {
        if !valid_layer_id(layer_id) {
            return Err(format!("Invalid GIS layer id: '{layer_id}'"));
        }
        let host = normalize_origin_host(origin_or_host)
            .ok_or_else(|| format!("Disallowed or invalid GIS origin '{origin_or_host}'"))?;
        if let Some(allowed) = self.catalog_hosts.get(layer_id) {
            if !allowed.contains(&host) {
                return Err(format!(
                    "Origin '{host}' is not approved in catalog for layer '{layer_id}'"
                ));
            }
        }
        self.grants
            .entry(layer_id.to_string())
            .or_default()
            .insert(host.clone());
        self.grant_timestamps
            .insert((layer_id.to_string(), host.clone()), granted_at_unix_s);
        Ok(host)
    }

    pub fn grant_layer_all_catalog_origins(
        &mut self,
        layer_id: &str,
        granted_at_unix_s: i64,
    ) -> Result<usize, String> {
        let Some(allowed) = self.catalog_hosts.get(layer_id).cloned() else {
            return Err(format!("Unknown GIS layer id: '{layer_id}'"));
        };
        if allowed.is_empty() {
            return Err(format!("Layer '{layer_id}' has no registered catalog origins"));
        }
        let count = allowed.len();
        for host in allowed {
            self.grant_origin(layer_id, &host, granted_at_unix_s)?;
        }
        Ok(count)
    }

    pub fn revoke_origin(&mut self, layer_id: &str, origin_or_host: &str) -> bool {
        let Some(host) = normalize_origin_host(origin_or_host) else {
            return false;
        };
        let mut removed = false;
        if let Some(set) = self.grants.get_mut(layer_id) {
            removed = set.remove(&host);
            if set.is_empty() {
                self.grants.remove(layer_id);
            }
        }
        self.grant_timestamps
            .remove(&(layer_id.to_string(), host));
        removed
    }

    pub fn revoke_layer(&mut self, layer_id: &str) {
        self.grants.remove(layer_id);
        self.grant_timestamps.retain(|(lid, _), _| lid != layer_id);
    }

    pub fn revoke_all(&mut self) {
        self.grants.clear();
        self.grant_timestamps.clear();
    }

    pub fn is_layer_consented(&self, layer_id: &str) -> bool {
        self.grants
            .get(layer_id)
            .is_some_and(|hosts| !hosts.is_empty())
    }

    pub fn is_origin_allowed(&self, layer_id: &str, origin_or_host: &str) -> bool {
        let Some(host) = normalize_origin_host(origin_or_host) else {
            return false;
        };
        if let Some(allowed) = self.catalog_hosts.get(layer_id) {
            if !allowed.contains(&host) {
                return false;
            }
        }
        self.grants
            .get(layer_id)
            .is_some_and(|set| set.contains(&host))
    }

    pub fn consented_origins_for(&self, layer_id: &str) -> Vec<String> {
        self.grants
            .get(layer_id)
            .map(|set| set.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn consented_layer_count(&self) -> usize {
        self.grants.len()
    }

    pub fn record_blocked(&mut self, layer_id: &str, url: &str, origin_host: &str, reason: &str) {
        self.blocked_attempts = self.blocked_attempts.saturating_add(1);
        if self.recent_blocked.len() >= MAX_BLOCKED_HISTORY {
            self.recent_blocked.remove(0);
        }
        self.recent_blocked.push(BlockedRequestRecord {
            layer_id: layer_id.to_string(),
            url: url.to_string(),
            origin_host: origin_host.to_string(),
            reason: reason.to_string(),
        });
    }

    /// Fail-closed authorization check for a URL requested on behalf of `layer_id`.
    /// Same-origin safe paths pass without counting as external egress; every external URL
    /// requires HTTPS and an explicit grant for `(layer_id, host)`.
    pub fn authorize_request(&mut self, layer_id: &str, url: &str) -> Result<(), String> {
        let trimmed = url.trim();
        if is_safe_same_origin_path(trimmed) {
            return Ok(());
        }
        if trimmed.to_ascii_lowercase().starts_with("http://") {
            self.record_blocked(layer_id, trimmed, "", "insecure_http_denied");
            return Err(format!("Insecure HTTP denied for layer '{layer_id}': {trimmed}"));
        }
        let Some(host) = extract_https_host(trimmed) else {
            self.record_blocked(layer_id, trimmed, "", "invalid_or_disallowed_url");
            return Err(format!("Invalid or disallowed URL denied for layer '{layer_id}': {trimmed}"));
        };
        if !self.is_origin_allowed(layer_id, &host) {
            self.record_blocked(layer_id, trimmed, &host, "consent_required");
            return Err(format!(
                "Default-deny consent gate blocked external request for layer '{layer_id}' host '{host}'"
            ));
        }
        self.authorized_external_requests = self.authorized_external_requests.saturating_add(1);
        Ok(())
    }

    pub fn blocked_attempts(&self) -> u64 {
        self.blocked_attempts
    }

    pub fn authorized_external_requests(&self) -> u64 {
        self.authorized_external_requests
    }

    pub fn pre_consent_external_requests(&self) -> u64 {
        self.pre_consent_external_requests
    }

    pub fn recent_blocked(&self) -> &[BlockedRequestRecord] {
        &self.recent_blocked
    }

    /// Bridge active grants into QualiaDB's `NetworkDisclosureRegistry`.
    #[cfg(feature = "qualia-runtime")]
    pub fn to_disclosure_registry(
        &self,
        adapter_id: &str,
    ) -> qualia_core_db::net::disclosure::NetworkDisclosureRegistry {
        let mut registry = qualia_core_db::net::disclosure::NetworkDisclosureRegistry::new();
        for (layer_id, hosts) in &self.grants {
            for host in hosts {
                registry.register_egress(
                    adapter_id,
                    &format!("https://{host}/"),
                    &format!("Opt-in Open Earth geospatial layer {layer_id}"),
                    "Explicit human-agency per-layer origin consent",
                );
            }
        }
        registry
    }
}
