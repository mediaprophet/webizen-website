//! Core state types, runtime governor structs, thread-locals, and play-mode constants.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

#[derive(Clone)]
pub(crate) struct CatchmentPlacementRef {
    pub id: String,
    pub slug: String,
    pub pos: [f32; 3],
    pub state64: InstanceState64,
}

#[derive(Clone, Debug)]
pub(crate) struct EwmStreamTelemetry {
    pub active_tier: String,
    pub active_place: String,
    pub streamed_species_count: usize,
    pub streamed_species_slugs: Vec<String>,
    pub catchment_placements: usize,
    pub catchment_terrain_active: bool,
    pub catchment_terrain_lod: String,
    pub resident_triangles: u64,
    pub resident_bytes: u64,
    pub budget_max_triangles: u64,
    pub budget_max_bytes: u64,
    pub rhizosphere_layers_mounted: usize,
    pub streaming_phase: String,
}

impl Default for EwmStreamTelemetry {
    fn default() -> Self {
        Self {
            active_tier: "tier-a".into(),
            active_place: "field-studio".into(),
            streamed_species_count: 0,
            streamed_species_slugs: Vec::new(),
            catchment_placements: 0,
            catchment_terrain_active: false,
            catchment_terrain_lod: "legacy".into(),
            resident_triangles: 0,
            resident_bytes: 0,
            budget_max_triangles: 650_000,
            budget_max_bytes: 384 * 1024 * 1024,
            rhizosphere_layers_mounted: 0,
            streaming_phase: "first-paint".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct VehicleKeyState {
    pub(super) throttle: bool,
    pub(super) brake: bool,
    pub(super) left: bool,
    pub(super) right: bool,
    pub(super) handbrake: bool,
}

#[derive(Clone, Debug)]
pub(super) struct PlayerExplorerState {
    pub(super) sex: String,
    pub(super) name: String,
    pub(super) height_scale: f64,
    pub(super) active_clip: String,
    pub(super) action_override: Option<(String, f64)>,
    pub(super) facing_yaw: f64,
}

impl Default for PlayerExplorerState {
    fn default() -> Self {
        Self {
            sex: "male".into(),
            name: "Tim".into(),
            height_scale: 1.0,
            active_clip: "idle".into(),
            action_override: None,
            facing_yaw: 0.6,
        }
    }
}

pub(super) struct PlenumRuntimeState {
    pub(super) program_cache: super::super::plenum_actor::CompiledActorProgramCache,
    pub(super) vm_workspace: super::super::plenum_actor::PlenumVmWorkspace,
    pub(super) actor_bank: super::super::plenum_actor::ActorStateBank,
    pub(super) actor_slots: BTreeMap<String, usize>,
    pub(super) actor_manifests: BTreeMap<String, super::super::plenum_actor::PlenumActorManifest>,
    pub(super) quality_governor: super::super::plenum_render_governor::PlenumQualityGovernor,
    pub(super) vram_evictor: super::super::plenum_render_governor::SlabVramEvictor,
    pub(super) frame_counter: u64,
    pub(super) rebase_count: u64,
    pub(super) last_rebase_delta: Option<super::super::ocs_frames::RebaseDelta>,
    pub(super) event_bus: super::super::plenum_events::WorldEventBus,
    pub(super) last_frame_stamp_ms: f64,
}

impl Default for PlenumRuntimeState {
    fn default() -> Self {
        Self {
            program_cache: super::super::plenum_actor::CompiledActorProgramCache::default(),
            vm_workspace: super::super::plenum_actor::PlenumVmWorkspace::default(),
            actor_bank: super::super::plenum_actor::ActorStateBank::default(),
            actor_slots: BTreeMap::new(),
            actor_manifests: BTreeMap::new(),
            quality_governor: super::super::plenum_render_governor::PlenumQualityGovernor::new(
                super::super::plenum_render_governor::RenderBackendKind::DesktopWebGpu,
            ),
            vram_evictor: super::super::plenum_render_governor::SlabVramEvictor::new(1024),
            frame_counter: 0,
            rebase_count: 0,
            last_rebase_delta: None,
            event_bus: super::super::plenum_events::WorldEventBus::default(),
            last_frame_stamp_ms: 0.0,
        }
    }
}

/// Current dynamic Plenum quality scalar (`0.15..=1.0`) from the live frame-time governor.
pub(crate) fn plenum_quality_scalar() -> f64 {
    PLAY_BRIDGE.with(|b| b.borrow().plenum.quality_governor.quality_q)
}

/// Configure the live Plenum quality governor & VRAM slab budget from the active GPU backend.
pub(crate) fn configure_plenum_gpu_backend(is_webgpu: bool, is_mobile: bool) {
    let backend = match (is_webgpu, is_mobile) {
        (true, false) => super::super::plenum_render_governor::RenderBackendKind::DesktopWebGpu,
        (true, true) => super::super::plenum_render_governor::RenderBackendKind::MobileWebGpu,
        (false, false) => super::super::plenum_render_governor::RenderBackendKind::DesktopWebGl2,
        (false, true) => super::super::plenum_render_governor::RenderBackendKind::MobileWebGl2,
    };
    PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        br.plenum.quality_governor = super::super::plenum_render_governor::PlenumQualityGovernor::new(backend);
        br.plenum.vram_evictor =
            super::super::plenum_render_governor::SlabVramEvictor::new(backend.default_vram_budget_mib());
    });
}

/// Record a mounted `.10d` / `HOLO` / `IMPO` slab allocation in the Plenum LRU VRAM tracker.
pub(crate) fn record_plenum_slab_mount(key: &str, bytes: u64, pinned: bool) {
    PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        let frame = br.plenum.frame_counter;
        br.plenum.vram_evictor.acquire(key, bytes, pinned, frame);
    });
}

