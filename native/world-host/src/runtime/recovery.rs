// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Non-destructive WebGPU/WebGL2 `device.lost` recovery and diagnostics flag.
//! Drops the `RefCell` borrow before every async fetch/re-init and re-uploads
//! all resident EWM slots via `slot_sync` (`add_asset_slot` / `set_slot_instances`)
//! while keeping `requestAnimationFrame` alive continuously.

use super::*;

#[derive(Default)]
pub(super) struct GraphicsRecoveryState {
    pub(super) in_flight: bool,
    pub(super) last_attempt_ms: f64,
    pub(super) attempts: u32,
}

thread_local! {
    pub(super) static GRAPHICS_RECOVERY_STATE: RefCell<GraphicsRecoveryState> =
        RefCell::new(GraphicsRecoveryState::default());
}

fn set_recovery_in_flight_flag(in_flight: bool) {
    let Some(win) = web_sys::window() else { return };
    let obj = js_sys::Reflect::get(&win, &"__webizenGraphics".into())
        .ok()
        .filter(|v| v.is_object())
        .unwrap_or_else(|| js_sys::Object::new().into());
    let _ = js_sys::Reflect::set(&obj, &"recovery_in_flight".into(), &JsValue::from_bool(in_flight));
    let _ = js_sys::Reflect::set(&win, &"__webizenGraphics".into(), &obj);
}

struct RecoveryFlightGuard;
impl Drop for RecoveryFlightGuard {
    fn drop(&mut self) {
        GRAPHICS_RECOVERY_STATE.with(|st| st.borrow_mut().in_flight = false);
        set_recovery_in_flight_flag(false);
    }
}

thread_local! {
    static CONTEXT_LOST_CLOSURE: RefCell<Option<(HtmlCanvasElement, Closure<dyn FnMut(web_sys::Event)>)>> =
        RefCell::new(None);
}

/// Attach (or replace) a single leak-free `webglcontextlost` listener on the active canvas.
pub(super) fn install_context_lost_listener(canvas: &HtmlCanvasElement, state: &Shared) {
    CONTEXT_LOST_CLOSURE.with(|slot| {
        if let Some((old_c, old_cb)) = slot.borrow_mut().take() {
            let _ = old_c.remove_event_listener_with_callback(
                "webglcontextlost",
                old_cb.as_ref().unchecked_ref(),
            );
        }
        let state_cb = state.clone();
        let cb = Closure::wrap(Box::new(move |ev: web_sys::Event| {
            ev.prevent_default();
            let notified = if let Ok(mut w) = state_cb.try_borrow_mut() {
                let _ = w.portal.notify_graphics_context_lost();
                true
            } else {
                false
            };
            if !notified {
                let spawn_now = GRAPHICS_RECOVERY_STATE.with(|st| {
                    let mut st = st.borrow_mut();
                    if st.in_flight {
                        false
                    } else {
                        st.in_flight = true;
                        st.attempts = st.attempts.saturating_add(1);
                        true
                    }
                });
                if spawn_now {
                    set_recovery_in_flight_flag(true);
                    let rs = state_cb.clone();
                    spawn_local(async move {
                        recover_graphics_device(rs).await;
                    });
                }
            }
        }) as Box<dyn FnMut(web_sys::Event)>);
        let _ = canvas.add_event_listener_with_callback("webglcontextlost", cb.as_ref().unchecked_ref());
        *slot.borrow_mut() = Some((canvas.clone(), cb));
    });
}

#[derive(Clone, Debug)]
pub(super) struct RecoverySlotDescriptor {
    pub(super) id: String,
    pub(super) url: String,
    pub(super) sha256: String,
    pub(super) colour: [f32; 4],
    pub(super) placements: Vec<instances::Placement>,
    pub(super) lod_level: u8,
}

struct PreparedRecoveryTexture {
    url: String,
    digest: [u8; 32],
    mime_type: String,
    role: u8,
    cutoff: f32,
    bytes: Vec<u8>,
}

