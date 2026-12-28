//! Mobile viewport detection, backend query parsing, DPR clamping, and render-dimension scaling.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::device_tier::TierBudget;

/// Detect explicit mobile phone/tablet User-Agent tokens while never matching Windows/Linux desktop browsers.
pub(crate) fn has_mobile_user_agent(user_agent: &str) -> bool {
    let ua = user_agent.to_ascii_lowercase();
    if ua.is_empty() {
        return false;
    }
    if ua.contains("windows phone")
        || ua.contains("iphone")
        || ua.contains("ipad")
        || ua.contains("ipod")
        || ua.contains("android")
        || ua.contains("mobi")
    {
        return true;
    }
    false
}

/// Touchscreen-laptop-safe mobile/tablet viewport heuristic (`UI-03`).
///
/// Crucially, `1920x1080` @ `150%` Windows DPI (`1280x570` CSS px, `innerHeight < 640`)
/// touchscreen laptops (`coarse_pointer == true`, `width >= 1024`) are **never** misclassified
/// as mobile phones unless an explicit mobile User-Agent is present.
pub(crate) fn is_mobile_viewport_with_hints(
    width: f64,
    height: f64,
    coarse_pointer: bool,
    max_touch_points: u32,
    user_agent: &str,
) -> bool {
    if has_mobile_user_agent(user_agent) {
        return true;
    }
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return coarse_pointer;
    }
    if width >= 1024.0 {
        return false;
    }
    width <= 900.0
        || height <= 500.0
        || ((coarse_pointer || max_touch_points > 0) && height < 900.0)
}

/// Mobile/tablet viewport heuristic combining pointer coarseness and viewport dimensions.
#[cfg(test)]
pub(crate) fn is_mobile_viewport(width: f64, height: f64, coarse_pointer: bool) -> bool {
    is_mobile_viewport_with_hints(
        width,
        height,
        coarse_pointer,
        if coarse_pointer { 1 } else { 0 },
        "",
    )
}

/// Parse `?backend=webgl2` (highest priority) or `<canvas data-backend="webgl2">`.
pub(crate) fn parse_requested_backend(query: &str, canvas_data_backend: Option<&str>) -> &'static str {
    for pair in query.trim_start_matches('?').split('&') {
        if let Some(value) = pair.strip_prefix("backend=") {
            if value.eq_ignore_ascii_case("webgl2") {
                return "webgl2";
            }
            if value.eq_ignore_ascii_case("webgpu") {
                return "webgpu";
            }
        }
    }
    if let Some(attr) = canvas_data_backend {
        let trimmed = attr.trim();
        if trimmed.eq_ignore_ascii_case("webgl2") {
            return "webgl2";
        }
        if trimmed.eq_ignore_ascii_case("webgpu") {
            return "webgpu";
        }
    }
    "webgpu-or-webgl2"
}

/// Return `true` when the resolved backend request explicitly forces WebGL2 (`Backends::GL`).
pub(crate) fn should_force_webgl2(requested_backend: &str) -> bool {
    requested_backend.eq_ignore_ascii_case("webgl2")
}

/// Resolve initial CSS dimensions for `<canvas>` before layout finishes, avoiding the
/// HTML5 intrinsic `300x150` default stretching across full-viewport displays.
#[cfg(target_arch = "wasm32")]
pub(crate) fn resolve_initial_canvas_css_size(canvas: &web_sys::HtmlCanvasElement) -> (f64, f64) {
    let rect = canvas.get_bounding_client_rect();
    let rw = rect.width();
    let rh = rect.height();
    let win_size = web_sys::window().and_then(|w| {
        let iw = w.inner_width().ok()?.as_f64()?;
        let ih = w.inner_height().ok()?.as_f64()?;
        (iw.is_finite() && ih.is_finite() && iw > 0.0 && ih > 0.0).then_some((iw, ih))
    });
    if let Some((iw, ih)) = win_size {
        if rw <= 0.0 || rh <= 0.0 || (rw <= 300.5 && rh <= 150.5 && (iw > 320.0 || ih > 180.0)) {
            return (iw, ih);
        }
    }
    let base_w = if rw > 0.0 { rw } else { 640.0 };
    let base_h = if rh > 0.0 { rh } else { 480.0 };
    (base_w, base_h)
}

/// Clamp device pixel ratio against Vibe settings and the resolved `TierBudget::max_dpr`.
pub(crate) fn clamp_dpr(
    device_pixel_ratio: f64,
    settings_max_dpr: Option<f64>,
    budget: &TierBudget,
) -> f64 {
    let raw_dpr = if device_pixel_ratio.is_finite() && device_pixel_ratio > 0.0 {
        device_pixel_ratio
    } else {
        1.0
    };
    let settings_cap = settings_max_dpr
        .filter(|v| v.is_finite())
        .unwrap_or(1.5)
        .clamp(1.0, 2.0);
    raw_dpr.min(settings_cap).min(budget.max_dpr)
}

/// Compute aspect-ratio-preserving physical render target dimensions `(width_px, height_px)`
/// strictly clamped to `max_render_dim` (`4096` TierA, `2560` TierB, `1600` Mobile/WebGL2)
/// so resizing onto a 5K monitor never exceeds WebGPU/WebGL2 framebuffer limits.
pub(crate) fn clamp_render_dimensions(
    css_width: f64,
    css_height: f64,
    dpr: f64,
    max_render_dim: u32,
) -> (u32, u32) {
    let w_css = if css_width.is_finite() && css_width > 0.0 {
        css_width
    } else {
        1.0
    };
    let h_css = if css_height.is_finite() && css_height > 0.0 {
        css_height
    } else {
        1.0
    };
    let safe_dpr = if dpr.is_finite() && dpr > 0.0 {
        dpr
    } else {
        1.0
    };
    let cap_u32 = max_render_dim.max(64);
    let cap = f64::from(cap_u32);
    let mut target_w = (w_css * safe_dpr).max(1.0);
    let mut target_h = (h_css * safe_dpr).max(1.0);
    let peak = target_w.max(target_h);
    if peak > cap {
        let scale = cap / peak;
        target_w = (target_w * scale).max(1.0);
        target_h = (target_h * scale).max(1.0);
    }
    let out_w = (target_w.round() as u32).clamp(1, cap_u32);
    let out_h = (target_h.round() as u32).clamp(1, cap_u32);
    (out_w, out_h)
}
