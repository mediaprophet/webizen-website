//! HTTP Byte-Range `.hmc` (`QBDL`) Progressive Streamer (`HmcZoneLoader`),
//! Selective Entry Extraction (`LoadedHmcPackage`), and Zone / Construct Directory Parsers.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Streams only the 64-byte `QBDL` header, the CBOR index footer, compact `.q42` / `.vibe`
//! payloads, non-`-pbr.10d` meshes (with `-pbr.10d` fallback), and bounded `.emf` headers or
//! zone fields over HTTP `206 Partial Content` (with safe `HTTP 200` fallback), verifying
//! every full ranged entry against its 32-byte `BundleEntry::sha256` before admission.

#![allow(dead_code)]

use qualia_core_db::bundle::stream::index::{ExtentLimit, IndexReadLimits};
use qualia_core_db::bundle::{
    BundleEntry, HmcHeaderProbe, HmcProgressiveRangePlanner, BUNDLE_HEADER_SIZE, BUNDLE_MAGIC,
    BUNDLE_VERSION, SHA256_LEN,
};
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::collections::BTreeMap;

use super::knowledge::QuinIndex;

pub const MAX_HMC_INDEX_BYTES: usize = 512 * 1024;
pub const MAX_Q42_ENTRY_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_VIBE_ENTRY_BYTES: usize = 512 * 1024;
pub const MAX_10D_ENTRY_BYTES: usize = 24 * 1024 * 1024;
pub const MAX_FULL_EMF_ENTRY_BYTES: usize = 6 * 1024 * 1024;
pub const EMF_HEADER_PREFIX_BYTES: u64 = 256;
const MAX_CACHED_HMC_PACKAGES: usize = 64;

const OCS_NS: &str = "https://webizen.au/ontology/ocs#";
const REL_NS: &str = "https://webizen.au/relation/";
const MADE_NS: &str = "urn:qualia:made:";
const RDF_TYPE_IRI: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const RDFS_LABEL_IRI: &str = "http://www.w3.org/2000/01/rdf-schema#label";

