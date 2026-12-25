pub mod activity;
mod admission;
pub mod anvil_output_guard;
#[cfg(target_arch = "wasm32")]
mod australia_map;
mod boot;
pub mod camera_director;
mod catalog;
pub mod character;
pub mod civics_sim;
mod consent;
mod creation_loader;
mod drive_region;
pub mod dynamic_world;
mod epistemic_grid;
#[cfg(target_arch = "wasm32")]
mod explorer_ui;
mod frame_telemetry;
mod gis_ingest;
mod gis_join;
mod graphics;
#[cfg(target_arch = "wasm32")]
mod history_dossier;
mod input;
mod instances;
mod instruments;
pub mod journal;
mod knowledge;
mod locomotion;
mod macros;
mod ocs_frames;
mod play;
pub mod plenum_actor;
pub mod plenum_choreography;
pub mod plenum_events;
pub mod plenum_render_governor;
pub mod plenum_safety;
pub mod plenum_world;
pub mod plenum_world_expansion;
pub mod proximity_scheduler;
pub mod rdf_diagnostics;
mod scene_q42;
mod celestial_bodies;
mod celestial_sky;
mod hmc_physics;
mod hmc_zone_loader;
mod hyg_star_dome;
mod space_paths;
mod space_taxi;
mod stream;
mod textures;
pub mod tile_region;
mod ui;
pub mod vehicle;
pub mod vehicle_camera;
pub mod wildlife_yield;
pub mod world_grid;
use crate::{
    graph,
    policy::{self, Camera},
};
pub use boot::boot;
use qualia_core_db::{
    render::portal::{portal_abort_webgpu, portal_init_webgpu, probe_portal_graphics},
    vibe_host::PoetSnapshot,
    QualiaPortal,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    collections::BTreeSet,
    rc::Rc,
    sync::atomic::{AtomicBool, Ordering},
};
use wasm_bindgen::{prelude::*, JsCast};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{
    AbortController, Element, Event, HtmlCanvasElement, HtmlInputElement, HtmlSelectElement,
    KeyboardEvent, MouseEvent, PointerEvent, WheelEvent,
};
type Shared = Rc<RefCell<World>>;
struct World {
    portal: QualiaPortal,
    canvas: HtmlCanvasElement,
    host: PoetSnapshot,
    source: String,
    graph: graph::Graph,
    camera: Camera,
    goal: Camera,
    reduced: bool,
    drag: Option<(i32, f32, f32, f32, f32)>,
    last_input: f64,
    last_frame: f64,
    last_receipt: f64,
    frames: u64,
    timings: frame_telemetry::FrameTelemetry,
    pending_pick: bool,
    pending_pick_age: u8,
    benchmarking: bool,
    receipt: Value,
    scene: Scene,
    ewm: Option<EwmLive>,
    macros: Option<macros::Live>,
    upload: Value,
    play_mode: bool,
    play_observer: Option<Camera>,
    play_purpose: String,
    play_focus_group: Option<String>,
    resident_js_assets: Option<js_sys::Array>,
    /// Space-camp celestial globes. EWM catchment does not retain `resident_js_assets`,
    /// so these Range in as their own GPU scene once `ScaleRegime != LocalEnu`.
    celestial_js_assets: Option<js_sys::Array>,
    /// Tracks whether terrestrial `.hmc` river geometry, wakes, and tensor markers
    /// have been cleared while `ScaleRegime != LocalEnu` so no river ribbon leaks into space.
    water_hidden_for_space: bool,
}
struct EwmLive {
    catalog: catalog::Catalog,
    selection: stream::selection::LiveSelection,
    colours: Vec<(String, [f32; 4])>,
    textures: Vec<textures::Texture>,
    enhancement_pending: bool,
    catchment_owns_window: bool,
    place_volume_pending: bool,
    busy: Rc<AtomicBool>,
    abort: Rc<RefCell<Option<Rc<AbortController>>>>,
}
struct EwmTileJob {
    catalog: catalog::Catalog,
    ids: Vec<String>,
    place_id: String,
    omitted: Vec<String>,
    admit_place_volume: bool,
    colours: Vec<(String, [f32; 4])>,
    textures: Vec<textures::Texture>,
    tile: (i32, i32),
    busy: Rc<AtomicBool>,
    controller: Rc<AbortController>,
}
#[derive(Clone, Deserialize)]
pub(crate) struct Asset {
    pub(crate) id: String,
    pub(crate) url: String,
    pub(crate) colour: [f32; 4],
    pub(crate) sha256: String,
    #[serde(default)]
    pub(crate) placements: Vec<instances::Placement>,
}
#[derive(Clone, Deserialize)]
pub(crate) struct Water {
    pub(crate) positions: Vec<f32>,
    pub(crate) indices: Vec<u32>,
    #[serde(default)]
    pub(crate) hydrology: Option<scene_q42::WaterHydrologyConfig>,
}
#[derive(Clone, Deserialize)]
pub(crate) struct Scene {
    pub(crate) schema: String,
    pub(crate) assets: Vec<Asset>,
    #[serde(default)]
    pub(crate) textures: Vec<textures::Texture>,
    pub(crate) water: Option<Water>,
    pub(crate) triangle_count: Option<u64>,
    pub(crate) vertex_count: Option<u64>,
    pub(crate) expanded_triangle_count: Option<u64>,
}
fn err(v: impl ToString) -> JsValue {
    JsValue::from_str(&v.to_string())
}
fn doc() -> web_sys::Document {
    web_sys::window().unwrap().document().unwrap()
}
fn now() -> f64 {
    web_sys::window().unwrap().performance().unwrap().now()
}
fn element(id: &str, tag: &str) -> Result<Element, JsValue> {
    let d = doc();
    if let Some(e) = d.get_element_by_id(id) {
        return Ok(e);
    }
    let e = d.create_element(tag)?;
    e.set_id(id);
    d.body().ok_or(err("No document body"))?.append_child(&e)?;
    Ok(e)
}
fn text(id: &str, value: &str) {
    if let Some(e) = doc().get_element_by_id(id) {
        e.set_text_content(Some(value));
    }
    if id == "native-world-status" {
        creation_loader::on_status_update(value);
    }
}
fn same_origin(path: &str) -> Result<(), JsValue> {
    let norm = admission::normalize_qualia_or_http_logical_url(path);
    if !norm.starts_with('/')
        || norm.starts_with("//")
        || norm.contains("..")
        || norm.contains('\\')
    {
        Err(err("Invalid same-origin artifact path"))
    } else {
        Ok(())
    }
}
pub(crate) fn is_http_page_context() -> bool {
    web_sys::window()
        .and_then(|w| w.location().protocol().ok())
        .is_some_and(|p| p.eq_ignore_ascii_case("http:"))
}
pub(crate) fn resolve_fetch_url(path: &str) -> String {
    let normalized = admission::normalize_qualia_or_http_logical_url(path);
    let path = normalized.as_str();
    if let Some(rest) = path.strip_prefix("/source/") {
        return format!("https://mediaprophet.github.io/qualiaDB/{rest}");
    }
    if !path.starts_with('/') || path.starts_with("//") || path.starts_with("/webizen-website/") {
        return path.to_string();
    }
    let prefix = web_sys::window()
        .and_then(|w| w.location().pathname().ok())
        .and_then(|p| {
            if p == "/webizen-website" || p.starts_with("/webizen-website/") {
                Some("/webizen-website")
            } else {
                None
            }
        });
    match prefix {
        Some(base) if path == "/" => format!("{base}/"),
        Some(base) => format!("{base}{path}"),
        None => path.to_string(),
    }
}
pub(crate) fn is_local_dev_host() -> bool {
    web_sys::window()
        .and_then(|w| w.location().hostname().ok())
        .map(|h| {
            let lower = h.to_ascii_lowercase();
            lower == "localhost" || lower == "127.0.0.1" || lower == "::1" || lower == "[::1]"
        })
        .unwrap_or(false)
}

fn configured_asset_mirrors() -> Vec<String> {
    let attr = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("native-world"))
        .and_then(|el| el.get_attribute("data-asset-mirror"))
        .unwrap_or_default();
    let allow_http = is_local_dev_host() || is_http_page_context();
    attr.split(',')
        .map(str::trim)
        .filter(|s| {
            s.starts_with("https://") || (allow_http && s.starts_with("http://"))
        })
        .map(|s| s.trim_end_matches('/').to_string())
        .collect()
}

