// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! EWM-07: auditable `ewm_static` prefixes. Same-origin `/packages/`,
//! `/intenteco/`, `/poiesis/`, `/manifolds/`, `/realms/`, and `/data/ewm/`
//! already bypass inside FetchRangeService. Live GIS stays default-deny until opt-in.

use qualia_core_db::net::disclosure::NetworkDisclosureRegistry;
use qualia_core_db::net::fetch_range_wasm::{authorize_url, EWM_RANGE_ADAPTER, STATIC_PREFIXES};

pub fn empty_registry() -> NetworkDisclosureRegistry {
    NetworkDisclosureRegistry::new()
}

pub fn ewm_static_prefixes() -> &'static [&'static str] {
    STATIC_PREFIXES
}

pub fn live_gis_denied(url: &str) -> bool {
    authorize_url(&empty_registry(), EWM_RANGE_ADAPTER, url).is_err()
}

use std::collections::BTreeMap;

fn normalize_host(raw: &str) -> Option<String> {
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
    Some(trimmed.to_ascii_lowercase())
}

fn valid_layer_id(layer_id: &str) -> bool {
    !layer_id.is_empty()
        && !layer_id.chars().any(char::is_whitespace)
        && !layer_id.contains("..")
        && !layer_id.contains('/')
        && !layer_id.contains('\\')
}

/// Pure-Rust default-deny consent ledger for opt-in external geospatial layers.
/// Each granted `layer_id` is pinned to a single normalized `host`; any host
/// mismatch or missing grant fails closed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExternalLayerConsentLedger {
    grants: BTreeMap<String, String>,
}

impl ExternalLayerConsentLedger {
    pub fn default_deny() -> Self {
        Self {
            grants: BTreeMap::new(),
        }
    }

    pub fn new() -> Self {
        Self::default_deny()
    }

    pub fn grant(&mut self, layer_id: &str, host: &str) {
        if !valid_layer_id(layer_id) {
            return;
        }
        if let Some(normalized) = normalize_host(host) {
            self.grants.insert(layer_id.to_string(), normalized);
        }
    }

    pub fn revoke(&mut self, layer_id: &str) {
        self.grants.remove(layer_id);
    }

    pub fn revoke_all(&mut self) {
        self.grants.clear();
    }

    pub fn is_allowed(&self, layer_id: &str, host: &str) -> bool {
        let Some(granted_host) = self.grants.get(layer_id) else {
            return false;
        };
        let Some(normalized) = normalize_host(host) else {
            return false;
        };
        granted_host == &normalized
    }

    pub fn consented_layers(&self) -> Vec<&str> {
        self.grants.keys().map(String::as_str).collect()
    }

    pub fn granted_host(&self, layer_id: &str) -> Option<&str> {
        self.grants.get(layer_id).map(String::as_str)
    }

    pub fn to_disclosure_registry(&self, adapter_id: &str) -> NetworkDisclosureRegistry {
        let mut registry = NetworkDisclosureRegistry::new();
        for (layer_id, host) in &self.grants {
            registry.register_egress(
                adapter_id,
                &format!("https://{host}/"),
                &format!("Opt-in geospatial layer {layer_id}"),
                "Explicit visitor layer consent",
            );
        }
        registry
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_deny_blocks_all_unconsented_layers() {
        let ledger = ExternalLayerConsentLedger::default_deny();
        assert!(ledger.consented_layers().is_empty());
        assert!(!ledger.is_allowed("osm-standard", "tile.openstreetmap.org"));
        assert!(!ledger.is_allowed("esa-worldcover-10m", "services.terrascope.be"));
        assert!(!ledger.is_allowed("wikidata-act-catchment-landmarks", "query.wikidata.org"));
    }

    #[test]
    fn host_mismatch_and_invalid_inputs_fail_closed() {
        let mut ledger = ExternalLayerConsentLedger::default_deny();
        ledger.grant("osm-standard", "tile.openstreetmap.org");

        assert!(ledger.is_allowed("osm-standard", "tile.openstreetmap.org"));
        assert!(ledger.is_allowed("osm-standard", "TILE.OPENSTREETMAP.ORG"));
        assert!(!ledger.is_allowed("osm-standard", "evil.example.com"));
        assert!(!ledger.is_allowed("osm-standard", "tile.openstreetmap.org.evil.com"));
        assert!(!ledger.is_allowed("osm-standard", "https://tile.openstreetmap.org"));
        assert!(!ledger.is_allowed("osm-standard", ""));
        assert!(!ledger.is_allowed("other-layer", "tile.openstreetmap.org"));

        ledger.grant("", "tile.openstreetmap.org");
        ledger.grant("bad/layer", "tile.openstreetmap.org");
        ledger.grant("bad-host", "https://tile.openstreetmap.org/0/0/0.png");
        ledger.grant("bad-userinfo", "user@tile.openstreetmap.org");
        assert_eq!(ledger.consented_layers(), vec!["osm-standard"]);
    }

    #[test]
    fn grant_revoke_and_revoke_all_lifecycle() {
        let mut ledger = ExternalLayerConsentLedger::default_deny();
        ledger.grant("osm-standard", "tile.openstreetmap.org");
        ledger.grant("esa-worldcover-10m", "services.terrascope.be");
        ledger.grant("wikidata-act-catchment-landmarks", "query.wikidata.org");

        assert_eq!(
            ledger.consented_layers(),
            vec![
                "esa-worldcover-10m",
                "osm-standard",
                "wikidata-act-catchment-landmarks"
            ]
        );
        assert_eq!(
            ledger.granted_host("osm-standard"),
            Some("tile.openstreetmap.org")
        );

        ledger.revoke("osm-standard");
        assert!(!ledger.is_allowed("osm-standard", "tile.openstreetmap.org"));
        assert!(ledger.is_allowed("esa-worldcover-10m", "services.terrascope.be"));
        assert_eq!(
            ledger.consented_layers(),
            vec!["esa-worldcover-10m", "wikidata-act-catchment-landmarks"]
        );

        let reg = ledger.to_disclosure_registry(EWM_RANGE_ADAPTER);
        assert!(reg.check_egress_consent(EWM_RANGE_ADAPTER, "https://services.terrascope.be/wms/v2"));
        assert!(!reg.check_egress_consent(EWM_RANGE_ADAPTER, "https://tile.openstreetmap.org/0/0/0.png"));

        ledger.revoke_all();
        assert!(ledger.consented_layers().is_empty());
        assert!(!ledger.is_allowed("esa-worldcover-10m", "services.terrascope.be"));
        assert!(!ledger.is_allowed("wikidata-act-catchment-landmarks", "query.wikidata.org"));
    }

    #[test]
    fn existing_consent_helpers_remain_default_deny() {
        assert!(live_gis_denied("https://tile.openstreetmap.org/0/0/0.png"));
        assert!(!live_gis_denied("/packages/by-sha256/0123456789abcdef"));
        assert!(ewm_static_prefixes().contains(&"/packages/"));
        assert!(ewm_static_prefixes().contains(&"/intenteco/"));
        assert!(ewm_static_prefixes().contains(&"/poiesis/"));
        assert!(ewm_static_prefixes().contains(&"/manifolds/"));
        assert!(ewm_static_prefixes().contains(&"/realms/"));
        assert!(ewm_static_prefixes().contains(&"/data/ewm/"));
    }
}