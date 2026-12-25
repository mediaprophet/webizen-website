//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::collections::VecDeque;

use super::harding_decision::{ColorPrimaries, HardingFrameDecision};

#[derive(Clone, Copy)]
pub(super) struct GuardThresholds {
    pub(super) max_flash_hz: f32,
    pub(super) luma_delta_threshold: f32,
    pub(super) darker_luma_ceiling: f32,
    pub(super) red_delta_threshold: f32,
    pub(super) damped_max_luma_step: f32,
}

#[derive(Clone, Debug, Default)]
pub(super) struct HardingChannelState {
    pub(super) initialized: bool,
    pub(super) anchor_y: f32,
    last_luma_dir: i8,
    luma_window_saturated: bool,
    anchor_red_excess: f32,
    anchor_is_sat_red: bool,
    last_red_dir: i8,
    red_window_saturated: bool,
    luma_transitions_sec: VecDeque<f64>,
    red_transitions_sec: VecDeque<f64>,
}

impl HardingChannelState {
    pub(super) fn reset(&mut self) {
        self.initialized = false;
        self.anchor_y = 0.0;
        self.last_luma_dir = 0;
        self.luma_window_saturated = false;
        self.anchor_red_excess = 0.0;
        self.anchor_is_sat_red = false;
        self.last_red_dir = 0;
        self.red_window_saturated = false;
        self.luma_transitions_sec.clear();
        self.red_transitions_sec.clear();
    }

    fn prune_window(queue: &mut VecDeque<f64>, now_sec: f64) {
        const WINDOW_EPS_SEC: f64 = 1.0e-6;
        let cutoff = now_sec - 1.0 + WINDOW_EPS_SEC;
        while let Some(&front) = queue.front() {
            if front <= cutoff {
                queue.pop_front();
            } else {
                break;
            }
        }
    }

