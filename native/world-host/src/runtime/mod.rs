// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Webizen native spatial world runtime facade (`wasm32`), re-exporting pure domain crates
//! (`webizen-cartridge`, `webizen-kinematics`, `webizen-plenum`) and decomposed runtime modules.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

pub mod activity;
mod admission;
pub mod anvil_output_guard;
#[cfg(target_arch = "wasm32")]
mod australia_map;
mod boot;
pub mod camera_director;
mod camera_ctrl;
mod cartridge_mount;
mod catalog;
pub use webizen_kinematics::character;
pub(crate) mod chunk_loader;
pub mod civics_sim;
mod consent;
mod creation_loader;
mod drive_region;
pub mod dynamic_world;
mod epistemic_grid;
pub mod ethology;
mod ewm_jobs;
#[cfg(target_arch = "wasm32")]
mod explorer_ui;
pub mod federation;
mod frame_loop;
mod frame_telemetry;
mod gis_ingest;
mod gis_join;
pub mod gis_layers;
mod graphics;
#[cfg(target_arch = "wasm32")]
mod history_dossier;
mod http_fetch;
mod input;
mod instances;
mod instruments;
pub mod journal;
mod knowledge;
mod locomotion;
mod macros;
mod ocs_frames;
pub(crate) mod play;
pub mod plenum_actor;
pub mod plenum_choreography;
pub mod plenum_events;
pub use webizen_plenum::plenum_render_governor;
pub use webizen_plenum::plenum_safety;
pub mod plenum_world;
pub mod proximity_scheduler;
pub mod rdf_diagnostics;
mod recovery;
pub mod render_policy;
pub mod rigging;
mod scene_q42;
mod celestial_bodies;
mod celestial_sky;
mod hmc_physics;
mod hmc_zone_loader;
mod hyg_star_dome;
mod space_paths;
mod space_taxi;
pub(crate) mod stellar_octree;
mod stream;
pub mod terrain_splats;
pub(crate) mod vibe_theme;
mod terrain_grid;
mod textures;
pub mod tile_region;
mod ui;
pub use webizen_kinematics::vehicle;
pub use webizen_kinematics::vehicle_camera;
pub mod verified_digest;
pub mod water;
mod water_apply;
pub use webizen_kinematics::wildlife_yield;
pub mod world_grid;

pub(crate) use crate::cartridge_bridge::*;
pub(crate) use camera_ctrl::wrap_angle_pi_f32;
pub(crate) use cartridge_mount::mount_cartridge_bytes_into_world;
pub(crate) use http_fetch::{is_local_dev_host, resolve_fetch_url};
pub(crate) use terrain_grid::{
    clear_active_terrain, live_terrain_normal_at, register_terrain_height_grid_from_10d,
    sample_active_terrain_height,
};

pub use boot::boot;
pub use frame_loop::fail;

use camera_ctrl::{camera_input, clamp_camera_to_ground_in_local_enu, eval, place, set_camera};
use frame_loop::start_frames;
use http_fetch::{bytes, hash, same_origin, yaml_ld_file};
use water_apply::{apply_scene_water, set_space_water_hidden};

use crate::{
    graph,
    policy::{self, Camera},
};
use qualia_core_db::{
    render::portal::{portal_abort_webgpu, portal_init_webgpu, probe_portal_graphics},
    QualiaPortal,
};
use qualia_poet_host::PoetSnapshot;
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

pub(crate) struct World {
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
    celestial_js_assets: Option<js_sys::Array>,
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
    /// Retained Q42/JSON scene manifest counts for schema compatibility and receipts.
    #[allow(dead_code)]
    pub(crate) triangle_count: Option<u64>,
    #[allow(dead_code)]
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
