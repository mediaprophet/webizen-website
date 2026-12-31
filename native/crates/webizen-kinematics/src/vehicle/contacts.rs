// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! 8-point PGA `Motor` hitch and wheel terrain contact sampling.
//!
//! Adapted from `poiesis/game-demo/crates/rolling-commons-shell/src/drive_contacts.rs`
//! (pure-Rust, zero `wasm-bindgen` / `qualia-core-db` dependency so `webizen-kinematics` remains
//! platform-neutral across native and WASM targets).

use serde::{Deserialize, Serialize};

/// Minimal planar-rotation + 3D translation PGA motor matching `qualia_core_db::render::skeletal::Motor`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContactMotor {
    pub qw: f64,
    pub qy: f64,
    pub tx: f64,
    pub ty: f64,
    pub tz: f64,
}

impl ContactMotor {
    /// Constructs a yaw-around-Y motor at `[tx, ty, tz]`.
    #[inline]
    pub fn from_yaw_translation(yaw_rad: f64, translation: [f64; 3]) -> Self {
        let (sy, cy) = (0.5 * yaw_rad).sin_cos();
        Self {
            qw: cy,
            qy: sy,
            tx: translation[0],
            ty: translation[1],
            tz: translation[2],
        }
    }

    /// Transforms a local-frame point `[lx, ly, lz]` into world coordinates.
    #[inline]
    pub fn transform_point(self, p: [f64; 3]) -> [f64; 3] {
        // Pure Y-axis unit quaternion rotation: q = (qw, 0, qy, 0).
        let cos_y = self.qw * self.qw - self.qy * self.qy;
        let sin_y = 2.0 * self.qw * self.qy;
        [
            self.tx + p[0] * cos_y + p[2] * sin_y,
            self.ty + p[1],
            self.tz - p[0] * sin_y + p[2] * cos_y,
        ]
    }
}

/// Geometry profile for 8-point tow-vehicle + trailer wheel/hitch contact sampling.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RigContactGeometry {
    pub front_z: f64,
    pub rear_z: f64,
    pub half_track: f64,
    pub hitch_offset_z: f64,
    pub trailer_front_z: f64,
    pub trailer_rear_z: f64,
    pub trailer_half_track: f64,
}

impl RigContactGeometry {
    /// Matches the adapted `rolling-commons-shell::drive_contacts::sample` rig profiles (`0..=2`).
    /// `hitch_offset_z` follows `PASSAT_HITCH_OFFSET_Z_M` sign convention (negative = aft of origin along `-forward`).
    pub const fn for_rig_index(rig: u8) -> Self {
        let (front_z, rear_z, half_track) = match rig {
            0 => (-1.11, 1.24, 0.94),
            2 => (-0.84, 0.82, 0.86),
            _ => (-0.77, 0.78, 0.86),
        };
        let hitch_offset_z = if rig == 1 { -1.36 } else { -1.55 };
        let (trailer_front_z, trailer_rear_z, trailer_track) = if rig == 1 {
            (1.90, 2.45, 1.86)
        } else {
            (1.10, 1.10, 1.56)
        };
        Self {
            front_z,
            rear_z,
            half_track,
            hitch_offset_z,
            trailer_front_z,
            trailer_rear_z,
            trailer_half_track: trailer_track * 0.5,
        }
    }
}

/// 8-point terrain contact sample across tow vehicle (`fl`, `fr`, `rl`, `rr`) and trailer (`tfl`, `tfr`, `trl`, `trr`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EightPointContactSample {
    pub fl: f64,
    pub fr: f64,
    pub rl: f64,
    pub rr: f64,
    pub front_z: f64,
    pub rear_z: f64,
    pub track: f64,
    pub tfl: f64,
    pub tfr: f64,
    pub trl: f64,
    pub trr: f64,
    pub trailer_front_z: f64,
    pub trailer_rear_z: f64,
    pub trailer_track: f64,
    pub hitch_offset: f64,
    pub hitch_world_xz: [f64; 2],
}