struct PreparedRecoverySlot {
    desc: RecoverySlotDescriptor,
    bytes: Vec<u8>,
}

struct RecoverySnapshot {
    old_canvas: HtmlCanvasElement,
    canvas_only: bool,
    textures: Vec<textures::Texture>,
    slots: Vec<RecoverySlotDescriptor>,
    celestial_js_assets: Option<js_sys::Array>,
    resident_js_assets: Option<js_sys::Array>,
}

pub(super) fn should_attempt_recovery(in_flight: bool, stamp_ms: f64, last_attempt_ms: f64) -> bool {
    !in_flight && (stamp_ms - last_attempt_ms) >= 750.0
}

pub(super) fn dedup_recovery_textures(
    primary: &[textures::Texture],
    extra: &[textures::Texture],
) -> Vec<textures::Texture> {
    let mut seen: BTreeSet<(String, u8, u32)> = BTreeSet::new();
    let mut out = Vec::with_capacity(primary.len() + extra.len());
    for tex in primary.iter().chain(extra.iter()) {
        let cutoff = tex.cutoff.unwrap_or(0.5);
        if !cutoff.is_finite() || !(0.0..=1.0).contains(&cutoff) { continue; }
        let key = (tex.sha256.trim().to_ascii_lowercase(), tex.role, cutoff.to_bits());
        if seen.insert(key) { out.push(tex.clone()); }
    }
    out
}

pub(super) fn merge_recovery_slots(
    scene_assets: &[Asset],
    ewm_entries: &[(String, String, String)],
    ewm_colours: &[(String, [f32; 4])],
) -> Vec<RecoverySlotDescriptor> {
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut out = Vec::with_capacity(scene_assets.len() + ewm_entries.len());
    for asset in scene_assets {
        if asset.id.is_empty() || asset.url.is_empty() || !seen.insert(asset.id.clone()) { continue; }
        let live_placements = stream::slot_sync::with_slot_tracker_mut(|tr| {
            tr.placements_for(&asset.id).map(|p| p.to_vec())
        });
        out.push(RecoverySlotDescriptor {
            id: asset.id.clone(),
            url: asset.url.clone(),
            sha256: asset.sha256.trim().to_ascii_lowercase(),
            colour: asset.colour,
            placements: live_placements.unwrap_or_else(|| asset.placements.clone()),
            lod_level: 0,
        });
    }
    for (scene_id, url, sha256) in ewm_entries {
        if scene_id.is_empty() || url.is_empty() || !seen.insert(scene_id.clone()) { continue; }
        let colour = ewm_colours
            .iter()
            .find(|(id, _)| id == scene_id)
            .map(|(_, c)| *c)
            .unwrap_or([1.0, 1.0, 1.0, 1.0]);
        let (placements, lod_level) = stream::slot_sync::with_slot_tracker_mut(|tr| {
            tr.get(scene_id)
                .map(|t| (t.placements.clone(), t.lod_level))
                .unwrap_or_else(|| (Vec::new(), 0))
        });
        out.push(RecoverySlotDescriptor {
            id: scene_id.clone(),
            url: url.clone(),
            sha256: sha256.trim().to_ascii_lowercase(),
            colour,
            placements,
            lod_level,
        });
    }
    out
}

pub(super) fn diagnostics_requested() -> bool {
    let Some(win) = web_sys::window() else { return false };
    if js_sys::Reflect::get(&win, &"__webizenDiag".into()).ok().and_then(|v| v.as_bool()).unwrap_or(false) {
        return true;
    }
    win.location()
        .search()
        .ok()
        .map(|q| {
            q.trim_start_matches('?').split('&').any(|pair| {
                matches!(pair, "diag=1" | "diag=true" | "diagnostics=1" | "diagnostics=true" | "gpu-timing=1" | "proof=1")
            })
        })
        .unwrap_or(false)
}