/// Selectively hydrated `.hmc` (`QBDL`) package returned by `HmcZoneLoader`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadedHmcPackage {
    pub id: String,
    pub url: String,
    pub total_bundle_bytes: u64,
    pub transferred_bytes: usize,
    pub q42_volumes: Vec<(String, Vec<u8>)>,
    pub vibe_scripts: Vec<(String, String)>,
    pub vbc1_controllers: Vec<(String, Vec<u8>)>,
    pub primary_10d: Option<(String, Vec<u8>)>,
    pub lod_10d: Vec<(u8, String, Vec<u8>)>,
    pub holo_10d: Option<(String, Vec<u8>)>,
    pub impostor_entries: Vec<(String, Vec<u8>)>,
    pub qac_entries: Vec<(String, Vec<u8>)>,
    pub m64_entries: Vec<(String, Vec<u8>)>,
    pub p64_entries: Vec<(String, Vec<u8>)>,
    pub emf_headers_or_fields: Vec<(String, Vec<u8>)>,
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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SelectiveHmcPlan {
    pub items: Vec<SelectiveFetchItem>,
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

/// Entry parsed from `data/ewm/construct-directory.q42`.
#[derive(Clone, Debug, PartialEq)]
pub struct ConstructDirectoryEntry {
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

/// Decoded directory of construct zones and kits from `data/ewm/construct-directory.q42`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConstructDirectory {
    pub directory_uri: String,
    pub entries: Vec<ConstructDirectoryEntry>,
}

impl ConstructDirectory {
    /// Resolve a Construct zone by `qualia://...` URI, `/p/<manifold>/<zone>/` route, `zoneSlug`, or `id`.
    pub fn resolve_zone(&self, query: &str) -> Option<&ConstructDirectoryEntry> {
        let q = query.trim().trim_end_matches('/');
        if q.is_empty() {
            return None;
        }
        let q_no_query = q.split('?').next().unwrap_or(q).trim_end_matches('/');
        self.entries.iter().find(|e| {
            let subj = e.subject_iri.trim_end_matches('/');
            if subj.eq_ignore_ascii_case(q_no_query) || e.id.eq_ignore_ascii_case(q_no_query) || e.slug.eq_ignore_ascii_case(q_no_query) {
                return true;
            }
            if let Some(ref z_uri) = e.zone_uri {
                if z_uri.trim_end_matches('/').eq_ignore_ascii_case(q_no_query) {
                    return true;
                }
            }
            if let Some(ref route) = e.https_route {
                if route.trim_end_matches('/').eq_ignore_ascii_case(q_no_query) {
                    return true;
                }
            }
            false
        })
    }
}

thread_local! {
    static HMC_PACKAGE_CACHE: RefCell<BTreeMap<String, LoadedHmcPackage>> =
        const { RefCell::new(BTreeMap::new()) };
    static HMC_CACHE_ORDER: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

pub fn cached_hmc_package(url: &str) -> Option<LoadedHmcPackage> {
    HMC_PACKAGE_CACHE.with(|cache| cache.borrow().get(url).cloned())
}

pub fn cache_hmc_package(pkg: LoadedHmcPackage) {
    let key = pkg.url.clone();
    HMC_PACKAGE_CACHE.with(|cache| {
        let mut map = cache.borrow_mut();
        HMC_CACHE_ORDER.with(|order| {
            let mut lru = order.borrow_mut();
            lru.retain(|existing| existing != &key);
            if !map.contains_key(&key) && map.len() >= MAX_CACHED_HMC_PACKAGES {
                if let Some(evict_key) = lru.first().cloned() {
                    lru.remove(0);
                    map.remove(&evict_key);
                }
            }
            lru.push(key.clone());
        });
        map.insert(key, pkg);
    });
}

pub fn clear_hmc_package_cache() {
    HMC_PACKAGE_CACHE.with(|cache| cache.borrow_mut().clear());
    HMC_CACHE_ORDER.with(|order| order.borrow_mut().clear());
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

/// Convert a [`ZonePlacementRecord`] into a runtime [`super::instances::Placement`].
pub fn placement_from_zone_record(rec: &ZonePlacementRecord) -> super::instances::Placement {
    let half_yaw = rec.yaw_rad * 0.5;
    let scale = if rec.scale.is_finite() && rec.scale > 0.0 {
        rec.scale
    } else {
        1.0
    };
    super::instances::Placement {
        id: rec.id.clone(),
        translation: rec.position,
        rotation: [0.0, half_yaw.sin(), 0.0, half_yaw.cos()],
        scale: [scale, scale, scale],
    }
}

/// Validate the 64-byte `QBDL` front header fetched over HTTP Range `0..=63`.
pub fn parse_hmc_header_bytes(header_bytes: &[u8]) -> Result<HmcHeaderProbe, String> {
    if header_bytes.len() != BUNDLE_HEADER_SIZE {
        return Err(format!(
            "Expected {BUNDLE_HEADER_SIZE}-byte QBDL header, got {} bytes",
            header_bytes.len()
        ));
    }
    if header_bytes[..4] != BUNDLE_MAGIC {
        return Err("Invalid .hmc header magic (expected QBDL)".into());
    }
    let version = u16::from_le_bytes([header_bytes[4], header_bytes[5]]);
    if version != BUNDLE_VERSION {
        return Err(format!(
            "Unsupported .hmc version {version} (expected {BUNDLE_VERSION})"
        ));
    }
    let probe = HmcHeaderProbe::parse_header_range(header_bytes)
        .map_err(|e| format!("Invalid QBDL header: {e}"))?;
    if probe.index_length > MAX_HMC_INDEX_BYTES as u64 {
        return Err(format!(
            "QBDL index length {} exceeds {} byte cap",
            probe.index_length, MAX_HMC_INDEX_BYTES
        ));
    }
    Ok(probe)
}

/// Decode and structurally validate the CBOR index footer using
/// `HmcProgressiveRangePlanner::from_raw_header_and_index_with_limits`.
pub fn decode_hmc_directory(
    header_bytes: &[u8],
    index_bytes: &[u8],
) -> Result<(HmcHeaderProbe, Vec<BundleEntry>), String> {
    let probe = parse_hmc_header_bytes(header_bytes)?;
    if index_bytes.len() > MAX_HMC_INDEX_BYTES {
        return Err(format!(
            "QBDL index bytes {} exceed {} byte cap",
            index_bytes.len(),
            MAX_HMC_INDEX_BYTES
        ));
    }
    if index_bytes.len() as u64 != probe.index_length {
        return Err(format!(
            "QBDL index length mismatch: got {}, header declared {}",
            index_bytes.len(),
            probe.index_length
        ));
    }
    let mut limits = IndexReadLimits::default();
    limits.index_bytes = MAX_HMC_INDEX_BYTES;
    let planner = HmcProgressiveRangePlanner::from_raw_header_and_index_with_limits(
        header_bytes,
        index_bytes,
        probe.total_length,
        ExtentLimit::default(),
        limits,
    )
    .map_err(|e| format!("QBDL directory decode failed: {e}"))?;
    Ok((*planner.header(), planner.entries().to_vec()))
}

/// Verify a full ranged `BundleEntry` payload against its 32-byte SHA-256 digest before admission.
pub fn verify_ranged_entry_sha256(entry: &BundleEntry, payload: &[u8]) -> Result<(), String> {
    if payload.len() as u64 != entry.length {
        return Err(format!(
            "Ranged entry {:?} length mismatch: got {}, expected {}",
            entry.key,
            payload.len(),
            entry.length
        ));
    }
    if entry.sha256.len() != SHA256_LEN {
        return Err(format!(
            "Ranged entry {:?} has invalid SHA-256 digest length {}",
            entry.key,
            entry.sha256.len()
        ));
    }
    let got = Sha256::digest(payload);
    if got.as_slice() != entry.sha256.as_slice() {
        return Err(format!(
            "Ranged entry {:?} SHA-256 verification failed",
            entry.key
        ));
    }
    Ok(())
}

pub fn is_q42_entry(entry: &BundleEntry) -> bool {
    entry.kind.eq_ignore_ascii_case("q42")
        || entry.key.to_ascii_lowercase().ends_with(".q42")
}

pub fn is_vibe_entry(entry: &BundleEntry) -> bool {
    entry.kind.eq_ignore_ascii_case("vibe")
        || entry.key.to_ascii_lowercase().ends_with(".vibe")
}

/// Filter out heavy build-time CAD `.vibe` sources (e.g. `source/macropus-giganteus.vibe`)
/// so the visitor runtime only streams lightweight runtime controllers (`actuation.vibe`,
/// `controller.vibe`, `director.vibe`, `zone.vibe`, or root-level `.vibe` policy scripts).
pub fn is_runtime_vibe_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    if lower.starts_with("source/") && !lower.ends_with("actuation.vibe") && !lower.ends_with("controller.vibe") && !lower.ends_with("director.vibe") {
        return false;
    }
    true
}

pub fn is_10d_entry(entry: &BundleEntry) -> bool {
    entry.kind.eq_ignore_ascii_case("10d")
        || entry.key.to_ascii_lowercase().ends_with(".10d")
}

pub fn is_emf_entry(entry: &BundleEntry) -> bool {
    entry.kind.eq_ignore_ascii_case("emf")
        || entry.key.to_ascii_lowercase().ends_with(".emf")
}

fn is_pbr_10d_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    lower.ends_with("-pbr.10d") || lower.ends_with("_pbr.10d") || lower.contains("-pbr.")
}

/// Select the primary `.10d` mesh entry: prefers compact non-`-pbr.10d` entries
/// (prioritizing `outputs/*.10d` over auxiliary LODs) and falls back to `-pbr.10d`
/// only when no non-`-pbr.10d` entry exists.
pub fn select_primary_10d_entry(entries: &[BundleEntry]) -> Option<&BundleEntry> {
    let candidates: Vec<&BundleEntry> = entries
        .iter()
        .filter(|e| is_10d_entry(e) && e.length > 0 && e.length <= MAX_10D_ENTRY_BYTES as u64)
        .collect();
    if candidates.is_empty() {
        return None;
    }
    let compact: Vec<&BundleEntry> = candidates
        .iter()
        .copied()
        .filter(|e| !is_pbr_10d_key(&e.key))
        .collect();
    let pool = if compact.is_empty() {
        candidates
    } else {
        compact
    };
    pool.into_iter().min_by_key(|e| {
        let lower = e.key.to_ascii_lowercase();
        let non_outputs = u8::from(!lower.starts_with("outputs/"));
        let is_aux_lod = u8::from(
            lower.contains("rhizosphere")
                || lower.contains("/lods/")
                || lower.contains("-lod0")
                || lower.contains("-lod1")
                || lower.contains("-lod2"),
        );
        (non_outputs, is_aux_lod, e.length, e.offset)
    })
}

/// Build a deterministic selective byte-range fetch plan for an entity or zone `.hmc`.
pub fn plan_selective_hmc_fetches(entries: &[BundleEntry]) -> SelectiveHmcPlan {
    let mut items = Vec::new();

    for entry in entries {
        if entry.length == 0 {
            continue;
        }
        if is_q42_entry(entry) && entry.length <= MAX_Q42_ENTRY_BYTES as u64 {
            if let Some(end) = entry.offset.checked_add(entry.length - 1) {
                items.push(SelectiveFetchItem {
                    entry: entry.clone(),
                    fetch_kind: SelectiveFetchKind::Q42,
                    start: entry.offset,
                    end_inclusive: end,
                    verify_full_sha256: true,
                });
            }
        } else if entry.key.to_ascii_lowercase().ends_with(".vbc")
            && entry.length <= vibe::bytecode::MAX_CODE as u64
        {
            if let Some(end) = entry.offset.checked_add(entry.length - 1) {
                items.push(SelectiveFetchItem {
                    entry: entry.clone(),
                    fetch_kind: SelectiveFetchKind::Vbc1,
                    start: entry.offset,
                    end_inclusive: end,
                    verify_full_sha256: true,
                });
            }
        } else if is_vibe_entry(entry)
            && entry.length <= MAX_VIBE_ENTRY_BYTES as u64
            && is_runtime_vibe_key(&entry.key)
        {
            if let Some(end) = entry.offset.checked_add(entry.length - 1) {
                items.push(SelectiveFetchItem {
                    entry: entry.clone(),
                    fetch_kind: SelectiveFetchKind::Vibe,
                    start: entry.offset,
                    end_inclusive: end,
                    verify_full_sha256: true,
                });
            }
        } else if is_emf_entry(entry) {
            if entry.length <= MAX_FULL_EMF_ENTRY_BYTES as u64 {
                if let Some(end) = entry.offset.checked_add(entry.length - 1) {
                    items.push(SelectiveFetchItem {
                        entry: entry.clone(),
                        fetch_kind: SelectiveFetchKind::EmfFull,
                        start: entry.offset,
                        end_inclusive: end,
                        verify_full_sha256: true,
                    });
                }
            } else {
                let prefix_len = entry.length.min(EMF_HEADER_PREFIX_BYTES);
                if let Some(end) = entry.offset.checked_add(prefix_len - 1) {
                    items.push(SelectiveFetchItem {
                        entry: entry.clone(),
                        fetch_kind: SelectiveFetchKind::EmfHeaderPrefix,
                        start: entry.offset,
                        end_inclusive: end,
                        verify_full_sha256: false,
                    });
                }
            }
        } else {
            let lower = entry.key.to_ascii_lowercase();
            let extra_kind = if lower.ends_with(".impo") || lower.contains("impostor") {
                Some(SelectiveFetchKind::Impostor)
            } else if lower.ends_with(".qac") {
                Some(SelectiveFetchKind::Qac)
            } else if lower.ends_with(".m64") {
                Some(SelectiveFetchKind::M64)
            } else if lower.ends_with(".p64") {
                Some(SelectiveFetchKind::P64)
            } else if lower.ends_with(".10d") && lower.contains("holo") {
                Some(SelectiveFetchKind::Holo10d)
            } else if lower.ends_with(".10d") && lower.contains("lod2") {
                Some(SelectiveFetchKind::Lod10d(2))
            } else if lower.ends_with(".10d") && lower.contains("lod1") {
                Some(SelectiveFetchKind::Lod10d(1))
            } else if lower.ends_with(".10d") && lower.contains("lod0") {
                Some(SelectiveFetchKind::Lod10d(0))
            } else {
                None
            };
            if let Some(kind) = extra_kind {
                if let Some(end) = entry.offset.checked_add(entry.length - 1) {
                    items.push(SelectiveFetchItem {
                        entry: entry.clone(),
                        fetch_kind: kind,
                        start: entry.offset,
                        end_inclusive: end,
                        verify_full_sha256: true,
                    });
                }
            }
        }
    }

    if let Some(primary) = select_primary_10d_entry(entries) {
        let already_planned = items.iter().any(|it| it.entry.key == primary.key);
        if !already_planned {
            if let Some(end) = primary.offset.checked_add(primary.length - 1) {
                items.push(SelectiveFetchItem {
                    entry: primary.clone(),
                    fetch_kind: SelectiveFetchKind::Primary10d,
                    start: primary.offset,
                    end_inclusive: end,
                    verify_full_sha256: true,
                });
            }
        }
    }

    SelectiveHmcPlan { items }
}

#[cfg(target_arch = "wasm32")]
fn is_safe_range_url(url: &str) -> bool {
    if url.is_empty()
        || url.bytes().any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
        || url.starts_with("//")
        || url.contains("..")
        || url.contains('\\')
    {
        return false;
    }
    if url.starts_with('/') {
        return true;
    }
    super::admission::is_allowed_asset_url(url, &super::admission::default_allowlist())
}

/// Fetch an inclusive HTTP byte range `[start ..= end_inclusive]` (`Range: bytes=start-end_inclusive`).
///
/// Handles both `HTTP 206 Partial Content` and graceful `HTTP 200 OK` fallback (slicing
/// `[start..=end_inclusive]` safely when the response fits inside `max_bytes`).
#[cfg(target_arch = "wasm32")]
pub async fn fetch_byte_range(
    url: &str,
    start: u64,
    end_inclusive: u64,
    max_bytes: usize,
) -> Result<Vec<u8>, wasm_bindgen::JsValue> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;

    if end_inclusive < start {
        return Err(super::err(format!(
            "Invalid byte range {start}-{end_inclusive} for {url}"
        )));
    }
    let expected_len_u64 = end_inclusive - start + 1;
    let expected_len = usize::try_from(expected_len_u64)
        .map_err(|_| super::err("Byte range length overflows usize"))?;
    if expected_len > max_bytes {
        return Err(super::err(format!(
            "Requested range {expected_len} bytes exceeds {max_bytes}-byte cap for {url}"
        )));
    }
    if !is_safe_range_url(url) {
        return Err(super::err(format!("Refused unsafe range URL: {url}")));
    }

    let resolved_url = super::resolve_fetch_url(url);
    let headers = web_sys::Headers::new()?;
    headers.set("Range", &format!("bytes={start}-{end_inclusive}"))?;

    let opts = web_sys::RequestInit::new();
    opts.set_method("GET");
    if resolved_url.starts_with("https://") {
        opts.set_mode(web_sys::RequestMode::Cors);
    } else {
        opts.set_mode(web_sys::RequestMode::SameOrigin);
    }
    opts.set_headers(headers.unchecked_ref());

    let req = web_sys::Request::new_with_str_and_init(&resolved_url, &opts)?;
    let window = web_sys::window().ok_or_else(|| super::err("No browser window"))?;
    let resp: web_sys::Response = JsFuture::from(window.fetch_with_request(&req))
        .await?
        .dyn_into()?;
    let status = resp.status();
    if status != 206 && status != 200 {
        return Err(super::err(format!(
            "HTTP {status} fetching range bytes={start}-{end_inclusive} from {url}"
        )));
    }

    let ab = JsFuture::from(resp.array_buffer()?).await?;
    let raw = js_sys::Uint8Array::new(&ab);
    let total_len = raw.length() as usize;
    if total_len > max_bytes {
        return Err(super::err(format!(
            "Range response ({total_len} bytes) exceeds {max_bytes}-byte cap for {url}"
        )));
    }
    let vec = raw.to_vec();

    if status == 206 {
        if vec.len() != expected_len {
            return Err(super::err(format!(
                "HTTP 206 range length mismatch for {url}: got {}, expected {expected_len}",
                vec.len()
            )));
        }
        return Ok(vec);
    }

    // Graceful HTTP 200 fallback: extract the requested [start..=end_inclusive] slice.
    let start_usize =
        usize::try_from(start).map_err(|_| super::err("Range start overflows usize"))?;
    let end_usize = usize::try_from(end_inclusive)
        .map_err(|_| super::err("Range end overflows usize"))?;
    if end_usize >= vec.len() || start_usize > end_usize {
        return Err(super::err(format!(
            "HTTP 200 fallback body ({} bytes) smaller than requested range {start}-{end_inclusive} for {url}",
            vec.len()
        )));
    }
    Ok(vec[start_usize..=end_usize].to_vec())
}