    pub(super) fn evaluate(
        &mut self,
        now_sec: f64,
        curr_y: f32,
        curr_red_excess: f32,
        curr_is_sat_red: bool,
        params: GuardThresholds,
        primaries: ColorPrimaries,
    ) -> HardingFrameDecision {
        Self::prune_window(&mut self.luma_transitions_sec, now_sec);
        Self::prune_window(&mut self.red_transitions_sec, now_sec);

        if !self.initialized {
            self.initialized = true;
            self.anchor_y = curr_y;
            self.anchor_red_excess = curr_red_excess;
            self.anchor_is_sat_red = curr_is_sat_red;
            return HardingFrameDecision {
                requested_luminance: curr_y,
                emitted_luminance: curr_y,
                clamp_scale: 1.0,
                temporal_blend: 1.0,
                observed_flash_hz: 0.0,
                projected_flash_hz: 0.0,
                transitions_in_window: 0,
                clamped: false,
                luma_flash_clamped: false,
                red_flash_clamped: false,
                red_delta: 0.0,
                emitted_red_excess: curr_red_excess,
                primaries,
            };
        }

        // 1. Luminance transition evaluation (|ΔY| >= 0.10, darker <= 0.80)
        let dy = curr_y - self.anchor_y;
        let darker = curr_y.min(self.anchor_y);
        let luma_significant =
            dy.abs() >= params.luma_delta_threshold && darker <= params.darker_luma_ceiling;
        let luma_dir: i8 = if dy >= 0.0 { 1 } else { -1 };
        let luma_opposing = luma_significant && luma_dir != self.last_luma_dir;
        let luma_window_at_cap =
            (self.luma_transitions_sec.len() as f32 + 1.0) * 0.5 >= params.max_flash_hz;
        if !luma_window_at_cap {
            self.luma_window_saturated = false;
        }
        let projected_luma_hz = if luma_opposing {
            (self.luma_transitions_sec.len() as f32 + 1.0) * 0.5
        } else {
            self.luma_transitions_sec.len() as f32 * 0.5
        };

        let mut luma_flash_clamped = false;
        let mut luma_scale = 1.0f32;
        let mut luma_blend = 1.0f32;
        let mut emitted_y = curr_y;

        if luma_significant && (luma_opposing || (self.luma_window_saturated && luma_window_at_cap)) {
            if projected_luma_hz >= params.max_flash_hz
                || (self.luma_window_saturated && luma_window_at_cap)
            {
                luma_flash_clamped = true;
                self.luma_window_saturated = true;
                let max_step = params
                    .damped_max_luma_step
                    .clamp(0.01, (params.luma_delta_threshold - 0.005).max(0.01));
                luma_blend = (max_step / dy.abs().max(max_step)).clamp(0.02, 1.0);
                if dy > 0.0 {
                    let target_y = (self.anchor_y + max_step).min(curr_y).clamp(0.0, 1.0);
                    emitted_y = target_y;
                    luma_scale = (target_y / curr_y.max(1.0e-5)).clamp(0.01, 0.999);
                } else {
                    emitted_y = (self.anchor_y - max_step).max(curr_y).clamp(0.0, 1.0);
                    luma_scale = (max_step / dy.abs().max(max_step)).clamp(0.05, 0.95);
                }
                // Advance anchor to the damped emitted luminance so future deltas track real output.
                self.anchor_y = emitted_y;
            } else {
                self.luma_transitions_sec.push_back(now_sec);
                self.last_luma_dir = luma_dir;
                self.anchor_y = curr_y;
            }
        } else if luma_significant {
            // Same-direction monotonic shift (e.g. steady fade in/out): advance anchor without counting flash.
            self.anchor_y = curr_y;
        } else if self.luma_window_saturated && luma_window_at_cap {
            // Sub-threshold step emitted during an active clamped burst: keep anchor aligned to emitted output.
            self.anchor_y = curr_y;
        }

        // 2. Saturated-red transition evaluation (|Δ(R - max(G, B))| >= 0.20 with saturated red)
        let red_delta = curr_red_excess - self.anchor_red_excess;
        let red_significant = (curr_is_sat_red || self.anchor_is_sat_red)
            && red_delta.abs() >= params.red_delta_threshold;
        let red_dir: i8 = if red_delta >= 0.0 { 1 } else { -1 };
        let red_opposing = red_significant && red_dir != self.last_red_dir;
        let red_window_at_cap =
            (self.red_transitions_sec.len() as f32 + 1.0) * 0.5 >= params.max_flash_hz;
        if !red_window_at_cap {
            self.red_window_saturated = false;
        }
        let projected_red_hz = if red_opposing {
            (self.red_transitions_sec.len() as f32 + 1.0) * 0.5
        } else {
            self.red_transitions_sec.len() as f32 * 0.5
        };

        let mut red_flash_clamped = false;
        let mut red_scale = 1.0f32;
        let mut red_blend = 1.0f32;
        let mut emitted_red_excess = curr_red_excess;

        if red_significant && (red_opposing || (self.red_window_saturated && red_window_at_cap)) {
            if projected_red_hz >= params.max_flash_hz
                || (self.red_window_saturated && red_window_at_cap)
            {
                red_flash_clamped = true;
                self.red_window_saturated = true;
                let max_red_step = (params.red_delta_threshold * 0.85)
                    .clamp(0.05, (params.red_delta_threshold - 0.005).max(0.05));
                let ratio =
                    (max_red_step / red_delta.abs().max(max_red_step)).clamp(0.05, 0.95);
                red_blend = ratio;
                red_scale = ratio;
                emitted_red_excess = if red_delta > 0.0 {
                    (self.anchor_red_excess + max_red_step)
                        .min(curr_red_excess)
                        .clamp(-1.0, 1.0)
                } else {
                    (self.anchor_red_excess - max_red_step)
                        .max(curr_red_excess)
                        .clamp(-1.0, 1.0)
                };
                // Advance saturated-red anchor to the damped emitted value.
                self.anchor_red_excess = emitted_red_excess;
                self.anchor_is_sat_red =
                    curr_is_sat_red || emitted_red_excess >= params.red_delta_threshold;
            } else {
                self.red_transitions_sec.push_back(now_sec);
                self.last_red_dir = red_dir;
                self.anchor_red_excess = curr_red_excess;
                self.anchor_is_sat_red = curr_is_sat_red;
            }
        } else if red_significant {
            self.anchor_red_excess = curr_red_excess;
            self.anchor_is_sat_red = curr_is_sat_red;
        } else if self.red_window_saturated && red_window_at_cap {
            self.anchor_red_excess = curr_red_excess;
            self.anchor_is_sat_red = curr_is_sat_red;
        }

        let clamped = luma_flash_clamped || red_flash_clamped;
        let transitions_in_window = self
            .luma_transitions_sec
            .len()
            .max(self.red_transitions_sec.len()) as u32;
        let observed_flash_hz = transitions_in_window as f32 * 0.5;
        let projected_flash_hz = projected_luma_hz.max(projected_red_hz);

        let clamp_scale = if clamped {
            luma_scale.min(red_scale).clamp(0.01, 0.999)
        } else {
            1.0
        };
        let temporal_blend = if clamped {
            luma_blend.min(red_blend).clamp(0.02, 0.999)
        } else {
            1.0
        };

        HardingFrameDecision {
            requested_luminance: curr_y,
            emitted_luminance: emitted_y,
            clamp_scale,
            temporal_blend,
            observed_flash_hz,
            projected_flash_hz,
            transitions_in_window,
            clamped,
            luma_flash_clamped,
            red_flash_clamped,
            red_delta: red_delta.abs(),
            emitted_red_excess,
            primaries,
        }
    }
}
