// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! External measured heightfield and distance-gated scenery for a driving scene.
use super::*;
use super::vehicle::{SurfaceType, VehicleRig};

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
struct Scenery {
    centre: [f64; 2],
    radius_m: f64,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct RegionDescriptor {
    schema: String,
    terrain: TerrainGrid,
    spawn: [f64; 2],
    heading: [f64; 2],
    roads: Vec<Road>,
    #[serde(default)]
    scenery: Vec<Scenery>,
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
            || descriptor.scenery.len() > 64
            || descriptor.scenery.iter().any(|s| {
                !point_ok(&s.centre) || !(25.0..=6000.0).contains(&s.radius_m)
                    || !(1..=32).contains(&s.assets.len())
            })
        {
            return Err(err("Invalid driving region"));
        }
        let count = grid.size[0] * grid.size[1];
        let raw = bytes(&grid.url, count * 4).await?;
        if raw.len() != count * 4 || hash(&raw) != grid.sha256 {
            return Err(err("Driving heightfield length or digest mismatch"));
        }
        let heights: Vec<f32> = raw.chunks_exact(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect();
        if heights.iter().any(|y| !y.is_finite() || y.abs() > 6000.) {
            return Err(err("Driving heightfield contains invalid elevations"));
        }
        let region = Self { descriptor, heights };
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
        let TerrainGrid { origin: [left, top], spacing, size: [nx, nz], .. } = &self.descriptor.terrain;
        (
            left + 2.0,
            left + spacing * (*nx - 1) as f64 - 2.0,
            top + 2.0,
            top + spacing * (*nz - 1) as f64 - 2.0,
        )
    }

    pub(super) fn raw_terrain_height(&self, x: f64, z: f64) -> f64 {
        let TerrainGrid { origin: [left, top], spacing, size: [nx, nz], .. } = &self.descriptor.terrain;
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
        // The diagonal is also used by the producer's visible triangle grid.
        if u >= v { a + (b - a) * u + (d - b) * v } else { a + (d - c) * u + (c - a) * v }
    }

    /// Elevation lift of the visible road ribbon and Field Studio / camp turning pads
    /// above the underlying terrain grid (`+0.25 m` on carriageway/pad, feathered across
    /// the gravel shoulder down to `0.0 m` on grass) so vehicle tyres ride on top of the road.
    pub(super) fn road_deck_lift(&self, x: f64, z: f64) -> f64 {
        let mut best_lift = 0.0_f64;

        // Turning / parking pads around spawn & campground nodes (`+0.25 m` in `cotter-road-gis.10d`).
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
                    return if road.sealed { SurfaceType::BitumenRoad } else { SurfaceType::GravelTrack };
                }
            }
        }
        if (x - self.descriptor.spawn[0]).hypot(z - self.descriptor.spawn[1]) < 12.0 {
            return SurfaceType::GravelTrack;
        }
        SurfaceType::GrassClearing
    }

    pub(super) fn stream(self: Rc<Self>, state: Shared) {
        if self.descriptor.scenery.is_empty() {
            return;
        }
        spawn_local(async move {
            let mut remaining: Vec<_> = self.descriptor.scenery.iter().collect();
            let mut resident_bytes = 0usize;
            let mut first_tick = true;
            while !remaining.is_empty() {
                super::stream::sleep_ms(if first_tick { 250 } else { 750 }).await;
                first_tick = false;
                let [x, z] = super::play::drive_position();
                let Some(index) = remaining.iter().position(|group| {
                    (group.centre[0] - x).hypot(group.centre[1] - z) <= group.radius_m
                }) else { continue; };

                let group = remaining.remove(index);
                let mut admitted: Vec<(Asset, JsValue)> = Vec::new();
                for asset in &group.assets {
                    match bytes(&asset.url, 16 * 1024 * 1024).await.and_then(|raw| {
                        if raw.len() + resident_bytes > 64 * 1024 * 1024 || hash(&raw) != asset.sha256 {
                            return Err(err("Regional scenery digest or streaming budget refused"));
                        }
                        let payload_10d = super::dynamic_world::extract_10d_payload_from_bytes(&raw)
                            .map_err(err)?;
                        super::admission::check(&asset.id, &payload_10d)?;
                        let packed = super::boot::scene_asset_object(asset, &payload_10d)?;
                        resident_bytes += payload_10d.len();
                        Ok(packed)
                    }) {
                        Ok(packed) => {
                            admitted.push((asset.clone(), packed));
                        }
                        Err(error) => web_sys::console::warn_1(&error),
                    }
                }
                if admitted.is_empty() {
                    continue;
                }
                let mut world = state.borrow_mut();
                let result = (|| -> Result<(), JsValue> {
                    let assets = world
                        .resident_js_assets
                        .get_or_insert_with(js_sys::Array::new)
                        .clone();
                    let old_js_len = assets.length();
                    let old_len = world.scene.assets.len();
                    for (asset, packed) in admitted {
                        if world.scene.assets.iter().any(|existing| existing.id == asset.id) {
                            continue;
                        }
                        assets.push(&packed);
                        world.scene.assets.push(asset);
                    }
                    if world.scene.assets.len() == old_len {
                        return Ok(());
                    }
                    let mut refused = 0u64;
                    let mut added_ids: Vec<String> = Vec::new();
                    super::stream::slot_sync::with_slot_tracker_mut(|tracker| {
                        for idx in old_js_len..assets.length() {
                            let obj = assets.get(idx);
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
                            match tracker.upsert_slot(
                                &mut world.portal,
                                &id,
                                &bytes,
                                &sha256,
                                colour,
                                0,
                                &placements,
                            ) {
                                Ok(_) => added_ids.push(id),
                                Err(_) => refused = refused.saturating_add(1),
                            }
                        }
                    });
                    if refused != 0 {
                        super::stream::slot_sync::with_slot_tracker_mut(|tracker| {
                            for id in &added_ids {
                                tracker.remove_slot(&mut world.portal, id);
                            }
                        });
                        assets.set_length(old_js_len);
                        world.scene.assets.truncate(old_len);
                        return Err(err("Native renderer refused a regional scenery asset"));
                    }
                    let pipe_js = world.portal.shader_pipeline_receipt();
                    let material_pipeline = js_sys::JSON::stringify(&pipe_js)
                        .ok()
                        .and_then(|s| s.as_string())
                        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                        .is_some_and(|v| matches!(v["backend"].as_str(), Some("webgpu" | "webgl2")));
                    let receipt = super::stream::slot_sync::with_slot_tracker_mut(|tracker| {
                        tracker.build_receipt_value(&world.portal, 0, material_pipeline)
                    });
                    let scene = world.scene.clone();
                    match super::instances::bind_resident(&mut world.portal, &scene, &receipt, None) {
                        Ok(instances) => {
                            world.resident_js_assets = Some(assets);
                            world.receipt["instances"] = instances;
                            world.receipt["regional_scenery_resident"] = json!(world.scene.assets.len() - base_count(&world));
                            world.receipt["upload"] = receipt.clone();
                            world.upload = receipt;
                            Ok(())
                        }
                        Err(error) => {
                            super::stream::slot_sync::with_slot_tracker_mut(|tracker| {
                                for id in &added_ids {
                                    tracker.remove_slot(&mut world.portal, id);
                                }
                            });
                            assets.set_length(old_js_len);
                            world.scene.assets.truncate(old_len);
                            Err(error)
                        }
                    }
                })();
                if let Err(error) = result {
                    web_sys::console::warn_1(&error);
                }
            }
        });
    }
}

fn base_count(world: &World) -> usize {
    world.receipt["assets"].as_array().map_or(0, Vec::len)
}