/// Probe a remote `.hmc` (`QBDL`) bundle by fetching only its 64-byte header (`0..=63`)
/// and its CBOR index footer (`index_offset ..= index_offset + index_length - 1`).
#[cfg(target_arch = "wasm32")]
pub async fn probe_remote_hmc_directory(
    url: &str,
) -> Result<(HmcHeaderProbe, Vec<BundleEntry>), wasm_bindgen::JsValue> {
    let header_bytes =
        fetch_byte_range(url, 0, (BUNDLE_HEADER_SIZE as u64) - 1, BUNDLE_HEADER_SIZE).await?;
    let probe = parse_hmc_header_bytes(&header_bytes).map_err(super::err)?;
    if probe.index_length == 0 || probe.index_length > MAX_HMC_INDEX_BYTES as u64 {
        return Err(super::err(format!(
            "Invalid .hmc index length {} for {url}",
            probe.index_length
        )));
    }
    let index_end = probe
        .index_offset
        .checked_add(probe.index_length - 1)
        .ok_or_else(|| super::err("QBDL index range overflow"))?;
    let index_bytes =
        fetch_byte_range(url, probe.index_offset, index_end, MAX_HMC_INDEX_BYTES).await?;
    decode_hmc_directory(&header_bytes, &index_bytes).map_err(super::err)
}

/// Selectively hydrate a `.hmc` (`QBDL`) package over HTTP `206` byte-ranges, verifying
/// every full ranged entry against its SHA-256 digest and caching by URL.
#[cfg(target_arch = "wasm32")]
pub async fn fetch_hmc_package_selective(
    id: &str,
    url: &str,
) -> Result<LoadedHmcPackage, wasm_bindgen::JsValue> {
    if let Some(mut cached) = cached_hmc_package(url) {
        if !id.is_empty() {
            cached.id = id.to_string();
        }
        return Ok(cached);
    }

    let candidates = super::candidate_fetch_urls(url);
    let mut resolved_url = url.to_string();
    let mut probe_result = None;
    let mut last_err = None;
    for candidate in &candidates {
        match probe_remote_hmc_directory(candidate).await {
            Ok(ok) => {
                resolved_url = candidate.clone();
                probe_result = Some(ok);
                break;
            }
            Err(e) => {
                last_err = Some(e);
            }
        }
    }
    let (probe, entries) = match probe_result {
        Some(ok) => ok,
        None => return Err(last_err.unwrap_or_else(|| super::err("No HMC candidate URLs"))),
    };
    let mut transferred_bytes = BUNDLE_HEADER_SIZE + probe.index_length as usize;
    let plan = plan_selective_hmc_fetches(&entries);

    let mut q42_volumes = Vec::new();
    let mut vibe_scripts = Vec::new();
    let mut vbc1_controllers = Vec::new();
    let mut primary_10d = None;
    let mut lod_10d = Vec::new();
    let mut holo_10d = None;
    let mut impostor_entries = Vec::new();
    let mut qac_entries = Vec::new();
    let mut m64_entries = Vec::new();
    let mut p64_entries = Vec::new();
    let mut emf_headers_or_fields = Vec::new();

    for item in plan.items {
        let cap = match item.fetch_kind {
            SelectiveFetchKind::Q42 => MAX_Q42_ENTRY_BYTES,
            SelectiveFetchKind::Vibe => MAX_VIBE_ENTRY_BYTES,
            SelectiveFetchKind::Vbc1 => vibe::bytecode::MAX_CODE,
            SelectiveFetchKind::Primary10d
            | SelectiveFetchKind::Lod10d(_)
            | SelectiveFetchKind::Holo10d
            | SelectiveFetchKind::Impostor => MAX_10D_ENTRY_BYTES,
            SelectiveFetchKind::EmfFull
            | SelectiveFetchKind::Qac
            | SelectiveFetchKind::M64
            | SelectiveFetchKind::P64 => MAX_FULL_EMF_ENTRY_BYTES,
            SelectiveFetchKind::EmfHeaderPrefix => EMF_HEADER_PREFIX_BYTES as usize,
        };
        let bytes = fetch_byte_range(&resolved_url, item.start, item.end_inclusive, cap).await?;
        transferred_bytes = transferred_bytes.saturating_add(bytes.len());
        if item.verify_full_sha256 {
            verify_ranged_entry_sha256(&item.entry, &bytes).map_err(super::err)?;
        }
        match item.fetch_kind {
            SelectiveFetchKind::Q42 => {
                q42_volumes.push((item.entry.key, bytes));
            }
            SelectiveFetchKind::Vbc1 => {
                vbc1_controllers.push((item.entry.key, bytes));
            }
            SelectiveFetchKind::Vibe => {
                let text = String::from_utf8(bytes).map_err(|_| {
                    super::err(format!(
                        "Embedded .vibe entry {:?} in {url} is not valid UTF-8",
                        item.entry.key
                    ))
                })?;
                if text.contains('\u{FFFD}') {
                    return Err(super::err(format!(
                        "Embedded .vibe entry {:?} in {url} contains UTF-8 replacement character",
                        item.entry.key
                    )));
                }
                vibe_scripts.push((item.entry.key, text));
            }
            SelectiveFetchKind::Primary10d => {
                primary_10d = Some((item.entry.key, bytes));
            }
            SelectiveFetchKind::Lod10d(level) => {
                if primary_10d.is_none() {
                    primary_10d = Some((item.entry.key.clone(), bytes.clone()));
                }
                lod_10d.push((level, item.entry.key, bytes));
            }
            SelectiveFetchKind::Holo10d => {
                if primary_10d.is_none() {
                    primary_10d = Some((item.entry.key.clone(), bytes.clone()));
                }
                holo_10d = Some((item.entry.key, bytes));
            }
            SelectiveFetchKind::Impostor => {
                impostor_entries.push((item.entry.key, bytes));
            }
            SelectiveFetchKind::Qac => {
                qac_entries.push((item.entry.key, bytes));
            }
            SelectiveFetchKind::M64 => {
                m64_entries.push((item.entry.key, bytes));
            }
            SelectiveFetchKind::P64 => {
                p64_entries.push((item.entry.key, bytes));
            }
            SelectiveFetchKind::EmfFull | SelectiveFetchKind::EmfHeaderPrefix => {
                emf_headers_or_fields.push((item.entry.key, bytes));
            }
        }
    }

    let pkg = LoadedHmcPackage {
        id: id.to_string(),
        url: url.to_string(),
        total_bundle_bytes: probe.total_length,
        transferred_bytes,
        q42_volumes,
        vibe_scripts,
        vbc1_controllers,
        primary_10d,
        lod_10d,
        holo_10d,
        impostor_entries,
        qac_entries,
        m64_entries,
        p64_entries,
        emf_headers_or_fields,
    };
    cache_hmc_package(pkg.clone());
    Ok(pkg)
}

