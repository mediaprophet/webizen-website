//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Photosensitive luminance envelope (`<= 3.0 Hz`) and acoustic SPL limiter (`<= -6.0 dBFS`).

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use super::{
    MAX_ACOUSTIC_PEAK_DBFS, MAX_PHOTOSENSITIVE_FLASH_HZ, NARRATOR_AMBIENT_DUCK_DB,
    SAFE_EXIT_AUDIO_FADE_MS,
};

/// Result of passing a frame's luminance through `PhotosensitiveEnvelope`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LuminanceFrameOutcome {
    pub requested_luminance: f32,
    pub emitted_luminance: f32,
    pub observed_flash_hz: f32,
    pub clamped_to_soft_glow: bool,
}

/// Temporal luminance-delta clamp enforcing `<= 3.0 Hz` general flash rate.
///
/// Rapid high-contrast strobes exceeding `max_flash_hz` within a rolling 1,000 ms
/// window are gracefully clamped to a bounded soft-glow slew (`soft_glow_max_delta`).
#[derive(Clone, Debug)]
pub struct PhotosensitiveEnvelope {
    pub max_flash_hz: f32,
    pub flash_delta_threshold: f32,
    pub soft_glow_max_delta: f32,
    last_luminance: f32,
    initialized: bool,
    transition_timestamps_ms: VecDeque<u64>,
    pub clamped_frames: u64,
}

impl Default for PhotosensitiveEnvelope {
    fn default() -> Self {
        Self {
            max_flash_hz: MAX_PHOTOSENSITIVE_FLASH_HZ,
            flash_delta_threshold: 0.10,
            soft_glow_max_delta: 0.04,
            last_luminance: 0.0,
            initialized: false,
            transition_timestamps_ms: VecDeque::new(),
            clamped_frames: 0,
        }
    }
}

impl PhotosensitiveEnvelope {
    pub fn new(max_flash_hz: f32) -> Self {
        Self {
            max_flash_hz: max_flash_hz.max(0.5),
            ..Self::default()
        }
    }

    /// Evaluate and clamp a frame's requested relative luminance `[0.0, 1.0]`.
    pub fn evaluate_frame(
        &mut self,
        now_ms: u64,
        requested_luminance: f32,
    ) -> LuminanceFrameOutcome {
        let target = requested_luminance.clamp(0.0, 1.0);
        let window_start = now_ms.saturating_sub(1000);
        while let Some(&front) = self.transition_timestamps_ms.front() {
            if front <= window_start {
                self.transition_timestamps_ms.pop_front();
            } else {
                break;
            }
        }

        if !self.initialized {
            self.initialized = true;
            self.last_luminance = target;
            return LuminanceFrameOutcome {
                requested_luminance: target,
                emitted_luminance: target,
                observed_flash_hz: 0.0,
                clamped_to_soft_glow: false,
            };
        }

        let delta = target - self.last_luminance;
        // One full flash cycle consists of two opposing transitions (up + down).
        let max_transitions_per_sec = (self.max_flash_hz * 2.0).floor().max(1.0) as usize;

        if delta.abs() >= self.flash_delta_threshold {
            if self.transition_timestamps_ms.len() >= max_transitions_per_sec {
                // Clamp strobe to a smooth soft-glow slew below the flash threshold.
                let step = delta.clamp(-self.soft_glow_max_delta, self.soft_glow_max_delta);
                let emitted = (self.last_luminance + step).clamp(0.0, 1.0);
                self.last_luminance = emitted;
                self.clamped_frames += 1;
                let observed_flash_hz = self.transition_timestamps_ms.len() as f32 / 2.0;
                return LuminanceFrameOutcome {
                    requested_luminance: target,
                    emitted_luminance: emitted,
                    observed_flash_hz,
                    clamped_to_soft_glow: true,
                };
            }
            self.transition_timestamps_ms.push_back(now_ms);
        }

        self.last_luminance = target;
        let observed_flash_hz = self.transition_timestamps_ms.len() as f32 / 2.0;
        LuminanceFrameOutcome {
            requested_luminance: target,
            emitted_luminance: target,
            observed_flash_hz,
            clamped_to_soft_glow: false,
        }
    }
}

