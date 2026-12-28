//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::actuation::ActuationState;
use super::geometry::{
    compute_afloat_placement, deterministic_phase_from_id, local_xz_in_obb, quat_yaw_pitch_roll,
    PontoonFloatPose,
};
use super::skid_rack::SkidRackAssembly;
use super::stem_compliance::{evaluate_stem_compliance, StemCompliance};
use super::types::{
    ArtefactPhysicsSpec, CollisionResponse, WaterRelation, DEFAULT_EXPLORER_MASS_KG,
};
use super::water_field::ZoneWaterField;
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Live Physics World & Collision Resolution
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HmcBodyInstance {
    pub instance_id: String,
    pub asset_id: String,
    pub spec: ArtefactPhysicsSpec,
    pub stem: StemCompliance,
    pub base_translation: [f64; 3],
    pub base_yaw_rad: f64,
    pub scale: [f64; 3],
    pub live_translation: [f64; 3],
    pub live_rotation: [f64; 4],
    pub sway_angle_rad: f64,
    pub sway_vel_rad_s: f64,
    pub sway_dir_xz: [f64; 2],
    pub breeze_phase_rad: f64,
    pub yield_offset_xz: [f64; 2],
    pub yield_vel_xz: [f64; 2],
    pub contact_bob_y_m: f64,
    pub contact_bob_vel_y: f64,
    pub fractured: bool,
    pub fracture_tilt_rad: f64,
    pub fracture_dir_xz: [f64; 2],
    pub latest_pontoon: Option<PontoonFloatPose>,
    pub actuation: Option<ActuationState>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CollisionStepResult {
    pub collided_ids: Vec<String>,
    pub fractured_ids: Vec<String>,
    pub toast_events: Vec<String>,
    pub supported_deck_y: Option<f64>,
    pub player_on_floating_deck: bool,
}

#[derive(Clone, Debug, Default)]
pub struct HmcPhysicsWorld {
    pub water: ZoneWaterField,
    pub bodies: Vec<HmcBodyInstance>,
    pub racks: Vec<SkidRackAssembly>,
}

impl HmcPhysicsWorld {
    #[cfg(test)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_water(water: ZoneWaterField) -> Self {
        Self {
            water,
            bodies: Vec::new(),
            racks: Vec::new(),
        }
    }

    /// Admit an artefact or `eco-intent` species instance into the live physics world.
    pub fn register_instance(
        &mut self,
        instance_id: impl Into<String>,
        asset_id: impl Into<String>,
        spec: ArtefactPhysicsSpec,
        base_translation: [f64; 3],
        base_yaw_rad: f64,
        scale: [f64; 3],
    ) -> StemCompliance {
        let instance_id = instance_id.into();
        let asset_id = asset_id.into();
        let stem = evaluate_stem_compliance(&spec);

        self.water
            .register_artefact_basin(&instance_id, &spec, base_translation, base_yaw_rad);

        let mut live_translation = base_translation;
        let mut latest_pontoon = None;
        if spec.water_relation == Some(WaterRelation::Afloat) {
            let pose = compute_afloat_placement(
                [base_translation[0], base_translation[2]],
                base_yaw_rad,
                spec.length_m.unwrap_or(4.7) * scale[0].max(0.1),
                spec.width_m.unwrap_or(2.1) * scale[2].max(0.1),
                spec.waterline_offset_m,
                spec.deck_surface_offset_m,
                [0.0, 0.0],
                0.0,
                &self.water,
                base_translation[1],
                None,
                DEFAULT_EXPLORER_MASS_KG,
                0.0,
            );
            live_translation = pose.translation;
            latest_pontoon = Some(pose);
        }

        let live_rotation = latest_pontoon
            .as_ref()
            .map(|p| p.rotation)
            .unwrap_or_else(|| quat_yaw_pitch_roll(base_yaw_rad, 0.0, 0.0));
        let breeze_phase_rad = deterministic_phase_from_id(&instance_id);

        self.bodies.retain(|b| b.instance_id != instance_id);
        self.bodies.push(HmcBodyInstance {
            instance_id,
            asset_id,
            spec,
            stem: stem.clone(),
            base_translation,
            base_yaw_rad,
            scale,
            live_translation,
            live_rotation,
            sway_angle_rad: 0.0,
            sway_vel_rad_s: 0.0,
            sway_dir_xz: [1.0, 0.0],
            breeze_phase_rad,
            yield_offset_xz: [0.0, 0.0],
            yield_vel_xz: [0.0, 0.0],
            contact_bob_y_m: 0.0,
            contact_bob_vel_y: 0.0,
            fractured: false,
            fracture_tilt_rad: 0.0,
            fracture_dir_xz: [1.0, 0.0],
            latest_pontoon,
            actuation: None,
        });

        stem
    }

    /// Remove a dynamic collider instance when its `.hmc` zone kit is unloaded.
    pub fn remove_instance(&mut self, instance_id: &str) -> bool {
        let before = self.bodies.len();
        self.bodies.retain(|b| b.instance_id != instance_id);
        self.bodies.len() != before
    }

    /// Resolve actor collisions against all active colliders (`StaticStop`, `RootedSway`,
    /// `YieldThenStop`, `Breakable`) and determine walkable floating deck support.
    pub fn resolve_actor_collisions(
        &mut self,
        actor_pos: &mut [f64; 3],
        actor_vel_xz: &mut [f64; 2],
        actor_radius_m: f64,
        actor_height_m: f64,
        actor_mass_kg: f64,
        _dt_s: f64,
        time_s: f64,
    ) -> CollisionStepResult {
        let mut result = CollisionStepResult::default();
        let radius = actor_radius_m.max(0.1);
        let mass = actor_mass_kg.max(1.0);

        for body in &mut self.bodies {
            if body.fractured {
                continue;
            }
            let response = body
                .spec
                .collision_response
                .unwrap_or(CollisionResponse::StaticStop);

            let eff_len = (body.spec.length_m.unwrap_or(2.0) * body.scale[0].abs()).max(0.3);
            let eff_wid = (body.spec.width_m.unwrap_or(2.0) * body.scale[2].abs()).max(0.3);
            let eff_h = (body.spec.height_m.unwrap_or(2.0) * body.scale[1].abs()).max(0.3);

            // Check if actor is standing on an afloat deck (`river-pontoon`).
            if body.spec.water_relation == Some(WaterRelation::Afloat) {
                let pose = compute_afloat_placement(
                    [body.base_translation[0], body.base_translation[2]],
                    body.base_yaw_rad,
                    eff_len,
                    eff_wid,
                    body.spec.waterline_offset_m,
                    body.spec.deck_surface_offset_m,
                    body.yield_offset_xz,
                    body.contact_bob_y_m,
                    &self.water,
                    body.base_translation[1],
                    Some(*actor_pos),
                    mass,
                    time_s,
                );
                if pose.player_on_deck {
                    result.player_on_floating_deck = true;
                    result.supported_deck_y = Some(
                        result
                            .supported_deck_y
                            .map_or(pose.deck_top_y, |prev| prev.max(pose.deck_top_y)),
                    );
                    actor_pos[1] = pose.deck_top_y;
                    body.live_translation = pose.translation;
                    body.live_rotation = pose.rotation;
                    body.latest_pontoon = Some(pose);
                    continue;
                }
            }

            let bx = body.live_translation[0];
            let by = body.live_translation[1];
            let bz = body.live_translation[2];

            // Skip horizontal collision if actor is completely above or below the body's vertical envelope.
            if actor_pos[1] > by + eff_h - 0.12 || actor_pos[1] + actor_height_m < by + 0.05 {
                continue;
            }

            if response == CollisionResponse::RootedSway {
                let trunk_r = (body.spec.trunk_radius_m * body.scale[0].max(body.scale[2]).max(0.4))
                    .max(0.14);
                let dx = actor_pos[0] - bx;
                let dz = actor_pos[2] - bz;
                let dist = dx.hypot(dz);
                let min_dist = trunk_r + radius;
                if dist < min_dist {
                    let (nx, nz) = if dist > 1e-6 {
                        (dx / dist, dz / dist)
                    } else {
                        (1.0, 0.0)
                    };
                    let push = min_dist - dist;
                    actor_pos[0] += nx * push;
                    actor_pos[2] += nz * push;

                    let vn = actor_vel_xz[0] * nx + actor_vel_xz[1] * nz;
                    let impact_speed = if vn < 0.0 {
                        -vn
                    } else {
                        actor_vel_xz[0].hypot(actor_vel_xz[1]) * 0.35
                    };
                    if vn < 0.0 {
                        actor_vel_xz[0] -= vn * nx;
                        actor_vel_xz[1] -= vn * nz;
                    }

                    // Impart angular sway impulse away from the actor.
                    let body_mass = body.spec.curb_mass_kg.unwrap_or(180.0).max(50.0);
                    let impulse_omega =
                        ((mass / body_mass) * impact_speed.max(0.8) * 0.65).clamp(0.25, 2.4);
                    body.sway_dir_xz = [-nx, -nz];
                    body.sway_vel_rad_s = (body.sway_vel_rad_s + impulse_omega).clamp(-3.5, 3.5);
                    result.collided_ids.push(body.instance_id.clone());
                }
                continue;
            }

            // Oriented bounding box test in local XZ (`length_m` along local X, `width_m` along local Z).
            let half_x = eff_len * 0.5;
            let half_z = eff_wid * 0.5;
            let ([lx, lz], axis_x, axis_z) =
                local_xz_in_obb([actor_pos[0], actor_pos[2]], [bx, bz], body.base_yaw_rad);
            let cx = lx.clamp(-half_x, half_x);
            let cz = lz.clamp(-half_z, half_z);
            let rx = lx - cx;
            let rz = lz - cz;
            let dist_sq = rx * rx + rz * rz;

            if dist_sq >= radius * radius {
                continue;
            }

            let (nx_l, nz_l, penetration) = if dist_sq > 1e-12 {
                let d = dist_sq.sqrt();
                (rx / d, rz / d, radius - d)
            } else {
                let pen_x = half_x - lx.abs();
                let pen_z = half_z - lz.abs();
                if pen_x < pen_z {
                    (if lx >= 0.0 { 1.0 } else { -1.0 }, 0.0, pen_x + radius)
                } else {
                    (0.0, if lz >= 0.0 { 1.0 } else { -1.0 }, pen_z + radius)
                }
            };

            let nx = nx_l * axis_x[0] + nz_l * axis_z[0];
            let nz = nx_l * axis_x[1] + nz_l * axis_z[1];

            let vn = actor_vel_xz[0] * nx + actor_vel_xz[1] * nz;
            let impact_speed = if vn < 0.0 {
                -vn
            } else {
                actor_vel_xz[0].hypot(actor_vel_xz[1])
            };
            let impact_impulse_n = mass * impact_speed;

            if response == CollisionResponse::Breakable {
                let threshold = body.spec.break_impulse_n.unwrap_or(1_800.0).max(1.0);
                if impact_impulse_n > threshold {
                    body.fractured = true;
                    body.fracture_tilt_rad = 1.25;
                    body.fracture_dir_xz = [-nx, -nz];
                    body.live_translation[1] = by - eff_h * 0.35;
                    body.live_rotation =
                        quat_yaw_pitch_roll(body.base_yaw_rad, body.fracture_tilt_rad, 0.22);
                    // Slight momentum loss passing through fractured rail/trellis.
                    actor_vel_xz[0] *= 0.85;
                    actor_vel_xz[1] *= 0.85;
                    result.collided_ids.push(body.instance_id.clone());
                    result.fractured_ids.push(body.instance_id.clone());
                    result.toast_events.push(format!(
                        "{} fractured ({:.0} N·s > {:.0} N threshold)",
                        body.spec.label, impact_impulse_n, threshold
                    ));
                    continue;
                }
            }

            // Push actor out of OBB & slide velocity cleanly along the wall tangent.
            actor_pos[0] += nx * penetration;
            actor_pos[2] += nz * penetration;
            if vn < 0.0 {
                actor_vel_xz[0] -= vn * nx;
                actor_vel_xz[1] -= vn * nz;
            }
            result.collided_ids.push(body.instance_id.clone());

            if response == CollisionResponse::YieldThenStop {
                // Damped elastic horizontal displacement up to 0.35 m moored limit + extra vertical bob.
                let body_mass = body.spec.curb_mass_kg.unwrap_or(480.0).max(40.0);
                let push_speed = ((mass / body_mass) * impact_speed.max(0.8) * 0.85).clamp(0.25, 1.8);
                body.yield_vel_xz[0] -= nx * push_speed;
                body.yield_vel_xz[1] -= nz * push_speed;
                body.contact_bob_vel_y -= (0.22 * (mass / body_mass)).clamp(0.06, 0.32);
            }
        }

        result
    }
}
