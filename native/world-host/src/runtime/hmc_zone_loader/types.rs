//! Data types for selective `.hmc` (`QBDL`) streaming, zone manifests, and spatial directories.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{DEFAULT_INLINE_CONDUCTIVITY_S_PER_M, DEFAULT_INLINE_EPSILON_RELATIVE};
use crate::runtime::instances::Placement;
use crate::runtime::stream::selection::{AdmittedAssetReceipt, LodLevel};
use qualia_core_db::bundle::BundleEntry;

/// Inline medium/water optical scalars extracted from `.hmc` TOC `BundleEntry::meta`
/// without downloading multi-megabyte `.emf` field slices on web zone mount (`WP-04`, `RIV-07`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HmcInlineOpticalEnvelope {
    pub epsilon_relative: f64,
    pub conductivity_s_per_m: f64,
    pub from_toc_meta: bool,
}

impl Default for HmcInlineOpticalEnvelope {
    fn default() -> Self {
        Self {
            epsilon_relative: DEFAULT_INLINE_EPSILON_RELATIVE,
            conductivity_s_per_m: DEFAULT_INLINE_CONDUCTIVITY_S_PER_M,
            from_toc_meta: false,
        }
    }
}

/// Selectively hydrated `.hmc` (`QBDL`) package returned by `HmcZoneLoader`.
/// After GPU upload completes, multi-megabyte raw `Vec<u8>` fields are cleared via
/// [`super::release_hmc_package_raw_buffers`] while retaining `admitted_receipt` (`WP-09`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoadedHmcPackage {
    pub id: String,
    pub url: String,
    pub total_bundle_bytes: u64,
    pub transferred_bytes: usize,
    pub header_bytes: Vec<u8>,
    pub q42_volumes: Vec<(String, Vec<u8>)>,
    pub vibe_scripts: Vec<(String, String)>,
    pub vbc1_controllers: Vec<(String, Vec<u8>)>,
    pub primary_10d: Option<(String, Vec<u8>)>,
    pub lod_10d: Vec<(u8, String, Vec<u8>)>,
    pub holo_10d: Option<(String, Vec<u8>)>,
    pub impostor_entries: Vec<(String, Vec<u8>)>,
    pub texture_ktx2_prefixes: Vec<(String, u8, Vec<u8>)>,
    pub qac_entries: Vec<(String, Vec<u8>)>,
    pub m64_entries: Vec<(String, Vec<u8>)>,
    pub p64_entries: Vec<(String, Vec<u8>)>,
    pub emf_headers_or_fields: Vec<(String, Vec<u8>)>,
    pub inline_optical_envelope: HmcInlineOpticalEnvelope,
    pub selected_lod: Option<LodLevel>,
    pub admitted_entry_key: Option<String>,
    pub admitted_receipt: Option<AdmittedAssetReceipt>,
}

/// Planned byte-range fetch target inside a probed `.hmc` directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SelectiveFetchKind {
    Q42,
    Vibe,
    Vbc1,
    Primary10d,
    Lod10d(u8),
    Holo10d,
    Impostor,
    TextureKtx2Prefix { first_resident_mip: u8 },
    EmfFull,
    EmfHeaderPrefix,
    Qac,
    M64,
    P64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectiveFetchItem {
    pub entry: BundleEntry,
    pub fetch_kind: SelectiveFetchKind,
    pub start: u64,
    pub end_inclusive: u64,
    pub verify_full_sha256: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SelectiveHmcPlan {
    pub items: Vec<SelectiveFetchItem>,
    pub selected_lod: Option<LodLevel>,
    pub inline_optical_envelope: HmcInlineOpticalEnvelope,
}

/// Leaf `.hmc` placement record authored in a zone `place.q42` volume.
#[derive(Clone, Debug, PartialEq)]
pub struct ZonePlacementRecord {
    pub subject_iri: String,
    pub id: String,
    pub slug: String,
    pub hmc_url: String,
    pub epoch_viewport: String,
    pub position: [f64; 3],
    pub yaw_rad: f64,
    pub scale: f64,
    pub parent_rack_id: Option<String>,
    pub bay_index: Option<u32>,
    pub bay_span: Option<u32>,
    pub wgs84: Option<[f64; 3]>,
    pub epistemic_class: crate::runtime::epistemic_grid::EpistemicClass,
    pub scenario_branch: Option<crate::runtime::plenum_world::ScenarioBranch>,
    pub valid_from_year: Option<i64>,
    pub valid_to_year: Option<i64>,
    pub ocs_frame_id: Option<String>,
}

/// Decoded zone manifest from a zone `place.q42` volume.
#[derive(Clone, Debug, PartialEq)]
pub struct ZoneManifest {
    pub zone_uri: String,
    pub id: String,
    pub title: String,
    pub epochs: Vec<String>,
    pub placements: Vec<ZonePlacementRecord>,
}

impl ZoneManifest {
    /// Return all placements active for `epoch` (`"all"` or matching comma-separated epoch token).
    pub fn placements_for_epoch(&self, epoch: &str) -> Vec<&ZonePlacementRecord> {
        let wanted = epoch.trim();
        self.placements
            .iter()
            .filter(|rec| epoch_matches_viewport(&rec.epoch_viewport, wanted))
            .collect()
    }
}

/// Entry parsed from `data/ewm/spatial-directory.q42`.
#[derive(Clone, Debug, PartialEq)]
pub struct SpatialDirectoryEntry {
    pub subject_iri: String,
    pub id: String,
    pub slug: String,
    pub title: String,
    pub kind: String,
    pub zone_uri: Option<String>,
    pub https_route: Option<String>,
    pub manifold_id: Option<String>,
    pub spawn: Option<[f64; 3]>,
    pub yaw_rad: Option<f64>,
    pub ocs_regime: Option<String>,
    pub default_epoch: Option<String>,
    pub hmc_url: Option<String>,
    pub q42_url: Option<String>,
    pub usri: Option<String>,
    pub epochs: Vec<String>,
}

/// Decoded directory of spatial zones and kits from `data/ewm/spatial-directory.q42`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpatialDirectory {
    pub directory_uri: String,
    pub entries: Vec<SpatialDirectoryEntry>,
}

