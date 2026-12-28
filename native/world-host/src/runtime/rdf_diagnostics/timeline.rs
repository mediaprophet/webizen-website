//! `DiagnosticTimeline` state tracking, integrity gate evaluation, and singleton accessors.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::types::{
    classify_container_format, expected_metric_envelope, is_flora_asset_id, is_legacy_asset,
    AssetDiagnosticRecord, AssetTransferRecord, AssetTransferStatus, AttentionState,
    DiagnosticViolation, EventKind, TimelineEvent, WaterDiagnosticState, MAX_TIMELINE_EVENTS,
};
use std::cell::RefCell;
use std::collections::BTreeMap;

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
            let idx = self
                .events
                .iter()
                .position(|e| !matches!(e.kind, EventKind::ShaderBound))
                .unwrap_or(0);
            self.events.remove(idx);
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
}

thread_local! {
    pub(super) static TIMELINE: RefCell<DiagnosticTimeline> =
        RefCell::new(DiagnosticTimeline::default());
}

pub fn with_timeline_mut<R>(f: impl FnOnce(&mut DiagnosticTimeline) -> R) -> R {
    TIMELINE.with(|t| f(&mut t.borrow_mut()))
}

#[cfg(any(test, not(target_arch = "wasm32")))]
pub fn snapshot_n3(now_ms: f64) -> String {
    TIMELINE.with(|t| t.borrow().to_n3(now_ms))
}
