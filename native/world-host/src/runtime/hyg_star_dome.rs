//! 3D HYG v4.2 Navigational Star Dome & Southern Cross / Pointers Overlay.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Projects HYG v4.2 stars admitted from `/data/ewm/space-camp/hyg-bright-stars.q42`
//! (with an immediate 17-star navigational seed while `.q42` streams in) using the
//! exact shared sky basis in `ocs_frames::camera_icrf_unit_vec`.

#![allow(dead_code)]

use super::knowledge::QuinIndex;
use super::ocs_frames::{
    camera_scene_forward_unit_vec, icrf_vec_to_scene_vec, ra_dec_deg_to_icrf_unit,
};
use std::collections::BTreeMap;

/// Served Q42VOL v4 catalog of HYG v4.2 & Hipparcos navigational bright stars.
pub const HYG_VOLUME_URL: &str = "/data/ewm/space-camp/hyg-bright-stars.q42";
/// DOM id for the pointer-events-none SVG overlay behind the HUD.
pub const HYG_STAR_DOME_SVG_ID: &str = "hyg-star-dome-svg";
/// Default vertical FOV (45°, matching `CAMERA_TAN_HALF_FOV = tan(22.5°)`).
pub const HYG_DEFAULT_FOV_Y_RAD: f32 = std::f32::consts::FRAC_PI_4;

const OCS_NS: &str = "https://webizen.au/ontology/ocs#";
const RDF_TYPE_IRI: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const RDFS_LABEL_IRI: &str = "http://www.w3.org/2000/01/rdf-schema#label";
const NAV_STAR_CLASS: &str = "https://webizen.au/ontology/ocs#NavigationalStar";
const STAR_SUBJECT_PREFIX: &str = "did:q42:star:";
const ANGLE_CHANGE_THRESHOLD_RAD: f32 = 0.002;

/// Canonical navigational constellation segments: Southern Cross (`Cru`) and Pointers (`Cen`).
const CONSTELLATION_SEGMENTS: &[(u32, u32, &str)] = &[
    // Crux vertical bar: Acrux (HIP 60718) <-> Gacrux (HIP 61084)
    (60718, 61084, "Cru"),
    // Crux horizontal bar: Mimosa (HIP 62434) <-> Imai (HIP 59747)
    (62434, 59747, "Cru"),
    // Pointers: Rigil Kentaurus (HIP 71683) <-> Hadar (HIP 68702)
    (71683, 68702, "Cen"),
];

/// Single HYG v4.2 navigational star in ICRF J2000 coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct HygStar {
    pub id: String,
    pub hip_id: u32,
    pub iau_name: String,
    pub constellation: String,
    pub ra_deg: f64,
    pub dec_deg: f64,
    pub visual_magnitude: f64,
    pub bv_color_index: f64,
    pub distance_pc: f64,
    pub usri: String,
    pub icrf_unit: [f64; 3],
}

/// Screen-projected navigational star ready for SVG/canvas rendering.
#[derive(Clone, Debug, PartialEq)]
pub struct ProjectedStar {
    pub id: String,
    pub hip_id: u32,
    pub iau_name: String,
    pub constellation: String,
    pub x_norm: f64,
    pub y_norm: f64,
    pub ndc_x: f64,
    pub ndc_y: f64,
    pub visual_magnitude: f64,
    pub bv_color_index: f64,
    pub rgb_hex: &'static str,
    pub radius_px: f64,
    pub show_label: bool,
}

