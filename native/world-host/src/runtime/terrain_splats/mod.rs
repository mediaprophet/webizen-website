// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! 8-layer triplanar/slope/elevation/moisture terrain splatting, KTX2 SVT
//! detail pyramid descriptors (`<= 0.5 m/texel`), PROSPECT-D + SGGX foliage
//! optical flags (`SHD-11`), and deterministic biome groundcover scatter (`SOTA-08`).

pub mod foliage_scatter;
pub mod layers;

#[cfg(test)]
mod tests;

pub use foliage_scatter::{
    BiomeGroundcoverRule, BiomeScatterInstance, FoliageOpticalMetadata, FoliagePresetKind,
    build_foliage_optical_metadata, default_groundcover_rules, scatter_biome_instances,
};
pub use layers::{
    MAX_TERRAIN_SPLAT_LAYERS, TerrainLayerDesc, TerrainSvtMipLevel, TerrainSvtPyramidDesc,
    build_splat_rgba_layers, compute_splat_weights_8, default_terrain_layer_descs,
    default_terrain_svt_pyramid,
};
#[cfg(feature = "qualia-runtime")]
pub use layers::{build_procedural_8layer_terrain_textures, to_portal_terrain_material_config};
