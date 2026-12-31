// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! HYG v4.2 star catalog types, fallback navigational seed, and Q42 QuinIndex loader
//! retaining full 3D Cartesian parsec coordinates (`hygX_pc`, `hygY_pc`, `hygZ_pc`).

use crate::runtime::knowledge::{admit, QuinIndex};
use crate::runtime::ocs_frames::ra_dec_deg_to_icrf_unit;

/// Served Q42VOL v4 catalog of HYG v4.2 & Hipparcos navigational bright stars.
pub const HYG_VOLUME_URL: &str = "/data/ewm/space-camp/hyg-bright-stars.q42";
/// DOM id for the pointer-events-none SVG overlay behind the HUD.
pub const HYG_STAR_DOME_SVG_ID: &str = "hyg-star-dome-svg";
/// Default vertical FOV (45°, matching `CAMERA_TAN_HALF_FOV = tan(22.5°)`).
pub const HYG_DEFAULT_FOV_Y_RAD: f32 = std::f32::consts::FRAC_PI_4;

pub(super) const OCS_NS: &str = "https://webizen.au/ontology/ocs#";
pub(super) const RDF_TYPE_IRI: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
pub(super) const RDFS_LABEL_IRI: &str = "http://www.w3.org/2000/01/rdf-schema#label";
pub(super) const NAV_STAR_CLASS: &str = "https://webizen.au/ontology/ocs#NavigationalStar";
pub(super) const STAR_SUBJECT_PREFIX: &str = "did:q42:star:";
pub(super) const ANGLE_CHANGE_THRESHOLD_RAD: f32 = 0.002;

/// Canonical navigational constellation segments: Southern Cross (`Cru`) and Pointers (`Cen`).
pub(super) const CONSTELLATION_SEGMENTS: &[(u32, u32, &str)] = &[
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
    pub hyg_pos_pc: [f64; 3],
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
pub(super) struct DomeRenderCache {
    pub(super) active: bool,
    pub(super) yaw: f32,
    pub(super) pitch: f32,
    pub(super) show_labels: bool,
    pub(super) opacity: f32,
    pub(super) width: f32,
    pub(super) height: f32,
}

/// HYG v4.2 star catalog feeding the GPU 3D `stellar_octree` (with SVG retired to
/// accessibility-only fallback when GPU rendering is unavailable).
#[derive(Clone, Debug)]
pub struct HygStarDome {
    pub stars: Vec<HygStar>,
    pub(super) gpu_star_renderer_active: bool,
    pub(super) last_render: Option<DomeRenderCache>,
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
            .map(|&(hip_id, name, con, ra_deg, dec_deg, mag, bv, dist_pc)| {
                let icrf_unit = ra_dec_deg_to_icrf_unit(ra_deg, dec_deg);
                HygStar {
                    id: format!("{STAR_SUBJECT_PREFIX}hip-{hip_id}"),
                    hip_id,
                    iau_name: name.to_string(),
                    constellation: con.to_string(),
                    ra_deg,
                    dec_deg,
                    visual_magnitude: mag,
                    bv_color_index: bv,
                    distance_pc: dist_pc,
                    hyg_pos_pc: [
                        icrf_unit[0] * dist_pc,
                        icrf_unit[1] * dist_pc,
                        icrf_unit[2] * dist_pc,
                    ],
                    usri: format!("urn:omni:v1:physical:observable:standard:star:hip-{hip_id}"),
                    icrf_unit,
                }
            })
            .collect();
        stars.sort_by(|a, b| {
            a.visual_magnitude
                .total_cmp(&b.visual_magnitude)
                .then_with(|| a.id.cmp(&b.id))
        });
        Self {
            stars,
            gpu_star_renderer_active: true,
            last_render: None,
        }
    }

    /// True when the GPU-instanced 3D `stellar_octree` renderer is primary (SVG retired).
    pub fn gpu_star_renderer_active(&self) -> bool {
        self.gpu_star_renderer_active
    }

    /// Enable or disable the accessibility-only SVG fallback when GPU is unavailable.
    pub fn set_gpu_star_renderer_active(&mut self, active: bool) {
        self.gpu_star_renderer_active = active;
        self.last_render = None;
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
            let constellation =
                quin_text(idx, &subj, &format!("{OCS_NS}constellation")).unwrap_or_default();
            let visual_magnitude =
                quin_f64(idx, &subj, &format!("{OCS_NS}visualMagnitude")).unwrap_or(2.5);
            let bv_color_index =
                quin_f64(idx, &subj, &format!("{OCS_NS}bvColorIndex")).unwrap_or(0.0);
            let distance_pc =
                quin_f64(idx, &subj, &format!("{OCS_NS}distancePc")).unwrap_or(10.0);
            let icrf_unit = ra_dec_deg_to_icrf_unit(ra_deg, dec_deg);
            let hyg_pos_pc = match (
                quin_f64(idx, &subj, &format!("{OCS_NS}hygX_pc")),
                quin_f64(idx, &subj, &format!("{OCS_NS}hygY_pc")),
                quin_f64(idx, &subj, &format!("{OCS_NS}hygZ_pc")),
            ) {
                (Some(hx), Some(hy), Some(hz)) => [hx, hy, hz],
                _ => [
                    icrf_unit[0] * distance_pc,
                    icrf_unit[1] * distance_pc,
                    icrf_unit[2] * distance_pc,
                ],
            };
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
                hyg_pos_pc,
                usri,
                icrf_unit,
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
            gpu_star_renderer_active: true,
            last_render: None,
        }
    }

    /// Admit raw `hyg-bright-stars.q42` bytes via `PoetSnapshot::admit_q42_slice` and build the dome.
    pub fn from_q42_bytes(bytes: &[u8]) -> Result<Self, String> {
        let mut host = qualia_core_db::vibe_host::PoetSnapshot::default();
        admit(&mut host, bytes, "space-camp", "hyg-bright-stars.q42")?;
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
