// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Minimal `DriveRegion` compatibility shim delegating heightfield sampling to the
//! multi-tile GPU CDLOD DEM registered in `locomotion` (`SOTA-07`).
//! Legacy single-grid scenery polling has been retired in favour of `world_grid` + `tile_region`.

use super::vehicle::{
    sample_eight_point_contacts, EightPointContactSample, RigContactGeometry, SurfaceType,
    VehicleRig,
};
use super::*;

/// Publish an 8-point wheel/hitch contact sample into `window.__webizenSota09Live.vehicle.wheels`
/// and `window.sota09Live.vehicle.wheels` on WASM targets.
pub(crate) fn publish_wheel_contacts_to_sota09_live(sample: &EightPointContactSample) {
    #[cfg(target_arch = "wasm32")]
    if let Some(win) = web_sys::window() {
        let wheels_json = serde_json::json!({
            "fl": sample.fl, "fr": sample.fr, "rl": sample.rl, "rr": sample.rr,
            "tfl": sample.tfl, "tfr": sample.tfr, "trl": sample.trl, "trr": sample.trr,
            "hitch_offset": sample.hitch_offset,
            "hitch_world_xz": sample.hitch_world_xz,
        });
        if let Ok(wheels_js) = js_sys::JSON::parse(&wheels_json.to_string()) {
            for global_name in ["__webizenSota09Live", "sota09Live"] {
                let root = js_sys::Reflect::get(&win, &global_name.into())
                    .ok()
                    .filter(|v| v.is_object())
                    .unwrap_or_else(|| {
                        let o = js_sys::Object::new().into();
                        let _ = js_sys::Reflect::set(&win, &global_name.into(), &o);
                        o
                    });
                let veh = js_sys::Reflect::get(&root, &"vehicle".into())
                    .ok()
                    .filter(|v| v.is_object())
                    .unwrap_or_else(|| {
                        let o = js_sys::Object::new().into();
                        let _ = js_sys::Reflect::set(&root, &"vehicle".into(), &o);
                        o
                    });
                let _ = js_sys::Reflect::set(&veh, &"wheels".into(), &wheels_js);
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = sample;
}

/// Sample 8-point contacts directly against the active DEM heightfield and publish into `sota09Live`.
pub(crate) fn evaluate_8_point_contacts_live(
    rig_index: u8,
    x: f64,
    z: f64,
    heading_rad: f64,
    trailer_heading_rad: f64,
) -> Result<EightPointContactSample, &'static str> {
    let geom = RigContactGeometry::for_rig_index(rig_index);
    let sample = sample_eight_point_contacts(geom, x, z, heading_rad, trailer_heading_rad, |px, pz| {
        crate::terrain_grid::sample_active_terrain_height(px, pz)
            .unwrap_or_else(|| super::locomotion::terrain_height_at(px, pz))
    })?;
    publish_wheel_contacts_to_sota09_live(&sample);
    Ok(sample)
}

#[derive(Deserialize)]
struct TerrainGrid {
    origin: [f64; 2],
    spacing: f64,
    size: [usize; 2],
    url: String,
    sha256: String,
}

#[derive(Deserialize)]
struct Road {
    points: Vec<[f64; 2]>,
    half_width_m: f64,
    sealed: bool,
}

#[derive(Deserialize)]
struct RegionDescriptor {
    schema: String,
    terrain: TerrainGrid,
    spawn: [f64; 2],
    heading: [f64; 2],
    roads: Vec<Road>,
    #[serde(default)]
    scenery: Vec<Value>,
}

pub(crate) struct DriveRegion {
    descriptor: RegionDescriptor,
    heights: Vec<f32>,
}

impl DriveRegion {
    pub(super) async fn load(url: &str) -> Result<Self, JsValue> {
        let descriptor: RegionDescriptor =
            serde_json::from_value(yaml_ld_file(url, 4 * 1024 * 1024).await?).map_err(err)?;
        let grid = &descriptor.terrain;
        let point_ok = |p: &[f64; 2]| p.iter().all(|v| v.is_finite() && v.abs() < 30_000.);
        if descriptor.schema != "webizen.drive-region/v1"
            || !point_ok(&descriptor.spawn)
            || !point_ok(&descriptor.heading)
            || descriptor.heading[0].hypot(descriptor.heading[1]) < 0.1
            || !point_ok(&grid.origin)
            || !(1.0..=100.0).contains(&grid.spacing)
            || grid.size.iter().any(|n| !(3..=512).contains(n))
            || descriptor.roads.len() > 64
            || descriptor.roads.iter().any(|r| {
                !(1.0..=16.0).contains(&r.half_width_m)
                    || !(2..=4096).contains(&r.points.len())
                    || r.points.iter().any(|p| !point_ok(p))
            })
        {
            return Err(err("Invalid driving region"));
        }
        let count = grid.size[0] * grid.size[1];
        let raw = bytes(&grid.url, count * 4).await?;
        if raw.len() != count * 4 || hash(&raw) != grid.sha256 {
            return Err(err("Driving heightfield length or digest mismatch"));
        }
        let heights: Vec<f32> = raw
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect();
        if heights.iter().any(|y| !y.is_finite() || y.abs() > 6000.) {
            return Err(err("Driving heightfield contains invalid elevations"));
        }
        let min_x = grid.origin[0];
        let max_x = min_x + grid.spacing * (grid.size[0] - 1) as f64;
        let min_z = grid.origin[1];
        let max_z = min_z + grid.spacing * (grid.size[1] - 1) as f64;
        let _ = super::locomotion::register_dem_heightfield_f32(
            min_x,
            max_x,
            min_z,
            max_z,
            grid.size[0],
            grid.size[1],
            heights.clone(),
        );
        let region = Self {
            descriptor,
            heights,
        };
        if !region.contains(region.descriptor.spawn[0], region.descriptor.spawn[1]) {
            return Err(err("Driving spawn falls outside the heightfield"));
        }
        Ok(region)
    }

    pub(super) fn spawn(&self) -> VehicleRig {
        let [x, z] = self.descriptor.spawn;
        let [dx, dz] = self.descriptor.heading;
        let mut car = VehicleRig::spawn_at(x, z, (-dx).atan2(-dz), |x, z| self.height(x, z));
        car.surface = self.surface(x, z);
        car.traction = car.surface.friction_mu();
        car.trailer.hitch_attached = true;
        car.camera_mode = vehicle::DriveCameraMode::ChaseFollow;
        car
    }

    pub(super) fn contains(&self, x: f64, z: f64) -> bool {
        let (min_x, max_x, min_z, max_z) = self.bounds();
        x >= min_x && z >= min_z && x <= max_x && z <= max_z
    }

    pub(super) fn bounds(&self) -> (f64, f64, f64, f64) {
        let TerrainGrid {
            origin: [left, top],
            spacing,
            size: [nx, nz],
            ..
        } = &self.descriptor.terrain;
        (
            left + 2.0,
            left + spacing * (*nx - 1) as f64 - 2.0,
            top + 2.0,
            top + spacing * (*nz - 1) as f64 - 2.0,
        )
    }

    /// Prefer the active multi-tile GPU CDLOD DEM mounted in `locomotion`; fall back to
    /// the descriptor's own heightfield only if `(x, z)` is outside the active mosaic.
    pub(super) fn raw_terrain_height(&self, x: f64, z: f64) -> f64 {
        if let Some(dem_y) = super::locomotion::sample_active_dem_height(x, z) {
            return dem_y;
        }
        let TerrainGrid {
            origin: [left, top],
            spacing,
            size: [nx, nz],
            ..
        } = &self.descriptor.terrain;
        let u = ((x - left) / spacing).clamp(0., (*nx - 1) as f64);
        let v = ((z - top) / spacing).clamp(0., (*nz - 1) as f64);
        let ix = (u as usize).min(nx - 2);
        let iz = (v as usize).min(nz - 2);
        let (u, v) = (u - ix as f64, v - iz as f64);
        let row = iz * nx + ix;
        let a = self.heights[row] as f64;
        let b = self.heights[row + 1] as f64;
        let c = self.heights[row + nx] as f64;
        let d = self.heights[row + nx + 1] as f64;
        if u >= v {
            a + (b - a) * u + (d - b) * v
        } else {
            a + (d - c) * u + (c - a) * v
        }
    }

    pub(super) fn road_deck_lift(&self, x: f64, z: f64) -> f64 {
        let mut best_lift = 0.0_f64;
        let pad_dist = (x - self.descriptor.spawn[0]).hypot(z - self.descriptor.spawn[1]);
        if pad_dist < 13.5 {
            let t = ((13.5 - pad_dist) / 1.5).clamp(0.0, 1.0);
            best_lift = best_lift.max(0.25 * t);
        }
        for road in &self.descriptor.roads {
            let hw = road.half_width_m;
            let shoulder_outer = hw + 1.35;
            let outer_sq = shoulder_outer * shoulder_outer;
            for p in road.points.windows(2) {
                let ([ax, az], [bx, bz]) = (p[0], p[1]);
                let (dx, dz) = (bx - ax, bz - az);
                let t = (((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz).max(0.0001))
                    .clamp(0., 1.);
                let d_sq = (x - (ax + dx * t)).powi(2) + (z - (az + dz * t)).powi(2);
                if d_sq < outer_sq {
                    let d = d_sq.sqrt();
                    let deck = if road.sealed { 0.25 } else { 0.24 };
                    let lift = if d <= hw {
                        deck
                    } else {
                        let s = ((shoulder_outer - d) / (shoulder_outer - hw)).clamp(0.0, 1.0);
                        deck * s * s * (3.0 - 2.0 * s)
                    };
                    if lift > best_lift {
                        best_lift = lift;
                    }
                }
            }
        }
        best_lift
    }

    pub(super) fn height(&self, x: f64, z: f64) -> f64 {
        self.raw_terrain_height(x, z) + self.road_deck_lift(x, z)
    }

    pub(super) fn surface(&self, x: f64, z: f64) -> SurfaceType {
        for road in &self.descriptor.roads {
            let limit = road.half_width_m * road.half_width_m;
            for p in road.points.windows(2) {
                let ([ax, az], [bx, bz]) = (p[0], p[1]);
                let (dx, dz) = (bx - ax, bz - az);
                let t = (((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz).max(0.0001))
                    .clamp(0., 1.);
                if (x - (ax + dx * t)).powi(2) + (z - (az + dz * t)).powi(2) <= limit {
                    return if road.sealed {
                        SurfaceType::BitumenRoad
                    } else {
                        SurfaceType::GravelTrack
                    };
                }
            }
        }
        if (x - self.descriptor.spawn[0]).hypot(z - self.descriptor.spawn[1]) < 12.0 {
            return SurfaceType::GravelTrack;
        }
        SurfaceType::GrassClearing
    }

    /// Sample 8-point tow-vehicle + trailer wheel/hitch contact elevations against this region.
    pub(crate) fn evaluate_8_point_rig_contacts(
        &self,
        rig: &VehicleRig,
    ) -> Result<EightPointContactSample, &'static str> {
        let rig_idx = if rig.trailer_present { 1 } else { 0 };
        let geom = RigContactGeometry::for_rig_index(rig_idx);
        let sample = sample_eight_point_contacts(
            geom,
            rig.x,
            rig.z,
            rig.yaw,
            rig.trailer.yaw,
            |px, pz| self.height(px, pz),
        )?;
        publish_wheel_contacts_to_sota09_live(&sample);
        Ok(sample)
    }

    /// Compatibility shim: dead single-grid scenery fallback retired; multi-tile GPU CDLOD
    /// terrain & regional packs stream via `world_grid` and `tile_region`.
    pub(super) fn stream(self: Rc<Self>, _state: Shared) {}
}
