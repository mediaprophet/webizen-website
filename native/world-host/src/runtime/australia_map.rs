//! Interactive OpenStreetMap & Multi-Layer Australian GIS Slippy Map (`#native-atlas-drawer`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0 (Permissive Commons;
//! UDHR Article 27(2) / ICESCR Article 15(1)(c)).

use serde::Deserialize;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::f64::consts::PI;
use wasm_bindgen::{prelude::*, JsCast};
use wasm_bindgen_futures::spawn_local;
use web_sys::{
    CanvasRenderingContext2d, Element, Event, HtmlCanvasElement, HtmlElement, HtmlImageElement,
    HtmlInputElement, MouseEvent, PointerEvent, WheelEvent,
};

const MAX_LAT_MERCATOR: f64 = 85.05112878;
const MAX_CACHED_TILES: usize = 320;
const COTTER_ANCHOR_LAT: f64 = -35.3247;
const COTTER_ANCHOR_LON: f64 = 148.9445;

#[derive(Clone, Copy, PartialEq, Eq)]
enum BaseMapStyle {
    OsmStreets,
    GisRelief,
    Satellite,
}

impl BaseMapStyle {
    fn slug(self) -> &'static str {
        match self {
            Self::OsmStreets => "osm",
            Self::GisRelief => "relief",
            Self::Satellite => "sat",
        }
    }

    fn attribution(self) -> &'static str {
        match self {
            Self::OsmStreets => "© OpenStreetMap contributors (ODbL-1.0) · Webizen Plenum GIS",
            Self::GisRelief => "GIS Shaded Relief & Contours (Esri / GA / OSM ODbL-1.0) · Webizen Plenum GIS",
            Self::Satellite => "Earth Aerial & Satellite Imagery (Esri / USGS / GA) · © OpenStreetMap overlays",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MarkerAction {
    Cotter3d(&'static str),
    HistoryAlps1834,
    PlenumZone,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct RawWgs84 {
    #[serde(default)]
    lat_deg: f64,
    #[serde(default)]
    lon_deg: f64,
    #[serde(default)]
    alt_m: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct RawBounds {
    minlat: f64,
    minlon: f64,
    maxlat: f64,
    maxlon: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct RawZone {
    zone_id: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    zone_category: String,
    #[serde(default)]
    region_group: String,
    #[serde(default)]
    relative_dir: String,
    #[serde(default)]
    wgs84_anchor: RawWgs84,
    #[serde(default)]
    wgs84_bounds: Option<RawBounds>,
    #[serde(default)]
    osm_surveyed: bool,
    #[serde(default)]
    osm_element_count: Option<u64>,
    #[serde(default)]
    epoch_tags: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct RawBiome {
    biome_id: String,
    name: String,
    #[serde(default)]
    region: String,
    #[serde(default)]
    public_character: String,
    #[serde(default)]
    wgs84_anchor: RawWgs84,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct RawPlenumIndex {
    #[serde(default)]
    zones: Vec<RawZone>,
    #[serde(default)]
    biomes: Vec<RawBiome>,
}

#[derive(Clone)]
struct MapFeature {
    id: String,
    title: String,
    category: String,
    region: String,
    lat: f64,
    lon: f64,
    alt_m: f64,
    bounds: Option<(f64, f64, f64, f64)>,
    osm_elements: Option<u64>,
    repo_url: Option<String>,
    epochs: Vec<String>,
    note: String,
    action: MarkerAction,
    priority: u8,
}

struct TileEntry {
    img: HtmlImageElement,
    ready: bool,
    failed: bool,
    last_used: u64,
}

struct AusMapState {
    open: bool,
    index_loading: bool,
    index_loaded: bool,
    center_lat: f64,
    center_lon: f64,
    zoom: f64,
    base_style: BaseMapStyle,
    layer_zones: bool,
    layer_hydro: bool,
    layer_corridors: bool,
    layer_biomes: bool,
    layer_history: bool,
    layer_civics: bool,
    era_filter: String,
    search_query: String,
    dragging: bool,
    drag_moved: bool,
    last_ptr_x: f64,
    last_ptr_y: f64,
    cursor_lat: Option<f64>,
    cursor_lon: Option<f64>,
    hovered_id: Option<String>,
    selected_id: Option<String>,
    features: Vec<MapFeature>,
    biomes: Vec<RawBiome>,
    tiles: BTreeMap<String, TileEntry>,
    tick: u64,
}

impl Default for AusMapState {
    fn default() -> Self {
        let features = seed_core_features();
        Self {
            open: false,
            index_loading: false,
            index_loaded: false,
            center_lat: -28.4,
            center_lon: 136.2,
            zoom: 4.35,
            base_style: BaseMapStyle::OsmStreets,
            layer_zones: true,
            layer_hydro: true,
            layer_corridors: true,
            layer_biomes: true,
            layer_history: true,
            layer_civics: true,
            era_filter: "all".to_string(),
            search_query: String::new(),
            dragging: false,
            drag_moved: false,
            last_ptr_x: 0.0,
            last_ptr_y: 0.0,
            cursor_lat: None,
            cursor_lon: None,
            hovered_id: None,
            selected_id: Some("field-studio".to_string()),
            features,
            biomes: default_biomes(),
            tiles: BTreeMap::new(),
            tick: 1,
        }
    }
}

thread_local! {
    static AUS_MAP: RefCell<AusMapState> = RefCell::new(AusMapState::default());
}

fn lon_to_world_x(lon_deg: f64, zoom: f64) -> f64 {
    let scale = 256.0 * 2.0_f64.powf(zoom);
    ((lon_deg + 180.0) / 360.0) * scale
}

fn lat_to_world_y(lat_deg: f64, zoom: f64) -> f64 {
    let clamped = lat_deg.clamp(-MAX_LAT_MERCATOR, MAX_LAT_MERCATOR);
    let rad = clamped.to_radians();
    let scale = 256.0 * 2.0_f64.powf(zoom);
    (1.0 - (rad.tan() + 1.0 / rad.cos()).ln() / PI) * 0.5 * scale
}

fn world_x_to_lon(wx: f64, zoom: f64) -> f64 {
    let scale = 256.0 * 2.0_f64.powf(zoom);
    (wx / scale) * 360.0 - 180.0
}

fn world_y_to_lat(wy: f64, zoom: f64) -> f64 {
    let scale = 256.0 * 2.0_f64.powf(zoom);
    let n = PI - 2.0 * PI * (wy / scale);
    n.sinh().atan().to_degrees()
}

fn project_to_screen(
    lat: f64,
    lon: f64,
    center_lat: f64,
    center_lon: f64,
    zoom: f64,
    w: f64,
    h: f64,
) -> (f64, f64) {
    let cx = lon_to_world_x(center_lon, zoom);
    let cy = lat_to_world_y(center_lat, zoom);
    let px = lon_to_world_x(lon, zoom);
    let py = lat_to_world_y(lat, zoom);
    (w * 0.5 + (px - cx), h * 0.5 + (py - cy))
}

fn screen_to_lat_lon(
    sx: f64,
    sy: f64,
    center_lat: f64,
    center_lon: f64,
    zoom: f64,
    w: f64,
    h: f64,
) -> (f64, f64) {
    let cx = lon_to_world_x(center_lon, zoom);
    let cy = lat_to_world_y(center_lat, zoom);
    let wx = cx + (sx - w * 0.5);
    let wy = cy + (sy - h * 0.5);
    (
        world_y_to_lat(wy, zoom).clamp(-84.5, 84.5),
        ((world_x_to_lon(wx, zoom) + 540.0) % 360.0) - 180.0,
    )
}

fn seed_core_features() -> Vec<MapFeature> {
    vec![
        MapFeature {
            id: "field-studio".into(),
            title: "Cotter Field Studio & Woodland Camp".into(),
            category: "core_3d_catchment".into(),
            region: "ACT · Cotter Catchment".into(),
            lat: -35.3247,
            lon: 148.9445,
            alt_m: 532.0,
            bounds: Some((-35.3274, 148.9412, -35.3220, 148.9478)),
            osm_elements: Some(1420),
            repo_url: Some("https://github.com/intenteco/cotter-bend-terrain".into()),
            epochs: vec!["Pre-2013".into(), "2013-2026".into(), "2027+".into()],
            note: "Active 600 m LiDAR/DEM 3D valley · S-meander Cotter River · 30+ native species · Solar camper & Passat".into(),
            action: MarkerAction::Cotter3d("field-studio"),
            priority: 100,
        },
        MapFeature {
            id: "community-grounds".into(),
            title: "Cotter Campground & Permissive Commons Grounds".into(),
            category: "core_3d_catchment".into(),
            region: "ACT · Cotter Catchment".into(),
            lat: -35.3235,
            lon: 148.9462,
            alt_m: 533.0,
            bounds: Some((-35.3250, 148.9448, -35.3222, 148.9480)),
            osm_elements: Some(980),
            repo_url: Some("https://github.com/qualia-poiesis/community-grounds-kit".into()),
            epochs: vec!["Pre-2013".into(), "2013-2026".into(), "2027+".into()],
            note: "Streamed Community Grounds terrace · BBQ shelters, rainwater & solar civics kit, riparian Casuarina".into(),
            action: MarkerAction::Cotter3d("community-grounds"),
            priority: 98,
        },
        MapFeature {
            id: "murrumbidgee-corridor".into(),
            title: "Murrumbidgee & Cotter Confluence Corridor".into(),
            category: "core_3d_catchment".into(),
            region: "ACT · Murrumbidgee Corridor".into(),
            lat: -35.3255,
            lon: 148.9516,
            alt_m: 528.0,
            bounds: None,
            osm_elements: Some(860),
            repo_url: Some("https://github.com/intenteco/cotter-bend-river".into()),
            epochs: vec!["Pre-2013".into(), "2013-2026".into(), "2027+".into()],
            note: "Riparian River Red Gum & River She-oak corridor · Alluvial granite river pool".into(),
            action: MarkerAction::Cotter3d("murrumbidgee-corridor"),
            priority: 92,
        },
        MapFeature {
            id: "talbingo-jounama".into(),
            title: "Talbingo & Jounama Alpine Catchment Waypoint".into(),
            category: "core_3d_catchment".into(),
            region: "NSW · Snowy Mountains".into(),
            lat: -35.5850,
            lon: 148.3000,
            alt_m: 545.0,
            bounds: None,
            osm_elements: Some(640),
            repo_url: Some("https://github.com/intenteco/snowy-high-country-terrain".into()),
            epochs: vec!["Pre-2013".into(), "2013-2026".into(), "2027+".into()],
            note: "Snowy Mountains western escarpment & Tumut/Jounama valley corridor".into(),
            action: MarkerAction::Cotter3d("talbingo-jounama"),
            priority: 88,
        },
        MapFeature {
            id: "hist-pass-britannia-1834".into(),
            title: "1834 Pass Britannia & Mt Kosciuszko (Lhotsky Survey)".into(),
            category: "history_1834".into(),
            region: "Australian Alps · 1834–1866".into(),
            lat: -36.4559,
            lon: 148.2636,
            alt_m: 1920.0,
            bounds: None,
            osm_elements: None,
            repo_url: Some("https://github.com/WebCivics/australian-history".into()),
            epochs: vec!["1834-1866".into(), "Pre-2013".into()],
            note: "Dr John Lhotsky March 1834 alpine traverse across Ngarigo Country · Beyond the Limits 3D Exhibit".into(),
            action: MarkerAction::HistoryAlps1834,
            priority: 96,
        },
        MapFeature {
            id: "hist-lake-omeo-kariwon-1835".into(),
            title: "1835 Lake Omeo & Kariwon Plains (Macfarlane / Lhotsky)".into(),
            category: "history_1834".into(),
            region: "East Gippsland High Country · 1834–1866".into(),
            lat: -36.9820,
            lon: 147.6120,
            alt_m: 685.0,
            bounds: Some((-37.04, 147.55, -36.92, 147.68)),
            osm_elements: None,
            repo_url: Some("https://github.com/WebCivics/australian-history".into()),
            epochs: vec!["1834-1866".into(), "Pre-2013".into()],
            note: "history.civics.au Exhibit 01 — Beyond the Limits (1834–1866) historical 3D spatial study & 11 archival GIS plates".into(),
            action: MarkerAction::HistoryAlps1834,
            priority: 97,
        },
    ]
}

fn default_biomes() -> Vec<RawBiome> {
    vec![
        RawBiome {
            biome_id: "canberra-basin-temperate-woodland".into(),
            name: "Canberra Basin Temperate Woodland".into(),
            region: "ACT / Southern Tablelands".into(),
            public_character: "Box-Gum Grassy Woodland & riparian Casuarina corridors".into(),
            wgs84_anchor: RawWgs84 { lat_deg: -35.293, lon_deg: 149.126, alt_m: 556.0 },
        },
        RawBiome {
            biome_id: "snowy-high-country-alpine".into(),
            name: "Snowy Mountains High Country".into(),
            region: "NSW / VIC Australian Alps".into(),
            public_character: "Snow Gum subalpine woodland, granite tors & alpine rivers".into(),
            wgs84_anchor: RawWgs84 { lat_deg: -36.4559, lon_deg: 148.2636, alt_m: 1620.0 },
        },
        RawBiome {
            biome_id: "fnq-daintree-wet-tropics".into(),
            name: "Daintree & Wet Tropics Rainforest".into(),
            region: "Far North Queensland".into(),
            public_character: "Gondwanan tropical rainforest, estuaries & reef catchment".into(),
            wgs84_anchor: RawWgs84 { lat_deg: -16.250, lon_deg: 145.418, alt_m: 85.0 },
        },
        RawBiome {
            biome_id: "southeast-coastal-forest".into(),
            name: "Southeast Tall Eucalypt Coastal Forest".into(),
            region: "NSW South Coast / East Gippsland".into(),
            public_character: "Spotted Gum, Mountain Ash & temperate tree-fern gullies".into(),
            wgs84_anchor: RawWgs84 { lat_deg: -36.62, lon_deg: 149.98, alt_m: 110.0 },
        },
        RawBiome {
            biome_id: "murray-darling-riverina".into(),
            name: "Murray-Darling Riverina Floodplains".into(),
            region: "Riverina / Inland Basin".into(),
            public_character: "Ancient River Red Gum billabongs & alluvial plains".into(),
            wgs84_anchor: RawWgs84 { lat_deg: -35.12, lon_deg: 145.85, alt_m: 120.0 },
        },
        RawBiome {
            biome_id: "central-arid-rangelands".into(),
            name: "Central Ranges & Red Centre Desert".into(),
            region: "NT / Central Australia".into(),
            public_character: "Ghost Gum gorges, spinifex ranges & ephemeral desert creeks".into(),
            wgs84_anchor: RawWgs84 { lat_deg: -23.70, lon_deg: 133.88, alt_m: 580.0 },
        },
        RawBiome {
            biome_id: "jarrah-karri-southwest".into(),
            name: "Southwest Jarrah & Karri Woodland".into(),
            region: "Southwest Western Australia".into(),
            public_character: "Biodiversity hotspot tall forest & Indian Ocean coast".into(),
            wgs84_anchor: RawWgs84 { lat_deg: -33.95, lon_deg: 115.65, alt_m: 140.0 },
        },
    ]
}

// Vector coastline & borders so continent geometry is crisp at every zoom even while tiles stream.
const AUS_MAINLAND_COAST: &[(f64, f64)] = &[
    (-10.7, 142.5), (-12.3, 143.2), (-14.5, 144.6), (-16.9, 145.8), (-19.3, 146.8),
    (-21.1, 149.2), (-23.8, 151.3), (-25.3, 153.1), (-27.4, 153.2), (-28.6, 153.6),
    (-31.4, 152.9), (-32.9, 151.8), (-33.9, 151.3), (-35.1, 150.8), (-37.5, 149.9),
    (-37.8, 148.5), (-38.9, 146.4), (-38.3, 144.9), (-38.9, 143.5), (-38.4, 141.6),
    (-37.0, 139.8), (-35.6, 138.6), (-34.9, 138.5), (-35.2, 136.9), (-33.0, 137.8),
    (-34.7, 135.5), (-32.1, 133.7), (-31.5, 131.1), (-31.7, 129.0), (-32.2, 126.0),
    (-33.9, 123.5), (-33.9, 121.9), (-35.0, 117.9), (-34.4, 115.1), (-33.3, 115.6),
    (-32.0, 115.7), (-28.8, 114.6), (-25.9, 113.5), (-21.8, 114.1), (-20.3, 118.6),
    (-18.0, 122.2), (-16.4, 123.0), (-14.8, 125.0), (-13.8, 126.8), (-14.9, 129.7),
    (-12.5, 130.8), (-11.3, 132.2), (-12.2, 136.7), (-14.3, 135.8), (-15.7, 137.0),
    (-17.5, 139.6), (-17.5, 140.9), (-15.5, 141.4), (-12.6, 141.7), (-10.7, 142.5),
];

const TAS_COAST: &[(f64, f64)] = &[
    (-40.7, 144.7), (-41.1, 146.5), (-40.8, 148.0), (-42.1, 148.3), (-43.2, 147.9),
    (-43.6, 146.0), (-42.2, 145.2), (-40.7, 144.7),
];

const STATE_BORDERS: &[&[(f64, f64)]] = &[
    &[(-14.9, 129.0), (-31.7, 129.0)],
    &[(-26.0, 129.0), (-26.0, 138.0)],
    &[(-16.5, 138.0), (-26.0, 138.0)],
    &[(-26.0, 141.0), (-34.0, 141.0), (-38.05, 141.0)],
    &[(-29.0, 141.0), (-29.0, 149.0), (-28.6, 150.3), (-28.2, 153.5)],
    &[(-34.0, 141.0), (-34.8, 143.2), (-36.0, 144.8), (-36.1, 146.9), (-36.8, 148.2), (-37.5, 150.0)],
];

const RIVER_POLYLINES: &[(&str, &[(f64, f64)])] = &[
    ("Cotter River", &[
        (-35.64, 148.83), (-35.48, 148.83), (-35.38, 148.89),
        (-35.331, 148.938), (-35.3247, 148.9445), (-35.322, 148.9516),
    ]),
    ("Murrumbidgee River", &[
        (-35.95, 148.62), (-36.22, 149.13), (-35.56, 149.09), (-35.322, 148.9516),
        (-35.00, 148.60), (-35.11, 147.37), (-34.72, 146.05), (-34.58, 144.85), (-34.73, 143.22),
    ]),
    ("Murray River", &[
        (-36.45, 148.26), (-36.08, 146.91), (-36.12, 144.75), (-35.34, 143.56),
        (-34.18, 142.16), (-34.01, 140.75), (-34.42, 139.61), (-35.55, 138.88),
    ]),
    ("Snowy River", &[
        (-36.46, 148.28), (-36.42, 148.62), (-36.85, 148.44), (-37.35, 148.38), (-37.80, 148.53),
    ]),
    ("Darling River", &[
        (-28.55, 149.05), (-30.00, 146.85), (-30.09, 145.94), (-31.56, 143.38),
        (-32.39, 142.42), (-34.11, 141.91),
    ]),
];

const HIGHWAY_CORRIDORS: &[(&str, &[(f64, f64)])] = &[
    ("M31 Hume Hwy", &[
        (-33.87, 151.20), (-34.48, 150.42), (-34.75, 149.72), (-34.84, 148.91),
        (-35.11, 147.37), (-36.08, 146.91), (-36.38, 146.31), (-37.81, 144.96),
    ]),
    ("A25 Barton & Federal Hwy", &[
        (-34.75, 149.72), (-35.28, 149.13), (-34.84, 148.91),
    ]),
    ("B23 Monaro & Snowy Hwy", &[
        (-35.28, 149.13), (-35.99, 149.14), (-36.23, 149.13), (-36.41, 148.62),
        (-36.45, 148.26), (-36.20, 147.90),
    ]),
    ("B500 Great Alpine Rd", &[
        (-36.36, 146.32), (-36.73, 146.96), (-36.99, 147.18), (-37.10, 147.60), (-37.83, 147.63),
    ]),
    ("M1 / A1 Pacific & Bruce Hwy", &[
        (-33.87, 151.21), (-32.93, 151.78), (-31.43, 152.91), (-28.64, 153.61),
        (-27.47, 153.03), (-23.38, 150.51), (-19.26, 146.82), (-16.92, 145.77),
    ]),
    ("B100 Great Ocean & Princes Hwy", &[
        (-37.81, 144.96), (-38.15, 144.36), (-38.75, 143.67), (-38.38, 142.48),
        (-37.83, 140.78), (-34.93, 138.60),
    ]),
    ("A87 Stuart Hwy", &[
        (-34.93, 138.60), (-32.49, 137.76), (-29.01, 134.75), (-23.70, 133.88),
        (-19.65, 134.19), (-14.47, 132.26), (-12.46, 130.84),
    ]),
];

const HISTORY_1834_TRACKS: &[(&str, &[(f64, f64)])] = &[
    ("Lhotsky 1834 Alpine Traverse", &[
        (-35.28, 149.13), (-35.55, 149.15), (-36.23, 149.13),
        (-36.44, 148.83), (-36.46, 148.26),
    ]),
    ("Macfarlane 1835 Omeo Track", &[
        (-36.23, 149.13), (-36.68, 148.55), (-36.98, 147.61), (-37.10, 147.59),
    ]),
];

const CUSTODIAL_COUNTRY_LABELS: &[(&str, f64, f64)] = &[
    ("Ngunnawal Country", -35.28, 149.02),
    ("Ngarigo Country", -36.32, 148.72),
    ("Dhudhuroa & Jaitmatang Country", -36.88, 147.52),
    ("Gunaikurnai Country", -37.85, 147.55),
    ("Wiradjuri Country", -33.90, 147.40),
    ("Wurundjeri Country", -37.72, 145.05),
    ("Gadigal & Eora Country", -33.85, 151.18),
    ("Turrbal & Jagera Country", -27.46, 152.98),
    ("Gimuy Walubara Yidinji Country", -16.92, 145.74),
    ("Whadjuk Noongar Country", -31.95, 115.86),
    ("Arrernte Country", -23.70, 133.88),
    ("Palawa Country", -42.15, 146.60),
];

pub(super) fn on_atlas_open(open: bool) {
    AUS_MAP.with(|m| {
        m.borrow_mut().open = open;
    });
    if open {
        ensure_plenum_index_loaded();
        refresh_zone_list_dom();
        refresh_selected_card_dom();
        schedule_redraw();
    }
}

fn ensure_plenum_index_loaded() {
    let should_fetch = AUS_MAP.with(|m| {
        let mut st = m.borrow_mut();
        if st.index_loaded || st.index_loading {
            false
        } else {
            st.index_loading = true;
            true
        }
    });
    if !should_fetch {
        return;
    }

    spawn_local(async move {
        let url = super::resolve_fetch_url("/data/ewm/plenum-world-index.json");
        let fetched = super::json_file(&url, 8 * 1024 * 1024).await;
        if let Ok(val) = fetched {
            if let Ok(parsed) = serde_json::from_value::<RawPlenumIndex>(val) {
                AUS_MAP.with(|m| {
                    let mut st = m.borrow_mut();
                    st.index_loaded = true;
                    st.index_loading = false;
                    if !parsed.biomes.is_empty() {
                        st.biomes = parsed.biomes;
                    }
                    for z in parsed.zones {
                        if !z.wgs84_anchor.lat_deg.is_finite()
                            || !z.wgs84_anchor.lon_deg.is_finite()
                            || (z.wgs84_anchor.lat_deg == 0.0 && z.wgs84_anchor.lon_deg == 0.0)
                        {
                            continue;
                        }
                        if st.features.iter().any(|f| f.id == z.zone_id) {
                            continue;
                        }
                        let title = z
                            .title
                            .clone()
                            .filter(|t| !t.trim().is_empty())
                            .unwrap_or_else(|| humanize_slug(&z.zone_id));
                        let repo_url = if z.relative_dir.starts_with("/poiesis/") {
                            Some(format!(
                                "https://github.com/qualia-poiesis/{}",
                                z.relative_dir.trim_start_matches("/poiesis/")
                            ))
                        } else if z.relative_dir.starts_with("/intenteco/") {
                            Some(format!(
                                "https://github.com/intenteco/{}",
                                z.relative_dir.trim_start_matches("/intenteco/")
                            ))
                        } else {
                            None
                        };
                        let bounds = z.wgs84_bounds.map(|b| (b.minlat, b.minlon, b.maxlat, b.maxlon));
                        let is_cotter_local = (z.wgs84_anchor.lat_deg - COTTER_ANCHOR_LAT).abs() < 0.02
                            && (z.wgs84_anchor.lon_deg - COTTER_ANCHOR_LON).abs() < 0.02;
                        let action = if is_cotter_local {
                            MarkerAction::Cotter3d("field-studio")
                        } else {
                            MarkerAction::PlenumZone
                        };
                        let priority = match z.zone_category.as_str() {
                            "canberra_civic_precinct" | "epoch_navigator" => 84,
                            "interstate_city_precinct" => 82,
                            "natural_biome_kit" => 78,
                            "highway_corridor" => 72,
                            "regional_showground" => 70,
                            _ => 64,
                        };
                        let note = if z.osm_surveyed {
                            format!(
                                "OSM surveyed precinct (ODbL-1.0{}) · {}",
                                z.osm_element_count
                                    .map(|n| format!(", {n} elements"))
                                    .unwrap_or_default(),
                                if z.region_group.is_empty() {
                                    &z.zone_category
                                } else {
                                    &z.region_group
                                }
                            )
                        } else {
                            format!(
                                "Plenum spatial zone · {}",
                                if z.region_group.is_empty() {
                                    &z.zone_category
                                } else {
                                    &z.region_group
                                }
                            )
                        };
                        st.features.push(MapFeature {
                            id: z.zone_id,
                            title,
                            category: z.zone_category,
                            region: if z.region_group.is_empty() {
                                "Australia".into()
                            } else {
                                z.region_group
                            },
                            lat: z.wgs84_anchor.lat_deg,
                            lon: z.wgs84_anchor.lon_deg,
                            alt_m: z.wgs84_anchor.alt_m,
                            bounds,
                            osm_elements: z.osm_element_count,
                            repo_url,
                            epochs: if z.epoch_tags.is_empty() {
                                vec!["2013-2026".into()]
                            } else {
                                z.epoch_tags
                            },
                            note,
                            action,
                            priority,
                        });
                    }
                });
                refresh_zone_list_dom();
                refresh_selected_card_dom();
                schedule_redraw();
                return;
            }
        }
        AUS_MAP.with(|m| {
            m.borrow_mut().index_loading = false;
        });
    });
}

fn humanize_slug(slug: &str) -> String {
    slug.split('-')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut ch = w.chars();
            match ch.next() {
                Some(first) => first.to_uppercase().collect::<String>() + ch.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn schedule_redraw() {
    redraw_canvas();
}

fn feature_matches_filters(f: &MapFeature, era: &str, query_lower: &str) -> bool {
    if era != "all" && !f.epochs.iter().any(|e| e.eq_ignore_ascii_case(era)) {
        return false;
    }
    if !query_lower.is_empty() {
        let hay = format!(
            "{} {} {} {}",
            f.title.to_ascii_lowercase(),
            f.id.to_ascii_lowercase(),
            f.region.to_ascii_lowercase(),
            f.category.to_ascii_lowercase()
        );
        if !hay.contains(query_lower) {
            return false;
        }
    }
    true
}

fn marker_color(category: &str) -> (&'static str, &'static str) {
    match category {
        "core_3d_catchment" => ("#f4c45a", "#182419"),
        "history_1834" => ("#ef8a4b", "#24130a"),
        "canberra_civic_precinct" | "canberra_hackathon_campus" | "canberra_cityscape_precinct"
        | "epoch_navigator" => ("#49d6b8", "#07211c"),
        "interstate_city_precinct" => ("#5eb8ff", "#081b2b"),
        "natural_biome_kit" => ("#7fe07a", "#0c240d"),
        "highway_corridor" => ("#d99cff", "#1f0d2b"),
        "regional_showground" | "showground_town_kit" => ("#f0a868", "#261709"),
        _ => ("#9be6d2", "#0b221c"),
    }
}

fn live_explorer_wgs84() -> (f64, f64, f64) {
    let is_hist = super::doc()
        .get_element_by_id("native-world")
        .and_then(|c| c.get_attribute("data-default-epoch"))
        .map(|s| s.contains("1834"))
        .unwrap_or(false);
    let base_lat = if is_hist { -36.9820 } else { COTTER_ANCHOR_LAT };
    let base_lon = if is_hist { 147.6120 } else { COTTER_ANCHOR_LON };
    let (pos, yaw, _, _) = super::locomotion::walker_pose();
    let dlat = -pos[2] / 111_132.0;
    let dlon = pos[0] / (111_320.0 * base_lat.to_radians().cos().max(0.2));
    (base_lat + dlat, base_lon + dlon, yaw as f64)
}

fn redraw_canvas() {
    let d = super::doc();
    let Some(canvas_el) = d
        .get_element_by_id("native-aus-map-canvas")
        .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
    else {
        return;
    };
    let is_open = AUS_MAP.with(|m| m.borrow().open);
    if !is_open {
        return;
    }

    let rect = canvas_el.get_bounding_client_rect();
    let css_w = rect.width().max(320.0);
    let css_h = rect.height().max(260.0);
    let dpr = web_sys::window()
        .map(|w| w.device_pixel_ratio().clamp(1.0, 2.0))
        .unwrap_or(1.0);
    let px_w = (css_w * dpr).round() as u32;
    let px_h = (css_h * dpr).round() as u32;
    if canvas_el.width() != px_w || canvas_el.height() != px_h {
        canvas_el.set_width(px_w);
        canvas_el.set_height(px_h);
    }

    let Ok(Some(ctx_obj)) = canvas_el.get_context("2d") else {
        return;
    };
    let Ok(ctx) = ctx_obj.dyn_into::<CanvasRenderingContext2d>() else {
        return;
    };
    let _ = ctx.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);

    // 1. Ocean backdrop
    ctx.set_fill_style_str("#0c2233");
    ctx.fill_rect(0.0, 0.0, css_w, css_h);

    let (
        center_lat,
        center_lon,
        zoom,
        base_style,
        layer_zones,
        layer_hydro,
        layer_corridors,
        layer_biomes,
        layer_history,
        layer_civics,
        era_filter,
        search_lower,
        hovered_id,
        selected_id,
    ) = AUS_MAP.with(|m| {
        let mut st = m.borrow_mut();
        st.tick = st.tick.wrapping_add(1);
        (
            st.center_lat,
            st.center_lon,
            st.zoom,
            st.base_style,
            st.layer_zones,
            st.layer_hydro,
            st.layer_corridors,
            st.layer_biomes,
            st.layer_history,
            st.layer_civics,
            st.era_filter.clone(),
            st.search_query.trim().to_ascii_lowercase(),
            st.hovered_id.clone(),
            st.selected_id.clone(),
        )
    });

    // 2. Vector land fallback silhouette before/under slippy tiles
    draw_poly_fill_stroke(
        &ctx,
        AUS_MAINLAND_COAST,
        center_lat,
        center_lon,
        zoom,
        css_w,
        css_h,
        Some("#1c2e24"),
        Some(("rgba(162, 214, 188, 0.36)", 1.2)),
    );
    draw_poly_fill_stroke(
        &ctx,
        TAS_COAST,
        center_lat,
        center_lon,
        zoom,
        css_w,
        css_h,
        Some("#1c2e24"),
        Some(("rgba(162, 214, 188, 0.36)", 1.2)),
    );

    // 3. Web Mercator Slippy Raster Tiles (OSM / GIS Topo Relief / Satellite)
    draw_slippy_tiles(&ctx, base_style, center_lat, center_lon, zoom, css_w, css_h);

    // Subtle vector state borders at continental zoom for geographic clarity
    if zoom < 7.5 {
        for border in STATE_BORDERS {
            draw_poly_fill_stroke(
                &ctx,
                border,
                center_lat,
                center_lon,
                zoom,
                css_w,
                css_h,
                None,
                Some(("rgba(30, 58, 48, 0.42)", 1.0)),
            );
        }
    }

    let mut occupied_labels: Vec<(f64, f64)> = Vec::new();
    let claim_label = |occ: &mut Vec<(f64, f64)>, lx: f64, ly: f64, min_dx: f64, min_dy: f64, force: bool| -> bool {
        if !force {
            if lx < 36.0 || ly < 18.0 || lx > css_w - 36.0 || ly > css_h - 32.0 {
                return false;
            }
            if occ
                .iter()
                .any(|(ox, oy)| (ox - lx).abs() < min_dx && (oy - ly).abs() < min_dy)
            {
                return false;
            }
        }
        occ.push((lx, ly));
        true
    };

    // 4. Layer: 7 Natural Bioregions (geometry first; labels decluttered at zoom >= 5.2)
    if layer_biomes {
        AUS_MAP.with(|m| {
            let st = m.borrow();
            for b in &st.biomes {
                let (sx, sy) = project_to_screen(
                    b.wgs84_anchor.lat_deg,
                    b.wgs84_anchor.lon_deg,
                    center_lat,
                    center_lon,
                    zoom,
                    css_w,
                    css_h,
                );
                let radius_px = (18.0 * 2.0_f64.powf((zoom - 4.5) * 0.45)).clamp(16.0, 110.0);
                if sx < -radius_px || sy < -radius_px || sx > css_w + radius_px || sy > css_h + radius_px {
                    continue;
                }
                ctx.begin_path();
                let _ = ctx.arc(sx, sy, radius_px, 0.0, PI * 2.0);
                ctx.set_fill_style_str("rgba(46, 178, 96, 0.14)");
                ctx.fill();
                ctx.set_stroke_style_str("rgba(72, 208, 120, 0.55)");
                ctx.set_line_width(1.3);
                ctx.stroke();
            }
        });
    }

    // 5. Layer: Catchments & Rivers
    if layer_hydro {
        for (name, pts) in RIVER_POLYLINES {
            draw_poly_fill_stroke(
                &ctx,
                pts,
                center_lat,
                center_lon,
                zoom,
                css_w,
                css_h,
                None,
                Some(("rgba(18, 128, 214, 0.86)", if *name == "Cotter River" { 2.8 } else { 2.1 })),
            );
        }
    }

    // 6. Layer: Highway Corridors
    if layer_corridors {
        for (name, pts) in HIGHWAY_CORRIDORS {
            let _ = name;
            draw_poly_fill_stroke(
                &ctx,
                pts,
                center_lat,
                center_lon,
                zoom,
                css_w,
                css_h,
                None,
                Some(("rgba(198, 92, 232, 0.78)", 2.0)),
            );
        }
    }

    // 7. Layer: 1834–1866 Historical Survey Routes
    if layer_history {
        let _ = ctx.set_line_dash(&js_sys::Array::of2(&6.0.into(), &4.0.into()));
        for (_name, pts) in HISTORY_1834_TRACKS {
            draw_poly_fill_stroke(
                &ctx,
                pts,
                center_lat,
                center_lon,
                zoom,
                css_w,
                css_h,
                None,
                Some(("#e8712a", 2.6)),
            );
        }
        let _ = ctx.set_line_dash(&js_sys::Array::new());
    }

    // 8. Layer: 150 Webizen Spatial Zones & Surveyed OSM Bounds (drawn & claimed first!)
    if layer_zones || layer_history {
        AUS_MAP.with(|m| {
            let st = m.borrow();
            let mut sorted: Vec<&MapFeature> = st
                .features
                .iter()
                .filter(|f| {
                    if f.category == "history_1834" {
                        layer_history
                    } else {
                        layer_zones
                    }
                })
                .filter(|f| feature_matches_filters(f, &era_filter, &search_lower))
                .collect();
            sorted.sort_by(|a, b| b.priority.cmp(&a.priority));

            if zoom >= 11.2 {
                for f in &sorted {
                    if let Some((minlat, minlon, maxlat, maxlon)) = f.bounds {
                        let (x1, y1) = project_to_screen(maxlat, minlon, center_lat, center_lon, zoom, css_w, css_h);
                        let (x2, y2) = project_to_screen(minlat, maxlon, center_lat, center_lon, zoom, css_w, css_h);
                        let bw = (x2 - x1).abs().max(6.0);
                        let bh = (y2 - y1).abs().max(6.0);
                        if x2 >= 0.0 && y2 >= 0.0 && x1 <= css_w && y1 <= css_h {
                            ctx.set_fill_style_str("rgba(45, 206, 152, 0.16)");
                            ctx.fill_rect(x1.min(x2), y1.min(y2), bw, bh);
                            ctx.set_stroke_style_str("rgba(22, 168, 122, 0.88)");
                            ctx.set_line_width(1.6);
                            ctx.stroke_rect(x1.min(x2), y1.min(y2), bw, bh);
                        }
                    }
                }
            }

            for f in &sorted {
                let (sx, sy) = project_to_screen(f.lat, f.lon, center_lat, center_lon, zoom, css_w, css_h);
                if sx < -20.0 || sy < -20.0 || sx > css_w + 20.0 || sy > css_h + 20.0 {
                    continue;
                }
                let is_sel = selected_id.as_deref() == Some(f.id.as_str());
                let is_hov = hovered_id.as_deref() == Some(f.id.as_str());
                let (fill_c, ring_c) = marker_color(&f.category);
                let r = if is_sel {
                    8.0
                } else if is_hov {
                    7.0
                } else if f.priority >= 90 {
                    6.0
                } else {
                    4.6
                };

                if is_sel || is_hov {
                    ctx.begin_path();
                    let _ = ctx.arc(sx, sy, r + 4.5, 0.0, PI * 2.0);
                    ctx.set_fill_style_str("rgba(255, 224, 130, 0.34)");
                    ctx.fill();
                }

                ctx.begin_path();
                let _ = ctx.arc(sx, sy, r, 0.0, PI * 2.0);
                ctx.set_fill_style_str(fill_c);
                ctx.fill();
                ctx.set_stroke_style_str(if is_sel { "#ffffff" } else { ring_c });
                ctx.set_line_width(if is_sel { 2.2 } else { 1.4 });
                ctx.stroke();

                let show_lbl = is_sel
                    || is_hov
                    || (f.priority >= 96 && zoom >= 4.2)
                    || (f.priority >= 82 && zoom >= 6.5)
                    || zoom >= 9.8;
                if show_lbl {
                    let ly = sy - r - 6.0;
                    let can_draw = claim_label(&mut occupied_labels, sx, ly, 148.0, 22.0, is_sel || is_hov);
                    if can_draw {
                        let short = if f.title.chars().count() > 30 && !is_sel && !is_hov {
                            let s: String = f.title.chars().take(28).collect();
                            format!("{s}…")
                        } else {
                            f.title.clone()
                        };
                        draw_halo_label(
                            &ctx,
                            &short,
                            sx,
                            ly,
                            if is_sel {
                                "700 11.5px system-ui, sans-serif"
                            } else {
                                "600 10.5px system-ui, sans-serif"
                            },
                            "#ffffff",
                        );
                    }
                }
            }
        });
    }

    // 9. Decluttered Secondary Overlay Labels (Custodial Country, Bioregions, Rivers, Highways, History)
    if layer_civics && zoom >= 4.8 {
        for (label, lat, lon) in CUSTODIAL_COUNTRY_LABELS {
            let (sx, sy) = project_to_screen(*lat, *lon, center_lat, center_lon, zoom, css_w, css_h);
            if claim_label(&mut occupied_labels, sx, sy, 152.0, 22.0, false) {
                draw_halo_label(&ctx, label, sx, sy, "italic 700 11px Georgia, serif", "#ffe9a6");
            }
        }
    }
    if layer_biomes && zoom >= 5.2 && zoom <= 11.5 {
        AUS_MAP.with(|m| {
            let st = m.borrow();
            for b in &st.biomes {
                let (sx, sy) = project_to_screen(
                    b.wgs84_anchor.lat_deg,
                    b.wgs84_anchor.lon_deg,
                    center_lat,
                    center_lon,
                    zoom,
                    css_w,
                    css_h,
                );
                let ly = sy - 14.0;
                if claim_label(&mut occupied_labels, sx, ly, 160.0, 22.0, false) {
                    draw_halo_label(&ctx, &b.name, sx, ly, "600 10.5px system-ui, sans-serif", "#d8ffe2");
                }
            }
        });
    }
    if layer_history && zoom >= 6.4 {
        for (name, pts) in HISTORY_1834_TRACKS {
            let mid = pts[pts.len() / 2];
            let (mx, my) = project_to_screen(mid.0, mid.1, center_lat, center_lon, zoom, css_w, css_h);
            if claim_label(&mut occupied_labels, mx, my - 8.0, 150.0, 20.0, false) {
                draw_halo_label(&ctx, name, mx, my - 8.0, "700 10.5px Georgia, serif", "#ffd6a8");
            }
        }
    }
    if layer_hydro && zoom >= 5.8 {
        for (name, pts) in RIVER_POLYLINES {
            let mid = pts[pts.len() / 2];
            let (mx, my) = project_to_screen(mid.0, mid.1, center_lat, center_lon, zoom, css_w, css_h);
            if claim_label(&mut occupied_labels, mx, my - 6.0, 136.0, 20.0, false) {
                draw_halo_label(&ctx, name, mx, my - 6.0, "600 10px system-ui, sans-serif", "#9ce4ff");
            }
        }
    }
    if layer_corridors && zoom >= 6.5 {
        for (name, pts) in HIGHWAY_CORRIDORS {
            let mid = pts[pts.len() / 2];
            let (mx, my) = project_to_screen(mid.0, mid.1, center_lat, center_lon, zoom, css_w, css_h);
            if claim_label(&mut occupied_labels, mx, my + 11.0, 140.0, 20.0, false) {
                draw_halo_label(&ctx, name, mx, my + 11.0, "700 9.5px system-ui, sans-serif", "#f3d4ff");
            }
        }
    }

    // 10. Live 3D Explorer Beacon
    let (exp_lat, exp_lon, exp_yaw) = live_explorer_wgs84();
    let (ex, ey) = project_to_screen(exp_lat, exp_lon, center_lat, center_lon, zoom, css_w, css_h);
    if ex >= -24.0 && ey >= -24.0 && ex <= css_w + 24.0 && ey <= css_h + 24.0 {
        let _ = ctx.save();
        let _ = ctx.translate(ex, ey);
        let _ = ctx.rotate(-exp_yaw);
        ctx.begin_path();
        ctx.move_to(0.0, -10.5);
        ctx.line_to(6.5, 6.5);
        ctx.line_to(0.0, 3.0);
        ctx.line_to(-6.5, 6.5);
        ctx.close_path();
        ctx.set_fill_style_str("#39f3ff");
        ctx.fill();
        ctx.set_stroke_style_str("#041920");
        ctx.set_line_width(1.6);
        ctx.stroke();
        let _ = ctx.restore();
    }

    update_bottom_telemetry(center_lat, center_lon, zoom, base_style);
}

fn draw_slippy_tiles(
    ctx: &CanvasRenderingContext2d,
    style: BaseMapStyle,
    center_lat: f64,
    center_lon: f64,
    zoom: f64,
    css_w: f64,
    css_h: f64,
) {
    let z_int = zoom.floor().clamp(3.0, 18.0) as i32;
    let frac_scale = 2.0_f64.powf(zoom - z_int as f64);
    let tile_draw_px = 256.0 * frac_scale;
    let n_tiles = 1_i32 << z_int;

    let cx = lon_to_world_x(center_lon, z_int as f64) * frac_scale;
    let cy = lat_to_world_y(center_lat, z_int as f64) * frac_scale;

    let left_world = cx - css_w * 0.5;
    let top_world = cy - css_h * 0.5;

    let min_tx = (left_world / tile_draw_px).floor() as i32;
    let max_tx = ((left_world + css_w) / tile_draw_px).floor() as i32;
    let min_ty = (top_world / tile_draw_px).floor().max(0.0) as i32;
    let max_ty = (((top_world + css_h) / tile_draw_px).floor() as i32).min(n_tiles - 1);

    let style_slug = style.slug();

    for ty in min_ty..=max_ty {
        if ty < 0 || ty >= n_tiles {
            continue;
        }
        for tx_raw in min_tx..=max_tx {
            let tx = tx_raw.rem_euclid(n_tiles);
            let dx = (tx_raw as f64 * tile_draw_px - left_world).floor();
            let dy = (ty as f64 * tile_draw_px - top_world).floor();
            let dw = tile_draw_px.ceil() + 0.5;

            let drawn = try_draw_or_request_tile(ctx, style_slug, z_int, tx, ty, dx, dy, dw);
            if !drawn {
                // Fallback to cached parent tile quadrant so pan/zoom never flashes blank squares
                for parent_step in [1_i32, 2_i32] {
                    let pz = z_int - parent_step;
                    if pz < 2 {
                        break;
                    }
                    let div = 1 << parent_step;
                    let ptx = tx >> parent_step;
                    let pty = ty >> parent_step;
                    let sub_x = (tx & (div - 1)) as f64 * (256.0 / div as f64);
                    let sub_y = (ty & (div - 1)) as f64 * (256.0 / div as f64);
                    let sub_sz = 256.0 / div as f64;
                    if try_draw_cached_subtile(
                        ctx, style_slug, pz, ptx, pty, sub_x, sub_y, sub_sz, dx, dy, dw,
                    ) {
                        break;
                    }
                }
            }
        }
    }
}

fn try_draw_or_request_tile(
    ctx: &CanvasRenderingContext2d,
    style_slug: &str,
    z: i32,
    tx: i32,
    ty: i32,
    dx: f64,
    dy: f64,
    dw: f64,
) -> bool {
    let key = format!("{style_slug}/{z}/{tx}/{ty}");
    let existing = AUS_MAP.with(|m| {
        let mut st = m.borrow_mut();
        let now = st.tick;
        if let Some(ent) = st.tiles.get_mut(&key) {
            ent.last_used = now;
            return Some((ent.img.clone(), ent.ready, ent.failed));
        }
        None
    });

    if let Some((img, ready, failed)) = existing {
        if ready && !failed && img.complete() && img.natural_width() > 0 {
            let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(&img, dx, dy, dw, dw);
            return true;
        }
        return false;
    }

    let Ok(img) = HtmlImageElement::new() else {
        return false;
    };
    let tile_url = super::resolve_fetch_url(&format!("/tiles/{style_slug}/{z}/{tx}/{ty}.png"));
    let key_load = key.clone();
    let onload = Closure::<dyn FnMut()>::new(move || {
        AUS_MAP.with(|m| {
            if let Some(ent) = m.borrow_mut().tiles.get_mut(&key_load) {
                ent.ready = true;
            }
        });
        schedule_redraw();
    });
    img.set_onload(Some(onload.as_ref().unchecked_ref()));
    onload.forget();

    let key_err = key.clone();
    let onerr = Closure::<dyn FnMut()>::new(move || {
        AUS_MAP.with(|m| {
            if let Some(ent) = m.borrow_mut().tiles.get_mut(&key_err) {
                ent.failed = true;
            }
        });
    });
    img.set_onerror(Some(onerr.as_ref().unchecked_ref()));
    onerr.forget();

    img.set_src(&tile_url);

    AUS_MAP.with(|m| {
        let mut st = m.borrow_mut();
        let now = st.tick;
        if st.tiles.len() >= MAX_CACHED_TILES {
            if let Some(oldest_k) = st
                .tiles
                .iter()
                .min_by_key(|(_, v)| v.last_used)
                .map(|(k, _)| k.clone())
            {
                st.tiles.remove(&oldest_k);
            }
        }
        st.tiles.insert(
            key,
            TileEntry {
                img,
                ready: false,
                failed: false,
                last_used: now,
            },
        );
    });
    false
}

#[allow(clippy::too_many_arguments)]
fn try_draw_cached_subtile(
    ctx: &CanvasRenderingContext2d,
    style_slug: &str,
    z: i32,
    tx: i32,
    ty: i32,
    sx: f64,
    sy: f64,
    ssz: f64,
    dx: f64,
    dy: f64,
    dw: f64,
) -> bool {
    let key = format!("{style_slug}/{z}/{tx}/{ty}");
    let hit = AUS_MAP.with(|m| {
        m.borrow()
            .tiles
            .get(&key)
            .filter(|e| e.ready && !e.failed)
            .map(|e| e.img.clone())
    });
    if let Some(img) = hit {
        if img.complete() && img.natural_width() > 0 {
            let _ = ctx
                .draw_image_with_html_image_element_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
                    &img, sx, sy, ssz, ssz, dx, dy, dw, dw,
                );
            return true;
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn draw_poly_fill_stroke(
    ctx: &CanvasRenderingContext2d,
    pts: &[(f64, f64)],
    center_lat: f64,
    center_lon: f64,
    zoom: f64,
    w: f64,
    h: f64,
    fill: Option<&str>,
    stroke: Option<(&str, f64)>,
) {
    if pts.len() < 2 {
        return;
    }
    ctx.begin_path();
    for (i, (lat, lon)) in pts.iter().enumerate() {
        let (sx, sy) = project_to_screen(*lat, *lon, center_lat, center_lon, zoom, w, h);
        if i == 0 {
            ctx.move_to(sx, sy);
        } else {
            ctx.line_to(sx, sy);
        }
    }
    if let Some(f) = fill {
        ctx.close_path();
        ctx.set_fill_style_str(f);
        ctx.fill();
    }
    if let Some((sc, lw)) = stroke {
        ctx.set_stroke_style_str(sc);
        ctx.set_line_width(lw);
        ctx.stroke();
    }
}

fn draw_halo_label(
    ctx: &CanvasRenderingContext2d,
    text_str: &str,
    x: f64,
    y: f64,
    font: &str,
    fill: &str,
) {
    ctx.set_font(font);
    ctx.set_text_align("center");
    ctx.set_stroke_style_str("rgba(6, 18, 15, 0.92)");
    ctx.set_line_width(3.2);
    let _ = ctx.stroke_text(text_str, x, y);
    ctx.set_fill_style_str(fill);
    let _ = ctx.fill_text(text_str, x, y);
}

fn update_bottom_telemetry(center_lat: f64, center_lon: f64, zoom: f64, style: BaseMapStyle) {
    let (clat, clon) = AUS_MAP.with(|m| {
        let st = m.borrow();
        (
            st.cursor_lat.unwrap_or(center_lat),
            st.cursor_lon.unwrap_or(center_lon),
        )
    });
    super::ui::set_text_if_present(
        "native-aus-map-coords",
        &format!("WGS84 {:.4}°, {:.4}° · Zoom z{:.1}", clat, clon, zoom),
    );
    let meters_per_px = (156_543.03392 * center_lat.to_radians().cos().abs().max(0.15))
        / 2.0_f64.powf(zoom);
    let bar_m = meters_per_px * 96.0;
    let scale_lbl = if bar_m >= 1000.0 {
        format!("{:.0} km", (bar_m / 1000.0).max(1.0))
    } else {
        format!("{:.0} m", (bar_m / 10.0).round().max(1.0) * 10.0)
    };
    super::ui::set_text_if_present("native-aus-map-scale", &scale_lbl);
    super::ui::set_text_if_present("native-aus-map-attrib", style.attribution());
}

fn hit_test_feature(sx: f64, sy: f64, css_w: f64, css_h: f64) -> Option<String> {
    AUS_MAP.with(|m| {
        let st = m.borrow();
        let q = st.search_query.trim().to_ascii_lowercase();
        let mut best: Option<(String, f64)> = None;
        for f in &st.features {
            let visible = if f.category == "history_1834" {
                st.layer_history
            } else {
                st.layer_zones
            };
            if !visible || !feature_matches_filters(f, &st.era_filter, &q) {
                continue;
            }
            let (fx, fy) = project_to_screen(
                f.lat,
                f.lon,
                st.center_lat,
                st.center_lon,
                st.zoom,
                css_w,
                css_h,
            );
            let d = (fx - sx).hypot(fy - sy);
            if d <= 14.0 && best.as_ref().map(|b| d < b.1).unwrap_or(true) {
                best = Some((f.id.clone(), d));
            }
        }
        best.map(|(id, _)| id)
    })
}

fn refresh_zone_list_dom() {
    let d = super::doc();
    let Some(list_el) = d.get_element_by_id("native-atlas-zone-list") else {
        return;
    };
    list_el.set_text_content(None);

    let (items, total_count, sel_id) = AUS_MAP.with(|m| {
        let st = m.borrow();
        let q = st.search_query.trim().to_ascii_lowercase();
        let mut filtered: Vec<MapFeature> = st
            .features
            .iter()
            .filter(|f| feature_matches_filters(f, &st.era_filter, &q))
            .cloned()
            .collect();
        filtered.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.title.cmp(&b.title)));
        let total = filtered.len();
        filtered.truncate(80);
        (filtered, total, st.selected_id.clone())
    });

    super::ui::set_text_if_present(
        "native-aus-map-count",
        &format!("{total_count} matching GIS zones"),
    );

    for f in items {
        let Ok(btn) = d.create_element("button") else {
            continue;
        };
        let _ = btn.set_attribute("type", "button");
        let is_sel = sel_id.as_deref() == Some(f.id.as_str());
        btn.set_class_name(if is_sel {
            "atlas-zone-btn is-selected"
        } else {
            "atlas-zone-btn"
        });
        let _ = btn.set_attribute("data-zone-id", &f.id);

        if let Ok(t) = d.create_element("span") {
            t.set_class_name("atlas-zone-title");
            t.set_text_content(Some(&f.title));
            let _ = btn.append_child(&t);
        }
        if let Ok(c) = d.create_element("span") {
            c.set_class_name("atlas-zone-coords");
            c.set_text_content(Some(&format!(
                "{} · {:.3}°, {:.3}°",
                f.region, f.lat, f.lon
            )));
            let _ = btn.append_child(&c);
        }

        let fid = f.id.clone();
        let flat = f.lat;
        let flon = f.lon;
        let _ = super::event(btn.unchecked_ref(), "click", move |_| {
            AUS_MAP.with(|m| {
                let mut st = m.borrow_mut();
                st.selected_id = Some(fid.clone());
                st.center_lat = flat;
                st.center_lon = flon;
                if st.zoom < 13.5 {
                    st.zoom = 14.2;
                }
            });
            refresh_zone_list_dom();
            refresh_selected_card_dom();
            schedule_redraw();
        });
        let _ = list_el.append_child(&btn);
    }
}

fn refresh_selected_card_dom() {
    let d = super::doc();
    let Some(card) = d.get_element_by_id("native-aus-map-inspector") else {
        return;
    };
    let selected = AUS_MAP.with(|m| {
        let st = m.borrow();
        let id = st.selected_id.as_deref()?;
        st.features.iter().find(|f| f.id == id).cloned()
    });

    card.set_text_content(None);
    let Some(f) = selected else {
        let _ = card.set_attribute("hidden", "");
        return;
    };
    let _ = card.remove_attribute("hidden");

    if let Ok(h) = d.create_element("strong") {
        h.set_class_name("aus-insp-title");
        h.set_text_content(Some(&f.title));
        let _ = card.append_child(&h);
    }
    if let Ok(meta) = d.create_element("div") {
        meta.set_class_name("aus-insp-meta");
        meta.set_text_content(Some(&format!(
            "{} · WGS84 {:.4}°, {:.4}° · {:.0} m AHD{}",
            f.region,
            f.lat,
            f.lon,
            f.alt_m,
            f.osm_elements
                .map(|n| format!(" · {n} OSM elements (ODbL-1.0)"))
                .unwrap_or_default()
        )));
        let _ = card.append_child(&meta);
    }
    if let Ok(note) = d.create_element("p") {
        note.set_class_name("aus-insp-note");
        note.set_text_content(Some(&f.note));
        let _ = card.append_child(&note);
    }

    if let Ok(row) = d.create_element("div") {
        row.set_class_name("aus-insp-actions");

        // Primary 3D transition button
        if let Ok(go_btn) = d.create_element("button") {
            let _ = go_btn.set_attribute("type", "button");
            go_btn.set_class_name("aus-btn-primary");
            match f.action {
                MarkerAction::Cotter3d(target_slug) => {
                    go_btn.set_text_content(Some("Enter 3D Terrain Here →"));
                    let lbl = f.title.clone();
                    let la = f.lat;
                    let lo = f.lon;
                    let _ = super::event(go_btn.unchecked_ref(), "click", move |_| {
                        super::ui::navigate_world_zone(target_slug, &lbl, la, lo);
                    });
                }
                MarkerAction::HistoryAlps1834 => {
                    go_btn.set_text_content(Some("Open 1834–1866 Alps & Omeo 3D Terrain →"));
                    let _ = super::event(go_btn.unchecked_ref(), "click", move |_| {
                        if let Some(w) = web_sys::window() {
                            let url = super::resolve_fetch_url("/history-beyond-the-limits.html");
                            let _ = w.location().set_href(&url);
                        }
                    });
                }
                MarkerAction::PlenumZone => {
                    go_btn.set_text_content(Some("View WGS84 Earth Globe →"));
                    let lbl = f.title.clone();
                    let la = f.lat;
                    let lo = f.lon;
                    let _ = super::event(go_btn.unchecked_ref(), "click", move |_| {
                        super::ui::navigate_world_zone("earth-solar-orbit", &lbl, la, lo);
                    });
                }
            }
            let _ = row.append_child(&go_btn);
        }

        // Street-level OSM zoom button
        if let Ok(zm_btn) = d.create_element("button") {
            let _ = zm_btn.set_attribute("type", "button");
            zm_btn.set_class_name("aus-btn-secondary");
            zm_btn.set_text_content(Some("Street Zoom (z16)"));
            let la = f.lat;
            let lo = f.lon;
            let _ = super::event(zm_btn.unchecked_ref(), "click", move |_| {
                AUS_MAP.with(|m| {
                    let mut st = m.borrow_mut();
                    st.center_lat = la;
                    st.center_lon = lo;
                    st.zoom = 16.0;
                });
                schedule_redraw();
            });
            let _ = row.append_child(&zm_btn);
        }

        if let Some(repo) = &f.repo_url {
            if let Ok(a) = d.create_element("a") {
                a.set_class_name("aus-btn-link");
                let _ = a.set_attribute("href", repo);
                let _ = a.set_attribute("target", "_blank");
                let _ = a.set_attribute("rel", "noopener");
                a.set_text_content(Some("Decentralised Repo ↗"));
                let _ = row.append_child(&a);
            }
        }

        let _ = card.append_child(&row);
    }
}

pub(super) fn install_atlas_drawer() -> Result<(), JsValue> {
    let d = super::doc();
    let drawer = super::element("native-atlas-drawer", "aside")?;
    drawer.set_attribute("role", "dialog")?;
    drawer.set_attribute(
        "aria-label",
        "Australian OpenStreetMap and Multi-Layer GIS Atlas",
    )?;
    drawer.set_attribute("hidden", "")?;
    drawer.set_text_content(None);

    // Top Header Bar with Quick Jump Presets
    let head = d.create_element("div")?;
    head.set_class_name("atlas-head");

    let title_wrap = d.create_element("div")?;
    title_wrap.set_class_name("atlas-title-wrap");
    let title = d.create_element("h2")?;
    title.set_text_content(Some("Australian GIS & OpenStreetMap Multi-Layer Atlas"));
    title_wrap.append_child(&title)?;

    let presets = d.create_element("div")?;
    presets.set_class_name("aus-preset-bar");
    for (label, lat, lon, zm) in [
        ("Australia", -27.2, 134.8, 4.35),
        ("Canberra & ACT", -35.308, 149.06, 11.2),
        ("Cotter Camp", -35.3247, 148.9445, 15.6),
        ("Alps & Omeo 1834", -36.75, 148.10, 8.6),
        ("Melbourne", -37.815, 144.964, 12.6),
        ("Sydney", -33.868, 151.209, 12.4),
        ("Daintree FNQ", -16.25, 145.42, 10.2),
        ("Perth", -31.952, 115.86, 12.0),
    ] {
        let pbtn = d.create_element("button")?;
        pbtn.set_attribute("type", "button")?;
        pbtn.set_class_name("aus-preset-pill");
        pbtn.set_text_content(Some(label));
        super::event(pbtn.unchecked_ref(), "click", move |_| {
            AUS_MAP.with(|m| {
                let mut st = m.borrow_mut();
                st.center_lat = lat;
                st.center_lon = lon;
                st.zoom = zm;
            });
            schedule_redraw();
        })?;
        presets.append_child(&pbtn)?;
    }
    title_wrap.append_child(&presets)?;
    head.append_child(&title_wrap)?;

    let close_btn = super::ui::button(&head, "✕")?;
    close_btn.set_id("native-atlas-close");
    close_btn.set_class_name("atlas-close");
    close_btn.set_attribute("aria-label", "Close Australian GIS Atlas")?;
    super::event(close_btn.unchecked_ref(), "click", move |_| {
        super::ui::close_atlas_drawer_public();
    })?;
    drawer.append_child(&head)?;

    // Main 2-column Workspace: Left Layer/Search Sidebar + Right Interactive Slippy Canvas
    let body = d.create_element("div")?;
    body.set_class_name("aus-atlas-body");

    let sidebar = d.create_element("div")?;
    sidebar.set_class_name("aus-atlas-sidebar");

    // 1. Base Map Style Switcher
    let base_lbl = d.create_element("div")?;
    base_lbl.set_class_name("atlas-section-title");
    base_lbl.set_text_content(Some("Base Cartography"));
    sidebar.append_child(&base_lbl)?;

    let base_group = d.create_element("div")?;
    base_group.set_class_name("aus-base-switcher");
    for (id, text_lbl, style_val, active) in [
        ("aus-base-osm", "OSM Streets", BaseMapStyle::OsmStreets, true),
        ("aus-base-relief", "GIS Topo", BaseMapStyle::GisRelief, false),
        ("aus-base-sat", "Satellite", BaseMapStyle::Satellite, false),
    ] {
        let b = d.create_element("button")?;
        b.set_id(id);
        b.set_attribute("type", "button")?;
        b.set_class_name(if active {
            "aus-base-btn is-active"
        } else {
            "aus-base-btn"
        });
        b.set_text_content(Some(text_lbl));
        super::event(b.unchecked_ref(), "click", move |_| {
            AUS_MAP.with(|m| m.borrow_mut().base_style = style_val);
            for (bid, st_cmp) in [
                ("aus-base-osm", BaseMapStyle::OsmStreets),
                ("aus-base-relief", BaseMapStyle::GisRelief),
                ("aus-base-sat", BaseMapStyle::Satellite),
            ] {
                if let Some(el) = super::doc().get_element_by_id(bid) {
                    el.set_class_name(if st_cmp == style_val {
                        "aus-base-btn is-active"
                    } else {
                        "aus-base-btn"
                    });
                }
            }
            schedule_redraw();
        })?;
        base_group.append_child(&b)?;
    }
    sidebar.append_child(&base_group)?;

    // 2. Multi-Layer Overlay Toggles
    let ov_lbl = d.create_element("div")?;
    ov_lbl.set_class_name("atlas-section-title");
    ov_lbl.set_text_content(Some("GIS & Semantic Layers"));
    sidebar.append_child(&ov_lbl)?;

    let layers_box = d.create_element("div")?;
    layers_box.set_class_name("aus-layers-list");
    for (key, swatch, label_txt) in [
        ("zones", "#49d6b8", "150 Spatial Zones & OSM Footprints"),
        ("hydro", "#2ca8ff", "Rivers & Catchment Hydrology"),
        ("corridors", "#d99cff", "22 Australian Highway Corridors"),
        ("biomes", "#5cd87e", "7 Natural Bioregions & Ecosystems"),
        ("history", "#ef8a4b", "1834–1866 Alps & Omeo Surveys"),
        ("civics", "#ffe082", "First Nations Country & Commons"),
    ] {
        let row = d.create_element("label")?;
        row.set_class_name("aus-layer-toggle");
        let cb = d.create_element("input")?;
        cb.set_attribute("type", "checkbox")?;
        cb.set_attribute("checked", "")?;
        let key_str = key.to_string();
        super::event(cb.unchecked_ref(), "change", move |ev| {
            let checked = ev
                .target()
                .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
                .map(|i| i.checked())
                .unwrap_or(true);
            AUS_MAP.with(|m| {
                let mut st = m.borrow_mut();
                match key_str.as_str() {
                    "zones" => st.layer_zones = checked,
                    "hydro" => st.layer_hydro = checked,
                    "corridors" => st.layer_corridors = checked,
                    "biomes" => st.layer_biomes = checked,
                    "history" => st.layer_history = checked,
                    "civics" => st.layer_civics = checked,
                    _ => {}
                }
            });
            schedule_redraw();
        })?;
        row.append_child(&cb)?;

        let dot = d.create_element("span")?;
        dot.set_class_name("aus-layer-dot");
        dot.set_attribute("style", &format!("background:{swatch};"))?;
        row.append_child(&dot)?;

        let sp = d.create_element("span")?;
        sp.set_text_content(Some(label_txt));
        row.append_child(&sp)?;
        layers_box.append_child(&row)?;
    }
    sidebar.append_child(&layers_box)?;

    // 3. Era Filter + Search Input + Scrollable Zone List
    let era_row = d.create_element("div")?;
    era_row.set_class_name("aus-era-bar");
    for (era_id, era_lbl) in [
        ("all", "All Eras"),
        ("1834-1866", "1834–66"),
        ("Pre-2013", "Pre-2013"),
        ("2013-2026", "2013–26"),
        ("2027+", "2027+"),
    ] {
        let eb = d.create_element("button")?;
        eb.set_attribute("type", "button")?;
        eb.set_attribute("data-aus-era", era_id)?;
        eb.set_class_name(if era_id == "all" {
            "aus-era-pill is-active"
        } else {
            "aus-era-pill"
        });
        eb.set_text_content(Some(era_lbl));
        let eid = era_id.to_string();
        super::event(eb.unchecked_ref(), "click", move |_| {
            AUS_MAP.with(|m| m.borrow_mut().era_filter = eid.clone());
            if let Ok(nodes) = super::doc().query_selector_all("#native-atlas-drawer [data-aus-era]") {
                for idx in 0..nodes.length() {
                    if let Some(el) = nodes.get(idx).and_then(|n| n.dyn_into::<Element>().ok()) {
                        let active = el.get_attribute("data-aus-era").as_deref() == Some(eid.as_str());
                        el.set_class_name(if active {
                            "aus-era-pill is-active"
                        } else {
                            "aus-era-pill"
                        });
                    }
                }
            }
            refresh_zone_list_dom();
            schedule_redraw();
        })?;
        era_row.append_child(&eb)?;
    }
    sidebar.append_child(&era_row)?;

    let search = d.create_element("input")?;
    search.set_id("native-aus-map-search");
    search.set_class_name("aus-search-input");
    search.set_attribute("type", "search")?;
    search.set_attribute("placeholder", "Filter 150 Australian zones, towns, biomes…")?;
    search.set_attribute("aria-label", "Filter Australian GIS zones")?;
    super::event(search.unchecked_ref(), "input", move |ev| {
        let val = ev
            .target()
            .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
            .map(|i| i.value())
            .unwrap_or_default();
        AUS_MAP.with(|m| m.borrow_mut().search_query = val);
        refresh_zone_list_dom();
        schedule_redraw();
    })?;
    sidebar.append_child(&search)?;

    let count_el = d.create_element("div")?;
    count_el.set_id("native-aus-map-count");
    count_el.set_class_name("aus-zone-count");
    count_el.set_text_content(Some("Loading 150 GIS zones…"));
    sidebar.append_child(&count_el)?;

    let zone_list = d.create_element("div")?;
    zone_list.set_id("native-atlas-zone-list");
    zone_list.set_class_name("atlas-zone-list");
    sidebar.append_child(&zone_list)?;

    let ref_links = d.create_element("div")?;
    ref_links.set_class_name("atlas-ref-links");
    for (href, lbl) in [
        ("/atlas/world-zones.html", "150 Zones Table ↗"),
        ("/atlas/world-expansion.html", "3D Asset Gallery ↗"),
        ("/history-beyond-the-limits.html", "Alps 1834–1866 ↗"),
    ] {
        let a = d.create_element("a")?;
        a.set_class_name("atlas-ref-link");
        a.set_attribute("href", &super::resolve_fetch_url(href))?;
        a.set_text_content(Some(lbl));
        ref_links.append_child(&a)?;
    }
    sidebar.append_child(&ref_links)?;
    body.append_child(&sidebar)?;

    // Right Slippy Map Stage
    let stage = d.create_element("div")?;
    stage.set_class_name("aus-map-stage");

    let canvas = d.create_element("canvas")?;
    canvas.set_id("native-aus-map-canvas");
    canvas.set_class_name("aus-map-canvas");
    canvas.set_attribute(
        "aria-label",
        "Interactive pan and zoom OpenStreetMap and GIS canvas of Australia",
    )?;
    install_canvas_interactions(&canvas)?;
    stage.append_child(&canvas)?;

    // Floating Zoom & Locate Controls
    let ctrls = d.create_element("div")?;
    ctrls.set_class_name("aus-map-controls");
    let z_in = super::ui::button(&ctrls, "+")?;
    z_in.set_attribute("title", "Zoom in")?;
    super::event(z_in.unchecked_ref(), "click", move |_| {
        AUS_MAP.with(|m| {
            let mut st = m.borrow_mut();
            st.zoom = (st.zoom + 1.0).clamp(3.3, 18.0);
        });
        schedule_redraw();
    })?;
    let z_out = super::ui::button(&ctrls, "−")?;
    z_out.set_attribute("title", "Zoom out")?;
    super::event(z_out.unchecked_ref(), "click", move |_| {
        AUS_MAP.with(|m| {
            let mut st = m.borrow_mut();
            st.zoom = (st.zoom - 1.0).clamp(3.3, 18.0);
        });
        schedule_redraw();
    })?;
    let loc_btn = super::ui::button(&ctrls, "◎")?;
    loc_btn.set_attribute("title", "Center on current 3D Explorer position")?;
    super::event(loc_btn.unchecked_ref(), "click", move |_| {
        let (la, lo, _) = live_explorer_wgs84();
        AUS_MAP.with(|m| {
            let mut st = m.borrow_mut();
            st.center_lat = la;
            st.center_lon = lo;
            st.zoom = 15.4;
        });
        schedule_redraw();
    })?;
    stage.append_child(&ctrls)?;

    // Floating Selected Feature Inspector Card
    let inspector = d.create_element("div")?;
    inspector.set_id("native-aus-map-inspector");
    inspector.set_class_name("aus-map-inspector");
    stage.append_child(&inspector)?;

    // Bottom Telemetry & Scale Bar
    let hud_bar = d.create_element("div")?;
    hud_bar.set_class_name("aus-map-hudbar");
    let coords = d.create_element("span")?;
    coords.set_id("native-aus-map-coords");
    coords.set_text_content(Some("WGS84 -28.4000°, 136.2000° · Zoom z4.4"));
    hud_bar.append_child(&coords)?;

    let scale_wrap = d.create_element("span")?;
    scale_wrap.set_class_name("aus-scale-pill");
    scale_wrap.set_id("native-aus-map-scale");
    scale_wrap.set_text_content(Some("500 km"));
    hud_bar.append_child(&scale_wrap)?;

    let attrib = d.create_element("span")?;
    attrib.set_id("native-aus-map-attrib");
    attrib.set_class_name("aus-map-attrib");
    attrib.set_text_content(Some("© OpenStreetMap contributors (ODbL-1.0)"));
    hud_bar.append_child(&attrib)?;
    stage.append_child(&hud_bar)?;

    body.append_child(&stage)?;
    drawer.append_child(&body)?;

    refresh_zone_list_dom();
    refresh_selected_card_dom();
    Ok(())
}

fn install_canvas_interactions(canvas: &Element) -> Result<(), JsValue> {
    let c_down = canvas.clone();
    super::event(canvas.unchecked_ref(), "pointerdown", move |ev: Event| {
        ev.stop_propagation();
        let Ok(pe) = ev.dyn_into::<PointerEvent>() else {
            return;
        };
        if let Ok(he) = c_down.clone().dyn_into::<HtmlElement>() {
            let _ = he.set_pointer_capture(pe.pointer_id());
        }
        AUS_MAP.with(|m| {
            let mut st = m.borrow_mut();
            st.dragging = true;
            st.drag_moved = false;
            st.last_ptr_x = pe.client_x() as f64;
            st.last_ptr_y = pe.client_y() as f64;
        });
    })?;

    let c_move = canvas.clone();
    super::event(canvas.unchecked_ref(), "pointermove", move |ev: Event| {
        ev.stop_propagation();
        let Ok(pe) = ev.dyn_into::<PointerEvent>() else {
            return;
        };
        let rect = c_move.get_bounding_client_rect();
        let sx = pe.client_x() as f64 - rect.left();
        let sy = pe.client_y() as f64 - rect.top();
        let cw = rect.width().max(320.0);
        let ch = rect.height().max(260.0);

        let is_dragging = AUS_MAP.with(|m| m.borrow().dragging);
        if is_dragging {
            AUS_MAP.with(|m| {
                let mut st = m.borrow_mut();
                let dx = pe.client_x() as f64 - st.last_ptr_x;
                let dy = pe.client_y() as f64 - st.last_ptr_y;
                if dx.hypot(dy) > 2.5 {
                    st.drag_moved = true;
                }
                st.last_ptr_x = pe.client_x() as f64;
                st.last_ptr_y = pe.client_y() as f64;
                let zoom = st.zoom;
                let wx = lon_to_world_x(st.center_lon, zoom) - dx;
                let wy = lat_to_world_y(st.center_lat, zoom) - dy;
                st.center_lon = ((world_x_to_lon(wx, zoom) + 540.0) % 360.0) - 180.0;
                st.center_lat = world_y_to_lat(wy, zoom).clamp(-78.0, 78.0);
                let (clat, clon) =
                    screen_to_lat_lon(sx, sy, st.center_lat, st.center_lon, zoom, cw, ch);
                st.cursor_lat = Some(clat);
                st.cursor_lon = Some(clon);
            });
            schedule_redraw();
        } else {
            let hit = hit_test_feature(sx, sy, cw, ch);
            let changed = AUS_MAP.with(|m| {
                let mut st = m.borrow_mut();
                let (clat, clon) =
                    screen_to_lat_lon(sx, sy, st.center_lat, st.center_lon, st.zoom, cw, ch);
                st.cursor_lat = Some(clat);
                st.cursor_lon = Some(clon);
                if st.hovered_id != hit {
                    st.hovered_id = hit.clone();
                    true
                } else {
                    false
                }
            });
            let _ = c_move.set_attribute(
                "style",
                if hit.is_some() {
                    "cursor:pointer;"
                } else {
                    "cursor:grab;"
                },
            );
            if changed {
                schedule_redraw();
            } else {
                let (clat, clon, zm, bs) = AUS_MAP.with(|m| {
                    let s = m.borrow();
                    (s.center_lat, s.center_lon, s.zoom, s.base_style)
                });
                update_bottom_telemetry(clat, clon, zm, bs);
            }
        }
    })?;

    let c_up = canvas.clone();
    super::event(canvas.unchecked_ref(), "pointerup", move |ev: Event| {
        ev.stop_propagation();
        let Ok(pe) = ev.dyn_into::<PointerEvent>() else {
            return;
        };
        if let Ok(he) = c_up.clone().dyn_into::<HtmlElement>() {
            let _ = he.release_pointer_capture(pe.pointer_id());
        }
        let was_click = AUS_MAP.with(|m| {
            let mut st = m.borrow_mut();
            let click = st.dragging && !st.drag_moved;
            st.dragging = false;
            click
        });
        if was_click {
            let rect = c_up.get_bounding_client_rect();
            let sx = pe.client_x() as f64 - rect.left();
            let sy = pe.client_y() as f64 - rect.top();
            if let Some(hit_id) =
                hit_test_feature(sx, sy, rect.width().max(320.0), rect.height().max(260.0))
            {
                AUS_MAP.with(|m| {
                    m.borrow_mut().selected_id = Some(hit_id);
                });
                refresh_zone_list_dom();
                refresh_selected_card_dom();
                schedule_redraw();
            }
        }
    })?;

    super::event(canvas.unchecked_ref(), "pointercancel", move |_| {
        AUS_MAP.with(|m| m.borrow_mut().dragging = false);
    })?;

    let c_wheel = canvas.clone();
    super::event(canvas.unchecked_ref(), "wheel", move |ev: Event| {
        ev.prevent_default();
        ev.stop_propagation();
        let Ok(we) = ev.dyn_into::<WheelEvent>() else {
            return;
        };
        let rect = c_wheel.get_bounding_client_rect();
        let sx = we.client_x() as f64 - rect.left();
        let sy = we.client_y() as f64 - rect.top();
        let cw = rect.width().max(320.0);
        let ch = rect.height().max(260.0);
        let dy = we.delta_y();
        let step = (-dy * 0.0022).clamp(-0.85, 0.85);
        if step.abs() < 1e-4 {
            return;
        }
        AUS_MAP.with(|m| {
            let mut st = m.borrow_mut();
            let old_z = st.zoom;
            let new_z = (old_z + step).clamp(3.3, 18.0);
            let (anchor_lat, anchor_lon) =
                screen_to_lat_lon(sx, sy, st.center_lat, st.center_lon, old_z, cw, ch);
            let ax_new = lon_to_world_x(anchor_lon, new_z);
            let ay_new = lat_to_world_y(anchor_lat, new_z);
            let cx_new = ax_new - (sx - cw * 0.5);
            let cy_new = ay_new - (sy - ch * 0.5);
            st.zoom = new_z;
            st.center_lon = ((world_x_to_lon(cx_new, new_z) + 540.0) % 360.0) - 180.0;
            st.center_lat = world_y_to_lat(cy_new, new_z).clamp(-78.0, 78.0);
        });
        schedule_redraw();
    })?;

    let c_dbl = canvas.clone();
    super::event(canvas.unchecked_ref(), "dblclick", move |ev: Event| {
        ev.prevent_default();
        ev.stop_propagation();
        let Ok(me) = ev.dyn_into::<MouseEvent>() else {
            return;
        };
        let rect = c_dbl.get_bounding_client_rect();
        let sx = me.client_x() as f64 - rect.left();
        let sy = me.client_y() as f64 - rect.top();
        let cw = rect.width().max(320.0);
        let ch = rect.height().max(260.0);
        AUS_MAP.with(|m| {
            let mut st = m.borrow_mut();
            let (la, lo) = screen_to_lat_lon(sx, sy, st.center_lat, st.center_lon, st.zoom, cw, ch);
            st.center_lat = la;
            st.center_lon = lo;
            st.zoom = (st.zoom + 1.35).clamp(3.3, 18.0);
        });
        schedule_redraw();
    })?;

    Ok(())
}
