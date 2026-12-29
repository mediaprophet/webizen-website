//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! LivePlayBridge implementation, OCS frame resolution, and EWM bridge initialization.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

impl LivePlayBridge {
    pub(super) fn new() -> Self {
        let ocs_tree = Rc::new(OcsFrameTree::default_webizen_cosmos());
        let camp_y = crate::runtime::locomotion::terrain_height_at(-22.0, 28.0);
        let origin_ecef = enu_to_ecef(
            [-22.0, 28.0, camp_y],
            catchment_origin_wgs84().0,
            catchment_origin_wgs84().1,
            catchment_origin_wgs84().2,
        );
        let mut vehicle =
            VehicleRig::spawn_campsite_with_ground(crate::runtime::locomotion::terrain_height_at);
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
            vehicle_obstacles: default_corridor_obstacles(),
            last_vehicle_stamp_ms: 0.0,
            last_vehicle_active: false,
            wildlife_homes: BTreeMap::new(),
            wildlife_clips: BTreeMap::new(),
            active_aquatic_wakes: Vec::with_capacity(8),
            manual_pan_active: false,
            last_macro_focus: None,
            ssao_governor_muted: false,
            seated_ik_active: false,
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
            star_dome: super::super::hyg_star_dome::HygStarDome::fallback_seed(),
            celestial_sky: super::super::celestial_sky::SkySession::new(),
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
pub(super) fn ensure_parked_trailer_clearance(rig: &mut VehicleRig) {
    if !rig.trailer_present || rig.trailer.hitch_attached {
        return;
    }
    // Near the Cotter Bend campsite clearing, place the unhitched Jayco camper cleanly on the
    // dry eastern terrace beside Tim's awning instead of shoving it west into the river channel.
    if (-34.0..=-14.0).contains(&rig.x) && (18.0..=38.0).contains(&rig.z) {
        if rig.trailer.x < -24.0 || (rig.trailer.x - rig.x).hypot(rig.trailer.z - rig.z) < 7.2 {
            rig.trailer.x = -14.6;
            rig.trailer.z = 27.6;
            // Drawbar is authored at local +Z and rendered with yaw + PI; FRAC_PI_2 points it west (-X) toward the Passat B7.
            rig.trailer.yaw = std::f64::consts::FRAC_PI_2;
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

pub(super) fn is_thruster_plume_asset_id(id: &str) -> bool {
    let lower = id.to_ascii_lowercase();
    lower.contains("thruster") || lower.contains("plume") || lower.contains("exhaust")
}

/// Sample active GIS `DriveRegion` height & bounds for on-foot walking and flight.
pub(crate) fn drive_region_terrain_at(x: f64, z: f64) -> Option<(f64, f64, f64, f64, f64)> {
    PLAY_BRIDGE.with(|b| {
        let br = b.try_borrow().ok()?;
        let region = br.drive_region.as_ref()?;
        let (min_x, max_x, min_z, max_z) = region.bounds();
        let cx = x.clamp(min_x, max_x);
        let cz = z.clamp(min_z, max_z);
        Some((region.height(cx, cz), min_x, max_x, min_z, max_z))
    })
}


pub(crate) fn resolve_active_ocs_frame(tree: &OcsFrameTree, regime: ScaleRegime) -> String {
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

pub(crate) fn find_nearest_catchment_placement(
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

pub(crate) fn init_ewm_bridge(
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
        if let Ok(index) = super::super::knowledge::QuinIndex::from_host(&w.host) {
            PLAY_BRIDGE.with(|b| {
                Rc::make_mut(&mut b.borrow_mut().ocs_tree).merge_from_quin_index(&index);
            });
        }
        publish_ewm_state(&mut w);
    }
}

pub(crate) fn register_catchment_biosphere(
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

pub(crate) fn update_ewm_stream_telemetry(w: &mut World, telemetry: EwmStreamTelemetry) {
    PLAY_BRIDGE.with(|b| {
        b.borrow_mut().telemetry = telemetry;
    });
    publish_ewm_state(w);
}

#[allow(dead_code)]
pub(crate) fn current_rhizosphere_lens() -> RhizosphereLensState {
    PLAY_BRIDGE.with(|b| b.borrow().rhizosphere_lens)
}

#[allow(dead_code)]
pub(crate) fn current_ocs_frame_id() -> String {
    PLAY_BRIDGE.with(|b| b.borrow().active_ocs_frame.clone())
}

/// Shift bridge-cached local ENU poses, obstacles, scene placements, observer backups,
/// and `LocomotionCore` state in lockstep with a floating-origin rebase `(dx, dz)`.
#[allow(clippy::too_many_arguments)]
pub(super) fn shift_rebase_caches(
    scene_assets: &mut [Asset],
    play_observer: &mut Option<Camera>,
    camp_gear_homes: &mut BTreeMap<String, Vec<super::super::instances::Placement>>,
    wildlife_homes: &mut BTreeMap<String, Vec<([f64; 3], [f64; 4], [f64; 3], f64)>>,
    placements: &mut [CatchmentPlacementRef],
    vehicle_obstacles: &mut [CircleObstacle],
    last_macro_focus: &mut Option<[f32; 3]>,
    dx: f64,
    dz: f64,
) {
    for asset in scene_assets.iter_mut() {
        for p in &mut asset.placements {
            p.translation[0] -= dx;
            p.translation[2] -= dz;
        }
    }
    if let Some(obs) = play_observer.as_mut() {
        obs.target[0] -= dx as f32;
        obs.target[2] -= dz as f32;
    }
    for gear in camp_gear_homes.values_mut() {
        for p in gear.iter_mut() {
            p.translation[0] -= dx;
            p.translation[2] -= dz;
        }
    }
    for homes in wildlife_homes.values_mut() {
        for h in homes.iter_mut() {
            h.0[0] -= dx;
            h.0[2] -= dz;
        }
    }
    for p in placements.iter_mut() {
        p.pos[0] -= dx as f32;
        p.pos[2] -= dz as f32;
    }
    for o in vehicle_obstacles.iter_mut() {
        o.x -= dx;
        o.z -= dz;
    }
    if let Some(focus) = last_macro_focus.as_mut() {
        focus[0] -= dx as f32;
        focus[2] -= dz as f32;
    }
    super::super::locomotion::with_core_mut(|c| {
        c.pos[0] -= dx;
        c.pos[2] -= dz;
        c.last_camera_target[0] -= dx as f32;
        c.last_camera_target[2] -= dz as f32;
        c.smoothed_cam_target[0] -= dx;
        c.smoothed_cam_target[2] -= dz;
        if let Some(ref mut g) = c.walk_goal {
            g[0] -= dx;
            g[1] -= dz;
        }
        if let Some(ref mut saved) = c.observer_saved {
            saved[3] -= dx as f32;
            saved[5] -= dz as f32;
        }
    });
}