fn candidate_fetch_urls(raw_path: &str) -> Vec<String> {
    let norm = admission::normalize_qualia_or_http_logical_url(raw_path);
    let path = norm.as_str();
    let local_url = resolve_fetch_url(path);
    let mut remote_urls: Vec<String> = Vec::new();
    // 1. Honor any host/RDF-configured HTTP/HTTPS asset mirror base URLs first (host-agnostic).
    if path.starts_with("/intenteco/")
        || path.starts_with("/poiesis/")
        || path.starts_with("/humancentrichealth/")
    {
        for mirror in configured_asset_mirrors() {
            remote_urls.push(format!("{mirror}{path}"));
        }
    }
    // 2. Fallback to allowlisted public HTTPS repository mirrors declared in admission.rs.
    if let Some(rest) = path.strip_prefix("/intenteco/") {
        if let Some((slug, sub)) = rest.split_once('/') {
            if !slug.is_empty() && !sub.is_empty() {
                remote_urls.push(format!(
                    "https://raw.githubusercontent.com/intenteco/{slug}/main/{sub}"
                ));
            }
        }
    } else if let Some(rest) = path.strip_prefix("/poiesis/") {
        if let Some((slug, sub)) = rest.split_once('/') {
            if !slug.is_empty() && !sub.is_empty() {
                remote_urls.push(format!(
                    "https://raw.githubusercontent.com/qualia-poiesis/{slug}/main/{sub}"
                ));
            }
        }
    } else if let Some(rest) = path.strip_prefix("/humancentrichealth/") {
        if let Some((slug, sub)) = rest.split_once('/') {
            if !slug.is_empty() && !sub.is_empty() {
                remote_urls.push(format!(
                    "https://raw.githubusercontent.com/humancentrichealth/{slug}/main/{sub}"
                ));
            }
        }
    } else if let Some(sub) = path.strip_prefix("/data/ewm/history-exhibit-01/assets/") {
        if !sub.is_empty() {
            remote_urls.push(format!(
                "https://raw.githubusercontent.com/WebCivics/australian-history/main/exhibits/beyond_the_limits_lhotsky_mcfarlane/assets/{sub}"
            ));
        }
    }
    let mut urls = Vec::with_capacity(remote_urls.len() + 1);
    if !remote_urls.is_empty() {
        if is_local_dev_host() {
            urls.push(local_url);
            urls.extend(remote_urls);
        } else {
            urls.extend(remote_urls);
            urls.push(local_url);
        }
    } else {
        urls.push(local_url);
    }
    urls
}

async fn bytes(raw_path: &str, limit: usize) -> Result<Vec<u8>, JsValue> {
    let norm = admission::normalize_qualia_or_http_logical_url(raw_path);
    let path = norm.as_str();
    same_origin(path)?;
    let candidates = candidate_fetch_urls(path);
    let win = web_sys::window().ok_or_else(|| err("No browser window"))?;
    let mut last_status: u16 = 0;
    for fetch_url in &candidates {
        let Ok(resp_val) = JsFuture::from(win.fetch_with_str(fetch_url)).await else {
            continue;
        };
        let Ok(response) = resp_val.dyn_into::<web_sys::Response>() else {
            continue;
        };
        if !response.ok() {
            last_status = response.status();
            if last_status == 404 && is_local_dev_host() && fetch_url.starts_with('/') {
                break;
            }
            continue;
        }
        let ab = JsFuture::from(response.array_buffer()?).await?;
        let raw = js_sys::Uint8Array::new(&ab);
        if raw.length() as usize > limit {
            return Err(err("Artifact exceeds native host load budget"));
        }
        return Ok(raw.to_vec());
    }
    Err(err(format!("Could not load {path}: {last_status}")))
}
async fn json_file(path: &str, limit: usize) -> Result<Value, JsValue> {
    serde_json::from_slice(&bytes(path, limit).await?).map_err(err)
}
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub(super) fn apply_scene_water(
    portal: &mut QualiaPortal,
    water: &Water,
    settings: &Value,
) -> Result<bool, JsValue> {
    if let Some(ref hyd) = water.hydrology {
        portal.set_water_regime_named(&hyd.regime, hyd.flow_angle_rad)?;
        portal.set_water_profile(&hyd.profile)?;
        portal.set_water_surface(
            hyd.colour_rgba[0],
            hyd.colour_rgba[1],
            hyd.colour_rgba[2],
            hyd.colour_rgba[3],
            hyd.wave_amplitude,
            hyd.wave_frequency,
            hyd.quality_tier,
        );
        portal.set_water_emf_band(
            hyd.emf_band_id,
            hyd.stokes_polarizer_gain,
            hyd.stokes_analyzer_angle_rad,
        )?;
        portal.set_water_weather(
            hyd.weather[0],
            hyd.weather[1],
            hyd.weather[2],
            hyd.weather[3],
        )?;
        // Calm meandering Cotter Bend reach: disable waterfall plunge-pool whiteout unless an explicit cascade slope exists.
        let calm_cascade = if hyd.regime == "river" && hyd.cascade[0] <= 1.25 {
            0.0_f32
        } else {
            hyd.cascade[0]
        };
        portal.set_water_cascade(calm_cascade, hyd.cascade[1], hyd.cascade[2])?;
        if !hyd.optics_emf_raw.is_empty() {
            portal.set_water_emf_envelope(&hyd.optics_emf_raw)?;
        }
        if !hyd.obstacles_packed.is_empty() {
            portal.set_water_obstacles_packed(&hyd.obstacles_packed)?;
        }
    }
    let (mut min_z, mut max_z) = (f32::INFINITY, f32::NEG_INFINITY);
    for v in water.positions.chunks_exact(3) {
        if v[2].is_finite() {
            min_z = min_z.min(v[2]);
            max_z = max_z.max(v[2]);
        }
    }
    let z_span = if max_z >= min_z { max_z - min_z } else { 0.0 };
    let admitted = if z_span >= 500.0 {
        // Full-span (>= 500 m, e.g. 610 m) spline-ribbon watercourse with tucked bank skirts:
        // preserve 100% of authored triangles with zero sawtooth deletion (`WP-40`).
        portal.set_water_geometry(&water.positions, &water.indices)?
    } else {
        // Legacy < 500 m strip fallback: keep Cotter River inside its natural creek bed
        // (`|x - catchment_river_x(z)| <= 8.5 m`) and dry across the campsite clearing.
        let mut summer_positions = water.positions.clone();
        for v in summer_positions.chunks_exact_mut(3) {
            v[1] -= 0.34_f32;
        }
        let mut summer_indices = Vec::with_capacity(water.indices.len());
        for tri in water.indices.chunks_exact(3) {
            let mut inside_campsite_or_bank = false;
            let mut cx = 0.0_f64;
            let mut cz = 0.0_f64;
            let mut count = 0.0_f64;
            for &idx in tri {
                let base = (idx as usize) * 3;
                if base + 2 < summer_positions.len() {
                    let x = summer_positions[base] as f64;
                    let z = summer_positions[base + 2] as f64;
                    cx += x;
                    cz += z;
                    count += 1.0;
                    let d_camp = (x + 20.5).hypot(z - 28.5);
                    let river_dist = (x - locomotion::catchment_river_x(z)).abs();
                    if d_camp < 22.0 || river_dist > 8.5 {
                        inside_campsite_or_bank = true;
                        break;
                    }
                }
            }
            if !inside_campsite_or_bank && count > 0.5 {
                cx /= count;
                cz /= count;
                if (cx + 20.5).hypot(cz - 28.5) < 22.0
                    || (cx - locomotion::catchment_river_x(cz)).abs() > 8.5
                {
                    inside_campsite_or_bank = true;
                }
            }
            if !inside_campsite_or_bank {
                summer_indices.extend_from_slice(tri);
            }
        }
        portal.set_water_geometry(&summer_positions, &summer_indices)?
    };
    if admitted && water.hydrology.is_none() {
        let cfg = &settings["water"];
        let _rgba: [f32; 4] = serde_json::from_value(cfg["colour"].clone()).map_err(err)?;
        portal.set_water_regime_named("river", Some(1.111))?;
        portal.set_water_profile("eucalyptus_blackwater")?;
        portal.set_water_surface(
            0.11_f32,
            0.16_f32,
            0.09_f32,
            0.66_f32,
            cfg["amplitude"].as_f64().unwrap_or(0.025).max(0.048) as f32,
            cfg["frequency"].as_f64().unwrap_or(1.0).max(2.15) as f32,
            cfg["quality"].as_u64().unwrap_or(1).max(2) as u32,
        );
    }
    Ok(admitted)
}

fn set_space_water_hidden(w: &mut World, hide: bool) -> Result<(), JsValue> {
    if hide {
        if !w.water_hidden_for_space {
            w.portal.set_water_wakes_packed(&[])?;
            w.portal.set_water_geometry(&[], &[])?;
            w.water_hidden_for_space = true;
        }
    } else if w.water_hidden_for_space {
        if let Some(water) = w.scene.water.clone() {
            let settings = w.receipt["presentation_settings"].clone();
            apply_scene_water(&mut w.portal, &water, &settings)?;
        }
        w.water_hidden_for_space = false;
    }
    Ok(())
}
struct ActiveTerrainHeightGrid {
    min_x: f64,
    max_x: f64,
    min_z: f64,
    max_z: f64,
    n: usize,
    heights: Vec<f32>,
}

thread_local! {
    static ACTIVE_TERRAIN_GRID: RefCell<Option<ActiveTerrainHeightGrid>> = const { RefCell::new(None) };
}

