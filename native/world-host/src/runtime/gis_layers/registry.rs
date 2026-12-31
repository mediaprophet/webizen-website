// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Composable Open Earth layer catalog types and live toggle/telemetry state manager.

use super::bitemporal::{BitemporalClockState, StratumEvaluation};
use super::catalog_parse::{
    embedded_default_catalog, parse_geospatial_layers_n3, parse_geospatial_layers_yaml,
};
use super::consent_gate::{extract_https_host, is_safe_same_origin_path, GisConsentGate};
use crate::runtime::plenum_world::ScenarioBranch;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const GIS_LAYERS_N3_URL: &str = "/data/ewm/gis/geospatial-layers.n3";
pub const GIS_LAYERS_Q42_URL: &str = "/data/ewm/gis/geospatial-layers.q42";
pub const GIS_LAYERS_YAML_URL: &str = "/data/ewm/gis/geospatial-layers.q42.yaml";
pub const CIVICS_GIS_NS: &str = "https://ns.civics.au/geospatial#";
pub const HUMAN_REVIEW_STATUS: &str = "PENDING_HUMAN_REVIEW";

pub const CANONICAL_GIS_LAYER_IDS: [&str; 9] = [
    "osm-vector",
    "satellite-aerial",
    "topo-contours",
    "hydrology",
    "slga-soils",
    "biosphere-ala-gbif",
    "civic-choropleths",
    "civics-custodianship",
    "bitemporal-strata",
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GisLayerSpec {
    pub id: String,
    pub order: u8,
    pub title: String,
    pub description: String,
    pub format: String,
    pub crs: String,
    pub drape_mode: String,
    pub requires_consent: bool,
    pub default_enabled: bool,
    pub pre_consent_external_requests: u32,
    pub min_zoom: u8,
    pub max_zoom: u8,
    pub opacity: f32,
    pub temporal_min_year: f64,
    pub temporal_max_year: f64,
    pub multi_scale_layers: Vec<String>,
    pub allowed_origins: Vec<String>,
    pub local_fallback_path: Option<String>,
    pub attribution: String,
    pub licence: String,
    pub host_disclosure: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GisLayerState {
    pub spec: GisLayerSpec,
    pub enabled: bool,
    pub opacity: f32,
    pub toggle_count: u64,
    pub consented: bool,
    pub active_origin_count: usize,
    pub last_status: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GisLayerCatalog {
    pub schema: String,
    pub source_uri: String,
    pub human_review_status: String,
    pub layers: Vec<GisLayerSpec>,
}

/// Runtime manager owning the 9 composable layers, default-deny consent gate, and `1788..=2050` clock.
#[derive(Clone, Debug)]
pub struct GisLayerManager {
    catalog: GisLayerCatalog,
    layers: BTreeMap<String, GisLayerState>,
    pub consent: GisConsentGate,
    pub clock: BitemporalClockState,
}

impl Default for GisLayerManager {
    fn default() -> Self {
        Self::new_default_deny()
    }
}

impl GisLayerManager {
    pub fn new_default_deny() -> Self {
        let mut mgr = Self {
            catalog: embedded_default_catalog(),
            layers: BTreeMap::new(),
            consent: GisConsentGate::new_default_deny(),
            clock: BitemporalClockState::new(),
        };
        mgr.install_catalog(embedded_default_catalog());
        mgr
    }

    fn install_catalog(&mut self, catalog: GisLayerCatalog) {
        self.consent.clear_catalog_hosts();
        self.layers.clear();
        for spec in &catalog.layers {
            let _ = self.consent.register_catalog_origins(&spec.id, &spec.allowed_origins);
            self.layers.insert(
                spec.id.clone(),
                GisLayerState {
                    opacity: spec.opacity,
                    spec: spec.clone(),
                    enabled: false,
                    toggle_count: 0,
                    consented: false,
                    active_origin_count: 0,
                    last_status: "disabled_default_deny".into(),
                },
            );
        }
        self.catalog = catalog;
    }

    pub fn hydrate_from_n3(&mut self, n3_text: &str) -> Result<usize, String> {
        let catalog = parse_geospatial_layers_n3(n3_text)?;
        let n = catalog.layers.len();
        self.install_catalog(catalog);
        Ok(n)
    }

    pub fn hydrate_from_yaml(&mut self, raw: &[u8]) -> Result<usize, String> {
        let catalog = parse_geospatial_layers_yaml(raw)?;
        let n = catalog.layers.len();
        self.install_catalog(catalog);
        Ok(n)
    }

    pub fn layer_state(&self, layer_id: &str) -> Option<&GisLayerState> {
        self.layers.get(layer_id)
    }

    pub fn catalog_source(&self) -> &str {
        &self.catalog.source_uri
    }

    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    pub fn set_layer_enabled(
        &mut self,
        layer_id: &str,
        enabled: bool,
        allow_consent: bool,
        now_unix_s: i64,
    ) -> Result<GisLayerState, String> {
        if !self.layers.contains_key(layer_id) {
            return Err(format!("Unknown GIS layer '{layer_id}'"));
        }
        if !enabled {
            let st = self.layers.get_mut(layer_id).unwrap();
            st.enabled = false;
            st.toggle_count = st.toggle_count.saturating_add(1);
            st.last_status = if st.consented {
                "disabled_consented"
            } else {
                "disabled_default_deny"
            }
            .into();
            return Ok(st.clone());
        }
        let needs_consent =
            self.layers[layer_id].spec.requires_consent && !self.consent.is_layer_consented(layer_id);
        if needs_consent && !allow_consent {
            self.consent.record_blocked(layer_id, "", "", "consent_required");
            let st = self.layers.get_mut(layer_id).unwrap();
            st.enabled = false;
            st.last_status = "consent_required".into();
            return Err(format!(
                "Layer '{layer_id}' requires explicit opt-in consent before enabling"
            ));
        }
        if needs_consent {
            let granted = self.consent.grant_layer_all_catalog_origins(layer_id, now_unix_s)?;
            let st = self.layers.get_mut(layer_id).unwrap();
            st.consented = true;
            st.active_origin_count = granted;
        }
        let st = self.layers.get_mut(layer_id).unwrap();
        st.enabled = true;
        st.toggle_count = st.toggle_count.saturating_add(1);
        st.last_status = "enabled_consented".into();
        Ok(st.clone())
    }

    pub fn grant_layer_origin(
        &mut self,
        layer_id: &str,
        origin_or_host: &str,
        now_unix_s: i64,
    ) -> Result<(), String> {
        if !self.layers.contains_key(layer_id) {
            return Err(format!("Unknown GIS layer '{layer_id}'"));
        }
        self.consent.grant_origin(layer_id, origin_or_host, now_unix_s)?;
        let count = self.consent.consented_origins_for(layer_id).len();
        let st = self.layers.get_mut(layer_id).unwrap();
        st.consented = count > 0;
        st.active_origin_count = count;
        Ok(())
    }

    pub fn revoke_layer_consent(&mut self, layer_id: &str) -> Result<(), String> {
        let Some(st) = self.layers.get_mut(layer_id) else {
            return Err(format!("Unknown GIS layer '{layer_id}'"));
        };
        self.consent.revoke_layer(layer_id);
        st.enabled = false;
        st.consented = false;
        st.active_origin_count = 0;
        st.last_status = "disabled_default_deny".into();
        Ok(())
    }

    pub fn revoke_all_consent(&mut self) {
        self.consent.revoke_all();
        for st in self.layers.values_mut() {
            st.enabled = false;
            st.consented = false;
            st.active_origin_count = 0;
            st.last_status = "disabled_default_deny".into();
        }
    }

    pub fn set_layer_opacity(&mut self, layer_id: &str, opacity: f32) -> Result<f32, String> {
        if !opacity.is_finite() {
            return Err("Layer opacity must be finite".into());
        }
        let Some(st) = self.layers.get_mut(layer_id) else {
            return Err(format!("Unknown GIS layer '{layer_id}'"));
        };
        st.opacity = opacity.clamp(0.0, 1.0);
        Ok(st.opacity)
    }

    pub fn authorize_layer_url(&mut self, layer_id: &str, url: &str) -> Result<(), String> {
        let Some(st) = self.layers.get(layer_id) else {
            self.consent.record_blocked(layer_id, url, "", "unknown_layer");
            return Err(format!("Unknown GIS layer '{layer_id}'"));
        };
        if !is_safe_same_origin_path(url) && !st.enabled {
            self.consent.record_blocked(
                layer_id,
                url,
                extract_https_host(url).as_deref().unwrap_or(""),
                "layer_disabled",
            );
            return Err(format!(
                "External request blocked because layer '{layer_id}' is disabled"
            ));
        }
        self.consent.authorize_request(layer_id, url)
    }

    pub fn set_bitemporal_year(
        &mut self,
        year: f64,
        tx_unix_s: i64,
    ) -> Result<StratumEvaluation, String> {
        self.clock.set_year(year, tx_unix_s)
    }

    pub fn set_bitemporal_year_with_branch(
        &mut self,
        year: f64,
        branch: ScenarioBranch,
        tx_unix_s: i64,
    ) -> Result<StratumEvaluation, String> {
        self.clock.set_year_with_branch(year, branch, tx_unix_s)
    }

    pub fn telemetry_json(&self) -> Value {
        let mut ordered: Vec<&GisLayerState> = self.layers.values().collect();
        ordered.sort_by_key(|s| (s.spec.order, s.spec.id.as_str()));
        let layers_json: Vec<Value> = ordered
            .iter()
            .map(|st| {
                json!({
                    "id": st.spec.id,
                    "order": st.spec.order,
                    "title": st.spec.title,
                    "format": st.spec.format,
                    "crs": st.spec.crs,
                    "drape_mode": st.spec.drape_mode,
                    "enabled": st.enabled,
                    "consented": st.consented,
                    "requires_consent": st.spec.requires_consent,
                    "default_enabled": st.spec.default_enabled,
                    "pre_consent_external_requests": st.spec.pre_consent_external_requests,
                    "opacity": st.opacity,
                    "toggle_count": st.toggle_count,
                    "last_status": st.last_status,
                    "allowed_origins": st.spec.allowed_origins,
                    "active_origin_count": st.active_origin_count,
                    "consented_origins": self.consent.consented_origins_for(&st.spec.id),
                    "local_fallback_path": st.spec.local_fallback_path,
                    "multi_scale_layers": st.spec.multi_scale_layers,
                    "temporal_min_year": st.spec.temporal_min_year,
                    "temporal_max_year": st.spec.temporal_max_year,
                })
            })
            .collect();
        json!({
            "schema": "webizen.gis-layers-telemetry/v1",
            "catalog_source": self.catalog.source_uri,
            "human_review_status": HUMAN_REVIEW_STATUS,
            "default_deny": true,
            "layer_count": self.layers.len(),
            "enabled_count": self.layers.values().filter(|l| l.enabled).count(),
            "consented_count": self.consent.consented_layer_count(),
            "external_requests_pre_consent": self.consent.pre_consent_external_requests(),
            "external_requests_authorized": self.consent.authorized_external_requests(),
            "blocked_requests": self.consent.blocked_attempts(),
            "bitemporal": self.clock.evaluate(),
            "bitemporal_min_year": super::bitemporal::BITEMPORAL_MIN_YEAR,
            "bitemporal_max_year": super::bitemporal::BITEMPORAL_MAX_YEAR,
            "bitemporal_scrub_count": self.clock.scrub_count,
            "layers": layers_json,
            "recent_blocked": self.consent.recent_blocked(),
        })
    }
}
