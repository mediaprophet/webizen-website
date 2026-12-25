//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;

#[test]
fn harding_flash_guard_passes_1hz_clamps_6hz_strobe_and_recovers_after_1s_calm() {
    // 1. Clean 1.0 Hz modulation (switching every 0.5 s) passes 100% unclamped
    let mut clean = HardingFlashGuard::default();
    for step in 0..=8u32 {
        let t = f64::from(step) * 0.5;
        let luma = if step % 2 == 0 { 0.05 } else { 0.90 };
        let d = clean.evaluate_luminance(t, luma);
        assert!(
            !d.clamped,
            "1.0 Hz modulation at t={t:.2}s must pass unclamped (observed={} Hz)",
            d.observed_flash_hz
        );
        assert!((d.clamp_scale - 1.0).abs() < 1e-6);
        assert!(d.observed_flash_hz <= 1.0 + 1e-5);
    }
    assert_eq!(clean.clamped_frames, 0);

    // 2. 6.0 Hz alternating strobe (0.05 <-> 0.90 every 1/12 s) gets caught & clamped < 3.0 Hz
    let mut guard = HardingFlashGuard::default();
    let mut clamped_hits = 0u32;
    for step in 0..=24u32 {
        let t = f64::from(step) / 12.0;
        let luma = if step % 2 == 0 { 0.05 } else { 0.90 };
        let d = guard.evaluate_luminance(t, luma);
        assert!(
            d.observed_flash_hz < ITU_BT1702_HARDING_CEILING_HZ,
            "observed flash rate {} Hz exceeded 3.0 Hz ceiling",
            d.observed_flash_hz
        );
        assert!(d.clamp_scale > 0.0 && d.clamp_scale <= 1.0);
        if d.clamped {
            clamped_hits += 1;
            assert!(d.clamp_scale < 1.0);
            assert!(d.luma_flash_clamped);
        }
    }
    assert!(clamped_hits >= 4, "6.0 Hz strobe must actively clamp frames");
    assert!(guard.clamped_frames >= 4);

    // 3. After a 1.0 s calm window (steady 0.05 from t=2.1..=3.1), 1.0 Hz recovers cleanly
    for i in 1..=11u32 {
        let t = 2.0 + f64::from(i) * 0.1;
        let _ = guard.evaluate_luminance(t, 0.05);
    }
    for step in 0..=4u32 {
        let t = 3.2 + f64::from(step) * 0.5;
        let luma = if step % 2 == 0 { 0.05 } else { 0.90 };
        let d = guard.evaluate_luminance(t, luma);
        assert!(
            !d.clamped,
            "post-calm 1.0 Hz modulation at t={t:.2}s must recover unclamped (observed={} Hz)",
            d.observed_flash_hz
        );
        assert!((d.clamp_scale - 1.0).abs() < 1e-6);
    }

    // 4. Saturated-red 6.0 Hz isoluminant flash also gets caught and clamped
    let mut red_guard = HardingFlashGuard::default();
    let mut red_clamped = 0u32;
    for step in 0..=18u32 {
        let t = f64::from(step) / 12.0;
        let rgb = if step % 2 == 0 {
            [0.95, 0.02, 0.02]
        } else {
            [0.02, 0.30, 0.02]
        };
        let d = red_guard.evaluate_rgb(t, rgb, ColorPrimaries::Bt709);
        assert!(d.observed_flash_hz < ITU_BT1702_HARDING_CEILING_HZ);
        if d.red_flash_clamped {
            red_clamped += 1;
            assert!(d.clamped);
            assert!(d.clamp_scale > 0.0 && d.clamp_scale < 1.0);
            let out = d.apply_to_rgb(rgb, None);
            let out_excess = out[0] - out[1].max(out[2]);
            assert!(
                (out_excess - d.emitted_red_excess).abs() < 1e-4,
                "apply_to_rgb must clamp saturated-red excess to {} (got {})",
                d.emitted_red_excess,
                out_excess
            );
        }
    }
    assert!(red_clamped > 0, "6.0 Hz saturated-red strobe must be clamped");
}

