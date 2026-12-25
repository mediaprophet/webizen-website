//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Deterministic corridor geometry, terrain heightfield, catchment camp soil datum, and obstacles.

use super::constants::CG_TERRACE_ANCHOR_XZ;
use super::surface::{CorridorZone, SurfaceType};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug)]
pub struct CircleObstacle {
    pub x: f64,
    pub z: f64,
    pub radius: f64,
    pub label: &'static str,
}

#[inline]
pub(crate) fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
pub fn wrap_angle(mut a: f64) -> f64 {
    while a > PI {
        a -= 2.0 * PI;
    }
    while a < -PI {
        a += 2.0 * PI;
    }
    a
}

/// Forward XZ unit vector matching `world-host` orbit camera convention (`[-sin(yaw), -cos(yaw)]`).
#[inline]
pub fn forward_xz(yaw: f64) -> (f64, f64) {
    (-yaw.sin(), -yaw.cos())
}

/// Right XZ unit vector matching `world-host` orbit camera convention (`[cos(yaw), -sin(yaw)]`).
#[inline]
pub fn right_xz(yaw: f64) -> (f64, f64) {
    (yaw.cos(), -yaw.sin())
}

/// Paddy's River Road centreline `x(z)` from `(38.0, -260.0)` to `(52.0, 260.0)` matching `plenum_world.rs`.
#[inline]
pub fn paddys_river_road_x(z: f64) -> f64 {
    let t = ((z + 260.0) / 520.0).clamp(0.0, 1.0);
    38.0 + (52.0 - 38.0) * t
}

/// Smooth road/track centreline `z(x)` connecting Forest Campsite `(-22, 28)` ->
/// Paddy's River Road junction `(40, 72)` -> Community Grounds & Cotter Road `(52, 148)`.
pub fn corridor_road_centreline_z(x: f64) -> f64 {
    if x < 38.0 {
        let t = smoothstep(-22.0, 38.0, x);
        28.0 + (72.0 - 28.0) * t
    } else if x <= 52.0 {
        let t = smoothstep(38.0, 52.0, x);
        72.0 + (CG_TERRACE_ANCHOR_XZ[1] - 72.0) * t
    } else {
        CG_TERRACE_ANCHOR_XZ[1]
    }
}

/// Classify corridor zone along the Forest Campsite `(-22, 28)` -> Paddy's/Cotter Road Corridor ->
/// Community Grounds `CG_TERRACE_ANCHOR (52.0, 148.0)` transect (`WP-41`).
pub fn corridor_zone_at(x: f64, z: f64) -> CorridorZone {
    let d_cg = ((x - CG_TERRACE_ANCHOR_XZ[0]).powi(2) + (z - CG_TERRACE_ANCHOR_XZ[1]).powi(2)).sqrt();
    if d_cg <= 38.0 {
        CorridorZone::TownOutskirtsCommunityGrounds
    } else if (z - CG_TERRACE_ANCHOR_XZ[1]).abs() <= 14.0
        || ((x - paddys_river_road_x(z)).abs() <= 14.0 && z >= 40.0)
        || x >= 32.0
    {
        CorridorZone::RoadCorridor
    } else {
        CorridorZone::ForestCampsite
    }
}

/// Deterministic river centreline `x(z)` matching `locomotion::catchment_river_x`.
pub fn corridor_river_x(z: f64) -> f64 {
    let oz = smoothstep(65.0, 125.0, z.abs());
    (z * 0.044).sin() * 10.0
        + (z * 0.095).sin() * 3.0
        + oz * ((z * 0.0175).sin() * 26.0 + (z * 0.0085 + 0.7).sin() * 14.0)
}

fn core_noise(x: f64, z: f64) -> f64 {
    (x * 0.11 + z * 0.07).sin() * 0.5
        + (x * 0.28 - z * 0.16).sin() * 0.22
        + (z * 0.39 + x * 0.2).cos() * 0.12
        + (x * 0.73 + z * 0.61).sin() * 0.05
}

