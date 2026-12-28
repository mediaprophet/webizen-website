// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Live `SKL2` GPU skinning palette (`>= 2,048` joints across WebGPU SSBO & WebGL2 `RGBA32F`)
//! and 13/13 Explorer IK + vehicle-exit joint-reset controller (`SOTA-10`, `REQ-RIG-01`, `REQ-RIG-02`).

#![allow(dead_code)]

pub mod explorer_ik;
pub mod skl2_palette;

#[cfg(test)]
mod tests;

use std::cell::RefCell;

pub use explorer_ik::{
    euler_pitch_yaw_roll_to_motor, raycast_feet_on_bvh, solve_explorer_13_joint_ik,
    solve_seated_driver_joints, ExplorerIkController, ExplorerIkSolution, ExplorerJointDelta,
    FootContactPair, FootGroundContact, EXPLORER_IK_JOINTS, VEHICLE_EXIT_RESET_JOINTS,
};
pub use skl2_palette::{
    bone_palette_texel_coords, build_canonical_skl2_payload, build_crowd_mesh_geometry,
    pack_bone_palette_rgba32f, Skl2ActorSlotRecord, Skl2GpuPaletteRegistry, Skl2PaletteBackend,
    Skl2PalettePlan, Skl2RiggingTelemetry, BONE_PALETTE_TEX_HEIGHT, BONE_PALETTE_TEX_WIDTH,
    MAX_SKIN_PALETTE_JOINTS, MIN_SKIN_PALETTE_JOINTS,
};

#[derive(Default)]
pub(crate) struct RiggingRuntimeState {
    pub(crate) palette: Skl2GpuPaletteRegistry,
    pub(crate) explorer_ik: ExplorerIkController,
    pub(crate) hooks_installed: bool,
}

thread_local! {
    pub(crate) static RIGGING_STATE: RefCell<RiggingRuntimeState> =
        RefCell::new(RiggingRuntimeState::default());
}

/// Cross-module integration hook for `w4-sota09` dismount / vehicle-exit callers:
/// marks the Explorer IK controller so every overridden joint (all 13 canonical IK joints
/// including `head` and `pelvis_root`, plus seated arm/neck joints) resets to identity rest pose.
pub(crate) fn notify_vehicle_exit() {
    RIGGING_STATE.with(|s| {
        if let Ok(mut st) = s.try_borrow_mut() {
            let _ = st.explorer_ik.on_vehicle_exit();
        }
    });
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

/// Step all registered `SKL2` actors in the shared GPU palette by `dt_s` seconds.
pub fn step_skl2_palette(dt_s: f64) -> usize {
    RIGGING_STATE.with(|s| s.borrow_mut().palette.step_all(dt_s))
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn spawn_skl2_crowd_on_portal(
    w: &mut crate::runtime::World,
    actor_count: usize,
    joints_per_actor: usize,
) -> Result<Skl2RiggingTelemetry, String> {
    use qualia_core_db::container_10d::{MaterialRecord, SubmeshRange};
    use qualia_core_db::q_hash;
    use qualia_core_db::render::portal::slot_residency::{
        skl2_runtime::build_skl2_skin_morph_vertices, SlotMeshData, SlotTransform,
    };

    let jpa = joints_per_actor.clamp(8, 28);
    let clamped_count = actor_count.clamp(1, 144).min(MAX_SKIN_PALETTE_JOINTS / jpa);
    let is_webgl2 = w.receipt["graphics_backend"]
        .as_str()
        .is_some_and(|b| b.eq_ignore_ascii_case("webgl2"));
    let plan = if is_webgl2 {
        Skl2PalettePlan::for_limits(MIN_SKIN_PALETTE_JOINTS, 0, 2_048)?
    } else {
        Skl2PalettePlan::for_limits(MIN_SKIN_PALETTE_JOINTS, 1 << 24, 4_096)?
    };
    let (positions, colors, normals, tangents, uvs, tris) = build_crowd_mesh_geometry(jpa);
    let indices: Vec<u32> = tris.iter().flatten().copied().collect();
    let mat = MaterialRecord::legacy_default();
    let range = SubmeshRange {
        first_index: 0,
        index_count: indices.len() as u32,
        material_id: mat.id,
        semantic_id: q_hash("skl2-crowd-actor"),
    };
    let anchor = w.camera.target;
    let cols = (clamped_count as f32).sqrt().ceil().max(1.0) as usize;

    RIGGING_STATE.with(|s| {
        s.borrow_mut().palette = Skl2GpuPaletteRegistry::new(plan);
    });
    for idx in 0..clamped_count {
        let slot_id = format!("skl2-crowd-{idx:03}");
        let payload = build_canonical_skl2_payload(&slot_id, jpa);
        let skin_morph = build_skl2_skin_morph_vertices(&payload, &positions, &tris, 0);
        let mesh = SlotMeshData {
            positions: positions.clone(),
            colors: colors.clone(),
            normals: normals.clone(),
            tangents: tangents.clone(),
            uvs: uvs.clone(),
            indices: indices.clone(),
            material_ids: vec![mat.id],
            materials: vec![mat],
            submesh_ranges: vec![range],
            skin_morph,
            skl2_payload: Some(payload.clone()),
            lod_level: 0,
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
            let _ = s.borrow_mut().palette.register_actor(&slot_id, "macropus-giganteus", payload);
        });
    }
    RIGGING_STATE.with(|s| {
        s.borrow_mut().palette.step_all(1.0 / 60.0);
    });
    Ok(publish_live_rigging_telemetry(w))
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn query_portal_rigging_telemetry(w: &crate::runtime::World) -> Skl2RiggingTelemetry {
    let mut t = RIGGING_STATE.with(|s| s.borrow().palette.telemetry_snapshot());
    let is_webgl2 = w.receipt["graphics_backend"]
        .as_str()
        .is_some_and(|b| b.eq_ignore_ascii_case("webgl2"));
    if is_webgl2 {
        t.palette_backend = Skl2PaletteBackend::WebGl2Rgba32fTexture.as_str().into();
        t.palette_tex_dims = [BONE_PALETTE_TEX_WIDTH, BONE_PALETTE_TEX_HEIGHT];
    } else {
        t.palette_backend = Skl2PaletteBackend::WebGpuStorageBuffer.as_str().into();
        t.palette_tex_dims = [0, 0];
    }
    if let Ok(rcpt_js) = w.portal.scene_animation_receipt() {
        let read_u64 = |k: &str| {
            js_sys::Reflect::get(&rcpt_js, &k.into())
                .ok()
                .and_then(|v| v.as_f64())
                .map(|v| v.max(0.0) as u64)
                .unwrap_or(0)
        };
        t.active_skl2_actors = t.active_skl2_actors.max(read_u64("skl2_rigs") as u32);
        t.active_skl2_joints = t.active_skl2_joints.max(read_u64("skl2_joints") as u32);
        t.cpu_uploaded_vertices = read_u64("uploaded_vertices");
        t.cpu_skinning_fallback = t.cpu_uploaded_vertices > 0;
        t.gpu_skinning_active = !t.cpu_skinning_fallback;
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
        if st.hooks_installed {
            false
        } else {
            st.hooks_installed = true;
            true
        }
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