impl SpatialDirectory {
    /// Resolve a spatial zone by HTTP/HTTPS URL, `/p/<region>/<zone>/` route, `qualia://...` URI, `zoneSlug`, or `id`.
    pub fn resolve_zone(&self, query: &str) -> Option<&SpatialDirectoryEntry> {
        let q = query.trim().trim_end_matches('/');
        if q.is_empty() {
            return None;
        }
        let q_no_query = q
            .split('?')
            .next()
            .unwrap_or(q)
            .split('#')
            .next()
            .unwrap_or(q)
            .trim_end_matches('/');
        let mut slug_candidate = q_no_query;
        if let Some((_, after_scheme)) = slug_candidate.split_once("://") {
            if let Some((host, path)) = after_scheme.split_once('/') {
                let host_l = host.to_ascii_lowercase();
                if host_l == "spatial" || host_l == "construct" {
                    slug_candidate = path
                        .strip_prefix("webizen/")
                        .unwrap_or(path)
                        .trim_matches('/');
                } else {
                    slug_candidate = path.trim_matches('/');
                }
            }
        }
        slug_candidate = slug_candidate.trim_start_matches('/');
        if let Some(after_p) = slug_candidate.strip_prefix("p/") {
            slug_candidate = after_p.trim_matches('/');
        }
        let route_candidate = format!("/p/{slug_candidate}");
        self.entries.iter().find(|e| {
            let subj = e.subject_iri.trim_end_matches('/');
            if subj.eq_ignore_ascii_case(q_no_query)
                || e.id.eq_ignore_ascii_case(q_no_query)
                || e.slug.eq_ignore_ascii_case(q_no_query)
                || e.id.eq_ignore_ascii_case(slug_candidate)
                || e.slug.eq_ignore_ascii_case(slug_candidate)
            {
                return true;
            }
            if let Some(ref z_uri) = e.zone_uri {
                if z_uri.trim_end_matches('/').eq_ignore_ascii_case(q_no_query) {
                    return true;
                }
            }
            if let Some(ref route) = e.https_route {
                let r_clean = route.trim_end_matches('/');
                if r_clean.eq_ignore_ascii_case(q_no_query)
                    || r_clean.eq_ignore_ascii_case(&route_candidate)
                {
                    return true;
                }
            }
            false
        })
    }
}

pub fn epoch_matches_viewport(viewport: &str, epoch: &str) -> bool {
    let vp = viewport.trim();
    if vp.is_empty() || vp.eq_ignore_ascii_case("all") {
        return true;
    }
    let target = epoch.trim();
    if target.is_empty() || target.eq_ignore_ascii_case("all") {
        return true;
    }
    vp.split([',', '|', ';'])
        .map(str::trim)
        .filter(|tok| !tok.is_empty())
        .any(|tok| tok.eq_ignore_ascii_case("all") || tok.eq_ignore_ascii_case(target))
}

/// Convert a [`ZonePlacementRecord`] into a runtime [`Placement`].
pub fn placement_from_zone_record(rec: &ZonePlacementRecord) -> Placement {
    let half_yaw = rec.yaw_rad * 0.5;
    let scale = if rec.scale.is_finite() && rec.scale > 0.0 {
        rec.scale
    } else {
        1.0
    };
    Placement {
        id: rec.id.clone(),
        translation: rec.position,
        rotation: [0.0, half_yaw.sin(), 0.0, half_yaw.cos()],
        scale: [scale, scale, scale],
    }
}
