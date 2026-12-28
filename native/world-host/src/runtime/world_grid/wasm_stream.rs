// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! WASM world-grid boot, 8-tile Cotter DEM activation, GPU CDLOD + regional pack streaming,
//! and calibrated spectral Ring-0 micro-morphology (retiring flat grey `0.52` placeholder blocks).

use super::clipmap::{
    update_world_grid_camera_origin, ACTIVE_TOROIDAL_CLIPMAP, LAZY_MORPHOLOGY_STREAM_IN_FLIGHT,
    MORPHOLOGY_RING0_MAX_ALTITUDE_M,
};
use super::geo_cdlod::{mount_active_dem_tile, DemTileRecord, COTTER_8_DEM_TILES};
use super::gpu_types::{
    WorldGridBootReceipt, ATOMIC_CELL_SIZE_M, CANONICAL_EMF_PROFILES_16, WORLD_GRID_Q42_URL,
    WORLD_GRID_SCHEMA, WORLD_GRID_VIBE_URL,
};
use super::zone_routing::ZoneRouteTarget;
use serde_json::{json, Value};

/// Resolve calibrated spectral albedo RGBA from `CANONICAL_EMF_PROFILES_16` for a Ring-0 archetype,
/// replacing legacy flat grey placeholder blocks.
fn spectral_colour_for_archetype(slug: &str) -> [f32; 4] {
    let idx = match slug {
        "river-cut-bank" => 4,
        "water-surface-riffle" => 6,
        "lake-littoral-shelf" => 10,
        "bevelled-kerb" => 8,
        "bay-mudflat" => 14,
        "coastal-sea-cliff" => 3,
        "coastal-beach-swash" => 13,
        "biogenic-aperture" => 1,
        _ => 0,
    };
    let rgb = CANONICAL_EMF_PROFILES_16[idx].refl_rgb_nir;
    [rgb[0], rgb[1], rgb[2], 1.0]
}

/// Mount all 8 `1 km x 1 km` Cotter `.f32` DEM tiles (offline-first from
/// `/data/ewm/datasets/regional-packs/cotter/world-tiles/`, falling back to `/intenteco/...`),
/// verifying `< 0.05 m` edge seam delta and registering into `locomotion::register_dem_heightfield_f32`.
async fn boot_cotter_8_dem_tiles() -> (usize, f32, String) {
    let mut loaded = 0usize;
    let mut max_seam = 0.0_f32;
    let mut digest_concat = Vec::with_capacity(COTTER_8_DEM_TILES.len() * 64);
    for spec in &COTTER_8_DEM_TILES {
        let expected_bytes = spec.grid_side * spec.grid_side * 4;
        let raw = match super::super::bytes(spec.local_url, expected_bytes).await {
            Ok(b) if b.len() == expected_bytes => b,
            _ => match super::super::bytes(spec.external_url, expected_bytes).await {
                Ok(b) if b.len() == expected_bytes => b,
                _ => continue,
            },
        };
        if let Ok(rec) = DemTileRecord::from_f32_le_bytes(
            spec.tile_id, spec.grid_ij, spec.origin_enu_m, spec.spacing_m, spec.grid_side, &raw,
        ) {
            if let Ok(seam) = mount_active_dem_tile(rec) {
                digest_concat.extend_from_slice(super::super::hash(&raw).as_bytes());
                loaded += 1;
                max_seam = max_seam.max(seam);
            }
        }
    }
    let composite_sha = if digest_concat.is_empty() {
        String::new()
    } else {
        super::super::hash(&digest_concat)
    };
    (loaded, max_seam, composite_sha)
}

/// Stream a regional pack's `.f32` DEM + PMTiles v3 curved vectors + 8-layer splats + hydrology.
pub(crate) fn stream_regional_pack_for_zone(
    state: &super::super::Shared,
    route: ZoneRouteTarget,
) {
    super::regional_render::set_active_region_early(
        &route.regional_pack_id,
        route.target_wgs84[0],
        route.target_wgs84[1],
    );
    let s_clone = state.clone();
    wasm_bindgen_futures::spawn_local(async move {
        if route.uses_cotter_local_mosaic {
            let (loaded, max_seam, sha) = boot_cotter_8_dem_tiles().await;
            if loaded > 0 {
                super::regional_render::mount_cotter_outer_splatted_terrain(
                    &s_clone, loaded, max_seam, sha,
                );
            }
            return;
        }
        super::regional_render::apply_regional_pack_to_world(&s_clone, route).await;
    });
}

