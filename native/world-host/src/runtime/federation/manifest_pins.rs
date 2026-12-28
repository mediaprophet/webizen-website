// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Sealed in-repo manifest SHA-256 table sourced from `cotter-field-study.cartridge.q42.yaml`,
//! `space-camp-celestial.cartridge.q42.yaml`, `cotter-scene.json`, `catalog.ttl`,
//! `world-tiles.q42.yaml`, `era-fleet-descriptors.json`, `taxi-park.n3`, and `ambient-encounters.vibe`.

use crate::runtime::verified_digest::VerifiedSha256;

/// `(asset_id, canonical_url, sha256_hex)` pairs verified against in-repo manifests.
/// External assets absent from manifests fail closed (`None`).
pub const IN_REPO_MANIFEST_DIGESTS: &[(&str, &str, &str)] = &[
    // Riparian substrate & field-studio assets
    ("catchment-river-granite-boulder", "/intenteco/cotter-river-riparian-substrate/dist/variants/cotter-dark-granite-boulder-84e4eaca87ae.10d", "b63035922ac4170619ebecf0331123a380eae426f9c410d9d5f4860e533651e6"),
    ("catchment-river-cobble-bar", "/intenteco/cotter-river-riparian-substrate/dist/variants/cotter-dark-river-cobbles-55f04457b8bc.10d", "040376c3186d2c56e6565c3048fb918e4b936497a1336fbf5b3504693a54a0a7"),
    ("catchment-river-riffle-rocks", "/intenteco/cotter-river-riparian-substrate/dist/variants/cotter-dark-ironstone-rock-da6b489d4315.10d", "5420f55409047c7b643ab88471efd14ef7cc6e2cbbedd160d4b21560a2637391"),
    ("jayco-1980s-vintage-camper", "/poiesis/jayco-vintage-windup-camper/dist/variants/jayco-1980s-vintage-camper-36903009079c.10d", "b3a25743e02ad45e74184fee07f19ded8cb3cf992bb6648da30079921f5703df"),
    ("player-explorer-male", "/poiesis/field-studio-explorer-kit/dist/variants/explorer-male-v3-skl1-8645eee1a005.10d", "fd4e77803f691faa2e02b0fec216c46d09ecd28ec2b21d8a23c0ce4f817cd7f6"),
    ("player-explorer-female", "/poiesis/field-studio-explorer-kit/dist/variants/explorer-female-v3-skl1-dcdeb30eca08.10d", "a887da19fe5144d149f11c1311f9a4a1739ed76d1560424c7828c83311f14185"),
    ("ocs-star-taxi", "/poiesis/ocs-star-taxi/dist/ocs-star-taxi.10d", "4a0643b789f4a8faa25dd59f95a09affc92051e2a76360ad620bd0f36275ac0c"),
    // Era vehicles (`era-fleet-descriptors.json` + `world-tiles.q42.yaml`)
    ("era-vehicle-peugeot-306-cabriolet-red", "/poiesis/peugeot-306-cabriolet-red/dist/peugeot-306-cabriolet-red-pbr.10d", "0a1faa70e5ecf9c4656de1980d7f2e2fbcf712a01c9980d60252871d7bbc6d44"),
    ("era-vehicle-subaru-liberty-wagon-1996-white", "/poiesis/subaru-liberty-wagon-1996-white/dist/subaru-liberty-wagon-1996-white-pbr.10d", "223c64939de85f41b2d6e24bb36a208e1e2b5d15f58026517c618d2eb9737a53"),
    ("era-vehicle-volvo-xc70-2006-grey", "/poiesis/volvo-xc70-2006-grey/dist/volvo-xc70-2006-grey-pbr.10d", "fdd3eee3e546d9e1f23fcb7d5068dfbf05dd33bc73daf7d816bb0c424e343325"),
    ("era-vehicle-audi-a4-avant-2009-silver", "/poiesis/audi-a4-avant-2009-silver/dist/audi-a4-avant-2009-silver-pbr.10d", "3ed37d70fd43b3c8ab0e02e0e36f38c701ecc512bf8290d05d29a3af95644ee5"),
    ("era-vehicle-vw-transporter-van", "/poiesis/touring-campervan/dist/touring-campervan-pbr.10d", "98515d8d2abec8702e1dc119b3a694e89b640a8f7871ef36ba0a73cb60a47734"),
    // Ambient wildlife (`ambient-encounters.vibe`)
    ("ambient-gymnorhina-family", "/intenteco/gymnorhina-tibicen/dist/gymnorhina-tibicen-pbr.10d", "77488c92f0f29a59f13e5cf0e023838af60dc6b39200f1e7a579157dde546906"),
    ("ambient-macropus-graze", "/intenteco/macropus-giganteus/dist/macropus-giganteus-pbr.10d", "52c289fa3a3e51e155c603f30116586324f883c07d28bc9cc7813f6e4737e9dc"),
    ("ambient-macropus-play", "/intenteco/macropus-giganteus/dist/macropus-giganteus-pbr.10d", "52c289fa3a3e51e155c603f30116586324f883c07d28bc9cc7813f6e4737e9dc"),
    // 9 Celestial bodies (`space-camp-celestial.cartridge.q42.yaml`, both instance_id & mesh_id)
    ("earth", "/intenteco/celestial-earth/dist/celestial-earth.10d", "1f3d2c826d3e3125d443e90ce17a7ec66e3790ed3df7da3181df002b23e98823"),
    ("celestial-earth", "/intenteco/celestial-earth/dist/celestial-earth.10d", "1f3d2c826d3e3125d443e90ce17a7ec66e3790ed3df7da3181df002b23e98823"),
    ("earth-atmosphere", "/intenteco/celestial-earth/dist/variants/celestial-earth-atmosphere.10d", "e97fef44e63f886d51a3c80447a46b75dc603c1b074392d32066605691956b3b"),
    ("celestial-earth-atmosphere", "/intenteco/celestial-earth/dist/variants/celestial-earth-atmosphere.10d", "e97fef44e63f886d51a3c80447a46b75dc603c1b074392d32066605691956b3b"),
    ("moon", "/intenteco/celestial-moon/dist/celestial-moon.10d", "54ebf5f7a8f9b29fdc8e104015b0e79cd35ec0729079bd6075092f4ca15027ca"),
    ("celestial-moon", "/intenteco/celestial-moon/dist/celestial-moon.10d", "54ebf5f7a8f9b29fdc8e104015b0e79cd35ec0729079bd6075092f4ca15027ca"),
    ("sun", "/intenteco/celestial-sun/dist/celestial-sun.10d", "728df3d1bc3cd1dde880846e36c405f5885a6ade964afb07d62022d59037ca13"),
    ("celestial-sun", "/intenteco/celestial-sun/dist/celestial-sun.10d", "728df3d1bc3cd1dde880846e36c405f5885a6ade964afb07d62022d59037ca13"),
    ("starman-roadster", "/poiesis/starman-roadster-exhibit/dist/starman-roadster-exhibit.10d", "22e78d770e5801d38115a04707359feed8847403f77b299c28d4282e45ef124e"),
    ("starman-roadster-exhibit", "/poiesis/starman-roadster-exhibit/dist/starman-roadster-exhibit.10d", "22e78d770e5801d38115a04707359feed8847403f77b299c28d4282e45ef124e"),
    ("venus", "/intenteco/celestial-venus/dist/celestial-venus.10d", "c6af2f928d15474faca7abc7d9434fab072910e30fa7790b578c4bd050932cd0"),
    ("celestial-venus", "/intenteco/celestial-venus/dist/celestial-venus.10d", "c6af2f928d15474faca7abc7d9434fab072910e30fa7790b578c4bd050932cd0"),
    ("mars", "/intenteco/celestial-mars/dist/celestial-mars.10d", "446445eda48263294317b70ab51896722db98f22f2c956f29fc8bf03ba15ab43"),
    ("celestial-mars", "/intenteco/celestial-mars/dist/celestial-mars.10d", "446445eda48263294317b70ab51896722db98f22f2c956f29fc8bf03ba15ab43"),
    ("jupiter", "/intenteco/celestial-jupiter/dist/celestial-jupiter.10d", "7b7253c0e075a55365c679f9387437f1434dd27cf80c75bac370819ad5bdcbe2"),
    ("celestial-jupiter", "/intenteco/celestial-jupiter/dist/celestial-jupiter.10d", "7b7253c0e075a55365c679f9387437f1434dd27cf80c75bac370819ad5bdcbe2"),
    ("saturn", "/intenteco/celestial-saturn/dist/celestial-saturn.10d", "c26fcc8c9ce9538e4aef2b414ba27b90ed0ce9f44f41093b2353610988f5a9a0"),
    ("celestial-saturn", "/intenteco/celestial-saturn/dist/celestial-saturn.10d", "c26fcc8c9ce9538e4aef2b414ba27b90ed0ce9f44f41093b2353610988f5a9a0"),
    // 4 Homo sapiens character LODs (`cotter-field-study.cartridge.q42.yaml`)
    ("homo-sapiens-lod0", "/intenteco/homo-sapiens/dist/lods/homo-sapiens-lod0.10d", "262af3778a55113ef2a21813451f1167ba9862740bb951a58c35687877c17825"),
    ("homo-sapiens-lod1", "/intenteco/homo-sapiens/dist/lods/homo-sapiens-lod1.10d", "ebe7f0db2d86fb4c69c3b96668af89e266c826be78edf58cbfcffb8bb09a98bd"),
    ("homo-sapiens-lod2", "/intenteco/homo-sapiens/dist/lods/homo-sapiens-lod2.10d", "76146f1ccb6faeeb17e0b3b80ac6461389b83b2e1e0563fe9e53936be8eeadac"),
    ("homo-sapiens-anatomy-xray", "/intenteco/homo-sapiens/dist/lods/homo-sapiens-anatomy-xray.10d", "947652868a52901d7706252ff46fda214441ad787c5b4c7f00cbb44edbb38b49"),
    // Sealed ABS cubes, statistical instruments, realism rig & world-grid ontologies
    ("abs-erp-asgs2016-act-sa2", "/data/ewm/abs/abs-erp-asgs2016-act-sa2.q42", "b844ad0ff4094e7d446758ca2d83bc201a652d71874f657497f9bf18a08799dc"),
    ("abs-erp-asgs2021-act-sa2", "/data/ewm/abs/abs-erp-asgs2021-act-sa2.q42", "9c9a982c9c3f7a552c4f64d9d7e3a277202b7cf0b0c5168a349c81aafaa70f73"),
    ("statistical-instruments", "/data/ewm/statistical-instruments.q42", "d6839753655b4286988cd16f38173a8c96e13f6b70e8edfa78b92ae19d556bb8"),
    ("cotter-realism-rig", "/data/ewm/cartridges/cotter-realism-rig.vibe", "799c7a4af41ef8e71d17be793616dd2bcc8e8b7180711d3a69fed30ec0028e7e"),
    ("world-grid-suite", "/data/ewm/ontologies/world-grid-suite.q42", "623e3a4ee5b9134aebeb1e307d95f611dae56fec30b66cf1fc9167c31420dcfa"),
    ("environment-resolver", "/data/ewm/ontologies/environment-resolver.vibe", "b93e22fdbbe04100c161fad7be9dc875ade2dc82756f2148fdd39a73727f1ac7"),
    // Sealed terrain / water / species digests (`cotter-field-study.cartridge.q42.yaml`)
    ("cotter-terrain-lod0", "/intenteco/cotter-bend-terrain/dist/variants/36eb093902204d18ac5ac3265f84979267e53e4c3d6b3558cee8bffc1c7b1570.10d", "35a7b88a71da162efb5a6639760981634d368b5eb7fcf193a4798ca8c455fd37"),
    ("cotter-terrain-lod1", "/intenteco/cotter-bend-terrain/dist/variants/c8763c4ac810687910592252a2a0a71b767c2a6c6e7b5f1bd4ca0eab6d1abd99.10d", "b36efdd2ac99e75a1d8f66c9b2635c07afa94c07d14ba43b672ff671ab81321a"),
    ("cotter-roads", "/intenteco/cotter-bend-terrain/dist/variants/cotter-bend-roads.10d", "627ad8f6a20b3e4661bbdda76530df081df02fc42a22880ab019323a15d03d1f"),
    ("cotter-water", "/intenteco/cotter-bend-river/dist/variants/catchment-600m-water.10d", "8eabb59cb8803e99ebdb4919c57aef974690864935fc12516acfc4b15d0ba751"),
    ("casuarina-cunninghamiana", "/intenteco/casuarina-cunninghamiana/dist/casuarina-cunninghamiana-pbr.10d", "81b2d133e5f0f438ed279fe6695cda80ec7c6cbc930f8eed00435bc176d3b11f"),
    ("anas-superciliosa", "/intenteco/anas-superciliosa/dist/anas-superciliosa-pbr.10d", "4267123176d2a5703ce7c431935299cc090d6a75ea653c24fe2b09e4f7671d99"),
];

pub fn lookup_static_manifest_digest(asset_id: &str, url: &str) -> Option<VerifiedSha256> {
    for &(id, manifest_url, hex) in IN_REPO_MANIFEST_DIGESTS {
        if id == asset_id || manifest_url == url {
            return VerifiedSha256::from_hex(hex).ok();
        }
    }
    None
}