/// Output levels after applying `AcousticSplLimiter`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AcousticMixOutput {
    pub ambient_dbfs: f32,
    pub narrator_dbfs: Option<f32>,
    pub effective_peak_dbfs: f32,
    pub narrator_ducked_ambient: bool,
    pub spl_capped: bool,
    pub fade_gain_linear: f32,
}

/// Acoustic SPL limiter enforcing `AcousticSPLCap` (`max_peak_dbfs = -6.0`),
/// narrator-over-ambient ducking (`-12.0 dB`), and a `400 ms` linear fade-to-silence
/// ramp on `SafeExit`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AcousticSplLimiter {
    pub max_peak_dbfs: f32,
    pub narrator_duck_db: f32,
    pub safe_exit_fade_ms: u64,
    fade_start_ms: Option<u64>,
    pub capped_frames: u64,
}

impl Default for AcousticSplLimiter {
    fn default() -> Self {
        Self {
            max_peak_dbfs: MAX_ACOUSTIC_PEAK_DBFS,
            narrator_duck_db: NARRATOR_AMBIENT_DUCK_DB,
            safe_exit_fade_ms: SAFE_EXIT_AUDIO_FADE_MS,
            fade_start_ms: None,
            capped_frames: 0,
        }
    }
}

impl AcousticSplLimiter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Start the `400 ms` linear fade-to-silence ramp triggered by `SafeExit`.
    pub fn begin_safe_exit_fade(&mut self, now_ms: u64) {
        self.fade_start_ms = Some(now_ms);
    }

    /// Clear an active `SafeExit` fade ramp after returning to normal operation.
    pub fn clear_safe_exit_fade(&mut self) {
        self.fade_start_ms = None;
    }

    /// Compute the linear fade gain in `[0.0, 1.0]` at timestamp `now_ms`.
    pub fn fade_gain_linear(&self, now_ms: u64) -> f32 {
        match self.fade_start_ms {
            None => 1.0,
            Some(start_ms) => {
                if self.safe_exit_fade_ms == 0 {
                    return 0.0;
                }
                let elapsed = now_ms.saturating_sub(start_ms);
                if elapsed >= self.safe_exit_fade_ms {
                    0.0
                } else {
                    1.0 - (elapsed as f32 / self.safe_exit_fade_ms as f32)
                }
            }
        }
    }

    /// Mix ambient and optional narrator audio levels with SPL capping, narrator ducking,
    /// and any active `SafeExit` linear fade-to-silence ramp.
    pub fn mix_frame(
        &mut self,
        now_ms: u64,
        ambient_dbfs: f32,
        narrator_dbfs: Option<f32>,
    ) -> AcousticMixOutput {
        let mut spl_capped = false;

        let narrator_ducked_ambient = narrator_dbfs.is_some();
        let mut ambient = if narrator_ducked_ambient {
            ambient_dbfs + self.narrator_duck_db
        } else {
            ambient_dbfs
        };

        if ambient > self.max_peak_dbfs {
            ambient = self.max_peak_dbfs;
            spl_capped = true;
        }

        let narrator = narrator_dbfs.map(|n| {
            if n > self.max_peak_dbfs {
                spl_capped = true;
                self.max_peak_dbfs
            } else {
                n
            }
        });

        if spl_capped {
            self.capped_frames += 1;
        }

        let fade_gain = self.fade_gain_linear(now_ms);
        if fade_gain <= 0.0 {
            return AcousticMixOutput {
                ambient_dbfs: f32::NEG_INFINITY,
                narrator_dbfs: narrator.map(|_| f32::NEG_INFINITY),
                effective_peak_dbfs: f32::NEG_INFINITY,
                narrator_ducked_ambient,
                spl_capped,
                fade_gain_linear: 0.0,
            };
        }

        let fade_db = 20.0 * fade_gain.log10();
        let ambient_out = (ambient + fade_db).min(self.max_peak_dbfs);
        let narrator_out = narrator.map(|n| (n + fade_db).min(self.max_peak_dbfs));
        let effective_peak = narrator_out
            .map_or(ambient_out, |n| ambient_out.max(n))
            .min(self.max_peak_dbfs);

        AcousticMixOutput {
            ambient_dbfs: ambient_out,
            narrator_dbfs: narrator_out,
            effective_peak_dbfs: effective_peak,
            narrator_ducked_ambient,
            spl_capped,
            fade_gain_linear: fade_gain,
        }
    }
}
