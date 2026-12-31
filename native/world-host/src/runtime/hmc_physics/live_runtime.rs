// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

use super::super::instances::Placement;
use super::super::locomotion::terrain_height_at;
use super::actuation::evaluate_zone_vibe;
use super::geometry::{compute_afloat_placement, local_xz_in_obb};
use super::live_seed::LiveHmcPhysicsRuntime;
use super::stem_compliance::StemCompliance;
use super::types::{
    ArtefactPhysicsSpec, CollisionResponse, WaterRelation, COTTER_RIVER_WATERLINE_Y_M,
    DEFAULT_ACTOR_HEIGHT_M, DEFAULT_ACTOR_RADIUS_M, DEFAULT_EXPLORER_MASS_KG,
    WATER_SWIM_MIN_DEPTH_M,
};
use super::water_field::{evaluate_player_water_state, PlayerWaterState, ZoneWaterField};
use super::world::HmcPhysicsWorld;
use qualia_core_db::vibe_host::PoetSnapshot;
use serde_json::Value as JsonValue;

// ---------------------------------------------------------------------------
// Live Runtime Physics Singleton & Fast Zero-Panic Main-Tick Hooks (`WP-20`, `DEAD-04`)
// ---------------------------------------------------------------------------

/// Per-frame physics tick output returned by [`step_pontoon_and_sway`] for `Coordinator` / `play.rs`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PhysicsTickDelta {
    pub dt_s: f64,
    pub time_s: f64,
    pub wind_mps: f32,
    pub pontoon_waterline_y: f64,
    pub pontoon_deck_y: Option<f64>,
    pub player_on_pontoon: bool,
    pub player_water_state: PlayerWaterStateSummary,
    pub net_skid_thermal_kw: f64,
    pub updated_placements: Vec<Placement>,
    pub(crate) pontoon_body_y: Option<f64>,
    pub(crate) pontoon_wave_pitch_roll: [f64; 2],
    pub(crate) species_contact_sway: Vec<(String, f64, [f64; 2])>,
}

/// Compact copyable water-state summary paired with [`PhysicsTickDelta`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerWaterStateSummary {
    pub mode: &'static str,
    pub depth_m: f64,
    pub drag_factor: f64,
}

thread_local! {
    static ACTIVE_HMC_PHYSICS_STATE: core::cell::RefCell<LiveHmcPhysicsRuntime> =
        core::cell::RefCell::new(LiveHmcPhysicsRuntime::seeded_default());
}

/// Check whether `pos_xz` lies inside any active `Afloat` pontoon's horizontal deck footprint,
/// returning `Some(deck_top_y)` if supported so walkers step onto floating pontoons instead of
/// sinking to the underwater riverbed (`WP-38`).
fn probe_afloat_deck_height_at(
    world: &HmcPhysicsWorld,
    pos_xz: [f64; 2],
    time_s: f64,
) -> Option<f64> {
    let mut best_deck_y: Option<f64> = None;
    for body in &world.bodies {
        if body.fractured || body.spec.water_relation != Some(WaterRelation::Afloat) {
            continue;
        }
        let eff_len = (body.spec.length_m.unwrap_or(4.7) * body.scale[0].abs()).max(0.5);
        let eff_wid = (body.spec.width_m.unwrap_or(2.1) * body.scale[2].abs()).max(0.5);
        let wx = body.base_translation[0] + body.yield_offset_xz[0];
        let wz = body.base_translation[2] + body.yield_offset_xz[1];
        let (local, _, _) = local_xz_in_obb(pos_xz, [wx, wz], body.base_yaw_rad);
        if local[0].abs() <= eff_len * 0.5 + 0.15 && local[1].abs() <= eff_wid * 0.5 + 0.15 {
            let sample = world
                .water
                .sample_water(wx, wz, body.base_translation[1], time_s);
            let wl = if sample.has_water {
                sample.waterline_y
            } else {
                COTTER_RIVER_WATERLINE_Y_M
            };
            let approx_base_y =
                wl + body.spec.waterline_offset_m + sample.wave_heave_m + body.contact_bob_y_m;
            let approx_deck_y = approx_base_y + body.spec.deck_surface_offset_m;
            let pose = compute_afloat_placement(
                [body.base_translation[0], body.base_translation[2]],
                body.base_yaw_rad,
                eff_len,
                eff_wid,
                body.spec.waterline_offset_m,
                body.spec.deck_surface_offset_m,
                body.yield_offset_xz,
                body.contact_bob_y_m,
                &world.water,
                body.base_translation[1],
                Some([pos_xz[0], approx_deck_y, pos_xz[1]]),
                DEFAULT_EXPLORER_MASS_KG,
                time_s,
            );
            best_deck_y =
                Some(best_deck_y.map_or(pose.deck_top_y, |prev| prev.max(pose.deck_top_y)));
        }
    }
    best_deck_y
}

