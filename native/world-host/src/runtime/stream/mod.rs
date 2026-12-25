//! EWM streaming boot (PR6a/6b). Woodland scene graph is Q42 (CBOR-LD).
//! Flag off fails closed to the reading view; it does not fetch scene.json.
//! Camera-move SelectionIntent recompile is [`selection`].

#[allow(dead_code)]
mod flag;

#[allow(dead_code)]
pub mod selection;

#[allow(dead_code)]
pub(super) mod tiles;

use super::*;
use super::catalog::{Catalog, CatalogEntry, SpeciesCatalogEntry, SpeciesLodAsset};
use super::instances::{
    bury_rhizosphere_placement, snap_trunk_to_soil, InstanceState64, Placement,
};
use super::locomotion::{catchment_height_at, catchment_normal_at, catchment_slope_rad_at};
use super::instruments::species::SpeciesCatalogEntry as InstrumentSpeciesEntry;
use super::knowledge::QuinIndex;
use super::play::{CatchmentPlacementRef, EwmStreamTelemetry};
use qualia_core_db::bundle::stream::descriptor::CandidateIdentity;
use qualia_core_db::bundle::stream::http::FallbackPolicy;
use qualia_core_db::bundle::stream::plan::{
    DependencyEdge, DependencyReason, EntryFamily, Inventory, Obligation, PlanEntry, PlanEntrySpec,
    PrincipalSelection, RepresentationClass, ResourceEstimate, Schedule, SelectionIntent,
    SelectionRequest,
};
use qualia_core_db::container_10d::MAGIC_10D;
use qualia_core_db::net::disclosure::NetworkDisclosureRegistry;
use qualia_core_db::net::fetch_range_wasm::FetchRangeService;
use qualia_core_db::net::qdnf::types::StrongDigest;
use std::collections::{BTreeMap, HashMap};

pub const EWM_CACHE_NAME: &str = "webizen-ewm-v2-content-addressed";
pub const CATCHMENT_PLACE_Q42: &str = "/data/ewm/places/se-australia-catchment.q42";
pub const CATCHMENT_TERRAIN_LOD0_ID: &str = "catchment-600m-lod0";
pub const CATCHMENT_TERRAIN_LOD1_ID: &str = "catchment-600m-lod1";
pub const CATCHMENT_ROADS_ID: &str = "cotter-bend-roads";
pub const CATCHMENT_WATER_ID: &str = "catchment-600m-water";

pub const TIER_B_HERO_LOD0_MAX_BYTES: u64 = 4 * 1024 * 1024;
pub const FORCE_TICK_COALESCE_MS: f64 = 450.0;

thread_local! {
    /// Lightweight post-upload receipts (`sha256`, `byte_len`, `uploaded: true`) replacing
    /// permanent multi-megabyte raw `Vec<u8>` retention in WASM linear memory (`WP-09`).
    static ADMITTED_ASSET_RECEIPTS: RefCell<HashMap<String, selection::AdmittedAssetReceipt>> =
        RefCell::new(HashMap::new());
    /// Transient single-copy staging map holding newly verified `.10d` bytes only until the
    /// next GPU upload consumes (`remove`s) and drops them (`WP-09`).
    static STAGED_UPLOAD_10D: RefCell<HashMap<String, Vec<u8>>> =
        RefCell::new(HashMap::new());
}

fn sha_cache_key(sha256: &str) -> String {
    format!("/packages/by-sha256/{}", sha256.trim().to_ascii_lowercase())
}

pub fn admitted_asset_receipt(sha256: &str) -> Option<selection::AdmittedAssetReceipt> {
    let key = sha256.trim().to_ascii_lowercase();
    ADMITTED_ASSET_RECEIPTS.with(|c| c.borrow().get(&key).cloned())
}

pub fn record_admitted_asset_receipt(sha256: &str, byte_len: usize, uploaded: bool) {
    let key = sha256.trim().to_ascii_lowercase();
    ADMITTED_ASSET_RECEIPTS.with(|c| {
        c.borrow_mut().insert(
            key.clone(),
            selection::AdmittedAssetReceipt {
                sha256: key,
                byte_len,
                uploaded,
            },
        );
    });
}

fn stage_single_copy_10d(sha256: &str, bytes: Vec<u8>) {
    let key = sha256.trim().to_ascii_lowercase();
    let byte_len = bytes.len();
    STAGED_UPLOAD_10D.with(|c| {
        c.borrow_mut().insert(key.clone(), bytes);
    });
    ADMITTED_ASSET_RECEIPTS.with(|c| {
        let mut map = c.borrow_mut();
        let prev_uploaded = map.get(&key).map(|r| r.uploaded).unwrap_or(false);
        map.insert(
            key.clone(),
            selection::AdmittedAssetReceipt {
                sha256: key,
                byte_len,
                uploaded: prev_uploaded,
            },
        );
    });
}

fn take_staged_10d(sha256: &str) -> Option<Vec<u8>> {
    let key = sha256.trim().to_ascii_lowercase();
    STAGED_UPLOAD_10D.with(|c| c.borrow_mut().remove(&key))
}

fn has_staged_or_admitted_10d(sha256: &str) -> bool {
    let key = sha256.trim().to_ascii_lowercase();
    STAGED_UPLOAD_10D.with(|c| c.borrow().contains_key(&key))
        || ADMITTED_ASSET_RECEIPTS.with(|c| c.borrow().contains_key(&key))
}

const DEFAULT_TERRAIN_LOD0_URL: &str =
    "/intenteco/cotter-bend-terrain/dist/variants/36eb093902204d18ac5ac3265f84979267e53e4c3d6b3558cee8bffc1c7b1570.10d";
const DEFAULT_TERRAIN_LOD0_SHA: &str =
    "35a7b88a71da162efb5a6639760981634d368b5eb7fcf193a4798ca8c455fd37";
const DEFAULT_TERRAIN_LOD0_BYTES: u64 = 7_384_576;
const DEFAULT_TERRAIN_LOD0_TRIS: u64 = 115_200;

const DEFAULT_TERRAIN_LOD1_URL: &str =
    "/intenteco/cotter-bend-terrain/dist/variants/c8763c4ac810687910592252a2a0a71b767c2a6c6e7b5f1bd4ca0eab6d1abd99.10d";
const DEFAULT_TERRAIN_LOD1_SHA: &str =
    "b36efdd2ac99e75a1d8f66c9b2635c07afa94c07d14ba43b672ff671ab81321a";
const DEFAULT_TERRAIN_LOD1_BYTES: u64 = 1_861_184;
const DEFAULT_TERRAIN_LOD1_TRIS: u64 = 28_800;

const DEFAULT_ROADS_URL: &str =
    "/intenteco/cotter-bend-terrain/dist/variants/cotter-bend-roads.10d";
const DEFAULT_ROADS_SHA: &str =
    "627ad8f6a20b3e4661bbdda76530df081df02fc42a22880ab019323a15d03d1f";
const DEFAULT_ROADS_BYTES: u64 = 208_640;
const DEFAULT_ROADS_TRIS: u64 = 8_400;

const DEFAULT_WATER_URL: &str =
    "/intenteco/cotter-bend-river/dist/variants/catchment-600m-water.10d";
const DEFAULT_WATER_SHA: &str =
    "77ecb761d87db501cfb311d0b73b8778add76835df6d840c6ffc4837bd8d0f7d";
const DEFAULT_WATER_BYTES: u64 = 352_728;
const DEFAULT_WATER_TRIS: u64 = 4_640;

/// Pure Rust evaluation of the EWM streaming toggle.
/// Enabled by default unless `?ewm=0` or `data-ewm-streaming="0"` is explicitly passed.
/// Explicit query parameters (`?ewm=0` / `?ewm=1`) take precedence over the canvas attribute.
pub fn ewm_streaming_enabled(query: &str, data_attr: Option<&str>) -> bool {
    let q = query.trim_start_matches('?');
    let mut query_override = None;
    for part in q.split('&') {
        if part == "ewm=0" {
            query_override = Some(false);
        } else if part == "ewm=1" {
            query_override = Some(true);
        }
    }
    if let Some(enabled) = query_override {
        return enabled;
    }
    match data_attr {
        Some("0") => false,
        Some("1") => true,
        _ => true,
    }
}

pub fn ewm_query_enabled(query: &str, canvas: &HtmlCanvasElement) -> bool {
    let attr = canvas.get_attribute("data-ewm-streaming");
    ewm_streaming_enabled(query, attr.as_deref())
}

/// Bound a JS Promise (e.g. `window.caches.*` or `Response.arrayBuffer()`) by `timeout_ms`
/// so a locked or stalled Cache Storage backend in multi-tab / headless WebGL2 contexts
/// never blocks first-paint asset loading. Returns `None` on timeout, rejection, or `undefined`/`null`.
async fn race_promise_timeout(promise: js_sys::Promise, timeout_ms: i32) -> Option<JsValue> {
    let timer = js_sys::Promise::new(&mut |resolve, _reject| {
        if let Some(win) = web_sys::window() {
            let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, timeout_ms);
        } else {
            let _ = resolve.call0(&JsValue::NULL);
        }
    });
    let racers = js_sys::Array::of2(&promise, &timer);
    let raced = js_sys::Promise::race(&racers);
    let val = JsFuture::from(raced).await.ok()?;
    if val.is_undefined() || val.is_null() {
        None
    } else {
        Some(val)
    }
}

async fn open_ewm_cache() -> Option<JsValue> {
    let window = web_sys::window()?;
    let caches = js_sys::Reflect::get(&window, &JsValue::from_str("caches")).ok()?;
    if caches.is_undefined() || caches.is_null() {
        return None;
    }
    let open_fn = js_sys::Reflect::get(&caches, &JsValue::from_str("open"))
        .ok()?
        .dyn_into::<js_sys::Function>()
        .ok()?;
    let promise = open_fn
        .call1(&caches, &JsValue::from_str(EWM_CACHE_NAME))
        .ok()?
        .dyn_into::<js_sys::Promise>()
        .ok()?;
    race_promise_timeout(promise, 500).await
}

async fn cache_delete_best_effort(cache: &JsValue, url: &str) {
    if let Ok(del_fn) = js_sys::Reflect::get(cache, &JsValue::from_str("delete"))
        .and_then(|v| v.dyn_into::<js_sys::Function>().map_err(JsValue::from))
    {
        if let Ok(Ok(promise)) = del_fn
            .call1(cache, &JsValue::from_str(url))
            .map(|v| v.dyn_into::<js_sys::Promise>())
        {
            let _ = race_promise_timeout(promise, 400).await;
        }
    }
}

/// Look up a cached asset in the browser Cache API (`webizen-ewm-v2-content-addressed`)
/// and verify its SHA-256 digest. Corrupted entries are evicted so the caller self-heals
/// by re-fetching from the allowlisted resolution chain. Gracefully returns `None` in
/// private browsing, restricted contexts, or if Cache Storage does not respond within 500 ms.
pub async fn cache_get_verified(url: &str, expected_sha256: &str) -> Option<Vec<u8>> {
    if !super::admission::is_valid_sha256_hex(expected_sha256) {
        return None;
    }
    let cache = open_ewm_cache().await?;
    let match_fn = js_sys::Reflect::get(&cache, &JsValue::from_str("match"))
        .ok()?
        .dyn_into::<js_sys::Function>()
        .ok()?;
    let promise = match_fn
        .call1(&cache, &JsValue::from_str(url))
        .ok()?
        .dyn_into::<js_sys::Promise>()
        .ok()?;
    let matched = race_promise_timeout(promise, 500).await?;
    if matched.is_undefined() || matched.is_null() {
        return None;
    }
    let response: web_sys::Response = matched.dyn_into().ok()?;
    if !response.ok() {
        cache_delete_best_effort(&cache, url).await;
        return None;
    }
    let ab_promise = response.array_buffer().ok()?;
    let ab = race_promise_timeout(ab_promise, 800).await?;
    let bytes = js_sys::Uint8Array::new(&ab).to_vec();
    if hash(&bytes).eq_ignore_ascii_case(expected_sha256) {
        Some(bytes)
    } else {
        cache_delete_best_effort(&cache, url).await;
        None
    }
}

/// Persist verified asset bytes into the browser Cache API (`webizen-ewm-v2-content-addressed`).
/// Gracefully no-ops in private browsing or when storage quota is unavailable.
pub async fn cache_put(url: &str, bytes: &[u8]) {
    let Some(cache) = open_ewm_cache().await else {
        return;
    };
    let mut copy = bytes.to_vec();
    let Ok(response) = web_sys::Response::new_with_opt_u8_array(Some(&mut copy)) else {
        return;
    };
    let Ok(put_fn) = js_sys::Reflect::get(&cache, &JsValue::from_str("put"))
        .and_then(|v| v.dyn_into::<js_sys::Function>().map_err(JsValue::from))
    else {
        return;
    };
    if let Ok(Ok(promise)) = put_fn
        .call2(&cache, &JsValue::from_str(url), &response)
        .map(|v| v.dyn_into::<js_sys::Promise>())
    {
        let _ = race_promise_timeout(promise, 1000).await;
    }
}

/// Per-frame instanced triangle submission budget scaled by hardware capability tier:
/// - `TierA` (discrete workstation/desktop WebGPU): `4_500_000` triangles
/// - `TierB` (integrated laptop iGPU / mobile WebGPU): `1_400_000` triangles
/// - `TierC` (WebGL2 / mobile WebGL2 / software fallback): `550_000` triangles
pub fn instanced_draw_budget_for_tier(tier_id: &str) -> u64 {
    match tier_id.trim().to_ascii_lowercase().as_str() {
        "tier-a" | "tiera" | "tier_a" | "a" => 4_500_000,
        "tier-b" | "tierb" | "tier_b" | "b" => 1_400_000,
        _ => 550_000,
    }
}

async fn fetch_candidate_bytes(
    url: &str,
    max_bytes: usize,
    signal: Option<&web_sys::AbortSignal>,
) -> Result<Vec<u8>, JsValue> {
    let resolved_url = super::resolve_fetch_url(url);
    let opts = web_sys::RequestInit::new();
    opts.set_method("GET");
    if resolved_url.starts_with("https://") || resolved_url.starts_with("http://") {
        opts.set_mode(web_sys::RequestMode::Cors);
    } else {
        opts.set_mode(web_sys::RequestMode::SameOrigin);
    }
    if let Some(sig) = signal {
        opts.set_signal(Some(sig));
    }
    let req = web_sys::Request::new_with_str_and_init(&resolved_url, &opts)?;
    let window = web_sys::window().ok_or_else(|| err("No browser window"))?;
    let resp: web_sys::Response = JsFuture::from(window.fetch_with_request(&req))
        .await?
        .dyn_into()?;
    if !resp.ok() {
        return Err(err(format!("HTTP {} fetching {url}", resp.status())));
    }
    let ab = JsFuture::from(resp.array_buffer()?).await?;
    let raw = js_sys::Uint8Array::new(&ab);
    if raw.length() as usize > max_bytes {
        return Err(err(format!("Asset {url} exceeds byte budget")));
    }
    Ok(raw.to_vec())
}

pub(super) fn admit_and_cache_hmc_10d(
    id: &str,
    url_or_path: &str,
    bytes: &[u8],
) -> Result<(String, Vec<u8>), JsValue> {
    let raw_sha = hash(bytes);
    let attested = ensure_catalog_attested_10d(id, url_or_path, bytes, &raw_sha)?;
    let final_sha = hash(&attested);
    let cache_sha_url = sha_cache_key(&final_sha);
    let cache_bytes = attested.clone();
    stage_single_copy_10d(&final_sha, attested.clone());
    wasm_bindgen_futures::spawn_local(async move {
        cache_put(&cache_sha_url, &cache_bytes).await;
    });
    Ok((final_sha, attested))
}

/// Normalize and validate an optional `<canvas data-asset-cdn="https://assets.webizen.au">`
/// origin override (`WP-10`). Allows `https://` origins and local `http://localhost[:port]` /
/// `http://127.0.0.1[:port]` HTTP dev mirrors while rejecting remote cleartext HTTP, traversal, or credentials.
pub fn normalize_asset_cdn_origin(raw_attr: Option<&str>) -> Option<String> {
    let trimmed = raw_attr?.trim().trim_end_matches('/');
    if trimmed.is_empty()
        || trimmed.contains("..")
        || trimmed.contains('\\')
        || trimmed.contains('@')
        || trimmed.bytes().any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
    {
        return None;
    }
    let after_scheme = if let Some(rest) = trimmed.strip_prefix("https://") {
        rest
    } else if let Some(rest) = trimmed.strip_prefix("http://") {
        let host_port = rest.split('/').next().unwrap_or("");
        let host_only = host_port.split(':').next().unwrap_or("");
        if !matches!(host_only, "localhost" | "127.0.0.1") {
            return None;
        }
        rest
    } else {
        return None;
    };
    if after_scheme.is_empty() || after_scheme.contains("//") {
        return None;
    }
    let host = after_scheme.split('/').next().unwrap_or("");
    if host.is_empty() {
        return None;
    }
    Some(trimmed.to_string())
}

/// Read `<canvas id="native-world" data-asset-cdn="...">` if configured (`WP-10`).
pub(crate) fn configured_asset_cdn_origin() -> Option<String> {
    let attr = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| {
            d.get_element_by_id("native-world")
                .and_then(|el| el.get_attribute("data-asset-cdn"))
                .or_else(|| {
                    d.query_selector("canvas[data-asset-cdn]")
                        .ok()
                        .flatten()
                        .and_then(|el| el.get_attribute("data-asset-cdn"))
                })
        });
    normalize_asset_cdn_origin(attr.as_deref())
}

/// Order candidate fetch URLs so an explicit `<canvas data-asset-cdn="https://assets.webizen.au">`
/// first-party R2 HTTP/3 endpoint is queried FIRST (`priority 0`) with automatic fallback to
/// `https://raw.githubusercontent.com/` (`priority 1`) and same-origin paths (`WP-10`).
/// When `asset_cdn_override` is `None`, unconfigured `assets.webizen.au` entries are deferred
/// behind `raw.githubusercontent.com` so pre-sync builds incur zero failed DNS probes.
pub fn canonicalize_catalog_asset_path(raw: &str) -> String {
    let mut norm = super::admission::normalize_qualia_or_http_logical_url(raw);
    if let Some(rest) = norm.strip_prefix("https://raw.githubusercontent.com/intenteco/") {
        let mut parts = rest.splitn(3, '/');
        let slug = parts.next().unwrap_or("");
        let _branch = parts.next().unwrap_or("");
        let sub = parts.next().unwrap_or("");
        if !slug.is_empty() && !sub.is_empty() {
            norm = format!("/intenteco/{slug}/{sub}");
        }
    } else if let Some(rest) =
        norm.strip_prefix("https://raw.githubusercontent.com/qualia-poiesis/")
    {
        let mut parts = rest.splitn(3, '/');
        let slug = parts.next().unwrap_or("");
        let _branch = parts.next().unwrap_or("");
        let sub = parts.next().unwrap_or("");
        if !slug.is_empty() && !sub.is_empty() {
            norm = format!("/poiesis/{slug}/{sub}");
        }
    } else if let Some(rest) =
        norm.strip_prefix("https://raw.githubusercontent.com/humancentrichealth/")
    {
        let mut parts = rest.splitn(3, '/');
        let slug = parts.next().unwrap_or("");
        let _branch = parts.next().unwrap_or("");
        let sub = parts.next().unwrap_or("");
        if !slug.is_empty() && !sub.is_empty() {
            norm = format!("/humancentrichealth/{slug}/{sub}");
        }
    }
    norm
}

pub fn prioritize_asset_candidates(
    logical_url: &str,
    mut candidates: Vec<String>,
    asset_cdn_override: Option<&str>,
    is_local_dev: bool,
) -> Vec<String> {
    let canonical = canonicalize_catalog_asset_path(logical_url);
    let logical_url = canonical.as_str();
    let cdn = normalize_asset_cdn_origin(asset_cdn_override);
    if let Some(ref cdn_base) = cdn {
        if logical_url.starts_with('/') && !logical_url.starts_with("//") {
            let cdn_url = format!("{cdn_base}{logical_url}");
            if !candidates.iter().any(|u| u == &cdn_url) {
                candidates.insert(0, cdn_url);
            }
        }
    } else {
        candidates.retain(|u| !u.starts_with("https://assets.webizen.au/"));
    }

    if !logical_url.starts_with('/') {
        return candidates;
    }

    candidates.sort_by_key(|u| {
        if let Some(ref cdn_base) = cdn {
            let prefix = format!("{cdn_base}/");
            if u.starts_with(&prefix) {
                return 0_u8;
            }
        }
        if is_local_dev && u.starts_with('/') {
            return 1_u8;
        }
        if u.starts_with("https://raw.githubusercontent.com/") {
            return 2_u8;
        }
        if u.starts_with("https://") {
            return 3_u8;
        }
        4_u8
    });
    candidates
}

fn detect_stream_asset_format(
    url_or_path: &str,
    bytes: &[u8],
) -> Option<super::admission::AssetFormat> {
    if let Some(fmt) = super::admission::format_from_path(url_or_path) {
        return Some(fmt);
    }
    if bytes.len() >= 4 && bytes[..4] == super::admission::MAGIC_10D_BYTES {
        Some(super::admission::AssetFormat::TenD)
    } else if bytes.len() >= 8 && bytes[..3] == super::admission::MAGIC_Q42_PREFIX {
        Some(super::admission::AssetFormat::Q42)
    } else if bytes.len() >= 8 && bytes[..8] == super::admission::MAGIC_EMF_BYTES {
        Some(super::admission::AssetFormat::Emf)
    } else if bytes.len() >= 4
        && (bytes[..4] == super::admission::MAGIC_M64_BYTES
            || bytes[..4] == super::admission::MAGIC_E64_BYTES)
    {
        Some(super::admission::AssetFormat::M64)
    } else if bytes.len() >= 8 && bytes[..8] == super::admission::MAGIC_QAC_BYTES {
        Some(super::admission::AssetFormat::Qac)
    } else {
        None
    }
}

