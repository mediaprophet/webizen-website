// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Ring-0 `30 cm` Local Morphology Demand Queue & GPU-CDLOD-Delegated Clipmap Tracker (`SOTA-07`).
//!
//! Rings 1–4 are superseded by `geo_cdlod` (`webizen-render::geo_viewport` GPU CDLOD quadtree);
//! Ring 0 remains active for interactive `30 cm` local micro-morphology (`altitude_m <= 96 m`).

use super::super::epistemic_grid::{evaluate_cell_epistemic_confidence, EpistemicConfidence};
use super::super::plenum_world::PlenumWorld;
use super::geo_cdlod::update_active_geo_cdlod;
use super::gpu_types::{
    pack_emf_center_contracts, pack_emf_neighbors_nesw, TileInstance64, ATOMIC_CELL_SIZE_M,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Number of concentric clipmap slots (Ring 0 = local `30 cm` morphology; Rings 1–4 delegated to GPU CDLOD).
pub const CLIPMAP_RING_COUNT: usize = 5;
/// Vertices per side of Ring 0's local grid (`128 x 128`).
pub const CLIPMAP_RING_GRID_DIM: u32 = 128;
/// Cell edge lengths (`m`) for Ring 0 (`0.30 m`) and legacy reference strides for GPU-CDLOD-delegated Rings 1–4.
pub const CLIPMAP_RING_CELL_SIZES_M: [f32; CLIPMAP_RING_COUNT] = [0.30, 1.20, 4.80, 19.20, 76.80];
/// Maximum camera altitude (`m` AGL/ENU) at which Ring 0 (`30 cm` morphology instancing) stays active.
pub const MORPHOLOGY_RING0_MAX_ALTITUDE_M: f64 = 96.0;

/// Per-ring toroidal wrap and snapped world-origin state.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClipmapRingState {
    pub ring_index: u8,
    pub cell_size_m: f32,
    pub grid_dim: u32,
    pub active: bool,
    /// True for Rings 1–4 where `webizen-render::geo_viewport` GPU CDLOD supersedes CPU clipmaps.
    pub gpu_cdlod_delegated: bool,
    /// World XZ origin snapped strictly to `2.0 * cell_size_m` to prevent T-junction seam cracks.
    pub snapped_origin_xz: [f64; 2],
    /// Toroidal ring-buffer `(u, v)` wrap indices in `[0, grid_dim)`.
    pub toroidal_offset_uv: [u32; 2],
    /// Outer-perimeter vertex morph start fraction (`0.85..1.0` continuous LOD transition).
    pub morph_start_fraction: f32,
    /// True when the last `update_camera_origin` shifted this ring's snapped origin.
    pub shifted_this_step: bool,
}

/// Summary returned after updating [`ToroidalClipmapState`] for a new camera pose.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ClipmapUpdateSummary {
    pub camera_xz: [f64; 2],
    pub altitude_m: f64,
    pub active_ring_mask: u8,
    pub rings_shifted_mask: u8,
    pub ring0_morphology_active: bool,
    pub cdlod_nodes_selected: usize,
    pub cdlod_mesh_triangles: usize,
    pub active_terrain_pipeline: String,
    pub active_morphology_instances: usize,
    pub dominant_epistemic_confidence: Option<EpistemicConfidence>,
    pub newly_queued_archetypes: Vec<String>,
}

fn live_sun_dir_for_cdlod() -> [f32; 3] {
    #[cfg(target_arch = "wasm32")]
    {
        let s = super::super::instruments::species::current_time_of_day().spec().sun;
        let len = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt();
        if len.is_finite() && len > 1e-4 {
            return [s[0] / len, s[1] / len, s[2] / len];
        }
    }
    super::geo_cdlod::last_active_sun_dir()
}

/// Real 5-ring Toroidal Clipmap tracker coupled to [`PlenumWorld`] and [`EpistemicConfidence`].
/// Lazily requests neutral `30 cm` `.10d` base-tile prototypes ONLY when Ring 0 encounters
/// non-planar local morphology (cut-banks, riffles, kerbs, rock ledges).
#[derive(Clone, Debug)]
pub struct ToroidalClipmapState {
    pub rings: [ClipmapRingState; CLIPMAP_RING_COUNT],
    pub last_camera_xz: [f64; 2],
    pub last_altitude_m: f64,
    pub initialized: bool,
    /// Active Ring 0 `30 cm` GPU instance buffer populated for non-planar morphology cells.
    pub morphology_instances: Vec<TileInstance64>,
    /// Archetype slugs (`"river-cut-bank"`, `"water-surface-riffle"`, etc.) demanded by Ring 0
    /// that have not yet been uploaded to `QualiaPortal`.
    pub pending_lazy_archetypes: BTreeSet<String>,
    /// Archetype slugs already verified and uploaded to `QualiaPortal`.
    pub uploaded_archetypes: BTreeSet<String>,
}