fn core_height(x: f64, z: f64) -> f64 {
    let d = (x - corridor_river_x(z)).abs();
    let bank = 1.0 - (-(d / 9.0).powi(2)).exp();
    let bank_ch = 1.0 - (-(d / 6.5).powi(2)).exp();
    let valley = 0.35 + bank * (2.4 + (x.abs() - 15.0).max(0.0) * 0.22);
    let mountain = ((-z - 25.0) / 65.0).max(0.0).powf(1.4)
        * (7.0 + 12.0 * (x * 0.055 + 1.2).sin().powi(2));
    let channel_gap = 1.0 - smoothstep(-34.0, -48.0, z) * (1.0 - bank_ch);
    let m_masked = mountain * channel_gap;
    valley + m_masked + core_noise(x, z) * bank * (1.4 + m_masked * 0.17)
        - (-d * d / 16.0).exp() * 1.4
}

fn outer_height(x: f64, z: f64) -> f64 {
    let rx = corridor_river_x(z);
    let dx = x - rx;
    let d = dx.abs();
    let bend = -(z * 0.044).sin() * 0.45 - (z * 0.0175).sin() * 0.55;
    let bend_mag = bend.abs().clamp(0.0, 1.0);
    let w_ch = 4.8 + 2.0 * (z * 0.023 + 0.4).sin().powi(2);
    let cut_side = (dx * (-bend)) / (dx.abs() + 3.0);
    let bank_scale = w_ch + 3.2 - 1.6 * cut_side;
    let channel_t = smoothstep(2.0, bank_scale + 4.8, d);
    let bed_y = -0.50 - 0.95 * bend_mag + 0.12 * (z * 0.19).sin();
    let point_bar =
        (-cut_side).max(0.0) * (-((d - (w_ch + 1.8)) / 3.4).powi(2)).exp() * 0.95;

    let t1 = 1.95 + 0.55 * smoothstep(w_ch + 2.0, w_ch + 9.0, d);
    let t2 = t1 + 2.15 * smoothstep(24.0, 35.0, d);
    let flood_micro = 0.20 * (x * 0.07 + z * 0.05).sin() + 0.10 * (x * 0.15 - z * 0.11).cos();
    let floodplain_y = t2 + flood_micro;

    let slope_d = ((d - 46.0) / 220.0).clamp(0.0, 1.25);
    let woodland_base = 21.0 * slope_d.powf(1.15);
    let woodland_undulation = (2.5 * (x * 0.021 + 0.4).sin() * (z * 0.019 - 0.3).cos()
        + 1.3 * (x * 0.047 - z * 0.039).sin()
        + 0.55 * core_noise(x * 0.55, z * 0.55))
        * smoothstep(32.0, 75.0, d);

    let n_rise = smoothstep(-95.0, -280.0, z);
    let n_ridge_profile = 40.0
        * n_rise.powf(1.22)
        * (0.78 + 0.22 * (x * 0.018 + 1.1).sin() * (x * 0.009).cos());
    let n_terrace = n_ridge_profile
        + 1.9 * (n_ridge_profile * 0.55).sin() * n_rise * smoothstep(45.0, 90.0, d);

    let e_headland_x = smoothstep(115.0, 275.0, x);
    let e_headland_z = smoothstep(-140.0, 40.0, z) * (1.0 - 0.35 * smoothstep(200.0, 300.0, z));
    let e_headland = 30.0 * e_headland_x * e_headland_z * (0.82 + 0.18 * (z * 0.025 - 0.5).cos());
    let e_bench = e_headland + 1.5 * (e_headland * 0.6).sin() * e_headland_x;

    let g_z_line = -55.0 + (x + 75.0) * 0.72;
    let g_dist = (z - g_z_line).abs();
    let g_along = smoothstep(-68.0, -120.0, x) * (1.0 - smoothstep(-245.0, -295.0, x));
    let g_carve = 10.5 * g_along * (-(g_dist / 26.0).powi(2)).exp();
    let g_flank = 5.0 * g_along * (-((g_dist - 42.0) / 18.0).powi(2)).exp();

    let slope_y = woodland_base + woodland_undulation + n_terrace + e_bench - g_carve + g_flank;
    let land_y = floodplain_y + slope_y.max(0.0) * smoothstep(38.0, 72.0, d);
    bed_y + point_bar + (land_y - bed_y - point_bar) * channel_t
}

fn natural_height(x: f64, z: f64) -> f64 {
    let r = (x * x + z * z).sqrt();
    let s_outer = smoothstep(68.0, 112.0, r);
    let c = core_height(x, z);
    if s_outer <= 0.0 {
        return c;
    }
    let o = outer_height(x, z);
    c + (o - c) * s_outer
}

