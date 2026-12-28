// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Celestial asset catalog, Enhancement URLs, and cartridge SHA-256 resolution.
//!
//! Celestial `.10d` assets Range in when `ScaleRegime` leaves `LocalEnu`;
//! they are never packed into woodland boot or compiled into wasm.

use crate::runtime::ocs_frames::ScaleRegime;

/// Playable cabin DID (dual-asset lock). Not instanced here.
pub const PLAYABLE_CRAFT_DID: &str = "did:q42:design:ocs_star_taxi";

pub const ID_EARTH: &str = "earth";
pub const ID_EARTH_ATMOSPHERE: &str = "earth-atmosphere";
pub const ID_MOON: &str = "moon";
pub const ID_SUN: &str = "sun";
pub const ID_STARMAN: &str = "starman-roadster";
pub const ID_VENUS: &str = "venus";
pub const ID_MARS: &str = "mars";
pub const ID_JUPITER: &str = "jupiter";
pub const ID_SATURN: &str = "saturn";

pub const MESH_EARTH: &str = "celestial-earth";
pub const MESH_EARTH_ATMOSPHERE: &str = "celestial-earth-atmosphere";
pub const MESH_MOON: &str = "celestial-moon";
pub const MESH_SUN: &str = "celestial-sun";
pub const MESH_STARMAN: &str = "starman-roadster-exhibit";
pub const MESH_VENUS: &str = "celestial-venus";
pub const MESH_MARS: &str = "celestial-mars";
pub const MESH_JUPITER: &str = "celestial-jupiter";
pub const MESH_SATURN: &str = "celestial-saturn";

pub const DID_EARTH: &str = "did:q42:design:celestial_earth";
pub const DID_MOON: &str = "did:q42:design:celestial_moon";
pub const DID_SUN: &str = "did:q42:design:celestial_sun";
pub const DID_STARMAN: &str = "did:q42:design:starman_roadster_exhibit";
pub const DID_VENUS: &str = "did:q42:design:celestial_venus";
pub const DID_MARS: &str = "did:q42:design:celestial_mars";
pub const DID_JUPITER: &str = "did:q42:design:celestial_jupiter";
pub const DID_SATURN: &str = "did:q42:design:celestial_saturn";

pub const FRAME_EARTH: &str = "did:q42:cosmos:earth";
pub const FRAME_MOON: &str = "did:q42:cosmos:moon";
pub const FRAME_SUN: &str = "did:q42:cosmos:sun";
pub const FRAME_STARMAN: &str = "did:q42:cosmos:starman-roadster";
pub const FRAME_VENUS: &str = "did:q42:cosmos:venus";
pub const FRAME_MARS: &str = "did:q42:cosmos:mars";
pub const FRAME_JUPITER: &str = "did:q42:cosmos:jupiter";
pub const FRAME_SATURN: &str = "did:q42:cosmos:saturn";

pub const USRI_EARTH: &str = "urn:omni:v1:physical:observable:standard:earth:wgs84";
pub const USRI_MOON: &str = "urn:omni:v1:physical:observable:standard:moon:icrf";
pub const USRI_SUN: &str = "urn:omni:v1:physical:observable:standard:sun:icrf";
pub const USRI_STARMAN: &str = "urn:omni:v1:physical:observable:standard:sol:starman-roadster";
pub const USRI_VENUS: &str = "urn:omni:v1:physical:observable:standard:venus:icrf";
pub const USRI_MARS: &str = "urn:omni:v1:physical:observable:standard:mars:icrf";
pub const USRI_JUPITER: &str = "urn:omni:v1:physical:observable:standard:jupiter:icrf";
pub const USRI_SATURN: &str = "urn:omni:v1:physical:observable:standard:saturn:icrf";

pub const URL_EARTH: &str = "/intenteco/celestial-earth/dist/celestial-earth.10d";
pub const URL_EARTH_ATMOSPHERE: &str =
    "/intenteco/celestial-earth/dist/variants/celestial-earth-atmosphere.10d";
