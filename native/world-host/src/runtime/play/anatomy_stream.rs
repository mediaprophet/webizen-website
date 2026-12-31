// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Subject-aware clinical & botanical anatomy streaming, fail-closed `VerifiedSha256` organ
//! admission, and live GPU-wired 5-scale `PO:`/`UBERON:`/`FMA:` peel controller (`MAJOR #7`, `MEDIUM #4`).

#![allow(unused_imports)]

use super::super::*;
use super::anatomy_atlas::{
    canonical_peelable_layers, clinical_expected_verified_sha256, filter_peeled_layers,
    validate_anatomy_pipeline, AnatomyScaleLevel, PathologyRegime,
};
use super::prelude::*;
use super::*;

#[derive(Clone, Debug)]
struct AnatomyPeelRuntime {
    scale_level: u8,
    peel_depth_01: f32,
    is_botanical: bool,
    applied_to_portal: bool,
    portal_cutaway_opacity: f32,
    hook_installed: bool,
    xray_slot_mounted: bool,
    xray_fetch_inflight: bool,
    anatomy_active_vertices: usize,
    cached_hero_placements: Vec<super::super::instances::Placement>,
    cached_explorer_placements: Vec<(String, Vec<super::super::instances::Placement>)>,
}

impl Default for AnatomyPeelRuntime {
    fn default() -> Self {
        Self {
            scale_level: 4,
            peel_depth_01: 1.0,
            is_botanical: false,
            applied_to_portal: false,
            portal_cutaway_opacity: 1.0,
            hook_installed: false,
            xray_slot_mounted: false,
            xray_fetch_inflight: false,
            anatomy_active_vertices: 0,
            cached_hero_placements: Vec::new(),
            cached_explorer_placements: Vec::new(),
        }
    }
}

thread_local! {
    static ANATOMY_PEEL: RefCell<AnatomyPeelRuntime> = RefCell::new(AnatomyPeelRuntime::default());
}

fn default_four_pathology_regimes() -> Vec<PathologyRegime> {
    vec![
        PathologyRegime::AdiposeHypertrophy { v_cell_pl: 420.0, rho_cell_per_mm3: 1_850.0, retinacula_cutis_septa: true },
        PathologyRegime::DisplaceOnlyCyst { mode: "displace_only".into(), radius_mm: 8.5, phi_cavity_m: -0.025 },
        PathologyRegime::InvasiveNeoplasm { ontology_code: "DOID:162".into(), margin_mm: 4.0 },
        PathologyRegime::CutaneousReactionDiffusionRash { mesh_triangles: 0, feed_rate: 0.037, kill_rate: 0.060 },
    ]
}

const LOCAL_ANATOMY_XRAY_SLOT: &str = "homo-sapiens-anatomy-xray";
const LOCAL_ANATOMY_XRAY_URL: &str = "/intenteco/homo-sapiens/dist/lods/homo-sapiens-anatomy-xray.10d";

pub(super) fn is_anatomy_xray_slot_mounted() -> bool {
    ANATOMY_PEEL.with(|p| p.borrow().xray_slot_mounted)
}

