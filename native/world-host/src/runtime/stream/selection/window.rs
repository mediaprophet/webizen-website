//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Range-backed live window preparation (`prepare_window`, `fetch_window`)
//! and portal admission (`admit_prepared`).

#[cfg(target_arch = "wasm32")]
use super::super::super::catalog::{Catalog, CatalogEntry};
#[cfg(target_arch = "wasm32")]
use super::super::super::gis_join::MAX_WINDOW;
#[cfg(target_arch = "wasm32")]
use super::super::super::{admission, err, hash, text, textures};
#[cfg(target_arch = "wasm32")]
use super::super::{family_from_magic, parse_hex48};
#[cfg(target_arch = "wasm32")]
use super::static_member_url;
#[cfg(target_arch = "wasm32")]
use qualia_core_db::bundle::stream::descriptor::CandidateIdentity;
#[cfg(target_arch = "wasm32")]
use qualia_core_db::bundle::stream::http::FallbackPolicy;
#[cfg(target_arch = "wasm32")]
use qualia_core_db::bundle::stream::plan::{
    DependencyEdge, DependencyReason, EntryFamily, Inventory, Obligation, PlanEntry, PlanEntrySpec,
    PrincipalSelection, RepresentationClass, ResourceEstimate, Schedule, SelectionIntent,
    SelectionRequest,
};
#[cfg(target_arch = "wasm32")]
use qualia_core_db::net::disclosure::NetworkDisclosureRegistry;
#[cfg(target_arch = "wasm32")]
use qualia_core_db::net::fetch_range_wasm::FetchRangeService;
#[cfg(target_arch = "wasm32")]
use qualia_core_db::QualiaPortal;
#[cfg(target_arch = "wasm32")]
use serde_json::{json, Value};
#[cfg(target_arch = "wasm32")]
use std::collections::BTreeSet;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsValue;

#[cfg(target_arch = "wasm32")]
const DEFAULT_COLOUR: [f32; 4] = [0.55, 0.6, 0.45, 1.0];

/// GPU rebuild of a live window. Triangle check uses the sum of those rows'
/// catalog `triangles`, not `scene.triangle_count` and not the first-paint 127688
/// unless this window happens to be that subset.
#[cfg(target_arch = "wasm32")]
pub struct LiveWindow {
    pub uploaded: JsValue,
    pub upload_receipt: Value,
    pub asset_receipts: Vec<Value>,
    pub total_bytes: usize,
    pub declared_triangles: u64,
}

/// HTTP + admit bytes for a live window. Does not touch the portal, so the
/// frame loop can keep ticking the resident set while this runs.
#[cfg(target_arch = "wasm32")]
pub struct PreparedWindow {
    pub assets: js_sys::Array,
    pub asset_receipts: Vec<Value>,
    pub total_bytes: usize,
    pub declared_triangles: u64,
}

/// Fetch, admit, and upload a live camera-move window (<=64).
///
/// Caller owns `controller`. On a new tile, abort the previous controller then
/// construct a fresh `web_sys::AbortController` before calling this again.
/// This function aborts `controller` on any error.
///
/// `scene_colours` is `(scene_id, rgba)` from the authored scene; unknown ids
/// use the woodland default. Same-origin `/packages/`, `/intenteco/`, `/poiesis/`, or
/// `/data/ewm/places/` via [`FetchRangeService`] whole-entry Range.
/// Does not enable `streaming.default`. Does not scrape live GIS.
#[cfg(target_arch = "wasm32")]
pub async fn fetch_window(
    portal: &mut QualiaPortal,
    catalog: &Catalog,
    scene_ids: &[String],
    controller: &web_sys::AbortController,
    scene_colours: &[(String, [f32; 4])],
    scene_textures: &[textures::Texture],
) -> Result<LiveWindow, JsValue> {
    let prepared =
        prepare_window(catalog, scene_ids, controller, scene_colours, scene_textures).await?;
    admit_prepared(portal, prepared)
}