/// Boot the zero-JSON Computational World Grid ontology (`world-grid-suite.q42`), activate
/// all 8 Cotter `1 km x 1 km` DEM `.f32` tiles into GPU CDLOD + `locomotion`, and initialize
/// the GPU-CDLOD-backed clipmap tracker (`SOTA-07`).
pub(crate) async fn boot_world_grid_runtime(
    state: &super::super::Shared,
) -> Result<WorldGridBootReceipt, wasm_bindgen::JsValue> {
    use qualia_core_db::q42::q42_volume::WasmSliceQ42Reader;

    let q42_bytes = super::super::bytes(WORLD_GRID_Q42_URL, 2 * 1024 * 1024).await?;
    let q42_sha256 = super::super::hash(&q42_bytes);
    let reader = WasmSliceQ42Reader::open(&q42_bytes).map_err(|e| super::super::err(e.to_string()))?;
    let q42_quins = reader
        .collect_all_quins()
        .map_err(|e| super::super::err(e.to_string()))?
        .len();

    let (q42_admitted_to_host, init_cam) = if let Ok(mut w) = state.try_borrow_mut() {
        let ok = w
            .host
            .admit_q42_slice(
                &q42_bytes,
                "world-grid-suite-v1.1",
                WORLD_GRID_Q42_URL,
                None,
                true,
            )
            .is_ok();
        let cam = [
            w.camera.target[0] as f64,
            w.camera.target[2] as f64,
            (w.camera.zoom as f64).max(1.7),
        ];
        (ok, cam)
    } else {
        (false, [0.0, 0.0, 1.7])
    };

    let vibe_bytes = super::super::bytes(WORLD_GRID_VIBE_URL, 512 * 1024).await?;
    let vibe_sha256 = super::super::hash(&vibe_bytes);
    let vibe_src = String::from_utf8(vibe_bytes.clone())
        .map_err(|_| super::super::err("environment-resolver.vibe is not valid UTF-8"))?;
    let (probe_scale_near, probe_scale_clipmap) = {
        #[cfg(feature = "qualia-runtime")]
        {
            if let Ok(mut w) = state.try_borrow_mut() {
                let near = crate::policy::evaluate(&mut w.host, &vibe_src, "resolve_scale_level", &[json!(5.0)]).ok();
                let far = crate::policy::evaluate(&mut w.host, &vibe_src, "resolve_scale_level", &[json!(120.0)]).ok();
                (near, far)
            } else {
                (None, None)
            }
        }
        #[cfg(not(feature = "qualia-runtime"))]
        {
            let _ = vibe_src;
            (None, None)
        }
    };

    // Record active portal terrain pipeline honestly ("portal_terrain_wgsl" vs "webgl2_splat")
    if let Ok(w) = state.try_borrow() {
        let pipe_js = w.portal.shader_pipeline_receipt();
        let backend = js_sys::JSON::stringify(&pipe_js)
            .ok()
            .and_then(|s| s.as_string())
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v["backend"].as_str().map(str::to_string))
            .unwrap_or_default();
        let pipeline_label = if backend == "webgpu" { "portal_terrain_wgsl" } else { "webgl2_splat" };
        super::geo_cdlod::set_active_terrain_pipeline(pipeline_label);
    }

    // Activate all 8 Cotter 1 km x 1 km .f32 DEM tiles into CDLOD & locomotion heightfield
    let (cotter_tiles_loaded, cotter_max_seam_m, cotter_sha256) = boot_cotter_8_dem_tiles().await;
    if cotter_tiles_loaded > 0 && super::regional_render::is_cotter_region_active() {
        super::regional_render::mount_cotter_outer_splatted_terrain(
            state, cotter_tiles_loaded, cotter_max_seam_m, cotter_sha256,
        );
    }

    let clip_summary = update_world_grid_camera_origin(init_cam[0], init_cam[1], init_cam[2]);
    let active_rings = clip_summary.active_ring_mask.count_ones() as usize;
    let (_nodes, _tris, active_pipe, limb_trans) = super::geo_cdlod::active_cdlod_telemetry();

    let receipt = WorldGridBootReceipt {
        schema: WORLD_GRID_SCHEMA.to_string(),
        zero_json_ontology: true,
        q42_url: WORLD_GRID_Q42_URL.to_string(),
        q42_sha256,
        q42_bytes: q42_bytes.len(),
        q42_quins,
        q42_admitted_to_host,
        vibe_url: WORLD_GRID_VIBE_URL.to_string(),
        vibe_sha256,
        vibe_bytes: vibe_bytes.len(),
        webgl2_uniform_profiles: CANONICAL_EMF_PROFILES_16.len(),
        active_clipmap_rings: active_rings,
        cold_boot_10d_fetches: 0,
        verified_neutral_tiles: Vec::new(),
        probe_scale_near,
        probe_scale_clipmap,
        probe_river_tile: Some(json!({
            "cotter_dem_tiles_mounted": cotter_tiles_loaded,
            "cotter_max_edge_seam_m": cotter_max_seam_m,
            "cdlod_nodes_selected": clip_summary.cdlod_nodes_selected,
            "cdlod_mesh_triangles": clip_summary.cdlod_mesh_triangles,
            "active_terrain_pipeline": active_pipe,
            "limb_zenith_transmittance": limb_trans,
        })),
        probe_lake_tile: None,
        probe_bay_tile: None,
        probe_coast_tile: None,
        probe_coast_emf: None,
        probe_social_gate_ok: None,
        probe_social_gate_grief_blocked: None,
        probe_burrow_gate: None,
    };

    publish_world_grid_receipt(&receipt);
    Ok(receipt)
}

