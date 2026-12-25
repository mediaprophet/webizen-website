//! EWM catalog data structures (`Catalog`, `Place`, `CatalogEntry`, `SpeciesCatalogEntry`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

pub(super) const GIS_PLACE_ID: &str = "canberra-public-reference";
pub(super) const FIELD_STUDIO_ID: &str = "field-studio";
pub(super) const REQUIRED_NAMED_PLACES: [&str; 4] =
    ["field-studio", "river", "canopy", "commons"];

#[derive(Clone, Debug, PartialEq)]
pub struct Aabb {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpeciesLodAsset {
    pub tier: String,
    pub distance_band: String,
    pub url: String,
    pub remote_url: String,
    pub sha256: String,
    pub bytes: u64,
    pub triangles: u64,
    pub vertices: u64,
    pub aabb: Option<Aabb>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpeciesCatalogEntry {
    pub taxon_iri: String,
    pub slug: String,
    pub scientific_name: String,
    pub vernacular_name: String,
    pub kingdom: String,
    pub ecological_zone: String,
    pub url: String,
    pub remote_url: String,
    pub sha256: String,
    pub bytes: u64,
    pub triangles: u64,
    pub vertices: u64,
    pub aabb: Option<Aabb>,
    pub sidecar_taxon_q42: Option<(String, String)>,
    pub sidecar_field_emf: Option<(String, String)>,
    pub sidecar_substrate_m64: Option<(String, String)>,
    pub lod0: Option<SpeciesLodAsset>,
    pub lod1: Option<SpeciesLodAsset>,
    pub lod2: Option<SpeciesLodAsset>,
    pub aboveground_lod1: Option<SpeciesLodAsset>,
    pub rhizosphere: Option<SpeciesLodAsset>,
}

#[derive(Clone, Debug)]
pub struct CatalogEntry {
    pub entry_id: u32,
    pub scene_id: String,
    pub place_id: String,
    pub url: String,
    pub sha256: String,
    pub bytes: u64,
    pub triangles: u64,
    pub vertices: u64,
    pub role: String,
    pub obligation: String,
    pub aabb: Option<Aabb>,
    pub tiles: Vec<(i32, i32)>,
}

#[derive(Clone, Debug)]
pub struct CatalogEdge {
    pub from_entry_id: u32,
    pub to_entry_id: u32,
    pub reason: String,
    pub obligation: String,
}

#[derive(Clone, Debug)]
pub struct ColocatedLayer {
    #[allow(dead_code)]
    pub id: String,
    pub label: String,
    pub realm_class: String,
    pub usri: String,
    pub grounding: String,
    pub anchor_iri: String,
}

#[derive(Clone, Debug)]
pub struct Place {
    pub id: String,
    #[allow(dead_code)]
    pub title: String,
    #[allow(dead_code)]
    pub crs: String,
    pub bbox_wsen: [f64; 4],
    pub elevation_m: [f64; 2],
    pub gis_terrain_id: String,
    #[allow(dead_code)]
    pub authored_ground_id: String,
    pub usri: String,
    pub realm_class: String,
    pub colocated: Vec<ColocatedLayer>,
    pub base: Vec<String>,
    pub enhancement: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Candidate {
    pub descriptor_sha384: String,
    pub context_sha384: String,
    pub generation: u64,
    pub entries: u32,
}

#[derive(Clone, Debug)]
pub struct SparqlJoin {
    pub engine: String,
    #[allow(dead_code)]
    pub gis_place: String,
    pub gis_terrain: String,
    pub first_paint: Vec<String>,
    pub sparql_hits: usize,
}

#[derive(Clone, Debug)]
pub struct Catalog {
    pub schema: String,
    #[allow(dead_code)]
    pub pack_id: String,
    pub inner_ranges: bool,
    pub streaming_default: bool,
    pub places: Vec<Place>,
    pub candidate: Candidate,
    pub first_paint: Vec<String>,
    pub entries: Vec<CatalogEntry>,
    pub edges: Vec<CatalogEdge>,
    pub declared_bytes: u64,
    #[allow(dead_code)]
    pub declared_triangles: u64,
    #[allow(dead_code)]
    pub declared_vertices: u64,
    pub join: SparqlJoin,
    pub species: Vec<SpeciesCatalogEntry>,
}
