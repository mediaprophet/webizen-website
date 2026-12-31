// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! 3D Cartesian parsec spatial octree (`StellarOctree`), GPU instance packing
//! (`f64` subtraction before `f32`), 3D ray-pick, and parsec parallax reporting.

use super::healpix::{
    bv_to_linear_rgba, CatalogSource, GpuStarInstance, StellarRecord, ALPHA_CENTAURI_DIST_PC,
    SGR_A_STAR_DIST_PC,
};
use crate::runtime::hyg_star_dome::HygStarDome;
use serde::{Deserialize, Serialize};

/// Result of a 3D ray-pick against real Cartesian star positions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StarPickHit {
    pub id: String,
    pub name: String,
    pub hip_id: u32,
    pub dist_pc: f64,
    pub angular_error_rad: f64,
    pub pos_icrf_pc: [f64; 3],
}

/// Measured angular separation shift between two observers (e.g. Sol vs Alpha Centauri).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParallaxReport {
    pub star_a_name: String,
    pub star_b_name: String,
    pub baseline_pc: f64,
    pub sep_from_a_deg: f64,
    pub sep_from_b_deg: f64,
    pub distortion_deg: f64,
    pub star_a_shift_deg: f64,
    pub star_b_shift_deg: f64,
}

struct OctreeNode {
    center_pc: [f64; 3],
    half_extent_pc: f64,
    depth: u8,
    star_indices: Vec<usize>,
    children: Option<Box<[OctreeNode; 8]>>,
}

impl OctreeNode {
    fn new(center_pc: [f64; 3], half_extent_pc: f64, depth: u8) -> Self {
        Self { center_pc, half_extent_pc, depth, star_indices: Vec::new(), children: None }
    }

    fn insert(&mut self, stars: &[StellarRecord], idx: usize, max_depth: u8, bucket_cap: usize) {
        if self.children.is_none() && (self.star_indices.len() < bucket_cap || self.depth >= max_depth) {
            self.star_indices.push(idx);
            return;
        }
        if self.children.is_none() {
            let h = self.half_extent_pc * 0.5;
            let [cx, cy, cz] = self.center_pc;
            let make = |bit: usize| {
                let ox = if (bit & 1) != 0 { h } else { -h };
                let oy = if (bit & 2) != 0 { h } else { -h };
                let oz = if (bit & 4) != 0 { h } else { -h };
                OctreeNode::new([cx + ox, cy + oy, cz + oz], h, self.depth + 1)
            };
            self.children = Some(Box::new([
                make(0), make(1), make(2), make(3), make(4), make(5), make(6), make(7),
            ]));
            let old = std::mem::take(&mut self.star_indices);
            for prev in old {
                let child = self.child_index(stars[prev].pos_icrf_pc);
                self.children.as_mut().unwrap()[child].insert(stars, prev, max_depth, bucket_cap);
            }
        }
        let child = self.child_index(stars[idx].pos_icrf_pc);
        self.children.as_mut().unwrap()[child].insert(stars, idx, max_depth, bucket_cap);
    }

    #[inline]
    fn child_index(&self, p: [f64; 3]) -> usize {
        (usize::from(p[0] >= self.center_pc[0]))
            | (usize::from(p[1] >= self.center_pc[1]) << 1)
            | (usize::from(p[2] >= self.center_pc[2]) << 2)
    }

    fn query_sphere(&self, stars: &[StellarRecord], c: [f64; 3], r2: f64, out: &mut Vec<usize>) {
        let mut min_d2 = 0.0_f64;
        for axis in 0..3 {
            let lo = self.center_pc[axis] - self.half_extent_pc;
            let hi = self.center_pc[axis] + self.half_extent_pc;
            let d = if c[axis] < lo { lo - c[axis] } else if c[axis] > hi { c[axis] - hi } else { 0.0 };
            min_d2 += d * d;
        }
        if min_d2 > r2 {
            return;
        }
        for &idx in &self.star_indices {
            let p = stars[idx].pos_icrf_pc;
            let d2 = (p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2) + (p[2] - c[2]).powi(2);
            if d2 <= r2 {
                out.push(idx);
            }
        }
        if let Some(children) = self.children.as_ref() {
            for ch in children.iter() {
                ch.query_sphere(stars, c, r2, out);
            }
        }
    }
}

/// Real 3D Cartesian parsec spatial octree over Sol, HYG v4.2, Proxima, Alpha Cen, and Sgr A*.
pub struct StellarOctree {
    stars: Vec<StellarRecord>,
    root: OctreeNode,
}

