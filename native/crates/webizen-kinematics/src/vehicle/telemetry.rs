//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Vehicle drive camera pose framing and JSON/struct telemetry snapshots.

use super::corridor::{forward_xz, right_xz};
use super::descriptor::DeployFeature;
use super::surface::DriveCameraMode;
use super::{DriveCameraPose, VehicleRig, VehicleTelemetry};
use serde_json::{json, Value};

impl VehicleRig {
    /// Produce the exact `window.__webizenVehicleState` JSON payload specified in
    /// `schemas/open-world/bridge-events.md` while preserving legacy telemetry keys.
    pub fn telemetry_snapshot(
        &self,
        active_tile_id: Option<&str>,
        floating_origin_enu: [f64; 2],
    ) -> Value {
        let (articulation_deg, jackknife_warning) = self.articulation_status();
        let hitched = self.trailer_present && self.trailer.hitch_attached;
        let tile = active_tile_id.or(self.active_tile_id.as_deref());
        let (trailer_x, trailer_z, trailer_heading_rad) = if self.trailer_present {
            (
                Some(self.trailer.x),
                Some(self.trailer.z),
                Some(self.trailer.yaw),
            )
        } else {
            (None, None, None)
        };
        let solar_watts = if self.camp_deployed || self.descriptor.living_fitout.self_contained {
            self.descriptor.living_fitout.solar_watts
        } else {
            // Fixed roof solar charges on the move; portable-only arrays charge once deployed.
            let portable_only = self
                .descriptor
                .living_fitout
                .deploy_features
                .contains(&DeployFeature::PortableSolar)
                && !self.descriptor.living_fitout.self_contained;
            if portable_only {
                0.0
            } else {
                self.descriptor.living_fitout.solar_watts
            }
        };

        let mut map = serde_json::Map::with_capacity(44);
        map.insert("x".into(), json!(self.x));
        map.insert("z".into(), json!(self.z));
        map.insert("y".into(), json!(self.y));
        map.insert("heading_rad".into(), json!(self.yaw));
        map.insert("speed_kmh".into(), json!(self.speed_mps * 3.6));
        map.insert("gear".into(), json!(self.gear.as_str()));
        map.insert("surface".into(), json!(self.surface.bridge_str()));
        map.insert("driving".into(), json!(self.active));
        map.insert("hitched".into(), json!(hitched));
        map.insert("headlights".into(), json!(self.headlights_on));
        map.insert("camera_mode".into(), json!(self.camera_mode.display_label()));
        map.insert("camera_mode_id".into(), json!(self.camera_mode.as_str()));
        map.insert("rig_id".into(), json!(self.descriptor.id));
        map.insert("rig_class".into(), json!(self.descriptor.rig_class.as_str()));
        map.insert("trailer_present".into(), json!(self.trailer_present));
        map.insert("trailer_x".into(), json!(trailer_x));
        map.insert("trailer_z".into(), json!(trailer_z));
        map.insert("trailer_heading_rad".into(), json!(trailer_heading_rad));
        map.insert("articulation_deg".into(), json!(articulation_deg));
        map.insert("jackknife_warning".into(), json!(jackknife_warning));
        map.insert("rear_mirror_occluded".into(), json!(self.rear_mirror_occluded()));
        map.insert("grade_percent".into(), json!(self.thermal.grade_percent));
        map.insert("coolant_temp_c".into(), json!(self.thermal.coolant_temp_c));
        map.insert("oil_temp_c".into(), json!(self.thermal.oil_temp_c));
        map.insert("thermal_warning".into(), json!(self.thermal.thermal_warning));
        map.insert("camp_deployed".into(), json!(self.camp_deployed));
        map.insert("solar_watts".into(), json!(solar_watts));
        map.insert("battery_pct".into(), json!(self.battery_pct));
        map.insert("water_pct".into(), json!(self.water_pct));
        map.insert("active_tile_id".into(), json!(tile));
        map.insert("floating_origin_enu".into(), json!(floating_origin_enu));

        // Backward-compatible legacy keys preserved for existing play.rs / UI callers
        map.insert("active".into(), json!(self.active));
        map.insert("hitch_attached".into(), json!(hitched));
        map.insert("yaw_rad".into(), json!(self.yaw));
        map.insert("pitch_deg".into(), json!(self.pitch_rad.to_degrees()));
        map.insert("roll_deg".into(), json!(self.roll_rad.to_degrees()));
        map.insert("steer_deg".into(), json!(self.steer_rad.to_degrees()));
        map.insert("traction".into(), json!(self.traction));
        map.insert("trailer_yaw_deg".into(), json!(self.trailer.yaw.to_degrees()));
        map.insert("brake_lights".into(), json!(self.brake_lights_on));
        map.insert("reverse_lights".into(), json!(self.reverse_lights_on));
        map.insert("corridor_zone".into(), json!(self.corridor_zone.as_str()));
        map.insert("horn_active".into(), json!(self.horn_active));
        map.insert("drive_blocked_reason".into(), json!(self.last_drive_block_reason));

        Value::Object(map)
    }