/// Deterministic `600 m x 600 m` catchment heightfield matching `site/world/field-study.vibe`.
pub fn catchment_height_at(x: f64, z: f64) -> f64 {
    let d = ((x + 22.0) * (x + 22.0) + (z - 28.0) * (z - 28.0)).sqrt();
    let level = natural_height(-22.0, 28.0);
    let t = ((d - 8.0) / 5.0).clamp(0.0, 1.0);
    level + (natural_height(x, z) - level) * t * t * (3.0 - 2.0 * t)
}

/// Deterministic corridor heightfield covering Forest Campsite `(-22, 28)` through
/// Paddy's River / Cotter Road into Community Grounds `(52.0, 148.0)`.
pub fn corridor_height_at(x: f64, z: f64) -> f64 {
    let rx = corridor_river_x(z);
    let d_river = (x - rx).abs();
    // Bridge deck over Cotter River at z ≈ 148 stays level without dipping into the channel.
    let bridge_clear = smoothstep(12.0, 22.0, (z - CG_TERRACE_ANCHOR_XZ[1]).abs());
    let creek_dip = -(-((d_river / 7.0).powi(2))).exp() * 1.45 * bridge_clear;
    let natural = 2.6
        + 0.45 * (x * 0.025 + z * 0.02).sin()
        + 0.22 * (x * 0.065 - z * 0.04).cos()
        + 0.08 * (x * 0.14 + z * 0.11).sin()
        + creek_dip * (1.0 - smoothstep(26.0, 42.0, x));

    // Flatten campsite clearing around (-22, 28).
    let d_camp = ((x + 22.0).powi(2) + (z - 28.0).powi(2)).sqrt();
    let camp_blend = smoothstep(8.0, 18.0, d_camp);
    let camp_level = 2.85;
    let h_camp = camp_level + (natural - camp_level) * camp_blend;

    // Grade Paddy's River Road (x ≈ 38..52) and Cotter Road (z ≈ 148) smoothly to ~2.25 m.
    let d_cotter_rd = (z - CG_TERRACE_ANCHOR_XZ[1]).abs();
    let d_paddys_rd = (x - paddys_river_road_x(z)).abs();
    let d_access = (z - corridor_road_centreline_z(x)).abs();
    let d_road = d_cotter_rd.min(d_paddys_rd).min(d_access);
    let road_grade = 2.85 - 0.60 * smoothstep(28.0, 148.0, z.max(28.0));
    let road_mask = 1.0 - smoothstep(4.5, 11.0, d_road);

    // Flatten Community Grounds terrace & oval around CG_TERRACE_ANCHOR (52.0, 148.0).
    let d_oval =
        ((x - CG_TERRACE_ANCHOR_XZ[0]).powi(2) + (z - CG_TERRACE_ANCHOR_XZ[1]).powi(2)).sqrt();
    let oval_mask = 1.0 - smoothstep(24.0, 34.0, d_oval);

    let h_road = h_camp + (road_grade - h_camp) * road_mask;
    h_road + (2.25 - h_road) * oval_mask
}

/// Classify driving surface type at `(x, z)` given ground elevation `ground_y` (`WP-41`).
pub fn surface_type_at(x: f64, z: f64, ground_y: f64) -> SurfaceType {
    let d_cg =
        ((x - CG_TERRACE_ANCHOR_XZ[0]).powi(2) + (z - CG_TERRACE_ANCHOR_XZ[1]).powi(2)).sqrt();

    // Community Grounds gravel oval loop & terrace pad around CG_TERRACE_ANCHOR (52.0, 148.0)
    if d_cg <= 8.5 || (15.5..=28.5).contains(&d_cg) {
        return SurfaceType::GravelTrack;
    }

    // Sealed Cotter Road corridor (z ≈ 148, half_width 4.5 m + shoulder)
    if (-280.0..=280.0).contains(&x) && (z - CG_TERRACE_ANCHOR_XZ[1]).abs() <= 5.2 {
        return SurfaceType::BitumenRoad;
    }

    // Sealed Paddy's River Road corridor (x ≈ 38..52, half_width 4.0 m + shoulder)
    if (-260.0..=260.0).contains(&z) && (x - paddys_river_road_x(z)).abs() <= 4.8 {
        return SurfaceType::BitumenRoad;
    }

    // Inner lawn ring of Community Grounds oval
    if d_cg < 15.5 {
        return SurfaceType::GrassClearing;
    }

    // Forest bush access track from campsite (-22, 28) to Paddy's River Road (38, 72)
    if (-18.0..=44.0).contains(&x) && (z - corridor_road_centreline_z(x)).abs() <= 4.5 {
        return SurfaceType::GravelTrack;
    }

    // Campsite clearing grass (-22, 28) and Cotter Camp terrace pad (28, 18)
    let d_camp = ((x + 22.0).powi(2) + (z - 28.0).powi(2)).sqrt();
    if d_camp <= 16.0 {
        return SurfaceType::GrassClearing;
    }
    if (x - 28.0).abs() <= 12.0 && (z - 18.0).abs() <= 16.0 {
        return SurfaceType::GravelTrack;
    }

    // Creek bank & alluvial silt near the catchment river channel (outside Cotter Bridge deck)
    let d_river = (x - corridor_river_x(z)).abs();
    if x < 34.0 && (z - CG_TERRACE_ANCHOR_XZ[1]).abs() > 8.5 {
        if ground_y <= 0.65 || d_river <= 6.5 {
            return SurfaceType::CreekBank;
        }
        if ground_y <= 1.75 || d_river <= 14.0 {
            return SurfaceType::AlluvialSilt;
        }
    }

    SurfaceType::GrassClearing
}