impl StellarOctree {
    pub fn from_records(stars: Vec<StellarRecord>) -> Self {
        let mut max_extent = 100.0_f64;
        for s in &stars {
            for v in s.pos_icrf_pc {
                max_extent = max_extent.max(v.abs() * 1.05);
            }
        }
        let mut root = OctreeNode::new([0.0, 0.0, 0.0], max_extent, 0);
        for idx in 0..stars.len() {
            root.insert(&stars, idx, 8, 12);
        }
        Self { stars, root }
    }

    /// Boot octree populated from real HYG v4.2 `distance_pc` + Sol + Proxima + Alpha Cen + Sgr A*.
    pub fn from_hyg_dome(dome: &HygStarDome) -> Self {
        let mut records = Vec::with_capacity(dome.stars.len() + 4);
        let mut sol = StellarRecord::from_equatorial(
            "did:q42:cosmos:sun", 0, "Sol", "", 0.0, 0.0, 1.0e-6, -26.74, 0.656,
            CatalogSource::SolAnchor,
        );
        sol.pos_icrf_pc = [0.0, 0.0, 0.0];
        sol.pos_galactic_pc = [0.0, 0.0, 0.0];
        sol.abs_mag = 4.83;
        records.push(sol);

        let mut proxima = StellarRecord::from_equatorial(
            "did:q42:star:hip-70890", 70_890, "Proxima Centauri", "Cen",
            217.428_952, -62.679_490, 1.3020, 11.13, 1.82, CatalogSource::GaiaDr3Tile,
        );
        proxima.has_confirmed_exoplanets = true;
        proxima.exoplanet_count = 2;
        records.push(proxima);

        for s in &dome.stars {
            if s.hip_id == 70_890 {
                continue;
            }
            records.push(StellarRecord::from_equatorial(
                s.id.clone(), s.hip_id, s.iau_name.clone(), s.constellation.clone(),
                s.ra_deg, s.dec_deg, s.distance_pc.max(0.1), s.visual_magnitude,
                s.bv_color_index, CatalogSource::HygV42Boot,
            ));
        }

        if !records.iter().any(|r| r.id == "did:q42:cosmos:alpha-centauri") {
            let mut ac = StellarRecord::from_equatorial(
                "did:q42:cosmos:alpha-centauri", 71_683, "Alpha Centauri System", "Cen",
                219.902_058, -60.833_993, ALPHA_CENTAURI_DIST_PC, -0.27, 0.71,
                CatalogSource::GaiaDr3Tile,
            );
            ac.has_confirmed_exoplanets = true;
            ac.exoplanet_count = 1;
            records.push(ac);
        }

        if !records.iter().any(|r| r.id == "did:q42:cosmos:sgr-a-star") {
            records.push(StellarRecord::from_equatorial(
                "did:q42:cosmos:sgr-a-star", 0, "Sagittarius A*", "Sgr",
                266.416_837, -29.007_811, SGR_A_STAR_DIST_PC, 14.0, 1.5,
                CatalogSource::GalacticCoreAnchor,
            ));
        }
        Self::from_records(records)
    }

    pub fn stars(&self) -> &[StellarRecord] { &self.stars }
    pub fn find_by_id(&self, id: &str) -> Option<&StellarRecord> {
        self.stars.iter().find(|s| s.id == id)
    }
    pub fn find_by_hip(&self, hip_id: u32) -> Option<&StellarRecord> {
        self.stars.iter().find(|s| s.hip_id == hip_id)
    }
    pub fn query_sphere_pc(&self, center_pc: [f64; 3], radius_pc: f64) -> Vec<&StellarRecord> {
        let mut indices = Vec::new();
        self.root.query_sphere(&self.stars, center_pc, radius_pc.max(0.0).powi(2), &mut indices);
        indices.into_iter().map(|i| &self.stars[i]).collect()
    }