/// Fast, zero-panic walker OBB, tree-trunk & floating-pontoon deck resolver (`WP-20`, `WP-38`).
///
/// Returns `(resolved_xz, supported_pontoon_deck_y)`. When `[resolved_x, resolved_z]` lies
/// within an active `Afloat` pontoon's horizontal deck footprint, returns `Some(deck_top_y)`
/// so `locomotion::step_walk` keeps the explorer standing atop the floating `river-pontoon`
/// deck instead of sinking to the underwater riverbed.
pub fn resolve_walker_obb_and_deck(
    pos_xz: [f64; 2],
    radius_m: f64,
    ground_y: f64,
) -> ([f64; 2], Option<f64>) {
    if !pos_xz[0].is_finite() || !pos_xz[1].is_finite() {
        return ([0.0, 0.0], None);
    }
    let gy = if ground_y.is_finite() {
        ground_y
    } else {
        terrain_height_at(pos_xz[0], pos_xz[1])
    };
    let rad = if radius_m.is_finite() && radius_m > 0.05 {
        radius_m
    } else {
        DEFAULT_ACTOR_RADIUS_M
    };

    ACTIVE_HMC_PHYSICS_STATE.with(|cell| {
        let mut st = cell.borrow_mut();
        let dt_est = 1.0 / 60.0;
        let t_now = st.last_time_s.unwrap_or(0.0);

        // If approaching/standing over a floating pontoon deck from water or bank level,
        // elevate the probe Y onto the deck envelope so `resolve_actor_collisions` engages
        // walkable deck load-sink rather than treating the walker as underwater beneath the hull.
        let pre_deck_y = probe_afloat_deck_height_at(&st.world, pos_xz, t_now);
        let initial_y = match pre_deck_y {
            Some(dy) if gy <= dy + 1.65 => dy,
            _ => gy,
        };

        let mut vel_xz = if st.has_walker_sample {
            [
                ((pos_xz[0] - st.last_walker_pos[0]) / dt_est).clamp(-12.0, 12.0),
                ((pos_xz[1] - st.last_walker_pos[2]) / dt_est).clamp(-12.0, 12.0),
            ]
        } else {
            [0.0, 0.0]
        };
        let mut actor_pos = [pos_xz[0], initial_y, pos_xz[1]];
        let res = st.world.resolve_actor_collisions(
            &mut actor_pos,
            &mut vel_xz,
            rad,
            DEFAULT_ACTOR_HEIGHT_M,
            DEFAULT_EXPLORER_MASS_KG,
            dt_est,
            t_now,
        );
        let resolved_xz = [actor_pos[0], actor_pos[2]];
        let deck_y = res
            .supported_deck_y
            .or_else(|| probe_afloat_deck_height_at(&st.world, resolved_xz, t_now));
        if let Some(dy) = deck_y {
            actor_pos[1] = dy;
        }
        st.last_walker_pos = actor_pos;
        st.has_walker_sample = true;
        (resolved_xz, deck_y)
    })
}

