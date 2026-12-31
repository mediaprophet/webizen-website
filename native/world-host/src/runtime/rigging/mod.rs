// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Live `SKL2` GPU skinning palette (`4,096` joints across WebGPU SSBO & WebGL2 `RGBA32F`)
//! and 13/13 Explorer IK + vehicle-exit joint-reset controller (`SOTA-10`, `REQ-RIG-01`, `REQ-RIG-02`).

pub mod explorer_ik;
pub mod skl2_palette;

#[cfg(test)]
mod tests;

use qualia_core_db::render::skeletal::Motor;
use std::cell::RefCell;

pub use explorer_ik::{
    euler_pitch_yaw_roll_to_motor, raycast_feet_on_bvh, solve_explorer_13_joint_ik,
    solve_seated_driver_joints, ExplorerIkController, ExplorerIkSolution, ExplorerJointDelta,
    FootContactPair, FootGroundContact, EXPLORER_IK_JOINTS, VEHICLE_EXIT_RESET_JOINTS,
};
pub use skl2_palette::{
    bone_palette_texel_coords, build_canonical_skl2_payload, pack_bone_palette_rgba32f,
    Skl2ActorSlotRecord, Skl2GpuPaletteRegistry, Skl2PaletteBackend, Skl2PalettePlan,
    Skl2RiggingTelemetry, BONE_PALETTE_TEX_HEIGHT, BONE_PALETTE_TEX_WIDTH,
    MAX_SKIN_PALETTE_JOINTS, MIN_SKIN_PALETTE_JOINTS,
};