/// Lazily fetch and upload calibrated Ring-0 `30 cm` `.10d` morphology archetypes requested by
/// Ring 0 using spectral EMF albedo (zero flat grey `0.52` placeholder blocks).
pub async fn stream_lazy_requested_morphology_tiles(
    state: &super::super::Shared,
) -> Result<usize, wasm_bindgen::JsValue> {
    let pending =
        ACTIVE_TOROIDAL_CLIPMAP.with(|cell| cell.borrow_mut().take_pending_lazy_archetypes());
    if pending.is_empty() {
        return Ok(0);
    }

    let mut admitted_batch: Vec<(String, super::super::Asset, wasm_bindgen::JsValue)> = Vec::new();
    for slug in pending {
        let asset_id = format!("world-grid-neutral--{slug}");
        let url = format!("/intenteco/cotter-bend-terrain/dist/base-tiles/neutral/{slug}.10d");
        let Ok(raw) = super::super::bytes(&url, 256 * 1024).await else {
            continue;
        };
        if super::super::admission::check(&asset_id, &raw).is_err() {
            continue;
        }
        let sha256 = super::super::hash(&raw);
        let placements =
            ACTIVE_TOROIDAL_CLIPMAP.with(|cell| cell.borrow().placements_for_slug(&slug));
        let asset = super::super::Asset {
            id: asset_id,
            url,
            colour: spectral_colour_for_archetype(&slug),
            sha256,
            placements,
        };
        if let Ok(packed) = super::super::boot::scene_asset_object(&asset, &raw) {
            admitted_batch.push((slug, asset, packed));
        }
    }

    if admitted_batch.is_empty() {
        return Ok(0);
    }

    let mut uploaded_count = 0usize;
    if let Ok(mut world) = state.try_borrow_mut() {
        let assets_js = world
            .resident_js_assets
            .get_or_insert_with(js_sys::Array::new)
            .clone();
        let old_js_len = assets_js.length();
        let old_len = world.scene.assets.len();
        let mut newly_added_slugs = Vec::new();
        let mut placements_refreshed = false;

        for (slug, asset, packed) in admitted_batch {
            let fresh_placements =
                ACTIVE_TOROIDAL_CLIPMAP.with(|cell| cell.borrow().placements_for_slug(&slug));
            if let Some(existing) = world
                .scene
                .assets
                .iter_mut()
                .find(|existing| existing.id == asset.id)
            {
                if !fresh_placements.is_empty() {
                    existing.placements = fresh_placements;
                    placements_refreshed = true;
                }
                newly_added_slugs.push(slug);
                continue;
            }
            let mut asset_to_mount = asset;
            if !fresh_placements.is_empty() {
                asset_to_mount.placements = fresh_placements;
            }
            assets_js.push(&packed);
            world.scene.assets.push(asset_to_mount);
            newly_added_slugs.push(slug);
        }

        if world.scene.assets.len() > old_len || placements_refreshed {
            let mut slot_err: Option<String> = None;
            super::super::stream::slot_sync::with_slot_tracker_mut(|tracker| {
                for idx in 0..assets_js.length() {
                    let obj = assets_js.get(idx);
                    let id = js_sys::Reflect::get(&obj, &"id".into())
                        .ok()
                        .and_then(|v| v.as_string())
                        .unwrap_or_default();
                    if id.is_empty() {
                        continue;
                    }
                    let Ok(bytes_val) = js_sys::Reflect::get(&obj, &"bytes".into()) else {
                        continue;
                    };
                    let bytes = js_sys::Uint8Array::new(&bytes_val).to_vec();
                    let Some((sha256, colour, placements)) = world
                        .scene
                        .assets
                        .iter()
                        .find(|a| a.id == id)
                        .map(|a| (a.sha256.clone(), a.colour, a.placements.clone()))
                    else {
                        continue;
                    };
                    if let Err(reason) = tracker.upsert_slot(
                        &mut world.portal, &id, &bytes, &sha256, colour, 0, &placements,
                    ) {
                        slot_err = Some(reason);
                        break;
                    }
                }
            });
            if let Some(reason) = slot_err {
                assets_js.set_length(old_js_len);
                world.scene.assets.truncate(old_len);
                return Err(super::super::err(reason));
            }
            let pipe_js = world.portal.shader_pipeline_receipt();
            let material_pipeline = js_sys::JSON::stringify(&pipe_js)
                .ok()
                .and_then(|s| s.as_string())
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                .is_some_and(|v| matches!(v["backend"].as_str(), Some("webgpu" | "webgl2")));
            let receipt = super::super::stream::slot_sync::with_slot_tracker_mut(|tracker| {
                tracker.build_receipt_value(&world.portal, 0, material_pipeline)
            });
            let scene = world.scene.clone();
            let _ = super::super::instances::bind_resident(&mut world.portal, &scene, &receipt, None);
            uploaded_count = newly_added_slugs.len();
            ACTIVE_TOROIDAL_CLIPMAP.with(|cell| {
                let mut st = cell.borrow_mut();
                for slug in &newly_added_slugs { st.mark_archetype_uploaded(slug); }
            });
        }
    }
    Ok(uploaded_count)
}

