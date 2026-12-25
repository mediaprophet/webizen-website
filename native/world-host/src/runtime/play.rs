//! Play mode: the visitor shifts from observer to agent.
//!
//! Play is a host stance, not a sequence action (it does not occupy an
//! action slot). Clicking a mesh opens a toolbox of permitted Q42 actions
//! authored `rel:aboutGroup` that group. SPARQL is queried at pick time;
//! QuinIndex `about` is the source of truth when SPARQL returns no rows.
//! Do not mint camp.rs. Do not special-case group ids in this file.

use super::*;
use super::instances::InstanceState64;
use super::instruments::species::{
    is_audio_opt_in_granted, render_species_card_html_with_lens, set_audio_opt_in,
    vocalize_species_call, RhizosphereLensState, SpeciesCatalogEntry as InstrumentSpeciesEntry,
};
use super::locomotion::{current_mode, rhizosphere_xray_active, MovementMode};
use super::ocs_frames::{
    enu_to_ecef, rebase_to_camera_f32, FloatingOrigin, OcsFrameTree, ScaleRegime, WorldPos64,
};
use crate::runtime::vehicle::{
    corridor_height_at, corridor_zone_at, default_corridor_obstacles, CircleObstacle,
    DriveCameraMode, Gear, VehicleDescriptor, VehicleInput, VehicleRig, CAMPSITE_SPAWN_X,
    CAMPSITE_SPAWN_YAW_RAD, CAMPSITE_SPAWN_Z,
};
use crate::runtime::dynamic_world::{
    fetch_and_mount_pack, publish_dynamic_world_receipt, DynamicWorldHost, WorldContribution,
};
use crate::runtime::vehicle_camera::GtaChaseCamera;
use crate::runtime::wildlife_yield::WildlifeFleet;
use qualia_core_db::mini_parser::hash_token;
use qualia_core_db::q_hash;
use qualia_core_db::render::camera::{
    orbit_view_projection_hor_plus, CAMERA_TAN_HALF_FOV, DEFAULT_MIN_HORIZ_FOV_RAD,
};
use std::collections::{BTreeMap, BTreeSet};

const CATCHMENT_ORIGIN_LAT_DEG: f64 = -35.29;
const CATCHMENT_ORIGIN_LON_DEG: f64 = 149.07;
const CATCHMENT_ORIGIN_ALT_M: f64 = 541.0;
const EXPLORER_TIM_SUBJECT_ID: &str = "explorer-tim";
const EXPLORER_TIM_SUBJECT_LABEL: &str = "Tim · Homo sapiens (Adult Male XY)";
const HUMANCENTRICHEALTH_RAW_BASE: &str = "https://raw.githubusercontent.com/humancentrichealth";

fn is_explorer_tim_subject(raw: &str) -> bool {
    let clean = raw.trim().to_ascii_lowercase();
    clean.is_empty()
        || matches!(
            clean.as_str(),
            "explorer-tim"
                | "tim"
                | "tim-homo-sapiens"
                | "explorer-male-v3-skl1"
                | "player-explorer-male"
                | "player-explorer-female"
                | "homo-sapiens"
                | "homo_sapiens"
                | "homo-sapiens-male"
                | "self"
        )
}

fn clean_anatomy_organ_slug(raw: &str) -> String {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return "whole-body-ecorche".to_string();
    }
    let clean: String = trimmed
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
        .collect();
    if clean.is_empty() {
        "whole-body-ecorche".to_string()
    } else {
        clean
    }
}

fn sanitize_anatomy_organ(raw: &str) -> String {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty()
        || matches!(
            trimmed.as_str(),
            "whole-body-ecorche"
                | "adult-male"
                | "adult-male-hero"
                | "hero"
                | "full"
                | "body"
                | "all"
        )
    {
        return "adult-male-hero".to_string();
    }
    if trimmed == "lungs" {
        return "lung-left".to_string();
    }
    if trimmed == "kidneys" {
        return "kidney-left".to_string();
    }
    let clean: String = trimmed
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
        .collect();
    if clean.is_empty() {
        "adult-male-hero".to_string()
    } else {
        clean
    }
}

fn humancentrichealth_asset_spec(organ: &str) -> (String, String) {
    let clean = sanitize_anatomy_organ(organ);
    if clean == "adult-male-hero" {
        (
            "humancentrichealth-adult-male-hero".to_string(),
            format!(
                "{HUMANCENTRICHEALTH_RAW_BASE}/anatomyAtlas-adult-male/main/dist/adult-male-hero-v2-emf.10d"
            ),
        )
    } else {
        (
            format!("humancentrichealth-organ-{clean}"),
            format!(
                "{HUMANCENTRICHEALTH_RAW_BASE}/anatomyAtlas-{clean}/main/dist/{clean}-hero-v2-emf.10d"
            ),
        )
    }
}

/// Verified SHA-256 pins for every discrete `humancentrichealth/anatomyAtlas-*` `*-hero-v2-emf.10d`
/// organ container (`WP-48`, `WP-50`, `INST-01`), including bilateral `lung-left`/`lung-right`
/// and `kidney-left`/`kidney-right`.
fn humancentrichealth_expected_sha256(asset_id: &str) -> &'static str {
    match asset_id {
        "humancentrichealth-adult-male-hero" => {
            "d01aa03b91473b51739324490a5b209c1fd113fd88f7952abbb350591b5854aa"
        }
        "humancentrichealth-organ-heart" => {
            "9175947bdb3225feed5e6d98f23d86599da5f4edac119020a0ee1f979157be22"
        }
        "humancentrichealth-organ-brain" => {
            "b8ffbffc4f5c1d9ed4399a2d143654a958f619a6831b8e22fadecc1f15f13922"
        }
        "humancentrichealth-organ-lung-left" => {
            "89eb975df22fa552335839f9ae3cb5bd4efdb6332af21024400f584ddc1b3cb4"
        }
        "humancentrichealth-organ-lung-right" => {
            "b5cdc1c4851710518c8083ca17a576bae3524bdf9cad4ae58d260d50b23c69ad"
        }
        "humancentrichealth-organ-resp-lungs" => {
            "7fdc7207d309125e389d2ea779a95e7c40c9ce2427a4be8a62261860e80472ab"
        }
        "humancentrichealth-organ-liver" => {
            "cb09a15af91710df15a72d3c2fed2c47dbdac13c51c5d5a2c8e837ccacc5ab58"
        }
        "humancentrichealth-organ-kidney-left" => {
            "27b1b62aa0d20351aa7af0117eb89f14e7968fdb1f7c1cb13c7353b1cdc13df5"
        }
        "humancentrichealth-organ-kidney-right" => {
            "b5150f407e9d78fc427b282ae9c6af25d52c53b23c948987ea1112b9738a8080"
        }
        "humancentrichealth-organ-uro-kidney" => {
            "536a8b92ed49c385de2feb0a1befa07b9d5833d599e733d0a23c3da5f3b1a061"
        }
        "humancentrichealth-organ-spine" => {
            "10fb8d158312f506571e8f1220c37d4094781f72b5ee2f7aaa2f8a78b583d9f4"
        }
        "humancentrichealth-organ-ribcage" => {
            "6cf931d94375e44f7cf33792a541ea988d0eece3bcc8d1fe7fdbb3c3e557c995"
        }
        "humancentrichealth-organ-pelvis" => {
            "3f7913f4a25bcd6632f73f51357238c6440401f09c0cfa32aca1b22aeceefd1b"
        }
        _ => "",
    }
}

/// Resolve all clinical `.10d` organ assets for `organ`, mounting **both** bilateral halves
/// simultaneously when `"lungs"` (`lung-left` + `lung-right`) or `"kidneys"` (`kidney-left` +
/// `kidney-right`) is requested (`WP-48`).
fn humancentrichealth_asset_specs(organ: &str) -> Vec<(String, String)> {
    let clean_raw = clean_anatomy_organ_slug(organ);
    match clean_raw.as_str() {
        "lungs" => vec![
            humancentrichealth_asset_spec("lung-left"),
            humancentrichealth_asset_spec("lung-right"),
        ],
        "kidneys" => vec![
            humancentrichealth_asset_spec("kidney-left"),
            humancentrichealth_asset_spec("kidney-right"),
        ],
        _ => vec![humancentrichealth_asset_spec(organ)],
    }
}

/// Fail-closed clinical `.10d` container validator (`WP-48`): verifies `10d\0` magic, minimum
/// header length (`>= 64 B`), and computes/pins a non-empty 64-hex SHA-256 digest before any
/// bytes are admitted into `QualiaPortal`.
fn verify_and_pin_clinical_10d_bytes(
    asset_id: &str,
    raw: &[u8],
    expected_sha256: Option<&str>,
) -> Result<String, String> {
    if raw.len() < 64 || &raw[0..4] != b"10d\0" {
        return Err(format!(
            "Clinical organ {asset_id} rejected: missing 10d\\0 container magic (len={})",
            raw.len()
        ));
    }
    let digest = super::hash(raw);
    if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!(
            "Clinical organ {asset_id} rejected: invalid SHA-256 digest"
        ));
    }
    if let Some(exp) = expected_sha256.filter(|s| !s.is_empty()) {
        if !exp.eq_ignore_ascii_case(&digest) {
            return Err(format!(
                "Clinical organ {asset_id} SHA-256 pin mismatch (expected {exp}, got {digest})"
            ));
        }
    }
    Ok(digest)
}

#[derive(Clone, Debug)]
pub(super) struct CatchmentPlacementRef {
    pub id: String,
    pub slug: String,
    pub pos: [f32; 3],
    pub state64: InstanceState64,
}

#[derive(Clone, Debug)]
pub(super) struct EwmStreamTelemetry {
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
struct VehicleKeyState {
    throttle: bool,
    brake: bool,
    left: bool,
    right: bool,
    handbrake: bool,
}

#[derive(Clone, Debug)]
struct PlayerExplorerState {
    sex: String,
    name: String,
    height_scale: f64,
    active_clip: String,
    action_override: Option<(String, f64)>,
    facing_yaw: f64,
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

struct PlenumRuntimeState {
    program_cache: super::plenum_actor::CompiledActorProgramCache,
    vm_workspace: super::plenum_actor::PlenumVmWorkspace,
    actor_bank: super::plenum_actor::ActorStateBank,
    actor_slots: BTreeMap<String, usize>,
    actor_manifests: BTreeMap<String, super::plenum_actor::PlenumActorManifest>,
    quality_governor: super::plenum_render_governor::PlenumQualityGovernor,
    vram_evictor: super::plenum_render_governor::SlabVramEvictor,
    frame_counter: u64,
    rebase_count: u64,
    last_rebase_delta: Option<super::ocs_frames::RebaseDelta>,
    zone_registry: super::plenum_world::SpatialZoneRegistry,
    event_bus: super::plenum_events::WorldEventBus,
    affordance_index: super::plenum_events::EontAffordanceIndex,
    story_director: Option<super::plenum_events::StoryHmcDirector>,
    scoped_state: super::plenum_events::ScopedHmcStateStore,
    safety_supervisor: super::plenum_choreography::HostFiduciarySafetySupervisor,
    clocks: super::plenum_choreography::ChronotopeClocks,
    observer_modality: super::plenum_choreography::ObserverModality,
    last_frame_stamp_ms: f64,
}

impl Default for PlenumRuntimeState {
    fn default() -> Self {
        Self {
            program_cache: super::plenum_actor::CompiledActorProgramCache::default(),
            vm_workspace: super::plenum_actor::PlenumVmWorkspace::default(),
            actor_bank: super::plenum_actor::ActorStateBank::default(),
            actor_slots: BTreeMap::new(),
            actor_manifests: BTreeMap::new(),
            quality_governor: super::plenum_render_governor::PlenumQualityGovernor::new(
                super::plenum_render_governor::RenderBackendKind::DesktopWebGpu,
            ),
            vram_evictor: super::plenum_render_governor::SlabVramEvictor::new(1024),
            frame_counter: 0,
            rebase_count: 0,
            last_rebase_delta: None,
            zone_registry: super::plenum_world::SpatialZoneRegistry::default(),
            event_bus: super::plenum_events::WorldEventBus::default(),
            affordance_index: super::plenum_events::EontAffordanceIndex::default(),
            story_director: None,
            scoped_state: super::plenum_events::ScopedHmcStateStore::default(),
            safety_supervisor: super::plenum_choreography::HostFiduciarySafetySupervisor::default(),
            clocks: super::plenum_choreography::ChronotopeClocks::default(),
            observer_modality: super::plenum_choreography::ObserverModality::Addressee,
            last_frame_stamp_ms: 0.0,
        }
    }
}

/// Current dynamic Plenum quality scalar (`0.15..=1.0`) from the live frame-time governor.
pub(super) fn plenum_quality_scalar() -> f64 {
    PLAY_BRIDGE.with(|b| b.borrow().plenum.quality_governor.quality_q)
}

/// Configure the live Plenum quality governor & VRAM slab budget from the active GPU backend.
pub(super) fn configure_plenum_gpu_backend(is_webgpu: bool, is_mobile: bool) {
    let backend = match (is_webgpu, is_mobile) {
        (true, false) => super::plenum_render_governor::RenderBackendKind::DesktopWebGpu,
        (true, true) => super::plenum_render_governor::RenderBackendKind::MobileWebGpu,
        (false, false) => super::plenum_render_governor::RenderBackendKind::DesktopWebGl2,
        (false, true) => super::plenum_render_governor::RenderBackendKind::MobileWebGl2,
    };
    PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        br.plenum.quality_governor = super::plenum_render_governor::PlenumQualityGovernor::new(backend);
        br.plenum.vram_evictor =
            super::plenum_render_governor::SlabVramEvictor::new(backend.default_vram_budget_mib());
    });
}

/// Record a mounted `.10d` / `HOLO` / `IMPO` slab allocation in the Plenum LRU VRAM tracker.
pub(super) fn record_plenum_slab_mount(key: &str, bytes: u64, pinned: bool) {
    PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        let frame = br.plenum.frame_counter;
        br.plenum.vram_evictor.acquire(key, bytes, pinned, frame);
    });
}

/// Expose live Plenum GPU governor, `HOLO 0x0306` shader, and quantized ENU rebase telemetry.
pub(super) fn plenum_gpu_telemetry_json() -> serde_json::Value {
    PLAY_BRIDGE.with(|b| {
        let br = b.borrow();
        let p = &br.plenum;
        serde_json::json!({
            "quality_q": p.quality_governor.quality_q,
            "backend": format!("{:?}", p.quality_governor.backend),
            "supports_holo_raymarch": p.quality_governor.backend.supports_holo_depth_raymarch(),
            "supports_gpu_dq_skinning": p.quality_governor.backend.supports_gpu_dq_skinning(),
            "holo_wgsl_writes_frag_depth": super::plenum_render_governor::PLENUM_HOLO_RAYMARCH_WGSL.contains("@builtin(frag_depth)"),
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
pub(super) fn register_plenum_hmc_actor(
    asset_id: &str,
    vbc1_bytes: Option<&[u8]>,
    vibe_src: Option<&str>,
    manifest: Option<super::plenum_actor::PlenumActorManifest>,
) {
    PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        let abi = manifest
            .as_ref()
            .and_then(|m| m.script_abi)
            .unwrap_or(super::plenum_actor::PlenumScriptAbi::Vibe02ActorSoa);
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

struct LivePlayBridge {
    ocs_tree: Rc<OcsFrameTree>,
    floating_origin: FloatingOrigin,
    active_ocs_frame: String,
    rhizosphere_lens: RhizosphereLensState,
    last_rhizosphere_active: bool,
    last_mode: MovementMode,
    species_entries: Vec<InstrumentSpeciesEntry>,
    placements: Vec<CatchmentPlacementRef>,
    telemetry: EwmStreamTelemetry,
    last_publish_ms: f64,
    last_vehicle_publish_ms: f64,
    last_inspected_slug: Option<String>,
    last_inspected_placement: Option<String>,
    active_subject_id: String,
    active_subject_label: String,
    active_anatomy_organ: String,
    anatomy_stream_inflight: BTreeSet<String>,
    vehicle: VehicleRig,
    vehicle_camera: GtaChaseCamera,
    wildlife: WildlifeFleet,
    dynamic_world: Rc<RefCell<DynamicWorldHost>>,
    active_tile_id: Option<String>,
    drive_region: Option<Rc<super::drive_region::DriveRegion>>,
    vehicle_keys: VehicleKeyState,
    vehicle_pedal: VehicleInput,
    vehicle_obstacles: Vec<CircleObstacle>,
    last_vehicle_stamp_ms: f64,
    last_vehicle_active: bool,
    /// Authoritative home `(translation, rest_quat, scale, agl_offset_m)` per animated fauna asset.
    wildlife_homes: BTreeMap<String, Vec<([f64; 3], [f64; 4], [f64; 3], f64)>>,
    wildlife_clips: BTreeMap<String, String>,
    wildlife_last_tod: String,
    active_aquatic_wakes: Vec<[f32; 6]>,
    manual_pan_active: bool,
    last_macro_focus: Option<[f32; 3]>,
    ssao_governor_muted: bool,
    seated_ik_active: bool,
    active_character_tier_url: &'static str,
    clinical_organ_sha256_pins: BTreeMap<String, String>,
    last_packed_scene_lights: Vec<i32>,
    last_scene_lights_stamp_ms: f64,
    scene_lights_active_in_portal: bool,
    player_explorer: PlayerExplorerState,
    last_explorer_sig: (i64, i64, i64, i32, u8, String),
    last_wildlife_sync_ms: f64,
    wildlife_clock_s: f64,
    path_player: Option<super::space_paths::PathPlayer>,
    celestial_stream_inflight: bool,
    celestial_stream_attempted: BTreeSet<String>,
    last_celestial_flush_s: f64,
    last_star_dome_render_s: f64,
    local_pilot_stream_inflight: bool,
    local_plume_stream_inflight: bool,
    local_propulsion_stream_inflight: bool,
    local_river_habitat_inflight: bool,
    local_river_habitat_attempted: bool,
    local_explorer_stream_inflight: bool,
    local_ambient_wildlife_inflight: bool,
    local_ambient_wildlife_attempted: bool,
    last_encounter_announced: bool,
    convertible_craft: crate::propulsion::ConvertibleCraftState,
    last_flight_speed_mps: f64,
    space_clock_s: f64,
    star_dome: super::hyg_star_dome::HygStarDome,
    celestial_sky: super::celestial_sky::SkySession,
    active_era_vehicle_asset_id: Option<String>,
    era_vehicle_stream_inflight: BTreeSet<String>,
    community_grounds_streamed: bool,
    jayco_mesh_streamed: bool,
    last_scene_asset_count: usize,
    last_upload_part_count: usize,
    last_camp_deployed: bool,
    camp_deploy_t: f64,
    camp_gear_homes: BTreeMap<String, Vec<super::instances::Placement>>,
    star_taxi_cam_mode: String,
    star_taxi_cam_yaw_off: f32,
    star_taxi_cam_pitch: f32,
    star_taxi_cam_zoom: f32,
    plenum: PlenumRuntimeState,
}

impl LivePlayBridge {
    fn new() -> Self {
        let ocs_tree = Rc::new(OcsFrameTree::default_webizen_cosmos());
        let origin_ecef = enu_to_ecef(
            [-22.0, 28.0, 4.49],
            CATCHMENT_ORIGIN_LAT_DEG,
            CATCHMENT_ORIGIN_LON_DEG,
            CATCHMENT_ORIGIN_ALT_M,
        );
        let mut vehicle = VehicleRig::spawn_campsite();
        vehicle.camp_deployed = true;
        ensure_parked_trailer_clearance(&mut vehicle);
        let initial_camp_deployed = vehicle.camp_deployed;
        let mut vehicle_camera = GtaChaseCamera::from_camera_spec(vehicle.descriptor.camera.clone());
        vehicle_camera.snap_to_rig(&vehicle);
        Self {
            ocs_tree,
            floating_origin: FloatingOrigin::new(origin_ecef, ScaleRegime::LocalEnu),
            active_ocs_frame: "canberra-public-reference".into(),
            rhizosphere_lens: RhizosphereLensState::default(),
            last_rhizosphere_active: false,
            last_mode: MovementMode::ObserveOrbit,
            species_entries: Vec::new(),
            placements: Vec::new(),
            telemetry: EwmStreamTelemetry::default(),
            last_publish_ms: 0.0,
            last_vehicle_publish_ms: 0.0,
            last_inspected_slug: None,
            last_inspected_placement: None,
            active_subject_id: EXPLORER_TIM_SUBJECT_ID.into(),
            active_subject_label: EXPLORER_TIM_SUBJECT_LABEL.into(),
            active_anatomy_organ: "whole-body-ecorche".into(),
            anatomy_stream_inflight: BTreeSet::new(),
            vehicle,
            vehicle_camera,
            wildlife: WildlifeFleet::cotter_woodland_default(),
            dynamic_world: Rc::new(RefCell::new(DynamicWorldHost::new())),
            active_tile_id: Some("tile_0_0".into()),
            drive_region: None,
            vehicle_keys: VehicleKeyState::default(),
            vehicle_pedal: VehicleInput::default(),
            vehicle_obstacles: {
                let mut obs = default_corridor_obstacles();
                obs.push(CircleObstacle {
                    x: -19.35,
                    z: 27.12,
                    radius: 1.15,
                    label: "field-studio-desk",
                });
                obs.push(CircleObstacle {
                    x: -17.4,
                    z: 32.7,
                    radius: 1.45,
                    label: "solar-array-two",
                });
                obs.push(CircleObstacle {
                    x: -22.5,
                    z: 33.1,
                    radius: 1.55,
                    label: "solar-array-three-a",
                });
                obs.push(CircleObstacle {
                    x: -19.8,
                    z: 33.1,
                    radius: 1.55,
                    label: "solar-array-three-b",
                });
                obs
            },
            last_vehicle_stamp_ms: 0.0,
            last_vehicle_active: false,
            wildlife_homes: BTreeMap::new(),
            wildlife_clips: BTreeMap::new(),
            wildlife_last_tod: String::new(),
            active_aquatic_wakes: Vec::with_capacity(8),
            manual_pan_active: false,
            last_macro_focus: None,
            ssao_governor_muted: false,
            seated_ik_active: false,
            active_character_tier_url: super::character::ExplorerCharacter::default()
                .active_asset_url(),
            clinical_organ_sha256_pins: BTreeMap::new(),
            last_packed_scene_lights: Vec::with_capacity(96),
            last_scene_lights_stamp_ms: -1000.0,
            scene_lights_active_in_portal: false,
            player_explorer: PlayerExplorerState::default(),
            last_explorer_sig: (0, 0, 0, 0, 0, String::new()),
            last_wildlife_sync_ms: 0.0,
            wildlife_clock_s: 0.0,
            path_player: None,
            celestial_stream_inflight: false,
            celestial_stream_attempted: BTreeSet::new(),
            last_celestial_flush_s: -1.0,
            last_star_dome_render_s: -1.0,
            local_pilot_stream_inflight: false,
            local_plume_stream_inflight: false,
            local_propulsion_stream_inflight: false,
            local_river_habitat_inflight: false,
            local_river_habitat_attempted: false,
            local_explorer_stream_inflight: false,
            local_ambient_wildlife_inflight: false,
            local_ambient_wildlife_attempted: false,
            last_encounter_announced: false,
            convertible_craft: crate::propulsion::ConvertibleCraftState::default(),
            last_flight_speed_mps: 0.0,
            space_clock_s: 0.0,
            star_dome: super::hyg_star_dome::HygStarDome::fallback_seed(),
            celestial_sky: super::celestial_sky::SkySession::new(),
            active_era_vehicle_asset_id: None,
            era_vehicle_stream_inflight: BTreeSet::new(),
            community_grounds_streamed: false,
            jayco_mesh_streamed: false,
            last_scene_asset_count: 0,
            last_upload_part_count: 0,
            last_camp_deployed: initial_camp_deployed,
            camp_deploy_t: if initial_camp_deployed { 1.0 } else { 0.0 },
            camp_gear_homes: BTreeMap::new(),
            star_taxi_cam_mode: "chase".into(),
            star_taxi_cam_yaw_off: 0.0,
            star_taxi_cam_pitch: 0.22,
            star_taxi_cam_zoom: 12.0,
            plenum: PlenumRuntimeState::default(),
        }
    }
}

/// Guarantee parked unhitched trailer sits cleanly on dry campsite ground with >= 1.5 m clearance
/// from the Passat B7 and never pushed west into the Cotter River channel (`x < -24.5`).
fn ensure_parked_trailer_clearance(rig: &mut VehicleRig) {
    if !rig.trailer_present || rig.trailer.hitch_attached {
        return;
    }
    // Near the Cotter Bend campsite clearing, place the unhitched Jayco camper cleanly on the
    // dry eastern terrace beside Tim's awning instead of shoving it west into the river channel.
    if (-34.0..=-14.0).contains(&rig.x) && (18.0..=38.0).contains(&rig.z) {
        if rig.trailer.x < -24.0 || (rig.trailer.x - rig.x).hypot(rig.trailer.z - rig.z) < 7.2 {
            rig.trailer.x = -14.6;
            rig.trailer.z = 27.6;
            return;
        }
    }
    const MIN_PARKED_CENTER_DIST: f64 = 7.6;
    let dx = rig.trailer.x - rig.x;
    let dz = rig.trailer.z - rig.z;
    let dist = dx.hypot(dz);
    if dist < MIN_PARKED_CENTER_DIST {
        let (dir_x, dir_z) = if dist > 0.05 {
            (dx / dist, dz / dist)
        } else {
            (rig.yaw.sin(), rig.yaw.cos())
        };
        rig.trailer.x = rig.x + dir_x * MIN_PARKED_CENTER_DIST;
        rig.trailer.z = rig.z + dir_z * MIN_PARKED_CENTER_DIST;
    }
}

fn is_thruster_plume_asset_id(id: &str) -> bool {
    let lower = id.to_ascii_lowercase();
    lower.contains("thruster") || lower.contains("plume") || lower.contains("exhaust")
}

/// Sample active GIS `DriveRegion` height & bounds for on-foot walking and flight.
pub(super) fn drive_region_terrain_at(x: f64, z: f64) -> Option<(f64, f64, f64, f64, f64)> {
    PLAY_BRIDGE.with(|b| {
        let br = b.try_borrow().ok()?;
        let region = br.drive_region.as_ref()?;
        let (min_x, max_x, min_z, max_z) = region.bounds();
        let cx = x.clamp(min_x, max_x);
        let cz = z.clamp(min_z, max_z);
        Some((region.height(cx, cz), min_x, max_x, min_z, max_z))
    })
}

thread_local! {
    static PLAY_BRIDGE: RefCell<LivePlayBridge> = RefCell::new(LivePlayBridge::new());
}

pub(super) fn resolve_active_ocs_frame(tree: &OcsFrameTree, regime: ScaleRegime) -> String {
    let preferred_id = match regime {
        ScaleRegime::LocalEnu => "canberra-public-reference",
        ScaleRegime::PlanetaryWgs84 => "did:q42:cosmos:earth",
        ScaleRegime::HeliocentricIcrf => "did:q42:cosmos:sun",
        ScaleRegime::GalacticCosmos => "did:q42:cosmos:milky-way",
    };
    if let Some(node) = tree.get(preferred_id) {
        return node.id.clone();
    }
    tree.nodes_in_regime(regime)
        .first()
        .map(|n| n.id.clone())
        .unwrap_or_else(|| preferred_id.to_string())
}

pub(super) fn find_nearest_catchment_placement(
    origin: [f32; 3],
    placements: &[CatchmentPlacementRef],
    max_dist_m: f32,
) -> Option<(f32, usize)> {
    let mut best: Option<(f32, usize)> = None;
    for (idx, p) in placements.iter().enumerate() {
        let dx = p.pos[0] - origin[0];
        let dy = p.pos[1] - origin[1];
        let dz = p.pos[2] - origin[2];
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        if dist <= max_dist_m && best.map(|(d, _)| dist < d).unwrap_or(true) {
            best = Some((dist, idx));
        }
    }
    best
}

pub(super) fn init_ewm_bridge(
    state: &Shared,
    tier_id: &str,
    max_triangles: u64,
    max_bytes: u64,
) {
    PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        br.telemetry.active_tier = tier_id.to_string();
        br.telemetry.budget_max_triangles = max_triangles;
        br.telemetry.budget_max_bytes = max_bytes;
    });
    if let Ok(mut w) = state.try_borrow_mut() {
        if let Ok(index) = super::knowledge::QuinIndex::from_host(&w.host) {
            PLAY_BRIDGE.with(|b| {
                Rc::make_mut(&mut b.borrow_mut().ocs_tree).merge_from_quin_index(&index);
            });
        }
        publish_ewm_state(&mut w);
    }
}

pub(super) fn register_catchment_biosphere(
    entries: Vec<InstrumentSpeciesEntry>,
    placements: Vec<CatchmentPlacementRef>,
) {
    PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        br.telemetry.catchment_placements = placements.len();
        br.species_entries = entries;
        br.placements = placements;
    });
}

pub(super) fn update_ewm_stream_telemetry(w: &mut World, telemetry: EwmStreamTelemetry) {
    PLAY_BRIDGE.with(|b| {
        b.borrow_mut().telemetry = telemetry;
    });
    publish_ewm_state(w);
}

#[allow(dead_code)]
pub(super) fn current_rhizosphere_lens() -> RhizosphereLensState {
    PLAY_BRIDGE.with(|b| b.borrow().rhizosphere_lens)
}

#[allow(dead_code)]
pub(super) fn current_ocs_frame_id() -> String {
    PLAY_BRIDGE.with(|b| b.borrow().active_ocs_frame.clone())
}

pub(super) fn publish_ewm_state(w: &mut World) {
    let mode = current_mode();
    let rhizo_active = rhizosphere_xray_active();
    let altitude_m = w
        .receipt
        .get("locomotion")
        .and_then(|l| l.get("altitude_m"))
        .and_then(Value::as_f64)
        .unwrap_or_else(|| (w.camera.target[1] as f64).max(0.0));
    let active_place = w
        .ewm
        .as_ref()
        .map(|e| {
            if e.selection.place_id.is_empty() {
                "field-studio".to_string()
            } else {
                e.selection.place_id.clone()
            }
        })
        .unwrap_or_else(|| "field-studio".to_string());

    let cam_target = w.camera.target;
    let payload = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        if br.rhizosphere_lens.active != rhizo_active {
            br.rhizosphere_lens.set_active(rhizo_active, None);
        }
        br.last_rhizosphere_active = rhizo_active;
        br.last_mode = mode;

        // Rebase camera into WGS84 ECEF / ICRF double-precision FloatingOrigin.
        let camera_ecef = enu_to_ecef(
            [cam_target[0] as f64, -cam_target[2] as f64, altitude_m],
            CATCHMENT_ORIGIN_LAT_DEG,
            CATCHMENT_ORIGIN_LON_DEG,
            CATCHMENT_ORIGIN_ALT_M,
        );
        let regime = br.floating_origin.update_altitude(camera_ecef, altitude_m);
        let frame_id = resolve_active_ocs_frame(&br.ocs_tree, regime);
        br.active_ocs_frame = frame_id.clone();

        let rebased_local = rebase_to_camera_f32(
            WorldPos64::new(camera_ecef.x, camera_ecef.y, camera_ecef.z),
            &br.floating_origin,
        );
        let rebased_err = (rebased_local[0] * rebased_local[0]
            + rebased_local[1] * rebased_local[1]
            + rebased_local[2] * rebased_local[2])
            .sqrt();

        let vehicle_active = br.vehicle.active;
        br.last_vehicle_active = vehicle_active;
        let t = &br.telemetry;
        let place_out = if t.active_place.is_empty() {
            active_place.clone()
        } else {
            t.active_place.clone()
        };

        let corridor_zone = if vehicle_active {
            br.vehicle.corridor_zone.as_str()
        } else {
            corridor_zone_at(cam_target[0] as f64, cam_target[2] as f64).as_str()
        };
        let movement_mode = if vehicle_active {
            "drive"
        } else {
            mode.as_str()
        };

        json!({
            "active_tier": t.active_tier,
            "active_place": place_out,
            "streamed_species_count": t.streamed_species_count,
            "streamed_species_slugs": t.streamed_species_slugs,
            "catchment_placements": t.catchment_placements,
            "catchment_terrain_active": t.catchment_terrain_active,
            "catchment_terrain_lod": t.catchment_terrain_lod,
            "resident_triangles": t.resident_triangles,
            "resident_bytes": t.resident_bytes,
            "budget_max_triangles": t.budget_max_triangles,
            "budget_max_bytes": t.budget_max_bytes,
            "rhizosphere_active": br.rhizosphere_lens.active,
            "rhizosphere_ground_opacity": br.rhizosphere_lens.ground_opacity,
            "rhizosphere_layers_mounted": t.rhizosphere_layers_mounted,
            "movement_mode": movement_mode,
            "vehicle_active": vehicle_active,
            "corridor_zone": corridor_zone,
            "active_ocs_frame": frame_id,
            "ocs_regime": regime.as_str(),
            "altitude_m": altitude_m,
            "floating_origin_error_m": rebased_err,
            "audio_opt_in": is_audio_opt_in_granted(),
            "streaming_phase": t.streaming_phase
        })
    });

    w.receipt["ocs_floating_origin"] = json!({
        "active_ocs_frame": payload["active_ocs_frame"],
        "ocs_regime": payload["ocs_regime"],
        "altitude_m": payload["altitude_m"],
        "floating_origin_error_m": payload["floating_origin_error_m"]
    });
    w.receipt["rhizosphere_lens"] = json!({
        "active": payload["rhizosphere_active"],
        "ground_opacity": payload["rhizosphere_ground_opacity"],
        "terrain_cutaway": payload["rhizosphere_active"],
        "layers_mounted": payload["rhizosphere_layers_mounted"]
    });

    if let Some(win) = web_sys::window() {
        if let Ok(parsed) = js_sys::JSON::parse(&payload.to_string()) {
            let _ = js_sys::Reflect::set(&win, &"__webizenEwmState".into(), &parsed);
        }
    }
}

pub(super) fn is_vehicle_active() -> bool {
    PLAY_BRIDGE.with(|b| b.try_borrow().map(|br| br.vehicle.active).unwrap_or(false))
}

pub(super) fn is_interior_or_bonnet_vehicle_camera() -> bool {
    PLAY_BRIDGE.with(|b| {
        b.try_borrow()
            .map(|br| {
                br.vehicle.active
                    && matches!(
                        br.vehicle.camera_mode,
                        DriveCameraMode::CockpitDriver | DriveCameraMode::BonnetHood
                    )
            })
            .unwrap_or(false)
    })
}

pub(super) fn note_manual_camera_pan(active: bool) {
    PLAY_BRIDGE.with(|b| {
        if let Ok(mut br) = b.try_borrow_mut() {
            br.manual_pan_active = active;
        }
    });
}

/// Step the live Plenum frame-time governor (`WP-01`) and dynamically shed SSAO / water quality
/// if sustained frame times exceed `24 ms` (`quality_q < 0.72`).
pub(super) fn step_frame_quality_governor(w: &mut World, frame_ms: f64) {
    let (q, mute_change) = PLAY_BRIDGE.with(|b| {
        let Ok(mut br) = b.try_borrow_mut() else {
            return (1.0, None);
        };
        let q = br.plenum.quality_governor.record_frame_ms(frame_ms);
        let change = if q < 0.72 && !br.ssao_governor_muted {
            br.ssao_governor_muted = true;
            Some(true)
        } else if q > 0.93 && br.ssao_governor_muted {
            br.ssao_governor_muted = false;
            Some(false)
        } else {
            None
        };
        (q, change)
    });
    let _ = q;
    if let Some(mute) = mute_change {
        if mute {
            w.portal.set_screen_space_ao_enabled(false);
        } else {
            let desktop_webgpu = w.receipt["graphics_backend"].as_str() == Some("webgpu")
                && !w.receipt["is_mobile"].as_bool().unwrap_or(false);
            if desktop_webgpu {
                w.portal.set_screen_space_ao_enabled(true);
            }
        }
    }
}

/// Append live swimming aquatic fauna & fording vehicle Kelvin wakes (`8` floats each).
pub(super) fn append_live_water_wakes(t_s: f64, wakes: &mut Vec<f32>) -> usize {
    PLAY_BRIDGE.with(|b| {
        let Ok(br) = b.try_borrow() else {
            return 0;
        };
        for w in &br.active_aquatic_wakes {
            wakes.extend_from_slice(&[
                w[0],
                w[1],
                t_s as f32,
                w[2],
                w[3],
                w[4],
                w[5],
                1.0_f32,
            ]);
        }
        br.active_aquatic_wakes.len()
    })
}

/// Build active 3D camera occlusion obstacles (parked camper trailer, parked vehicle, camp
/// structures, and nearby solid trunks/boulders/buildings) for the spring-arm whisker solver (`WP-36`).
pub(super) fn active_camera_obstacles_3d() -> Vec<crate::camera_boundary::CameraObstacle3d> {
    use crate::camera_boundary::CameraObstacle3d;
    PLAY_BRIDGE.with(|b| {
        let Ok(br) = b.try_borrow() else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(16);
        let region_ref = br.drive_region.as_deref();
        let rig = &br.vehicle;

        // Include Jayco camper trailer OBB when parked (not actively towed in exterior chase).
        if rig.trailer_present && (!rig.active || !rig.trailer.hitch_attached) {
            let ty = live_ground_at(rig.trailer.x, rig.trailer.z, region_ref);
            out.push(CameraObstacle3d::obb(
                rig.trailer.x,
                ty,
                rig.trailer.z,
                1.18,
                2.55,
                2.20,
                rig.trailer.yaw,
            ));
        }
        // Include parked tow car OBB when exploring on foot / orbit.
        if !rig.active {
            let cy = live_ground_at(rig.x, rig.z, region_ref);
            out.push(CameraObstacle3d::obb(
                rig.x, cy, rig.z, 0.96, 1.52, 2.40, rig.yaw,
            ));
        }
        let anchor_xz = if rig.active {
            [rig.x, rig.z]
        } else {
            let (wp, ..) = super::locomotion::walker_pose();
            [wp[0], wp[2]]
        };
        for obs in &br.vehicle_obstacles {
            if obs.radius >= 0.65 {
                let dx = obs.x - anchor_xz[0];
                let dz = obs.z - anchor_xz[1];
                if dx * dx + dz * dz <= 34.0 * 34.0 {
                    let gy = live_ground_at(obs.x, obs.z, region_ref);
                    out.push(CameraObstacle3d::cylinder(
                        obs.x,
                        gy,
                        obs.z,
                        obs.radius.min(3.5),
                        (obs.radius * 2.2).clamp(1.6, 5.5),
                    ));
                }
            }
        }
        out
    })
}

/// Authoritative ground height under `(x, z)` in `LocalEnu` for universal camera boundary clamping.
pub(super) fn live_camera_ground_at(x: f64, z: f64) -> f64 {
    PLAY_BRIDGE.with(|b| match b.try_borrow() {
        Ok(br) => live_ground_at(x, z, br.drive_region.as_deref()),
        Err(_) => super::locomotion::terrain_datum_at(x, z),
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ProximityPrompt {
    pub key_badge: &'static str,
    pub label: String,
    pub sub_hint: String,
    pub action_kind: &'static str,
}

pub(super) fn is_convertible_craft_flying() -> bool {
    PLAY_BRIDGE.with(|b| {
        b.try_borrow()
            .map(|br| br.convertible_craft.flight_enabled)
            .unwrap_or(false)
    })
}

pub(super) fn convertible_craft_identity() -> (String, String) {
    PLAY_BRIDGE.with(|b| match b.try_borrow() {
        Ok(br) => {
            let spec = &br.convertible_craft.spec;
            (spec.craft_slug.clone(), spec.craft_did.clone())
        }
        Err(_) => {
            let d = crate::propulsion::CraftPropulsionSpec::default();
            (d.craft_slug, d.craft_did)
        }
    })
}

pub(super) fn convertible_craft_hud_telemetry() -> (crate::propulsion::PropulsionStage, f64, bool) {
    let alt = super::locomotion::with_core_mut(|c| c.altitude_m());
    PLAY_BRIDGE.with(|b| match b.try_borrow() {
        Ok(br) => {
            let stage = br
                .convertible_craft
                .resolve_stage(br.convertible_craft.flight_enabled, alt);
            (
                stage,
                br.last_flight_speed_mps,
                br.convertible_craft.warp_engaged,
            )
        }
        Err(_) => (crate::propulsion::PropulsionStage::GroundDrive, 0.0, false),
    })
}

pub(super) fn apply_drive_mouse_orbit(dx: f32, dy: f32) -> bool {
    if !is_vehicle_active() {
        return false;
    }
    let dyaw = -(dx as f64) * 0.0052;
    let dpitch = (dy as f64) * 0.0040;
    PLAY_BRIDGE.with(|b| {
        b.borrow_mut().vehicle_camera.apply_mouse_orbit(dyaw, dpitch);
    });
    true
}

pub(super) fn apply_drive_wheel_zoom(dy: f32) -> bool {
    if !is_vehicle_active() {
        return false;
    }
    PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        let delta = (dy as f64 * 0.012).clamp(-1.8, 1.8);
        br.vehicle_camera.spec.chase_distance_m =
            (br.vehicle_camera.spec.chase_distance_m + delta).clamp(4.2, 16.0);
        br.vehicle_camera.spec.wide_tow_distance_m =
            (br.vehicle_camera.spec.wide_tow_distance_m + delta).clamp(6.8, 22.0);
    });
    true
}

pub(super) fn proximity_interaction_hint(w: &World) -> Option<ProximityPrompt> {
    if is_vehicle_active() || is_convertible_craft_flying() || super::space_taxi::is_boarded() {
        return None;
    }
    let mode = super::locomotion::current_mode();
    if mode == MovementMode::ObserveOrbit
        || super::locomotion::current_regime() != ScaleRegime::LocalEnu
    {
        return None;
    }
    let (pos, _, _, _) = super::locomotion::walker_pose();
    let Some((car_dist, camper_dist, hitched, deployed, craft_title)) = PLAY_BRIDGE.with(|b| {
        let br = b.try_borrow().ok()?;
        let car_dy = pos[1] - br.vehicle.y;
        let cd = ((pos[0] - br.vehicle.x).powi(2)
            + car_dy * car_dy
            + (pos[2] - br.vehicle.z).powi(2))
        .sqrt();
        let td = if br.vehicle.trailer_present {
            let t_dy = pos[1] - br.vehicle.trailer.y;
            ((pos[0] - br.vehicle.trailer.x).powi(2)
                + t_dy * t_dy
                + (pos[2] - br.vehicle.trailer.z).powi(2))
            .sqrt()
        } else {
            f64::INFINITY
        };
        Some((
            cd,
            td,
            br.vehicle.trailer.hitch_attached,
            br.vehicle.camp_deployed,
            br.convertible_craft.spec.display_name.clone(),
        ))
    }) else {
        return None;
    };
    if car_dist < 6.0 {
        return Some(ProximityPrompt {
            key_badge: "F",
            label: format!("Drive {craft_title}"),
            sub_hint: "Press T inside to convert to Aero-Flight".into(),
            action_kind: "drive",
        });
    }
    if camper_dist < 6.0 {
        return Some(ProximityPrompt {
            key_badge: "K",
            label: if deployed {
                "Pack Solar Camp".into()
            } else {
                "Deploy Solar Camp".into()
            },
            sub_hint: if hitched {
                "Press G to unhitch trailer".into()
            } else {
                "Press G to hitch trailer".into()
            },
            action_kind: "camp",
        });
    }
    let origin = [pos[0] as f32, pos[1] as f32, pos[2] as f32];
    let nearest_sp = PLAY_BRIDGE.with(|b| {
        let br = b.try_borrow().ok()?;
        find_nearest_catchment_placement(origin, &br.placements, 8.5)
            .map(|(_, idx)| br.placements[idx].slug.clone())
    });
    if let Some(slug) = nearest_sp {
        let pretty = species_for_asset(w, &slug)
            .map(|s| s.vernacular_name.clone())
            .unwrap_or_else(|| slug.replace('-', " "));
        return Some(ProximityPrompt {
            key_badge: "E",
            label: format!("Inspect {pretty}"),
            sub_hint: "Ecology, botany & soundscape".into(),
            action_kind: "inspect",
        });
    }
    None
}

#[cfg(target_arch = "wasm32")]
fn spawn_craft_propulsion_vibe_loader() {
    wasm_bindgen_futures::spawn_local(async move {
        let Ok(raw) = super::bytes("/world/craft-propulsion.vibe", 128 * 1024).await else {
            return;
        };
        let Ok(source) = String::from_utf8(raw) else {
            return;
        };
        let mut host = PoetSnapshot::default();
        if let Ok(val) = crate::policy::evaluate(&mut host, &source, "convertible_wagon_spec", &[])
        {
            if let Ok(spec) =
                serde_json::from_value::<crate::propulsion::CraftPropulsionSpec>(val)
            {
                PLAY_BRIDGE.with(|b| {
                    b.borrow_mut().convertible_craft.apply_vibe_spec(spec);
                });
            }
        }
    });
}

/// Called when navigating to `#earth-solar-orbit`: if the visitor was driving the convertible craft
/// (or already converted), smoothly transitions it into orbital flight and clears ground-pedal capture.
pub(super) fn prepare_orbital_entry_from_place(orbit_alt: f64) -> bool {
    PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        let use_craft = br.vehicle.active || br.convertible_craft.flight_enabled;
        if use_craft {
            if br.vehicle.trailer.hitch_attached {
                let _ = br.vehicle.set_hitch_attached(false);
            }
            br.vehicle.active = false;
            br.vehicle_keys = VehicleKeyState::default();
            br.vehicle_pedal = VehicleInput::default();
            br.convertible_craft.flight_enabled = true;
            br.convertible_craft.conversion_t = 1.0;
        }
        let earth = super::celestial_bodies::composed_origin_world(
            &br.ocs_tree,
            super::celestial_bodies::FRAME_EARTH,
        )
        .unwrap_or_else(WorldPos64::zero);
        br.convertible_craft.space_pos_m =
            [earth.x, earth.y + orbit_alt * 0.22, earth.z + orbit_alt * 0.975];
        br.convertible_craft.space_seeded_for_heliocentric = true;
        br.convertible_craft.space_seeded_for_planetary = false;
        use_craft
    })
}

pub(super) fn on_terrestrial_place_selected() {
    PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        br.convertible_craft.warp_engaged = false;
        br.convertible_craft.warp_bubble_t = 0.0;
        br.convertible_craft.space_seeded_for_heliocentric = false;
        br.convertible_craft.space_seeded_for_planetary = false;
        br.celestial_stream_attempted.clear();
        br.last_celestial_flush_s = -1.0;
        br.last_star_dome_render_s = -1.0;
    });
}

fn toggle_warp_drive(desired: Option<bool>) {
    let alt = super::locomotion::with_core_mut(|c| c.altitude_m());
    let (can_warp, engaged, karman_m, warp_floor_m) = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        let karman_m = br.convertible_craft.spec.karman_line_m;
        let warp_floor_m = br.convertible_craft.spec.min_warp_altitude_m;
        let active_craft =
            br.convertible_craft.flight_enabled || super::space_taxi::is_boarded();
        if !active_craft || alt < warp_floor_m {
            br.convertible_craft.warp_engaged = false;
            return (false, false, karman_m, warp_floor_m);
        }
        let next = desired.unwrap_or(!br.convertible_craft.warp_engaged);
        br.convertible_craft.warp_engaged = next;
        (true, next, karman_m, warp_floor_m)
    });
    if !can_warp {
        text(
            "native-world-status",
            &format!(
                "Climb above {:.1} km altitude before engaging the Alcubierre warp bubble.",
                warp_floor_m / 1_000.0
            ),
        );
    } else if engaged {
        text(
            "native-world-status",
            "Alcubierre warp bubble ENGAGED — superluminal interplanetary cruise active (WASD steer, B to drop out of warp).",
        );
    } else {
        text(
            "native-world-status",
            if alt >= karman_m {
                "Dropped out of warp — Xenon Hall-effect ion thrusters active."
            } else {
                "Dropped out of warp — atmospheric aero-thrusters active."
            },
        );
    }
}

pub(super) fn toggle_convertible_craft_flight(state: &Shared, desired: Option<bool>) {
    let regime = super::locomotion::current_regime();
    let cur_flying = is_convertible_craft_flying();
    let target = desired.unwrap_or(!cur_flying);
    if target == cur_flying {
        return;
    }
    if target {
        let (rig, unhitched_camper, craft_name) = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let was_hitched = br.vehicle.trailer.hitch_attached;
            if was_hitched {
                let _ = br.vehicle.set_hitch_attached(false);
            }
            br.vehicle.active = false;
            br.vehicle_keys = VehicleKeyState::default();
            br.vehicle_pedal = VehicleInput::default();
            br.convertible_craft.flight_enabled = true;
            br.convertible_craft.warp_engaged = false;
            (
                br.vehicle.clone(),
                was_hitched,
                br.convertible_craft.spec.display_name.clone(),
            )
        });
        if let Ok(mut w) = state.try_borrow_mut() {
            let start_y = rig.y + 1.45;
            super::locomotion::with_core_mut(|core| {
                core.pos = [rig.x, start_y, rig.z];
                core.eye_y = start_y;
                core.yaw = rig.yaw as f32;
                core.pitch = 0.16;
                core.set_third_person(true);
                core.mode = MovementMode::FlyGlide;
                w.camera.yaw = core.yaw;
                w.camera.pitch = core.pitch;
                w.camera.zoom = super::space_taxi::CHASE_ZOOM;
                w.camera.target = [rig.x as f32, (start_y + 0.15) as f32, rig.z as f32];
                w.goal = w.camera.clone();
                core.last_camera_target = w.camera.target;
            });
            let _ = set_camera(&mut w);
            super::ui::sync_mode_ui(MovementMode::FlyGlide, rhizosphere_xray_active());
        }
        publish_vehicle_state(&rig);
        text(
            "native-world-status",
            &if unhitched_camper {
                format!(
                    "Camper safely unhitched — {craft_name} converting to Aero-Orbital Flight! Space/C climb/descend, WASD fly, B Warp (>2.5 km), T Road Mode."
                )
            } else {
                format!(
                    "{craft_name} converting to Aero-Orbital Flight! Space/C climb/descend, WASD fly, Ion >80 km, B Warp, T Road Mode."
                )
            },
        );
    } else {
        if regime != ScaleRegime::LocalEnu {
            text(
                "native-world-status",
                "Descend below 10 km into the terrestrial atmosphere (or select Field Studio) before retracting flight pods to Road Mode.",
            );
            return;
        }
        let (core_pos, core_yaw) = super::locomotion::with_core_mut(|c| (c.pos, c.yaw));
        let (rig, craft_name) = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let gy = live_ground_at(core_pos[0], core_pos[2], br.drive_region.as_deref());
            br.convertible_craft.flight_enabled = false;
            br.convertible_craft.warp_engaged = false;
            br.convertible_craft.warp_bubble_t = 0.0;
            br.vehicle.x = core_pos[0];
            br.vehicle.z = core_pos[2];
            br.vehicle.yaw = core_yaw as f64;
            br.vehicle.recover_upright(gy);
            br.vehicle.active = true;
            let rig = br.vehicle.clone();
            br.vehicle_camera.snap_to_rig(&rig);
            (rig, br.convertible_craft.spec.display_name.clone())
        });
        if let Ok(mut w) = state.try_borrow_mut() {
            let _ = super::locomotion::set_mode(&mut w, MovementMode::DriveVehicle);
            let _ = apply_vehicle_scene_placements(&mut w, &rig);
            apply_vehicle_camera(&mut w, &rig);
            flush_resident_instances(&mut w);
            super::ui::sync_mode_ui(MovementMode::DriveVehicle, rhizosphere_xray_active());
        }
        publish_vehicle_state(&rig);
        text(
            "native-world-status",
            &format!(
                "Aero-nacelles & hover pods retracting — {craft_name} back on road tyres! Press T anytime to convert to flight."
            ),
        );
    }
}

fn combined_vehicle_input(keys: VehicleKeyState, pedal: VehicleInput) -> VehicleInput {
    let key_throttle: f64 = if keys.throttle { 1.0 } else { 0.0 };
    let key_brake: f64 = if keys.brake { 1.0 } else { 0.0 };
    let key_steer: f64 = (if keys.right { 1.0 } else { 0.0 }) - (if keys.left { 1.0 } else { 0.0 });
    VehicleInput {
        throttle: key_throttle.max(pedal.throttle.clamp(0.0, 1.0)),
        brake: key_brake.max(pedal.brake.clamp(0.0, 1.0)),
        steer: if key_steer.abs() > 0.01 {
            key_steer
        } else {
            pedal.steer.clamp(-1.0, 1.0)
        },
        handbrake: keys.handbrake || pedal.handbrake,
    }
}

fn publish_vehicle_state(rig: &VehicleRig) {
    publish_vehicle_state_with_policy(rig, true);
}

/// Throttled (`>= 100 ms` `10 Hz` interval unless `force_discrete == true`) vehicle telemetry
/// publisher so `js_sys::JSON::parse` never runs at `60 Hz` (`WP-44`).
fn publish_vehicle_state_with_policy(rig: &VehicleRig, force_discrete: bool) {
    let now_ms = js_sys::Date::now();
    let should_emit = PLAY_BRIDGE.with(|b| {
        let Ok(mut br) = b.try_borrow_mut() else {
            return None;
        };
        if !force_discrete && (now_ms - br.last_vehicle_publish_ms) < 100.0 {
            return None;
        }
        br.last_vehicle_publish_ms = now_ms;
        Some((br.active_tile_id.clone(), br.floating_origin.anchor_enu))
    });
    let Some((active_tile, floating_origin_enu)) = should_emit else {
        return;
    };
    let payload = rig.telemetry_snapshot(active_tile.as_deref(), floating_origin_enu);
    if let Some(win) = web_sys::window() {
        if let Ok(parsed) = js_sys::JSON::parse(&payload.to_string()) {
            let _ = js_sys::Reflect::set(&win, &"__webizenVehicleState".into(), &parsed);
        }
    }
}

pub(super) fn install_drive_region(state: &Shared, region: Rc<super::drive_region::DriveRegion>) {
    // Harvest solid placed structures/trees/boulders from `scene.assets` so vehicles in
    // GIS `DriveRegion` places collide realistically instead of ghosting through props (`ANIM-07`).
    let scene_obstacles: Vec<CircleObstacle> = state
        .try_borrow()
        .map(|w| {
            let mut extra = Vec::new();
            for asset in &w.scene.assets {
                let id_l = asset.id.to_ascii_lowercase();
                if id_l.contains("terrain")
                    || id_l.contains("road")
                    || id_l.contains("grass")
                    || id_l.contains("herb")
                    || id_l.contains("fern")
                    || id_l.contains("explorer")
                    || id_l.contains("passat")
                    || id_l.contains("jayco")
                    || id_l.contains("wheel")
                {
                    continue;
                }
                let radius = if id_l.contains("building")
                    || id_l.contains("shed")
                    || id_l.contains("shelter")
                    || id_l.contains("cabin")
                    || id_l.contains("pavilion")
                {
                    2.4
                } else if id_l.contains("tent")
                    || id_l.contains("table")
                    || id_l.contains("boulder")
                    || id_l.contains("eucalyptus")
                    || id_l.contains("casuarina")
                {
                    0.85
                } else {
                    continue;
                };
                for p in asset.placements.iter().take(64) {
                    if !super::instances::is_stowed_scale(p.scale) {
                        extra.push(CircleObstacle {
                            x: p.translation[0],
                            z: p.translation[2],
                            radius,
                            label: "drive-region-prop",
                        });
                    }
                }
            }
            extra
        })
        .unwrap_or_default();

    let rig = PLAY_BRIDGE.with(|bridge| {
        let mut bridge = bridge.borrow_mut();
        bridge.vehicle = region.spawn();
        bridge.vehicle.active = false; // Start focused on the human character on foot, not inside the car
        ensure_parked_trailer_clearance(&mut bridge.vehicle);
        bridge.last_scene_asset_count = 0;
        bridge.last_camp_deployed = bridge.vehicle.camp_deployed;
        bridge.camp_deploy_t = if bridge.vehicle.camp_deployed { 1.0 } else { 0.0 };
        let rig = bridge.vehicle.clone();
        bridge.vehicle_camera.snap_to_rig(&rig);
        bridge.drive_region = Some(region);
        let mut obs = default_corridor_obstacles();
        obs.extend(scene_obstacles);
        bridge.vehicle_obstacles = obs;
        rig
    });
    {
        let mut w = state.borrow_mut();
        // Position the playable Male/Female Explorer right beside the driver-side door of the parked Passat
        // in 3rd-person WalkExplore mode so the human character is the primary interactive focus on boot!
        let right_x = rig.yaw.cos();
        let right_z = -rig.yaw.sin();
        let start_x = rig.x + right_x * 2.15;
        let start_z = rig.z + right_z * 2.15;
        let start_y = drive_region_terrain_at(start_x, start_z)
            .map(|(h, ..)| h)
            .unwrap_or(rig.y);
        let _ = apply_vehicle_scene_placements(&mut w, &rig);
        super::locomotion::place_walker_at(
            &mut w,
            start_x,
            start_y,
            start_z,
            rig.yaw as f32,
            true,
        );
        let _ = apply_player_explorer_placement(&mut w, &rig, 0.0);
        let _ = apply_wildlife_scene_placements(&mut w, &rig, 0.0);
        flush_resident_instances(&mut w);
        text(
            "native-world-status",
            "On foot as Explorer. WASD walk, Shift run, E interact, Q wave, V 1st/3rd person — press F or click Car to drive.",
        );
    }
    publish_vehicle_state(&rig);
}

fn quat_rotate(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let tx = 2.0 * (q[1] * v[2] - q[2] * v[1]);
    let ty = 2.0 * (q[2] * v[0] - q[0] * v[2]);
    let tz = 2.0 * (q[0] * v[1] - q[1] * v[0]);
    [
        v[0] + q[3] * tx + (q[1] * tz - q[2] * ty),
        v[1] + q[3] * ty + (q[2] * tx - q[0] * tz),
        v[2] + q[3] * tz + (q[0] * ty - q[1] * tx),
    ]
}

fn baked_mesh_placement_3d(
    baked_origin: [f64; 3],
    baked_yaw_rad: f64,
    target_pos: [f64; 3],
    target_yaw_rad: f64,
    pitch_rad: f64,
    roll_rad: f64,
    scale: [f64; 3],
) -> ([f64; 3], [f64; 4], [f64; 3]) {
    // 1. Straighten baked mesh (-baked_yaw) -> local +Z forward, +X left
    // 2. Apply terrain pitch & roll in local vehicle frame
    // 3. Rotate to world heading (target_yaw + PI aligns +Z to forward_xz = (-sin, -cos))
    let q_unbake = [0.0, (-baked_yaw_rad * 0.5).sin(), 0.0, (-baked_yaw_rad * 0.5).cos()];
    let q_tilt = quat_yaw_pitch_roll(target_yaw_rad + std::f64::consts::PI, pitch_rad, roll_rad);
    let q_raw = quat_mul(q_tilt, q_unbake);
    let n = (q_raw[0] * q_raw[0] + q_raw[1] * q_raw[1] + q_raw[2] * q_raw[2] + q_raw[3] * q_raw[3]).sqrt();
    let q = if n > 1e-12 {
        [q_raw[0] / n, q_raw[1] / n, q_raw[2] / n, q_raw[3] / n]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    };
    let scaled_origin = [
        baked_origin[0] * scale[0],
        baked_origin[1] * scale[1],
        baked_origin[2] * scale[2],
    ];
    let rot_origin = quat_rotate(q, scaled_origin);
    let translation = [
        target_pos[0] - rot_origin[0],
        target_pos[1] - rot_origin[1],
        target_pos[2] - rot_origin[2],
    ];
    (translation, q, scale)
}

pub(super) fn live_ground_at(
    x: f64,
    z: f64,
    region: Option<&super::drive_region::DriveRegion>,
) -> f64 {
    if let Some(r) = region {
        let h = super::sample_active_terrain_height(x, z).unwrap_or_else(|| r.height(x, z));
        return super::locomotion::safe_walk_ground_height(x, z, h);
    }
    // Primary Cotter catchment 4-stratum `PlenumWorld` `.m64` + `1834..2050` road-cut rewind (`WP-39`).
    if let Some(s) = super::plenum_world::sample_live_plenum_ground(x, z) {
        return super::locomotion::safe_walk_ground_height(x, z, s.effective_elevation_m);
    }
    let fallback_h = if let Some(h) = super::sample_active_terrain_height(x, z) {
        h
    } else if x.abs() <= 300.0 && z.abs() <= 300.0 {
        super::locomotion::catchment_height_at(x, z)
    } else {
        corridor_height_at(x, z)
    };
    let s = super::plenum_world::sample_live_plenum_with_fallback(x, z, fallback_h);
    super::locomotion::safe_walk_ground_height(x, z, s.effective_elevation_m)
}

fn sample_footprint_plane(
    cx: f64,
    cz: f64,
    yaw_rad: f64,
    half_wheelbase: f64,
    half_track: f64,
    fallback_y: f64,
    region: Option<&super::drive_region::DriveRegion>,
) -> (f64, f64, f64) {
    let height = |x: f64, z: f64| -> f64 {
        if let Some(r) = region {
            r.height(x, z)
        } else {
            live_ground_at(x, z, None)
        }
    };
    let (avg_y, pitch, roll) = super::locomotion::sample_contact_plane(
        cx,
        cz,
        yaw_rad,
        half_wheelbase,
        half_track,
        height,
    );
    if avg_y.is_finite() {
        (avg_y, pitch, roll)
    } else {
        (fallback_y, 0.0, 0.0)
    }
}

fn quat_mul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

fn quat_yaw_pitch_roll(yaw: f64, pitch: f64, roll: f64) -> [f64; 4] {
    let qy = [0.0, (yaw * 0.5).sin(), 0.0, (yaw * 0.5).cos()];
    let qp = [(pitch * 0.5).sin(), 0.0, 0.0, (pitch * 0.5).cos()];
    let qr = [0.0, 0.0, (roll * 0.5).sin(), (roll * 0.5).cos()];
    let q = quat_mul(quat_mul(qy, qp), qr);
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if n > 1e-12 {
        [q[0] / n, q[1] / n, q[2] / n, q[3] / n]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

fn avoid_vehicle_xz(x: f64, z: f64, rig: &VehicleRig, min_clear_m: f64) -> (f64, f64) {
    let mut ox = x;
    let mut oz = z;
    for &(vx, vz) in &[(rig.x, rig.z), (rig.trailer.x, rig.trailer.z)] {
        let dx = ox - vx;
        let dz = oz - vz;
        let dist_sq = dx * dx + dz * dz;
        if dist_sq < min_clear_m * min_clear_m {
            let dist = dist_sq.sqrt().max(0.01);
            let push = min_clear_m - dist;
            ox += (dx / dist) * push;
            oz += (dz / dist) * push;
        }
    }
    (ox, oz)
}

fn push_outside_circle(ox: &mut f64, oz: &mut f64, cx: f64, cz: f64, min_dist: f64) {
    let dx = *ox - cx;
    let dz = *oz - cz;
    let dist_sq = dx * dx + dz * dz;
    if dist_sq < min_dist * min_dist {
        let (nx, nz, dist) = if dist_sq > 1e-8 {
            let d = dist_sq.sqrt();
            (dx / d, dz / d, d)
        } else {
            (1.0, 0.0, 0.0)
        };
        let push = min_dist - dist;
        *ox += nx * push;
        *oz += nz * push;
    }
}

fn push_outside_obb(
    ox: &mut f64,
    oz: &mut f64,
    cx: f64,
    cz: f64,
    yaw: f64,
    half_w: f64,
    half_l: f64,
    radius: f64,
) {
    let fwd_x = -yaw.sin();
    let fwd_z = -yaw.cos();
    let right_x = yaw.cos();
    let right_z = -yaw.sin();
    let dx = *ox - cx;
    let dz = *oz - cz;
    let local_r = dx * right_x + dz * right_z;
    let local_f = dx * fwd_x + dz * fwd_z;
    let ex = half_w + radius;
    let ez = half_l + radius;
    if local_r.abs() < ex && local_f.abs() < ez {
        let pen_r = ex - local_r.abs();
        let pen_f = ez - local_f.abs();
        if pen_r <= pen_f {
            let nr = if local_r >= 0.0 { ex } else { -ex };
            *ox = cx + right_x * nr + fwd_x * local_f;
            *oz = cz + right_z * nr + fwd_z * local_f;
        } else {
            let nf = if local_f >= 0.0 { ez } else { -ez };
            *ox = cx + right_x * local_r + fwd_x * nf;
            *oz = cz + right_z * local_r + fwd_z * nf;
        }
    }
}

fn clamp_outside_camp_obstacles_with_rig(
    x: f64,
    z: f64,
    radius: f64,
    rig: &VehicleRig,
    include_car: bool,
    include_trailer: bool,
    is_field_studio: bool,
) -> (f64, f64) {
    let mut ox = x;
    let mut oz = z;
    if is_field_studio {
        // Field Studio camp desk/chair and deployed solar arrays (2D solid footprints).
        const CAMP_PROPS: [(f64, f64, f64); 4] = [
            (-19.35, 27.12, 1.15), // Field Studio camp desk & chair
            (-17.40, 32.70, 1.45), // Solar array two
            (-22.50, 33.10, 1.55), // Solar array three A
            (-19.80, 33.10, 1.55), // Solar array three B
        ];
        for &(cx, cz, cr) in &CAMP_PROPS {
            push_outside_circle(&mut ox, &mut oz, cx, cz, cr + radius);
        }
    }
    if include_trailer && rig.trailer_present {
        push_outside_obb(
            &mut ox,
            &mut oz,
            rig.trailer.x,
            rig.trailer.z,
            rig.trailer.yaw,
            1.15,
            2.15,
            radius,
        );
    }
    if include_car {
        push_outside_obb(
            &mut ox,
            &mut oz,
            rig.x,
            rig.z,
            rig.yaw,
            0.96,
            2.40,
            radius,
        );
    }
    (ox, oz)
}

#[allow(dead_code)]
fn clamp_outside_camp_obstacles(x: f64, z: f64, radius: f64) -> (f64, f64) {
    PLAY_BRIDGE.with(|b| {
        let Ok(br) = b.try_borrow() else {
            return (x, z);
        };
        clamp_outside_camp_obstacles_with_rig(
            x,
            z,
            radius,
            &br.vehicle,
            !br.vehicle.active,
            !br.vehicle.active || !br.vehicle.trailer.hitch_attached,
            br.drive_region.is_none(),
        )
    })
}

fn parse_weather_regime(raw: &str) -> Option<super::celestial_sky::WeatherRegime> {
    use super::celestial_sky::WeatherRegime;
    match raw.trim().to_ascii_lowercase().as_str() {
        "clear" | "clear-cirrus" | "clear_cirrus" | "clearcirrus" | "cirrus" | "sunny" => {
            Some(WeatherRegime::ClearCirrus)
        }
        "cumulus" | "fair" | "fair-cumulus" | "fair_cumulus" | "faircumulus" => {
            Some(WeatherRegime::FairCumulus)
        }
        "overcast" | "stratus" | "overcast-stratus" | "overcast_stratus" | "overcaststratus"
        | "cloudy" => Some(WeatherRegime::OvercastStratus),
        "rain" | "squall" | "squall-rain" | "squall_rain" | "squallrain" | "rain-squall"
        | "rain_squall" => Some(WeatherRegime::SquallRain),
        "thunderstorm" | "storm" | "lightning" | "supercell" => Some(WeatherRegime::Thunderstorm),
        _ => None,
    }
}

fn weather_regime_sky_params(
    regime: super::celestial_sky::WeatherRegime,
) -> (u32, [f64; 4], f32) {
    use super::celestial_sky::WeatherRegime;
    match regime {
        WeatherRegime::ClearCirrus => (0, [0.38, 0.62, 0.88, 1.0], 0.10),
        WeatherRegime::FairCumulus => (1, [0.42, 0.60, 0.80, 1.0], 0.00),
        WeatherRegime::OvercastStratus => (2, [0.44, 0.49, 0.54, 1.0], -0.22),
        WeatherRegime::SquallRain => (3, [0.28, 0.34, 0.40, 1.0], -0.42),
        WeatherRegime::Thunderstorm => (3, [0.18, 0.22, 0.29, 1.0], -0.58),
    }
}

#[derive(Clone, Copy, Debug)]
struct EraVehicleSpec {
    canonical_id: &'static str,
    asset_id: Option<&'static str>,
    asset_url: Option<&'static str>,
    toast_label: &'static str,
    kerb_mass_kg: f64,
    top_speed_kmh: f64,
    accel_mps2: f64,
    brake_mps2: f64,
    max_steer_deg: f64,
    length_m: f64,
    wheelbase_m: f64,
    drivetrain: super::vehicle::Drivetrain,
}

impl EraVehicleSpec {
    fn to_descriptor(&self) -> VehicleDescriptor {
        let mut desc = VehicleDescriptor::default_passat_b7_jayco();
        desc.id = self.canonical_id.to_string();
        desc.title = self.toast_label.to_string();
        desc.tow_vehicle.asset_10d_url = self.asset_url.map(str::to_string);
        desc.tow_vehicle.kerb_mass_kg = self.kerb_mass_kg;
        desc.tow_vehicle.top_speed_kmh = self.top_speed_kmh;
        desc.tow_vehicle.accel_mps2 = self.accel_mps2;
        desc.tow_vehicle.brake_mps2 = self.brake_mps2;
        desc.tow_vehicle.max_steer_deg = self.max_steer_deg;
        desc.tow_vehicle.length_m = self.length_m;
        desc.tow_vehicle.wheelbase_m = self.wheelbase_m;
        desc.tow_vehicle.drivetrain = self.drivetrain;
        desc
    }
}

fn resolve_era_vehicle_spec(raw: &str) -> Option<EraVehicleSpec> {
    use super::vehicle::Drivetrain;
    match raw.trim().to_ascii_lowercase().as_str() {
        "peugeot-306-cabriolet-red" | "peugeot-306-cabriolet" | "peugeot" => Some(EraVehicleSpec {
            canonical_id: "peugeot-306-cabriolet-red",
            asset_id: Some("era-vehicle-peugeot-306-cabriolet-red"),
            asset_url: Some(
                "/poiesis/peugeot-306-cabriolet-red/dist/peugeot-306-cabriolet-red-pbr.10d",
            ),
            toast_label: "1998 Peugeot 306 Cabriolet (FWD)",
            kerb_mass_kg: 1215.0,
            top_speed_kmh: 138.0,
            accel_mps2: 3.9,
            brake_mps2: 9.2,
            max_steer_deg: 36.0,
            length_m: 4.18,
            wheelbase_m: 2.58,
            drivetrain: Drivetrain::Fwd,
        }),
        "subaru-liberty-wagon-1996-white" | "subaru-liberty-1996" | "subaru" => {
            Some(EraVehicleSpec {
                canonical_id: "subaru-liberty-wagon-1996-white",
                asset_id: Some("era-vehicle-subaru-liberty-wagon-1996-white"),
                asset_url: Some(
                    "/poiesis/subaru-liberty-wagon-1996-white/dist/subaru-liberty-wagon-1996-white-pbr.10d",
                ),
                toast_label: "1996 Subaru Liberty Wagon (AWD)",
                kerb_mass_kg: 1365.0,
                top_speed_kmh: 132.0,
                accel_mps2: 3.6,
                brake_mps2: 8.8,
                max_steer_deg: 34.0,
                length_m: 4.67,
                wheelbase_m: 2.63,
                drivetrain: Drivetrain::Awd,
            })
        }
        "volvo-xc70-2006-grey" | "volvo-xc70-2006" | "volvo" => Some(EraVehicleSpec {
            canonical_id: "volvo-xc70-2006-grey",
            asset_id: Some("era-vehicle-volvo-xc70-2006-grey"),
            asset_url: Some(
                "/poiesis/volvo-xc70-2006-grey/dist/volvo-xc70-2006-grey-pbr.10d",
            ),
            toast_label: "2006 Volvo XC70 (AWD)",
            kerb_mass_kg: 1715.0,
            top_speed_kmh: 130.0,
            accel_mps2: 3.2,
            brake_mps2: 8.4,
            max_steer_deg: 31.5,
            length_m: 4.73,
            wheelbase_m: 2.76,
            drivetrain: Drivetrain::Awd,
        }),
        "audi-a4-avant-2009-silver" | "audi-a4-avant-2009" | "audi" => Some(EraVehicleSpec {
            canonical_id: "audi-a4-avant-2009-silver",
            asset_id: Some("era-vehicle-audi-a4-avant-2009-silver"),
            asset_url: Some(
                "/poiesis/audi-a4-avant-2009-silver/dist/audi-a4-avant-2009-silver-pbr.10d",
            ),
            toast_label: "2009 Audi A4 Avant (Quattro AWD)",
            kerb_mass_kg: 1580.0,
            top_speed_kmh: 140.0,
            accel_mps2: 4.2,
            brake_mps2: 9.5,
            max_steer_deg: 33.0,
            length_m: 4.70,
            wheelbase_m: 2.81,
            drivetrain: Drivetrain::Awd,
        }),
        "vw-transporter-van" | "van" | "vw-transporter" | "transporter" | "touring-campervan" => {
            Some(EraVehicleSpec {
                canonical_id: "vw-transporter-van",
                asset_id: Some("era-vehicle-vw-transporter-van"),
                asset_url: Some(
                    "/poiesis/touring-campervan/dist/touring-campervan-pbr.10d",
                ),
                toast_label: "VW Transporter Touring Van (RWD)",
                kerb_mass_kg: 2180.0,
                top_speed_kmh: 118.0,
                accel_mps2: 2.5,
                brake_mps2: 7.6,
                max_steer_deg: 30.0,
                length_m: 4.90,
                wheelbase_m: 3.00,
                drivetrain: Drivetrain::Rwd,
            })
        }
        "passat-b7-jayco" | "passat-b7" | "car-passat-b7" | "passat" | "default" => {
            Some(EraVehicleSpec {
                canonical_id: "passat-b7-jayco",
                asset_id: None,
                asset_url: None,
                toast_label: "VW Passat B7 Wagon (FWD)",
                kerb_mass_kg: 1620.0,
                top_speed_kmh: 135.0,
                accel_mps2: 3.4,
                brake_mps2: 8.5,
                max_steer_deg: 32.0,
                length_m: 4.77,
                wheelbase_m: 2.71,
                drivetrain: Drivetrain::Fwd,
            })
        }
        _ => None,
    }
}

fn resolve_place_coords(raw: &str) -> Option<(f64, f64, f64, &'static str)> {
    match raw.trim().trim_start_matches('#').to_ascii_lowercase().as_str() {
        "cotter-field-studio" | "field-studio" | "campsite" | "campsite-clearing" | "forest"
        | "forestcampsite" | "forest-campsite" => Some((
            CAMPSITE_SPAWN_X,
            CAMPSITE_SPAWN_Z,
            CAMPSITE_SPAWN_YAW_RAD,
            "Field Studio",
        )),
        "road" | "corridor" | "roadcorridor" | "road-corridor" | "riparian-creek"
        | "creek-crossing" => Some((16.8, 18.3, 0.45, "Riparian Creek Crossing")),
        "community" | "community-grounds" | "town" | "townoutskirtscommunitygrounds" | "cotter"
        | "cotter-bend" | "cotter-bend-picnic" | "cotter-campground"
        | "cotter-bend-campground" => Some((52.0, 148.0, -0.85, "Cotter & Community Grounds")),
        "talbingo-jounama" | "talbingo" | "jounama" | "jounama-pondage" => {
            Some((18.5, 22.0, 0.72, "Talbingo / Jounama Pondage"))
        }
        "star-taxi-pad" | "field-studio/star-taxi-pad" => {
            Some((-18.0, 28.6, std::f64::consts::PI, "Star Taxi Pad"))
        }
        _ => None,
    }
}

fn is_community_grounds_place(slug: &str) -> bool {
    matches!(
        slug.trim().trim_start_matches('#').to_ascii_lowercase().as_str(),
        "community"
            | "community-grounds"
            | "town"
            | "townoutskirtscommunitygrounds"
            | "cotter"
            | "cotter-bend"
            | "cotter-bend-picnic"
            | "cotter-campground"
            | "cotter-bend-campground"
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn request_community_grounds_stream(_state: &Shared, _cx: f64, _cz: f64) {}

#[cfg(target_arch = "wasm32")]
fn request_community_grounds_stream(state: &Shared, cx: f64, cz: f64) {
    let already_streamed = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        if br.community_grounds_streamed {
            true
        } else {
            br.community_grounds_streamed = true;
            false
        }
    });
    if already_streamed {
        return;
    }

    let s = state.clone();
    let dw = PLAY_BRIDGE.with(|b| b.borrow().dynamic_world.clone());
    wasm_bindgen_futures::spawn_local(async move {
        for _ in 0..24 {
            let has_terrain = s
                .try_borrow()
                .map(|w| super::stream::upload_has_catchment_terrain(&w.upload))
                .unwrap_or(false);
            if has_terrain {
                break;
            }
            super::stream::sleep_ms(250).await;
        }

        let region = PLAY_BRIDGE.with(|b| b.borrow().drive_region.clone());
        let mk_placement = |id: String, dx: f64, dz: f64, yaw: f64, sc: f64| {
            let px = cx + dx;
            let pz = cz + dz;
            let py = live_ground_at(px, pz, region.as_deref());
            super::instances::Placement {
                id,
                translation: [px, py, pz],
                rotation: quat_yaw_pitch_roll(yaw, 0.0, 0.0),
                scale: [sc, sc, sc],
            }
        };

        let assets: Vec<Asset> = vec![
            // 2 Galvanised Skillion BBQ Shelters flanking the campground clearing
            Asset {
                id: "cotter-cg-bbq-shelter".into(),
                url: "/poiesis/cotter-camp-bbq-shelter/dist/cotter-camp-bbq-shelter-pbr.10d".into(),
                colour: [1.0, 1.0, 1.0, 1.0],
                sha256: String::new(),
                placements: vec![
                    mk_placement("cotter-cg-bbq-shelter-west".into(), -6.5, -4.0, 0.35, 1.0),
                    mk_placement("cotter-cg-bbq-shelter-east".into(), 7.5, -7.5, -0.55, 1.0),
                ],
            },
            // Pre-January Grey/Orange Dome Tent pitched right beside the main BBQ shelter
            Asset {
                id: "cotter-cg-dome-tent".into(),
                url: "/poiesis/cotter-dome-field-tent/dist/cotter-dome-field-tent-pbr.10d".into(),
                colour: [1.0, 1.0, 1.0, 1.0],
                sha256: String::new(),
                placements: vec![mk_placement(
                    "cotter-cg-dome-tent-main".into(),
                    -2.2,
                    -6.2,
                    0.65,
                    1.0,
                )],
            },
            // River Access Timber Steps & Bollard descending toward the creek/river
            Asset {
                id: "cotter-cg-river-steps".into(),
                url: "/poiesis/cotter-road-corridor/dist/variants/cotter-river-access-steps-43936e0e3983.10d"
                    .into(),
                colour: [1.0, 1.0, 1.0, 1.0],
                sha256: String::new(),
                placements: vec![mk_placement(
                    "cotter-cg-river-steps-main".into(),
                    4.0,
                    6.5,
                    2.35,
                    1.0,
                )],
            },
            // Weathered Dark Granite Border Boulders ringing the campground loop
            Asset {
                id: "cotter-cg-granite-boulder".into(),
                url: "/intenteco/cotter-river-riparian-substrate/dist/variants/cotter-dark-granite-boulder-84e4eaca87ae.10d"
                    .into(),
                colour: [1.0, 1.0, 1.0, 1.0],
                sha256: String::new(),
                placements: vec![
                    mk_placement("cotter-cg-boulder-01".into(), -11.0, -1.5, 0.4, 1.05),
                    mk_placement("cotter-cg-boulder-02".into(), -8.5, -10.5, 1.7, 0.92),
                    mk_placement("cotter-cg-boulder-03".into(), 1.5, -12.0, 2.8, 1.12),
                    mk_placement("cotter-cg-boulder-04".into(), 11.5, -4.0, 4.1, 0.96),
                    mk_placement("cotter-cg-boulder-05".into(), 10.0, 4.5, 5.2, 1.08),
                    mk_placement("cotter-cg-boulder-06".into(), -9.5, 7.0, 0.9, 0.88),
                ],
            },
            // River She-oaks (Casuarina cunninghamiana) framing the riverside
            Asset {
                id: "cotter-cg-she-oak".into(),
                url: "/intenteco/casuarina-cunninghamiana/dist/casuarina-cunninghamiana-pbr.10d"
                    .into(),
                colour: [1.0, 1.0, 1.0, 1.0],
                sha256: String::new(),
                placements: vec![
                    mk_placement("cotter-cg-she-oak-01".into(), 10.5, 9.5, 0.25, 1.0),
                    mk_placement("cotter-cg-she-oak-02".into(), 1.5, 12.5, 1.9, 1.1),
                    mk_placement("cotter-cg-she-oak-03".into(), -7.5, 11.0, 3.4, 0.95),
                    mk_placement("cotter-cg-she-oak-04".into(), 14.0, 2.0, 4.8, 1.05),
                ],
            },
            // Pacific Black Ducks (Anas superciliosa) on the water edge
            Asset {
                id: "cotter-cg-pacific-black-duck".into(),
                url: "/intenteco/anas-superciliosa/dist/anas-superciliosa-pbr.10d".into(),
                colour: [1.0, 1.0, 1.0, 1.0],
                sha256: String::new(),
                placements: vec![
                    mk_placement("cotter-cg-duck-01".into(), 5.8, 10.2, 0.8, 1.0),
                    mk_placement("cotter-cg-duck-02".into(), 7.2, 11.4, -1.2, 0.95),
                    mk_placement("cotter-cg-duck-03".into(), 3.4, 11.0, 2.1, 1.0),
                ],
            },
        ];

        for asset in assets {
            let _ = super::dynamic_world::fetch_and_mount_dynamic_mesh(
                "community-grounds",
                asset,
                0,
                &s,
                &dw,
            )
            .await;
            super::stream::sleep_ms(8).await;
        }
        if let Ok(mut w) = s.try_borrow_mut() {
            flush_resident_instances(&mut w);
            publish_ewm_state(&mut w);
        }
    });
}

/// Compute a safe viewing/landing point ~3.5 m back along the approach vector from a visited
/// species or camp object, clamped outside camp obstacles and raised above water level + 0.35 m.
fn compute_safe_visit_landing<G, C>(
    target_x: f64,
    target_z: f64,
    from_x: f64,
    from_z: f64,
    ground_at: G,
    clamp_obstacles: C,
) -> (f64, f64, f64, f64)
where
    G: Fn(f64, f64) -> f64,
    C: Fn(f64, f64, f64) -> (f64, f64),
{
    const VISIT_OFFSET_M: f64 = 3.5;
    const OBSTACLE_CLEARANCE_M: f64 = 0.55;
    let min_dry_y = super::vehicle::CATCHMENT_WATER_LEVEL_M + 0.35;

    let dx = from_x - target_x;
    let dz = from_z - target_z;
    let dist = dx.hypot(dz);
    let (nx, nz) = if dist > 0.25 {
        (dx / dist, dz / dist)
    } else {
        (0.0, 1.0)
    };

    let (mut best_x, mut best_z) = clamp_obstacles(
        target_x + nx * VISIT_OFFSET_M,
        target_z + nz * VISIT_OFFSET_M,
        OBSTACLE_CLEARANCE_M,
    );
    let mut best_ground = ground_at(best_x, best_z);

    // If the approach side falls over water, probe surrounding bearings at 3.5 m for a dry bank.
    if best_ground < min_dry_y {
        let bearings: [(f64, f64); 8] = [
            (0.0, 1.0),
            (1.0, 0.0),
            (0.0, -1.0),
            (-1.0, 0.0),
            (0.7071, 0.7071),
            (-0.7071, 0.7071),
            (0.7071, -0.7071),
            (-0.7071, -0.7071),
        ];
        for (bx, bz) in bearings {
            let (cx, cz) = clamp_obstacles(
                target_x + bx * VISIT_OFFSET_M,
                target_z + bz * VISIT_OFFSET_M,
                OBSTACLE_CLEARANCE_M,
            );
            let gy = ground_at(cx, cz);
            if gy > best_ground {
                best_x = cx;
                best_z = cz;
                best_ground = gy;
            }
        }
    }

    let safe_y = best_ground.max(min_dry_y);
    let facing_yaw = (best_x - target_x).atan2(best_z - target_z);
    (best_x, safe_y, best_z, facing_yaw)
}

#[cfg(not(target_arch = "wasm32"))]
fn request_era_vehicle_stream(_state: &Shared, _asset_id: String, _asset_url: String) {}

#[cfg(target_arch = "wasm32")]
fn request_era_vehicle_stream(state: &Shared, asset_id: String, asset_url: String) {
    let already_mounted = state
        .try_borrow()
        .ok()
        .map(|w| {
            let has_scene_asset = w.scene.assets.iter().any(|a| a.id == asset_id);
            if w.resident_js_assets.is_some() {
                has_scene_asset && super::dynamic_world::resident_has_id(&w, &asset_id)
            } else {
                has_scene_asset
            }
        })
        .unwrap_or(false);
    if already_mounted {
        let rig = PLAY_BRIDGE.with(|b| b.borrow().vehicle.clone());
        if let Ok(mut w) = state.try_borrow_mut() {
            sync_vehicle_scene_placements(&mut w, &rig);
        }
        return;
    }
    let inflight = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        if br.era_vehicle_stream_inflight.contains(&asset_id) {
            true
        } else {
            br.era_vehicle_stream_inflight.insert(asset_id.clone());
            false
        }
    });
    if inflight {
        return;
    }
    let asset = Asset {
        id: asset_id.clone(),
        url: asset_url,
        colour: [1.0, 1.0, 1.0, 1.0],
        sha256: String::new(),
        placements: vec![super::instances::Placement {
            id: format!("live-{asset_id}"),
            translation: [0.0, -500.0, 0.0],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [0.01, 0.01, 0.01],
        }],
    };
    let s = state.clone();
    let dw = PLAY_BRIDGE.with(|b| b.borrow().dynamic_world.clone());
    wasm_bindgen_futures::spawn_local(async move {
        let _ = super::dynamic_world::fetch_and_mount_dynamic_mesh(
            "era-vehicle-swap",
            asset,
            0,
            &s,
            &dw,
        )
        .await;
        let rig = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            br.era_vehicle_stream_inflight.remove(&asset_id);
            br.vehicle.clone()
        });
        if let Ok(mut w) = s.try_borrow_mut() {
            sync_vehicle_scene_placements(&mut w, &rig);
        }
    });
}

fn relocate_to_place(
    state: &Shared,
    x: f64,
    z: f64,
    yaw: f64,
    label: &str,
    place_slug: Option<&str>,
    teleport_vehicle: bool,
) {
    let min_dry_y = super::vehicle::CATCHMENT_WATER_LEVEL_M + 0.35;
    let (rig, safe_y) = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        let region = br.drive_region.clone();
        let gy = if let Some(region) = region {
            let h = region.height(x, z).max(min_dry_y);
            if teleport_vehicle || br.vehicle.active {
                br.vehicle.teleport_to(x, z, yaw, |px, pz| region.height(px, pz));
            }
            h
        } else {
            let h = live_ground_at(x, z, None).max(min_dry_y);
            if teleport_vehicle || br.vehicle.active {
                br.vehicle
                    .teleport_to(x, z, yaw, |px, pz| live_ground_at(px, pz, None));
            }
            h
        };
        if let Some(slug) = place_slug {
            br.telemetry.active_place = slug.to_string();
        }
        let rig = br.vehicle.clone();
        br.vehicle_camera.snap_to_rig(&rig);
        (rig, gy)
    });
    let is_community_grounds = place_slug.map(is_community_grounds_place).unwrap_or(false);
    if is_community_grounds {
        request_community_grounds_stream(state, x, z);
    }
    if let Ok(mut w) = state.try_borrow_mut() {
        let (safe_wx, safe_wz) = clamp_outside_camp_obstacles(x + 2.0, z + 1.5, 0.55);
        let region = PLAY_BRIDGE.with(|b| b.borrow().drive_region.clone());
        let safe_wy = live_ground_at(safe_wx, safe_wz, region.as_deref()).max(min_dry_y);
        if rig.active {
            apply_vehicle_scene_placements(&mut w, &rig);
            apply_vehicle_camera(&mut w, &rig);
        } else if current_mode() == MovementMode::WalkExplore {
            super::locomotion::place_walker_at(
                &mut w,
                safe_wx,
                safe_wy,
                safe_wz,
                yaw as f32,
                true,
            );
            apply_vehicle_scene_placements(&mut w, &rig);
        } else if is_community_grounds {
            // Aim cleanly across the Cotter Campground BBQ shelter, dome tent, granite boulders & river steps
            w.camera.target = [(x - 1.5) as f32, (safe_y + 1.8) as f32, (z - 2.5) as f32];
            w.camera.yaw = 0.55;
            w.camera.pitch = 0.24;
            w.camera.zoom = 16.5;
            w.goal = w.camera.clone();
            let _ = set_camera(&mut w);
            apply_vehicle_scene_placements(&mut w, &rig);
        } else {
            w.camera.target = [x as f32, (safe_y + 1.5) as f32, z as f32];
            w.goal.target = w.camera.target;
            let _ = set_camera(&mut w);
            apply_vehicle_scene_placements(&mut w, &rig);
        }
        let anim_s = PLAY_BRIDGE.with(|b| b.borrow().wildlife_clock_s);
        let _ = apply_player_explorer_placement(&mut w, &rig, anim_s);
        flush_resident_instances(&mut w);
        publish_ewm_state(&mut w);
    }
    publish_vehicle_state(&rig);
    if is_community_grounds {
        text(
            "native-world-status",
            "Cotter Campground & Community Grounds (-35.3250°, 148.9516°) — BBQ shelter, dome tent & river access streaming",
        );
    } else {
        text("native-world-status", &format!("Arrived at {label}."));
    }
}

fn apply_vehicle_scene_placements(w: &mut World, rig: &VehicleRig) -> bool {
    let has_jayco_scene = w
        .scene
        .assets
        .iter()
        .any(|a| a.id == "jayco-1980s-vintage-camper");
    let has_jayco_1980s = has_jayco_scene
        && uploaded_ids(w)
            .map(|ids| ids.contains("jayco-1980s-vintage-camper"))
            .unwrap_or(false);
    let has_vehicle_assets = has_jayco_scene
        || w.scene.assets.iter().any(|a| {
            a.id.starts_with("car-passat-b7--")
                || a.id.starts_with("vintage-windup-camper--")
                || a.id.starts_with("era-vehicle-")
                || a.id.starts_with("starlink-mini--")
                || a.id.starts_with("solar-array-three--")
                || a.id.starts_with("solar-array-two--")
                || is_thruster_plume_asset_id(&a.id)
        });
    if !has_vehicle_assets || w.upload.is_null() {
        return false;
    }

    const CAR_BAKED_ORIGIN: [f64; 3] = [-25.5, 4.490922, 29.3];
    const CAR_BAKED_YAW: f64 = -0.12;
    const CAMPER_BAKED_ORIGIN: [f64; 3] = [-21.0, 4.490922, 28.0];
    const CAMPER_BAKED_YAW: f64 = 0.0;

    let (region, active_era_asset, camp_deploy_t) = PLAY_BRIDGE.with(|b| {
        let br = b.borrow();
        (
            br.drive_region.clone(),
            br.active_era_vehicle_asset_id.clone(),
            br.camp_deploy_t,
        )
    });
    let active_era_ready = active_era_asset
        .as_deref()
        .map(|id| w.scene.assets.iter().any(|a| a.id == id))
        .unwrap_or(false);
    let car_fallback_y = rig.wheels.contact_y.iter().sum::<f64>() * 0.25;
    let (car_plane_y, car_pitch, car_roll) = sample_footprint_plane(
        rig.x,
        rig.z,
        rig.yaw,
        1.36,
        0.78,
        car_fallback_y,
        region.as_deref(),
    );
    let car_ground_y = car_plane_y + 0.06;

    // Clean park offset for 1980s Vintage Jayco on dry campsite terrace (never pushed west into Cotter River).
    let (mut jayco_x, mut jayco_z) = (rig.trailer.x, rig.trailer.z);
    if !rig.trailer.hitch_attached {
        if (-34.0..=-14.0).contains(&rig.x) && (18.0..=38.0).contains(&rig.z) && jayco_x < -24.0 {
            jayco_x = -14.6;
            jayco_z = 27.6;
        } else {
            let dx = jayco_x - rig.x;
            let dz = jayco_z - rig.z;
            let dist = dx.hypot(dz);
            const MIN_PARKED_CENTER_DIST: f64 = 7.6;
            if dist < MIN_PARKED_CENTER_DIST {
                let (dir_x, dir_z) = if dist > 0.05 {
                    (dx / dist, dz / dist)
                } else {
                    (rig.yaw.sin(), rig.yaw.cos())
                };
                jayco_x = rig.x + dir_x * MIN_PARKED_CENTER_DIST;
                jayco_z = rig.z + dir_z * MIN_PARKED_CENTER_DIST;
            }
        }
    }

    let camper_fallback_y = rig.trailer.y - super::vehicle::JAYCO_WHEEL_RADIUS_M;
    let (camper_plane_y, camper_pitch, camper_roll) = sample_footprint_plane(
        jayco_x,
        jayco_z,
        rig.trailer.yaw,
        1.55,
        0.88,
        camper_fallback_y,
        region.as_deref(),
    );
    let camper_ground_y = camper_plane_y + 0.06;
    let hide_car_for_cockpit = rig.camera_mode == DriveCameraMode::CockpitDriver;
    let hide_trailer = !rig.trailer_present;
    // Retracted stabilizer jacks lift the trailer +0.04 m with a slight hitched drawbar pitch.
    let hitch_jack_lift = if rig.trailer.hitch_attached { 0.04 } else { 0.0 };
    let hitch_drawbar_pitch = if rig.trailer.hitch_attached { 0.015 } else { 0.0 };
    let camp_active = rig.camp_deployed && !rig.trailer.hitch_attached;
    let deploy_t = camp_deploy_t.clamp(0.0, 1.0);
    let in_ground_non_flight = super::locomotion::current_regime() == ScaleRegime::LocalEnu
        && !is_convertible_craft_flying()
        && !super::space_taxi::is_boarded();

    let mut changed = false;
    for asset in &mut w.scene.assets {
        if asset.id.starts_with("car-passat-b7--") {
            let (t, q, sc) = if hide_car_for_cockpit || active_era_ready {
                ([rig.x, car_ground_y - 500.0, rig.z], [0.0, 0.0, 0.0, 1.0], [0.01, 0.01, 0.01])
            } else {
                baked_mesh_placement_3d(
                    CAR_BAKED_ORIGIN,
                    CAR_BAKED_YAW,
                    [rig.x, car_ground_y, rig.z],
                    rig.yaw,
                    car_pitch,
                    car_roll,
                    [1.0, 1.0, 1.0],
                )
            };
            if asset.placements.is_empty() {
                asset.placements.push(super::instances::Placement {
                    id: format!("live-{}", asset.id),
                    translation: t,
                    rotation: q,
                    scale: sc,
                });
            } else {
                asset.placements[0].translation = t;
                asset.placements[0].rotation = q;
                asset.placements[0].scale = sc;
            }
            changed = true;
        } else if asset.id.starts_with("era-vehicle-") {
            let is_selected = active_era_ready
                && active_era_asset.as_deref() == Some(asset.id.as_str())
                && !hide_car_for_cockpit;
            let (t, q, sc) = if is_selected {
                (
                    [rig.x, car_ground_y, rig.z],
                    quat_yaw_pitch_roll(rig.yaw + std::f64::consts::PI, car_pitch, car_roll),
                    [1.0, 1.0, 1.0],
                )
            } else {
                ([rig.x, car_ground_y - 500.0, rig.z], [0.0, 0.0, 0.0, 1.0], [0.01, 0.01, 0.01])
            };
            if asset.placements.is_empty() {
                asset.placements.push(super::instances::Placement {
                    id: format!("live-{}", asset.id),
                    translation: t,
                    rotation: q,
                    scale: sc,
                });
            } else {
                asset.placements[0].translation = t;
                asset.placements[0].rotation = q;
                asset.placements[0].scale = sc;
            }
            changed = true;
        } else if asset.id == "jayco-1980s-vintage-camper" {
            let (t, q, sc) = if hide_trailer {
                (
                    [jayco_x, camper_ground_y - 500.0, jayco_z],
                    [0.0, 0.0, 0.0, 1.0],
                    [0.001, 0.001, 0.001],
                )
            } else {
                // Uniform rigid scale [1.0, 1.0, 1.0] (`WP-41`): never non-uniformly squash
                // chassis/wheel/axle geometry into ovals!
                (
                    [jayco_x, camper_ground_y + hitch_jack_lift, jayco_z],
                    quat_yaw_pitch_roll(
                        rig.trailer.yaw + std::f64::consts::PI,
                        camper_pitch + hitch_drawbar_pitch,
                        camper_roll,
                    ),
                    [1.0, 1.0, 1.0],
                )
            };
            if asset.placements.is_empty() {
                asset.placements.push(super::instances::Placement {
                    id: format!("live-{}", asset.id),
                    translation: t,
                    rotation: q,
                    scale: sc,
                });
            } else {
                asset.placements[0].translation = t;
                asset.placements[0].rotation = q;
                asset.placements[0].scale = sc;
            }
            changed = true;
        } else if asset.id.starts_with("vintage-windup-camper--") {
            let is_camp_deployed_only = matches!(
                asset.id.as_str(),
                "vintage-windup-camper--canvas"
                    | "vintage-windup-camper--screen"
                    | "vintage-windup-camper--canvas-seam"
                    | "vintage-windup-camper--screen-wire"
                    | "vintage-windup-camper--canvas-roof"
                    | "vintage-windup-camper--chrome"
                    | "vintage-windup-camper--steel"
                    | "vintage-windup-camper--step"
            );
            let is_roof = asset.id == "vintage-windup-camper--roof";
            // Deduplicate the redundant 11-part `vintage-windup-camper--*` cleanly (`WP-41`):
            // stow unconditionally whenever `jayco-1980s-vintage-camper` is in the scene or EWM is active!
            let (t, q, sc) = if has_jayco_scene
                || has_jayco_1980s
                || w.ewm.is_some()
                || hide_trailer
                || (is_camp_deployed_only && !camp_active)
            {
                (
                    [rig.trailer.x, camper_ground_y - 500.0, rig.trailer.z],
                    [0.0, 0.0, 0.0, 1.0],
                    [0.001, 0.001, 0.001],
                )
            } else {
                let y_offset = if is_roof {
                    -1.24 * (1.0 - deploy_t)
                } else {
                    0.0
                };
                baked_mesh_placement_3d(
                    CAMPER_BAKED_ORIGIN,
                    CAMPER_BAKED_YAW,
                    [
                        rig.trailer.x,
                        camper_ground_y + y_offset + hitch_jack_lift,
                        rig.trailer.z,
                    ],
                    rig.trailer.yaw,
                    camper_pitch + hitch_drawbar_pitch,
                    camper_roll,
                    [1.0, 1.0, 1.0],
                )
            };
            if asset.placements.is_empty() {
                asset.placements.push(super::instances::Placement {
                    id: format!("live-{}", asset.id),
                    translation: t,
                    rotation: q,
                    scale: sc,
                });
            } else {
                asset.placements[0].translation = t;
                asset.placements[0].rotation = q;
                asset.placements[0].scale = sc;
            }
            changed = true;
        } else if asset.id.starts_with("starlink-mini--") {
            let aid = asset.id.clone();
            // Mount Starlink Mini flush on the unpacked Jayco roof ONLY when camp is set up;
            // stow completely when packed for towing.
            let starlink_deployed = camp_active && deploy_t >= 0.85;
            let (t, q, sc) = if !starlink_deployed {
                (
                    [jayco_x, camper_ground_y - 500.0, jayco_z],
                    [0.0, 0.0, 0.0, 1.0],
                    [0.001, 0.001, 0.001],
                )
            } else {
                // Seat flush on the 1980s Vintage Jayco's unpacked 2.66 m fiberglass roof (zero float).
                baked_mesh_placement_3d(
                    CAMPER_BAKED_ORIGIN,
                    CAMPER_BAKED_YAW,
                    [jayco_x, camper_ground_y - 0.48, jayco_z],
                    rig.trailer.yaw,
                    camper_pitch,
                    camper_roll,
                    [1.0, 1.0, 1.0],
                )
            };
            changed |= upsert_single_placement(asset, &aid, t, q, sc);
        } else if asset.id.starts_with("solar-array-three--")
            || asset.id.starts_with("solar-array-two--")
        {
            let saved_homes = PLAY_BRIDGE.with(|b| {
                let mut br = b.borrow_mut();
                br.camp_gear_homes
                    .entry(asset.id.clone())
                    .or_insert_with(|| asset.placements.clone())
                    .clone()
            });
            if !camp_active {
                if asset.placements.is_empty() {
                    asset.placements.push(super::instances::Placement {
                        id: format!("stowed-{}", asset.id),
                        translation: [jayco_x, camper_ground_y - 500.0, jayco_z],
                        rotation: [0.0, 0.0, 0.0, 1.0],
                        scale: [0.01, 0.01, 0.01],
                    });
                    changed = true;
                } else {
                    for p in &mut asset.placements {
                        if (p.translation[1] - (camper_ground_y - 500.0)).abs() > 0.1
                            || p.scale != [0.01, 0.01, 0.01]
                        {
                            p.translation[1] = camper_ground_y - 500.0;
                            p.scale = [0.01, 0.01, 0.01];
                            changed = true;
                        }
                    }
                }
            } else {
                let mut target_placements = saved_homes;
                // Route physical insulated DC solar power cables along the ground from the
                // deployed solar panel array directly into the Jayco camper's battery compartment.
                if asset.id == "solar-array-three--rubber" {
                    let batt_x = jayco_x;
                    let batt_z = jayco_z;
                    let batt_y = camper_ground_y + 0.14;
                    let panel_anchors = [
                        ("solar-dc-cable-a", -22.5_f64, 33.1_f64),
                        ("solar-dc-cable-b", -19.8_f64, 33.1_f64),
                        ("solar-dc-cable-c", -17.4_f64, 32.7_f64),
                    ];
                    for (cable_id, px, pz) in panel_anchors {
                        let dx = batt_x - px;
                        let dz = batt_z - pz;
                        let len = dx.hypot(dz).max(0.25);
                        let yaw = dx.atan2(dz);
                        let mx = (px + batt_x) * 0.5;
                        let mz = (pz + batt_z) * 0.5;
                        let my = live_ground_at(mx, mz, region.as_deref()).max(batt_y - 0.10) + 0.03;
                        target_placements.push(super::instances::Placement {
                            id: cable_id.to_string(),
                            translation: [mx, my, mz],
                            rotation: quat_yaw_pitch_roll(yaw, 0.0, 0.0),
                            scale: [0.045, 0.035, len * 0.85],
                        });
                    }
                }
                if asset.placements != target_placements {
                    asset.placements = target_placements;
                    changed = true;
                }
            }
        } else if in_ground_non_flight && is_thruster_plume_asset_id(&asset.id) {
            let aid = asset.id.clone();
            changed |= upsert_single_placement(
                asset,
                &aid,
                [0.0, -500.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [0.01, 0.01, 0.01],
            );
        }
    }
    changed
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FaunaHabitatKind {
    ObligateAquatic,
    AvianOrArboreal,
    TerrestrialDry,
}

fn classify_fauna_habitat(asset_id: &str, agl_offset_m: f64) -> FaunaHabitatKind {
    let lower = asset_id.to_ascii_lowercase();
    if lower.contains("ornithorhynchus")
        || lower.contains("platypus")
        || lower.contains("maccullochella")
        || lower.contains("murray-cod")
        || lower.contains("anas-superciliosa")
        || lower.contains("black-duck")
        || lower.contains("hydromys")
        || lower.contains("rakali")
        || lower.contains("chelodina")
        || lower.contains("litoria")
    {
        return FaunaHabitatKind::ObligateAquatic;
    }
    let avian_or_arboreal_taxon = lower.contains("cacatua")
        || lower.contains("cockatoo")
        || lower.contains("aquila")
        || lower.contains("eagle")
        || lower.contains("dacelo")
        || lower.contains("kookaburra")
        || lower.contains("phascolarctos")
        || lower.contains("koala")
        || lower.contains("platycercus")
        || lower.contains("rosella")
        || lower.contains("malurus")
        || lower.contains("fairy-wren")
        || lower.contains("strepera")
        || lower.contains("currawong")
        || lower.contains("corvus")
        || lower.contains("falco")
        || lower.contains("hirundo");
    if agl_offset_m > 1.35 || (agl_offset_m > 0.30 && avian_or_arboreal_taxon) {
        return FaunaHabitatKind::AvianOrArboreal;
    }
    FaunaHabitatKind::TerrestrialDry
}

fn default_fauna_root_joint(asset_id: &str) -> String {
    let lower = asset_id.to_ascii_lowercase();
    if lower.contains("vombatus") || lower.contains("wombat") {
        "wombat_root".to_string()
    } else if lower.contains("macropus")
        || lower.contains("wallabia")
        || lower.contains("kangaroo")
        || lower.contains("wallaby")
    {
        "pelvis_root".to_string()
    } else if lower.contains("gymnorhina") || lower.contains("magpie") {
        "magpie_root".to_string()
    } else if lower.contains("ornithorhynchus") || lower.contains("platypus") {
        "platypus_root".to_string()
    } else {
        asset_id.to_string()
    }
}

/// Constrain `(x, z)` to wet river channel (`ObligateAquatic`) or dry bank (`TerrestrialDry`)
/// in the Cotter catchment (`B-07`, `B-08`, `WP-28`).
fn enforce_cotter_habitat_xz(
    mut x: f64,
    z: f64,
    home_x: f64,
    home_z: f64,
    habitat: FaunaHabitatKind,
    in_cotter_catchment: bool,
) -> f64 {
    if !in_cotter_catchment {
        return x;
    }
    let rx = super::locomotion::catchment_river_x(z);
    match habitat {
        FaunaHabitatKind::ObligateAquatic => {
            // Keep platypus, duck, and Murray cod strictly inside the wet river channel (<= 5.8 m).
            let dx = x - rx;
            if dx.abs() > 5.8 {
                x = rx + dx.signum() * 5.8;
            }
            x
        }
        FaunaHabitatKind::TerrestrialDry => {
            // Keep kangaroos, wombats, magpies, and Buddy strictly on dry banks (>= 9.2 m from river centreline).
            let dx = x - rx;
            if dx.abs() < 9.2 {
                let home_rx = super::locomotion::catchment_river_x(home_z);
                let bank_sign = if (home_x - home_rx) >= 0.0 { 1.0 } else { -1.0 };
                let sign = if dx.abs() > 0.25 { dx.signum() } else { bank_sign };
                x = rx + sign * 9.2;
            }
            x
        }
        FaunaHabitatKind::AvianOrArboreal => x,
    }
}

fn apply_wildlife_scene_placements(w: &mut World, rig: &VehicleRig, anim_s: f64) -> bool {
    if w.upload.is_null() {
        return false;
    }
    let region = PLAY_BRIDGE.with(|b| b.borrow().drive_region.clone());
    let in_cotter_catchment = region.is_none();
    let sample_ground = |x: f64, z: f64| -> f64 { live_ground_at(x, z, region.as_deref()) };

    // Capture initial home translations, rest rotations, scales, and authored AGL elevation offsets
    // (`home[1] - ground_y(home.xz)`) generically for all animated actors (`B-07`).
    let (dt_s, fleet_actors) = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        let now_ms = js_sys::Date::now();
        let frame_ms = if br.plenum.last_frame_stamp_ms > 0.0 {
            (now_ms - br.plenum.last_frame_stamp_ms).clamp(1.0, 250.0)
        } else {
            16.67
        };
        br.plenum.last_frame_stamp_ms = now_ms;
        let _delivered = br.plenum.event_bus.swap_and_drain_sorted();

        for asset in &w.scene.assets {
            let is_plenum_actor = br.plenum.actor_manifests.contains_key(&asset.id)
                || br.plenum.program_cache.get(&asset.id).is_some()
                || (!asset.placements.is_empty()
                    && !asset.id.starts_with("ambient-")
                    && (asset.url.contains("skl1") || asset.url.contains("skl2")));
            if is_plenum_actor && !br.wildlife_homes.contains_key(&asset.id) {
                let homes: Vec<([f64; 3], [f64; 4], [f64; 3], f64)> = asset
                    .placements
                    .iter()
                    .map(|p| {
                        let base_gy = live_ground_at(
                            p.translation[0],
                            p.translation[2],
                            br.drive_region.as_deref(),
                        );
                        let agl = if p.translation[1].is_finite() && base_gy.is_finite() {
                            (p.translation[1] - base_gy).max(0.0)
                        } else {
                            0.0
                        };
                        (p.translation, p.rotation, p.scale, agl)
                    })
                    .collect();
                br.wildlife_homes.insert(asset.id.clone(), homes);
            }
        }
        (frame_ms * 0.001, br.wildlife.actors.clone())
    });

    let act_snap = super::proximity_scheduler::current_activity_snapshot();
    let has_ambient_wildlife = w
        .scene
        .assets
        .iter()
        .any(|a| a.id.starts_with("ambient-"));
    let homes_map = PLAY_BRIDGE.with(|b| b.borrow().wildlife_homes.clone());
    if homes_map.is_empty() && !has_ambient_wildlife {
        return false;
    }

    let tod = super::instruments::species::current_time_of_day();
    let is_midday = matches!(tod, super::instruments::species::TimeOfDayPreset::Midday);
    let is_dusk = matches!(tod, super::instruments::species::TimeOfDayPreset::Dusk);

    let intermittent_cycle = |t: f64, period: f64, active_frac: f64, phase_off: f64| -> (bool, f64) {
        let shifted = (t + phase_off).max(0.0);
        let cycle_idx = (shifted / period).floor();
        let frac = (shifted / period) - cycle_idx;
        let active_dur = period * active_frac;
        let in_burst = frac < active_frac;
        let local_active = if in_burst { frac * period } else { active_dur };
        (in_burst, cycle_idx * active_dur + local_active)
    };

    let switch_species_clip = |portal: &mut QualiaPortal, root_name: &str, clip_name: &str| {
        let needs_switch = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let same = br
                .wildlife_clips
                .get(root_name)
                .map(|c| c == clip_name)
                .unwrap_or(false);
            if !same {
                br.wildlife_clips
                    .insert(root_name.to_string(), clip_name.to_string());
                true
            } else {
                false
            }
        });
        if needs_switch {
            let _ = portal.select_scene_animation_clip(q_hash(root_name), q_hash(clip_name), 0.35);
        }
    };

    let hide_placement = |p: &mut super::instances::Placement, home: [f64; 3]| {
        p.translation = [home[0], home[1] - 40.0, home[2]];
        p.scale = [0.001, 0.001, 0.001];
    };

    let mut new_aquatic_wakes: Vec<[f32; 6]> = Vec::with_capacity(6);
    if in_cotter_catchment && rig.speed_mps.abs() > 0.15 {
        let car_rdist = (rig.x - super::locomotion::catchment_river_x(rig.z)).abs();
        if car_rdist < 8.2 {
            let vx = -rig.yaw.sin() * rig.speed_mps;
            let vz = -rig.yaw.cos() * rig.speed_mps;
            let amp = (rig.speed_mps.abs() * 0.018).clamp(0.022, 0.085) as f32;
            new_aquatic_wakes.push([
                rig.x as f32,
                rig.z as f32,
                1.35_f32,
                vx as f32,
                vz as f32,
                amp,
            ]);
        }
    }

    let mut changed = false;
    let mut pending_clips: Vec<(String, String)> = Vec::new();
    for asset in &mut w.scene.assets {
        let Some(homes) = homes_map.get(&asset.id) else {
            continue;
        };
        let id_lower = asset.id.to_ascii_lowercase();
        let manifest_opt =
            PLAY_BRIDGE.with(|b| b.borrow().plenum.actor_manifests.get(&asset.id).cloned());
        let schedule = manifest_opt
            .as_ref()
            .map(|m| m.activity_schedule.as_str())
            .unwrap_or("crepuscular")
            .to_string();
        let avoid_r = manifest_opt
            .as_ref()
            .map(|m| m.avoidance_radius_m)
            .unwrap_or(5.5);
        let clip_spec = manifest_opt
            .as_ref()
            .and_then(|m| m.clip("active").or_else(|| m.clips.first()))
            .cloned()
            .unwrap_or(super::plenum_actor::PlenumClipSpec {
                name: "active".into(),
                duration_s: 0.667,
                looping: true,
                propulsion_window: [0.36, 0.96],
                stride_m: 1.0,
                max_bank_rad: 0.18,
            });
        let root_joint = manifest_opt
            .as_ref()
            .map(|m| m.root_joint_name.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| default_fauna_root_joint(&asset.id));

        // Step Tier 1 "VBC1" bytecode controller if cached & read back its computed state (`ANIM-06`).
        let vbc1_pose = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let prog = br.plenum.program_cache.get(&asset.id);
            let slot = br.plenum.actor_slots.get(&asset.id).copied();
            if let (Some(prog), Some(slot)) = (prog, slot) {
                let first_home = homes.first().map(|h| h.0).unwrap_or([0.0; 3]);
                let dist_m = (first_home[0] - rig.x).hypot(first_home[2] - rig.z);
                let PlenumRuntimeState {
                    ref mut vm_workspace,
                    ref mut actor_bank,
                    ..
                } = br.plenum;
                let _ = super::plenum_actor::tick_vbc1_actor_pooled(
                    vm_workspace,
                    &prog,
                    actor_bank,
                    slot,
                    dt_s,
                    anim_s,
                    dist_m,
                );
                if slot < actor_bank.world_pos64.len() {
                    Some([
                        actor_bank.world_pos64[slot][0],
                        actor_bank.world_pos64[slot][2],
                    ])
                } else {
                    Some([0.0, 0.0])
                }
            } else {
                None
            }
        });

        // Match optional `WildlifeFleet` Catmull-Rom spline actor (`wildlife_yield.rs`) for this species.
        let matching_fleet_kind = if id_lower.contains("macropus") || id_lower.contains("kangaroo") {
            Some(crate::runtime::wildlife_yield::WildlifeKind::EasternGreyKangaroo)
        } else if id_lower.contains("vombatus") || id_lower.contains("wombat") {
            Some(crate::runtime::wildlife_yield::WildlifeKind::Wombat)
        } else if id_lower.contains("malurus") || id_lower.contains("wren") {
            Some(crate::runtime::wildlife_yield::WildlifeKind::SuperbFairyWren)
        } else if id_lower.contains("platycercus") || id_lower.contains("rosella") {
            Some(crate::runtime::wildlife_yield::WildlifeKind::CrimsonRosella)
        } else {
            None
        };

        let inactive_tod = match schedule.as_str() {
            "diurnal" => is_dusk,
            "always" => false,
            _ => is_midday,
        };
        let phase_seed = (q_hash(&asset.id) % 31) as f64;
        let (in_burst, active_t) = intermittent_cycle(anim_s, 28.0, 0.28, phase_seed);
        let step_count = super::plenum_actor::clip_propulsion_step(active_t, &clip_spec);
        let mut any_stepping = false;

        for (i, (p, &(home, rest_q, sc, agl_offset))) in
            asset.placements.iter_mut().zip(homes.iter()).enumerate()
        {
            if inactive_tod && i >= 2 {
                hide_placement(p, home);
                continue;
            }
            let habitat = classify_fauna_habitat(&asset.id, agl_offset);
            let off = (i as f64) * 1.91;

            // Check if a stepped WildlifeFleet spline actor lies near this placement's home territory.
            let fleet_actor = matching_fleet_kind.and_then(|kind| {
                fleet_actors
                    .iter()
                    .filter(|a| a.kind == kind)
                    .nth(i)
                    .filter(|a| (a.pos_enu[0] - home[0]).hypot(a.pos_enu[1] - home[2]) <= 65.0)
            });

            let (raw_x, raw_z, heading_override) = if let Some(fa) = fleet_actor {
                (
                    fa.pos_enu[0],
                    fa.pos_enu[1],
                    if fa.vel_enu[0].hypot(fa.vel_enu[1]) > 0.05 {
                        Some(fa.vel_enu[0].atan2(fa.vel_enu[1]))
                    } else {
                        None
                    },
                )
            } else {
                let r = if vbc1_pose.is_some() || in_burst || habitat == FaunaHabitatKind::ObligateAquatic {
                    3.2 + ((i % 3) as f64) * 1.1
                } else {
                    0.0
                };
                let (vbx, vbz) = vbc1_pose
                    .map(|v| (v[0].clamp(-2.5, 2.5), v[1].clamp(-2.5, 2.5)))
                    .unwrap_or((0.0, 0.0));
                let theta = step_count * 0.28 + off;
                (
                    home[0] + r * theta.cos() + vbx,
                    home[2] + r * 0.78 * theta.sin() + vbz,
                    None,
                )
            };

            let (ax, az) = avoid_vehicle_xz(raw_x, raw_z, rig, avoid_r);
            let x = enforce_cotter_habitat_xz(ax, az, home[0], home[2], habitat, in_cotter_catchment);
            let z = az;
            let prev_xz = [p.translation[0], p.translation[2]];
            let moved = (x - home[0]).hypot(z - home[2]) > 0.05;
            if moved {
                any_stepping = true;
            }
            let gy = sample_ground(x, z);
            let world_y = match habitat {
                FaunaHabitatKind::ObligateAquatic => {
                    let submergence = if id_lower.contains("maccullochella")
                        || id_lower.contains("cod")
                    {
                        0.22
                    } else {
                        0.04
                    };
                    let swim_y =
                        (super::locomotion::CATCHMENT_WATER_LEVEL_M - submergence).max(gy + 0.02);
                    if new_aquatic_wakes.len() < 6 {
                        let vx = ((x - prev_xz[0]) / dt_s.max(0.016)).clamp(-2.5, 2.5);
                        let vz = ((z - prev_xz[1]) / dt_s.max(0.016)).clamp(-2.5, 2.5);
                        new_aquatic_wakes.push([
                            x as f32,
                            z as f32,
                            0.35_f32,
                            vx as f32,
                            vz as f32,
                            0.020_f32,
                        ]);
                    }
                    swim_y
                }
                FaunaHabitatKind::AvianOrArboreal => {
                    let soar_bob = if agl_offset > 1.5 {
                        0.32 * (anim_s * 1.15 + off).sin()
                    } else {
                        0.0
                    };
                    gy + agl_offset + soar_bob
                }
                FaunaHabitatKind::TerrestrialDry => gy,
            };

            p.translation = [x, world_y, z];
            p.rotation = if let Some(hdg) = heading_override {
                quat_yaw_pitch_roll(hdg, 0.0, 0.0)
            } else if moved {
                let theta = step_count * 0.28 + off;
                let dx = -theta.sin();
                let dz = 0.78 * theta.cos();
                let bank = if !inactive_tod && in_burst {
                    -clip_spec.max_bank_rad
                } else {
                    0.0
                };
                quat_yaw_pitch_roll(dx.atan2(dz), 0.0, bank)
            } else {
                rest_q
            };
            p.scale = sc;
        }
        let target_clip = if !inactive_tod && in_burst {
            "active"
        } else if any_stepping {
            "walk"
        } else {
            "rest"
        };
        pending_clips.push((root_joint, target_clip.to_string()));
        changed = true;
    }

    PLAY_BRIDGE.with(|b| {
        b.borrow_mut().active_aquatic_wakes = new_aquatic_wakes;
    });

    // 10. Emergent Idle Wildlife Encounters (Field Studio / Community Grounds):
    //     Pass river-channel-aware ground sampler so `dry_ground_spot` never places kangaroos
    //     or magpies on top of the Cotter River water surface (`B-08`).
    if has_ambient_wildlife && homes_map.is_empty() {
        let avoid_car = [rig.x, rig.z];
        let avoid_trailer = if rig.trailer_present {
            [rig.trailer.x, rig.trailer.z]
        } else {
            [rig.x, rig.z]
        };
        let mut upd = super::proximity_scheduler::compute_ambient_encounter_update(
            &act_snap,
            anim_s,
            is_dusk,
            avoid_car,
            avoid_trailer,
            |x, z| {
                if in_cotter_catchment
                    && (x - super::locomotion::catchment_river_x(z)).abs() < 9.2
                {
                    0.12
                } else {
                    live_ground_at(x, z, region.as_deref())
                }
            },
        );
        if upd.active && in_cotter_catchment {
            for list in [
                &mut upd.magpie_placements,
                &mut upd.roo_graze_placements,
                &mut upd.roo_play_placements,
            ] {
                for p in list.iter_mut() {
                    if !super::instances::is_stowed_scale(p.scale) {
                        let dry_x = enforce_cotter_habitat_xz(
                            p.translation[0],
                            p.translation[2],
                            act_snap.anchor_pos[0],
                            act_snap.anchor_pos[2],
                            FaunaHabitatKind::TerrestrialDry,
                            true,
                        );
                        if (dry_x - p.translation[0]).abs() > 1e-4 {
                            p.translation[0] = dry_x;
                            p.translation[1] =
                                live_ground_at(dry_x, p.translation[2], region.as_deref());
                        }
                    }
                }
            }
        }
        for asset in &mut w.scene.assets {
            if asset.id == act_snap.policy.magpie_slug {
                let already_stowed = !upd.active
                    && asset
                        .placements
                        .first()
                        .map(|p| super::instances::is_stowed_scale(p.scale))
                        .unwrap_or(false);
                if !already_stowed {
                    asset.placements = upd.magpie_placements.clone();
                    changed = true;
                }
            } else if asset.id == act_snap.policy.kangaroo_graze_slug {
                let already_stowed = !upd.active
                    && asset
                        .placements
                        .first()
                        .map(|p| super::instances::is_stowed_scale(p.scale))
                        .unwrap_or(false);
                if !already_stowed {
                    asset.placements = upd.roo_graze_placements.clone();
                    changed = true;
                }
            } else if asset.id == act_snap.policy.kangaroo_play_slug {
                let already_stowed = !upd.active
                    && asset
                        .placements
                        .first()
                        .map(|p| super::instances::is_stowed_scale(p.scale))
                        .unwrap_or(false);
                if !already_stowed {
                    asset.placements = upd.roo_play_placements.clone();
                    changed = true;
                }
            }
        }
        if upd.active {
            pending_clips.push(("magpie_root".to_string(), upd.magpie_clip.to_string()));
            pending_clips.push(("roo_graze_root".to_string(), upd.roo_graze_clip.to_string()));
            pending_clips.push(("roo_bound_root".to_string(), upd.roo_play_clip.to_string()));
        }
    }

    for (root_name, clip_name) in &pending_clips {
        switch_species_clip(&mut w.portal, root_name, clip_name);
    }
    changed
}

/// Shortest-angle wrap into `[-PI, PI]` for smooth character facing rotation.
fn wrap_angle_pi(a: f64) -> f64 {
    let mut r = (a + std::f64::consts::PI) % std::f64::consts::TAU;
    if r < 0.0 {
        r += std::f64::consts::TAU;
    }
    r - std::f64::consts::PI
}

/// Update the visible Male/Female playable `SKL1` Explorer placement & clip crossfade
/// (`idle`, `walk`, `run`, `crouch`, `crouch_walk`, `sit`, `jump`, `interact`, `wave`, `seated`).
fn apply_player_explorer_placement(w: &mut World, rig: &VehicleRig, anim_s: f64) -> bool {
    if w.upload.is_null() {
        return false;
    }
    let has_explorer = w
        .scene
        .assets
        .iter()
        .any(|a| a.id == "player-explorer-male" || a.id == "player-explorer-female");
    if !has_explorer {
        return false;
    }

    let mode = current_mode();
    let (walk_pos, walk_yaw, walk_speed, sprinting, grounded, posture, move_dir) =
        super::locomotion::walker_full_state();
    let region = PLAY_BRIDGE.with(|b| b.borrow().drive_region.clone());

    let mut seated_ik_joints: Option<[(&'static str, [f64; 4]); 8]> = None;
    let mut clear_seated_ik = false;

    let (sex, scale_h, desired_clip, root_name, target_pos, target_yaw, hide_in_cockpit) =
        PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            // Clear expired action overrides (wave / interact)
            if let Some((_, until_s)) = br.player_explorer.action_override {
                if anim_s >= until_s {
                    br.player_explorer.action_override = None;
                }
            }
            let sex = br.player_explorer.sex.clone();
            let root = if sex == "female" {
                "explorer_female_root"
            } else {
                "explorer_male_root"
            };
            let h_scale = br.player_explorer.height_scale.clamp(0.88, 1.12);

            if rig.active {
                // Seated inside the VW Passat driver seat (Australian right-hand drive: right offset +0.36 m)
                // Evaluate 28-joint `character.rs` seated driver & 2-bone steering-wheel arm IK (`WP-26`, `WP-43`).
                let seated_pose = super::character::evaluate_character_pose(
                    super::character::CharacterPoseState::SeatedDriver,
                    rig.y as f32,
                    rig.y as f32,
                    rig.pitch_rad as f32,
                    rig.steer_rad as f32,
                    0.016,
                    w.reduced,
                );
                seated_ik_joints = Some(super::character::seated_driver_ik_joint_quats(&seated_pose));
                br.seated_ik_active = true;

                let fwd_x = -rig.yaw.sin();
                let fwd_z = -rig.yaw.cos();
                let right_x = rig.yaw.cos();
                let right_z = -rig.yaw.sin();
                let seat_x = rig.x + right_x * 0.36 - fwd_x * 0.24;
                let seat_z = rig.z + right_z * 0.36 - fwd_z * 0.24;
                let seat_y = rig.y + 0.04;
                let hide = matches!(
                    rig.camera_mode,
                    DriveCameraMode::CockpitDriver | DriveCameraMode::BonnetHood
                );
                br.player_explorer.facing_yaw = rig.yaw + std::f64::consts::PI;
                (
                    sex,
                    h_scale * 0.86,
                    "seated".to_string(),
                    root,
                    [seat_x, seat_y, seat_z],
                    br.player_explorer.facing_yaw,
                    hide,
                )
            } else if mode == MovementMode::WalkExplore {
                if br.seated_ik_active {
                    br.seated_ik_active = false;
                    clear_seated_ik = true;
                }
                let gy = live_ground_at(walk_pos[0], walk_pos[2], region.as_deref());
                let base_y = if !grounded { walk_pos[1].max(gy) } else { gy };
                let desired_facing = if walk_speed > 0.18
                    && (move_dir[0] * move_dir[0] + move_dir[1] * move_dir[1]) > 1e-4
                {
                    move_dir[0].atan2(move_dir[1])
                } else {
                    (walk_yaw as f64) + std::f64::consts::PI
                };
                let delta = wrap_angle_pi(desired_facing - br.player_explorer.facing_yaw);
                br.player_explorer.facing_yaw += delta * 0.32;
                let facing = br.player_explorer.facing_yaw;

                let clip = if let Some((ref act, _)) = br.player_explorer.action_override {
                    act.clone()
                } else if !grounded {
                    "jump".to_string()
                } else if posture == super::locomotion::ExplorerPosture::Sitting {
                    "sit".to_string()
                } else if posture == super::locomotion::ExplorerPosture::Crouching {
                    if walk_speed > 0.20 {
                        "crouch_walk".to_string()
                    } else {
                        "crouch".to_string()
                    }
                } else if walk_speed > 5.2 || (walk_speed > 0.35 && sprinting) {
                    "run".to_string()
                } else if walk_speed > 0.20 {
                    "walk".to_string()
                } else {
                    "idle".to_string()
                };
                // Smooth C^1 Hermite proximity scale/offset ramp across `0.85 m -> 0.35 m` (`WP-43`).
                let (prox_scale, prox_dy) = super::character::avatar_proximity_ramp_for_zoom(
                    super::locomotion::third_person_active(),
                    super::locomotion::active_walk_zoom(),
                );
                let hide_fp = prox_scale <= 0.01;
                (
                    sex,
                    h_scale * (prox_scale.max(0.01) as f64),
                    clip,
                    root,
                    [walk_pos[0], base_y + (prox_dy as f64), walk_pos[2]],
                    facing,
                    hide_fp,
                )
            } else {
                if br.seated_ik_active {
                    br.seated_ik_active = false;
                    clear_seated_ik = true;
                }
                let (stand_x, stand_z) = if region.is_some() {
                    let right_x = rig.yaw.cos();
                    let right_z = -rig.yaw.sin();
                    (rig.x + right_x * 1.85, rig.z + right_z * 1.85)
                } else {
                    (-17.85, 28.45)
                };
                let gy = live_ground_at(stand_x, stand_z, region.as_deref());
                let clip = br
                    .player_explorer
                    .action_override
                    .as_ref()
                    .map(|(a, _)| a.clone())
                    .unwrap_or_else(|| "idle".to_string());
                (sex, h_scale, clip, root, [stand_x, gy, stand_z], br.player_explorer.facing_yaw, false)
            }
        });

    let active_asset_id = if sex == "female" {
        "player-explorer-female"
    } else {
        "player-explorer-male"
    };
    let anatomy_active_asset_ids: Vec<String> = if super::locomotion::anatomy_xray_active() {
        PLAY_BRIDGE.with(|b| {
            let br = b.borrow();
            if is_explorer_tim_subject(&br.active_subject_id) {
                humancentrichealth_asset_specs(&br.active_anatomy_organ)
                    .into_iter()
                    .map(|(id, _)| id)
                    .collect()
            } else {
                Vec::new()
            }
        })
    } else {
        Vec::new()
    };
    let anatomy_mesh_mounted = !anatomy_active_asset_ids.is_empty()
        && anatomy_active_asset_ids
            .iter()
            .any(|aid| w.scene.assets.iter().any(|a| &a.id == aid));

    let mut changed = false;
    for asset in &mut w.scene.assets {
        if asset.id == "player-explorer-male" || asset.id == "player-explorer-female" {
            let show = asset.id == active_asset_id
                && !hide_in_cockpit
                && !super::space_taxi::walk_avatar_hidden()
                && !anatomy_mesh_mounted;
            let aid = asset.id.clone();
            if show {
                changed |= upsert_single_placement(
                    asset,
                    &aid,
                    target_pos,
                    quat_yaw_pitch_roll(target_yaw, 0.0, 0.0),
                    [scale_h, scale_h, scale_h],
                );
            } else {
                changed |= upsert_single_placement(
                    asset,
                    &aid,
                    [target_pos[0], target_pos[1] - 60.0, target_pos[2]],
                    [0.0, 0.0, 0.0, 1.0],
                    [0.001, 0.001, 0.001],
                );
            }
        } else if asset.id.starts_with("humancentrichealth-") {
            let show = anatomy_active_asset_ids.iter().any(|aid| aid == &asset.id)
                && !hide_in_cockpit
                && !super::space_taxi::walk_avatar_hidden();
            let aid = asset.id.clone();
            if show {
                changed |= upsert_single_placement(
                    asset,
                    &aid,
                    target_pos,
                    quat_yaw_pitch_roll(target_yaw, 0.0, 0.0),
                    [scale_h, scale_h, scale_h],
                );
            } else {
                changed |= upsert_single_placement(
                    asset,
                    &aid,
                    [target_pos[0], target_pos[1] - 60.0, target_pos[2]],
                    [0.0, 0.0, 0.0, 1.0],
                    [0.001, 0.001, 0.001],
                );
            }
        } else if matches!(
            asset.id.as_str(),
            "field-studio-operator-opt"
                | "field-studio-operator-shirt"
                | "field-studio-operator-shorts"
                | "field-studio-operator-hair"
        ) {
            let aid = format!("stowed-{}", asset.id);
            changed |= upsert_single_placement(
                asset,
                &aid,
                [0.0, -500.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [0.001, 0.001, 0.001],
            );
        }
    }

    let need_clip_switch = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        if br.player_explorer.active_clip != desired_clip {
            br.player_explorer.active_clip = desired_clip.clone();
            true
        } else {
            false
        }
    });
    let root_hash = q_hash(root_name);
    if need_clip_switch {
        let _ = w
            .portal
            .select_scene_animation_clip(root_hash, q_hash(&desired_clip), 0.22);
    }
    // Apply live `SeatedDriver` 8-joint IK Motor deltas to `QualiaPortal` (`WP-43`), or reset to
    // identity on exit so on-foot walk/idle clips remain unbent.
    if let Some(joints) = seated_ik_joints {
        for (joint_name, quat_wxyz) in joints {
            let motor = qualia_core_db::render::skeletal::Motor::from_rotation_translation(
                quat_wxyz,
                [0.0, 0.0, 0.0],
            );
            let _ = w
                .portal
                .set_scene_joint_delta(root_hash, q_hash(joint_name), motor);
        }
    } else if clear_seated_ik {
        let ident = qualia_core_db::render::skeletal::Motor::identity();
        for joint_name in [
            "shoulder_l",
            "elbow_l",
            "shoulder_r",
            "elbow_r",
            "hip_l",
            "knee_l",
            "hip_r",
            "knee_r",
        ] {
            let _ = w
                .portal
                .set_scene_joint_delta(root_hash, q_hash(joint_name), ident);
        }
    }
    changed
}

fn flush_resident_instances(w: &mut World) {
    let cam_xz = [w.camera.target[0] as f64, w.camera.target[2] as f64];
    if let Err(e) = super::instances::bind_resident_culled_fast(
        &mut w.portal,
        &w.scene,
        &w.upload,
        w.macros.as_ref(),
        cam_xz,
    ) {
        web_sys::console::warn_1(&e);
    }
}

fn sync_vehicle_scene_placements(w: &mut World, rig: &VehicleRig) {
    if apply_vehicle_scene_placements(w, rig) {
        flush_resident_instances(w);
    }
}

pub(super) fn drive_position() -> [f64; 2] {
    PLAY_BRIDGE.with(|bridge| {
        let bridge = bridge.borrow();
        [bridge.vehicle.x, bridge.vehicle.z]
    })
}

fn apply_vehicle_camera(w: &mut World, rig: &VehicleRig) {
    apply_vehicle_camera_dt(w, rig, 1.0 / 60.0);
}

fn apply_vehicle_camera_dt(w: &mut World, rig: &VehicleRig, dt_s: f64) {
    let obstacles = active_camera_obstacles_3d();
    let frame = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        let throttle = combined_vehicle_input(br.vehicle_keys, br.vehicle_pedal).throttle;
        if let Some(region) = br.drive_region.clone() {
            br.vehicle_camera.step_for_rig_with_obstacles(
                rig,
                throttle,
                dt_s,
                &obstacles,
                |x, z| region.height(x, z),
            )
        } else {
            br.vehicle_camera.step_for_rig_with_obstacles(
                rig,
                throttle,
                dt_s,
                &obstacles,
                |x, z| live_ground_at(x, z, None),
            )
        }
    });
    w.camera.yaw = frame.pose.yaw;
    w.camera.pitch = frame.pose.pitch;
    w.camera.zoom = frame.pose.zoom;
    w.camera.target = frame.pose.target;
    w.goal = w.camera.clone();
    // Wire live speed-reactive Hor+ FOV (`54..68 deg`, `WP-30`), 6-DOF rigid cockpit/bonnet pose
    // (`CAM-08`), and smooth `SE(3)` `CameraDirector` SLERP transitions (`WP-42`)!
    w.portal.set_camera_fov(frame.fov_deg);
    if let Some((eye, quat)) = frame.pose_6dof {
        super::camera_director::apply_pose_with_transition(
            &mut w.portal,
            w.last_frame,
            eye,
            quat,
            frame.fov_deg,
            0.04,
            w.reduced,
        );
    } else {
        let _ = set_camera(w);
        if super::camera_director::is_transition_active() {
            let (eye, quat) = super::camera_director::orbit_camera_to_pose_6dof(
                w.camera.target,
                w.camera.yaw,
                w.camera.pitch,
                w.camera.zoom,
            );
            super::camera_director::apply_pose_with_transition(
                &mut w.portal,
                w.last_frame,
                eye,
                quat,
                frame.fov_deg,
                0.04,
                w.reduced,
            );
        }
    }
}

fn is_editable_target(target: Option<web_sys::EventTarget>) -> bool {
    let Some(el) = target.and_then(|t| t.dyn_into::<Element>().ok()) else {
        return false;
    };
    let tag = el.tag_name();
    tag.eq_ignore_ascii_case("INPUT")
        || tag.eq_ignore_ascii_case("SELECT")
        || tag.eq_ignore_ascii_case("TEXTAREA")
        || el.has_attribute("contenteditable")
}

fn event_detail(e: &Event) -> Option<JsValue> {
    let val = js_sys::Reflect::get(e.as_ref(), &"detail".into()).ok()?;
    if val.is_undefined() || val.is_null() {
        None
    } else {
        Some(val)
    }
}

fn detail_bool(detail: &JsValue, key: &str) -> Option<bool> {
    if let Some(b) = detail.as_bool() {
        return Some(b);
    }
    js_sys::Reflect::get(detail, &key.into())
        .ok()
        .and_then(|v| v.as_bool())
}

fn detail_f64(detail: &JsValue, key: &str) -> Option<f64> {
    js_sys::Reflect::get(detail, &key.into())
        .ok()
        .and_then(|v| v.as_f64())
        .filter(|v| v.is_finite())
}

fn detail_str(detail: &JsValue, key: &str) -> Option<String> {
    if let Some(s) = detail.as_string() {
        return Some(s);
    }
    js_sys::Reflect::get(detail, &key.into())
        .ok()
        .and_then(|v| v.as_string())
}

fn set_vehicle_active(state: &Shared, desired: Option<bool>) {
    let (now_active, rig_snapshot) = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        match desired {
            Some(true) => br.vehicle.enter(),
            Some(false) => {
                br.vehicle.exit();
                br.vehicle.speed_mps = 0.0;
                br.vehicle.vx = 0.0;
                br.vehicle.vz = 0.0;
                br.vehicle.trailer.speed_mps = 0.0;
                br.vehicle.gear = Gear::Park;
                br.vehicle_keys = VehicleKeyState::default();
                br.vehicle_pedal = VehicleInput::default();
            }
            None => {
                let active = br.vehicle.toggle_active();
                if !active {
                    br.vehicle.speed_mps = 0.0;
                    br.vehicle.vx = 0.0;
                    br.vehicle.vz = 0.0;
                    br.vehicle.trailer.speed_mps = 0.0;
                    br.vehicle.gear = Gear::Park;
                    br.vehicle_keys = VehicleKeyState::default();
                    br.vehicle_pedal = VehicleInput::default();
                }
            }
        }
        let active_now = br.vehicle.active;
        let rig_snap = br.vehicle.clone();
        if active_now {
            br.vehicle_camera.snap_to_rig(&rig_snap);
        }
        (active_now, rig_snap)
    });

    if let Ok(mut w) = state.try_borrow_mut() {
        if !w.reduced {
            if let Some((from_eye, from_quat)) =
                super::camera_director::capture_portal_pose(&w.portal)
            {
                super::camera_director::begin_mode_transition(
                    from_eye,
                    from_quat,
                    45.0,
                    crate::runtime::vehicle_camera::VEHICLE_ENTER_EXIT_TRANSITION_MS as f32,
                );
            }
        }
        if now_active {
            if super::locomotion::current_mode() != MovementMode::ObserveOrbit {
                let _ = super::locomotion::set_mode(&mut w, MovementMode::ObserveOrbit);
            }
            apply_vehicle_camera(&mut w, &rig_snapshot);
            let anim_s = PLAY_BRIDGE.with(|b| b.borrow().wildlife_clock_s);
            if apply_player_explorer_placement(&mut w, &rig_snapshot, anim_s) {
                flush_resident_instances(&mut w);
            }
            text(
                "native-world-status",
                "Driving VW Passat B7. WASD/Arrows drive, Space handbrake, H hitch camper, K deploy camp, C camera, F step out.",
            );
        } else {
            // Step out right beside the driver-side door into 3rd-person walk mode!
            let right_x = rig_snapshot.yaw.cos();
            let right_z = -rig_snapshot.yaw.sin();
            let exit_x = rig_snapshot.x + right_x * 1.95;
            let exit_z = rig_snapshot.z + right_z * 1.95;
            let exit_y = drive_region_terrain_at(exit_x, exit_z)
                .map(|(h, ..)| h)
                .unwrap_or_else(|| live_ground_at(exit_x, exit_z, None));
            super::locomotion::place_walker_at(
                &mut w,
                exit_x,
                exit_y,
                exit_z,
                rig_snapshot.yaw as f32,
                true,
            );
            let anim_s = PLAY_BRIDGE.with(|b| b.borrow().wildlife_clock_s);
            if apply_player_explorer_placement(&mut w, &rig_snapshot, anim_s) {
                flush_resident_instances(&mut w);
            }
            text(
                "native-world-status",
                "Stepped out on foot. WASD walk, Shift run, E interact/inspect, Q wave, V 1st/3rd person, F re-enter car.",
            );
        }
        publish_vehicle_state(&rig_snapshot);
        publish_ewm_state(&mut w);
    } else {
        publish_vehicle_state(&rig_snapshot);
    }
    #[cfg(target_arch = "wasm32")]
    super::explorer_ui::sync_focus_state(now_active);
}

fn match_drive_pedal_key(code: &str, key: &str) -> Option<&'static str> {
    match code {
        "KeyW" | "ArrowUp" => return Some("throttle"),
        "KeyS" | "ArrowDown" => return Some("brake"),
        "KeyA" | "ArrowLeft" => return Some("left"),
        "KeyD" | "ArrowRight" => return Some("right"),
        "Space" => return Some("handbrake"),
        _ => {}
    }
    match key {
        "w" | "W" | "ArrowUp" => Some("throttle"),
        "s" | "S" | "ArrowDown" => Some("brake"),
        "a" | "A" | "ArrowLeft" => Some("left"),
        "d" | "D" | "ArrowRight" => Some("right"),
        " " => Some("handbrake"),
        _ => None,
    }
}

fn set_drive_pedal_flag(action: &str, pressed: bool) {
    PLAY_BRIDGE.with(|b| {
        let keys = &mut b.borrow_mut().vehicle_keys;
        match action {
            "throttle" => keys.throttle = pressed,
            "brake" => keys.brake = pressed,
            "left" => keys.left = pressed,
            "right" => keys.right = pressed,
            "handbrake" => keys.handbrake = pressed,
            _ => {}
        }
    });
}

fn safe_toggle_pointer_lock(canvas: &Element) {
    let d = doc();
    if d.pointer_lock_element().is_some() {
        d.exit_pointer_lock();
        text("native-world-status", "Mouse cursor released.");
        return;
    }
    let connected = js_sys::Reflect::get(canvas, &"isConnected".into())
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let has_focus = js_sys::Reflect::get(&d, &"hasFocus".into())
        .ok()
        .and_then(|v| v.dyn_into::<js_sys::Function>().ok())
        .and_then(|f| f.call0(&d).ok())
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    if !connected || !has_focus {
        text(
            "native-world-status",
            "Click the 3D viewport first to enable Mouse Free-Look.",
        );
        return;
    }
    let req_fn = js_sys::Reflect::get(canvas, &"requestPointerLock".into())
        .ok()
        .and_then(|v| v.dyn_into::<js_sys::Function>().ok());
    let Some(req_fn) = req_fn else {
        text(
            "native-world-status",
            "Mouse Free-Look unavailable — drag on the viewport to look around.",
        );
        return;
    };
    match req_fn.call0(canvas) {
        Ok(ret) => {
            if let Ok(promise) = ret.dyn_into::<js_sys::Promise>() {
                wasm_bindgen_futures::spawn_local(async move {
                    let res = wasm_bindgen_futures::JsFuture::from(promise).await;
                    if res.is_ok() && doc().pointer_lock_element().is_some() {
                        text(
                            "native-world-status",
                            "Mouse Free-Look locked — move mouse to look smoothly; press M or Esc to release cursor.",
                        );
                    } else {
                        text(
                            "native-world-status",
                            "Mouse Free-Look unavailable — drag on the viewport to look around.",
                        );
                    }
                });
            } else if doc().pointer_lock_element().is_some() {
                text(
                    "native-world-status",
                    "Mouse Free-Look locked — move mouse to look smoothly; press M or Esc to release cursor.",
                );
            } else {
                text(
                    "native-world-status",
                    "Mouse Free-Look unavailable — drag on the viewport to look around.",
                );
            }
        }
        Err(_) => {
            text(
                "native-world-status",
                "Mouse Free-Look unavailable — drag on the viewport to look around.",
            );
        }
    }
}

fn install_vehicle_controls(state: &Shared) -> Result<(), JsValue> {
    let Some(win) = web_sys::window() else {
        return Ok(());
    };

    // Publish initial parked rig state immediately on boot and load VibeScript propulsion spec
    PLAY_BRIDGE.with(|b| publish_vehicle_state(&b.borrow().vehicle));
    spawn_craft_propulsion_vibe_loader();

    // Capture-phase keydown on `window` so drive inputs & shortcuts are received BEFORE
    // any canvas/locomotion bubble-phase listener can stop propagation.
    let s = state.clone();
    let win_keydown = Closure::<dyn FnMut(Event)>::new(move |e: Event| {
        let Ok(k) = e.dyn_into::<KeyboardEvent>() else {
            return;
        };
        if is_editable_target(k.target()) || k.ctrl_key() || k.meta_key() || k.alt_key() {
            return;
        };
        let code = k.code();
        let key = k.key();

        if code == "KeyM" || matches!(key.as_str(), "m" | "M") {
            k.prevent_default();
            k.stop_propagation();
            if let Ok(w) = s.try_borrow() {
                safe_toggle_pointer_lock(w.canvas.unchecked_ref());
            }
            return;
        }

        if code == "KeyT" || matches!(key.as_str(), "t" | "T") {
            if is_vehicle_active() || is_convertible_craft_flying() {
                k.prevent_default();
                toggle_convertible_craft_flight(&s, None);
                return;
            }
        }
        if code == "KeyB" || matches!(key.as_str(), "b" | "B") {
            if is_convertible_craft_flying() || super::space_taxi::is_boarded() {
                k.prevent_default();
                toggle_warp_drive(None);
                return;
            }
        }

        if code == "KeyF" || matches!(key.as_str(), "f" | "F") {
            k.prevent_default();
            if is_convertible_craft_flying() {
                if super::locomotion::current_regime() == ScaleRegime::LocalEnu {
                    toggle_convertible_craft_flight(&s, Some(false));
                    set_vehicle_active(&s, Some(false));
                } else {
                    text(
                        "native-world-status",
                        "Return below 10 km altitude before alighting onto the ground (press T in LocalEnu for Road Mode).",
                    );
                }
                return;
            }
            if super::space_taxi::is_boarded() {
                if let Ok(mut w) = s.try_borrow_mut() {
                    match super::space_taxi::handle_world_key(&mut w, &key, &code) {
                        Ok(true) => {
                            k.stop_propagation();
                            return;
                        }
                        Err(err) => show_error(err),
                        Ok(false) => {}
                    }
                }
            }
            set_vehicle_active(&s, None);
            return;
        }
        if !is_vehicle_active() && (code == "KeyQ" || matches!(key.as_str(), "q" | "Q")) {
            k.prevent_default();
            PLAY_BRIDGE.with(|b| {
                let mut br = b.borrow_mut();
                let until = br.wildlife_clock_s + 2.0;
                br.player_explorer.action_override = Some(("wave".into(), until));
            });
            text("native-world-status", "Waving hello.");
            return;
        }
        if !is_vehicle_active() && (code == "KeyE" || matches!(key.as_str(), "e" | "E")) {
            k.prevent_default();
            if super::space_taxi::is_boarded() {
                if let Ok(mut w) = s.try_borrow_mut() {
                    match super::space_taxi::handle_world_key(&mut w, &key, &code) {
                        Ok(true) => {
                            k.stop_propagation();
                            return;
                        }
                        Err(err) => show_error(err),
                        Ok(false) => {}
                    }
                }
            }
            PLAY_BRIDGE.with(|b| {
                let mut br = b.borrow_mut();
                let until = br.wildlife_clock_s + 2.2;
                br.player_explorer.action_override = Some(("interact".into(), until));
            });
            if let Ok(mut w) = s.try_borrow_mut() {
                let _ = interact_nearest(&mut w);
            }
            return;
        }
        // `G` toggles trailer hitch on foot or driving; `H` toggles hitch while driving so `H` outside the car cleanly toggles Clean View!
        if code == "KeyG"
            || matches!(key.as_str(), "g" | "G")
            || (is_vehicle_active() && (code == "KeyH" || matches!(key.as_str(), "h" | "H")))
        {
            k.prevent_default();
            k.stop_propagation();
            let (was_hitched, too_far, attached, rig) = PLAY_BRIDGE.with(|b| {
                let mut br = b.borrow_mut();
                let was_hitched = br.vehicle.trailer.hitch_attached;
                let dist_to_trailer = if !br.vehicle.trailer_present {
                    f64::INFINITY
                } else if br.vehicle.active {
                    br.vehicle.hitch_distance_m()
                } else {
                    let car_d = br.vehicle.hitch_distance_m();
                    if current_mode() == MovementMode::WalkExplore {
                        let (pos, _, _, _) = super::locomotion::walker_pose();
                        let walk_d = (pos[0] - br.vehicle.trailer.x)
                            .hypot(pos[2] - br.vehicle.trailer.z);
                        car_d.max(walk_d)
                    } else {
                        car_d
                    }
                };
                if !was_hitched && dist_to_trailer > 4.5 {
                    return (false, true, false, br.vehicle.clone());
                }
                let attached = br.vehicle.toggle_hitch();
                if attached && br.vehicle.camp_deployed {
                    br.vehicle.camp_deployed = false;
                }
                (was_hitched, false, attached, br.vehicle.clone())
            });
            if let Ok(mut w) = s.try_borrow_mut() {
                sync_vehicle_scene_placements(&mut w, &rig);
            }
            text(
                "native-world-status",
                if too_far || (!was_hitched && !attached) {
                    "Move closer to camper hitch."
                } else if attached {
                    "Camper trailer hitched — stabilizer jacks retracted (+4 cm clearance)."
                } else {
                    "Camper trailer unhitched — stabilizer jacks lowered."
                },
            );
            publish_vehicle_state(&rig);
            return;
        }
        if code == "KeyK" || matches!(key.as_str(), "k" | "K") {
            k.prevent_default();
            let (res, rig) = PLAY_BRIDGE.with(|b| {
                let mut br = b.borrow_mut();
                let res = br.vehicle.toggle_camp_deploy();
                (res, br.vehicle.clone())
            });
            if let Ok(mut w) = s.try_borrow_mut() {
                sync_vehicle_scene_placements(&mut w, &rig);
            }
            match res {
                Ok(deployed) => {
                    text(
                        "native-world-status",
                        if deployed {
                            "Camp deployed — Jayco beds extended & Starlink online"
                        } else {
                            "Camp packed for travel — Jayco wound down & Starlink stowed"
                        },
                    );
                    super::ui::emit_custom_event(
                        "webizen:camp-deploy-toggle",
                        &json!({ "deployed": deployed, "bay_id": null, "blocked_reason": null }),
                    );
                }
                Err(reason) => {
                    text("native-world-status", reason);
                    super::ui::emit_custom_event(
                        "webizen:camp-deploy-toggle",
                        &json!({ "deployed": rig.camp_deployed, "bay_id": null, "blocked_reason": reason }),
                    );
                }
            }
            publish_vehicle_state(&rig);
            return;
        }

        if !is_vehicle_active() {
            // Authoritative capture-phase on-foot Explorer controls (works even if a HUD button has focus!).
            let is_move_key = matches!(
                code.as_str(),
                "KeyW" | "KeyA" | "KeyS" | "KeyD" | "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight"
            );
            let is_posture_key = matches!(
                code.as_str(),
                "Space" | "ShiftLeft" | "ShiftRight" | "KeyC" | "KeyX" | "KeyV" | "ControlLeft" | "ControlRight"
            );
            if is_move_key || is_posture_key {
                if let Ok(mut w) = s.try_borrow_mut() {
                    if is_move_key && current_mode() == MovementMode::ObserveOrbit {
                        super::locomotion::ensure_walk_mode(&mut w);
                    }
                    let token = if !code.is_empty() { code.as_str() } else { key.as_str() };
                    if super::locomotion::keydown_mods(&mut w, token, k.shift_key(), k.ctrl_key()) {
                        k.prevent_default();
                        // Status line feedback for posture & perspective toggles
                        if code == "KeyC" || code == "ControlLeft" || code == "ControlRight" {
                            let (_, _, _, _, _, posture, _) = super::locomotion::walker_full_state();
                            text(
                                "native-world-status",
                                if posture == super::locomotion::ExplorerPosture::Crouching {
                                    "Crouching. WASD to crouch-walk, C to stand, Shift to run."
                                } else {
                                    "Standing up."
                                },
                            );
                        } else if code == "KeyX" {
                            let (_, _, _, _, _, posture, _) = super::locomotion::walker_full_state();
                            text(
                                "native-world-status",
                                if posture == super::locomotion::ExplorerPosture::Sitting {
                                    "Sitting down. Press X or WASD to stand back up."
                                } else {
                                    "Standing up."
                                },
                            );
                        }
                    }
                }
            }
            return;
        }

        if code == "KeyR" || matches!(key.as_str(), "r" | "R") {
            k.prevent_default();
            let rig = PLAY_BRIDGE.with(|b| {
                let mut br = b.borrow_mut();
                let ground_y = live_ground_at(
                    br.vehicle.x,
                    br.vehicle.z,
                    br.drive_region.as_deref(),
                );
                br.vehicle.recover_upright(ground_y);
                let rig = br.vehicle.clone();
                br.vehicle_camera.snap_to_rig(&rig);
                rig
            });
            text("native-world-status", "Vehicle gently uprighted.");
            publish_vehicle_state(&rig);
            return;
        }
        if code == "KeyG" || matches!(key.as_str(), "g" | "G") {
            k.prevent_default();
            PLAY_BRIDGE.with(|b| b.borrow_mut().vehicle.set_horn(true));
            super::ui::emit_custom_event("webizen:vehicle-horn", &json!({ "active": true }));
            return;
        }

        if code == "KeyL" || matches!(key.as_str(), "l" | "L") {
            k.prevent_default();
            let (on, rig) = PLAY_BRIDGE.with(|b| {
                let mut br = b.borrow_mut();
                let on = br.vehicle.toggle_headlights();
                (on, br.vehicle.clone())
            });
            if let Ok(mut w) = s.try_borrow_mut() {
                w.receipt["vehicle_headlights"] = json!({
                    "on": on,
                    "vehicle_id": rig.descriptor.id,
                });
            }
            text(
                "native-world-status",
                if on {
                    "Headlights ON"
                } else {
                    "Headlights OFF"
                },
            );
            publish_vehicle_state(&rig);
            return;
        }
        if code == "KeyC" || matches!(key.as_str(), "c" | "C") {
            k.prevent_default();
            let prev_pose = s
                .try_borrow()
                .ok()
                .filter(|w| !w.reduced)
                .and_then(|w| super::camera_director::capture_portal_pose(&w.portal));
            let (mode, rig) = PLAY_BRIDGE.with(|b| {
                let mut br = b.borrow_mut();
                let _ = br.vehicle.cycle_camera_mode();
                let rig = br.vehicle.clone();
                let mode = br.vehicle_camera.prepare_mode_cycle(&rig);
                (mode, rig)
            });
            text("native-world-status", &format!("Drive camera: {}.", mode.as_str()));
            if let Ok(mut w) = s.try_borrow_mut() {
                if let Some((from_eye, from_quat)) = prev_pose {
                    super::camera_director::begin_mode_transition(
                        from_eye,
                        from_quat,
                        54.0,
                        crate::runtime::vehicle_camera::MODE_CYCLE_TRANSITION_MS as f32,
                    );
                }
                sync_vehicle_scene_placements(&mut w, &rig);
                apply_vehicle_camera(&mut w, &rig);
            }
            publish_vehicle_state(&rig);
            return;
        }

        if let Some(action) = match_drive_pedal_key(&code, &key) {
            k.prevent_default();
            set_drive_pedal_flag(action, true);
        }
    });
    let win_target: &web_sys::EventTarget = win.unchecked_ref();
    win_target.add_event_listener_with_callback_and_bool(
        "keydown",
        win_keydown.as_ref().unchecked_ref(),
        true,
    )?;
    win_keydown.forget();

    let s_up = state.clone();
    let win_keyup = Closure::<dyn FnMut(Event)>::new(move |e: Event| {
        let Ok(k) = e.dyn_into::<KeyboardEvent>() else {
            return;
        };
        let code = k.code();
        let key = k.key();
        if code == "KeyG" || matches!(key.as_str(), "g" | "G") {
            PLAY_BRIDGE.with(|b| b.borrow_mut().vehicle.set_horn(false));
            super::ui::emit_custom_event("webizen:vehicle-horn", &json!({ "active": false }));
            return;
        }
        if let Some(action) = match_drive_pedal_key(&code, &key) {
            set_drive_pedal_flag(action, false);
        }
        if !is_vehicle_active() {
            if let Ok(mut w) = s_up.try_borrow_mut() {
                let _ = super::locomotion::keyup(&mut w, &code);
                let _ = super::locomotion::keyup(&mut w, &key);
            }
        }
    });
    win_target.add_event_listener_with_callback_and_bool(
        "keyup",
        win_keyup.as_ref().unchecked_ref(),
        true,
    )?;
    win_keyup.forget();

    // Also mirror idempotent pedal keydown/keyup on `document` (capture phase) for
    // synthetic dispatchers that target `document` directly.
    let doc_el = doc();
    let doc_target: &web_sys::EventTarget = doc_el.unchecked_ref();
    let doc_keydown = Closure::<dyn FnMut(Event)>::new(move |e: Event| {
        let Ok(k) = e.dyn_into::<KeyboardEvent>() else {
            return;
        };
        if !is_vehicle_active()
            || is_editable_target(k.target())
            || k.ctrl_key()
            || k.meta_key()
            || k.alt_key()
        {
            return;
        }
        if let Some(action) = match_drive_pedal_key(&k.code(), &k.key()) {
            k.prevent_default();
            set_drive_pedal_flag(action, true);
        }
    });
    doc_target.add_event_listener_with_callback_and_bool(
        "keydown",
        doc_keydown.as_ref().unchecked_ref(),
        true,
    )?;
    doc_keydown.forget();

    let doc_keyup = Closure::<dyn FnMut(Event)>::new(move |e: Event| {
        let Ok(k) = e.dyn_into::<KeyboardEvent>() else {
            return;
        };
        if let Some(action) = match_drive_pedal_key(&k.code(), &k.key()) {
            set_drive_pedal_flag(action, false);
        }
    });
    doc_target.add_event_listener_with_callback_and_bool(
        "keyup",
        doc_keyup.as_ref().unchecked_ref(),
        true,
    )?;
    doc_keyup.forget();

    event(win.unchecked_ref(), "blur", move |_| {
        PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            br.vehicle_keys = VehicleKeyState::default();
            br.vehicle_pedal = VehicleInput::default();
        });
    })?;

    // CustomEvent: webizen:drive-toggle
    let s = state.clone();
    event(win.unchecked_ref(), "webizen:drive-toggle", move |e| {
        let desired = event_detail(&e).and_then(|d| detail_bool(&d, "active"));
        if desired == Some(false) && is_convertible_craft_flying() {
            if super::locomotion::current_regime() == ScaleRegime::LocalEnu {
                toggle_convertible_craft_flight(&s, Some(false));
                set_vehicle_active(&s, Some(false));
            }
            return;
        }
        set_vehicle_active(&s, desired);
    })?;

    // CustomEvent: webizen:craft-convert-toggle (+ legacy alias webizen:passat-convert-toggle)
    for ev_name in ["webizen:craft-convert-toggle", "webizen:passat-convert-toggle"] {
        let s = state.clone();
        event(win.unchecked_ref(), ev_name, move |e| {
            let desired = event_detail(&e).and_then(|d| detail_bool(&d, "enabled"));
            toggle_convertible_craft_flight(&s, desired);
        })?;
    }

    // CustomEvent: webizen:warp-toggle
    event(win.unchecked_ref(), "webizen:warp-toggle", move |e| {
        let desired = event_detail(&e).and_then(|d| detail_bool(&d, "engaged"));
        toggle_warp_drive(desired);
    })?;

    // CustomEvent: webizen:hitch-toggle
    let s_hitch = state.clone();
    event(win.unchecked_ref(), "webizen:hitch-toggle", move |e| {
        let desired = event_detail(&e).and_then(|d| detail_bool(&d, "attached"));
        let (was_hitched, too_far, attached, rig) = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let was_hitched = br.vehicle.trailer.hitch_attached;
            let wants_attach = desired.unwrap_or(!was_hitched);
            let dist_to_trailer = if !br.vehicle.trailer_present {
                f64::INFINITY
            } else if br.vehicle.active {
                br.vehicle.hitch_distance_m()
            } else {
                let car_d = br.vehicle.hitch_distance_m();
                if current_mode() == MovementMode::WalkExplore {
                    let (pos, _, _, _) = super::locomotion::walker_pose();
                    let walk_d = (pos[0] - br.vehicle.trailer.x)
                        .hypot(pos[2] - br.vehicle.trailer.z);
                    car_d.max(walk_d)
                } else {
                    car_d
                }
            };
            if !was_hitched && wants_attach && dist_to_trailer > 4.5 {
                return (false, true, false, br.vehicle.clone());
            }
            let attached = match desired {
                Some(v) => br.vehicle.set_hitch_attached(v),
                None => br.vehicle.toggle_hitch(),
            };
            if attached && br.vehicle.camp_deployed {
                br.vehicle.camp_deployed = false;
            }
            (was_hitched, false, attached, br.vehicle.clone())
        });
        if let Ok(mut w) = s_hitch.try_borrow_mut() {
            sync_vehicle_scene_placements(&mut w, &rig);
        }
        text(
            "native-world-status",
            if too_far || (!was_hitched && !attached) {
                "Move closer to camper hitch."
            } else if attached {
                "Camper trailer hitched — stabilizer jacks retracted (+4 cm clearance)."
            } else {
                "Camper trailer unhitched — stabilizer jacks lowered."
            },
        );
        publish_vehicle_state(&rig);
    })?;

    // CustomEvent: webizen:headlights-toggle
    let s_lights = state.clone();
    event(win.unchecked_ref(), "webizen:headlights-toggle", move |e| {
        let desired = event_detail(&e)
            .and_then(|d| detail_bool(&d, "on").or_else(|| detail_bool(&d, "active")));
        let (on, rig) = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let on = match desired {
                Some(v) => {
                    br.vehicle.headlights_on = v;
                    v
                }
                None => br.vehicle.toggle_headlights(),
            };
            (on, br.vehicle.clone())
        });
        if let Ok(mut w) = s_lights.try_borrow_mut() {
            w.receipt["vehicle_headlights"] = json!({
                "on": on,
                "vehicle_id": rig.descriptor.id,
            });
        }
        text(
            "native-world-status",
            if on {
                "Headlights ON"
            } else {
                "Headlights OFF"
            },
        );
        publish_vehicle_state(&rig);
    })?;

    // CustomEvent: webizen:drive-camera-toggle
    let s = state.clone();
    event(win.unchecked_ref(), "webizen:drive-camera-toggle", move |e| {
        let explicit = event_detail(&e)
            .and_then(|d| detail_str(&d, "mode"))
            .and_then(|m| DriveCameraMode::parse_lossy(&m));
        let prev_pose = s
            .try_borrow()
            .ok()
            .filter(|w| !w.reduced)
            .and_then(|w| super::camera_director::capture_portal_pose(&w.portal));
        let (mode, rig) = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let _ = match explicit {
                Some(m) => {
                    br.vehicle.camera_mode = m;
                    m
                }
                None => br.vehicle.cycle_camera_mode(),
            };
            let rig = br.vehicle.clone();
            let mode = br.vehicle_camera.prepare_mode_cycle(&rig);
            (mode, rig)
        });
        text("native-world-status", &format!("Drive camera: {}.", mode.as_str()));
        if let Ok(mut w) = s.try_borrow_mut() {
            if let Some((from_eye, from_quat)) = prev_pose {
                super::camera_director::begin_mode_transition(
                    from_eye,
                    from_quat,
                    54.0,
                    crate::runtime::vehicle_camera::MODE_CYCLE_TRANSITION_MS as f32,
                );
            }
            sync_vehicle_scene_placements(&mut w, &rig);
            apply_vehicle_camera(&mut w, &rig);
        }
        publish_vehicle_state(&rig);
    })?;

    // CustomEvent: webizen:tour-stop
    let s = state.clone();
    event(win.unchecked_ref(), "webizen:tour-stop", move |e| {
        let Some(detail) = event_detail(&e) else {
            return;
        };
        if let (Some(x), Some(z)) = (detail_f64(&detail, "x"), detail_f64(&detail, "z")) {
            let custom_lbl = detail_str(&detail, "label").unwrap_or_else(|| "Selected station".into());
            let (from_x, from_z) = if current_mode() == MovementMode::WalkExplore {
                let (pos, _, _, _) = super::locomotion::walker_pose();
                (pos[0], pos[2])
            } else {
                s.try_borrow()
                    .map(|w| (w.camera.target[0] as f64, w.camera.target[2] as f64))
                    .unwrap_or((CAMPSITE_SPAWN_X, CAMPSITE_SPAWN_Z))
            };
            let region = PLAY_BRIDGE.with(|b| b.borrow().drive_region.clone());
            let (land_x, land_y, land_z, facing_yaw) = compute_safe_visit_landing(
                x,
                z,
                from_x,
                from_z,
                |px, pz| live_ground_at(px, pz, region.as_deref()),
                |px, pz, r| clamp_outside_camp_obstacles(px, pz, r),
            );
            let rig = PLAY_BRIDGE.with(|b| {
                let mut br = b.borrow_mut();
                if br.vehicle.active {
                    br.vehicle.teleport_to(land_x, land_z, facing_yaw, |px, pz| {
                        live_ground_at(px, pz, region.as_deref())
                    });
                    let rig = br.vehicle.clone();
                    br.vehicle_camera.snap_to_rig(&rig);
                    rig
                } else {
                    br.vehicle.clone()
                }
            });
            if let Ok(mut w) = s.try_borrow_mut() {
                if rig.active {
                    apply_vehicle_scene_placements(&mut w, &rig);
                    apply_vehicle_camera(&mut w, &rig);
                } else if current_mode() == MovementMode::WalkExplore {
                    super::locomotion::place_walker_at(
                        &mut w,
                        land_x,
                        land_y,
                        land_z,
                        facing_yaw as f32,
                        true,
                    );
                } else {
                    w.camera.target = [land_x as f32, (land_y + 1.5) as f32, land_z as f32];
                    w.goal.target = w.camera.target;
                    let _ = set_camera(&mut w);
                }
                let anim_s = PLAY_BRIDGE.with(|b| b.borrow().wildlife_clock_s);
                let _ = apply_player_explorer_placement(&mut w, &rig, anim_s);
                flush_resident_instances(&mut w);
                publish_ewm_state(&mut w);
            }
            publish_vehicle_state(&rig);
            text("native-world-status", &format!("Arrived at {custom_lbl}."));
            return;
        }
        let key = detail_str(&detail, "stop")
            .or_else(|| detail_str(&detail, "id"))
            .or_else(|| detail_str(&detail, "zone"))
            .unwrap_or_default();
        if let Some((x, z, yaw, label)) = resolve_place_coords(&key) {
            let slug = key.trim().trim_start_matches('#').to_ascii_lowercase();
            relocate_to_place(&s, x, z, yaw, label, Some(&slug), true);
        }
    })?;

    // CustomEvent: webizen:pedal-input (mobile touch pedals & steering buttons)
    event(win.unchecked_ref(), "webizen:pedal-input", move |e| {
        let Some(detail) = event_detail(&e) else {
            return;
        };
        PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            if let Some(t) = detail_f64(&detail, "throttle") {
                br.vehicle_pedal.throttle = t.clamp(0.0, 1.0);
            }
            if let Some(bk) = detail_f64(&detail, "brake") {
                br.vehicle_pedal.brake = bk.clamp(0.0, 1.0);
            }
            if let Some(st) = detail_f64(&detail, "steer") {
                br.vehicle_pedal.steer = st.clamp(-1.0, 1.0);
            }
            if let Some(hb) = detail_bool(&detail, "handbrake") {
                br.vehicle_pedal.handbrake = hb;
            }
        });
    })?;

    // CustomEvent: webizen:camp-deploy-toggle
    let s_camp = state.clone();
    event(win.unchecked_ref(), "webizen:camp-deploy-toggle", move |e| {
        let desired = event_detail(&e).and_then(|d| detail_bool(&d, "deployed"));
        let blocked_already = event_detail(&e).and_then(|d| detail_str(&d, "blocked_reason")).is_some();
        if blocked_already {
            return;
        }
        let (res, rig) = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let res = match desired {
                Some(v) => br.vehicle.set_camp_deployed(v),
                None => br.vehicle.toggle_camp_deploy(),
            };
            (res, br.vehicle.clone())
        });
        if let Ok(mut w) = s_camp.try_borrow_mut() {
            sync_vehicle_scene_placements(&mut w, &rig);
        }
        match res {
            Ok(deployed) => text(
                "native-world-status",
                if deployed {
                    "Camp deployed — Jayco beds extended & Starlink online"
                } else {
                    "Camp packed for travel — Jayco wound down & Starlink stowed"
                },
            ),
            Err(reason) => text("native-world-status", reason),
        }
        publish_vehicle_state(&rig);
    })?;

    // CustomEvent: webizen:vehicle-recover
    event(win.unchecked_ref(), "webizen:vehicle-recover", move |_| {
        let rig = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let ground_y = live_ground_at(
                br.vehicle.x,
                br.vehicle.z,
                br.drive_region.as_deref(),
            );
            br.vehicle.recover_upright(ground_y);
            let rig = br.vehicle.clone();
            br.vehicle_camera.snap_to_rig(&rig);
            rig
        });
        publish_vehicle_state(&rig);
    })?;

    // CustomEvent: webizen:rig-select (async fetch /data/ewm/vehicles/<id>.json)
    event(win.unchecked_ref(), "webizen:rig-select", move |e| {
        let Some(rig_id) = event_detail(&e).and_then(|d| detail_str(&d, "rig_id")) else {
            return;
        };
        let safe_id: String = rig_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        if safe_id.is_empty() {
            return;
        }
        spawn_local(async move {
            let url = format!("/data/ewm/vehicles/{safe_id}.json");
            if let Ok(raw_val) = json_file(&url, 128 * 1024).await {
                if let Ok(desc) = VehicleDescriptor::parse_json(&raw_val.to_string()) {
                    let rig = PLAY_BRIDGE.with(|b| {
                        let mut br = b.borrow_mut();
                        br.vehicle.apply_descriptor(&desc);
                        let rig = br.vehicle.clone();
                        br.vehicle_camera = GtaChaseCamera::from_camera_spec(desc.camera.clone());
                        br.vehicle_camera.snap_to_rig(&rig);
                        rig
                    });
                    text("native-world-status", &format!("Selected rig: {}.", desc.title));
                    publish_vehicle_state(&rig);
                }
            }
        });
    })?;

    // Dynamic WASM World-Pack (.q42 + .vibe) auto-boot + zero-JSON 30 cm World Grid runtime (v1.1)
    let dw_boot = PLAY_BRIDGE.with(|b| b.borrow().dynamic_world.clone());
    {
        let s_boot = state.clone();
        let dw_init = dw_boot.clone();
        spawn_local(async move {
            match fetch_and_mount_pack("/data/ewm/packs/civics-welfare/pack.json", &s_boot, &dw_init).await {
                Ok(receipt) => publish_dynamic_world_receipt(&receipt),
                Err(e) => web_sys::console::warn_2(&"dynamic_world boot pack load failed:".into(), &e),
            }
            if let Err(e) = super::world_grid::boot_world_grid_runtime(&s_boot).await {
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
            let url = format!("/data/ewm/packs/{safe_id}/pack.json");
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
            super::ui::emit_custom_event("webizen:journal-update", &journal_summary);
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
            let _ = super::journal::wasm_storage::save_to_local_storage(&dw.journal);
            let dw_receipt = dw.receipt_json();
            let journal_summary = dw.journal.export_summary_event_json();
            drop(dw);
            publish_dynamic_world_receipt(&dw_receipt);
            super::ui::emit_custom_event("webizen:decision-receipt", &decision_receipt.to_event_json());
            super::ui::emit_custom_event("webizen:journal-update", &journal_summary);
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
                super::ui::emit_custom_event("webizen:vibe-result", &outcome);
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
        let raw_json = js_sys::Reflect::get(&detail, &"contribution".into())
            .ok()
            .and_then(|v| js_sys::JSON::stringify(&v).ok())
            .and_then(|s| s.as_string());
        let Some(raw) = raw_json else {
            return;
        };
        if let Ok(contrib) = WorldContribution::from_json(&raw) {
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
                super::ui::emit_custom_event("webizen:contribution-mounted", &mount_receipt);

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
                            let asset = super::Asset {
                                id: format!("social-{}-{}", contrib_id, m.id),
                                url: m.url,
                                colour: [1.0, 1.0, 1.0, 1.0],
                                sha256: m.sha256,
                                placements: vec![super::instances::Placement {
                                    id: format!("social-pl-{}-{}", contrib_id, m.id),
                                    translation: [ax + off[0], ground_y + off[1], az + off[2]],
                                    rotation: [0.0, half.sin(), 0.0, half.cos()],
                                    scale: [m.scale, m.scale, m.scale],
                                }],
                            };
                            let _ = super::dynamic_world::fetch_and_mount_dynamic_mesh(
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
                            let asset = super::Asset {
                                id: format!("social-hmc-{}", contrib_id),
                                url: hmc.url,
                                colour: [1.0, 1.0, 1.0, 1.0],
                                sha256: hmc.sha256,
                                placements: vec![super::instances::Placement {
                                    id: format!("social-pl-hmc-{}", contrib_id),
                                    translation: [ax, ground_y, az],
                                    rotation: [0.0, half.sin(), 0.0, half.cos()],
                                    scale: [1.0, 1.0, 1.0],
                                }],
                            };
                            let _ = super::dynamic_world::fetch_and_mount_dynamic_mesh(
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
        if let Ok(asset) = serde_json::from_str::<super::Asset>(&raw) {
            let s_m = s_asset.clone();
            let dw_m = dw_asset.clone();
            spawn_local(async move {
                if let Ok(rec) = super::dynamic_world::fetch_and_mount_dynamic_mesh(
                    &owner_id, asset, 0, &s_m, &dw_m,
                )
                .await
                {
                    if let Ok(val) = serde_json::to_value(&rec) {
                        super::ui::emit_custom_event("webizen:asset-mounted", &val);
                    }
                }
            });
        }
    })?;

    // CustomEvent: webizen:character-config (select Male/Female SKL1 explorer, name, height scale)
    let s_char = state.clone();
    event(win.unchecked_ref(), "webizen:character-config", move |e| {
        let Some(detail) = event_detail(&e) else {
            return;
        };
        let (rig, anim_s, summary) = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            if let Some(sex_raw) = detail_str(&detail, "sex") {
                let next_sex = if sex_raw.eq_ignore_ascii_case("female") {
                    "female"
                } else {
                    "male"
                };
                if br.player_explorer.sex != next_sex {
                    br.player_explorer.sex = next_sex.into();
                    br.player_explorer.active_clip.clear(); // force clip re-sync on newly active SKL1 rig
                }
            }
            if let Some(name) = detail_str(&detail, "name") {
                if !name.trim().is_empty() {
                    br.player_explorer.name = name.trim().to_string();
                }
            }
            if let Some(hs) = detail_f64(&detail, "height_scale") {
                br.player_explorer.height_scale = hs.clamp(0.88, 1.12);
            }
            let summary = format!(
                "Explorer updated: {} ({}).",
                br.player_explorer.name,
                if br.player_explorer.sex == "female" { "Female" } else { "Male" }
            );
            (br.vehicle.clone(), br.wildlife_clock_s, summary)
        });
        if let Ok(mut w) = s_char.try_borrow_mut() {
            if apply_player_explorer_placement(&mut w, &rig, anim_s) {
                flush_resident_instances(&mut w);
            }
        }
        text("native-world-status", &summary);
    })?;

    // CustomEvent: webizen:character-action (stand, crouch, sit, jump, wave, interact, toggle-perspective)
    let s_act = state.clone();
    event(win.unchecked_ref(), "webizen:character-action", move |e| {
        let Some(action) = event_detail(&e).and_then(|d| detail_str(&d, "action")) else {
            return;
        };
        match action.as_str() {
            "toggle-perspective" => {
                if let Ok(mut w) = s_act.try_borrow_mut() {
                    super::locomotion::toggle_perspective(&mut w);
                }
            }
            "stand" => {
                if is_vehicle_active() {
                    set_vehicle_active(&s_act, Some(false));
                }
                super::locomotion::set_posture(super::locomotion::ExplorerPosture::Standing);
                PLAY_BRIDGE.with(|b| b.borrow_mut().player_explorer.action_override = None);
                text("native-world-status", "Standing ready. WASD walk, Shift run, C crouch, X sit, Space jump.");
            }
            "crouch" => {
                if is_vehicle_active() {
                    set_vehicle_active(&s_act, Some(false));
                }
                if let Ok(mut w) = s_act.try_borrow_mut() {
                    super::locomotion::ensure_walk_mode(&mut w);
                }
                let p = super::locomotion::toggle_crouch();
                PLAY_BRIDGE.with(|b| b.borrow_mut().player_explorer.action_override = None);
                text(
                    "native-world-status",
                    if p == super::locomotion::ExplorerPosture::Crouching {
                        "Crouching. WASD to crouch-walk, C to stand."
                    } else {
                        "Standing up."
                    },
                );
            }
            "sit" => {
                if is_vehicle_active() {
                    set_vehicle_active(&s_act, Some(false));
                }
                if let Ok(mut w) = s_act.try_borrow_mut() {
                    super::locomotion::ensure_walk_mode(&mut w);
                }
                let p = super::locomotion::toggle_sit();
                PLAY_BRIDGE.with(|b| b.borrow_mut().player_explorer.action_override = None);
                text(
                    "native-world-status",
                    if p == super::locomotion::ExplorerPosture::Sitting {
                        "Sitting down. Press X or WASD to stand back up."
                    } else {
                        "Standing up."
                    },
                );
            }
            "jump" => {
                if is_vehicle_active() {
                    set_vehicle_active(&s_act, Some(false));
                }
                if let Ok(mut w) = s_act.try_borrow_mut() {
                    super::locomotion::ensure_walk_mode(&mut w);
                }
                super::locomotion::trigger_jump();
                PLAY_BRIDGE.with(|b| b.borrow_mut().player_explorer.action_override = None);
            }
            "wave" => {
                PLAY_BRIDGE.with(|b| {
                    let mut br = b.borrow_mut();
                    let until = br.wildlife_clock_s + 2.0;
                    br.player_explorer.action_override = Some(("wave".into(), until));
                });
                text("native-world-status", "Waving hello.");
            }
            "interact" => {
                PLAY_BRIDGE.with(|b| {
                    let mut br = b.borrow_mut();
                    let until = br.wildlife_clock_s + 2.2;
                    br.player_explorer.action_override = Some(("interact".into(), until));
                });
                if let Ok(mut w) = s_act.try_borrow_mut() {
                    let _ = interact_nearest(&mut w);
                }
            }
            _ => {}
        }
    })?;

    // CustomEvent: webizen:time-of-day-set (sync bush atmosphere & crepuscular wildlife presence)
    let s_tod = state.clone();
    event(win.unchecked_ref(), "webizen:time-of-day-set", move |e| {
        let Some(raw) = event_detail(&e).and_then(|d| detail_str(&d, "preset")) else {
            return;
        };
        let mapped = match raw.trim().to_ascii_lowercase().as_str() {
            "dawn" | "morning" => super::instruments::species::TimeOfDayPreset::Dawn,
            "midday" | "day" | "noon" => super::instruments::species::TimeOfDayPreset::Midday,
            "golden" | "golden-hour" | "golden_hour" | "afternoon" => {
                super::instruments::species::TimeOfDayPreset::GoldenHour
            }
            "dusk" | "evening" | "night" | "twilight" => {
                super::instruments::species::TimeOfDayPreset::Dusk
            }
            _ => super::instruments::species::TimeOfDayPreset::GoldenHour,
        };
        if let Ok(mut w) = s_tod.try_borrow_mut() {
            super::ui::apply_time_of_day(&mut w, mapped);
            let (rig, anim_s) = PLAY_BRIDGE.with(|b| {
                let br = b.borrow();
                (br.vehicle.clone(), br.wildlife_clock_s)
            });
            if apply_wildlife_scene_placements(&mut w, &rig, anim_s) {
                flush_resident_instances(&mut w);
            }
        }
    })?;

    // CustomEvent: webizen:select-space-path (one-click planetary route from Construct Launch Deck)
    event(win.unchecked_ref(), "webizen:select-space-path", move |e| {
        let Some(path_id) = event_detail(&e).and_then(|d| detail_str(&d, "path_id")) else {
            return;
        };
        let clean = path_id.trim();
        if clean.is_empty() {
            return;
        }
        super::locomotion::with_core_mut(|core| {
            super::space_taxi::ensure_boarded_chase(core);
        });
        if select_charted_path(clean) {
            text(
                "native-world-status",
                &format!("OCS Star Taxi charted route engaged: {clean}. WASD/Arrows yield to free-fly."),
            );
        }
    })?;

    // CustomEvent: webizen:select-weather-regime (live weather regime & sky dome update)
    let s_wx = state.clone();
    event(win.unchecked_ref(), "webizen:select-weather-regime", move |e| {
        let Some(detail) = event_detail(&e) else {
            return;
        };
        let raw = detail_str(&detail, "id")
            .or_else(|| detail_str(&detail, "regime"))
            .or_else(|| detail_str(&detail, "weather"))
            .unwrap_or_default();
        let Some(regime) = parse_weather_regime(&raw) else {
            return;
        };
        let pressure_hpa = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            br.celestial_sky.weather_model_mut().set_regime(regime);
            let p = regime.nominal_pressure_hpa();
            br.celestial_sky.set_barometric_pressure_hpa(p);
            p
        });
        let (sky_preset, clear_color, exposure_ev) = weather_regime_sky_params(regime);
        if let Ok(mut w) = s_wx.try_borrow_mut() {
            w.portal.set_sky_preset(sky_preset);
            w.portal.set_clear_color(
                clear_color[0],
                clear_color[1],
                clear_color[2],
                clear_color[3],
            );
            w.portal.set_exposure_compensation(exposure_ev);
            w.receipt["weather_regime"] = json!({
                "regime": format!("{regime:?}"),
                "label": regime.label_en_au(),
                "pressure_hpa": pressure_hpa,
                "sky_preset": sky_preset,
            });
        }
        text(
            "native-world-status",
            &format!("Weather: {} — {:.0} hPa", regime.label_en_au(), pressure_hpa),
        );
    })?;

    // CustomEvent: webizen:select-era-vehicle (live 3D era vehicle physics & .10d mesh swap)
    let s_era = state.clone();
    event(win.unchecked_ref(), "webizen:select-era-vehicle", move |e| {
        let Some(detail) = event_detail(&e) else {
            return;
        };
        let raw = detail_str(&detail, "id")
            .or_else(|| detail_str(&detail, "vehicle_id"))
            .or_else(|| detail_str(&detail, "slug"))
            .unwrap_or_default();
        let Some(spec) = resolve_era_vehicle_spec(&raw) else {
            return;
        };
        let desc = spec.to_descriptor();
        let rig = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            br.vehicle.apply_descriptor(&desc);
            br.active_era_vehicle_asset_id = spec.asset_id.map(str::to_string);
            let rig = br.vehicle.clone();
            br.vehicle_camera = GtaChaseCamera::from_camera_spec(desc.camera.clone());
            br.vehicle_camera.snap_to_rig(&rig);
            rig
        });
        if let (Some(asset_id), Some(asset_url)) = (spec.asset_id, spec.asset_url) {
            request_era_vehicle_stream(&s_era, asset_id.to_string(), asset_url.to_string());
        } else if let Ok(mut w) = s_era.try_borrow_mut() {
            sync_vehicle_scene_placements(&mut w, &rig);
        }
        publish_vehicle_state(&rig);
        text(
            "native-world-status",
            &format!("Era Vehicle: {}", spec.toast_label),
        );
    })?;

    // Places & Hash Navigation: ensure #community-grounds / Cotter & Community Grounds and
    // named places reliably relocate the camera/avatar to safe dry ground (P0-08).
    for ev_name in ["hashchange", "webizen:manifold-select"] {
        let s_nav = state.clone();
        event(win.unchecked_ref(), ev_name, move |e| {
            let slug = event_detail(&e)
                .and_then(|d| detail_str(&d, "hash").or_else(|| detail_str(&d, "place")))
                .or_else(|| web_sys::window().and_then(|w| w.location().hash().ok()))
                .unwrap_or_default();
            let clean = slug.trim().trim_start_matches('#').to_ascii_lowercase();
            if clean.is_empty() || clean == "earth-solar-orbit" {
                return;
            }
            if let Some((x, z, yaw, label)) = resolve_place_coords(&clean) {
                relocate_to_place(&s_nav, x, z, yaw, label, Some(&clean), true);
            }
        })?;
    }

    // In-World 3D Zone Navigator Listener (B4-02): keeps every zone jump inside the 3D world.
    let s_zone = state.clone();
    event(win.unchecked_ref(), "webizen:navigate-zone", move |e| {
        let Some(detail) = event_detail(&e) else {
            return;
        };
        let zone_raw = detail_str(&detail, "zone_id")
            .or_else(|| detail_str(&detail, "id"))
            .or_else(|| detail_str(&detail, "zone"))
            .unwrap_or_default();
        let zone_key = zone_raw.trim().trim_start_matches('#').to_ascii_lowercase();
        let label = detail_str(&detail, "label")
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                if zone_key.is_empty() {
                    "Coordinate Bookmark".to_string()
                } else {
                    zone_key.replace('-', " ")
                }
            });
        let lat = detail_f64(&detail, "lat");
        let lon = detail_f64(&detail, "lon");

        match zone_key.as_str() {
            "field-studio" | "cotter-field-studio" | "campsite" | "campsite-clearing" => {
                relocate_to_place(
                    &s_zone,
                    CAMPSITE_SPAWN_X,
                    CAMPSITE_SPAWN_Z,
                    CAMPSITE_SPAWN_YAW_RAD,
                    "Field Studio & Camp",
                    Some("field-studio"),
                    true,
                );
            }
            "cotter-campground" | "community-grounds" | "cotter-bend" | "cotter-bend-campground"
            | "community" => {
                relocate_to_place(
                    &s_zone,
                    52.0,
                    148.0,
                    -0.85,
                    "Cotter Campground & Community Grounds",
                    Some("community-grounds"),
                    true,
                );
            }
            "talbingo-jounama" | "talbingo" | "jounama" | "jounama-pondage" => {
                relocate_to_place(
                    &s_zone,
                    18.5,
                    22.0,
                    0.72,
                    "Talbingo / Jounama Pondage",
                    Some("talbingo-jounama"),
                    true,
                );
                text(
                    "native-world-status",
                    "Talbingo / Jounama Pondage (-35.5850°, 148.3000°) — streaming coordinate bookmark",
                );
            }
            "earth-solar-orbit" | "space" | "orbit" | "solar-orbit" => {
                if let Some(win) = web_sys::window() {
                    let _ = win.location().set_hash("#earth-solar-orbit");
                }
                super::ui::emit_custom_event(
                    "webizen:manifold-select",
                    &json!({ "hash": "earth-solar-orbit" }),
                );
                text("native-world-status", "Switching to Earth & Solar Orbit.");
            }
            _ => {
                let (vx, vz, vyaw, vlabel) = resolve_place_coords(&zone_key)
                    .map(|(x, z, y, l)| (x, z, y, l.to_string()))
                    .unwrap_or_else(|| (16.8, 18.3, 0.45, label.clone()));
                relocate_to_place(
                    &s_zone,
                    vx,
                    vz,
                    vyaw,
                    &vlabel,
                    if zone_key.is_empty() { None } else { Some(&zone_key) },
                    true,
                );
                let toast = match (lat, lon) {
                    (Some(la), Some(lo)) => {
                        format!("{label} ({la:.4}°, {lo:.4}°) — streaming coordinate bookmark")
                    }
                    _ => format!("{label} — streaming coordinate bookmark"),
                };
                text("native-world-status", &toast);
            }
        }
    })?;

    // Subject-Aware Anatomy CustomEvents:
    // - webizen:anatomy-toggle (+ legacy webizen:anatomy-xray-toggle)
    // - webizen:anatomy-select-organ (streams discrete humancentrichealth .10d organ onto Tim)
    for ev_name in ["webizen:anatomy-toggle", "webizen:anatomy-xray-toggle"] {
        let s_anat = state.clone();
        event(win.unchecked_ref(), ev_name, move |e| {
            let detail = event_detail(&e);
            let desired_active = detail.as_ref().and_then(|d| detail_bool(d, "active"));
            let explicit_subject = detail
                .as_ref()
                .and_then(|d| detail_str(d, "subject_id").or_else(|| detail_str(d, "subject")));
            let explicit_organ = detail.as_ref().and_then(|d| detail_str(d, "organ"));
            apply_subject_aware_anatomy(&s_anat, desired_active, explicit_subject, explicit_organ);
        })?;
    }

    let s_organ = state.clone();
    event(win.unchecked_ref(), "webizen:anatomy-select-organ", move |e| {
        let detail = event_detail(&e);
        let organ = detail
            .as_ref()
            .and_then(|d| detail_str(d, "organ").or_else(|| detail_str(d, "id")))
            .unwrap_or_else(|| "whole-body-ecorche".to_string());
        apply_subject_aware_anatomy(
            &s_organ,
            Some(true),
            Some(EXPLORER_TIM_SUBJECT_ID.to_string()),
            Some(organ),
        );
    })?;

    // Poet Radial Context Orb Action Handler: executes contextual 3D object actions
    // dispatched from the Radial Context Orb (`webizen:orb-action`).
    let s_orb = state.clone();
    event(win.unchecked_ref(), "webizen:orb-action", move |e| {
        let Some(detail) = event_detail(&e) else {
            return;
        };
        let action = detail_str(&detail, "action")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        let asset_id = detail_str(&detail, "asset_id").unwrap_or_default();
        let label = detail_str(&detail, "label").unwrap_or_default();
        match action.as_str() {
            "drive" => {
                set_vehicle_active(&s_orb, Some(true));
            }
            "hitch" => {
                let (was_hitched, too_far, attached, rig) = PLAY_BRIDGE.with(|b| {
                    let mut br = b.borrow_mut();
                    let was_hitched = br.vehicle.trailer.hitch_attached;
                    let dist_to_trailer = if !br.vehicle.trailer_present {
                        f64::INFINITY
                    } else if br.vehicle.active {
                        br.vehicle.hitch_distance_m()
                    } else {
                        let car_d = br.vehicle.hitch_distance_m();
                        if current_mode() == MovementMode::WalkExplore {
                            let (pos, _, _, _) = super::locomotion::walker_pose();
                            let walk_d = (pos[0] - br.vehicle.trailer.x)
                                .hypot(pos[2] - br.vehicle.trailer.z);
                            car_d.max(walk_d)
                        } else {
                            car_d
                        }
                    };
                    if !was_hitched && dist_to_trailer > 4.5 {
                        return (false, true, false, br.vehicle.clone());
                    }
                    let attached = br.vehicle.toggle_hitch();
                    if attached && br.vehicle.camp_deployed {
                        br.vehicle.camp_deployed = false;
                    }
                    (was_hitched, false, attached, br.vehicle.clone())
                });
                if let Ok(mut w) = s_orb.try_borrow_mut() {
                    sync_vehicle_scene_placements(&mut w, &rig);
                }
                text(
                    "native-world-status",
                    if too_far || (!was_hitched && !attached) {
                        "Move closer to camper hitch."
                    } else if attached {
                        "Camper trailer hitched — stabilizer jacks retracted (+4 cm clearance)."
                    } else {
                        "Camper trailer unhitched — stabilizer jacks lowered."
                    },
                );
                publish_vehicle_state(&rig);
            }
            "pack-camp" => {
                let (res, rig) = PLAY_BRIDGE.with(|b| {
                    let mut br = b.borrow_mut();
                    let res = br.vehicle.toggle_camp_deploy();
                    (res, br.vehicle.clone())
                });
                if let Ok(mut w) = s_orb.try_borrow_mut() {
                    sync_vehicle_scene_placements(&mut w, &rig);
                }
                match res {
                    Ok(deployed) => text(
                        "native-world-status",
                        if deployed {
                            "Camp deployed — Jayco beds extended & Starlink online"
                        } else {
                            "Camp packed for travel — Jayco wound down & Starlink stowed"
                        },
                    ),
                    Err(reason) => text("native-world-status", reason),
                }
                publish_vehicle_state(&rig);
            }
            "lights" => {
                let (on, rig) = PLAY_BRIDGE.with(|b| {
                    let mut br = b.borrow_mut();
                    let on = br.vehicle.toggle_headlights();
                    (on, br.vehicle.clone())
                });
                if let Ok(mut w) = s_orb.try_borrow_mut() {
                    w.receipt["vehicle_headlights"] = json!({
                        "on": on,
                        "vehicle_id": rig.descriptor.id,
                    });
                }
                text(
                    "native-world-status",
                    if on { "Headlights ON" } else { "Headlights OFF" },
                );
                publish_vehicle_state(&rig);
            }
            "anatomy" => {
                let target_subject = if asset_id.is_empty()
                    || is_explorer_tim_subject(&asset_id)
                    || asset_id.to_ascii_lowercase().contains("explorer")
                {
                    Some(EXPLORER_TIM_SUBJECT_ID.to_string())
                } else {
                    Some(asset_id.clone())
                };
                apply_subject_aware_anatomy(&s_orb, Some(true), target_subject, None);
            }
            "rhizosphere" => {
                if let Ok(mut w) = s_orb.try_borrow_mut() {
                    let active = super::locomotion::toggle_rhizosphere_xray(&mut w);
                    PLAY_BRIDGE.with(|b| {
                        b.borrow_mut().rhizosphere_lens.set_active(active, None);
                    });
                    publish_ewm_state(&mut w);
                    text(
                        "native-world-status",
                        if active {
                            "Rhizosphere X-Ray ON — underground root & mycorrhizal network exposed."
                        } else {
                            "Rhizosphere X-Ray OFF."
                        },
                    );
                }
            }
            "inspect" => {
                if let Ok(mut w) = s_orb.try_borrow_mut() {
                    if !asset_id.is_empty() {
                        let placement_id = w
                            .scene
                            .assets
                            .iter()
                            .find(|a| a.id == asset_id)
                            .and_then(|a| a.placements.first())
                            .map(|p| p.id.clone())
                            .unwrap_or_else(|| asset_id.clone());
                        let _ = fill_toolbox(&mut w, &placement_id, &asset_id);
                        if !label.is_empty() {
                            text("native-world-status", &format!("Inspecting {label}."));
                        }
                    } else {
                        let _ = interact_nearest(&mut w);
                    }
                }
            }
            "community-grounds" => {
                relocate_to_place(
                    &s_orb,
                    52.0,
                    148.0,
                    -0.85,
                    "Cotter Campground & Community Grounds",
                    Some("community-grounds"),
                    true,
                );
            }
            _ => {}
        }
    })?;

    // Star Taxi 6-DOF Flight Camera Presets (`webizen:star-taxi-camera`: "chase" | "thruster" | "cockpit")
    let s_taxi_cam = state.clone();
    event(win.unchecked_ref(), "webizen:star-taxi-camera", move |e| {
        let raw_mode = event_detail(&e)
            .and_then(|d| {
                detail_str(&d, "mode")
                    .or_else(|| detail_str(&d, "camera"))
                    .or_else(|| detail_str(&d, "preset"))
            })
            .unwrap_or_else(|| "chase".to_string())
            .trim()
            .to_ascii_lowercase();
        let (mode_key, yaw_off, pitch, zoom, toast) = match raw_mode.as_str() {
            "thruster" | "aft-quarter" | "nozzle" => (
                "thruster",
                0.42_f32,
                0.08_f32,
                6.2_f32,
                "Star Taxi Camera: Thruster Aft-Quarter",
            ),
            "cockpit" | "flight-deck" | "first-person" => (
                "cockpit",
                0.0_f32,
                0.04_f32,
                0.06_f32,
                "Star Taxi Camera: Flight Deck",
            ),
            _ => (
                "chase",
                0.0_f32,
                0.22_f32,
                12.0_f32,
                "Star Taxi Camera: Elevated Chase",
            ),
        };
        PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            br.star_taxi_cam_mode = mode_key.to_string();
            br.star_taxi_cam_yaw_off = yaw_off;
            br.star_taxi_cam_pitch = pitch;
            br.star_taxi_cam_zoom = zoom;
        });
        if let Ok(mut w) = s_taxi_cam.try_borrow_mut() {
            let _ = super::locomotion::set_perspective(&mut w, mode_key != "cockpit");
            let in_local_enu = super::locomotion::current_regime() == ScaleRegime::LocalEnu;
            let boarded_or_flying =
                super::space_taxi::is_boarded() || is_convertible_craft_flying();
            let y_off = if mode_key == "cockpit" {
                0.32_f32
            } else if mode_key == "thruster" {
                0.15_f32
            } else {
                0.45_f32
            };
            let (core_yaw, core_pos) = super::locomotion::with_core_mut(|c| {
                c.fly_zoom = zoom;
                (c.yaw, c.pos)
            });
            // In LocalEnu, aim at the actual Star Taxi world coordinates (`core_pos` when boarded,
            // or the parked Star Taxi pad `[-18.0, taxi_y, 31.0]` when parked) — NEVER `[0, 0.45, 0]`! (`CAM-11`)
            let resolved_target = if !in_local_enu {
                [0.0, y_off, 0.0]
            } else if boarded_or_flying {
                [
                    core_pos[0] as f32,
                    core_pos[1] as f32 + y_off,
                    core_pos[2] as f32,
                ]
            } else {
                [
                    super::space_taxi::TAXI_PARK_X as f32,
                    super::space_taxi::taxi_park_y() as f32 + 1.15 + y_off,
                    super::space_taxi::TAXI_PARK_Z as f32,
                ]
            };
            w.camera.yaw = if !in_local_enu || boarded_or_flying {
                core_yaw + yaw_off
            } else {
                -std::f32::consts::FRAC_PI_2 + yaw_off
            };
            w.camera.pitch = pitch;
            w.camera.zoom = zoom;
            w.camera.target = resolved_target;
            w.goal = w.camera.clone();
            let _ = set_camera(&mut w);
        }
        text("native-world-status", toast);
    })?;

    // Field Guide -> Focus in World (`CAM-05` / `WP-42`): `species::focus_species_in_world` frames
    // the camera cleanly in `ObserveOrbit` at bounding-sphere standoff `d = 1.25 R / sin(fov_min/2)`.
    // On click bubble, update `PLAY_BRIDGE` active-subject metadata and move Tim's background
    // explorer pose safely outside canopy/camp obstacles (`sync_camera = false` so orbit framing
    // is never clobbered and Tim never teleports inside tree trunks).
    let s_visit = state.clone();
    event(doc().unchecked_ref(), "click", move |e| {
        let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        let mut cur = Some(target);
        let mut focus_slug: Option<String> = None;
        while let Some(el) = cur {
            if let Some(slug) = el.get_attribute("data-focus-species") {
                if !slug.is_empty() {
                    focus_slug = Some(slug);
                    break;
                }
            }
            cur = el.parent_element();
        }
        let Some(slug) = focus_slug else {
            return;
        };
        PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let label = br
                .species_entries
                .iter()
                .find(|s| s.slug == slug)
                .map(|s| {
                    if s.vernacular_name.is_empty() {
                        s.scientific_name.clone()
                    } else {
                        format!("{} ({})", s.vernacular_name, s.scientific_name)
                    }
                })
                .unwrap_or_else(|| slug.replace('-', " "));
            br.last_inspected_slug = Some(slug.clone());
            br.active_subject_id = slug;
            br.active_subject_label = label;
        });
        let (from_x, from_z) = {
            let (pos, _, _, _) = super::locomotion::walker_pose();
            (pos[0], pos[2])
        };
        let (region, rig, anim_s) = PLAY_BRIDGE.with(|b| {
            let br = b.borrow();
            (br.drive_region.clone(), br.vehicle.clone(), br.wildlife_clock_s)
        });
        if let Ok(mut w) = s_visit.try_borrow_mut() {
            let [tx, _ty, tz] = w.goal.target;
            let standoff = (w.goal.zoom as f64).clamp(4.5, 22.0);
            let dx = from_x - (tx as f64);
            let dz = from_z - (tz as f64);
            let d = dx.hypot(dz);
            let (ux, uz) = if d > 1.0e-3 {
                (dx / d, dz / d)
            } else {
                (0.0, 1.0)
            };
            let (land_x, land_z) = clamp_outside_camp_obstacles(
                (tx as f64) + ux * standoff,
                (tz as f64) + uz * standoff,
                0.75,
            );
            let land_y = live_ground_at(land_x, land_z, region.as_deref()).max(0.58);
            let facing_yaw = ((tx as f64) - land_x).atan2((tz as f64) - land_z);
            super::locomotion::place_walker_at(
                &mut w,
                land_x,
                land_y,
                land_z,
                facing_yaw as f32,
                false,
            );
            let _ = apply_player_explorer_placement(&mut w, &rig, anim_s);
            flush_resident_instances(&mut w);
        }
    })?;

    // Default Cotter Drive lighting to Golden Hour (warm late-afternoon sun where both bush birds
    // and crepuscular kangaroos/wombats/platypus are visible; switch to Midday to see midday shade rest!)
    if PLAY_BRIDGE.with(|b| b.borrow().drive_region.is_some()) {
        if let Ok(mut w) = state.try_borrow_mut() {
            super::ui::apply_time_of_day(
                &mut w,
                super::instruments::species::TimeOfDayPreset::GoldenHour,
            );
        }
    }

    Ok(())
}

/// Retired standalone RAF registration (`LOOP-01` / `WP-27`): EWM, vehicle physics, and wildlife
/// now run deterministically inside the single `runtime::frame` 60 Hz scheduler via
/// [`tick_ewm_and_vehicles`].
fn start_ewm_state_loop(_state: &Shared) -> Result<(), JsValue> {
    Ok(())
}

thread_local! {
    static LAST_SCENE_LIGHTS_SIG: std::cell::Cell<u64> = const { std::cell::Cell::new(u64::MAX) };
}

fn sync_dynamic_scene_lights(w: &mut World, rig: &VehicleRig, vehicle_active: bool) {
    let tod = super::instruments::species::current_time_of_day();
    let env_scale: f32 = match tod {
        super::instruments::species::TimeOfDayPreset::Dusk => 1.0,
        super::instruments::species::TimeOfDayPreset::GoldenHour
        | super::instruments::species::TimeOfDayPreset::Dawn => 0.45,
        super::instruments::species::TimeOfDayPreset::Midday => 0.0,
    };
    let camp_on = rig.camp_deployed && !rig.trailer.hitch_attached;
    let lights_needed = env_scale > 0.0 || vehicle_active || camp_on;
    let sig = if !lights_needed {
        0u64
    } else {
        let qx = ((rig.x * 20.0).round() as i64) as u64;
        let qz = ((rig.z * 20.0).round() as i64) as u64;
        let qyaw = ((rig.yaw * 100.0).round() as i64) as u64;
        let tod_bits = (env_scale * 100.0).round() as u64;
        qx.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ qz.rotate_left(17)
            ^ qyaw.rotate_left(33)
            ^ (tod_bits << 48)
            ^ (u64::from(vehicle_active) << 58)
            ^ (u64::from(camp_on) << 59)
    };
    let unchanged = LAST_SCENE_LIGHTS_SIG.with(|c| {
        if c.get() == sig {
            true
        } else {
            c.set(sig);
            false
        }
    });
    if unchanged {
        return;
    }
    if !lights_needed {
        w.portal.clear_scene_lights();
        return;
    }

    let mut packed: Vec<f32> = Vec::with_capacity(12 * 8);
    let mut push_light =
        |pos: [f32; 3], range: f32, color: [f32; 3], intensity: f32, dir: [f32; 3], cone: f32| {
            packed.extend_from_slice(&[
                pos[0], pos[1], pos[2], range, color[0], color[1], color[2], intensity, dir[0],
                dir[1], dir[2], cone,
            ]);
        };

    if vehicle_active || env_scale > 0.0 {
        let fwd_x = (-rig.yaw.sin()) as f32;
        let fwd_z = (-rig.yaw.cos()) as f32;
        let right_x = rig.yaw.cos() as f32;
        let right_z = (-rig.yaw.sin()) as f32;
        let base_y = (rig.y as f32) + 0.78;
        let head_int = if vehicle_active {
            4.2
        } else {
            2.2 * env_scale.max(0.25)
        };
        let aim = [fwd_x * 0.99, -0.14, fwd_z * 0.99];
        for side in [-0.72_f32, 0.72_f32] {
            let hx = (rig.x as f32) + fwd_x * 2.15 + right_x * side;
            let hz = (rig.z as f32) + fwd_z * 2.15 + right_z * side;
            push_light([hx, base_y, hz], 34.0, [1.0, 0.96, 0.88], head_int, aim, 0.78);
        }
        let tail_x = (rig.x as f32) - fwd_x * 2.15;
        let tail_z = (rig.z as f32) - fwd_z * 2.15;
        let tail_int = if vehicle_active { 1.15 } else { 0.65 * env_scale };
        if tail_int > 0.05 {
            push_light(
                [tail_x, base_y + 0.08, tail_z],
                6.0,
                [1.0, 0.14, 0.08],
                tail_int,
                [0.0, -1.0, 0.0],
                0.0,
            );
        }
    }

    if camp_on || env_scale > 0.0 {
        let cx = rig.trailer.x as f32;
        let cz = rig.trailer.z as f32;
        let cy = (rig.trailer.y as f32) + 1.65;
        let camp_int = if camp_on { 2.3 } else { 1.45 * env_scale };
        push_light([cx, cy, cz], 11.5, [1.0, 0.76, 0.44], camp_int, [0.0, -1.0, 0.0], 0.0);
    }

    if env_scale > 0.0 {
        let camp_gy = super::locomotion::catchment_height_at(-16.5, 22.0) as f32;
        push_light(
            [-16.5, camp_gy + 1.35, 22.0],
            12.0,
            [1.0, 0.72, 0.38],
            1.9 * env_scale,
            [0.0, -1.0, 0.0],
            0.0,
        );
        for (px, pz) in [(44.0_f64, 138.0_f64), (52.0, 152.0), (60.0, 144.0)] {
            let gy = super::locomotion::catchment_height_at(px, pz) as f32;
            push_light(
                [px as f32, gy + 3.4, pz as f32],
                18.0,
                [1.0, 0.78, 0.46],
                2.2 * env_scale,
                [0.0, -1.0, 0.0],
                0.0,
            );
        }
    }

    w.portal.set_scene_lights_packed(&packed);
}

/// Synchronous per-frame EWM, vehicle, obstacle, and wildlife step called directly from `runtime::frame`.
pub(super) fn tick_ewm_and_vehicles(
    state: &Shared,
    w: &mut World,
    stamp: f64,
    dt_ms: f32,
) -> Result<(), JsValue> {
    let in_local_enu = super::locomotion::current_regime() == ScaleRegime::LocalEnu;
    let mode = current_mode();
    let rhizo = rhizosphere_xray_active();
    let (w_pos_pre, _w_yaw_pre, w_spd_pre, _w_spr_pre, _w_gnd_pre, _w_post_pre, w_dir_pre) =
        super::locomotion::walker_full_state();

    // Step vehicle dynamics & wildlife yield fleet at exact frame rate (`dt_ms`).
    let (vehicle_snapshot, vehicle_active, wall_dt_s, sim_dt_s) = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        let raw_dt = if br.last_vehicle_stamp_ms > 0.0 {
            ((stamp - br.last_vehicle_stamp_ms) * 0.001).clamp(0.0, 3.0)
        } else {
            (dt_ms as f64 * 0.001).clamp(0.0, 0.05)
        };
        let dt_s = if dt_ms.is_finite() && dt_ms > 0.0 {
            (dt_ms as f64 * 0.001).clamp(0.001, 0.05)
        } else {
            raw_dt.min(0.05)
        };
        br.last_vehicle_stamp_ms = stamp;
        if in_local_enu {
            br.wildlife_clock_s += raw_dt.min(0.35);
            if dt_s > 0.0 && (br.vehicle.active || br.vehicle.speed_mps.abs() > 0.02) {
                let input = if br.vehicle.active {
                    combined_vehicle_input(br.vehicle_keys, br.vehicle_pedal)
                } else {
                    VehicleInput {
                        handbrake: true,
                        ..VehicleInput::default()
                    }
                };
                let obstacles = br.vehicle_obstacles.clone();
                if let Some(region) = br.drive_region.clone() {
                    let (x, z) = (br.vehicle.x, br.vehicle.z);
                    let surface = region.surface(x, z);
                    let mut input = input;
                    if br.vehicle.speed_mps < -0.15 && input.throttle >= 0.05 {
                        input.throttle = 0.;
                        input.handbrake = true;
                    } else if br.vehicle.speed_mps.abs() < 0.18
                        && input.throttle < 0.02
                        && input.brake < 0.02
                    {
                        input.handbrake = true;
                    }
                    br.vehicle.step_with_terrain(
                        input,
                        dt_s,
                        |x, z| region.height(x, z),
                        Some(surface),
                        &obstacles,
                    );
                    let rig_for_clamp = br.vehicle.clone();
                    let in_camp_zone = (-45.0..=15.0).contains(&br.vehicle.x)
                        && (5.0..=55.0).contains(&br.vehicle.z);
                    let (cx, cz) = clamp_outside_camp_obstacles_with_rig(
                        br.vehicle.x,
                        br.vehicle.z,
                        1.35,
                        &rig_for_clamp,
                        false,
                        !br.vehicle.trailer.hitch_attached,
                        in_camp_zone,
                    );
                    if (cx - br.vehicle.x).hypot(cz - br.vehicle.z) > 1e-4 {
                        br.vehicle.x = cx;
                        br.vehicle.z = cz;
                        br.vehicle.speed_mps *= 0.25;
                        br.vehicle.vx *= 0.25;
                        br.vehicle.vz *= 0.25;
                    }
                    if !region.contains(br.vehicle.x, br.vehicle.z) {
                        let yaw = br.vehicle.yaw;
                        br.vehicle.teleport_to(x, z, yaw, |x, z| region.height(x, z));
                        br.vehicle.enter();
                    }
                } else {
                    let ground_y = live_ground_at(br.vehicle.x, br.vehicle.z, None);
                    let live_surface = crate::runtime::vehicle::surface_type_at(
                        br.vehicle.x,
                        br.vehicle.z,
                        ground_y,
                    );
                    br.vehicle.step_with_terrain(
                        input,
                        dt_s,
                        |x, z| live_ground_at(x, z, None),
                        Some(live_surface),
                        &obstacles,
                    );
                    let rig_for_clamp = br.vehicle.clone();
                    let (cx, cz) = clamp_outside_camp_obstacles_with_rig(
                        br.vehicle.x,
                        br.vehicle.z,
                        1.35,
                        &rig_for_clamp,
                        false,
                        !br.vehicle.trailer.hitch_attached,
                        true,
                    );
                    if (cx - br.vehicle.x).hypot(cz - br.vehicle.z) > 1e-4 {
                        br.vehicle.x = cx;
                        br.vehicle.z = cz;
                        br.vehicle.speed_mps *= 0.25;
                        br.vehicle.vx *= 0.25;
                        br.vehicle.vz *= 0.25;
                    }
                }
                let grade_pct = (br.vehicle.pitch_rad.tan() * 100.0).clamp(-30.0, 30.0);
                br.vehicle.step_thermal(dt_s, grade_pct, input.throttle, 22.0);
                let pos_enu = [br.vehicle.x, br.vehicle.z];
                br.plenum.frame_counter = br.plenum.frame_counter.wrapping_add(1);
                if let Some(delta) = br.floating_origin.recenter_quantized_if_needed(pos_enu) {
                    br.plenum.rebase_count = br.plenum.rebase_count.saturating_add(1);
                    br.plenum.last_rebase_delta = Some(delta);
                }
            }
            // Step ambient peaceful wildlife Catmull-Rom splines & yield corridor continuously (`WP-28`).
            if dt_s > 0.0 {
                let (yield_pos, yield_vel, safety_r) = if br.vehicle.active
                    || br.vehicle.speed_mps.abs() > 0.02
                {
                    let vx = -br.vehicle.yaw.sin() * br.vehicle.speed_mps;
                    let vz = -br.vehicle.yaw.cos() * br.vehicle.speed_mps;
                    ([br.vehicle.x, br.vehicle.z], [vx, vz], 2.4)
                } else if mode == MovementMode::WalkExplore {
                    (
                        [w_pos_pre[0], w_pos_pre[2]],
                        [w_dir_pre[0] * w_spd_pre, w_dir_pre[1] * w_spd_pre],
                        1.4,
                    )
                } else {
                    ([br.vehicle.x, br.vehicle.z], [0.0, 0.0], 2.0)
                };
                let _ = br.wildlife.step(dt_s, yield_pos, yield_vel, safety_r);
            }
        }
        (br.vehicle.clone(), br.vehicle.active, raw_dt, dt_s)
    });

    let (actively_walking, explorer_moved_or_posed, env_instances_moved) = if in_local_enu {
        let phys_delta = super::hmc_physics::step_pontoon_and_sway(stamp * 0.001, 3.2);
        let physics_moved = super::hmc_physics::apply_physics_placements_to_assets(
            &phys_delta,
            &mut w.scene.assets,
        );
        let cam_alt_m = ((w.camera.target[1] as f64) + (w.camera.zoom as f64)).max(0.0);
        let world_grid_moved = super::world_grid::tick_world_grid_with_live_plenum_in_world(
            state,
            w,
            w.camera.target[0] as f64,
            w.camera.target[2] as f64,
            cam_alt_m,
        );
        sync_dynamic_scene_lights(w, &vehicle_snapshot, vehicle_active);
        if mode == MovementMode::WalkExplore && !vehicle_active {
            let is_field_studio = PLAY_BRIDGE.with(|b| b.borrow().drive_region.is_none());
            super::locomotion::with_core_mut(|core| {
                let (cx, cz) = clamp_outside_camp_obstacles_with_rig(
                    core.pos[0],
                    core.pos[2],
                    0.42,
                    &vehicle_snapshot,
                    true,
                    true,
                    is_field_studio,
                );
                if (cx - core.pos[0]).hypot(cz - core.pos[2]) > 1e-4 {
                    core.pos[0] = cx;
                    core.pos[2] = cz;
                }
            });
        }
        let (w_pos, w_yaw, walk_speed, _w_sprint, w_grounded, w_posture, _) =
            super::locomotion::walker_full_state();
        let explorer_sig = PLAY_BRIDGE.with(|b| {
            let br = b.borrow();
            let act_tag = br
                .player_explorer
                .action_override
                .as_ref()
                .map(|(a, _)| a.clone())
                .unwrap_or_default();
            let p_code = match w_posture {
                super::locomotion::ExplorerPosture::Standing => 0u8,
                super::locomotion::ExplorerPosture::Crouching => 1u8,
                super::locomotion::ExplorerPosture::Sitting => 2u8,
            } | if !w_grounded { 4u8 } else { 0u8 };
            (
                (w_pos[0] * 100.0).round() as i64,
                (w_pos[1] * 100.0).round() as i64,
                (w_pos[2] * 100.0).round() as i64,
                (w_yaw * 100.0).round() as i32,
                p_code,
                act_tag,
            )
        });
        let changed = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            let changed = br.last_explorer_sig != explorer_sig;
            if changed {
                br.last_explorer_sig = explorer_sig;
            }
            changed
        });
        let walking =
            mode == MovementMode::WalkExplore && (walk_speed > 0.02 || !w_grounded || changed);
        (walking, changed, physics_moved || world_grid_moved)
    } else {
        w.portal.clear_scene_lights();
        LAST_SCENE_LIGHTS_SIG.with(|c| c.set(0));
        (false, false, false)
    };
    let _ = explorer_moved_or_posed;

    let act_snap = if in_local_enu {
        super::proximity_scheduler::ensure_vibe_policy_streamed();
        let (cam_t, cam_yaw, cam_pitch) = (w.camera.target, w.camera.yaw, w.camera.pitch);
        let (vis_pos, explicit_spd) = if vehicle_active {
            (
                [vehicle_snapshot.x, vehicle_snapshot.y, vehicle_snapshot.z],
                vehicle_snapshot.speed_mps.abs(),
            )
        } else if mode == MovementMode::WalkExplore {
            let (wp, _, ws, _, _, _, _) = super::locomotion::walker_full_state();
            (wp, ws)
        } else {
            let fwd_x = -(cam_yaw as f64).sin();
            let fwd_z = -(cam_yaw as f64).cos();
            (
                [
                    (cam_t[0] as f64) - fwd_x * 7.5,
                    cam_t[1] as f64,
                    (cam_t[2] as f64) - fwd_z * 7.5,
                ],
                0.0,
            )
        };
        let snap = super::proximity_scheduler::step_visitor_activity(
            wall_dt_s,
            vis_pos,
            cam_yaw,
            cam_pitch,
            explicit_spd,
            vehicle_active || is_convertible_craft_flying(),
        );
        let cam_agl = PLAY_BRIDGE.with(|b| {
            let br = b.borrow();
            let gy = live_ground_at(vis_pos[0], vis_pos[2], br.drive_region.as_deref());
            (vis_pos[1] - gy).max((cam_t[1] as f64) - gy)
        });
        let announce = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            if cam_agl > 18.0 {
                false
            } else if snap.encounter_emergence >= 0.28 && !br.last_encounter_announced {
                br.last_encounter_announced = true;
                true
            } else {
                if snap.encounter_emergence < 0.04 {
                    br.last_encounter_announced = false;
                }
                false
            }
        });
        if announce && super::instances::historical_epoch_year().is_none() {
            text(
                "native-world-status",
                "Quiet bush clearing — a magpie family and eastern grey kangaroos have come out to forage and play.",
            );
        }
        Some(snap)
    } else {
        None
    };

    let encounter_animating = act_snap
        .as_ref()
        .map(|sn| sn.encounter_emergence > 0.002)
        .unwrap_or(false);
    let (
        should_publish,
        should_animate_wildlife,
        should_publish_vehicle,
        vehicle_mode_changed,
        camp_anim_dirty,
        last_asset_count,
        last_upload_parts,
    ) = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        let veh_changed = vehicle_active != br.last_vehicle_active;
        let camp_target = if vehicle_snapshot.camp_deployed
            && !vehicle_snapshot.trailer.hitch_attached
        {
            1.0_f64
        } else {
            0.0_f64
        };
        let camp_step = (wall_dt_s * 2.4).clamp(0.01, 0.25);
        let prev_t = br.camp_deploy_t;
        if (br.camp_deploy_t - camp_target).abs() <= camp_step {
            br.camp_deploy_t = camp_target;
        } else if br.camp_deploy_t < camp_target {
            br.camp_deploy_t += camp_step;
        } else {
            br.camp_deploy_t -= camp_step;
        }
        let camp_changed = vehicle_snapshot.camp_deployed != br.last_camp_deployed
            || (br.camp_deploy_t - prev_t).abs() > 1e-5;
        br.last_camp_deployed = vehicle_snapshot.camp_deployed;
        let pub_now = mode != br.last_mode
            || rhizo != br.last_rhizosphere_active
            || veh_changed
            || (stamp - br.last_publish_ms) >= 500.0;
        let has_cotter_fauna = !br.wildlife_homes.is_empty();
        let anim_now = if !in_local_enu {
            false
        } else if vehicle_active || actively_walking {
            (stamp - br.last_wildlife_sync_ms) >= 40.0
        } else if encounter_animating {
            (stamp - br.last_wildlife_sync_ms) >= 75.0
        } else if has_cotter_fauna {
            (stamp - br.last_wildlife_sync_ms) >= 180.0
        } else {
            false
        };
        // Throttle `publish_vehicle_state` JSON/JS bridge writes to 10 Hz (`100 ms`) instead of 60 Hz (`LOOP-02`).
        let veh_pub = in_local_enu
            && (veh_changed
                || pub_now
                || (vehicle_active && (stamp - br.last_vehicle_publish_ms) >= 100.0));
        if veh_pub {
            br.last_vehicle_publish_ms = stamp;
        }
        (
            pub_now,
            anim_now,
            veh_pub,
            veh_changed,
            camp_changed || br.last_scene_asset_count == 0,
            br.last_scene_asset_count,
            br.last_upload_part_count,
        )
    });

    if should_publish {
        if let Some(ref sn) = act_snap {
            super::proximity_scheduler::publish_proximity_telemetry(sn);
        }
    }
    if should_publish_vehicle {
        publish_vehicle_state(&vehicle_snapshot);
    }

    let parts_len = w
        .upload
        .get("parts")
        .and_then(Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);
    let scene_assets_changed = in_local_enu
        && !w.upload.is_null()
        && (w.scene.assets.len() != last_asset_count || parts_len != last_upload_parts);

    if (in_local_enu
        && (vehicle_active
            || actively_walking
            || should_animate_wildlife
            || env_instances_moved
            || camp_anim_dirty
            || scene_assets_changed))
        || should_publish
    {
        let mut instances_dirty = env_instances_moved;
        if in_local_enu {
            if w.ewm.is_some() && super::stream::upload_has_catchment_terrain(&w.upload) {
                request_local_jayco_stream(state, w);
                request_local_explorer_stream(state, w);
                request_local_river_habitat_stream(state, w);
                request_local_ambient_wildlife_stream(state, w);
            }
            let cur_assets_len = w.scene.assets.len();
            let cur_upload_parts = w
                .upload
                .get("parts")
                .and_then(Value::as_array)
                .map(Vec::len)
                .unwrap_or(0);
            let need_asset_sync = !w.upload.is_null()
                && (cur_assets_len != last_asset_count || cur_upload_parts != last_upload_parts);
            if need_asset_sync {
                PLAY_BRIDGE.with(|b| {
                    let mut br = b.borrow_mut();
                    br.last_scene_asset_count = cur_assets_len;
                    br.last_upload_part_count = cur_upload_parts;
                });
            }
            if vehicle_active {
                instances_dirty |= apply_vehicle_scene_placements(w, &vehicle_snapshot);
                apply_vehicle_camera_dt(w, &vehicle_snapshot, sim_dt_s);
            } else if vehicle_mode_changed || camp_anim_dirty || need_asset_sync {
                instances_dirty |= apply_vehicle_scene_placements(w, &vehicle_snapshot);
            }
            if should_animate_wildlife {
                let anim_s = PLAY_BRIDGE.with(|b| {
                    let mut br = b.borrow_mut();
                    br.last_wildlife_sync_ms = stamp;
                    br.wildlife_clock_s
                });
                instances_dirty |= apply_wildlife_scene_placements(w, &vehicle_snapshot, anim_s);
                instances_dirty |= apply_player_explorer_placement(w, &vehicle_snapshot, anim_s);
            } else if actively_walking {
                let anim_s = PLAY_BRIDGE.with(|b| b.borrow().wildlife_clock_s);
                instances_dirty |= apply_player_explorer_placement(w, &vehicle_snapshot, anim_s);
            }
            if instances_dirty {
                flush_resident_instances(w);
            }
        }
        if should_publish {
            PLAY_BRIDGE.with(|b| {
                b.borrow_mut().last_publish_ms = stamp;
            });
            publish_ewm_state(w);
        }
    }
    Ok(())
}

const PLAY_ZOOM: f32 = 16.0;
const PLAY_PITCH_FLOOR: f32 = 0.35;
const PLAY_STATUS: &str = "Interactive field mode active. WASD moves the explorer; click an item to inspect authored actions, or press Escape to return to overview.";
const OBSERVE_STATUS: &str = "Explore the spatial model. Your chosen path changes the presentation, never your rights.";
const EMPTY_COPY: &str = "Nothing to do with this yet.";
const PICK_SLOP_FRAC: f32 = 0.12;
const PICK_SLOP_MIN: f32 = 48.0;
const PICK_SLOP_MAX: f32 = 160.0;

pub(super) struct CabinHudLive {
    pub boarded_craft: Option<String>,
    pub regime: &'static str,
    pub active_ocs_frame: String,
    pub frame_usri: Option<String>,
    pub path_id: Option<String>,
    pub copilot_line: Option<String>,
}

pub(super) fn cabin_hud_live() -> CabinHudLive {
    let regime = super::locomotion::current_regime().as_str();
    PLAY_BRIDGE.with(|b| {
        let br = b.borrow();
        let boarded_craft = if br.convertible_craft.flight_enabled {
            Some(br.convertible_craft.spec.craft_slug.clone())
        } else {
            super::space_taxi::boarded_craft().map(str::to_string)
        };
        let frame_usri = br
            .ocs_tree
            .get(&br.active_ocs_frame)
            .map(|n| n.usri.clone());
        let (path_id, copilot_line) = match br.path_player.as_ref() {
            Some(p) => (
                p.selected_id().map(str::to_string),
                p.copilot_line().map(str::to_string),
            ),
            None => (None, None),
        };
        CabinHudLive {
            boarded_craft,
            regime,
            active_ocs_frame: br.active_ocs_frame.clone(),
            frame_usri,
            path_id,
            copilot_line,
        }
    })
}

pub(super) fn charted_path_picker_entries() -> Vec<(String, String)> {
    PLAY_BRIDGE.with(|b| {
        b.borrow()
            .path_player
            .as_ref()
            .map(|p| {
                p.picker_entries()
                    .into_iter()
                    .map(|e| (e.id, e.label))
                    .collect()
            })
            .unwrap_or_default()
    })
}

pub(super) fn select_charted_path(id: &str) -> bool {
    PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        let Some(player) = br.path_player.as_mut() else {
            return id.is_empty();
        };
        if id.is_empty() {
            player.clear();
            true
        } else {
            player.select(id).is_ok()
        }
    })
}

/// SPACE-10: GPU-instance Earth/Moon/Sun/Starman when `ScaleRegime != LocalEnu`.
/// LocalEnu stows those Enhancement placements; first-paint identities are untouched.
fn apply_celestial_scene_placements(w: &mut World, space_clock_s: f64) -> bool {
    if w.upload.is_null() {
        return false;
    }
    if !w
        .scene
        .assets
        .iter()
        .any(|a| super::celestial_bodies::is_celestial_mesh_id(&a.id))
    {
        return false;
    }
    let regime = super::locomotion::current_regime();
    let (core_pos, altitude_m) = if current_mode() == MovementMode::ObserveOrbit {
        let alt = w
            .receipt
            .get("locomotion")
            .and_then(|l| l.get("altitude_m"))
            .and_then(Value::as_f64)
            .unwrap_or_else(|| (w.camera.target[1] as f64).max(0.0));
        ([0.0, alt, 0.0], alt)
    } else {
        super::locomotion::with_core_mut(|core| (core.pos, core.altitude_m()))
    };
    let instances = PLAY_BRIDGE.with(|b| {
        let br = b.borrow();
        if regime == ScaleRegime::LocalEnu {
            Vec::new()
        } else {
            let camera_world = if (regime == ScaleRegime::HeliocentricIcrf
                || regime == ScaleRegime::GalacticCosmos)
                && br.convertible_craft.space_seeded_for_heliocentric
            {
                WorldPos64::new(
                    br.convertible_craft.space_pos_m[0],
                    br.convertible_craft.space_pos_m[1],
                    br.convertible_craft.space_pos_m[2],
                )
            } else if regime == ScaleRegime::PlanetaryWgs84
                && br.convertible_craft.space_seeded_for_planetary
            {
                WorldPos64::new(
                    br.convertible_craft.space_pos_m[0],
                    br.convertible_craft.space_pos_m[1],
                    br.convertible_craft.space_pos_m[2],
                )
            } else {
                super::celestial_bodies::chase_space_camera_world(&br.ocs_tree, core_pos, altitude_m)
                    .0
            };
            super::celestial_bodies::instance_celestial_bodies(&br.ocs_tree, camera_world, regime)
        }
    });
    let mut changed = false;
    for asset in &mut w.scene.assets {
        if !super::celestial_bodies::is_celestial_mesh_id(&asset.id) {
            continue;
        }
        let next = instances.iter().find(|inst| inst.mesh_id == asset.id).map(|inst| {
            super::celestial_bodies::horizon_gpu_placement_with_spin(
                inst,
                altitude_m,
                regime,
                space_clock_s,
            )
        });
        let (id, translation, rotation, scale) = match next {
            Some(p) => (p.id, p.translation, p.rotation, p.scale),
            None => (
                format!("stowed-{}", asset.id),
                [0.0, -500.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [0.01, 0.01, 0.01],
            ),
        };
        if asset.placements.is_empty() {
            asset.placements.push(super::instances::Placement {
                id,
                translation,
                rotation,
                scale,
            });
            changed = true;
        } else {
            let p = &mut asset.placements[0];
            if p.translation != translation || p.rotation != rotation || p.scale != scale {
                p.id = id;
                p.translation = translation;
                p.rotation = rotation;
                p.scale = scale;
                changed = true;
            }
        }
    }
    w.receipt["celestial_instances"] = json!(instances
        .iter()
        .map(|inst| inst.id)
        .collect::<Vec<_>>());
    w.receipt["celestial_regime"] = json!(regime.as_str());
    changed
}

#[cfg(target_arch = "wasm32")]
fn celestial_has_id(w: &World, id: &str) -> bool {
    let Some(arr) = w.celestial_js_assets.as_ref() else {
        return false;
    };
    for idx in 0..arr.length() {
        let item = arr.get(idx);
        if let Ok(val) = js_sys::Reflect::get(&item, &JsValue::from_str("id")) {
            if val.as_string().as_deref() == Some(id) {
                return true;
            }
        }
    }
    false
}

/// Range-in celestial Enhancement `.10d` + live `ocs-star-taxi` when the visitor leaves LocalEnu.
/// Meshes are not part of the wasm compile and are not fetched at woodland boot.
fn request_celestial_stream(state: &Shared, w: &World) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (state, w);
    }
    #[cfg(target_arch = "wasm32")]
    {
        let regime = super::locomotion::current_regime();
        if regime == ScaleRegime::LocalEnu {
            return;
        }
        let mut missing: Vec<Asset> = Vec::new();
        if super::space_taxi::is_boarded()
            && !celestial_has_id(w, super::space_taxi::PLAYABLE_SLUG)
        {
            let existing = w
                .scene
                .assets
                .iter()
                .find(|a| a.id == super::space_taxi::PLAYABLE_SLUG);
            let sha256 = existing.map(|a| a.sha256.clone()).unwrap_or_default();
            let url = existing
                .map(|a| a.url.clone())
                .unwrap_or_else(|| "/poiesis/ocs-star-taxi/dist/ocs-star-taxi.10d".to_string());
            missing.push(Asset {
                id: super::space_taxi::PLAYABLE_SLUG.to_string(),
                url,
                colour: [1.0, 1.0, 1.0, 1.0],
                sha256,
                placements: Vec::new(),
            });
        }
        if super::space_taxi::is_boarded()
            && !celestial_has_id(w, super::space_taxi::EVA_PILOT_SLUG)
        {
            let existing = w
                .scene
                .assets
                .iter()
                .find(|a| a.id == super::space_taxi::EVA_PILOT_SLUG);
            let sha256 = existing.map(|a| a.sha256.clone()).unwrap_or_default();
            let url = existing
                .map(|a| a.url.clone())
                .unwrap_or_else(|| super::space_taxi::EVA_PILOT_URL.to_string());
            missing.push(Asset {
                id: super::space_taxi::EVA_PILOT_SLUG.to_string(),
                url,
                colour: [1.0, 1.0, 1.0, 1.0],
                sha256,
                placements: Vec::new(),
            });
        }
        if !celestial_has_id(w, super::space_taxi::BOOSTER_PLUME_SLUG) {
            let existing = w
                .scene
                .assets
                .iter()
                .find(|a| a.id == super::space_taxi::BOOSTER_PLUME_SLUG);
            let sha256 = existing.map(|a| a.sha256.clone()).unwrap_or_default();
            let url = existing
                .map(|a| a.url.clone())
                .unwrap_or_else(|| super::space_taxi::BOOSTER_PLUME_URL.to_string());
            missing.push(Asset {
                id: super::space_taxi::BOOSTER_PLUME_SLUG.to_string(),
                url,
                colour: [1.0, 1.0, 1.0, 1.0],
                sha256,
                placements: Vec::new(),
            });
        }
        let (prop_attachments, chassis_prefix, flying_craft) = PLAY_BRIDGE.with(|b| {
            let br = b.borrow();
            let s = &br.convertible_craft.spec;
            (
                vec![
                    (s.pods_slug.clone(), s.pods_url.clone()),
                    (s.ion_plume_slug.clone(), s.ion_plume_url.clone()),
                    (s.warp_bubble_slug.clone(), s.warp_bubble_url.clone()),
                    (s.nav_guide_slug.clone(), s.nav_guide_url.clone()),
                ],
                s.chassis_asset_prefix.clone(),
                br.convertible_craft.flight_enabled,
            )
        });
        for (slug, default_url) in prop_attachments {
            if !celestial_has_id(w, &slug) {
                let existing = w.scene.assets.iter().find(|a| a.id == slug);
                let sha256 = existing.map(|a| a.sha256.clone()).unwrap_or_default();
                let url = existing.map(|a| a.url.clone()).unwrap_or(default_url);
                missing.push(Asset {
                    id: slug,
                    url,
                    colour: [1.0, 1.0, 1.0, 1.0],
                    sha256,
                    placements: Vec::new(),
                });
            }
        }
        if flying_craft {
            for car_part in w
                .scene
                .assets
                .iter()
                .filter(|a| a.id.starts_with(&chassis_prefix))
            {
                if !celestial_has_id(w, &car_part.id) {
                    missing.push(Asset {
                        id: car_part.id.clone(),
                        url: car_part.url.clone(),
                        colour: car_part.colour,
                        sha256: car_part.sha256.clone(),
                        placements: Vec::new(),
                    });
                }
            }
        }
        for spec in super::celestial_bodies::bodies_for_regime(regime) {
            if spec.mesh_id != super::celestial_bodies::MESH_EARTH_ATMOSPHERE
                && !celestial_has_id(w, spec.mesh_id)
            {
                missing.push(spec.to_scene_asset());
            }
        }
        let attempted = PLAY_BRIDGE.with(|b| b.borrow().celestial_stream_attempted.clone());
        missing.retain(|a| !attempted.contains(&a.id));
        if missing.is_empty() {
            return;
        }
        // Cap per-dispatch celestial mount batch so entering `#earth-solar-orbit` never wedges the main thread.
        const MAX_CELESTIAL_BATCH: usize = 4;
        if missing.len() > MAX_CELESTIAL_BATCH {
            missing.truncate(MAX_CELESTIAL_BATCH);
        }
        let inflight = PLAY_BRIDGE.with(|b| b.borrow().celestial_stream_inflight);
        if inflight {
            return;
        }
        PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            br.celestial_stream_inflight = true;
            for asset in &missing {
                br.celestial_stream_attempted.insert(asset.id.clone());
            }
        });
        let s = state.clone();
        let dw = PLAY_BRIDGE.with(|b| b.borrow().dynamic_world.clone());
        wasm_bindgen_futures::spawn_local(async move {
            for asset in missing {
                match super::dynamic_world::fetch_and_mount_dynamic_mesh(
                    "space-camp-celestial",
                    asset,
                    0,
                    &s,
                    &dw,
                )
                .await
                {
                    Ok(rec) => {
                        web_sys::console::log_1(&super::err(format!(
                            "celestial {} uploaded_to_portal={} bytes={}",
                            rec.id, rec.uploaded_to_portal, rec.bytes
                        )));
                    }
                    Err(error) => web_sys::console::warn_1(&error),
                }
            }
            PLAY_BRIDGE.with(|b| b.borrow_mut().celestial_stream_inflight = false);
        });
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn request_local_pilot_stream(_state: &Shared, _w: &World) {}

#[cfg(target_arch = "wasm32")]
fn request_local_pilot_stream(state: &Shared, w: &World) {
    let has_scene_asset = w
        .scene
        .assets
        .iter()
        .any(|a| a.id == super::space_taxi::EVA_PILOT_SLUG);
    let mounted = if w.resident_js_assets.is_some() {
        has_scene_asset && super::dynamic_world::resident_has_id(w, super::space_taxi::EVA_PILOT_SLUG)
    } else if has_scene_asset {
        let in_upload = w
            .upload
            .get("parts")
            .and_then(Value::as_array)
            .map(|parts| {
                parts.iter().any(|p| {
                    p.get("id").and_then(Value::as_str) == Some(super::space_taxi::EVA_PILOT_SLUG)
                })
            })
            .unwrap_or(false);
        let queued_for_ewm = w.ewm.is_some()
            && w.scene.assets.iter().any(|a| {
                a.id == super::space_taxi::EVA_PILOT_SLUG && !a.sha256.is_empty()
            });
        in_upload || queued_for_ewm
    } else {
        false
    };
    if mounted {
        return;
    }
    let inflight = PLAY_BRIDGE.with(|b| b.borrow().local_pilot_stream_inflight);
    if inflight {
        return;
    }
    PLAY_BRIDGE.with(|b| b.borrow_mut().local_pilot_stream_inflight = true);
    let s = state.clone();
    let dw = PLAY_BRIDGE.with(|b| b.borrow().dynamic_world.clone());
    let asset = Asset {
        id: super::space_taxi::EVA_PILOT_SLUG.to_string(),
        url: super::space_taxi::EVA_PILOT_URL.to_string(),
        colour: [1.0, 1.0, 1.0, 1.0],
        sha256: String::new(),
        placements: Vec::new(),
    };
    wasm_bindgen_futures::spawn_local(async move {
        match super::dynamic_world::fetch_and_mount_dynamic_mesh(
            "space-camp-local",
            asset,
            0,
            &s,
            &dw,
        )
        .await
        {
            Ok(rec) => {
                web_sys::console::log_1(&super::err(format!(
                    "local pilot {} uploaded_to_portal={} bytes={}",
                    rec.id, rec.uploaded_to_portal, rec.bytes
                )));
            }
            Err(error) => web_sys::console::warn_1(&error),
        }
        PLAY_BRIDGE.with(|b| b.borrow_mut().local_pilot_stream_inflight = false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn request_local_plume_stream(_state: &Shared, _w: &World) {}

#[cfg(target_arch = "wasm32")]
fn request_local_plume_stream(state: &Shared, w: &World) {
    let has_scene_asset = w
        .scene
        .assets
        .iter()
        .any(|a| a.id == super::space_taxi::BOOSTER_PLUME_SLUG);
    let mounted = if w.resident_js_assets.is_some() {
        has_scene_asset && super::dynamic_world::resident_has_id(w, super::space_taxi::BOOSTER_PLUME_SLUG)
    } else if has_scene_asset {
        let in_upload = w
            .upload
            .get("parts")
            .and_then(Value::as_array)
            .map(|parts| {
                parts.iter().any(|p| {
                    p.get("id").and_then(Value::as_str) == Some(super::space_taxi::BOOSTER_PLUME_SLUG)
                })
            })
            .unwrap_or(false);
        let queued_for_ewm = w.ewm.is_some()
            && w.scene.assets.iter().any(|a| {
                a.id == super::space_taxi::BOOSTER_PLUME_SLUG && !a.sha256.is_empty()
            });
        in_upload || queued_for_ewm
    } else {
        false
    };
    if mounted {
        return;
    }
    let inflight = PLAY_BRIDGE.with(|b| b.borrow().local_plume_stream_inflight);
    if inflight {
        return;
    }
    PLAY_BRIDGE.with(|b| b.borrow_mut().local_plume_stream_inflight = true);
    let s = state.clone();
    let dw = PLAY_BRIDGE.with(|b| b.borrow().dynamic_world.clone());
    let asset = Asset {
        id: super::space_taxi::BOOSTER_PLUME_SLUG.to_string(),
        url: super::space_taxi::BOOSTER_PLUME_URL.to_string(),
        colour: [1.0, 1.0, 1.0, 1.0],
        sha256: String::new(),
        placements: Vec::new(),
    };
    wasm_bindgen_futures::spawn_local(async move {
        let _ = super::dynamic_world::fetch_and_mount_dynamic_mesh(
            "space-camp-local",
            asset,
            0,
            &s,
            &dw,
        )
        .await;
        PLAY_BRIDGE.with(|b| b.borrow_mut().local_plume_stream_inflight = false);
    });
}

fn upsert_single_placement(
    asset: &mut Asset,
    placement_id: &str,
    translation: [f64; 3],
    rotation: [f64; 4],
    scale: [f64; 3],
) -> bool {
    if asset.placements.is_empty() {
        asset.placements.push(super::instances::Placement {
            id: placement_id.to_string(),
            translation,
            rotation,
            scale,
        });
        return true;
    }
    let p = &mut asset.placements[0];
    if p.translation != translation || p.rotation != rotation || p.scale != scale {
        p.id = placement_id.to_string();
        p.translation = translation;
        p.rotation = rotation;
        p.scale = scale;
        return true;
    }
    false
}

fn space_taxi_flight_rotation(
    core_yaw: f32,
    core_pitch: f32,
    keys_up: bool,
    keys_down: bool,
) -> [f64; 4] {
    let rot_y = core_yaw as f64 + std::f64::consts::PI;
    let key_climb = if keys_up { 0.24 } else { 0.0 } - if keys_down { 0.24 } else { 0.0 };
    let look_climb = -(core_pitch as f64 - super::space_taxi::CHASE_PITCH as f64);
    let pitch_x = -(look_climb * 0.45 + key_climb).clamp(-0.38, 0.38);
    quat_yaw_pitch_roll(rot_y, pitch_x, 0.0)
}

fn apply_space_taxi_placement(
    w: &mut World,
    in_local_enu: bool,
    boarded: bool,
    third_person: bool,
    core_pos: [f64; 3],
    core_yaw: f32,
    core_pitch: f32,
    keys_up: bool,
    keys_down: bool,
) -> bool {
    let Some(asset) = w
        .scene
        .assets
        .iter_mut()
        .find(|a| a.id == super::space_taxi::PLAYABLE_SLUG)
    else {
        return false;
    };
    let (translation, rotation, scale) = if !in_local_enu {
        if third_person {
            (
                [0.0, -0.50, 0.0],
                space_taxi_flight_rotation(core_yaw, core_pitch, keys_up, keys_down),
                [1.0, 1.0, 1.0],
            )
        } else {
            (
                [0.0, -500.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [0.01, 0.01, 0.01],
            )
        }
    } else if boarded {
        if third_person {
            (
                [core_pos[0], core_pos[1] - 0.55, core_pos[2]],
                space_taxi_flight_rotation(core_yaw, core_pitch, keys_up, keys_down),
                [1.0, 1.0, 1.0],
            )
        } else {
            (
                [core_pos[0], core_pos[1] - 500.0, core_pos[2]],
                [0.0, 0.0, 0.0, 1.0],
                [0.01, 0.01, 0.01],
            )
        }
    } else {
        (
            [
                super::space_taxi::TAXI_PARK_X,
                super::space_taxi::taxi_park_y(),
                super::space_taxi::TAXI_PARK_Z,
            ],
            [0.0, -0.7071067811865476, 0.0, 0.7071067811865476],
            [1.0, 1.0, 1.0],
        )
    };
    upsert_single_placement(asset, super::space_taxi::PLAYABLE_SLUG, translation, rotation, scale)
}

fn apply_eva_pilot_placement(
    w: &mut World,
    in_local_enu: bool,
    boarded: bool,
    third_person: bool,
    core_pos: [f64; 3],
    core_yaw: f32,
    core_pitch: f32,
    keys_up: bool,
    keys_down: bool,
) -> bool {
    let Some(asset) = w
        .scene
        .assets
        .iter_mut()
        .find(|a| a.id == super::space_taxi::EVA_PILOT_SLUG)
    else {
        return false;
    };
    let (translation, rotation, scale) = if !in_local_enu {
        if third_person {
            (
                [0.0, -0.50, 0.0],
                space_taxi_flight_rotation(core_yaw, core_pitch, keys_up, keys_down),
                [1.0, 1.0, 1.0],
            )
        } else {
            (
                [0.0, -500.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [0.01, 0.01, 0.01],
            )
        }
    } else if boarded && third_person {
        (
            [core_pos[0], core_pos[1] - 0.55, core_pos[2]],
            space_taxi_flight_rotation(core_yaw, core_pitch, keys_up, keys_down),
            [1.0, 1.0, 1.0],
        )
    } else {
        (
            [core_pos[0], core_pos[1] - 500.0, core_pos[2]],
            [0.0, 0.0, 0.0, 1.0],
            [0.01, 0.01, 0.01],
        )
    };
    upsert_single_placement(asset, super::space_taxi::EVA_PILOT_SLUG, translation, rotation, scale)
}

fn apply_booster_plume_placement(
    w: &mut World,
    in_local_enu: bool,
    boarded: bool,
    third_person: bool,
    core_pos: [f64; 3],
    core_yaw: f32,
    core_pitch: f32,
    keys_fwd: bool,
    keys_back: bool,
    keys_up: bool,
    keys_down: bool,
    keys_sprint: bool,
    space_clock_s: f64,
) -> bool {
    let Some(asset) = w
        .scene
        .assets
        .iter_mut()
        .find(|a| a.id == super::space_taxi::BOOSTER_PLUME_SLUG)
    else {
        return false;
    };
    let stow_pos = if in_local_enu {
        [core_pos[0], core_pos[1] - 500.0, core_pos[2]]
    } else {
        [0.0, -500.0, 0.0]
    };
    let Some(scale) = super::space_taxi::booster_plume_scale(
        boarded,
        third_person,
        keys_fwd,
        keys_back,
        keys_up,
        keys_down,
        keys_sprint,
        space_clock_s,
    ) else {
        return upsert_single_placement(
            asset,
            super::space_taxi::BOOSTER_PLUME_SLUG,
            stow_pos,
            [0.0, 0.0, 0.0, 1.0],
            [0.01, 0.01, 0.01],
        );
    };
    let base = if in_local_enu {
        [core_pos[0], core_pos[1] - 0.55, core_pos[2]]
    } else {
        [0.0, -0.50, 0.0]
    };
    let rotation = space_taxi_flight_rotation(core_yaw, core_pitch, keys_up, keys_down);
    // Keep nozzle base anchored at local z = -2.05 m inside the twin aft rocket bells under Z scaling.
    let nozzle_shift = quat_rotate(rotation, [0.0, 0.0, -2.05 * (1.0 - scale[2])]);
    let translation = [
        base[0] + nozzle_shift[0],
        base[1] + nozzle_shift[1],
        base[2] + nozzle_shift[2],
    ];
    upsert_single_placement(
        asset,
        super::space_taxi::BOOSTER_PLUME_SLUG,
        translation,
        rotation,
        scale,
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn request_local_river_habitat_stream(_state: &Shared, _w: &World) {}

#[cfg(target_arch = "wasm32")]
fn request_local_river_habitat_stream(state: &Shared, w: &World) {
    if super::locomotion::current_regime() != ScaleRegime::LocalEnu {
        return;
    }
    // Cotter GIS region already embeds its own 129 river boulder/cobble/riffle placements in scene.json
    let is_gis_region = PLAY_BRIDGE.with(|b| b.borrow().drive_region.is_some());
    if is_gis_region {
        return;
    }
    const BOULDER_ID: &str = "catchment-river-granite-boulder";
    const COBBLE_ID: &str = "catchment-river-cobble-bar";
    const RIFFLE_ID: &str = "catchment-river-riffle-rocks";

    let all_mounted = [BOULDER_ID, COBBLE_ID, RIFFLE_ID].iter().all(|slug| {
        let has = w.scene.assets.iter().any(|a| a.id == *slug);
        if w.resident_js_assets.is_some() {
            has && super::dynamic_world::resident_has_id(w, slug)
        } else {
            has
        }
    });
    if all_mounted {
        return;
    }
    let inflight_or_done = PLAY_BRIDGE.with(|b| {
        let br = b.borrow();
        br.local_river_habitat_inflight || br.local_river_habitat_attempted
    });
    if inflight_or_done {
        return;
    }
    PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        br.local_river_habitat_inflight = true;
        br.local_river_habitat_attempted = true;
    });

    let mut boulder_pl = Vec::new();
    let mut cobble_pl = Vec::new();
    let mut riffle_pl = Vec::new();
    let z_stations = [
        -235.0_f64, -205.0, -175.0, -145.0, -118.0, -92.0, -68.0, -48.0, -34.0, -26.0, -16.0, -8.5,
        36.0, 46.0, 60.0, 74.0, 98.0, 126.0, 158.0, 192.0, 226.0,
    ];
    for (idx, &z) in z_stations.iter().enumerate() {
        let rx = super::locomotion::catchment_river_x(z);
        let rx_next = super::locomotion::catchment_river_x(z + 4.0);
        let yaw = (rx_next - rx).atan2(4.0);
        let side = if idx % 2 == 0 { -1.0 } else { 1.0 };
        let lat = if idx % 4 == 1 { 0.8 * side } else { 4.2 * side };
        let bx = rx + lat;
        let by = super::locomotion::catchment_height_at(bx, z).max(0.08);
        let sc = 0.72 + ((idx * 37) % 10) as f64 * 0.065;
        let q = quat_yaw_pitch_roll(yaw + (idx as f64) * 0.55, 0.0, 0.0);
        boulder_pl.push(super::instances::Placement {
            id: format!("creek-boulder-{idx}"),
            translation: [bx, by, z],
            rotation: q,
            scale: [sc, sc * 0.92, sc],
        });

        if idx % 3 == 0 {
            let cx = rx - side * 3.8;
            let cy = super::locomotion::catchment_height_at(cx, z).max(0.14);
            let q_bar = quat_yaw_pitch_roll(yaw, 0.0, 0.0);
            cobble_pl.push(super::instances::Placement {
                id: format!("creek-cobble-bar-{idx}"),
                translation: [cx, cy, z],
                rotation: q_bar,
                scale: [1.05, 0.90, 1.05],
            });
        }
        if idx % 2 == 1 {
            let q_rif = quat_yaw_pitch_roll(yaw, 0.0, 0.0);
            riffle_pl.push(super::instances::Placement {
                id: format!("creek-riffle-{idx}"),
                translation: [rx, 0.22, z],
                rotation: q_rif,
                scale: [0.95, 0.95, 0.95],
            });
        }
    }

    let assets = vec![
        Asset {
            id: BOULDER_ID.to_string(),
            url: "/intenteco/cotter-river-riparian-substrate/dist/variants/river-granite-boulder-cluster.10d".to_string(),
            colour: [1.0, 1.0, 1.0, 1.0],
            sha256: String::new(),
            placements: boulder_pl,
        },
        Asset {
            id: COBBLE_ID.to_string(),
            url: "/intenteco/cotter-river-riparian-substrate/dist/variants/river-cobble-shingle-bar.10d".to_string(),
            colour: [1.0, 1.0, 1.0, 1.0],
            sha256: String::new(),
            placements: cobble_pl,
        },
        Asset {
            id: RIFFLE_ID.to_string(),
            url: "/intenteco/cotter-river-riparian-substrate/dist/variants/river-riffle-foam-rocks.10d".to_string(),
            colour: [1.0, 1.0, 1.0, 1.0],
            sha256: String::new(),
            placements: riffle_pl,
        },
    ];
    let s = state.clone();
    let dw = PLAY_BRIDGE.with(|b| b.borrow().dynamic_world.clone());
    wasm_bindgen_futures::spawn_local(async move {
        for asset in assets {
            let _ = super::dynamic_world::fetch_and_mount_dynamic_mesh(
                "river-habitat-local",
                asset,
                0,
                &s,
                &dw,
            )
            .await;
        }
        PLAY_BRIDGE.with(|b| b.borrow_mut().local_river_habitat_inflight = false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn request_local_jayco_stream(_state: &Shared, _w: &mut World) {}

#[cfg(target_arch = "wasm32")]
fn request_local_jayco_stream(state: &Shared, w: &mut World) {
    if super::locomotion::current_regime() != ScaleRegime::LocalEnu {
        return;
    }
    const JAYCO_ID: &str = "jayco-1980s-vintage-camper";
    const JAYCO_URL: &str =
        "/poiesis/jayco-vintage-windup-camper/dist/variants/jayco-1980s-vintage-camper-36903009079c.10d";

    if w.resident_js_assets.is_none() && w.ewm.is_none() {
        return;
    }
    let already_uploaded = uploaded_ids(w)
        .map(|ids| ids.contains(JAYCO_ID))
        .unwrap_or(false)
        || (w.ewm.is_some() && w.scene.assets.iter().any(|a| a.id == JAYCO_ID));
    if already_uploaded {
        PLAY_BRIDGE.with(|b| b.borrow_mut().jayco_mesh_streamed = true);
        return;
    }
    let already_started = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        if br.jayco_mesh_streamed {
            true
        } else {
            br.jayco_mesh_streamed = true;
            false
        }
    });
    if already_started {
        return;
    }

    // In EWM streaming mode, ensure `jayco-1980s-vintage-camper` is pinned in the active
    // Field Studio selection & place base so `spawn_catchment_streaming_loop` uploads it to `w.portal`.
    if let Some(ewm) = w.ewm.as_mut() {
        if !ewm.selection.ids.iter().any(|id| id == JAYCO_ID) {
            ewm.selection.ids.push(JAYCO_ID.to_string());
        }
        let target_place = if ewm.selection.place_id.is_empty() {
            "field-studio"
        } else {
            ewm.selection.place_id.as_str()
        };
        let first_paint = ewm.catalog.first_paint.clone();
        for place in &mut ewm.catalog.places {
            if place.id == "field-studio" || place.id == target_place {
                if place.base.is_empty() {
                    place.base = first_paint.clone();
                }
                if !place.base.iter().any(|id| id == JAYCO_ID) {
                    place.base.push(JAYCO_ID.to_string());
                }
            }
        }
    }

    let (jayco_x, jayco_z, camper_ground_y) = PLAY_BRIDGE.with(|b| {
        let br = b.borrow();
        let x = -20.6_f64;
        let z = 27.2_f64;
        let y = live_ground_at(x, z, br.drive_region.as_deref()) + 0.06;
        (x, z, y)
    });
    let asset = Asset {
        id: JAYCO_ID.to_string(),
        url: JAYCO_URL.to_string(),
        colour: [1.0, 1.0, 1.0, 1.0],
        sha256: String::new(),
        placements: vec![super::instances::Placement {
            id: "camp-jayco-1980s-vintage-camper".to_string(),
            translation: [jayco_x, camper_ground_y, jayco_z],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0, 1.0, 1.0],
        }],
    };
    let s = state.clone();
    let dw = PLAY_BRIDGE.with(|b| b.borrow().dynamic_world.clone());
    wasm_bindgen_futures::spawn_local(async move {
        if super::dynamic_world::fetch_and_mount_dynamic_mesh(
            "field-studio-jayco",
            asset,
            2980,
            &s,
            &dw,
        )
        .await
        .is_ok()
        {
            let rig = PLAY_BRIDGE.with(|b| b.borrow().vehicle.clone());
            if let Ok(mut w) = s.try_borrow_mut() {
                sync_vehicle_scene_placements(&mut w, &rig);
            }
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn request_local_explorer_stream(_state: &Shared, _w: &World) {}

#[cfg(target_arch = "wasm32")]
fn request_local_explorer_stream(state: &Shared, w: &World) {
    if super::locomotion::current_regime() != ScaleRegime::LocalEnu {
        return;
    }
    if w.resident_js_assets.is_none() && w.ewm.is_none() {
        return;
    }
    const EXPLORERS: [(&str, &str); 2] = [
        (
            "player-explorer-male",
            "/poiesis/field-studio-explorer-kit/dist/variants/explorer-male-v3-skl1-8645eee1a005.10d",
        ),
        (
            "player-explorer-female",
            "/poiesis/field-studio-explorer-kit/dist/variants/explorer-female-v3-skl1-dcdeb30eca08.10d",
        ),
    ];
    let mut missing: Vec<Asset> = Vec::new();
    for (slug, url) in EXPLORERS {
        let has_scene_asset = w.scene.assets.iter().any(|a| a.id == slug);
        let mounted = if w.resident_js_assets.is_some() {
            has_scene_asset && super::dynamic_world::resident_has_id(w, slug)
        } else {
            has_scene_asset
        };
        if !mounted {
            missing.push(Asset {
                id: slug.to_string(),
                url: url.to_string(),
                colour: [1.0, 1.0, 1.0, 1.0],
                sha256: String::new(),
                placements: vec![super::instances::Placement {
                    id: slug.to_string(),
                    translation: [0.0, -60.0, 0.0],
                    rotation: [0.0, 0.0, 0.0, 1.0],
                    scale: [0.001, 0.001, 0.001],
                }],
            });
        }
    }
    if missing.is_empty() {
        return;
    }
    let inflight = PLAY_BRIDGE.with(|b| b.borrow().local_explorer_stream_inflight);
    if inflight {
        return;
    }
    PLAY_BRIDGE.with(|b| b.borrow_mut().local_explorer_stream_inflight = true);
    let s = state.clone();
    let dw = PLAY_BRIDGE.with(|b| b.borrow().dynamic_world.clone());
    wasm_bindgen_futures::spawn_local(async move {
        for asset in missing {
            let _ = super::dynamic_world::fetch_and_mount_dynamic_mesh(
                "space-camp-local",
                asset,
                0,
                &s,
                &dw,
            )
            .await;
        }
        PLAY_BRIDGE.with(|b| b.borrow_mut().local_explorer_stream_inflight = false);
    });
}

fn resolve_explorer_tim_pose() -> ([f64; 3], f64, f64, bool) {
    let mode = current_mode();
    let (walk_pos, walk_yaw, _, _, _, _, _) = super::locomotion::walker_full_state();
    PLAY_BRIDGE.with(|b| {
        let br = b.borrow();
        let scale_h = br.player_explorer.height_scale.clamp(0.88, 1.12);
        let region = br.drive_region.as_deref();
        if br.vehicle.active {
            (
                [br.vehicle.x, br.vehicle.y, br.vehicle.z],
                br.vehicle.yaw + std::f64::consts::PI,
                scale_h,
                true,
            )
        } else if mode == MovementMode::WalkExplore {
            let gy = live_ground_at(walk_pos[0], walk_pos[2], region);
            (
                [walk_pos[0], gy, walk_pos[2]],
                (walk_yaw as f64) + std::f64::consts::PI,
                scale_h,
                false,
            )
        } else {
            let (stand_x, stand_z) = if region.is_some() {
                let right_x = br.vehicle.yaw.cos();
                let right_z = -br.vehicle.yaw.sin();
                (br.vehicle.x + right_x * 1.85, br.vehicle.z + right_z * 1.85)
            } else {
                (-17.85, 28.45)
            };
            let gy = live_ground_at(stand_x, stand_z, region);
            ([stand_x, gy, stand_z], br.player_explorer.facing_yaw, scale_h, false)
        }
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn request_humancentrichealth_anatomy_stream(
    _state: &Shared,
    _w: &World,
    _organ: &str,
    _target_pos: [f64; 3],
    _target_yaw: f64,
    _scale_h: f64,
) {
}

#[cfg(target_arch = "wasm32")]
fn request_humancentrichealth_anatomy_stream(
    state: &Shared,
    w: &World,
    organ: &str,
    target_pos: [f64; 3],
    target_yaw: f64,
    scale_h: f64,
) {
    let organ_label = clean_anatomy_organ_slug(organ).replace('-', " ");
    let specs = humancentrichealth_asset_specs(organ);
    let allowlist = super::admission::default_allowlist();
    let rot = quat_yaw_pitch_roll(target_yaw, 0.0, 0.0);
    let mut to_stream: Vec<Asset> = Vec::new();
    let mut all_mounted = true;

    for (asset_id, url) in specs {
        if !super::admission::is_allowed_asset_url(&url, &allowlist) {
            let msg = format!("Anatomical organ URL blocked by source allowlist ({organ_label}).");
            text("native-anatomy-organ-status", &msg);
            text("native-world-status", &msg);
            return;
        }
        let has_scene_asset = w.scene.assets.iter().any(|a| a.id == asset_id);
        let mounted = if w.resident_js_assets.is_some() {
            has_scene_asset && super::dynamic_world::resident_has_id(w, &asset_id)
        } else {
            has_scene_asset
        };
        if mounted {
            continue;
        }
        all_mounted = false;
        let already_inflight = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            if br.anatomy_stream_inflight.contains(&asset_id) {
                true
            } else {
                br.anatomy_stream_inflight.insert(asset_id.clone());
                false
            }
        });
        if already_inflight {
            continue;
        }
        to_stream.push(Asset {
            id: asset_id.clone(),
            url,
            colour: [1.0, 1.0, 1.0, 1.0],
            sha256: humancentrichealth_expected_sha256(&asset_id).to_string(),
            placements: vec![super::instances::Placement {
                id: asset_id,
                translation: target_pos,
                rotation: rot,
                scale: [scale_h, scale_h, scale_h],
            }],
        });
    }

    if all_mounted {
        text(
            "native-anatomy-organ-status",
            &format!("Active anatomical focus: {organ_label}"),
        );
        return;
    }
    if to_stream.is_empty() {
        return;
    }
    text(
        "native-anatomy-organ-status",
        &format!("Streaming anatomical organ ({organ_label})..."),
    );
    let s = state.clone();
    let dw = PLAY_BRIDGE.with(|b| b.borrow().dynamic_world.clone());
    wasm_bindgen_futures::spawn_local(async move {
        let mut any_err = false;
        for asset in to_stream {
            let aid = asset.id.clone();
            let res = super::dynamic_world::fetch_and_mount_dynamic_mesh(
                "humancentrichealth-anatomy",
                asset,
                0,
                &s,
                &dw,
            )
            .await;
            PLAY_BRIDGE.with(|b| {
                b.borrow_mut().anatomy_stream_inflight.remove(&aid);
            });
            if res.is_err() {
                any_err = true;
            }
        }
        if !any_err {
            let (rig, anim_s) = PLAY_BRIDGE.with(|b| {
                let br = b.borrow();
                (br.vehicle.clone(), br.wildlife_clock_s)
            });
            if let Ok(mut w) = s.try_borrow_mut() {
                let _ = apply_player_explorer_placement(&mut w, &rig, anim_s);
                flush_resident_instances(&mut w);
            }
            let ok_msg = format!("Active anatomical focus: {organ_label}");
            text("native-anatomy-organ-status", &ok_msg);
        } else {
            let err_msg = format!(
                "Could not load anatomical organ ({organ_label}) — check connection or select another system."
            );
            text("native-anatomy-organ-status", &err_msg);
            text("native-world-status", &err_msg);
        }
    });
}

fn apply_subject_aware_anatomy(
    state: &Shared,
    desired_active: Option<bool>,
    explicit_subject: Option<String>,
    explicit_organ: Option<String>,
) {
    let next_active =
        desired_active.unwrap_or_else(|| !super::locomotion::anatomy_xray_active());

    let (subject_id, subject_label, organ, rig, anim_s, species_focus_pos, species_has_rhizo) =
        PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            if let Some(raw_sub) = explicit_subject {
                let clean = raw_sub.trim().to_ascii_lowercase();
                if is_explorer_tim_subject(&clean) {
                    br.active_subject_id = EXPLORER_TIM_SUBJECT_ID.into();
                    br.active_subject_label = EXPLORER_TIM_SUBJECT_LABEL.into();
                } else {
                    let label = br
                        .species_entries
                        .iter()
                        .find(|s| s.slug == clean)
                        .map(|s| {
                            if s.vernacular_name.is_empty() {
                                s.scientific_name.clone()
                            } else {
                                format!("{} ({})", s.vernacular_name, s.scientific_name)
                            }
                        })
                        .unwrap_or_else(|| clean.replace('-', " "));
                    br.active_subject_id = clean;
                    br.active_subject_label = label;
                }
            } else if explicit_organ.is_some() || is_explorer_tim_subject(&br.active_subject_id) {
                br.active_subject_id = EXPLORER_TIM_SUBJECT_ID.into();
                br.active_subject_label = EXPLORER_TIM_SUBJECT_LABEL.into();
            }

            if let Some(raw_org) = explicit_organ {
                br.active_anatomy_organ = clean_anatomy_organ_slug(&raw_org);
            }

            let is_tim_now = is_explorer_tim_subject(&br.active_subject_id);
            let sub_id = if is_tim_now {
                EXPLORER_TIM_SUBJECT_ID.to_string()
            } else {
                br.active_subject_id.clone()
            };
            let sub_label = if is_tim_now {
                EXPLORER_TIM_SUBJECT_LABEL.to_string()
            } else {
                br.active_subject_label.clone()
            };
            let org = br.active_anatomy_organ.clone();
            let species_pos = if !is_tim_now {
                br.last_inspected_placement
                    .as_ref()
                    .and_then(|pid| br.placements.iter().find(|p| &p.id == pid))
                    .or_else(|| br.placements.iter().find(|p| p.slug == sub_id))
                    .map(|p| p.pos)
            } else {
                None
            };
            let has_rhizo = if !is_tim_now {
                br.species_entries
                    .iter()
                    .find(|s| s.slug == sub_id)
                    .map(|s| s.rhizosphere_url.is_some())
                    .unwrap_or(false)
            } else {
                false
            };
            (
                sub_id,
                sub_label,
                org,
                br.vehicle.clone(),
                br.wildlife_clock_s,
                species_pos,
                has_rhizo,
            )
        });

    let is_tim = is_explorer_tim_subject(&subject_id);
    let payload = if is_tim {
        json!({
            "active": next_active,
            "kind": "personal",
            "taxon": "tim-homo-sapiens",
            "subject_id": EXPLORER_TIM_SUBJECT_ID,
            "subject_label": EXPLORER_TIM_SUBJECT_LABEL,
            "label": EXPLORER_TIM_SUBJECT_LABEL,
            "species_class": "homo-sapiens-male",
            "organ": organ,
            "custody": "sanctuary-private",
            "clinical_gate": "held-pending-qualified-review",
        })
    } else {
        json!({
            "active": next_active,
            "kind": "species",
            "subject_id": subject_id,
            "subject_label": subject_label,
            "label": subject_label,
            "species_class": "species",
            "organ": serde_json::Value::Null,
            "custody": "sanctuary-private",
            "clinical_gate": "held-pending-qualified-review",
        })
    };

    if let Ok(mut w) = state.try_borrow_mut() {
        super::locomotion::set_anatomy_xray(&mut w, next_active);
        html_class(next_active, "anatomy-xray");
        if next_active {
            w.portal.set_tensor_projection_enabled(true);
            if is_tim {
                let (tim_pos, tim_yaw, scale_h, is_driving) = resolve_explorer_tim_pose();
                if !is_driving {
                    if current_mode() == MovementMode::WalkExplore
                        && !super::locomotion::third_person_active()
                    {
                        super::locomotion::set_perspective(&mut w, true);
                    }
                    w.goal.target = [
                        tim_pos[0] as f32,
                        (tim_pos[1] + 1.05) as f32,
                        tim_pos[2] as f32,
                    ];
                    w.goal.zoom = w.goal.zoom.clamp(2.2, 3.6);
                }
                request_humancentrichealth_anatomy_stream(
                    state, &w, &organ, tim_pos, tim_yaw, scale_h,
                );
            } else {
                if species_has_rhizo {
                    super::locomotion::set_rhizosphere_xray(&mut w, true);
                }
                if let Some(pos) = species_focus_pos {
                    w.goal.target = [pos[0], pos[1] + 1.0, pos[2]];
                    w.goal.zoom = w.goal.zoom.clamp(2.5, 6.0);
                }
            }
        } else {
            w.portal
                .set_tensor_projection_enabled(super::locomotion::rhizosphere_xray_active());
        }
        w.receipt["anatomy_dyad"] = payload.clone();
        let _ = apply_player_explorer_placement(&mut w, &rig, anim_s);
        flush_resident_instances(&mut w);
    }

    super::ui::emit_custom_event("webizen:anatomy-state", &payload);
}

#[cfg(not(target_arch = "wasm32"))]
fn request_local_ambient_wildlife_stream(_state: &Shared, _w: &World) {}

#[cfg(target_arch = "wasm32")]
fn request_local_ambient_wildlife_stream(state: &Shared, w: &World) {
    if super::locomotion::current_regime() != ScaleRegime::LocalEnu {
        return;
    }
    if w.resident_js_assets.is_none() && w.ewm.is_none() {
        return;
    }
    // Skip if a primary scene SKL1/SKL2 fauna pack is already loaded in this scene
    if w.scene
        .assets
        .iter()
        .any(|a| {
            !a.id.starts_with("ambient-")
                && !a.id.contains("explorer")
                && !a.url.contains("explorer-")
                && (a.url.contains("skl1") || a.url.contains("skl2"))
        })
    {
        return;
    }
    let snap = super::proximity_scheduler::current_activity_snapshot();
    if !snap.should_prefetch_wildlife {
        return;
    }
    let candidates = [
        (
            snap.policy.magpie_slug.clone(),
            snap.policy.magpie_url.clone(),
            snap.policy.magpie_sha256.clone(),
        ),
        (
            snap.policy.kangaroo_graze_slug.clone(),
            snap.policy.kangaroo_graze_url.clone(),
            snap.policy.kangaroo_graze_sha256.clone(),
        ),
        (
            snap.policy.kangaroo_play_slug.clone(),
            snap.policy.kangaroo_play_url.clone(),
            snap.policy.kangaroo_play_sha256.clone(),
        ),
    ];
    let mut missing: Vec<Asset> = Vec::new();
    for (slug, url, sha256) in candidates {
        if slug.is_empty() || url.is_empty() {
            continue;
        }
        let has_scene_asset = w.scene.assets.iter().any(|a| a.id == slug);
        let mounted = if w.resident_js_assets.is_some() {
            has_scene_asset && super::dynamic_world::resident_has_id(w, &slug)
        } else {
            has_scene_asset
        };
        if !mounted {
            missing.push(Asset {
                id: slug.clone(),
                url,
                colour: [1.0, 1.0, 1.0, 1.0],
                sha256,
                placements: vec![super::instances::Placement {
                    id: format!("{slug}-0"),
                    translation: [0.0, -60.0, 0.0],
                    rotation: [0.0, 0.0, 0.0, 1.0],
                    scale: [0.001, 0.001, 0.001],
                }],
            });
        }
    }
    if missing.is_empty() {
        return;
    }
    let inflight_or_done = PLAY_BRIDGE.with(|b| {
        let br = b.borrow();
        br.local_ambient_wildlife_inflight || br.local_ambient_wildlife_attempted
    });
    if inflight_or_done {
        return;
    }
    PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        br.local_ambient_wildlife_inflight = true;
        br.local_ambient_wildlife_attempted = true;
    });
    let s = state.clone();
    let dw = PLAY_BRIDGE.with(|b| b.borrow().dynamic_world.clone());
    wasm_bindgen_futures::spawn_local(async move {
        for asset in missing {
            let _ = super::dynamic_world::fetch_and_mount_dynamic_mesh(
                "ambient-wildlife-local",
                asset,
                0,
                &s,
                &dw,
            )
            .await;
        }
        PLAY_BRIDGE.with(|b| b.borrow_mut().local_ambient_wildlife_inflight = false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn request_local_propulsion_kit_stream(_state: &Shared, _w: &World) {}

#[cfg(target_arch = "wasm32")]
fn request_local_propulsion_kit_stream(state: &Shared, w: &World) {
    let attachments = PLAY_BRIDGE.with(|b| {
        let s = &b.borrow().convertible_craft.spec;
        vec![
            (s.pods_slug.clone(), s.pods_url.clone()),
            (s.ion_plume_slug.clone(), s.ion_plume_url.clone()),
            (s.warp_bubble_slug.clone(), s.warp_bubble_url.clone()),
            (s.nav_guide_slug.clone(), s.nav_guide_url.clone()),
        ]
    });
    let mut missing: Vec<Asset> = Vec::new();
    for (slug, url) in attachments {
        let has_scene_asset = w.scene.assets.iter().any(|a| a.id == slug);
        let mounted = if w.resident_js_assets.is_some() {
            has_scene_asset && super::dynamic_world::resident_has_id(w, &slug)
        } else {
            has_scene_asset
        };
        if !mounted {
            missing.push(Asset {
                id: slug,
                url,
                colour: [1.0, 1.0, 1.0, 1.0],
                sha256: String::new(),
                placements: Vec::new(),
            });
        }
    }
    if missing.is_empty() {
        return;
    }
    let inflight = PLAY_BRIDGE.with(|b| b.borrow().local_propulsion_stream_inflight);
    if inflight {
        return;
    }
    PLAY_BRIDGE.with(|b| b.borrow_mut().local_propulsion_stream_inflight = true);
    let s = state.clone();
    let dw = PLAY_BRIDGE.with(|b| b.borrow().dynamic_world.clone());
    wasm_bindgen_futures::spawn_local(async move {
        for asset in missing {
            let _ = super::dynamic_world::fetch_and_mount_dynamic_mesh(
                "space-camp-local",
                asset,
                0,
                &s,
                &dw,
            )
            .await;
        }
        PLAY_BRIDGE.with(|b| b.borrow_mut().local_propulsion_stream_inflight = false);
    });
}

#[allow(clippy::too_many_arguments)]
fn apply_convertible_craft_and_propulsion_placements(
    w: &mut World,
    in_local_enu: bool,
    spec: &crate::propulsion::CraftPropulsionSpec,
    craft_flying: bool,
    conversion_t: f64,
    hover_offset: f64,
    bank_roll_rad: f64,
    taxi_boarded: bool,
    third_person: bool,
    stage: crate::propulsion::PropulsionStage,
    warp_bubble_t: f64,
    core_pos: [f64; 3],
    core_yaw: f32,
    core_pitch: f32,
    keys_fwd: bool,
    keys_back: bool,
    keys_up: bool,
    keys_down: bool,
    keys_sprint: bool,
    nav_target_dir: Option<[f64; 3]>,
    space_clock_s: f64,
) -> bool {
    let mut dirty = false;
    let stow_pos = if in_local_enu {
        [core_pos[0], core_pos[1] - 500.0, core_pos[2]]
    } else {
        [0.0, -500.0, 0.0]
    };

    let key_climb = if keys_up { 0.22 } else { 0.0 } - if keys_down { 0.22 } else { 0.0 };
    let look_climb = -(core_pitch as f64 - super::space_taxi::CHASE_PITCH as f64);
    let flight_pitch = -(look_climb * 0.45 + key_climb).clamp(-0.38, 0.38);

    let craft_base = if in_local_enu {
        [
            core_pos[0],
            core_pos[1] - 0.95 + hover_offset,
            core_pos[2],
        ]
    } else {
        [0.0, -0.82 + 0.04 * (space_clock_s * 2.4).sin(), 0.0]
    };
    let craft_rot = quat_yaw_pitch_roll(
        core_yaw as f64 + std::f64::consts::PI,
        flight_pitch,
        bank_roll_rad,
    );

    // 1. Convertible craft chassis parts
    if craft_flying || conversion_t > 0.005 || !in_local_enu {
        let show_car = (craft_flying || conversion_t > 0.005) && third_person;
        let (car_t, car_q, car_sc) = if show_car {
            baked_mesh_placement_3d(
                spec.baked_origin,
                spec.baked_yaw_rad,
                craft_base,
                core_yaw as f64,
                flight_pitch,
                bank_roll_rad,
                [1.0, 1.0, 1.0],
            )
        } else if !in_local_enu {
            (stow_pos, [0.0, 0.0, 0.0, 1.0], [0.01, 0.01, 0.01])
        } else {
            ([0.0; 3], [0.0, 0.0, 0.0, 1.0], [0.0; 3])
        };
        if car_sc[0] > 0.0 {
            for asset in &mut w.scene.assets {
                if asset.id.starts_with(&spec.chassis_asset_prefix) {
                    dirty |= upsert_single_placement(
                        asset,
                        &format!("live-{}", asset.id),
                        car_t,
                        car_q,
                        car_sc,
                    );
                }
            }
        }
    }

    // 2. Fold-out aero-orbital conversion pods
    if let Some(asset) = w
        .scene
        .assets
        .iter_mut()
        .find(|a| a.id == spec.pods_slug)
    {
        if let Some(pod_sc) =
            crate::propulsion::conversion_pods_scale(if craft_flying || conversion_t > 0.005 {
                conversion_t
            } else {
                0.0
            })
            .filter(|_| third_person)
        {
            dirty |= upsert_single_placement(
                asset,
                &spec.pods_slug,
                craft_base,
                craft_rot,
                pod_sc,
            );
        } else {
            dirty |= upsert_single_placement(
                asset,
                &spec.pods_slug,
                stow_pos,
                [0.0, 0.0, 0.0, 1.0],
                [0.01, 0.01, 0.01],
            );
        }
    }

    // 3. Stage 2 Hall-Effect Ion Thruster Plumes
    let any_craft = craft_flying || taxi_boarded;
    let throttle_on = keys_fwd || keys_up || keys_sprint || nav_target_dir.is_some();
    if let Some(asset) = w
        .scene
        .assets
        .iter_mut()
        .find(|a| a.id == spec.ion_plume_slug)
    {
        let eff_conv = if craft_flying {
            conversion_t
        } else if taxi_boarded {
            1.0
        } else {
            0.0
        };
        if let Some(ion_sc) = crate::propulsion::ion_plume_scale(
            stage,
            eff_conv,
            throttle_on && !keys_back,
            keys_sprint,
            space_clock_s,
        )
        .filter(|_| any_craft && third_person)
        {
            let base = if craft_flying {
                craft_base
            } else if in_local_enu {
                [core_pos[0], core_pos[1] - 0.55, core_pos[2]]
            } else {
                [0.0, -0.50, 0.0]
            };
            let nozzle_shift = quat_rotate(craft_rot, [0.0, 0.0, -2.35 * (1.0 - ion_sc[2])]);
            dirty |= upsert_single_placement(
                asset,
                &spec.ion_plume_slug,
                [
                    base[0] + nozzle_shift[0],
                    base[1] + nozzle_shift[1],
                    base[2] + nozzle_shift[2],
                ],
                craft_rot,
                ion_sc,
            );
        } else {
            dirty |= upsert_single_placement(
                asset,
                &spec.ion_plume_slug,
                stow_pos,
                [0.0, 0.0, 0.0, 1.0],
                [0.01, 0.01, 0.01],
            );
        }
    }

    // 4. Stage 3 Metric Warp Bubble
    if let Some(asset) = w
        .scene
        .assets
        .iter_mut()
        .find(|a| a.id == spec.warp_bubble_slug)
    {
        if let Some((wb_sc, spin_rad)) =
            crate::propulsion::warp_bubble_scale_and_spin(warp_bubble_t, space_clock_s)
                .filter(|_| any_craft)
        {
            let base = if craft_flying {
                craft_base
            } else if in_local_enu {
                [core_pos[0], core_pos[1] - 0.55, core_pos[2]]
            } else {
                [0.0, -0.50, 0.0]
            };
            let q_spin = [0.0, 0.0, (spin_rad * 0.5).sin(), (spin_rad * 0.5).cos()];
            let q_wb = quat_mul(craft_rot, q_spin);
            dirty |= upsert_single_placement(
                asset,
                &spec.warp_bubble_slug,
                base,
                q_wb,
                wb_sc,
            );
        } else {
            dirty |= upsert_single_placement(
                asset,
                &spec.warp_bubble_slug,
                stow_pos,
                [0.0, 0.0, 0.0, 1.0],
                [0.01, 0.01, 0.01],
            );
        }
    }

    // 5. Non-Colliding Holographic Orbital Navigation Guide
    if let Some(asset) = w
        .scene
        .assets
        .iter_mut()
        .find(|a| a.id == spec.nav_guide_slug)
    {
        if let Some(dir) = nav_target_dir.filter(|_| any_craft) {
            let horiz = dir[0].hypot(dir[2]).max(1e-6);
            let nav_yaw = (-dir[0]).atan2(-dir[2]);
            let nav_pitch = -(dir[1] / horiz).atan().clamp(-0.95, 0.95);
            let q_nav = quat_yaw_pitch_roll(nav_yaw + std::f64::consts::PI, nav_pitch, 0.0);
            let base = if in_local_enu {
                [core_pos[0], core_pos[1] + 0.35, core_pos[2]]
            } else {
                [0.0, 0.35, 0.0]
            };
            let pulse = 1.0 + 0.06 * (space_clock_s * 4.5).sin();
            dirty |= upsert_single_placement(
                asset,
                &spec.nav_guide_slug,
                [
                    base[0] + dir[0] * 13.5,
                    base[1] + dir[1] * 13.5,
                    base[2] + dir[2] * 13.5,
                ],
                q_nav,
                [pulse, pulse, pulse],
            );
        } else {
            dirty |= upsert_single_placement(
                asset,
                &spec.nav_guide_slug,
                stow_pos,
                [0.0, 0.0, 0.0, 1.0],
                [0.01, 0.01, 0.01],
            );
        }
    }

    dirty
}

pub(super) fn tick_space_camp(state: &Shared, w: &mut World, dt_ms: f32) -> Result<(), JsValue> {
    let craft_flying_initial = is_convertible_craft_flying();
    if super::locomotion::current_regime() != ScaleRegime::LocalEnu
        && current_mode() != MovementMode::ObserveOrbit
        && !super::space_taxi::is_boarded()
        && !craft_flying_initial
    {
        super::locomotion::with_core_mut(|core| {
            super::space_taxi::ensure_boarded_chase(core);
        });
    }
    super::space_taxi::note_world_pose();
    let taxi_boarded = super::space_taxi::is_boarded() && !craft_flying_initial;
    let any_craft = taxi_boarded || craft_flying_initial;
    w.receipt["pilot_spacesuit"] = json!(taxi_boarded);
    if craft_flying_initial {
        let (craft_slug, craft_did) = convertible_craft_identity();
        w.receipt["boarded_craft"] = json!(craft_slug);
        w.receipt["boarded_craft_did"] = json!(craft_did);
        w.receipt["walk_avatar_hidden"] = json!(true);
        w.receipt["camera_parented_to_cabin"] = json!(true);
        w.receipt["camera_flourish_skipped"] = json!(w.reduced);
    } else {
        super::space_taxi::with_session(|session| {
            w.receipt["boarded_craft"] = json!(session.boarded_craft());
            w.receipt["boarded_craft_did"] = json!(session.boarded_craft_did());
            w.receipt["walk_avatar_hidden"] = json!(session.walk_avatar_hidden());
            w.receipt["camera_parented_to_cabin"] = json!(session.camera_parented_to_cabin());
            w.receipt["camera_flourish_skipped"] = json!(session.camera_flourish_skipped());
        });
    }

    let dt_s = (dt_ms as f64 / 1000.0).clamp(0.0, 0.05);
    let (
        mut regime_now,
        mut alt_now,
        core_pos,
        mut core_yaw,
        mut core_pitch,
        third_person,
        keys_fwd,
        keys_back,
        keys_left,
        keys_right,
        keys_up,
        keys_down,
        keys_sprint,
        joy,
    ) = super::locomotion::with_core_mut(|core| {
        (
            core.regime,
            core.altitude_m(),
            core.pos,
            core.yaw,
            core.pitch,
            core.third_person,
            core.keys_forward,
            core.keys_back,
            core.keys_left,
            core.keys_right,
            core.keys_up,
            core.keys_down,
            core.keys_sprint,
            core.joystick,
        )
    });

    // Clear terrestrial .hmc river geometry & wakes whenever in space; restore on return to LocalEnu!
    super::set_space_water_hidden(w, regime_now != ScaleRegime::LocalEnu)?;

    let (
        selected_path,
        active_frame_id,
        moved,
        space_clock_s,
        craft_spec,
        craft_flying,
        conversion_t,
        hover_offset,
        bank_roll_rad,
        stage,
        warp_bubble_t,
        dropped_warp_arrival,
    ) = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        br.space_clock_s += dt_s;
        let space_clock_s = br.space_clock_s;
        let tree = Rc::clone(&br.ocs_tree);

        // Smoothly bank the convertible craft during turns/strafe
        let steer_in =
            (if keys_right { 1.0 } else { 0.0 } - if keys_left { 1.0 } else { 0.0 }) + joy[0];
        let target_bank = (-steer_in * 0.30).clamp(-0.35, 0.35);
        br.convertible_craft.bank_roll_rad +=
            (target_bank - br.convertible_craft.bank_roll_rad) * (dt_s * 6.5).clamp(0.0, 1.0);

        let mut moved = false;
        let mut dropped_warp_arrival = false;

        if regime_now == ScaleRegime::LocalEnu {
            br.convertible_craft.space_seeded_for_planetary = false;
            br.convertible_craft.space_seeded_for_heliocentric = false;
            if any_craft {
                if let Some(player) = br.path_player.as_mut() {
                    if player.is_guiding() {
                        moved = super::locomotion::with_core_mut(|core| {
                            player.step_flyglide(core, &tree, dt_s)
                        });
                    }
                }
            }
            let spd = super::locomotion::with_core_mut(|c| {
                regime_now = c.regime;
                alt_now = c.altitude_m();
                if keys_fwd || keys_back || keys_left || keys_right || keys_up || keys_down {
                    super::locomotion::fly_speed_mps(alt_now, keys_sprint)
                } else {
                    c.last_speed_mps
                }
            });
            br.last_flight_speed_mps = spd;
        } else {
            // Seed true 64-bit space coordinates cleanly on regime entry
            if regime_now == ScaleRegime::PlanetaryWgs84
                && !br.convertible_craft.space_seeded_for_planetary
            {
                let (seeded, _) =
                    super::celestial_bodies::chase_space_camera_world(&tree, core_pos, alt_now);
                br.convertible_craft.space_pos_m = [seeded.x, seeded.y, seeded.z];
                br.convertible_craft.space_seeded_for_planetary = true;
                br.convertible_craft.space_seeded_for_heliocentric = false;
            } else if (regime_now == ScaleRegime::HeliocentricIcrf
                || regime_now == ScaleRegime::GalacticCosmos)
                && !br.convertible_craft.space_seeded_for_heliocentric
            {
                let (seeded, _) =
                    super::celestial_bodies::chase_space_camera_world(&tree, core_pos, alt_now);
                br.convertible_craft.space_pos_m = [seeded.x, seeded.y, seeded.z];
                br.convertible_craft.space_seeded_for_heliocentric = true;
                br.convertible_craft.space_seeded_for_planetary = false;
            }

            let cur_world = WorldPos64::new(
                br.convertible_craft.space_pos_m[0],
                br.convertible_craft.space_pos_m[1],
                br.convertible_craft.space_pos_m[2],
            );
            let nearest_surf_m =
                super::celestial_bodies::nearest_body_surface_distance_m(&tree, cur_world, regime_now);

            let manual_fly = keys_fwd
                || keys_back
                || keys_left
                || keys_right
                || keys_up
                || keys_down
                || joy[0].abs() > 1e-4
                || joy[1].abs() > 1e-4;

            // Charted route guidance in true 64-bit space (auto-engages Warp on interplanetary legs!)
            let mut guided_step = false;
            if any_craft && !manual_fly {
                if let Some(wp) = br
                    .path_player
                    .as_ref()
                    .filter(|p| p.is_guiding())
                    .and_then(|p| p.current_waypoint())
                    .cloned()
                {
                    if wp.regime == ScaleRegime::LocalEnu || wp.regime == ScaleRegime::PlanetaryWgs84
                    {
                        if let Some(player) = br.path_player.as_mut() {
                            moved = super::locomotion::with_core_mut(|core| {
                                player.step_flyglide(core, &tree, dt_s)
                            });
                            guided_step = moved;
                        }
                    } else if let Some(node) = super::space_paths::resolve_node(&tree, &wp) {
                        if let Some(body_pos) =
                            super::celestial_bodies::body_world_pos(&tree, &node.id, regime_now)
                        {
                            let standoff = (node.radius_m * 2.4).max(45_000.0);
                            let goal = WorldPos64::new(
                                body_pos.x,
                                body_pos.y + standoff * 0.25,
                                body_pos.z + standoff,
                            );
                            let dx = goal.x - cur_world.x;
                            let dy = goal.y - cur_world.y;
                            let dz = goal.z - cur_world.z;
                            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                            if dist <= (node.radius_m * 0.6).max(25_000.0) {
                                if let Some(player) = br.path_player.as_mut() {
                                    let prev_idx = player.waypoint_index();
                                    let _ = super::locomotion::with_core_mut(|core| {
                                        player.step_flyglide(core, &tree, 0.0)
                                    });
                                    let _ = prev_idx;
                                }
                                if br.convertible_craft.warp_engaged {
                                    br.convertible_craft.warp_engaged = false;
                                    dropped_warp_arrival = true;
                                }
                                br.last_flight_speed_mps = 0.0;
                            } else if dist.is_finite() && dist > 1.0 {
                                if dist > node.radius_m.max(100_000.0) * 10.0 {
                                    br.convertible_craft.warp_engaged = true;
                                } else if dist < node.radius_m.max(100_000.0) * 3.8
                                    && br.convertible_craft.warp_engaged
                                {
                                    br.convertible_craft.warp_engaged = false;
                                    dropped_warp_arrival = true;
                                }
                                let stg = br.convertible_craft.resolve_stage(true, alt_now);
                                let spd = crate::propulsion::stage_flight_speed_mps(
                                    stg,
                                    alt_now,
                                    dist.min(nearest_surf_m),
                                    keys_sprint,
                                );
                                let step_d = (spd * dt_s).min(dist);
                                let inv = step_d / dist;
                                br.convertible_craft.space_pos_m[0] += dx * inv;
                                br.convertible_craft.space_pos_m[1] += dy * inv;
                                br.convertible_craft.space_pos_m[2] += dz * inv;
                                br.last_flight_speed_mps = spd;
                                moved = true;
                                guided_step = true;
                            }
                        }
                    }
                }
            }

            if !guided_step && any_craft && current_mode() == MovementMode::FlyGlide {
                let stg = br.convertible_craft.resolve_stage(true, alt_now);
                let fwd_in = (if keys_fwd { 1.0 } else { 0.0 }
                    - if keys_back { 1.0 } else { 0.0 })
                    + joy[1];
                let strafe_in = steer_in;
                let vert_in =
                    if keys_up { 1.0 } else { 0.0 } - if keys_down { 1.0 } else { 0.0 };

                let eff_fwd = if stg == crate::propulsion::PropulsionStage::MetricWarp
                    && fwd_in.abs() < 1e-4
                {
                    0.85
                } else {
                    fwd_in
                };

                let sin_y = (core_yaw as f64).sin();
                let cos_y = (core_yaw as f64).cos();
                let cos_p = (core_pitch as f64).cos();
                let sin_p = -(core_pitch as f64).sin();

                let vx = -sin_y * cos_p * eff_fwd + cos_y * strafe_in;
                let vy = sin_p * eff_fwd + vert_in;
                let vz = -cos_y * cos_p * eff_fwd - sin_y * strafe_in;
                let vlen = (vx * vx + vy * vy + vz * vz).sqrt();
                if vlen > 1e-4 {
                    let (nx, ny, nz) = if vlen > 1.0 {
                        (vx / vlen, vy / vlen, vz / vlen)
                    } else {
                        (vx, vy, vz)
                    };
                    let spd = crate::propulsion::stage_flight_speed_mps(
                        stg,
                        alt_now,
                        nearest_surf_m,
                        keys_sprint,
                    );
                    br.convertible_craft.space_pos_m[0] += nx * spd * dt_s;
                    br.convertible_craft.space_pos_m[1] += ny * spd * dt_s;
                    br.convertible_craft.space_pos_m[2] += nz * spd * dt_s;
                    br.last_flight_speed_mps = spd * vlen.min(1.0);
                    moved = true;
                } else {
                    br.last_flight_speed_mps = 0.0;
                }
            }

            // Enforce safe planetary exclusion radius & automatic orbital warp drop-out!
            let raw_pos = WorldPos64::new(
                br.convertible_craft.space_pos_m[0],
                br.convertible_craft.space_pos_m[1],
                br.convertible_craft.space_pos_m[2],
            );
            let (safe_pos, in_capture) =
                super::celestial_bodies::enforce_body_exclusion(&tree, raw_pos, regime_now);
            br.convertible_craft.space_pos_m = [safe_pos.x, safe_pos.y, safe_pos.z];
            if in_capture && br.convertible_craft.warp_engaged && !keys_sprint {
                br.convertible_craft.warp_engaged = false;
                dropped_warp_arrival = true;
            }
        }

        br.convertible_craft.step_timers(dt_s, alt_now, any_craft);
        let stage = br.convertible_craft.resolve_stage(any_craft, alt_now);

        let selected_path = br
            .path_player
            .as_ref()
            .and_then(|p| p.selected_id().map(str::to_string));
        let active_frame_id = br
            .path_player
            .as_ref()
            .and_then(|p| p.current_waypoint())
            .map(|wp| wp.frame_id.clone());
        (
            selected_path,
            active_frame_id,
            moved,
            space_clock_s,
            br.convertible_craft.spec.clone(),
            br.convertible_craft.flight_enabled,
            br.convertible_craft.conversion_t,
            br.convertible_craft.hover_offset_m(space_clock_s),
            br.convertible_craft.bank_roll_rad,
            stage,
            br.convertible_craft.warp_bubble_t,
            dropped_warp_arrival,
        )
    });

    if dropped_warp_arrival {
        text(
            "native-world-status",
            "Orbital arrival — Alcubierre warp bubble disengaged, Xenon Hall-effect ion thrusters online.",
        );
    }

    w.receipt["charted_path"] = json!(selected_path);
    w.receipt["propulsion_stage"] = json!(stage.as_str());
    w.receipt["convertible_craft_flight"] = json!(craft_flying);
    w.receipt["passat_mib_flight"] = json!(craft_flying);
    w.receipt["warp_bubble_active"] =
        json!(stage == crate::propulsion::PropulsionStage::MetricWarp);

    if moved {
        let regime_str = regime_now.as_str();
        w.receipt["ocs_regime"] = json!(regime_str);
        if let Some(loc) = w.receipt.get_mut("locomotion").and_then(Value::as_object_mut) {
            loc.insert("altitude_m".into(), json!(alt_now));
            loc.insert("ocs_regime".into(), json!(regime_str));
        }
    }

    #[cfg(target_arch = "wasm32")]
    super::explorer_ui::sync_atmospheric_transition_veil(alt_now);

    let is_dusk_or_night = w
        .receipt
        .get("time_of_day")
        .and_then(Value::as_str)
        .is_some_and(|s| {
            let l = s.to_ascii_lowercase();
            l.contains("dusk") || l.contains("night")
        });

    let booster_stage_active =
        stage == crate::propulsion::PropulsionStage::AtmosphericThrusters;

    if regime_now == ScaleRegime::LocalEnu {
        let was_celestial = w.celestial_js_assets.is_some();
        if was_celestial
            || w.scene
                .assets
                .iter()
                .any(|a| super::celestial_bodies::is_celestial_mesh_id(&a.id))
        {
            w.celestial_js_assets = None;
            let has_resident_js = w.resident_js_assets.is_some();
            let pilot_in_resident =
                super::dynamic_world::resident_has_id(w, super::space_taxi::EVA_PILOT_SLUG);
            let plume_in_resident =
                super::dynamic_world::resident_has_id(w, super::space_taxi::BOOSTER_PLUME_SLUG);
            let taxi_in_resident =
                super::dynamic_world::resident_has_id(w, super::space_taxi::PLAYABLE_SLUG);
            let pods_in_resident =
                super::dynamic_world::resident_has_id(w, &craft_spec.pods_slug);
            let ion_in_resident =
                super::dynamic_world::resident_has_id(w, &craft_spec.ion_plume_slug);
            let warp_in_resident =
                super::dynamic_world::resident_has_id(w, &craft_spec.warp_bubble_slug);
            let nav_in_resident =
                super::dynamic_world::resident_has_id(w, &craft_spec.nav_guide_slug);
            let male_in_resident =
                super::dynamic_world::resident_has_id(w, "player-explorer-male");
            let female_in_resident =
                super::dynamic_world::resident_has_id(w, "player-explorer-female");
            w.scene.assets.retain(|a| {
                if super::celestial_bodies::is_celestial_mesh_id(&a.id) {
                    return false;
                }
                if was_celestial {
                    if a.id == super::space_taxi::EVA_PILOT_SLUG {
                        return pilot_in_resident;
                    }
                    if a.id == super::space_taxi::BOOSTER_PLUME_SLUG {
                        return plume_in_resident;
                    }
                    if a.id == craft_spec.pods_slug {
                        return pods_in_resident;
                    }
                    if a.id == craft_spec.ion_plume_slug {
                        return ion_in_resident;
                    }
                    if a.id == craft_spec.warp_bubble_slug {
                        return warp_in_resident;
                    }
                    if a.id == craft_spec.nav_guide_slug {
                        return nav_in_resident;
                    }
                    if has_resident_js && a.id == super::space_taxi::PLAYABLE_SLUG {
                        return taxi_in_resident;
                    }
                    if has_resident_js && a.id == "player-explorer-male" {
                        return male_in_resident;
                    }
                    if has_resident_js && a.id == "player-explorer-female" {
                        return female_in_resident;
                    }
                    if has_resident_js && a.id.starts_with("ambient-") {
                        return false;
                    }
                }
                true
            });
        }
        if w.ewm.is_some() {
            request_local_river_habitat_stream(state, w);
            request_local_explorer_stream(state, w);
        }
        if taxi_boarded {
            request_local_pilot_stream(state, w);
            request_local_plume_stream(state, w);
            request_local_propulsion_kit_stream(state, w);
        } else if craft_flying || conversion_t > 0.005 {
            request_local_plume_stream(state, w);
            request_local_propulsion_kit_stream(state, w);
        }
        let local_nav_dir = if selected_path.is_some() {
            Some([0.0, 0.45, -0.893])
        } else {
            None
        };
        let mut local_dirty = apply_space_taxi_placement(
            w,
            true,
            taxi_boarded,
            third_person,
            core_pos,
            core_yaw,
            core_pitch,
            keys_up,
            keys_down,
        );
        local_dirty |= apply_eva_pilot_placement(
            w,
            true,
            taxi_boarded,
            third_person,
            core_pos,
            core_yaw,
            core_pitch,
            keys_up,
            keys_down,
        );
        local_dirty |= apply_booster_plume_placement(
            w,
            true,
            (taxi_boarded || craft_flying) && booster_stage_active,
            third_person,
            core_pos,
            core_yaw,
            core_pitch,
            keys_fwd,
            keys_back,
            keys_up,
            keys_down,
            keys_sprint,
            space_clock_s,
        );
        local_dirty |= apply_convertible_craft_and_propulsion_placements(
            w,
            true,
            &craft_spec,
            craft_flying,
            conversion_t,
            hover_offset,
            bank_roll_rad,
            taxi_boarded,
            third_person,
            stage,
            warp_bubble_t,
            core_pos,
            core_yaw,
            core_pitch,
            keys_fwd,
            keys_back,
            keys_up,
            keys_down,
            keys_sprint,
            local_nav_dir,
            space_clock_s,
        );
        if !taxi_boarded && !craft_flying {
            for asset in &mut w.scene.assets {
                if is_thruster_plume_asset_id(&asset.id) {
                    let aid = asset.id.clone();
                    local_dirty |= upsert_single_placement(
                        asset,
                        &aid,
                        [0.0, -500.0, 0.0],
                        [0.0, 0.0, 0.0, 1.0],
                        [0.01, 0.01, 0.01],
                    );
                }
            }
        }
        if !w.upload.is_null() && local_dirty {
            flush_resident_instances(w);
        }
        if (taxi_boarded || craft_flying) && current_mode() == MovementMode::FlyGlide {
            let chase_zoom = if third_person {
                super::space_taxi::CHASE_ZOOM
            } else {
                0.06_f32
            };
            w.camera.target = [
                core_pos[0] as f32,
                (core_pos[1] + if third_person { 0.15 } else { 0.32 }) as f32,
                core_pos[2] as f32,
            ];
            w.camera.yaw = core_yaw;
            w.camera.pitch = core_pitch;
            w.camera.zoom = chase_zoom;
            w.goal = w.camera.clone();
            super::locomotion::with_core_mut(|core| {
                core.fly_zoom = chase_zoom;
                core.last_camera_target = w.goal.target;
            });
            let roll_f = if third_person {
                (bank_roll_rad * 0.35) as f32
            } else {
                bank_roll_rad as f32
            };
            if !third_person || roll_f.abs() > 1e-4 {
                let eye = crate::camera_boundary::orbit_eye_xyz(
                    [
                        w.camera.target[0] as f64,
                        w.camera.target[1] as f64,
                        w.camera.target[2] as f64,
                    ],
                    w.camera.yaw as f64,
                    w.camera.pitch as f64,
                    w.camera.zoom as f64,
                );
                let quat = crate::camera_boundary::pose_6dof_quat_from_yaw_pitch_roll(
                    w.camera.yaw,
                    w.camera.pitch,
                    roll_f,
                );
                w.portal.set_camera_pose_6dof(
                    eye[0] as f32,
                    eye[1] as f32,
                    eye[2] as f32,
                    quat[0],
                    quat[1],
                    quat[2],
                    quat[3],
                    52.0,
                    0.05,
                );
            } else {
                set_camera(w)?;
            }
        } else if moved {
            super::locomotion::with_core_mut(|core| {
                w.camera.yaw = core.yaw;
                w.camera.pitch = core.pitch;
                w.camera.zoom = core.active_zoom();
                w.camera.target = core.eye_target();
                w.goal = w.camera.clone();
                core.last_camera_target = w.camera.target;
            });
            set_camera(w)?;
        }
        #[cfg(target_arch = "wasm32")]
        {
            let dome_opacity =
                super::celestial_sky::star_dome_opacity(regime_now, alt_now, is_dusk_or_night);
            let show_labels = super::instruments::space_weather_hud::star_labels_visible();
            PLAY_BRIDGE.with(|b| {
                b.borrow_mut().star_dome.render_overlay_dom(
                    dome_opacity > 0.01,
                    dome_opacity,
                    w.camera.yaw,
                    w.camera.pitch,
                    show_labels,
                );
            });
            let swx = super::instruments::space_weather_hud::current_snapshot();
            super::instruments::space_weather_hud::sync_aurora_veil(
                swx.aurora_australis_active() && is_dusk_or_night,
                swx.kp_index,
                false,
            );
        }
        return Ok(());
    }

    request_celestial_stream(state, w);
    let mut dirty = apply_celestial_scene_placements(w, space_clock_s);

    // Resolve unit direction toward active charted-path celestial body (for gentle assist & nav chevrons)
    let target_mesh_id = active_frame_id.as_deref().and_then(|fid| {
        super::celestial_bodies::CELESTIAL_ASSETS
            .iter()
            .find(|spec| spec.frame_id == fid)
            .map(|spec| spec.mesh_id)
    });
    let mut space_nav_dir: Option<[f64; 3]> = None;
    if let Some(mesh_id) = target_mesh_id {
        if let Some(p) = w
            .scene
            .assets
            .iter()
            .find(|a| a.id == mesh_id)
            .and_then(|a| a.placements.first())
            .filter(|p| !p.id.starts_with("stowed-"))
        {
            let [tx, ty, tz] = p.translation;
            let len = (tx * tx + ty * ty + tz * tz).sqrt();
            if len > 1.0 && selected_path.is_some() {
                space_nav_dir = Some([tx / len, ty / len, tz / len]);
            }
            if moved && w.drag.is_none() && selected_path.is_some() {
                let horiz = tx.hypot(tz);
                if horiz > 1.0 {
                    let desired_yaw = (-tx).atan2(-tz) as f32;
                    let body_pitch = -(ty / horiz).atan() as f32;
                    let desired_pitch = (body_pitch + 0.12).clamp(-0.85, 0.85);
                    if desired_yaw.is_finite() && core_yaw.is_finite() && desired_pitch.is_finite() {
                        let dyaw = wrap_angle_pi((desired_yaw - core_yaw) as f64) as f32;
                        let turn_t = (dt_s * 3.2).clamp(0.0, 1.0) as f32;
                        core_yaw += dyaw * turn_t;
                        core_pitch += (desired_pitch - core_pitch) * turn_t;
                        super::locomotion::with_core_mut(|core| {
                            core.yaw = core_yaw;
                            core.pitch = core_pitch;
                        });
                    }
                }
            }
        }
    }

    // In space, if flying the convertible craft, stow `ocs-star-taxi` & `eva-pilot-seated` cleanly!
    if craft_flying {
        for slug in [
            super::space_taxi::PLAYABLE_SLUG,
            super::space_taxi::EVA_PILOT_SLUG,
        ] {
            if let Some(asset) = w.scene.assets.iter_mut().find(|a| a.id == slug) {
                dirty |= upsert_single_placement(
                    asset,
                    slug,
                    [0.0, -500.0, 0.0],
                    [0.0, 0.0, 0.0, 1.0],
                    [0.01, 0.01, 0.01],
                );
            }
        }
    } else {
        dirty |= apply_space_taxi_placement(
            w,
            false,
            taxi_boarded,
            third_person,
            core_pos,
            core_yaw,
            core_pitch,
            keys_up,
            keys_down,
        );
        dirty |= apply_eva_pilot_placement(
            w,
            false,
            taxi_boarded,
            third_person,
            core_pos,
            core_yaw,
            core_pitch,
            keys_up,
            keys_down,
        );
    }

    dirty |= apply_booster_plume_placement(
        w,
        false,
        (taxi_boarded || craft_flying) && booster_stage_active,
        third_person,
        core_pos,
        core_yaw,
        core_pitch,
        keys_fwd,
        keys_back,
        keys_up,
        keys_down,
        keys_sprint,
        space_clock_s,
    );
    dirty |= apply_convertible_craft_and_propulsion_placements(
        w,
        false,
        &craft_spec,
        craft_flying,
        conversion_t,
        hover_offset,
        bank_roll_rad,
        taxi_boarded,
        third_person,
        stage,
        warp_bubble_t,
        core_pos,
        core_yaw,
        core_pitch,
        keys_fwd,
        keys_back,
        keys_up,
        keys_down,
        keys_sprint,
        space_nav_dir,
        space_clock_s,
    );
    if dirty && !w.upload.is_null() {
        let should_flush = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            if moved || br.last_celestial_flush_s < 0.0 || (space_clock_s - br.last_celestial_flush_s) >= 0.05 {
                br.last_celestial_flush_s = space_clock_s;
                true
            } else {
                false
            }
        });
        if should_flush {
            flush_resident_instances(w);
        }
    }

    // Star Taxi 6-DOF Flight Camera (B5-01/B5-02): default elevated aft-chase cleanly behind and
    // above the tail (`pitch = 0.22`, `zoom = 12.0`, positive elevation) so it never pitches under
    // the flat red belly, plus `"thruster"` and `"cockpit"` presets via `webizen:star-taxi-camera`.
    let (cam_mode, cam_yaw_off, cam_pitch_preset, cam_zoom_preset) = PLAY_BRIDGE.with(|b| {
        let br = b.borrow();
        (
            br.star_taxi_cam_mode.clone(),
            br.star_taxi_cam_yaw_off,
            br.star_taxi_cam_pitch,
            br.star_taxi_cam_zoom,
        )
    });
    let is_cockpit_flight = !third_person || cam_mode == "cockpit";
    let (chase_target, chase_zoom, desired_yaw, desired_pitch) = if is_cockpit_flight {
        (
            [0.0, 0.32, 0.0],
            0.06_f32,
            core_yaw,
            (core_pitch + 0.04).clamp(-0.85, 0.85),
        )
    } else if cam_mode == "thruster" {
        (
            [0.0, 0.15, 0.0],
            cam_zoom_preset,
            core_yaw + cam_yaw_off,
            (core_pitch * 0.25 + cam_pitch_preset).clamp(0.06, 0.65),
        )
    } else {
        (
            [0.0, 0.45, 0.0],
            cam_zoom_preset,
            core_yaw + cam_yaw_off,
            (core_pitch * 0.35 + cam_pitch_preset).clamp(0.14, 0.72),
        )
    };
    w.camera.target = chase_target;
    if current_mode() != MovementMode::ObserveOrbit {
        w.camera.yaw = desired_yaw;
        w.camera.pitch = desired_pitch;
    } else if w.drag.is_none() && w.camera.pitch < 0.14 {
        w.camera.pitch = cam_pitch_preset.max(0.14);
    }
    w.camera.zoom = chase_zoom;
    w.goal = w.camera.clone();
    super::locomotion::with_core_mut(|core| {
        core.fly_zoom = chase_zoom;
        core.last_camera_target = w.goal.target;
    });
    let roll_f = if is_cockpit_flight {
        bank_roll_rad as f32
    } else {
        (bank_roll_rad * 0.35) as f32
    };
    let flight_fov = if stage == crate::propulsion::PropulsionStage::MetricWarp {
        66.0_f32
    } else {
        54.0_f32
    };
    if current_mode() != MovementMode::ObserveOrbit && (is_cockpit_flight || roll_f.abs() > 1e-4) {
        let eye = crate::camera_boundary::orbit_eye_xyz(
            [
                w.camera.target[0] as f64,
                w.camera.target[1] as f64,
                w.camera.target[2] as f64,
            ],
            w.camera.yaw as f64,
            w.camera.pitch as f64,
            w.camera.zoom as f64,
        );
        let quat = crate::camera_boundary::pose_6dof_quat_from_yaw_pitch_roll(
            w.camera.yaw,
            w.camera.pitch,
            roll_f,
        );
        w.portal.set_camera_pose_6dof(
            eye[0] as f32,
            eye[1] as f32,
            eye[2] as f32,
            quat[0],
            quat[1],
            quat[2],
            quat[3],
            flight_fov,
            0.05,
        );
    } else {
        w.portal.set_camera_fov(flight_fov);
        set_camera(w)?;
    }
    #[cfg(target_arch = "wasm32")]
    {
        let dome_opacity = super::celestial_sky::star_dome_opacity(regime_now, alt_now, true);
        let show_labels = super::instruments::space_weather_hud::star_labels_visible();
        PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            if moved
                || br.last_star_dome_render_s < 0.0
                || (space_clock_s - br.last_star_dome_render_s) >= 0.066
            {
                br.last_star_dome_render_s = space_clock_s;
                br.star_dome.render_overlay_dom(
                    dome_opacity > 0.01,
                    dome_opacity,
                    w.camera.yaw,
                    w.camera.pitch,
                    show_labels,
                );
            }
        });
        let swx = super::instruments::space_weather_hud::current_snapshot();
        super::instruments::space_weather_hud::sync_aurora_veil(
            swx.aurora_australis_active(),
            swx.kp_index,
            true,
        );
    }
    Ok(())
}

fn load_charted_paths(state: &Shared) {
    let s = state.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let Ok(raw) = super::bytes(super::space_paths::VOLUME_URL, 1024 * 1024).await else {
            return;
        };
        let Ok(mut w) = s.try_borrow_mut() else {
            return;
        };
        if super::knowledge::admit(&mut w.host, &raw, "space-paths", "space-paths.q42").is_err() {
            return;
        };
        let Ok(index) = super::knowledge::QuinIndex::from_host(&w.host) else {
            return;
        };
        let Ok(player) = super::space_paths::PathPlayer::from_index(&index) else {
            return;
        };
        for path in player.paths() {
            super::instruments::star_taxi_hud::ingest_copilot_line(&path.id, &path.copilot_line);
        }
        PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            Rc::make_mut(&mut br.ocs_tree).merge_from_quin_index(&index);
            br.path_player = Some(player);
        });
        #[cfg(target_arch = "wasm32")]
        if let Some(win) = web_sys::window() {
            if let Ok(Some(ss)) = win.session_storage() {
                if let Ok(Some(pending)) = ss.get_item("webizen.pending-space-path.v1") {
                    let _ = ss.remove_item("webizen.pending-space-path.v1");
                    let clean = pending.trim();
                    if !clean.is_empty() {
                        super::locomotion::with_core_mut(|core| {
                            super::space_taxi::ensure_boarded_chase(core);
                        });
                        let _ = select_charted_path(clean);
                    }
                }
            }
        }
    });
}

fn load_space_datasets(state: &Shared) {
    // 1. Hydrate full 8-planet + Europa + Titan + Starman JPL Horizons DE441 frame tree from cosmos-catalog.q42
    let s_cos = state.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let Ok(raw) = super::bytes("/data/ewm/cosmos-catalog.q42", 1024 * 1024).await else {
            return;
        };
        let Ok(mut w) = s_cos.try_borrow_mut() else {
            return;
        };
        if super::knowledge::admit(&mut w.host, &raw, "cosmos-catalog", "cosmos-catalog.q42")
            .is_err()
        {
            return;
        }
        let Ok(index) = super::knowledge::QuinIndex::from_host(&w.host) else {
            return;
        };
        PLAY_BRIDGE.with(|b| {
            Rc::make_mut(&mut b.borrow_mut().ocs_tree).merge_from_quin_index(&index);
        });
    });

    // 2. Hydrate 79 Hipparcos/HYG v4.2 navigational stars into the 3D star dome
    wasm_bindgen_futures::spawn_local(async move {
        let Ok(raw) = super::bytes(super::hyg_star_dome::HYG_VOLUME_URL, 2 * 1024 * 1024).await
        else {
            return;
        };
        if let Ok(dome) = super::hyg_star_dome::HygStarDome::from_q42_bytes(&raw) {
            PLAY_BRIDGE.with(|b| {
                b.borrow_mut().star_dome = dome;
            });
        }
    });

    // 3. Hydrate 5-stage Sun -> L1 -> Canberra space-weather coupling & verify Q42EMF64 header
    let s_swx = state.clone();
    wasm_bindgen_futures::spawn_local(async move {
        if super::locomotion::current_regime() == ScaleRegime::LocalEnu {
            super::stream::sleep_ms(3000).await;
        }
        if let Ok(raw) = super::bytes(
            super::instruments::space_weather_hud::VOLUME_URL,
            1024 * 1024,
        )
        .await
        {
            if let Ok(mut w) = s_swx.try_borrow_mut() {
                if super::knowledge::admit(
                    &mut w.host,
                    &raw,
                    "space-weather-coupling",
                    "space-weather-coupling.q42",
                )
                .is_ok()
                {
                    if let Ok(index) = super::knowledge::QuinIndex::from_host(&w.host) {
                        let _ = super::instruments::space_weather_hud::hydrate_from_quin_index(
                            &index,
                        );
                    }
                }
            }
        }
        let emf_prefix = match super::hmc_zone_loader::fetch_byte_range(
            super::instruments::space_weather_hud::EMF_URL,
            0,
            127,
            8 * 1024 * 1024,
        )
        .await
        {
            Ok(prefix) => Ok(prefix),
            Err(_) => {
                super::bytes(
                    super::instruments::space_weather_hud::EMF_URL,
                    8 * 1024 * 1024,
                )
                .await
            }
        };
        if let Ok(emf_raw) = emf_prefix {
            if let Some(summary) =
                super::instruments::space_weather_hud::verify_emf_header(&emf_raw)
            {
                super::instruments::space_weather_hud::mark_emf_verified(summary);
            }
        }
    });
}

pub(super) fn install(state: &Shared) -> Result<(), JsValue> {
    install_toggle(state)?;
    install_toolbox(state)?;
    install_escape(state)?;
    install_vehicle_controls(state)?;
    start_ewm_state_loop(state)?;
    load_charted_paths(state);
    load_space_datasets(state);
    #[cfg(target_arch = "wasm32")]
    super::explorer_ui::spawn_mount(state.clone());
    Ok(())
}

pub(super) fn consume_pick(w: &mut World) -> Result<bool, JsValue> {
    let hex = w.portal.selected_semantic_id();
    if hex.is_empty() {
        return Ok(false);
    }
    w.receipt["picked_semantic_id"] = json!(hex);
    let Some((placement_id, asset_id)) = placement_for_semantic(w, &hex) else {
        return Ok(true);
    };
    // Keep the Poet Radial Context Orb as the sole click popup; `#native-play-toolbox`
    // opens only when the visitor explicitly chooses "Inspect" inside the orb or presses `E`.
    close_toolbox();
    w.receipt["play_pick"] = json!("gpu");
    w.receipt["picked_asset"] = json!(asset_id);
    w.receipt["picked_placement"] = json!(placement_id);
    Ok(true)
}

fn epistemic_badge_for_asset(asset_id: &str) -> (&'static str, &'static str) {
    let lower = asset_id.to_ascii_lowercase();
    if lower.contains("ocs-star-taxi")
        || lower.contains("star-taxi")
        || lower.contains("warp-bubble")
        || lower.contains("ion-plume")
        || lower.contains("thruster")
        || lower.starts_with("tidal-vessel")
        || lower.starts_with("observatory--")
        || lower.starts_with("memory-frond")
    {
        return (
            "FICTIONAL",
            "Speculative or creative world construct authored in Webizen",
        );
    }
    if lower.contains("counterfactual") || lower.starts_with("scenario-") {
        return (
            "COUNTERFACTUAL",
            "Counterfactual civic or ecological scenario branch",
        );
    }
    if lower.starts_with("poiesis-")
        || lower.contains("rhizosphere")
        || lower.contains("proposal")
        || lower.contains("hypothesis")
        || lower.starts_with("biology--")
    {
        return (
            "HYPOTHESIS",
            "Analytical hypothesis or community proposal layer",
        );
    }
    if lower == "jayco-1980s-vintage-camper"
        || lower.starts_with("vintage-windup-camper")
        || lower.starts_with("car-passat-b7")
        || lower.starts_with("era-vehicle-")
        || lower.starts_with("starlink-mini")
        || lower.starts_with("solar-array")
        || lower.starts_with("field-studio-")
        || lower.starts_with("cotter-cg-")
        || lower.starts_with("cotter-dome-tent")
        || lower.starts_with("cotter-river-access-steps")
        || lower.starts_with("footbridge")
        || lower.starts_with("humancentrichealth-")
        || is_explorer_tim_subject(&lower)
    {
        return (
            "MODEL ESTIMATE",
            "Parametric 10D engineering or anatomical reconstruction",
        );
    }
    (
        "EMPIRICAL",
        "Empirically anchored SE Australia GIS, hydrology, or biosphere record",
    )
}

fn classify_picked_asset_kind(w: &World, asset_id: &str) -> &'static str {
    let lower = asset_id.to_ascii_lowercase();
    if lower == "jayco-1980s-vintage-camper"
        || lower.starts_with("vintage-windup-camper")
        || lower.contains("camper")
        || lower.contains("jayco")
    {
        return "camper";
    }
    if lower.starts_with("car-passat-b7")
        || lower.starts_with("era-vehicle-")
        || lower == "ocs-star-taxi"
        || lower.contains("vehicle")
        || lower.contains("taxi")
    {
        return "vehicle";
    }
    if lower.starts_with("starlink-mini")
        || lower.starts_with("solar-array")
        || lower.starts_with("field-studio-")
        || lower.contains("awning")
        || lower.contains("desk")
        || lower.contains("laptop")
    {
        return "camp-gear";
    }
    if is_explorer_tim_subject(&lower)
        || lower.contains("explorer")
        || lower.contains("pilot")
        || lower.starts_with("humancentrichealth-")
    {
        return "explorer";
    }
    let norm = lower.strip_suffix("-rhizosphere").unwrap_or(&lower);
    let species_kingdom = PLAY_BRIDGE.with(|b| {
        b.borrow()
            .species_entries
            .iter()
            .find(|s| s.slug == norm || s.slug == lower)
            .map(|s| s.kingdom.clone())
    });
    if let Some(kingdom) = species_kingdom {
        if kingdom.eq_ignore_ascii_case("Animalia") || kingdom.to_ascii_lowercase().contains("fauna") {
            return "fauna";
        }
        return "flora";
    }
    if species_for_asset(w, asset_id).is_some() {
        if lower.contains("kangaroo")
            || lower.contains("platypus")
            || lower.contains("wombat")
            || lower.contains("magpie")
            || lower.contains("kookaburra")
            || lower.contains("cockatoo")
            || lower.contains("rosella")
            || lower.contains("echidna")
            || lower.contains("wallaby")
            || lower.contains("koala")
            || lower.contains("possum")
            || lower.contains("galah")
            || lower.contains("emu")
        {
            return "fauna";
        }
        return "flora";
    }
    if lower.starts_with("ambient-")
        || lower.contains("kangaroo")
        || lower.contains("platypus")
        || lower.contains("wombat")
        || lower.contains("magpie")
        || lower.contains("kookaburra")
        || lower.contains("bird")
        || lower.contains("fish")
        || lower.contains("frog")
    {
        return "fauna";
    }
    if lower.contains("eucalyptus")
        || lower.contains("acacia")
        || lower.contains("casuarina")
        || lower.contains("banksia")
        || lower.contains("grevillea")
        || lower.contains("callistemon")
        || lower.contains("lomandra")
        || lower.contains("tree")
        || lower.contains("shrub")
        || lower.contains("grass")
        || lower.contains("fern")
        || lower.contains("rhizosphere")
    {
        return "flora";
    }
    "structure"
}

fn display_label_for_picked_asset(w: &World, asset_id: &str) -> String {
    if asset_id == "jayco-1980s-vintage-camper" {
        return "1980s Vintage Jayco Camper".to_string();
    }
    if asset_id.starts_with("car-passat-b7") {
        return "VW Passat B7 Wagon".to_string();
    }
    if asset_id == "ocs-star-taxi" {
        return "OCS Star Taxi".to_string();
    }
    if asset_id.starts_with("starlink-mini") {
        return "Starlink Mini Dish".to_string();
    }
    if asset_id.starts_with("solar-array") {
        return "Solar Array".to_string();
    }
    if is_explorer_tim_subject(asset_id) {
        return EXPLORER_TIM_SUBJECT_LABEL.to_string();
    }
    if let Some(lbl) = w
        .macros
        .as_ref()
        .and_then(|live| live.group_id_for_asset(asset_id).and_then(|g| live.group_label_for(g)))
    {
        return lbl.to_string();
    }
    let norm = asset_id.strip_suffix("-rhizosphere").unwrap_or(asset_id);
    if let Some(sp_lbl) = PLAY_BRIDGE.with(|b| {
        b.borrow()
            .species_entries
            .iter()
            .find(|s| s.slug == norm || s.slug == asset_id)
            .map(|s| {
                if s.vernacular_name.is_empty() {
                    s.scientific_name.clone()
                } else {
                    s.vernacular_name.clone()
                }
            })
    }) {
        return sp_lbl;
    }
    let base = asset_id.split("--").next().unwrap_or(asset_id);
    base.split('-')
        .filter(|p| !p.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Secondary-button (right-click) context menu: opens object information and activatable actions,
/// or a place/ground context menu if right-clicking open terrain.
pub(super) fn open_context_menu_at(
    w: &mut World,
    x: f32,
    y: f32,
    width: u32,
    height: u32,
) -> Result<(), JsValue> {
    if nearest_asset(w, x, y, width, height).is_some() {
        return pick_at(w, x, y, width, height);
    }
    close_toolbox();
    let rect = w.canvas.get_bounding_client_rect();
    let client_x = rect.left() + (x as f64) * rect.width() / (width.max(1) as f64);
    let client_y = rect.top() + (y as f64) * rect.height() / (height.max(1) as f64);
    super::ui::emit_custom_event(
        "webizen:radial-orb-open",
        &json!({
            "x": client_x,
            "y": client_y,
            "asset_id": "cotter-bend-terrain",
            "label": "Cotter Bend · Murrumbidgee Valley",
            "kind": "place",
            "epistemic": "E1",
            "epistemic_note": "Real-world WGS-84 / LocalEnu catchment terrain. Left-click terrain to walk there; right-click any object for its actions & semantic info.",
            "ocs_coords": "-35.3250°, 148.9516° · LocalEnu",
        }),
    );
    w.receipt["play_pick"] = json!("context-place");
    w.receipt["picked_pixel"] = json!([x, y]);
    Ok(())
}

/// Primary-button (left-click) interaction in Observe / Walk modes (never in Drive or Fly):
/// - Clicking terrain or a distant object (> 5.5 m) moves the character smoothly to that location.
/// - Clicking a nearby object (<= 5.5 m) opens its semantic information and activatable actions.
pub(super) fn navigate_or_inspect_at(
    w: &mut World,
    x: f32,
    y: f32,
    width: u32,
    height: u32,
) -> Result<(), JsValue> {
    if let Some((placement_id, asset_id)) = nearest_asset(w, x, y, width, height) {
        let obj_pos = w
            .scene
            .assets
            .iter()
            .find(|a| a.id == asset_id)
            .and_then(|a| {
                a.placements
                    .iter()
                    .find(|p| p.id == placement_id)
                    .or_else(|| a.placements.first())
            })
            .map(|p| [p.translation[0], p.translation[2]]);
        let cam_xz = [w.camera.target[0] as f64, w.camera.target[2] as f64];
        let dist_m = obj_pos
            .map(|p| (p[0] - cam_xz[0]).hypot(p[1] - cam_xz[1]))
            .unwrap_or(0.0);
        if dist_m > 5.5 && super::locomotion::current_mode() == super::locomotion::MovementMode::WalkExplore {
            if let Some([tx, tz]) = obj_pos {
                close_toolbox();
                super::locomotion::set_walk_goal_world(tx, tz);
                let label = display_label_for_picked_asset(w, &asset_id);
                text(
                    "native-world-status",
                    &format!("Walking to {label}. Click when near or right-click anytime for actions & info."),
                );
                w.receipt["play_pick"] = json!("walk-to-object");
                return Ok(());
            }
        }
        return pick_at(w, x, y, width, height);
    }
    if super::locomotion::current_mode() == super::locomotion::MovementMode::ObserveOrbit {
        if super::locomotion::tap_terrain_at(w, x, y, width, height) {
            let _ = super::locomotion::set_mode(w, super::locomotion::MovementMode::WalkExplore);
            close_toolbox();
            w.receipt["play_pick"] = json!("tap-walk");
            text(
                "native-world-status",
                "Walking to clicked location. Right-click any object for actions & info.",
            );
            return Ok(());
        }
    } else if super::locomotion::current_mode() == super::locomotion::MovementMode::WalkExplore
        && super::locomotion::tap_terrain_at(w, x, y, width, height)
    {
        close_toolbox();
        w.receipt["play_pick"] = json!("tap-walk");
        text(
            "native-world-status",
            "Walking to clicked location. Right-click any object for actions & info.",
        );
        return Ok(());
    }
    close_toolbox();
    w.play_focus_group = None;
    Ok(())
}

pub(super) fn pick_at(w: &mut World, x: f32, y: f32, width: u32, height: u32) -> Result<(), JsValue> {
    if !w.pending_pick {
        if let Err(e) = w.portal.select_node_at(x, y, width, height) {
            show_error(e);
        }
        w.pending_pick = true;
        w.pending_pick_age = 0;
    }
    if let Some((_placement_id, asset_id)) = nearest_asset(w, x, y, width, height) {
        close_toolbox();
        let rect = w.canvas.get_bounding_client_rect();
        let client_x = rect.left() + (x as f64) * rect.width() / (width.max(1) as f64);
        let client_y = rect.top() + (y as f64) * rect.height() / (height.max(1) as f64);
        let display_label = display_label_for_picked_asset(w, &asset_id);
        let kind = classify_picked_asset_kind(w, &asset_id);
        let (epistemic_code, epistemic_note) = epistemic_badge_for_asset(&asset_id);
        super::ui::emit_custom_event(
            "webizen:radial-orb-open",
            &json!({
                "x": client_x,
                "y": client_y,
                "asset_id": asset_id,
                "label": display_label,
                "kind": kind,
                "epistemic": epistemic_code,
                "epistemic_note": epistemic_note,
                "ocs_coords": "-35.3250°, 148.9516° · LocalEnu",
            }),
        );
        w.receipt["play_pick"] = json!("cpu");
        w.receipt["picked_pixel"] = json!([x, y]);
        return Ok(());
    }
    if super::locomotion::current_mode() == super::locomotion::MovementMode::WalkExplore
        && super::locomotion::tap_terrain_at(w, x, y, width, height)
    {
        close_toolbox();
        w.receipt["play_pick"] = json!("tap-walk");
        w.receipt["picked_pixel"] = json!([x, y]);
        text("native-world-status", "Walking toward tapped point. Tap an object or press E to inspect.");
        return Ok(());
    }
    // Empty sky/ground click: close any open toolbox silently (no "This: Nothing to do with this yet." popup).
    close_toolbox();
    w.play_focus_group = None;
    w.receipt["play_pick"] = json!("cpu-miss");
    w.receipt["picked_pixel"] = json!([x, y]);
    w.receipt["play_toolbox"] = json!({
        "group": Value::Null,
        "placement": Value::Null,
        "asset": Value::Null,
        "sparql_hits": 0,
        "actions": []
    });
    Ok(())
}

/// Inspect nearest species, camp rig group, or exhibit within interaction range (`E` / Inspect pill).
pub(super) fn interact_nearest(w: &mut World) -> Result<bool, JsValue> {
    let origin = w.camera.target;
    let uploaded = uploaded_ids(w);
    let mut best_priority: Option<(f32, String, String)> = None;
    let mut best_any: Option<(f32, String, String)> = None;

    for asset in &w.scene.assets {
        if asset.id == "gpu-suffix"
            || asset.id == "habitat-terrain"
            || asset.id.starts_with("catchment-600m-")
        {
            continue;
        }
        if let Some(ids) = uploaded.as_ref() {
            if !ids.contains(asset.id.as_str()) {
                continue;
            }
        }
        let has_placement = !asset.placements.is_empty();
        let extra = w
            .macros
            .as_ref()
            .map(|live| live.overlay(&asset.id, has_placement))
            .unwrap_or([0.; 3]);
        let is_priority = w
            .macros
            .as_ref()
            .and_then(|live| live.group_id_for_asset(&asset.id))
            .is_some()
            || species_for_asset(w, &asset.id).is_some();

        let check_pos = |pos: [f32; 3],
                         placement_id: String,
                         best_priority: &mut Option<(f32, String, String)>,
                         best_any: &mut Option<(f32, String, String)>| {
            let dx = pos[0] - origin[0];
            let dy = pos[1] - origin[1];
            let dz = pos[2] - origin[2];
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            if dist > 28.0 {
                return;
            }
            let slot = if is_priority { best_priority } else { best_any };
            if slot.as_ref().map(|(d, _, _)| dist < *d).unwrap_or(true) {
                *slot = Some((dist, placement_id, asset.id.clone()));
            }
        };

        if has_placement {
            for placement in &asset.placements {
                check_pos(
                    [
                        (placement.translation[0] + extra[0]) as f32,
                        (placement.translation[1] + extra[1]) as f32,
                        (placement.translation[2] + extra[2]) as f32,
                    ],
                    placement.id.clone(),
                    &mut best_priority,
                    &mut best_any,
                );
            }
        } else {
            check_pos(
                [extra[0] as f32, extra[1] as f32, extra[2] as f32],
                asset.id.clone(),
                &mut best_priority,
                &mut best_any,
            );
        }
    }

    if let Some((_, placement_id, asset_id)) = best_priority.or(best_any) {
        fill_toolbox(w, &placement_id, &asset_id)?;
        return Ok(true);
    }

    // Search the 317 SE Australia catchment species placements in PLAY_BRIDGE.
    let nearest_catchment = PLAY_BRIDGE.with(|b| {
        let br = b.borrow();
        find_nearest_catchment_placement(origin, &br.placements, 35.0)
            .or_else(|| find_nearest_catchment_placement(origin, &br.placements, 120.0))
            .map(|(dist, idx)| (dist, br.placements[idx].clone()))
    });
    if let Some((_, placement_ref)) = nearest_catchment {
        fill_toolbox(w, &placement_ref.id, &placement_ref.slug)?;
        return Ok(true);
    }

    if let Some(places) = w.graph.places.as_array() {
        let mut best_place: Option<(f32, &Value)> = None;
        for p in places {
            let Some(pos) = p.get("position").and_then(Value::as_array) else {
                continue;
            };
            if pos.len() < 3 {
                continue;
            }
            let px = pos[0].as_f64().unwrap_or(0.0) as f32;
            let py = pos[1].as_f64().unwrap_or(0.0) as f32;
            let pz = pos[2].as_f64().unwrap_or(0.0) as f32;
            let dist = ((px - origin[0]).powi(2) + (py - origin[1]).powi(2) + (pz - origin[2]).powi(2)).sqrt();
            if dist <= 40.0 && best_place.as_ref().map(|(d, _)| dist < *d).unwrap_or(true) {
                best_place = Some((dist, p));
            }
        }
        if let Some((_, place_val)) = best_place {
            let id = place_val["id"].as_str().unwrap_or("exhibit");
            let title = place_val["title"].as_str().unwrap_or(id);
            let desc = place_val["description"].as_str().unwrap_or("");
            if let Some(box_el) = doc().get_element_by_id("native-play-toolbox") {
                box_el.remove_attribute("hidden")?;
                text("native-play-toolbox-title", title);
                text("native-play-toolbox-copy", desc);
                text("native-world-status", &format!("Inspecting {title}."));
                if let Some(nav) = doc().get_element_by_id("native-play-toolbox-actions") {
                    nav.set_text_content(None);
                }
            }
            w.receipt["inspected_exhibit"] = json!({"id": id, "title": title});
            return Ok(true);
        }
    }

    text(
        "native-world-status",
        "No species or exhibit within reach. Walk or fly closer, then press E or tap Inspect.",
    );
    Ok(false)
}

pub(super) fn follow_camera(w: &mut World) -> Result<(), JsValue> {
    if is_vehicle_active()
        || !w.play_mode
        || w.drag.is_some()
        || super::locomotion::current_mode() != super::locomotion::MovementMode::ObserveOrbit
        || super::locomotion::current_regime() != ScaleRegime::LocalEnu
    {
        return Ok(());
    }
    let Some(live) = w.macros.as_ref() else {
        return Ok(());
    };
    let target = live.focus_world();
    if !target.iter().all(|v| v.is_finite()) {
        return Ok(());
    }
    // Respect manual Shift+Drag / middle-drag panning (`CAM-05`): only re-lock onto `live.focus_world()`
    // if the macro travelling party itself actively moved (`> 1 mm`), never fighting user pan!
    let should_follow = PLAY_BRIDGE.with(|b| {
        let Ok(mut br) = b.try_borrow_mut() else {
            return false;
        };
        let focus_moved = match br.last_macro_focus {
            Some(prev) => {
                (prev[0] - target[0]).abs()
                    + (prev[1] - target[1]).abs()
                    + (prev[2] - target[2]).abs()
                    > 1.0e-3
            }
            None => false,
        };
        br.last_macro_focus = Some(target);
        if focus_moved {
            br.manual_pan_active = false;
            true
        } else {
            !br.manual_pan_active
        }
    });
    if !should_follow {
        return Ok(());
    }
    if w.camera.target == target && w.goal.target == target {
        return Ok(());
    }
    w.camera.target = target;
    w.goal.target = target;
    set_camera(w)
}

pub(super) fn refresh_toolbox(w: &mut World) -> Result<(), JsValue> {
    let Some(group_id) = w.play_focus_group.clone() else {
        return Ok(());
    };
    let asset = w
        .receipt
        .get("play_toolbox")
        .and_then(|v| v.get("asset"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let placement = w
        .receipt
        .get("play_toolbox")
        .and_then(|v| v.get("placement"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if asset.is_empty() {
        render_toolbox(&group_id, w.macros.as_ref().and_then(|l| l.group_label_for(&group_id)).unwrap_or(group_id.as_str()), &[], 0)?;
        return Ok(());
    }
    let _ = group_id;
    fill_toolbox(w, &placement, &asset)
}

fn install_toggle(state: &Shared) -> Result<(), JsValue> {
    let button = element("native-play-toggle", "button")?;
    button.set_attribute("type", "button")?;
    button.set_attribute("aria-pressed", "false")?;
    button.set_attribute("aria-label", "Enter interactive field mode")?;
    button.set_text_content(Some("Play"));
    let s = state.clone();
    event(button.unchecked_ref(), "click", move |_| {
        if let Err(e) = toggle_play(&s) {
            show_error(e);
        }
    })?;
    Ok(())
}

fn install_toolbox(state: &Shared) -> Result<(), JsValue> {
    let box_el = element("native-play-toolbox", "aside")?;
    box_el.set_attribute("role", "dialog")?;
    box_el.set_attribute("aria-label", "Actions for the selected thing")?;
    box_el.set_attribute("hidden", "")?;
    let title = doc().create_element("h2")?;
    title.set_id("native-play-toolbox-title");
    title.set_text_content(Some("Toolbox"));
    box_el.append_child(&title)?;
    let copy = doc().create_element("p")?;
    copy.set_id("native-play-toolbox-copy");
    box_el.append_child(&copy)?;
    let actions = doc().create_element("nav")?;
    actions.set_id("native-play-toolbox-actions");
    actions.set_class_name("native-controls");
    actions.set_attribute("aria-label", "Actions")?;
    box_el.append_child(&actions)?;
    let close = super::ui::button(&box_el, "Close")?;
    close.set_id("native-play-toolbox-close");
    let s = state.clone();
    event(close.unchecked_ref(), "click", move |_| {
        close_toolbox();
        s.borrow_mut().play_focus_group = None;
    })?;
    let s = state.clone();
    event(box_el.unchecked_ref(), "click", move |e| {
        let Some(start) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        let mut node = Some(start);
        while let Some(el) = node {
            if let Some(action) = el.get_attribute("data-action") {
                if action == "toggle-rhizosphere-xray" {
                    let mut w = s.borrow_mut();
                    let active = super::locomotion::toggle_rhizosphere_xray(&mut w);
                    PLAY_BRIDGE.with(|b| {
                        b.borrow_mut().rhizosphere_lens.set_active(active, None);
                    });
                    publish_ewm_state(&mut w);
                    let re_inspect = PLAY_BRIDGE.with(|b| {
                        let br = b.borrow();
                        match (&br.last_inspected_placement, &br.last_inspected_slug) {
                            (Some(p), Some(sl)) => Some((p.clone(), sl.clone())),
                            _ => None,
                        }
                    });
                    if let Some((placement_id, slug)) = re_inspect {
                        let _ = fill_toolbox(&mut w, &placement_id, &slug);
                    }
                    return;
                }
                if action == "vocalize-species-call" {
                    let qac_url = el.get_attribute("data-qac-url").unwrap_or_default();
                    let dist = el
                        .get_attribute("data-distance-m")
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(12.0);
                    set_audio_opt_in(true);
                    let dispatch = vocalize_species_call(&qac_url, dist);
                    let mut w = s.borrow_mut();
                    w.receipt["spatial_audio_dispatch"] = json!({
                        "qac_url": dispatch.qac_url,
                        "distance_m": dispatch.distance_m,
                        "gain": dispatch.gain,
                        "attenuation_db": dispatch.attenuation_db,
                        "lowpass_hz": dispatch.lowpass_hz,
                        "audible": dispatch.audible,
                        "status": dispatch.status,
                    });
                    text("native-world-status", &dispatch.status);
                    publish_ewm_state(&mut w);
                    return;
                }
            }
            node = el.parent_element();
        }
    })?;
    let s = state.clone();
    event(actions.unchecked_ref(), "click", move |e| {
        let Some(start) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        let mut node = Some(start);
        while let Some(el) = node {
            if let Some(action) = el.get_attribute("data-action") {
                if !action.is_empty() {
                    if let Err(err) = macros::fire(&mut s.borrow_mut(), &action) {
                        show_error(err);
                        return;
                    }
                    if let Err(err) = refresh_toolbox(&mut s.borrow_mut()) {
                        show_error(err);
                    }
                    return;
                }
            }
            node = el.parent_element();
        }
    })?;
    Ok(())
}

fn install_escape(state: &Shared) -> Result<(), JsValue> {
    let s = state.clone();
    event(
        web_sys::window().unwrap().unchecked_ref(),
        "keydown",
        move |e| {
            let Ok(k) = e.dyn_into::<KeyboardEvent>() else {
                return;
            };
            if k.key() != "Escape" {
                return;
            }
            let toolbox_open = doc()
                .get_element_by_id("native-play-toolbox")
                .map(|el| !el.has_attribute("hidden"))
                .unwrap_or(false);
            if toolbox_open {
                k.prevent_default();
                close_toolbox();
                s.borrow_mut().play_focus_group = None;
                return;
            }
            if is_vehicle_active() {
                k.prevent_default();
                set_vehicle_active(&s, Some(false));
                return;
            }
            let not_observe =
                super::locomotion::current_mode() != super::locomotion::MovementMode::ObserveOrbit;
            if not_observe {
                k.prevent_default();
                let mut w = s.borrow_mut();
                if let Err(err) = super::locomotion::set_mode(
                    &mut w,
                    super::locomotion::MovementMode::ObserveOrbit,
                ) {
                    show_error(err);
                }
                drop(w);
                if s.borrow().play_mode {
                    if let Err(err) = leave_play(&s) {
                        show_error(err);
                    }
                } else {
                    text("native-world-status", OBSERVE_STATUS);
                }
                return;
            }
            if s.borrow().play_mode {
                k.prevent_default();
                if let Err(err) = leave_play(&s) {
                    show_error(err);
                }
            }
        },
    )?;
    Ok(())
}

fn toggle_play(state: &Shared) -> Result<(), JsValue> {
    if state.borrow().play_mode {
        leave_play(state)
    } else {
        enter_play(state)
    }
}

fn enter_play(state: &Shared) -> Result<(), JsValue> {
    {
        let mut w = state.borrow_mut();
        if w.play_mode {
            return Ok(());
        }
        w.play_observer = Some(w.camera.clone());
        w.play_purpose = w
            .receipt
            .get("purpose")
            .and_then(Value::as_str)
            .unwrap_or("learn")
            .to_string();
        w.play_mode = true;
        if w.goal.zoom > 18.0 {
            w.goal.zoom = PLAY_ZOOM;
        }
        if w.goal.pitch < PLAY_PITCH_FLOOR {
            w.goal.pitch = PLAY_PITCH_FLOOR;
        }
        w.camera.zoom = w.goal.zoom;
        w.camera.pitch = w.goal.pitch;
        if let Some(live) = w.macros.as_ref() {
            let target = live.focus_world();
            if target.iter().all(|v| v.is_finite()) {
                w.camera.target = target;
                w.goal.target = target;
            }
        }
        set_camera(&mut w)?;
        w.receipt["play_mode"] = json!(true);
        w.canvas.set_attribute(
            "aria-label",
            "Play mode. WASD moves you. Click something to see what you can do. Escape returns you to observing.",
        )?;
        let canvas_el: web_sys::HtmlElement = w.canvas.clone().unchecked_into();
        let _ = canvas_el.focus();
    }
    html_class(true, "play-mode");
    if let Some(button) = doc().get_element_by_id("native-play-toggle") {
        button.set_text_content(Some("Observe"));
        button.set_attribute("aria-pressed", "true")?;
        button.set_attribute("aria-label", "Leave play mode and observe the world")?;
    }
    if let Some(select) = doc()
        .get_element_by_id("native-purpose")
        .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
    {
        select.set_value("participate");
    }
    super::ui::set_purpose(state, "participate")?;
    if super::locomotion::current_mode() == super::locomotion::MovementMode::ObserveOrbit {
        if let Err(err) = super::locomotion::set_mode(
            &mut state.borrow_mut(),
            super::locomotion::MovementMode::WalkExplore,
        ) {
            show_error(err);
        }
    }
    text("native-world-status", PLAY_STATUS);
    Ok(())
}

fn leave_play(state: &Shared) -> Result<(), JsValue> {
    if super::locomotion::current_mode() != super::locomotion::MovementMode::ObserveOrbit {
        let _ = super::locomotion::set_mode(
            &mut state.borrow_mut(),
            super::locomotion::MovementMode::ObserveOrbit,
        );
    }
    let purpose = {
        let mut w = state.borrow_mut();
        if !w.play_mode {
            return Ok(());
        }
        w.play_mode = false;
        w.play_focus_group = None;
        if let Some(prev) = w.play_observer.take() {
            w.goal.yaw = prev.yaw;
            w.goal.pitch = prev.pitch;
            w.goal.zoom = prev.zoom;
            w.camera.yaw = prev.yaw;
            w.camera.pitch = prev.pitch;
            w.camera.zoom = prev.zoom;
        }
        set_camera(&mut w)?;
        w.receipt["play_mode"] = json!(false);
        w.receipt["play_toolbox"] = Value::Null;
        w.canvas.set_attribute(
            "aria-label",
            "Interactive native world. Use arrow keys to look around, plus and minus to zoom.",
        )?;
        w.play_purpose.clone()
    };
    html_class(false, "play-mode");
    close_toolbox();
    if let Some(button) = doc().get_element_by_id("native-play-toggle") {
        button.set_text_content(Some("Play"));
        button.set_attribute("aria-pressed", "false")?;
        button.set_attribute("aria-label", "Enter interactive field mode")?;
    }
    let restore = if purpose.is_empty() {
        "learn".to_string()
    } else {
        purpose
    };
    if let Some(select) = doc()
        .get_element_by_id("native-purpose")
        .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
    {
        select.set_value(&restore);
    }
    super::ui::set_purpose(state, &restore)?;
    text("native-world-status", OBSERVE_STATUS);
    Ok(())
}

fn species_for_asset<'a>(w: &'a World, asset_id: &str) -> Option<&'a super::catalog::SpeciesCatalogEntry> {
    let ewm = w.ewm.as_ref()?;
    let norm = asset_id.strip_suffix("-rhizosphere").unwrap_or(asset_id);
    ewm.catalog
        .species
        .iter()
        .find(|s| norm == s.slug || norm.starts_with(&format!("{}-", s.slug)) || norm.contains(&s.slug))
}

fn instrument_species_for_asset(
    w: &World,
    placement_id: &str,
    asset_id: &str,
) -> Option<(InstrumentSpeciesEntry, InstanceState64, f32)> {
    let norm = asset_id.strip_suffix("-rhizosphere").unwrap_or(asset_id);
    let cam_target = w.camera.target;

    let from_bridge = PLAY_BRIDGE.with(|b| {
        let br = b.borrow();
        let entry = br
            .species_entries
            .iter()
            .find(|s| norm == s.slug || norm.starts_with(&format!("{}-", s.slug)) || norm.contains(&s.slug))
            .cloned()?;
        let matched_placement = br
            .placements
            .iter()
            .find(|p| p.id == placement_id && p.slug == entry.slug)
            .or_else(|| {
                br.placements
                    .iter()
                    .filter(|p| p.slug == entry.slug)
                    .min_by(|a, b| {
                        let da = (a.pos[0] - cam_target[0]).powi(2)
                            + (a.pos[1] - cam_target[1]).powi(2)
                            + (a.pos[2] - cam_target[2]).powi(2);
                        let db = (b.pos[0] - cam_target[0]).powi(2)
                            + (b.pos[1] - cam_target[1]).powi(2)
                            + (b.pos[2] - cam_target[2]).powi(2);
                        da.total_cmp(&db)
                    })
            });
        let (state64, dist_m) = if let Some(p) = matched_placement {
            let dx = p.pos[0] - cam_target[0];
            let dy = p.pos[1] - cam_target[1];
            let dz = p.pos[2] - cam_target[2];
            (p.state64, (dx * dx + dy * dy + dz * dz).sqrt())
        } else {
            (InstanceState64::new(1, 0.85, 1.0, 1.0, [0.1; 4]), 12.0)
        };
        Some((entry, state64, dist_m))
    });
    if from_bridge.is_some() {
        return from_bridge;
    }
    let cat_entry = species_for_asset(w, asset_id)?;
    let fallback = InstrumentSpeciesEntry::from_catalog_entry(
        cat_entry,
        &cat_entry.ecological_zone,
        if cat_entry.kingdom.eq_ignore_ascii_case("flora") {
            "sessile_flora"
        } else {
            "saltatorial"
        },
        "SE Australian Country (custodial attribution in taxon.q42)",
        None,
    );
    Some((
        fallback,
        InstanceState64::new(1, 0.85, 1.0, 1.0, [0.1; 4]),
        12.0,
    ))
}

fn fill_toolbox(w: &mut World, placement_id: &str, asset_id: &str) -> Result<(), JsValue> {
    let group_id = w
        .macros
        .as_ref()
        .and_then(|live| live.group_id_for_asset(asset_id))
        .map(str::to_string);
    let Some(group_id) = group_id else {
        w.play_focus_group = None;
        if let Some((species, state64, dist_m)) =
            instrument_species_for_asset(w, placement_id, asset_id)
        {
            let title = if species.vernacular_name.is_empty() {
                species.scientific_name.clone()
            } else {
                format!("{} ({})", species.vernacular_name, species.scientific_name)
            };
            let rhizo_active = rhizosphere_xray_active();
            let lens = PLAY_BRIDGE.with(|b| {
                let mut br = b.borrow_mut();
                if br.rhizosphere_lens.active != rhizo_active {
                    br.rhizosphere_lens.set_active(rhizo_active, None);
                }
                br.last_inspected_slug = Some(species.slug.clone());
                br.last_inspected_placement = Some(placement_id.to_string());
                br.active_subject_id = species.slug.clone();
                br.active_subject_label = title.clone();
                br.rhizosphere_lens
            });
            let card_html =
                render_species_card_html_with_lens(&species, &state64, &lens, dist_m);
            if let Some(box_el) = doc().get_element_by_id("native-play-toolbox") {
                box_el.remove_attribute("hidden")?;
                text("native-play-toolbox-title", &title);
                if let Some(copy_el) = doc().get_element_by_id("native-play-toolbox-copy") {
                    copy_el.set_inner_html(&card_html);
                    if let Some(call_btn) = copy_el
                        .query_selector("[data-action='vocalize-species-call']")
                        .ok()
                        .flatten()
                    {
                        let _ =
                            call_btn.set_attribute("data-distance-m", &format!("{dist_m:.2}"));
                    }
                }
                text("native-world-status", &format!("Inspecting {title}."));
                if let Some(nav) = doc().get_element_by_id("native-play-toolbox-actions") {
                    nav.set_text_content(None);
                }
            }
            if is_audio_opt_in_granted() {
                if let Some(ref qac_url) = species.call_qac_url {
                    let dispatch = vocalize_species_call(qac_url, dist_m);
                    w.receipt["spatial_audio_dispatch"] = json!({
                        "qac_url": dispatch.qac_url,
                        "distance_m": dispatch.distance_m,
                        "gain": dispatch.gain,
                        "attenuation_db": dispatch.attenuation_db,
                        "lowpass_hz": dispatch.lowpass_hz,
                        "audible": dispatch.audible,
                        "status": dispatch.status,
                    });
                }
            }
            w.receipt["inspected_species"] = json!({
                "taxon_iri": species.taxon_iri,
                "slug": species.slug,
                "scientific_name": species.scientific_name,
                "vernacular_name": species.vernacular_name,
                "kingdom": species.kingdom,
                "ecological_zone": species.ecological_zone,
                "catchment_zone": species.catchment_zone,
                "distance_m": dist_m,
                "has_rhizosphere": species.rhizosphere_url.is_some(),
                "has_field_emf": !species.field_emf_url.is_empty(),
                "has_call_qac": species.call_qac_url.is_some(),
                "placement": placement_id,
                "asset": asset_id
            });
            publish_ewm_state(w);
            return Ok(());
        }
        show_empty_toolbox(asset_id);
        w.receipt["play_toolbox"] = json!({
            "group": Value::Null,
            "placement": placement_id,
            "asset": asset_id,
            "sparql_hits": 0,
            "actions": []
        });
        return Ok(());
    };
    let label = w
        .macros
        .as_ref()
        .and_then(|live| live.group_label_for(&group_id))
        .unwrap_or(group_id.as_str())
        .to_string();
    let query = knowledge::actions_about_group_query(&group_id);
    let sparql_ids: Vec<String> = match query.as_ref() {
        Some(q) => match knowledge::sparql(&mut w.host, q) {
            Ok(result) => knowledge::sparql_iris(&w.host, &result, 0)
                .into_iter()
                .filter_map(|iri| iri.rsplit('/').next().map(str::to_string))
                .collect(),
            Err(_) => Vec::new(),
        },
        None => Vec::new(),
    };
    let sparql_hits = sparql_ids.len();
    let permitted: Vec<(String, String)> = w
        .macros
        .as_ref()
        .map(|live| {
            live.permitted_actions_about(&group_id)
                .into_iter()
                .map(|a| (a.id.clone(), a.label.clone()))
                .collect()
        })
        .unwrap_or_default();
    let actions: Vec<(String, String)> = if sparql_hits == 0 {
        permitted
    } else {
        permitted
            .into_iter()
            .filter(|(id, _)| sparql_ids.iter().any(|s| s == id))
            .collect()
    };
    w.play_focus_group = Some(group_id.clone());
    w.receipt["play_toolbox"] = json!({
        "group": group_id,
        "placement": placement_id,
        "asset": asset_id,
        "sparql_hits": sparql_hits,
        "actions": actions.iter().map(|(id, _)| id).cloned().collect::<Vec<_>>()
    });
    render_toolbox(&group_id, &label, &actions, sparql_hits)?;
    Ok(())
}

fn render_toolbox(
    group_id: &str,
    label: &str,
    actions: &[(String, String)],
    _sparql_hits: usize,
) -> Result<(), JsValue> {
    let Some(box_el) = doc().get_element_by_id("native-play-toolbox") else {
        return Ok(());
    };
    box_el.remove_attribute("hidden")?;
    text("native-play-toolbox-title", label);
    let copy = if actions.is_empty() {
        EMPTY_COPY.to_string()
    } else {
        format!("Things you can do with the {label}.")
    };
    text("native-play-toolbox-copy", &copy);
    text("native-world-status", &copy);
    let Some(nav) = doc().get_element_by_id("native-play-toolbox-actions") else {
        return Ok(());
    };
    nav.set_text_content(None);
    nav.set_attribute("data-group", group_id)?;
    for (id, label) in actions {
        let b = super::ui::button(&nav, label)?;
        b.set_attribute("data-action", id)?;
    }
    if actions.is_empty() {
        text("native-world-status", EMPTY_COPY);
    }
    Ok(())
}

fn show_empty_toolbox(what: &str) {
    let _ = what;
    let _ = render_toolbox("", "This", &[], 0);
}

fn close_toolbox() {
    if let Some(el) = doc().get_element_by_id("native-play-toolbox") {
        let _ = el.set_attribute("hidden", "");
    }
    if let Some(nav) = doc().get_element_by_id("native-play-toolbox-actions") {
        nav.set_text_content(None);
    }
}

fn placement_for_semantic(w: &World, hex: &str) -> Option<(String, String)> {
    for asset in &w.scene.assets {
        if asset.placements.is_empty() {
            let token = format!("urn:webizen:placement:{}", asset.id);
            if format!("{:016x}", hash_token(&token)) == hex {
                return Some((asset.id.clone(), asset.id.clone()));
            }
            continue;
        }
        for placement in &asset.placements {
            let token = format!("urn:webizen:placement:{}", placement.id);
            if format!("{:016x}", hash_token(&token)) == hex {
                return Some((placement.id.clone(), asset.id.clone()));
            }
        }
    }
    None
}

fn nearest_asset(w: &World, x: f32, y: f32, width: u32, height: u32) -> Option<(String, String)> {
    if width == 0 || height == 0 {
        return None;
    }
    let aspect = width as f32 / height as f32;
    let vp = orbit_view_projection_hor_plus(
        w.camera.yaw,
        w.camera.pitch,
        w.camera.zoom,
        w.camera.target,
        aspect,
        0.05,
        25_000.0,
        CAMERA_TAN_HALF_FOV,
        DEFAULT_MIN_HORIZ_FOV_RAD,
    );
    let slop = (PICK_SLOP_FRAC * (width.min(height) as f32)).clamp(PICK_SLOP_MIN, PICK_SLOP_MAX);
    let uploaded = uploaded_ids(w);
    let mut best_group: Option<(f32, f32, String, String)> = None;
    let mut best_any: Option<(f32, f32, String, String)> = None;
    for asset in &w.scene.assets {
        if asset.id == "gpu-suffix"
            || asset.id == "habitat-terrain"
            || asset.id.starts_with("catchment-600m-")
        {
            continue;
        }
        if let Some(ids) = uploaded.as_ref() {
            if !ids.contains(asset.id.as_str()) {
                continue;
            }
        }
        let has_placement = !asset.placements.is_empty();
        let extra = w
            .macros
            .as_ref()
            .map(|live| live.overlay(&asset.id, has_placement))
            .unwrap_or([0.; 3]);
        let grouped = w
            .macros
            .as_ref()
            .and_then(|live| live.group_id_for_asset(&asset.id))
            .is_some();
        if has_placement {
            for placement in &asset.placements {
                if placement.translation[1] < -200.0 || placement.scale[0] < 0.05 {
                    continue;
                }
                consider_point(
                    &vp,
                    [
                        (placement.translation[0] + extra[0]) as f32,
                        (placement.translation[1] + extra[1]) as f32,
                        (placement.translation[2] + extra[2]) as f32,
                    ],
                    x,
                    y,
                    width as f32,
                    height as f32,
                    slop,
                    grouped,
                    placement.id.clone(),
                    asset.id.clone(),
                    &mut best_group,
                    &mut best_any,
                );
            }
        } else {
            consider_point(
                &vp,
                [extra[0] as f32, extra[1] as f32, extra[2] as f32],
                x,
                y,
                width as f32,
                height as f32,
                slop,
                grouped,
                asset.id.clone(),
                asset.id.clone(),
                &mut best_group,
                &mut best_any,
            );
        }
    }
    best_group
        .or(best_any)
        .map(|(_, _, placement, asset)| (placement, asset))
}

fn uploaded_ids(w: &World) -> Option<BTreeSet<&str>> {
    let parts = w.upload.get("parts")?.as_array()?;
    if parts.is_empty() {
        return None;
    }
    Some(
        parts
            .iter()
            .filter_map(|part| part.get("id").and_then(Value::as_str))
            .collect(),
    )
}

fn consider_point(
    vp: &[[f32; 4]; 4],
    world: [f32; 3],
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    slop: f32,
    grouped: bool,
    placement_id: String,
    asset_id: String,
    best_group: &mut Option<(f32, f32, String, String)>,
    best_any: &mut Option<(f32, f32, String, String)>,
) {
    let Some((sx, sy, depth)) = screen_from_world(vp, world, width, height) else {
        return;
    };
    let dist = (sx - x).hypot(sy - y);
    if dist > slop {
        return;
    }
    let candidate = (dist, depth, placement_id, asset_id);
    if grouped {
        if better_hit(&candidate, best_group.as_ref()) {
            *best_group = Some(candidate);
        }
    } else if better_hit(&candidate, best_any.as_ref()) {
        *best_any = Some(candidate);
    }
}

fn better_hit(candidate: &(f32, f32, String, String), current: Option<&(f32, f32, String, String)>) -> bool {
    let Some(current) = current else {
        return true;
    };
    candidate.0 + candidate.1 * 0.01 < current.0 + current.1 * 0.01
}

fn screen_from_world(
    vp: &[[f32; 4]; 4],
    p: [f32; 3],
    width: f32,
    height: f32,
) -> Option<(f32, f32, f32)> {
    let clip_x = vp[0][0] * p[0] + vp[1][0] * p[1] + vp[2][0] * p[2] + vp[3][0];
    let clip_y = vp[0][1] * p[0] + vp[1][1] * p[1] + vp[2][1] * p[2] + vp[3][1];
    let clip_z = vp[0][2] * p[0] + vp[1][2] * p[1] + vp[2][2] * p[2] + vp[3][2];
    let clip_w = vp[0][3] * p[0] + vp[1][3] * p[1] + vp[2][3] * p[2] + vp[3][3];
    if !clip_w.is_finite() || clip_w.abs() < 1e-6 {
        return None;
    }
    let ndc_x = clip_x / clip_w;
    let ndc_y = clip_y / clip_w;
    let ndc_z = clip_z / clip_w;
    if !ndc_x.is_finite() || !ndc_y.is_finite() || !ndc_z.is_finite() {
        return None;
    }
    if ndc_z < 0.0 || ndc_z > 1.0 {
        return None;
    }
    Some((
        (ndc_x * 0.5 + 0.5) * width,
        (0.5 - ndc_y * 0.5) * height,
        ndc_z,
    ))
}

pub(super) fn html_class(add: bool, name: &str) {
    let Some(el) = doc().document_element() else {
        return;
    };
    let mut classes: Vec<String> = el
        .class_name()
        .split_whitespace()
        .filter(|c| *c != name)
        .map(str::to_string)
        .collect();
    if add {
        classes.push(name.to_string());
    }
    el.set_class_name(&classes.join(" "));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_from_world_maps_origin_to_canvas_centre() {
        let vp = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.5, 1.0],
        ];
        let (sx, sy, depth) = screen_from_world(&vp, [0.0, 0.0, 0.0], 1280.0, 800.0).unwrap();
        assert!((sx - 640.0).abs() < 0.01);
        assert!((sy - 400.0).abs() < 0.01);
        assert!((depth - 0.5).abs() < 0.01);
    }

    #[test]
    fn screen_from_world_rejects_behind_camera() {
        let vp = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, -0.5, 1.0],
        ];
        assert!(screen_from_world(&vp, [0.0, 0.0, 0.0], 1280.0, 800.0).is_none());
    }

    #[test]
    fn better_hit_prefers_nearer_pixel() {
        let a = (10.0, 0.2, "a".into(), "car".into());
        let b = (40.0, 0.1, "b".into(), "tree".into());
        assert!(better_hit(&a, Some(&b)));
        assert!(!better_hit(&b, Some(&a)));
    }

    #[test]
    fn parse_weather_regime_maps_all_five_regimes() {
        use super::super::celestial_sky::WeatherRegime;
        assert_eq!(parse_weather_regime("clear-cirrus"), Some(WeatherRegime::ClearCirrus));
        assert_eq!(parse_weather_regime("clear"), Some(WeatherRegime::ClearCirrus));
        assert_eq!(parse_weather_regime("fair-cumulus"), Some(WeatherRegime::FairCumulus));
        assert_eq!(parse_weather_regime("cumulus"), Some(WeatherRegime::FairCumulus));
        assert_eq!(parse_weather_regime("overcast"), Some(WeatherRegime::OvercastStratus));
        assert_eq!(parse_weather_regime("stratus"), Some(WeatherRegime::OvercastStratus));
        assert_eq!(parse_weather_regime("squall-rain"), Some(WeatherRegime::SquallRain));
        assert_eq!(parse_weather_regime("rain"), Some(WeatherRegime::SquallRain));
        assert_eq!(parse_weather_regime("thunderstorm"), Some(WeatherRegime::Thunderstorm));
        assert_eq!(parse_weather_regime("storm"), Some(WeatherRegime::Thunderstorm));
        assert_eq!(parse_weather_regime("unknown"), None);
    }

    #[test]
    fn era_vehicle_specs_resolve_and_validate() {
        for id in [
            "peugeot-306-cabriolet-red",
            "peugeot-306-cabriolet",
            "subaru-liberty-wagon-1996-white",
            "subaru-liberty-1996",
            "volvo-xc70-2006-grey",
            "volvo-xc70-2006",
            "audi-a4-avant-2009-silver",
            "audi-a4-avant-2009",
            "vw-transporter-van",
            "van",
            "passat-b7-jayco",
        ] {
            let spec = resolve_era_vehicle_spec(id).unwrap_or_else(|| panic!("missing spec for {id}"));
            let desc = spec.to_descriptor();
            assert!(
                desc.validate().is_ok(),
                "descriptor for {id} failed validate(): {:?}",
                desc.validate()
            );
        }
    }

    #[test]
    fn resolve_place_coords_handles_community_grounds_and_field_studio() {
        let (cx, cz, _, clbl) = resolve_place_coords("#community-grounds").unwrap();
        assert!((cx - 52.0).abs() < 1e-6);
        assert!((cz - 148.0).abs() < 1e-6);
        assert!(clbl.contains("Community Grounds"));
        assert!(resolve_place_coords("field-studio").is_some());
        assert!(resolve_place_coords("star-taxi-pad").is_some());
    }

    #[test]
    fn safe_visit_landing_offsets_and_stays_above_water_and_outside_obstacles() {
        let (lx, ly, lz, _yaw) = compute_safe_visit_landing(
            10.0,
            20.0,
            10.0,
            30.0,
            |_x, _z| 0.2, // below water level
            |x, z, _r| (x, z),
        );
        assert!((lx - 10.0).abs() < 1e-6);
        assert!((lz - 23.5).abs() < 1e-6);
        assert!(ly >= super::super::vehicle::CATCHMENT_WATER_LEVEL_M + 0.35 - 1e-6);
    }

    #[test]
    fn humancentrichealth_organ_urls_and_sanitization() {
        let (hero_id, hero_url) = humancentrichealth_asset_spec("adult-male");
        assert_eq!(hero_id, "humancentrichealth-adult-male-hero");
        assert_eq!(
            hero_url,
            "https://raw.githubusercontent.com/humancentrichealth/anatomyAtlas-adult-male/main/dist/adult-male-hero-v2-emf.10d"
        );
        for organ in [
            "heart",
            "brain",
            "lung-left",
            "lung-right",
            "liver",
            "kidney-left",
            "kidney-right",
            "spine",
            "ribcage",
            "pelvis",
        ] {
            let (oid, ourl) = humancentrichealth_asset_spec(organ);
            assert_eq!(oid, format!("humancentrichealth-organ-{organ}"));
            assert_eq!(
                ourl,
                format!(
                    "https://raw.githubusercontent.com/humancentrichealth/anatomyAtlas-{organ}/main/dist/{organ}-hero-v2-emf.10d"
                )
            );
        }
        let (ecorche_id, ecorche_url) = humancentrichealth_asset_spec("whole-body-ecorche");
        assert_eq!(ecorche_id, "humancentrichealth-adult-male-hero");
        assert_eq!(ecorche_url, hero_url);
        let (lungs_id, lungs_url) = humancentrichealth_asset_spec("lungs");
        assert_eq!(lungs_id, "humancentrichealth-organ-lung-left");
        assert_eq!(
            lungs_url,
            "https://raw.githubusercontent.com/humancentrichealth/anatomyAtlas-lung-left/main/dist/lung-left-hero-v2-emf.10d"
        );
        let (kidneys_id, kidneys_url) = humancentrichealth_asset_spec("kidneys");
        assert_eq!(kidneys_id, "humancentrichealth-organ-kidney-left");
        assert_eq!(
            kidneys_url,
            "https://raw.githubusercontent.com/humancentrichealth/anatomyAtlas-kidney-left/main/dist/kidney-left-hero-v2-emf.10d"
        );
        let bilateral_lungs = humancentrichealth_asset_specs("lungs");
        assert_eq!(bilateral_lungs.len(), 2);
        assert_eq!(bilateral_lungs[0].0, "humancentrichealth-organ-lung-left");
        assert_eq!(bilateral_lungs[1].0, "humancentrichealth-organ-lung-right");
        let bilateral_kidneys = humancentrichealth_asset_specs("kidneys");
        assert_eq!(bilateral_kidneys.len(), 2);
        assert_eq!(bilateral_kidneys[0].0, "humancentrichealth-organ-kidney-left");
        assert_eq!(bilateral_kidneys[1].0, "humancentrichealth-organ-kidney-right");
        for (aid, _) in [
            humancentrichealth_asset_spec("adult-male"),
            humancentrichealth_asset_spec("heart"),
            humancentrichealth_asset_spec("brain"),
            humancentrichealth_asset_spec("lung-left"),
            humancentrichealth_asset_spec("lung-right"),
            humancentrichealth_asset_spec("resp-lungs"),
            humancentrichealth_asset_spec("liver"),
            humancentrichealth_asset_spec("kidney-left"),
            humancentrichealth_asset_spec("kidney-right"),
            humancentrichealth_asset_spec("uro-kidney"),
            humancentrichealth_asset_spec("spine"),
            humancentrichealth_asset_spec("ribcage"),
            humancentrichealth_asset_spec("pelvis"),
        ] {
            let pin = humancentrichealth_expected_sha256(&aid);
            assert_eq!(pin.len(), 64, "missing 64-hex SHA-256 pin for {aid}");
            assert!(pin.bytes().all(|b| b.is_ascii_hexdigit()));
        }
        assert!(is_explorer_tim_subject(""));
        assert!(is_explorer_tim_subject("explorer-tim"));
        assert!(is_explorer_tim_subject("tim"));
        assert!(is_explorer_tim_subject("tim-homo-sapiens"));
        assert!(is_explorer_tim_subject("explorer-male-v3-skl1"));
        assert!(is_explorer_tim_subject("homo-sapiens"));
        assert!(!is_explorer_tim_subject("macropus-giganteus"));
        assert!(is_community_grounds_place("#community-grounds"));
        assert!(is_community_grounds_place("cotter-campground"));
        assert!(resolve_place_coords("talbingo-jounama").is_some());
        assert_eq!(sanitize_anatomy_organ("../evil/path"), "evilpath");
    }

    #[test]
    fn fauna_habitat_classifier_and_cotter_wet_dry_boundaries() {
        assert_eq!(
            classify_fauna_habitat("ornithorhynchus-anatinus", 0.0),
            FaunaHabitatKind::ObligateAquatic
        );
        assert_eq!(
            classify_fauna_habitat("maccullochella-peelii", 0.0),
            FaunaHabitatKind::ObligateAquatic
        );
        assert_eq!(
            classify_fauna_habitat("cacatua-galerita", 12.0),
            FaunaHabitatKind::AvianOrArboreal
        );
        assert_eq!(
            classify_fauna_habitat("phascolarctos-cinereus", 4.5),
            FaunaHabitatKind::AvianOrArboreal
        );
        assert_eq!(
            classify_fauna_habitat("macropus-giganteus", 0.0),
            FaunaHabitatKind::TerrestrialDry
        );

        let rx = super::super::locomotion::catchment_river_x(16.0);
        // Kangaroo wandering onto the river centreline is pushed >= 9.2 m onto its home bank.
        let dry_x = enforce_cotter_habitat_xz(
            rx + 1.0,
            16.0,
            rx - 18.0,
            16.0,
            FaunaHabitatKind::TerrestrialDry,
            true,
        );
        assert!((dry_x - rx).abs() >= 9.2 - 1e-6);

        // Platypus wandering onto dry bank is kept <= 5.8 m inside the wet creek channel.
        let wet_x = enforce_cotter_habitat_xz(
            rx + 14.0,
            16.0,
            rx,
            16.0,
            FaunaHabitatKind::ObligateAquatic,
            true,
        );
        assert!((wet_x - rx).abs() <= 5.8 + 1e-6);
    }
}