    /// Compute orbit-compatible camera pose for `ChaseFollow`, `WideTowChase`, `BonnetHood`, or
    /// `CockpitDriver`.
    pub fn compute_drive_camera(&self) -> DriveCameraPose {
        let (fx, fz) = forward_xz(self.yaw);
        let (rx, rz) = right_xz(self.yaw);
        let cam = &self.descriptor.camera;
        let hitched = self.trailer_present && self.trailer.hitch_attached;
        match self.camera_mode {
            DriveCameraMode::ChaseFollow => {
                let base_dist = cam.chase_distance_m + 1.2;
                let zoom = if hitched {
                    (base_dist + 2.4).max(11.4)
                } else {
                    base_dist
                };
                let base_pitch = ((cam.chase_height_m * 0.88) / zoom.max(4.0))
                    .atan()
                    .clamp(0.12, 0.50);
                DriveCameraPose {
                    yaw: self.yaw as f32,
                    pitch: (base_pitch - self.pitch_rad * 0.30).clamp(0.08, 0.60) as f32,
                    zoom: zoom as f32,
                    target: [
                        (self.x + fx * 0.6) as f32,
                        (self.y + 1.15) as f32,
                        (self.z + fz * 0.6) as f32,
                    ],
                }
            }
            DriveCameraMode::WideTowChase => {
                // Raise and pull back cleanly behind hitched trailer so trailer never blocks lower half
                let (tx, tz) = if hitched {
                    (self.x * 0.62 + self.trailer.x * 0.38, self.z * 0.62 + self.trailer.z * 0.38)
                } else {
                    (self.x, self.z)
                };
                let zoom = (cam.wide_tow_distance_m + if hitched { 3.2 } else { 1.8 })
                    .max(cam.chase_distance_m + 4.0);
                let height = cam.wide_tow_height_m + if hitched { 2.4 } else { 1.2 };
                let pitch = (height / zoom.max(4.0)).atan().clamp(0.26, 0.65);
                DriveCameraPose {
                    yaw: self.yaw as f32,
                    pitch: (pitch - self.pitch_rad * 0.22).clamp(0.20, 0.68) as f32,
                    zoom: zoom as f32,
                    target: [tx as f32, (self.y + 1.75) as f32, tz as f32],
                }
            }
            DriveCameraMode::BonnetHood => DriveCameraPose {
                yaw: self.yaw as f32,
                pitch: (0.03 - self.pitch_rad * 0.85).clamp(-0.35, 0.45) as f32,
                zoom: 0.25,
                // Forward on the front hood ahead of the windshield and roof cargo pod
                target: [
                    (self.x + fx * 2.15) as f32,
                    (self.y + 1.08) as f32,
                    (self.z + fz * 2.15) as f32,
                ],
            },
            DriveCameraMode::CockpitDriver => DriveCameraPose {
                yaw: self.yaw as f32,
                pitch: (0.04 - self.pitch_rad * 0.90).clamp(-0.35, 0.45) as f32,
                zoom: 0.25,
                // Right-hand drive Australian driver seat offset (+0.38 m right)
                target: [
                    (self.x + fx * 0.15 + rx * 0.38) as f32,
                    (self.y + 1.22) as f32,
                    (self.z + fz * 0.15 + rz * 0.38) as f32,
                ],
            },
        }
    }

    /// Export frame-rate vehicle telemetry snapshot for `window.__webizenVehicleState`.
    pub fn telemetry(&self) -> VehicleTelemetry {
        VehicleTelemetry {
            active: self.active,
            speed_kmh: self.speed_mps * 3.6,
            gear: self.gear.as_str(),
            pitch_deg: self.pitch_rad.to_degrees(),
            roll_deg: self.roll_rad.to_degrees(),
            steer_deg: self.steer_rad.to_degrees(),
            surface: self.surface.as_str(),
            traction: self.traction,
            hitch_attached: self.trailer.hitch_attached,
            trailer_yaw_deg: self.trailer.yaw.to_degrees(),
            headlights: self.headlights_on,
            brake_lights: self.brake_lights_on,
            reverse_lights: self.reverse_lights_on,
            camera_mode: self.camera_mode.display_label(),
            x: self.x,
            y: self.y,
            z: self.z,
            corridor_zone: self.corridor_zone.as_str(),
        }
    }
}
