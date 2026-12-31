// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Celestial asset catalog (14 Solar System bodies + Earth Rayleigh/Mie atmosphere + Starman),
//! Enhancement URLs, and dynamic cartridge SHA-256 resolution.
//!
//! Celestial `.10d` assets Range in when `ScaleRegime` leaves `LocalEnu`;
//! they are never packed into woodland boot or compiled into wasm.

use super::ephemeris::{SolarSystemBody, EARTH_MEAN_RADIUS_M};
use crate::runtime::ocs_frames::ScaleRegime;

/// Playable cabin DID (dual-asset lock). Not instanced here.
pub const PLAYABLE_CRAFT_DID: &str = "did:q42:design:ocs_star_taxi";

pub const ID_EARTH: &str = "earth";
pub const ID_EARTH_ATMOSPHERE: &str = "earth-atmosphere";
pub const ID_MOON: &str = "moon";
pub const ID_SUN: &str = "sun";
pub const ID_MERCURY: &str = "mercury";
pub const ID_VENUS: &str = "venus";
pub const ID_MARS: &str = "mars";
pub const ID_PHOBOS: &str = "phobos";
pub const ID_DEIMOS: &str = "deimos";
pub const ID_CERES: &str = "ceres";
pub const ID_JUPITER: &str = "jupiter";
pub const ID_SATURN: &str = "saturn";
pub const ID_URANUS: &str = "uranus";
pub const ID_NEPTUNE: &str = "neptune";
pub const ID_PLUTO: &str = "pluto";
pub const ID_STARMAN: &str = "orbital-roadster-exhibit";

pub const MESH_EARTH: &str = "celestial-earth";
pub const MESH_EARTH_ATMOSPHERE: &str = "celestial-earth-atmosphere";
pub const MESH_MOON: &str = "celestial-moon";
pub const MESH_SUN: &str = "celestial-sun";
pub const MESH_MERCURY: &str = "celestial-mercury";
pub const MESH_VENUS: &str = "celestial-venus";
pub const MESH_MARS: &str = "celestial-mars";
pub const MESH_PHOBOS: &str = "celestial-phobos";
pub const MESH_DEIMOS: &str = "celestial-deimos";
pub const MESH_CERES: &str = "celestial-ceres";
pub const MESH_JUPITER: &str = "celestial-jupiter";
pub const MESH_SATURN: &str = "celestial-saturn";
pub const MESH_URANUS: &str = "celestial-uranus";
pub const MESH_NEPTUNE: &str = "celestial-neptune";
pub const MESH_PLUTO: &str = "celestial-pluto";
pub const MESH_STARMAN: &str = "orbital-roadster-exhibit";

pub const DID_EARTH: &str = "did:q42:design:celestial_earth";
pub const DID_MOON: &str = "did:q42:design:celestial_moon";
pub const DID_SUN: &str = "did:q42:design:celestial_sun";
pub const DID_MERCURY: &str = "did:q42:design:celestial_mercury";
pub const DID_VENUS: &str = "did:q42:design:celestial_venus";
pub const DID_MARS: &str = "did:q42:design:celestial_mars";
pub const DID_PHOBOS: &str = "did:q42:design:celestial_phobos";
pub const DID_DEIMOS: &str = "did:q42:design:celestial_deimos";
pub const DID_CERES: &str = "did:q42:design:celestial_ceres";
pub const DID_JUPITER: &str = "did:q42:design:celestial_jupiter";
pub const DID_SATURN: &str = "did:q42:design:celestial_saturn";
pub const DID_URANUS: &str = "did:q42:design:celestial_uranus";
pub const DID_NEPTUNE: &str = "did:q42:design:celestial_neptune";
pub const DID_PLUTO: &str = "did:q42:design:celestial_pluto";
pub const DID_STARMAN: &str = "did:q42:design:starman_roadster_exhibit";