/// Default circular obstacles along the Forest Campsite, Paddy's/Cotter Road verges,
/// and Community Grounds `(52.0, 148.0)` perimeter (kept clear of carriageways and pads).
pub fn default_corridor_obstacles() -> Vec<CircleObstacle> {
    vec![
        // Campsite geodesic dome & firepit boulder
        CircleObstacle { x: -24.0, z: 37.5, radius: 3.4, label: "campsite-dome" },
        CircleObstacle { x: -15.5, z: 34.0, radius: 1.4, label: "campsite-firepit" },
        // Old-growth Eucalyptus viminalis trunks flanking the forest clearing & access track
        CircleObstacle { x: -32.0, z: 20.0, radius: 1.2, label: "tree-eucalyptus-1" },
        CircleObstacle { x: -10.0, z: 18.0, radius: 1.1, label: "tree-eucalyptus-2" },
        CircleObstacle { x: 18.0, z: 24.0, radius: 1.2, label: "tree-eucalyptus-3" },
        CircleObstacle { x: 24.0, z: 58.0, radius: 1.1, label: "tree-eucalyptus-4" },
        CircleObstacle { x: 60.0, z: 82.0, radius: 1.2, label: "tree-eucalyptus-5" },
        // Paddy's River & Cotter Road verge gums (clear of x ≈ 38..52 and z ≈ 148 carriageways)
        CircleObstacle { x: 30.0, z: 108.0, radius: 1.2, label: "tree-corridor-west" },
        CircleObstacle { x: -18.0, z: 136.0, radius: 1.2, label: "tree-corridor-cotter-s" },
        CircleObstacle { x: 18.0, z: 160.0, radius: 1.1, label: "tree-corridor-cotter-n" },
        // Community Grounds (52.0, 148.0) shelter pavilion & perimeter posts (outside oval loop & roads)
        CircleObstacle { x: 32.0, z: 168.0, radius: 3.2, label: "community-shelter-pad" },
        CircleObstacle { x: 52.0, z: 180.0, radius: 1.8, label: "community-fence-north" },
        CircleObstacle { x: 68.0, z: 118.0, radius: 1.8, label: "community-fence-south" },
        CircleObstacle { x: 83.0, z: 162.0, radius: 2.0, label: "community-fence-east" },
        // Riparian creek weathered Canberra granite boulder outcrops (clear of creek ford at z ≈ 18..28)
        CircleObstacle { x: -11.4, z: -48.0, radius: 1.8, label: "river-granite-boulder-n2" },
        CircleObstacle { x: -10.8, z: -26.0, radius: 1.6, label: "river-granite-boulder-n1" },
        CircleObstacle { x: -4.8, z: -8.5, radius: 1.5, label: "river-granite-boulder-mid" },
        CircleObstacle { x: 8.6, z: 46.0, radius: 1.7, label: "river-granite-boulder-s1" },
        CircleObstacle { x: -1.4, z: 74.0, radius: 1.8, label: "river-granite-boulder-s2" },
        CircleObstacle { x: -12.6, z: 98.0, radius: 1.9, label: "river-granite-boulder-s3" },
    ]
}