#[test]
fn harding_flash_guard_catches_localized_25_percent_quadrant_strobe() {
    // 4x4 framebuffer where ONLY top-left 2x2 quadrant (exact 25% viewport area)
    // strobes 0.05 <-> 0.40 at 6 Hz (`ΔY_local = 0.35`, while global mean delta is
    // only `0.25 * 0.35 = 0.0875 < 0.10`, which would evade a global-mean-only guard).
    let mut luma_guard = HardingFlashGuard::default();
    let mut luma_clamped = 0u32;
    for step in 0..=20u32 {
        let t = f64::from(step) / 12.0;
        let q0_val = if step % 2 == 0 { 0.05 } else { 0.40 };
        let mut pixels = vec![[0.05f32, 0.05, 0.05, 1.0]; 16];
        for y in 0..2usize {
            for x in 0..2usize {
                pixels[y * 4 + x] = [q0_val, q0_val, q0_val, 1.0];
            }
        }
        let d = luma_guard.evaluate_rgba_frame(t, &pixels, ColorPrimaries::Bt709);
        assert!(d.observed_flash_hz < ITU_BT1702_HARDING_CEILING_HZ);
        if d.clamped {
            luma_clamped += 1;
            assert!(d.luma_flash_clamped);
            assert!(d.clamp_scale < 1.0);
        }
    }
    assert!(
        luma_clamped >= 4,
        "25%-area quadrant luminance strobe must be caught and clamped (got {luma_clamped})"
    );

    // Localized 25%-area isoluminant saturated-red flash in bottom-right quadrant of an 8x8 frame
    let mut red_guard = HardingFlashGuard::default();
    let mut red_clamped = 0u32;
    for step in 0..=20u32 {
        let t = f64::from(step) / 12.0;
        let q3_rgb = if step % 2 == 0 {
            [0.95f32, 0.02, 0.02, 1.0]
        } else {
            [0.02f32, 0.30, 0.02, 1.0]
        };
        let mut pixels = vec![[0.22f32, 0.22, 0.22, 1.0]; 64];
        for y in 4..8usize {
            for x in 4..8usize {
                pixels[y * 8 + x] = q3_rgb;
            }
        }
        let d = red_guard.evaluate_rgba_frame_grid(t, 8, 8, &pixels, ColorPrimaries::Bt709);
        assert!(d.observed_flash_hz < ITU_BT1702_HARDING_CEILING_HZ);
        if d.red_flash_clamped {
            red_clamped += 1;
            assert!(d.clamped);
        }
    }
    assert!(
        red_clamped >= 4,
        "25%-area quadrant saturated-red strobe must be caught and clamped (got {red_clamped})"
    );
}

#[test]
fn harding_falling_flash_with_no_prev_rgb_slews_upward_and_advances_anchor() {
    let mut guard = HardingFlashGuard::default();
    // Drive 5 transitions ending on bright (0.90) at step 5 so step 6 is a bright->dark falling flash.
    let mut falling_decision = None;
    for step in 0..=6u32 {
        let t = f64::from(step) / 12.0;
        let rgb = if step % 2 == 0 {
            [0.05, 0.05, 0.05]
        } else {
            [0.90, 0.90, 0.90]
        };
        let d = guard.evaluate_rgb(t, rgb, ColorPrimaries::Bt709);
        if step == 6 {
            falling_decision = Some(d);
        }
    }
    let d = falling_decision.expect("step 6 decision");
    assert!(d.clamped);
    assert!(d.luma_flash_clamped);
    assert!((d.requested_luminance - 0.05).abs() < 1e-5);
    assert!(
        d.emitted_luminance > 0.80,
        "falling flash must damp only by <= 0.085 from 0.90 (got {})",
        d.emitted_luminance
    );

    // Anchor must have advanced from 0.90 to emitted_luminance (~0.815).
    assert!((guard.global.anchor_y - d.emitted_luminance).abs() < 1e-5);

    // Applying to dark curr_rgb with `prev_rgb = None` MUST slew UPWARD to emitted_luminance,
    // never multiplying dark pixels by < 1.0.
    for dark in [[0.05, 0.05, 0.05], [0.0, 0.0, 0.0], [0.10, 0.02, 0.02]] {
        let dark_y = ColorPrimaries::Bt709.relative_luminance(dark);
        let out = d.apply_to_rgb(dark, None);
        let out_y = ColorPrimaries::Bt709.relative_luminance(out);
        assert!(
            out_y > dark_y,
            "falling flash darkened pixel {dark:?} ({dark_y} -> {out_y})"
        );
        assert!(
            (out_y - d.emitted_luminance).abs() < 1e-4,
            "falling flash output luminance {out_y} did not slew to emitted_luminance {}",
            d.emitted_luminance
        );
    }
}
