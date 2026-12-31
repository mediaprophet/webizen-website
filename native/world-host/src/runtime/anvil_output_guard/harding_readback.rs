// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Real `OUT-05` GPU framebuffer `16x16` luminance & saturated-red readback staging ring
//! enforcing ITU-R BT.1702 (`< 3.0 Hz`, duty-of-care `<= 2.95 Hz`) across all hardware
//! tiers `H0`..=`H6` (`REQ-UX-01`, `RUNTIME-05`).

use serde::{Deserialize, Serialize};

use super::harding_decision::{
    ColorPrimaries, HardingFrameDecision, DEFAULT_HARDING_MAX_FLASH_HZ,
    ITU_BT1702_HARDING_CEILING_HZ,
};
use super::harding_guard::HardingFlashGuard;

/// Downsampled readback grid dimension (`16x16` = `256` texels, `1024 B` RGBA8 staging ring).
pub const HARDING_GRID_DIM: usize = 16;
pub const HARDING_GRID_PIXELS: usize = HARDING_GRID_DIM * HARDING_GRID_DIM;
pub const HARDING_STAGING_BYTES: usize = HARDING_GRID_PIXELS * 4;
pub const HARDING_RING_SLOTS: usize = 3;
pub const HARDING_DUTY_OF_CARE_MAX_HZ: f32 = DEFAULT_HARDING_MAX_FLASH_HZ;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HardingReadbackSource {
    #[default]
    Unprimed,
    GpuFramebufferBlit16x16,
    SyntheticTestStrobe,
}

impl HardingReadbackSource {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unprimed => "unprimed",
            Self::GpuFramebufferBlit16x16 => "gpu-framebuffer-blit-16x16",
            Self::SyntheticTestStrobe => "synthetic-test-strobe-16x16",
        }
    }
}