/// Selectively fetch and mount a leaf `.hmc` entity into `w.host` (`PoetSnapshot`),
/// `DynamicWorldHost`, and `QualiaPortal` (supporting multi-instance `placements`).
#[cfg(target_arch = "wasm32")]
pub(super) async fn fetch_and_mount_hmc_entity(
    owner_id: &str,
    id: &str,
    url: &str,
    placements: Vec<super::instances::Placement>,
    colour: [f32; 4],
    state: &super::Shared,
    host_slot: &std::rc::Rc<std::cell::RefCell<super::dynamic_world::DynamicWorldHost>>,
) -> Result<LoadedHmcPackage, wasm_bindgen::JsValue> {
    let pkg = fetch_hmc_package_selective(id, url).await?;

    if !pkg.q42_volumes.is_empty() {
        if let Ok(mut w) = state.try_borrow_mut() {
            for (key, q42_bytes) in &pkg.q42_volumes {
                let _ = w.host.admit_q42_slice(q42_bytes, owner_id, key, None, true);
            }
        }
    }

    if !pkg.vbc1_controllers.is_empty() || !pkg.vibe_scripts.is_empty() {
        let mut dw = host_slot.borrow_mut();
        for (key, src) in &pkg.vibe_scripts {
            dw.vibe_sources.insert(format!("{id}::{key}"), src.clone());
        }
        let vbc1 = pkg.vbc1_controllers.first().map(|(_, b)| b.as_slice());
        let vibe_src = pkg.vibe_scripts.first().map(|(_, s)| s.as_str());
        super::play::register_plenum_hmc_actor(id, vbc1, vibe_src, None);
    }

    if let Some((entry_key, payload_10d)) = &pkg.primary_10d {
        let digest = super::dynamic_world::sha256_hex(payload_10d);
        let asset = super::Asset {
            id: id.to_string(),
            url: format!("{url}#{entry_key}"),
            colour,
            sha256: digest.clone(),
            placements,
        };
        let uploaded_to_portal =
            super::dynamic_world::mount_10d_into_world(owner_id, asset, payload_10d, state)?;
        super::play::record_plenum_slab_mount(
            &format!("{id}::{entry_key}"),
            payload_10d.len() as u64,
            false,
        );
        let rec = super::dynamic_world::DynamicAssetRecord {
            id: id.to_string(),
            owner_id: owner_id.to_string(),
            kind: super::dynamic_world::DynamicContainerKind::HmcQbdl,
            url: url.to_string(),
            sha256: digest,
            bytes: pkg.transferred_bytes,
            triangles: 0,
            uploaded_to_portal,
        };
        let receipt_json = {
            let mut dw = host_slot.borrow_mut();
            dw.record_dynamic_asset(rec);
            dw.receipt_json()
        };
        super::dynamic_world::publish_dynamic_world_receipt(&receipt_json);
    }

    Ok(pkg)
}

/// Selectively fetch and mount a zone `.hmc` (`place.q42`, kit `.q42`, `zone.vibe`, and
/// `fields/*.emf`), admitting all `.q42` graphs into `w.host` and decoding its [`ZoneManifest`].
#[cfg(target_arch = "wasm32")]
pub(super) async fn fetch_and_mount_hmc_zone(
    owner_id: &str,
    zone_id: &str,
    url: &str,
    state: &super::Shared,
    host_slot: &std::rc::Rc<std::cell::RefCell<super::dynamic_world::DynamicWorldHost>>,
) -> Result<(LoadedHmcPackage, ZoneManifest), wasm_bindgen::JsValue> {
    let pkg = fetch_hmc_package_selective(zone_id, url).await?;
    let mut temp_host = qualia_core_db::vibe_host::PoetSnapshot::default();
    let has_place_vol = pkg
        .q42_volumes
        .iter()
        .any(|(k, _)| k.to_ascii_lowercase().contains("place"));
    for (key, q42_bytes) in &pkg.q42_volumes {
        if !has_place_vol || key.to_ascii_lowercase().contains("place") {
            let _ = super::knowledge::admit(&mut temp_host, q42_bytes, owner_id, key);
        }
        if let Ok(mut w) = state.try_borrow_mut() {
            let _ = w.host.admit_q42_slice(q42_bytes, owner_id, key, None, true);
        }
    }
    if !pkg.vibe_scripts.is_empty() {
        let mut dw = host_slot.borrow_mut();
        for (key, src) in &pkg.vibe_scripts {
            dw.vibe_sources
                .insert(format!("{zone_id}::{key}"), src.clone());
        }
    }
    let manifest = if let Ok(idx) = QuinIndex::from_host(&temp_host) {
        parse_zone_placements_from_quin_index(&idx)
    } else {
        ZoneManifest {
            zone_uri: String::new(),
            id: zone_id.to_string(),
            title: zone_id.to_string(),
            epochs: default_zone_epochs(),
            placements: Vec::new(),
        }
    };
    Ok((pkg, manifest))
}

fn default_zone_epochs() -> Vec<String> {
    vec![
        "palaeo".to_string(),
        "pastoral".to_string(),
        "recent".to_string(),
        "present".to_string(),
        "nearFuture".to_string(),
    ]
}

