//! OUT-05 ITU-R BT.1702 Harding `< 3.0 Hz` Safe-Strobe Stress Test simulator.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::inspector::{HardingStimulus, STIMULI};
use super::*;
use crate::runtime::anvil_output_guard::{
    ColorPrimaries, HardingFlashGuard, HARDING_DARKER_LUMA_CEILING, HARDING_MIN_LUMA_DELTA,
    HARDING_MIN_RED_DELTA, ITU_BT1702_HARDING_CEILING_HZ,
};

const STRESS_FRAMES: usize = 24;
const STRESS_FPS: f64 = 24.0;

#[derive(Default)]
struct RawChannelCounter {
    init: bool,
    anchor_y: f32,
    last_luma_dir: i8,
    anchor_red_excess: f32,
    anchor_sat_red: bool,
    last_red_dir: i8,
    luma_transitions: u32,
    red_transitions: u32,
}

impl RawChannelCounter {
    fn observe(&mut self, rgb: [f32; 3]) {
        let y = ColorPrimaries::Bt709.relative_luminance(rgb);
        let red_excess = rgb[0].clamp(0.0, 1.0) - rgb[1].clamp(0.0, 1.0).max(rgb[2].clamp(0.0, 1.0));
        let sum = (rgb[0].max(0.0) + rgb[1].max(0.0) + rgb[2].max(0.0)).max(1.0e-5);
        let sat_red = rgb[0] >= HARDING_MIN_RED_DELTA && (rgb[0] / sum) >= 0.80;
        if !self.init {
            self.init = true;
            self.anchor_y = y;
            self.anchor_red_excess = red_excess;
            self.anchor_sat_red = sat_red;
            return;
        }
        let (dy, dr) = (y - self.anchor_y, red_excess - self.anchor_red_excess);
        if dy.abs() >= HARDING_MIN_LUMA_DELTA && y.min(self.anchor_y) <= HARDING_DARKER_LUMA_CEILING {
            let dir = if dy >= 0.0 { 1 } else { -1 };
            if dir != self.last_luma_dir {
                self.luma_transitions += 1;
                self.last_luma_dir = dir;
            }
            self.anchor_y = y;
        }
        if (sat_red || self.anchor_sat_red) && dr.abs() >= HARDING_MIN_RED_DELTA {
            let dir = if dr >= 0.0 { 1 } else { -1 };
            if dir != self.last_red_dir {
                self.red_transitions += 1;
                self.last_red_dir = dir;
            }
            self.anchor_red_excess = red_excess;
            self.anchor_sat_red = sat_red;
        }
    }

    fn flash_hz(&self) -> f32 {
        self.luma_transitions.max(self.red_transitions) as f32 * 0.5
    }
}

fn frame_rgba_4x4(stimulus: HardingStimulus, frame: usize) -> Vec<[f32; 4]> {
    match stimulus {
        HardingStimulus::GentleDawn1Hz => {
            let u = 0.5 - 0.5 * (std::f32::consts::TAU * (frame as f32 / STRESS_FRAMES as f32)).cos();
            vec![[0.08 + 0.52 * u, 0.10 + 0.48 * u, 0.14 + 0.42 * u, 1.0]; 16]
        }
        HardingStimulus::FullFrame6Hz => {
            let c = if ((frame + 1) / 2) % 2 == 1 { 0.92 } else { 0.04 };
            vec![[c, c, c, 1.0]; 16]
        }
        HardingStimulus::LocalizedQuadrant12Hz => {
            let q0 = if frame % 2 == 1 { 0.42 } else { 0.04 };
            let mut px = vec![[0.04f32, 0.04, 0.04, 1.0]; 16];
            for y in 0..2 {
                for x in 0..2 {
                    px[y * 4 + x] = [q0, q0, q0, 1.0];
                }
            }
            px
        }
        HardingStimulus::SaturatedRed6Hz => {
            let rgb = if ((frame + 1) / 2) % 2 == 1 {
                [0.95, 0.02, 0.02, 1.0]
            } else {
                [0.02, 0.30, 0.02, 1.0]
            };
            vec![rgb; 16]
        }
    }
}