/// Screen-projected constellation guide line segment.
#[derive(Clone, Debug, PartialEq)]
pub struct ProjectedConstellationSegment {
    pub constellation: &'static str,
    pub from_hip: u32,
    pub to_hip: u32,
    pub x1_norm: f64,
    pub y1_norm: f64,
    pub x2_norm: f64,
    pub y2_norm: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct DomeRenderCache {
    active: bool,
    yaw: f32,
    pitch: f32,
    show_labels: bool,
    opacity: f32,
    width: f32,
    height: f32,
}

/// 3D HYG v4.2 navigational star dome backed by `hyg-bright-stars.q42` and a fallback seed.
#[derive(Clone, Debug)]
pub struct HygStarDome {
    pub stars: Vec<HygStar>,
    last_render: Option<DomeRenderCache>,
}

impl Default for HygStarDome {
    fn default() -> Self {
        Self::fallback_seed()
    }
}

impl HygStarDome {
    /// Immediate 17-star navigational seed (16 brightest stars + Imai for the complete
    /// Southern Cross `Cru` crossbar) so stars render immediately while `.q42` streams in.
    pub fn fallback_seed() -> Self {
        const SEED: &[(u32, &str, &str, f64, f64, f64, f64, f64)] = &[
            (32349, "Sirius", "CMa", 101.287215, -16.716116, -1.44, 0.009, 2.6371),
            (30438, "Canopus", "Car", 95.987925, -52.69566, -0.62, 0.164, 94.7867),
            (69673, "Arcturus", "Boo", 213.91545, 19.18241, -0.05, 1.239, 11.2575),
            (71683, "Rigil Kentaurus", "Cen", 219.911475, -60.833976, -0.01, 0.71, 1.3248),
            (91262, "Vega", "Lyr", 279.2346, 38.783692, 0.03, -0.001, 7.6787),
            (24436, "Rigel", "Ori", 78.63447, -8.20164, 0.18, -0.03, 264.5503),
            (7588, "Achernar", "Eri", 24.42834, -57.236757, 0.45, -0.158, 42.7533),
            (27989, "Betelgeuse", "Ori", 88.792935, 7.407063, 0.45, 1.5, 152.6718),
            (68702, "Hadar", "Cen", 210.955935, -60.373039, 0.61, -0.231, 120.1923),
            (60718, "Acrux", "Cru", 186.649665, -63.099092, 0.77, -0.243, 98.7167),
            (21421, "Aldebaran", "Tau", 68.980155, 16.509301, 0.87, 1.538, 20.4332),
            (65474, "Spica", "Vir", 201.298245, -11.161322, 0.98, -0.235, 76.5697),
            (80763, "Antares", "Sco", 247.35192, -26.432002, 1.06, 1.865, 169.7793),
            (113368, "Fomalhaut", "PsA", 344.41257, -29.622236, 1.17, 0.145, 7.7036),
            (62434, "Mimosa", "Cru", 191.930385, -59.688764, 1.25, -0.238, 85.3971),
            (61084, "Gacrux", "Cru", 187.791435, -57.113212, 1.59, 1.6, 27.1518),
            (59747, "Imai", "Cru", 183.786330, -58.748929, 2.79, -0.228, 105.7082),
        ];

        let mut stars: Vec<HygStar> = SEED
            .iter()
            .map(|&(hip_id, name, con, ra_deg, dec_deg, mag, bv, dist_pc)| HygStar {
                id: format!("{STAR_SUBJECT_PREFIX}hip-{hip_id}"),
                hip_id,
                iau_name: name.to_string(),
                constellation: con.to_string(),
                ra_deg,
                dec_deg,
                visual_magnitude: mag,
                bv_color_index: bv,
                distance_pc: dist_pc,
                usri: format!("urn:omni:v1:physical:observable:standard:star:hip-{hip_id}"),
                icrf_unit: ra_dec_deg_to_icrf_unit(ra_deg, dec_deg),
            })
            .collect();
        stars.sort_by(|a, b| {
            a.visual_magnitude
                .total_cmp(&b.visual_magnitude)
                .then_with(|| a.id.cmp(&b.id))
        });
        Self {
            stars,
            last_render: None,
        }
    }

