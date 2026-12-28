// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Articulated trailer hitch kinematics, jackknife angle guard, rear-mirror occlusion,
//! hitch/unhitch (`H`) proximity gate, and Deploy/Pack Camp (`K`) rules (`REQ-SIM-02`).

use serde::Serialize;
use webizen_kinematics::vehicle::{TrailerKind, TrailerSpec, VehicleDescriptor};

/// Maximum rear hitch-ball to drawbar-tongue distance allowed to engage hitch (`H`).
pub const HITCH_PROXIMITY_MAX_M: f64 = 4.5;
/// Articulation angle (degrees) where driver jackknife warning engages.
pub const JACKKNIFE_WARN_DEG: f64 = 55.0;
/// Maximum vehicle speed (km/h) permitted to deploy camp (`K`).
pub const CAMP_DEPLOY_SPEED_LIMIT_KMH: f64 = 1.0;

/// Live articulated trailer kinematic & safety state coupled to a tow vehicle.
#[derive(Clone, Debug, Serialize)]
pub struct ArticulatedTrailerState {
    pub present: bool,
    pub hitched: bool,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw_rad: f64,
    pub pitch_rad: f64,
    pub roll_rad: f64,
    pub speed_mps: f64,
    pub articulation_angle_rad: f64,
    pub articulation_deg: f64,
    pub max_articulation_deg: f64,
    pub jackknife_warning: bool,
    pub jackknife_clamped: bool,
    pub rear_mirror_occluded: bool,
    pub mirror_occlusion_fraction: f32,
    pub axle_offset_m: f64,
    pub track_width_m: f64,
    pub wheel_radius_m: f64,
    pub wheel_spin_rad: f64,
    pub is_tandem_axle: bool,
    pub atm_kg: f64,
    pub stabilizer_jacks_retracted: bool,
}

impl Default for ArticulatedTrailerState {
    fn default() -> Self {
        Self {
            present: false,
            hitched: false,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            yaw_rad: 0.0,
            pitch_rad: 0.0,
            roll_rad: 0.0,
            speed_mps: 0.0,
            articulation_angle_rad: 0.0,
            articulation_deg: 0.0,
            max_articulation_deg: 72.0,
            jackknife_warning: false,
            jackknife_clamped: false,
            rear_mirror_occluded: false,
            mirror_occlusion_fraction: 0.0,
            axle_offset_m: 2.95,
            track_width_m: 1.85,
            wheel_radius_m: 0.30,
            wheel_spin_rad: 0.0,
            is_tandem_axle: false,
            atm_kg: 0.0,
            stabilizer_jacks_retracted: false,
        }
    }
}

#[inline]
pub fn wrap_angle_pi(a: f64) -> f64 {
    if !a.is_finite() {
        return 0.0;
    }
    let mut r = (a + std::f64::consts::PI) % std::f64::consts::TAU;
    if r < 0.0 {
        r += std::f64::consts::TAU;
    }
    r - std::f64::consts::PI
}

impl ArticulatedTrailerState {
    /// Initializes trailer geometry from `VehicleDescriptor` right behind tow vehicle `(x, y, z, yaw)`.
    pub fn from_descriptor(
        desc: &VehicleDescriptor,
        tow_pos: [f64; 3],
        tow_yaw_rad: f64,
    ) -> Self {
        let Some(spec) = desc.trailer.as_ref() else {
            return Self::default();
        };
        let hitch_z = desc.tow_vehicle.effective_hitch_offset_z_m();
        let (fx, fz) = (-tow_yaw_rad.sin(), -tow_yaw_rad.cos());
        let hx = tow_pos[0] + fx * hitch_z;
        let hz = tow_pos[2] + fz * hitch_z;
        let tx = hx - fx * spec.axle_offset_m;
        let tz = hz - fz * spec.axle_offset_m;
        let hitched = spec.hitchable_default;
        let (occluded, occ_frac) = Self::compute_mirror_occlusion(spec, hitched);
        Self {
            present: true,
            hitched,
            x: tx,
            y: tow_pos[1],
            z: tz,
            yaw_rad: tow_yaw_rad,
            pitch_rad: 0.0,
            roll_rad: 0.0,
            speed_mps: 0.0,
            articulation_angle_rad: 0.0,
            articulation_deg: 0.0,
            max_articulation_deg: spec.max_articulation_deg.clamp(45.0, 78.0),
            jackknife_warning: false,
            jackknife_clamped: false,
            rear_mirror_occluded: occluded,
            mirror_occlusion_fraction: occ_frac,
            axle_offset_m: spec.axle_offset_m.max(1.5),
            track_width_m: spec.effective_track_width_m(),
            wheel_radius_m: match spec.kind {
                TrailerKind::CaravanTandem => 0.36,
                TrailerKind::CaravanSingleAxle => 0.34,
                _ => 0.30,
            },
            wheel_spin_rad: 0.0,
            is_tandem_axle: spec.kind == TrailerKind::CaravanTandem,
            atm_kg: spec.atm_kg,
            stabilizer_jacks_retracted: hitched,
        }
    }

