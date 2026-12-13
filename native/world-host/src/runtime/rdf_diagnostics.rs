//! Live Attention-Driven RDF / N3 Diagnostic Timeline & Scene-Integrity Gate (Phase 0).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Platform-agnostic diagnostic graph (testable natively via `pack_host::rdf_diagnostics`
//! and published on `wasm32` into `<script type="text/n3" id="qualia-diagnostic-timeline">`
//! plus `data-diag-*` attributes on `#native-world` so both human reviewers and sandboxed
//! browser tests can inspect asset lifecycles, metric envelopes, water/terrain clearance,
//! and bound WGSL shader pipelines without relying on `window` JS evaluation).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Write as _;

pub const MAX_TIMELINE_EVENTS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    AttentionCell,
    AssetAdmitted,
    AssetEvicted,
    AssetDeferred,
    ShaderBound,
    WaterConfigured,
    PlaceLoaded,
}

impl EventKind {
    pub const fn as_iri_local(self) -> &'static str {
        match self {
            Self::AttentionCell => "AttentionCell",
            Self::AssetAdmitted => "AssetAdmitted",
            Self::AssetEvicted => "AssetEvicted",
            Self::AssetDeferred => "AssetDeferred",
            Self::ShaderBound => "ShaderBound",
            Self::WaterConfigured => "WaterConfigured",
            Self::PlaceLoaded => "PlaceLoaded",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimelineEvent {
    pub seq: u64,
    pub t_ms: f64,
    pub phase: &'static str,
    pub kind: EventKind,
    pub asset_id: String,
    pub url: String,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AssetDiagnosticRecord {
    pub id: String,
    pub url: String,
    pub container_format: &'static str,
    pub shader_pipeline: String,
    pub instance_count: usize,
    pub aabb_size_m: Option<[f32; 3]>,
    pub min_y_m: Option<f32>,
    pub admitted_at_ms: f64,
    pub admitted_phase: &'static str,
    pub is_flora: bool,
    pub is_water: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticViolation {
    pub code: &'static str,
    pub asset_id: String,
    pub message: String,
}

#[derive(Clone, Debug, Default)]
pub struct AttentionState {
    pub target_xyz: [f32; 3],
    pub scale_regime: String,
    pub active_place_id: String,
    pub active_place_rendered_assets: usize,
}

#[derive(Clone, Debug)]
pub struct WaterDiagnosticState {
    pub url: String,
    pub format: String,
    pub regime: String,
    pub profile: String,
    pub water_y_m: f32,
    pub obstacles: usize,
    pub terrain_occlusion_samples: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssetTransferStatus {
    Downloading,
    Verified,
    Rendered,
    Error,
}

impl AssetTransferStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Downloading => "downloading",
            Self::Verified => "verified",
            Self::Rendered => "rendered",
            Self::Error => "error",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetTransferRecord {
    pub id: String,
    pub url: String,
    pub source: String,
    pub format: &'static str,
    pub status: AssetTransferStatus,
    pub bytes: usize,
    pub instances: usize,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct DiagnosticTimeline {
    next_seq: u64,
    pub attention: AttentionState,
    pub water: Option<WaterDiagnosticState>,
    pub assets: BTreeMap<String, AssetDiagnosticRecord>,
    pub transfers: BTreeMap<String, AssetTransferRecord>,
    pub expected_total: usize,
    pub gpu_shader_summary: String,
    pub events: Vec<TimelineEvent>,
    evicted_early: Vec<(String, f64, String)>,
}

pub fn classify_container_format(url: &str) -> &'static str {
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("/packages/") || lower.starts_with("/production/") {
        "legacy-package"
    } else if lower.ends_with(".bin") {
        "legacy-bin"
    } else if lower.ends_with(".hmc") {
        "hmc"
    } else if lower.contains("/dist/variants/") && lower.ends_with(".10d") {
        "legacy-variant-10d"
    } else if lower.ends_with(".10d") {
        "10d"
    } else if lower.ends_with(".q42") {
        "q42"
    } else if lower.ends_with(".emf") {
        "emf"
    } else {
        "unknown"
    }
}

pub fn is_legacy_asset(id: &str, url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.starts_with("/packages/")
        || lower.starts_with("/production/")
        || lower.starts_with("/data/publications/")
        || lower.ends_with(".bin")
        || id == "habitat-terrain"
        || id == "canberra-reference-terrain"
        || id == "catchment-600m-water"
        || id.starts_with("prototype-eucalyptus-")
        || id.starts_with("lush-lush-near")
        || id.starts_with("lush-lush-mid")
        || id.starts_with("eucalyptus--")
        || id.starts_with("eucalyptus-far--")
}

pub fn is_flora_asset_id(id: &str, url: &str) -> bool {
    let l = id.to_ascii_lowercase();
    let u = url.to_ascii_lowercase();
    l.contains("eucalyptus")
        || l.contains("acacia")
        || l.contains("casuarina")
        || l.contains("banksia")
        || l.contains("dicksonia")
        || l.contains("lomandra")
        || l.contains("poa-")
        || l.contains("themeda")
        || l.contains("bursaria")
        || l.contains("wahlenbergia")
        || l.contains("riparian-gum")
        || l.contains("understorey-shrub")
        || u.contains("foliage")
}

/// Expected real-world SI metric envelope `[min_w, max_w, min_h, max_h, min_l, max_l]` in metres
/// for key hero assets so out-of-proportion exports fail closed immediately.
pub fn expected_metric_envelope(id: &str) -> Option<[f32; 6]> {
    let l = id.to_ascii_lowercase();
    if l.contains("jayco") && l.contains("camper") {
        // 1980s Jayco wind-up camper: ~1.8–2.2 m W, 1.3–2.35 m H, 3.2–5.2 m L
        Some([1.6, 2.30, 1.1, 2.35, 3.0, 5.20])
    } else if l == "station-wagon-field-car" || l.starts_with("car-passat-b7--body") {
        // VW Passat B7 Estate: ~1.82 m W, 1.52 m H, 4.77 m L
        Some([1.65, 2.15, 1.38, 1.85, 4.10, 5.10])
    } else {
        None
    }
}

impl DiagnosticTimeline {
    pub fn push_event(
        &mut self,
        t_ms: f64,
        phase: &'static str,
        kind: EventKind,
        asset_id: impl Into<String>,
        url: impl Into<String>,
        detail: impl Into<String>,
    ) {
        self.next_seq += 1;
        if self.events.len() >= MAX_TIMELINE_EVENTS {
            self.events.remove(0);
        }
        self.events.push(TimelineEvent {
            seq: self.next_seq,
            t_ms,
            phase,
            kind,
            asset_id: asset_id.into(),
            url: url.into(),
            detail: detail.into(),
        });
    }

    pub fn update_attention(
        &mut self,
        t_ms: f64,
        target_xyz: [f32; 3],
        scale_regime: &str,
        active_place_id: &str,
        active_place_rendered_assets: usize,
    ) {
        let changed = self.attention.scale_regime != scale_regime
            || self.attention.active_place_id != active_place_id;
        self.attention = AttentionState {
            target_xyz,
            scale_regime: scale_regime.to_string(),
            active_place_id: active_place_id.to_string(),
            active_place_rendered_assets,
        };
        if changed {
            self.push_event(
                t_ms,
                "attention",
                EventKind::AttentionCell,
                active_place_id,
                "",
                format!(
                    "regime={scale_regime} pos=({:.1},{:.1},{:.1}) rendered={active_place_rendered_assets}",
                    target_xyz[0], target_xyz[1], target_xyz[2]
                ),
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_admitted(
        &mut self,
        t_ms: f64,
        phase: &'static str,
        id: &str,
        url: &str,
        shader_pipeline: &str,
        instance_count: usize,
        aabb_size_m: Option<[f32; 3]>,
        min_y_m: Option<f32>,
    ) {
        let fmt = classify_container_format(url);
        let is_flora = is_flora_asset_id(id, url);
        let is_water = id.contains("water") || shader_pipeline == "water.wgsl";
        self.assets.insert(
            id.to_string(),
            AssetDiagnosticRecord {
                id: id.to_string(),
                url: url.to_string(),
                container_format: fmt,
                shader_pipeline: shader_pipeline.to_string(),
                instance_count,
                aabb_size_m,
                min_y_m,
                admitted_at_ms: t_ms,
                admitted_phase: phase,
                is_flora,
                is_water,
            },
        );
        self.record_transfer_rendered(id, url, instance_count);
        self.push_event(
            t_ms,
            phase,
            EventKind::AssetAdmitted,
            id,
            url,
            format!("fmt={fmt} shader={shader_pipeline} instances={instance_count}"),
        );
    }

    pub fn record_evicted(&mut self, t_ms: f64, phase: &'static str, id: &str, reason: &str) {
        if let Some(prev) = self.assets.remove(id) {
            if prev.admitted_phase == "first-paint" && (t_ms - prev.admitted_at_ms) < 5_000.0 {
                self.evicted_early
                    .push((id.to_string(), t_ms, reason.to_string()));
            }
            self.push_event(t_ms, phase, EventKind::AssetEvicted, id, prev.url, reason);
        } else {
            self.push_event(t_ms, phase, EventKind::AssetEvicted, id, "", reason);
        }
    }

    pub fn record_water(
        &mut self,
        t_ms: f64,
        url: &str,
        format: &str,
        regime: &str,
        profile: &str,
        water_y_m: f32,
        obstacles: usize,
        terrain_occlusion_samples: usize,
    ) {
        self.water = Some(WaterDiagnosticState {
            url: url.to_string(),
            format: format.to_string(),
            regime: regime.to_string(),
            profile: profile.to_string(),
            water_y_m,
            obstacles,
            terrain_occlusion_samples,
        });
        self.push_event(
            t_ms,
            "water",
            EventKind::WaterConfigured,
            "water-surface",
            url,
            format!(
                "fmt={format} regime={regime} profile={profile} y={water_y_m:.2}m obstacles={obstacles} occlusions={terrain_occlusion_samples}"
            ),
        );
    }

    pub fn evaluate_violations(&self, now_ms: f64) -> Vec<DiagnosticViolation> {
        let mut out = Vec::new();
        let mut water_meshes = 0usize;
        let mut flora_instances = 0usize;
        let mut flora_using_mesh_wgsl = 0usize;

        for a in self.assets.values() {
            if is_legacy_asset(&a.id, &a.url) {
                out.push(DiagnosticViolation {
                    code: "LegacyAssetMounted",
                    asset_id: a.id.clone(),
                    message: format!("Legacy asset mounted from {} ({})", a.url, a.container_format),
                });
            }
            if a.is_water {
                water_meshes += 1;
                if a.shader_pipeline != "water.wgsl" {
                    out.push(DiagnosticViolation {
                        code: "DualWaterPlaneCollision",
                        asset_id: a.id.clone(),
                        message: format!(
                            "Water mesh {} bound to {} instead of water.wgsl",
                            a.id, a.shader_pipeline
                        ),
                    });
                }
            }
            if a.is_flora {
                flora_instances += a.instance_count.max(1);
                if a.shader_pipeline == "mesh.wgsl" {
                    flora_using_mesh_wgsl += 1;
                }
            }
            if let (Some(env), Some(sz)) = (expected_metric_envelope(&a.id), a.aabb_size_m) {
                let [min_w, max_w, min_h, max_h, min_l, max_l] = env;
                if sz[0] < min_w
                    || sz[0] > max_w
                    || sz[1] < min_h
                    || sz[1] > max_h
                    || sz[2] < min_l
                    || sz[2] > max_l
                {
                    out.push(DiagnosticViolation {
                        code: "MetricEnvelopeViolation",
                        asset_id: a.id.clone(),
                        message: format!(
                            "AABB ({:.2}W x {:.2}H x {:.2}L m) outside [{:.2}..{:.2}W, {:.2}..{:.2}H, {:.2}..{:.2}L]",
                            sz[0], sz[1], sz[2], min_w, max_w, min_h, max_h, min_l, max_l
                        ),
                    });
                }
            }
        }

        if water_meshes > 1 || (water_meshes >= 1 && self.water.is_some()) {
            out.push(DiagnosticViolation {
                code: "DualWaterPlaneCollision",
                asset_id: "water-surface".into(),
                message: format!(
                    "Multiple competing water geometries active (scene_water_meshes={water_meshes}, portal_water={})",
                    self.water.is_some()
                ),
            });
        }
        if let Some(ref w) = self.water {
            if w.terrain_occlusion_samples > 0 {
                out.push(DiagnosticViolation {
                    code: "RiverTerrainOcclusion",
                    asset_id: "water-surface".into(),
                    message: format!(
                        "{} riverbed terrain samples rise above water_y={:.2}m",
                        w.terrain_occlusion_samples, w.water_y_m
                    ),
                });
            }
        }
        if !self.evicted_early.is_empty() {
            out.push(DiagnosticViolation {
                code: "PostBootAssetWipeout",
                asset_id: self.evicted_early[0].0.clone(),
                message: format!(
                    "{} first-paint assets evicted within 5s of boot (e.g. {} due to {})",
                    self.evicted_early.len(),
                    self.evicted_early[0].0,
                    self.evicted_early[0].2
                ),
            });
        }
        if flora_using_mesh_wgsl > 0 {
            out.push(DiagnosticViolation {
                code: "FoliageShaderFallback",
                asset_id: "flora".into(),
                message: format!(
                    "{flora_using_mesh_wgsl} flora archetypes bound to rigid mesh.wgsl instead of foliage_lod.wgsl+sggx_microflake.wgsl"
                ),
            });
        }
        if self.attention.scale_regime == "LocalEnu" && now_ms > 4_000.0 && flora_instances < 24 {
            out.push(DiagnosticViolation {
                code: "SparseWoodlandFlora",
                asset_id: "woodland".into(),
                message: format!(
                    "Only {flora_instances} flora instances resident in LocalEnu after steady-state"
                ),
            });
        }
        if !self.attention.active_place_id.is_empty()
            && self.attention.active_place_rendered_assets == 0
            && now_ms > 4_000.0
        {
            out.push(DiagnosticViolation {
                code: "PhantomPlaceMenu",
                asset_id: self.attention.active_place_id.clone(),
                message: format!(
                    "Active place '{}' has 0 distinct rendered geometry assets",
                    self.attention.active_place_id
                ),
            });
        }
        out
    }

    pub fn set_expected_total(&mut self, total: usize) {
        self.expected_total = self.expected_total.max(total);
    }

    pub fn set_gpu_shader_summary(&mut self, summary: impl Into<String>) {
        self.gpu_shader_summary = summary.into();
    }

    pub fn record_transfer_downloading(&mut self, id: &str, url: &str) {
        let fmt = classify_container_format(url);
        let entry = self
            .transfers
            .entry(id.to_string())
            .or_insert_with(|| AssetTransferRecord {
                id: id.to_string(),
                url: url.to_string(),
                source: "pending".into(),
                format: fmt,
                status: AssetTransferStatus::Downloading,
                bytes: 0,
                instances: 0,
                error: None,
            });
        entry.url = url.to_string();
        entry.format = fmt;
        if entry.status != AssetTransferStatus::Rendered {
            entry.status = AssetTransferStatus::Downloading;
            entry.error = None;
        }
    }

    pub fn record_transfer_verified(&mut self, id: &str, url: &str, source: &str, bytes: usize) {
        let fmt = classify_container_format(url);
        let entry = self
            .transfers
            .entry(id.to_string())
            .or_insert_with(|| AssetTransferRecord {
                id: id.to_string(),
                url: url.to_string(),
                source: source.to_string(),
                format: fmt,
                status: AssetTransferStatus::Verified,
                bytes,
                instances: 0,
                error: None,
            });
        entry.url = url.to_string();
        entry.source = source.to_string();
        entry.format = fmt;
        entry.bytes = bytes;
        entry.error = None;
        if entry.status != AssetTransferStatus::Rendered {
            entry.status = AssetTransferStatus::Verified;
        }
    }

    pub fn record_transfer_rendered(&mut self, id: &str, url: &str, instances: usize) {
        let fmt = classify_container_format(url);
        let entry = self
            .transfers
            .entry(id.to_string())
            .or_insert_with(|| AssetTransferRecord {
                id: id.to_string(),
                url: url.to_string(),
                source: "stream".into(),
                format: fmt,
                status: AssetTransferStatus::Rendered,
                bytes: 0,
                instances,
                error: None,
            });
        entry.url = url.to_string();
        entry.format = fmt;
        entry.status = AssetTransferStatus::Rendered;
        entry.instances = instances;
        entry.error = None;
    }

    pub fn record_transfer_error(&mut self, id: &str, url: &str, error_detail: &str) {
        let fmt = classify_container_format(url);
        let entry = self
            .transfers
            .entry(id.to_string())
            .or_insert_with(|| AssetTransferRecord {
                id: id.to_string(),
                url: url.to_string(),
                source: "failed".into(),
                format: fmt,
                status: AssetTransferStatus::Error,
                bytes: 0,
                instances: 0,
                error: Some(error_detail.to_string()),
            });
        entry.url = url.to_string();
        entry.format = fmt;
        entry.status = AssetTransferStatus::Error;
        entry.error = Some(error_detail.to_string());
    }

    /// Returns `(total, downloaded_or_rendered, rendered, pending, errors)`.
    pub fn transfer_counts(&self) -> (usize, usize, usize, usize, usize) {
        let mut downloaded = 0usize;
        let mut rendered = 0usize;
        let mut pending = 0usize;
        let mut errors = 0usize;
        for rec in self.transfers.values() {
            match rec.status {
                AssetTransferStatus::Downloading => pending += 1,
                AssetTransferStatus::Verified => downloaded += 1,
                AssetTransferStatus::Rendered => {
                    downloaded += 1;
                    rendered += 1;
                }
                AssetTransferStatus::Error => errors += 1,
            }
        }
        let total = self.transfers.len().max(self.expected_total);
        (total, downloaded, rendered, pending, errors)
    }

    pub fn summary_counts(&self, now_ms: f64) -> (usize, usize, usize, usize) {
        let violations = self.evaluate_violations(now_ms).len();
        let legacy = self
            .assets
            .values()
            .filter(|a| is_legacy_asset(&a.id, &a.url))
            .count();
        let flora: usize = self
            .assets
            .values()
            .filter(|a| a.is_flora)
            .map(|a| a.instance_count.max(1))
            .sum();
        (self.assets.len(), flora, legacy, violations)
    }

    pub fn to_n3(&self, now_ms: f64) -> String {
        let violations = self.evaluate_violations(now_ms);
        let (archetypes, flora_instances, legacy_count, violation_count) =
            self.summary_counts(now_ms);
        let total_instances: usize = self
            .assets
            .values()
            .map(|a| a.instance_count.max(1))
            .sum();
        let mut s = String::with_capacity(4096);
        s.push_str("@prefix diag: <https://webizen.au/ontology/diagnostics#> .\n");
        s.push_str("@prefix ocs: <https://webizen.au/ontology/ocs#> .\n");
        s.push_str("@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n\n");
        let _ = writeln!(
            s,
            "<qualia://diagnostics/session/current> a diag:SessionSnapshot ;\n  diag:timestampMs {:.1} ;\n  ocs:scaleRegime \"{}\" ;\n  diag:activePlace \"{}\" ;\n  diag:attentionX {:.2} ; diag:attentionY {:.2} ; diag:attentionZ {:.2} ;\n  diag:residentArchetypes {} ;\n  diag:totalInstances {} ;\n  diag:floraInstances {} ;\n  diag:legacyAssetCount {} ;\n  diag:violationCount {} .\n",
            now_ms,
            escape_n3(&self.attention.scale_regime),
            escape_n3(&self.attention.active_place_id),
            self.attention.target_xyz[0],
            self.attention.target_xyz[1],
            self.attention.target_xyz[2],
            archetypes,
            total_instances,
            flora_instances,
            legacy_count,
            violation_count,
        );
        if let Some(ref w) = self.water {
            let _ = writeln!(
                s,
                "<qualia://diagnostics/water/active> a diag:WaterSurface ;\n  diag:url \"{}\" ;\n  diag:format \"{}\" ;\n  diag:regime \"{}\" ;\n  diag:profile \"{}\" ;\n  diag:waterYM {:.3} ;\n  diag:obstacles {} ;\n  diag:terrainOcclusionSamples {} .\n",
                escape_n3(&w.url),
                escape_n3(&w.format),
                escape_n3(&w.regime),
                escape_n3(&w.profile),
                w.water_y_m,
                w.obstacles,
                w.terrain_occlusion_samples,
            );
        }
        for (idx, v) in violations.iter().enumerate() {
            let _ = writeln!(
                s,
                "<qualia://diagnostics/violation/{idx}> a diag:Violation ;\n  diag:violationCode \"{}\" ;\n  diag:assetId \"{}\" ;\n  diag:message \"{}\" .",
                v.code,
                escape_n3(&v.asset_id),
                escape_n3(&v.message),
            );
        }
        if !violations.is_empty() {
            s.push('\n');
        }
        for a in self.assets.values() {
            let _ = writeln!(
                s,
                "<qualia://diagnostics/asset/{}> a diag:ResidentArchetype ;\n  diag:url \"{}\" ;\n  diag:containerFormat \"{}\" ;\n  diag:shaderPipeline \"{}\" ;\n  diag:instanceCount {} ;\n  diag:isFlora {} .",
                sanitize_iri_segment(&a.id),
                escape_n3(&a.url),
                a.container_format,
                escape_n3(&a.shader_pipeline),
                a.instance_count,
                a.is_flora,
            );
        }
        s.push('\n');
        for ev in self.events.iter().rev().take(48).rev() {
            let _ = writeln!(
                s,
                "<qualia://diagnostics/event/{}> a diag:{} ;\n  diag:tMs {:.1} ; diag:phase \"{}\" ; diag:assetId \"{}\" ; diag:detail \"{}\" .",
                ev.seq,
                ev.kind.as_iri_local(),
                ev.t_ms,
                ev.phase,
                escape_n3(&ev.asset_id),
                escape_n3(&ev.detail),
            );
        }
        s
    }
}

fn escape_n3(raw: &str) -> String {
    raw.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', " ")
        .replace('\r', "")
}

fn sanitize_iri_segment(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

thread_local! {
    static TIMELINE: RefCell<DiagnosticTimeline> = RefCell::new(DiagnosticTimeline::default());
}

pub fn with_timeline_mut<R>(f: impl FnOnce(&mut DiagnosticTimeline) -> R) -> R {
    TIMELINE.with(|t| f(&mut t.borrow_mut()))
}

pub fn snapshot_n3(now_ms: f64) -> String {
    TIMELINE.with(|t| t.borrow().to_n3(now_ms))
}

#[cfg(target_arch = "wasm32")]
pub fn publish_dom_n3(now_ms: f64) {
    let Some(win) = web_sys::window() else { return };
    let Some(doc) = win.document() else { return };
    let (n3, archetypes, flora, legacy, violations, violation_summary) = TIMELINE.with(|t| {
        let tl = t.borrow();
        let (a, f, l, v) = tl.summary_counts(now_ms);
        let summary = tl
            .evaluate_violations(now_ms)
            .into_iter()
            .take(8)
            .map(|item| format!("{}({})", item.code, item.asset_id))
            .collect::<Vec<_>>()
            .join("; ");
        (tl.to_n3(now_ms), a, f, l, v, summary)
    });
    let el = doc.get_element_by_id("qualia-diagnostic-timeline").or_else(|| {
        let created = doc.create_element("script").ok()?;
        created.set_id("qualia-diagnostic-timeline");
        let _ = created.set_attribute("type", "text/n3");
        doc.body().and_then(|b| b.append_child(&created).ok())?;
        Some(created)
    });
    if let Some(node) = el {
        node.set_text_content(Some(&n3));
    }
    let pre = doc.get_element_by_id("qualia-diagnostic-timeline-n3").or_else(|| {
        let created = doc.create_element("pre").ok()?;
        created.set_id("qualia-diagnostic-timeline-n3");
        let _ = created.set_attribute("data-format", "text/n3");
        let _ = created.set_attribute("hidden", "");
        doc.body().and_then(|b| b.append_child(&created).ok())?;
        Some(created)
    });
    if let Some(node) = pre {
        node.set_text_content(Some(&n3));
    }
    if let Some(canvas) = doc.get_element_by_id("native-world") {
        let _ = canvas.set_attribute("data-diag-archetypes", &archetypes.to_string());
        let _ = canvas.set_attribute("data-diag-flora", &flora.to_string());
        let _ = canvas.set_attribute("data-diag-legacy", &legacy.to_string());
        let _ = canvas.set_attribute("data-diag-violations", &violations.to_string());
        let _ = canvas.set_attribute("data-diag-violation-summary", &violation_summary);
    }
    update_download_indicator_dom();
}

#[cfg(target_arch = "wasm32")]
fn escape_html(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(target_arch = "wasm32")]
pub fn install_download_indicator_hud() {
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;
    let Some(win) = web_sys::window() else { return };
    let Some(doc) = win.document() else { return };
    if doc.get_element_by_id("native-asset-pill").is_some() {
        update_download_indicator_dom();
        return;
    }
    if doc.get_element_by_id("native-asset-hud-style").is_none() {
        if let Ok(style) = doc.create_element("style") {
            style.set_id("native-asset-hud-style");
            style.set_text_content(Some(concat!(
                "#native-asset-pill { position: fixed; left: 16px; bottom: 64px; z-index: 28; display: inline-flex; align-items: center; gap: 7px; padding: 6px 12px; border-radius: 999px; border: 1px solid rgba(182, 222, 196, 0.34); background: rgba(10, 26, 21, 0.88); color: #f4f1e6; font: 600 11.5px/1.1 system-ui, sans-serif; cursor: pointer; backdrop-filter: blur(14px); -webkit-backdrop-filter: blur(14px); box-shadow: 0 8px 24px rgba(2, 10, 8, 0.55); transition: border-color 140ms ease, background-color 140ms ease; }",
                "#native-asset-pill:hover { border-color: #dfc077; background: rgba(16, 42, 34, 0.94); }",
                "#native-asset-pill .asset-dot { width: 8px; height: 8px; border-radius: 50%; background: #f2cf66; flex-shrink: 0; }",
                "#native-asset-pill[data-state=\"ready\"] .asset-dot { background: #6ee7b7; }",
                "#native-asset-pill[data-state=\"error\"] { border-color: rgba(248, 113, 113, 0.72); }",
                "#native-asset-pill[data-state=\"error\"] .asset-dot { background: #f87171; }",
                "html.clean-view #native-asset-pill, html.clean-view #native-asset-drawer { display: none !important; }",
                "#native-asset-drawer { position: fixed; left: 16px; bottom: 104px; z-index: 29; width: min(440px, calc(100vw - 32px)); max-height: min(62vh, 520px); overflow-y: auto; padding: 13px 15px; border-radius: 14px; border: 1px solid rgba(182, 222, 196, 0.28); background: rgba(8, 22, 18, 0.94); color: #eef5f0; font: 500 11.5px/1.4 system-ui, sans-serif; backdrop-filter: blur(18px); -webkit-backdrop-filter: blur(18px); box-shadow: 0 18px 52px rgba(2, 10, 8, 0.78); }",
                "#native-asset-drawer[hidden] { display: none !important; }",
                "#native-asset-drawer .ad-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin-bottom: 8px; padding-bottom: 7px; border-bottom: 1px solid rgba(182, 222, 196, 0.18); }",
                "#native-asset-drawer .ad-head strong { font-size: 13px; color: #fff6dc; }",
                "#native-asset-drawer .ad-actions { display: flex; gap: 6px; }",
                "#native-asset-drawer .ad-btn { padding: 3px 8px; border-radius: 999px; border: 1px solid rgba(182, 222, 196, 0.30); background: rgba(18, 52, 42, 0.86); color: #eef5f0; font-size: 10.5px; font-weight: 600; cursor: pointer; }",
                "#native-asset-drawer .ad-btn:hover { border-color: #dfc077; color: #fff6dc; }",
                "#native-asset-drawer .ad-bar-wrap { height: 6px; border-radius: 999px; background: rgba(255, 255, 255, 0.10); overflow: hidden; margin: 6px 0 8px; }",
                "#native-asset-drawer .ad-bar { height: 100%; background: linear-gradient(90deg, #6ee7b7, #dfc077); transition: width 180ms ease; }",
                "#native-asset-drawer .ad-stats { display: grid; grid-template-columns: repeat(4, 1fr); gap: 6px; margin-bottom: 8px; }",
                "#native-asset-drawer .ad-stat { padding: 5px 6px; border-radius: 8px; background: rgba(16, 44, 36, 0.78); border: 1px solid rgba(182, 222, 196, 0.16); text-align: center; }",
                "#native-asset-drawer .ad-stat b { display: block; font-size: 13px; color: #fff6dc; }",
                "#native-asset-drawer .ad-stat span { font-size: 9.5px; color: #b7d7c8; text-transform: uppercase; letter-spacing: 0.05em; }",
                "#native-asset-drawer .ad-shaders { margin-bottom: 8px; padding: 6px 8px; border-radius: 8px; background: rgba(12, 34, 28, 0.82); border: 1px solid rgba(182, 222, 196, 0.18); font: 500 10.5px/1.35 ui-monospace, SFMono-Regular, Menlo, monospace; color: #bfe3d3; word-break: break-word; }",
                "#native-asset-drawer .ad-err { margin-bottom: 8px; padding: 7px 9px; border-radius: 8px; background: rgba(127, 29, 29, 0.45); border: 1px solid rgba(248, 113, 113, 0.55); color: #fecaca; font: 500 10.5px/1.35 ui-monospace, SFMono-Regular, Menlo, monospace; }",
                "#native-asset-drawer .ad-list { display: flex; flex-direction: column; gap: 4px; }",
                "#native-asset-drawer .ad-row { display: grid; grid-template-columns: 1fr auto auto; gap: 6px; align-items: center; padding: 4px 7px; border-radius: 7px; background: rgba(14, 38, 31, 0.65); font-size: 10.5px; }",
                "#native-asset-drawer .ad-row .ad-id { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: #f4f1e6; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; }",
                "#native-asset-drawer .ad-badge { padding: 1px 6px; border-radius: 999px; font-size: 9.5px; font-weight: 700; text-transform: uppercase; }",
                "#native-asset-drawer .ad-badge.rendered { background: rgba(16, 185, 129, 0.22); color: #6ee7b7; }",
                "#native-asset-drawer .ad-badge.verified { background: rgba(242, 207, 102, 0.22); color: #f6d97e; }",
                "#native-asset-drawer .ad-badge.downloading { background: rgba(56, 189, 248, 0.22); color: #7dd3fc; }",
                "#native-asset-drawer .ad-badge.error { background: rgba(239, 68, 68, 0.28); color: #fca5a5; }",
            )));
            if let Some(body) = doc.body() {
                let _ = body.append_child(&style);
            }
        }
    }
    if let Ok(pill) = doc.create_element("button") {
        pill.set_id("native-asset-pill");
        let _ = pill.set_attribute("type", "button");
        let _ = pill.set_attribute("aria-expanded", "false");
        let _ = pill.set_attribute("aria-controls", "native-asset-drawer");
        let _ = pill.set_attribute("data-state", "streaming");
        pill.set_inner_html("<span class=\"asset-dot\"></span><span id=\"native-asset-pill-label\">Assets · Streaming…</span>");
        let doc_click = doc.clone();
        let cb = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(move |_| {
            if let Some(drawer) = doc_click.get_element_by_id("native-asset-drawer") {
                let is_hidden = drawer.has_attribute("hidden");
                if is_hidden {
                    let _ = drawer.remove_attribute("hidden");
                    if let Some(p) = doc_click.get_element_by_id("native-asset-pill") {
                        let _ = p.set_attribute("aria-expanded", "true");
                    }
                    update_download_indicator_dom();
                } else {
                    let _ = drawer.set_attribute("hidden", "");
                    if let Some(p) = doc_click.get_element_by_id("native-asset-pill") {
                        let _ = p.set_attribute("aria-expanded", "false");
                    }
                }
            }
        }));
        let _ = pill.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
        if let Some(body) = doc.body() {
            let _ = body.append_child(&pill);
        }
    }
    if let Ok(drawer) = doc.create_element("aside") {
        drawer.set_id("native-asset-drawer");
        let _ = drawer.set_attribute("hidden", "");
        let _ = drawer.set_attribute("aria-label", "Scene asset download and render status");
        if let Some(body) = doc.body() {
            let _ = body.append_child(&drawer);
        }
    }
    update_download_indicator_dom();
}

#[cfg(target_arch = "wasm32")]
pub fn update_download_indicator_dom() {
    let Some(win) = web_sys::window() else { return };
    let Some(doc) = win.document() else { return };
    let (total, downloaded, rendered, pending, errors, shader_summary, records) = TIMELINE.with(|t| {
        let tl = t.borrow();
        let (tot, dl, ren, pend, err_n) = tl.transfer_counts();
        let mut recs: Vec<AssetTransferRecord> = tl.transfers.values().cloned().collect();
        recs.sort_by_key(|r| match r.status {
            AssetTransferStatus::Error => 0,
            AssetTransferStatus::Downloading => 1,
            AssetTransferStatus::Verified => 2,
            AssetTransferStatus::Rendered => 3,
        });
        (tot, dl, ren, pend, err_n, tl.gpu_shader_summary.clone(), recs)
    });
    let state_slug = if errors > 0 {
        "error"
    } else if total > 0 && pending == 0 && rendered >= total {
        "ready"
    } else {
        "streaming"
    };
    let pill_text = if errors > 0 {
        format!("Assets · {rendered}/{total} · {errors} Error(s)")
    } else if total > 0 && pending == 0 && rendered >= total {
        format!("Assets · {rendered}/{total} Rendered")
    } else if total > 0 {
        format!("Streaming · {downloaded}/{total} ({rendered} rendered)")
    } else {
        "Assets · Preparing…".to_string()
    };
    if let Some(pill) = doc.get_element_by_id("native-asset-pill") {
        let _ = pill.set_attribute("data-state", state_slug);
        let _ = pill.set_attribute("data-total", &total.to_string());
        let _ = pill.set_attribute("data-rendered", &rendered.to_string());
        let _ = pill.set_attribute("data-errors", &errors.to_string());
        if let Some(lbl) = doc.get_element_by_id("native-asset-pill-label") {
            lbl.set_text_content(Some(&pill_text));
        }
    }
    if let Some(drawer) = doc.get_element_by_id("native-asset-drawer") {
        if drawer.has_attribute("hidden") {
            return;
        }
        let pct = if total > 0 {
            ((rendered as f64 / total as f64) * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };
        let mut html = String::with_capacity(4096);
        let _ = write!(
            html,
            "<div class=\"ad-head\"><strong>Scene Asset Stream &amp; Debug</strong><div class=\"ad-actions\"><button type=\"button\" class=\"ad-btn\" id=\"ad-close-btn\">Close</button></div></div>"
        );
        let _ = write!(
            html,
            "<div class=\"ad-bar-wrap\"><div class=\"ad-bar\" style=\"width:{pct:.1}%\"></div></div>"
        );
        let _ = write!(
            html,
            "<div class=\"ad-stats\"><div class=\"ad-stat\"><b>{downloaded}/{total}</b><span>Downloaded</span></div><div class=\"ad-stat\"><b>{rendered}</b><span>Rendered</span></div><div class=\"ad-stat\"><b>{pending}</b><span>Pending</span></div><div class=\"ad-stat\"><b>{errors}</b><span>Errors</span></div></div>"
        );
        if !shader_summary.is_empty() {
            let _ = write!(
                html,
                "<div class=\"ad-shaders\"><b>Active GPU Shaders:</b> {}</div>",
                escape_html(&shader_summary)
            );
        }
        for rec in records.iter().filter(|r| r.status == AssetTransferStatus::Error) {
            let _ = write!(
                html,
                "<div class=\"ad-err\"><b>ERROR {}</b><br>URL: {}<br>Detail: {}</div>",
                escape_html(&rec.id),
                escape_html(&rec.url),
                escape_html(rec.error.as_deref().unwrap_or("unknown error"))
            );
        }
        html.push_str("<div class=\"ad-list\">");
        for rec in records.iter().take(60) {
            let cls = rec.status.as_str();
            let meta = if rec.instances > 0 {
                format!("{} · {} inst", rec.format, rec.instances)
            } else {
                rec.format.to_string()
            };
            let _ = write!(
                html,
                "<div class=\"ad-row\" title=\"{}\"><span class=\"ad-id\">{}</span><span style=\"color:#9ec5b4\">{}</span><span class=\"ad-badge {cls}\">{cls}</span></div>",
                escape_html(&rec.url),
                escape_html(&rec.id),
                escape_html(&meta)
            );
        }
        if records.len() > 60 {
            let _ = write!(
                html,
                "<div style=\"text-align:center;color:#9ec5b4;padding:4px 0;font-size:10px\">… and {} more assets</div>",
                records.len() - 60
            );
        }
        html.push_str("</div>");
        drawer.set_inner_html(&html);
        if let Some(close_btn) = doc.get_element_by_id("ad-close-btn") {
            use wasm_bindgen::closure::Closure;
            use wasm_bindgen::JsCast;
            let doc_close = doc.clone();
            let cb = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(move |_| {
                if let Some(d) = doc_close.get_element_by_id("native-asset-drawer") {
                    let _ = d.set_attribute("hidden", "");
                }
                if let Some(p) = doc_close.get_element_by_id("native-asset-pill") {
                    let _ = p.set_attribute("aria-expanded", "false");
                }
            }));
            let _ = close_btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
            cb.forget();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_all_five_current_scene_defects_automatically() {
        let mut tl = DiagnosticTimeline::default();
        tl.update_attention(100.0, [-20.0, 4.0, 28.0], "LocalEnu", "community-grounds", 0);
        // 1. Legacy cauliflower tree admitted at first-paint then evicted at 1.5s
        tl.record_admitted(
            200.0,
            "first-paint",
            "prototype-eucalyptus-lush-near",
            "/intenteco/cotter-woodland-foliage-assemblage/dist/variants/blob.10d",
            "mesh.wgsl",
            12,
            None,
            None,
        );
        tl.record_evicted(
            1500.0,
            "catchment-swap",
            "prototype-eucalyptus-lush-near",
            "is_legacy_replaced_by_catchment",
        );
        // 2. Dual water plane + terrain occlusion
        tl.record_water(
            300.0,
            "/intenteco/cotter-bend-river/dist/variants/lush-woodland-water.hmc",
            "hmc",
            "river",
            "eucalyptus_blackwater",
            0.94,
            8,
            14,
        );
        tl.record_admitted(
            1600.0,
            "catchment-swap",
            "catchment-600m-water",
            "/intenteco/cotter-bend-river/dist/variants/catchment-600m-water.10d",
            "mesh.wgsl",
            1,
            None,
            Some(0.24),
        );
        // 3. Out-of-proportion Jayco camper (2.78m tall, 6.33m long)
        tl.record_admitted(
            400.0,
            "first-paint",
            "jayco-1980s-vintage-camper",
            "/poiesis/jayco-vintage-windup-camper/dist/variants/jayco-1980s-vintage-camper-36903009079c.10d",
            "mesh.wgsl",
            1,
            Some([2.478, 2.775, 6.326]),
            Some(0.0),
        );
        // 4. Legacy package asset
        tl.record_admitted(
            450.0,
            "first-paint",
            "canberra-reference-terrain",
            "/packages/by-sha256/bb895e81beaa7fc65804b6294e44d7fc334c1277baec8bbd025db287b7e665de",
            "mesh.wgsl",
            1,
            None,
            None,
        );

        let violations = tl.evaluate_violations(5000.0);
        let codes: Vec<&str> = violations.iter().map(|v| v.code).collect();
        assert!(codes.contains(&"LegacyAssetMounted"));
        assert!(codes.contains(&"PostBootAssetWipeout"));
        assert!(codes.contains(&"DualWaterPlaneCollision"));
        assert!(codes.contains(&"RiverTerrainOcclusion"));
        assert!(codes.contains(&"MetricEnvelopeViolation"));
        assert!(codes.contains(&"SparseWoodlandFlora"));
        assert!(codes.contains(&"PhantomPlaceMenu"));

        let n3 = tl.to_n3(5000.0);
        assert!(n3.contains("@prefix diag: <https://webizen.au/ontology/diagnostics#> ."));
        assert!(n3.contains("diag:Violation"));
        assert!(n3.contains("MetricEnvelopeViolation"));
    }

    #[test]
    fn clean_upgraded_open_world_emits_zero_violations() {
        let mut tl = DiagnosticTimeline::default();
        tl.update_attention(100.0, [-20.0, 4.0, 28.0], "LocalEnu", "cotter-field-studio", 18);
        tl.record_water(
            200.0,
            "/intenteco/cotter-bend-river/dist/variants/lush-woodland-water.hmc",
            "hmc",
            "river",
            "eucalyptus_blackwater",
            0.94,
            8,
            0,
        );
        tl.record_admitted(
            250.0,
            "attention-stream",
            "eucalyptus-camaldulensis",
            "/intenteco/eucalyptus-camaldulensis/dist/eucalyptus-camaldulensis.hmc",
            "foliage_lod.wgsl+sggx_microflake.wgsl",
            48,
            None,
            None,
        );
        tl.record_admitted(
            260.0,
            "attention-stream",
            "jayco-vintage-windup-camper",
            "/poiesis/jayco-vintage-windup-camper/dist/jayco-vintage-windup-camper.hmc",
            "mesh.wgsl",
            1,
            Some([1.98, 2.05, 4.15]),
            Some(0.0),
        );
        let violations = tl.evaluate_violations(5000.0);
        assert!(violations.is_empty(), "expected zero violations, got: {violations:?}");
    }
}