pub const FRAME_EARTH: &str = "did:q42:cosmos:earth";
pub const FRAME_MOON: &str = "did:q42:cosmos:moon";
pub const FRAME_SUN: &str = "did:q42:cosmos:sun";
pub const FRAME_MERCURY: &str = "did:q42:cosmos:mercury";
pub const FRAME_VENUS: &str = "did:q42:cosmos:venus";
pub const FRAME_MARS: &str = "did:q42:cosmos:mars";
pub const FRAME_PHOBOS: &str = "did:q42:cosmos:phobos";
pub const FRAME_DEIMOS: &str = "did:q42:cosmos:deimos";
pub const FRAME_CERES: &str = "did:q42:cosmos:ceres";
pub const FRAME_JUPITER: &str = "did:q42:cosmos:jupiter";
pub const FRAME_SATURN: &str = "did:q42:cosmos:saturn";
pub const FRAME_URANUS: &str = "did:q42:cosmos:uranus";
pub const FRAME_NEPTUNE: &str = "did:q42:cosmos:neptune";
pub const FRAME_PLUTO: &str = "did:q42:cosmos:pluto";
pub const FRAME_STARMAN: &str = "did:q42:cosmos:orbital-roadster-exhibit";

pub const USRI_EARTH: &str = "urn:omni:v1:physical:observable:standard:earth:wgs84";
pub const USRI_MOON: &str = "urn:omni:v1:physical:observable:standard:moon:icrf";
pub const USRI_SUN: &str = "urn:omni:v1:physical:observable:standard:sun:icrf";
pub const USRI_MERCURY: &str = "urn:omni:v1:physical:observable:standard:mercury:icrf";
pub const USRI_VENUS: &str = "urn:omni:v1:physical:observable:standard:venus:icrf";
pub const USRI_MARS: &str = "urn:omni:v1:physical:observable:standard:mars:icrf";
pub const USRI_PHOBOS: &str = "urn:omni:v1:physical:observable:standard:phobos:icrf";
pub const USRI_DEIMOS: &str = "urn:omni:v1:physical:observable:standard:deimos:icrf";
pub const USRI_CERES: &str = "urn:omni:v1:physical:observable:standard:ceres:icrf";
pub const USRI_JUPITER: &str = "urn:omni:v1:physical:observable:standard:jupiter:icrf";
pub const USRI_SATURN: &str = "urn:omni:v1:physical:observable:standard:saturn:icrf";
pub const USRI_URANUS: &str = "urn:omni:v1:physical:observable:standard:uranus:icrf";
pub const USRI_NEPTUNE: &str = "urn:omni:v1:physical:observable:standard:neptune:icrf";
pub const USRI_PLUTO: &str = "urn:omni:v1:physical:observable:standard:pluto:icrf";
pub const USRI_STARMAN: &str = "urn:omni:v1:physical:observable:standard:sol:orbital-roadster-exhibit";

pub const URL_EARTH: &str = "/intenteco/celestial-earth/dist/celestial-earth.10d";
pub const URL_EARTH_ATMOSPHERE: &str =
    "/intenteco/celestial-earth/dist/variants/celestial-earth-atmosphere.10d";
pub const URL_MOON: &str = "/intenteco/celestial-moon/dist/celestial-moon.10d";
pub const URL_SUN: &str = "/intenteco/celestial-sun/dist/celestial-sun.10d";
pub const URL_MERCURY: &str = "/intenteco/celestial-mercury/dist/celestial-mercury.10d";
pub const URL_VENUS: &str = "/intenteco/celestial-venus/dist/celestial-venus.10d";
pub const URL_MARS: &str = "/intenteco/celestial-mars/dist/celestial-mars.10d";
pub const URL_PHOBOS: &str = "/intenteco/celestial-phobos/dist/celestial-phobos.10d";
pub const URL_DEIMOS: &str = "/intenteco/celestial-deimos/dist/celestial-deimos.10d";
pub const URL_CERES: &str = "/intenteco/celestial-ceres/dist/celestial-ceres.10d";
pub const URL_JUPITER: &str = "/intenteco/celestial-jupiter/dist/celestial-jupiter.10d";
pub const URL_SATURN: &str = "/intenteco/celestial-saturn/dist/celestial-saturn.10d";
pub const URL_URANUS: &str = "/intenteco/celestial-uranus/dist/celestial-uranus.10d";
pub const URL_NEPTUNE: &str = "/intenteco/celestial-neptune/dist/celestial-neptune.10d";
pub const URL_PLUTO: &str = "/intenteco/celestial-pluto/dist/celestial-pluto.10d";
pub const URL_STARMAN: &str = "/poiesis/orbital-roadster-exhibit/dist/orbital-roadster-exhibit.10d";

