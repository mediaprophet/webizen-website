//! Temporal scales, cartridge exhibit hydration, and SVG/HTML helpers.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::fallback_exhibits::{ARCHIVAL_PLATES, TEMPORAL_EVENTS};
use serde::Deserialize;
use std::cell::RefCell;

pub(super) const STORIES_Q42_URL: &str =
    "/data/ewm/history-exhibit-01/vaults/stories_registry_v2.q42";
pub(super) const CORE_Q42_URL: &str =
    "/data/ewm/history-exhibit-01/vaults/australian_history_core_v1.q42";
pub(super) const PLATES_Q42_URL: &str =
    "/data/ewm/history-exhibit-01/vaults/georef_plates_v1.q42";
pub(super) const HISTORY_CARTRIDGE_URL: &str =
    "/data/ewm/cartridges/australian-history-1834.cartridge.q42.yaml";

pub(super) const RDFS_LABEL: &str = "http://www.w3.org/2000/01/rdf-schema#label";
pub(super) const DCTERMS_TITLE: &str = "http://purl.org/dc/terms/title";
pub(super) const DCTERMS_DESC: &str = "http://purl.org/dc/terms/description";
pub(super) const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
pub(super) const CIVICS_NS: &str = "https://history.civics.au/ns#";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TimeScale {
    Hours,
    Days,
    Months,
    Years,
    Decades,
    Centuries,
}

impl TimeScale {
    pub(super) fn bounds(self) -> (i64, i64, i64, i64, i64) {
        match self {
            Self::Hours => (0, 24, 1, 8, 16),
            Self::Days => (1, 86, 1, 56, 63),
            Self::Months => (1, 12, 1, 2, 4),
            Self::Years => (1827, 1866, 1, 1834, 1834),
            Self::Decades => (1820, 2020, 10, 1830, 1860),
            Self::Centuries => (1700, 2100, 100, 1800, 1900),
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Hours => "Hours",
            Self::Days => "Days",
            Self::Months => "Months",
            Self::Years => "Years",
            Self::Decades => "Decades",
            Self::Centuries => "Centuries",
        }
    }

    pub(super) fn format_val(self, v: i64) -> String {
        match self {
            Self::Hours => format!("{:02}:00", v.clamp(0, 24)),
            Self::Days => {
                let d = v.clamp(1, 86);
                if d <= 22 {
                    format!("{} Jan 1834", d + 9)
                } else if d <= 50 {
                    format!("{} Feb 1834", d - 22)
                } else if d <= 81 {
                    format!("{} Mar 1834", d - 50)
                } else {
                    format!("{} Apr 1834", d - 81)
                }
            }
            Self::Months => match v.clamp(1, 12) {
                1 => "Jan (Summer)".into(),
                2 => "Feb (Summer)".into(),
                3 => "Mar (Autumn Cool-Burn)".into(),
                4 => "Apr (Autumn Cool-Burn)".into(),
                5 => "May (Late Autumn)".into(),
                6 => "Jun (Winter Snow)".into(),
                7 => "Jul (Winter Snow)".into(),
                8 => "Aug (Blizzard Window)".into(),
                9 => "Sep (Spring Thaw)".into(),
                10 => "Oct (Spring Regrowth)".into(),
                11 => "Nov (Late Spring)".into(),
                _ => "Dec (Summer Dry)".into(),
            },
            Self::Years => format!("{v}"),
            Self::Decades => format!("{v}s"),
            Self::Centuries => format!("{v}–{}", v + 99),
        }
    }
}

pub(super) struct TemporalEventPin {
    pub date_label: &'static str,
    pub title: &'static str,
    pub year_start: i64,
    pub year_end: i64,
    pub target_xyz: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub summary: &'static str,
}

#[derive(Clone, Debug, Deserialize)]
pub(super) struct TemporalEventEntry {
    pub date_label: String,
    pub title: String,
    pub year_start: i64,
    pub year_end: i64,
    pub target_xyz: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub summary: String,
}