/// Fast, zero-panic walker OBB & tree-trunk collision resolver for main locomotion ticks (`WP-20`).
#[cfg(test)]
pub fn resolve_walker_obb_collision(
    pos_xz: [f64; 2],
    radius_m: f64,
    ground_y: f64,
) -> [f64; 2] {
    resolve_walker_obb_and_deck(pos_xz, radius_m, ground_y).0
}

/// Advance live `river-pontoon` `Afloat` wave buoyancy, player deck load sink, moored elastic
/// return springs, wind-scaled `RootedSway` tree dynamics, and ISO-Skid `BayBus` thermal telemetry (`WP-20`, `WP-38`).
pub fn step_pontoon_and_sway(time_s: f64, wind_mps: f32) -> PhysicsTickDelta {
    let t = if time_s.is_finite() {
        time_s.max(0.0)
    } else {
        0.0
    };
    let wind = if wind_mps.is_finite() {
        wind_mps.clamp(0.0, 45.0)
    } else {
        0.0
    };

    ACTIVE_HMC_PHYSICS_STATE.with(|cell| {
        let mut st = cell.borrow_mut();
        let dt = match st.last_time_s {
            Some(prev) if t >= prev => (t - prev).clamp(0.0, 0.10),
            _ => 1.0 / 60.0,
        };
        st.last_time_s = Some(t);
        let player_opt = st.has_walker_sample.then_some(st.last_walker_pos);

        st.world.step_dynamics_with_wind(
            dt,
            t,
            wind,
            player_opt,
            DEFAULT_EXPLORER_MASS_KG,
            terrain_height_at,
        );

        let mut pontoon_waterline_y = COTTER_RIVER_WATERLINE_Y_M;
        let mut pontoon_deck_y = None;
        let mut pontoon_body_y = None;
        let mut pontoon_wave_pitch_roll = [0.0_f64, 0.0_f64];
        let mut player_on_pontoon = false;
        let mut updated_placements = Vec::with_capacity(st.world.bodies.len());
        let mut species_contact_sway = Vec::new();

        for body in &st.world.bodies {
            if let Some(p) = &body.latest_pontoon {
                pontoon_waterline_y = p.waterline_y;
                pontoon_deck_y = Some(p.deck_top_y);
                pontoon_body_y = Some(p.translation[1]);
                player_on_pontoon |= p.player_on_deck;
                let ws = st.world.water.sample_water(
                    p.translation[0],
                    p.translation[2],
                    body.base_translation[1],
                    t,
                );
                pontoon_wave_pitch_roll = [ws.wave_pitch_rad, ws.wave_roll_rad];
            }
            if body.spec.collision_response == Some(CollisionResponse::RootedSway)
                && body.sway_angle_rad.abs() > 1.0e-5
            {
                species_contact_sway.push((
                    body.asset_id.clone(),
                    body.sway_angle_rad,
                    body.sway_dir_xz,
                ));
            }
            if body.spec.water_relation == Some(WaterRelation::Afloat)
                || body.spec.collision_response == Some(CollisionResponse::RootedSway)
                || body.spec.collision_response == Some(CollisionResponse::YieldThenStop)
                || body.fractured
            {
                if let Some(pl) = st.world.placement_for(&body.instance_id) {
                    updated_placements.push(pl);
                }
            }
        }

        let water_summary = if let Some(p) = player_opt {
            let sample = st.world.water.sample_water(p[0], p[2], p[1], t);
            match evaluate_player_water_state(&sample, player_on_pontoon) {
                PlayerWaterState::Dry => PlayerWaterStateSummary {
                    mode: "dry",
                    depth_m: 0.0,
                    drag_factor: 1.0,
                },
                PlayerWaterState::Wading {
                    depth_m,
                    drag_factor,
                } => PlayerWaterStateSummary {
                    mode: "wading",
                    depth_m,
                    drag_factor,
                },
                PlayerWaterState::Swimming { waterline_y, .. } => PlayerWaterStateSummary {
                    mode: "swimming",
                    depth_m: (waterline_y - p[1]).max(WATER_SWIM_MIN_DEPTH_M),
                    drag_factor: 0.48,
                },
            }
        } else {
            PlayerWaterStateSummary {
                mode: "dry",
                depth_m: 0.0,
                drag_factor: 1.0,
            }
        };

        let net_skid_thermal_kw: f64 = st
            .world
            .racks
            .iter()
            .map(|r| r.net_thermal_export_kw)
            .sum();

        PhysicsTickDelta {
            dt_s: dt,
            time_s: t,
            wind_mps: wind,
            pontoon_waterline_y,
            pontoon_deck_y,
            player_on_pontoon,
            player_water_state: water_summary,
            net_skid_thermal_kw,
            updated_placements,
            pontoon_body_y,
            pontoon_wave_pitch_roll,
            species_contact_sway,
        }
    })
}