/// Rayleigh/Mie atmosphere shell authored at `1.016 * EARTH_MEAN_RADIUS_M` (~101.9 km Kármán shell).
pub const ATMOSPHERE_AUTHORED_RADIUS: f64 = 1.016;
/// Globes are authored at unit radius; host scale is true physical `radius_m`.
pub const GLOBE_AUTHORED_RADIUS: f64 = 1.0;

/// Woodland first-paint four-tuple length. Celestial meshes are Enhancement.
pub const FIRST_PAINT_FOUR_TUPLE: usize = 24;
pub const ROLE_ENHANCEMENT: &str = "Enhancement";

/// True when `url` points to a standalone celestial or space-camp Enhancement artifact
/// under `/intenteco/` or `/poiesis/`.
pub fn is_celestial_or_space_enhancement_url(url: &str) -> bool {
    url.starts_with("/intenteco/celestial-")
        || url.starts_with("/intenteco/earth-magnetosphere/")
        || url.starts_with("/poiesis/orbital-roadster-exhibit/")
        || url.starts_with("/poiesis/ocs-star-taxi/")
        || url.starts_with("/poiesis/eva-orbital-flight-suit/")
        || url.starts_with("/poiesis/orbital-")
        || url.contains("/variants/passat-")
}

/// Catalog row for streamed Enhancement `.10d` (Range in when leaving LocalEnu; not boot-packed).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CelestialAssetSpec {
    pub instance_id: &'static str,
    pub mesh_id: &'static str,
    pub design_did: &'static str,
    pub frame_id: &'static str,
    pub usri: &'static str,
    pub url: &'static str,
    pub authored_radius: f64,
    pub default_radius_m: f64,
    pub ephemeris_body: Option<SolarSystemBody>,
    /// False for the Starman exhibit (authored in metres, GPU scale 1).
    pub scale_from_node_radius: bool,
    pub role: &'static str,
}

/// Resolve the expected SHA-256 digest for a celestial Enhancement asset strictly
/// from the active cartridge registry (`space-camp-celestial.cartridge.q42.yaml`).
/// Returns `""` when unmounted (no hardcoded SHA-256 digests in Rust).
pub fn resolved_celestial_sha256(spec: &CelestialAssetSpec) -> String {
    crate::runtime::cartridge_expected_sha256(spec.instance_id)
}

impl CelestialAssetSpec {
    pub fn to_scene_asset(self) -> crate::runtime::Asset {
        crate::runtime::Asset {
            id: self.mesh_id.to_string(),
            url: self.url.to_string(),
            colour: [1.0, 1.0, 1.0, 1.0],
            sha256: resolved_celestial_sha256(&self),
            placements: Vec::new(),
        }
    }
}

const fn body_spec(
    instance_id: &'static str,
    mesh_id: &'static str,
    design_did: &'static str,
    frame_id: &'static str,
    usri: &'static str,
    url: &'static str,
    authored_radius: f64,
    default_radius_m: f64,
    ephemeris_body: Option<SolarSystemBody>,
    scale_from_node_radius: bool,
) -> CelestialAssetSpec {
    CelestialAssetSpec {
        instance_id, mesh_id, design_did, frame_id, usri, url,
        authored_radius, default_radius_m, ephemeris_body,
        scale_from_node_radius, role: ROLE_ENHANCEMENT,
    }
}