    /// Pack GPU-instanced billboards using `f64` camera subtraction before `f32` narrowing.
    pub fn build_gpu_instances(&self, observer_icrf_pc: [f64; 3], max_radius_pc: f64, cap: usize) -> Vec<GpuStarInstance> {
        let mut out = Vec::with_capacity(self.stars.len().min(cap));
        for s in self.query_sphere_pc(observer_icrf_pc, max_radius_pc) {
            let rel = [
                s.pos_icrf_pc[0] - observer_icrf_pc[0],
                s.pos_icrf_pc[1] - observer_icrf_pc[1],
                s.pos_icrf_pc[2] - observer_icrf_pc[2],
            ];
            let d = (rel[0].powi(2) + rel[1].powi(2) + rel[2].powi(2)).sqrt().max(1.0e-5);
            let app_mag = s.abs_mag + 5.0 * (d / 10.0).log10();
            let scale = (0.008 * 2.512_f64.powf((-app_mag * 0.25).clamp(-1.5, 4.0))) as f32;
            let mut flags = 1_u32;
            if s.has_confirmed_exoplanets { flags |= 2; }
            if s.source == CatalogSource::GalacticCoreAnchor { flags |= 8; }
            out.push(GpuStarInstance {
                pos_rel_pc: [rel[0] as f32, rel[1] as f32, rel[2] as f32],
                angular_scale: scale.clamp(0.002, 0.25),
                color_rgba: bv_to_linear_rgba(s.bv_color),
                apparent_mag: app_mag as f32,
                hip_id: s.hip_id,
                flags,
                _pad: 0,
            });
        }
        out.sort_by(|a, b| a.apparent_mag.total_cmp(&b.apparent_mag));
        out.truncate(cap);
        out
    }

    /// Measure real 3D parsec parallax & angular constellation distortion between two viewpoints.
    pub fn measure_parallax(&self, obs_a: [f64; 3], obs_b: [f64; 3], hip_a: u32, hip_b: u32) -> Option<ParallaxReport> {
        let (sa, sb) = (self.find_by_hip(hip_a)?, self.find_by_hip(hip_b)?);
        let unit = |p: [f64; 3], o: [f64; 3]| {
            let v = [p[0] - o[0], p[1] - o[1], p[2] - o[2]];
            let l = (v[0].powi(2) + v[1].powi(2) + v[2].powi(2)).sqrt().max(1.0e-12);
            [v[0] / l, v[1] / l, v[2] / l]
        };
        let angle = |u: [f64; 3], v: [f64; 3]| (u[0] * v[0] + u[1] * v[1] + u[2] * v[2]).clamp(-1.0, 1.0).acos().to_degrees();
        let (ua_0, ub_0) = (unit(sa.pos_icrf_pc, obs_a), unit(sb.pos_icrf_pc, obs_a));
        let (ua_1, ub_1) = (unit(sa.pos_icrf_pc, obs_b), unit(sb.pos_icrf_pc, obs_b));
        let (sep_a, sep_b) = (angle(ua_0, ub_0), angle(ua_1, ub_1));
        let baseline = ((obs_b[0] - obs_a[0]).powi(2) + (obs_b[1] - obs_a[1]).powi(2) + (obs_b[2] - obs_a[2]).powi(2)).sqrt();
        Some(ParallaxReport {
            star_a_name: sa.name.clone(),
            star_b_name: sb.name.clone(),
            baseline_pc: baseline,
            sep_from_a_deg: sep_a,
            sep_from_b_deg: sep_b,
            distortion_deg: (sep_b - sep_a).abs(),
            star_a_shift_deg: angle(ua_0, ua_1),
            star_b_shift_deg: angle(ub_0, ub_1),
        })
    }

    /// Clickable 3D ray-pick in ICRF parsec coordinates for star-system warp/descent.
    pub fn pick_star_along_ray(&self, obs_pc: [f64; 3], ray_dir_icrf: [f64; 3], tol_rad: f64, max_pc: f64) -> Option<StarPickHit> {
        let rlen = (ray_dir_icrf[0].powi(2) + ray_dir_icrf[1].powi(2) + ray_dir_icrf[2].powi(2)).sqrt();
        if !rlen.is_finite() || rlen <= 1.0e-12 {
            return None;
        }
        let dir = [ray_dir_icrf[0] / rlen, ray_dir_icrf[1] / rlen, ray_dir_icrf[2] / rlen];
        let mut best: Option<StarPickHit> = None;
        for s in &self.stars {
            let v = [s.pos_icrf_pc[0] - obs_pc[0], s.pos_icrf_pc[1] - obs_pc[1], s.pos_icrf_pc[2] - obs_pc[2]];
            let d = (v[0].powi(2) + v[1].powi(2) + v[2].powi(2)).sqrt();
            if d < 1.0e-4 || d > max_pc {
                continue;
            }
            let ang = ((v[0] * dir[0] + v[1] * dir[1] + v[2] * dir[2]) / d).clamp(-1.0, 1.0).acos();
            if ang <= tol_rad && best.as_ref().is_none_or(|b| ang < b.angular_error_rad) {
                best = Some(StarPickHit {
                    id: s.id.clone(), name: s.name.clone(), hip_id: s.hip_id,
                    dist_pc: d, angular_error_rad: ang, pos_icrf_pc: s.pos_icrf_pc,
                });
            }
        }
        best
    }
}
