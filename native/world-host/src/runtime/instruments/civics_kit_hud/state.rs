// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Pure-Rust inspector state, Place URI / embed builders, BayBus thermal balance, and `.hmc` summaries.

#[cfg(target_arch = "wasm32")]
use super::dom::{emit_custom_event_json, sync_inspector_dom, try_clipboard_write};
use super::epochs::{InspectorTab, TimeViewport};
use super::presets::CivicsArtefactCard;
#[cfg(target_arch = "wasm32")]
use super::{EVENT_COPY_PLACE_URI, EVENT_EPOCH_SELECT, EVENT_HMC_CLIP_CYCLE};
use super::DEFAULT_UNSTREAMED_HMC_SUMMARY;
use std::cell::{Cell, RefCell};

/// Format an honest `.hmc` HTTP byte-range summary from actual streamed byte counters.
pub fn format_hmc_stream_summary(transferred_bytes: u64, total_bundle_bytes: u64) -> String {
    if transferred_bytes == 0 {
        DEFAULT_UNSTREAMED_HMC_SUMMARY.into()
    } else if total_bundle_bytes > 0 {
        format!(
            "Streamed {:.1} KiB of {:.2} MiB .hmc via HTTP 206",
            transferred_bytes as f64 / 1024.0,
            total_bundle_bytes as f64 / (1024.0 * 1024.0),
        )
    } else {
        format!(
            "Streamed {:.1} KiB .hmc payload",
            transferred_bytes as f64 / 1024.0
        )
    }
}

/// Read live `hmc-kit` Merkle Range byte counters from `runtime::federation` for `slug`.
pub fn hmc_range_summary_from_federation(slug: &str) -> Option<String> {
    crate::runtime::federation::live_hmc_counters_for_slug(slug)
        .filter(|(tx, _)| *tx > 0)
        .map(|(tx, total)| format_hmc_stream_summary(tx, total))
}