/// Exact IEC 61966-2-1 sRGB `u8` to linear light `[0.0, 1.0]` EOTF transfer.
#[inline]
#[must_use]
pub fn srgb_u8_to_linear(channel: u8) -> f32 {
    let c = f32::from(channel) * (1.0 / 255.0);
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Decode a `1024 B` (`16x16` RGBA8) staging buffer into `256` linear RGBA pixels.
#[must_use]
pub fn decode_rgba8_16x16_to_linear(rgba8_1024: &[u8]) -> [[f32; 4]; HARDING_GRID_PIXELS] {
    let mut out = [[0.0f32, 0.0, 0.0, 1.0]; HARDING_GRID_PIXELS];
    let n = (rgba8_1024.len() / 4).min(HARDING_GRID_PIXELS);
    for (i, dst) in out.iter_mut().take(n).enumerate() {
        let base = i * 4;
        *dst = [
            srgb_u8_to_linear(rgba8_1024[base]),
            srgb_u8_to_linear(rgba8_1024[base + 1]),
            srgb_u8_to_linear(rgba8_1024[base + 2]),
            f32::from(rgba8_1024[base + 3]) * (1.0 / 255.0),
        ];
    }
    out
}

/// Box-filter downsample any `(src_w x src_h)` RGBA8 framebuffer to `16x16` (`1024 B`).
#[must_use]
pub fn downsample_rgba8_to_16x16(src_rgba8: &[u8], src_w: u32, src_h: u32) -> [u8; HARDING_STAGING_BYTES] {
    let mut dst = [0u8; HARDING_STAGING_BYTES];
    let (w, h) = (src_w as usize, src_h as usize);
    if w == 0 || h == 0 || src_rgba8.len() < w.saturating_mul(h).saturating_mul(4) {
        return dst;
    }
    for gy in 0..HARDING_GRID_DIM {
        let y0 = (gy * h) / HARDING_GRID_DIM;
        let y1 = (((gy + 1) * h) / HARDING_GRID_DIM).max(y0 + 1).min(h);
        for gx in 0..HARDING_GRID_DIM {
            let x0 = (gx * w) / HARDING_GRID_DIM;
            let x1 = (((gx + 1) * w) / HARDING_GRID_DIM).max(x0 + 1).min(w);
            let (mut sums, mut count) = ([0u64; 4], 0u64);
            for y in y0..y1 {
                let row = y * w;
                for x in x0..x1 {
                    let off = (row + x) * 4;
                    for c in 0..4 {
                        sums[c] += u64::from(src_rgba8[off + c]);
                    }
                    count += 1;
                }
            }
            if count > 0 {
                let out_off = (gy * HARDING_GRID_DIM + gx) * 4;
                let half = count / 2;
                for c in 0..4 {
                    dst[out_off + c] = ((sums[c] + half) / count).min(255) as u8;
                }
            }
        }
    }
    dst
}

/// Reduce a `16x16` linear RGBA grid into global mean RGB and `2x2` quadrant RGBA means.
#[must_use]
pub fn summarize_16x16_quadrants(pixels: &[[f32; 4]; HARDING_GRID_PIXELS]) -> ([f32; 3], [[f32; 4]; 4]) {
    let mut quad_sums = [[0.0f64; 3]; 4];
    for y in 0..HARDING_GRID_DIM {
        let qy = usize::from(y >= 8);
        for x in 0..HARDING_GRID_DIM {
            let q_idx = qy * 2 + usize::from(x >= 8);
            let px = pixels[y * HARDING_GRID_DIM + x];
            for c in 0..3 {
                quad_sums[q_idx][c] += f64::from(px[c].max(0.0));
            }
        }
    }
    let (mut quads, mut global) = ([[0.0f32, 0.0, 0.0, 1.0]; 4], [0.0f64; 3]);
    for q in 0..4 {
        let r = (quad_sums[q][0] / 64.0) as f32;
        let g = (quad_sums[q][1] / 64.0) as f32;
        let b = (quad_sums[q][2] / 64.0) as f32;
        quads[q] = [r, g, b, 1.0];
        global[0] += f64::from(r) * 0.25;
        global[1] += f64::from(g) * 0.25;
        global[2] += f64::from(b) * 0.25;
    }
    ([global[0] as f32, global[1] as f32, global[2] as f32], quads)
}

#[derive(Clone, Copy, Debug)]
struct StagingSlot {
    ready: bool,
    timestamp_ms: f64,
    primaries: ColorPrimaries,
    source: HardingReadbackSource,
    rgba8: [u8; HARDING_STAGING_BYTES],
}

impl Default for StagingSlot {
    fn default() -> Self {
        Self {
            ready: false,
            timestamp_ms: 0.0,
            primaries: ColorPrimaries::Bt709,
            source: HardingReadbackSource::Unprimed,
            rgba8: [0u8; HARDING_STAGING_BYTES],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HardingReadbackEval {
    pub decision: HardingFrameDecision,
    pub mean_linear_rgb: [f32; 3],
    pub quad_linear_rgba: [[f32; 4]; 4],
    pub recommended_exposure_ev: f32,
    pub source: HardingReadbackSource,
}

/// Non-blocking triple-buffered `16x16` (`1024 B`) framebuffer staging ring feeding
/// [`HardingFlashGuard`] across all hardware tiers `H0`..=`H6`.
#[derive(Clone, Debug)]
pub struct HardingFramebufferRing {
    slots: [StagingSlot; HARDING_RING_SLOTS],
    write_cursor: usize,
    read_cursor: usize,
    pub frames_submitted: u64,
    pub frames_evaluated: u64,
    pub frames_dropped_busy: u64,
    pub last_source: HardingReadbackSource,
}

impl Default for HardingFramebufferRing {
    fn default() -> Self {
        Self::new()
    }
}

impl HardingFramebufferRing {
    #[must_use]
    pub fn new() -> Self {
        Self {
            slots: [StagingSlot::default(); HARDING_RING_SLOTS],
            write_cursor: 0,
            read_cursor: 0,
            frames_submitted: 0,
            frames_evaluated: 0,
            frames_dropped_busy: 0,
            last_source: HardingReadbackSource::Unprimed,
        }
    }

    pub fn submit_rgba8_16x16(
        &mut self,
        timestamp_ms: f64,
        rgba8_1024: &[u8],
        primaries: ColorPrimaries,
        source: HardingReadbackSource,
    ) -> bool {
        if rgba8_1024.len() < HARDING_STAGING_BYTES || !timestamp_ms.is_finite() {
            return false;
        }
        let slot = &mut self.slots[self.write_cursor];
        if slot.ready {
            self.frames_dropped_busy = self.frames_dropped_busy.saturating_add(1);
        }
        slot.rgba8.copy_from_slice(&rgba8_1024[..HARDING_STAGING_BYTES]);
        slot.timestamp_ms = timestamp_ms.max(0.0);
        slot.primaries = primaries;
        slot.source = source;
        slot.ready = true;
        self.write_cursor = (self.write_cursor + 1) % HARDING_RING_SLOTS;
        self.frames_submitted = self.frames_submitted.saturating_add(1);
        true
    }

    /// Submit an async GPU compute `16x16` RGBA8 readback (`QualiaPortal::readback_harding_16x16_rgba8`)
    /// directly without stalling the main thread via 2D canvas `drawImage`/`getImageData`.
    pub fn submit_portal_readback_16x16(
        &mut self,
        timestamp_ms: f64,
        portal_rgba8: Option<&[u8]>,
        primaries: ColorPrimaries,
    ) -> bool {
        let Some(bytes) = portal_rgba8.filter(|b| b.len() >= HARDING_STAGING_BYTES) else {
            return false;
        };
        self.submit_rgba8_16x16(
            timestamp_ms,
            bytes,
            primaries,
            HardingReadbackSource::GpuFramebufferBlit16x16,
        )
    }

    pub fn submit_rgba8_framebuffer(
        &mut self,
        timestamp_ms: f64,
        src_rgba8: &[u8],
        src_w: u32,
        src_h: u32,
        primaries: ColorPrimaries,
        source: HardingReadbackSource,
    ) -> bool {
        let grid = downsample_rgba8_to_16x16(src_rgba8, src_w, src_h);
        self.submit_rgba8_16x16(timestamp_ms, &grid, primaries, source)
    }

    pub fn drain_and_evaluate(
        &mut self,
        guard: &mut HardingFlashGuard,
        base_exposure_ev: f32,
    ) -> Option<HardingReadbackEval> {
        let idx = (0..HARDING_RING_SLOTS)
            .map(|step| (self.read_cursor + step) % HARDING_RING_SLOTS)
            .find(|&i| self.slots[i].ready)?;
        let slot = self.slots[idx];
        self.slots[idx].ready = false;
        self.read_cursor = (idx + 1) % HARDING_RING_SLOTS;

        if guard.max_flash_hz > HARDING_DUTY_OF_CARE_MAX_HZ
            || guard.max_flash_hz >= ITU_BT1702_HARDING_CEILING_HZ
        {
            guard.max_flash_hz = HARDING_DUTY_OF_CARE_MAX_HZ;
        }
        let linear_grid = decode_rgba8_16x16_to_linear(&slot.rgba8);
        let (mean_linear_rgb, quad_linear_rgba) = summarize_16x16_quadrants(&linear_grid);
        let decision = guard.evaluate_rgba_frame_grid(
            slot.timestamp_ms * 0.001,
            HARDING_GRID_DIM as u32,
            HARDING_GRID_DIM as u32,
            &linear_grid,
            slot.primaries,
        );
        self.frames_evaluated = self.frames_evaluated.saturating_add(1);
        self.last_source = slot.source;
        let safe_base_ev = if base_exposure_ev.is_finite() { base_exposure_ev.clamp(-8.0, 8.0) } else { 0.0 };
        let recommended_exposure_ev = if decision.clamped {
            let ratio = (decision.emitted_luminance / decision.requested_luminance.max(1.0e-4)).clamp(0.1, 4.0);
            (safe_base_ev + ratio.log2()).clamp(-8.0, 8.0)
        } else {
            safe_base_ev
        };
        Some(HardingReadbackEval { decision, mean_linear_rgb, quad_linear_rgba, recommended_exposure_ev, source: slot.source })
    }
}

/// Real browser `16x16` hardware-blitted framebuffer sampler (`wasm32`) across WebGPU (`H1`..=`H6`) & WebGL2 (`H0`).
#[cfg(target_arch = "wasm32")]
pub(crate) struct WasmHardingCanvasBlitter {
    staging_ctx: Option<wasm_bindgen::JsValue>,
    staging_rgba8: [u8; HARDING_STAGING_BYTES],
}

#[cfg(target_arch = "wasm32")]
impl Default for WasmHardingCanvasBlitter {
    fn default() -> Self { Self::new() }
}

#[cfg(target_arch = "wasm32")]
impl WasmHardingCanvasBlitter {
    pub(crate) fn new() -> Self {
        Self { staging_ctx: None, staging_rgba8: [0u8; HARDING_STAGING_BYTES] }
    }

    fn ensure_staging_ctx(&mut self) -> Option<&wasm_bindgen::JsValue> {
        use wasm_bindgen::{JsCast, JsValue};
        if self.staging_ctx.is_none() {
            let doc = web_sys::window()?.document()?;
            let canvas: web_sys::HtmlCanvasElement = doc.create_element("canvas").ok()?.dyn_into().ok()?;
            canvas.set_width(HARDING_GRID_DIM as u32);
            canvas.set_height(HARDING_GRID_DIM as u32);
            let opts = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&opts, &JsValue::from_str("willReadFrequently"), &JsValue::TRUE);
            let get_ctx: js_sys::Function = js_sys::Reflect::get(&canvas, &JsValue::from_str("getContext")).ok()?.dyn_into().ok()?;
            let ctx = get_ctx.call2(&canvas, &JsValue::from_str("2d"), &opts).ok()?;
            if ctx.is_object() { self.staging_ctx = Some(ctx); }
        }
        self.staging_ctx.as_ref()
    }

    pub(crate) fn capture_canvas_into_ring(
        &mut self,
        source_canvas: &web_sys::HtmlCanvasElement,
        timestamp_ms: f64,
        hdr_rgba16f: bool,
        ring: &mut HardingFramebufferRing,
    ) -> bool {
        use wasm_bindgen::{JsCast, JsValue};
        if source_canvas.width() == 0 || source_canvas.height() == 0 { return false; }
        let Some(ctx) = self.ensure_staging_ctx().cloned() else { return false; };
        let Ok(draw_fn) = js_sys::Reflect::get(&ctx, &JsValue::from_str("drawImage")).and_then(JsCast::dyn_into::<js_sys::Function>) else { return false; };
        let dim = JsValue::from_f64(HARDING_GRID_DIM as f64);
        let zero = JsValue::from_f64(0.0);
        let draw_args = js_sys::Array::of5(source_canvas.as_ref(), &zero, &zero, &dim, &dim);
        if draw_fn.apply(&ctx, &draw_args).is_err() { return false; }
        let Ok(get_img) = js_sys::Reflect::get(&ctx, &JsValue::from_str("getImageData")).and_then(JsCast::dyn_into::<js_sys::Function>) else { return false; };
        let Ok(img) = get_img.apply(&ctx, &js_sys::Array::of4(&zero, &zero, &dim, &dim)) else { return false; };
        let Ok(data) = js_sys::Reflect::get(&img, &JsValue::from_str("data")) else { return false; };
        let arr = js_sys::Uint8ClampedArray::new(&data);
        if arr.length() as usize != HARDING_STAGING_BYTES { return false; }
        arr.copy_to(&mut self.staging_rgba8);
        let primaries = if hdr_rgba16f { ColorPrimaries::Bt2020 } else { ColorPrimaries::Bt709 };
        ring.submit_rgba8_16x16(timestamp_ms, &self.staging_rgba8, primaries, HardingReadbackSource::GpuFramebufferBlit16x16)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{select_anvil_host_profile, AnvilAdapterLimits};
    use super::*;

    fn solid_16x16_rgba8(r: u8, g: u8, b: u8) -> [u8; HARDING_STAGING_BYTES] {
        let mut buf = [0u8; HARDING_STAGING_BYTES];
        for px in buf.chunks_exact_mut(4) {
            px[0] = r; px[1] = g; px[2] = b; px[3] = 255;
        }
        buf
    }

    #[test]
    fn harding_16x16_readback_ring_clamps_6hz_luma_and_red_strobes_across_h0_to_h5() {
        let tiers = [
            AnvilAdapterLimits::webgl2_safe(),
            AnvilAdapterLimits::webgpu_compat(),
            AnvilAdapterLimits::mobile_tile(),
            AnvilAdapterLimits::desktop_integrated(),
            AnvilAdapterLimits::desktop_discrete(),
            AnvilAdapterLimits::workstation_ultra(),
        ];
        for limits in tiers {
            let ov = select_anvil_host_profile(&limits);
            let (mut guard, mut ring, mut luma_clamps) = (HardingFlashGuard::new(ov.harding_max_flash_hz), HardingFramebufferRing::new(), 0u32);
            for step in 0..=24u32 {
                let t_ms = f64::from(step) * (1000.0 / 12.0);
                let frame = if step % 2 == 0 { solid_16x16_rgba8(24, 24, 24) } else { solid_16x16_rgba8(245, 245, 245) };
                assert!(ring.submit_rgba8_16x16(t_ms, &frame, ColorPrimaries::Bt709, HardingReadbackSource::SyntheticTestStrobe));
                let eval = ring.drain_and_evaluate(&mut guard, 0.0).expect("ready slot");
                assert!(eval.decision.observed_flash_hz <= HARDING_DUTY_OF_CARE_MAX_HZ + 1e-5);
                if eval.decision.clamped { luma_clamps += 1; assert!(eval.decision.luma_flash_clamped); }
            }
            assert!(luma_clamps >= 6, "tier {:?}: expected >=6 luma clamps, got {luma_clamps}", ov.profile);

            let (mut rguard, mut rring, mut red_clamps) = (HardingFlashGuard::new(ov.harding_max_flash_hz), HardingFramebufferRing::new(), 0u32);
            for step in 0..=24u32 {
                let t_ms = f64::from(step) * (1000.0 / 12.0);
                let mut frame = solid_16x16_rgba8(120, 120, 120);
                let rgb = if step % 2 == 0 { [250u8, 12, 12] } else { [12u8, 148, 12] };
                for y in 0..8usize {
                    for x in 0..8usize {
                        let off = (y * HARDING_GRID_DIM + x) * 4;
                        frame[off..off + 3].copy_from_slice(&rgb);
                    }
                }
                assert!(rring.submit_rgba8_16x16(t_ms, &frame, ColorPrimaries::Bt709, HardingReadbackSource::SyntheticTestStrobe));
                let eval = rring.drain_and_evaluate(&mut rguard, 0.0).expect("ready red slot");
                assert!(eval.decision.observed_flash_hz <= HARDING_DUTY_OF_CARE_MAX_HZ + 1e-5);
                if eval.decision.red_flash_clamped { red_clamps += 1; assert!(eval.decision.clamped); }
            }
            assert!(red_clamps >= 6, "tier {:?}: expected >=6 red clamps, got {red_clamps}", ov.profile);
        }
    }

    #[test]
    fn harding_downsample_box_filter_and_calm_daylight_pass_unclamped() {
        let mut fb = vec![100u8; 64 * 64 * 4];
        for y in 0..32usize {
            for x in 0..32usize {
                let off = (y * 64 + x) * 4;
                fb[off..off + 4].copy_from_slice(&[240, 240, 240, 255]);
            }
        }
        let down = downsample_rgba8_to_16x16(&fb, 64, 64);
        assert_eq!(down[0], 240);
        assert_eq!(down[(8 * HARDING_GRID_DIM + 8) * 4], 100);
        let (mut guard, mut ring) = (HardingFlashGuard::default(), HardingFramebufferRing::new());
        for step in 0..10u32 {
            let v = if step % 2 == 0 { 110u8 } else { 180u8 };
            assert!(ring.submit_rgba8_16x16(f64::from(step) * 500.0, &solid_16x16_rgba8(v, v, v), ColorPrimaries::Bt709, HardingReadbackSource::GpuFramebufferBlit16x16));
            assert!(!ring.drain_and_evaluate(&mut guard, 0.0).unwrap().decision.clamped);
        }
    }

    #[test]
    fn portal_async_readback_helper_accepts_full_1024b_and_rejects_none_or_short() {
        let mut ring = HardingFramebufferRing::new();
        assert!(!ring.submit_portal_readback_16x16(16.6, None, ColorPrimaries::Bt2020));
        assert!(!ring.submit_portal_readback_16x16(16.6, Some(&[255u8; 64]), ColorPrimaries::Bt2020));
        let full = solid_16x16_rgba8(140, 150, 160);
        assert!(ring.submit_portal_readback_16x16(33.3, Some(&full), ColorPrimaries::Bt2020));
        let mut guard = HardingFlashGuard::default();
        let eval = ring.drain_and_evaluate(&mut guard, 0.0).expect("portal readback slot");
        assert_eq!(eval.source, HardingReadbackSource::GpuFramebufferBlit16x16);
        assert!(!eval.decision.clamped);
    }
}