/// Enhancement asset metadata table covering all 14 Solar System bodies + Earth atmosphere shell
/// + Starman exhibit (zero hardcoded SHA-256 digests; hashes resolve from cartridge manifest).
pub const CELESTIAL_ASSETS: &[CelestialAssetSpec] = &[
    body_spec(ID_EARTH, MESH_EARTH, DID_EARTH, FRAME_EARTH, USRI_EARTH, URL_EARTH, GLOBE_AUTHORED_RADIUS, EARTH_MEAN_RADIUS_M, Some(SolarSystemBody::Earth), true),
    body_spec(ID_EARTH_ATMOSPHERE, MESH_EARTH_ATMOSPHERE, DID_EARTH, FRAME_EARTH, USRI_EARTH, URL_EARTH_ATMOSPHERE, ATMOSPHERE_AUTHORED_RADIUS, EARTH_MEAN_RADIUS_M, Some(SolarSystemBody::Earth), true),
    body_spec(ID_SUN, MESH_SUN, DID_SUN, FRAME_SUN, USRI_SUN, URL_SUN, GLOBE_AUTHORED_RADIUS, 695_700_000.0, Some(SolarSystemBody::Sun), true),
    body_spec(ID_MERCURY, MESH_MERCURY, DID_MERCURY, FRAME_MERCURY, USRI_MERCURY, URL_MERCURY, GLOBE_AUTHORED_RADIUS, 2_439_400.0, Some(SolarSystemBody::Mercury), true),
    body_spec(ID_VENUS, MESH_VENUS, DID_VENUS, FRAME_VENUS, USRI_VENUS, URL_VENUS, GLOBE_AUTHORED_RADIUS, 6_051_840.0, Some(SolarSystemBody::Venus), true),
    body_spec(ID_MOON, MESH_MOON, DID_MOON, FRAME_MOON, USRI_MOON, URL_MOON, GLOBE_AUTHORED_RADIUS, 1_737_400.0, Some(SolarSystemBody::Moon), true),
    body_spec(ID_MARS, MESH_MARS, DID_MARS, FRAME_MARS, USRI_MARS, URL_MARS, GLOBE_AUTHORED_RADIUS, 3_389_920.0, Some(SolarSystemBody::Mars), true),
    body_spec(ID_PHOBOS, MESH_PHOBOS, DID_PHOBOS, FRAME_PHOBOS, USRI_PHOBOS, URL_PHOBOS, GLOBE_AUTHORED_RADIUS, 11_266.7, Some(SolarSystemBody::Phobos), true),
    body_spec(ID_DEIMOS, MESH_DEIMOS, DID_DEIMOS, FRAME_DEIMOS, USRI_DEIMOS, URL_DEIMOS, GLOBE_AUTHORED_RADIUS, 6_200.0, Some(SolarSystemBody::Deimos), true),
    body_spec(ID_CERES, MESH_CERES, DID_CERES, FRAME_CERES, USRI_CERES, URL_CERES, GLOBE_AUTHORED_RADIUS, 469_700.0, Some(SolarSystemBody::Ceres), true),
    body_spec(ID_JUPITER, MESH_JUPITER, DID_JUPITER, FRAME_JUPITER, USRI_JUPITER, URL_JUPITER, GLOBE_AUTHORED_RADIUS, 69_911_000.0, Some(SolarSystemBody::Jupiter), true),
    body_spec(ID_SATURN, MESH_SATURN, DID_SATURN, FRAME_SATURN, USRI_SATURN, URL_SATURN, GLOBE_AUTHORED_RADIUS, 58_232_000.0, Some(SolarSystemBody::Saturn), true),
    body_spec(ID_URANUS, MESH_URANUS, DID_URANUS, FRAME_URANUS, USRI_URANUS, URL_URANUS, GLOBE_AUTHORED_RADIUS, 25_362_000.0, Some(SolarSystemBody::Uranus), true),
    body_spec(ID_NEPTUNE, MESH_NEPTUNE, DID_NEPTUNE, FRAME_NEPTUNE, USRI_NEPTUNE, URL_NEPTUNE, GLOBE_AUTHORED_RADIUS, 24_622_000.0, Some(SolarSystemBody::Neptune), true),
    body_spec(ID_PLUTO, MESH_PLUTO, DID_PLUTO, FRAME_PLUTO, USRI_PLUTO, URL_PLUTO, GLOBE_AUTHORED_RADIUS, 1_188_300.0, Some(SolarSystemBody::Pluto), true),
    body_spec(ID_STARMAN, MESH_STARMAN, DID_STARMAN, FRAME_STARMAN, USRI_STARMAN, URL_STARMAN, GLOBE_AUTHORED_RADIUS, 4.0, None, false),
];

/// Bodies GPU-instanced for `regime`. LocalEnu is empty; PlanetaryWgs84 pairs Earth + atmosphere.
pub fn bodies_for_regime(regime: ScaleRegime) -> &'static [CelestialAssetSpec] {
    match regime {
        ScaleRegime::LocalEnu => &[],
        ScaleRegime::PlanetaryWgs84 => &CELESTIAL_ASSETS[0..2],
        ScaleRegime::HeliocentricIcrf | ScaleRegime::GalacticCosmos => CELESTIAL_ASSETS,
    }
}

pub fn is_celestial_mesh_id(id: &str) -> bool {
    CELESTIAL_ASSETS
        .iter()
        .any(|a| a.mesh_id == id || a.instance_id == id)
}