#[cfg(feature = "qualia-runtime")]
struct LazyStreamInFlightGuard;

#[cfg(feature = "qualia-runtime")]
impl Drop for LazyStreamInFlightGuard {
    fn drop(&mut self) {
        LAZY_MORPHOLOGY_STREAM_IN_FLIGHT.with(|f| f.set(false));
    }
}

/// Live per-frame World Grid tick coupling GPU CDLOD + Ring-0 morphology to `LIVE_PLENUM_WORLD`.
#[cfg(feature = "qualia-runtime")]
pub(crate) fn tick_world_grid_with_live_plenum_in_world(
    state: &super::super::Shared,
    world: &mut super::super::World,
    cam_x: f64,
    cam_z: f64,
    altitude_m: f64,
) -> bool {
    if !super::regional_render::is_cotter_region_active() {
        return false;
    }
    super::super::plenum_world::ensure_catchment_m64_streamed();

    let should_eval = ACTIVE_TOROIDAL_CLIPMAP.with(|cell| {
        let st = cell.borrow();
        if !st.initialized {
            return true;
        }
        let was_active = st.rings[0].active;
        let now_active = altitude_m <= MORPHOLOGY_RING0_MAX_ALTITUDE_M;
        if was_active != now_active {
            return true;
        }
        let dx = (cam_x - st.last_camera_xz[0]).abs();
        let dz = (cam_z - st.last_camera_xz[1]).abs();
        let step_thresh = if now_active {
            (ATOMIC_CELL_SIZE_M as f64) * 0.95
        } else {
            2.4
        };
        dx >= step_thresh || dz >= step_thresh
    });
    if !should_eval {
        return false;
    }

    let fallback_catchment = |x: f64, z: f64| -> (f64, f64, [f32; 2]) {
        let ground_y = super::super::locomotion::terrain_height_at(x, z);
        if z.abs() <= 295.0 {
            let rx = super::super::locomotion::catchment_river_x(z);
            let w_ch = 4.8 + 2.0 * (z * 0.023 + 0.4).sin().powi(2);
            if (x - rx).abs() <= w_ch + 2.0 {
                let depth = (0.24 - ground_y).max(0.0);
                if depth > 0.04 {
                    return (ground_y, depth, [0.06, 0.42]);
                }
            }
        }
        (ground_y, 0.0, [0.0, 0.0])
    };

    let (summary, has_pending) = super::super::plenum_world::with_live_plenum_world(|plenum| {
        ACTIVE_TOROIDAL_CLIPMAP.with(|cell| {
            let mut st = cell.borrow_mut();
            let sum = st.update_camera_with_plenum_and_fallback(
                cam_x,
                cam_z,
                altitude_m,
                plenum,
                Some(&fallback_catchment),
            );
            let pending = !st.pending_lazy_archetypes.is_empty();
            (sum, pending)
        })
    });

    let mut any_updated = false;
    if (summary.rings_shifted_mask & 1) != 0 || !summary.ring0_morphology_active {
        for asset in &mut world.scene.assets {
            if let Some(slug) = asset.id.strip_prefix("world-grid-neutral--") {
                let next_pls =
                    ACTIVE_TOROIDAL_CLIPMAP.with(|cell| cell.borrow().placements_for_slug(slug));
                if asset.placements.len() != next_pls.len() || !next_pls.is_empty() {
                    asset.placements = next_pls;
                    any_updated = true;
                }
            }
        }
    }

    if (!summary.newly_queued_archetypes.is_empty() || has_pending)
        && !LAZY_MORPHOLOGY_STREAM_IN_FLIGHT.with(|f| f.get())
    {
        LAZY_MORPHOLOGY_STREAM_IN_FLIGHT.with(|f| f.set(true));
        let s_clone = state.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let _reset_on_drop = LazyStreamInFlightGuard;
            let _ = stream_lazy_requested_morphology_tiles(&s_clone).await;
        });
    }
    any_updated
}