/// Read actual dynamic `.hmc` byte counters from `world.receipt["hmc_zone_loader"]`
/// (returning `"Catalog metadata ready (0 KiB .hmc payload streamed yet)"` until bytes stream).
#[cfg(any(target_arch = "wasm32", feature = "qualia-runtime"))]
pub fn hmc_range_summary_from_world_receipt(receipt: &serde_json::Value, slug: &str) -> String {
    let loader = &receipt["hmc_zone_loader"];
    if loader.is_object() {
        let pkg_node = loader
            .get("packages")
            .and_then(|p| p.get(slug))
            .or_else(|| loader.get("by_slug").and_then(|p| p.get(slug)));
        if let Some(pkg) = pkg_node {
            let tx = pkg
                .get("transferred_bytes")
                .or_else(|| pkg.get("streamed_bytes"))
                .or_else(|| pkg.get("bytes"))
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let total = pkg
                .get("total_bundle_bytes")
                .or_else(|| pkg.get("total_bytes"))
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            if tx > 0 {
                return format_hmc_stream_summary(tx, total);
            }
        }
        let tx = loader
            .get("transferred_bytes")
            .or_else(|| loader.get("streamed_bytes"))
            .or_else(|| loader.get("bytes_transferred"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let total = loader
            .get("total_bundle_bytes")
            .or_else(|| loader.get("total_bytes"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        if tx > 0 {
            return format_hmc_stream_summary(tx, total);
        }
    }
    DEFAULT_UNSTREAMED_HMC_SUMMARY.into()
}

thread_local! {
    static CURRENT_EPOCH: Cell<TimeViewport> = const { Cell::new(TimeViewport::Present) };
    static INSPECTOR_OPEN: Cell<bool> = const { Cell::new(false) };
    static INSPECTOR_TAB: Cell<InspectorTab> = const { Cell::new(InspectorTab::Artefact) };
    static ACTIVE_CARD: RefCell<Option<CivicsArtefactCard>> = const { RefCell::new(None) };
    static LAST_PLACE_COPY: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
    pub(super) static LAST_DECISION_SUMMARY: RefCell<Option<String>> = const { RefCell::new(None) };
}

pub fn current_epoch() -> TimeViewport {
    CURRENT_EPOCH.with(Cell::get)
}

pub fn set_epoch(epoch: TimeViewport) {
    CURRENT_EPOCH.with(|c| c.set(epoch));
    #[cfg(target_arch = "wasm32")]
    {
        let detail = serde_json::json!({ "epoch": epoch.as_slug() });
        emit_custom_event_json(EVENT_EPOCH_SELECT, &detail.to_string());
        sync_inspector_dom();
    }
}

/// Set epoch without dispatching a `CustomEvent` (used during initial URL hydration or listener sync).
pub fn set_epoch_silent(epoch: TimeViewport) {
    CURRENT_EPOCH.with(|c| c.set(epoch));
}

pub fn is_inspector_open() -> bool {
    INSPECTOR_OPEN.with(Cell::get)
}

pub fn current_card() -> Option<CivicsArtefactCard> {
    ACTIVE_CARD.with(|c| c.borrow().clone())
}

pub fn current_inspector_tab() -> InspectorTab {
    INSPECTOR_TAB.with(Cell::get)
}

pub fn set_inspector_tab(tab: InspectorTab) {
    INSPECTOR_TAB.with(|t| t.set(tab));
    #[cfg(target_arch = "wasm32")]
    sync_inspector_dom();
}

pub fn open_inspector(mut card: CivicsArtefactCard) {
    card.evaluate_stem_rules();
    let default_tab = if card.is_noticeboard() {
        InspectorTab::Noticeboard
    } else {
        InspectorTab::Artefact
    };
    ACTIVE_CARD.with(|c| *c.borrow_mut() = Some(card));
    INSPECTOR_TAB.with(|t| t.set(default_tab));
    INSPECTOR_OPEN.with(|o| o.set(true));
    #[cfg(target_arch = "wasm32")]
    sync_inspector_dom();
}

pub fn open_noticeboard() {
    open_inspector(CivicsArtefactCard::noticeboard());
}

pub fn open_default_kit_inspector() {
    let card = CivicsArtefactCard::preset("skid-iso-20-plant")
        .unwrap_or_else(CivicsArtefactCard::noticeboard);
    open_inspector(card);
}

pub fn close_inspector() {
    INSPECTOR_OPEN.with(|o| o.set(false));
    #[cfg(target_arch = "wasm32")]
    sync_inspector_dom();
}

pub fn cycle_active_card_clip() -> Option<(String, String)> {
    let res = ACTIVE_CARD.with(|c| {
        let mut guard = c.borrow_mut();
        let card = guard.as_mut()?;
        let next_clip = card.cycle_clip()?.to_string();
        Some((card.slug.clone(), next_clip))
    });
    #[cfg(target_arch = "wasm32")]
    if let Some((ref slug, ref clip)) = res {
        let detail = serde_json::json!({ "slug": slug, "clip": clip });
        emit_custom_event_json(EVENT_HMC_CLIP_CYCLE, &detail.to_string());
        sync_inspector_dom();
    }
    res
}

/// Pure query-parameter parser (avoids requiring `web_sys::UrlSearchParams` feature).
pub fn parse_query_param(search: &str, key: &str) -> Option<String> {
    let stripped = search.strip_prefix('?').unwrap_or(search);
    for pair in stripped.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = match pair.split_once('=') {
            Some((k, v)) => (k, v),
            None => (pair, ""),
        };
        if k == key {
            return Some(v.to_string());
        }
    }
    None
}

/// Canonical `qualia://spatial/webizen/...` semantic Place URI for RDF graphs.
pub fn build_place_uri(manifold: &str, zone: &str, epoch: TimeViewport) -> String {
    let m = sanitize_path_segment(manifold, "m1");
    let z = sanitize_path_segment(zone, "community-grounds");
    format!("qualia://spatial/webizen/{m}/{z}?epoch={}", epoch.as_slug())
}

/// Standard browser-accessible HTTP/HTTPS Place URL routed to live `/cotter/`, `/lab/`,
/// or `/?realm=...` entrypoints (replacing pruned per-zone `/p/...` HTML clones).
pub fn build_place_http_url(
    origin: &str,
    manifold: &str,
    zone: &str,
    epoch: TimeViewport,
) -> String {
    let base = origin.trim().trim_end_matches('/');
    let base = if base.is_empty() {
        "https://webizen.au"
    } else {
        base
    };
    let raw_m = sanitize_path_segment(manifold, "cotter-corridor");
    let z = sanitize_path_segment(zone, "community-grounds");
    match raw_m.as_str() {
        "m1" | "cotter-corridor" | "cotter" => {
            format!("{base}/cotter/?zone={z}&epoch={}", epoch.as_slug())
        }
        "m2" | "field-studio" => {
            format!("{base}/?realm=field-studio-camp&zone={z}&epoch={}", epoch.as_slug())
        }
        "m0" | "m3" | "heliosphere" => {
            format!("{base}/?realm=heliosphere-tour&zone={z}&epoch={}", epoch.as_slug())
        }
        "lab" | "laboratory" => {
            format!("{base}/lab/?zone={z}&epoch={}", epoch.as_slug())
        }
        other => {
            format!("{base}/?realm={other}&zone={z}&epoch={}", epoch.as_slug())
        }
    }
}

/// Standard `dev.civics.au` credentialless iframe embed snippet routed to live entrypoints.
pub fn build_embed_iframe_html(
    origin: &str,
    manifold: &str,
    zone: &str,
    epoch: TimeViewport,
) -> String {
    let url = build_place_http_url(origin, manifold, zone, epoch);
    format!(
        r#"<iframe src="{url}&amp;embed=1" credentialless width="100%" height="560" style="border:0;border-radius:12px" allow="fullscreen"></iframe>"#,
        url = esc_html(&url),
    )
}

fn sanitize_path_segment(raw: &str, fallback: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect::<String>()
        .to_ascii_lowercase();
    if cleaned.is_empty() {
        fallback.to_string()
    } else {
        cleaned
    }
}

pub fn format_thermal_bus_kw(kw: f64) -> String {
    if !kw.is_finite() {
        return "0.0 kW (BayBus thermal unknown)".into();
    }
    if kw > 0.05 {
        format!("+{kw:.1} kW export waste heat (BayBus / ThermalBus)")
    } else if kw < -0.05 {
        format!("{kw:.1} kW import heat (BayBus / ThermalBus)")
    } else {
        "0.0 kW thermal neutral (BayBus / ThermalBus)".into()
    }
}

/// Net thermal balance across a set of modules coupled via `BayBus` / end-wall `ThermalBus`.
pub fn bay_bus_net_thermal_kw(cards: &[CivicsArtefactCard]) -> f64 {
    cards
        .iter()
        .filter_map(|c| c.thermal_export_kw)
        .filter(|kw| kw.is_finite())
        .sum()
}

pub fn validate_bay_span(bay_span: u8) -> Result<(), &'static str> {
    if bay_span == 0 {
        Err("bay_span_below_one")
    } else if bay_span > 2 {
        Err("bay_span_exceeds_two")
    } else {
        Ok(())
    }
}

pub fn esc_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Copy Place HTTP link & embed snippet (on wasm32, invokes `navigator.clipboard.writeText` when available
/// and emits `webizen:copy-place-uri`). Always returns `(http_url, iframe_html)`.
pub fn trigger_copy_place_uri_and_embed(
    origin: &str,
    manifold: &str,
    zone: &str,
    epoch: TimeViewport,
    slug: Option<&str>,
) -> (String, String) {
    let http_url = build_place_http_url(origin, manifold, zone, epoch);
    let semantic_uri = build_place_uri(manifold, zone, epoch);
    let iframe = build_embed_iframe_html(origin, manifold, zone, epoch);
    LAST_PLACE_COPY.with(|cell| {
        *cell.borrow_mut() = Some((http_url.clone(), iframe.clone()));
    });

    #[cfg(target_arch = "wasm32")]
    {
        let combined = format!("{http_url}\n{iframe}");
        try_clipboard_write(&combined);
        let detail = serde_json::json!({
            "http_url": http_url,
            "uri": semantic_uri,
            "embed": iframe,
            "manifold": manifold,
            "zone": zone,
            "epoch": epoch.as_slug(),
            "slug": slug.unwrap_or(""),
        });
        emit_custom_event_json(EVENT_COPY_PLACE_URI, &detail.to_string());
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (slug, semantic_uri);

    (http_url, iframe)
}

pub fn last_copied_place_pair() -> Option<(String, String)> {
    LAST_PLACE_COPY.with(|c| c.borrow().clone())
}