impl Default for ToroidalClipmapState {
    fn default() -> Self {
        Self::new()
    }
}

impl ToroidalClipmapState {
    pub fn new() -> Self {
        let rings = core::array::from_fn(|idx| ClipmapRingState {
            ring_index: idx as u8,
            cell_size_m: CLIPMAP_RING_CELL_SIZES_M[idx],
            grid_dim: CLIPMAP_RING_GRID_DIM,
            active: true,
            gpu_cdlod_delegated: idx > 0,
            snapped_origin_xz: [0.0, 0.0],
            toroidal_offset_uv: [0, 0],
            morph_start_fraction: 0.85,
            shifted_this_step: false,
        });
        Self {
            rings,
            last_camera_xz: [0.0, 0.0],
            last_altitude_m: 0.0,
            initialized: false,
            morphology_instances: Vec::new(),
            pending_lazy_archetypes: BTreeSet::new(),
            uploaded_archetypes: BTreeSet::new(),
        }
    }

    /// Update Ring 0 toroidal snapping and advance the CDLOD quadtree (`webizen-render::geo_viewport`)
    /// using the live ephemeris sun direction.
    pub fn update_camera_origin(
        &mut self,
        cam_x: f64,
        cam_z: f64,
        altitude_m: f64,
    ) -> ClipmapUpdateSummary {
        let cx = if cam_x.is_finite() { cam_x } else { 0.0 };
        let cz = if cam_z.is_finite() { cam_z } else { 0.0 };
        let alt = if altitude_m.is_finite() {
            altitude_m.max(0.0)
        } else {
            0.0
        };

        let sun_dir = live_sun_dir_for_cdlod();
        let cdlod_sum = update_active_geo_cdlod([cx, alt, cz], alt, sun_dir);

        let mut active_mask = 0u8;
        let mut shifted_mask = 0u8;

        for (idx, ring) in self.rings.iter_mut().enumerate() {
            let max_alt = match idx {
                0 => MORPHOLOGY_RING0_MAX_ALTITUDE_M,
                1 => 450.0,
                2 => 2_200.0,
                3 => 12_000.0,
                _ => 60_000.0,
            };
            ring.gpu_cdlod_delegated = idx > 0;
            ring.active = alt <= max_alt;
            if ring.active {
                active_mask |= 1u8 << idx;
            }

            let cell = ring.cell_size_m as f64;
            let snap_step = 2.0 * cell;
            let half_extent = 0.5 * (ring.grid_dim as f64) * cell;
            let snapped_x = ((cx - half_extent) / snap_step).floor() * snap_step;
            let snapped_z = ((cz - half_extent) / snap_step).floor() * snap_step;

            let shifted = !self.initialized
                || (snapped_x - ring.snapped_origin_xz[0]).abs() > 1.0e-6
                || (snapped_z - ring.snapped_origin_xz[1]).abs() > 1.0e-6;
            ring.shifted_this_step = shifted;
            if shifted {
                ring.snapped_origin_xz = [snapped_x, snapped_z];
                let dim_i64 = i64::from(ring.grid_dim);
                let u = ((snapped_x / cell).round() as i64).rem_euclid(dim_i64) as u32;
                let v = ((snapped_z / cell).round() as i64).rem_euclid(dim_i64) as u32;
                ring.toroidal_offset_uv = [u, v];
                shifted_mask |= 1u8 << idx;
            }
        }

        if !self.rings[0].active {
            self.morphology_instances.clear();
        }

        self.last_camera_xz = [cx, cz];
        self.last_altitude_m = alt;
        self.initialized = true;

        ClipmapUpdateSummary {
            camera_xz: [cx, cz],
            altitude_m: alt,
            active_ring_mask: active_mask,
            rings_shifted_mask: shifted_mask,
            ring0_morphology_active: self.rings[0].active,
            cdlod_nodes_selected: cdlod_sum.cdlod_nodes_selected,
            cdlod_mesh_triangles: cdlod_sum.cdlod_mesh_triangles,
            active_terrain_pipeline: cdlod_sum.active_terrain_pipeline,
            active_morphology_instances: self.morphology_instances.len(),
            dominant_epistemic_confidence: None,
            newly_queued_archetypes: Vec::new(),
        }
    }