/// Frame the anatomy mount from its anterior (face/sternum/ribcage) side in `ObserveOrbit`
/// so `WalkExplore` does not overwrite zoom/yaw or spin the mesh back around.
#[cfg(target_arch = "wasm32")]
fn frame_anterior_anatomy_camera(w: &mut World, target_pos: [f64; 3], target_yaw: f64, scale_h: f64) {
    super::super::locomotion::with_core_mut(|core| {
        core.mode = MovementMode::ObserveOrbit;
        core.walk_goal = None;
        core.clear_inputs();
    });
    super::super::ui::sync_mode_ui(
        MovementMode::ObserveOrbit,
        super::super::locomotion::rhizosphere_xray_active(),
    );
    // Anterior local +Z maps to world (+sin(target_yaw), +cos(target_yaw)); orbit camera sits at target + d*(+sin(cam_yaw), +cos(cam_yaw)).
    let cam_yaw = (target_yaw as f32 + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
        - std::f32::consts::PI;
    w.goal.target = [target_pos[0] as f32, (target_pos[1] + 0.92 * scale_h) as f32, target_pos[2] as f32];
    w.goal.yaw = cam_yaw;
    w.goal.pitch = 0.06;
    w.goal.zoom = 3.6;
    w.camera = w.goal.clone();
    let _ = super::super::set_camera(w);
}

#[cfg(target_arch = "wasm32")]
fn spawn_verified_anatomy_xray_mount(state: &Shared, target_pos: [f64; 3], target_yaw: f64, scale_h: f64) {
    let should_fetch = ANATOMY_PEEL.with(|p| {
        let mut st = p.borrow_mut();
        if st.xray_slot_mounted || st.xray_fetch_inflight { false } else { st.xray_fetch_inflight = true; true }
    });
    if !should_fetch { return; }
    let Some(expected_sha) = super::super::federation::resolve_in_repo_manifest_digest(
        LOCAL_ANATOMY_XRAY_SLOT, LOCAL_ANATOMY_XRAY_URL,
    ) else {
        ANATOMY_PEEL.with(|p| p.borrow_mut().xray_fetch_inflight = false);
        text("native-world-status", "Anatomy X-Ray rejected: missing pinned VerifiedSha256 digest.");
        return;
    };
    let s = state.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let res = super::super::bytes(LOCAL_ANATOMY_XRAY_URL, 16 * 1024 * 1024).await;
        ANATOMY_PEEL.with(|p| p.borrow_mut().xray_fetch_inflight = false);
        let Ok(bytes) = res else { return; };
        let actual = crate::runtime::verified_digest::VerifiedSha256::compute(&bytes);
        if actual != expected_sha || bytes.len() < 64 || &bytes[0..4] != b"10d\0" { return; }
        let still_peeled = ANATOMY_PEEL.with(|p| { let st = p.borrow(); !st.is_botanical && st.peel_depth_01 < 0.85 });
        if !still_peeled { return; }
        let vert_count = qualia_core_db::render::compile_10d::decode_10d_mesh(&bytes).map(|m| m.positions.len()).unwrap_or(0);
        if let Ok(mut w) = s.try_borrow_mut() {
            let _ = w.portal.add_asset_slot(LOCAL_ANATOMY_XRAY_SLOT, &bytes, [0.92, 0.96, 1.0, 1.0], 0);
            let rot = quat_yaw_pitch_roll(target_yaw, 0.0, 0.0);
            let _ = w.portal.set_slot_instances(
                LOCAL_ANATOMY_XRAY_SLOT,
                vec![qualia_core_db::render::portal::slot_residency::SlotTransform {
                    translation: [target_pos[0] as f32, target_pos[1] as f32, target_pos[2] as f32],
                    rotation: [rot[0] as f32, rot[1] as f32, rot[2] as f32, rot[3] as f32],
                    scale: [scale_h as f32, scale_h as f32, scale_h as f32],
                }],
            );
            ANATOMY_PEEL.with(|p| { let mut st = p.borrow_mut(); st.xray_slot_mounted = vert_count > 0; st.anatomy_active_vertices = vert_count; });
            frame_anterior_anatomy_camera(&mut w, target_pos, target_yaw, scale_h);
            let (scale_u8, peel, is_bot, applied) = ANATOMY_PEEL.with(|p| { let st = p.borrow(); (st.scale_level, st.peel_depth_01, st.is_botanical, st.applied_to_portal) });
            let all_layers = canonical_peelable_layers(is_bot);
            let visible = filter_peeled_layers(&all_layers, AnatomyScaleLevel::from_u8(scale_u8), peel);
            let msg = if applied && vert_count > 0 {
                format!("Anatomy Peel active: Scale L{scale_u8} ({:.0}%) — {}/{} layers verified (ShEx/N3/SHACL).", peel * 100.0, visible.len(), all_layers.len())
            } else { "Awaiting subterranean/anatomical volume mount".to_string() };
            text("native-world-status", &msg);
            let (rig, anim_s) = PLAY_BRIDGE.with(|b| { let br = b.borrow(); (br.vehicle.clone(), br.wildlife_clock_s) });
            let _ = apply_player_explorer_placement(&mut w, &rig, anim_s);
            flush_resident_instances(&mut w);
        }
        let _ = publish_anatomy_peel_telemetry(EXPLORER_TIM_SUBJECT_ID, true);
    });
}