/// Range-then-GET the live id list. Caller then [`admit_prepared`] on the portal.
#[cfg(target_arch = "wasm32")]
pub async fn prepare_window(
    catalog: &Catalog,
    scene_ids: &[String],
    controller: &web_sys::AbortController,
    scene_colours: &[(String, [f32; 4])],
    scene_textures: &[textures::Texture],
) -> Result<PreparedWindow, JsValue> {
    let result =
        prepare_window_inner(catalog, scene_ids, controller, scene_colours, scene_textures).await;
    if result.is_err() {
        controller.abort();
    }
    result
}

#[cfg(target_arch = "wasm32")]
pub fn admit_prepared(
    portal: &mut QualiaPortal,
    prepared: PreparedWindow,
) -> Result<LiveWindow, JsValue> {
    if prepared.assets.length() == 0 {
        return Ok(LiveWindow {
            uploaded: JsValue::NULL,
            upload_receipt: json!({"empty": true, "streamed": true}),
            asset_receipts: prepared.asset_receipts,
            total_bytes: prepared.total_bytes,
            declared_triangles: prepared.declared_triangles,
        });
    }
    let uploaded = portal.load_scene_assets(&prepared.assets)?;
    let mut upload_receipt: Value = serde_json::from_str(
        &js_sys::JSON::stringify(&uploaded)?
            .as_string()
            .ok_or(err("Invalid native upload receipt"))?,
    )
    .map_err(err)?;
    let authored_triangles = js_sys::Reflect::get(&uploaded, &"total_triangles".into())?
        .as_f64()
        .unwrap_or(0.) as u64;
    upload_receipt["declared_triangles"] = json!(prepared.declared_triangles);
    upload_receipt["authored_triangles"] = json!(authored_triangles);
    if authored_triangles != prepared.declared_triangles {
        upload_receipt["triangle_mismatch"] = json!(true);
        upload_receipt["triangle_mismatch_note"] = json!(
            "Native GPU subset triangle total differs from the live window catalog sum"
        );
    }
    Ok(LiveWindow {
        uploaded,
        upload_receipt,
        asset_receipts: prepared.asset_receipts,
        total_bytes: prepared.total_bytes,
        declared_triangles: prepared.declared_triangles,
    })
}

#[cfg(target_arch = "wasm32")]
fn role_of(row: &CatalogEntry) -> RepresentationClass {
    match row.role.as_str() {
        "Enhancement" => RepresentationClass::Enhancement,
        "Control" => RepresentationClass::Control,
        "Metadata" => RepresentationClass::Metadata,
        "Alternative" => RepresentationClass::Alternative,
        _ => RepresentationClass::Base,
    }
}

#[cfg(target_arch = "wasm32")]
fn obligation_of(row: &CatalogEntry) -> Obligation {
    if row.obligation == "Optional" {
        Obligation::Optional
    } else {
        Obligation::Mandatory
    }
}