/// Fast, zero-panic 3D camera boom OBB raycast (`origin + t * dir`, `t in [0.0, max_dist_m]`)
/// querying the canonical `play::physics` `QuadBvh64` static trimesh first and falling back
/// to dynamic HMC instance OBBs (returning the nearest hit distance).
pub fn raycast_camera_obb_distance(
    origin: [f64; 3],
    dir: [f64; 3],
    max_dist_m: f64,
) -> Option<f64> {
    let bvh_hit = super::super::play::physics::raycast_world_bvh(
        [origin[0] as f32, origin[1] as f32, origin[2] as f32],
        [dir[0] as f32, dir[1] as f32, dir[2] as f32],
        max_dist_m as f32,
    )
    .map(|(_, toi, _)| toi as f64);
    let obb_hit = ACTIVE_HMC_PHYSICS_STATE.with(|cell| {
        cell.borrow()
            .world
            .raycast_obb_distance(origin, dir, max_dist_m)
    });
    match (bvh_hit, obb_hit) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}

/// Register or update a streamed `.hmc` / scene collider in the live physics runtime.
pub fn register_live_hmc_collider(
    instance_id: impl Into<String>,
    asset_id: impl Into<String>,
    spec: ArtefactPhysicsSpec,
    translation: [f64; 3],
    yaw_rad: f64,
    scale: [f64; 3],
) -> StemCompliance {
    ACTIVE_HMC_PHYSICS_STATE.with(|cell| {
        cell.borrow_mut().world.register_instance(
            instance_id,
            asset_id,
            spec,
            translation,
            yaw_rad,
            scale,
        )
    })
}

/// Remove a streamed `.hmc` / scene collider when its owning kit is unloaded.
pub fn remove_live_hmc_collider(instance_id: &str) -> bool {
    ACTIVE_HMC_PHYSICS_STATE.with(|cell| cell.borrow_mut().world.remove_instance(instance_id))
}

/// Load a `Q42EMF64` v4 `water-and-grade.emf` payload into the live physics water field.
pub fn ingest_live_water_emf(bytes: &[u8]) -> Result<u32, String> {
    let parsed = ZoneWaterField::from_emf_bytes(bytes)?;
    let count = parsed.emf_brick_count;
    ACTIVE_HMC_PHYSICS_STATE.with(|cell| {
        let mut st = cell.borrow_mut();
        let existing_basins = st.world.water.basins.clone();
        st.world.water = parsed;
        for b in existing_basins {
            st.world.water.register_basin(b);
        }
    });
    Ok(count)
}

/// Reset all fractured `Breakable` props in the live physics runtime on epoch transitions.
pub fn reset_live_epoch_fractures() {
    ACTIVE_HMC_PHYSICS_STATE.with(|cell| {
        cell.borrow_mut().world.reset_epoch_fractures();
    });
}

/// Evaluate a `zone.vibe` policy function against `PoetSnapshot`.
pub fn evaluate_live_zone_policy(
    host: &mut PoetSnapshot,
    source: &str,
    fn_name: &str,
    args: &[JsonValue],
) -> Result<JsonValue, String> {
    evaluate_zone_vibe(host, source, fn_name, args)
}