#[derive(Default)]
pub(crate) struct RiggingRuntimeState {
    pub(crate) palette: Skl2GpuPaletteRegistry,
    pub(crate) explorer_ik: ExplorerIkController,
    pub(crate) pending_vehicle_exit_reset: Option<Vec<(&'static str, Motor)>>,
    pub(crate) last_ik_anim_s: f64,
    #[cfg(target_arch = "wasm32")]
    pub(crate) hooks_installed: bool,
}

thread_local! {
    pub(crate) static RIGGING_STATE: RefCell<RiggingRuntimeState> =
        RefCell::new(RiggingRuntimeState::default());
}

/// Cross-module integration hook called on vehicle dismount (`E`/`F` or `webizen:drive-toggle`):
/// resets the Explorer IK controller and queues all 26 identity joint resets (explicitly including
/// `head` and `pelvis_root`) for `character_placement.rs` to flush cleanly to `QualiaPortal`.
pub fn notify_vehicle_exit() {
    RIGGING_STATE.with(|s| {
        if let Ok(mut st) = s.try_borrow_mut() {
            let resets = st.explorer_ik.on_vehicle_exit();
            st.pending_vehicle_exit_reset = Some(resets);
        }
    });
}

/// Consume any pending 26-joint vehicle-exit identity reset queued by [`notify_vehicle_exit`].
pub fn consume_vehicle_exit_reset() -> Option<Vec<(&'static str, Motor)>> {
    RIGGING_STATE.with(|s| s.borrow_mut().pending_vehicle_exit_reset.take())
}

/// Compute exact elapsed `dt_s` since the previous Explorer IK update (never hardcoded `1/60`).
pub fn next_explorer_ik_dt_s(anim_s: f64) -> f32 {
    RIGGING_STATE.with(|s| {
        let mut st = s.borrow_mut();
        let dt = if st.last_ik_anim_s > 0.0 && anim_s.is_finite() && anim_s >= st.last_ik_anim_s {
            (anim_s - st.last_ik_anim_s).clamp(1.0 / 240.0, 0.25) as f32
        } else {
            1.0 / 60.0
        };
        if anim_s.is_finite() && anim_s > 0.0 {
            st.last_ik_anim_s = anim_s;
        }
        dt
    })
}

/// Snapshot current rigging + Explorer IK telemetry without requiring a WebGPU device.
pub fn current_rigging_telemetry() -> Skl2RiggingTelemetry {
    RIGGING_STATE.with(|s| {
        let st = s.borrow();
        let mut t = st.palette.telemetry_snapshot();
        st.explorer_ik.populate_telemetry(&mut t);
        t
    })
}

/// Step all registered `SKL2` actors in the shared GPU palette by real elapsed `dt_s` seconds.
pub fn step_skl2_palette(dt_s: f64) -> usize {
    RIGGING_STATE.with(|s| s.borrow_mut().palette.step_all(dt_s))
}

#[cfg(target_arch = "wasm32")]
const CROWD_SOURCE_PRIORITY: &[&str] = &[
    "macropus-giganteus",
    "explorer-male",
    "explorer-female",
    "anas-superciliosa",
    "vombatus-ursinus",
    "ornithorhynchus-anatinus",
    "cacatua-galerita",
    "gymnorhina-tibicen",
    "dacelo-novaeguineae",
    "maccullochella-peelii",
    "phascolarctos-cinereus",
];

#[cfg(target_arch = "wasm32")]
thread_local! {
    static RESIDENT_CROWD_SOURCE: RefCell<Option<(String, Vec<u8>)>> = const { RefCell::new(None) };
    static CROWD_CACHE_WARM_IN_FLIGHT: RefCell<bool> = const { RefCell::new(false) };
}

#[cfg(target_arch = "wasm32")]
fn is_preferred_crowd_id(id: &str) -> Option<usize> {
    let lower = id.to_ascii_lowercase();
    CROWD_SOURCE_PRIORITY
        .iter()
        .position(|slug| lower.contains(slug))
}

/// Cache preferred articulated fauna/humanoid `.10d` bytes streamed during EWM catchment fetch
/// so `spawn_skl2_crowd_on_portal` spawns real `.10d` rigs immediately with zero extra HTTP.
#[cfg(target_arch = "wasm32")]
pub(crate) fn cache_resident_crowd_10d_bytes(id: &str, raw_10d: &[u8]) {
    if raw_10d.len() < 64 { return; }
    let Some(new_rank) = is_preferred_crowd_id(id) else { return; };
    RESIDENT_CROWD_SOURCE.with(|cell| {
        let mut slot = cell.borrow_mut();
        let replace = match slot.as_ref() {
            Some((existing_id, _)) => new_rank < is_preferred_crowd_id(existing_id).unwrap_or(usize::MAX),
            None => true,
        };
        if replace {
            *slot = Some((id.to_string(), raw_10d.to_vec()));
        }
    });
}

#[cfg(target_arch = "wasm32")]
fn warm_crowd_source_from_local_cache(w: &crate::runtime::World) {
    let already_have = RESIDENT_CROWD_SOURCE.with(|c| c.borrow().is_some());
    if already_have || CROWD_CACHE_WARM_IN_FLIGHT.with(|f| *f.borrow()) {
        return;
    }
    let mut best: Option<(usize, String, String, String)> = None;
    for asset in &w.scene.assets {
        let Some(rank) = is_preferred_crowd_id(&asset.id) else { continue };
        if asset.sha256.len() != 64 { continue; }
        if best.as_ref().is_none_or(|b| rank < b.0) {
            best = Some((rank, asset.id.clone(), asset.url.clone(), asset.sha256.clone()));
        }
    }
    let Some((_, id, url, sha)) = best else { return };
    CROWD_CACHE_WARM_IN_FLIGHT.with(|f| *f.borrow_mut() = true);
    wasm_bindgen_futures::spawn_local(async move {
        let sha_key = format!("/packages/by-sha256/{}", sha.trim().to_ascii_lowercase());
        let cached = match crate::runtime::stream::cache::cache_get_verified(&sha_key, &sha).await {
            Some(bytes) => Some(bytes),
            None => crate::runtime::stream::cache::cache_get_verified(&url, &sha).await,
        };
        if let Some(raw) = cached {
            RESIDENT_CROWD_SOURCE.with(|c| *c.borrow_mut() = Some((id, raw)));
        }
        CROWD_CACHE_WARM_IN_FLIGHT.with(|f| *f.borrow_mut() = false);
    });
}

#[cfg(target_arch = "wasm32")]
fn load_articulated_crowd_source_mesh(
    w: &crate::runtime::World,
) -> Option<(String, qualia_core_db::render::portal::slot_residency::SlotMeshData)> {
    use qualia_core_db::render::portal::slot_residency::decode_10d_to_slot_mesh;

    let mut ranked: Vec<(usize, String, Vec<u8>)> = Vec::new();
    if let Some(arr) = w.resident_js_assets.as_ref() {
        for idx in 0..arr.length() {
            let item = arr.get(idx);
            let Some(id) = js_sys::Reflect::get(&item, &"id".into())
                .ok()
                .and_then(|v| v.as_string())
            else {
                continue;
            };
            let Ok(bytes_val) = js_sys::Reflect::get(&item, &"bytes".into()) else { continue };
            let raw = js_sys::Uint8Array::new(&bytes_val).to_vec();
            if raw.len() < 64 { continue; }
            let rank = is_preferred_crowd_id(&id).unwrap_or(usize::MAX);
            ranked.push((rank, id, raw));
        }
        ranked.sort_by_key(|(rank, _, _)| *rank);
    }
    for (rank, id, mut raw) in ranked {
        let Ok(mesh) = decode_10d_to_slot_mesh(&mut raw, [1.0, 1.0, 1.0, 1.0], 0) else {
            continue;
        };
        let has_rig = mesh.skl2_payload.is_some()
            || crate::runtime::stream::slot_sync::has_valid_skin_weights(&mesh.skin_morph);
        if !mesh.positions.is_empty() && mesh.indices.len() >= 3 && (rank < usize::MAX || has_rig) {
            return Some((id, mesh));
        }
    }
    let cached = RESIDENT_CROWD_SOURCE.with(|c| c.borrow().clone());
    if let Some((id, mut raw)) = cached {
        if let Ok(mesh) = decode_10d_to_slot_mesh(&mut raw, [1.0, 1.0, 1.0, 1.0], 0) {
            if !mesh.positions.is_empty() && mesh.indices.len() >= 3 {
                return Some((id, mesh));
            }
        }
    }
    None
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn spawn_skl2_crowd_on_portal(
    w: &mut crate::runtime::World,
    actor_count: usize,
    joints_per_actor: usize,
) -> Result<Skl2RiggingTelemetry, String> {
    use qualia_core_db::render::portal::slot_residency::{
        skl2_runtime::build_skl2_skin_morph_vertices, SlotMeshData, SlotTransform,
    };

    let Some((species_slug, base_mesh)) = load_articulated_crowd_source_mesh(w) else {
        warm_crowd_source_from_local_cache(w);
        return Err("no resident articulated SKL2 asset bytes available for crowd spawn".into());
    };
    let jpa = joints_per_actor.clamp(8, 28);
    let tris: Vec<[u32; 3]> = base_mesh
        .indices
        .chunks_exact(3)
        .map(|c| [c[0], c[1], c[2]])
        .collect();
    let template_payload = base_mesh
        .skl2_payload
        .clone()
        .unwrap_or_else(|| build_canonical_skl2_payload(&species_slug, jpa));
    let actor_joints = template_payload.joints.len().max(1);
    let clamped_count = actor_count
        .clamp(1, 144)
        .min(MAX_SKIN_PALETTE_JOINTS / actor_joints);
    if clamped_count == 0 {
        return Err("articulated SKL2 asset joint count exceeds 4096-joint GPU palette".into());
    }
    let template_skin = if base_mesh.skl2_payload.is_some()
        && crate::runtime::stream::slot_sync::has_valid_skin_weights(&base_mesh.skin_morph)
    {
        base_mesh.skin_morph.clone()
    } else {
        build_skl2_skin_morph_vertices(&template_payload, &base_mesh.positions, &tris, 0)
    };
    let portal_json = w.portal.skl2_gpu_skinning_telemetry_json();
    let is_webgl2 = serde_json::from_str::<serde_json::Value>(&portal_json)
        .ok()
        .and_then(|v| v["backend"].as_str().map(|s| s.contains("webgl2")))
        .unwrap_or(false);
    let plan = if is_webgl2 {
        Skl2PalettePlan::for_limits(MIN_SKIN_PALETTE_JOINTS, 0, 4_096)?
    } else {
        Skl2PalettePlan::for_limits(MIN_SKIN_PALETTE_JOINTS, 1 << 24, 4_096)?
    };
    let anchor = w.camera.target;
    let cols = (clamped_count as f32).sqrt().ceil().max(1.0) as usize;

    RIGGING_STATE.with(|s| {
        s.borrow_mut().palette = Skl2GpuPaletteRegistry::new(plan);
    });
    for idx in 0..clamped_count {
        let slot_id = format!("skl2-crowd-{idx:03}");
        let payload = template_payload.clone();
        let mesh = SlotMeshData {
            positions: base_mesh.positions.clone(),
            colors: base_mesh.colors.clone(),
            normals: base_mesh.normals.clone(),
            tangents: base_mesh.tangents.clone(),
            uvs: base_mesh.uvs.clone(),
            indices: base_mesh.indices.clone(),
            material_ids: base_mesh.material_ids.clone(),
            materials: base_mesh.materials.clone(),
            submesh_ranges: base_mesh.submesh_ranges.clone(),
            skin_morph: template_skin.clone(),
            skl2_payload: Some(payload.clone()),
            lod_level: base_mesh.lod_level,
        };
        w.portal
            .add_mesh_slot(&slot_id, mesh)
            .map_err(|e| format!("add_mesh_slot({slot_id}): {e}"))?;
        let col = (idx % cols) as f32 - (cols as f32) * 0.5;
        let row = (idx / cols) as f32;
        let tx = anchor[0] + col * 1.85;
        let tz = anchor[2] - 4.5 - row * 1.95;
        let ty = crate::runtime::locomotion::terrain_height_at(tx as f64, tz as f64) as f32;
        w.portal
            .set_slot_instances(
                &slot_id,
                vec![SlotTransform {
                    translation: [tx, ty, tz],
                    rotation: [0.0, 0.0, 0.0, 1.0],
                    scale: [1.0, 1.0, 1.0],
                }],
            )
            .map_err(|e| format!("set_slot_instances({slot_id}): {e}"))?;
        RIGGING_STATE.with(|s| {
            let _ = s.borrow_mut().palette.register_actor_with_mesh(
                &slot_id,
                &species_slug,
                payload,
                &base_mesh.positions,
                &tris,
            );
        });
    }
    Ok(publish_live_rigging_telemetry(w))
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn query_portal_rigging_telemetry(w: &crate::runtime::World) -> Skl2RiggingTelemetry {
    let mut t = RIGGING_STATE.with(|s| s.borrow().palette.telemetry_snapshot());
    // Query REAL GPU SKL2 skinning state directly from `QualiaPortal` (WebGPU SSBO or WebGL2 RGBA32F).
    // Never fabricate `gpu_skinning_active` or `palette_backend` from `graphics_backend` string.
    let raw_gpu_json = w.portal.skl2_gpu_skinning_telemetry_json();
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw_gpu_json) {
        let active = v["active"].as_bool().unwrap_or(false);
        let cpu_fb = v["cpu_fallback"].as_bool().unwrap_or(!active);
        let backend_raw = v["backend"].as_str().unwrap_or("none");
        let tex_w = v["palette_tex_dims"][0].as_u64().unwrap_or(0) as u32;
        let tex_h = v["palette_tex_dims"][1].as_u64().unwrap_or(0) as u32;
        let portal_joints = v["joint_count"].as_u64().unwrap_or(0) as u32;

        t.gpu_skinning_active = active;
        t.cpu_skinning_fallback = cpu_fb;
        t.palette_backend = match backend_raw {
            "webgpu_ssbo" | "webgpu_storage_buffer" => {
                Skl2PaletteBackend::WebGpuStorageBuffer.as_str().into()
            }
            "webgl2_rgba32f_texture" => Skl2PaletteBackend::WebGl2Rgba32fTexture.as_str().into(),
            other => other.to_string(),
        };
        t.palette_tex_dims = [tex_w, tex_h];
        t.active_skl2_joints = portal_joints;
        // 4 RGBA32F texels per 4x4 matrix on `anatomy_webgl2` (`256 x 64 / 4 = 4,096`);
        // 2 RGBA32F texels per dual-quat motor on `portal_gpu` (`256 x 32 / 2 = 4,096`).
        t.palette_joint_capacity = if tex_w > 0 && tex_h > 0 {
            let texels = tex_w.saturating_mul(tex_h);
            if texels / 4 >= MAX_SKIN_PALETTE_JOINTS as u32 {
                texels / 4
            } else {
                texels / 2
            }
        } else if active {
            MAX_SKIN_PALETTE_JOINTS as u32
        } else {
            0
        };
    } else {
        t.gpu_skinning_active = false;
        t.cpu_skinning_fallback = true;
        t.palette_backend = "unavailable".into();
        t.palette_tex_dims = [0, 0];
    }
    if let Ok(rcpt_js) = w.portal.scene_animation_receipt() {
        let read_u64 = |k: &str| {
            js_sys::Reflect::get(&rcpt_js, &k.into())
                .ok()
                .and_then(|val| val.as_f64())
                .map(|val| val.max(0.0) as u64)
                .unwrap_or(0)
        };
        let portal_rigs = read_u64("skl2_rigs") as u32;
        let portal_joints = read_u64("skl2_joints") as u32;
        let uploaded_verts = read_u64("uploaded_vertices");
        t.active_skl2_actors = portal_rigs;
        if portal_joints > t.active_skl2_joints {
            t.active_skl2_joints = portal_joints;
        }
        t.cpu_uploaded_vertices = uploaded_verts;
        if uploaded_verts > 0 {
            t.cpu_skinning_fallback = true;
            t.gpu_skinning_active = false;
        }
    }
    t
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn publish_live_rigging_telemetry(w: &crate::runtime::World) -> Skl2RiggingTelemetry {
    let mut t = query_portal_rigging_telemetry(w);
    RIGGING_STATE.with(|s| s.borrow().explorer_ik.populate_telemetry(&mut t));
    if let Some(win) = web_sys::window() {
        if let Ok(raw) = serde_json::to_string(&t) {
            if let Ok(parsed) = js_sys::JSON::parse(&raw) {
                let _ = js_sys::Reflect::set(&win, &"__webizenRiggingTelemetry".into(), &parsed);
            }
        }
    }
    t
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn ensure_rigging_window_hooks(state: &crate::runtime::Shared) {
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsValue;

    let should_install = RIGGING_STATE.with(|s| {
        let mut st = s.borrow_mut();
        if st.hooks_installed { false } else { st.hooks_installed = true; true }
    });
    if !should_install {
        return;
    }
    let Some(win) = web_sys::window() else { return };
    let s_spawn = state.clone();
    let spawn_cb = Closure::<dyn FnMut(f64, f64) -> JsValue>::new(move |n: f64, jpa: f64| {
        let count = if n.is_finite() && n >= 1.0 { n as usize } else { 56 };
        let joints = if jpa.is_finite() && jpa >= 8.0 { jpa as usize } else { 28 };
        if let Ok(mut w) = s_spawn.try_borrow_mut() {
            match spawn_skl2_crowd_on_portal(&mut w, count, joints) {
                Ok(t) => serde_json::to_string(&t)
                    .ok()
                    .and_then(|raw| js_sys::JSON::parse(&raw).ok())
                    .unwrap_or(JsValue::NULL),
                Err(e) => JsValue::from_str(&e),
            }
        } else {
            JsValue::from_str("world busy")
        }
    });
    let _ = js_sys::Reflect::set(&win, &"__webizenSpawnSkl2Crowd".into(), spawn_cb.as_ref());
    spawn_cb.forget();

    let s_get = state.clone();
    let get_cb = Closure::<dyn FnMut() -> JsValue>::new(move || {
        let t = if let Ok(w) = s_get.try_borrow() {
            publish_live_rigging_telemetry(&w)
        } else {
            current_rigging_telemetry()
        };
        serde_json::to_string(&t)
            .ok()
            .and_then(|raw| js_sys::JSON::parse(&raw).ok())
            .unwrap_or(JsValue::NULL)
    });
    let _ = js_sys::Reflect::set(&win, &"__webizenGetRiggingTelemetry".into(), get_cb.as_ref());
    get_cb.forget();
}
