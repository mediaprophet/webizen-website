//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! First-paint schedule compilation and immediate camp/vehicle submesh hydration.

use super::super::catalog::{Catalog, CatalogEntry};
use super::super::*;
use super::admit_fetch::fetch_verified_asset;
use super::cache::{
    cache_get_verified, cache_put, record_admitted_asset_receipt, sha_cache_key,
    stage_single_copy_10d,
};
use super::selection::LiveSelection;
use qualia_core_db::bundle::stream::descriptor::CandidateIdentity;
use qualia_core_db::bundle::stream::plan::{
    DependencyEdge, DependencyReason, EntryFamily, Inventory, Obligation, PlanEntry, PlanEntrySpec,
    PrincipalSelection, RepresentationClass, ResourceEstimate, Schedule, SelectionIntent,
    SelectionRequest,
};

pub(super) fn compile_first_paint_schedule(
    identity: CandidateIdentity,
    selected: &[CatalogEntry],
    catalog: &Catalog,
) -> Result<(), JsValue> {
    let mut plan_specs = Vec::with_capacity(selected.len());
    for row in selected {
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
    }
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
    Ok(())
}

/// Immediately hydrate any remaining Passat wheel/tire/trim/light submeshes and operator
/// camp parts omitted from the 24-entry first-paint manifest so Frame 1 never renders
/// a wheelless vehicle while catchment species stream in.
#[allow(clippy::too_many_arguments)]
pub(super) async fn hydrate_camp_vehicle_extras(
    portal: &mut QualiaPortal,
    scene: &Scene,
    catalog: &Catalog,
    allowlist: &[String],
    assets: &js_sys::Array,
    material_registry: &mut Vec<(String, qualia_core_db::container_10d::MaterialRecord)>,
    total_bytes: &mut usize,
    asset_receipts: &mut Vec<Value>,
    selection: &mut LiveSelection,
    uploaded: &mut JsValue,
    upload_receipt: &mut Value,
) {
    let extra_camp_entries: Vec<CatalogEntry> = catalog
        .entries
        .iter()
        .filter(|e| {
            (e.scene_id.starts_with("car-passat-b7--")
                || e.scene_id.starts_with("field-studio-operator-")
                || e.scene_id.starts_with("observatory--")
                || e.scene_id.starts_with("tidal-vessel--")
                || e.scene_id.starts_with("canopy--"))
                && !selection.ids.iter().any(|id| id == &e.scene_id)
        })
        .cloned()
        .collect();
    if extra_camp_entries.is_empty() {
        return;
    }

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
            fetch_verified_asset(&extra.scene_id, url, want, allowlist, 16 * 1024 * 1024, None)
                .await
                .ok()
                .map(|(b, _)| (b, false))
        };
        if let Some((raw, from_cache)) = fetched_opt {
            if super::super::admission::check(&extra.scene_id, &raw).is_ok()
                && super::super::textures::verify_asset(
                    &extra.scene_id,
                    &raw,
                    &scene.textures,
                    material_registry,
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
                let placements = scene
                    .assets
                    .iter()
                    .find(|a| a.id == extra.scene_id)
                    .map(|a| a.placements.as_slice())
                    .unwrap_or(&[]);
                let _ = super::slot_sync::with_slot_tracker_mut(|tracker| {
                    tracker.upsert_slot(
                        portal,
                        &extra.scene_id,
                        &raw,
                        want,
                        colour,
                        0,
                        placements,
                    )
                });
                assets.push(&obj);
                *total_bytes += raw.len();
                asset_receipts.push(json!({"id":extra.scene_id,"sha256":want,"streamed":true}));
                selection.ids.push(extra.scene_id.clone());
                appended_any = true;
            }
        }
    }
    if appended_any {
        super::slot_sync::with_slot_tracker_mut(|tracker| {
            tracker.remove_slot(portal, "prototype-eucalyptus-lush-mid");
            tracker.remove_slot(portal, "prototype-eucalyptus-lush-near");
            tracker.remove_slot(portal, "canberra-reference-terrain");
        });
        let pipe_js = portal.shader_pipeline_receipt();
        let material_pipeline = js_sys::JSON::stringify(&pipe_js)
            .ok()
            .and_then(|s| s.as_string())
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .is_some_and(|v| matches!(v["backend"].as_str(), Some("webgpu" | "webgl2")));
        let next_receipt = super::slot_sync::with_slot_tracker_mut(|tracker| {
            tracker.build_receipt_value(portal, 0, material_pipeline)
        });
        if let Ok(re_up) = js_sys::JSON::parse(&next_receipt.to_string()) {
            *uploaded = re_up;
            *upload_receipt = next_receipt;
            selection
                .ids
                .retain(|id| id != "prototype-eucalyptus-lush-mid");
        }
    }
}
