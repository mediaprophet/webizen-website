// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Sun -> L1 -> Magnetosphere -> Ionosphere -> GAEC -> Canberra Space Weather HUD & Aurora Australis (WP-4).
//!
//! Hydrates Cycle 25 telemetry from `/data/ewm/space-camp/space-weather-coupling.q42`,
//! verifies `/intenteco/celestial-sun-activity/dist/variants/heliosphere-coupling.emf` (`Q42EMF64` v4 header),
//! provides interactive Quiet Solar Wind vs G5 Cycle 25 Storm comparison state,
//! and drives the non-blocking CSS/SVG Aurora Australis curtain (`#webizen-aurora-australis`).

mod state;
mod types;

#[cfg(test)]
mod tests;

/// Sealed Q42VOL v4 volume encoding the 5-stage Sun-to-Canberra space-weather circuit.
pub const VOLUME_URL: &str = "/data/ewm/space-camp/space-weather-coupling.q42";
/// Sealed Q42EMF64 v4 Hilbert-brick field container for heliosphere-to-ground coupling.
pub const EMF_URL: &str = "/intenteco/celestial-sun-activity/dist/variants/heliosphere-coupling.emf";
/// Magic identifier for `.emf` containers.
pub const EMF_MAGIC: &[u8; 8] = b"Q42EMF64";

pub const SWX_NS: &str = "https://ns.webcivics.net/spaceweather#";
pub const ROOT_URI: &str = "https://webizen.au/space-camp/space-weather-coupling";
pub const STAGE1_URI: &str = "https://ns.webcivics.net/spaceweather#Stage1_SolarDynamoParkerSpiral";
pub const STAGE2_URI: &str = "https://ns.webcivics.net/spaceweather#Stage2_L1DaysideReconnection";
pub const STAGE3_URI: &str = "https://ns.webcivics.net/spaceweather#Stage3_BirkelandThermosphereTec";
pub const STAGE4_URI: &str = "https://ns.webcivics.net/spaceweather#Stage4_GaecCloudMicrophysics";
pub const STAGE5_URI: &str = "https://ns.webcivics.net/spaceweather#Stage5_CanberraBomGroundInduction";

pub const AURORA_VEIL_ID: &str = "webizen-aurora-australis";
pub const EVENT_SPACE_WEATHER_TOGGLE: &str = "webizen:space-weather-toggle";
pub const EVENT_STAR_CHART_TOGGLE: &str = "webizen:star-chart-toggle";

#[cfg(target_arch = "wasm32")]
pub use state::{emit_custom_event_json, sync_aurora_veil};
pub use state::{
    aurora_veil_user_enabled, current_snapshot, hydrate_from_quin_index, mark_emf_verified,
    star_labels_visible, toggle_mode, toggle_star_labels,
};
pub use types::verify_emf_header;