impl From<&TemporalEventPin> for TemporalEventEntry {
    fn from(p: &TemporalEventPin) -> Self {
        Self {
            date_label: p.date_label.to_string(),
            title: p.title.to_string(),
            year_start: p.year_start,
            year_end: p.year_end,
            target_xyz: p.target_xyz,
            yaw: p.yaw,
            pitch: p.pitch,
            zoom: p.zoom,
            summary: p.summary.to_string(),
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct StorySceneItem {
    pub id: String,
    pub title: String,
    pub desc: String,
    pub year: i64,
    pub track: String,
}

#[derive(Clone, Debug)]
pub(super) struct EpistemicClaimItem {
    pub id: String,
    pub label: String,
    pub status: String,
    pub source: String,
}

pub(super) struct ArchivalPlateSpec {
    pub title: &'static str,
    pub url: &'static str,
    pub source: &'static str,
    pub gis_bounds: &'static str,
    pub year: i64,
    pub target_xyz: [f32; 3],
    pub note: &'static str,
}

#[derive(Clone, Debug, Deserialize)]
pub(super) struct ArchivalPlateEntry {
    pub title: String,
    pub url: String,
    pub source: String,
    pub gis_bounds: String,
    pub year: i64,
    pub target_xyz: [f32; 3],
    pub note: String,
}

impl From<&ArchivalPlateSpec> for ArchivalPlateEntry {
    fn from(p: &ArchivalPlateSpec) -> Self {
        Self {
            title: p.title.to_string(),
            url: p.url.to_string(),
            source: p.source.to_string(),
            gis_bounds: p.gis_bounds.to_string(),
            year: p.year,
            target_xyz: p.target_xyz,
            note: p.note.to_string(),
        }
    }
}

thread_local! {
    static HYDRATED_EVENTS: RefCell<Option<Vec<TemporalEventEntry>>> = const { RefCell::new(None) };
    static HYDRATED_PLATES: RefCell<Option<Vec<ArchivalPlateEntry>>> = const { RefCell::new(None) };
}

pub(super) fn hydrate_from_cartridge_bytes(bytes: &[u8]) -> bool {
    let Ok(manifest) = webizen_cartridge::parse_manifest_bytes(bytes) else {
        return false;
    };
    if !manifest.temporal_events.is_empty() {
        let events = manifest
            .temporal_events
            .into_iter()
            .map(|e| TemporalEventEntry {
                date_label: e.date_label,
                title: e.title,
                year_start: e.year_start,
                year_end: e.year_end,
                target_xyz: e.target_xyz,
                yaw: e.yaw,
                pitch: e.pitch,
                zoom: e.zoom,
                summary: e.summary,
            })
            .collect();
        HYDRATED_EVENTS.with(|cell| *cell.borrow_mut() = Some(events));
    }
    if !manifest.archival_plates.is_empty() {
        let plates = manifest
            .archival_plates
            .into_iter()
            .map(|p| ArchivalPlateEntry {
                title: p.title,
                url: p.url,
                source: p.source,
                gis_bounds: p.gis_bounds,
                year: p.year,
                target_xyz: p.target_xyz,
                note: p.note,
            })
            .collect();
        HYDRATED_PLATES.with(|cell| *cell.borrow_mut() = Some(plates));
    }
    true
}

pub(super) fn resolve_temporal_events() -> Vec<TemporalEventEntry> {
    if let Some(events) = HYDRATED_EVENTS.with(|c| c.borrow().clone()) {
        if !events.is_empty() {
            return events;
        }
    }
    TEMPORAL_EVENTS.iter().map(TemporalEventEntry::from).collect()
}

pub(super) fn resolve_archival_plates() -> Vec<ArchivalPlateEntry> {
    if let Some(plates) = HYDRATED_PLATES.with(|c| c.borrow().clone()) {
        if !plates.is_empty() {
            return plates;
        }
    }
    ARCHIVAL_PLATES.iter().map(ArchivalPlateEntry::from).collect()
}

pub(super) fn encode_svg_uri_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 16);
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("%26amp%3B"),
            '<' => out.push_str("%26lt%3B"),
            '>' => out.push_str("%26gt%3B"),
            '"' => out.push_str("%27"),
            '\'' => out.push_str("%27"),
            '#' => out.push_str("%23"),
            '%' => out.push_str("%25"),
            ' ' => out.push_str("%20"),
            c if c.is_ascii_alphanumeric()
                || matches!(c, '-' | '_' | '.' | ':' | '/' | '(' | ')' | ',') =>
            {
                out.push(c)
            }
            c => {
                let mut buf = [0u8; 4];
                for &b in c.encode_utf8(&mut buf).as_bytes() {
                    out.push_str(&format!("%{b:02X}"));
                }
            }
        }
    }
    out
}