    /// Update the 5-ring toroidal clipmap AND evaluate near-field `30 cm` morphology cells against
    /// [`PlenumWorld`] + [`EpistemicConfidence`], lazily queueing `.10d` base-tile archetypes ONLY
    /// when Ring 0 is active and encounters non-planar morphology (riffles, cut-banks, kerbs, ledges).
    pub fn update_camera_with_plenum(
        &mut self,
        cam_x: f64,
        cam_z: f64,
        altitude_m: f64,
        plenum: &PlenumWorld,
    ) -> ClipmapUpdateSummary {
        self.update_camera_with_plenum_and_fallback(cam_x, cam_z, altitude_m, plenum, None)
    }

    /// Update the 5-ring toroidal clipmap against [`PlenumWorld`] with an optional analytical
    /// `(elev_m, fluid_depth_m, flow_xy_mps)` fallback used while `catchment-600m.m64` is streaming.
    pub fn update_camera_with_plenum_and_fallback(
        &mut self,
        cam_x: f64,
        cam_z: f64,
        altitude_m: f64,
        plenum: &PlenumWorld,
        fallback_fn: Option<&dyn Fn(f64, f64) -> (f64, f64, [f32; 2])>,
    ) -> ClipmapUpdateSummary {
        let mut summary = self.update_camera_origin(cam_x, cam_z, altitude_m);

        let sample_cell = |x: f64, z: f64| {
            if plenum.has_m64_coverage_at(x, z) || fallback_fn.is_none() {
                plenum.sample_four_strata(x, z)
            } else if let Some(fb) = fallback_fn {
                let (fb_elev, fb_depth, fb_flow) = fb(x, z);
                plenum.strata_evaluator.evaluate_at(
                    x,
                    z,
                    &plenum.clock,
                    fb_elev,
                    fb_depth,
                    fb_flow,
                    super::super::plenum_world::DEFAULT_NATURAL_REGOLITH_SHEAR_KPA,
                    true,
                )
            } else {
                plenum.sample_four_strata(x, z)
            }
        };

        let center_has_m64 =
            plenum.has_m64_coverage_at(summary.camera_xz[0], summary.camera_xz[1]);
        let center_strata = sample_cell(summary.camera_xz[0], summary.camera_xz[1]);
        let dominant_conf = evaluate_cell_epistemic_confidence(
            &plenum.clock,
            center_has_m64,
            center_strata.earthwork_weight_01,
        );
        summary.dominant_epistemic_confidence = Some(dominant_conf);

        if !self.rings[0].active {
            return summary;
        }

        // Sample an interactive 16x16 (`4.8 m x 4.8 m`) focus lattice inside Ring 0 around the
        // camera at 30 cm resolution (`ATOMIC_CELL_SIZE_M`).
        self.morphology_instances.clear();
        let step = ATOMIC_CELL_SIZE_M as f64;
        let base_x = (summary.camera_xz[0] / step).floor() * step - 8.0 * step;
        let base_z = (summary.camera_xz[1] / step).floor() * step - 8.0 * step;

        for iz in 0..16 {
            for ix in 0..16 {
                let x = base_x + (ix as f64 + 0.5) * step;
                let z = base_z + (iz as f64 + 0.5) * step;
                let c = sample_cell(x, z);
                let h_nw = sample_cell(x - 0.5 * step, z - 0.5 * step).effective_elevation_m;
                let h_ne = sample_cell(x + 0.5 * step, z - 0.5 * step).effective_elevation_m;
                let h_sw = sample_cell(x - 0.5 * step, z + 0.5 * step).effective_elevation_m;
                let h_se = sample_cell(x + 0.5 * step, z + 0.5 * step).effective_elevation_m;

                let max_c = h_nw.max(h_ne).max(h_sw).max(h_se);
                let min_c = h_nw.min(h_ne).min(h_sw).min(h_se);
                let slope = (max_c - min_c) / step;
                let bilinear_diag = ((h_nw + h_se) - (h_ne + h_sw)).abs();

                let classified: Option<(&'static str, u32, u8)> = if c.fluid_depth_m > 0.04 {
                    let speed = c.flow_xy_mps[0].hypot(c.flow_xy_mps[1]);
                    if speed >= 0.25 {
                        Some(("water-surface-riffle", 2, 6))
                    } else {
                        Some(("lake-littoral-shelf", 3, 10))
                    }
                } else if slope > 0.38 && c.effective_shear_kpa < 120.0 {
                    Some(("river-cut-bank", 1, 4))
                } else if c.earthwork_weight_01 > 0.25 && (slope > 0.14 || bilinear_diag > 0.015) {
                    let emf_id = if c.effective_shear_kpa >= 600.0 { 7 } else { 8 };
                    Some(("bevelled-kerb", 4, emf_id))
                } else if slope > 0.62 {
                    Some(("coastal-sea-cliff", 6, 3))
                } else {
                    None
                };

                if let Some((slug, archetype_gpu_id, emf_profile_id)) = classified {
                    let has_m64 = plenum.has_m64_coverage_at(x, z);
                    let conf = evaluate_cell_epistemic_confidence(
                        &plenum.clock,
                        has_m64,
                        c.earthwork_weight_01,
                    );
                    let ghost = conf == EpistemicConfidence::ScenarioProjection;
                    let base_y = c.effective_elevation_m;
                    self.morphology_instances.push(TileInstance64 {
                        cell_pos_scale: [x as f32, base_y as f32, z as f32, ATOMIC_CELL_SIZE_M],
                        corner_dy_nw_ne_sw_se: [
                            (h_nw - base_y) as f32,
                            (h_ne - base_y) as f32,
                            (h_sw - base_y) as f32,
                            (h_se - base_y) as f32,
                        ],
                        emf_neighbors_nesw: pack_emf_neighbors_nesw(
                            emf_profile_id,
                            emf_profile_id,
                            emf_profile_id,
                            emf_profile_id,
                        ),
                        emf_center_contracts: pack_emf_center_contracts(
                            emf_profile_id,
                            1,
                            1,
                            1,
                            1,
                            0,
                            ghost,
                        ),
                        archetype_gpu_id,
                        _pad: 0,
                        modulators_01: [
                            (c.fluid_depth_m.clamp(0.0, 2.0) * 0.5) as f32,
                            c.fire_char_intensity_01 as f32,
                            c.canopy_fire_recovery_01 as f32,
                            conf.baseline_score_01(),
                        ],
                    });

                    if !self.uploaded_archetypes.contains(slug)
                        && self.pending_lazy_archetypes.insert(slug.to_string())
                    {
                        summary.newly_queued_archetypes.push(slug.to_string());
                    }
                }
            }
        }

        summary.active_morphology_instances = self.morphology_instances.len();
        summary
    }

