//! Native Rust/WASM Multi-Scale Spatio-Temporal Navigator, GIS-Aligned Archival Map Projection,
//! and Sealed Q42 Story & Epistemic Provenance Drawer.
//! Streams directly from `stories_registry_v2.q42`, `australian_history_core_v1.q42`,
//! and `georef_plates_v1.q42`. Zero authored JavaScript. Zero ad-hoc JSON.
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0 / Permissive Commons

use super::*;
use super::knowledge::{lex_text_pub, QuinIndex};
use std::cell::RefCell;
use std::rc::Rc;

const STORIES_Q42_URL: &str = "/data/ewm/history-exhibit-01/vaults/stories_registry_v2.q42";
const CORE_Q42_URL: &str = "/data/ewm/history-exhibit-01/vaults/australian_history_core_v1.q42";
const PLATES_Q42_URL: &str = "/data/ewm/history-exhibit-01/vaults/georef_plates_v1.q42";

const RDFS_LABEL: &str = "http://www.w3.org/2000/01/rdf-schema#label";
const DCTERMS_TITLE: &str = "http://purl.org/dc/terms/title";
const DCTERMS_DESC: &str = "http://purl.org/dc/terms/description";
const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const CIVICS_NS: &str = "https://history.civics.au/ns#";

#[derive(Clone, Copy, PartialEq, Eq)]
enum TimeScale {
    Hours,
    Days,
    Months,
    Years,
    Decades,
    Centuries,
}

impl TimeScale {
    fn bounds(self) -> (i64, i64, i64, i64, i64) {
        // (min, max, step, default_start, default_end)
        match self {
            Self::Hours => (0, 24, 1, 8, 16),
            Self::Days => (1, 86, 1, 56, 63), // 10 Jan .. 5 Apr 1834 (day 56 = 6 Mar Mt William, 60 = 10 Mar Kariwon)
            Self::Months => (1, 12, 1, 2, 4), // Feb..Apr expedition window
            Self::Years => (1827, 1866, 1, 1834, 1834),
            Self::Decades => (1820, 2020, 10, 1830, 1860),
            Self::Centuries => (1700, 2100, 100, 1800, 1900),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Hours => "Hours",
            Self::Days => "Days",
            Self::Months => "Months",
            Self::Years => "Years",
            Self::Decades => "Decades",
            Self::Centuries => "Centuries",
        }
    }

