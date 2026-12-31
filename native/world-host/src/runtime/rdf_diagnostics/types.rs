//! Diagnostic event, asset, transfer, and violation types plus classification helpers.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

pub const MAX_TIMELINE_EVENTS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    AttentionCell,
    AssetAdmitted,
    AssetEvicted,
    #[allow(dead_code)]
    AssetDeferred,
    ShaderBound,
    WaterConfigured,
    #[allow(dead_code)]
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
    if l.contains("windup-camper") && l.contains("vintage") {
        // 1980s vintage wind-up camper: ~1.8–2.2 m W, 1.3–2.35 m H, 3.2–5.2 m L
        Some([1.6, 2.30, 1.1, 2.35, 3.0, 5.20])
    } else if l == "station-wagon-field-car" || l.starts_with("touring-wagon") {
        // Touring estate wagon: ~1.82 m W, 1.52 m H, 4.77 m L
        Some([1.65, 2.15, 1.38, 1.85, 4.10, 5.10])
    } else {
        None
    }
}
