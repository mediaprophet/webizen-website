//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

/// Canonical default maximum Harding flash rate (`< 3.0 Hz`, duty-of-care headroom at `2.95 Hz`).
pub const DEFAULT_HARDING_MAX_FLASH_HZ: f32 = 2.95;

/// Strict ITU-R BT.1702 ceiling (Hz).
pub const ITU_BT1702_HARDING_CEILING_HZ: f32 = 3.0;

/// Minimum opposing relative-luminance transition (`|ΔY| >= 0.10`) counted as a flash edge.
pub const HARDING_MIN_LUMA_DELTA: f32 = 0.10;

/// Darker-frame relative luminance ceiling (`Y_dark <= 0.80`) under ITU-R BT.1702.
pub const HARDING_DARKER_LUMA_CEILING: f32 = 0.80;

/// Minimum saturated-red transition delta (`|Δ(R - max(G, B))| >= 0.20`) under ITU-R BT.1702.
pub const HARDING_MIN_RED_DELTA: f32 = 0.20;

/// Maximum safe single-step relative luminance slew when damping an active flash (`< 0.10`).
pub const HARDING_DAMPED_MAX_LUMA_STEP: f32 = 0.085;

/// Linear RGB primary space used when converting RGB frames into ITU-R BT.1702 relative luminance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ColorPrimaries {
    /// ITU-R BT.709 / linear sRGB primaries (`Y = 0.2126729 R + 0.7151522 G + 0.0721750 B`).
    #[default]
    Bt709,
    /// ITU-R BT.2020 wide-gamut primaries (`Y = 0.2627002 R + 0.6779981 G + 0.0593017 B`).
    Bt2020,
}

impl ColorPrimaries {
    /// Compute linear relative luminance `Y` from finite, non-negative linear RGB.
    #[must_use]
    pub fn relative_luminance(self, linear_rgb: [f32; 3]) -> f32 {
        let r = sanitize_nonneg(linear_rgb[0]);
        let g = sanitize_nonneg(linear_rgb[1]);
        let b = sanitize_nonneg(linear_rgb[2]);
        let y_lin = match self {
            Self::Bt709 => 0.212_672_9 * r + 0.715_152_2 * g + 0.072_175_0 * b,
            Self::Bt2020 => 0.262_700_2 * r + 0.677_998_1 * g + 0.059_301_7 * b,
        };
        // Identity on SDR [0, 1]; smoothly compressed into [0, 1] above reference white.
        if y_lin <= 1.0 {
            y_lin
        } else {
            let excess = y_lin - 1.0;
            1.0 - (0.001 / (1.0 + excess))
        }
    }
}

#[inline]
pub(super) fn sanitize_nonneg(v: f32) -> f32 {
    if v.is_finite() {
        v.max(0.0)
    } else {
        0.0
    }
}

#[inline]
pub(super) fn compute_saturated_red_metrics(linear_rgb: [f32; 3]) -> (f32, bool) {
    let r = sanitize_nonneg(linear_rgb[0]).min(1.0);
    let g = sanitize_nonneg(linear_rgb[1]).min(1.0);
    let b = sanitize_nonneg(linear_rgb[2]).min(1.0);
    let red_excess = r - g.max(b);
    let sum = (r + g + b).max(1.0e-5);
    let is_saturated_red = r >= HARDING_MIN_RED_DELTA && (r / sum) >= 0.80;
    (red_excess, is_saturated_red)
}

/// Real-time decision produced by [`super::HardingFlashGuard`] for an incoming frame.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HardingFrameDecision {
    pub requested_luminance: f32,
    pub emitted_luminance: f32,
    /// Multiplicative luminance damping scale factor strictly in `(0.0, 1.0]`.
    pub clamp_scale: f32,
    /// Temporal blend weight toward incoming frame (`1.0` = full incoming, `< 1.0` = slewed toward prev).
    pub temporal_blend: f32,
    /// Current 1.0-second rolling flash rate (Hz) after evaluating this frame.
    pub observed_flash_hz: f32,
    /// Projected 1.0-second flash rate (Hz) if the incoming transition were emitted unclamped.
    pub projected_flash_hz: f32,
    /// Number of active opposing transitions in the rolling 1.0-second window.
    pub transitions_in_window: u32,
    /// `true` when this frame was smoothly damped to uphold `< max_flash_hz`.
    pub clamped: bool,
    pub luma_flash_clamped: bool,
    pub red_flash_clamped: bool,
    pub red_delta: f32,
    /// Target damped saturated-red excess (`R - max(G, B)`) after regulation.
    #[serde(default)]
    pub emitted_red_excess: f32,
    /// Color primary space used when evaluating luminance.
    #[serde(default)]
    pub primaries: ColorPrimaries,
}