fn red_excess_of(rgb: [f32; 3]) -> f32 {
    rgb[0] - rgb[1].max(rgb[2])
}

pub(super) fn run_harding_stress_test(state: &Lab) -> Result<(), JsValue> {
    if state.borrow().busy {
        return Err(err("Finish or cancel the current operation first"));
    }
    let stim_id = select_value("native-output-harding-stimulus");
    let &(stimulus, stim_slug, stim_label) =
        STIMULI.iter().find(|s| s.1 == stim_id).unwrap_or(&STIMULI[0]);

    let mut guard = HardingFlashGuard::default();
    let mut raw_counters: [RawChannelCounter; 5] = Default::default();
    let (mut prev_raw, mut prev_reg) = (None::<[f32; 3]>, None::<[f32; 3]>);
    let (mut raw_max_dy, mut reg_clamped_dy, mut post_all_dy) = (0.0f32, 0.0f32, 0.0f32);
    let (mut raw_max_dr, mut reg_clamped_dr) = (0.0f32, 0.0f32);
    let (mut peak_reg_hz, mut peak_proj_hz, mut min_scale) = (0.0f32, 0.0f32, 1.0f32);
    let (mut luma_clamped, mut red_clamped) = (0u32, 0u32);
    let mut trace = Vec::with_capacity(STRESS_FRAMES);

    for f in 0..STRESS_FRAMES {
        let t_sec = f as f64 / STRESS_FPS;
        let pixels = frame_rgba_4x4(stimulus, f);
        let mut means = [[0.0f32; 3]; 5];
        for (idx, p) in pixels.iter().enumerate() {
            let q = ((idx / 4) / 2) * 2 + (idx % 4) / 2;
            for c in 0..3 {
                means[0][c] += p[c] / 16.0;
                means[q + 1][c] += p[c] / 4.0;
            }
        }
        for (c, mean) in raw_counters.iter_mut().zip(means) {
            c.observe(mean);
        }
        let q0_rgb = means[1];
        let decision = guard.evaluate_rgba_frame(t_sec, &pixels, ColorPrimaries::Bt709);
        let out_rgb = decision.apply_to_rgb(q0_rgb, prev_reg);
        let (raw_y, out_y) = (
            ColorPrimaries::Bt709.relative_luminance(q0_rgb),
            ColorPrimaries::Bt709.relative_luminance(out_rgb),
        );
        let (raw_re, out_re) = (red_excess_of(q0_rgb), red_excess_of(out_rgb));
        if let (Some(pr), Some(po)) = (prev_raw, prev_reg) {
            let (rdy, ody) = (
                (raw_y - ColorPrimaries::Bt709.relative_luminance(pr)).abs(),
                (out_y - ColorPrimaries::Bt709.relative_luminance(po)).abs(),
            );
            let (rdr, odr) = ((raw_re - red_excess_of(pr)).abs(), (out_re - red_excess_of(po)).abs());
            raw_max_dy = raw_max_dy.max(rdy);
            post_all_dy = post_all_dy.max(ody);
            raw_max_dr = raw_max_dr.max(rdr);
            if decision.luma_flash_clamped {
                reg_clamped_dy = reg_clamped_dy.max(ody);
            }
            if decision.red_flash_clamped {
                reg_clamped_dr = reg_clamped_dr.max(odr);
            }
        }
        (prev_raw, prev_reg) = (Some(q0_rgb), Some(out_rgb));
        peak_reg_hz = peak_reg_hz.max(decision.observed_flash_hz);
        peak_proj_hz = peak_proj_hz.max(decision.projected_flash_hz);
        luma_clamped += u32::from(decision.luma_flash_clamped);
        red_clamped += u32::from(decision.red_flash_clamped);
        if decision.clamped {
            min_scale = min_scale.min(decision.clamp_scale);
        }
        trace.push(json!({
            "frame": f, "t_ms": (t_sec * 1000.0).round() as u32,
            "raw_luma": raw_y, "regulated_luma": out_y,
            "raw_red_excess": raw_re, "regulated_red_excess": out_re,
            "observed_flash_hz": decision.observed_flash_hz, "projected_flash_hz": decision.projected_flash_hz,
            "clamped": decision.clamped, "luma_flash_clamped": decision.luma_flash_clamped,
            "red_flash_clamped": decision.red_flash_clamped, "clamp_scale": decision.clamp_scale,
            "emitted_red_excess": decision.emitted_red_excess,
        }));
    }

    let raw_hz = raw_counters.iter().map(RawChannelCounter::flash_hz).fold(0.0f32, f32::max);
    let safe = peak_reg_hz < ITU_BT1702_HARDING_CEILING_HZ;
    let luma_after = if luma_clamped > 0 {
        format!("{reg_clamped_dy:.4} (clamped step <= 0.085)")
    } else {
        format!("{post_all_dy:.4} (unclamped safe)")
    };
    let red_after = if red_clamped > 0 {
        format!("{reg_clamped_dr:.4} ({red_clamped} frames; <= 0.170)")
    } else {
        format!("{raw_max_dr:.4} (0 red-clamped frames)")
    };

    let receipt = json!({
        "schema": "webizen.output-guard-harding-stress/v1",
        "stimulus_id": stim_slug, "stimulus_label": stim_label,
        "frame_count": STRESS_FRAMES, "frame_interval_ms": 1000.0 / STRESS_FPS,
        "ceiling_hz": ITU_BT1702_HARDING_CEILING_HZ, "guard_max_flash_hz": guard.max_flash_hz,
        "raw_flash_hz": raw_hz, "regulated_output_flash_hz": peak_reg_hz,
        "peak_projected_flash_hz": peak_proj_hz, "harding_safe": safe,
        "clamped_frames": guard.clamped_frames, "luma_clamped_frames": luma_clamped,
        "red_clamped_frames": red_clamped, "min_clamp_scale": min_scale,
        "raw_max_luma_delta": raw_max_dy, "regulated_clamped_max_luma_delta": reg_clamped_dy,
        "raw_max_red_excess_delta": raw_max_dr, "regulated_clamped_max_red_excess_delta": reg_clamped_dr,
        "frames": trace,
    });
    let summary_text = format!(
        "{stim_label}: raw {raw_hz:.2} Hz -> regulated {peak_reg_hz:.2} Hz (< {:.1} Hz: {}); {}/{} frames clamped",
        ITU_BT1702_HARDING_CEILING_HZ, if safe { "PASS" } else { "FAIL" }, guard.clamped_frames, STRESS_FRAMES,
    );
    publish(state, receipt.clone(), &summary_text)?;

    let rows = vec![
        vec!["Stimulus".into(), stim_label.into()],
        vec!["Raw input flash rate".into(), format!("{raw_hz:.2} Hz")],
        vec!["Regulated output flash rate".into(), format!("{peak_reg_hz:.2} Hz (< {:.1} Hz ceiling)", ITU_BT1702_HARDING_CEILING_HZ)],
        vec!["Clamped frame count".into(), format!("{} / {} (luma: {luma_clamped}, red: {red_clamped})", guard.clamped_frames, STRESS_FRAMES)],
        vec!["Max luminance delta (before -> after)".into(), format!("{raw_max_dy:.4} -> {luma_after}")],
        vec!["Red-excess clamping (|d(R - max(G,B))|)".into(), format!("{raw_max_dr:.4} -> {red_after}")],
        vec!["Minimum damping scale".into(), format!("{min_scale:.4}")],
    ];
    if let Some(box_el) = doc().get_element_by_id("native-output-harding-summary") {
        box_el.set_text_content(None);
        add(&box_el, "p", "", &summary_text)?;
        table(&box_el, &["Harding guard metric", "Observed result"], &rows)?;
    }
    let results = doc().get_element_by_id("native-lab-results").ok_or(err("Missing lab results"))?;
    table(&results, &["Harding guard metric", "Observed result"], &rows)?;
    evidence(&results, &receipt)?;
    text("native-lab-status", "OUT-05 Harding flash simulation completed and receipt published.");
    Ok(())
}