    /// Convert active Ring 0 [`TileInstance64`] cells matching `slug` into `(id, translation, rotation, scale)` poses.
    pub fn instance_poses_for_slug(
        &self,
        slug: &str,
    ) -> Vec<(String, [f64; 3], [f64; 4], [f64; 3])> {
        let mut out = Vec::new();
        for (idx, inst) in self.morphology_instances.iter().enumerate() {
            if archetype_slug_for_gpu_id(inst.archetype_gpu_id) != slug {
                continue;
            }
            let (t, r, s) = tile_instance_to_pose(inst);
            out.push((format!("wg-{slug}-{idx}"), t, r, s));
        }
        out
    }

    #[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
    pub(crate) fn placements_for_slug(&self, slug: &str) -> Vec<super::super::instances::Placement> {
        self.instance_poses_for_slug(slug)
            .into_iter()
            .map(|(id, translation, rotation, scale)| super::super::instances::Placement {
                id,
                translation,
                rotation,
                scale,
            })
            .collect()
    }

    /// Drain pending lazy `.10d` base-tile slugs requested by Ring 0 morphology instancing.
    pub fn take_pending_lazy_archetypes(&mut self) -> Vec<String> {
        let out: Vec<String> = self.pending_lazy_archetypes.iter().cloned().collect();
        self.pending_lazy_archetypes.clear();
        out
    }

    pub fn mark_archetype_uploaded(&mut self, slug: &str) {
        self.pending_lazy_archetypes.remove(slug);
        self.uploaded_archetypes.insert(slug.to_string());
    }
}

/// Canonical neutral `30 cm` `.10d` base-tile slug corresponding to `archetype_gpu_id`.
#[inline]
pub const fn archetype_slug_for_gpu_id(archetype_gpu_id: u32) -> &'static str {
    match archetype_gpu_id {
        1 => "river-cut-bank",
        2 => "water-surface-riffle",
        3 => "lake-littoral-shelf",
        4 => "bevelled-kerb",
        5 => "bay-mudflat",
        6 => "coastal-sea-cliff",
        7 => "coastal-beach-swash",
        8 => "biogenic-aperture",
        _ => "flat-level",
    }
}

