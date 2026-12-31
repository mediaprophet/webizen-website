// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Projection helpers and retired accessibility-only `<svg id="hyg-star-dome-svg">` fallback.
//! Primary rendering is handled by the GPU-instanced 3D HEALPix `stellar_octree`.

use super::catalog::{
    HygStar, HygStarDome, ProjectedConstellationSegment, ProjectedStar, CONSTELLATION_SEGMENTS,
    HYG_DEFAULT_FOV_Y_RAD,
};
#[cfg(target_arch = "wasm32")]
use super::catalog::{DomeRenderCache, ANGLE_CHANGE_THRESHOLD_RAD, HYG_STAR_DOME_SVG_ID};
use crate::runtime::ocs_frames::{camera_scene_forward_unit_vec, icrf_vec_to_scene_vec};
use std::collections::BTreeMap;

impl HygStarDome {
    /// Project visible stars into normalized screen coordinates `[0, 1]^2` using the
    /// exact same camera basis as `ocs_frames::camera_icrf_unit_vec`.
    pub fn project_visible_stars(
        &self,
        yaw: f32,
        pitch: f32,
        aspect: f32,
        fov_y_rad: f32,
    ) -> Vec<ProjectedStar> {
        let basis = SkyCameraBasis::new(yaw, pitch, aspect, fov_y_rad);
        let mut out = Vec::new();
        for star in &self.stars {
            let Some((x_norm, y_norm, ndc_x, ndc_y)) = basis.project_icrf(star.icrf_unit, 1.04)
            else {
                continue;
            };
            out.push(ProjectedStar {
                id: star.id.clone(),
                hip_id: star.hip_id,
                iau_name: star.iau_name.clone(),
                constellation: star.constellation.clone(),
                x_norm,
                y_norm,
                ndc_x,
                ndc_y,
                visual_magnitude: star.visual_magnitude,
                bv_color_index: star.bv_color_index,
                rgb_hex: Self::bv_to_rgb_hex(star.bv_color_index),
                radius_px: Self::star_radius_px(star.visual_magnitude),
                show_label: star.visual_magnitude <= 1.35
                    || star.constellation == "Cru"
                    || star.hip_id == 71683
                    || star.hip_id == 68702,
            });
        }
        out
    }

    /// Project Southern Cross (`Cru` — Acrux, Mimosa, Gacrux, Imai) + Pointers
    /// (`Cen` — Rigil Kentaurus, Hadar) guide segments in the active view frustum.
    pub fn project_constellation_segments(
        &self,
        yaw: f32,
        pitch: f32,
        aspect: f32,
        fov_y_rad: f32,
    ) -> Vec<ProjectedConstellationSegment> {
        let basis = SkyCameraBasis::new(yaw, pitch, aspect, fov_y_rad);
        let by_hip: BTreeMap<u32, &HygStar> =
            self.stars.iter().map(|s| (s.hip_id, s)).collect();
        let mut segments = Vec::new();
        for &(hip_a, hip_b, constellation) in CONSTELLATION_SEGMENTS {
            let (Some(star_a), Some(star_b)) = (by_hip.get(&hip_a), by_hip.get(&hip_b)) else {
                continue;
            };
            let Some((x1, y1, _, _)) = basis.project_icrf(star_a.icrf_unit, 1.35) else {
                continue;
            };
            let Some((x2, y2, _, _)) = basis.project_icrf(star_b.icrf_unit, 1.35) else {
                continue;
            };
            segments.push(ProjectedConstellationSegment {
                constellation,
                from_hip: hip_a,
                to_hip: hip_b,
                x1_norm: x1,
                y1_norm: y1,
                x2_norm: x2,
                y2_norm: y2,
            });
        }
        segments
    }

    /// Build an accessible screen-reader summary of visible navigational stars (used when
    /// GPU rendering is unavailable and the accessibility fallback activates).
    pub fn aria_fallback_summary(&self, yaw: f32, pitch: f32, aspect: f32) -> String {
        let visible = self.project_visible_stars(yaw, pitch, aspect, HYG_DEFAULT_FOV_Y_RAD);
        let names: Vec<&str> = visible
            .iter()
            .filter(|s| s.show_label)
            .take(8)
            .map(|s| s.iau_name.as_str())
            .collect();
        if names.is_empty() {
            format!("Starfield accessibility view ({} stars in catalog)", self.stars.len())
        } else {
            format!(
                "Starfield accessibility view: {} visible ({} catalog stars)",
                names.join(", "),
                self.stars.len()
            )
        }
    }