/// Samples 8 wheel contact elevations across a coupled tow-vehicle + trailer rig using PGA motors.
pub fn sample_eight_point_contacts<H>(
    geom: RigContactGeometry,
    x: f64,
    z: f64,
    heading_rad: f64,
    trailer_heading_rad: f64,
    height_at: H,
) -> Result<EightPointContactSample, &'static str>
where
    H: Fn(f64, f64) -> f64,
{
    if ![x, z, heading_rad, trailer_heading_rad]
        .iter()
        .all(|v| v.is_finite())
    {
        return Err("contact motion field must be finite");
    }
    let tow_motor = ContactMotor::from_yaw_translation(heading_rad, [x, 0.0, z]);
    // Local +Z is aft (`front_z < 0`, `rear_z > 0`), while `hitch_offset_z` matches
    // `PASSAT_HITCH_OFFSET_Z_M = -2.35` (negative = aft along `-forward`), so negate into local Z.
    let hitch = tow_motor.transform_point([0.0, 0.0, -geom.hitch_offset_z]);
    let trailer_motor =
        ContactMotor::from_yaw_translation(trailer_heading_rad, [hitch[0], 0.0, hitch[2]]);

    let sample_pt = |motor: ContactMotor, lx: f64, lz: f64| -> Result<f64, &'static str> {
        let p = motor.transform_point([lx, 0.0, lz]);
        let h = height_at(p[0], p[2]);
        if h.is_finite() {
            Ok(h)
        } else {
            Err("contact terrain height invalid")
        }
    };

    Ok(EightPointContactSample {
        fl: sample_pt(tow_motor, -geom.half_track, geom.front_z)?,
        fr: sample_pt(tow_motor, geom.half_track, geom.front_z)?,
        rl: sample_pt(tow_motor, -geom.half_track, geom.rear_z)?,
        rr: sample_pt(tow_motor, geom.half_track, geom.rear_z)?,
        front_z: geom.front_z,
        rear_z: geom.rear_z,
        track: geom.half_track * 2.0,
        tfl: sample_pt(trailer_motor, -geom.trailer_half_track, geom.trailer_front_z)?,
        tfr: sample_pt(trailer_motor, geom.trailer_half_track, geom.trailer_front_z)?,
        trl: sample_pt(trailer_motor, -geom.trailer_half_track, geom.trailer_rear_z)?,
        trr: sample_pt(trailer_motor, geom.trailer_half_track, geom.trailer_rear_z)?,
        trailer_front_z: geom.trailer_front_z,
        trailer_rear_z: geom.trailer_rear_z,
        trailer_track: geom.trailer_half_track * 2.0,
        hitch_offset: geom.hitch_offset_z,
        hitch_world_xz: [hitch[0], hitch[2]],
    })
}

/// Samples `[centre, rear_probe, front_probe]` road elevations along vehicle heading (`-0.55..+0.55 m`).
pub fn sample_road_probe_heights<H>(
    x: f64,
    z: f64,
    heading_rad: f64,
    height_at: H,
) -> Result<[f64; 3], &'static str>
where
    H: Fn(f64, f64) -> f64,
{
    if ![x, z, heading_rad].iter().all(|v| v.is_finite()) {
        return Err("road contact motion field must be finite");
    }
    let motor = ContactMotor::from_yaw_translation(heading_rad, [x, 0.0, z]);
    let mut out = [0.0_f64; 3];
    for (idx, offset) in [0.0, -0.55, 0.55].into_iter().enumerate() {
        let p = motor.transform_point([0.0, 0.0, offset]);
        let h = height_at(p[0], p[2]);
        if !h.is_finite() {
            return Err("road contact height invalid");
        }
        out[idx] = h;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eight_point_contacts_sample_finite_slope_and_hitch_offset() {
        let geom = RigContactGeometry::for_rig_index(1);
        let sample = sample_eight_point_contacts(geom, 10.0, 20.0, 0.0, 0.25, |px, pz| {
            0.05 * px + 0.02 * pz
        })
        .expect("finite contacts");
        assert!(geom.hitch_offset_z < 0.0);
        assert!((sample.hitch_world_xz[0] - 10.0).abs() < 1e-9);
        assert!((sample.hitch_world_xz[1] - (20.0 - geom.hitch_offset_z)).abs() < 1e-9);
        assert!(sample.fl < sample.fr);
        assert!(sample.trl < sample.trr);
        let passat_geom = RigContactGeometry {
            hitch_offset_z: super::super::constants::PASSAT_HITCH_OFFSET_Z_M,
            ..RigContactGeometry::for_rig_index(0)
        };
        let passat_sample =
            sample_eight_point_contacts(passat_geom, 10.0, 20.0, 0.0, 0.0, |_, _| 0.0).unwrap();
        assert!((passat_sample.hitch_world_xz[1] - 22.35).abs() < 1e-9);
        let road = sample_road_probe_heights(10.0, 20.0, 0.0, |_, pz| pz * 0.1).unwrap();
        assert!(road[1] < road[0] && road[0] < road[2]);
    }
}