    fn format_val(self, v: i64) -> String {
        match self {
            Self::Hours => format!("{:02}:00", v.clamp(0, 24)),
            Self::Days => {
                // Day 1 = 10 Jan 1834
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

struct TemporalEventPin {
    date_label: &'static str,
    title: &'static str,
    year_start: i64,
    year_end: i64,
    target_xyz: [f32; 3],
    yaw: f32,
    pitch: f32,
    zoom: f32,
    summary: &'static str,
}

const TEMPORAL_EVENTS: &[TemporalEventPin] = &[
    TemporalEventPin {
        date_label: "1834-03-06",
        title: "Mt William / Alps",
        year_start: 1834,
        year_end: 1834,
        target_xyz: [-52.0, 24.0, -45.0],
        yaw: 0.72,
        pitch: 0.22,
        zoom: 46.0,
        summary: "6 Mar 1834 · Dr. John Lhotsky ascends Mt William (Snowy Mountains), sights Omeo plains to SSW, and records Ngarigu hydrographic intelligence of Lake Omeo.",
    },
    TemporalEventPin {
        date_label: "1834-03-10",
        title: "Kariwon Camp",
        year_start: 1834,
        year_end: 1834,
        target_xyz: [20.0, 4.6, 17.5],
        yaw: 0.58,
        pitch: 0.20,
        zoom: 24.0,
        summary: "10 Mar 1834 · Lhotsky's 1834 cart & expedition camp at Kariwon (Plato's Plains) on the Snowy River — no colonial huts or gaol exist yet.",
    },
    TemporalEventPin {
        date_label: "1834-08-28",
        title: "Monaro Blizzard",
        year_start: 1834,
        year_end: 1834,
        target_xyz: [-12.0, 12.0, -18.0],
        yaw: 0.35,
        pitch: 0.24,
        zoom: 38.0,
        summary: "28 Aug 1834 · Great Monaro Blizzard (4–15 ft snow) buries cattle across western alpine runs, exposing the lack of a known pass to Hume's country.",
    },
    TemporalEventPin {
        date_label: "1836",
        title: "McFarlane Huts",
        year_start: 1836,
        year_end: 1836,
        target_xyz: [-24.0, 5.8, 15.0],
        yaw: -0.55,
        pitch: 0.22,
        zoom: 24.0,
        summary: "1835–1836 · James Macfarlane, Hyland & Pendergasts drive stock overland from Kariwon to Omeo; vertical-slab huts with stone fireplaces rise on the terraces.",
    },
    TemporalEventPin {
        date_label: "1842",
        title: "Bilgalera & Arrowsmith",
        year_start: 1842,
        year_end: 1842,
        target_xyz: [56.0, 5.5, 40.0],
        yaw: -0.45,
        pitch: 0.20,
        zoom: 26.0,
        summary: "1842 · Arrowsmith London map engraves 'McFarlanes' at Lake Omeo linked to Twofold Bay / Bilgalera whaling & pastoral corridor.",
    },
    TemporalEventPin {
        date_label: "1858",
        title: "Omeo Log Gaol",
        year_start: 1858,
        year_end: 1866,
        target_xyz: [-33.0, 6.2, 11.0],
        yaw: 0.78,
        pitch: 0.22,
        zoom: 25.0,
        summary: "1858–1866 · Omeo Gold Rush era: the horizontal-log Omeo Gaol stands above Livingstone Creek alluvial diggings.",
    },
];

#[derive(Clone, Debug)]
struct StorySceneItem {
    id: String,
    title: String,
    desc: String,
    year: i64,
    track: String,
}

#[derive(Clone, Debug)]
struct EpistemicClaimItem {
    id: String,
    label: String,
    status: String,
    source: String,
}

struct ArchivalPlateSpec {
    title: &'static str,
    url: &'static str,
    source: &'static str,
    gis_bounds: &'static str,
    year: i64,
    target_xyz: [f32; 3],
    note: &'static str,
}

const ARCHIVAL_PLATES: &[ArchivalPlateSpec] = &[
    ArchivalPlateSpec {
        title: "Strzelecki 1840 — McFarlin's Station (Lake Omeo)",
        url: "https://raw.githubusercontent.com/WebCivics/australian-history/main/exhibits/beyond_the_limits_lhotsky_mcfarlane/assets/plates/mcfarlane_omeo_gippsland_cartography_p1_strzelecki1840_mcfarlins_sn.png",
        source: "House of Commons Paper 120 (9 Mar 1841, John Arrowsmith lithog.)",
        gis_bounds: "WGS84 -36.7636°, 147.6212° (Lake Omeo · McFarlins Sn)",
        year: 1840,
        target_xyz: [-24.0, 6.0, 15.0],
        note: "Primary cartographic proof engraving 'McFarlins Sn' and 'Irelands Sn' beside Lake Omeo SW of Mt Kosciusko.",
    },
    ArchivalPlateSpec {
        title: "Arrowsmith 1842 — Omeo, Monaro & Twofold Bay",
        url: "https://raw.githubusercontent.com/WebCivics/australian-history/main/exhibits/beyond_the_limits_lhotsky_mcfarlane/assets/plates/mcfarlane_omeo_gippsland_cartography_p1_arrowsmith1842_omeo_twofold.png",
        source: "John Arrowsmith, London (1842)",
        gis_bounds: "WGS84 -38.98° to -34.95°, 145.03°E to 154.19°E",
        year: 1842,
        target_xyz: [4.0, 8.0, 14.0],
        note: "Links 'McFarlanes' at Lake Omeo northeast across the Australian Alps to Moneroo Plains and Twofold Bay.",
    },
    ArchivalPlateSpec {
        title: "1848–1850 Monaro Squatting Runs Map",
        url: "https://raw.githubusercontent.com/WebCivics/australian-history/main/exhibits/beyond_the_limits_lhotsky_mcfarlane/assets/plates/mcfarlane_omeo_gippsland_cartography_p18_monaro_runs_1848_1850.png",
        source: "Cooma-Monaro Shire Thematic History (Plowman 2007, p. 18)",
        gis_bounds: "WGS84 -36.85°, 148.26° (Currawang / Delegate / Cooma)",
        year: 1848,
        target_xyz: [24.0, 5.5, 16.0],
        note: "Shows Currawang (Kariwon), Delegate, Mowamba, and William Bradley's consolidated Monaro runs.",
    },
    ArchivalPlateSpec {
        title: "Lhotsky 1834 — Kariwon Manuscript Field Notes",
        url: "https://raw.githubusercontent.com/WebCivics/australian-history/main/exhibits/beyond_the_limits_lhotsky_mcfarlane/assets/plates/lhotsky_1834_alps_expedition_corpus_p15_ms_notes_kariwon.png",
        source: "Dr. John Lhotsky MS Notes (10 Mar 1834, p. 197 Andrews ed.)",
        gis_bounds: "WGS84 -36.8524°, 148.2625° (Kariwon / Plato's Plains)",
        year: 1834,
        target_xyz: [20.0, 4.6, 17.5],
        note: "Unfiltered in-field entry: '10 March... arrived at Kariwon or Plato's plains 20 Miles from Mutong.'",
    },
    ArchivalPlateSpec {
        title: "Lhotsky 1834 — Statistical Return of 30 Menero Stations",
        url: "https://raw.githubusercontent.com/WebCivics/australian-history/main/exhibits/beyond_the_limits_lhotsky_mcfarlane/assets/plates/lhotsky_1834_alps_expedition_corpus_p1_stat_return_1834.png",
        source: "Lhotsky / Mr. Bath of Kuma (early 1834, p. 169)",
        gis_bounds: "WGS84 -36.23°, 149.13° (Kuma / Monaro 30 Runs)",
        year: 1834,
        target_xyz: [28.0, 5.2, 13.0],
        note: "Earliest quantitative census of pre-1836 Monaro squatting: 22,950 cattle & 39,800 sheep across 30 runs.",
    },
    ArchivalPlateSpec {
        title: "Oswald Brierly 1847 — Bilgalera / Twofold Bay",
        url: "https://raw.githubusercontent.com/WebCivics/australian-history/main/exhibits/beyond_the_limits_lhotsky_mcfarlane/assets/plates/bundian_way_and_chains_of_ponds_ecology_p7_brierly1847_bilgalera.png",
        source: "Oswald Brierly (1847)",
        gis_bounds: "WGS84 -37.08°, 149.90° (Twofold Bay / Bilgalera)",
        year: 1847,
        target_xyz: [56.0, 5.5, 40.0],
        note: "Coastal endpoint of the Bundian Way & Twofold Bay maritime-to-alpine whaling and pastoral corridor.",
    },
    ArchivalPlateSpec {
        title: "Bundian Way — First Peoples Alpine-to-Coast Route Maps",
        url: "https://raw.githubusercontent.com/WebCivics/australian-history/main/exhibits/beyond_the_limits_lhotsky_mcfarlane/assets/plates/bundian_way_and_chains_of_ponds_ecology_p3_bundian_route_maps.png",
        source: "Bundian Way & Chains of Ponds Ecology Dossier",
        gis_bounds: "WGS84 -36.46°, 148.26° → -37.08°, 149.90°",
        year: 1834,
        target_xyz: [0.0, 12.0, 0.0],
        note: "Ancient Aboriginal pathway from Targangal (Kosciuszko) via Monaro and Delegate to Bilgalera (Twofold Bay).",
    },
    ArchivalPlateSpec {
        title: "Strzelecki 1840 — Kosciuszko Geological Section",
        url: "https://raw.githubusercontent.com/WebCivics/australian-history/main/exhibits/beyond_the_limits_lhotsky_mcfarlane/assets/plates/bundian_way_and_chains_of_ponds_ecology_p9_strzelecki_kosciusko_section.png",
        source: "E. P. Strzelecki (1840)",
        gis_bounds: "WGS84 -36.456°, 148.263° (Mt Kosciuszko / Snowy Gorge)",
        year: 1840,
        target_xyz: [-52.0, 24.0, -45.0],
        note: "Alpine geological cross-section across the Kosciuszko Batholith and Snowy River watershed.",
    },
    ArchivalPlateSpec {
        title: "Andrews 1977 — Lhotsky 1834 Expedition Route Map",
        url: "https://raw.githubusercontent.com/WebCivics/australian-history/main/exhibits/beyond_the_limits_lhotsky_mcfarlane/assets/plates/lhotsky_1834_alps_expedition_corpus_p16_andrews1977_route_map.png",
        source: "Alan E. J. Andrews (1977/1979)",
        gis_bounds: "WGS84 -35.3° to -37.0°, 148.2°E to 149.2°E",
        year: 1834,
        target_xyz: [10.0, 10.0, 10.0],
        note: "Reconstruction of Lhotsky's Jan–Apr 1834 route from Limestone Plains across Monaro to Mt William & Pass Britannia.",
    },
    ArchivalPlateSpec {
        title: "Andrews — Lhotsky, McFarlane & Townsend Survey Routes",
        url: "https://raw.githubusercontent.com/WebCivics/australian-history/main/exhibits/beyond_the_limits_lhotsky_mcfarlane/assets/plates/mcfarlane_omeo_gippsland_cartography_p1_andrews_lhotsky_townsend_route.png",
        source: "Alan E. J. Andrews Critical Commentary",
        gis_bounds: "WGS84 -36.45° to -37.15°, 147.6°E to 148.9°E",
        year: 1842,
        target_xyz: [-15.0, 12.0, 0.0],
        note: "Overlays Lhotsky (1834), McFarlane/MacKillop (1835), Ryrie (1840), and Townsend's Main Range surveys (1842–47).",
    },
    ArchivalPlateSpec {
        title: "NLA Composite — 1834 Monaro Women's Song (ICIP Custody Notice)",
        url: "https://raw.githubusercontent.com/WebCivics/australian-history/main/exhibits/beyond_the_limits_lhotsky_mcfarlane/assets/plates/lhotsky_1834_menero_women_song_icip_p1_nla_composite.png",
        source: "National Library of Australia — Fail-Closed ICIP / TK–BC Custody",
        gis_bounds: "WGS84 Monaro Country (Ngarigu Custodianship)",
        year: 1834,
        target_xyz: [20.0, 5.0, 17.5],
        note: "Archival bibliographic record only. Ceremonial audio & performance remain fail-closed pending Ngarigu custodian authorization.",
    },
];

fn encode_svg_uri_text(raw: &str) -> String {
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
            c if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':' | '/' | '(' | ')' | ',') => out.push(c),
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

fn build_plate_fallback_svg_uri(plate: &ArchivalPlateSpec) -> String {
    let title = encode_svg_uri_text(plate.title);
    let bounds = encode_svg_uri_text(plate.gis_bounds);
    let src = encode_svg_uri_text(plate.source);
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

fn install_history_responsive_styles() {
    const STYLE_ID: &str = "history-dossier-responsive-style";
    const CSS: &str = concat!(
        "#history-epoch-bar { position: fixed; left: 16px; right: 176px; bottom: 122px; z-index: 26; max-height: calc(100dvh - 140px); }",
        "#history-story-drawer { position: fixed; top: 92px; left: 16px; max-height: calc(100dvh - 304px); width: min(460px, calc(100vw - 32px)); z-index: 30; }",
        "@media (min-width: 1080px) { body:has(#history-story-drawer:not([hidden])) #history-epoch-bar { left: 492px !important; right: 20px !important; transform: none !important; width: auto !important; max-width: calc(100vw - 512px) !important; } }",
        "@media (min-width: 821px) and (max-width: 1079px) { #history-story-drawer { max-height: calc(100dvh - 300px) !important; } }",
        "@media (max-width: 820px) {",
        "  #history-epoch-bar { left: 12px !important; right: 12px !important; bottom: 68px !important; max-width: calc(100vw - 24px) !important; max-height: min(36dvh, calc(100dvh - 128px)) !important; overflow-y: auto !important; padding: 6px 9px !important; }",
        "  #history-story-drawer { top: 86px !important; left: 12px !important; right: 12px !important; bottom: auto !important; width: auto !important; max-width: calc(100vw - 24px) !important; max-height: max(220px, min(60dvh, calc(100dvh - 172px))) !important; }",
        "}",
    );
    let d = doc();
    if d.get_element_by_id(STYLE_ID).is_some() {
        return;
    }
    if let Ok(style) = d.create_element("style") {
        style.set_id(STYLE_ID);
        style.set_text_content(Some(CSS));
        if let Some(head) = d.query_selector("head").ok().flatten() {
            let _ = head.append_child(&style);
        } else if let Some(root) = d.document_element() {
            let _ = root.append_child(&style);
        }
    }
}

fn clean_rdf_label(s: &str) -> String {
    let trimmed = s.trim();
    if let Some(pos) = trimmed.rfind('@') {
        let lang = &trimmed[pos + 1..];
        if !lang.is_empty() && lang.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return trimmed[..pos].trim().to_string();
        }
    }
    trimmed.to_string()
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn fly_camera_to(state: &Shared, target: [f32; 3], yaw: f32, pitch: f32, zoom: f32) {
    if let Ok(mut w_ref) = state.try_borrow_mut() {
        let w = &mut *w_ref;
        w.camera.target = target;
        w.camera.yaw = yaw;
        w.camera.pitch = pitch;
        w.camera.zoom = zoom;
        w.goal = w.camera.clone();
        let _ = super::set_camera(w);
    }
}

fn apply_time_band_to_world(state: &Shared, scale: TimeScale, v0: i64, v1: i64) {
    let (a, b) = if v0 <= v1 { (v0, v1) } else { (v1, v0) };
    let year_band = match scale {
        TimeScale::Hours | TimeScale::Days | TimeScale::Months => {
            super::instances::historical_epoch_band().unwrap_or((1834, 1834))
        }
        TimeScale::Years => (a, b),
        TimeScale::Decades => (a, b + 9),
        TimeScale::Centuries => (a, b + 99),
    };
    super::instances::set_historical_epoch_band(Some(year_band));
    let epoch_id = year_band.1.to_string();
    super::plenum_world::set_live_plenum_epoch(&epoch_id);
    super::hmc_physics::reset_live_epoch_fractures();
    super::instances::invalidate_fast_pack_cache();
    if let Ok(mut w_ref) = state.try_borrow_mut() {
        let w = &mut *w_ref;
        w.receipt["plenum_epoch"] = serde_json::json!({
            "band_start_year": year_band.0,
            "band_end_year": year_band.1,
            "active_epoch_id": epoch_id,
        });
        let _ = super::instances::bind(&mut w.portal, &w.scene, &w.upload, None);
        // Apply diurnal / seasonal lighting when scrubbing Hours or Months
        match scale {
            TimeScale::Hours => {
                let mid_h = (a + b) as f32 * 0.5;
                let elev = ((mid_h - 6.0) / 12.0 * std::f32::consts::PI).sin().clamp(0.08, 0.92);
                let az = ((mid_h - 12.0) / 12.0) * 1.1;
                w.portal.set_lighting(az.sin() * 0.6, elev, az.cos() * 0.5, 1.4 + elev * 1.1, 0.25 + (1.0 - elev) * 0.25);
            }
            TimeScale::Months => {
                let mid_m = (a + b) as f32 * 0.5;
                // Southern hemisphere: Jan=high sun, Jun/Jul=low winter sun
                let winter = ((mid_m - 1.0) / 12.0 * std::f32::consts::TAU).cos(); // +1 summer, -1 winter
                let elev = 0.48 + 0.24 * winter;
                w.portal.set_lighting(-0.46, elev, 0.44, 1.85 + 0.35 * winter, 0.30 - 0.05 * winter);
            }
            _ => {}
        }
    }
    let band_txt = format!(
        "Time-Band [{}]: {} → {} (3D world filtered to {}–{})",
        scale.label(),
        scale.format_val(a),
        scale.format_val(b),
        year_band.0,
        year_band.1
    );
    text("native-world-status", &band_txt);
    if let Some(el) = doc().get_element_by_id("st-band-readout") {
        el.set_text_content(Some(&format!(
            "{} → {}",
            scale.format_val(a),
            scale.format_val(b)
        )));
    }
    if let Some(badge) = doc().get_element_by_id("st-clock-badge") {
        let short = if a == b {
            scale.format_val(a)
        } else {
            format!("{}–{}", scale.format_val(a), scale.format_val(b))
        };
        badge.set_text_content(Some(&short));
    }
}

fn focus_gis_route_on_terrain(
    state: &Shared,
    title: &str,
    gis_bounds: &str,
    year: i64,
    xyz: [f32; 3],
) {
    apply_time_band_to_world(state, TimeScale::Years, year, year);
    fly_camera_to(state, xyz, 0.62, 0.28, 34.0);
    if let Some(d) = doc().get_element_by_id("history-story-drawer") {
        let _ = d.set_attribute("hidden", "");
    }
    text(
        "native-world-status",
        &format!("Following 3D terrain route & GIS survey: {title} [{gis_bounds}] · Year {year}"),
    );
}

pub(super) fn install_spatio_temporal_navigator(state: &Shared) -> Result<(), JsValue> {
    install_history_responsive_styles();
    let body = doc().body().ok_or_else(|| err("Document missing body"))?;
    let _ = body.set_attribute("data-historical-realm", "1");
    let nav = doc().create_element("section")?;
    nav.set_id("history-epoch-bar");
    nav.set_attribute("aria-label", "Multi-Scale Spatio-Temporal Navigator & Fire Ecology")?;
    nav.set_attribute(
        "style",
        "position:fixed;left:16px;right:176px;bottom:122px;max-height:calc(100dvh - 140px);z-index:26;display:flex;flex-direction:column;gap:5px;padding:7px 12px;border-radius:14px;background:rgba(11,19,23,0.90);border:1px solid rgba(212,184,116,0.38);backdrop-filter:blur(12px);font:600 11px/1.2 system-ui,sans-serif;color:#eef2ea;margin:0 auto;max-width:780px;",
    )?;

    let active_scale = Rc::new(RefCell::new(TimeScale::Years));

    // Row 1: Scale Selector + Dual-Handle Readout + Fire Ecology + Story Drawer Toggle
    let row1 = doc().create_element("div")?;
    row1.set_attribute(
        "style",
        "display:flex;flex-wrap:wrap;gap:4px;align-items:center;justify-content:space-between;",
    )?;

    let scales_wrap = doc().create_element("div")?;
    scales_wrap.set_attribute("style", "display:flex;gap:3px;align-items:center;")?;
    let scale_btn_style = "cursor:pointer;border:1px solid rgba(255,255,255,0.16);border-radius:999px;padding:3px 7px;background:rgba(255,255,255,0.06);color:#eef2ea;font:600 10.5px/1.1 system-ui,sans-serif;";

    // Row 2: Dual-End Range Sliders (Start T1 .. End T2)
    let row2 = doc().create_element("div")?;
    row2.set_attribute(
        "style",
        "display:flex;align-items:center;gap:8px;width:100%;",
    )?;
    let lbl_start = doc().create_element("span")?;
    lbl_start.set_attribute("style", "font-size:10.5px;color:#f3d285;white-space:nowrap;")?;
    lbl_start.set_text_content(Some("From:"));
    let slider_a = doc().create_element("input")?;
    slider_a.set_id("st-slider-start");
    slider_a.set_attribute("type", "range")?;
    slider_a.set_attribute("min", "1827")?;
    slider_a.set_attribute("max", "1866")?;
    slider_a.set_attribute("step", "1")?;
    slider_a.set_attribute("value", "1834")?;
    slider_a.set_attribute("aria-label", "Time-band start")?;
    slider_a.set_attribute("style", "flex:1;accent-color:#f3d285;cursor:pointer;")?;

    let readout = doc().create_element("span")?;
    readout.set_id("st-band-readout");
    readout.set_attribute(
        "style",
        "min-width:118px;text-align:center;padding:2px 8px;border-radius:999px;background:rgba(243,210,133,0.14);border:1px solid rgba(243,210,133,0.45);color:#f9e4a8;font:700 11px/1.2 ui-monospace,monospace;white-space:nowrap;",
    )?;
    readout.set_text_content(Some("1834 → 1834"));

    let lbl_end = doc().create_element("span")?;
    lbl_end.set_attribute("style", "font-size:10.5px;color:#f3d285;white-space:nowrap;")?;
    lbl_end.set_text_content(Some("To:"));
    let slider_b = doc().create_element("input")?;
    slider_b.set_id("st-slider-end");
    slider_b.set_attribute("type", "range")?;
    slider_b.set_attribute("min", "1827")?;
    slider_b.set_attribute("max", "1866")?;
    slider_b.set_attribute("step", "1")?;
    slider_b.set_attribute("value", "1834")?;
    slider_b.set_attribute("aria-label", "Time-band end")?;
    slider_b.set_attribute("style", "flex:1;accent-color:#68d8c0;cursor:pointer;")?;

    row2.append_child(&lbl_start)?;
    row2.append_child(&slider_a)?;
    row2.append_child(&readout)?;
    row2.append_child(&lbl_end)?;
    row2.append_child(&slider_b)?;

    // Wire dual sliders
    for sl_id in ["st-slider-start", "st-slider-end"] {
        let s = state.clone();
        let sc_rc = active_scale.clone();
        let el = if sl_id == "st-slider-start" { &slider_a } else { &slider_b };
        event(el.unchecked_ref(), "input", move |_| {
            let v0 = doc()
                .get_element_by_id("st-slider-start")
                .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
                .and_then(|i| i.value().parse::<i64>().ok())
                .unwrap_or(1834);
            let v1 = doc()
                .get_element_by_id("st-slider-end")
                .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
                .and_then(|i| i.value().parse::<i64>().ok())
                .unwrap_or(1834);
            apply_time_band_to_world(&s, *sc_rc.borrow(), v0, v1);
        })?;
    }

    // Wire scale buttons
    for sc in [
        TimeScale::Hours,
        TimeScale::Days,
        TimeScale::Months,
        TimeScale::Years,
        TimeScale::Decades,
        TimeScale::Centuries,
    ] {
        let btn = doc().create_element("button")?;
        btn.set_attribute("type", "button")?;
        btn.set_attribute("data-time-scale", sc.label())?;
        btn.set_attribute("style", scale_btn_style)?;
        btn.set_text_content(Some(sc.label()));
        let s = state.clone();
        let sc_rc = active_scale.clone();
        event(btn.unchecked_ref(), "click", move |_| {
            *sc_rc.borrow_mut() = sc;
            let (mn, mx, st, d0, d1) = sc.bounds();
            for (id, def) in [("st-slider-start", d0), ("st-slider-end", d1)] {
                if let Some(el) = doc().get_element_by_id(id) {
                    let _ = el.set_attribute("min", &mn.to_string());
                    let _ = el.set_attribute("max", &mx.to_string());
                    let _ = el.set_attribute("step", &st.to_string());
                    if let Ok(inp) = el.dyn_into::<web_sys::HtmlInputElement>() {
                        inp.set_value(&def.to_string());
                    }
                }
            }
            apply_time_band_to_world(&s, sc, d0, d1);
        })?;
        scales_wrap.append_child(&btn)?;
    }
    row1.append_child(&scales_wrap)?;

    // Fire-Ecology + Story/Maps + Minimize on right side of Row 1
    let right_wrap = doc().create_element("div")?;
    right_wrap.set_id("st-nav-right-wrap");
    right_wrap.set_attribute("style", "display:flex;gap:4px;align-items:center;flex-wrap:wrap;")?;
    for &(label, sun, ev, desc) in &[
        ("Unburnt Baseline", [-0.46f32, 0.62, 0.44, 2.05, 0.28], 0.25f32, "Unburnt Alpine-Monaro Woodland Simulation: modelled Eucalyptus pauciflora & pulvigera canopy under Snowy River alpine daylight."),
        ("Cool Burn", [-0.38f32, 0.42, 0.56, 1.85, 0.36], 0.05f32, "Indigenous Cultural Cool Burn (Circular Mosaic Lifecycle): [1] Low-intensity trickle ignition → [2] Wildlife escape corridor preserved → [3] Nutrient ash bed → [4] Fresh herb & tussock regrowth attracting kangaroos & wildlife."),
        ("Hot Bushfire", [-0.25f32, 0.22, 0.65, 2.65, 0.55], -0.35f32, "Hot Crown Bushfire: dense unburnt fuel load igniting Eucalyptus canopy under hot dry wind; wildlife flees valley slopes."),
    ] {
        let fb = doc().create_element("button")?;
        fb.set_attribute("type", "button")?;
        fb.set_attribute("style", scale_btn_style)?;
        fb.set_text_content(Some(label));
        let s = state.clone();
        let d_owned = desc.to_string();
        event(fb.unchecked_ref(), "click", move |_| {
            if let Ok(mut w) = s.try_borrow_mut() {
                w.portal.set_lighting(sun[0], sun[1], sun[2], sun[3], sun[4]);
                w.portal.set_exposure_compensation(ev);
            }
            text("native-world-status", &d_owned);
        })?;
        right_wrap.append_child(&fb)?;
    }
    // Minimize button on right side of Row 1
    let min_btn = doc().create_element("button")?;
    min_btn.set_id("st-nav-minimize");
    min_btn.set_attribute("type", "button")?;
    min_btn.set_attribute("title", "Minimize time navigator to animated clock")?;
    min_btn.set_attribute(
        "style",
        "cursor:pointer;border:1px solid rgba(243,210,133,0.45);border-radius:999px;padding:3px 8px;background:rgba(243,210,133,0.12);color:#f9e4a8;font:700 11px/1 system-ui,sans-serif;",
    )?;
    min_btn.set_text_content(Some("−"));
    event(min_btn.unchecked_ref(), "click", move |_| {
        if let Some(n) = doc().get_element_by_id("history-epoch-bar") {
            let _ = n.set_attribute("hidden", "");
        }
        if let Some(c) = doc().get_element_by_id("history-clock-minimized") {
            let _ = c.remove_attribute("hidden");
        }
    })?;
    right_wrap.append_child(&min_btn)?;
    row1.append_child(&right_wrap)?;

    // Row 3: Clickable Temporal Event Pins (Snap Time-Band + Fly to GIS Point)
    let row3 = doc().create_element("div")?;
    row3.set_attribute(
        "style",
        "display:flex;flex-wrap:wrap;gap:4px;align-items:center;justify-content:center;",
    )?;
    let pin_style = "cursor:pointer;white-space:nowrap;border:1px solid rgba(104,216,192,0.32);border-radius:999px;padding:3px 7px;background:rgba(104,216,192,0.08);color:#c7f5eb;font:600 10.5px/1.1 system-ui,sans-serif;";
    for ev_pin in TEMPORAL_EVENTS {
        let pb = doc().create_element("button")?;
        pb.set_attribute("type", "button")?;
        pb.set_attribute("data-event-date", ev_pin.date_label)?;
        pb.set_attribute("style", pin_style)?;
        pb.set_text_content(Some(&format!("{} · {}", ev_pin.date_label, ev_pin.title)));
        let s = state.clone();
        let sc_rc = active_scale.clone();
        let y0 = ev_pin.year_start;
        let y1 = ev_pin.year_end;
        let xyz = ev_pin.target_xyz;
        let yaw = ev_pin.yaw;
        let pitch = ev_pin.pitch;
        let zoom = ev_pin.zoom;
        let summary = ev_pin.summary;
        event(pb.unchecked_ref(), "click", move |_| {
            *sc_rc.borrow_mut() = TimeScale::Years;
            for (id, val) in [("st-slider-start", y0), ("st-slider-end", y1)] {
                if let Some(el) = doc().get_element_by_id(id) {
                    let _ = el.set_attribute("min", "1827");
                    let _ = el.set_attribute("max", "1866");
                    let _ = el.set_attribute("step", "1");
                    if let Ok(inp) = el.dyn_into::<web_sys::HtmlInputElement>() {
                        inp.set_value(&val.to_string());
                    }
                }
            }
            apply_time_band_to_world(&s, TimeScale::Years, y0, y1);
            fly_camera_to(&s, xyz, yaw, pitch, zoom);
            text("native-world-status", summary);
        })?;
        row3.append_child(&pb)?;
    }

    nav.append_child(&row1)?;
    nav.append_child(&row2)?;
    nav.append_child(&row3)?;
    body.append_child(&nav)?;

    // Pure-CSS 3D animated brass chronometer clock icon when minimized (zero JS)
    let style_el = doc().create_element("style")?;
    style_el.set_text_content(Some(
        "@keyframes stClockSpinSec{from{transform:rotate(0deg)}to{transform:rotate(360deg)}}\
         @keyframes stClockSpinMin{from{transform:rotate(30deg)}to{transform:rotate(390deg)}}\
         @keyframes stClockSpinHr{from{transform:rotate(210deg)}to{transform:rotate(570deg)}}\
         @keyframes stClockFloat{0%,100%{transform:perspective(260px) rotateX(10deg) rotateY(-8deg) translateY(0px)}50%{transform:perspective(260px) rotateX(4deg) rotateY(8deg) translateY(-2px)}}\
         #history-clock-minimized{position:fixed;left:16px;bottom:112px;z-index:28;display:flex;align-items:center;gap:9px;padding:6px 12px 6px 8px;border-radius:999px;background:linear-gradient(145deg,rgba(24,34,38,0.94),rgba(10,16,20,0.96));border:1px solid rgba(243,210,133,0.62);box-shadow:0 10px 28px rgba(0,0,0,0.55),inset 0 1px 1px rgba(255,238,186,0.28);color:#f9e4a8;cursor:pointer;font:700 11.5px/1.15 system-ui,sans-serif;}\
         #history-clock-minimized[hidden]{display:none !important;}\
         #history-epoch-bar[hidden]{display:none !important;}\
         body[data-historical-realm=\"1\"] #webizen-explorer-bar{display:none !important;}\
         body[data-historical-realm=\"1\"] #native-mode-drive{display:none !important;}\
         body[data-historical-realm=\"1\"] #native-world-status{bottom:58px !important;max-width:min(740px,88vw) !important;font-size:11px !important;line-height:1.28 !important;padding:6px 14px !important;max-height:56px !important;overflow-y:auto !important;}\
         #history-clock-minimized .st-clock-3d{width:34px;height:34px;display:block;animation:stClockFloat 5.5s ease-in-out infinite;filter:drop-shadow(0 4px 6px rgba(0,0,0,0.6));}\
         #history-clock-minimized .st-hand-sec{transform-origin:24px 24px;animation:stClockSpinSec 12s linear infinite;}\
         #history-clock-minimized .st-hand-min{transform-origin:24px 24px;animation:stClockSpinMin 60s linear infinite;}\
         #history-clock-minimized .st-hand-hr{transform-origin:24px 24px;animation:stClockSpinHr 360s linear infinite;}",
    ));
    body.append_child(&style_el)?;

    let clock_btn = doc().create_element("button")?;
    clock_btn.set_id("history-clock-minimized");
    clock_btn.set_attribute("type", "button")?;
    clock_btn.set_attribute("hidden", "")?;
    clock_btn.set_attribute("aria-label", "Expand spatio-temporal time navigator")?;
    clock_btn.set_inner_html(
        "<svg class=\"st-clock-3d\" viewBox=\"0 0 48 48\" xmlns=\"http://www.w3.org/2000/svg\" aria-hidden=\"true\">\
          <defs>\
            <radialGradient id=\"brassBezel\" cx=\"34%\" cy=\"28%\" r=\"70%\">\
              <stop offset=\"0%\" stop-color=\"#fff1c2\"/><stop offset=\"45%\" stop-color=\"#d6a84f\"/><stop offset=\"100%\" stop-color=\"#6a4a18\"/>\
            </radialGradient>\
            <radialGradient id=\"clockFace\" cx=\"40%\" cy=\"32%\" r=\"68%\">\
              <stop offset=\"0%\" stop-color=\"#27383f\"/><stop offset=\"100%\" stop-color=\"#0b1418\"/>\
            </radialGradient>\
          </defs>\
          <rect x=\"20\" y=\"1.5\" width=\"8\" height=\"4\" rx=\"1.5\" fill=\"url(#brassBezel)\"/>\
          <circle cx=\"24\" cy=\"24\" r=\"20.5\" fill=\"url(#brassBezel)\"/>\
          <circle cx=\"24\" cy=\"24\" r=\"16.8\" fill=\"url(#clockFace)\" stroke=\"#f3d285\" stroke-width=\"1\"/>\
          <g stroke=\"#f3d285\" stroke-width=\"1.2\" stroke-linecap=\"round\">\
            <line x1=\"24\" y1=\"9.5\" x2=\"24\" y2=\"12.2\"/><line x1=\"24\" y1=\"35.8\" x2=\"24\" y2=\"38.5\"/>\
            <line x1=\"9.5\" y1=\"24\" x2=\"12.2\" y2=\"24\"/><line x1=\"35.8\" y1=\"24\" x2=\"38.5\" y2=\"24\"/>\
          </g>\
          <line class=\"st-hand-hr\" x1=\"24\" y1=\"24\" x2=\"24\" y2=\"15.2\" stroke=\"#f9e4a8\" stroke-width=\"2.2\" stroke-linecap=\"round\"/>\
          <line class=\"st-hand-min\" x1=\"24\" y1=\"24\" x2=\"24\" y2=\"11.8\" stroke=\"#68d8c0\" stroke-width=\"1.6\" stroke-linecap=\"round\"/>\
          <line class=\"st-hand-sec\" x1=\"24\" y1=\"26.5\" x2=\"24\" y2=\"10.5\" stroke=\"#f48c42\" stroke-width=\"1\" stroke-linecap=\"round\"/>\
          <circle cx=\"24\" cy=\"24\" r=\"2.1\" fill=\"#f3d285\"/>\
          <ellipse cx=\"19\" cy=\"15\" rx=\"7\" ry=\"3.2\" transform=\"rotate(-25 19 15)\" fill=\"rgba(255,255,255,0.16)\"/>\
        </svg>\
        <span style=\"display:flex;flex-direction:column;align-items:flex-start;\">\
          <span style=\"font-size:9.5px;letter-spacing:0.6px;opacity:0.78;text-transform:uppercase;\">Time Navigator</span>\
          <span id=\"st-clock-badge\" style=\"font:700 12px/1.1 ui-monospace,monospace;color:#fff;\">1834</span>\
        </span>",
    );
    event(clock_btn.unchecked_ref(), "click", move |_| {
        if let Some(c) = doc().get_element_by_id("history-clock-minimized") {
            let _ = c.set_attribute("hidden", "");
        }
        if let Some(n) = doc().get_element_by_id("history-epoch-bar") {
            let _ = n.remove_attribute("hidden");
        }
    })?;
    body.append_child(&clock_btn)?;

    install_story_drawer_async(state.clone());
    Ok(())
}

pub(super) fn install_story_drawer_async(state: Shared) {
    wasm_bindgen_futures::spawn_local(async move {
        let mut story_host = PoetSnapshot::default();
        let mut loaded_vaults = 0usize;
        for (tag, url, name) in [
            ("stories", STORIES_Q42_URL, "stories_registry_v2.q42"),
            ("core", CORE_Q42_URL, "australian_history_core_v1.q42"),
            ("plates", PLATES_Q42_URL, "georef_plates_v1.q42"),
        ] {
            if let Ok(raw) = super::bytes(url, 4 * 1024 * 1024).await {
                if super::knowledge::admit(&mut story_host, &raw, tag, name).is_ok() {
                    loaded_vaults += 1;
                }
            }
        }
        let mut scenes: Vec<StorySceneItem> = Vec::new();
        let mut claims: Vec<EpistemicClaimItem> = Vec::new();
        if let Ok(idx) = QuinIndex::from_host(&story_host) {
            for ((subj, pred), objs) in &idx.index {
                if pred == RDF_TYPE
                    && objs
                        .iter()
                        .any(|o| o.contains("StoryScene") || o.contains("Scene"))
                {
                    let title = idx
                        .many(subj, DCTERMS_TITLE)
                        .into_iter()
                        .next()
                        .or_else(|| idx.many(subj, RDFS_LABEL).into_iter().next())
                        .map(|v| clean_rdf_label(&lex_text_pub(&v)))
                        .unwrap_or_else(|| subj.rsplit('/').next().unwrap_or(subj).to_string());
                    let desc = idx
                        .many(subj, DCTERMS_DESC)
                        .into_iter()
                        .next()
                        .map(|v| clean_rdf_label(&lex_text_pub(&v)))
                        .unwrap_or_default();
                    let year = idx
                        .many(subj, &format!("{CIVICS_NS}year"))
                        .into_iter()
                        .next()
                        .or_else(|| idx.many(subj, &format!("{CIVICS_NS}epochStartYear")).into_iter().next())
                        .and_then(|v| lex_text_pub(&v).parse::<i64>().ok())
                        .unwrap_or(1834);
                    let track = if subj.contains("track_b") || title.contains("Macfarlane") || title.contains("Omeo") {
                        "Track B · Macfarlane & Omeo".to_string()
                    } else if subj.contains("track_a") || title.contains("Lhotsky") {
                        "Track A · Dr. John Lhotsky".to_string()
                    } else if subj.contains("13") {
                        "Convergence · civics.au".to_string()
                    } else {
                        "Unified Trunk · 1834".to_string()
                    };
                    scenes.push(StorySceneItem {
                        id: subj.rsplit('/').next().unwrap_or(subj).to_string(),
                        title,
                        desc,
                        year,
                        track,
                    });
                }
                if pred == RDF_TYPE
                    && objs
                        .iter()
                        .any(|o| o.contains("EpistemicClaim") || o.contains("HistoricalClaim"))
                {
                    let label = idx
                        .many(subj, RDFS_LABEL)
                        .into_iter()
                        .next()
                        .or_else(|| idx.many(subj, DCTERMS_DESC).into_iter().next())
                        .map(|v| clean_rdf_label(&lex_text_pub(&v)))
                        .unwrap_or_else(|| subj.rsplit('/').next().unwrap_or(subj).to_string());
                    let status = idx
                        .many(subj, "https://ns.webcivics.net/plenum/episteme#epistemicStatus")
                        .into_iter()
                        .next()
                        .or_else(|| idx.many(subj, &format!("{CIVICS_NS}epistemicStatus")).into_iter().next())
                        .map(|v| clean_rdf_label(&lex_text_pub(&v)))
                        .unwrap_or_else(|| "corroborated_primary_source".to_string());
                    let source = idx
                        .many(subj, "http://www.w3.org/ns/prov#wasDerivedFrom")
                        .into_iter()
                        .next()
                        .or_else(|| idx.many(subj, "http://purl.org/dc/terms/source").into_iter().next())
                        .map(|v| clean_rdf_label(&lex_text_pub(&v)))
                        .unwrap_or_else(|| "Primary archival dossier (.q42)".to_string());
                    claims.push(EpistemicClaimItem {
                        id: subj.rsplit('/').next().unwrap_or(subj).to_string(),
                        label,
                        status,
                        source,
                    });
                }
            }
        }
        scenes.sort_by(|a, b| a.id.cmp(&b.id));
        claims.sort_by(|a, b| a.id.cmp(&b.id));
        let _ = mount_story_drawer_dom(&state, loaded_vaults, &scenes, &claims);
    });
}

fn mount_story_drawer_dom(
    state: &Shared,
    loaded_vaults: usize,
    scenes: &[StorySceneItem],
    claims: &[EpistemicClaimItem],
) -> Result<(), JsValue> {
    install_history_responsive_styles();
    let body = doc().body().ok_or_else(|| err("Document missing body"))?;
    let drawer = doc().create_element("aside")?;
    drawer.set_id("history-story-drawer");
    drawer.set_attribute("aria-label", "Lhotsky & McFarlane Archival Story, GIS Maps & Provenance")?;
    drawer.set_attribute("hidden", "")?;
    drawer.set_attribute(
        "style",
        "position:fixed;top:92px;left:16px;max-height:calc(100dvh - 230px);width:min(460px,calc(100vw - 32px));z-index:30;display:flex;flex-direction:column;border-radius:16px;background:rgba(11,19,23,0.94);border:1px solid rgba(212,184,116,0.42);backdrop-filter:blur(14px);color:#eef2ea;font:13px/1.45 system-ui,sans-serif;overflow:hidden;box-shadow:0 16px 48px rgba(0,0,0,0.55);",
    )?;

    let header = doc().create_element("div")?;
    header.set_attribute(
        "style",
        "display:flex;align-items:center;justify-content:space-between;padding:10px 14px;border-bottom:1px solid rgba(255,255,255,0.12);background:rgba(212,184,116,0.08);",
    )?;
    header.set_inner_html(&format!(
        "<div><strong style=\"color:#f3d285;font-size:13.5px;\">Beyond the Limits · 1834–1866</strong><div style=\"font-size:11px;opacity:0.78;\">Streamed from {loaded_vaults} sealed .q42 vaults · {} scenes · 11 GIS archival maps · {} claims</div></div>",
        scenes.len(),
        claims.len()
    ));
    let close_btn = doc().create_element("button")?;
    close_btn.set_attribute("type", "button")?;
    close_btn.set_attribute(
        "style",
        "cursor:pointer;border:1px solid rgba(255,255,255,0.22);border-radius:8px;padding:4px 9px;background:rgba(255,255,255,0.08);color:#fff;font-weight:700;",
    )?;
    close_btn.set_text_content(Some("✕"));
    event(close_btn.unchecked_ref(), "click", move |_| {
        if let Some(el) = doc().get_element_by_id("history-story-drawer") {
            let _ = el.set_attribute("hidden", "");
        }
    })?;
    header.append_child(&close_btn)?;
    drawer.append_child(&header)?;

    let tabs = doc().create_element("div")?;
    tabs.set_attribute(
        "style",
        "display:flex;gap:4px;padding:8px 10px;border-bottom:1px solid rgba(255,255,255,0.1);background:rgba(0,0,0,0.22);",
    )?;
    let content = doc().create_element("div")?;
    content.set_id("history-story-content");
    content.set_attribute("style", "flex:1;overflow-y:auto;padding:12px 14px;")?;

    let mut scenes_html = String::from(
        "<div style=\"margin-bottom:10px;padding:9px 11px;border-radius:10px;background:rgba(243,210,133,0.10);border:1px solid rgba(243,210,133,0.42);\">\
         <div style=\"font-size:11px;color:#f3d285;font-weight:700;\">PASS BRITANNIA TWO-TRACK FORK &amp; MULTI-STORY CORPUS</div>\
         <div style=\"font-size:12px;margin-top:3px;opacity:0.92;\"><strong>Story 01 Trunk (Scenes 01–08):</strong> Sydney Cove → Limestone/Kembery → Kariwon → Pass Britannia.<br>\
         <strong>Track A (1834–1866):</strong> Dr. John Lhotsky (Mutong, Castlereagh St, Hobart, London).<br>\
         <strong>Track B (1834–1860):</strong> James Macfarlane (Currawang, Lake Omeo &amp; Gippsland).<br>\
         <strong>Story 02 (1829–1850):</strong> Twofold Bay, Bourke's Despatches &amp; the 1850 Southern Border (H1/H2/H3).</div></div>",
    );
    for sc in scenes {
        scenes_html.push_str(&format!(
            "<div style=\"margin-bottom:10px;padding:9px 11px;border-radius:10px;background:rgba(255,255,255,0.05);border:1px solid rgba(255,255,255,0.1);\">\
            <div style=\"display:flex;justify-content:space-between;font-size:11px;color:#f3d285;\"><span>{}</span><span>{}</span></div>\
            <div style=\"font-weight:700;margin:2px 0 4px;\">{}</div>\
            <div style=\"font-size:12px;opacity:0.88;\">{}</div></div>",
            escape_html(&sc.track),
            sc.year,
            escape_html(&sc.title),
            escape_html(&sc.desc)
        ));
    }

    let mut claims_html = String::from(
        "<div style=\"margin-bottom:10px;padding:9px 11px;border-radius:10px;background:rgba(104,216,192,0.10);border:1px solid rgba(104,216,192,0.36);\">\
         <div style=\"font-size:11px;color:#8be9d3;font-weight:700;\">1-SIGMA GIS SURVEY RESIDUALS &amp; AUDIENCE PROFILES</div>\
         <div style=\"font-size:11.5px;margin-top:3px;opacity:0.9;\">\
         • <strong>Lhotsky 1834 Mutong offset:</strong> 92.8 km SW dead-reckoning residual vs. GDA2020 Dalgety (preserved as historical evidence).<br>\
         • <strong>Strzelecki 1840 (MCFAR-C05):</strong> Re-anchored to engraved graticule 34.5°S–39.0°S, 145.0°E–150.0°E (declination 9.8° E).<br>\
         • <strong>Arrowsmith 1842:</strong> Magnetic declination 10°20' E at Twofold Bay.<br>\
         • <strong>Profiles (.q42):</strong> Civics General Public · Australian Schools Yr 9–12 · Archival Researcher · Trauma-Safe Calm Clearing.</div></div>",
    );
    for cl in claims {
        claims_html.push_str(&format!(
            "<div style=\"margin-bottom:9px;padding:8px 10px;border-radius:10px;background:rgba(255,255,255,0.05);border:1px solid rgba(255,255,255,0.1);\">\
            <div style=\"display:flex;justify-content:space-between;font-size:11px;\"><strong style=\"color:#f3d285;\">{}</strong><span style=\"padding:1px 6px;border-radius:999px;background:rgba(88,200,145,0.18);color:#9bf2c6;\">{}</span></div>\
            <div style=\"font-size:12px;margin:4px 0;\">{}</div>\
            <div style=\"font-size:11px;opacity:0.72;\">Source: {}</div></div>",
            escape_html(&cl.id),
            escape_html(&cl.status),
            escape_html(&cl.label),
            escape_html(&cl.source)
        ));
    }

    let cast_html = "<div style=\"display:flex;flex-direction:column;gap:9px;\">\
        <div style=\"padding:9px;border-radius:10px;background:rgba(255,255,255,0.05);\"><strong style=\"color:#f3d285;\">Dr. John Lhotsky (1795–1866) &amp; Hired Expedition Men (1834)</strong><div style=\"font-size:12px;opacity:0.88;\">Self-funded Jan–Apr 1834 scientific expedition with 1834 cart, riding &amp; draft horses, brass pocket watch, and botanical/geological collections across Monaro, Kariwon, Mt William, and Pass Britannia.</div></div>\
        <div style=\"padding:9px;border-radius:10px;background:rgba(255,255,255,0.05);\"><strong style=\"color:#f3d285;\">James Macfarlane (1796–1860) &amp; Monaro/Omeo Stockmen (1835–1860)</strong><div style=\"font-size:12px;opacity:0.88;\">Currawang (Kariwon) and Lake Omeo ('McFarlins Sn') pioneer, accompanied by stock horses, colonial working/droving dogs, and cattle/sheep flocks (22,950 cattle &amp; 39,800 sheep recorded in Lhotsky's 1834 30-station census).</div></div>\
        <div style=\"padding:9px;border-radius:10px;background:rgba(255,255,255,0.05);\"><strong style=\"color:#f3d285;\">Ngarigu, Jaithmathang &amp; Bidawal Custodians (ICIP Gate)</strong><div style=\"font-size:12px;opacity:0.88;\">Traditional Custodians of the Bundian Way, Monaro, and Omeo whose pathway and hydrographic intelligence guided colonial expeditions. Cultural performance &amp; audio remain fail-closed under ICIP / TK–BC custody.</div></div>\
        <div style=\"padding:9px;border-radius:10px;background:rgba(255,255,255,0.05);\"><strong style=\"color:#f3d285;\">4 Formal Investigations</strong><div style=\"font-size:12px;opacity:0.88;\">• Chains of Ponds Ecological Shift &amp; Cultural Cool Burn vs. Hot Bushfire<br>• H1: Pre-1836 Squatting Networks beyond the Nineteen Counties<br>• H2: Twofold Bay–Bilgalera Maritime-to-Alpine Corridor<br>• H3: Eden Irish Proposal (1,000 vs. 10,000) &amp; 1850 Border</div></div>\
        </div>".to_string();

    let tab_style = "cursor:pointer;flex:1;border:1px solid rgba(255,255,255,0.16);border-radius:8px;padding:5px 6px;background:rgba(255,255,255,0.06);color:#eef2ea;font:600 11px/1.15 system-ui,sans-serif;";
    content.set_inner_html(&scenes_html);

    // Tab 1: Story Arc
    {
        let tb = doc().create_element("button")?;
        tb.set_attribute("type", "button")?;
        tb.set_attribute("style", tab_style)?;
        tb.set_text_content(Some("Story Arc"));
        let html_owned = scenes_html;
        event(tb.unchecked_ref(), "click", move |_| {
            if let Some(c) = doc().get_element_by_id("history-story-content") {
                c.set_inner_html(&html_owned);
            }
        })?;
        tabs.append_child(&tb)?;
    }

    // Tab 2: 11 GIS Archival Maps (with live "Project onto GIS World" & "Fly to GIS Anchor" buttons!)
    {
        let tb = doc().create_element("button")?;
        tb.set_attribute("type", "button")?;
        tb.set_attribute("style", tab_style)?;
        tb.set_text_content(Some("11 GIS Maps"));
        let s = state.clone();
        event(tb.unchecked_ref(), "click", move |_| {
            if let Some(c) = doc().get_element_by_id("history-story-content") {
                c.set_inner_html("");
                for plate in ARCHIVAL_PLATES {
                    if let Ok(fig) = doc().create_element("figure") {
                        let _ = fig.set_attribute("style", "margin:0 0 12px;padding:9px;border-radius:10px;background:rgba(255,255,255,0.05);border:1px solid rgba(255,255,255,0.12);");
                        if let Ok(img) = doc().create_element("img") {
                            let _ = img.set_attribute("crossorigin", "anonymous");
                            let _ = img.set_attribute("src", plate.url);
                            let _ = img.set_attribute("alt", plate.title);
                            let _ = img.set_attribute("loading", "lazy");
                            let _ = img.set_attribute(
                                "style",
                                "width:100%;max-height:165px;object-fit:cover;border-radius:6px;border:1px solid rgba(255,255,255,0.16);display:block;",
                            );
                            let alt_url = plate.url.replace(
                                "/beyond_the_limits_lhotsky_mcfarlane/",
                                "/exhibit-01-beyond-the-limits/",
                            );
                            let svg_fallback = build_plate_fallback_svg_uri(plate);
                            let img_err_ref = img.clone();
                            let _ = event(img.unchecked_ref(), "error", move |_| {
                                let step = img_err_ref
                                    .get_attribute("data-fallback-step")
                                    .unwrap_or_default();
                                if step.is_empty() && alt_url != plate.url {
                                    let _ = img_err_ref.set_attribute("data-fallback-step", "1");
                                    let _ = img_err_ref.set_attribute("src", &alt_url);
                                } else if step != "2" {
                                    let _ = img_err_ref.set_attribute("data-fallback-step", "2");
                                    let _ = img_err_ref.remove_attribute("crossorigin");
                                    let _ = img_err_ref.set_attribute("src", &svg_fallback);
                                }
                            });
                            let _ = fig.append_child(&img);
                        }
                        if let Ok(cap) = doc().create_element("figcaption") {
                            let _ = cap.set_attribute("style", "margin-top:6px;");
                            cap.set_inner_html(&format!(
                                "<strong style=\"color:#f3d285;font-size:12px;\">{}</strong>\
                                 <div style=\"font-size:10.5px;color:#8be9d3;font-family:ui-monospace,monospace;\">{}</div>\
                                 <div style=\"font-size:11px;opacity:0.75;\">{}</div>\
                                 <div style=\"font-size:11.5px;margin-top:3px;opacity:0.9;\">{}</div>",
                                escape_html(plate.title),
                                escape_html(plate.gis_bounds),
                                escape_html(plate.source),
                                escape_html(plate.note),
                            ));
                            let _ = fig.append_child(&cap);
                        }
                        if let Ok(actions) = doc().create_element("div") {
                            let _ = actions.set_attribute("style", "display:flex;gap:6px;margin-top:7px;");
                            if let Ok(b_route) = doc().create_element("button") {
                                let _ = b_route.set_attribute("type", "button");
                                let _ = b_route.set_attribute("style", "cursor:pointer;flex:1;border:1px solid rgba(243,210,133,0.55);border-radius:8px;padding:4px 8px;background:rgba(243,210,133,0.16);color:#f9e4a8;font:700 11px/1.1 system-ui,sans-serif;");
                                b_route.set_text_content(Some("Follow Route on 3D Terrain"));
                                let s2 = s.clone();
                                let p_title = plate.title;
                                let p_gis = plate.gis_bounds;
                                let yr = plate.year;
                                let xyz = plate.target_xyz;
                                let _ = event(b_route.unchecked_ref(), "click", move |_| {
                                    focus_gis_route_on_terrain(&s2, p_title, p_gis, yr, xyz);
                                });
                                let _ = actions.append_child(&b_route);
                            }
                            let _ = fig.append_child(&actions);
                        }
                        let _ = c.append_child(&fig);
                    }
                }
            }
        })?;
        tabs.append_child(&tb)?;
    }

    // Tab 3: Claims & Provenance
    {
        let tb = doc().create_element("button")?;
        tb.set_attribute("type", "button")?;
        tb.set_attribute("style", tab_style)?;
        tb.set_text_content(Some("Claims & Sources"));
        let html_owned = claims_html;
        event(tb.unchecked_ref(), "click", move |_| {
            if let Some(c) = doc().get_element_by_id("history-story-content") {
                c.set_inner_html(&html_owned);
            }
        })?;
        tabs.append_child(&tb)?;
    }

    // Tab 4: Cast & Investigations
    {
        let tb = doc().create_element("button")?;
        tb.set_attribute("type", "button")?;
        tb.set_attribute("style", tab_style)?;
        tb.set_text_content(Some("Cast & Research"));
        let html_owned = cast_html;
        event(tb.unchecked_ref(), "click", move |_| {
            if let Some(c) = doc().get_element_by_id("history-story-content") {
                c.set_inner_html(&html_owned);
            }
        })?;
        tabs.append_child(&tb)?;
    }

    // Tab 5: Regional 12-Tile Copernicus DEM & WGS84 Expedition Map (P3-3)
    {
        let tb = doc().create_element("button")?;
        tb.set_attribute("type", "button")?;
        tb.set_attribute("style", tab_style)?;
        tb.set_text_content(Some("12-Tile GIS"));
        let s = state.clone();
        event(tb.unchecked_ref(), "click", move |_| {
            if let Some(c) = doc().get_element_by_id("history-story-content") {
                c.set_inner_html(
                    "<div style=\"margin-bottom:10px;padding:9px 11px;border-radius:10px;background:rgba(255,255,255,0.05);border:1px solid rgba(104,216,192,0.35);\">\
                     <div style=\"font-size:11px;color:#8be9d3;font-weight:700;\">12-TILE COPERNICUS GLO-30 DEM · SE AUSTRALIA (WGS84 35°S–39°S, 147°E–151°E)</div>\
                     <svg viewBox=\"0 0 360 220\" style=\"width:100%;height:auto;margin-top:8px;border-radius:8px;background:#0b171b;border:1px solid rgba(255,255,255,0.14);\" xmlns=\"http://www.w3.org/2000/svg\">\
                       <g stroke=\"rgba(255,255,255,0.09)\" stroke-width=\"0.7\">\
                         <line x1=\"90\" y1=\"0\" x2=\"90\" y2=\"220\"/><line x1=\"180\" y1=\"0\" x2=\"180\" y2=\"220\"/><line x1=\"270\" y1=\"0\" x2=\"270\" y2=\"220\"/>\
                         <line x1=\"0\" y1=\"55\" x2=\"360\" y2=\"55\"/><line x1=\"0\" y1=\"110\" x2=\"360\" y2=\"110\"/><line x1=\"0\" y1=\"165\" x2=\"360\" y2=\"165\"/>\
                       </g>\
                       <text x=\"6\" y=\"14\" fill=\"#8ba3a8\" font-size=\"8\">147°E</text><text x=\"184\" y=\"14\" fill=\"#8ba3a8\" font-size=\"8\">149°E</text><text x=\"328\" y=\"14\" fill=\"#8ba3a8\" font-size=\"8\">151°E</text>\
                       <text x=\"6\" y=\"52\" fill=\"#8ba3a8\" font-size=\"8\">36°S</text><text x=\"6\" y=\"162\" fill=\"#8ba3a8\" font-size=\"8\">37°S</text>\
                       <path d=\"M 192 22 L 191 84 L 165 112 L 114 108 L 166 154\" fill=\"none\" stroke=\"#f3c668\" stroke-width=\"2.2\" stroke-dasharray=\"5 3\"/>\
                       <path d=\"M 166 154 L 122 146 L 64 134\" fill=\"none\" stroke=\"#e4874b\" stroke-width=\"2.0\" stroke-dasharray=\"4 2\"/>\
                       <path d=\"M 114 108 L 174 164 L 262 168\" fill=\"none\" stroke=\"#98c97a\" stroke-width=\"1.8\" stroke-dasharray=\"3 2\"/>\
                       <line x1=\"112\" y1=\"138\" x2=\"270\" y2=\"198\" stroke=\"rgba(255,110,110,0.65)\" stroke-width=\"1.2\" stroke-dasharray=\"2 3\"/>\
                       <circle cx=\"192\" cy=\"22\" r=\"3.5\" fill=\"#f3d285\"/><text x=\"199\" y=\"25\" fill=\"#f9e4a8\" font-size=\"8.5\">Limestone / Kembery (-35.28°)</text>\
                       <circle cx=\"191\" cy=\"84\" r=\"3.5\" fill=\"#f3d285\"/><text x=\"198\" y=\"87\" fill=\"#f9e4a8\" font-size=\"8.5\">Cooma / Kuma (-36.24°)</text>\
                       <circle cx=\"114\" cy=\"108\" r=\"4\" fill=\"#68d8c0\"/><text x=\"16\" y=\"104\" fill=\"#c7f5eb\" font-size=\"8.5\">Mt Kosciuszko / William IV</text>\
                       <circle cx=\"166\" cy=\"154\" r=\"4\" fill=\"#f48c42\"/><text x=\"172\" y=\"152\" fill=\"#f7b37e\" font-size=\"8.5\">Kariwon (-36.98°)</text>\
                       <circle cx=\"64\" cy=\"134\" r=\"4\" fill=\"#e4874b\"/><text x=\"12\" y=\"148\" fill=\"#f6d186\" font-size=\"8.5\">Lake Omeo (-36.76°)</text>\
                       <circle cx=\"262\" cy=\"168\" r=\"4\" fill=\"#98c97a\"/><text x=\"268\" y=\"171\" fill=\"#d2f5b8\" font-size=\"8.5\">Bilgalera / Twofold Bay</text>\
                     </svg>\
                     <div style=\"font-size:11px;margin-top:6px;opacity:0.86;\">Gold: Lhotsky 1834 · Terracotta: McFarlane 1836 / Strzelecki 1840 · Green: Bundian Way · Red: 1850 NSW–Vic Border.</div></div>",
                );
                for &(label, yr, xyz) in &[
                    ("Fly to Mt William IV / Alps (1834)", 1834i64, [-52.0f32, 24.0, -45.0]),
                    ("Fly to Kariwon Camp & Lhotsky Cart (1834)", 1834i64, [21.0f32, 4.4, 17.0]),
                    ("Fly to McFarlane's Omeo Station (1836)", 1836i64, [-24.0f32, 4.8, 15.0]),
                    ("Fly to Bilgalera / Twofold Bay (1842)", 1842i64, [56.0f32, 4.6, 40.0]),
                    ("Fly to Omeo Log Gaol (1858)", 1858i64, [-33.0f32, 5.2, 11.0]),
                ] {
                    if let Ok(b) = doc().create_element("button") {
                        let _ = b.set_attribute("type", "button");
                        let _ = b.set_attribute("style", "cursor:pointer;display:block;width:100%;margin-bottom:6px;text-align:left;border:1px solid rgba(104,216,192,0.42);border-radius:8px;padding:6px 10px;background:rgba(104,216,192,0.10);color:#c7f5eb;font:600 11.5px/1.2 system-ui,sans-serif;");
                        b.set_text_content(Some(label));
                        let s2 = s.clone();
                        let _ = event(b.unchecked_ref(), "click", move |_| {
                            apply_time_band_to_world(&s2, TimeScale::Years, yr, yr);
                            fly_camera_to(&s2, xyz, 0.60, 0.25, 32.0);
                            if let Some(d) = doc().get_element_by_id("history-story-drawer") {
                                let _ = d.set_attribute("hidden", "");
                            }
                        });
                        let _ = c.append_child(&b);
                    }
                }
            }
        })?;
        tabs.append_child(&tb)?;
    }

    drawer.append_child(&tabs)?;
    drawer.append_child(&content)?;
    body.append_child(&drawer)?;

    // Attach Story/GIS Maps toggle button into #st-nav-right-wrap right before the minimize button
    if let Some(rw) = doc().get_element_by_id("st-nav-right-wrap") {
        let btn = doc().create_element("button")?;
        btn.set_id("history-story-toggle");
        btn.set_attribute("type", "button")?;
        btn.set_attribute(
            "style",
            "cursor:pointer;white-space:nowrap;border:1px solid rgba(243,210,133,0.65);border-radius:999px;padding:3px 8px;background:rgba(243,210,133,0.18);color:#f9e4a8;font:700 10.5px/1.1 system-ui,sans-serif;",
        )?;
        btn.set_text_content(Some("Story, 11 GIS Maps & Sources"));
        event(btn.unchecked_ref(), "click", move |_| {
            if let Some(d) = doc().get_element_by_id("history-story-drawer") {
                if d.has_attribute("hidden") {
                    let _ = d.remove_attribute("hidden");
                } else {
                    let _ = d.set_attribute("hidden", "");
                }
            }
        })?;
        if let Some(min_b) = doc().get_element_by_id("st-nav-minimize") {
            let _ = rw.insert_before(&btn, Some(&min_b));
        } else {
            let _ = rw.append_child(&btn);
        }
    }
    Ok(())
}
