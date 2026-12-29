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
    ("jayco-1980s-vintage-camper", "/poiesis/jayco-vintage-windup-camper/dist/variants/jayco-1980s-vintage-camper-36903009079c.10d", "3c75c6ec5aae0a1adc61a843551492cbedff21c6855b8a6b4a3000900fb670a7"),
    ("player-explorer-male", "/poiesis/field-studio-explorer-kit/dist/variants/explorer-male-v3-skl1-8645eee1a005.10d", "f7d0e451836cbb42e2a13eda5c35c9e077933122ae4c5c5a6f41d671b98aafff"),
    ("player-explorer-female", "/poiesis/field-studio-explorer-kit/dist/variants/explorer-female-v3-skl1-dcdeb30eca08.10d", "f2345639bccbe928d66fb323a3cf4b607e72ac49621a5eb07f8934f90eca555c"),
    ("ocs-star-taxi", "/poiesis/ocs-star-taxi/dist/ocs-star-taxi.10d", "5b4367f024325d5c9c36925a8ac386768f6ecffc7146588226b7f71be25a6581"),
    // Era vehicles (`era-fleet-descriptors.json` + `world-tiles.q42.yaml`)
    ("era-vehicle-peugeot-306-cabriolet-red", "/poiesis/peugeot-306-cabriolet-red/dist/peugeot-306-cabriolet-red-pbr.10d", "c9683c1cf48a6aab61d2953ba6e7283a20b424fb883562d9a480497889365a5c"),
    ("era-vehicle-subaru-liberty-wagon-1996-white", "/poiesis/subaru-liberty-wagon-1996-white/dist/subaru-liberty-wagon-1996-white-pbr.10d", "6193bf6ea9bad2f9f1a5ed148f526968be26532d796d03fe3d242db7f8a3f0fb"),
    ("era-vehicle-volvo-xc70-2006-grey", "/poiesis/volvo-xc70-2006-grey/dist/volvo-xc70-2006-grey-pbr.10d", "9b2f76ac5270d95b3a23820fa88852c02ebf987ce6235c99398b65f82506e766"),
    ("era-vehicle-audi-a4-avant-2009-silver", "/poiesis/audi-a4-avant-2009-silver/dist/audi-a4-avant-2009-silver-pbr.10d", "438c885a95eb86bdf4ed242b8bc2d8ee368cfaddf1488da9962d9a24c3c957b0"),
    ("era-vehicle-vw-transporter-van", "/poiesis/touring-campervan/dist/touring-campervan-pbr.10d", "a6b3daf876f7328d21befb3985f6e7bd17da674cfab01297e2f4754c29511687"),
    // Ambient wildlife (`ambient-encounters.vibe`)
    ("ambient-gymnorhina-family", "/intenteco/gymnorhina-tibicen/dist/gymnorhina-tibicen-pbr.10d", "bada9d658046bd792d185549191d33a97aab2ad51016addc226468b1644120d9"),
    ("ambient-macropus-graze", "/intenteco/macropus-giganteus/dist/macropus-giganteus-pbr.10d", "ef64ee699bb5d11bbd99568233bd0c618379a34b954521adb6a5fcc76fa4e17a"),
    ("ambient-macropus-play", "/intenteco/macropus-giganteus/dist/macropus-giganteus-pbr.10d", "ef64ee699bb5d11bbd99568233bd0c618379a34b954521adb6a5fcc76fa4e17a"),
    // 9 Celestial bodies (`space-camp-celestial.cartridge.q42.yaml`, both instance_id & mesh_id)
    ("earth", "/intenteco/celestial-earth/dist/celestial-earth.10d", "fccfd4098b9390842b234b9aa2a3fd37ae3023a0a0d58f86e7353ad939771f34"),
    ("celestial-earth", "/intenteco/celestial-earth/dist/celestial-earth.10d", "fccfd4098b9390842b234b9aa2a3fd37ae3023a0a0d58f86e7353ad939771f34"),
    ("earth-atmosphere", "/intenteco/celestial-earth/dist/variants/celestial-earth-atmosphere.10d", "cc29e755af6067aa856214c3bfbcfcb2721fba9d306c5fab50b53d4785fbd036"),
    ("celestial-earth-atmosphere", "/intenteco/celestial-earth/dist/variants/celestial-earth-atmosphere.10d", "cc29e755af6067aa856214c3bfbcfcb2721fba9d306c5fab50b53d4785fbd036"),
    ("moon", "/intenteco/celestial-moon/dist/celestial-moon.10d", "a912267cd14b0bb0351dab98d0203142fcd0ee94f95144f31db66ce607f6f1ac"),
    ("celestial-moon", "/intenteco/celestial-moon/dist/celestial-moon.10d", "a912267cd14b0bb0351dab98d0203142fcd0ee94f95144f31db66ce607f6f1ac"),
    ("sun", "/intenteco/celestial-sun/dist/celestial-sun.10d", "8d03a7015aa4d104cdcc05c66cee5a429108ffd684fa9cc0ae71d20e9a79e8a0"),
    ("celestial-sun", "/intenteco/celestial-sun/dist/celestial-sun.10d", "8d03a7015aa4d104cdcc05c66cee5a429108ffd684fa9cc0ae71d20e9a79e8a0"),
    ("starman-roadster", "/poiesis/starman-roadster-exhibit/dist/starman-roadster-exhibit.10d", "9c909f3c846e98d3d89d7ca492fcb0d9a37a5dc1bb5a08fba61edba556c06d3e"),
    ("starman-roadster-exhibit", "/poiesis/starman-roadster-exhibit/dist/starman-roadster-exhibit.10d", "9c909f3c846e98d3d89d7ca492fcb0d9a37a5dc1bb5a08fba61edba556c06d3e"),
    ("venus", "/intenteco/celestial-venus/dist/celestial-venus.10d", "c6af2f928d15474faca7abc7d9434fab072910e30fa7790b578c4bd050932cd0"),
    ("celestial-venus", "/intenteco/celestial-venus/dist/celestial-venus.10d", "c6af2f928d15474faca7abc7d9434fab072910e30fa7790b578c4bd050932cd0"),
    ("mars", "/intenteco/celestial-mars/dist/celestial-mars.10d", "446445eda48263294317b70ab51896722db98f22f2c956f29fc8bf03ba15ab43"),
    ("celestial-mars", "/intenteco/celestial-mars/dist/celestial-mars.10d", "446445eda48263294317b70ab51896722db98f22f2c956f29fc8bf03ba15ab43"),
    ("jupiter", "/intenteco/celestial-jupiter/dist/celestial-jupiter.10d", "7b7253c0e075a55365c679f9387437f1434dd27cf80c75bac370819ad5bdcbe2"),
    ("celestial-jupiter", "/intenteco/celestial-jupiter/dist/celestial-jupiter.10d", "7b7253c0e075a55365c679f9387437f1434dd27cf80c75bac370819ad5bdcbe2"),
    ("saturn", "/intenteco/celestial-saturn/dist/celestial-saturn.10d", "c26fcc8c9ce9538e4aef2b414ba27b90ed0ce9f44f41093b2353610988f5a9a0"),
    ("celestial-saturn", "/intenteco/celestial-saturn/dist/celestial-saturn.10d", "c26fcc8c9ce9538e4aef2b414ba27b90ed0ce9f44f41093b2353610988f5a9a0"),
    // 4 Homo sapiens character LODs (`cotter-field-study.cartridge.q42.yaml`)
    ("homo-sapiens-lod0", "/intenteco/homo-sapiens/dist/lods/homo-sapiens-lod0.10d", "a9ce5f7d84ddebc118d83106ae2fe8e57995914310acad363c1d3e3ffe8d57d5"),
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
    ("cotter-terrain-lod0", "/intenteco/cotter-bend-terrain/dist/variants/36eb093902204d18ac5ac3265f84979267e53e4c3d6b3558cee8bffc1c7b1570.10d", "e8db6e490b35583c14f4913f1b6a4182c249436e6c9dd3328ce2be9ab33193b6"),
    ("cotter-terrain-lod1", "/intenteco/cotter-bend-terrain/dist/variants/c8763c4ac810687910592252a2a0a71b767c2a6c6e7b5f1bd4ca0eab6d1abd99.10d", "1c8c24af848d50c836412f8a20d3ba8524dbbd53b7ad178e59258d3b046eac49"),
    ("cotter-roads", "/intenteco/cotter-bend-terrain/dist/variants/cotter-bend-roads.10d", "627ad8f6a20b3e4661bbdda76530df081df02fc42a22880ab019323a15d03d1f"),
    ("cotter-water", "/intenteco/cotter-bend-river/dist/variants/catchment-600m-water.10d", "8eabb59cb8803e99ebdb4919c57aef974690864935fc12516acfc4b15d0ba751"),
    ("casuarina-cunninghamiana", "/intenteco/casuarina-cunninghamiana/dist/casuarina-cunninghamiana-pbr.10d", "fa137597ae5875651641e57711032e17992963b0f7d80e30438c6af89a52c5aa"),
    ("anas-superciliosa", "/intenteco/anas-superciliosa/dist/anas-superciliosa-pbr.10d", "9aeee76b44f5c333419adffd2cbd2f9eba417b89734a7e9a7eed32b5343ee484"),
];

pub fn lookup_static_manifest_digest(asset_id: &str, url: &str) -> Option<VerifiedSha256> {
    for &(id, manifest_url, hex) in IN_REPO_MANIFEST_DIGESTS {
        if id == asset_id || manifest_url == url {
            return VerifiedSha256::from_hex(hex).ok();
        }
    }
    None
}
