//! Dynamic WASM World-Pack auto-boot and CustomEvent listeners for packs, roles, Vibe scripts, social, and assets.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(super) fn install_dynamic_pack_listeners(state: &Shared, win: &web_sys::Window) -> Result<(), JsValue> {
    // Dynamic WASM World-Pack (.q42 + .vibe) auto-boot + zero-JSON 30 cm World Grid runtime (v1.1)
    // plus deterministic ephemeris hook (`__webizenSetTimeUtc`) & `?region=` routing (`SOTA-07`/`08`).
    let dw_boot = PLAY_BRIDGE.with(|b| b.borrow().dynamic_world.clone());
    {
        let query_region = super::super::world_grid::parse_region_query_params();
        let query_utc = super::super::ui::parse_utc_query_param()
            .unwrap_or(1_792_031_400.0);
        let init_route = query_region.as_ref().map(|(slug, la, lo)| {
            continuum_open_earth_hooks::resolve_global_place_route(slug, slug, *la, *lo)
        });
        if let Some(ref route) = init_route {
            super::super::world_grid::set_active_region_early(
                &route.regional_pack_id,
                route.target_wgs84[0],
                route.target_wgs84[1],
            );
        }
        if let Ok(mut w) = state.try_borrow_mut() {
            let (la, lo) = init_route
                .as_ref()
                .map(|r| (r.target_wgs84[0], r.target_wgs84[1]))
                .unwrap_or((
                    super::super::world_grid::zone_routing::COTTER_DATUM_LAT,
                    super::super::world_grid::zone_routing::COTTER_DATUM_LON,
                ));
            super::super::ui::apply_time_of_day_utc(&mut w, la, lo, query_utc, 0.15);
        }
        let s_boot = state.clone();
        let dw_init = dw_boot.clone();
        spawn_local(async move {
            match fetch_and_mount_pack("/data/ewm/packs/civics-welfare/pack.q42.yaml", &s_boot, &dw_init).await {
                Ok(receipt) => publish_dynamic_world_receipt(&receipt),
                Err(e) => web_sys::console::warn_2(&"dynamic_world boot pack load failed:".into(), &e),
            }
            for (mod_id, mod_url, probe_fn, probe_args) in [
                (
                    "rig-workshop",
                    "/world/rig-workshop.vibe",
                    "workshop_initial",
                    vec![json!(0.0)],
                ),
                (
                    "statistics-sphere",
                    "/world/statistics-sphere.vibe",
                    "evaluate_standpoint",
                    vec![json!(2024.0), json!("RetrospectiveView"), json!("compare")],
                ),
            ] {
                if let Ok(raw) = super::super::bytes(mod_url, 128 * 1024).await {
                    let digest = crate::runtime::verified_digest::VerifiedSha256::compute(&raw).to_hex();
                    if let Ok(src) = String::from_utf8(raw) {
                        let (probe_ok, probe_res) = if let Ok(mut w) = s_boot.try_borrow_mut() {
                            match crate::policy::evaluate(&mut w.host, &src, probe_fn, &probe_args) {
                                Ok(v) => (true, Some(v)),
                                Err(e) => (false, Some(json!({ "error": e }))),
                            }
                        } else {
                            (false, None)
                        };
                        if mod_id == "rig-workshop" && probe_ok {
                            super::vehicles::workshop_vibe::set_live_workshop_vibe_source(src.clone());
                        }
                        let rec = crate::runtime::dynamic_world::LoadedVibeReceipt {
                            owner_id: mod_id.to_string(),
                            url: mod_url.to_string(),
                            sha256: digest,
                            bytes: src.len(),
                            probe_fn: Some(probe_fn.to_string()),
                            probe_ok,
                            probe_result: probe_res,
                        };
                        let receipt = {
                            let mut dw = dw_init.borrow_mut();
                            dw.register_vibe_module(mod_id, src, rec);
                            dw.receipt_json()
                        };
                        publish_dynamic_world_receipt(&receipt);
                    }
                }
            }
            if let Some(ref route) = init_route {
                if !route.uses_cotter_local_mosaic {
                    super::super::world_grid::regional_render::apply_regional_pack_to_world(
                        &s_boot, route.clone(),
                    ).await;
                    return;
                }
            }
            if let Err(e) = super::super::world_grid::boot_world_grid_runtime(&s_boot).await {
                web_sys::console::warn_2(&"world_grid v1.1 boot failed:".into(), &e);
            }
        });
    }

    let s_pack = state.clone();
    let dw_pack = dw_boot.clone();
    event(win.unchecked_ref(), "webizen:pack-select", move |e| {
        let Some(pack_id) = event_detail(&e).and_then(|d| detail_str(&d, "pack_id")) else {
            return;
        };
        let safe_id: String = pack_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        if safe_id.is_empty() || safe_id == "free-roam" {
            let receipt = dw_pack.borrow().receipt_json();
            publish_dynamic_world_receipt(&receipt);
            return;
        }
        let s_inner = s_pack.clone();
        let dw_inner = dw_pack.clone();
        spawn_local(async move {
            let url = format!("/data/ewm/packs/{safe_id}/pack.q42.yaml");
            if let Ok(receipt) = fetch_and_mount_pack(&url, &s_inner, &dw_inner).await {
                publish_dynamic_world_receipt(&receipt);
            }
        });
    })?;

    let dw_role = dw_boot.clone();
    event(win.unchecked_ref(), "webizen:role-select", move |e| {
        let Some(detail) = event_detail(&e) else {
            return;
        };
        let pack_id = detail_str(&detail, "pack_id").unwrap_or_else(|| "civics-welfare".into());
        let Some(role_id) = detail_str(&detail, "role_id") else {
            return;
        };
        let ts = js_sys::Date::new_0().to_iso_string().as_string().unwrap_or_default();
        let mut dw = dw_role.borrow_mut();
        if dw.select_role(&pack_id, &role_id, &ts).is_ok() {
            let receipt = dw.receipt_json();
            let journal_summary = dw.journal.export_summary_event_json();
            drop(dw);
            publish_dynamic_world_receipt(&receipt);
            super::super::ui::emit_custom_event("webizen:journal-update", &journal_summary);
        }
    })?;

    let dw_dec = dw_boot.clone();
    event(win.unchecked_ref(), "webizen:decision-propose", move |e| {
        let Some(detail) = event_detail(&e) else {
            return;
        };
        let pack_id = detail_str(&detail, "pack_id").unwrap_or_else(|| "civics-welfare".into());
        let (Some(scenario_id), Some(node_id), Some(choice_id)) = (
            detail_str(&detail, "scenario_id"),
            detail_str(&detail, "node_id"),
            detail_str(&detail, "choice_id"),
        ) else {
            return;
        };
        let ts = js_sys::Date::new_0().to_iso_string().as_string().unwrap_or_default();
        let mut dw = dw_dec.borrow_mut();
        if let Ok(decision_receipt) =
            dw.propose_decision(&pack_id, &scenario_id, &node_id, &choice_id, &ts)
        {
            let _ = super::super::journal::wasm_storage::save_to_local_storage(&dw.journal);
            let dw_receipt = dw.receipt_json();
            let journal_summary = dw.journal.export_summary_event_json();
            drop(dw);
            publish_dynamic_world_receipt(&dw_receipt);
            super::super::ui::emit_custom_event("webizen:decision-receipt", &decision_receipt.to_event_json());
            super::super::ui::emit_custom_event("webizen:journal-update", &journal_summary);
        }
    })?;

    let s_vibe = state.clone();
    let dw_vibe = dw_boot.clone();
    event(win.unchecked_ref(), "webizen:vibe-eval", move |e| {
        let Some(detail) = event_detail(&e) else {
            return;
        };
        let pack_id = detail_str(&detail, "pack_id").unwrap_or_else(|| "civics-welfare".into());
        let Some(fn_name) = detail_str(&detail, "fn_name") else {
            return;
        };
        let args_val: Vec<Value> = js_sys::Reflect::get(&detail, &"args".into())
            .ok()
            .and_then(|v| js_sys::JSON::stringify(&v).ok())
            .and_then(|s| s.as_string())
            .and_then(|s| serde_json::from_str::<Vec<Value>>(&s).ok())
            .unwrap_or_default();
        let src = dw_vibe.borrow().vibe_sources.get(&pack_id).cloned();
        if let Some(source) = src {
            if let Ok(mut w) = s_vibe.try_borrow_mut() {
                let outcome = match crate::policy::evaluate(&mut w.host, &source, &fn_name, &args_val) {
                    Ok(result) => json!({ "pack_id": pack_id, "fn_name": fn_name, "ok": true, "result": result }),
                    Err(error) => json!({ "pack_id": pack_id, "fn_name": fn_name, "ok": false, "error": error }),
                };
                super::super::ui::emit_custom_event("webizen:vibe-result", &outcome);
            }
        }
    })?;

    let s_social = state.clone();
    let dw_social = dw_boot.clone();
    event(win.unchecked_ref(), "webizen:contribution-mount", move |e| {
        let Some(detail) = event_detail(&e) else {
            return;
        };
        let consented = detail_bool(&detail, "consented").unwrap_or(false);
        let raw_opt = js_sys::Reflect::get(&detail, &"contribution".into())
            .ok()
            .and_then(|v| {
                v.as_string()
                    .or_else(|| js_sys::JSON::stringify(&v).ok().and_then(|s| s.as_string()))
            });
        let Some(raw) = raw_opt else {
            return;
        };
        if let Ok(contrib) = WorldContribution::from_yaml_ld(&raw) {
            let mut dw = dw_social.borrow_mut();
            if consented {
                dw.social.grant_consent(&contrib.contributor.identifier);
            }
            let anchor = contrib.anchor_enu_m.clone();
            let meshes = contrib.artifacts.meshes_10d.clone();
            let bundle_hmc = contrib.artifacts.bundle_hmc.clone();
            let contrib_id = contrib.id.clone();
            let yaw = contrib.yaw_rad;
            if let Ok(mount_receipt) = dw.social.mount(contrib) {
                let dw_receipt = dw.receipt_json();
                drop(dw);
                publish_dynamic_world_receipt(&dw_receipt);
                super::super::ui::emit_custom_event("webizen:contribution-mounted", &mount_receipt);

                // Stream any attached `.10d` or `.hmc` 3D geometry live into QualiaPortal!
                if !meshes.is_empty() || bundle_hmc.is_some() {
                    let s_m = s_social.clone();
                    let dw_m = dw_social.clone();
                    spawn_local(async move {
                        let ax = anchor.first().copied().unwrap_or(0.0);
                        let az = anchor.get(1).copied().unwrap_or(0.0);
                        let ground_y = PLAY_BRIDGE.with(|b| {
                            b.borrow()
                                .drive_region
                                .as_ref()
                                .map(|r| r.height(ax, az))
                                .unwrap_or_else(|| live_ground_at(ax, az, None))
                        });
                        for m in meshes {
                            let off = m.offset_enu_m.unwrap_or([0.0, 0.0, 0.0]);
                            let half = (yaw + m.yaw_rad) * 0.5;
                            let asset = super::super::Asset {
                                id: format!("social-{}-{}", contrib_id, m.id),
                                url: m.url,
                                colour: [1.0, 1.0, 1.0, 1.0],
                                sha256: m.sha256,
                                placements: vec![super::super::instances::Placement {
                                    id: format!("social-pl-{}-{}", contrib_id, m.id),
                                    translation: [ax + off[0], ground_y + off[1], az + off[2]],
                                    rotation: [0.0, half.sin(), 0.0, half.cos()],
                                    scale: [m.scale, m.scale, m.scale],
                                }],
                            };
                            let _ = super::super::dynamic_world::fetch_and_mount_dynamic_mesh(
                                &contrib_id,
                                asset,
                                m.triangles,
                                &s_m,
                                &dw_m,
                            )
                            .await;
                        }
                        if let Some(hmc) = bundle_hmc {
                            let half = yaw * 0.5;
                            let asset = super::super::Asset {
                                id: format!("social-hmc-{}", contrib_id),
                                url: hmc.url,
                                colour: [1.0, 1.0, 1.0, 1.0],
                                sha256: hmc.sha256,
                                placements: vec![super::super::instances::Placement {
                                    id: format!("social-pl-hmc-{}", contrib_id),
                                    translation: [ax, ground_y, az],
                                    rotation: [0.0, half.sin(), 0.0, half.cos()],
                                    scale: [1.0, 1.0, 1.0],
                                }],
                            };
                            let _ = super::super::dynamic_world::fetch_and_mount_dynamic_mesh(
                                &contrib_id,
                                asset,
                                0,
                                &s_m,
                                &dw_m,
                            )
                            .await;
                        }
                    });
                }
            }
        }
    })?;

    let s_asset = state.clone();
    let dw_asset = dw_boot.clone();
    event(win.unchecked_ref(), "webizen:asset-mount", move |e| {
        let Some(detail) = event_detail(&e) else {
            return;
        };
        let owner_id = detail_str(&detail, "owner_id").unwrap_or_else(|| "dynamic-world".into());
        let raw_json = js_sys::Reflect::get(&detail, &"asset".into())
            .ok()
            .and_then(|v| js_sys::JSON::stringify(&v).ok())
            .and_then(|s| s.as_string());
        let Some(raw) = raw_json else {
            return;
        };
        if let Ok(asset) = serde_json::from_str::<super::super::Asset>(&raw) {
            let s_m = s_asset.clone();
            let dw_m = dw_asset.clone();
            spawn_local(async move {
                if let Ok(rec) = super::super::dynamic_world::fetch_and_mount_dynamic_mesh(
                    &owner_id, asset, 0, &s_m, &dw_m,
                )
                .await
                {
                    if let Ok(val) = serde_json::to_value(&rec) {
                        super::super::ui::emit_custom_event("webizen:asset-mounted", &val);
                    }
                }
            });
        }
    })?;
    Ok(())
}
