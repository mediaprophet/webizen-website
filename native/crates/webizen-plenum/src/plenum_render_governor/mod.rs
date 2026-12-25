//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Webizen Plenum (`webizen-plenum`) Dynamic Client-Side Render Budget Governor,
//! `HOLO 0x0306` vs. Triangle Representation Selector, and LRU Slab VRAM Evictor.
//!
//! Aligned with Etalon's `QualityRuntimePolicy` (`4` over-budget frames, `120` recovery frames,
//! `8_000 ms` minimum dwell), `IndirectCullPipelineGpu` (`DEFAULT_LOD_HYSTERESIS = 0.10`),
//! `MeshSlabArenaGpu`, and `etalon-render::skeletal::gpu_skin::GpuJointMotorPair` (`<= 128` joints,
//! `<= 512` concurrent GPU-skinned rigs).

#![allow(dead_code)]

mod governor;
mod tiers;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_representation;

pub use governor::*;
pub use tiers::*;