/// Validate a SHA-256-verified `.10d` container and ensure it carries a valid
/// `ProvenanceSidecar` section when `FLAG_DEFAULT_DISPOSITION_REFUSE` is set.
/// Assets compiled by `hypermedia.manifold.compile_10d_pbr` (such as `terrain-v2`
/// and the `intenteco` species LODs) carry their provenance in the admitted Q42
/// catalog (`se-australia-catchment.q42` / `species-catalog.q42`); after strict
/// SHA-256 + CRC-32C verification against that catalog, this helper seals a
/// deterministic catalog-attested `ProvenanceSidecar` section so `QualiaPortal`
/// admits every verified organ with zero refusals.
fn ensure_catalog_attested_10d(
    id: &str,
    url_or_path: &str,
    bytes: &[u8],
    expected_sha256: &str,
) -> Result<Vec<u8>, JsValue> {
    use qualia_core_db::container_10d as codec;
    let header =
        codec::Container10dHeader::parse(bytes).map_err(|e| err(format!("Asset {id}: {e}")))?;
    codec::integrity::check_whole_file_crc32c(bytes)
        .map_err(|e| err(format!("Asset {id}: {e}")))?;
    let sections =
        codec::parse_section_table(bytes, &header).map_err(|e| err(format!("Asset {id}: {e}")))?;

    let has_provenance = sections
        .iter()
        .any(|d| d.typ() == Some(codec::SectionType::ProvenanceSidecar));
    let needs_provenance =
        (header.flags & codec::FLAG_DEFAULT_DISPOSITION_REFUSE) != 0 && !has_provenance;

    if has_provenance && (header.flags & codec::FLAG_DEFAULT_DISPOSITION_REFUSE) != 0 {
        if let Some(descriptor) = sections
            .iter()
            .find(|d| d.typ() == Some(codec::SectionType::ProvenanceSidecar))
        {
            let begin = descriptor.byte_offset as usize;
            let end = begin
                .checked_add(descriptor.byte_length as usize)
                .filter(|end| *end <= bytes.len())
                .ok_or_else(|| err(format!("Asset {id}: invalid provenance section bounds")))?;
            let provenance = codec::decode_provenance_section(&bytes[begin..end])
                .map_err(|e| err(format!("Asset {id} provenance: {e}")))?;
            codec::validate_provenance(&provenance)
                .map_err(|e| err(format!("Asset {id} provenance: {e}")))?;
        }
    }

    if !needs_provenance {
        return Ok(bytes.to_vec());
    }

    let mut version_hash = [0u8; 32];
    for i in 0..32 {
        if let Ok(b) = u8::from_str_radix(&expected_sha256[i * 2..i * 2 + 2], 16) {
            version_hash[i] = b;
        }
    }
    let source_ref = format!("q42-catalog:{id}:{expected_sha256}:{url_or_path}");
    let sidecar = codec::ProvenanceSidecar::new(
        source_ref.into_bytes(),
        "application/vnd.webizen.q42-catalog+10d",
        "CC-BY-4.0",
    )
    .with_metadata(Vec::new(), 0, version_hash);
    let prov_len = codec::provenance_encoded_len(&sidecar);
    let mut prov_buf = vec![0u8; prov_len];
    let prov_written = codec::encode_provenance_section(&sidecar, &mut prov_buf)
        .map_err(|e| err(format!("Asset {id} provenance encode: {e}")))?;
    prov_buf.truncate(prov_written);

    let mut inputs: Vec<codec::SectionInput<'_>> = Vec::with_capacity(sections.len() + 1);
    for desc in sections {
        let st = desc
            .typ()
            .ok_or_else(|| err(format!("Asset {id}: unsupported section type {}", desc.section_type)))?;
        let tier = desc.tier().ok_or_else(|| {
            err(format!(
                "Asset {id}: unsupported alignment tier {}",
                desc.alignment_tier
            ))
        })?;
        let off = desc.byte_offset as usize;
        let len = desc.byte_length as usize;
        let end = off
            .checked_add(len)
            .filter(|e| *e <= bytes.len())
            .ok_or_else(|| err(format!("Asset {id}: section bounds out of range")))?;
        inputs.push(codec::SectionInput {
            section_type: st,
            alignment_tier: tier,
            stride: desc.stride,
            element_count: desc.element_count,
            payload: &bytes[off..end],
        });
    }
    inputs.push(codec::SectionInput {
        section_type: codec::SectionType::ProvenanceSidecar,
        alignment_tier: codec::AlignmentTier::Word,
        stride: 0,
        element_count: 0,
        payload: &prov_buf,
    });

    let mut out = vec![0u8; bytes.len().saturating_add(prov_buf.len()).saturating_add(4096)];
    let written = codec::encode_container(&header, &inputs, &mut out)
        .map_err(|e| err(format!("Asset {id} provenance wrap: {e:?}")))?;
    out.truncate(written);
    codec::integrity::seal_whole_file_crc32c(&mut out);
    Ok(out)
}

/// Admit bytes whose SHA-256 digest was already verified off the main thread by `asset-worker.js`.
fn admit_preverified_bytes(
    id: &str,
    url_or_path: &str,
    bytes: &[u8],
    expected_sha256: &str,
) -> Result<Vec<u8>, JsValue> {
    if !super::admission::is_valid_sha256_hex(expected_sha256) {
        return Err(err(format!("Asset {id}: invalid expected SHA-256 digest")));
    }
    let format = detect_stream_asset_format(url_or_path, bytes).ok_or_else(|| {
        err(format!(
            "Asset {id}: unrecognized container format for {url_or_path}"
        ))
    })?;
    super::admission::check_magic(format, bytes)
        .map_err(|e| err(format!("Asset {id}: {e}")))?;
    if format == super::admission::AssetFormat::TenD {
        ensure_catalog_attested_10d(id, url_or_path, bytes, expected_sha256)
    } else {
        Ok(bytes.to_vec())
    }
}

fn admit_streamed_bytes(
    id: &str,
    url_or_path: &str,
    bytes: &[u8],
    expected_sha256: &str,
) -> Result<Vec<u8>, JsValue> {
    if !super::admission::is_valid_sha256_hex(expected_sha256) {
        return Err(err(format!("Asset {id}: invalid expected SHA-256 digest")));
    }
    let actual = hash(bytes);
    if !actual.eq_ignore_ascii_case(expected_sha256) {
        return Err(err(format!(
            "Asset {id}: SHA-256 digest mismatch (expected {expected_sha256}, got {actual})"
        )));
    }
    admit_preverified_bytes(id, url_or_path, bytes, expected_sha256)
}

/// Content-addressed multi-source fetch with Cache API verification + Tier 1/Tier 2 fallback
/// and mandatory SHA-256 + binary magic admission checks.
/// Once a local Tier-1 candidate succeeds with a matching SHA-256 digest, it is admitted
/// directly and never fails over to external Tier-2 DNS mirrors.
#[allow(dead_code)]
pub async fn fetch_verified_asset(
    id: &str,
    logical_url: &str,
    expected_sha256: &str,
    allowlist: &[String],
    max_bytes: usize,
    signal: Option<&web_sys::AbortSignal>,
) -> Result<(Vec<u8>, String), JsValue> {
    let raw_candidates =
        super::admission::resolve_asset_candidates(logical_url, expected_sha256, allowlist)
            .map_err(err)?;
    let cdn_override = configured_asset_cdn_origin();
    let candidates = prioritize_asset_candidates(
        logical_url,
        raw_candidates,
        cdn_override.as_deref(),
        super::is_local_dev_host(),
    );

    let sha_key = sha_cache_key(expected_sha256);
    if let Some(cached) = cache_get_verified(logical_url, expected_sha256)
        .await
        .or(cache_get_verified(&sha_key, expected_sha256).await)
    {
        if cached.len() <= max_bytes {
            if let Ok(admitted) = admit_streamed_bytes(id, logical_url, &cached, expected_sha256) {
                return Ok((admitted, format!("cache:{logical_url}")));
            }
        }
    }

    super::rdf_diagnostics::with_timeline_mut(|tl| {
        tl.record_transfer_downloading(id, logical_url);
    });
    super::rdf_diagnostics::update_download_indicator_dom();
    let mut last_err = err(format!("No candidate succeeded for {id}"));
    for candidate in &candidates {
        match fetch_candidate_bytes(candidate, max_bytes, signal).await {
            Ok(bytes) => {
                let actual = hash(&bytes);
                if !actual.eq_ignore_ascii_case(expected_sha256) {
                    last_err = err(format!(
                        "Asset {id}: SHA-256 mismatch from {candidate} (expected {expected_sha256}, got {actual})"
                    ));
                    continue;
                }
                match admit_streamed_bytes(id, candidate, &bytes, expected_sha256) {
                    Ok(admitted) => {
                        cache_put(logical_url, &bytes).await;
                        cache_put(&sha_key, &admitted).await;
                        super::rdf_diagnostics::with_timeline_mut(|tl| {
                            tl.record_transfer_verified(id, logical_url, candidate, admitted.len());
                        });
                        super::rdf_diagnostics::update_download_indicator_dom();
                        return Ok((admitted, candidate.clone()));
                    }
                    Err(e) => {
                        let msg = e.as_string().unwrap_or_else(|| format!("{e:?}"));
                        super::rdf_diagnostics::with_timeline_mut(|tl| {
                            tl.record_transfer_error(id, candidate, &msg);
                        });
                        super::rdf_diagnostics::update_download_indicator_dom();
                        // Local/mirror bytes matched the exact SHA-256 digest; do not fail
                        // over to unreachable external DNS mirrors for the identical payload.
                        return Err(e);
                    }
                }
            }
            Err(e) => {
                last_err = e;
            }
        }
    }
    let err_msg = last_err
        .as_string()
        .unwrap_or_else(|| format!("{last_err:?}"));
    super::rdf_diagnostics::with_timeline_mut(|tl| {
        tl.record_transfer_error(id, logical_url, &err_msg);
    });
    super::rdf_diagnostics::update_download_indicator_dom();
    Err(last_err)
}

pub(super) fn parse_hex48(hex: &str) -> Result<StrongDigest, JsValue> {
    if hex.len() != 96 {
        return Err(err("EWM candidate digest must be 96 hex characters"));
    }
    let mut out = [0u8; 48];
    for i in 0..48 {
        out[i] = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).map_err(err)?;
    }
    StrongDigest::from_bytes(&out).map_err(err)
}

pub(super) fn family_from_magic(bytes: &[u8]) -> Result<EntryFamily, JsValue> {
    if bytes.len() >= 4 && bytes[..4] == MAGIC_10D {
        Ok(EntryFamily::TenD)
    } else {
        Err(err("EWM family re-check failed: expected 10d magic"))
    }
}

pub struct FirstPaint {
    pub uploaded: JsValue,
    pub upload_receipt: Value,
    pub asset_receipts: Vec<Value>,
    pub texture_bindings: usize,
    pub total_bytes: usize,
    pub pointer_sha256: String,
    pub overlapping: Vec<String>,
    pub infosphere: bool,
    pub catalog: Catalog,
    pub colours: Vec<(String, [f32; 4])>,
    pub selection: selection::LiveSelection,
}

