//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::harding_channel::{GuardThresholds, HardingChannelState};
use super::harding_decision::{
    compute_saturated_red_metrics, sanitize_nonneg, ColorPrimaries, HardingFrameDecision,
    DEFAULT_HARDING_MAX_FLASH_HZ, HARDING_DARKER_LUMA_CEILING, HARDING_DAMPED_MAX_LUMA_STEP,
    HARDING_MIN_LUMA_DELTA, HARDING_MIN_RED_DELTA,
};

/// Real-time `OUT-05` ITU-R BT.1702 Harding (`< 3.0 Hz`) luminance & saturated-red flash guard.
///
/// Maintains rolling `1.0`-second windows of opposing relative-luminance transitions
/// (`|ΔY| >= 0.10` with darker frame `<= 0.80`) and saturated-red transitions (`R - max(G, B)`)
/// across BOTH global frame mean and a `2x2` viewport quadrant grid (`25%` ITU-R BT.1702 hazard
/// area threshold per quadrant).
#[derive(Clone, Debug)]
pub struct HardingFlashGuard {
    pub max_flash_hz: f32,
    pub luma_delta_threshold: f32,
    pub darker_luma_ceiling: f32,
    pub red_delta_threshold: f32,
    pub damped_max_luma_step: f32,
    last_time_sec: f64,
    pub(super) global: HardingChannelState,
    quadrants: [HardingChannelState; 4],
    pub total_frames: u64,
    pub clamped_frames: u64,
}

impl Default for HardingFlashGuard {
    fn default() -> Self {
        Self::new(DEFAULT_HARDING_MAX_FLASH_HZ)
    }
}

impl HardingFlashGuard {
    /// Construct a guard enforcing `< max_flash_hz` (clamped safely to `[0.5, 2.99]`).
    #[must_use]
    pub fn new(max_flash_hz: f32) -> Self {
        let safe_hz = if max_flash_hz.is_finite() {
            max_flash_hz.clamp(0.5, 2.99)
        } else {
            DEFAULT_HARDING_MAX_FLASH_HZ
        };
        Self {
            max_flash_hz: safe_hz,
            luma_delta_threshold: HARDING_MIN_LUMA_DELTA,
            darker_luma_ceiling: HARDING_DARKER_LUMA_CEILING,
            red_delta_threshold: HARDING_MIN_RED_DELTA,
            damped_max_luma_step: HARDING_DAMPED_MAX_LUMA_STEP,
            last_time_sec: 0.0,
            global: HardingChannelState::default(),
            quadrants: [
                HardingChannelState::default(),
                HardingChannelState::default(),
                HardingChannelState::default(),
                HardingChannelState::default(),
            ],
            total_frames: 0,
            clamped_frames: 0,
        }
    }

    /// Reset all rolling transition history and anchors (global and all `2x2` quadrants).
    pub fn reset(&mut self) {
        self.last_time_sec = 0.0;
        self.global.reset();
        for q in &mut self.quadrants {
            q.reset();
        }
        self.total_frames = 0;
        self.clamped_frames = 0;
    }

    fn thresholds(&self) -> GuardThresholds {
        GuardThresholds {
            max_flash_hz: self.max_flash_hz,
            luma_delta_threshold: self.luma_delta_threshold,
            darker_luma_ceiling: self.darker_luma_ceiling,
            red_delta_threshold: self.red_delta_threshold,
            damped_max_luma_step: self.damped_max_luma_step,
        }
    }

    fn advance_timestamp(&mut self, timestamp_sec: f64) -> f64 {
        let now_sec = if timestamp_sec.is_finite() && timestamp_sec >= 0.0 {
            if self.global.initialized && timestamp_sec < self.last_time_sec {
                self.last_time_sec
            } else {
                timestamp_sec
            }
        } else {
            self.last_time_sec
        };
        self.last_time_sec = now_sec;
        self.total_frames = self.total_frames.saturating_add(1);
        now_sec
    }

    /// Evaluate a frame using relative luminance `Y` in `[0.0, 1.0]` (no saturated-red channel).
    pub fn evaluate_luminance(
        &mut self,
        timestamp_sec: f64,
        relative_luminance: f32,
    ) -> HardingFrameDecision {
        let y = sanitize_nonneg(relative_luminance).min(1.0);
        let now_sec = self.advance_timestamp(timestamp_sec);
        let params = self.thresholds();
        let dec = self
            .global
            .evaluate(now_sec, y, 0.0, false, params, ColorPrimaries::Bt709);
        for q in &mut self.quadrants {
            let _ = q.evaluate(now_sec, y, 0.0, false, params, ColorPrimaries::Bt709);
        }
        if dec.clamped {
            self.clamped_frames = self.clamped_frames.saturating_add(1);
        }
        dec
    }

