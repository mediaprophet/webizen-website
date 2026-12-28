//! N3 / Turtle snapshot serializer for `DiagnosticTimeline`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::timeline::DiagnosticTimeline;
use super::types::EventKind;
use std::fmt::Write as _;

impl DiagnosticTimeline {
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
        if !self.gpu_shader_summary.is_empty() {
            let _ = writeln!(
                s,
                "<qualia://diagnostics/session/current> diag:gpuShaderSummary \"{}\" .\n",
                escape_n3(&self.gpu_shader_summary),
            );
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
        for ev in self.events.iter().filter(|ev| matches!(ev.kind, EventKind::ShaderBound)) {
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
        let recent_events: Vec<_> = self
            .events
            .iter()
            .filter(|ev| !matches!(ev.kind, EventKind::ShaderBound))
            .rev()
            .take(48)
            .collect();
        for ev in recent_events.into_iter().rev() {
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