pub const URL_MOON: &str = "/intenteco/celestial-moon/dist/celestial-moon.10d";
pub const URL_SUN: &str = "/intenteco/celestial-sun/dist/celestial-sun.10d";
pub const URL_STARMAN: &str = "/poiesis/starman-roadster-exhibit/dist/starman-roadster-exhibit.10d";
pub const URL_VENUS: &str = "/intenteco/celestial-venus/dist/celestial-venus.10d";
pub const URL_MARS: &str = "/intenteco/celestial-mars/dist/celestial-mars.10d";
pub const URL_JUPITER: &str = "/intenteco/celestial-jupiter/dist/celestial-jupiter.10d";
pub const URL_SATURN: &str = "/intenteco/celestial-saturn/dist/celestial-saturn.10d";

/// Atmosphere shell is a second mesh with vertices at radius 1.016.
pub const ATMOSPHERE_AUTHORED_RADIUS: f64 = 1.016;
/// Globes are authored at radius 1; host scale is `OcsFrameNode.radius_m`.
pub const GLOBE_AUTHORED_RADIUS: f64 = 1.0;

/// Woodland first-paint four-tuple length. Celestial meshes are Enhancement.
pub const FIRST_PAINT_FOUR_TUPLE: usize = 24;

pub const ROLE_ENHANCEMENT: &str = "Enhancement";

/// True when `url` points to a standalone celestial or space-camp Enhancement artifact
/// under `/intenteco/` or `/poiesis/`.
pub fn is_celestial_or_space_enhancement_url(url: &str) -> bool {
    url.starts_with("/intenteco/celestial-")
        || url.starts_with("/intenteco/earth-magnetosphere/")
        || url.starts_with("/poiesis/starman-roadster-exhibit/")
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
    pub sha256: &'static str,
    pub authored_radius: f64,
    /// False for the Starman exhibit (authored in metres, GPU scale 1).
    pub scale_from_node_radius: bool,
    pub role: &'static str,
}