    /// Evaluate a frame from its linear RGB color and primary space (`BT.709` or `BT.2020`).
    pub fn evaluate_rgb(
        &mut self,
        timestamp_sec: f64,
        linear_rgb: [f32; 3],
        primaries: ColorPrimaries,
    ) -> HardingFrameDecision {
        let y = primaries.relative_luminance(linear_rgb);
        let (red_excess, is_sat_red) = compute_saturated_red_metrics(linear_rgb);
        let now_sec = self.advance_timestamp(timestamp_sec);
        let params = self.thresholds();
        let dec = self
            .global
            .evaluate(now_sec, y, red_excess, is_sat_red, params, primaries);
        for q in &mut self.quadrants {
            let _ = q.evaluate(now_sec, y, red_excess, is_sat_red, params, primaries);
        }
        if dec.clamped {
            self.clamped_frames = self.clamped_frames.saturating_add(1);
        }
        dec
    }

    /// Evaluate a full RGBA frame buffer across global mean AND a `2x2` quadrant grid
    /// (each quadrant covers `25%` of the viewport — the ITU-R BT.1702 hazard area threshold).
    pub fn evaluate_rgba_frame(
        &mut self,
        timestamp_sec: f64,
        pixels_rgba: &[[f32; 4]],
        primaries: ColorPrimaries,
    ) -> HardingFrameDecision {
        if pixels_rgba.is_empty() {
            return self.evaluate_luminance(timestamp_sec, 0.0);
        }
        if let Some((w, h)) = infer_framebuffer_dims(pixels_rgba.len()) {
            return self.evaluate_rgba_frame_grid(
                timestamp_sec,
                w as u32,
                h as u32,
                pixels_rgba,
                primaries,
            );
        }
        self.evaluate_rgba_frame_grid(
            timestamp_sec,
            pixels_rgba.len() as u32,
            1,
            pixels_rgba,
            primaries,
        )
    }