    /// Parse `did:q42:star:hip-*` navigational stars from an admitted Q42 [`QuinIndex`].
    pub fn from_quin_index(idx: &QuinIndex) -> Self {
        let mut subjects: Vec<String> = Vec::new();
        for ((s, p), objs) in &idx.index {
            let bare_s = strip_angle_brackets(s);
            let bare_p = strip_angle_brackets(p);
            let is_star_type = bare_p == RDF_TYPE_IRI
                && objs.iter().any(|o| strip_angle_brackets(o) == NAV_STAR_CLASS);
            let is_star_prefix = bare_s.starts_with(STAR_SUBJECT_PREFIX);
            if (is_star_type || is_star_prefix)
                && !bare_s.is_empty()
                && !subjects.iter().any(|existing| existing == bare_s)
            {
                subjects.push(bare_s.to_string());
            }
        }
        subjects.sort();

        let mut stars = Vec::new();
        for subj in subjects {
            let Some(ra_deg) = quin_f64(idx, &subj, &format!("{OCS_NS}raDeg")) else {
                continue;
            };
            let Some(dec_deg) = quin_f64(idx, &subj, &format!("{OCS_NS}decDeg")) else {
                continue;
            };
            let iau_name = quin_text(idx, &subj, &format!("{OCS_NS}iauName"))
                .or_else(|| quin_text(idx, &subj, RDFS_LABEL_IRI))
                .unwrap_or_else(|| subj.clone());
            let constellation = quin_text(idx, &subj, &format!("{OCS_NS}constellation"))
                .unwrap_or_default();
            let visual_magnitude =
                quin_f64(idx, &subj, &format!("{OCS_NS}visualMagnitude")).unwrap_or(2.5);
            let bv_color_index =
                quin_f64(idx, &subj, &format!("{OCS_NS}bvColorIndex")).unwrap_or(0.0);
            let distance_pc =
                quin_f64(idx, &subj, &format!("{OCS_NS}distancePc")).unwrap_or(10.0);
            let usri = quin_text(idx, &subj, &format!("{OCS_NS}usri")).unwrap_or_else(|| {
                let tail = subj.strip_prefix(STAR_SUBJECT_PREFIX).unwrap_or(&subj);
                format!("urn:omni:v1:physical:observable:standard:star:{tail}")
            });
            let hip_id = quin_f64(idx, &subj, &format!("{OCS_NS}hipId"))
                .filter(|v| *v >= 0.0)
                .map(|v| v.round() as u32)
                .or_else(|| parse_hip_from_subject(&subj))
                .unwrap_or(0);

            stars.push(HygStar {
                id: subj,
                hip_id,
                iau_name,
                constellation,
                ra_deg,
                dec_deg,
                visual_magnitude,
                bv_color_index,
                distance_pc,
                usri,
                icrf_unit: ra_dec_deg_to_icrf_unit(ra_deg, dec_deg),
            });
        }

        if stars.is_empty() {
            return Self::fallback_seed();
        }
        stars.sort_by(|a, b| {
            a.visual_magnitude
                .total_cmp(&b.visual_magnitude)
                .then_with(|| a.id.cmp(&b.id))
        });
        Self {
            stars,
            last_render: None,
        }
    }

    /// Admit raw `hyg-bright-stars.q42` bytes via `PoetSnapshot::admit_q42_slice` and build the dome.
    pub fn from_q42_bytes(bytes: &[u8]) -> Result<Self, String> {
        let mut host = qualia_core_db::vibe_host::PoetSnapshot::default();
        super::knowledge::admit(&mut host, bytes, "space-camp", "hyg-bright-stars.q42")?;
        let idx = QuinIndex::from_host(&host)?;
        Ok(Self::from_quin_index(&idx))
    }

    /// Map stellar B-V color index to a spectral RGB hex color.
    pub fn bv_to_rgb_hex(bv: f64) -> &'static str {
        if !bv.is_finite() {
            return "#f4f7ff";
        }
        if bv < 0.0 {
            "#9bb8ff"
        } else if bv < 0.45 {
            "#f4f7ff"
        } else if bv <= 1.2 {
            "#fff1cc"
        } else {
            "#ffb578"
        }
    }

