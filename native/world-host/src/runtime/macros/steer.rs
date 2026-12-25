//! Unhitched/hitched steering and proximity checks for `macros::Live`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::live::Live;
use super::types::{macro_terrain_height_at, DEFAULT_HITCH_RADIUS_M, KEY_E, KEY_N, KEY_S, KEY_W};

impl Live {
    /// Integrator/ui: true when the key is consumed as unhitched steer.
    /// Observer path keeps unhitched-only steer; play mode also steers a
    /// hitched travelling party.
    #[cfg(test)]
    pub fn steer_keydown(&mut self, key: &str) -> bool {
        self.steer_keydown_mode(key, false)
    }

    pub fn steer_keydown_mode(&mut self, key: &str, play: bool) -> bool {
        let bit = steer_bit(key);
        if bit == 0 {
            return false;
        }
        self.keys |= bit;
        self.steer_allowed_mode(play)
    }

    #[cfg(test)]
    pub fn steer_keyup(&mut self, key: &str) -> bool {
        self.steer_keyup_mode(key, false)
    }

    pub fn steer_keyup_mode(&mut self, key: &str, play: bool) -> bool {
        let bit = steer_bit(key);
        if bit == 0 {
            return false;
        }
        self.keys &= !bit;
        self.steer_allowed_mode(play)
    }

    /// Accumulate WASD/Arrow travel offset for unhitched groups only.
    #[cfg(test)]
    pub fn tick_steer(&mut self, dt_ms: f32, reduced: bool) -> bool {
        self.tick_steer_mode(dt_ms, reduced, false)
    }

    pub fn tick_steer_mode(&mut self, dt_ms: f32, _reduced: bool, play: bool) -> bool {
        if !self.steer_allowed_mode(play) {
            return false;
        }
        let (dx, dz) = steer_axes(self.keys);
        if dx == 0. && dz == 0. {
            return false;
        }
        let dt_s = (dt_ms / 1000.).max(0.);
        if dt_s == 0. {
            return false;
        }
        let mut len = (dx * dx + dz * dz).sqrt();
        if len < 1e-6 {
            return false;
        }
        len = self.steer_mps * dt_s / len;
        self.sync_parked();
        let mut offset = self.travel_offset();
        offset[0] += dx * len;
        offset[2] += dz * len;
        let world_x = (self.origin[0] + offset[0]) as f64;
        let world_z = (self.origin[2] + offset[2]) as f64;
        let dy = (macro_terrain_height_at(world_x, world_z)
            - macro_terrain_height_at(self.origin[0] as f64, self.origin[2] as f64))
            as f32;
        offset[1] = if dy.is_finite() { dy } else { 0. };
        self.travel_from = offset;
        self.travel_to = offset;
        self.pose_travel = 1.;
        self.clock_travel = 0.;
        self.sync_parked();
        self.dirty = true;
        true
    }

    #[allow(dead_code)]
    pub(super) fn steer_allowed(&self) -> bool {
        self.steer_allowed_mode(false)
    }

    pub(super) fn steer_allowed_mode(&self, play: bool) -> bool {
        if self.pose_travel < 0.9995 {
            return false;
        }
        if play {
            if self.gate_group < self.group_n
                && (self.poses[self.gate_group] - self.goals[self.gate_group]).abs() > 0.0005
            {
                return false;
            }
            return (0..self.group_n).any(|i| self.group_travels(i));
        }
        if !self.unhitch_ready() {
            return false;
        }
        if self.gate_group < self.group_n && self.goals[self.gate_group] > 0.01 {
            return false;
        }
        (0..self.group_n).any(|i| self.groups[i].travels_unhitched)
    }
}

pub(super) fn parked_within_radius(
    gate: Option<[f32; 3]>,
    anchor: Option<[f32; 3]>,
    radius_m: f32,
) -> bool {
    let Some(gate) = gate else {
        return true;
    };
    let Some(anchor) = anchor else {
        return true;
    };
    let radius = if radius_m.is_finite() && radius_m > 0. {
        radius_m
    } else {
        DEFAULT_HITCH_RADIUS_M
    };
    let dx = gate[0] - anchor[0];
    let dz = gate[2] - anchor[2];
    (dx * dx + dz * dz).sqrt() <= radius
}

fn steer_bit(key: &str) -> u8 {
    match key {
        "ArrowUp" | "w" | "W" => KEY_N,
        "ArrowDown" | "s" | "S" => KEY_S,
        "ArrowLeft" | "a" | "A" => KEY_W,
        "ArrowRight" | "d" | "D" => KEY_E,
        _ => 0,
    }
}

fn steer_axes(keys: u8) -> (f32, f32) {
    let mut dx = 0f32;
    let mut dz = 0f32;
    if keys & KEY_E != 0 {
        dx += 1.;
    }
    if keys & KEY_W != 0 {
        dx -= 1.;
    }
    if keys & KEY_S != 0 {
        dz += 1.;
    }
    if keys & KEY_N != 0 {
        dz -= 1.;
    }
    (dx, dz)
}