    fn compute_mirror_occlusion(spec: &TrailerSpec, hitched: bool) -> (bool, f32) {
        if !hitched {
            return (false, 0.0);
        }
        if spec.occludes_rear_mirror {
            let frac = ((spec.height_m - 1.55) / 1.45).clamp(0.55, 0.96) as f32;
            (true, frac)
        } else {
            (false, 0.14)
        }
    }

    /// World XZ coordinates of the tow vehicle rear hitch ball.
    pub fn hitch_ball_xz(tow_pos: [f64; 3], tow_yaw: f64, hitch_offset_z_m: f64) -> [f64; 2] {
        let (fx, fz) = (-tow_yaw.sin(), -tow_yaw.cos());
        [tow_pos[0] + fx * hitch_offset_z_m, tow_pos[2] + fz * hitch_offset_z_m]
    }

    /// World XZ coordinates of the trailer drawbar tongue tip.
    pub fn tongue_tip_xz(&self) -> [f64; 2] {
        let (tfx, tfz) = (-self.yaw_rad.sin(), -self.yaw_rad.cos());
        [self.x + tfx * self.axle_offset_m, self.z + tfz * self.axle_offset_m]
    }

    /// Planar distance (metres) between rear hitch ball and trailer drawbar tongue tip.
    pub fn hitch_gap_m(&self, tow_pos: [f64; 3], tow_yaw: f64, hitch_offset_z_m: f64) -> f64 {
        if !self.present {
            return f64::INFINITY;
        }
        let ball = Self::hitch_ball_xz(tow_pos, tow_yaw, hitch_offset_z_m);
        let tongue = self.tongue_tip_xz();
        (ball[0] - tongue[0]).hypot(ball[1] - tongue[1])
    }