/// Expose live Plenum GPU governor, `HOLO 0x0306` shader, and quantized ENU rebase telemetry.
pub(crate) fn plenum_gpu_telemetry_json() -> serde_json::Value {
    PLAY_BRIDGE.with(|b| {
        let br = b.borrow();
        let p = &br.plenum;
        serde_json::json!({
            "quality_q": p.quality_governor.quality_q,
            "backend": format!("{:?}", p.quality_governor.backend),
            "supports_holo_raymarch": p.quality_governor.backend.supports_holo_depth_raymarch(),
            "supports_gpu_dq_skinning": p.quality_governor.backend.supports_gpu_dq_skinning(),
            "holo_wgsl_writes_frag_depth": super::super::plenum_render_governor::PLENUM_HOLO_RAYMARCH_WGSL.contains("@builtin(frag_depth)"),
            "mobile_webgl2_emf_policy": p.quality_governor.backend.mobile_webgl2_emf_policy(true, false),
            "vram_resident_bytes": p.vram_evictor.resident_bytes,
            "vram_budget_bytes": p.vram_evictor.budget_bytes,
            "vram_pressure": format!("{:?}", p.vram_evictor.pressure()),
            "enu_rebase_count": p.rebase_count,
            "cached_vbc1_programs": p.program_cache.len(),
        })
    })
}

/// Register a mounted `.hmc` actor's `"VBC1"` controller or `.vibe` source into the live
/// Webizen Plenum runtime (zero host rebuilds required for new species/props/vehicles).
pub(crate) fn register_plenum_hmc_actor(
    asset_id: &str,
    vbc1_bytes: Option<&[u8]>,
    vibe_src: Option<&str>,
    manifest: Option<super::super::plenum_actor::PlenumActorManifest>,
) {
    PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        let abi = manifest
            .as_ref()
            .and_then(|m| m.script_abi)
            .unwrap_or(super::super::plenum_actor::PlenumScriptAbi::Vibe02ActorSoa);
        if let Some(bytes) = vbc1_bytes {
            let _ = br
                .plenum
                .program_cache
                .load_and_cache_vbc1(asset_id, asset_id, abi, bytes);
        } else if let Some(src) = vibe_src {
            let _ = br
                .plenum
                .program_cache
                .compile_and_cache_source(asset_id, asset_id, abi, src);
        }
        if let Some(m) = manifest {
            br.plenum.actor_manifests.insert(asset_id.to_string(), m);
        }
        if !br.plenum.actor_slots.contains_key(asset_id) {
            let slot = br.plenum.actor_bank.push([0.0, 0.0, 0.0], 0.0, 0.0);
            br.plenum.actor_slots.insert(asset_id.to_string(), slot);
        }
    });
}

