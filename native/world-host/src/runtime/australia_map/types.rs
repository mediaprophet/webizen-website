// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Shared types, constants, dynamic vector overlay data, and UI filter state wired to `open_earth_viewport`.

use serde::Deserialize;
use std::cell::RefCell;
use std::collections::BTreeMap;
use wasm_bindgen::closure::Closure;
use web_sys::HtmlImageElement;

pub(super) const MAX_CACHED_TILES: usize = 320;
pub(super) const COTTER_ANCHOR_LAT: f64 = crate::runtime::ocs_frames::COTTER_DATUM_LAT_DEG;
pub(super) const COTTER_ANCHOR_LON: f64 = crate::runtime::ocs_frames::COTTER_DATUM_LON_DEG;
pub(super) const VECTOR_FALLBACK_URL: &str = "/data/ewm/gis/australia-vector-fallback.json";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum BaseMapStyle {
    OsmStreets,
    GisRelief,
    Satellite,
}

impl BaseMapStyle {
    pub(super) fn slug(self) -> &'static str {
        match self {
            Self::OsmStreets => "osm",
            Self::GisRelief => "relief",
            Self::Satellite => "sat",
        }
    }

    pub(super) fn attribution(self) -> &'static str {
        match self {
            Self::OsmStreets => "© OpenStreetMap contributors (ODbL-1.0) · Webizen Plenum GIS",
            Self::GisRelief => {
                "GIS Shaded Relief & Contours (Esri / GA / OSM ODbL-1.0) · Webizen Plenum GIS"
            }
            Self::Satellite => {
                "Earth Aerial & Satellite Imagery (Esri / USGS / GA) · © OpenStreetMap overlays"
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MarkerAction {
    Cotter3d(&'static str),
    HistoryAlps1834,
    PlenumZone,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub(super) struct RawWgs84 {
    #[serde(default)]
    pub(super) lat_deg: f64,
    #[serde(default)]
    pub(super) lon_deg: f64,
    #[serde(default)]
    pub(super) alt_m: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub(super) struct RawBounds {
    pub(super) minlat: f64,
    pub(super) minlon: f64,
    pub(super) maxlat: f64,
    pub(super) maxlon: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub(super) struct RawZone {
    pub(super) zone_id: String,
    #[serde(default)]
    pub(super) title: Option<String>,
    #[serde(default)]
    pub(super) zone_category: String,
    #[serde(default)]
    pub(super) region_group: String,
    #[serde(default)]
    pub(super) relative_dir: String,
    #[serde(default)]
    pub(super) wgs84_anchor: RawWgs84,
    #[serde(default)]
    pub(super) wgs84_bounds: Option<RawBounds>,
    #[serde(default)]
    pub(super) osm_surveyed: bool,
    #[serde(default)]
    pub(super) osm_element_count: Option<u64>,
    #[serde(default)]
    pub(super) epoch_tags: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub(super) struct RawBiome {
    pub(super) name: String,
    #[serde(default)]
    pub(super) wgs84_anchor: RawWgs84,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub(super) struct RawPlenumIndex {
    #[serde(default)]
    pub(super) zones: Vec<RawZone>,
    #[serde(default)]
    pub(super) biomes: Vec<RawBiome>,
}

#[derive(Clone, Debug, Deserialize)]
pub(super) struct NamedPolyline {
    pub(super) name: String,
    pub(super) points: Vec<(f64, f64)>,
}

#[derive(Clone, Debug, Deserialize)]
pub(super) struct CustodialLabel {
    pub(super) label: String,
    pub(super) lat: f64,
    pub(super) lon: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum RawMarkerAction {
    Cotter3d { zone: String },
    #[serde(rename = "history_alps_1834", alias = "history_alps1834")]
    HistoryAlps1834,
    PlenumZone,
}

#[derive(Clone, Debug, Deserialize)]
pub(super) struct RawCoreFeature {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) category: String,
    pub(super) region: String,
    pub(super) lat: f64,
    pub(super) lon: f64,
    pub(super) alt_m: f64,
    pub(super) bounds: Option<(f64, f64, f64, f64)>,
    pub(super) osm_elements: Option<u64>,
    pub(super) repo_url: Option<String>,
    pub(super) epochs: Vec<String>,
    pub(super) note: String,
    pub(super) action: RawMarkerAction,
    pub(super) priority: u8,
}

impl RawCoreFeature {
    pub(super) fn into_map_feature(self) -> MapFeature {
        let action = match self.action {
            RawMarkerAction::Cotter3d { zone } => match zone.as_str() {
                "community-grounds" => MarkerAction::Cotter3d("community-grounds"),
                "murrumbidgee-corridor" => MarkerAction::Cotter3d("murrumbidgee-corridor"),
                _ => MarkerAction::Cotter3d("field-studio"),
            },
            RawMarkerAction::HistoryAlps1834 => MarkerAction::HistoryAlps1834,
            RawMarkerAction::PlenumZone => MarkerAction::PlenumZone,
        };
        MapFeature {
            id: self.id,
            title: self.title,
            category: self.category,
            region: self.region,
            lat: self.lat,
            lon: self.lon,
            alt_m: self.alt_m,
            bounds: self.bounds,
            osm_elements: self.osm_elements,
            repo_url: self.repo_url,
            epochs: self.epochs,
            note: self.note,
            action,
            priority: self.priority,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub(super) struct VectorFallbackData {
    #[serde(default)]
    pub(super) core_features: Vec<RawCoreFeature>,
    #[serde(default)]
    pub(super) default_biomes: Vec<RawBiome>,
    #[serde(default)]
    #[allow(dead_code)]
    pub(super) aus_mainland_coast: Vec<(f64, f64)>,
    #[serde(default)]
    #[allow(dead_code)]
    pub(super) tas_coast: Vec<(f64, f64)>,
    #[serde(default)]
    pub(super) state_borders: Vec<Vec<(f64, f64)>>,
    #[serde(default)]
    pub(super) river_polylines: Vec<NamedPolyline>,
    #[serde(default)]
    pub(super) highway_corridors: Vec<NamedPolyline>,
    #[serde(default)]
    pub(super) history_1834_tracks: Vec<NamedPolyline>,
    #[serde(default)]
    pub(super) custodial_country_labels: Vec<CustodialLabel>,
}

#[derive(Clone)]
pub(super) struct MapFeature {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) category: String,
    pub(super) region: String,
    pub(super) lat: f64,
    pub(super) lon: f64,
    pub(super) alt_m: f64,
    pub(super) bounds: Option<(f64, f64, f64, f64)>,
    pub(super) osm_elements: Option<u64>,
    pub(super) repo_url: Option<String>,
    pub(super) epochs: Vec<String>,
    pub(super) note: String,
    pub(super) action: MarkerAction,
    pub(super) priority: u8,
}

pub(super) struct TileEntry {
    pub(super) img: HtmlImageElement,
    pub(super) onload: Option<Closure<dyn FnMut()>>,
    pub(super) onerror: Option<Closure<dyn FnMut()>>,
    pub(super) ready: bool,
    pub(super) failed: bool,
    pub(super) last_used: u64,
}

impl Drop for TileEntry {
    fn drop(&mut self) {
        self.img.set_onload(None);
        self.img.set_onerror(None);
        let _ = self.onload.take();
        let _ = self.onerror.take();
    }
}

pub(super) struct AusMapState {
    pub(super) open: bool,
    pub(super) initial_overview_shown: bool,
    pub(super) index_loading: bool,
    pub(super) index_loaded: bool,
    pub(super) vector_loading: bool,
    pub(super) vector_loaded: bool,
    pub(super) vector_data: VectorFallbackData,
    pub(super) base_style: BaseMapStyle,
    pub(super) layer_zones: bool,
    pub(super) layer_hydro: bool,
    pub(super) layer_corridors: bool,
    pub(super) layer_biomes: bool,
    pub(super) layer_history: bool,
    pub(super) layer_civics: bool,
    pub(super) era_filter: String,
    pub(super) search_query: String,
    pub(super) dragging: bool,
    pub(super) drag_tilt: bool,
    pub(super) drag_moved: bool,
    pub(super) last_ptr_x: f64,
    pub(super) last_ptr_y: f64,
    pub(super) cursor_lat: Option<f64>,
    pub(super) cursor_lon: Option<f64>,
    pub(super) hovered_id: Option<String>,
    pub(super) selected_id: Option<String>,
    pub(super) features: Vec<MapFeature>,
    pub(super) biomes: Vec<RawBiome>,
    pub(super) tiles: BTreeMap<String, TileEntry>,
    pub(super) tile_failures: u32,
    pub(super) offline_retry_after_tick: u64,
    pub(super) tick: u64,
}

impl Default for AusMapState {
    fn default() -> Self {
        Self {
            open: false,
            initial_overview_shown: false,
            index_loading: false,
            index_loaded: false,
            vector_loading: false,
            vector_loaded: false,
            vector_data: VectorFallbackData::default(),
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
            drag_tilt: false,
            drag_moved: false,
            last_ptr_x: 0.0,
            last_ptr_y: 0.0,
            cursor_lat: None,
            cursor_lon: None,
            hovered_id: None,
            selected_id: None,
            features: Vec::new(),
            biomes: Vec::new(),
            tiles: BTreeMap::new(),
            tile_failures: 0,
            offline_retry_after_tick: 0,
            tick: 1,
        }
    }
}

thread_local! {
    pub(super) static AUS_MAP: RefCell<AusMapState> = RefCell::new(AusMapState::default());
}