/// Parse a zone `place.q42` (`ZoneManifest`: zone URI, epochs, and leaf `.hmc` placements).
pub fn parse_zone_placements_from_quin_index(idx: &QuinIndex) -> ZoneManifest {
    let mut zone_subject = None;
    let mut placement_subjects = Vec::new();
    let mut all_subjects = Vec::new();

    for ((s, p), objs) in &idx.index {
        let bare_s = strip_angle_brackets(s);
        let bare_p = strip_angle_brackets(p);
        if bare_s.is_empty() {
            continue;
        }
        if !all_subjects.iter().any(|existing| existing == bare_s) {
            all_subjects.push(bare_s.to_string());
        }
        if bare_p == RDF_TYPE_IRI || bare_p == format!("{REL_NS}kind") || bare_p == format!("{OCS_NS}kind") {
            for o in objs {
                let ot = strip_angle_brackets(o);
                if ot.ends_with("PublicPlace")
                    || ot.ends_with("ZoneManifest")
                    || ot.ends_with("ConstructZone")
                    || ot.ends_with("#Zone")
                    || ot.ends_with("/Zone")
                {
                    zone_subject = Some(bare_s.to_string());
                }
                if ot.ends_with("ZonePlacement")
                    || ot.ends_with("HmcPlacement")
                    || ot.ends_with("ConstructPlacement")
                    || ot.ends_with("LeafPlacement")
                {
                    if !placement_subjects.iter().any(|existing| existing == bare_s) {
                        placement_subjects.push(bare_s.to_string());
                    }
                }
            }
        }
        if pred_local_name(bare_p) == "hmcUrl"
            && !placement_subjects.iter().any(|existing| existing == bare_s)
        {
            placement_subjects.push(bare_s.to_string());
        }
        if matches!(
            pred_local_name(bare_p),
            "zoneUri" | "hasEpoch" | "supportedEpoch" | "hasZonePlacement"
        ) && zone_subject.is_none()
        {
            zone_subject = Some(bare_s.to_string());
        }
    }

    all_subjects.sort();
    placement_subjects.sort();
    if zone_subject.is_none() {
        zone_subject = all_subjects
            .iter()
            .find(|s| !placement_subjects.contains(s))
            .cloned();
    }

    let (zone_uri, zone_id, zone_title, mut epochs) = if let Some(ref zs) = zone_subject {
        let z_uri = prop_text(idx, zs, "zoneUri").unwrap_or_else(|| zs.clone());
        let z_id = prop_text(idx, zs, "id")
            .or_else(|| prop_text(idx, zs, "slug"))
            .unwrap_or_else(|| subject_tail(&z_uri));
        let z_title = prop_text(idx, zs, "title")
            .or_else(|| quin_text(idx, zs, RDFS_LABEL_IRI))
            .unwrap_or_else(|| z_id.clone());
        let mut ep = Vec::new();
        for key in ["hasEpoch", "supportedEpoch", "epoch", "epochs"] {
            for val in prop_values(idx, zs, key) {
                for tok in val.split([',', '|', ';']).map(str::trim) {
                    if !tok.is_empty() && !ep.iter().any(|e| e == tok) {
                        ep.push(tok.to_string());
                    }
                }
            }
        }
        (z_uri, z_id, z_title, ep)
    } else {
        (String::new(), String::new(), String::new(), Vec::new())
    };
    if epochs.is_empty() {
        epochs = default_zone_epochs();
    }

    let mut placements = Vec::new();
    for subj in placement_subjects {
        let Some(hmc_url) = prop_text(idx, &subj, "hmcUrl") else {
            continue;
        };
        let id = prop_text(idx, &subj, "placementId")
            .or_else(|| prop_text(idx, &subj, "id"))
            .unwrap_or_else(|| subject_tail(&subj));
        let slug = prop_text(idx, &subj, "assetSlug")
            .or_else(|| prop_text(idx, &subj, "slug"))
            .or_else(|| prop_text(idx, &subj, "id"))
            .unwrap_or_else(|| id.clone());
        let epoch_viewport = prop_text(idx, &subj, "epochViewport")
            .or_else(|| prop_text(idx, &subj, "epoch"))
            .unwrap_or_else(|| "all".to_string());
        let x = prop_f64(idx, &subj, "x")
            .or_else(|| prop_f64(idx, &subj, "posX"))
            .or_else(|| prop_f64(idx, &subj, "translationX"))
            .unwrap_or(0.0);
        let y = prop_f64(idx, &subj, "y")
            .or_else(|| prop_f64(idx, &subj, "posY"))
            .or_else(|| prop_f64(idx, &subj, "translationY"))
            .unwrap_or(0.0);
        let z = prop_f64(idx, &subj, "z")
            .or_else(|| prop_f64(idx, &subj, "posZ"))
            .or_else(|| prop_f64(idx, &subj, "translationZ"))
            .unwrap_or(0.0);
        let yaw_rad = prop_f64(idx, &subj, "yawRad").unwrap_or(0.0);
        let scale = prop_f64(idx, &subj, "scale")
            .filter(|s| *s > 0.0)
            .unwrap_or(1.0);
        let parent_rack_id = prop_text(idx, &subj, "parentRackId").or_else(|| {
            prop_text(idx, &subj, "seatedIn").map(|raw| subject_tail(&raw))
        });
        let bay_index = prop_f64(idx, &subj, "bayIndex")
            .or_else(|| prop_f64(idx, &subj, "bayStart"))
            .filter(|v| *v >= 0.0)
            .map(|v| v.round() as u32);
        let bay_span = prop_f64(idx, &subj, "baySpan")
            .filter(|v| *v >= 1.0)
            .map(|v| v.round() as u32);

        placements.push(ZonePlacementRecord {
            subject_iri: subj,
            id,
            slug,
            hmc_url,
            epoch_viewport,
            position: [x, y, z],
            yaw_rad,
            scale,
            parent_rack_id,
            bay_index,
            bay_span,
        });
    }
    placements.sort_by(|a, b| a.id.cmp(&b.id).then_with(|| a.subject_iri.cmp(&b.subject_iri)));

    ZoneManifest {
        zone_uri,
        id: zone_id,
        title: zone_title,
        epochs,
        placements,
    }
}

/// Parse `data/ewm/construct-directory.q42` into a [`ConstructDirectory`].
pub fn parse_construct_directory(idx: &QuinIndex) -> ConstructDirectory {
    let mut directory_uri = String::new();
    let mut entry_subjects = Vec::new();

    for ((s, p), objs) in &idx.index {
        let bare_s = strip_angle_brackets(s);
        let bare_p = strip_angle_brackets(p);
        if bare_s.is_empty() {
            continue;
        }
        if bare_p == RDF_TYPE_IRI || bare_p == format!("{REL_NS}kind") || bare_p == format!("{OCS_NS}kind") {
            for o in objs {
                let ot = strip_angle_brackets(o);
                if ot.ends_with("ConstructDirectory") {
                    directory_uri = bare_s.to_string();
                } else if ot.ends_with("ConstructEntry")
                    || ot.ends_with("ConstructZone")
                    || ot.ends_with("CivicsKitItem")
                    || ot.ends_with("PublicPlace")
                    || ot.ends_with("#Zone")
                    || ot.ends_with("/Zone")
                {
                    if !entry_subjects.iter().any(|e| e == bare_s) {
                        entry_subjects.push(bare_s.to_string());
                    }
                }
            }
        }
        if matches!(
            pred_local_name(bare_p),
            "hmcUrl" | "zoneUri" | "q42Url" | "httpsRoute" | "zoneSlug" | "zoneBundleUrl"
        )
            && bare_s != directory_uri
            && !entry_subjects.iter().any(|e| e == bare_s)
        {
            entry_subjects.push(bare_s.to_string());
        }
    }
    entry_subjects.sort();

    let mut entries = Vec::new();
    for subj in entry_subjects {
        let id = prop_text(idx, &subj, "id")
            .or_else(|| prop_text(idx, &subj, "slug"))
            .unwrap_or_else(|| subject_tail(&subj));
        let slug = prop_text(idx, &subj, "zoneSlug")
            .or_else(|| prop_text(idx, &subj, "slug"))
            .unwrap_or_else(|| id.clone());
        let title = prop_text(idx, &subj, "title")
            .or_else(|| quin_text(idx, &subj, RDFS_LABEL_IRI))
            .unwrap_or_else(|| id.clone());
        let kind = prop_text(idx, &subj, "kind")
            .or_else(|| quin_text(idx, &subj, RDF_TYPE_IRI))
            .unwrap_or_else(|| "ConstructEntry".to_string());
        let zone_uri = prop_text(idx, &subj, "zoneUri");
        let https_route = prop_text(idx, &subj, "httpsRoute");
        let manifold_id = prop_text(idx, &subj, "manifoldId");
        let spawn = match (
            prop_f64(idx, &subj, "spawnX"),
            prop_f64(idx, &subj, "spawnY"),
            prop_f64(idx, &subj, "spawnZ"),
        ) {
            (Some(sx), Some(sy), Some(sz)) => Some([sx, sy, sz]),
            _ => None,
        };
        let yaw_rad = prop_f64(idx, &subj, "yawRad");
        let ocs_regime = prop_text(idx, &subj, "ocsRegime")
            .or_else(|| prop_text(idx, &subj, "scaleRegime"));
        let default_epoch = prop_text(idx, &subj, "defaultEpoch");
        let hmc_url = prop_text(idx, &subj, "hmcUrl")
            .or_else(|| prop_text(idx, &subj, "zoneBundleUrl"));
        let q42_url = prop_text(idx, &subj, "q42Url");
        let usri = prop_text(idx, &subj, "usri");
        let mut epochs = Vec::new();
        for key in ["hasEpoch", "supportedEpoch", "epoch", "epochs", "defaultEpoch"] {
            for val in prop_values(idx, &subj, key) {
                for tok in val.split([',', '|', ';']).map(str::trim) {
                    if !tok.is_empty() && !epochs.iter().any(|e| e == tok) {
                        epochs.push(tok.to_string());
                    }
                }
            }
        }
        entries.push(ConstructDirectoryEntry {
            subject_iri: subj,
            id,
            slug,
            title,
            kind,
            zone_uri,
            https_route,
            manifold_id,
            spawn,
            yaw_rad,
            ocs_regime,
            default_epoch,
            hmc_url,
            q42_url,
            usri,
            epochs,
        });
    }
    entries.sort_by(|a, b| a.id.cmp(&b.id).then_with(|| a.subject_iri.cmp(&b.subject_iri)));

    ConstructDirectory {
        directory_uri,
        entries,
    }
}

