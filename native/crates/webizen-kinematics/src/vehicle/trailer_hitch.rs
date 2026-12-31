//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Articulated camper-trailer / caravan ball-hitch coupling, jackknife clamp, and 2-wheel terrain pitch/roll.

use super::constants::{
    JACKKNIFE_WARNING_DEG, JAYCO_DRAWBAR_LEN_M, JAYCO_HITCH_PROXIMITY_M, JAYCO_MAX_JACKKNIFE_DEG,
    JAYCO_TRACK_WIDTH_M, JAYCO_WHEEL_RADIUS_M,
};
use super::corridor::{forward_xz, right_xz, wrap_angle};
use super::VehicleRig;

/// 1980s Vintage Fold-Out Wind-Up Camper Trailer kinematic & terrain-conforming state.
#[derive(Clone, Copy, Debug)]
pub struct JaycoTrailer {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub yaw_rate: f64,
    pub pitch_rad: f64,
    pub roll_rad: f64,
    /// Signed articulation angle `wrap(trailer.yaw - car.yaw)` clamped to `±72°`.
    pub hitch_angle_rad: f64,
    pub speed_mps: f64,
    pub wheel_spin_rad: f64,
    pub hitch_attached: bool,
}

impl VehicleRig {
    #[inline]
    pub(super) fn active_drawbar_len_m(&self) -> f64 {
        self.descriptor
            .trailer
            .as_ref()
            .map(|t| t.axle_offset_m)
            .unwrap_or(JAYCO_DRAWBAR_LEN_M)
    }

    #[inline]
    pub(super) fn active_trailer_track_width_m(&self) -> f64 {
        self.descriptor
            .trailer
            .as_ref()
            .map(|t| t.effective_track_width_m())
            .unwrap_or(JAYCO_TRACK_WIDTH_M)
    }

    #[inline]
    pub(super) fn active_max_jackknife_deg(&self) -> f64 {
        self.descriptor
            .trailer
            .as_ref()
            .map(|t| t.max_articulation_deg)
            .unwrap_or(JAYCO_MAX_JACKKNIFE_DEG)
    }

    /// Rear bumper ball-hitch world position `(hx, hz)`.
    pub fn hitch_ball_world_xz(&self) -> (f64, f64) {
        let (fx, fz) = forward_xz(self.yaw);
        let hitch_z = self.descriptor.tow_vehicle.effective_hitch_offset_z_m();
        (self.x + fx * hitch_z, self.z + fz * hitch_z)
    }

    /// Distance in metres between the rear hitch ball and the trailer drawbar tongue tip.
    pub fn hitch_distance_m(&self) -> f64 {
        let (hx, hz) = self.hitch_ball_world_xz();
        let (tfx, tfz) = forward_xz(self.trailer.yaw);
        let drawbar = self.active_drawbar_len_m();
        let tongue_x = self.trailer.x + tfx * drawbar;
        let tongue_z = self.trailer.z + tfz * drawbar;
        ((hx - tongue_x).powi(2) + (hz - tongue_z).powi(2)).sqrt()
    }

    /// Toggle camper-trailer / caravan hitch attachment. Attaches cleanly if the rig has a
    /// trailer and the tongue is within `JAYCO_HITCH_PROXIMITY_M` (8 m) of the rear ball hitch.
    pub fn toggle_hitch(&mut self) -> bool {
        if !self.trailer_present {
            self.trailer.hitch_attached = false;
            return false;
        }
        if self.trailer.hitch_attached {
            self.trailer.hitch_attached = false;
            self.trailer.yaw_rate = 0.0;
            false
        } else if self.hitch_distance_m() <= JAYCO_HITCH_PROXIMITY_M {
            self.attach_trailer_now();
            true
        } else {
            false
        }
    }

    /// Explicitly attach or detach the trailer (snapping tongue onto ball if attaching).
    pub fn set_hitch_attached(&mut self, attached: bool) -> bool {
        if !self.trailer_present {
            self.trailer.hitch_attached = false;
            return false;
        }
        if attached {
            // Require the wind-up camper to be packed down before hitching to the Passat tow-ball.
            if self.camp_deployed {
                self.camp_deployed = false;
                self.last_drive_block_reason =
                    Some("Packing Vintage Fold-Out camper (retracting beds, winding roof down) before hitching.");
                self.trailer.hitch_attached = false;
                return false;
            }
            self.attach_trailer_now();
        } else {
            self.trailer.hitch_attached = false;
            self.trailer.yaw_rate = 0.0;
        }
        self.trailer.hitch_attached
    }

    pub(super) fn attach_trailer_now(&mut self) {
        if !self.trailer_present {
            self.trailer.hitch_attached = false;
            return;
        }
        let (hx, hz) = self.hitch_ball_world_xz();
        let max_rad = self.active_max_jackknife_deg().to_radians();
        let rel = wrap_angle(self.trailer.yaw - self.yaw).clamp(-max_rad, max_rad);
        self.trailer.yaw = wrap_angle(self.yaw + rel);
        self.trailer.hitch_angle_rad = rel;
        let (tfx, tfz) = forward_xz(self.trailer.yaw);
        let drawbar = self.active_drawbar_len_m();
        self.trailer.x = hx - tfx * drawbar;
        self.trailer.z = hz - tfz * drawbar;
        self.trailer.hitch_attached = true;
    }