    /// Evaluate a `width x height` RGBA framebuffer across global mean AND a `2x2` spatial
    /// quadrant grid (`(0,0)`, `(1,0)`, `(0,1)`, `(1,1)`), returning the worst-case hazard decision.
    pub fn evaluate_rgba_frame_grid(
        &mut self,
        timestamp_sec: f64,
        width: u32,
        height: u32,
        pixels_rgba: &[[f32; 4]],
        primaries: ColorPrimaries,
    ) -> HardingFrameDecision {
        if pixels_rgba.is_empty() {
            return self.evaluate_luminance(timestamp_sec, 0.0);
        }
        let n = pixels_rgba.len();
        if n < 4 {
            let mut sum_rgb = [0.0f64; 3];
            let mut valid_count = 0u64;
            for px in pixels_rgba {
                if px[0].is_finite() && px[1].is_finite() && px[2].is_finite() {
                    sum_rgb[0] += f64::from(px[0].max(0.0));
                    sum_rgb[1] += f64::from(px[1].max(0.0));
                    sum_rgb[2] += f64::from(px[2].max(0.0));
                    valid_count += 1;
                }
            }
            let mean_rgb = if valid_count > 0 {
                let inv = 1.0 / (valid_count as f64);
                [
                    (sum_rgb[0] * inv) as f32,
                    (sum_rgb[1] * inv) as f32,
                    (sum_rgb[2] * inv) as f32,
                ]
            } else {
                [0.0, 0.0, 0.0]
            };
            return self.evaluate_rgb(timestamp_sec, mean_rgb, primaries);
        }

        let mut global_sum = [0.0f64; 3];
        let mut global_count = 0u64;
        let mut quad_sums = [[0.0f64; 3]; 4];
        let mut quad_counts = [0u64; 4];

        let w = width as usize;
        let h = height as usize;
        let use_2d = w >= 2 && h >= 2 && w.saturating_mul(h) <= n;

        for (idx, px) in pixels_rgba.iter().enumerate() {
            if !(px[0].is_finite() && px[1].is_finite() && px[2].is_finite()) {
                continue;
            }
            let r = f64::from(px[0].max(0.0));
            let g = f64::from(px[1].max(0.0));
            let b = f64::from(px[2].max(0.0));
            global_sum[0] += r;
            global_sum[1] += g;
            global_sum[2] += b;
            global_count += 1;

            let q_idx = if use_2d {
                let x = idx % w;
                let y = (idx / w).min(h - 1);
                let qx = (x * 2) / w;
                let qy = (y * 2) / h;
                (qy.min(1) * 2) + qx.min(1)
            } else {
                ((idx * 4) / n).min(3)
            };
            quad_sums[q_idx][0] += r;
            quad_sums[q_idx][1] += g;
            quad_sums[q_idx][2] += b;
            quad_counts[q_idx] += 1;
        }

        let global_rgb = if global_count > 0 {
            let inv = 1.0 / (global_count as f64);
            [
                (global_sum[0] * inv) as f32,
                (global_sum[1] * inv) as f32,
                (global_sum[2] * inv) as f32,
            ]
        } else {
            [0.0, 0.0, 0.0]
        };

        let now_sec = self.advance_timestamp(timestamp_sec);
        let params = self.thresholds();

        let global_y = primaries.relative_luminance(global_rgb);
        let (global_red_excess, global_sat_red) = compute_saturated_red_metrics(global_rgb);
        let global_dec = self.global.evaluate(
            now_sec,
            global_y,
            global_red_excess,
            global_sat_red,
            params,
            primaries,
        );

        let mut quad_decs = [global_dec; 4];
        for qi in 0..4 {
            let q_rgb = if quad_counts[qi] > 0 {
                let inv = 1.0 / (quad_counts[qi] as f64);
                [
                    (quad_sums[qi][0] * inv) as f32,
                    (quad_sums[qi][1] * inv) as f32,
                    (quad_sums[qi][2] * inv) as f32,
                ]
            } else {
                global_rgb
            };
            let q_y = primaries.relative_luminance(q_rgb);
            let (q_red_excess, q_sat_red) = compute_saturated_red_metrics(q_rgb);
            quad_decs[qi] = self.quadrants[qi].evaluate(
                now_sec,
                q_y,
                q_red_excess,
                q_sat_red,
                params,
                primaries,
            );
        }

        let mut luma_flash_clamped = global_dec.luma_flash_clamped;
        let mut red_flash_clamped = global_dec.red_flash_clamped;
        let mut observed_flash_hz = global_dec.observed_flash_hz;
        let mut projected_flash_hz = global_dec.projected_flash_hz;
        let mut transitions_in_window = global_dec.transitions_in_window;
        let mut red_delta = global_dec.red_delta;
        let mut min_clamp_scale = global_dec.clamp_scale;
        let mut min_temporal_blend = global_dec.temporal_blend;
        let mut driver = global_dec;
        let mut driver_score = if global_dec.clamped {
            1.0 - global_dec.clamp_scale + global_dec.red_delta * 0.1
        } else {
            -1.0
        };

        for qd in quad_decs {
            luma_flash_clamped |= qd.luma_flash_clamped;
            red_flash_clamped |= qd.red_flash_clamped;
            observed_flash_hz = observed_flash_hz.max(qd.observed_flash_hz);
            projected_flash_hz = projected_flash_hz.max(qd.projected_flash_hz);
            transitions_in_window = transitions_in_window.max(qd.transitions_in_window);
            red_delta = red_delta.max(qd.red_delta);
            if qd.clamped {
                min_clamp_scale = min_clamp_scale.min(qd.clamp_scale);
                min_temporal_blend = min_temporal_blend.min(qd.temporal_blend);
                let score = 1.0 - qd.clamp_scale + qd.red_delta * 0.1;
                if score > driver_score {
                    driver = qd;
                    driver_score = score;
                }
            }
        }

        let clamped = luma_flash_clamped || red_flash_clamped;
        if clamped {
            self.clamped_frames = self.clamped_frames.saturating_add(1);
        }

        HardingFrameDecision {
            requested_luminance: driver.requested_luminance,
            emitted_luminance: driver.emitted_luminance,
            clamp_scale: if clamped {
                min_clamp_scale.clamp(0.01, 0.999)
            } else {
                1.0
            },
            temporal_blend: if clamped {
                min_temporal_blend.clamp(0.02, 0.999)
            } else {
                1.0
            },
            observed_flash_hz,
            projected_flash_hz,
            transitions_in_window,
            clamped,
            luma_flash_clamped,
            red_flash_clamped,
            red_delta,
            emitted_red_excess: driver.emitted_red_excess,
            primaries,
        }
    }
}

fn infer_framebuffer_dims(len: usize) -> Option<(usize, usize)> {
    if len < 4 {
        return None;
    }
    let mut h = (len as f64).sqrt().floor() as usize;
    while h >= 2 {
        if len % h == 0 {
            let w = len / h;
            if w >= 2 {
                return Some((w, h));
            }
        }
        h -= 1;
    }
    None
}