fn strip_angle_brackets(s: &str) -> &str {
    s.trim()
        .strip_prefix('<')
        .and_then(|rest| rest.strip_suffix('>'))
        .unwrap_or(s.trim())
}

fn pred_local_name(pred_iri: &str) -> &str {
    let bare = strip_angle_brackets(pred_iri);
    bare.rsplit(['#', '/', ':']).next().unwrap_or(bare)
}

fn subject_tail(subj: &str) -> String {
    let bare = strip_angle_brackets(subj);
    bare.rsplit(['/', ':', '#'])
        .next()
        .unwrap_or(bare)
        .to_string()
}

fn unquote_rdf_literal(raw: &str) -> String {
    let trimmed = raw.trim();
    let core = if let Some(rest) = trimmed.strip_prefix('"') {
        if let Some(end_quote) = rest.rfind('"') {
            &rest[..end_quote]
        } else {
            rest
        }
    } else {
        strip_angle_brackets(trimmed)
    };
    core.replace("\\\"", "\"").replace("\\\\", "\\")
}

fn quin_values(idx: &QuinIndex, subject: &str, pred_iri: &str) -> Vec<String> {
    let bare_s = strip_angle_brackets(subject);
    let ang_s = format!("<{bare_s}>");
    let bare_p = strip_angle_brackets(pred_iri);
    let ang_p = format!("<{bare_p}>");
    let mut out = Vec::new();
    for s_key in [bare_s, ang_s.as_str()] {
        for p_key in [bare_p, ang_p.as_str()] {
            if let Some(vals) = idx.index.get(&(s_key.to_string(), p_key.to_string())) {
                for v in vals {
                    if !out.iter().any(|existing| existing == v) {
                        out.push(v.clone());
                    }
                }
            }
        }
    }
    out
}

fn quin_text(idx: &QuinIndex, subject: &str, pred_iri: &str) -> Option<String> {
    quin_values(idx, subject, pred_iri)
        .into_iter()
        .next()
        .map(|v| unquote_rdf_literal(&v))
}

fn prop_values(idx: &QuinIndex, subject: &str, local_name: &str) -> Vec<String> {
    let mut out = Vec::new();
    for ns in [OCS_NS, REL_NS, MADE_NS] {
        for raw in quin_values(idx, subject, &format!("{ns}{local_name}")) {
            let clean = unquote_rdf_literal(&raw);
            if !clean.is_empty() && !out.iter().any(|existing| existing == &clean) {
                out.push(clean);
            }
        }
    }
    for curie_ns in ["ocs:", "rel:", "made:"] {
        for raw in quin_values(idx, subject, &format!("{curie_ns}{local_name}")) {
            let clean = unquote_rdf_literal(&raw);
            if !clean.is_empty() && !out.iter().any(|existing| existing == &clean) {
                out.push(clean);
            }
        }
    }
    out
}

fn prop_text(idx: &QuinIndex, subject: &str, local_name: &str) -> Option<String> {
    prop_values(idx, subject, local_name).into_iter().next()
}

fn prop_f64(idx: &QuinIndex, subject: &str, local_name: &str) -> Option<f64> {
    prop_text(idx, subject, local_name)
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|n| n.is_finite())
}

#[cfg(target_arch = "wasm32")]
#[cfg(target_arch = "wasm32")]
const CG_TERRACE_ANCHOR_X: f64 = 52.0;
#[cfg(target_arch = "wasm32")]
const CG_TERRACE_ANCHOR_Z: f64 = 148.0;

/// Convert a [`ZonePlacementRecord`] directly into canonical world-frame ENU coordinates
/// (no `* 0.72` coordinate distortion), sampling ground elevation cleanly.
#[cfg(target_arch = "wasm32")]
fn place_zone_record_on_ground(rec: &ZonePlacementRecord) -> super::instances::Placement {
    let px = rec.position[0];
    let pz = rec.position[2];
    let ground = super::locomotion::catchment_height_at(px, pz);
    let mut mapped = rec.clone();
    mapped.position = [px, ground + rec.position[1], pz];
    placement_from_zone_record(&mapped)
}