    /// Retired primary `<svg id="hyg-star-dome-svg">` path.
    ///
    /// When the GPU-instanced 3D `stellar_octree` renderer is available (default), this
    /// keeps `#hyg-star-dome-svg` empty and hidden (`display:none; data-renderer="retired-gpu-octree-primary"`).
    /// Only when GPU rendering is unavailable does it emit an optional accessibility ARIA fallback.
    #[cfg(target_arch = "wasm32")]
    pub fn render_overlay_dom(
        &mut self,
        active: bool,
        opacity: f32,
        yaw: f32,
        pitch: f32,
        show_labels: bool,
    ) {
        let clamped_opacity = if opacity.is_finite() {
            opacity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let gpu_primary = self.gpu_star_renderer_active
            && crate::runtime::stellar_octree::is_gpu_renderer_available();
        let effective_active = active && clamped_opacity > 0.01 && !gpu_primary;

        let Some(win) = web_sys::window() else {
            return;
        };
        let Some(doc) = win.document() else {
            return;
        };
        let width = win
            .inner_width()
            .ok()
            .and_then(|v| v.as_f64())
            .filter(|w| w.is_finite() && *w > 0.0)
            .unwrap_or(1280.0) as f32;
        let height = win
            .inner_height()
            .ok()
            .and_then(|v| v.as_f64())
            .filter(|h| h.is_finite() && *h > 0.0)
            .unwrap_or(720.0) as f32;

        if gpu_primary {
            if let Some(existing) = doc.get_element_by_id(HYG_STAR_DOME_SVG_ID) {
                existing.set_text_content(None);
                let _ = existing.set_attribute(
                    "style",
                    "position:fixed;inset:0;width:100%;height:100%;z-index:1;pointer-events:none;display:none;",
                );
                let _ = existing.set_attribute("data-renderer", "retired-gpu-octree-primary");
                let _ = existing.set_attribute("aria-hidden", "true");
            }
            self.last_render = Some(DomeRenderCache {
                active: false,
                yaw,
                pitch,
                show_labels,
                opacity: clamped_opacity,
                width,
                height,
            });
            return;
        }

        let unchanged = self.last_render.as_ref().is_some_and(|prev| {
            prev.active == effective_active
                && (!effective_active
                    || (prev.show_labels == show_labels
                        && (prev.yaw - yaw).abs() <= ANGLE_CHANGE_THRESHOLD_RAD
                        && (prev.pitch - pitch).abs() <= ANGLE_CHANGE_THRESHOLD_RAD
                        && (prev.opacity - clamped_opacity).abs() <= 0.01
                        && (prev.width - width).abs() <= 1.0
                        && (prev.height - height).abs() <= 1.0))
        });
        if unchanged {
            return;
        }

        const SVG_NS: &str = "http://www.w3.org/2000/svg";
        let svg = if let Some(existing) = doc.get_element_by_id(HYG_STAR_DOME_SVG_ID) {
            existing
        } else {
            if !effective_active {
                self.last_render = Some(DomeRenderCache {
                    active: false,
                    yaw,
                    pitch,
                    show_labels,
                    opacity: clamped_opacity,
                    width,
                    height,
                });
                return;
            }
            let Ok(el) = doc.create_element_ns(Some(SVG_NS), "svg") else {
                return;
            };
            el.set_id(HYG_STAR_DOME_SVG_ID);
            let _ = el.set_attribute("aria-hidden", "true");
            if let Some(body) = doc.body() {
                let first = body.first_child();
                let _ = body.insert_before(&el, first.as_ref());
            }
            el
        };

        if !effective_active {
            let _ = svg.set_attribute(
                "style",
                "position:fixed;inset:0;width:100%;height:100%;z-index:1;pointer-events:none;display:none;",
            );
            svg.set_text_content(None);
            self.last_render = Some(DomeRenderCache {
                active: false,
                yaw,
                pitch,
                show_labels,
                opacity: clamped_opacity,
                width,
                height,
            });
            return;
        }

        let _ = svg.set_attribute("viewBox", &format!("0 0 {width:.0} {height:.0}"));
        let _ = svg.set_attribute("preserveAspectRatio", "none");
        let _ = svg.set_attribute("role", "img");
        let _ = svg.set_attribute("data-renderer", "accessibility-aria-fallback");
        let _ = svg.set_attribute("aria-hidden", "false");
        let aspect = (width / height.max(1.0)).max(0.05);
        let _ = svg.set_attribute("aria-label", &self.aria_fallback_summary(yaw, pitch, aspect));
        let _ = svg.set_attribute(
            "style",
            &format!(
                "position:fixed;inset:0;width:100%;height:100%;z-index:1;pointer-events:none;mix-blend-mode:screen;opacity:{clamped_opacity:.3};"
            ),
        );
        svg.set_text_content(None);

        let w64 = width as f64;
        let h64 = height as f64;

        for seg in self.project_constellation_segments(yaw, pitch, aspect, HYG_DEFAULT_FOV_Y_RAD) {
            if let Ok(line) = doc.create_element_ns(Some(SVG_NS), "line") {
                let _ = line.set_attribute("x1", &format!("{:.1}", seg.x1_norm * w64));
                let _ = line.set_attribute("y1", &format!("{:.1}", seg.y1_norm * h64));
                let _ = line.set_attribute("x2", &format!("{:.1}", seg.x2_norm * w64));
                let _ = line.set_attribute("y2", &format!("{:.1}", seg.y2_norm * h64));
                let _ = line.set_attribute("stroke", "#8cb8ff");
                let _ = line.set_attribute("stroke-opacity", "0.36");
                let _ = line.set_attribute("stroke-width", "1");
                let _ = line.set_attribute("stroke-dasharray", "3 4");
                let _ = line.set_attribute("data-constellation", seg.constellation);
                let _ = svg.append_child(&line);
            }
        }

        for star in self.project_visible_stars(yaw, pitch, aspect, HYG_DEFAULT_FOV_Y_RAD) {
            let sx = star.x_norm * w64;
            let sy = star.y_norm * h64;
            if let Ok(circle) = doc.create_element_ns(Some(SVG_NS), "circle") {
                let _ = circle.set_attribute("cx", &format!("{sx:.1}"));
                let _ = circle.set_attribute("cy", &format!("{sy:.1}"));
                let _ = circle.set_attribute("r", &format!("{:.2}", star.radius_px));
                let _ = circle.set_attribute("fill", star.rgb_hex);
                let fill_opacity = if star.visual_magnitude <= 1.0 {
                    "0.95"
                } else {
                    "0.82"
                };
                let _ = circle.set_attribute("fill-opacity", fill_opacity);
                let _ = circle.set_attribute("data-hip", &star.hip_id.to_string());
                let _ = svg.append_child(&circle);
            }
            if show_labels && star.show_label {
                if let Ok(label) = doc.create_element_ns(Some(SVG_NS), "text") {
                    let _ = label.set_attribute("x", &format!("{:.1}", sx + star.radius_px + 4.0));
                    let _ = label.set_attribute("y", &format!("{:.1}", sy + 3.0));
                    let _ = label.set_attribute("fill", star.rgb_hex);
                    let _ = label.set_attribute("fill-opacity", "0.78");
                    let _ = label.set_attribute("font-size", "10");
                    let _ = label.set_attribute(
                        "font-family",
                        "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace",
                    );
                    label.set_text_content(Some(&star.iau_name));
                    let _ = svg.append_child(&label);
                }
            }
        }

        self.last_render = Some(DomeRenderCache {
            active: true,
            yaw,
            pitch,
            show_labels,
            opacity: clamped_opacity,
            width,
            height,
        });
    }
}

struct SkyCameraBasis {
    forward: [f64; 3],
    right: [f64; 3],
    up: [f64; 3],
    tan_half_fov_y: f64,
    tan_half_fov_x: f64,
}

impl SkyCameraBasis {
    fn new(yaw: f32, pitch: f32, aspect: f32, fov_y_rad: f32) -> Self {
        let forward = camera_scene_forward_unit_vec(yaw, pitch);
        let world_up = [0.0, 1.0, 0.0];
        let right = normalize3(cross3(forward, world_up), [1.0, 0.0, 0.0]);
        let up = normalize3(cross3(right, forward), [0.0, 1.0, 0.0]);
        let fov = if fov_y_rad.is_finite() && fov_y_rad > 0.05 && fov_y_rad < std::f32::consts::PI
        {
            fov_y_rad as f64
        } else {
            HYG_DEFAULT_FOV_Y_RAD as f64
        };
        let safe_aspect = if aspect.is_finite() && aspect > 0.05 {
            aspect as f64
        } else {
            16.0 / 9.0
        };
        let tan_half_fov_y = (fov * 0.5).tan();
        let tan_half_fov_x = tan_half_fov_y * safe_aspect;
        Self {
            forward,
            right,
            up,
            tan_half_fov_y,
            tan_half_fov_x,
        }
    }