/// Resolve the expected SHA-256 digest for a celestial Enhancement asset from the
/// active cartridge registry (`space-camp-celestial.cartridge.q42.yaml`), falling back
/// to `spec.sha256` when no cartridge override is registered.
pub fn resolved_celestial_sha256(spec: &CelestialAssetSpec) -> String {
    let resolved = crate::runtime::cartridge_expected_sha256(spec.instance_id);
    if resolved.is_empty() {
        spec.sha256.to_string()
    } else {
        resolved
    }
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

/// Enhancement asset table. Taxi cabin is not in this list.
/// Digests match `data/ewm/cartridges/space-camp-celestial.cartridge.q42.yaml`.
pub const CELESTIAL_ASSETS: &[CelestialAssetSpec] = &[
    CelestialAssetSpec {
        instance_id: ID_EARTH,
        mesh_id: MESH_EARTH,
        design_did: DID_EARTH,
        frame_id: FRAME_EARTH,
        usri: USRI_EARTH,
        url: URL_EARTH,
        sha256: "1f3d2c826d3e3125d443e90ce17a7ec66e3790ed3df7da3181df002b23e98823",
        authored_radius: GLOBE_AUTHORED_RADIUS,
        scale_from_node_radius: true,
        role: ROLE_ENHANCEMENT,
    },
    CelestialAssetSpec {
        instance_id: ID_EARTH_ATMOSPHERE,
        mesh_id: MESH_EARTH_ATMOSPHERE,
        design_did: DID_EARTH,
        frame_id: FRAME_EARTH,
        usri: USRI_EARTH,
        url: URL_EARTH_ATMOSPHERE,
        sha256: "e97fef44e63f886d51a3c80447a46b75dc603c1b074392d32066605691956b3b",
        authored_radius: ATMOSPHERE_AUTHORED_RADIUS,
        scale_from_node_radius: true,
        role: ROLE_ENHANCEMENT,
    },
    CelestialAssetSpec {
        instance_id: ID_MOON,
        mesh_id: MESH_MOON,
        design_did: DID_MOON,
        frame_id: FRAME_MOON,
        usri: USRI_MOON,
        url: URL_MOON,
        sha256: "54ebf5f7a8f9b29fdc8e104015b0e79cd35ec0729079bd6075092f4ca15027ca",
        authored_radius: GLOBE_AUTHORED_RADIUS,
        scale_from_node_radius: true,
        role: ROLE_ENHANCEMENT,
    },
    CelestialAssetSpec {
        instance_id: ID_SUN,
        mesh_id: MESH_SUN,
        design_did: DID_SUN,
        frame_id: FRAME_SUN,
        usri: USRI_SUN,
        url: URL_SUN,
        sha256: "728df3d1bc3cd1dde880846e36c405f5885a6ade964afb07d62022d59037ca13",
        authored_radius: GLOBE_AUTHORED_RADIUS,
        scale_from_node_radius: true,
        role: ROLE_ENHANCEMENT,
    },
    CelestialAssetSpec {
        instance_id: ID_STARMAN,
        mesh_id: MESH_STARMAN,
        design_did: DID_STARMAN,
        frame_id: FRAME_STARMAN,
        usri: USRI_STARMAN,
        url: URL_STARMAN,
        sha256: "22e78d770e5801d38115a04707359feed8847403f77b299c28d4282e45ef124e",
        authored_radius: GLOBE_AUTHORED_RADIUS,
        scale_from_node_radius: false,
        role: ROLE_ENHANCEMENT,
    },
    CelestialAssetSpec {
        instance_id: ID_VENUS,
        mesh_id: MESH_VENUS,
        design_did: DID_VENUS,
        frame_id: FRAME_VENUS,
        usri: USRI_VENUS,
        url: URL_VENUS,
        sha256: "c6af2f928d15474faca7abc7d9434fab072910e30fa7790b578c4bd050932cd0",
        authored_radius: GLOBE_AUTHORED_RADIUS,
        scale_from_node_radius: true,
        role: ROLE_ENHANCEMENT,
    },
    CelestialAssetSpec {
        instance_id: ID_MARS,
        mesh_id: MESH_MARS,
        design_did: DID_MARS,
        frame_id: FRAME_MARS,
        usri: USRI_MARS,
        url: URL_MARS,
        sha256: "446445eda48263294317b70ab51896722db98f22f2c956f29fc8bf03ba15ab43",
        authored_radius: GLOBE_AUTHORED_RADIUS,
        scale_from_node_radius: true,
        role: ROLE_ENHANCEMENT,
    },
    CelestialAssetSpec {
        instance_id: ID_JUPITER,
        mesh_id: MESH_JUPITER,
        design_did: DID_JUPITER,
        frame_id: FRAME_JUPITER,
        usri: USRI_JUPITER,
        url: URL_JUPITER,
        sha256: "7b7253c0e075a55365c679f9387437f1434dd27cf80c75bac370819ad5bdcbe2",
        authored_radius: GLOBE_AUTHORED_RADIUS,
        scale_from_node_radius: true,
        role: ROLE_ENHANCEMENT,
    },
    CelestialAssetSpec {
        instance_id: ID_SATURN,
        mesh_id: MESH_SATURN,
        design_did: DID_SATURN,
        frame_id: FRAME_SATURN,
        usri: USRI_SATURN,
        url: URL_SATURN,
        sha256: "c26fcc8c9ce9538e4aef2b414ba27b90ed0ce9f44f41093b2353610988f5a9a0",
        authored_radius: GLOBE_AUTHORED_RADIUS,
        scale_from_node_radius: true,
        role: ROLE_ENHANCEMENT,
    },
];

/// Bodies GPU-instanced for `regime`. LocalEnu is empty (camp ENU rebase stays 500 m).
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