#[cfg(target_arch = "wasm32")]
async fn sleep_zone_ms(ms: i32) {
    let p = js_sys::Promise::new(&mut |resolve, _reject| {
        if let Some(win) = web_sys::window() {
            let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
        } else {
            let _ = resolve.call0(&wasm_bindgen::JsValue::NULL);
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(p).await;
}

/// Progressively byte-range `/poiesis/community-grounds-kit/dist/zones/community-grounds.hmc`
/// and active-epoch `/poiesis/<slug>/dist/<slug>.hmc` / `/intenteco/<slug>/dist/<slug>.hmc`
/// leaf bundles onto the downstream Cotter River terrace inside the unified 600 m world.
#[cfg(target_arch = "wasm32")]
pub(super) fn spawn_community_grounds_hmc_streamer(state: super::Shared) {
    use std::rc::Rc;
    use wasm_bindgen::JsCast;

    let host_slot = Rc::new(RefCell::new(super::dynamic_world::DynamicWorldHost::new()));
    let epoch_dirty = Rc::new(RefCell::new(true));

    if let Some(win) = web_sys::window() {
        let dirty_flag = epoch_dirty.clone();
        let _ = super::event(
            win.unchecked_ref(),
            super::instruments::civics_kit_hud::EVENT_EPOCH_SELECT,
            move |_| {
                *dirty_flag.borrow_mut() = true;
            },
        );
    }

    wasm_bindgen_futures::spawn_local(async move {
        let zone_url = super::doc()
            .get_element_by_id("native-world")
            .and_then(|el| el.get_attribute("data-hmc-zone"))
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                "/poiesis/community-grounds-kit/dist/zones/community-grounds.hmc".to_string()
            });

        let mut loaded_manifest: Option<ZoneManifest> = None;
        let mut mounted_slugs: Vec<String> = Vec::new();
        let mut last_applied_epoch = String::new();
        let mut last_hmc_phase: Option<super::proximity_scheduler::ActivityPhase> = None;
        let mut last_cam_anchor = [f64::MAX; 2];

        loop {
            if super::locomotion::current_regime() != super::ocs_frames::ScaleRegime::LocalEnu {
                sleep_zone_ms(500).await;
                continue;
            }
            let (cam_near, cam_xz) = state
                .try_borrow()
                .ok()
                .map(|w| {
                    let cx = w.camera.target[0] as f64;
                    let cz = w.camera.target[2] as f64;
                    let dx = cx - CG_TERRACE_ANCHOR_X;
                    let dz = cz - CG_TERRACE_ANCHOR_Z;
                    ((dx * dx + dz * dz).sqrt() <= 245.0, [cx, cz])
                })
                .unwrap_or((false, [0.0, 0.0]));

            if !cam_near && loaded_manifest.is_none() {
                sleep_zone_ms(500).await;
                continue;
            }

            if loaded_manifest.is_none() {
                match fetch_and_mount_hmc_zone(
                    "community-grounds-zone",
                    "community-grounds",
                    &zone_url,
                    &state,
                    &host_slot,
                )
                .await
                {
                    Ok((_pkg, manifest)) => {
                        if let Ok(mut w) = state.try_borrow_mut() {
                            // Merge authored Community Grounds permanent /intenteco/ riparian & avenue
                            // flora placements directly into matching streamed species assets.
                            for rec in &manifest.placements {
                                if !rec.hmc_url.starts_with("/intenteco/")
                                    || rec.epoch_viewport != "all"
                                {
                                    continue;
                                }
                                let mapped = place_zone_record_on_ground(rec);
                                if let Some(sp_asset) =
                                    w.scene.assets.iter_mut().find(|a| a.id == rec.slug)
                                {
                                    if !sp_asset.placements.iter().any(|p| p.id == mapped.id) {
                                        sp_asset.placements.push(mapped);
                                    }
                                }
                            }
                            w.receipt["hmc_zone_streamed"] = serde_json::json!({
                                "id": manifest.id,
                                "url": zone_url,
                                "placements": manifest.placements.len(),
                                "epochs": manifest.epochs,
                            });
                        }
                        loaded_manifest = Some(manifest);
                        *epoch_dirty.borrow_mut() = true;
                    }
                    Err(_) => {
                        sleep_zone_ms(2000).await;
                        continue;
                    }
                }
            }

            let cur_epoch = super::instruments::civics_kit_hud::current_epoch()
                .as_slug()
                .to_string();
            let dirty = {
                let mut d = epoch_dirty.borrow_mut();
                let v = *d;
                *d = false;
                v
            };

            let act = super::proximity_scheduler::current_activity_snapshot();
            let hmc_horizon_m =
                super::proximity_scheduler::hmc_kit_horizon_m(&act.policy, act.phase);
            let moved_18m =
                (cam_xz[0] - last_cam_anchor[0]).hypot(cam_xz[1] - last_cam_anchor[1]) >= 18.0;
            let phase_woke = last_hmc_phase != Some(act.phase);

            if (dirty || cur_epoch != last_applied_epoch || phase_woke || moved_18m) && cam_near {
                if let Some(ref manifest) = loaded_manifest {
                    let active_recs = manifest.placements_for_epoch(&cur_epoch);
                    let mut by_slug: BTreeMap<String, (String, Vec<super::instances::Placement>)> =
                        BTreeMap::new();
                    for rec in active_recs {
                        let is_merged_riparian = rec.hmc_url.starts_with("/intenteco/")
                            && rec.epoch_viewport == "all"
                            && state
                                .try_borrow()
                                .ok()
                                .is_some_and(|w| w.scene.assets.iter().any(|a| a.id == rec.slug));
                        if is_merged_riparian
                            || (!rec.hmc_url.starts_with("/poiesis/")
                                && !rec.hmc_url.starts_with("/intenteco/"))
                        {
                            continue;
                        }
                        let mapped = place_zone_record_on_ground(rec);
                        let d = (mapped.translation[0] - cam_xz[0])
                            .hypot(mapped.translation[2] - cam_xz[1]);
                        let already_mounted = mounted_slugs.iter().any(|s| s == &rec.slug);
                        if d <= hmc_horizon_m || (already_mounted && d <= 245.0) {
                            let entry = by_slug
                                .entry(rec.slug.clone())
                                .or_insert_with(|| (rec.hmc_url.clone(), Vec::new()));
                            entry.1.push(mapped);
                        }
                    }

                    // Stow previously mounted slugs not in the active proximity/epoch set
                    // (never leave placements empty, which renders an identity copy at world origin).
                    if let Ok(mut w) = state.try_borrow_mut() {
                        for old_slug in &mounted_slugs {
                            if !by_slug.contains_key(old_slug) {
                                let asset_id = format!("cg-kit-{old_slug}");
                                if let Some(a) = w.scene.assets.iter_mut().find(|a| a.id == asset_id) {
                                    a.placements = vec![super::instances::Placement {
                                        id: format!("stowed-cg-{old_slug}"),
                                        translation: [0.0, -500.0, 0.0],
                                        rotation: [0.0, 0.0, 0.0, 1.0],
                                        scale: [0.001, 0.001, 0.001],
                                    }];
                                }
                            }
                        }
                    }

                    // Sort leaf .hmc kits nearest-first so immediate proximity mounts first
                    let mut ordered_kits: Vec<(f64, String, String, Vec<super::instances::Placement>)> =
                        by_slug
                            .into_iter()
                            .map(|(slug, (hmc_url, placements))| {
                                let min_d = placements
                                    .iter()
                                    .map(|p| {
                                        (p.translation[0] - cam_xz[0])
                                            .hypot(p.translation[2] - cam_xz[1])
                                    })
                                    .fold(f64::INFINITY, f64::min);
                                (min_d, slug, hmc_url, placements)
                            })
                            .collect();
                    ordered_kits
                        .sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

                    for (_dist, slug, hmc_url, placements) in ordered_kits {
                        let asset_id = format!("cg-kit-{slug}");
                        let was_cached = cached_hmc_package(&hmc_url).is_some();
                        if !mounted_slugs.iter().any(|s| s == &slug) {
                            mounted_slugs.push(slug.clone());
                        }
                        let _ = fetch_and_mount_hmc_entity(
                            "community-grounds-zone",
                            &asset_id,
                            &hmc_url,
                            placements,
                            [0.76, 0.72, 0.62, 1.0],
                            &state,
                            &host_slot,
                        )
                        .await;
                        if !was_cached {
                            sleep_zone_ms(55).await;
                        }
                    }
                    last_applied_epoch = cur_epoch.clone();
                    last_hmc_phase = Some(act.phase);
                    last_cam_anchor = cam_xz;
                    if let Some(win) = web_sys::window() {
                        let status_json = serde_json::json!({
                            "active": true,
                            "zone_url": zone_url,
                            "epoch": cur_epoch,
                            "mounted_count": mounted_slugs.len(),
                        })
                        .to_string();
                        if let Ok(js_val) = js_sys::JSON::parse(&status_json) {
                            let _ = js_sys::Reflect::set(
                                &win,
                                &wasm_bindgen::JsValue::from_str("__webizenHmcZoneState"),
                                &js_val,
                            );
                        }
                    }
                }
            }

            sleep_zone_ms(450).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_core_db::bundle::BundleWriter;

    fn build_sample_species_hmc() -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        let mut w = BundleWriter::new();
        let q42_bytes = b"Q42V\x04\x00\x00\x00taxon-graph".to_vec();
        let vibe_bytes = b"module acacia; pure fn sway() -> f64 { return 0.65; }".to_vec();
        let compact_10d = b"10d\0compact-mesh-payload".to_vec();
        let pbr_10d = vec![0xAB; 256];
        let huge_emf_header = b"Q42EMF64-huge-field-header".to_vec();
        let mut huge_emf = huge_emf_header.clone();
        huge_emf.resize(MAX_FULL_EMF_ENTRY_BYTES + 1024, 0x3C);

        w.add_file("inputs/taxon.q42", "q42", q42_bytes, None)
            .unwrap();
        w.add_file("logic/actuation.vibe", "vibe", vibe_bytes, None)
            .unwrap();
        w.add_file("outputs/acacia-pycnantha-pbr.10d", "10d", pbr_10d, None)
            .unwrap();
        w.add_file("outputs/acacia-pycnantha.10d", "10d", compact_10d, None)
            .unwrap();
        w.add_file(
            "outputs/acacia-pycnantha-field.emf",
            "emf",
            huge_emf,
            None,
        )
        .unwrap();
        (w.build().unwrap(), q42_bytes_ref(), huge_emf_header)
    }

    fn q42_bytes_ref() -> Vec<u8> {
        b"Q42V\x04\x00\x00\x00taxon-graph".to_vec()
    }

    #[test]
    fn qbdl_header_and_index_range_probe_decodes_and_verifies_sha256() {
        let (bundle, q42_expected, _) = build_sample_species_hmc();
        let header_slice = &bundle[..BUNDLE_HEADER_SIZE];
        let probe = parse_hmc_header_bytes(header_slice).expect("valid 64B header");
        assert_eq!(probe.version, 1);
        assert_eq!(probe.entry_count, 5);
        assert_eq!(probe.total_length, bundle.len() as u64);

        let idx_start = probe.index_offset as usize;
        let idx_end = idx_start + probe.index_length as usize;
        let (decoded_probe, entries) =
            decode_hmc_directory(header_slice, &bundle[idx_start..idx_end]).expect("index decode");
        assert_eq!(decoded_probe, probe);
        assert_eq!(entries.len(), 5);

        let q42_entry = entries
            .iter()
            .find(|e| e.key == "inputs/taxon.q42")
            .expect("taxon.q42");
        let q42_slice =
            &bundle[q42_entry.offset as usize..(q42_entry.offset + q42_entry.length) as usize];
        assert_eq!(q42_slice, q42_expected.as_slice());
        assert!(verify_ranged_entry_sha256(q42_entry, q42_slice).is_ok());

        let mut tampered = q42_slice.to_vec();
        tampered[0] ^= 0xFF;
        assert!(verify_ranged_entry_sha256(q42_entry, &tampered).is_err());
    }

    #[test]
    fn selective_plan_prefers_compact_10d_over_pbr_and_caps_huge_emf_to_256_bytes() {
        let (bundle, _, _) = build_sample_species_hmc();
        let probe = parse_hmc_header_bytes(&bundle[..BUNDLE_HEADER_SIZE]).unwrap();
        let idx_slice =
            &bundle[probe.index_offset as usize..(probe.index_offset + probe.index_length) as usize];
        let (_, entries) = decode_hmc_directory(&bundle[..BUNDLE_HEADER_SIZE], idx_slice).unwrap();

        let plan = plan_selective_hmc_fetches(&entries);
        let mesh_items: Vec<&SelectiveFetchItem> = plan
            .items
            .iter()
            .filter(|i| i.fetch_kind == SelectiveFetchKind::Primary10d)
            .collect();
        assert_eq!(mesh_items.len(), 1);
        assert_eq!(mesh_items[0].entry.key, "outputs/acacia-pycnantha.10d");

        let emf_item = plan
            .items
            .iter()
            .find(|i| i.entry.key == "outputs/acacia-pycnantha-field.emf")
            .expect("emf planned");
        assert_eq!(emf_item.fetch_kind, SelectiveFetchKind::EmfHeaderPrefix);
        assert!(!emf_item.verify_full_sha256);
        assert_eq!(
            emf_item.end_inclusive - emf_item.start + 1,
            EMF_HEADER_PREFIX_BYTES
        );

        // Fallback to -pbr.10d when no non-pbr .10d exists.
        let mut pbr_only = BundleWriter::new();
        pbr_only
            .add_file("outputs/only-pbr.10d", "10d", b"10d\0pbr".to_vec(), None)
            .unwrap();
        let pbr_bundle = pbr_only.build().unwrap();
        let p = parse_hmc_header_bytes(&pbr_bundle[..BUNDLE_HEADER_SIZE]).unwrap();
        let (_, pbr_entries) = decode_hmc_directory(
            &pbr_bundle[..BUNDLE_HEADER_SIZE],
            &pbr_bundle[p.index_offset as usize..(p.index_offset + p.index_length) as usize],
        )
        .unwrap();
        assert_eq!(
            select_primary_10d_entry(&pbr_entries).map(|e| e.key.as_str()),
            Some("outputs/only-pbr.10d")
        );
    }

    #[test]
    fn hmc_package_cache_roundtrips_and_evicts() {
        clear_hmc_package_cache();
        let pkg = LoadedHmcPackage {
            id: "powered-site-bay".into(),
            url: "/poiesis/community-powered-site-bay/dist/community-powered-site-bay.hmc".into(),
            total_bundle_bytes: 65_536,
            transferred_bytes: 12_288,
            q42_volumes: vec![("ontology/artefact.q42".into(), b"Q42V".to_vec())],
            vibe_scripts: vec![("logic/actuation.vibe".into(), "fn tick() -> i64 { 1 }".into())],
            primary_10d: Some(("outputs/powered-site-bay.10d".into(), b"10d\0".to_vec())),
            emf_headers_or_fields: Vec::new(),
        };
        cache_hmc_package(pkg.clone());
        assert_eq!(
            cached_hmc_package("/poiesis/community-powered-site-bay/dist/community-powered-site-bay.hmc"),
            Some(pkg)
        );
        clear_hmc_package_cache();
        assert!(cached_hmc_package("/poiesis/community-powered-site-bay/dist/community-powered-site-bay.hmc").is_none());
    }

    #[test]
    fn zone_manifest_parses_and_filters_by_epoch() {
        let mut idx: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
        let zone = "<https://webizen.au/zones/community-grounds>";
        idx.insert(
            (zone.into(), format!("<{RDF_TYPE_IRI}>")),
            vec![format!("<{OCS_NS}ZoneManifest>")],
        );
        idx.insert(
            (zone.into(), format!("<{OCS_NS}id>")),
            vec!["\"community-grounds\"".into()],
        );
        idx.insert(
            (zone.into(), format!("<{RDFS_LABEL_IRI}>")),
            vec!["\"Community Grounds\"".into()],
        );
        idx.insert(
            (zone.into(), format!("<{OCS_NS}hasEpoch>")),
            vec![
                "\"palaeo\"".into(),
                "\"pastoral\"".into(),
                "\"recent\"".into(),
                "\"present\"".into(),
                "\"nearFuture\"".into(),
            ],
        );

        let bay = "<https://webizen.au/zones/community-grounds/placement/bay-1>";
        idx.insert(
            (bay.into(), format!("<{RDF_TYPE_IRI}>")),
            vec![format!("<{OCS_NS}ZonePlacement>")],
        );
        idx.insert(
            (bay.into(), format!("<{OCS_NS}id>")),
            vec!["\"powered-site-bay-1\"".into()],
        );
        idx.insert(
            (bay.into(), format!("<{OCS_NS}slug>")),
            vec!["\"powered-site-bay\"".into()],
        );
        idx.insert(
            (bay.into(), format!("<{OCS_NS}hmcUrl>")),
            vec!["\"/poiesis/community-powered-site-bay/dist/community-powered-site-bay.hmc\"".into()],
        );
        idx.insert(
            (bay.into(), format!("<{OCS_NS}epochViewport>")),
            vec!["\"nearFuture\"".into()],
        );
        idx.insert(
            (bay.into(), format!("<{OCS_NS}x>")),
            vec!["\"332.5\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
        );
        idx.insert(
            (bay.into(), format!("<{OCS_NS}y>")),
            vec!["\"5.2\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
        );
        idx.insert(
            (bay.into(), format!("<{OCS_NS}z>")),
            vec!["\"54.0\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
        );
        idx.insert(
            (bay.into(), format!("<{OCS_NS}yawRad>")),
            vec!["\"1.5707963\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
        );
        idx.insert(
            (bay.into(), format!("<{OCS_NS}scale>")),
            vec!["\"1.0\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
        );
        idx.insert(
            (bay.into(), format!("<{OCS_NS}parentRackId>")),
            vec!["\"microgrid-rack-a\"".into()],
        );
        idx.insert(
            (bay.into(), format!("<{OCS_NS}bayIndex>")),
            vec!["\"1\"^^<http://www.w3.org/2001/XMLSchema#integer>".into()],
        );

        let tree = "<https://webizen.au/zones/community-grounds/placement/wattle-1>";
        idx.insert(
            (tree.into(), format!("<{OCS_NS}id>")),
            vec!["\"acacia-pycnantha-1\"".into()],
        );
        idx.insert(
            (tree.into(), format!("<{OCS_NS}slug>")),
            vec!["\"acacia-pycnantha\"".into()],
        );
        idx.insert(
            (tree.into(), format!("<{OCS_NS}hmcUrl>")),
            vec!["\"/intenteco/acacia-pycnantha/dist/acacia-pycnantha.hmc\"".into()],
        );
        idx.insert(
            (tree.into(), format!("<{OCS_NS}epochViewport>")),
            vec!["\"all\"".into()],
        );

        let qi = QuinIndex {
            index: idx,
            rows: 17,
        };
        let manifest = parse_zone_placements_from_quin_index(&qi);
        assert_eq!(manifest.id, "community-grounds");
        assert_eq!(manifest.epochs.len(), 5);
        assert_eq!(manifest.placements.len(), 2);

        let present = manifest.placements_for_epoch("present");
        assert_eq!(present.len(), 1);
        assert_eq!(present[0].id, "acacia-pycnantha-1");

        let palaeo = manifest.placements_for_epoch("palaeo");
        assert_eq!(palaeo.len(), 1);
        assert_eq!(palaeo[0].id, "acacia-pycnantha-1");

        let future = manifest.placements_for_epoch("nearFuture");
        assert_eq!(future.len(), 2);
        let bay_rec = future
            .iter()
            .find(|r| r.id == "powered-site-bay-1")
            .expect("bay in nearFuture");
        assert_eq!(bay_rec.parent_rack_id.as_deref(), Some("microgrid-rack-a"));
        assert_eq!(bay_rec.bay_index, Some(1));
        assert!((bay_rec.position[0] - 332.5).abs() < 1e-6);

        let runtime_p = placement_from_zone_record(bay_rec);
        assert_eq!(runtime_p.id, "powered-site-bay-1");
        assert!((runtime_p.translation[0] - 332.5).abs() < 1e-6);
    }

    #[test]
    fn construct_directory_parses_zones_and_kits() {
        let mut idx: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
        let dir = "<https://webizen.au/construct/directory>";
        idx.insert(
            (dir.into(), format!("<{RDF_TYPE_IRI}>")),
            vec![format!("<{OCS_NS}ConstructDirectory>")],
        );

        let item = "<https://webizen.au/construct/zone/community-grounds>";
        idx.insert(
            (item.into(), format!("<{RDF_TYPE_IRI}>")),
            vec![format!("<{OCS_NS}ConstructZone>")],
        );
        idx.insert(
            (item.into(), format!("<{OCS_NS}id>")),
            vec!["\"community-grounds\"".into()],
        );
        idx.insert(
            (item.into(), format!("<{OCS_NS}title>")),
            vec!["\"Cotter Community Grounds\"".into()],
        );
        idx.insert(
            (item.into(), format!("<{OCS_NS}hmcUrl>")),
            vec!["\"/poiesis/community-grounds-kit/dist/zones/community-grounds.hmc\"".into()],
        );
        idx.insert(
            (item.into(), format!("<{OCS_NS}hasEpoch>")),
            vec!["\"present\"".into(), "\"nearFuture\"".into()],
        );

        let qi = QuinIndex {
            index: idx,
            rows: 6,
        };
        let parsed = parse_construct_directory(&qi);
        assert_eq!(parsed.directory_uri, "https://webizen.au/construct/directory");
        assert_eq!(parsed.entries.len(), 1);
        assert_eq!(parsed.entries[0].id, "community-grounds");
        assert_eq!(
            parsed.entries[0].hmc_url.as_deref(),
            Some("/poiesis/community-grounds-kit/dist/zones/community-grounds.hmc")
        );
        assert_eq!(parsed.entries[0].epochs, vec!["present", "nearFuture"]);
    }
}