#[cfg(target_arch = "wasm32")]
async fn prepare_window_inner(
    catalog: &Catalog,
    scene_ids: &[String],
    controller: &web_sys::AbortController,
    scene_colours: &[(String, [f32; 4])],
    scene_textures: &[textures::Texture],
) -> Result<PreparedWindow, JsValue> {
    if catalog.schema != "webizen.ewm-catalog/v1" {
        return Err(err("Unsupported EWM catalog"));
    }
    if catalog.streaming_default {
        return Err(err("EWM catalog must keep streaming.default false"));
    }
    if catalog.inner_ranges {
        return Err(err("EWM catalog must keep inner_ranges false"));
    }
    let mut seen = BTreeSet::new();
    let ids: Vec<String> = scene_ids
        .iter()
        .filter(|id| seen.insert((*id).clone()))
        .cloned()
        .collect();
    if ids.len() > MAX_WINDOW {
        return Err(err("EWM window exceeds 64"));
    }
    if ids.is_empty() {
        return Ok(PreparedWindow {
            assets: js_sys::Array::new(),
            asset_receipts: Vec::new(),
            total_bytes: 0,
            declared_triangles: 0,
        });
    }

    let identity = CandidateIdentity::from_parts(
        parse_hex48(&catalog.candidate.descriptor_sha384)?,
        parse_hex48(&catalog.candidate.context_sha384)?,
        catalog.candidate.generation,
        catalog.candidate.entries,
    )
    .map_err(err)?;

    let mut plan_specs = Vec::new();
    let mut selected = Vec::new();
    for id in &ids {
        if crate::runtime::stream::species_lod::is_legacy_replaced_by_catchment(id.as_str())
            && id != "habitat-terrain"
        {
            continue;
        }
        let row = catalog
            .entry(id)
            .cloned()
            .ok_or_else(|| err(format!("Live-window id missing from catalog: {id}")))?;
        let url = row.url.as_str();
        if !static_member_url(url) {
            return Err(err(
                "Live-window url must be same-origin /packages/, /intenteco/, /poiesis/, /realms/, /manifolds/, or /data/ewm/places/",
            ));
        }
        plan_specs.push(PlanEntrySpec {
            candidate: identity,
            entry_id: row.entry_id,
            family: EntryFamily::TenD,
            role: role_of(&row),
            interval: None,
            timebase: None,
            estimate: ResourceEstimate::new(row.bytes, 0, 0),
            obligation: obligation_of(&row),
        });
        selected.push(row);
    }
    if plan_specs.is_empty() {
        return Ok(PreparedWindow {
            assets: js_sys::Array::new(),
            asset_receipts: Vec::new(),
            total_bytes: 0,
            declared_triangles: 0,
        });
    }
    if plan_specs.len() > MAX_WINDOW {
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

    let declared_tri: u64 = selected.iter().map(|row| row.triangles).sum();
    let declared_bytes: u64 = selected.iter().map(|row| row.bytes).sum();

    let fetch = FetchRangeService::new(NetworkDisclosureRegistry::new());
    let assets = js_sys::Array::new();
    let mut total_bytes = 0usize;
    let mut asset_receipts = Vec::new();
    let mut material_registry = Vec::new();
    for (n, row) in selected.iter().enumerate() {
        text(
            "native-world-status",
            &format!(
                "Updating this view of the place — {} of {}",
                n + 1,
                selected.len()
            ),
        );
        let url = row.url.as_str();
        fetch.authorize(url).map_err(err)?;
        let limit = 64 * 1024 * 1024;
        let signal = controller.signal();
        let raw = if row.bytes > 0 {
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
                Ok(body) => body,
                Err(_) => fetch
                    .get_whole_entry(url, limit, None, Some(&signal))
                    .await
                    .map_err(err)?,
            }
        } else {
            fetch
                .get_whole_entry(url, limit, None, Some(&signal))
                .await
                .map_err(err)?
        };
        total_bytes += raw.len();
        if declared_bytes > 0 && total_bytes as u64 > declared_bytes + 64 * 1024 {
            return Err(err("Streamed live window exceeds declared subset"));
        }
        let want = row.sha256.as_str();
        if hash(&raw) != want {
            return Err(err(format!("Asset digest mismatch: {}", row.scene_id)));
        }
        let family = family_from_magic(&raw)?;
        if family != EntryFamily::TenD {
            return Err(err("Family mismatch on admit"));
        }
        let id = row.scene_id.as_str();
        admission::check(id, &raw)?;
        let _ = textures::verify_asset(id, &raw, scene_textures, &mut material_registry)?;
        let colour = colour_of(scene_colours, id);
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
        asset_receipts.push(json!({"id":id,"sha256":want,"streamed":true,"live_window":true}));
    }
    Ok(PreparedWindow {
        assets,
        asset_receipts,
        total_bytes,
        declared_triangles: declared_tri,
    })
}

#[cfg(target_arch = "wasm32")]
fn colour_of(scene_colours: &[(String, [f32; 4])], id: &str) -> [f32; 4] {
    scene_colours
        .iter()
        .find(|(name, _)| name == id)
        .map(|(_, c)| *c)
        .unwrap_or(DEFAULT_COLOUR)
}