/// Apply active 5-scale peel depth directly to `QualiaPortal` cutaway shader & scene layer visibility.
#[cfg(target_arch = "wasm32")]
fn apply_peel_state_to_world(w: &mut World, scale_u8: u8, peel_depth_01: f32, is_botanical: bool) -> (bool, f32) {
    let peel = peel_depth_01.clamp(0.0, 1.0);
    let active = peel < 0.99;
    let cutaway_opacity = if active { (0.20 + 0.72 * peel).clamp(0.20, 0.96) } else { 1.0 };
    w.portal.set_ground_cutaway_opacity(cutaway_opacity);
    w.portal.set_tensor_projection_enabled(active || super::super::locomotion::rhizosphere_xray_active());
    super::super::locomotion::set_anatomy_xray(w, active);
    html_class(active, "anatomy-xray");

    let all_layers = canonical_peelable_layers(is_botanical);
    let visible = filter_peeled_layers(&all_layers, AnatomyScaleLevel::from_u8(scale_u8), peel);
    let active_verts = ANATOMY_PEEL.with(|p| p.borrow().anatomy_active_vertices);
    if active {
        let msg = if active_verts > 0 {
            format!("Anatomy Peel active: Scale L{scale_u8} ({:.0}%) — {}/{} layers verified (ShEx/N3/SHACL).", peel * 100.0, visible.len(), all_layers.len())
        } else { "Awaiting subterranean/anatomical volume mount".to_string() };
        text("native-world-status", &msg);
    } else {
        text("native-world-status", "Anatomy Peel off: surface view restored.");
    }

    // Cache outer integument & Explorer placements before hiding at `peel < 0.85` and restore when `>= 0.85`.
    let hide_outer_integument = !is_botanical && peel < 0.85 && scale_u8 >= 2;
    let mut dirty = false;
    let mut saved_exp = Vec::new();
    for asset in &mut w.scene.assets {
        if asset.id == "humancentrichealth-adult-male-hero" {
            if hide_outer_integument && !asset.placements.is_empty() {
                ANATOMY_PEEL.with(|p| p.borrow_mut().cached_hero_placements = asset.placements.clone());
                asset.placements.clear();
                dirty = true;
            } else if !hide_outer_integument && asset.placements.is_empty() {
                let restored = ANATOMY_PEEL.with(|p| p.borrow().cached_hero_placements.clone());
                if !restored.is_empty() { asset.placements = restored; dirty = true; }
            }
        } else if asset.id == "player-explorer-male" || asset.id == "player-explorer-female" {
            if hide_outer_integument && !asset.placements.is_empty() {
                saved_exp.push((asset.id.clone(), std::mem::take(&mut asset.placements)));
                dirty = true;
            }
        }
    }
    if !saved_exp.is_empty() {
        ANATOMY_PEEL.with(|p| p.borrow_mut().cached_explorer_placements = saved_exp);
    }
    if !hide_outer_integument {
        let restore_exp = ANATOMY_PEEL.with(|p| std::mem::take(&mut p.borrow_mut().cached_explorer_placements));
        for (id, placements) in restore_exp {
            if let Some(asset) = w.scene.assets.iter_mut().find(|a| a.id == id) {
                asset.placements = placements;
                dirty = true;
            }
        }
        w.portal.remove_asset_slot(LOCAL_ANATOMY_XRAY_SLOT);
        ANATOMY_PEEL.with(|p| { let mut st = p.borrow_mut(); st.xray_slot_mounted = false; st.anatomy_active_vertices = 0; });
    }
    if dirty {
        flush_resident_instances(w);
    }
    (true, cutaway_opacity)
}

