// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! GPU instanced 3D HEALPix Stellar Octree, Milky Way spiral-arm density field,
//! Sagittarius A*, 4D physical aurora hooks, and super-luminal log-warp controller.
//!
//! Coordinator wiring (outside this worker's owned files):
//! - `native/world-host/src/runtime/mod.rs`: `pub(crate) mod stellar_octree;`
//! - `native/world-host/src/lib.rs` (`pack_host`): `#[cfg(all(test, feature = "qualia-runtime"))] pub mod stellar_octree;`

pub mod healpix;
pub mod milky_way;
pub mod octree;
pub mod warp;

#[cfg(test)]
mod tests;

pub use healpix::{
    bv_to_linear_rgba, coarse_vibe_sector_id, gaia_dr3_tile_descriptor, galactic_to_icrf_pc,
    healpix_npix, icrf_to_galactic_pc, icrf_unit_to_healpix_nest, nasa_exoplanet_tile_descriptor,
    ra_dec_dist_to_icrf_pc, CatalogSource, GpuStarInstance, RemoteTileDescriptor, StellarRecord,
    TileCatalogKind, TileFetchPlan, TileStreamPolicy, ALPHA_CENTAURI_DIST_PC, AU_M,
    DEFAULT_HEALPIX_ORDER, LIGHT_YEAR_M, PARSEC_M, SGR_A_STAR_DIST_PC,
};
pub use octree::{ParallaxReport, StarPickHit, StellarOctree};
pub use milky_way::{
    build_aurora_altitude_profile, build_milky_way_volume_cloud, evaluate_milky_way_density,
    galactocentric_to_heliocentric_gal_pc, heliocentric_gal_to_galactocentric_pc,
    sagittarius_a_star_descriptor, sample_physical_aurora_emission, sgr_a_star_galactic_pc,
    sgr_a_star_icrf_pc, sol_galactocentric_pc, AuroraBandSample, GalacticDensitySample,
    SagittariusAStarDescriptor, SpiralArmSpec, ALPHA_CENTAURI_ID, MILKY_WAY_SPIRAL_ARMS,
    SGR_A_STAR_ID, SGR_A_STAR_MASS_SOLAR, SGR_A_STAR_SCHWARZSCHILD_M,
};
pub use warp::{
    format_warp_speed_label, log_speed_from_slider, plan_star_system_descent,
    reference_transit_budget_s, slider_from_log_speed, step_icrf_pc_toward,
    step_split_pose_along_warp, superluminal_warp_speed_mps,
    CORRECTED_HELIOCENTRIC_TO_GALACTIC_M, KILOPARSEC_M, MAX_WARP_SPEED_MPS, MIN_WARP_SPEED_MPS,
    SPEED_OF_LIGHT_MPS, StarSystemDescentPlan,
};

use crate::runtime::hyg_star_dome::HygStarDome;
use serde_json::{json, Value};
use std::cell::RefCell;

/// Reverse-Z safe WGSL billboard shader for GPU-instanced 3D HEALPix octree stars
/// and Milky Way spiral-arm volumetric points (consumes `GpuStarInstance` 48 B records).
pub const STELLAR_OCTREE_WGSL: &str = r#"
struct CameraUniform {
    view_proj: mat4x4<f32>,
    cam_right: vec4<f32>,
    cam_up: vec4<f32>,
    exposure_and_flags: vec4<f32>,
};

struct StarInstance {
    pos_rel_pc: vec3<f32>,
    angular_scale: f32,
    color_rgba: vec4<f32>,
    apparent_mag: f32,
    hip_id: u32,
    flags: u32,
    _pad: u32,
};

@group(0) @binding(0) var<uniform> cam: CameraUniform;
@group(0) @binding(1) var<storage, read> stars: array<StarInstance>;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) flags: f32,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32, @builtin(instance_index) iid: u32) -> VsOut {
    let corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let inst = stars[iid];
    let corner = corners[vid];
    let dist = max(length(inst.pos_rel_pc), 1e-4);
    let radius = max(dist * inst.angular_scale, 1e-5);
    let world = inst.pos_rel_pc
        + cam.cam_right.xyz * (corner.x * radius)
        + cam.cam_up.xyz * (corner.y * radius);
    var out: VsOut;
    out.clip_pos = cam.view_proj * vec4<f32>(world, 1.0);
    out.uv = corner;
    out.color = inst.color_rgba;
    out.flags = f32(inst.flags);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let r2 = dot(in.uv, in.uv);
    if (r2 > 1.0) { discard; }
    let core = exp(-r2 * 18.0);
    let halo = exp(-r2 * 3.8) * 0.42;
    let energy = (core + halo) * cam.exposure_and_flags.x;
    return vec4<f32>(in.color.rgb * energy, clamp(in.color.a * (core + halo), 0.0, 1.0));
}
"#;