fn clone_fresh_canvas_in_dom(old_canvas: &HtmlCanvasElement) -> HtmlCanvasElement {
    let Ok(el) = doc().create_element("canvas") else { return old_canvas.clone() };
    let Ok(fresh) = el.dyn_into::<HtmlCanvasElement>() else { return old_canvas.clone() };
    fresh.set_width(old_canvas.width().max(1));
    fresh.set_height(old_canvas.height().max(1));
    let names = old_canvas.get_attribute_names();
    for idx in 0..names.length() {
        if let Some(name) = names.get(idx).as_string() {
            if let Some(val) = old_canvas.get_attribute(&name) {
                let _ = fresh.set_attribute(&name, &val);
            }
        }
    }
    if let Some(parent) = old_canvas.parent_node() { let _ = parent.replace_child(&fresh, old_canvas); }
    fresh
}

async fn fetch_recovery_textures(textures: &[textures::Texture]) -> Vec<PreparedRecoveryTexture> {
    let mut prepared = Vec::with_capacity(textures.len());
    for tex in textures {
        if tex.role > 3
            || !matches!(
                tex.mime_type.as_str(),
                "image/png" | "image/jpeg" | "image/ktx2" | "application/vnd.qualia.emf"
            )
        {
            continue;
        }
        let cutoff = tex.cutoff.unwrap_or(0.5);
        if !cutoff.is_finite() || !(0.0..=1.0).contains(&cutoff) { continue; }
        let Some(expected) = verified_digest::VerifiedSha256::from_hex(&tex.sha256)
            .ok().or_else(|| federation::resolve_in_repo_manifest_digest(&tex.url, &tex.url)) else { continue };
        let Ok(encoded) = bytes(&tex.url, 16 * 1024 * 1024).await else { continue };
        if !expected.verify_bytes(&encoded) { continue; }
        if tex.mime_type == textures::EMF_MIME || encoded.starts_with(textures::EMF_MAGIC) {
            if let Ok(conv) = textures::decode_emf_to_rgba(&encoded, tex.role) {
                prepared.push(PreparedRecoveryTexture { url: tex.url.clone(), digest: *expected.as_bytes(), mime_type: "image/png".to_string(), role: tex.role, cutoff, bytes: conv.encoded_png });
            }
            continue;
        }
        prepared.push(PreparedRecoveryTexture { url: tex.url.clone(), digest: *expected.as_bytes(), mime_type: tex.mime_type.clone(), role: tex.role, cutoff, bytes: encoded });
    }
    prepared
}

async fn fetch_recovery_slots(slots: &[RecoverySlotDescriptor]) -> Vec<PreparedRecoverySlot> {
    let mut prepared = Vec::with_capacity(slots.len());
    for slot in slots {
        if slot.url.starts_with("/drop/") { continue; }
        let Some(expected) = verified_digest::VerifiedSha256::from_hex(&slot.sha256)
            .ok()
            .or_else(|| verified_digest::VerifiedSha256::from_hex(&cartridge_expected_sha256(&slot.id)).ok())
            .or_else(|| federation::resolve_in_repo_manifest_digest(&slot.id, &slot.url)) else { continue };
        let expected_hex = expected.to_hex();
        let cached = stream::cache::cache_get_verified(&slot.url, &expected_hex).await;
        let raw = match cached {
            Some(b) if expected.verify_bytes(&b) => Some(b),
            _ => bytes(&slot.url, 64 * 1024 * 1024).await.ok().filter(|b| expected.verify_bytes(b)),
        };
        if let Some(raw_bytes) = raw {
            let mut desc = slot.clone();
            desc.sha256 = expected_hex;
            prepared.push(PreparedRecoverySlot { desc, bytes: raw_bytes });
        }
    }
    prepared
}