    fn project_icrf(&self, icrf_unit: [f64; 3], ndc_margin: f64) -> Option<(f64, f64, f64, f64)> {
        let dir_scene = icrf_vec_to_scene_vec(icrf_unit);
        let z = dot3(dir_scene, self.forward);
        if !z.is_finite() || z <= 1e-4 {
            return None;
        }
        let x = dot3(dir_scene, self.right);
        let y = dot3(dir_scene, self.up);
        let ndc_x = (x / z) / self.tan_half_fov_x;
        let ndc_y = (y / z) / self.tan_half_fov_y;
        if !ndc_x.is_finite()
            || !ndc_y.is_finite()
            || ndc_x.abs() > ndc_margin
            || ndc_y.abs() > ndc_margin
        {
            return None;
        }
        let x_norm = ndc_x * 0.5 + 0.5;
        let y_norm = 0.5 - ndc_y * 0.5;
        Some((x_norm, y_norm, ndc_x, ndc_y))
    }
}

#[inline]
fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalize3(v: [f64; 3], fallback: [f64; 3]) -> [f64; 3] {
    let len = dot3(v, v).sqrt();
    if len > 1e-12 && len.is_finite() {
        [v[0] / len, v[1] / len, v[2] / len]
    } else {
        fallback
    }
}