/// Stateful runtime engine driving the 3D GPU HEALPix star octree, Milky Way cloud,
/// consent-gated Gaia DR3 / NASA Exoplanet tile descriptors, and star-system warp.
pub struct StellarOctreeEngine {
    pub octree: StellarOctree,
    pub stream_policy: TileStreamPolicy,
    pub observer_icrf_pc: [f64; 3],
    pub selected_star_id: Option<String>,
    pub active_descent: Option<StarSystemDescentPlan>,
    pub last_warp_speed_mps: f64,
    pub gpu_renderer_available: bool,
    pub gpu_instances: Vec<GpuStarInstance>,
    pub milky_way_cloud: Vec<GpuStarInstance>,
    pub aurora_profile: Vec<AuroraBandSample>,
}

impl Default for StellarOctreeEngine {
    fn default() -> Self {
        Self::new_from_dome(&HygStarDome::fallback_seed())
    }
}

impl StellarOctreeEngine {
    pub fn new_from_dome(dome: &HygStarDome) -> Self {
        let mut engine = Self {
            octree: StellarOctree::from_hyg_dome(dome),
            stream_policy: TileStreamPolicy::default(),
            observer_icrf_pc: [0.0, 0.0, 0.0],
            selected_star_id: None,
            active_descent: None,
            last_warp_speed_mps: 0.0,
            gpu_renderer_available: true,
            gpu_instances: Vec::new(),
            milky_way_cloud: Vec::new(),
            aurora_profile: build_aurora_altitude_profile(5.0, 16),
        };
        engine.rebuild_gpu_buffers(4096, 1200);
        engine
    }

    pub fn update_from_dome(&mut self, dome: &HygStarDome) {
        self.octree = StellarOctree::from_hyg_dome(dome);
        self.rebuild_gpu_buffers(4096, 1200);
    }

    /// Rebuild camera-relative `f32` GPU star + Milky Way spiral-arm instance buffers (`f64` subtract first).
    pub fn rebuild_gpu_buffers(&mut self, max_stars: usize, milky_way_points: usize) -> usize {
        self.gpu_instances =
            self.octree
                .build_gpu_instances(self.observer_icrf_pc, 25_000.0, max_stars);
        self.milky_way_cloud =
            build_milky_way_volume_cloud(self.observer_icrf_pc, milky_way_points, 42_026);
        self.gpu_instances.len() + self.milky_way_cloud.len()
    }

    /// Ray-pick a clickable 3D star system and initiate a warp/descent plan.
    pub fn pick_and_target_star(
        &mut self,
        ray_dir_icrf: [f64; 3],
        angular_tolerance_rad: f64,
    ) -> Option<StarSystemDescentPlan> {
        let hit = self.octree.pick_star_along_ray(
            self.observer_icrf_pc,
            ray_dir_icrf,
            angular_tolerance_rad,
            25_000.0,
        )?;
        let standoff = if hit.id == SGR_A_STAR_ID { 0.05 } else { 0.0005 };
        let plan = plan_star_system_descent(
            self.observer_icrf_pc,
            hit.id.clone(),
            hit.name,
            hit.pos_icrf_pc,
            standoff,
        );
        self.selected_star_id = Some(hit.id);
        self.active_descent = Some(plan.clone());
        Some(plan)
    }

    /// Target a known star system by DID (e.g. `ALPHA_CENTAURI_ID` or `SGR_A_STAR_ID`).
    pub fn target_star_by_id(&mut self, target_id: &str) -> Option<StarSystemDescentPlan> {
        let rec = self.octree.find_by_id(target_id)?;
        let standoff = if target_id == SGR_A_STAR_ID { 0.05 } else { 0.0005 };
        let plan = plan_star_system_descent(
            self.observer_icrf_pc,
            rec.id.clone(),
            rec.name.clone(),
            rec.pos_icrf_pc,
            standoff,
        );
        self.selected_star_id = Some(rec.id.clone());
        self.active_descent = Some(plan.clone());
        Some(plan)
    }

    /// Step active interstellar warp/descent with smooth logarithmic/exponential speed law.
    pub fn step_descent(&mut self, dt_s: f64, sprint_boost: bool) -> (f64, bool) {
        let Some(plan) = self.active_descent.as_ref() else {
            self.last_warp_speed_mps = 0.0;
            return (0.0, false);
        };
        let (next, speed_mps, arrived) = step_icrf_pc_toward(
            self.observer_icrf_pc,
            plan.target_pos_icrf_pc,
            plan.arrival_standoff_pc,
            dt_s,
            sprint_boost,
        );
        self.observer_icrf_pc = next;
        self.last_warp_speed_mps = speed_mps;
        if arrived {
            self.active_descent = None;
        }
        self.rebuild_gpu_buffers(4096, 1200);
        (speed_mps, arrived)
    }

