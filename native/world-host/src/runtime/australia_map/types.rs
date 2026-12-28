//! Shared types, constants, and thread-local state for the Australian GIS Slippy Map.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::features_data::{default_biomes, seed_core_features};
use serde::Deserialize;
use std::cell::RefCell;
use std::collections::BTreeMap;
use web_sys::HtmlImageElement;

pub(super) const MAX_LAT_MERCATOR: f64 = 85.05112878;
pub(super) const MAX_CACHED_TILES: usize = 320;
pub(super) const COTTER_ANCHOR_LAT: f64 = crate::runtime::ocs_frames::COTTER_DATUM_LAT_DEG;
pub(super) const COTTER_ANCHOR_LON: f64 = crate::runtime::ocs_frames::COTTER_DATUM_LON_DEG;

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
    #[allow(dead_code)]
    pub(super) biome_id: String,
    pub(super) name: String,
    #[allow(dead_code)]
    #[serde(default)]
    pub(super) region: String,
    #[allow(dead_code)]
    #[serde(default)]
    pub(super) public_character: String,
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

use wasm_bindgen::closure::Closure;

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
        // Drop JS closures cleanly after detaching handlers from the element.
        let _ = self.onload.take();
        let _ = self.onerror.take();
    }
}

pub(super) struct AusMapState {
    pub(super) open: bool,
    pub(super) index_loading: bool,
    pub(super) index_loaded: bool,
    pub(super) center_lat: f64,
    pub(super) center_lon: f64,
    pub(super) zoom: f64,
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
    pub(super) offline_tiles: bool,
    pub(super) tick: u64,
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
            tile_failures: 0,
            offline_tiles: false,
            tick: 1,
        }
    }
}

thread_local! {
    pub(super) static AUS_MAP: RefCell<AusMapState> = RefCell::new(AusMapState::default());
}