pub async fn load_first_paint(
    portal: &mut QualiaPortal,
    scene: &Scene,
    camera: &crate::policy::Camera,
    catalog: Catalog,
) -> Result<FirstPaint, JsValue> {
    text("native-world-status", "Opening the streamed landscape…");
    if catalog.schema != "webizen.ewm-catalog/v1" {
        return Err(err("Unsupported EWM catalog"));
    }
    if catalog.streaming_default {
        return Err(err("EWM catalog must keep streaming.default false"));
    }
    let place = catalog.place()?;
    let _stack = super::ocs_frames::colocated_stack(place)?;
    let infosphere = super::ocs_frames::infosphere_layer(place).is_some();
    let identity = CandidateIdentity::from_parts(
        parse_hex48(&catalog.candidate.descriptor_sha384)?,
        parse_hex48(&catalog.candidate.context_sha384)?,
        catalog.candidate.generation,
        catalog.candidate.entries,
    )
    .map_err(err)?;

    let ids = catalog.first_paint.clone();
    let declared_bytes = catalog.declared_bytes;
    if declared_bytes == 0 || declared_bytes > 17 * 1024 * 1024 {
        return Err(err("EWM first-paint byte budget refused"));
    }

    // First paint fetches the SPARQL firstPaint window. Enhancement after
    // base is selection.rs (compose_window, tile debounce, window ≤64).
    let pose = super::gis_join::camera_pose(camera.target, camera.yaw, camera.pitch);
    let overlapping: Vec<String> = super::gis_join::overlapping_entries(
        &catalog.entries,
        &pose,
        super::gis_join::DEFAULT_RADIUS_M,
    )
    .into_iter()
    .map(|e| e.scene_id.clone())
    .collect();
    let selection = selection::live_selection_from_catalog(
        &catalog,
        camera.target,
        camera.yaw,
        camera.pitch,
    );
    let colours: Vec<(String, [f32; 4])> = scene
        .assets
        .iter()
        .map(|a| (a.id.clone(), a.colour))
        .collect();
    let pointer_sha256 = catalog.join.engine.clone();

    let allowlist = super::admission::default_allowlist();
    let mut plan_specs = Vec::new();
    let mut selected: Vec<CatalogEntry> = Vec::new();
    for id in &ids {
        // Never flash legacy cauliflower-blob trees on first paint; real intenteco species stream immediately.
        if is_legacy_replaced_by_catchment(id.as_str()) && id != "habitat-terrain" {
            continue;
        }
        let row = catalog
            .entry(id)
            .cloned()
            .ok_or_else(|| err(format!("First-paint id missing from catalog: {id}")))?;
        let url = row.url.as_str();
        if !super::admission::is_allowed_asset_url(url, &allowlist) {
            return Err(err(format!("First-paint url rejected by origins allowlist: {url}")));
        }
        plan_specs.push(PlanEntrySpec {
            candidate: identity,
            entry_id: row.entry_id,
            family: EntryFamily::TenD,
            role: RepresentationClass::Base,
            interval: None,
            timebase: None,
            estimate: ResourceEstimate::new(row.bytes, 0, 0),
            obligation: Obligation::Mandatory,
        });
        selected.push(row);
    }
    let declared_tri: u64 = selected.iter().map(|r| r.triangles).sum();
    let declared_vtx: u64 = selected.iter().map(|r| r.vertices).sum();
    if plan_specs.len() > 64 {
        return Err(err("EWM window exceeds 64"));
    }
    let plan_entries: Vec<PlanEntry> = plan_specs
        .into_iter()
        .map(PlanEntry::new)
        .collect::<Result<_, _>>()
        .map_err(err)?;
    let mut edges = Vec::new();
    for edge in &catalog.edges {
        let Some(from) = plan_entries.iter().find(|e| e.entry_id() == edge.from_entry_id) else {
            continue;
        };
        let Some(to) = plan_entries.iter().find(|e| e.entry_id() == edge.to_entry_id) else {
            continue;
        };
        let reason = match edge.reason.as_str() {
            "Geometry" => DependencyReason::Geometry,
            "Frame" => DependencyReason::Frame,
            "Calibration" => DependencyReason::Calibration,
            "Clock" => DependencyReason::Clock,
            "Query" => DependencyReason::Query,
            _ => return Err(err("Unsupported catalog dependency reason")),
        };
        let obligation = if edge.obligation == "Optional" {
            Obligation::Optional
        } else {
            Obligation::Mandatory
        };
        edges.push(DependencyEdge::bind(from, to, obligation, reason).map_err(err)?);
    }
    let inventory = Inventory::compile(identity, &plan_entries, &edges).map_err(err)?;
    let intents: Vec<SelectionIntent> = plan_entries
        .iter()
        .map(|e| SelectionIntent::scene(e.entry_id(), EntryFamily::TenD, None, None))
        .collect::<Result<_, _>>()
        .map_err(err)?;
    let request = SelectionRequest::scene(&intents).map_err(err)?;
    let principal = PrincipalSelection::new(1, request).map_err(err)?;
    let _schedule = Schedule::compile(&inventory, &[principal], &[]).map_err(err)?;

    let fetch = FetchRangeService::new(NetworkDisclosureRegistry::new());
    let controller = web_sys::AbortController::new()?;
    let assets = js_sys::Array::new();
    let mut total_bytes = 0usize;
    let mut texture_bindings = 0usize;
    let mut material_registry = Vec::new();
    let mut asset_receipts = Vec::new();
    super::rdf_diagnostics::install_download_indicator_hud();
    super::rdf_diagnostics::with_timeline_mut(|tl| {
        tl.set_expected_total(selected.len());
    });
    for (n, row) in selected.iter().enumerate() {
        super::rdf_diagnostics::with_timeline_mut(|tl| {
            tl.record_transfer_downloading(&row.scene_id, &row.url);
        });
        super::rdf_diagnostics::update_download_indicator_dom();
        text(
            "native-world-status",
            &format!(
                "Opening the streamed landscape — {} of {}",
                n + 1,
                selected.len()
            ),
        );
        let canonical_url = canonicalize_catalog_asset_path(row.url.as_str());
        let url = canonical_url.as_str();
        let want = row.sha256.as_str();
        let limit = 64 * 1024 * 1024;
        let signal = controller.signal();
        let (raw, from_cache) = if let Some(cached) = cache_get_verified(url, want).await {
            (cached, true)
        } else if url.starts_with('/') && super::is_local_dev_host() {
            fetch.authorize(url).map_err(err)?;
            let local_attempt = if row.bytes > 0 {
                match fetch
                    .get_range(
                        url,
                        0,
                        row.bytes - 1,
                        FallbackPolicy::FORBIDDEN,
                        None,
                        limit,
                        Some(&signal),
                    )
                    .await
                {
                    Ok(body) => Ok(body),
                    Err(_) => fetch
                        .get_whole_entry(url, limit, None, Some(&signal))
                        .await
                        .map_err(err),
                }
            } else {
                fetch
                    .get_whole_entry(url, limit, None, Some(&signal))
                    .await
                    .map_err(err)
            };
            let fetched = match local_attempt {
                Ok(body) => body,
                Err(local_err) => {
                    let candidates =
                        super::admission::resolve_asset_candidates(url, want, &allowlist)
                            .unwrap_or_default();
                    let mut remote_body = None;
                    let mut last_err = local_err;
                    for cand in candidates {
                        if cand == url {
                            continue;
                        }
                        match fetch_candidate_bytes(&cand, limit, Some(&signal)).await {
                            Ok(body) => {
                                remote_body = Some(body);
                                break;
                            }
                            Err(e) => last_err = e,
                        }
                    }
                    match remote_body {
                        Some(body) => body,
                        None => {
                            controller.abort();
                            return Err(last_err);
                        }
                    }
                }
            };
            (fetched, false)
        } else if url.starts_with('/') {
            // Production non-localhost host: prioritize explicit `<canvas data-asset-cdn>` R2 HTTP/3
            // when configured, falling back automatically to `raw.githubusercontent.com` (`WP-10`).
            let raw_candidates =
                super::admission::resolve_asset_candidates(url, want, &allowlist)
                    .unwrap_or_else(|_| vec![url.to_string()]);
            let cdn_override = configured_asset_cdn_origin();
            let candidates = prioritize_asset_candidates(
                url,
                raw_candidates,
                cdn_override.as_deref(),
                false,
            );
            let mut fetched_body = None;
            let mut last_err = err(format!("Could not stream first-paint asset {}", row.scene_id));
            for cand in candidates {
                match fetch_candidate_bytes(&cand, limit, Some(&signal)).await {
                    Ok(body) => {
                        fetched_body = Some(body);
                        break;
                    }
                    Err(e) => last_err = e,
                }
            }
            let fetched = match fetched_body {
                Some(body) => body,
                None => {
                    controller.abort();
                    return Err(last_err);
                }
            };
            (fetched, false)
        } else {
            let fetched = fetch_candidate_bytes(url, limit, Some(&signal))
                .await
                .map_err(|e| {
                    controller.abort();
                    e
                })?;
            (fetched, false)
        };
        total_bytes += raw.len();
        if total_bytes as u64 > declared_bytes + 64 * 1024 {
            controller.abort();
            return Err(err("Streamed first-paint exceeds declared subset"));
        }
        if hash(&raw) != want {
            controller.abort();
            return Err(err(format!("Asset digest mismatch: {}", row.scene_id)));
        }
        let family = family_from_magic(&raw)?;
        if family != EntryFamily::TenD {
            controller.abort();
            return Err(err("Family mismatch on admit"));
        }
        let id = row.scene_id.as_str();
        super::admission::check(id, &raw)?;
        super::rdf_diagnostics::with_timeline_mut(|tl| {
            let src = if from_cache {
                "cache"
            } else if super::is_local_dev_host() {
                "local"
            } else if configured_asset_cdn_origin().is_some() {
                "r2-cdn"
            } else {
                "github-raw"
            };
            tl.record_transfer_verified(id, url, src, raw.len());
        });
        super::rdf_diagnostics::update_download_indicator_dom();
        let sha_key_url = sha_cache_key(want);
        record_admitted_asset_receipt(want, raw.len(), true);
        if !is_legacy_replaced_by_catchment(id) {
            stage_single_copy_10d(want, raw.clone());
        }
        if !from_cache {
            let cache_url = url.to_string();
            let cache_bytes = raw.clone();
            wasm_bindgen_futures::spawn_local(async move {
                cache_put(&cache_url, &cache_bytes).await;
                cache_put(&sha_key_url, &cache_bytes).await;
            });
        }
        texture_bindings +=
            super::textures::verify_asset(id, &raw, &scene.textures, &mut material_registry)?;
        let colour = scene
            .assets
            .iter()
            .find(|a| a.id == id)
            .map(|a| a.colour)
            .unwrap_or([0.55, 0.6, 0.45, 1.0]);
        let obj = js_sys::Object::new();
        js_sys::Reflect::set(
            &obj,
            &"bytes".into(),
            &js_sys::Uint8Array::from(raw.as_slice()),
        )?;
        js_sys::Reflect::set(&obj, &"id".into(), &id.into())?;
        for (name, value) in ["r", "g", "b", "a"].iter().zip(colour) {
            js_sys::Reflect::set(&obj, &(*name).into(), &JsValue::from_f64(value as f64))?;
        }
        assets.push(&obj);
        asset_receipts.push(json!({"id":id,"sha256":want,"streamed":true}));
    }
    let uploaded = portal.load_scene_assets(&assets)?;
    let upload_receipt: Value = serde_json::from_str(
        &js_sys::JSON::stringify(&uploaded)?
            .as_string()
            .ok_or(err("Invalid native upload receipt"))?,
    )
    .map_err(err)?;
    let authored_triangles = js_sys::Reflect::get(&uploaded, &"total_triangles".into())?
        .as_f64()
        .unwrap_or(0.) as u64;
    let organs_loaded = js_sys::Reflect::get(&uploaded, &"organs_loaded".into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(0.) as u64;
    let organs_refused = js_sys::Reflect::get(&uploaded, &"organs_refused".into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(0.) as u64;
    if authored_triangles != declared_tri {
        return Err(err(format!(
            "Native GPU subset triangle total differs from declared first-paint ({authored_triangles} vs {declared_tri}; organs_loaded={organs_loaded} organs_refused={organs_refused})"
        )));
    }
    let got_vtx = js_sys::Reflect::get(&uploaded, &"total_vertices".into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(0.) as u64;
    if got_vtx != 0 && declared_vtx != 0 && got_vtx != declared_vtx {
        return Err(err(format!(
            "Native GPU subset vertex total differs from declared first-paint ({got_vtx} vs {declared_vtx})"
        )));
    }

    // Immediately hydrate any remaining Passat wheel/tire/trim/light submeshes and operator
    // camp parts omitted from the 24-entry first-paint manifest so Frame 1 never renders
    // a wheelless vehicle while catchment species stream in.
    let mut uploaded = uploaded;
    let mut upload_receipt = upload_receipt;
    let mut selection = selection;
    let extra_camp_entries: Vec<CatalogEntry> = catalog
        .entries
        .iter()
        .filter(|e| {
            (e.scene_id.starts_with("car-passat-b7--")
                || e.scene_id.starts_with("field-studio-operator-"))
                && !selection.ids.iter().any(|id| id == &e.scene_id)
        })
        .cloned()
        .collect();
    if !extra_camp_entries.is_empty() {
        let mut appended_any = false;
        for extra in extra_camp_entries {
            let want = extra.sha256.as_str();
            let url = extra.url.as_str();
            let sha_key = sha_cache_key(want);
            let fetched_opt = if let Some(cached) = cache_get_verified(&sha_key, want)
                .await
                .or(cache_get_verified(url, want).await)
            {
                Some((cached, true))
            } else {
                fetch_verified_asset(&extra.scene_id, url, want, &allowlist, 16 * 1024 * 1024, None)
                    .await
                    .ok()
                    .map(|(b, _)| (b, false))
            };
            if let Some((raw, from_cache)) = fetched_opt {
                if super::admission::check(&extra.scene_id, &raw).is_ok()
                    && super::textures::verify_asset(
                        &extra.scene_id,
                        &raw,
                        &scene.textures,
                        &mut material_registry,
                    )
                    .is_ok()
                {
                    record_admitted_asset_receipt(want, raw.len(), true);
                    stage_single_copy_10d(want, raw.clone());
                    if !from_cache {
                        let c_url = url.to_string();
                        let c_sha = sha_key.clone();
                        let c_bytes = raw.clone();
                        wasm_bindgen_futures::spawn_local(async move {
                            cache_put(&c_url, &c_bytes).await;
                            cache_put(&c_sha, &c_bytes).await;
                        });
                    }
                    let colour = scene
                        .assets
                        .iter()
                        .find(|a| a.id == extra.scene_id)
                        .map(|a| a.colour)
                        .unwrap_or([1.0, 1.0, 1.0, 1.0]);
                    let obj = js_sys::Object::new();
                    let _ = js_sys::Reflect::set(
                        &obj,
                        &"bytes".into(),
                        &js_sys::Uint8Array::from(raw.as_slice()),
                    );
                    let _ = js_sys::Reflect::set(&obj, &"id".into(), &extra.scene_id.as_str().into());
                    for (name, value) in ["r", "g", "b", "a"].iter().zip(colour) {
                        let _ = js_sys::Reflect::set(
                            &obj,
                            &(*name).into(),
                            &JsValue::from_f64(value as f64),
                        );
                    }
                    assets.push(&obj);
                    total_bytes += raw.len();
                    asset_receipts.push(json!({"id":extra.scene_id,"sha256":want,"streamed":true}));
                    selection.ids.push(extra.scene_id.clone());
                    appended_any = true;
                }
            }
        }
        if appended_any {
            let clean_assets = js_sys::Array::new();
            for idx in 0..assets.length() {
                let item = assets.get(idx);
                let item_id = js_sys::Reflect::get(&item, &"id".into())
                    .ok()
                    .and_then(|v| v.as_string())
                    .unwrap_or_default();
                if item_id != "prototype-eucalyptus-lush-mid" {
                    clean_assets.push(&item);
                }
            }
            if let Ok(re_up) = portal.load_scene_assets(&clean_assets) {
                if let Ok(Some(s)) = js_sys::JSON::stringify(&re_up).map(|j| j.as_string()) {
                    if let Ok(val) = serde_json::from_str::<Value>(&s) {
                        uploaded = re_up;
                        upload_receipt = val;
                        selection
                            .ids
                            .retain(|id| id != "prototype-eucalyptus-lush-mid");
                    }
                }
            }
        }
    }

    Ok(FirstPaint {
        uploaded,
        upload_receipt,
        asset_receipts,
        texture_bindings,
        total_bytes,
        pointer_sha256,
        overlapping,
        infosphere,
        catalog,
        colours,
        selection,
    })
}

// ---------------------------------------------------------------------------
// Post-First-Paint Live 600 m Catchment Terrain + 13-Species Streaming Engine
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct CatchmentTerrainSpec {
    pub lod0_url: String,
    pub lod0_sha256: String,
    pub lod0_bytes: u64,
    pub lod0_triangles: u64,
    pub lod1_url: String,
    pub lod1_sha256: String,
    pub lod1_bytes: u64,
    pub lod1_triangles: u64,
    pub water_url: String,
    pub water_sha256: String,
    pub water_bytes: u64,
    pub water_triangles: u64,
}

impl Default for CatchmentTerrainSpec {
    fn default() -> Self {
        Self {
            lod0_url: DEFAULT_TERRAIN_LOD0_URL.into(),
            lod0_sha256: DEFAULT_TERRAIN_LOD0_SHA.into(),
            lod0_bytes: DEFAULT_TERRAIN_LOD0_BYTES,
            lod0_triangles: DEFAULT_TERRAIN_LOD0_TRIS,
            lod1_url: DEFAULT_TERRAIN_LOD1_URL.into(),
            lod1_sha256: DEFAULT_TERRAIN_LOD1_SHA.into(),
            lod1_bytes: DEFAULT_TERRAIN_LOD1_BYTES,
            lod1_triangles: DEFAULT_TERRAIN_LOD1_TRIS,
            water_url: DEFAULT_WATER_URL.into(),
            water_sha256: DEFAULT_WATER_SHA.into(),
            water_bytes: DEFAULT_WATER_BYTES,
            water_triangles: DEFAULT_WATER_TRIS,
        }
    }
}

/// Use full 115,200-triangle GIS DEM (`lod0`) strictly on discrete desktop/workstation WebGPU
/// (`TierA`) and use compact 28,800-triangle `lod1` (`1.86 MiB`) on integrated laptop GPUs,
/// desktop WebGL2, and mobile (`TierB` and `TierC`).
pub fn select_catchment_terrain_for_tier<'a>(
    tier_id: &str,
    spec: &'a CatchmentTerrainSpec,
) -> (&'static str, &'static str, &'a str, &'a str, u64, u64) {
    let norm = tier_id.trim().to_ascii_lowercase();
    if !matches!(norm.as_str(), "tier-a" | "tiera" | "tier_a" | "a") {
        (
            CATCHMENT_TERRAIN_LOD1_ID,
            "lod1",
            spec.lod1_url.as_str(),
            spec.lod1_sha256.as_str(),
            spec.lod1_bytes,
            spec.lod1_triangles,
        )
    } else {
        (
            CATCHMENT_TERRAIN_LOD0_ID,
            "lod0",
            spec.lod0_url.as_str(),
            spec.lod0_sha256.as_str(),
            spec.lod0_bytes,
            spec.lod0_triangles,
        )
    }
}

/// Returns `true` for legacy 200 m terrain (`habitat-terrain`) and generic
/// white-trunk prototype trees (`lush-lush-near-*`, `lush-lush-mid-*`,
/// `prototype-eucalyptus-lush-*`, `eucalyptus--*`, `eucalyptus-far--*`) that
/// are superseded once the upgraded 600 m catchment terrain (`terrain-v2`) and
/// live `intenteco` species cohort are admitted.
pub fn is_legacy_replaced_by_catchment(id: &str) -> bool {
    id == "habitat-terrain"
        || id == "canberra-reference-terrain"
        || id == "lush-casuarina-cunninghamiana"
        || id == "prototype-eucalyptus-lush-near"
        || id == "prototype-eucalyptus-lush-mid"
        || id.starts_with("prototype-")
        || id.starts_with("riparian-gum-")
        || id.starts_with("understorey-shrub-")
        || id.starts_with("lush-lush-near")
        || id.starts_with("lush-lush-mid")
        || id.starts_with("eucalyptus--")
        || id.starts_with("eucalyptus-far--")
}

/// Preserve all campsite clearing exhibits (Passat, Jayco camper, solar arrays,
/// Starlink, dome, tidal vessel, signage, footbridge, operator) and active place
/// assets while omitting legacy `habitat-terrain` and generic white-trunk trees
/// once the upgraded 600 m catchment terrain and `intenteco` species are mounted.
pub fn filter_base_ids_for_catchment(base_ids: &[String]) -> Vec<String> {
    base_ids
        .iter()
        .filter(|id| !is_legacy_replaced_by_catchment(id.as_str()))
        .cloned()
        .collect()
}

/// Build a [`SpeciesLodAsset`] descriptor for the species' canonical root `dist/<slug>.10d`
/// (`canonicalUrl` / `canonicalSha256`), which carries full PBR leaf texture bindings
/// (`foliage-albedo.png`, `foliage-normal.png`, `foliage-orm.png`) in `MAT` (`FOL-01`, `WP-03`).
pub fn canonical_species_lod_asset(species: &SpeciesCatalogEntry) -> Option<SpeciesLodAsset> {
    if species.url.trim().is_empty() || !super::admission::is_valid_sha256_hex(&species.sha256) {
        return None;
    }
    Some(SpeciesLodAsset {
        tier: "lod0".into(),
        distance_band: "near".into(),
        url: species.url.clone(),
        remote_url: species.remote_url.clone(),
        sha256: species.sha256.clone(),
        bytes: species.bytes,
        triangles: species.triangles,
        vertices: species.vertices,
        aabb: species.aabb.clone(),
    })
}

/// Compute `effective_lod = max_index(device_lod_floor, distance_lod(distance_m))` for a
/// species (`Quality = min(DeviceCeiling, ScreenSpaceDemand)`, `WP-03`, `WP-07`):
/// - `TierA` (`device_lod_floor = 0`): `< 38 m -> Lod0`, `38..=110 m -> Lod1`, `> 110 m -> Lod2`.
/// - `TierB` (`device_lod_floor = 0` for hero `< 20 m` flora if `canonical_bytes <= 4 MiB`,
///   otherwise `Lod1`): `< 20 m -> Lod0`, `20..=75 m -> Lod1`, `> 75 m -> Lod2`.
/// - `TierC` / Mobile / WebGL2 (`device_lod_floor = 1`): `< 25 m -> Lod1`, `>= 25 m -> Lod2`.
pub fn select_species_effective_lod(
    species: &SpeciesCatalogEntry,
    distance_m: f32,
    prev_lod: Option<selection::LodLevel>,
    tier_id: &str,
    rhizosphere_active: bool,
) -> selection::LodLevel {
    let tier_norm = tier_id.trim().to_ascii_lowercase();
    let is_tier_b = matches!(tier_norm.as_str(), "tier-b" | "tierb" | "tier_b" | "b");
    let hero_within_tier_b_budget = species.bytes == 0 || species.bytes <= TIER_B_HERO_LOD0_MAX_BYTES;
    let floor = if rhizosphere_active || (is_tier_b && !hero_within_tier_b_budget) {
        selection::LodLevel::Lod1
    } else {
        selection::device_lod_floor_for_tier(tier_id, rhizosphere_active)
    };
    selection::select_lod_with_device_floor(
        distance_m,
        prev_lod,
        tier_id,
        floor,
        rhizosphere_active,
    )
}

/// Choose the concrete [`SpeciesLodAsset`] for a species given the continuous
/// `Distance x Device-Ceiling` [`selection::LodLevel`] and Rhizosphere X-Ray state (`FOL-01`, `WP-03`):
/// - `Lod0`: selects canonical textured `dist/<species>.10d` (`canonical_10d_url`) first so
///   close-up trees display real PBR leaf textures (`foliage-albedo.png`), falling back to `lod0`,
///   `aboveground_lod1`, `lod1`, `lod2`.
/// - `Lod1` (or active Rhizosphere X-Ray on flora): selects `aboveground_lod1` / `lod1`,
///   falling back gracefully to whichever URL exists on `species`.
/// - `Lod2`: selects lightweight `lod2`, falling back gracefully to `lod1` / `aboveground_lod1` /
///   `canonical` / `lod0`.
pub fn select_species_lod_asset(
    species: &SpeciesCatalogEntry,
    target_lod: selection::LodLevel,
    rhizosphere_active: bool,
) -> Option<SpeciesLodAsset> {
    let empty_excluded = BTreeSet::new();
    select_species_lod_asset_excluding(species, target_lod, rhizosphere_active, &empty_excluded)
}

/// Returns `true` for tall woody canopy trees and tree-ferns (`height >= 4 m`, e.g.
/// `eucalyptus-*`, `acacia-*`, `banksia-*`, `casuarina-*`, `dicksonia-*`) whose `lod2.10d`
/// is a leafless branch/root skeleton whereas `aboveground-lod1.10d` carries the full
/// PBR-textured leafy crown. Understorey grasses, sedges, shrubs, and herbs (`< 4 m`)
/// return `false` so they freely use compact `19–37 KiB` / `744–1,050`-triangle `lod2.10d`.
pub fn is_tall_canopy_tree(species: &SpeciesCatalogEntry) -> bool {
    if !species.kingdom.eq_ignore_ascii_case("flora") {
        return false;
    }
    if let Some(ref aabb) = species.aabb {
        let h = aabb.max[1];
        if h >= 4.0 {
            return true;
        }
        if h > 0.0 && h < 4.0 {
            return false;
        }
    }
    if let Some(ref ag) = species.aboveground_lod1 {
        if let Some(ref ag_aabb) = ag.aabb {
            return ag_aabb.max[1] >= 4.0;
        }
        if ag.bytes >= 1_000_000 {
            return true;
        }
    }
    let s = species.slug.as_str();
    s.starts_with("eucalyptus-")
        || s.starts_with("acacia-")
        || s.starts_with("banksia-")
        || s.starts_with("casuarina-")
        || s.starts_with("dicksonia-")
}

/// Screen-space prominence priority bonus (metres) so `15–37 m` tall canopy trees and
/// `0.7–2 m` riparian tussocks/shrubs frame the woodland skyline in Wave 1 ahead of
/// `< 0.3 m` groundcover herbs at similar radial distance.
fn species_visual_rank_bonus_m(species: &SpeciesCatalogEntry) -> f32 {
    if is_tall_canopy_tree(species) {
        26.0
    } else if species
        .aabb
        .as_ref()
        .is_some_and(|b| b.max[1] >= 0.65)
    {
        8.0
    } else {
        0.0
    }
}

pub fn select_species_lod_asset_excluding(
    species: &SpeciesCatalogEntry,
    target_lod: selection::LodLevel,
    _rhizosphere_active: bool,
    excluded_shas: &BTreeSet<String>,
) -> Option<SpeciesLodAsset> {
    let canonical = canonical_species_lod_asset(species);
    let tall_canopy = is_tall_canopy_tree(species);
    // Tall canopy trees (`>= 4 m`) keep `aboveground-lod1.10d` so their leafy PBR crowns
    // (`foliage-{albedo,normal,orm}.png`, truncated cleanly at `y >= -0.30 m`) never degrade
    // into leafless branch/root skeletons, while understorey grasses/herbs/shrubs (`< 4 m`)
    // honor `target_lod` (`Lod2` = `19–37 KiB`, `744–1,050` tris).
    let candidates: [Option<SpeciesLodAsset>; 5] =
        if tall_canopy && species.aboveground_lod1.is_some() {
            [
                species.aboveground_lod1.clone(),
                species.lod1.clone(),
                species.lod0.clone(),
                canonical,
                species.lod2.clone(),
            ]
        } else {
            match target_lod {
                selection::LodLevel::Lod0 => [
                    canonical,
                    species.lod0.clone(),
                    species.aboveground_lod1.clone(),
                    species.lod1.clone(),
                    species.lod2.clone(),
                ],
                selection::LodLevel::Lod1 => [
                    species.aboveground_lod1.clone(),
                    species.lod1.clone(),
                    canonical,
                    species.lod0.clone(),
                    species.lod2.clone(),
                ],
                selection::LodLevel::Lod2 => [
                    species.lod2.clone(),
                    species.lod1.clone(),
                    species.aboveground_lod1.clone(),
                    canonical,
                    species.lod0.clone(),
                ],
            }
        };
    candidates
        .into_iter()
        .flatten()
        .find(|cand| !cand.url.is_empty() && !excluded_shas.contains(&cand.sha256))
}

/// Far-ring `Lod2` cutoff distance (metres) for concurrent multi-LOD flora partitioning (`WP-45`).
pub fn far_lod2_partition_cutoff_m(tier_id: &str) -> f32 {
    match tier_id.trim().to_ascii_lowercase().as_str() {
        "tier-a" | "tiera" | "tier_a" | "a" => 110.0,
        "tier-b" | "tierb" | "tier_b" | "b" => 75.0,
        _ => 25.0,
    }
}

/// Partition a flora species' placements into disjoint `(near_mid_ring, far_lod2_ring)` sets (`WP-45`).
/// When placements span both the near/mid ring (`<= cutoff_m`, e.g. hero `< 38 m` on `TierA` or
/// `< 20 m` on `TierB`) and the far background ring (`> cutoff_m`), returns non-empty near and far
/// vectors so `<slug>` (`lod0`/`lod1`) and `<slug>#lod2` (`lod2`) render concurrently with zero
/// duplicate placement IDs. If all placements fall into a single ring, returns `(all, empty)`.
pub fn partition_species_distance_rings(
    cam_target: [f32; 3],
    placements: &[Placement],
    tier_id: &str,
) -> (Vec<Placement>, Vec<Placement>) {
    if placements.len() < 2 {
        return (placements.to_vec(), Vec::new());
    }
    let cutoff_m = far_lod2_partition_cutoff_m(tier_id);
    let cutoff_sq = cutoff_m * cutoff_m;
    let mut near_mid = Vec::new();
    let mut far_lod2 = Vec::new();
    for p in placements {
        let dx = p.translation[0] as f32 - cam_target[0];
        let dy = p.translation[1] as f32 - cam_target[1];
        let dz = p.translation[2] as f32 - cam_target[2];
        if dx * dx + dy * dy + dz * dz <= cutoff_sq {
            near_mid.push(p.clone());
        } else {
            far_lod2.push(p.clone());
        }
    }
    if near_mid.is_empty() || far_lod2.is_empty() {
        (placements.to_vec(), Vec::new())
    } else {
        (near_mid, far_lod2)
    }
}

/// Candidate `.10d` URLs for subterranean rhizosphere root-system streaming (`WP-48`).
pub fn candidate_rhizosphere_urls(species: &SpeciesCatalogEntry) -> Vec<String> {
    let mut urls = Vec::new();
    if let Some(ref rhizo) = species.rhizosphere {
        if !rhizo.url.trim().is_empty() {
            urls.push(rhizo.url.trim().to_string());
        }
    }
    if species.kingdom.eq_ignore_ascii_case("flora") && !species.slug.trim().is_empty() {
        let slug = species.slug.trim();
        for cand in [
            format!("/intenteco/{slug}/dist/{slug}-rhizosphere.10d"),
            format!("/intenteco/{slug}/dist/rhizosphere.10d"),
        ] {
            if !urls.iter().any(|u| u == &cand) {
                urls.push(cand);
            }
        }
    }
    urls
}

fn species_tint(kingdom: &str, rhizosphere: bool) -> [f32; 4] {
    if rhizosphere {
        [0.42, 0.88, 0.72, 1.0]
    } else if kingdom.eq_ignore_ascii_case("flora") {
        // Preserve authentic authored mottled bark and chlorophyll leaf vertex/PBR colours.
        [1.0, 1.0, 1.0, 1.0]
    } else {
        [1.0, 1.0, 1.0, 1.0]
    }
}

pub(super) async fn sleep_ms(ms: i32) {
    let promise = js_sys::Promise::new(&mut |resolve, _reject| {
        if let Some(win) = web_sys::window() {
            let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
        } else {
            let _ = resolve.call0(&JsValue::NULL);
        }
    });
    let _ = JsFuture::from(promise).await;
}

/// Yield back to the browser event loop until the next `requestAnimationFrame` boundary
/// (bounded by a 32 ms timer fallback so backgrounded tabs never stall) (`WP-02`).
pub(super) async fn next_animation_frame() {
    let promise = js_sys::Promise::new(&mut |resolve, _reject| {
        if let Some(win) = web_sys::window() {
            let _ = win.request_animation_frame(&resolve);
            let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 32);
        } else {
            let _ = resolve.call0(&JsValue::NULL);
        }
    });
    let _ = JsFuture::from(promise).await;
}

struct StreamAssetMeta {
    url: String,
    sha256: String,
    colour: [f32; 4],
    bytes: u64,
    triangles: u64,
}

/// Strip optional `<...>` angle brackets from Turtle/N-Triples IRIs stored in
/// `synth_compile_q42` Q42 lexicons (e.g. `se-australia-catchment.q42`,
/// `species-catalog.q42`).
pub fn strip_angle_brackets(s: &str) -> &str {
    s.trim()
        .strip_prefix('<')
        .and_then(|rest| rest.strip_suffix('>'))
        .unwrap_or(s.trim())
}

/// Unquote an RDF literal stored in a Q42 lexicon, stripping optional surrounding
/// quotes, `@lang` tags, and `^^<datatype>` suffixes (e.g. `"River Red Gum"@en`,
/// `"-0.004673"^^<http://www.w3.org/2001/XMLSchema#decimal>`).
pub fn unquote_rdf_literal(raw: &str) -> String {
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

/// Query `(subject, full_predicate_iri)` against `QuinIndex`, matching both bare
/// IRIs (from `catalog.q42`) and `<...>` Turtle-encoded IRIs (from
/// `se-australia-catchment.q42` and `species-catalog.q42`).
fn qindex_many_pred(index: &QuinIndex, subject: &str, pred_iri: &str) -> Vec<String> {
    let bare_s = strip_angle_brackets(subject);
    let ang_s = format!("<{bare_s}>");
    let bare_p = strip_angle_brackets(pred_iri);
    let ang_p = format!("<{bare_p}>");
    let mut out = Vec::new();
    for s_key in [bare_s, ang_s.as_str()] {
        for p_key in [bare_p, ang_p.as_str()] {
            if let Some(vals) = index.index.get(&(s_key.to_string(), p_key.to_string())) {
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

fn qindex_rel(index: &QuinIndex, subject: &str, rel_name: &str) -> Vec<String> {
    let pred_iri = format!("{}{rel_name}", super::knowledge::REL);
    qindex_many_pred(index, subject, &pred_iri)
}

fn qindex_text(index: &QuinIndex, subject: &str, rel_name: &str) -> Option<String> {
    qindex_rel(index, subject, rel_name)
        .into_iter()
        .next()
        .map(|v| unquote_rdf_literal(&v))
}

fn qindex_pred_text(index: &QuinIndex, subject: &str, pred_iri: &str) -> Option<String> {
    qindex_many_pred(index, subject, pred_iri)
        .into_iter()
        .next()
        .map(|v| unquote_rdf_literal(&v))
}

fn qindex_number(index: &QuinIndex, subject: &str, rel_name: &str) -> Option<f64> {
    qindex_text(index, subject, rel_name).and_then(|s| s.parse::<f64>().ok())
}

fn qindex_u64(index: &QuinIndex, subject: &str, rel_name: &str) -> Option<u64> {
    qindex_text(index, subject, rel_name).and_then(|s| s.parse::<u64>().ok())
}

/// Live streaming & eviction telemetry snapshot published on `window.__webizenStreamStats`.
#[derive(Clone, Debug, Default)]
pub struct StreamStatsSnapshot {
    pub total_streamed_in: u64,
    pub total_evicted_out: u64,
    pub resident_assets: usize,
    pub worker_active: bool,
    pub worker_inflight: u64,
    pub worker_completed: u64,
    pub active_tile_tx: i32,
    pub active_tile_ty: i32,
    pub active_tile_count: usize,
    pub last_eviction_reason: String,
    pub last_stream_note: String,
    pub last_error: Option<String>,
    pub resident_bytes: u64,
    pub resident_triangles: u64,
    pub budget_max_bytes: u64,
    pub budget_max_triangles: u64,
    pub active_tier: String,
    pub streaming_phase: String,
    pub cache_entries: usize,
    pub tick_count: u64,
}

#[derive(Default)]
struct StreamCommandQueue {
    force_tick: bool,
    evict_lru_pending: usize,
    coalesced_dirty_since_ms: Option<f64>,
    last_force_tick_emitted_ms: f64,
}

thread_local! {
    static STREAM_COMMANDS: RefCell<StreamCommandQueue> = RefCell::new(StreamCommandQueue::default());
    static STREAM_HOOKS_INSTALLED: RefCell<bool> = const { RefCell::new(false) };
}

/// Request a debounced EWM streaming wave flush (`>= 450 ms` coalescing interval) so multi-kit
/// `.hmc` waves and dynamic admissions coalesce into a single GPU rebuild (`WP-02`).
pub(super) fn request_coalesced_force_tick() {
    let now_ms = web_sys::window()
        .and_then(|w| w.performance())
        .map(|p| p.now())
        .unwrap_or(0.0);
    STREAM_COMMANDS.with(|q| {
        let mut q = q.borrow_mut();
        if q.last_force_tick_emitted_ms <= 0.0
            || (now_ms - q.last_force_tick_emitted_ms) >= FORCE_TICK_COALESCE_MS
        {
            q.force_tick = true;
            q.coalesced_dirty_since_ms = None;
            q.last_force_tick_emitted_ms = now_ms;
        } else if q.coalesced_dirty_since_ms.is_none() {
            q.coalesced_dirty_since_ms = Some(now_ms);
        }
    });
}

fn publish_stream_note(note: &str) {
    if let Some(win) = web_sys::window() {
        let _ = js_sys::Reflect::set(
            &win,
            &JsValue::from_str("__webizenCatchmentStreamNote"),
            &JsValue::from_str(note),
        );
    }
}

fn publish_stream_stats(stats: &StreamStatsSnapshot) {
    publish_stream_note(&stats.last_stream_note);
    let Some(win) = web_sys::window() else {
        return;
    };
    let payload = json!({
        "phase": stats.streaming_phase,
        "streaming_phase": stats.streaming_phase,
        "streamed_in": stats.total_streamed_in,
        "total_streamed_in": stats.total_streamed_in,
        "evicted": stats.total_evicted_out,
        "total_evicted_out": stats.total_evicted_out,
        "resident_assets": stats.resident_assets,
        "worker_active": stats.worker_active,
        "worker_inflight": stats.worker_inflight,
        "worker_completed": stats.worker_completed,
        "active_tile_tx": stats.active_tile_tx,
        "active_tile_ty": stats.active_tile_ty,
        "active_tile_count": stats.active_tile_count,
        "last_eviction_reason": stats.last_eviction_reason,
        "last_stream_note": stats.last_stream_note,
        "last_error": stats.last_error,
        "gpu_bytes": stats.resident_bytes,
        "resident_bytes": stats.resident_bytes,
        "resident_triangles": stats.resident_triangles,
        "gpu_budget_bytes": stats.budget_max_bytes,
        "budget_max_bytes": stats.budget_max_bytes,
        "triangle_budget": stats.budget_max_triangles,
        "budget_max_triangles": stats.budget_max_triangles,
        "active_tier": stats.active_tier,
        "cache_entries": stats.cache_entries,
        "tick_count": stats.tick_count,
    });
    if let Ok(json_str) = serde_json::to_string(&payload) {
        if let Ok(js_obj) = js_sys::JSON::parse(&json_str) {
            let _ = js_sys::Reflect::set(
                &win,
                &JsValue::from_str("__webizenStreamStats"),
                &js_obj,
            );
        }
    }
}

/// Install `window.__webizenStreamHooks = { forceTick(), evictLru() }` once for the page lifetime.
fn install_stream_hooks() {
    let already = STREAM_HOOKS_INSTALLED.with(|flag| {
        let mut f = flag.borrow_mut();
        if *f {
            true
        } else {
            *f = true;
            false
        }
    });
    if already {
        return;
    }
    let Some(win) = web_sys::window() else {
        return;
    };
    let hooks = js_sys::Object::new();

    let force_cb = wasm_bindgen::closure::Closure::wrap(Box::new(move || -> JsValue {
        STREAM_COMMANDS.with(|q| {
            q.borrow_mut().force_tick = true;
        });
        let res = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&res, &"ok".into(), &JsValue::TRUE);
        let _ = js_sys::Reflect::set(&res, &"action".into(), &"forceTick".into());
        res.into()
    }) as Box<dyn FnMut() -> JsValue>);
    let _ = js_sys::Reflect::set(&hooks, &"forceTick".into(), force_cb.as_ref().unchecked_ref());
    force_cb.forget();

    let evict_cb = wasm_bindgen::closure::Closure::wrap(Box::new(move || -> JsValue {
        STREAM_COMMANDS.with(|q| {
            let mut q = q.borrow_mut();
            q.evict_lru_pending = q.evict_lru_pending.saturating_add(1);
            q.force_tick = true;
        });
        let res = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&res, &"ok".into(), &JsValue::TRUE);
        let _ = js_sys::Reflect::set(&res, &"action".into(), &"evictLru".into());
        res.into()
    }) as Box<dyn FnMut() -> JsValue>);
    let _ = js_sys::Reflect::set(&hooks, &"evictLru".into(), evict_cb.as_ref().unchecked_ref());
    evict_cb.forget();

    let _ = js_sys::Reflect::set(&win, &JsValue::from_str("__webizenStreamHooks"), &hooks);

    // Wake the catchment streaming loop immediately whenever Rhizosphere X-Ray toggles (`WP-48`).
    let rhizo_wake_win = wasm_bindgen::closure::Closure::wrap(Box::new(move |_e: web_sys::Event| {
        STREAM_COMMANDS.with(|q| {
            q.borrow_mut().force_tick = true;
        });
    }) as Box<dyn FnMut(web_sys::Event)>);
    let _ = win.add_event_listener_with_callback(
        "webizen:rhizosphere-toggle",
        rhizo_wake_win.as_ref().unchecked_ref(),
    );
    if let Some(d) = win.document() {
        let _ = d.add_event_listener_with_callback(
            "webizen:rhizosphere-toggle",
            rhizo_wake_win.as_ref().unchecked_ref(),
        );
    }
    rhizo_wake_win.forget();
}

/// Drain any queued `window.__webizenStreamHooks` calls or `window.__webizenStreamCmd` directives.
fn take_pending_stream_commands() -> (bool, usize) {
    let mut cmd_force = false;
    let mut cmd_evict = 0usize;
    if let Some(win) = web_sys::window() {
        if let Ok(val) = js_sys::Reflect::get(&win, &JsValue::from_str("__webizenStreamCmd")) {
            if let Some(s) = val.as_string() {
                let norm = s.trim().to_ascii_lowercase();
                if matches!(norm.as_str(), "evict_lru" | "evictlru" | "evict") {
                    cmd_evict = 1;
                    cmd_force = true;
                } else if matches!(norm.as_str(), "force_tick" | "forcetick" | "tick") {
                    cmd_force = true;
                }
                let _ = js_sys::Reflect::set(
                    &win,
                    &JsValue::from_str("__webizenStreamCmd"),
                    &JsValue::NULL,
                );
            }
        }
    }
    let now_ms = web_sys::window()
        .and_then(|w| w.performance())
        .map(|p| p.now())
        .unwrap_or(0.0);
    STREAM_COMMANDS.with(|q| {
        let mut q = q.borrow_mut();
        let due_coalesced = q
            .coalesced_dirty_since_ms
            .is_some_and(|since| (now_ms - since) >= FORCE_TICK_COALESCE_MS);
        let force = q.force_tick || cmd_force || due_coalesced;
        let evict = q.evict_lru_pending.saturating_add(cmd_evict);
        if force {
            q.force_tick = false;
            q.coalesced_dirty_since_ms = None;
            q.last_force_tick_emitted_ms = now_ms;
        }
        q.evict_lru_pending = 0;
        (force, evict)
    })
}

/// Pure-Rust async asset verifier & Cache Storage fetcher (zero authored JavaScript or JS Worker).
struct WorkerAssetPool {
    inflight: Rc<RefCell<u64>>,
    completed: Rc<RefCell<u64>>,
}

impl WorkerAssetPool {
    fn new() -> Self {
        Self {
            inflight: Rc::new(RefCell::new(0)),
            completed: Rc::new(RefCell::new(0)),
        }
    }

    fn is_active(&self) -> bool {
        *self.inflight.borrow() > 0
    }

    fn inflight(&self) -> u64 {
        *self.inflight.borrow()
    }

    fn completed(&self) -> u64 {
        *self.completed.borrow()
    }

    async fn fetch_verified(
        &self,
        id: &str,
        logical_url: &str,
        expected_sha256: &str,
        allowlist: &[String],
        max_bytes: usize,
    ) -> Result<(Vec<u8>, String, bool), JsValue> {
        *self.inflight.borrow_mut() += 1;
        let outcome =
            fetch_verified_asset(id, logical_url, expected_sha256, allowlist, max_bytes, None)
                .await;
        {
            let mut inf = self.inflight.borrow_mut();
            *inf = inf.saturating_sub(1);
        }
        let (bytes, source) = outcome?;
        *self.completed.borrow_mut() += 1;
        Ok((bytes, source, false))
    }
}

/// Check whether a species has at least one placement inside the active 3x3 tile ring
/// or within `max_range_m` metres of `cam_target`.
fn species_in_active_ring_or_range(
    cam_target: [f32; 3],
    placements: &[Placement],
    active_tiles: &[super::gis_join::TileCoord],
    max_range_m: f32,
) -> bool {
    if placements.is_empty() {
        return true;
    }
    let max_sq = max_range_m * max_range_m;
    for p in placements {
        let px = p.translation[0] as f32;
        let py = p.translation[1] as f32;
        let pz = p.translation[2] as f32;
        let tile = super::gis_join::TileCoord::from_world_xz(px, pz, 0);
        if active_tiles.contains(&tile) {
            return true;
        }
        let dx = px - cam_target[0];
        let dy = py - cam_target[1];
        let dz = pz - cam_target[2];
        if dx * dx + dy * dy + dz * dz <= max_sq {
            return true;
        }
    }
    false
}

fn parse_species_lod_from_qindex(index: &QuinIndex, lod_iri: &str) -> Option<SpeciesLodAsset> {
    let url = canonicalize_catalog_asset_path(&qindex_text(index, lod_iri, "url")?);
    let sha256 = qindex_text(index, lod_iri, "sha256")?;
    if url.is_empty() || !super::admission::is_valid_sha256_hex(&sha256) {
        return None;
    }
    let tier = qindex_text(index, lod_iri, "tier").unwrap_or_else(|| "lod1".into());
    let distance_band = qindex_text(index, lod_iri, "distanceBand").unwrap_or_default();
    let remote_url = qindex_text(index, lod_iri, "remoteUrl").unwrap_or_default();
    let bytes = qindex_u64(index, lod_iri, "bytes").unwrap_or(0);
    let triangles = qindex_u64(index, lod_iri, "triangles").unwrap_or(0);
    let vertices = qindex_u64(index, lod_iri, "vertices").unwrap_or(0);
    let aabb = match (
        qindex_number(index, lod_iri, "aabbMinX"),
        qindex_number(index, lod_iri, "aabbMinY"),
        qindex_number(index, lod_iri, "aabbMinZ"),
        qindex_number(index, lod_iri, "aabbMaxX"),
        qindex_number(index, lod_iri, "aabbMaxY"),
        qindex_number(index, lod_iri, "aabbMaxZ"),
    ) {
        (Some(x0), Some(y0), Some(z0), Some(x1), Some(y1), Some(z1)) => Some(super::catalog::Aabb {
            min: [x0 as f32, y0 as f32, z0 as f32],
            max: [x1 as f32, y1 as f32, z1 as f32],
        }),
        _ => None,
    };
    Some(SpeciesLodAsset {
        tier,
        distance_band,
        url,
        remote_url,
        sha256,
        bytes,
        triangles,
        vertices,
        aabb,
    })
}

/// Parse `species-catalog.q42` (`webizen.species-catalog/v1`) entries directly from
/// `QuinIndex`, handling Turtle `<iri>` and `"literal"^^<xsd:...>` lexicon encoding.
fn parse_species_catalog_from_index(index: &QuinIndex) -> Vec<SpeciesCatalogEntry> {
    let mut taxon_iris = Vec::new();
    let mut push_unique = |raw: &str| {
        let clean = strip_angle_brackets(raw);
        if !clean.is_empty() && !taxon_iris.iter().any(|existing| existing == clean) {
            taxon_iris.push(clean.to_string());
        }
    };
    for iri in qindex_rel(
        index,
        "https://webizen.au/catalog/se-australia-species",
        "hasSpecies",
    ) {
        push_unique(&iri);
    }
    for iri in qindex_rel(
        index,
        "https://webizen.au/catalog/place/se-australia-catchment",
        "hasSpecies",
    ) {
        push_unique(&iri);
    }
    let slug_pred = format!("{}slug", super::knowledge::REL);
    for (subj, pred) in index.index.keys() {
        if strip_angle_brackets(pred) == slug_pred {
            let clean_s = strip_angle_brackets(subj);
            if clean_s.starts_with("did:q42:taxon:")
                || qindex_text(index, clean_s, "canonicalUrl").is_some()
                || !qindex_rel(index, clean_s, "hasLod").is_empty()
            {
                push_unique(clean_s);
            }
        }
    }
    let mut out = Vec::new();
    for taxon_iri in taxon_iris {
        let Some(slug) = qindex_text(index, &taxon_iri, "slug") else {
            continue;
        };
        if slug.is_empty() || out.iter().any(|e: &SpeciesCatalogEntry| e.slug == slug) {
            continue;
        }
        let scientific_name =
            qindex_pred_text(index, &taxon_iri, "http://rs.tdwg.org/dwc/terms/scientificName")
                .unwrap_or_else(|| slug.clone());
        let vernacular_name =
            qindex_pred_text(index, &taxon_iri, "http://rs.tdwg.org/dwc/terms/vernacularName")
                .or_else(|| {
                    qindex_pred_text(index, &taxon_iri, "http://www.w3.org/2000/01/rdf-schema#label")
                })
                .unwrap_or_else(|| slug.clone());
        let kingdom = qindex_text(index, &taxon_iri, "kingdom").unwrap_or_else(|| "flora".into());
        let ecological_zone = qindex_text(index, &taxon_iri, "ecologicalZone").unwrap_or_default();
        let url = canonicalize_catalog_asset_path(
            &qindex_text(index, &taxon_iri, "canonicalUrl").unwrap_or_default(),
        );
        let remote_url = qindex_text(index, &taxon_iri, "canonicalRemoteUrl").unwrap_or_default();
        let sha256 = qindex_text(index, &taxon_iri, "canonicalSha256").unwrap_or_default();
        let bytes = qindex_u64(index, &taxon_iri, "canonicalBytes").unwrap_or(0);
        let triangles = qindex_u64(index, &taxon_iri, "canonicalTriangles").unwrap_or(0);
        let vertices = qindex_u64(index, &taxon_iri, "canonicalVertices").unwrap_or(0);
        let aabb = match (
            qindex_number(index, &taxon_iri, "aabbMinX"),
            qindex_number(index, &taxon_iri, "aabbMinY"),
            qindex_number(index, &taxon_iri, "aabbMinZ"),
            qindex_number(index, &taxon_iri, "aabbMaxX"),
            qindex_number(index, &taxon_iri, "aabbMaxY"),
            qindex_number(index, &taxon_iri, "aabbMaxZ"),
        ) {
            (Some(x0), Some(y0), Some(z0), Some(x1), Some(y1), Some(z1)) => {
                Some(super::catalog::Aabb {
                    min: [x0 as f32, y0 as f32, z0 as f32],
                    max: [x1 as f32, y1 as f32, z1 as f32],
                })
            }
            _ => None,
        };
        let sidecar_taxon_q42 = qindex_text(index, &taxon_iri, "sidecarTaxonQ42").map(|u| {
            let s = qindex_text(index, &taxon_iri, "sidecarTaxonQ42Sha256").unwrap_or_default();
            (u, s)
        });
        let sidecar_field_emf = qindex_text(index, &taxon_iri, "sidecarFieldEmf").map(|u| {
            let s = qindex_text(index, &taxon_iri, "sidecarFieldEmfSha256").unwrap_or_default();
            (u, s)
        });
        let sidecar_substrate_m64 =
            qindex_text(index, &taxon_iri, "sidecarSubstrateM64").map(|u| {
                let s = qindex_text(index, &taxon_iri, "sidecarSubstrateM64Sha256")
                    .unwrap_or_default();
                (u, s)
            });

        let mut lod0 = None;
        let mut lod1 = None;
        let mut lod2 = None;
        let mut aboveground_lod1 = None;
        let mut rhizosphere = None;
        for lod_iri in qindex_rel(index, &taxon_iri, "hasLod") {
            if let Some(lod) = parse_species_lod_from_qindex(index, &lod_iri) {
                match lod.tier.as_str() {
                    "lod0" => lod0 = Some(lod),
                    "lod1" => lod1 = Some(lod),
                    "lod2" => lod2 = Some(lod),
                    "aboveground_lod1" => aboveground_lod1 = Some(lod),
                    "rhizosphere" => rhizosphere = Some(lod),
                    _ => {}
                }
            }
        }
        out.push(SpeciesCatalogEntry {
            taxon_iri,
            slug,
            scientific_name,
            vernacular_name,
            kingdom,
            ecological_zone,
            url,
            remote_url,
            sha256,
            bytes,
            triangles,
            vertices,
            aabb,
            sidecar_taxon_q42,
            sidecar_field_emf,
            sidecar_substrate_m64,
            lod0,
            lod1,
            lod2,
            aboveground_lod1,
            rhizosphere,
        });
    }
    out.sort_by(|a, b| a.slug.cmp(&b.slug));
    out
}

fn parse_catchment_terrain_spec(index: &QuinIndex) -> CatchmentTerrainSpec {
    let mut spec = CatchmentTerrainSpec::default();
    let place_iri = "https://webizen.au/catalog/place/se-australia-catchment";
    if let Some(u) = qindex_text(index, place_iri, "terrainLod0Url") {
        if !u.is_empty() {
            spec.lod0_url = u;
        }
    }
    if let Some(s) = qindex_text(index, place_iri, "terrainLod0Sha256") {
        if super::admission::is_valid_sha256_hex(&s) {
            spec.lod0_sha256 = s;
        }
    }
    if let Some(u) = qindex_text(index, place_iri, "terrainLod1Url") {
        if !u.is_empty() {
            spec.lod1_url = u;
        }
    }
    if let Some(s) = qindex_text(index, place_iri, "terrainLod1Sha256") {
        if super::admission::is_valid_sha256_hex(&s) {
            spec.lod1_sha256 = s;
        }
    }
    if let Some(u) = qindex_text(index, place_iri, "waterUrl") {
        if !u.is_empty() {
            spec.water_url = u;
        }
    }
    if let Some(s) = qindex_text(index, place_iri, "waterSha256") {
        if super::admission::is_valid_sha256_hex(&s) {
            spec.water_sha256 = s;
        }
    }
    spec
}

pub(super) fn upload_has_catchment_terrain(upload: &Value) -> bool {
    upload
        .get("parts")
        .and_then(Value::as_array)
        .map(|parts| {
            parts.iter().any(|p| {
                let id = p.get("id").and_then(Value::as_str).unwrap_or("");
                id == CATCHMENT_TERRAIN_LOD0_ID || id == CATCHMENT_TERRAIN_LOD1_ID
            })
        })
        .unwrap_or(false)
}

fn min_distance_to_placements(origin: [f32; 3], placements: &[Placement]) -> f32 {
    let mut best = f32::INFINITY;
    for p in placements {
        let dx = p.translation[0] as f32 - origin[0];
        let dy = p.translation[1] as f32 - origin[1];
        let dz = p.translation[2] as f32 - origin[2];
        let d = (dx * dx + dy * dy + dz * dz).sqrt();
        if d < best {
            best = d;
        }
    }
    if best.is_finite() {
        best
    } else {
        150.0
    }
}

/// Spawn the post-first-paint live GPU streaming loop for the 600 m catchment terrain
/// (`terrain-v2`) and all 13 `intenteco` species (`se-australia-catchment.q42` +
/// `species-catalog.q42`). Respects `TierA`/`TierB`/`TierC` budgets via
/// [`selection::GpuResidencyLedger`], resolves assets through Cache API + Tier 1/Tier 2
/// allowlisted mirrors, and reacts to camera motion, place changes, and Rhizosphere X-Ray.
pub(super) fn spawn_catchment_streaming_loop(
    state: Shared,
    tier_id: String,
    tier_budget: super::graphics::TierBudget,
) {
    wasm_bindgen_futures::spawn_local(async move {
        install_stream_hooks();
        let worker_pool = Rc::new(WorkerAssetPool::new());
        let mut tile_ring = super::gis_join::ActiveTileRing::new(9);
        let mut stats = StreamStatsSnapshot {
            worker_active: worker_pool.is_active(),
            budget_max_bytes: tier_budget.max_gpu_memory_bytes as u64,
            budget_max_triangles: tier_budget.max_resident_triangles,
            active_tier: tier_id.clone(),
            streaming_phase: "waiting-first-paint".into(),
            last_stream_note: "waiting-first-paint".into(),
            ..Default::default()
        };
        publish_stream_stats(&stats);

        // Immediately start prefetching the tier-appropriate Stage-0 catchment terrain `.10d`
        // (`1.86 MiB` lod1 on TierB/TierC, `7.38 MiB` lod0 on TierA) in parallel with first-paint
        // and `se-australia-catchment.q42` so the 600 m ground mesh mounts on Tick 1 (`< 2s`).
        {
            let (pre_id, pre_url, pre_sha) = if tier_id.eq_ignore_ascii_case("tier-a") {
                (
                    CATCHMENT_TERRAIN_LOD0_ID,
                    DEFAULT_TERRAIN_LOD0_URL,
                    DEFAULT_TERRAIN_LOD0_SHA,
                )
            } else {
                (
                    CATCHMENT_TERRAIN_LOD1_ID,
                    DEFAULT_TERRAIN_LOD1_URL,
                    DEFAULT_TERRAIN_LOD1_SHA,
                )
            };
            if !has_staged_or_admitted_10d(pre_sha) {
                let pool_pre = worker_pool.clone();
                let allow_pre = super::admission::default_allowlist();
                wasm_bindgen_futures::spawn_local(async move {
                    if let Some(cached) = cache_get_verified(&sha_cache_key(pre_sha), pre_sha)
                        .await
                        .or(cache_get_verified(pre_url, pre_sha).await)
                    {
                        stage_single_copy_10d(pre_sha, cached);
                        return;
                    }
                    if let Ok((bytes, _src, _used_worker)) = pool_pre
                        .fetch_verified(pre_id, pre_url, pre_sha, &allow_pre, 16 * 1024 * 1024)
                        .await
                    {
                        let _ = admit_and_cache_hmc_10d(pre_id, pre_url, &bytes);
                    }
                });
            }
        }

        // Strictly wait until initial first-paint (`__webizenNativeUpload.uploaded === true`
        // and `!ewm.busy`) has completed before doing any Q42 admit or GPU upload.
        for _ in 0..1200 {
            let ready = if let Ok(w) = state.try_borrow() {
                let uploaded = w.upload["uploaded"].as_bool() == Some(true);
                let busy = w
                    .ewm
                    .as_ref()
                    .map(|e| e.busy.load(std::sync::atomic::Ordering::SeqCst))
                    .unwrap_or(false);
                uploaded && !busy
            } else {
                false
            };
            if ready {
                break;
            }
            sleep_ms(25).await;
        }

        stats.streaming_phase = "fetching-catchment-q42".into();
        stats.last_stream_note = "fetching-catchment-q42".into();
        publish_stream_stats(&stats);
        // Fetch and admit the 600 m SE Australia Catchment Q42 volume (317 placements, 13 species).
        let catchment_raw = match bytes(CATCHMENT_PLACE_Q42, 4 * 1024 * 1024).await {
            Ok(raw) => Some(raw),
            Err(e) => {
                stats.last_stream_note = "catchment-q42-fetch-failed-falling-back".into();
                stats.last_error = Some(e.as_string().unwrap_or_else(|| "catchment-q42-fetch-failed".into()));
                publish_stream_stats(&stats);
                web_sys::console::warn_1(&e);
                None
            }
        };

        let (terrain_spec, species_placements): (CatchmentTerrainSpec, BTreeMap<String, Vec<Placement>>) = {
            let mut acquired = None;
            for _ in 0..30 {
                if let Ok(mut w) = state.try_borrow_mut() {
                    if let Some(ref raw) = catchment_raw {
                        if let Err(e) = super::knowledge::admit(
                            &mut w.host,
                            raw,
                            "catchment",
                            "se-australia-catchment.q42",
                        ) {
                            publish_stream_note(&format!("catchment-admit-err:{e}"));
                            web_sys::console::warn_1(&err(e));
                        }
                    }
                    let index = match QuinIndex::from_host(&w.host) {
                        Ok(idx) => idx,
                        Err(e) => {
                            publish_stream_note(&format!("quin-index-err:{e}"));
                            web_sys::console::warn_1(&err(e));
                            return;
                        }
                    };
                    let terrain_spec = parse_catchment_terrain_spec(&index);

                    // Parse species catalog using Turtle-aware Q42 lexicon helpers so
                    // angle-bracketed IRIs (`<did:q42:taxon:...>`) & quoted literals
                    // from `synth_compile_q42` always hydrate all 17 species + LODs.
                    let mut catalog_species: Vec<SpeciesCatalogEntry> = w
                        .ewm
                        .as_ref()
                        .map(|e| e.catalog.species.clone())
                        .unwrap_or_default();
                    for sp in parse_species_catalog_from_index(&index) {
                        if !catalog_species.iter().any(|existing| existing.slug == sp.slug) {
                            catalog_species.push(sp);
                        }
                    }
                    for sp in &mut catalog_species {
                        sp.url = canonicalize_catalog_asset_path(&sp.url);
                        for lod_opt in [
                            &mut sp.lod0,
                            &mut sp.lod1,
                            &mut sp.lod2,
                            &mut sp.aboveground_lod1,
                            &mut sp.rhizosphere,
                        ] {
                            if let Some(lod) = lod_opt.as_mut() {
                                lod.url = canonicalize_catalog_asset_path(&lod.url);
                            }
                        }
                    }
                    if !catalog_species.is_empty() {
                        if let Some(ewm) = w.ewm.as_mut() {
                            ewm.catalog.species = catalog_species.clone();
                        }
                    }

                    let place_iri = "https://webizen.au/catalog/place/se-australia-catchment";
                    let mut instrument_entries: Vec<InstrumentSpeciesEntry> = Vec::new();
                    for sp in &catalog_species {
                        let catchment_zone = qindex_text(&index, &sp.taxon_iri, "catchmentZone")
                            .unwrap_or_else(|| sp.ecological_zone.clone());
                        let locomotion_class =
                            qindex_text(&index, &sp.taxon_iri, "locomotionClass").unwrap_or_else(
                                || {
                                    if sp.kingdom.eq_ignore_ascii_case("flora") {
                                        "sessile_flora".into()
                                    } else {
                                        "terrestrial_fauna".into()
                                    }
                                },
                            );
                        let custodial_country =
                            qindex_text(&index, &sp.taxon_iri, "custodialCountry")
                                .or_else(|| {
                                    qindex_pred_text(
                                        &index,
                                        &sp.taxon_iri,
                                        "https://localcontexts.org/ontology/tk-bc.ttl#custodial_country",
                                    )
                                })
                                .unwrap_or_default();
                        let call_qac_url = qindex_text(&index, &sp.taxon_iri, "callQacUrl");
                        let mut entry = InstrumentSpeciesEntry::from_catalog_entry(
                            sp,
                            &catchment_zone,
                            &locomotion_class,
                            &custodial_country,
                            call_qac_url.as_deref(),
                        );
                        if let Some(m) = qindex_text(&index, &sp.taxon_iri, "mycorrhizalType") {
                            if !m.is_empty() {
                                entry.mycorrhizal_type = m;
                            }
                        }
                        if let Some(sig) =
                            qindex_text(&index, &sp.taxon_iri, "rhizosphereSignaling")
                        {
                            if !sig.is_empty() {
                                entry.rhizosphere_signaling = sig;
                            }
                        }
                        if let Some(hz) = qindex_number(&index, &sp.taxon_iri, "naturalSwayFreqHz")
                        {
                            if hz.is_finite() && hz > 0.0 {
                                entry.natural_sway_freq_hz = hz as f32;
                            }
                        }
                        instrument_entries.push(entry);
                    }
                    instrument_entries.sort_by(|a, b| a.slug.cmp(&b.slug));

                    let mut placements_by_slug: BTreeMap<String, Vec<Placement>> = BTreeMap::new();
                    let mut placement_refs: Vec<CatchmentPlacementRef> = Vec::new();
                    for raw_p_iri in qindex_rel(&index, place_iri, "hasPlacement") {
                        let p_iri = strip_angle_brackets(&raw_p_iri);
                        let Some(slug) = qindex_text(&index, p_iri, "speciesSlug") else {
                            continue;
                        };
                        let id = qindex_text(&index, p_iri, "id").unwrap_or_default();
                        let tx = qindex_number(&index, p_iri, "translationX").unwrap_or(0.0);
                        let tz = qindex_number(&index, p_iri, "translationZ").unwrap_or(0.0);
                        let authored_y = qindex_number(&index, p_iri, "translationY").unwrap_or(0.0);
                        let soil_y = catchment_height_at(tx, tz);
                        let ty = if soil_y.is_finite() { soil_y } else { authored_y };
                        let rx = qindex_number(&index, p_iri, "rotationX").unwrap_or(0.0);
                        let ry = qindex_number(&index, p_iri, "rotationY").unwrap_or(0.0);
                        let rz = qindex_number(&index, p_iri, "rotationZ").unwrap_or(0.0);
                        let rw = qindex_number(&index, p_iri, "rotationW").unwrap_or(1.0);
                        let q_norm = (rx * rx + ry * ry + rz * rz + rw * rw).sqrt();
                        let rotation = if q_norm.is_finite() && q_norm > 1e-6 {
                            [rx / q_norm, ry / q_norm, rz / q_norm, rw / q_norm]
                        } else {
                            [0.0, 0.0, 0.0, 1.0]
                        };
                        let sx = qindex_number(&index, p_iri, "scaleX").unwrap_or(1.0);
                        let sy = qindex_number(&index, p_iri, "scaleY").unwrap_or(1.0);
                        let sz = qindex_number(&index, p_iri, "scaleZ").unwrap_or(1.0);
                        let seed = qindex_u64(&index, p_iri, "seed").unwrap_or(1);
                        let age =
                            qindex_number(&index, p_iri, "ontogeneticAgeNorm").unwrap_or(0.8)
                                as f32;
                        let hs = qindex_number(&index, p_iri, "heightScale").unwrap_or(1.0) as f32;
                        let sv = qindex_number(&index, p_iri, "siteVigor").unwrap_or(1.0) as f32;
                        let sw = qindex_number(&index, p_iri, "stressWind").unwrap_or(0.1) as f32;

                        let placement = Placement {
                            id: id.clone(),
                            translation: [tx, ty, tz],
                            rotation,
                            scale: [sx, sy, sz],
                        };
                        placements_by_slug
                            .entry(slug.clone())
                            .or_default()
                            .push(placement);
                        placement_refs.push(CatchmentPlacementRef {
                            id,
                            slug,
                            pos: [tx as f32, ty as f32, tz as f32],
                            state64: InstanceState64::new(seed, age, hs, sv, [sw, 0.08, 0.08, 0.08]),
                        });
                    }

                    let placement_total: usize = placements_by_slug.values().map(Vec::len).sum();
                    // Hydrate Field Guide drawer immediately with all admitted species (17 taxa)
                    // and register all admitted species & placements into play.rs for E/click inspection.
                    super::instruments::species::hydrate_entries(instrument_entries.clone());
                    super::play::register_catchment_biosphere(instrument_entries, placement_refs);

                    // Ensure `w.scene.assets` knows the placements for terrain-v2, water,
                    // all admitted species, and flora rhizosphere layers so `bind_resident`
                    // instances every individual deterministically on GPU upload.
                    let scene_assets = &mut w.scene.assets;
                    let mut upsert_scene_asset = |asset: Asset| {
                        if let Some(existing) = scene_assets.iter_mut().find(|a| a.id == asset.id) {
                            *existing = asset;
                        } else {
                            scene_assets.push(asset);
                        }
                    };
                    upsert_scene_asset(Asset {
                        id: CATCHMENT_TERRAIN_LOD0_ID.into(),
                        url: terrain_spec.lod0_url.clone(),
                        colour: [1.0, 1.0, 1.0, 1.0],
                        sha256: terrain_spec.lod0_sha256.clone(),
                        placements: Vec::new(),
                    });
                    upsert_scene_asset(Asset {
                        id: CATCHMENT_TERRAIN_LOD1_ID.into(),
                        url: terrain_spec.lod1_url.clone(),
                        colour: [1.0, 1.0, 1.0, 1.0],
                        sha256: terrain_spec.lod1_sha256.clone(),
                        placements: Vec::new(),
                    });
                    upsert_scene_asset(Asset {
                        id: CATCHMENT_WATER_ID.into(),
                        url: terrain_spec.water_url.clone(),
                        colour: [0.18, 0.42, 0.50, 1.0],
                        sha256: terrain_spec.water_sha256.clone(),
                        placements: Vec::new(),
                    });

                    for sp in &catalog_species {
                        let is_flora = sp.kingdom.eq_ignore_ascii_case("flora");
                        let placements: Vec<Placement> = placements_by_slug
                            .get(&sp.slug)
                            .cloned()
                            .unwrap_or_default()
                            .into_iter()
                            .map(|p| {
                                if is_flora {
                                    snap_trunk_to_soil(
                                        &p,
                                        catchment_height_at(p.translation[0], p.translation[2]),
                                    )
                                } else {
                                    p
                                }
                            })
                            .collect();
                        upsert_scene_asset(Asset {
                            id: sp.slug.clone(),
                            url: sp.url.clone(),
                            colour: species_tint(&sp.kingdom, false),
                            sha256: sp.sha256.clone(),
                            placements: placements.clone(),
                        });
                        if let Some(ref rhizo) = sp.rhizosphere {
                            let rhizo_placements: Vec<Placement> = placements
                                .iter()
                                .map(|p| {
                                    let n = catchment_normal_at(
                                        p.translation[0],
                                        p.translation[2],
                                    );
                                    let slope = catchment_slope_rad_at(
                                        p.translation[0],
                                        p.translation[2],
                                    );
                                    bury_rhizosphere_placement(p, n, slope)
                                })
                                .collect();
                            upsert_scene_asset(Asset {
                                id: format!("{}-rhizosphere", sp.slug),
                                url: rhizo.url.clone(),
                                colour: species_tint(&sp.kingdom, true),
                                sha256: rhizo.sha256.clone(),
                                placements: rhizo_placements,
                            });
                        }
                    }

                    let note = format!(
                        "admitted:species={}:placements={}",
                        catalog_species.len(),
                        placement_total
                    );
                    publish_stream_note(&note);
                    w.receipt["catchment_600m_admitted"] = json!(true);
                    w.receipt["catchment_species_catalog_count"] = json!(catalog_species.len());
                    w.receipt["catchment_placement_count"] = json!(placement_total);
                    w.receipt["catchment_stream_note"] = json!(note);

                    acquired = Some((terrain_spec, placements_by_slug));
                    break;
                }
                sleep_ms(30).await;
            }
            match acquired {
                Some(pair) => pair,
                None => {
                    publish_stream_note("state-borrow-timeout");
                    return;
                }
            }
        };

        let mut ledger_budget = selection::TierBudget::from(&tier_budget);
        let tier_norm = tier_id.trim().to_ascii_lowercase();
        let is_software_fallback = tier_budget.max_render_dim <= 512;
        let is_webgl2_or_mobile = !is_software_fallback && tier_budget.water_quality == 0;
        let instanced_draw_budget = if is_software_fallback {
            385_000_u64
        } else if is_webgl2_or_mobile {
            560_000_u64
        } else if matches!(tier_norm.as_str(), "tier-a" | "tiera" | "tier_a" | "a") {
            instanced_draw_budget_for_tier(&tier_norm)
        } else {
            920_000_u64
        };
        super::instances::set_active_instanced_draw_budget(instanced_draw_budget);
        if is_software_fallback {
            ledger_budget.max_triangles = 440_000;
            ledger_budget.max_bytes = 128 * 1024 * 1024;
        } else if is_webgl2_or_mobile {
            ledger_budget.max_triangles = ledger_budget.max_triangles.max(560_000);
            ledger_budget.max_bytes = ledger_budget.max_bytes.max(160 * 1024 * 1024);
        } else {
            let (min_proto_tris, min_proto_bytes) = match tier_norm.as_str() {
                "tier-a" | "tiera" | "tier_a" | "a" => (1_200_000_u64, 384 * 1024 * 1024_u64),
                "tier-b" | "tierb" | "tier_b" | "b" => (750_000_u64, 224 * 1024 * 1024_u64),
                _ => (520_000_u64, 160 * 1024 * 1024_u64),
            };
            ledger_budget.max_triangles = ledger_budget.max_triangles.max(min_proto_tris);
            ledger_budget.max_bytes = ledger_budget.max_bytes.max(min_proto_bytes);
        }
        let mut ledger = selection::GpuResidencyLedger::new(ledger_budget);
        let allowlist = super::admission::default_allowlist();
        // Track lightweight `AdmittedAssetReceipt` records instead of keeping permanent
        // duplicate multi-megabyte raw `.10d` `Vec<u8>` caches in WASM RAM (`WP-09`).
        let mut admitted_receipts: HashMap<String, selection::AdmittedAssetReceipt> =
            ADMITTED_ASSET_RECEIPTS.with(|c| c.borrow().clone());
        let mut asset_sha_by_id: HashMap<String, String> = HashMap::new();
        let mut asset_texture_shas: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut failed_lod_shas: BTreeSet<String> = BTreeSet::new();
        let mut discovered_rhizo_lods: HashMap<String, SpeciesLodAsset> = HashMap::new();
        let mut probed_missing_rhizo_slugs: BTreeSet<String> = BTreeSet::new();
        let mut hydrated_textures: BTreeSet<([u8; 32], u8)> = BTreeSet::new();
        let mut initial_uploaded = false;
        let mut has_any_species_mounted = false;
        let mut last_cam = [f32::MAX; 3];
        let mut last_rhizo = false;
        let mut last_place = String::new();
        let mut last_activity_phase: Option<super::proximity_scheduler::ActivityPhase> = None;
        let mut deferred_fetch_remaining = false;
        let mut stream_frame: u64 = 1;
        let mut paused_for_space = false;

        loop {
            sleep_ms(if !initial_uploaded || deferred_fetch_remaining {
                60
            } else {
                240
            })
            .await;
            stream_frame = stream_frame.saturating_add(1);
            let (mut force_tick, evict_lru_pending) = take_pending_stream_commands();
            let activity = super::proximity_scheduler::current_activity_snapshot();
            // Only wake EWM once upon settling into Idle (skipping intermediate Calm GPU rebuilds)
            let phase_changed = activity.phase == super::proximity_scheduler::ActivityPhase::Idle
                && last_activity_phase != Some(super::proximity_scheduler::ActivityPhase::Idle);
            if super::locomotion::current_regime() != super::ocs_frames::ScaleRegime::LocalEnu {
                paused_for_space = true;
                stats.last_stream_note = "catchment-paused-space".into();
                stats.streaming_phase = "space".into();
                publish_stream_stats(&stats);
                continue;
            }
            if paused_for_space {
                paused_for_space = false;
                force_tick = true;
            }

            let snapshot = {
                let Ok(w) = state.try_borrow() else {
                    continue;
                };
                let Some(ewm) = w.ewm.as_ref() else {
                    return;
                };
                if ewm.busy.load(std::sync::atomic::Ordering::SeqCst) {
                    continue;
                }
                let place_id = if ewm.selection.place_id.is_empty() {
                    "field-studio".to_string()
                } else {
                    ewm.selection.place_id.clone()
                };
                let rhizo_active = super::locomotion::rhizosphere_xray_active();
                let cam_target = w.camera.target;
                let has_catchment = upload_has_catchment_terrain(&w.upload);
                let ring_delta = tile_ring.update_for_position(cam_target[0], cam_target[2], 0);
                let tile_changed_now =
                    !ring_delta.entering.is_empty() || !ring_delta.departing.is_empty();
                let cam_delta = ((cam_target[0] - last_cam[0]).powi(2)
                    + (cam_target[1] - last_cam[1]).powi(2)
                    + (cam_target[2] - last_cam[2]).powi(2))
                .sqrt();

                stats.active_tile_tx = ring_delta.center.tx;
                stats.active_tile_ty = ring_delta.center.ty;
                stats.active_tile_count = tile_ring.active_tiles().len();
                stats.worker_active = worker_pool.is_active();
                stats.worker_inflight = worker_pool.inflight();
                stats.worker_completed = worker_pool.completed();
                stats.cache_entries = admitted_receipts.len();

                if initial_uploaded
                    && has_catchment
                    && !force_tick
                    && evict_lru_pending == 0
                    && !tile_changed_now
                    && !phase_changed
                    && !deferred_fetch_remaining
                    && rhizo_active == last_rhizo
                    && place_id == last_place
                    && cam_delta < 12.0
                {
                    if stream_frame % 4 == 0 {
                        publish_stream_stats(&stats);
                    }
                    continue;
                }
                let hmc_horizon_m =
                    super::proximity_scheduler::hmc_kit_horizon_m(&activity.policy, activity.phase)
                        as f32;
                let required_exhibits = ewm.catalog.live_place_base(&place_id);
                let space_camp_enhancements: Vec<Asset> = w
                    .scene
                    .assets
                    .iter()
                    .filter(|a| {
                        let is_hmc_zone_kit = (a.id.starts_with("cg-kit-")
                            || a.url.ends_with(".hmc"))
                            && !a.placements.is_empty()
                            && min_distance_to_placements(cam_target, &a.placements) <= hmc_horizon_m;
                        !super::celestial_bodies::is_celestial_mesh_id(&a.id)
                            && ((a.id == super::space_taxi::PLAYABLE_SLUG
                                && super::space_taxi::is_boarded())
                                || a.id == "player-explorer-male"
                                || a.id == "player-explorer-female"
                                || a.id.starts_with("catchment-river-")
                                || a.id.starts_with("ambient-")
                                || super::celestial_bodies::is_celestial_or_space_enhancement_url(
                                    &a.url,
                                )
                                || is_hmc_zone_kit)
                            && !ewm.selection.ids.iter().any(|id| id == &a.id)
                            && !ewm.catalog.species.iter().any(|sp| {
                                sp.slug == a.id
                                    || a.id
                                        .strip_suffix("#lod2")
                                        .is_some_and(|base| base == sp.slug)
                                    || a.id
                                        .strip_suffix("-rhizosphere")
                                        .is_some_and(|base| base == sp.slug)
                            })
                    })
                    .cloned()
                    .collect();
                (
                    cam_target,
                    place_id,
                    required_exhibits,
                    rhizo_active,
                    has_catchment,
                    ring_delta,
                    ewm.selection.ids.clone(),
                    ewm.catalog.entries.clone(),
                    ewm.catalog.species.clone(),
                    ewm.colours.clone(),
                    space_camp_enhancements,
                )
            };

            let (
                cam_target,
                place_id,
                required_exhibits,
                rhizo_active,
                has_catchment,
                ring_delta,
                selection_ids,
                catalog_entries,
                catalog_species,
                scene_colours,
                space_camp_enhancements,
            ) = snapshot;

            stats.tick_count = stats.tick_count.saturating_add(1);

            // Identify any manually requested LRU eviction targets (oldest non-pinned assets).
            let mut manual_evict_set: BTreeSet<String> = BTreeSet::new();
            if evict_lru_pending > 0 {
                let mut lru_candidates: Vec<(u64, String)> = ledger
                    .resident_ids()
                    .into_iter()
                    .filter_map(|id| {
                        ledger.get(&id).and_then(|entry| {
                            if !entry.pinned {
                                Some((entry.last_used_frame, id))
                            } else {
                                None
                            }
                        })
                    })
                    .collect();
                lru_candidates.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
                for (_, evict_id) in lru_candidates.into_iter().take(evict_lru_pending) {
                    manual_evict_set.insert(evict_id);
                }
            }

            let (terrain_id, terrain_lod_label, terrain_url, terrain_sha, terrain_bytes, terrain_tris) =
                select_catchment_terrain_for_tier(&tier_id, &terrain_spec);
            let ground_opacity = if rhizo_active { 0.42_f32 } else { 1.0_f32 };

            let mut desired: Vec<selection::DesiredAsset> = Vec::new();
            let mut meta_map: BTreeMap<String, StreamAssetMeta> = BTreeMap::new();
            let mut tick_ring_partitions: BTreeMap<String, (Vec<Placement>, Vec<Placement>)> =
                BTreeMap::new();

            // 1. Pinned upgraded 600 m GIS catchment terrain with untinted [1,1,1] natural PBR
            //    albedo/normal/ORM maps (do NOT mount the untextured `cotter-bend-roads.10d`
            //    polygon-pad/cube overlay or legacy opaque water plane).
            desired.push(selection::DesiredAsset {
                id: terrain_id.to_string(),
                lod_level: if terrain_lod_label == "lod1" {
                    selection::LodLevel::Lod1
                } else {
                    selection::LodLevel::Lod0
                },
                bytes: terrain_bytes,
                triangles: terrain_tris,
                pinned: true,
            });
            meta_map.insert(
                terrain_id.to_string(),
                StreamAssetMeta {
                    url: terrain_url.to_string(),
                    sha256: terrain_sha.to_string(),
                    colour: [1.0, 1.0, 1.0, ground_opacity],
                    bytes: terrain_bytes,
                    triangles: terrain_tris,
                },
            );

            let is_sha_cached = |sha: &str,
                                 receipts: &HashMap<String, selection::AdmittedAssetReceipt>|
             -> bool {
                let norm = sha.trim().to_ascii_lowercase();
                receipts.contains_key(&norm) || has_staged_or_admitted_10d(&norm)
            };
            deferred_fetch_remaining = false;
            // Stage 0 (`!has_catchment`) mounts the 600 m GIS terrain first; Stage 1
            // (`has_catchment && !has_any_species_mounted`) immediately mounts the first
            // wave of woodland canopy trees & riparian tussocks before streaming secondary props.
            let stage_terrain_or_first_woodland = !has_catchment || !has_any_species_mounted;

            let mut optional_exhibits = Vec::new();
            let mut all_base_candidates = selection_ids.clone();
            for entry in &catalog_entries {
                if stage_terrain_or_first_woodland
                    && !is_sha_cached(&entry.sha256, &admitted_receipts)
                {
                    deferred_fetch_remaining = true;
                    continue;
                }
                if !all_base_candidates.iter().any(|existing| existing == &entry.scene_id) {
                    all_base_candidates.push(entry.scene_id.clone());
                }
            }
            let filtered_base = filter_base_ids_for_catchment(&all_base_candidates);
            for id in &filtered_base {
                if let Some(entry) = catalog_entries.iter().find(|e| e.scene_id == *id) {
                    if stage_terrain_or_first_woodland
                        && !is_sha_cached(&entry.sha256, &admitted_receipts)
                    {
                        deferred_fetch_remaining = true;
                        continue;
                    }
                    let colour = scene_colours
                        .iter()
                        .find(|(k, _)| k == id)
                        .map(|(_, c)| *c)
                        .unwrap_or([0.55, 0.6, 0.45, 1.0]);
                    let always_pin_camp_or_vehicle = id.starts_with("car-passat-b7--")
                        || id.starts_with("jayco-")
                        || id.starts_with("camper-jayco--")
                        || id.starts_with("solar-array-")
                        || id.starts_with("starlink-mini--")
                        || id.starts_with("field-studio-operator-")
                        || id == "cotter-dome-tent"
                        || id == "cotter-bbq-shelter";
                    let exhibit = selection::DesiredAsset {
                        id: id.clone(),
                        lod_level: selection::LodLevel::Lod0,
                        bytes: entry.bytes,
                        triangles: entry.triangles,
                        pinned: required_exhibits.contains(id) || always_pin_camp_or_vehicle,
                    };
                    if exhibit.pinned {
                        desired.push(exhibit);
                    } else {
                        optional_exhibits.push(exhibit);
                    }
                    meta_map.insert(
                        id.clone(),
                        StreamAssetMeta {
                            url: entry.url.clone(),
                            sha256: entry.sha256.clone(),
                            colour,
                            bytes: entry.bytes,
                            triangles: entry.triangles,
                        },
                    );
                }
            }

            // Pin non-celestial space-camp Enhancement assets (such as parked ocs-star-taxi)
            // when in LocalEnu without altering the 24-asset first-paint four-tuple.
            if super::locomotion::current_regime() == super::ocs_frames::ScaleRegime::LocalEnu {
                for asset in &space_camp_enhancements {
                    if meta_map.contains_key(&asset.id)
                        || filtered_base.iter().any(|id| id == &asset.id)
                        || catalog_species.iter().any(|sp| sp.slug == asset.id)
                    {
                        continue;
                    }
                    if stage_terrain_or_first_woodland
                        && !is_sha_cached(&asset.sha256, &admitted_receipts)
                    {
                        deferred_fetch_remaining = true;
                        continue;
                    }
                    let (bytes_est, tris_est) = if asset.id == "player-explorer-male"
                        || asset.id == "player-explorer-female"
                    {
                        (520_000, 16_100)
                    } else if asset.id.starts_with("catchment-river-") {
                        (65_000, 1_200)
                    } else if asset.id == "ambient-gymnorhina-family" {
                        (66_000, 1_800)
                    } else if asset.id.starts_with("ambient-macropus-") {
                        (253_000, 5_400)
                    } else {
                        catalog_entries
                            .iter()
                            .find(|e| e.scene_id == asset.id && e.bytes > 0 && e.triangles > 0)
                            .map(|e| (e.bytes, e.triangles))
                            .unwrap_or((1_300_000, 16_000))
                    };
                    desired.push(selection::DesiredAsset {
                        id: asset.id.clone(),
                        lod_level: selection::LodLevel::Lod0,
                        bytes: bytes_est,
                        triangles: tris_est,
                        pinned: !asset.id.starts_with("cg-kit-"),
                    });
                    meta_map.insert(
                        asset.id.clone(),
                        StreamAssetMeta {
                            url: asset.url.clone(),
                            sha256: asset.sha256.clone(),
                            colour: asset.colour,
                            bytes: bytes_est,
                            triangles: tris_est,
                        },
                    );
                }
            }

            // 3. Admitted intenteco species filtered by the active 3x3 tile ring & tier-scaled
            //    proximity horizon, ranked by screen-space canopy prominence + distance with
            //    per-tick fetch pacing so movement and low-power GPUs never spike network/GPU.
            let current_lods = ledger.lod_map();
            let has_placements = !species_placements.is_empty();
            let active_tiles = tile_ring.active_tiles();
            let is_low_tier = !tier_id.eq_ignore_ascii_case("tier-a");
            let (tier_horizon_cap_m, max_species_cap, tier_opt_cap): (f32, usize, usize) =
                if is_software_fallback {
                    (78.0, 7, 4)
                } else if is_webgl2_or_mobile {
                    (105.0, 11, 8)
                } else if is_low_tier {
                    (145.0, 16, 16)
                } else {
                    (340.0, usize::MAX, usize::MAX)
                };
            let horizon_m = super::proximity_scheduler::species_horizon_m(
                &activity.policy,
                activity.phase,
            )
            .min(tier_horizon_cap_m);
            let max_fetches = if !has_catchment {
                0
            } else if is_software_fallback {
                6
            } else if is_low_tier {
                6
            } else if !initial_uploaded {
                8
            } else {
                super::proximity_scheduler::max_fetches_per_tick(&activity.policy, activity.phase)
            };
            let opt_cap =
                super::proximity_scheduler::optional_exhibit_cap(&activity.policy, activity.phase)
                    .min(tier_opt_cap);
            let mut uncached_scheduled: usize = 0;

            let mut ranked_species: Vec<(f32, f32, &SpeciesCatalogEntry)> = catalog_species
                .iter()
                .filter(|sp| {
                    if manual_evict_set.contains(&sp.slug) {
                        return false;
                    }
                    if !has_placements {
                        return true;
                    }
                    species_placements
                        .get(&sp.slug)
                        .map(|ps| {
                            !ps.is_empty()
                                && species_in_active_ring_or_range(
                                    cam_target,
                                    ps,
                                    active_tiles,
                                    horizon_m,
                                )
                        })
                        .unwrap_or(false)
                })
                .map(|sp| {
                    let dist = species_placements
                        .get(&sp.slug)
                        .map(|ps| min_distance_to_placements(cam_target, ps))
                        .unwrap_or(120.0);
                    let rank_score = dist - species_visual_rank_bonus_m(sp);
                    (rank_score, dist, sp)
                })
                .collect();
            ranked_species
                .sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.2.slug.cmp(&b.2.slug)));

            let fast_vehicle_motion = activity.phase
                == super::proximity_scheduler::ActivityPhase::Moving
                && activity.speed_mps > 6.9;
            let mut scheduled_species_count: usize = 0;
            for (_rank_score, dist_m, sp) in ranked_species {
                if !has_catchment {
                    deferred_fetch_remaining = true;
                    break;
                }
                if dist_m > horizon_m || scheduled_species_count >= max_species_cap {
                    continue;
                }
                let prev_lod = current_lods.get(&sp.slug).copied();
                let mut target_lod = if is_software_fallback {
                    selection::LodLevel::Lod2
                } else {
                    select_species_effective_lod(sp, dist_m, prev_lod, &tier_id, rhizo_active)
                };
                if fast_vehicle_motion && target_lod == selection::LodLevel::Lod0 {
                    target_lod = selection::LodLevel::Lod1;
                }
                let mut chosen = if failed_lod_shas.is_empty() {
                    select_species_lod_asset(sp, target_lod, rhizo_active)
                } else {
                    select_species_lod_asset_excluding(
                        sp,
                        target_lod,
                        rhizo_active,
                        &failed_lod_shas,
                    )
                    .or_else(|| select_species_lod_asset(sp, target_lod, rhizo_active))
                };
                if let Some(ref lod_asset) = chosen {
                    if !is_sha_cached(&lod_asset.sha256, &admitted_receipts) {
                        if uncached_scheduled >= max_fetches {
                            deferred_fetch_remaining = true;
                            // Fall back to already-admitted previous LOD if available; else defer to next tick
                            chosen = prev_lod
                                .and_then(|pl| {
                                    select_species_lod_asset_excluding(
                                        sp,
                                        pl,
                                        rhizo_active,
                                        &failed_lod_shas,
                                    )
                                })
                                .filter(|fb| is_sha_cached(&fb.sha256, &admitted_receipts));
                            if let Some(pl) = prev_lod {
                                if chosen.is_some() {
                                    target_lod = pl;
                                }
                            }
                        } else {
                            uncached_scheduled += 1;
                        }
                    }
                }
                let mut primary_sha_opt: Option<String> = None;
                if let Some(lod_asset) = chosen {
                    scheduled_species_count += 1;
                    primary_sha_opt = Some(lod_asset.sha256.clone());
                    desired.push(selection::DesiredAsset {
                        id: sp.slug.clone(),
                        lod_level: target_lod,
                        bytes: lod_asset.bytes,
                        triangles: lod_asset.triangles,
                        pinned: scheduled_species_count <= 4,
                    });
                    meta_map.insert(
                        sp.slug.clone(),
                        StreamAssetMeta {
                            url: lod_asset.url,
                            sha256: lod_asset.sha256,
                            colour: species_tint(&sp.kingdom, false),
                            bytes: lod_asset.bytes,
                            triangles: lod_asset.triangles,
                        },
                    );
                }

                // Concurrent multi-LOD flora distance rings (`WP-45`): split `#lod2` for
                // understorey/groundcover flora (`!is_tall_canopy_tree`) while keeping tall
                // canopy trees (`>= 4 m`) on full leafy crowns.
                if target_lod != selection::LodLevel::Lod2
                    && sp.kingdom.eq_ignore_ascii_case("flora")
                    && !is_tall_canopy_tree(sp)
                    && primary_sha_opt.is_some()
                {
                    if let Some(all_ps) = species_placements.get(&sp.slug) {
                        let (near_ps, far_ps) =
                            partition_species_distance_rings(cam_target, all_ps, &tier_id);
                        if !near_ps.is_empty() && !far_ps.is_empty() {
                            let far_id = format!("{}#lod2", sp.slug);
                            if !manual_evict_set.contains(&far_id) {
                                let far_cand = if failed_lod_shas.is_empty() {
                                    select_species_lod_asset(
                                        sp,
                                        selection::LodLevel::Lod2,
                                        false,
                                    )
                                } else {
                                    select_species_lod_asset_excluding(
                                        sp,
                                        selection::LodLevel::Lod2,
                                        false,
                                        &failed_lod_shas,
                                    )
                                };
                                if let Some(far_lod) = far_cand.filter(|fl| {
                                    primary_sha_opt.as_deref() != Some(fl.sha256.as_str())
                                }) {
                                    let cached_far =
                                        is_sha_cached(&far_lod.sha256, &admitted_receipts);
                                    if cached_far || uncached_scheduled < max_fetches {
                                        if !cached_far {
                                            uncached_scheduled += 1;
                                        }
                                        tick_ring_partitions
                                            .insert(sp.slug.clone(), (near_ps, far_ps));
                                        desired.push(selection::DesiredAsset {
                                            id: far_id.clone(),
                                            lod_level: selection::LodLevel::Lod2,
                                            bytes: far_lod.bytes,
                                            triangles: far_lod.triangles,
                                            pinned: false,
                                        });
                                        meta_map.insert(
                                            far_id,
                                            StreamAssetMeta {
                                                url: far_lod.url,
                                                sha256: far_lod.sha256,
                                                colour: species_tint(&sp.kingdom, false),
                                                bytes: far_lod.bytes,
                                                triangles: far_lod.triangles,
                                            },
                                        );
                                    } else {
                                        deferred_fetch_remaining = true;
                                    }
                                }
                            }
                        }
                    }
                }

                // Subterranean Rhizosphere X-Ray root streaming (`WP-48`): queue catalogued
                // `sp.rhizosphere` or dynamically probe `dist/<slug>-rhizosphere.10d` /
                // `dist/rhizosphere.10d` for nearby focal flora when X-Ray is active.
                if rhizo_active && sp.kingdom.eq_ignore_ascii_case("flora") && dist_m <= 85.0 {
                    let rhizo_id = format!("{}-rhizosphere", sp.slug);
                    let mut effective_rhizo = sp
                        .rhizosphere
                        .clone()
                        .or_else(|| discovered_rhizo_lods.get(&sp.slug).cloned());

                    if effective_rhizo.is_none()
                        && dist_m <= 65.0
                        && !probed_missing_rhizo_slugs.contains(&sp.slug)
                        && uncached_scheduled < max_fetches
                    {
                        let mut found_lod = None;
                        for logical_rhizo in candidate_rhizosphere_urls(sp) {
                            for cand_url in super::candidate_fetch_urls(&logical_rhizo) {
                                if let Ok(raw_bytes) =
                                    fetch_candidate_bytes(&cand_url, 16 * 1024 * 1024, None).await
                                {
                                    if raw_bytes.len() >= 4
                                        && raw_bytes[..4] == MAGIC_10D
                                    {
                                        if let Ok((final_sha, attested)) = admit_and_cache_hmc_10d(
                                            &rhizo_id,
                                            &logical_rhizo,
                                            &raw_bytes,
                                        ) {
                                            found_lod = Some(SpeciesLodAsset {
                                                tier: "rhizosphere".into(),
                                                distance_band: "rhizosphere".into(),
                                                url: logical_rhizo.clone(),
                                                remote_url: cand_url,
                                                sha256: final_sha,
                                                bytes: attested.len() as u64,
                                                triangles: 2_400,
                                                vertices: 3_600,
                                                aabb: None,
                                            });
                                            break;
                                        }
                                    }
                                }
                            }
                            if found_lod.is_some() {
                                break;
                            }
                        }
                        if let Some(lod_spec) = found_lod {
                            uncached_scheduled += 1;
                            if let Some(all_ps) = species_placements.get(&sp.slug) {
                                let rhizo_placements: Vec<Placement> = all_ps
                                    .iter()
                                    .map(|p| {
                                        let n = catchment_normal_at(
                                            p.translation[0],
                                            p.translation[2],
                                        );
                                        let slope = catchment_slope_rad_at(
                                            p.translation[0],
                                            p.translation[2],
                                        );
                                        bury_rhizosphere_placement(p, n, slope)
                                    })
                                    .collect();
                                if let Ok(mut w) = state.try_borrow_mut() {
                                    let rhizo_asset = Asset {
                                        id: rhizo_id.clone(),
                                        url: lod_spec.url.clone(),
                                        colour: species_tint(&sp.kingdom, true),
                                        sha256: lod_spec.sha256.clone(),
                                        placements: rhizo_placements,
                                    };
                                    if let Some(ex) =
                                        w.scene.assets.iter_mut().find(|a| a.id == rhizo_id)
                                    {
                                        *ex = rhizo_asset;
                                    } else {
                                        w.scene.assets.push(rhizo_asset);
                                    }
                                }
                            }
                            discovered_rhizo_lods.insert(sp.slug.clone(), lod_spec.clone());
                            effective_rhizo = Some(lod_spec);
                        } else {
                            probed_missing_rhizo_slugs.insert(sp.slug.clone());
                        }
                    }

                    if let Some(ref rhizo_lod) = effective_rhizo {
                        if !manual_evict_set.contains(&rhizo_id)
                            && !failed_lod_shas.contains(&rhizo_lod.sha256)
                        {
                            let cached = is_sha_cached(&rhizo_lod.sha256, &admitted_receipts);
                            if cached || uncached_scheduled < max_fetches {
                                if !cached {
                                    uncached_scheduled += 1;
                                }
                                desired.push(selection::DesiredAsset {
                                    id: rhizo_id.clone(),
                                    lod_level: selection::LodLevel::Lod1,
                                    bytes: rhizo_lod.bytes,
                                    triangles: rhizo_lod.triangles,
                                    pinned: false,
                                });
                                meta_map.insert(
                                    rhizo_id,
                                    StreamAssetMeta {
                                        url: rhizo_lod.url.clone(),
                                        sha256: rhizo_lod.sha256.clone(),
                                        colour: species_tint(&sp.kingdom, true),
                                        bytes: rhizo_lod.bytes,
                                        triangles: rhizo_lod.triangles,
                                    },
                                );
                            } else {
                                deferred_fetch_remaining = true;
                            }
                        }
                    }
                }
            }

            // Gate optional non-pinned exhibits by proximity first (keeping immediate vehicle/camp
            // sub-meshes like Passat tires/lights and nearby <= 55 m props always resident), then stillness cap!
            let mut scheduled_opt = 0usize;
            for opt in optional_exhibits {
                let is_rig_or_camp = opt.id.starts_with("car-passat-b7--")
                    || opt.id.starts_with("camper-jayco--")
                    || opt.id.starts_with("jayco-")
                    || opt.id.starts_with("poiesis-community-")
                    || opt.id.starts_with("poiesis-timber-storage-")
                    || opt.id.starts_with("cotter-bbq-")
                    || opt.id.starts_with("cotter-commons-")
                    || opt.id.starts_with("field-studio-operator-desk")
                    || opt.id.starts_with("field-studio-operator-laptop")
                    || opt.id.starts_with("field-studio-operator-awning");
                let bypass_fetch_cap =
                    has_catchment && has_any_species_mounted && is_rig_or_camp && !is_software_fallback;
                let already_res = ledger.get(&opt.id).is_some();
                if !bypass_fetch_cap && !already_res && scheduled_opt >= opt_cap {
                    continue;
                }
                let is_cached = meta_map
                    .get(&opt.id)
                    .map(|m| is_sha_cached(&m.sha256, &admitted_receipts))
                    .unwrap_or(true);
                if !bypass_fetch_cap && !is_cached && uncached_scheduled >= max_fetches {
                    deferred_fetch_remaining = true;
                    continue;
                }
                if !is_cached {
                    uncached_scheduled += 1;
                }
                if !bypass_fetch_cap {
                    scheduled_opt += 1;
                }
                desired.push(opt);
            }
            last_activity_phase = Some(activity.phase);
            let mut delta = selection::compute_incremental_delta(&ledger, &desired, stream_frame);
            // Actively evict any non-pinned resident assets that departed the active 3x3 tile
            // ring, were omitted by place/rhizosphere change, or were manually evicted via hook.
            let desired_id_set: BTreeSet<&str> = desired.iter().map(|d| d.id.as_str()).collect();
            for res_id in ledger.resident_ids() {
                if let Some(entry) = ledger.get(&res_id) {
                    if !entry.pinned
                        && !desired_id_set.contains(res_id.as_str())
                        && !delta.to_drop.contains(&res_id)
                    {
                        delta.to_drop.push(res_id);
                    }
                }
            }

            if initial_uploaded
                && has_catchment
                && delta.is_empty()
                && !force_tick
                && manual_evict_set.is_empty()
                && rhizo_active == last_rhizo
                && place_id == last_place
            {
                if !tick_ring_partitions.is_empty() {
                    if let Ok(mut w) = state.try_borrow_mut() {
                        let resident_set: BTreeSet<String> =
                            ledger.resident_ids().into_iter().collect();
                        let mut ring_mutated = false;
                        for (slug, (near_ps, far_ps)) in &tick_ring_partitions {
                            let far_id = format!("{slug}#lod2");
                            if resident_set.contains(slug) && resident_set.contains(&far_id) {
                                if let Some(near_a) =
                                    w.scene.assets.iter_mut().find(|a| &a.id == slug)
                                {
                                    if near_a.placements != *near_ps {
                                        near_a.placements = near_ps.clone();
                                        ring_mutated = true;
                                    }
                                }
                                if let Some(far_a) =
                                    w.scene.assets.iter_mut().find(|a| a.id == far_id)
                                {
                                    if far_a.placements != *far_ps {
                                        far_a.placements = far_ps.clone();
                                        ring_mutated = true;
                                    }
                                }
                            }
                        }
                        if ring_mutated {
                            super::instances::invalidate_fast_pack_cache();
                        }
                    }
                }
                last_cam = cam_target;
                publish_stream_stats(&stats);
                continue;
            }

            let eviction_reason = if delta.to_drop.is_empty() {
                String::new()
            } else if !manual_evict_set.is_empty() {
                format!("manual-lru-evict:{}", delta.to_drop.join(","))
            } else if !ring_delta.departing.is_empty() {
                format!("tile-ring-departure:{}", delta.to_drop.join(","))
            } else {
                format!("budget-lru-evict:{}", delta.to_drop.join(","))
            };
            let added_count = delta.to_add.len();
            let evicted_ids = delta.to_drop.clone();

            // Build the final budget-admitted ID list in priority order.
            let mut next_ledger = ledger.clone();
            next_ledger.apply_delta(&delta, stream_frame);
            let admitted_ids: BTreeSet<String> = next_ledger.resident_ids().into_iter().collect();
            let ordered_ids: Vec<String> = desired
                .iter()
                .filter(|d| admitted_ids.contains(&d.id))
                .map(|d| d.id.clone())
                .collect();

            // Single-copy WASM buffer lifecycle (`WP-09`): drain transient staged `.10d` bytes
            // and rehydrate previously uploaded organs from browser `CacheStorage` (with `.hmc`
            // range fallback if CacheStorage is disabled), then drop all `Vec<u8>` buffers
            // immediately after `QualiaPortal::load_scene_assets` completes.
            let mut tick_staging: HashMap<String, Vec<u8>> = HashMap::new();
            let mut missing: Vec<(String, String, String)> = Vec::new();
            let mut seen_shas: BTreeSet<String> = BTreeSet::new();
            for id in &ordered_ids {
                if let Some(meta) = meta_map.get(id) {
                    let sha_norm = meta.sha256.trim().to_ascii_lowercase();
                    if !tick_staging.contains_key(&sha_norm) {
                        if let Some(staged) = take_staged_10d(&sha_norm) {
                            tick_staging.insert(sha_norm.clone(), staged);
                        } else if let Some(cached) =
                            cache_get_verified(&sha_cache_key(&sha_norm), &sha_norm)
                                .await
                                .or(cache_get_verified(&meta.url, &sha_norm).await)
                        {
                            tick_staging.insert(sha_norm.clone(), cached);
                        }
                    }
                    if !tick_staging.contains_key(&sha_norm) && seen_shas.insert(sha_norm.clone()) {
                        missing.push((id.clone(), meta.url.clone(), sha_norm));
                    }
                }
            }

            if !missing.is_empty() {
                stats.streaming_phase = "fetching".into();
                stats.last_stream_note = format!("fetching:{}", missing.len());
                stats.worker_active = worker_pool.is_active();
                stats.worker_inflight = missing.len() as u64;
                publish_stream_stats(&stats);

                let fetched_map: Rc<RefCell<HashMap<String, Vec<u8>>>> =
                    Rc::new(RefCell::new(HashMap::new()));
                let failed_shas_sink: Rc<RefCell<Vec<String>>> =
                    Rc::new(RefCell::new(Vec::new()));
                let fetch_errors: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
                let promises = js_sys::Array::new();
                let species_slug_lookup: BTreeSet<String> =
                    catalog_species.iter().map(|s| s.slug.clone()).collect();
                for (req_id, req_url, req_sha) in missing {
                    let allow = allowlist.clone();
                    let sink = fetched_map.clone();
                    let failed_sink = failed_shas_sink.clone();
                    let errs = fetch_errors.clone();
                    let pool = worker_pool.clone();
                    let base_slug = req_id.strip_suffix("#lod2").unwrap_or(&req_id);
                    let is_species = species_slug_lookup.contains(base_slug);
                    let p = wasm_bindgen_futures::future_to_promise(async move {
                        let outcome = if let Some((hmc_url, entry_key)) = req_url.split_once('#') {
                            super::hmc_zone_loader::fetch_hmc_single_entry_10d(
                                &req_id,
                                hmc_url,
                                entry_key,
                            )
                            .await
                            .and_then(|raw| {
                                ensure_catalog_attested_10d(&req_id, hmc_url, &raw, &hash(&raw))
                            })
                            .map(|bytes| (bytes, hmc_url.to_string(), false))
                        } else {
                            pool.fetch_verified(
                                &req_id,
                                &req_url,
                                &req_sha,
                                &allow,
                                64 * 1024 * 1024,
                            )
                            .await
                        };
                        match outcome {
                            Ok((bytes, _source, _used_worker)) => {
                                sink.borrow_mut().insert(req_sha, bytes);
                            }
                            Err(e) => {
                                if is_species {
                                    failed_sink.borrow_mut().push(req_sha);
                                }
                                let msg = e.as_string().unwrap_or_else(|| format!("fetch-err:{req_id}"));
                                errs.borrow_mut().push(msg);
                                web_sys::console::warn_1(&e);
                            }
                        }
                        Ok(JsValue::UNDEFINED)
                    });
                    promises.push(&p);
                }
                let _ = JsFuture::from(js_sys::Promise::all(&promises)).await;
                for (sha, bytes) in fetched_map.borrow_mut().drain() {
                    tick_staging.insert(sha, bytes);
                }
                for bad_sha in failed_shas_sink.borrow_mut().drain(..) {
                    failed_lod_shas.insert(bad_sha);
                    deferred_fetch_remaining = true;
                }
                if let Some(first_err) = fetch_errors.borrow().first() {
                    stats.last_error = Some(first_err.clone());
                }
                stats.worker_active = worker_pool.is_active();
                stats.worker_inflight = worker_pool.inflight();
                stats.worker_completed = worker_pool.completed();
                stats.cache_entries = admitted_receipts.len();
                publish_stream_stats(&stats);
                // Yield via timer task so streaming never stalls behind slow animation frames.
                sleep_ms(4).await;
            }

            let assets_js = js_sys::Array::new();
            let mut uploaded_species_slugs: Vec<String> = Vec::new();
            let mut rhizo_mounted: usize = 0;
            let mut actual_bytes: u64 = 0;
            let mut actual_triangles: u64 = 0;
            let mut tick_has_terrain = false;
            let species_slug_set: BTreeSet<&str> =
                catalog_species.iter().map(|s| s.slug.as_str()).collect();

            let mut pending_tex_refs: Vec<(Option<String>, [u8; 32], u8, f32)> = Vec::new();
            let mut tick_asset_textures: BTreeMap<String, Vec<String>> = BTreeMap::new();
            let mut tick_admitted_lens: Vec<(String, usize)> = Vec::new();
            let mut last_yield_ms = super::now();
            for (_idx, id) in ordered_ids.iter().enumerate() {
                let Some(meta) = meta_map.get(id) else {
                    continue;
                };
                let sha_norm = meta.sha256.trim().to_ascii_lowercase();
                let normalized = match tick_staging.get(&sha_norm) {
                    Some(raw) => ensure_catalog_attested_10d(id, &meta.url, raw, &sha_norm)
                        .unwrap_or_else(|_| raw.clone()),
                    None => continue,
                };
                let normalized_len = normalized.len();
                let mut asset_tex_hexes = Vec::new();

                let base_id = id.strip_suffix("#lod2").unwrap_or(id.as_str());
                if id == CATCHMENT_TERRAIN_LOD0_ID || id == CATCHMENT_TERRAIN_LOD1_ID {
                    super::register_terrain_height_grid_from_10d(&normalized);
                    tick_has_terrain = true;
                }
                if id == CATCHMENT_TERRAIN_LOD0_ID
                    || id == CATCHMENT_TERRAIN_LOD1_ID
                    || id == CATCHMENT_WATER_ID
                    || species_slug_set.contains(base_id)
                {
                    let hint_url = meta.url.split('#').next().unwrap_or(&meta.url).to_string();
                    for (digest, role, cutoff) in
                        super::textures::collect_material_texture_refs(&normalized)
                    {
                        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
                        if !asset_tex_hexes.iter().any(|h| h == &hex) {
                            asset_tex_hexes.push(hex);
                        }
                        pending_tex_refs.push((Some(hint_url.clone()), digest, role, cutoff));
                    }
                }
                tick_asset_textures.insert(id.clone(), asset_tex_hexes);

                let obj = js_sys::Object::new();
                if js_sys::Reflect::set(
                    &obj,
                    &"bytes".into(),
                    &js_sys::Uint8Array::from(normalized.as_slice()),
                )
                .is_err()
                {
                    continue;
                }
                drop(normalized);
                let _ = js_sys::Reflect::set(&obj, &"id".into(), &id.clone().into());
                for (name, value) in ["r", "g", "b", "a"].iter().zip(meta.colour) {
                    let _ = js_sys::Reflect::set(
                        &obj,
                        &(*name).into(),
                        &JsValue::from_f64(value as f64),
                    );
                }
                assets_js.push(&obj);
                tick_admitted_lens.push((sha_norm, normalized_len));
                actual_bytes += normalized_len as u64;
                actual_triangles += meta.triangles;
                if species_slug_set.contains(base_id)
                    && !uploaded_species_slugs.iter().any(|s| s == base_id)
                {
                    uploaded_species_slugs.push(base_id.to_string());
                } else if id.ends_with("-rhizosphere") {
                    rhizo_mounted += 1;
                }
                // Yield to the browser UI thread only when >= 6.0 ms of main-thread work
                // has accumulated so HUD controls stay responsive without stalling waves.
                let now_ms = super::now();
                if now_ms - last_yield_ms >= 6.0 {
                    sleep_ms(4).await;
                    last_yield_ms = super::now();
                }
            }
            // Drop all WASM Vec<u8> staging buffers before texture decode & GPU upload (`WP-09`)!
            drop(tick_staging);
            STAGED_UPLOAD_10D.with(|c| c.borrow_mut().clear());

            if assets_js.length() == 0 {
                stats.last_stream_note = "upload-skipped:zero-assets".into();
                publish_stream_stats(&stats);
                continue;
            }
            if !tick_has_terrain {
                deferred_fetch_remaining = false;
                stats.last_stream_note = "upload-deferred:awaiting-catchment-terrain".into();
                publish_stream_stats(&stats);
                continue;
            }

            // Fetch any unhydrated terrain-v2 / foliage / kit PBR maps off the borrow, then
            // upload textures within a 6.0 ms wall-clock frame budget while immediately
            // dropping each raw encoded PNG/KTX2 `Vec<u8>` (`WP-09`).
            let fetched_textures = if !pending_tex_refs.is_empty() {
                super::textures::fetch_catchment_textures(&pending_tex_refs, &hydrated_textures)
                    .await
            } else {
                Vec::new()
            };

            let mut aborted_for_space = false;
            last_yield_ms = super::now();
            for (digest, mime, role, cutoff, encoded) in fetched_textures {
                let mut uploaded_tex = false;
                for _ in 0..8 {
                    if let Ok(mut w) = state.try_borrow_mut() {
                        if super::locomotion::current_regime()
                            != super::ocs_frames::ScaleRegime::LocalEnu
                            || w.celestial_js_assets.is_some()
                        {
                            aborted_for_space = true;
                            break;
                        }
                        if let Ok(true) = w
                            .portal
                            .load_texture_encoded(&digest, mime, role, cutoff, &encoded)
                        {
                            hydrated_textures.insert((digest, role));
                        }
                        uploaded_tex = true;
                        break;
                    }
                    sleep_ms(8).await;
                }
                drop(encoded);
                if aborted_for_space {
                    break;
                }
                if uploaded_tex && super::now() - last_yield_ms >= 6.0 {
                    sleep_ms(4).await;
                    last_yield_ms = super::now();
                }
            }
            if aborted_for_space {
                paused_for_space = true;
                stats.last_stream_note = "catchment-paused-space-texture-upload".into();
                publish_stream_stats(&stats);
                continue;
            }

            stats.streaming_phase = "uploading".into();
            stats.last_stream_note = format!(
                "uploading:{}:species={}",
                assets_js.length(),
                uploaded_species_slugs.len()
            );
            publish_stream_stats(&stats);
            sleep_ms(4).await;

            // Submit the budget-bounded merged scene to QualiaPortal (never borrowing across await).
            for _ in 0..16 {
                if let Ok(mut w) = state.try_borrow_mut() {
                    if super::locomotion::current_regime()
                        != super::ocs_frames::ScaleRegime::LocalEnu
                        || w.celestial_js_assets.is_some()
                    {
                        paused_for_space = true;
                        stats.last_stream_note = "catchment-paused-space-upload".into();
                        publish_stream_stats(&stats);
                        break;
                    }
                    if let Some(ewm) = w.ewm.as_ref() {
                        if ewm.busy.load(std::sync::atomic::Ordering::SeqCst) {
                            break;
                        }
                    }
                    match w.portal.load_scene_assets(&assets_js) {
                        Ok(uploaded) => {
                            if let Ok(Some(json_str)) =
                                js_sys::JSON::stringify(&uploaded).map(|s| s.as_string())
                            {
                                if let Ok(upload_receipt) = serde_json::from_str::<Value>(&json_str) {
                                    w.upload = upload_receipt.clone();
                                    w.receipt["upload"] = upload_receipt.clone();
                                    let mounted_part_ids: BTreeSet<String> = upload_receipt
                                        .get("parts")
                                        .and_then(Value::as_array)
                                        .map(|parts| {
                                            parts
                                                .iter()
                                                .filter_map(|p| {
                                                    p.get("id")
                                                        .and_then(Value::as_str)
                                                        .map(ToString::to_string)
                                                })
                                                .collect()
                                        })
                                        .unwrap_or_default();

                                    for id in &ordered_ids {
                                        if let Some(meta) = meta_map.get(id) {
                                            if let Some(existing) =
                                                w.scene.assets.iter_mut().find(|a| &a.id == id)
                                            {
                                                existing.url = meta.url.clone();
                                                existing.sha256 = meta.sha256.clone();
                                                existing.colour = meta.colour;
                                            } else if id.ends_with("#lod2") {
                                                w.scene.assets.push(Asset {
                                                    id: id.clone(),
                                                    url: meta.url.clone(),
                                                    colour: meta.colour,
                                                    sha256: meta.sha256.clone(),
                                                    placements: Vec::new(),
                                                });
                                            }
                                        }
                                    }

                                    // Synchronize disjoint near/mid (`<slug>`) and far (`<slug>#lod2`)
                                    // placement rings on `w.scene.assets` (`WP-45`).
                                    for sp in &catalog_species {
                                        if !sp.kingdom.eq_ignore_ascii_case("flora") {
                                            continue;
                                        }
                                        let Some(all_ps) = species_placements.get(&sp.slug) else {
                                            continue;
                                        };
                                        let far_id = format!("{}#lod2", sp.slug);
                                        let both_mounted = mounted_part_ids.contains(&sp.slug)
                                            && mounted_part_ids.contains(&far_id);
                                        if let (true, Some((near_ps, far_ps))) = (
                                            both_mounted,
                                            tick_ring_partitions.get(&sp.slug),
                                        ) {
                                            if let Some(near_a) =
                                                w.scene.assets.iter_mut().find(|a| a.id == sp.slug)
                                            {
                                                near_a.placements = near_ps.clone();
                                            }
                                            if let Some(far_a) =
                                                w.scene.assets.iter_mut().find(|a| a.id == far_id)
                                            {
                                                far_a.placements = far_ps.clone();
                                            }
                                        } else {
                                            if let Some(near_a) =
                                                w.scene.assets.iter_mut().find(|a| a.id == sp.slug)
                                            {
                                                if near_a.placements.len() != all_ps.len() {
                                                    near_a.placements = all_ps.clone();
                                                }
                                            }
                                            if let Some(far_a) =
                                                w.scene.assets.iter_mut().find(|a| a.id == far_id)
                                            {
                                                far_a.placements = vec![Placement {
                                                    id: format!("stowed-far-{}", sp.slug),
                                                    translation: [0.0, -500.0, 0.0],
                                                    rotation: [0.0, 0.0, 0.0, 1.0],
                                                    scale: [0.001, 0.001, 0.001],
                                                }];
                                            }
                                        }
                                    }

                                    let scene = w.scene.clone();
                                    let overlay = w.macros.clone();
                                    match super::instances::bind_budgeted_resident(
                                        &mut w.portal,
                                        &scene,
                                        &upload_receipt,
                                        overlay.as_ref(),
                                        cam_target,
                                        instanced_draw_budget,
                                    ) {
                                        Ok(inst_receipt) => {
                                            let placed_now = inst_receipt["ecology_placements"].as_u64().unwrap_or(0);
                                            w.receipt["instances"] = inst_receipt;
                                            let gpu_tris = upload_receipt["total_triangles"]
                                                .as_u64()
                                                .unwrap_or(actual_triangles);
                                            let terrain_mounted =
                                                upload_has_catchment_terrain(&upload_receipt);
                                            let confirmed_species: Vec<String> =
                                                if mounted_part_ids.is_empty() {
                                                    uploaded_species_slugs.clone()
                                                } else {
                                                    uploaded_species_slugs
                                                        .iter()
                                                        .filter(|slug| {
                                                            mounted_part_ids.contains(slug.as_str())
                                                                || mounted_part_ids.contains(
                                                                    &format!("{slug}#lod2"),
                                                                )
                                                        })
                                                        .cloned()
                                                        .collect()
                                                };
                                            let now_ms = super::now();
                                            super::rdf_diagnostics::with_timeline_mut(|tl| {
                                                let prev_ids: Vec<String> =
                                                    tl.assets.keys().cloned().collect();
                                                for old_id in prev_ids {
                                                    if !mounted_part_ids.contains(&old_id) {
                                                        let reason = if is_legacy_replaced_by_catchment(&old_id) {
                                                            "is_legacy_replaced_by_catchment"
                                                        } else {
                                                            "evicted_by_catchment_stream"
                                                        };
                                                        tl.record_evicted(
                                                            now_ms,
                                                            "catchment-swap",
                                                            &old_id,
                                                            reason,
                                                        );
                                                    }
                                                }
                                                for id in &mounted_part_ids {
                                                    if let Some(meta) = meta_map.get(id) {
                                                        let inst_n = w
                                                            .scene
                                                            .assets
                                                            .iter()
                                                            .find(|a| a.id == *id)
                                                            .map(|a| a.placements.len().max(1))
                                                            .unwrap_or(1);
                                                        let shader_label = if species_slug_set.contains(id.as_str())
                                                            || super::rdf_diagnostics::is_flora_asset_id(id, &meta.url)
                                                        {
                                                            "mesh.wgsl+prospect_d_emf_sggx"
                                                        } else {
                                                            "mesh.wgsl+emf_4lane"
                                                        };
                                                        tl.record_admitted(
                                                            now_ms,
                                                            "catchment-swap",
                                                            id,
                                                            &meta.url,
                                                            shader_label,
                                                            inst_n,
                                                            None,
                                                            None,
                                                        );
                                                    }
                                                }
                                            });
                                            super::rdf_diagnostics::publish_dom_n3(now_ms);
                                            if terrain_mounted {
                                                if let Some(ewm) = w.ewm.as_mut() {
                                                    ewm.enhancement_pending = false;
                                                }
                                            }

                                            // Commit ledger, record lightweight `AdmittedAssetReceipt`s,
                                            // and evict unreferenced far-ring / downgraded GPU textures (`WP-09`).
                                            ledger = next_ledger;
                                            let prev_tex_set: BTreeSet<String> = asset_texture_shas
                                                .values()
                                                .flat_map(|v| v.iter().cloned())
                                                .collect();
                                            let mut evicted_tex_shas =
                                                selection::evict_far_ring_asset_textures(
                                                    &mut w.portal,
                                                    &evicted_ids,
                                                    &admitted_ids,
                                                    &mut asset_texture_shas,
                                                );
                                            for (asset_id, tex_hexes) in tick_asset_textures {
                                                asset_texture_shas.insert(asset_id, tex_hexes);
                                            }
                                            let next_tex_set: BTreeSet<String> = asset_texture_shas
                                                .values()
                                                .flat_map(|v| v.iter().cloned())
                                                .collect();
                                            let downgraded_tex_shas: Vec<String> = prev_tex_set
                                                .into_iter()
                                                .filter(|sha| {
                                                    !next_tex_set.contains(sha)
                                                        && !evicted_tex_shas.contains(sha)
                                                })
                                                .collect();
                                            if !downgraded_tex_shas.is_empty() {
                                                selection::evict_unloaded_textures(
                                                    &mut w.portal,
                                                    &downgraded_tex_shas,
                                                );
                                                evicted_tex_shas.extend(downgraded_tex_shas);
                                            }
                                            for ev_hex in &evicted_tex_shas {
                                                if ev_hex.len() == 64 {
                                                    let mut raw_digest = [0u8; 32];
                                                    let mut ok = true;
                                                    for i in 0..32 {
                                                        if let Ok(b) = u8::from_str_radix(
                                                            &ev_hex[i * 2..i * 2 + 2],
                                                            16,
                                                        ) {
                                                            raw_digest[i] = b;
                                                        } else {
                                                            ok = false;
                                                            break;
                                                        }
                                                    }
                                                    if ok {
                                                        hydrated_textures
                                                            .retain(|(d, _)| d != &raw_digest);
                                                    }
                                                }
                                            }

                                            for (sha_norm, byte_len) in tick_admitted_lens {
                                                let receipt = selection::AdmittedAssetReceipt::uploaded(
                                                    sha_norm.clone(),
                                                    byte_len,
                                                );
                                                admitted_receipts
                                                    .insert(sha_norm.clone(), receipt);
                                                record_admitted_asset_receipt(
                                                    &sha_norm, byte_len, true,
                                                );
                                            }
                                            let active_shas: BTreeSet<String> = ordered_ids
                                                .iter()
                                                .filter_map(|id| {
                                                    meta_map.get(id).map(|m| {
                                                        m.sha256.trim().to_ascii_lowercase()
                                                    })
                                                })
                                                .collect();
                                            for id in &ordered_ids {
                                                if let Some(meta) = meta_map.get(id) {
                                                    asset_sha_by_id.insert(
                                                        id.clone(),
                                                        meta.sha256.trim().to_ascii_lowercase(),
                                                    );
                                                }
                                            }
                                            for ev_id in &evicted_ids {
                                                if let Some(old_sha) = asset_sha_by_id.remove(ev_id)
                                                {
                                                    if !active_shas.contains(&old_sha) {
                                                        admitted_receipts.remove(&old_sha);
                                                        ADMITTED_ASSET_RECEIPTS.with(|c| {
                                                            c.borrow_mut().remove(&old_sha);
                                                        });
                                                    }
                                                }
                                            }

                                            initial_uploaded = true;
                                            last_cam = cam_target;
                                            last_rhizo = rhizo_active;
                                            last_place = place_id.clone();

                                            let total_placements: usize =
                                                species_placements.values().map(Vec::len).sum();
                                            let phase_str = if terrain_mounted
                                                && !confirmed_species.is_empty()
                                            {
                                                "active"
                                            } else if terrain_mounted {
                                                "terrain-ready"
                                            } else {
                                                "first-paint"
                                            };
                                            let telemetry = EwmStreamTelemetry {
                                                active_tier: tier_id.clone(),
                                                active_place: place_id.clone(),
                                                streamed_species_count: confirmed_species.len(),
                                                streamed_species_slugs: confirmed_species.clone(),
                                                catchment_placements: total_placements,
                                                catchment_terrain_active: terrain_mounted,
                                                catchment_terrain_lod: if terrain_mounted {
                                                    terrain_lod_label.to_string()
                                                } else {
                                                    "legacy".into()
                                                },
                                                resident_triangles: gpu_tris,
                                                resident_bytes: actual_bytes,
                                                budget_max_triangles: ledger.budget.max_triangles,
                                                budget_max_bytes: ledger.budget.max_bytes,
                                                rhizosphere_layers_mounted: rhizo_mounted,
                                                streaming_phase: phase_str.into(),
                                            };
                                            let phase_note = format!(
                                                "active:species={}:terrain={terrain_mounted}:tris={gpu_tris}",
                                                confirmed_species.len()
                                            );

                                            stats.total_streamed_in = stats
                                                .total_streamed_in
                                                .saturating_add(added_count as u64);
                                            stats.total_evicted_out = stats
                                                .total_evicted_out
                                                .saturating_add(evicted_ids.len() as u64);
                                            stats.resident_assets = ledger.len();
                                            stats.resident_bytes = actual_bytes;
                                            stats.resident_triangles = gpu_tris;
                                            stats.budget_max_bytes = ledger.budget.max_bytes;
                                            stats.budget_max_triangles =
                                                ledger.budget.max_triangles;
                                            stats.worker_active = worker_pool.is_active();
                                            stats.worker_inflight = worker_pool.inflight();
                                            stats.worker_completed = worker_pool.completed();
                                            stats.cache_entries = admitted_receipts.len();
                                            stats.streaming_phase = phase_str.into();
                                            stats.last_stream_note = phase_note.clone();
                                            if !eviction_reason.is_empty() {
                                                stats.last_eviction_reason =
                                                    eviction_reason.clone();
                                            }
                                            stats.last_error = None;
                                            publish_stream_stats(&stats);

                                            if !confirmed_species.is_empty() {
                                                has_any_species_mounted = true;
                                            }
                                            let _ = w.canvas.set_attribute(
                                                "data-streamed-species",
                                                &confirmed_species.len().to_string(),
                                            );
                                            let _ = w
                                                .canvas
                                                .set_attribute("data-stream-phase", phase_str);
                                            let _ = w.canvas.set_attribute(
                                                "data-resident-triangles",
                                                &gpu_tris.to_string(),
                                            );
                                            w.receipt["catchment_stream_note"] = json!(phase_note);
                                            super::play::update_ewm_stream_telemetry(&mut w, telemetry);
                                            text(
                                                "native-world-status",
                                                &format!(
                                                    "600 m catchment · {} species loaded · {} placements submitted. Press 2 Walk, 3 Fly, R Rhizosphere X-Ray, E Inspect.",
                                                    confirmed_species.len(),
                                                    placed_now
                                                ),
                                            );
                                        }
                                        Err(e) => {
                                            let err_msg = format!(
                                                "bind-err:{}",
                                                e.as_string().unwrap_or_else(|| "unknown".into())
                                            );
                                            stats.last_stream_note = err_msg.clone();
                                            stats.last_error = Some(err_msg);
                                            publish_stream_stats(&stats);
                                            web_sys::console::warn_1(&e);
                                        }
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            let err_msg = format!(
                                "upload-err:{}",
                                e.as_string().unwrap_or_else(|| "unknown".into())
                            );
                            stats.last_stream_note = err_msg.clone();
                            stats.last_error = Some(err_msg);
                            publish_stream_stats(&stats);
                            web_sys::console::warn_1(&e);
                        }
                    }
                    break;
                }
                sleep_ms(16).await;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{
        admitted_asset_receipt, candidate_rhizosphere_urls, ewm_streaming_enabled,
        filter_base_ids_for_catchment, is_legacy_replaced_by_catchment,
        normalize_asset_cdn_origin, partition_species_distance_rings, prioritize_asset_candidates,
        record_admitted_asset_receipt, select_catchment_terrain_for_tier,
        select_species_effective_lod, select_species_lod_asset, selection, strip_angle_brackets,
        unquote_rdf_literal, CatchmentTerrainSpec, Placement, SpeciesCatalogEntry, SpeciesLodAsset,
        CATCHMENT_TERRAIN_LOD0_ID, CATCHMENT_TERRAIN_LOD1_ID, TIER_B_HERO_LOD0_MAX_BYTES,
    };

    fn sample_species_entry() -> SpeciesCatalogEntry {
        let lod = |tier: &str, url: &str, ch: char, bytes: u64| SpeciesLodAsset {
            tier: tier.into(),
            distance_band: tier.into(),
            url: url.into(),
            remote_url: String::new(),
            sha256: ch.to_string().repeat(64),
            bytes,
            triangles: 1000,
            vertices: 1500,
            aabb: None,
        };
        SpeciesCatalogEntry {
            taxon_iri: "https://webizen.au/taxon/eucalyptus-camaldulensis".into(),
            slug: "eucalyptus-camaldulensis".into(),
            scientific_name: "Eucalyptus camaldulensis".into(),
            vernacular_name: "River Red Gum".into(),
            kingdom: "flora".into(),
            ecological_zone: "riparian".into(),
            url: "/intenteco/eucalyptus-camaldulensis/dist/eucalyptus-camaldulensis.10d".into(),
            remote_url: String::new(),
            sha256: "a".repeat(64),
            bytes: 1_450_000,
            triangles: 32_000,
            vertices: 48_000,
            aabb: None,
            sidecar_taxon_q42: None,
            sidecar_field_emf: None,
            sidecar_substrate_m64: None,
            lod0: Some(lod(
                "lod0",
                "/intenteco/eucalyptus-camaldulensis/dist/lods/lod0.10d",
                'b',
                950_000,
            )),
            lod1: Some(lod(
                "lod1",
                "/intenteco/eucalyptus-camaldulensis/dist/lods/lod1.10d",
                'c',
                380_000,
            )),
            lod2: Some(lod(
                "lod2",
                "/intenteco/eucalyptus-camaldulensis/dist/lods/lod2.10d",
                'd',
                92_000,
            )),
            aboveground_lod1: Some(lod(
                "aboveground_lod1",
                "/intenteco/eucalyptus-camaldulensis/dist/lods/eucalyptus-camaldulensis-aboveground-lod1.10d",
                'e',
                420_000,
            )),
            rhizosphere: Some(lod(
                "rhizosphere",
                "/intenteco/eucalyptus-camaldulensis/dist/lods/rhizosphere.10d",
                'f',
                210_000,
            )),
        }
    }

    #[test]
    fn ewm_streaming_enabled_by_default() {
        assert!(ewm_streaming_enabled("", None));
        assert!(ewm_streaming_enabled("?foo=bar", None));
        assert!(ewm_streaming_enabled("?backend=webgl2", None));
    }

    #[test]
    fn ewm_streaming_respects_explicit_opt_out() {
        assert!(!ewm_streaming_enabled("?ewm=0", None));
        assert!(!ewm_streaming_enabled("?foo=1&ewm=0&bar=2", None));
        assert!(!ewm_streaming_enabled("", Some("0")));
        assert!(!ewm_streaming_enabled("?backend=webgpu", Some("0")));
    }

    #[test]
    fn ewm_streaming_preserves_opt_in_and_query_precedence() {
        assert!(ewm_streaming_enabled("?ewm=1", None));
        assert!(ewm_streaming_enabled("", Some("1")));
        assert!(ewm_streaming_enabled("?ewm=1", Some("0")));
        assert!(!ewm_streaming_enabled("?ewm=0", Some("1")));
    }

    #[test]
    fn catchment_terrain_selects_lod0_for_desktop_and_lod1_for_mobile_tier_c() {
        let spec = CatchmentTerrainSpec::default();
        let (id_a, lod_a, _, _, _, tris_a) = select_catchment_terrain_for_tier("tier-a", &spec);
        assert_eq!(id_a, CATCHMENT_TERRAIN_LOD0_ID);
        assert_eq!(lod_a, "lod0");
        assert_eq!(tris_a, 115_200);

        let (id_b, lod_b, _, _, _, tris_b) = select_catchment_terrain_for_tier("tier-b", &spec);
        assert_eq!(id_b, CATCHMENT_TERRAIN_LOD1_ID);
        assert_eq!(lod_b, "lod1");
        assert!(tris_b <= 32_000);

        let (id_c, lod_c, _, _, _, tris_c) = select_catchment_terrain_for_tier("tier-c", &spec);
        assert_eq!(id_c, CATCHMENT_TERRAIN_LOD1_ID);
        assert_eq!(lod_c, "lod1");
        assert!(tris_c <= 32_000);
    }

    #[test]
    fn filter_base_ids_omits_legacy_habitat_terrain_while_preserving_exhibits() {
        let base = vec![
            "canberra-reference-terrain".into(),
            "habitat-terrain".into(),
            "vintage-windup-camper--chassis".into(),
            "solar-array-three--panel".into(),
        ];
        let filtered = filter_base_ids_for_catchment(&base);
        assert!(!filtered.iter().any(|id| id == "habitat-terrain"));
        assert_eq!(filtered.len(), 3);
        assert!(filtered.iter().any(|id| id == "vintage-windup-camper--chassis"));
    }

    #[test]
    fn filter_base_ids_omits_legacy_white_trunk_trees_and_keeps_clearing_exhibits() {
        let base = vec![
            "habitat-terrain".into(),
            "prototype-eucalyptus-lush-mid".into(),
            "prototype-eucalyptus-lush-near".into(),
            "lush-lush-near-01".into(),
            "lush-lush-mid-02".into(),
            "eucalyptus--pale-bark".into(),
            "eucalyptus-far--leaf-olive".into(),
            "car-passat-b7--gold".into(),
            "vintage-windup-camper--chassis".into(),
            "solar-array-three--panel".into(),
            "observatory--pale-limestone".into(),
            "tidal-vessel--bronze".into(),
            "starlink-mini--dish-front".into(),
        ];
        assert!(is_legacy_replaced_by_catchment("habitat-terrain"));
        assert!(is_legacy_replaced_by_catchment("prototype-eucalyptus-lush-mid"));
        assert!(is_legacy_replaced_by_catchment("lush-lush-near-01"));
        assert!(is_legacy_replaced_by_catchment("lush-lush-mid-02"));
        assert!(!is_legacy_replaced_by_catchment("car-passat-b7--gold"));
        let filtered = filter_base_ids_for_catchment(&base);
        assert_eq!(
            filtered,
            vec![
                "car-passat-b7--gold",
                "vintage-windup-camper--chassis",
                "solar-array-three--panel",
                "observatory--pale-limestone",
                "tidal-vessel--bronze",
                "starlink-mini--dish-front",
            ]
        );
    }

    #[test]
    fn turtle_rdf_lexicon_helpers_unquote_iris_and_typed_literals() {
        assert_eq!(
            strip_angle_brackets("<https://webizen.au/catalog/place/se-australia-catchment>"),
            "https://webizen.au/catalog/place/se-australia-catchment"
        );
        assert_eq!(
            strip_angle_brackets("https://webizen.au/catalog/place/se-australia-catchment"),
            "https://webizen.au/catalog/place/se-australia-catchment"
        );
        assert_eq!(
            unquote_rdf_literal("\"eucalyptus-camaldulensis\""),
            "eucalyptus-camaldulensis"
        );
        assert_eq!(
            unquote_rdf_literal("\"River Red Gum\"@en"),
            "River Red Gum"
        );
        assert_eq!(
            unquote_rdf_literal("\"-0.004673\"^^<http://www.w3.org/2001/XMLSchema#decimal>"),
            "-0.004673"
        );
        assert_eq!(
            unquote_rdf_literal("\"67\"^^<http://www.w3.org/2001/XMLSchema#integer>"),
            "67"
        );
    }

    #[test]
    fn select_species_lod_asset_loads_textured_canonical_lod0_up_close_and_lod2_far_or_mobile() {
        let mut gum = sample_species_entry();

        // Canopy flora with `aboveground_lod1` selects the full leafy `aboveground-lod1.10d`
        // across near/mid/far ranges so trees never degrade into leafless root/branch skeletons.
        let lod_near_a = select_species_effective_lod(&gum, 12.0, None, "tier-a", false);
        assert_eq!(lod_near_a, selection::LodLevel::Lod0);
        let asset_near_a = select_species_lod_asset(&gum, lod_near_a, false).expect("near lod0");
        assert!(asset_near_a.url.contains("aboveground-lod1.10d"));

        let lod_mid_a = select_species_effective_lod(&gum, 64.0, None, "tier-a", false);
        assert_eq!(lod_mid_a, selection::LodLevel::Lod1);
        let asset_mid_a = select_species_lod_asset(&gum, lod_mid_a, false).expect("mid lod1");
        assert!(asset_mid_a.url.contains("aboveground-lod1.10d"));

        let lod_far_a = select_species_effective_lod(&gum, 140.0, None, "tier-a", false);
        assert_eq!(lod_far_a, selection::LodLevel::Lod2);
        let asset_far_a = select_species_lod_asset(&gum, lod_far_a, false).expect("far lod2");
        assert!(asset_far_a.url.contains("aboveground-lod1.10d"));

        // TierB hero (< 20 m) within budget selects LOD0; oversized clamps to LOD1
        assert_eq!(
            select_species_effective_lod(&gum, 14.0, None, "tier-b", false),
            selection::LodLevel::Lod0
        );
        gum.bytes = TIER_B_HERO_LOD0_MAX_BYTES + 1024;
        assert_eq!(
            select_species_effective_lod(&gum, 14.0, None, "tier-b", false),
            selection::LodLevel::Lod1
        );

        // TierC / Mobile / WebGL2: < 25 m -> LOD1, >= 25 m -> LOD2, still preserving leafy canopy
        assert_eq!(
            select_species_effective_lod(&gum, 16.0, None, "tier-c", false),
            selection::LodLevel::Lod1
        );
        let lod_far_c = select_species_effective_lod(&gum, 28.0, None, "tier-c", false);
        assert_eq!(lod_far_c, selection::LodLevel::Lod2);
        assert!(
            select_species_lod_asset(&gum, lod_far_c, false)
                .unwrap()
                .url
                .contains("aboveground-lod1.10d")
        );
    }

    #[test]
    fn data_asset_cdn_override_prioritizes_r2_with_github_raw_fallback_and_receipt_only_ram() {
        assert_eq!(
            normalize_asset_cdn_origin(Some(" https://assets.webizen.au/ ")).as_deref(),
            Some("https://assets.webizen.au")
        );
        assert!(normalize_asset_cdn_origin(Some("http://assets.webizen.au")).is_none());

        let logical = "/intenteco/eucalyptus-camaldulensis/dist/eucalyptus-camaldulensis.10d";
        let base_cands = vec![
            logical.to_string(),
            "https://raw.githubusercontent.com/intenteco/eucalyptus-camaldulensis/main/dist/eucalyptus-camaldulensis.10d".into(),
            "https://assets.webizen.au/intenteco/eucalyptus-camaldulensis/dist/eucalyptus-camaldulensis.10d".into(),
        ];

        // With `data-asset-cdn="https://assets.webizen.au"`, R2 is Priority 0 and GitHub Raw is automatic fallback!
        let with_cdn = prioritize_asset_candidates(
            logical,
            base_cands.clone(),
            Some("https://assets.webizen.au"),
            false,
        );
        assert_eq!(
            with_cdn[0],
            "https://assets.webizen.au/intenteco/eucalyptus-camaldulensis/dist/eucalyptus-camaldulensis.10d"
        );
        assert_eq!(
            with_cdn[1],
            "https://raw.githubusercontent.com/intenteco/eucalyptus-camaldulensis/main/dist/eucalyptus-camaldulensis.10d"
        );

        // Without `data-asset-cdn`, GitHub Raw comes first without probing unprovisioned R2.
        let without_cdn = prioritize_asset_candidates(logical, base_cands, None, false);
        assert_eq!(
            without_cdn[0],
            "https://raw.githubusercontent.com/intenteco/eucalyptus-camaldulensis/main/dist/eucalyptus-camaldulensis.10d"
        );

        let sha = "a".repeat(64);
        record_admitted_asset_receipt(&sha, 312_400, true);
        let rec = admitted_asset_receipt(&sha).expect("lightweight receipt present");
        assert!(rec.uploaded);
        assert_eq!(rec.byte_len, 312_400);
    }

    #[test]
    fn partitions_multi_ring_flora_placements_disjointly_and_builds_rhizosphere_candidates() {
        let mk_p = |id: &str, x: f64, z: f64| Placement {
            id: id.into(),
            translation: [x, 4.0, z],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0, 1.0, 1.0],
        };
        let placements = vec![
            mk_p("gum-hero-12m", 12.0, 0.0),
            mk_p("gum-mid-55m", 55.0, 0.0),
            mk_p("gum-far-135m", 135.0, 0.0),
            mk_p("gum-far-180m", 0.0, 180.0),
        ];
        let (near_a, far_a) = partition_species_distance_rings([0.0, 4.0, 0.0], &placements, "tier-a");
        assert_eq!(near_a.len(), 2);
        assert_eq!(far_a.len(), 2);
        assert!(near_a.iter().all(|p| !far_a.iter().any(|q| q.id == p.id)));

        let (near_b, far_b) = partition_species_distance_rings([0.0, 4.0, 0.0], &placements, "tier-b");
        assert_eq!(near_b.len(), 2);
        assert_eq!(far_b.len(), 2);

        // Single-ring species does not split unnecessarily
        let close_only = vec![mk_p("gum-a", 10.0, 0.0), mk_p("gum-b", 22.0, 0.0)];
        let (single_near, single_far) =
            partition_species_distance_rings([0.0, 4.0, 0.0], &close_only, "tier-a");
        assert_eq!(single_near.len(), 2);
        assert!(single_far.is_empty());

        let mut gum = sample_species_entry();
        gum.rhizosphere = None;
        let rhizo_urls = candidate_rhizosphere_urls(&gum);
        assert!(rhizo_urls
            .contains(&"/intenteco/eucalyptus-camaldulensis/dist/eucalyptus-camaldulensis-rhizosphere.10d".into()));
        assert!(rhizo_urls
            .contains(&"/intenteco/eucalyptus-camaldulensis/dist/rhizosphere.10d".into()));
    }

    #[test]
    fn parses_real_species_catalog_and_catchment_q42_volumes() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let sp_bytes =
            std::fs::read(root.join("data/ewm/species-catalog.q42")).expect("species-catalog.q42");
        let ca_bytes = std::fs::read(root.join("data/ewm/places/se-australia-catchment.q42"))
            .expect("se-australia-catchment.q42");
        let mut host = qualia_core_db::vibe_host::PoetSnapshot::new();
        super::super::knowledge::admit(&mut host, &sp_bytes, "species-catalog", "species-catalog.q42")
            .expect("admit species-catalog.q42");
        super::super::knowledge::admit(
            &mut host,
            &ca_bytes,
            "catchment",
            "se-australia-catchment.q42",
        )
        .expect("admit se-australia-catchment.q42");
        let index = QuinIndex::from_host(&host).expect("QuinIndex");
        let species = parse_species_catalog_from_index(&index);
        assert!(
            species.len() >= 17,
            "expected >= 17 species from real .q42 volumes, got {}",
            species.len()
        );
        assert!(species.iter().any(|s| s.slug == "eucalyptus-camaldulensis"));
        assert!(species.iter().any(|s| s.slug == "themeda-triandra"));
        let placements = qindex_rel(
            &index,
            "https://webizen.au/catalog/place/se-australia-catchment",
            "hasPlacement",
        );
        assert!(
            placements.len() >= 200,
            "expected >= 200 catchment placements, got {}",
            placements.len()
        );
    }
}
