//! Live Attention-Driven RDF / N3 Diagnostic Timeline & Scene-Integrity Gate (Phase 0).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Platform-agnostic diagnostic graph (testable natively via `pack_host::rdf_diagnostics`
//! and published on `wasm32` into `<script type="text/n3" id="qualia-diagnostic-timeline">`
//! plus `data-diag-*` attributes on `#native-world` so both human reviewers and sandboxed
//! browser tests can inspect asset lifecycles, metric envelopes, water/terrain clearance,
//! and bound WGSL shader pipelines without relying on `window` JS evaluation).

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
mod hud;
mod n3_export;
mod timeline;
mod types;

#[cfg(test)]
mod tests;

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub use hud::{install_download_indicator_hud, publish_dom_n3, update_download_indicator_dom};
pub use timeline::with_timeline_mut;
#[cfg(not(target_arch = "wasm32"))]
pub use timeline::{snapshot_n3, DiagnosticTimeline};
pub use types::{is_flora_asset_id, EventKind};
#[cfg(not(target_arch = "wasm32"))]
pub use types::{
    classify_container_format, expected_metric_envelope, is_legacy_asset, AssetDiagnosticRecord,
    AssetTransferRecord, AssetTransferStatus, AttentionState, DiagnosticViolation,
    TimelineEvent, WaterDiagnosticState, MAX_TIMELINE_EVENTS,
};