pub(super) struct LivePlayBridge {
    pub(super) ocs_tree: Rc<OcsFrameTree>,
    pub(super) floating_origin: FloatingOrigin,
    pub(super) active_ocs_frame: String,
    pub(super) rhizosphere_lens: RhizosphereLensState,
    pub(super) last_rhizosphere_active: bool,
    pub(super) last_mode: MovementMode,
    pub(super) species_entries: Vec<InstrumentSpeciesEntry>,
    pub(super) placements: Vec<CatchmentPlacementRef>,
    pub(super) telemetry: EwmStreamTelemetry,
    pub(super) last_publish_ms: f64,
    pub(super) last_vehicle_publish_ms: f64,
    pub(super) last_inspected_slug: Option<String>,
    pub(super) last_inspected_placement: Option<String>,
    pub(super) active_subject_id: String,
    pub(super) active_subject_label: String,
    pub(super) active_anatomy_organ: String,
    pub(super) anatomy_stream_inflight: BTreeSet<String>,
    pub(super) vehicle: VehicleRig,
    pub(super) vehicle_camera: GtaChaseCamera,
    pub(super) wildlife: WildlifeFleet,
    pub(super) dynamic_world: Rc<RefCell<DynamicWorldHost>>,
    pub(super) active_tile_id: Option<String>,
    pub(super) drive_region: Option<Rc<super::super::drive_region::DriveRegion>>,
    pub(super) vehicle_keys: VehicleKeyState,
    pub(super) vehicle_pedal: VehicleInput,
    pub(super) vehicle_obstacles: Vec<CircleObstacle>,
    pub(super) last_vehicle_stamp_ms: f64,
    pub(super) last_vehicle_active: bool,
    /// Authoritative home `(translation, rest_quat, scale, agl_offset_m)` per animated fauna asset.
    pub(super) wildlife_homes: BTreeMap<String, Vec<([f64; 3], [f64; 4], [f64; 3], f64)>>,
    pub(super) wildlife_clips: BTreeMap<String, String>,
    pub(super) active_aquatic_wakes: Vec<[f32; 6]>,
    pub(super) manual_pan_active: bool,
    pub(super) last_macro_focus: Option<[f32; 3]>,
    pub(super) ssao_governor_muted: bool,
    pub(super) seated_ik_active: bool,
    pub(super) player_explorer: PlayerExplorerState,
    pub(super) last_explorer_sig: (i64, i64, i64, i32, u8, String),
    pub(super) last_wildlife_sync_ms: f64,
    pub(super) wildlife_clock_s: f64,
    pub(super) path_player: Option<super::super::space_paths::PathPlayer>,
    pub(super) celestial_stream_inflight: bool,
    pub(super) celestial_stream_attempted: BTreeSet<String>,
    pub(super) last_celestial_flush_s: f64,
    pub(super) last_star_dome_render_s: f64,
    pub(super) local_pilot_stream_inflight: bool,
    pub(super) local_plume_stream_inflight: bool,
    pub(super) local_propulsion_stream_inflight: bool,
    pub(super) local_river_habitat_inflight: bool,
    pub(super) local_river_habitat_attempted: bool,
    pub(super) local_explorer_stream_inflight: bool,
    pub(super) local_ambient_wildlife_inflight: bool,
    pub(super) local_ambient_wildlife_attempted: bool,
    pub(super) last_encounter_announced: bool,
    pub(super) convertible_craft: crate::propulsion::ConvertibleCraftState,
    pub(super) last_flight_speed_mps: f64,
    pub(super) space_clock_s: f64,
    pub(super) star_dome: super::super::hyg_star_dome::HygStarDome,
    pub(super) celestial_sky: super::super::celestial_sky::SkySession,
    pub(super) active_era_vehicle_asset_id: Option<String>,
    pub(super) era_vehicle_stream_inflight: BTreeSet<String>,
    pub(super) community_grounds_streamed: bool,
    pub(super) jayco_mesh_streamed: bool,
    pub(super) last_scene_asset_count: usize,
    pub(super) last_upload_part_count: usize,
    pub(super) last_camp_deployed: bool,
    pub(super) camp_deploy_t: f64,
    pub(super) camp_gear_homes: BTreeMap<String, Vec<super::super::instances::Placement>>,
    pub(super) star_taxi_cam_mode: String,
    pub(super) star_taxi_cam_yaw_off: f32,
    pub(super) star_taxi_cam_pitch: f32,
    pub(super) star_taxi_cam_zoom: f32,
    pub(super) plenum: PlenumRuntimeState,
}


thread_local! {
    pub(super) static PLAY_BRIDGE: RefCell<LivePlayBridge> = RefCell::new(LivePlayBridge::new());
}


pub(crate) struct ProximityPrompt {
    pub key_badge: &'static str,
    pub label: String,
    pub sub_hint: String,
    pub action_kind: &'static str,
}


thread_local! {
    pub(super) static LAST_SCENE_LIGHTS_SIG: std::cell::Cell<u64> = const { std::cell::Cell::new(u64::MAX) };
}


pub(super) const PLAY_ZOOM: f32 = 16.0;
pub(super) const PLAY_PITCH_FLOOR: f32 = 0.35;
pub(super) const PLAY_STATUS: &str = "Interactive field mode active. WASD moves the explorer; click an item to inspect authored actions, or press Escape to return to overview.";
pub(super) const OBSERVE_STATUS: &str = "Explore the spatial model. Your chosen path changes the presentation, never your rights.";
pub(super) const EMPTY_COPY: &str = "Nothing to do with this yet.";
pub(super) const PICK_SLOP_FRAC: f32 = 0.12;
pub(super) const PICK_SLOP_MIN: f32 = 48.0;
pub(super) const PICK_SLOP_MAX: f32 = 160.0;

pub(crate) struct CabinHudLive {
    pub boarded_craft: Option<String>,
    pub regime: &'static str,
    pub active_ocs_frame: String,
    pub frame_usri: Option<String>,
    pub path_id: Option<String>,
    pub copilot_line: Option<String>,
}