pub(super) fn build_plate_fallback_svg_uri(plate: &ArchivalPlateEntry) -> String {
    let title = encode_svg_uri_text(&plate.title);
    let bounds = encode_svg_uri_text(&plate.gis_bounds);
    let src = encode_svg_uri_text(&plate.source);
    let yr = plate.year;
    format!(
        "data:image/svg+xml;charset=utf-8,%3Csvg%20xmlns%3D%27http%3A//www.w3.org/2000/svg%27%20viewBox%3D%270%200%20420%20150%27%3E\
         %3Crect%20width%3D%27420%27%20height%3D%27150%27%20fill%3D%27%23131e24%27/%3E\
         %3Cg%20stroke%3D%27%23d4b874%27%20stroke-opacity%3D%270.18%27%20stroke-width%3D%271%27%3E\
         %3Cline%20x1%3D%270%27%20y1%3D%2737%27%20x2%3D%27420%27%20y2%3D%2737%27/%3E\
         %3Cline%20x1%3D%270%27%20y1%3D%2775%27%20x2%3D%27420%27%20y2%3D%2775%27/%3E\
         %3Cline%20x1%3D%270%27%20y1%3D%27112%27%20x2%3D%27420%27%20y2%3D%27112%27/%3E\
         %3Cline%20x1%3D%27105%27%20y1%3D%270%27%20x2%3D%27105%27%20y2%3D%27150%27/%3E\
         %3Cline%20x1%3D%27210%27%20y1%3D%270%27%20x2%3D%27210%27%20y2%3D%27150%27/%3E\
         %3Cline%20x1%3D%27315%27%20y1%3D%270%27%20x2%3D%27315%27%20y2%3D%27150%27/%3E\
         %3C/g%3E\
         %3Cpath%20d%3D%27M24%20118%20Q110%2076%20195%2092%20T388%2044%27%20fill%3D%27none%27%20stroke%3D%27%2368d8c0%27%20stroke-width%3D%272.2%27%20stroke-dasharray%3D%275%204%27/%3E\
         %3Crect%20x%3D%278%27%20y%3D%278%27%20width%3D%27404%27%20height%3D%27134%27%20rx%3D%278%27%20fill%3D%27none%27%20stroke%3D%27%23d4b874%27%20stroke-opacity%3D%270.45%27/%3E\
         %3Ctext%20x%3D%2720%27%20y%3D%2734%27%20fill%3D%27%23f3d285%27%20font-family%3D%27system-ui%2Csans-serif%27%20font-size%3D%2712%27%20font-weight%3D%27700%27%3EARCHIVAL%20GIS%20PLATE%20%C2%B7%20{yr}%3C/text%3E\
         %3Ctext%20x%3D%2720%27%20y%3D%2758%27%20fill%3D%27%23eef2ea%27%20font-family%3D%27Georgia%2Cserif%27%20font-size%3D%2713%27%20font-weight%3D%27700%27%3E{title}%3C/text%3E\
         %3Ctext%20x%3D%2720%27%20y%3D%2784%27%20fill%3D%27%238be9d3%27%20font-family%3D%27ui-monospace%2Cmonospace%27%20font-size%3D%2710.5%27%3E{bounds}%3C/text%3E\
         %3Ctext%20x%3D%2720%27%20y%3D%27126%27%20fill%3D%27%23c8d4cf%27%20font-family%3D%27system-ui%2Csans-serif%27%20font-size%3D%2710%27%3E{src}%3C/text%3E\
         %3C/svg%3E"
    )
}

pub(super) fn clean_rdf_label(s: &str) -> String {
    let trimmed = s.trim();
    if let Some(pos) = trimmed.rfind('@') {
        let lang = &trimmed[pos + 1..];
        if !lang.is_empty() && lang.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return trimmed[..pos].trim().to_string();
        }
    }
    trimmed.to_string()
}

pub(super) fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