pub(crate) fn register_terrain_height_grid_from_10d(raw: &[u8]) {
    let Ok(mesh) = qualia_core_db::render::compile_10d::decode_10d_mesh(raw) else {
        return;
    };
    if mesh.positions.len() < 16 {
        return;
    }
    let (mut min_x, mut max_x, mut min_z, mut max_z) =
        (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for p in &mesh.positions {
        let x = p[0] as f64;
        let z = p[2] as f64;
        if x.is_finite() && z.is_finite() && p[1].is_finite() {
            if x < min_x { min_x = x; }
            if x > max_x { max_x = x; }
            if z < min_z { min_z = z; }
            if z > max_z { max_z = z; }
        }
    }
    if !(max_x > min_x + 1.0 && max_z > min_z + 1.0) {
        return;
    }
    const N: usize = 128;
    let mut heights = vec![f32::NEG_INFINITY; N * N];
    let inv_w = (N - 1) as f64 / (max_x - min_x);
    let inv_d = (N - 1) as f64 / (max_z - min_z);
    for p in &mesh.positions {
        if !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite() {
            continue;
        }
        let ix = (((p[0] as f64 - min_x) * inv_w).round() as isize).clamp(0, (N - 1) as isize) as usize;
        let iz = (((p[2] as f64 - min_z) * inv_d).round() as isize).clamp(0, (N - 1) as isize) as usize;
        let cell = &mut heights[iz * N + ix];
        if p[1] > *cell {
            *cell = p[1];
        }
    }
    // Fill any sparse cells with nearest valid height so no hole allows underground clipping
    for pass in 0..2 {
        let prev = heights.clone();
        for iz in 0..N {
            for ix in 0..N {
                if prev[iz * N + ix].is_finite() {
                    continue;
                }
                let mut best = f32::NEG_INFINITY;
                for dz in -1isize..=1 {
                    for dx in -1isize..=1 {
                        let nx = ix as isize + dx;
                        let nz = iz as isize + dz;
                        if nx >= 0 && nx < N as isize && nz >= 0 && nz < N as isize {
                            let v = prev[nz as usize * N + nx as usize];
                            if v > best {
                                best = v;
                            }
                        }
                    }
                }
                if best.is_finite() {
                    heights[iz * N + ix] = best;
                } else if pass == 1 {
                    heights[iz * N + ix] = 2.0;
                }
            }
        }
    }
    ACTIVE_TERRAIN_GRID.with(|g| {
        *g.borrow_mut() = Some(ActiveTerrainHeightGrid {
            min_x,
            max_x,
            min_z,
            max_z,
            n: N,
            heights,
        });
    });
}

pub(crate) fn sample_active_terrain_height(x: f64, z: f64) -> Option<f64> {
    ACTIVE_TERRAIN_GRID.with(|g| {
        let borrow = g.borrow();
        let grid = borrow.as_ref()?;
        let u = ((x - grid.min_x) / (grid.max_x - grid.min_x) * (grid.n - 1) as f64)
            .clamp(0.0, (grid.n - 1) as f64 - 0.0001);
        let v = ((z - grid.min_z) / (grid.max_z - grid.min_z) * (grid.n - 1) as f64)
            .clamp(0.0, (grid.n - 1) as f64 - 0.0001);
        let ix = u as usize;
        let iz = v as usize;
        let fx = u - ix as f64;
        let fz = v - iz as f64;
        let n = grid.n;
        let h00 = grid.heights[iz * n + ix] as f64;
        let h10 = grid.heights[iz * n + ix + 1] as f64;
        let h01 = grid.heights[(iz + 1) * n + ix] as f64;
        let h11 = grid.heights[(iz + 1) * n + ix + 1] as f64;
        Some(
            h00 * (1.0 - fx) * (1.0 - fz)
                + h10 * fx * (1.0 - fz)
                + h01 * (1.0 - fx) * fz
                + h11 * fx * fz,
        )
    })
}

fn live_terrain_or_catchment_ground_at(x: f64, z: f64) -> f64 {
    let custom = ACTIVE_TERRAIN_GRID.with(|g| {
        let borrow = g.borrow();
        let grid = borrow.as_ref()?;
        let u = ((x - grid.min_x) / (grid.max_x - grid.min_x) * (grid.n - 1) as f64)
            .clamp(0.0, (grid.n - 1) as f64 - 0.0001);
        let v = ((z - grid.min_z) / (grid.max_z - grid.min_z) * (grid.n - 1) as f64)
            .clamp(0.0, (grid.n - 1) as f64 - 0.0001);
        let ix = u as usize;
        let iz = v as usize;
        let n = grid.n;
        // Conservative max of the 4 surrounding cell heights so camera never clips slopes or cliffs
        let h00 = grid.heights[iz * n + ix] as f64;
        let h10 = grid.heights[iz * n + ix + 1] as f64;
        let h01 = grid.heights[(iz + 1) * n + ix] as f64;
        let h11 = grid.heights[(iz + 1) * n + ix + 1] as f64;
        Some(h00.max(h10).max(h01).max(h11))
    });
    custom.unwrap_or_else(|| play::live_camera_ground_at(x, z))
}

#[inline]
pub(crate) fn wrap_angle_pi_f32(a: f32) -> f32 {
    if !a.is_finite() {
        return 0.0;
    }
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

pub(super) fn clamp_camera_to_ground_in_local_enu(c: &mut Camera) {
    if locomotion::current_regime() != ocs_frames::ScaleRegime::LocalEnu {
        return;
    }
    c.yaw = wrap_angle_pi_f32(c.yaw);
    let mode = locomotion::current_mode();
    let is_first_person_or_cockpit = ((mode == locomotion::MovementMode::WalkExplore
        || mode == locomotion::MovementMode::FlyGlide)
        && !locomotion::third_person_active())
        || play::is_interior_or_bonnet_vehicle_camera()
        || c.zoom <= 0.35;

    if is_first_person_or_cockpit {
        let min_floor = if locomotion::rhizosphere_xray_active() {
            0.05
        } else {
            (crate::camera_boundary::FIRST_PERSON_SAFETY_CLEARANCE_M).max(0.55)
        };
        let eye = crate::camera_boundary::orbit_eye_xyz(
            [c.target[0] as f64, c.target[1] as f64, c.target[2] as f64],
            c.yaw as f64,
            c.pitch as f64,
            c.zoom as f64,
        );
        let g_eye = live_terrain_or_catchment_ground_at(eye[0], eye[2]);
        if g_eye.is_finite() && eye[1] < g_eye + min_floor {
            c.target[1] += ((g_eye + min_floor) - eye[1]) as f32;
        }
        return;
    }

    // Never permanently crush `c.zoom` or whip `c.pitch` on the stored Camera state!
    // Only ensure the look-at pivot stays above local terrain/water datum.
    let min_pivot_margin = if locomotion::rhizosphere_xray_active() {
        -4.0
    } else {
        0.35
    };
    let g_target = live_terrain_or_catchment_ground_at(c.target[0] as f64, c.target[2] as f64);
    if g_target.is_finite() && (c.target[1] as f64) < g_target + min_pivot_margin {
        c.target[1] = (g_target + min_pivot_margin) as f32;
    }
}

/// Resolve non-destructive viewport camera `(yaw, pitch, zoom, target)` for GPU submission
/// without mutating the user's desired `w.camera.zoom` or `w.goal.zoom`.
fn resolve_submitted_camera_pose(c: &Camera) -> (f32, f32, f32, [f32; 3]) {
    if locomotion::current_regime() != ocs_frames::ScaleRegime::LocalEnu {
        return (c.yaw, c.pitch, c.zoom, c.target);
    }
    let mode = locomotion::current_mode();
    let is_first_person_or_cockpit = ((mode == locomotion::MovementMode::WalkExplore
        || mode == locomotion::MovementMode::FlyGlide)
        && !locomotion::third_person_active())
        || play::is_interior_or_bonnet_vehicle_camera()
        || c.zoom <= 0.35;
    if is_first_person_or_cockpit {
        return (c.yaw, c.pitch, c.zoom, c.target);
    }

    // In free ObserveOrbit mode, never crush zoom against campsite vehicle/camper/tree OBBs;
    // simply lift the rendered elevation angle smoothly if the camera eye would dip below ground.
    if mode == locomotion::MovementMode::ObserveOrbit && !play::is_vehicle_active() {
        let clearance = if locomotion::rhizosphere_xray_active() {
            -4.0
        } else {
            0.65
        };
        let dist = (c.zoom as f64).max(0.4);
        let mut pitch = c.pitch as f64;
        let mut target = c.target;
        let eye = crate::camera_boundary::orbit_eye_xyz(
            [target[0] as f64, target[1] as f64, target[2] as f64],
            c.yaw as f64,
            pitch,
            dist,
        );
        let g_eye = live_terrain_or_catchment_ground_at(eye[0], eye[2]);
        if g_eye.is_finite() && eye[1] < g_eye + clearance {
            let req_sin = (((g_eye + clearance) - target[1] as f64) / dist).clamp(-0.45, 0.96);
            pitch = pitch.max(req_sin.asin()).clamp(-0.45, 1.45);
            let eye2 = crate::camera_boundary::orbit_eye_xyz(
                [target[0] as f64, target[1] as f64, target[2] as f64],
                c.yaw as f64,
                pitch,
                dist,
            );
            let g_eye2 = live_terrain_or_catchment_ground_at(eye2[0], eye2[2]);
            if g_eye2.is_finite() && eye2[1] < g_eye2 + clearance {
                target[1] += ((g_eye2 + clearance) - eye2[1]) as f32;
            }
        }
        return (c.yaw, pitch as f32, c.zoom, target);
    }

    // 3rd-person WalkExplore / FlyGlide / DriveVehicle chase camera: non-destructive spring-arm pull-in.
    let clearance = if locomotion::rhizosphere_xray_active() {
        crate::camera_boundary::RHIZOSPHERE_CAMERA_CLEARANCE_M
    } else {
        crate::camera_boundary::DEFAULT_CAMERA_GROUND_CLEARANCE_M
    };
    let obstacles = play::active_camera_obstacles_3d();
    let clamped = crate::camera_boundary::resolve_spring_arm_occlusion(
        [c.target[0] as f64, c.target[1] as f64, c.target[2] as f64],
        c.yaw as f64,
        c.pitch as f64,
        c.zoom as f64,
        clearance,
        &obstacles,
        live_terrain_or_catchment_ground_at,
    );
    (
        c.yaw,
        clamped.pitch as f32,
        clamped.distance as f32,
        [
            clamped.target[0] as f32,
            clamped.target[1] as f32,
            clamped.target[2] as f32,
        ],
    )
}
fn set_camera(w: &mut World) -> Result<(), JsValue> {
    clamp_camera_to_ground_in_local_enu(&mut w.camera);
    let (sub_yaw, sub_pitch, sub_zoom, sub_target) = resolve_submitted_camera_pose(&w.camera);
    if camera_director::is_transition_active() {
        let (target_eye, target_quat) =
            camera_director::orbit_camera_to_pose_6dof(sub_target, sub_yaw, sub_pitch, sub_zoom);
        let near_m = if sub_zoom <= 0.35 { 0.04 } else { 0.05 };
        camera_director::apply_pose_with_transition(
            &mut w.portal,
            w.last_frame.max(now()),
            target_eye,
            target_quat,
            45.0,
            near_m,
            w.reduced,
        );
        if !camera_director::is_transition_active() {
            return w.portal.set_camera_target(
                sub_yaw,
                sub_pitch,
                sub_zoom,
                sub_target[0],
                sub_target[1],
                sub_target[2],
            );
        }
        return Ok(());
    }
    w.portal.set_camera_target(
        sub_yaw,
        sub_pitch,
        sub_zoom,
        sub_target[0],
        sub_target[1],
        sub_target[2],
    )
}
fn eval(w: &mut World, name: &str, args: &[Value]) -> Result<Value, JsValue> {
    policy::evaluate(&mut w.host, &w.source, name, args).map_err(err)
}
fn place(w: &mut World, id: &str) -> Result<(), JsValue> {
    play::note_manual_camera_pan(false);
    let places = w.graph.places.clone();
    let chosen = eval(w, "select_place", &[places, json!(id)])?;
    let camera = Camera::place(&chosen).map_err(err)?;
    let rect = w.canvas.get_bounding_client_rect();
    let viewport = json!({"width":rect.width().max(1.),"height":rect.height().max(1.)});
    let aspect = rect.width().max(1.) / rect.height().max(1.);
    let fitted = eval(
        w,
        "fit_view",
        &[serde_json::to_value(camera).map_err(err)?, json!(aspect)],
    )?;
    let mut camera: Camera = serde_json::from_value(fitted).map_err(err)?;
    camera.yaw = wrap_angle_pi_f32(camera.yaw);
    camera.validate().map_err(err)?;
    w.receipt["framing_viewport"] = viewport;
    w.portal.set_camera_fov(45.0);
    w.goal = camera;
    if w.reduced {
        w.camera = w.goal.clone();
        set_camera(w)?;
    }
    text(
        "native-place-title",
        chosen["title"].as_str().unwrap_or("Explore"),
    );
    text(
        "native-place-description",
        chosen["description"].as_str().unwrap_or(""),
    );
    if let Some(a) = doc().get_element_by_id("native-reading") {
        let route = chosen["reading_route"]
            .as_str()
            .unwrap_or("/publication/reading.html");
        same_origin(route)?;
        a.set_attribute("href", route)?;
    }
    w.receipt["selected_place"] = json!(id);
    let is_orbital = id == "earth-solar-orbit"
        || w.goal.target[1] as f64 >= ocs_frames::LOCAL_TO_PLANETARY_M;
    if let Some(ewm) = w.ewm.as_mut() {
        let prev = ewm.abort.borrow_mut().take();
        stream::selection::abort_in_flight(prev.as_deref());
        ewm.selection.place_id = id.to_string();
        if is_orbital {
            ewm.enhancement_pending = false;
            ewm.place_volume_pending = false;
        } else {
            ewm.enhancement_pending = true;
            ewm.place_volume_pending = true;
        }
        w.receipt["ewm_live_place"] = json!(id);
        w.receipt["ewm_live_place_base"] = json!(ewm.catalog.live_place_base(id));
        w.receipt["ewm_unload"] = json!(stream::selection::V1_UNLOAD);
    }
    if is_orbital {
        let orbit_alt = celestial_bodies::EARTH_SOLAR_ORBIT_ALTITUDE_M;
        set_space_water_hidden(w, true)?;
        let flying_convertible = play::prepare_orbital_entry_from_place(orbit_alt);
        let _ = locomotion::set_mode(w, locomotion::MovementMode::FlyGlide)?;
        let perspective = locomotion::with_core_mut(|core| {
            core.pos = [0.0, orbit_alt, 0.0];
            core.eye_y = orbit_alt;
            core.yaw = 0.0;
            core.pitch = 0.18;
            core.regime = ocs_frames::select_regime_for_altitude_m(orbit_alt);
            if flying_convertible {
                core.set_third_person(true);
            } else {
                space_taxi::ensure_boarded_chase(core);
            }
            w.camera.yaw = core.yaw;
            w.camera.pitch = core.pitch;
            w.camera.zoom = if core.third_person {
                space_taxi::CHASE_ZOOM
            } else {
                space_taxi::COCKPIT_FIRST_PERSON_ZOOM
            };
            w.camera.target = [0.0, 0.20, 0.0];
            w.goal = w.camera.clone();
            core.last_camera_target = w.goal.target;
            core.perspective_str()
        });
        set_camera(w)?;
        let regime_str = locomotion::current_regime().as_str();
        w.receipt["movement_mode"] = json!(locomotion::MovementMode::FlyGlide.as_str());
        w.receipt["camera_perspective"] = json!(perspective);
        w.receipt["ocs_regime"] = json!(regime_str);
        if flying_convertible {
            let (craft_slug, craft_did) = play::convertible_craft_identity();
            w.receipt["boarded_craft"] = json!(craft_slug);
            w.receipt["boarded_craft_did"] = json!(craft_did);
            w.receipt["walk_avatar_hidden"] = json!(true);
            w.receipt["camera_parented_to_cabin"] = json!(true);
            w.receipt["camera_flourish_skipped"] = json!(w.reduced);
        } else {
            space_taxi::with_session(|session| {
                w.receipt["boarded_craft"] = json!(session.boarded_craft());
                w.receipt["boarded_craft_did"] = json!(session.boarded_craft_did());
                w.receipt["walk_avatar_hidden"] = json!(session.walk_avatar_hidden());
                w.receipt["camera_parented_to_cabin"] = json!(session.camera_parented_to_cabin());
                w.receipt["camera_flourish_skipped"] = json!(session.camera_flourish_skipped());
            });
        }
        if let Some(loc) = w.receipt.get_mut("locomotion").and_then(Value::as_object_mut) {
            loc.insert("mode".into(), json!(locomotion::MovementMode::FlyGlide.as_str()));
            loc.insert("altitude_m".into(), json!(orbit_alt));
            loc.insert("ocs_regime".into(), json!(regime_str));
            loc.insert("camera_perspective".into(), json!(perspective));
        } else {
            w.receipt["locomotion"] = json!({
                "mode": locomotion::MovementMode::FlyGlide.as_str(),
                "altitude_m": orbit_alt,
                "ocs_regime": regime_str,
                "camera_perspective": perspective,
            });
        }
    } else {
        set_space_water_hidden(w, false)?;
        play::on_terrestrial_place_selected();
        stream::request_coalesced_force_tick();
        if let Some(pos) = chosen["position"].as_array() {
            if pos.len() >= 3 {
                let x = pos[0].as_f64().unwrap_or(0.) as f32;
                let z = pos[2].as_f64().unwrap_or(0.) as f32;
                macros::travel_with_place(w, x, z)?;
            }
        }
        clamp_camera_to_ground_in_local_enu(&mut w.goal);
    }
    Ok(())
}
fn camera_input(w: &mut World, kind: &str, dx: f32, dy: f32) -> Result<(), JsValue> {
    if !dx.is_finite() || !dy.is_finite() {
        return Ok(());
    }
    if kind == "pan" {
        play::note_manual_camera_pan(true);
    }
    // Zero-overhead native 60-144 Hz turntable orbit, yaw-aligned terrain-following pan,
    // and smooth exponential zoom (eliminates per-pixel JSON + VibeScript re-parse lag).
    let mut next = w.camera.clone();
    match kind {
        "orbit" => {
            next.yaw = wrap_angle_pi_f32(next.yaw - dx * 0.0052);
            next.pitch = (next.pitch + dy * 0.0048).clamp(-0.45, 1.45);
        }
        "zoom" => {
            let factor = (dy * 0.0011).exp();
            next.zoom = (next.zoom * factor).clamp(1.2, 4500.0);
        }
        "pan" => {
            let (sin_y, cos_y) = next.yaw.sin_cos();
            let scale = (next.zoom * 0.0015).max(0.004);
            let px = (-dx * cos_y - dy * sin_y) * scale;
            let pz = (dx * sin_y - dy * cos_y) * scale;
            let pan_bound = (next.zoom * 0.85).clamp(296.0, 2400.0);
            let old_g =
                live_terrain_or_catchment_ground_at(next.target[0] as f64, next.target[2] as f64);
            let agl = if old_g.is_finite() {
                (next.target[1] as f64 - old_g).clamp(0.45, 60.0)
            } else {
                1.2
            };
            let tx = (next.target[0] + px).clamp(-pan_bound, pan_bound);
            let tz = (next.target[2] + pz).clamp(-pan_bound, pan_bound);
            let new_g = live_terrain_or_catchment_ground_at(tx as f64, tz as f64);
            let ty = if new_g.is_finite() {
                (new_g + agl) as f32
            } else {
                next.target[1]
            };
            next.target = [tx, ty, tz];
        }
        _ => {}
    }
    next.validate().map_err(err)?;
    clamp_camera_to_ground_in_local_enu(&mut next);
    w.camera = next;
    w.goal = w.camera.clone();
    w.portal.set_camera_fov(45.0);
    set_camera(w)
}
fn event(
    target: &web_sys::EventTarget,
    name: &str,
    f: impl FnMut(Event) + 'static,
) -> Result<(), JsValue> {
    let closure = Closure::<dyn FnMut(Event)>::new(f);
    target.add_event_listener_with_callback(name, closure.as_ref().unchecked_ref())?;
    closure.forget();
    Ok(())
}
fn show_error(e: JsValue) {
    web_sys::console::error_1(&e);
    text(
        "native-world-status",
        "That action could not be completed. The reading view remains available.",
    );
}
fn take_ewm_tile_job(w: &mut World) -> Result<Option<EwmTileJob>, JsValue> {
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
    if place_id == "earth-solar-orbit" {
        return Ok(None);
    }
    // When the live 600 m catchment owns the world window, never run the legacy 64-asset
    // catalog tile swap (which would wipe out catchment terrain and trees with legacy prototypes).
    if ewm.catchment_owns_window {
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
        // Do not cancel the same in-flight window on each animation frame.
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
async fn yield_macrotask() {
    let promise = js_sys::Promise::new(&mut |resolve, _reject| {
        let _ = web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 0);
    });
    let _ = JsFuture::from(promise).await;
}
async fn run_ewm_tile_job(state: Shared, job: EwmTileJob) {
    let mut place_volume = if job.admit_place_volume {
        if let Some(url) = boot::place_scene_volume_if_differs(&job.place_id) {
            bytes(&url, 16 * 1024 * 1024).await.ok().map(|raw| (url, raw))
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
                        // GPU mesh already matches live.upload_receipt parts.
                        // Pin that receipt before bind so Pack-up rebind cannot
                        // partition first-paint spans onto an enhanced mesh.
                        w.upload = live.upload_receipt.clone();
                        w.receipt["upload"] = live.upload_receipt.clone();
                        match instances::bind_resident(
                            &mut w.portal,
                            &scene,
                            &live.upload_receipt,
                            overlay.as_ref(),
                        )
                        {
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
#[allow(dead_code)]
struct AnvilOutputRuntime {
    overrides: anvil_output_guard::AnvilShaderOverrides,
    harding_guard: anvil_output_guard::HardingFlashGuard,
    morton_atlas: anvil_output_guard::MortonAtlas2D,
    last_decision: anvil_output_guard::HardingFrameDecision,
    last_regulated_rgb: [f32; 3],
    prev_presentation_rgb: Option<[f32; 3]>,
    profile_key: String,
    atlas_keys: Vec<String>,
    last_atlas_uv: [f32; 2],
    last_subquad_uv: [f32; 2],
    last_tile_morton_code: u32,
    base_exposure_ev: f32,
    base_exposure_captured: bool,
    exposure_damped: bool,
}

#[allow(dead_code)]
impl AnvilOutputRuntime {
    fn new() -> Self {
        let overrides = anvil_output_guard::select_anvil_host_profile(
            &anvil_output_guard::AnvilAdapterLimits::default(),
        );
        let harding_guard = anvil_output_guard::HardingFlashGuard::new(overrides.harding_max_flash_hz);
        let morton_atlas = anvil_output_guard::MortonAtlas2D::default().with_gutter_texels(0.5);
        let last_decision = anvil_output_guard::HardingFrameDecision {
            requested_luminance: 0.0,
            emitted_luminance: 0.0,
            clamp_scale: 1.0,
            temporal_blend: 1.0,
            observed_flash_hz: 0.0,
            projected_flash_hz: 0.0,
            transitions_in_window: 0,
            clamped: false,
            luma_flash_clamped: false,
            red_flash_clamped: false,
            red_delta: 0.0,
            emitted_red_excess: 0.0,
            primaries: anvil_output_guard::ColorPrimaries::Bt709,
        };
        Self {
            overrides,
            harding_guard,
            morton_atlas,
            last_decision,
            last_regulated_rgb: [0.0, 0.0, 0.0],
            prev_presentation_rgb: None,
            profile_key: String::new(),
            atlas_keys: Vec::new(),
            last_atlas_uv: [0.5, 0.5],
            last_subquad_uv: [0.5, 0.5],
            last_tile_morton_code: 0,
            base_exposure_ev: 0.0,
            base_exposure_captured: false,
            exposure_damped: false,
        }
    }

    fn sync_profile(&mut self, w: &World) {
        let renderer = w.receipt["renderer"].as_str().unwrap_or("");
        let is_mobile = w.receipt["is_mobile"].as_bool().unwrap_or(false);
        let max_tex_dim = w.receipt["tier_budget"]["max_texture_dim"]
            .as_u64()
            .unwrap_or(0) as u32;
        let hdr_16f = w.receipt["shader_pipeline"]["hdr_scene_rgba16f"]
            .as_bool()
            .unwrap_or(false);
        let temporal_ready = w.receipt["shader_pipeline"]["temporal_cie_xyz_ready"]
            .as_bool()
            .unwrap_or(false);
        let key = format!(
            "{renderer}:{is_mobile}:{max_tex_dim}:{hdr_16f}:{temporal_ready}:{}",
            w.scene.textures.len()
        );
        if self.profile_key == key {
            return;
        }
        let first_sync = self.profile_key.is_empty();
        self.profile_key = key;

        let limits = match renderer {
            "webgl2" => {
                let mut l = anvil_output_guard::AnvilAdapterLimits::webgl2_safe();
                if max_tex_dim > 0 {
                    l.max_texture_dimension_2d = max_tex_dim;
                }
                l
            }
            "webgpu" if is_mobile => {
                if temporal_ready {
                    anvil_output_guard::AnvilAdapterLimits::mobile_tile()
                } else {
                    anvil_output_guard::AnvilAdapterLimits::webgpu_compat()
                }
            }
            "webgpu" => {
                if max_tex_dim >= 32768 && hdr_16f && temporal_ready {
                    anvil_output_guard::AnvilAdapterLimits::workstation_ultra()
                } else if hdr_16f && temporal_ready {
                    anvil_output_guard::AnvilAdapterLimits::desktop_native()
                } else if temporal_ready {
                    anvil_output_guard::AnvilAdapterLimits::desktop_integrated()
                } else {
                    anvil_output_guard::AnvilAdapterLimits::from_core_limits(
                        max_tex_dim.max(4096),
                        8,
                        false,
                        false,
                    )
                }
            }
            _ => anvil_output_guard::AnvilAdapterLimits::default(),
        };

        self.overrides = anvil_output_guard::select_anvil_host_profile(&limits);
        if first_sync {
            self.harding_guard.reset();
        }
        self.harding_guard.max_flash_hz = self
            .overrides
            .harding_max_flash_hz
            .min(anvil_output_guard::ITU_BT1702_HARDING_CEILING_HZ - 0.05);

        let side_log2 = self.overrides.morton_atlas_tiles_per_side_log2.max(2);
        self.morton_atlas =
            anvil_output_guard::MortonAtlas2D::new(2048, 2048, side_log2).with_gutter_texels(0.5);
        for old_key in self.atlas_keys.drain(..) {
            let _ = self.morton_atlas.release_tile(&old_key);
        }
        for tex in &w.scene.textures {
            let tex_key = if tex.sha256.is_empty() {
                tex.url.as_str()
            } else {
                tex.sha256.as_str()
            };
            if let Some(slot) = self.morton_atlas.allocate_tile(tex_key) {
                self.atlas_keys.push(tex_key.to_string());
                if let Some(checked) = self.morton_atlas.tile_for_key(tex_key) {
                    if let Some(bounds) = self.morton_atlas.tile_uv_bounds(checked) {
                        self.last_tile_morton_code = anvil_output_guard::morton_encode_2d(
                            bounds.coord.x,
                            bounds.coord.y,
                        );
                        let _ = bounds.tile_index;
                    }
                    self.last_atlas_uv = self
                        .morton_atlas
                        .try_atlas_uv_for_tile(checked, [0.5, 0.5])
                        .unwrap_or_else(|| self.morton_atlas.atlas_uv_for_tile(checked, [0.5, 0.5]));
                    self.last_subquad_uv =
                        self.morton_atlas
                            .atlas_uv_for_subquadrant(checked, tex.role & 3, [0.5, 0.5]);
                } else {
                    self.last_atlas_uv = self.morton_atlas.atlas_uv_for_tile(slot, [0.5, 0.5]);
                }
            }
        }
        if w.scene.textures.is_empty() {
            if let Some(bounds) = self.morton_atlas.tile_uv_bounds(0) {
                self.last_tile_morton_code =
                    anvil_output_guard::morton_encode_2d(bounds.coord.x, bounds.coord.y);
                let _ = bounds.tile_index;
            }
            self.last_atlas_uv = self
                .morton_atlas
                .try_atlas_uv_for_tile(0, [0.5, 0.5])
                .unwrap_or_else(|| self.morton_atlas.atlas_uv_for_tile(0, [0.5, 0.5]));
            self.last_subquad_uv = self.morton_atlas.atlas_uv_for_subquadrant(0, 0, [0.5, 0.5]);
        }
    }

    fn evaluate_frame(&mut self, w: &mut World, stamp_ms: f64) {
        if !self.base_exposure_captured {
            self.base_exposure_ev = w.receipt["presentation_settings"]["exposure_ev"]
                .as_f64()
                .unwrap_or(0.0)
                .clamp(-8.0, 8.0) as f32;
            self.base_exposure_captured = true;
        }
        let sky = &w.receipt["presentation_settings"]["sky_colour"];
        let r = sky.get(0).and_then(Value::as_f64).unwrap_or(0.36) as f32;
        let g = sky.get(1).and_then(Value::as_f64).unwrap_or(0.58) as f32;
        let b = sky.get(2).and_then(Value::as_f64).unwrap_or(0.86) as f32;
        let sun_gain = w.receipt["presentation_settings"]["sun"]
            .get(3)
            .and_then(Value::as_f64)
            .unwrap_or(1.0)
            .clamp(0.1, 4.0) as f32;
        let regime_scale = match locomotion::current_regime() {
            ocs_frames::ScaleRegime::LocalEnu => 1.0f32,
            ocs_frames::ScaleRegime::PlanetaryWgs84 => 0.28f32,
            ocs_frames::ScaleRegime::HeliocentricIcrf | ocs_frames::ScaleRegime::GalacticCosmos => {
                0.08f32
            }
        };
        let exp_scale = 2.0f32.powf(self.base_exposure_ev) * (0.65 + 0.35 * (sun_gain * 0.5).min(1.0));
        let curr_rgb = [
            (r.max(0.0) * regime_scale * exp_scale).min(4.0),
            (g.max(0.0) * regime_scale * exp_scale).min(4.0),
            (b.max(0.0) * regime_scale * exp_scale).min(4.0),
        ];
        let hdr_16f = w.receipt["shader_pipeline"]["hdr_scene_rgba16f"]
            .as_bool()
            .unwrap_or(false);
        let primaries = if hdr_16f {
            anvil_output_guard::ColorPrimaries::Bt2020
        } else {
            anvil_output_guard::ColorPrimaries::Bt709
        };
        let quad_rgba = [[curr_rgb[0], curr_rgb[1], curr_rgb[2], 1.0]; 4];
        let decision =
            self.harding_guard
                .evaluate_rgba_frame(stamp_ms * 0.001, &quad_rgba, primaries);
        let regulated = decision.apply_to_rgb(curr_rgb, self.prev_presentation_rgb);
        self.prev_presentation_rgb = Some(regulated);
        self.last_regulated_rgb = regulated;
        self.last_decision = decision;

        if decision.clamped {
            let ratio = (decision.emitted_luminance / decision.requested_luminance.max(1.0e-4))
                .clamp(0.1, 4.0);
            w.portal
                .set_exposure_compensation((self.base_exposure_ev + ratio.log2()).clamp(-8.0, 8.0));
            self.exposure_damped = true;
        } else if self.exposure_damped {
            w.portal.set_exposure_compensation(self.base_exposure_ev);
            self.exposure_damped = false;
        }
    }

    fn to_receipt_json(&self) -> Value {
        let d = &self.last_decision;
        json!({
            "hw_profile": self.overrides.profile.as_str(),
            "anvil_hw_profile_u32": self.overrides.profile.as_u32(),
            "fidelity_tier": self.overrides.fidelity_tier,
            "assurance_class": self.overrides.assurance_class,
            "max_texture_units": self.overrides.max_texture_units,
            "default_max_texture_units": self.overrides.profile.default_max_texture_units(),
            "max_texture_dimension_2d": self.overrides.max_texture_dimension_2d,
            "max_storage_buffers": self.overrides.max_storage_buffers_per_shader_stage,
            "compute_enabled": self.overrides.compute_enabled,
            "supports_fragment_storage_buffers": self.overrides.profile.supports_fragment_storage_buffers(),
            "canonical_override_count": anvil_output_guard::ETALON_ANVIL_OVERRIDE_NAMES.len(),
            "canonical_overrides": anvil_output_guard::ETALON_ANVIL_OVERRIDE_NAMES,
            "anvil_hw_profile_override": self.overrides.get("ANVIL_HW_PROFILE"),
            "simd_width_override": self.overrides.get("SIMD_WIDTH"),
            "wgsl_overrides": self.overrides.to_wgsl_override_block(),
            "morton_atlas": {
                "enabled": self.overrides.morton_atlas_enabled,
                "side_log2": self.overrides.morton_atlas_tiles_per_side_log2,
                "tiles_per_side": self.morton_atlas.tiles_per_side(),
                "tile_capacity": self.morton_atlas.tile_capacity(),
                "tile_pixel_size": self.morton_atlas.tile_pixel_size(),
                "allocated_tiles": self.morton_atlas.allocated_tile_count(),
                "last_tile_morton_code": self.last_tile_morton_code,
                "last_atlas_uv": self.last_atlas_uv,
                "last_subquadrant_uv": self.last_subquad_uv,
            },
            "out05_harding": {
                "ceiling_hz": anvil_output_guard::ITU_BT1702_HARDING_CEILING_HZ,
                "max_flash_hz": self.harding_guard.max_flash_hz,
                "total_frames": self.harding_guard.total_frames,
                "clamped_frames": self.harding_guard.clamped_frames,
                "observed_flash_hz": d.observed_flash_hz,
                "projected_flash_hz": d.projected_flash_hz,
                "transitions_in_window": d.transitions_in_window,
                "clamped": d.clamped,
                "luma_flash_clamped": d.luma_flash_clamped,
                "red_flash_clamped": d.red_flash_clamped,
                "requested_luminance": d.requested_luminance,
                "emitted_luminance": d.emitted_luminance,
                "clamp_scale": d.clamp_scale,
                "temporal_blend": d.temporal_blend,
                "red_delta": d.red_delta,
                "emitted_red_excess": d.emitted_red_excess,
                "regulated_rgb": self.last_regulated_rgb,
            }
        })
    }
}

#[derive(Default)]
struct GraphicsRecoveryState {
    in_flight: bool,
    last_attempt_ms: f64,
    attempts: u32,
}

thread_local! {
    static GRAPHICS_RECOVERY_STATE: RefCell<GraphicsRecoveryState> =
        RefCell::new(GraphicsRecoveryState::default());
}

fn diagnostics_requested() -> bool {
    let Some(win) = web_sys::window() else {
        return false;
    };
    if js_sys::Reflect::get(&win, &"__webizenDiag".into())
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return true;
    }
    win.location()
        .search()
        .ok()
        .map(|q| {
            q.trim_start_matches('?').split('&').any(|pair| {
                matches!(
                    pair,
                    "diag=1"
                        | "diag=true"
                        | "diagnostics=1"
                        | "diagnostics=true"
                        | "gpu-timing=1"
                        | "proof=1"
                )
            })
        })
        .unwrap_or(false)
}

fn clone_fresh_canvas_in_dom(old_canvas: &HtmlCanvasElement) -> HtmlCanvasElement {
    let Ok(el) = doc().create_element("canvas") else {
        return old_canvas.clone();
    };
    let Ok(fresh) = el.dyn_into::<HtmlCanvasElement>() else {
        return old_canvas.clone();
    };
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
    if let Some(parent) = old_canvas.parent_node() {
        let _ = parent.replace_child(&fresh, old_canvas);
    }
    fresh
}

async fn recover_graphics_device(state: Shared) {
    // Pause surface reallocation while the browser tab/app is backgrounded (`document.hidden`).
    while doc().hidden() {
        let sleep = js_sys::Promise::new(&mut |resolve, _reject| {
            if let Some(win) = web_sys::window() {
                let _ =
                    win.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 200);
            }
        });
        let _ = JsFuture::from(sleep).await;
    }

    let mut snapshot: Option<(HtmlCanvasElement, bool, Vec<textures::Texture>)> = None;
    for _ in 0..12 {
        if let Ok(w) = state.try_borrow() {
            snapshot = Some((
                w.canvas.clone(),
                w.portal.graphics_recovery_canvas_only(),
                w.scene.textures.clone(),
            ));
            break;
        }
        yield_macrotask().await;
    }

    let Some((old_canvas, canvas_only, scene_textures)) = snapshot else {
        GRAPHICS_RECOVERY_STATE.with(|st| st.borrow_mut().in_flight = false);
        return;
    };

    let canvas_id = old_canvas.id();
    let replaced_canvas = clone_fresh_canvas_in_dom(&old_canvas);
    let mut selected_backend = String::from("canvas2d");

    if !canvas_only {
        if let Ok(report) = graphics::initialise(replaced_canvas.clone()).await {
            if let Some(b) = report["selected_backend"].as_str() {
                if !b.is_empty() {
                    selected_backend = b.to_string();
                }
            }
        }
    }

    let active_canvas = if !canvas_id.is_empty() {
        doc()
            .get_element_by_id(&canvas_id)
            .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
            .unwrap_or(replaced_canvas)
    } else {
        replaced_canvas
    };

    let mut rebind_input = false;
    for _ in 0..16 {
        if let Ok(mut w) = state.try_borrow_mut() {
            let w_px = active_canvas.width().max(1);
            let h_px = active_canvas.height().max(1);
            w.canvas = active_canvas.clone();
            w.portal.complete_graphics_recovery(&selected_backend);
            let _ = w.portal.resize(active_canvas.clone(), w_px, h_px);
            rebind_input = true;
            break;
        }
        yield_macrotask().await;
    }

    if rebind_input {
        let _ = input::install_input(&state);
    }

    // Rehydrate active textures and resident scene geometry/water into the recovered GPU backend.
    if matches!(selected_backend.as_str(), "webgpu" | "webgl2") {
        for _ in 0..16 {
            if state.try_borrow_mut().is_ok() {
                break;
            }
            yield_macrotask().await;
        }
        if !scene_textures.is_empty() {
            if let Ok(mut w) = state.try_borrow_mut() {
                let _ = textures::hydrate(&mut w.portal, &scene_textures).await;
            }
        }
        for _ in 0..16 {
            if let Ok(mut w) = state.try_borrow_mut() {
                let settings = w.receipt["presentation_settings"].clone();
                if let Some(sun) = settings["sun"].as_array() {
                    if sun.len() >= 5 {
                        w.portal.set_lighting(
                            sun[0].as_f64().unwrap_or(-0.48) as f32,
                            sun[1].as_f64().unwrap_or(0.62) as f32,
                            sun[2].as_f64().unwrap_or(0.42) as f32,
                            sun[3].as_f64().unwrap_or(1.86) as f32,
                            sun[4].as_f64().unwrap_or(0.26) as f32,
                        );
                    }
                }
                if let Some(ev) = settings["exposure_ev"].as_f64() {
                    if ev.is_finite() {
                        w.portal
                            .set_exposure_compensation((ev as f32).clamp(-8.0, 8.0));
                    }
                }
                if let Some(celestial) = w.celestial_js_assets.clone() {
                    if let Ok(uploaded) = w.portal.load_scene_assets(&celestial) {
                        if let Ok(Some(s)) = js_sys::JSON::stringify(&uploaded).map(|j| j.as_string()) {
                            if let Ok(val) = serde_json::from_str::<Value>(&s) {
                                w.upload = val;
                            }
                        }
                    }
                } else if let Some(resident) = w.resident_js_assets.clone() {
                    if let Ok(uploaded) = w.portal.load_scene_assets(&resident) {
                        if let Ok(Some(s)) = js_sys::JSON::stringify(&uploaded).map(|j| j.as_string()) {
                            if let Ok(val) = serde_json::from_str::<Value>(&s) {
                                w.upload = val;
                            }
                        }
                    }
                }
                if let Some(ref mut ewm) = w.ewm {
                    ewm.enhancement_pending = true;
                }
                if !w.water_hidden_for_space {
                    if let Some(water) = w.scene.water.clone() {
                        let _ = apply_scene_water(&mut w.portal, &water, &settings);
                    }
                }
                instances::invalidate_fast_pack_cache();
                if !w.upload.is_null() {
                    let cam_xz = [w.camera.target[0] as f64, w.camera.target[2] as f64];
                    let scene_snap = w.scene.clone();
                    let upload_snap = w.upload.clone();
                    let macros_snap = w.macros.clone();
                    let _ = instances::bind_resident_culled_fast(
                        &mut w.portal,
                        &scene_snap,
                        &upload_snap,
                        macros_snap.as_ref(),
                        cam_xz,
                    );
                }
                let _ = set_camera(&mut w);
                w.receipt["graphics_backend"] = json!(selected_backend);
                break;
            }
            yield_macrotask().await;
        }
    }

    text(
        "native-world-status",
        &format!("3D scene restored ({selected_backend})."),
    );
    ui::emit_custom_event(
        "webizen:graphics-recover",
        &json!({"phase": "restored", "backend": selected_backend}),
    );
    GRAPHICS_RECOVERY_STATE.with(|st| st.borrow_mut().in_flight = false);
}

fn frame(state: &Shared, stamp: f64) -> Result<(), JsValue> {
    if doc().hidden() {
        return Ok(());
    }
    if GRAPHICS_RECOVERY_STATE.with(|st| st.borrow().in_flight) {
        return Ok(());
    }
    let Ok(mut w) = state.try_borrow_mut() else {
        return Ok(());
    };
    let interval = stamp - w.last_frame;
    let dt = interval.clamp(0., 50.) as f32;
    w.last_frame = stamp;
    if w.benchmarking {
        return Ok(());
    }

    // Smooth goal -> camera blend strictly in ObserveOrbit (`CAM-04` wrapped yaw, `CAM-05` single owner).
    if locomotion::current_mode() == locomotion::MovementMode::ObserveOrbit
        && !play::is_vehicle_active()
    {
        let c = w.goal.clone();
        let blend = if w.reduced {
            1.
        } else {
            1. - (-dt * 0.0065).exp()
        };
        let old = w.camera.clone();
        let yaw_delta = wrap_angle_pi_f32(c.yaw - w.camera.yaw);
        w.camera.yaw = wrap_angle_pi_f32(w.camera.yaw + yaw_delta * blend);
        w.camera.pitch += (c.pitch - w.camera.pitch) * blend;
        w.camera.zoom += (c.zoom - w.camera.zoom) * blend;
        for i in 0..3 {
            w.camera.target[i] += (c.target[i] - w.camera.target[i]) * blend;
        }
        if camera_director::is_transition_active()
            || wrap_angle_pi_f32(old.yaw - w.camera.yaw).abs()
                + (old.pitch - w.camera.pitch).abs()
                + (old.zoom - w.camera.zoom).abs()
                + old
                    .target
                    .iter()
                    .zip(w.camera.target)
                    .map(|(a, b)| (a - b).abs())
                    .sum::<f32>()
                > 0.00001
        {
            w.portal.set_camera_fov(45.0);
            set_camera(&mut w)?;
        }
    }

    let canvas = w.canvas.clone();
    let submission_start = now();
    locomotion::tick(&mut w, dt)?;
    play::tick_ewm_and_vehicles(state, &mut w, stamp, dt)?;
    play::tick_space_camp(state, &mut w, dt)?;
    macros::tick(&mut w, dt)?;
    if w.play_mode {
        play::follow_camera(&mut w)?;
    }
    let cam_alt_m = locomotion::with_core_mut(|core| core.altitude_m())
        .max((w.camera.target[1] as f64 + w.camera.zoom as f64).max(0.0));
    let (near_m, far_m) = celestial_bodies::recommended_camera_near_far_m(cam_alt_m);
    let _ = w.portal.set_camera_near_plane(near_m);
    w.portal.set_camera_far_plane(far_m);
    if w.frames % 3 == 0 {
        let pose_9 = w.portal.camera_pose_vectors();
        if pose_9.len() == 9 {
            let _ = instruments::species::sync_audio_listener_pose_6dof(
                &pose_9,
                play::is_vehicle_active(),
                false,
            );
        }
    }
    let tick_res = w.portal.tick(canvas, dt);
    w.timings.record(now() - submission_start, interval);
    if interval.is_finite() && (1.0..=2500.0).contains(&interval) && !doc().hidden() {
        play::step_frame_quality_governor(&mut w, interval);
    }

    // Non-destructive WebGPU/WebGL2 `device.lost` auto-recovery (`UI-05` / `WP-31`):
    // Keep `requestAnimationFrame` alive and reinitialize the graphics surface asynchronously.
    if w.portal.graphics_recovery_requested() {
        let should_spawn = GRAPHICS_RECOVERY_STATE.with(|st| {
            let mut st = st.borrow_mut();
            if st.in_flight || (stamp - st.last_attempt_ms) < 750.0 {
                false
            } else {
                st.in_flight = true;
                st.last_attempt_ms = stamp;
                st.attempts = st.attempts.saturating_add(1);
                true
            }
        });
        if should_spawn {
            text(
                "native-world-status",
                "Graphics surface interrupted — automatically restoring 3D scene...",
            );
            ui::emit_custom_event(
                "webizen:graphics-recover",
                &json!({"phase": "recovering", "stamp_ms": stamp}),
            );
            let recover_state = state.clone();
            spawn_local(async move {
                recover_graphics_device(recover_state).await;
            });
        }
        return Ok(());
    }
    tick_res?;

    w.frames += 1;
    let diag_on = diagnostics_requested();
    anvil_output_guard::with_shared_runtime_mut(|rt| {
        rt.evaluate_world_frame(&mut w, stamp, interval);
        if w.frames == 1 {
            let _ = w
                .canvas
                .set_attribute("data-anvil-profile", rt.overrides.profile.as_str());
        }
    });
    if w.frames == 1 || (diag_on && w.frames % 60 == 0) {
        let place_id = w
            .ewm
            .as_ref()
            .map(|e| e.selection.place_id.clone())
            .unwrap_or_default();
        let regime = format!("{:?}", locomotion::current_regime());
        let rendered_assets = w.scene.assets.len();
        rdf_diagnostics::with_timeline_mut(|tl| {
            tl.update_attention(stamp, w.camera.target, &regime, &place_id, rendered_assets);
        });
        rdf_diagnostics::publish_dom_n3(stamp);
    }
    if w.frames == 1 {
        let backend = w.receipt["graphics_backend"].as_str();
        graphics::mark_first_frame(backend);
    }
    if w.pending_pick {
        if w.play_mode {
            if play::consume_pick(&mut w)? {
                w.pending_pick = false;
                w.pending_pick_age = 0;
            } else {
                w.pending_pick_age = w.pending_pick_age.saturating_add(1);
                if w.pending_pick_age >= 12 {
                    w.pending_pick = false;
                    w.pending_pick_age = 0;
                }
            }
        } else {
            let index = w.portal.selected_node_index();
            if index >= 0 {
                let selected = w
                    .graph
                    .places
                    .as_array()
                    .unwrap()
                    .get(index as usize)
                    .and_then(|p| p["id"].as_str())
                    .map(String::from);
                if let Some(id) = selected {
                    place(&mut w, &id)?;
                    w.receipt["picked_place"] = json!(id);
                    w.pending_pick = false;
                }
            }
            let id = w.portal.selected_semantic_id();
            if !id.is_empty() {
                w.receipt["picked_semantic_id"] = json!(id);
                let selected = w
                    .graph
                    .places
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|p| {
                        format!(
                            "{:016x}",
                            qualia_core_db::mini_parser::hash_token(p["uri"].as_str().unwrap_or(""))
                        ) == id
                    })
                    .and_then(|p| p["id"].as_str())
                    .map(String::from);
                if let Some(id) = selected {
                    place(&mut w, &id)?;
                }
                w.pending_pick = false;
            }
        }
    }
    if w.frames <= 2 || stamp - w.last_receipt >= 1000. {
        w.last_receipt = stamp;
        w.receipt["frames"] = json!(w.frames);
        let _ = w
            .canvas
            .set_attribute("data-rendered-frames", &w.frames.to_string());
        anvil_output_guard::with_shared_runtime_mut(|rt| {
            let _ = w
                .canvas
                .set_attribute("data-anvil-profile", rt.overrides.profile.as_str());
            w.receipt["anvil_output_guard"] = rt.to_receipt_json();
        });
        // Gate heavy 1 Hz full-scene JSON / DOM attribute stringification behind frames <= 2 or explicit ?diag=1 (`WP-02`).
        if w.frames <= 2 || diag_on {
            let timing = w.timings.summary();
            w.receipt["frame_timing"] = json!({"sample_count":timing.sample_count,"total_frames":timing.total_frames,"window_capacity":64,"quantile_method":"nearest rank","tick_cpu_submission_ms":{"p50":timing.tick_p50_ms,"p95":timing.tick_p95_ms},"raf_interval_ms":{"p50":timing.interval_p50_ms,"p95":timing.interval_p95_ms},"gpu_duration_measured":false,"scope":"Elapsed successful portal.tick CPU/submission call, not GPU execution duration; raw RAF intervals exclude benchmark-paused frames"});
            w.receipt["gpu_pass_timing"] = match w.portal.gpu_pass_timings() {
                Ok(snapshot) => js_sys::JSON::stringify(&snapshot)
                    .ok()
                    .and_then(|s| s.as_string())
                    .and_then(|s| serde_json::from_str(&s).ok())
                    .unwrap_or_else(|| json!({"available":false,"gpu_duration_measured":false,"reason":"Invalid native GPU timing snapshot"})),
                Err(e) => json!({"available":false,"gpu_duration_measured":false,"reason":e.as_string().unwrap_or("GPU timing snapshot unavailable".into())}),
            };
            let receipt = w.portal.scene_render_receipt()?;
            let report = js_sys::JSON::stringify(&receipt)?
                .as_string()
                .unwrap_or_default();
            w.receipt["scene"] = serde_json::from_str(&report).unwrap_or(Value::Null);
            w.receipt["camera"] = serde_json::to_value(&w.camera).map_err(err)?;
            let debug = w.portal.debug_scene_snapshot()?;
            let debug_report = js_sys::JSON::stringify(&debug)?
                .as_string()
                .unwrap_or_default();
            w.receipt["scene_debug"] = serde_json::from_str(&debug_report).unwrap_or(Value::Null);
            let shader_js = w.portal.shader_pipeline_receipt();
            if let Ok(shader_str) = js_sys::JSON::stringify(&shader_js) {
                if let Some(s) = shader_str.as_string() {
                    let _ = w.canvas.set_attribute("data-shader-pipeline", &s);
                    w.receipt["shader_pipeline"] = serde_json::from_str(&s).unwrap_or(Value::Null);
                }
            }
            let parsed = js_sys::JSON::parse(&w.receipt.to_string())?;
            let win = web_sys::window().unwrap();
            js_sys::Reflect::set(&win, &"__webizenNativeWorld".into(), &parsed)?;
            js_sys::Reflect::set(&win, &"__webizenNativeDebug".into(), &debug)?;
            js_sys::Reflect::set(&win, &"__webizenShaderPipeline".into(), &shader_js)?;
        }
    }
    let job = take_ewm_tile_job(&mut w)?;
    drop(w);
    if let Some(job) = job {
        let state = state.clone();
        spawn_local(async move {
            run_ewm_tile_job(state, job).await;
        });
    }
    Ok(())
}
fn start_frames(state: Shared) -> Result<(), JsValue> {
    let closure = Rc::new(RefCell::new(None::<Closure<dyn FnMut(f64)>>));
    let keep = closure.clone();
    let prev_stamp = Rc::new(std::cell::Cell::new(0.0_f64));
    *closure.borrow_mut() = Some(Closure::new(move |stamp: f64| {
        let last = prev_stamp.replace(stamp);
        let raf_gap_ms = if last > 0.0 && stamp > last {
            stamp - last
        } else {
            16.7
        };
        let frame_t0 = now();
        if let Err(e) = frame(&state, stamp) {
            fail(&e);
            return;
        }
        let cpu_ms = now() - frame_t0;
        let tab_hidden = doc().hidden();
        let gpu_paced_ms = if !tab_hidden {
            raf_gap_ms.min(600.0)
        } else {
            cpu_ms
        };
        let effective_ms = cpu_ms.max(gpu_paced_ms);
        if cpu_ms > 12.0 || effective_ms > 28.0 {
            let yield_ms = if effective_ms > 55.0 {
                (cpu_ms * 0.90).max(effective_ms * 0.72).clamp(32.0, 320.0) as i32
            } else {
                (cpu_ms * 0.65).max(effective_ms * 0.45).clamp(20.0, 260.0) as i32
            };
            let keep_delayed = keep.clone();
            let cb = Closure::once(move || {
                if let Some(raf_cb) = keep_delayed.borrow().as_ref() {
                    if let Some(win) = web_sys::window() {
                        let _ = win.request_animation_frame(raf_cb.as_ref().unchecked_ref());
                    }
                }
            });
            if let Some(win) = web_sys::window() {
                let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(
                    cb.as_ref().unchecked_ref(),
                    yield_ms,
                );
            }
            cb.forget();
        } else if let Some(cb) = keep.borrow().as_ref() {
            let _ = web_sys::window()
                .unwrap()
                .request_animation_frame(cb.as_ref().unchecked_ref());
        }
    }));
    web_sys::window()
        .unwrap()
        .request_animation_frame(closure.borrow().as_ref().unwrap().as_ref().unchecked_ref())?;
    Ok(())
}
pub fn fail(error: &JsValue) {
    web_sys::console::error_1(error);
    let message = error
        .as_string()
        .unwrap_or("The native world could not start".into());
    if let Ok(e) = element("native-world-status", "p") {
        e.set_text_content(Some(&message));
    }
    creation_loader::on_failed(&message);
    if let Ok(a) = element("native-fallback", "a") {
        let _ = a.set_attribute("href", "/publication/reading.html");
        a.set_text_content(Some("Continue with the accessible reading view"));
    }
}