    /// Attempts to hitch or unhitch (`H` key), failing cleanly if too far (`> 4.5 m`) or camp deployed.
    pub fn set_hitched(
        &mut self,
        desired: bool,
        desc: &VehicleDescriptor,
        tow_pos: [f64; 3],
        tow_yaw: f64,
        camp_deployed: bool,
    ) -> Result<bool, &'static str> {
        if !self.present {
            return Err("Selected rig has no towable trailer");
        }
        let Some(spec) = desc.trailer.as_ref() else {
            return Err("Selected rig has no towable trailer");
        };
        if !desired {
            self.hitched = false;
            self.speed_mps = 0.0;
            self.stabilizer_jacks_retracted = false;
            self.rear_mirror_occluded = false;
            self.mirror_occlusion_fraction = 0.0;
            return Ok(false);
        }
        if camp_deployed {
            return Err("Pack camp (K) before hitching trailer");
        }
        let gap = self.hitch_gap_m(tow_pos, tow_yaw, desc.tow_vehicle.effective_hitch_offset_z_m());
        if gap > HITCH_PROXIMITY_MAX_M {
            return Err("Move closer to trailer drawbar hitch (< 4.5 m)");
        }
        self.hitched = true;
        self.stabilizer_jacks_retracted = true;
        let (occ, frac) = Self::compute_mirror_occlusion(spec, true);
        self.rear_mirror_occluded = occ;
        self.mirror_occlusion_fraction = frac;
        Ok(true)
    }

    /// Steps articulated ball-hitch trailer kinematics (both forward towing & reverse backing)
    /// with tandem-axle damping, jackknife angle guard, wheel spin, and terrain pitch/roll.
    pub fn step_hitched<F>(
        &mut self,
        dt_s: f64,
        tow_pos: [f64; 3],
        tow_yaw: f64,
        tow_speed_mps: f64,
        hitch_offset_z_m: f64,
        spec: Option<&TrailerSpec>,
        height_at: F,
    ) where
        F: Fn(f64, f64) -> f64,
    {
        if !self.present || !self.hitched || dt_s <= 0.0 || !dt_s.is_finite() {
            return;
        }
        let ball = Self::hitch_ball_xz(tow_pos, tow_yaw, hitch_offset_z_m);
        let prev_x = self.x;
        let prev_z = self.z;

        // Kinematic single-track articulated hitch ODE:
        // d(yaw_trailer)/dt = (v_tow / L_drawbar) * sin(yaw_tow - yaw_trailer)
        let mut rel = wrap_angle_pi(self.yaw_rad - tow_yaw);
        let tandem_damp = if self.is_tandem_axle { 0.82 } else { 1.0 };
        let yaw_rate = (tow_speed_mps / self.axle_offset_m.max(1.5)) * (-rel).sin() * tandem_damp;
        let next_yaw = wrap_angle_pi(self.yaw_rad + yaw_rate * dt_s);
        rel = wrap_angle_pi(next_yaw - tow_yaw);

        let max_rad = self.max_articulation_deg.to_radians();
        self.jackknife_clamped = rel.abs() >= max_rad - 1e-4;
        if rel.abs() > max_rad {
            rel = rel.signum() * max_rad;
            self.jackknife_clamped = true;
        }
        self.yaw_rad = wrap_angle_pi(tow_yaw + rel);
        self.articulation_angle_rad = rel;
        self.articulation_deg = rel.to_degrees();
        self.jackknife_warning = self.articulation_deg.abs() >= JACKKNIFE_WARN_DEG;

        // Lock trailer axle center strictly at `axle_offset_m` aft of rear hitch ball.
        let (tfx, tfz) = (-self.yaw_rad.sin(), -self.yaw_rad.cos());
        self.x = ball[0] - tfx * self.axle_offset_m;
        self.z = ball[1] - tfz * self.axle_offset_m;

        let dx = self.x - prev_x;
        let dz = self.z - prev_z;
        let signed_step = dx * tfx + dz * tfz;
        self.speed_mps = signed_step / dt_s;
        self.wheel_spin_rad += signed_step / self.wheel_radius_m.max(0.15);

        // 3-point ground conformity (left wheel, right wheel, tongue ball).
        let (trx, trz) = (self.yaw_rad.cos(), -self.yaw_rad.sin());
        let half_tw = self.track_width_m * 0.5;
        let hl = height_at(self.x - trx * half_tw, self.z - trz * half_tw);
        let hr = height_at(self.x + trx * half_tw, self.z + trz * half_tw);
        let hb = height_at(ball[0], ball[1]);
        let axle_y = 0.5 * (hl + hr);
        self.y = axle_y + self.wheel_radius_m + if self.stabilizer_jacks_retracted { 0.04 } else { 0.0 };
        self.roll_rad = ((hl - hr) / self.track_width_m.max(0.8)).atan().clamp(-0.35, 0.35);
        self.pitch_rad = ((hb - axle_y) / self.axle_offset_m.max(1.5)).atan().clamp(-0.35, 0.35);

        if let Some(s) = spec {
            let (occ, frac) = Self::compute_mirror_occlusion(s, true);
            self.rear_mirror_occluded = occ;
            self.mirror_occlusion_fraction = frac;
        }
    }
}

/// Validates and toggles Deploy / Pack Camp (`K`) across all 5 `vehicle-descriptor/v1` rigs.
pub fn toggle_camp_deploy_state(
    desc: &VehicleDescriptor,
    currently_deployed: bool,
    desired: Option<bool>,
    speed_kmh: f64,
    trailer_hitched: bool,
) -> Result<bool, &'static str> {
    let target = desired.unwrap_or(!currently_deployed);
    if !target {
        return Ok(false);
    }
    if !desc.living_fitout.supports_camp_deploy {
        return Err("This rig has no deployable camp fit-out");
    }
    if speed_kmh.abs() >= CAMP_DEPLOY_SPEED_LIMIT_KMH {
        return Err("Stop completely (< 1 km/h) before deploying camp");
    }
    if desc.trailer.is_some() && trailer_hitched {
        return Err("Unhitch trailer (H) or park level before deploying camper");
    }
    Ok(true)
}