    /// Request a Gaia DR3 HTTP 206 tile plan under strict consent gating.
    pub fn request_gaia_tile(&mut self, pixel: u64) -> Option<TileFetchPlan> {
        let desc = gaia_dr3_tile_descriptor(DEFAULT_HEALPIX_ORDER, pixel);
        self.stream_policy.plan_fetch(&desc)
    }

    /// Request a NASA Exoplanet Archive HTTP 206 tile plan under strict consent gating.
    pub fn request_exoplanet_tile(&mut self, pixel: u64) -> Option<TileFetchPlan> {
        let desc = nasa_exoplanet_tile_descriptor(DEFAULT_HEALPIX_ORDER, pixel);
        self.stream_policy.plan_fetch(&desc)
    }

    /// Refresh physical 4D aurora profile for current geomagnetic Kp index.
    pub fn sync_aurora_kp(&mut self, kp_index: f32) {
        self.aurora_profile = build_aurora_altitude_profile(kp_index, 16);
    }

    /// Runtime telemetry payload for diagnostics and `verify_wave4_continuum.mjs`.
    pub fn telemetry_json(&self) -> Value {
        let dist = |p: [f64; 3]| {
            ((p[0] - self.observer_icrf_pc[0]).powi(2)
                + (p[1] - self.observer_icrf_pc[1]).powi(2)
                + (p[2] - self.observer_icrf_pc[2]).powi(2))
            .sqrt()
        };
        let sgr_a = sagittarius_a_star_descriptor();
        let alpha_pos = self
            .octree
            .find_by_id(ALPHA_CENTAURI_ID)
            .map(|r| r.pos_icrf_pc)
            .unwrap_or([0.0, 0.0, -ALPHA_CENTAURI_DIST_PC]);
        let parallax = self
            .octree
            .measure_parallax([0.0; 3], alpha_pos, 32_349, 60_718);
        let spiral_arms: Vec<&str> = MILKY_WAY_SPIRAL_ARMS.iter().map(|a| a.name).collect();
        json!({
            "schema": "webizen.stellar-octree/v1",
            "gpu_star_renderer_active": self.gpu_renderer_available,
            "svg_fallback_active": !self.gpu_renderer_available,
            "octree_star_count": self.octree.stars().len(),
            "gpu_star_instances": self.gpu_instances.len(),
            "milky_way_cloud_points": self.milky_way_cloud.len(),
            "spiral_arms": spiral_arms,
            "observer_icrf_pc": self.observer_icrf_pc,
            "distance_to_sol_pc": dist([0.0; 3]),
            "distance_to_alpha_centauri_pc": dist(alpha_pos),
            "distance_to_sgr_a_star_pc": dist(sgr_a.pos_icrf_pc),
            "sgr_a_star": sgr_a,
            "selected_star_id": self.selected_star_id,
            "warp_speed_mps": self.last_warp_speed_mps,
            "warp_speed_label": format_warp_speed_label(self.last_warp_speed_mps),
            "corrected_galactic_threshold_m": CORRECTED_HELIOCENTRIC_TO_GALACTIC_M,
            "external_consent_granted": self.stream_policy.external_consent_granted,
            "pre_consent_requests_blocked": self.stream_policy.pre_consent_requests_blocked,
            "authorized_tile_plans_emitted": self.stream_policy.authorized_plans_emitted,
            "parallax_sol_vs_alpha_cen": parallax,
            "aurora_bands": self.aurora_profile.len(),
        })
    }
}

thread_local! {
    static ENGINE: RefCell<StellarOctreeEngine> = RefCell::new(StellarOctreeEngine::default());
}

pub(crate) fn is_gpu_renderer_available() -> bool {
    ENGINE.with(|e| e.borrow().gpu_renderer_available)
}

pub(crate) fn set_gpu_renderer_available(available: bool) {
    ENGINE.with(|e| e.borrow_mut().gpu_renderer_available = available);
}

pub(crate) fn with_engine<R>(f: impl FnOnce(&StellarOctreeEngine) -> R) -> R {
    ENGINE.with(|e| f(&e.borrow()))
}

pub(crate) fn with_engine_mut<R>(f: impl FnOnce(&mut StellarOctreeEngine) -> R) -> R {
    ENGINE.with(|e| f(&mut e.borrow_mut()))
}

pub(crate) fn sync_dome_into_octree(dome: &HygStarDome) {
    ENGINE.with(|e| e.borrow_mut().update_from_dome(dome));
}

pub(crate) fn global_telemetry_json() -> Value {
    ENGINE.with(|e| e.borrow().telemetry_json())
}