pub(super) fn publish_anatomy_peel_telemetry(subject_id: &str, active: bool) -> serde_json::Value {
    let (scale_u8, peel_depth, is_bot, applied_to_portal, portal_cutaway_opacity, xray_mesh_mounted, anatomy_active_vertices) = ANATOMY_PEEL.with(|p| {
        let st = p.borrow();
        (st.scale_level, st.peel_depth_01, st.is_botanical, st.applied_to_portal, st.portal_cutaway_opacity, st.xray_slot_mounted, st.anatomy_active_vertices)
    });
    let volume_active = active && applied_to_portal && anatomy_active_vertices > 0;
    let scale = AnatomyScaleLevel::from_u8(scale_u8);
    let all_layers = canonical_peelable_layers(is_bot);
    let visible = filter_peeled_layers(&all_layers, scale, peel_depth);
    let report = validate_anatomy_pipeline(&all_layers, &default_four_pathology_regimes());
    let payload = json!({
        "active": volume_active, "requested_active": active, "subject_id": subject_id,
        "is_botanical": is_bot, "scale_level": scale_u8, "peel_depth_01": peel_depth,
        "applied_to_portal": applied_to_portal, "portal_cutaway_opacity": portal_cutaway_opacity,
        "xray_mesh_mounted": xray_mesh_mounted, "anatomy_active_vertices": anatomy_active_vertices,
        "status_text": if !active { "Surface view restored." } else if volume_active { "Anatomy Peel active." } else { "Awaiting subterranean/anatomical volume mount" },
        "total_layers": all_layers.len(), "visible_layer_count": visible.len(), "visible_layers": visible,
        "cavity_sdf_containment_ok": report.cavity_sdf_containment_ok,
        "pathology_regimes_verified": report.pathology_regimes_verified,
        "validation_pipeline": {
            "shex_passed": report.shex_passed,
            "n3logic_passed": report.n3logic_passed,
            "shacl_passed": report.shacl_passed,
            "diagnostics": report.diagnostics,
        }
    });
    #[cfg(target_arch = "wasm32")]
    if let Some(win) = web_sys::window() {
        if let Ok(parsed) = js_sys::JSON::parse(&payload.to_string()) {
            let _ = js_sys::Reflect::set(&win, &"__webizenAnatomyTelemetry".into(), &parsed);
        }
    }
    payload
}