fn collect_snapshot_from_world(w: &World) -> RecoverySnapshot {
    let tracked_lods = stream::slot_sync::with_slot_tracker_mut(|tr| tr.slot_ids_and_lods());
    let (ewm_textures, ewm_entries, ewm_colours) = if let Some(ewm) = w.ewm.as_ref() {
        let entries: Vec<_> = ewm.selection.ids.iter()
            .filter(|id| tracked_lods.is_empty() || tracked_lods.contains_key(*id))
            .filter_map(|id| ewm.catalog.entries.iter().find(|e| &e.scene_id == id))
            .map(|e| (e.scene_id.clone(), e.url.clone(), e.sha256.clone()))
            .collect();
        (ewm.textures.as_slice(), entries, ewm.colours.as_slice())
    } else {
        (&[][..], Vec::new(), &[][..])
    };
    let resident_assets: Vec<Asset> = if tracked_lods.is_empty() {
        w.scene.assets.clone()
    } else {
        w.scene.assets.iter().filter(|a| tracked_lods.contains_key(&a.id)).cloned().collect()
    };
    let mut slots = merge_recovery_slots(&resident_assets, &ewm_entries, ewm_colours);
    for slot in &mut slots {
        if let Some(&lod) = tracked_lods.get(&slot.id) { slot.lod_level = lod; }
    }
    RecoverySnapshot {
        old_canvas: w.canvas.clone(),
        canvas_only: w.portal.graphics_recovery_canvas_only(),
        textures: dedup_recovery_textures(&w.scene.textures, ewm_textures),
        slots,
        celestial_js_assets: w.celestial_js_assets.clone(),
        resident_js_assets: w.resident_js_assets.clone(),
    }
}