    /// Compute SVG dot radius (pixels) from Hipparcos visual magnitude.
    pub fn star_radius_px(visual_magnitude: f64) -> f64 {
        let mag = if visual_magnitude.is_finite() {
            visual_magnitude.clamp(-1.6, 5.0)
        } else {
            2.5
        };
        (2.8 - mag * 0.55).clamp(1.1, 3.8)
    }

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
            let Some((x_norm, y_norm, ndc_x, ndc_y)) = basis.project_icrf(star.icrf_unit, 1.04) else {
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

    /// Render a lightweight pointer-events-none `<svg id="hyg-star-dome-svg">` behind the HUD
    /// (`z-index: 1; position: fixed; inset: 0; pointer-events: none;`).
    ///
    /// Updates the DOM only when `(active, yaw, pitch, show_labels)` changes (`yaw`/`pitch`
    /// threshold `> 0.002 rad`), opacity shifts materially (`> 0.01`), or the viewport resizes.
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
        let effective_active = active && clamped_opacity > 0.01;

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
        let _ = svg.set_attribute(
            "style",
            &format!(
                "position:fixed;inset:0;width:100%;height:100%;z-index:1;pointer-events:none;mix-blend-mode:screen;opacity:{clamped_opacity:.3};"
            ),
        );
        svg.set_text_content(None);

        let aspect = (width / height.max(1.0)).max(0.05);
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
        let fov = if fov_y_rad.is_finite() && fov_y_rad > 0.05 && fov_y_rad < std::f32::consts::PI {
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

fn strip_angle_brackets(s: &str) -> &str {
    s.trim()
        .strip_prefix('<')
        .and_then(|rest| rest.strip_suffix('>'))
        .unwrap_or(s.trim())
}

fn unquote_rdf_literal(raw: &str) -> String {
    let trimmed = raw.trim();
    let core = if let Some(rest) = trimmed.strip_prefix('"') {
        if let Some(end_quote) = rest.rfind('"') {
            &rest[..end_quote]
        } else {
            rest
        }
    } else {
        strip_angle_brackets(trimmed)
    };
    core.replace("\\\"", "\"").replace("\\\\", "\\")
}

fn quin_values(idx: &QuinIndex, subject: &str, pred_iri: &str) -> Vec<String> {
    let bare_s = strip_angle_brackets(subject);
    let ang_s = format!("<{bare_s}>");
    let bare_p = strip_angle_brackets(pred_iri);
    let ang_p = format!("<{bare_p}>");
    let mut out = Vec::new();
    for s_key in [bare_s, ang_s.as_str()] {
        for p_key in [bare_p, ang_p.as_str()] {
            if let Some(vals) = idx.index.get(&(s_key.to_string(), p_key.to_string())) {
                for v in vals {
                    if !out.iter().any(|existing| existing == v) {
                        out.push(v.clone());
                    }
                }
            }
        }
    }
    out
}

fn quin_text(idx: &QuinIndex, subject: &str, pred_iri: &str) -> Option<String> {
    quin_values(idx, subject, pred_iri)
        .into_iter()
        .next()
        .map(|v| unquote_rdf_literal(&v))
}

fn quin_f64(idx: &QuinIndex, subject: &str, pred_iri: &str) -> Option<f64> {
    quin_text(idx, subject, pred_iri)
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|n| n.is_finite())
}

fn parse_hip_from_subject(subject: &str) -> Option<u32> {
    subject
        .strip_prefix("did:q42:star:hip-")
        .and_then(|num| num.parse::<u32>().ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::ocs_frames::camera_icrf_unit_vec;

    #[test]
    fn fallback_seed_contains_sixteen_brightest_and_crux_pointers() {
        let dome = HygStarDome::fallback_seed();
        assert!(dome.stars.len() >= 16);
        for required in [
            "Sirius",
            "Canopus",
            "Rigil Kentaurus",
            "Hadar",
            "Acrux",
            "Mimosa",
            "Gacrux",
            "Imai",
            "Achernar",
            "Betelgeuse",
            "Rigel",
            "Vega",
            "Arcturus",
            "Antares",
            "Spica",
            "Fomalhaut",
            "Aldebaran",
        ] {
            assert!(
                dome.stars.iter().any(|s| s.iau_name == required),
                "missing seed star {required}"
            );
        }
    }

    #[test]
    fn bv_color_index_maps_to_expected_spectral_palette() {
        assert_eq!(HygStarDome::bv_to_rgb_hex(-0.243), "#9bb8ff");
        assert_eq!(HygStarDome::bv_to_rgb_hex(0.009), "#f4f7ff");
        assert_eq!(HygStarDome::bv_to_rgb_hex(0.71), "#fff1cc");
        assert_eq!(HygStarDome::bv_to_rgb_hex(1.538), "#ffb578");
    }

    #[test]
    fn from_quin_index_parses_hyg_star_triples() {
        let mut idx: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
        let subj = "<did:q42:star:hip-32349>";
        idx.insert(
            (subj.into(), format!("<{RDF_TYPE_IRI}>")),
            vec![format!("<{NAV_STAR_CLASS}>")],
        );
        idx.insert(
            (subj.into(), format!("<{OCS_NS}iauName>")),
            vec!["\"Sirius\"".into()],
        );
        idx.insert(
            (subj.into(), format!("<{OCS_NS}constellation>")),
            vec!["\"CMa\"".into()],
        );
        idx.insert(
            (subj.into(), format!("<{OCS_NS}raDeg>")),
            vec!["\"101.287215\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
        );
        idx.insert(
            (subj.into(), format!("<{OCS_NS}decDeg>")),
            vec!["\"-16.716116\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
        );
        idx.insert(
            (subj.into(), format!("<{OCS_NS}visualMagnitude>")),
            vec!["\"-1.44\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
        );
        idx.insert(
            (subj.into(), format!("<{OCS_NS}bvColorIndex>")),
            vec!["\"0.009\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
        );
        idx.insert(
            (subj.into(), format!("<{OCS_NS}distancePc>")),
            vec!["\"2.6371\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
        );
        idx.insert(
            (subj.into(), format!("<{OCS_NS}usri>")),
            vec!["\"urn:omni:v1:physical:observable:standard:star:hip-32349\"".into()],
        );

        let qi = QuinIndex {
            index: idx,
            rows: 9,
        };
        let dome = HygStarDome::from_quin_index(&qi);
        assert_eq!(dome.stars.len(), 1);
        let sirius = &dome.stars[0];
        assert_eq!(sirius.hip_id, 32349);
        assert_eq!(sirius.iau_name, "Sirius");
        assert_eq!(sirius.constellation, "CMa");
        assert!((sirius.ra_deg - 101.287215).abs() < 1e-6);
        assert!((sirius.dec_deg + 16.716116).abs() < 1e-6);
        assert!((sirius.visual_magnitude + 1.44).abs() < 1e-6);
        assert!((sirius.bv_color_index - 0.009).abs() < 1e-6);
    }

    #[test]
    fn shared_sky_basis_centers_acrux_and_projects_southern_cross_and_pointers() {
        let dome = HygStarDome::fallback_seed();
        let acrux = dome
            .stars
            .iter()
            .find(|s| s.iau_name == "Acrux")
            .expect("Acrux");

        // Derive camera (yaw, pitch) directly from Acrux's ICRF vector via inverse sky basis.
        let scene_fwd = icrf_vec_to_scene_vec(acrux.icrf_unit);
        let pitch = (-scene_fwd[1]).asin() as f32;
        let yaw = (-scene_fwd[0]).atan2(-scene_fwd[2]) as f32;

        // Verify camera_icrf_unit_vec matches Acrux's ICRF vector.
        let cam_icrf = camera_icrf_unit_vec(yaw, pitch);
        for i in 0..3 {
            assert!((cam_icrf[i] - acrux.icrf_unit[i]).abs() < 1e-5);
        }

        let visible = dome.project_visible_stars(yaw, pitch, 16.0 / 9.0, HYG_DEFAULT_FOV_Y_RAD);
        let proj_acrux = visible
            .iter()
            .find(|s| s.iau_name == "Acrux")
            .expect("Acrux visible");
        assert!((proj_acrux.x_norm - 0.5).abs() < 1e-4);
        assert!((proj_acrux.y_norm - 0.5).abs() < 1e-4);

        // Non-mirrored orientation check: Gacrux (Dec -57.1°) appears ABOVE Acrux (Dec -63.1°),
        // and Mimosa (East of Crux) appears to the LEFT of Imai when looking at the Southern sky.
        let proj_gacrux = visible
            .iter()
            .find(|s| s.iau_name == "Gacrux")
            .expect("Gacrux visible");
        let proj_mimosa = visible
            .iter()
            .find(|s| s.iau_name == "Mimosa")
            .expect("Mimosa visible");
        let proj_imai = visible
            .iter()
            .find(|s| s.iau_name == "Imai")
            .expect("Imai visible");
        assert!(proj_gacrux.y_norm < proj_acrux.y_norm);
        assert!(proj_mimosa.x_norm < proj_imai.x_norm);

        let segs =
            dome.project_constellation_segments(yaw, pitch, 16.0 / 9.0, HYG_DEFAULT_FOV_Y_RAD);
        assert!(segs.iter().any(|s| s.constellation == "Cru"));
        assert!(segs.iter().any(|s| s.constellation == "Cen"));
    }
}
