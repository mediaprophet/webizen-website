//! Anvil Host Profile Specialization (`H0`..`H5`), `OUT-05` ITU-R BT.1702 Harding
//! Flash Guard (`< 3.0 Hz`), and `OUT-06` Morton Z-Order 2D Atlas Packing.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
//!
//! Platform-neutral runtime module compiling cleanly on both native targets and
//! `wasm32-unknown-unknown`. Mirrors Etalon's `etalon::anvil::overrides` specialization
//! constants (`overrides.wesl` / `anvil_bridge.rs`) and `output_adaptation_out01_06.wgsl`
//! (`OUT-05` / `OUT-06`) contracts.

mod adapter_limits;
mod harding_channel;
mod harding_decision;
mod harding_guard;
mod morton_atlas;
mod overrides;
mod profile;
mod profile_select;
mod runtime_eval;
mod runtime_state;
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
mod wasm_portal_bridge;

#[cfg(test)]
mod tests_harding;
#[cfg(test)]
mod tests_profile_atlas;

pub use adapter_limits::AnvilAdapterLimits;
pub use harding_decision::{
    ColorPrimaries, HARDING_DARKER_LUMA_CEILING, HARDING_MIN_LUMA_DELTA, HARDING_MIN_RED_DELTA,
    ITU_BT1702_HARDING_CEILING_HZ,
};
#[cfg(not(target_arch = "wasm32"))]
pub use harding_decision::{
    HardingFrameDecision, DEFAULT_HARDING_MAX_FLASH_HZ, HARDING_DAMPED_MAX_LUMA_STEP,
};
pub use harding_guard::HardingFlashGuard;
pub use morton_atlas::{morton_decode_2d, morton_encode_2d, MortonAtlas2D};
#[cfg(not(target_arch = "wasm32"))]
pub use morton_atlas::{MortonTileCoord, MortonTileUvBounds};
pub use overrides::AnvilShaderOverrides;
pub use profile::{AnvilHostProfile, ETALON_ANVIL_OVERRIDE_NAMES};
#[cfg(not(target_arch = "wasm32"))]
pub use profile::{
    AnvilPortalPolicy, H0_WEBGL2_MAX_TEXTURE_UNITS, H1_WEBGPU_COMPAT_TEXTURE_UNITS,
};
pub use profile_select::select_anvil_host_profile;
pub use runtime_state::{AnvilFrameLuminanceInput, AnvilOutputRuntime};

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
#[allow(unused_imports)]
pub(crate) use wasm_portal_bridge::{active_governor_dpr_scale, with_shared_runtime_mut};