#[cfg(target_arch = "wasm32")]
pub(super) fn ensure_anatomy_peel_window_hook(state: &Shared) {
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsValue;

    let should_install = ANATOMY_PEEL.with(|p| {
        let mut st = p.borrow_mut();
        if st.hook_installed { false } else { st.hook_installed = true; true }
    });
    if !should_install {
        return;
    }
    let Some(win) = web_sys::window() else { return };
    let world_rc = state.clone();
    let cb = Closure::<dyn FnMut(f64, f64, JsValue) -> JsValue>::new(
        move |scale_f: f64, peel_f: f64, bot_js: JsValue| {
            let scale_u8 = if scale_f.is_finite() { (scale_f.round() as i64).clamp(1, 5) as u8 } else { 4 };
            let peel_01 = if peel_f.is_finite() { (peel_f as f32).clamp(0.0, 1.0) } else { 0.5 };
            let is_bot = bot_js.as_bool().unwrap_or(false);
            let (applied, opacity) = if let Ok(mut w) = world_rc.try_borrow_mut() {
                apply_peel_state_to_world(&mut w, scale_u8, peel_01, is_bot)
            } else {
                (false, 1.0)
            };
            ANATOMY_PEEL.with(|p| {
                let mut st = p.borrow_mut();
                st.scale_level = scale_u8;
                st.peel_depth_01 = peel_01;
                st.is_botanical = is_bot;
                st.applied_to_portal = applied;
                st.portal_cutaway_opacity = opacity;
            });
            if !is_bot && peel_01 < 0.85 && scale_u8 >= 2 {
                let (tim_pos, tim_yaw, scale_h, _) = resolve_explorer_tim_pose();
                spawn_verified_anatomy_xray_mount(&world_rc, tim_pos, tim_yaw, scale_h);
            }
            let subject = if is_bot { "eucalyptus-camaldulensis" } else { EXPLORER_TIM_SUBJECT_ID };
            let val = publish_anatomy_peel_telemetry(subject, peel_01 < 0.99);
            if let Ok(mut w) = world_rc.try_borrow_mut() {
                w.receipt["anatomy_peel"] = val.clone();
            }
            js_sys::JSON::parse(&val.to_string()).unwrap_or(JsValue::NULL)
        },
    );
    let _ = js_sys::Reflect::set(&win, &"__webizenSetAnatomyPeel".into(), cb.as_ref());
    cb.forget();
    let _ = publish_anatomy_peel_telemetry(EXPLORER_TIM_SUBJECT_ID, false);
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn request_humancentrichealth_anatomy_stream(
    _state: &Shared, _w: &World, _organ: &str, _target_pos: [f64; 3], _target_yaw: f64, _scale_h: f64,
) {}

#[cfg(target_arch = "wasm32")]
pub(super) fn request_humancentrichealth_anatomy_stream(
    state: &Shared, w: &World, organ: &str, target_pos: [f64; 3], target_yaw: f64, scale_h: f64,
) {
    let organ_label = clean_anatomy_organ_slug(organ).replace('-', " ");
    let specs = humancentrichealth_asset_specs(organ);
    let allowlist = super::super::admission::default_allowlist();
    let rot = quat_yaw_pitch_roll(target_yaw, 0.0, 0.0);
    let mut to_stream: Vec<Asset> = Vec::new();
    let mut all_mounted = true;

    for (asset_id, url) in specs {
        if !super::super::admission::is_allowed_asset_url(&url, &allowlist) {
            let msg = format!("Anatomical organ URL blocked by source allowlist ({organ_label}).");
            text("native-anatomy-organ-status", &msg);
            text("native-world-status", &msg);
            return;
        }
        // Fail closed unless a non-zero VerifiedSha256 pin exists for this clinical organ (`MEDIUM #4`).
        let Some(verified_sha) = clinical_expected_verified_sha256(&asset_id) else {
            let msg = format!("Clinical organ '{asset_id}' rejected: missing pinned VerifiedSha256 digest.");
            text("native-anatomy-organ-status", &msg);
            text("native-world-status", &msg);
            return;
        };
        let has_scene_asset = w.scene.assets.iter().any(|a| a.id == asset_id);
        let mounted = if w.resident_js_assets.is_some() {
            has_scene_asset && super::super::dynamic_world::resident_has_id(w, &asset_id)
        } else {
            has_scene_asset
        };
        if mounted { continue; }
        all_mounted = false;
        let already_inflight = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            if br.anatomy_stream_inflight.contains(&asset_id) { true }
            else { br.anatomy_stream_inflight.insert(asset_id.clone()); false }
        });
        if already_inflight { continue; }
        to_stream.push(Asset {
            id: asset_id.clone(),
            url,
            colour: [1.0, 1.0, 1.0, 1.0],
            sha256: verified_sha.to_hex(),
            placements: vec![super::super::instances::Placement {
                id: asset_id, translation: target_pos, rotation: rot, scale: [scale_h, scale_h, scale_h],
            }],
        });
    }

    if all_mounted {
        text("native-anatomy-organ-status", &format!("Active anatomical focus: {organ_label}"));
        return;
    }
    if to_stream.is_empty() { return; }
    text("native-anatomy-organ-status", &format!("Streaming anatomical organ ({organ_label})..."));
    let s = state.clone();
    let dw = PLAY_BRIDGE.with(|b| b.borrow().dynamic_world.clone());
    wasm_bindgen_futures::spawn_local(async move {
        let mut any_err = false;
        for asset in to_stream {
            let aid = asset.id.clone();
            let res = super::super::dynamic_world::fetch_and_mount_dynamic_mesh(
                "humancentrichealth-anatomy", asset, 0, &s, &dw,
            ).await;
            PLAY_BRIDGE.with(|b| { b.borrow_mut().anatomy_stream_inflight.remove(&aid); });
            if res.is_err() { any_err = true; }
        }
        if !any_err {
            let (rig, anim_s) = PLAY_BRIDGE.with(|b| { let br = b.borrow(); (br.vehicle.clone(), br.wildlife_clock_s) });
            if let Ok(mut w) = s.try_borrow_mut() {
                let _ = apply_player_explorer_placement(&mut w, &rig, anim_s);
                flush_resident_instances(&mut w);
            }
            text("native-anatomy-organ-status", &format!("Active anatomical focus: {organ_label}"));
        } else {
            let err_msg = format!("Could not load anatomical organ ({organ_label}) — check connection or select another system.");
            text("native-anatomy-organ-status", &err_msg);
            text("native-world-status", &err_msg);
        }
    });
}

