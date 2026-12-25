//! EWM tile window job planner and async admission runner.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;

pub(super) fn take_ewm_tile_job(w: &mut World) -> Result<Option<EwmTileJob>, JsValue> {
    if locomotion::current_regime() != ocs_frames::ScaleRegime::LocalEnu
        || w.celestial_js_assets.is_some()
    {
        return Ok(None);
    }
    let target = w.camera.target;
    let yaw = w.camera.yaw;
    let pitch = w.camera.pitch;
    let ewm = match w.ewm.as_mut() {
        Some(ewm) => ewm,
        None => return Ok(None),
    };
    let place_id = if ewm.selection.place_id.is_empty() {
        "field-studio".to_string()
    } else {
        ewm.selection.place_id.clone()
    };
    if place_id == "earth-solar-orbit" || ewm.catchment_owns_window {
        return Ok(None);
    }
    let change = stream::selection::plan_place_change(
        &ewm.catalog,
        &place_id,
        target,
        yaw,
        pitch,
        &ewm.selection.ids,
    );
    let pending = ewm.enhancement_pending;
    let tile_moved = stream::selection::tile_changed(ewm.selection.tile, change.window.tile);
    if !pending && !tile_moved && change.omitted.is_empty() && change.missing.is_empty() {
        return Ok(None);
    }
    if ewm.busy.swap(true, Ordering::SeqCst) {
        ewm.enhancement_pending = true;
        return Ok(None);
    }
    if let Some(prev) = ewm.abort.borrow_mut().take() {
        stream::selection::abort_in_flight(Some(prev.as_ref()));
    }
    ewm.enhancement_pending = false;
    let admit_place_volume = ewm.place_volume_pending;
    ewm.place_volume_pending = false;
    let controller = match AbortController::new() {
        Ok(controller) => Rc::new(controller),
        Err(e) => {
            ewm.busy.store(false, Ordering::SeqCst);
            ewm.enhancement_pending = true;
            ewm.place_volume_pending = admit_place_volume;
            return Err(e);
        }
    };
    *ewm.abort.borrow_mut() = Some(controller.clone());
    let job = EwmTileJob {
        catalog: ewm.catalog.clone(),
        ids: change.window.ids,
        place_id: change.place_id,
        omitted: change.omitted,
        admit_place_volume,
        colours: ewm.colours.clone(),
        textures: ewm.textures.clone(),
        tile: change.window.tile,
        busy: ewm.busy.clone(),
        controller,
    };
    ewm.selection.tile = job.tile;
    Ok(Some(job))
}

pub(super) async fn yield_macrotask() {
    let promise = js_sys::Promise::new(&mut |resolve, _reject| {
        let _ = web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 0);
    });
    let _ = JsFuture::from(promise).await;
}

pub(super) async fn run_ewm_tile_job(state: Shared, job: EwmTileJob) {
    let mut place_volume = if job.admit_place_volume {
        if let Some(url) = boot::place_scene_volume_if_differs(&job.place_id) {
            bytes(&url, 16 * 1024 * 1024)
                .await
                .ok()
                .map(|raw| (url, raw))
        } else {
            None
        }
    } else {
        None
    };
    let prepared = match stream::selection::prepare_window(
        &job.catalog,
        &job.ids,
        job.controller.as_ref(),
        &job.colours,
        &job.textures,
    )
    .await
    {
        Ok(prepared) => prepared,
        Err(e) => {
            job.busy.store(false, Ordering::SeqCst);
            show_error(e);
            return;
        }
    };
    if prepared.assets.length() == 0 {
        job.busy.store(false, Ordering::SeqCst);
        return;
    }
    let mut prepared = Some(prepared);
    for _ in 0..16 {
        match state.try_borrow_mut() {
            Ok(mut w) => {
                if locomotion::current_regime() != ocs_frames::ScaleRegime::LocalEnu
                    || w.celestial_js_assets.is_some()
                {
                    job.busy.store(false, Ordering::SeqCst);
                    return;
                }
                if let Some((url, raw)) = place_volume.take() {
                    let name = url.rsplit('/').next().unwrap_or("place.q42");
                    match knowledge::admit(&mut w.host, &raw, "place", name).map_err(err) {
                        Ok(_) => {
                            w.receipt["ewm_place_volume"] = json!(url);
                        }
                        Err(e) => show_error(e),
                    }
                }
                let prepared = prepared.take().expect("prepared window still owned");
                match stream::selection::admit_prepared(&mut w.portal, prepared) {
                    Ok(live) => {
                        let scene = w.scene.clone();
                        let overlay = w.macros.clone();
                        w.upload = live.upload_receipt.clone();
                        w.receipt["upload"] = live.upload_receipt.clone();
                        match instances::bind_resident(
                            &mut w.portal,
                            &scene,
                            &live.upload_receipt,
                            overlay.as_ref(),
                        ) {
                            Ok(instance_receipt) => {
                                w.receipt["ewm_overlapping"] = json!(job.ids);
                                w.receipt["assets"] = json!(live.asset_receipts);
                                w.receipt["instances"] = instance_receipt;
                                w.receipt["ewm_live_tile"] =
                                    json!({"x": job.tile.0, "z": job.tile.1});
                                w.receipt["ewm_live_bytes"] = json!(live.total_bytes);
                                w.receipt["ewm_live_triangles"] = json!(live.declared_triangles);
                                w.receipt["ewm_triangle_mismatch"] =
                                    live.upload_receipt["triangle_mismatch"].clone();
                                let base: BTreeSet<String> = job
                                    .catalog
                                    .live_place_base(&job.place_id)
                                    .into_iter()
                                    .collect();
                                w.receipt["ewm_window"] = json!(job.ids.len());
                                w.receipt["ewm_enhancement"] = json!(job
                                    .ids
                                    .iter()
                                    .filter(|id| !base.contains(*id))
                                    .count());
                                w.receipt["ewm_live_place"] = json!(job.place_id);
                                w.receipt["ewm_live_place_base"] =
                                    json!(job.catalog.live_place_base(&job.place_id));
                                w.receipt["ewm_omitted"] = json!(job.omitted);
                                w.receipt["ewm_unload"] = json!(stream::selection::V1_UNLOAD);
                                w.receipt["asset_bytes"] = json!(live.total_bytes);
                                text(
                                    "native-world-status",
                                    "This view of the place now includes nearby enhancement.",
                                );
                                if let Some(ewm) = w.ewm.as_mut() {
                                    ewm.selection.ids = job.ids.clone();
                                    ewm.selection.tile = job.tile;
                                    ewm.selection.place_id = job.place_id.clone();
                                }
                            }
                            Err(e) => show_error(e),
                        }
                    }
                    Err(e) => show_error(e),
                }
                job.busy.store(false, Ordering::SeqCst);
                return;
            }
            Err(_) => yield_macrotask().await,
        }
    }
    job.busy.store(false, Ordering::SeqCst);
}