/// Convert a 64-byte [`TileInstance64`] GPU cell into `(translation, rotation_quat, scale)`.
pub fn tile_instance_to_pose(inst: &TileInstance64) -> ([f64; 3], [f64; 4], [f64; 3]) {
    let cell_m = (inst.cell_pos_scale[3] as f64).max(0.05);
    let translation = [
        inst.cell_pos_scale[0] as f64,
        inst.cell_pos_scale[1] as f64,
        inst.cell_pos_scale[2] as f64,
    ];
    let [nw, ne, sw, se] = [
        inst.corner_dy_nw_ne_sw_se[0] as f64,
        inst.corner_dy_nw_ne_sw_se[1] as f64,
        inst.corner_dy_nw_ne_sw_se[2] as f64,
        inst.corner_dy_nw_ne_sw_se[3] as f64,
    ];
    let dh_dx = (((ne - nw) + (se - sw)) * 0.5) / cell_m;
    let dh_dz = (((sw - nw) + (se - ne)) * 0.5) / cell_m;
    let pitch = (-dh_dz).atan().clamp(-0.65, 0.65);
    let roll = dh_dx.atan().clamp(-0.65, 0.65);
    let yaw_turns = (inst.emf_center_contracts >> 24) & 0x3;
    let yaw = (yaw_turns as f64) * core::f64::consts::FRAC_PI_2;

    let qy = [0.0, (yaw * 0.5).sin(), 0.0, (yaw * 0.5).cos()];
    let qp = [(pitch * 0.5).sin(), 0.0, 0.0, (pitch * 0.5).cos()];
    let qr = [0.0, 0.0, (roll * 0.5).sin(), (roll * 0.5).cos()];
    let q_yp = [
        qy[3] * qp[0] + qy[0] * qp[3] + qy[1] * qp[2] - qy[2] * qp[1],
        qy[3] * qp[1] - qy[0] * qp[2] + qy[1] * qp[3] + qy[2] * qp[0],
        qy[3] * qp[2] + qy[0] * qp[1] - qy[1] * qp[0] + qy[2] * qp[3],
        qy[3] * qp[3] - qy[0] * qp[0] - qy[1] * qp[1] - qy[2] * qp[2],
    ];
    let q = [
        q_yp[3] * qr[0] + q_yp[0] * qr[3] + q_yp[1] * qr[2] - q_yp[2] * qr[1],
        q_yp[3] * qr[1] - q_yp[0] * qr[2] + q_yp[1] * qr[3] + q_yp[2] * qr[0],
        q_yp[3] * qr[2] + q_yp[0] * qr[1] - q_yp[1] * qr[0] + q_yp[2] * qr[3],
        q_yp[3] * qr[3] - q_yp[0] * qr[0] - q_yp[1] * qr[1] - q_yp[2] * qr[2],
    ];
    let q_norm = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    let rotation = if q_norm > 1.0e-12 && q_norm.is_finite() {
        [q[0] / q_norm, q[1] / q_norm, q[2] / q_norm, q[3] / q_norm]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    };
    let s_xz = (cell_m / (ATOMIC_CELL_SIZE_M as f64)).clamp(0.1, 16.0);
    (translation, rotation, [s_xz, 1.0, s_xz])
}

thread_local! {
    pub(super) static ACTIVE_TOROIDAL_CLIPMAP: core::cell::RefCell<ToroidalClipmapState> =
        core::cell::RefCell::new(ToroidalClipmapState::new());
    pub(super) static LAZY_MORPHOLOGY_STREAM_IN_FLIGHT: core::cell::Cell<bool> =
        const { core::cell::Cell::new(false) };
}

/// Public per-frame hook updating the 5-ring toroidal clipmap origin (`WP-22`).
pub fn update_world_grid_camera_origin(
    cam_x: f64,
    cam_z: f64,
    altitude_m: f64,
) -> ClipmapUpdateSummary {
    ACTIVE_TOROIDAL_CLIPMAP
        .with(|cell| cell.borrow_mut().update_camera_origin(cam_x, cam_z, altitude_m))
}

/// Public per-frame hook updating the 5-ring toroidal clipmap coupled to [`PlenumWorld`] & [`EpistemicConfidence`].
pub fn update_world_grid_with_plenum(
    cam_x: f64,
    cam_z: f64,
    altitude_m: f64,
    plenum: &PlenumWorld,
) -> ClipmapUpdateSummary {
    ACTIVE_TOROIDAL_CLIPMAP.with(|cell| {
        cell.borrow_mut()
            .update_camera_with_plenum(cam_x, cam_z, altitude_m, plenum)
    })
}