    /// Signed trailer hitch articulation angle in degrees and jackknife warning (`|deg| > 55.0`).
    pub fn articulation_status(&self) -> (f64, bool) {
        if !self.trailer_present || !self.trailer.hitch_attached {
            return (0.0, false);
        }
        let deg = self.trailer.hitch_angle_rad.to_degrees();
        (deg, deg.abs() > JACKKNIFE_WARNING_DEG)
    }

    /// Whether the towed trailer currently occludes the interior rear-view mirror.
    pub fn rear_mirror_occluded(&self) -> bool {
        self.trailer_present
            && self.trailer.hitch_attached
            && self
                .descriptor
                .trailer
                .as_ref()
                .map(|t| t.occludes_rear_mirror)
                .unwrap_or(false)
    }

    pub(super) fn step_trailer<F>(&mut self, car_v_long: f64, dt: f64, height_at: &F)
    where
        F: Fn(f64, f64) -> f64,
    {
        let drawbar = self.active_drawbar_len_m();
        let max_jackknife_deg = self.active_max_jackknife_deg();
        let hitch_arm = self.descriptor.tow_vehicle.effective_hitch_offset_z_m().abs();

        if self.trailer.hitch_attached {
            let rel_angle = wrap_angle(self.yaw - self.trailer.yaw);
            // Kinematic + dynamic articulated trailer yaw rate:
            // Works seamlessly in forward AND reverse (reverse-steering articulation).
            let trailer_yaw_rate = (car_v_long / drawbar) * rel_angle.sin()
                - (hitch_arm / drawbar) * self.yaw_rate * rel_angle.cos();

            self.trailer.yaw_rate = trailer_yaw_rate;
            let raw_yaw = wrap_angle(self.trailer.yaw + trailer_yaw_rate * dt);

            // Enforce strict jackknife angle clamp relative to tow vehicle heading
            let max_jackknife_rad = max_jackknife_deg.to_radians();
            let clamped_rel =
                wrap_angle(raw_yaw - self.yaw).clamp(-max_jackknife_rad, max_jackknife_rad);
            self.trailer.hitch_angle_rad = clamped_rel;
            self.trailer.yaw = wrap_angle(self.yaw + clamped_rel);

            let (hx, hz) = self.hitch_ball_world_xz();
            let (tfx, tfz) = forward_xz(self.trailer.yaw);
            self.trailer.x = hx - tfx * drawbar;
            self.trailer.z = hz - tfz * drawbar;
            self.trailer.speed_mps = car_v_long * clamped_rel.cos();
            self.trailer.wheel_spin_rad += (self.trailer.speed_mps * dt) / JAYCO_WHEEL_RADIUS_M;
        } else {
            // Decoupled: gently brake to a parked stop where unhitched
            let decel = 6.5 * dt;
            if self.trailer.speed_mps.abs() <= decel {
                self.trailer.speed_mps = 0.0;
            } else {
                self.trailer.speed_mps -= self.trailer.speed_mps.signum() * decel;
                let (tfx, tfz) = forward_xz(self.trailer.yaw);
                self.trailer.x += tfx * self.trailer.speed_mps * dt;
                self.trailer.z += tfz * self.trailer.speed_mps * dt;
                self.trailer.wheel_spin_rad += (self.trailer.speed_mps * dt) / JAYCO_WHEEL_RADIUS_M;
            }
            self.trailer.yaw_rate = 0.0;
            self.trailer.hitch_angle_rad = wrap_angle(self.trailer.yaw - self.yaw);
        }

        self.update_trailer_terrain(height_at);
    }

    /// Sample 2-wheel trailer terrain height + hitch tongue height for realistic roll & pitch.
    pub(super) fn update_trailer_terrain<F>(&mut self, height_at: &F)
    where
        F: Fn(f64, f64) -> f64,
    {
        let (tfx, tfz) = forward_xz(self.trailer.yaw);
        let (trx, trz) = right_xz(self.trailer.yaw);
        let track_w = self.active_trailer_track_width_m();
        let half_tw = track_w * 0.5;
        let drawbar = self.active_drawbar_len_m();

        let h_left = height_at(self.trailer.x - trx * half_tw, self.trailer.z - trz * half_tw);
        let h_right = height_at(self.trailer.x + trx * half_tw, self.trailer.z + trz * half_tw);
        let axle_y = 0.5 * (h_left + h_right);
        self.trailer.y = axle_y + JAYCO_WHEEL_RADIUS_M;

        // Trailer roll > 0 when right wheel is lower than left wheel
        self.trailer.roll_rad = ((h_left - h_right) / track_w).atan().clamp(-0.55, 0.55);

        let tongue_y = if self.trailer.hitch_attached {
            self.y - 0.08
        } else {
            height_at(
                self.trailer.x + tfx * drawbar,
                self.trailer.z + tfz * drawbar,
            ) + 0.34
        };
        self.trailer.pitch_rad = ((tongue_y - self.trailer.y) / drawbar)
            .atan()
            .clamp(-0.55, 0.55);
    }
}