#[cfg(feature = "qualia-runtime")]
pub fn tick_world_grid_with_live_plenum(
    state: &super::super::Shared,
    cam_x: f64,
    cam_z: f64,
    altitude_m: f64,
) {
    let Ok(mut world) = state.try_borrow_mut() else {
        return;
    };
    let any_updated =
        tick_world_grid_with_live_plenum_in_world(state, &mut world, cam_x, cam_z, altitude_m);
    if any_updated {
        if let Ok(receipt_js) = world.portal.scene_render_receipt() {
            if let Ok(s) = js_sys::JSON::stringify(&receipt_js) {
                if let Some(txt) = s.as_string() {
                    if let Ok(receipt) = serde_json::from_str::<Value>(&txt) {
                        let scene = world.scene.clone();
                        let _ = super::super::instances::bind_resident(
                            &mut world.portal,
                            &scene,
                            &receipt,
                            None,
                        );
                    }
                }
            }
        }
    }
}

pub(crate) fn publish_world_grid_receipt(receipt: &WorldGridBootReceipt) {
    let val = serde_json::to_value(receipt).unwrap_or_else(|_| json!({}));
    if let Some(win) = web_sys::window() {
        if let Ok(js_val) = js_sys::JSON::parse(&val.to_string()) {
            let _ = js_sys::Reflect::set(&win, &"__webizenWorldGrid".into(), &js_val);
        }
    }
    super::super::ui::emit_custom_event("webizen:world-grid-ready", &val);
}