impl HardingFrameDecision {
    /// Apply the guard decision to a frame's linear RGB pixel or mean color, optionally
    /// blending with the previous frame when available for bidirectional bright<->dark slewing.
    #[must_use]
    pub fn apply_to_rgb(&self, curr_rgb: [f32; 3], prev_rgb: Option<[f32; 3]>) -> [f32; 3] {
        let c = [
            sanitize_nonneg(curr_rgb[0]),
            sanitize_nonneg(curr_rgb[1]),
            sanitize_nonneg(curr_rgb[2]),
        ];
        if !self.clamped {
            return c;
        }
        if let Some(prev) = prev_rgb {
            let p = [
                sanitize_nonneg(prev[0]),
                sanitize_nonneg(prev[1]),
                sanitize_nonneg(prev[2]),
            ];
            let t = self.temporal_blend.clamp(0.0, 1.0);
            return [
                p[0] + (c[0] - p[0]) * t,
                p[1] + (c[1] - p[1]) * t,
                p[2] + (c[2] - p[2]) * t,
            ];
        }

        let mut out = c;

        // 1. Luminance regulation without `prev_rgb`:
        //    - Falling flash (`dy < 0.0`, i.e. `emitted_luminance > requested_luminance`):
        //      slew dark `curr_rgb` UPWARD toward `emitted_luminance` (NEVER multiply dark pixels by `< 1.0`).
        //    - Rising flash (`emitted_luminance <= requested_luminance`):
        //      damp bright pixels cleanly down toward `emitted_luminance`.
        if self.luma_flash_clamped {
            let target_y = self.emitted_luminance.clamp(0.0, 1.0);
            let curr_y = self.primaries.relative_luminance(out);
            if self.emitted_luminance > self.requested_luminance {
                if curr_y < target_y {
                    let alpha = ((target_y - curr_y) / (1.0 - curr_y).max(1.0e-5)).clamp(0.0, 1.0);
                    out = [
                        out[0] + (1.0 - out[0]).max(0.0) * alpha,
                        out[1] + (1.0 - out[1]).max(0.0) * alpha,
                        out[2] + (1.0 - out[2]).max(0.0) * alpha,
                    ];
                }
            } else {
                let s = if self.requested_luminance < 0.99 && curr_y > target_y && curr_y > 1.0e-5 {
                    (target_y / curr_y).clamp(0.01, 1.0)
                } else {
                    self.clamp_scale.clamp(0.01, 1.0)
                };
                out = [out[0] * s, out[1] * s, out[2] * s];
            }
        }

        // 2. Saturated-red excess (`R - max(G, B)`) regulation when `red_flash_clamped` is true.
        if self.red_flash_clamped {
            let gb_max = out[1].max(out[2]);
            let curr_red_excess = out[0] - gb_max;
            let target_red_excess = self.emitted_red_excess.clamp(-1.0, 1.0);
            if curr_red_excess > target_red_excess {
                let y = self.primaries.relative_luminance(out).clamp(0.0, 1.0);
                if target_red_excess >= 0.0 && curr_red_excess > 1.0e-5 {
                    let t = (1.0 - (target_red_excess / curr_red_excess)).clamp(0.0, 1.0);
                    out = [
                        out[0] + (y - out[0]) * t,
                        out[1] + (y - out[1]) * t,
                        out[2] + (y - out[2]) * t,
                    ];
                } else {
                    let neutral = [y, y, y];
                    let max_gb = neutral[1].max(neutral[2]);
                    if target_red_excess >= -max_gb {
                        let desired_r = (max_gb + target_red_excess).max(0.0);
                        out = [desired_r, neutral[1], neutral[2]];
                    } else {
                        let boosted_gb = (-target_red_excess).clamp(0.0, 1.0);
                        out = [0.0, boosted_gb.max(neutral[1]), boosted_gb.max(neutral[2])];
                    }
                }
            } else if curr_red_excess < target_red_excess {
                let desired_r = gb_max + target_red_excess;
                if desired_r <= 1.0 {
                    out[0] = desired_r.clamp(0.0, 1.0);
                } else {
                    out[0] = 1.0;
                    let cap_gb = (1.0 - target_red_excess).clamp(0.0, 1.0);
                    out[1] = out[1].min(cap_gb);
                    out[2] = out[2].min(cap_gb);
                }
            }
        }

        out
    }
}