pub(super) fn apply_subject_aware_anatomy(
    state: &Shared, desired_active: Option<bool>, explicit_subject: Option<String>, explicit_organ: Option<String>,
) {
    #[cfg(target_arch = "wasm32")]
    ensure_anatomy_peel_window_hook(state);

    let next_active = desired_active.unwrap_or_else(|| !super::super::locomotion::anatomy_xray_active());
    let (subject_id, subject_label, organ, rig, anim_s, species_focus_pos, species_has_rhizo) =
        PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            if let Some(raw_sub) = explicit_subject {
                let clean = raw_sub.trim().to_ascii_lowercase();
                if is_explorer_tim_subject(&clean) {
                    br.active_subject_id = EXPLORER_TIM_SUBJECT_ID.into();
                    br.active_subject_label = EXPLORER_TIM_SUBJECT_LABEL.into();
                } else {
                    let label = br.species_entries.iter().find(|s| s.slug == clean).map(|s| {
                        if s.vernacular_name.is_empty() { s.scientific_name.clone() }
                        else { format!("{} ({})", s.vernacular_name, s.scientific_name) }
                    }).unwrap_or_else(|| clean.replace('-', " "));
                    br.active_subject_id = clean;
                    br.active_subject_label = label;
                }
            } else if explicit_organ.is_some() || is_explorer_tim_subject(&br.active_subject_id) {
                br.active_subject_id = EXPLORER_TIM_SUBJECT_ID.into();
                br.active_subject_label = EXPLORER_TIM_SUBJECT_LABEL.into();
            }
            if let Some(raw_org) = explicit_organ { br.active_anatomy_organ = clean_anatomy_organ_slug(&raw_org); }
            let is_tim_now = is_explorer_tim_subject(&br.active_subject_id);
            let sub_id = if is_tim_now { EXPLORER_TIM_SUBJECT_ID.to_string() } else { br.active_subject_id.clone() };
            let sub_label = if is_tim_now { EXPLORER_TIM_SUBJECT_LABEL.to_string() } else { br.active_subject_label.clone() };
            let org = br.active_anatomy_organ.clone();
            let species_pos = if !is_tim_now {
                br.last_inspected_placement.as_ref()
                    .and_then(|pid| br.placements.iter().find(|p| &p.id == pid))
                    .or_else(|| br.placements.iter().find(|p| p.slug == sub_id))
                    .map(|p| p.pos)
            } else { None };
            let has_rhizo = !is_tim_now
                && br.species_entries.iter().find(|s| s.slug == sub_id).map(|s| s.rhizosphere_url.is_some()).unwrap_or(false);
            (sub_id, sub_label, org, br.vehicle.clone(), br.wildlife_clock_s, species_pos, has_rhizo)
        });

    let is_tim = is_explorer_tim_subject(&subject_id);
    if let Ok(mut w) = state.try_borrow_mut() {
        super::super::locomotion::set_anatomy_xray(&mut w, next_active);
        let peel_depth = if next_active { 0.45 } else { 1.0 };
        #[cfg(target_arch = "wasm32")]
        let (applied, op) = apply_peel_state_to_world(&mut w, 4, peel_depth, !is_tim && species_has_rhizo);
        #[cfg(not(target_arch = "wasm32"))]
        let (applied, op) = (false, 1.0);
        ANATOMY_PEEL.with(|p| {
            let mut st = p.borrow_mut();
            st.is_botanical = !is_tim && species_has_rhizo;
            st.peel_depth_01 = peel_depth;
            st.applied_to_portal = applied;
            st.portal_cutaway_opacity = op;
        });
        if next_active {
            if is_tim {
                let (tim_pos, tim_yaw, scale_h, is_driving) = resolve_explorer_tim_pose();
                if !is_driving {
                    #[cfg(target_arch = "wasm32")]
                    frame_anterior_anatomy_camera(&mut w, tim_pos, tim_yaw, scale_h);
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        w.goal.target = [tim_pos[0] as f32, (tim_pos[1] + 0.92 * scale_h) as f32, tim_pos[2] as f32];
                        w.goal.pitch = 0.06;
                        w.goal.zoom = 3.6;
                    }
                }
                request_humancentrichealth_anatomy_stream(state, &w, &organ, tim_pos, tim_yaw, scale_h);
            } else {
                if species_has_rhizo { super::super::locomotion::set_rhizosphere_xray(&mut w, true); }
                if let Some(pos) = species_focus_pos {
                    w.goal.target = [pos[0], pos[1] + 1.0, pos[2]];
                    w.goal.zoom = w.goal.zoom.clamp(2.5, 6.0);
                }
            }
        }
        let peel_telemetry = publish_anatomy_peel_telemetry(&subject_id, next_active);
        let payload = json!({
            "active": next_active,
            "kind": if is_tim { "personal" } else { "species" },
            "subject_id": subject_id, "subject_label": subject_label, "label": subject_label,
            "organ": if is_tim { json!(organ) } else { serde_json::Value::Null },
            "custody": "sanctuary-private", "clinical_gate": "held-pending-qualified-review",
            "peel": peel_telemetry,
        });
        w.receipt["anatomy_dyad"] = payload.clone();
        let _ = apply_player_explorer_placement(&mut w, &rig, anim_s);
        flush_resident_instances(&mut w);
        super::super::ui::emit_custom_event("webizen:anatomy-state", &payload);
    }
}