pub(super) async fn recover_graphics_device(state: Shared) {
    set_recovery_in_flight_flag(true);
    let _guard = RecoveryFlightGuard;
    while doc().hidden() {
        let sleep = js_sys::Promise::new(&mut |resolve, _reject| {
            if let Some(win) = web_sys::window() {
                let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 200);
            }
        });
        let _ = JsFuture::from(sleep).await;
    }

    // Phase A: Snapshot descriptors while borrowing, then drop RefCell borrow before any `.await`.
    let mut snapshot: Option<RecoverySnapshot> = None;
    for _ in 0..12 {
        if let Ok(w) = state.try_borrow() {
            snapshot = Some(collect_snapshot_from_world(&w));
            break;
        }
        ewm_jobs::yield_macrotask().await;
    }
    let Some(snapshot) = snapshot else { return };

    // Phase B: Rebuild graphics backend and fetch/verify assets with zero borrow held.
    let canvas_id = snapshot.old_canvas.id();
    let replaced_canvas = clone_fresh_canvas_in_dom(&snapshot.old_canvas);
    let mut selected_backend = String::from("canvas2d");
    if !snapshot.canvas_only {
        if let Ok(report) = graphics::initialise(replaced_canvas.clone()).await {
            if let Some(b) = report["selected_backend"].as_str().filter(|s| !s.is_empty()) {
                selected_backend = b.to_string();
            }
        }
    }
    let active_canvas = if !canvas_id.is_empty() {
        doc().get_element_by_id(&canvas_id).and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok()).unwrap_or(replaced_canvas)
    } else {
        replaced_canvas
    };
    let (prepared_textures, prepared_slots) = if matches!(selected_backend.as_str(), "webgpu" | "webgl2") {
        let mut tex = fetch_recovery_textures(&snapshot.textures).await;
        let slots = if snapshot.celestial_js_assets.is_none() { fetch_recovery_slots(&snapshot.slots).await } else { Vec::new() };
        let loaded: BTreeSet<([u8; 32], u8)> = tex.iter().map(|t| (t.digest, t.role)).collect();
        let extra_refs: Vec<_> = slots.iter().flat_map(|s| {
            textures::collect_material_texture_refs(&s.bytes).into_iter().map(|(d, r, c)| (Some(s.desc.url.clone()), d, r, c))
        }).collect();
        if !extra_refs.is_empty() {
            for (d, mime, r, c, b) in textures::fetch_catchment_textures_with_kingdoms(&extra_refs, &loaded, &std::collections::BTreeMap::new()).await {
                let hex: String = d.iter().map(|x| format!("{x:02x}")).collect();
                tex.push(PreparedRecoveryTexture { url: format!("sha256:{hex}"), digest: d, mime_type: mime.to_string(), role: r, cutoff: c, bytes: b });
            }
        }
        (tex, slots)
    } else {
        (Vec::new(), Vec::new())
    };

    // Phase C: Re-acquire borrow synchronously (no `.await` inside borrow) and re-upload all resident slots.
    let mut rebind_input = false;
    let mut slots_restored = 0usize;
    let mut tex_error: Option<String> = None;
    for _ in 0..16 {
        if let Ok(mut w) = state.try_borrow_mut() {
            let (w_px, h_px) = (active_canvas.width().max(1), active_canvas.height().max(1));
            w.canvas = active_canvas.clone();
            w.portal.complete_graphics_recovery(&selected_backend);
            let _ = w.portal.resize(active_canvas.clone(), w_px, h_px);
            rebind_input = true;

            if matches!(selected_backend.as_str(), "webgpu" | "webgl2") {
                for tex in &prepared_textures {
                    let res = w.portal.load_texture_encoded(&tex.digest, &tex.mime_type, tex.role, tex.cutoff, &tex.bytes)
                        .map_err(|e| e.as_string().unwrap_or_else(|| format!("{e:?}")));
                    if let Err(reason) = crate::boot_policy::check_fail_closed_texture_admission(&tex.url, res) {
                        tex_error = Some(reason.clone());
                        w.receipt["texture_admission_error"] = json!(reason);
                        break;
                    }
                }
                if tex_error.is_none() {
                    let settings = w.receipt["presentation_settings"].clone();
                    if let Some(sun) = settings["sun"].as_array().filter(|s| s.len() >= 5) {
                        w.portal.set_lighting(
                            sun[0].as_f64().unwrap_or(-0.48) as f32,
                            sun[1].as_f64().unwrap_or(0.62) as f32,
                            sun[2].as_f64().unwrap_or(0.42) as f32,
                            sun[3].as_f64().unwrap_or(1.86) as f32,
                            sun[4].as_f64().unwrap_or(0.26) as f32,
                        );
                    }
                    if let Some(ev) = settings["exposure_ev"].as_f64().filter(|v| v.is_finite()) {
                        w.portal.set_exposure_compensation((ev as f32).clamp(-8.0, 8.0));
                    }
                    let mut terrain_restored = false;
                    if let Some(celestial) = snapshot.celestial_js_assets.clone() {
                        if let Ok(uploaded) = w.portal.load_scene_assets(&celestial) {
                            if let Ok(Some(s)) = js_sys::JSON::stringify(&uploaded).map(|j| j.as_string()) {
                                if let Ok(val) = serde_json::from_str::<Value>(&s) { w.upload = val; }
                            }
                        }
                    } else if !prepared_slots.is_empty() {
                        let mut refused = 0u64;
                        let receipt = stream::slot_sync::with_slot_tracker_mut(|tracker| {
                            tracker.clear_local();
                            for slot in &prepared_slots {
                                if slot.desc.id.contains("terrain") {
                                    terrain_restored = true;
                                }
                                match tracker.upsert_slot(
                                    &mut w.portal,
                                    &slot.desc.id,
                                    &slot.bytes,
                                    &slot.desc.sha256,
                                    slot.desc.colour,
                                    slot.desc.lod_level,
                                    &slot.desc.placements,
                                ) {
                                    Ok(_) => slots_restored += 1,
                                    Err(_) => refused = refused.saturating_add(1),
                                }
                            }
                            tracker.build_receipt_value(&w.portal, refused, true)
                        });
                        w.upload = receipt;
                    } else if let Some(resident) = snapshot.resident_js_assets.clone() {
                        if let Ok(uploaded) = w.portal.load_scene_assets(&resident) {
                            if let Ok(Some(s)) = js_sys::JSON::stringify(&uploaded).map(|j| j.as_string()) {
                                if let Ok(val) = serde_json::from_str::<Value>(&s) { w.upload = val; }
                            }
                        }
                    }
                    if terrain_restored {
                        let center_xz = [w.camera.target[0] as f32, w.camera.target[2] as f32];
                        terrain_grid::sync_portal_biome_grass_from_active_terrain(&mut w.portal, center_xz, 0.94);
                    }
                    if let Some(ref mut ewm) = w.ewm { ewm.enhancement_pending = true; }
                    if !w.water_hidden_for_space {
                        if let Some(water) = w.scene.water.clone() { let _ = apply_scene_water(&mut w.portal, &water, &settings); }
                    }
                    instances::invalidate_fast_pack_cache();
                    if !w.upload.is_null() {
                        let cam_xz = [w.camera.target[0] as f64, w.camera.target[2] as f64];
                        let (scene_snap, upload_snap, macros_snap) = (w.scene.clone(), w.upload.clone(), w.macros.clone());
                        let _ = instances::bind_resident_culled_fast(&mut w.portal, &scene_snap, &upload_snap, macros_snap.as_ref(), cam_xz);
                    }
                    let _ = set_camera(&mut w);
                    w.receipt["graphics_backend"] = json!(selected_backend);
                    w.receipt["backend"] = json!(selected_backend);
                }
            }
            break;
        }
        ewm_jobs::yield_macrotask().await;
    }

    if let Some(reason) = tex_error {
        fail(&err(&reason));
        return;
    }
    if rebind_input {
        install_context_lost_listener(&active_canvas, &state);
        let _ = input::install_input(&state);
    }
    stream::hooks::mark_graphics_recovered_rehydrate();
    stream::request_coalesced_force_tick();
    text("native-world-status", &format!("3D scene restored ({selected_backend}, {slots_restored} slots re-uploaded)."));
    ui::emit_custom_event(
        "webizen:graphics-recover",
        &json!({ "phase": "restored", "backend": selected_backend, "textures_restored": prepared_textures.len(), "slots_restored": slots_restored }),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_throttle_and_dedup_preserve_unique_descriptors() {
        assert!(!should_attempt_recovery(true, 10_000.0, 0.0));
        assert!(!should_attempt_recovery(false, 1_200.0, 1_000.0));
        assert!(should_attempt_recovery(false, 1_800.0, 1_000.0));

        let t1 = textures::Texture { url: "/a.png".into(), sha256: "AA".repeat(32), mime_type: "image/png".into(), role: 0, cutoff: Some(0.5) };
        let t1_dup = textures::Texture { url: "/a-copy.png".into(), sha256: "aa".repeat(32), mime_type: "image/png".into(), role: 0, cutoff: Some(0.5) };
        let t2 = textures::Texture { url: "/b.png".into(), sha256: "bb".repeat(32), mime_type: "image/png".into(), role: 1, cutoff: None };
        let merged = dedup_recovery_textures(&[t1], &[t1_dup, t2]);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].url, "/a.png");
        assert_eq!(merged[1].url, "/b.png");
    }

    #[test]
    fn merge_recovery_slots_combines_scene_assets_and_ewm_entries_without_duplicates() {
        let scene_assets = vec![Asset { id: "terrain".into(), url: "/terrain.10d".into(), colour: [0.5, 0.6, 0.4, 1.0], sha256: "11".repeat(32), placements: Vec::new() }];
        let ewm_entries = vec![("terrain".into(), "/terrain-dup.10d".into(), "11".repeat(32)), ("gum-tree".into(), "/gum.10d".into(), "22".repeat(32))];
        let ewm_colours = vec![("gum-tree".into(), [0.2, 0.4, 0.2, 1.0])];
        let slots = merge_recovery_slots(&scene_assets, &ewm_entries, &ewm_colours);
        assert_eq!(slots.len(), 2);
        assert_eq!(slots[0].id, "terrain");
        assert_eq!(slots[1].id, "gum-tree");
    }
}
